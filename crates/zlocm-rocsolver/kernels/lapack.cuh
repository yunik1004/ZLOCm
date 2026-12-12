// Block-wide LAPACK routines on one problem, after the reference LAPACK's unblocked algorithms (the blocked ones
// compute the same factorizations). Integer results (info) are returned; pivots are 1-based with offset `poff`.
#pragma once
#include "blas.cuh"

// ---------------------------------------------------------------------------------------------------------------
// LU, Cholesky, triangular inverses

// LU with partial pivoting (or none: !pivot) of the m x n A; returns info (the first zero pivot, 1-based).
template <class T> __device__ i64 b_getf2(i64 m, i64 n, T *A, i64 lda, Ints ipiv, i64 poff, bool pivot) {
    typedef typename tr<T>::R R;
    i64 info = 0, k = m < n ? m : n;
    for (i64 j = 0; j < k; j++) {
        i64 p = j;
        if (pivot) {
            p = j + b_iamax(m - j, A + j + j * lda, 1);
            if (TID == 0 && !ipiv.null()) ipiv.set(j, p + 1 + poff);
        }
        T piv = A[p + j * lda];
        __syncthreads();
        if (piv != zero<T>()) {
            if (p != j) b_swap(n, A + j, lda, A + p, lda);
            bool big = aabs(piv) >= sfmin<R>();
            T r = one<T>() / piv;
            for (i64 i = j + 1 + TID; i < m; i += NT) A[i + j * lda] = big ? A[i + j * lda] * r : A[i + j * lda] / piv;
        } else if (info == 0) {
            info = j + 1;
        }
        __syncthreads();
        i64 mm = m - j - 1, nn = n - j - 1;
        for (i64 e = TID; e < mm * nn; e += NT) {
            i64 i = j + 1 + e % mm, c = j + 1 + e / mm;
            A[i + c * lda] -= A[i + j * lda] * A[j + c * lda];
        }
        __syncthreads();
    }
    return info;
}

// Cholesky factorization: A = U^H U (upper) or L L^H; returns info (the order of the first minor that is not
// positive definite), stopping there.
template <class T> __device__ i64 b_potf2(bool upper, i64 n, T *A, i64 lda) {
    typedef typename tr<T>::R R;
    for (i64 j = 0; j < n; j++) {
        R d = re(A[j + j * lda]);
        __syncthreads();
        if (!(d > 0)) return j + 1;
        d = sqrt(d);
        if (TID == 0) A[j + j * lda] = mk<T>(d);
        i64 nn = n - j - 1;
        if (upper) {
            for (i64 c = j + 1 + TID; c < n; c += NT) A[j + c * lda] = A[j + c * lda] / d;
            __syncthreads();
            for (i64 e = TID; e < nn * nn; e += NT) {
                i64 i = j + 1 + e % nn, c = j + 1 + e / nn;
                if (i <= c) A[i + c * lda] -= conj(A[j + i * lda]) * A[j + c * lda];
            }
        } else {
            for (i64 i = j + 1 + TID; i < n; i += NT) A[i + j * lda] = A[i + j * lda] / d;
            __syncthreads();
            for (i64 e = TID; e < nn * nn; e += NT) {
                i64 i = j + 1 + e % nn, c = j + 1 + e / nn;
                if (i >= c) A[i + c * lda] -= A[i + j * lda] * conj(A[c + j * lda]);
            }
        }
        __syncthreads();
    }
    return 0;
}

// Applies the row interchanges of rows k1..k2 (0-based, inclusive) to the n columns of A, in increasing order
// (inc > 0) or decreasing, as LAPACK's laswp: row i swaps with row ipiv[k1 + (i - k1) |inc|] - 1 - poff.
template <class T> __device__ void b_laswp(i64 n, T *A, i64 lda, i64 k1, i64 k2, Ints ipiv, i64 poff, i64 inc) {
    i64 s = inc < 0 ? -inc : inc;
    if (inc != 0)
        for (i64 c = TID; c < n; c += NT)
            for (i64 t = 0; t <= k2 - k1; t++) {
                i64 i = inc > 0 ? k1 + t : k2 - t;
                i64 p = ipiv.get(k1 + (i - k1) * s) - 1 - poff;
                if (p != i) swapv(A[i + c * lda], A[p + c * lda]);
            }
    __syncthreads();
}

// Solves op(A) X = B with the LU factorization of getf2 (no interchanges when ipiv is null).
template <class T>
__device__ void b_getrs(char trans, i64 n, i64 nrhs, const T *A, i64 lda, Ints ipiv, i64 poff, T *B, i64 ldb) {
    if (n <= 0 || nrhs <= 0) return;
    if (trans == 'N') {
        if (!ipiv.null()) b_laswp(nrhs, B, ldb, 0, n - 1, ipiv, poff, 1);
        b_trsm_left(false, 'N', true, n, nrhs, A, lda, B, ldb);
        b_trsm_left(true, 'N', false, n, nrhs, A, lda, B, ldb);
    } else {
        b_trsm_left(true, trans, false, n, nrhs, A, lda, B, ldb);
        b_trsm_left(false, trans, true, n, nrhs, A, lda, B, ldb);
        if (!ipiv.null())
            for (i64 c = TID; c < nrhs; c += NT)
                for (i64 i = n - 1; i >= 0; i--) {
                    i64 p = ipiv.get(i) - 1 - poff;
                    if (p != i) swapv(B[i + c * ldb], B[p + c * ldb]);
                }
        __syncthreads();
    }
}

// Solves A X = B with the Cholesky factorization of potf2.
template <class T> __device__ void b_potrs(bool upper, i64 n, i64 nrhs, const T *A, i64 lda, T *B, i64 ldb) {
    if (upper) {
        b_trsm_left(true, 'C', false, n, nrhs, A, lda, B, ldb);
        b_trsm_left(true, 'N', false, n, nrhs, A, lda, B, ldb);
    } else {
        b_trsm_left(false, 'N', false, n, nrhs, A, lda, B, ldb);
        b_trsm_left(false, 'C', false, n, nrhs, A, lda, B, ldb);
    }
}

// The first zero on the diagonal of A (1-based), or 0.
template <class T> __device__ i64 b_first_zero_diag(i64 n, const T *A, i64 lda) {
    i64 f = n;
    for (i64 i = TID; i < n; i += NT)
        if (A[i + i * lda] == zero<T>() && i < f) f = i;
    __shared__ i64 s[NT];
    __syncthreads();
    s[TID] = f;
    __syncthreads();
    for (int h = NT / 2; h > 0; h >>= 1) {
        if (TID < h && s[TID + h] < s[TID]) s[TID] = s[TID + h];
        __syncthreads();
    }
    i64 r = s[0];
    __syncthreads();
    return r == n ? 0 : r + 1;
}

// Inverts the triangular A in place (as LAPACK's trti2); work: n elements. Returns info (a zero diagonal element,
// A then unchanged).
template <class T> __device__ i64 b_trtri(bool upper, bool unit, i64 n, T *A, i64 lda, T *work) {
    if (!unit) {
        i64 info = b_first_zero_diag(n, A, lda);
        if (info) return info;
    }
    for (i64 s = 0; s < n; s++) {
        i64 j = upper ? s : n - 1 - s;
        T ajj;
        if (!unit) {
            T inv = one<T>() / A[j + j * lda];
            __syncthreads();
            if (TID == 0) A[j + j * lda] = inv;
            ajj = -inv;
        } else {
            ajj = -one<T>();
        }
        __syncthreads();
        // x := T x with T the inverted part beside column j, then x := ajj x
        i64 lo = upper ? 0 : j + 1, hi = upper ? j : n;
        for (i64 i = lo + TID; i < hi; i += NT) {
            T acc = zero<T>();
            i64 k0 = upper ? i : lo, k1 = upper ? hi : i + 1;
            for (i64 k = k0; k < k1; k++) acc += (k == i && unit ? one<T>() : A[i + k * lda]) * A[k + j * lda];
            work[i] = acc;
        }
        __syncthreads();
        for (i64 i = lo + TID; i < hi; i += NT) A[i + j * lda] = work[i] * ajj;
        __syncthreads();
    }
    return 0;
}

// U U^H (upper) or L^H L into the triangle of A; work: n * n elements.
template <class T> __device__ void b_lauum(bool upper, i64 n, T *A, i64 lda, T *work) {
    for (i64 e = TID; e < n * n; e += NT) {
        i64 i = e % n, j = e / n;
        if (upper ? i > j : i < j) continue;
        T s = zero<T>();
        if (upper)
            for (i64 k = j; k < n; k++) s += A[i + k * lda] * conj(A[j + k * lda]);
        else
            for (i64 k = i; k < n; k++) s += conj(A[k + i * lda]) * A[k + j * lda];
        work[e] = s;
    }
    __syncthreads();
    for (i64 e = TID; e < n * n; e += NT) {
        i64 i = e % n, j = e / n;
        if (upper ? i > j : i < j) continue;
        A[i + j * lda] = i == j ? mk<T>(re(work[e])) : work[e];
    }
    __syncthreads();
}

// ---------------------------------------------------------------------------------------------------------------
// Householder factorizations (LAPACK's geqr2, gelq2, geql2, gerq2) and their Q (org2r, orgl2, org2l) and
// products (orm2r, orml2, orm2l). work: max(m, n) elements.

#define A_(i, j) A[(i) + (j) * lda]

template <class T> __device__ void b_geqr2(i64 m, i64 n, T *A, i64 lda, T *tau, T *work) {
    i64 k = m < n ? m : n;
    for (i64 i = 0; i < k; i++) {
        b_larfg(m - i, &A_(i, i), &A_(i + 1 < m ? i + 1 : m - 1, i), 1, &tau[i]);
        if (i < n - 1) {
            T aii = A_(i, i);
            b_put(&A_(i, i), one<T>());
            b_larf(true, m - i, n - i - 1, &A_(i, i), 1, conj(tau[i]), &A_(i, i + 1), lda, work);
            b_put(&A_(i, i), aii);
        }
    }
}

template <class T> __device__ void b_gelq2(i64 m, i64 n, T *A, i64 lda, T *tau, T *work) {
    i64 k = m < n ? m : n;
    for (i64 i = 0; i < k; i++) {
        b_lacgv(n - i, &A_(i, i), lda);
        b_larfg(n - i, &A_(i, i), &A_(i, i + 1 < n ? i + 1 : n - 1), lda, &tau[i]);
        if (i < m - 1) {
            T aii = A_(i, i);
            b_put(&A_(i, i), one<T>());
            b_larf(false, m - i - 1, n - i, &A_(i, i), lda, tau[i], &A_(i + 1, i), lda, work);
            b_put(&A_(i, i), aii);
        }
        b_lacgv(n - i, &A_(i, i), lda);
    }
}

template <class T> __device__ void b_geql2(i64 m, i64 n, T *A, i64 lda, T *tau, T *work) {
    i64 k = m < n ? m : n;
    for (i64 i = k - 1; i >= 0; i--) {
        i64 ii = m - k + i, jj = n - k + i;
        b_larfg(ii + 1, &A_(ii, jj), &A_(0, jj), 1, &tau[i]);
        T aii = A_(ii, jj);
        b_put(&A_(ii, jj), one<T>());
        b_larf(true, ii + 1, jj, &A_(0, jj), 1, conj(tau[i]), A, lda, work);
        b_put(&A_(ii, jj), aii);
    }
}

template <class T> __device__ void b_gerq2(i64 m, i64 n, T *A, i64 lda, T *tau, T *work) {
    i64 k = m < n ? m : n;
    for (i64 i = k - 1; i >= 0; i--) {
        i64 ii = m - k + i, jj = n - k + i;
        b_lacgv(jj + 1, &A_(ii, 0), lda);
        b_larfg(jj + 1, &A_(ii, jj), &A_(ii, 0), lda, &tau[i]);
        T aii = A_(ii, jj);
        b_put(&A_(ii, jj), one<T>());
        b_larf(false, ii, jj + 1, &A_(ii, 0), lda, tau[i], A, lda, work);
        b_put(&A_(ii, jj), aii);
        b_lacgv(jj, &A_(ii, 0), lda);
    }
}

template <class T> __device__ void b_org2r(i64 m, i64 n, i64 k, T *A, i64 lda, const T *tau, T *work) {
    for (i64 e = TID; e < m * (n - k); e += NT) {
        i64 l = e % m, j = k + e / m;
        A_(l, j) = l == j ? one<T>() : zero<T>();
    }
    __syncthreads();
    for (i64 i = k - 1; i >= 0; i--) {
        T t = tau[i];
        if (i < n - 1) {
            b_put(&A_(i, i), one<T>());
            b_larf(true, m - i, n - i - 1, &A_(i, i), 1, t, &A_(i, i + 1), lda, work);
        }
        for (i64 l = TID; l < m; l += NT) {
            if (l < i)
                A_(l, i) = zero<T>();
            else if (l == i)
                A_(l, i) = one<T>() - t;
            else
                A_(l, i) = -t * A_(l, i);
        }
        __syncthreads();
    }
}

template <class T> __device__ void b_orgl2(i64 m, i64 n, i64 k, T *A, i64 lda, const T *tau, T *work) {
    if (k < m)
        for (i64 e = TID; e < (m - k) * n; e += NT) {
            i64 l = k + e % (m - k), j = e / (m - k);
            A_(l, j) = l == j ? one<T>() : zero<T>();
        }
    __syncthreads();
    for (i64 i = k - 1; i >= 0; i--) {
        T t = tau[i];
        if (i < n - 1) {
            b_lacgv(n - i - 1, &A_(i, i + 1), lda);
            if (i < m - 1) {
                b_put(&A_(i, i), one<T>());
                b_larf(false, m - i - 1, n - i, &A_(i, i), lda, conj(t), &A_(i + 1, i), lda, work);
            }
            b_scal(n - i - 1, -t, &A_(i, i + 1), lda);
            b_lacgv(n - i - 1, &A_(i, i + 1), lda);
        }
        for (i64 l = TID; l <= i; l += NT) A_(i, l) = l == i ? one<T>() - conj(t) : zero<T>();
        __syncthreads();
    }
}

template <class T> __device__ void b_org2l(i64 m, i64 n, i64 k, T *A, i64 lda, const T *tau, T *work) {
    for (i64 e = TID; e < m * (n - k); e += NT) {
        i64 l = e % m, j = e / m;
        A_(l, j) = l == m - n + j ? one<T>() : zero<T>();
    }
    __syncthreads();
    for (i64 i = 0; i < k; i++) {
        i64 ii = n - k + i, r = m - n + ii;
        T t = tau[i];
        b_put(&A_(r, ii), one<T>());
        b_larf(true, r + 1, ii, &A_(0, ii), 1, t, A, lda, work);
        for (i64 l = TID; l < m; l += NT) {
            if (l < r)
                A_(l, ii) = -t * A_(l, ii);
            else if (l == r)
                A_(l, ii) = one<T>() - t;
            else
                A_(l, ii) = zero<T>();
        }
        __syncthreads();
    }
}

// C := op(Q) C (left) or C op(Q), Q = H(0) ... H(k-1) of geqr2's reflectors in A.
template <class T>
__device__ void b_orm2r(bool left, char trans, i64 m, i64 n, i64 k, T *A, i64 lda, const T *tau, T *C, i64 ldc,
                        T *work) {
    bool notran = trans == 'N';
    bool fwd = (left && !notran) || (!left && notran);
    for (i64 s = 0; s < k; s++) {
        i64 i = fwd ? s : k - 1 - s;
        i64 mi = left ? m - i : m, ni = left ? n : n - i, ic = left ? i : 0, jc = left ? 0 : i;
        T t = notran ? tau[i] : conj(tau[i]);
        T aii = A_(i, i);
        b_put(&A_(i, i), one<T>());
        b_larf(left, mi, ni, &A_(i, i), 1, t, &C[ic + jc * ldc], ldc, work);
        b_put(&A_(i, i), aii);
    }
}

// C := op(Q) C or C op(Q), Q = H(k-1)^H ... H(0)^H of gelq2's reflectors in A.
template <class T>
__device__ void b_orml2(bool left, char trans, i64 m, i64 n, i64 k, T *A, i64 lda, const T *tau, T *C, i64 ldc,
                        T *work) {
    bool notran = trans == 'N';
    i64 nq = left ? m : n;
    bool fwd = (left && notran) || (!left && !notran);
    for (i64 s = 0; s < k; s++) {
        i64 i = fwd ? s : k - 1 - s;
        i64 mi = left ? m - i : m, ni = left ? n : n - i, ic = left ? i : 0, jc = left ? 0 : i;
        T t = notran ? conj(tau[i]) : tau[i];
        if (i < nq - 1) b_lacgv(nq - i - 1, &A_(i, i + 1), lda);
        T aii = A_(i, i);
        b_put(&A_(i, i), one<T>());
        b_larf(left, mi, ni, &A_(i, i), lda, t, &C[ic + jc * ldc], ldc, work);
        b_put(&A_(i, i), aii);
        if (i < nq - 1) b_lacgv(nq - i - 1, &A_(i, i + 1), lda);
    }
}

// C := op(Q) C or C op(Q), Q = H(k-1) ... H(0) of geql2's reflectors in A.
template <class T>
__device__ void b_orm2l(bool left, char trans, i64 m, i64 n, i64 k, T *A, i64 lda, const T *tau, T *C, i64 ldc,
                        T *work) {
    bool notran = trans == 'N';
    i64 nq = left ? m : n;
    bool fwd = (left && notran) || (!left && !notran);
    for (i64 s = 0; s < k; s++) {
        i64 i = fwd ? s : k - 1 - s;
        i64 mi = left ? m - k + i + 1 : m, ni = left ? n : n - k + i + 1;
        T t = notran ? tau[i] : conj(tau[i]);
        i64 r = nq - k + i;
        T aii = A_(r, i);
        b_put(&A_(r, i), one<T>());
        b_larf(left, mi, ni, &A_(0, i), 1, t, C, ldc, work);
        b_put(&A_(r, i), aii);
    }
}

// Q or P^H of gebrd (LAPACK's orgbr): column-wise (Q) or row-wise (P^H).
template <class T> __device__ void b_orgbr(bool colwise, i64 m, i64 n, i64 k, T *A, i64 lda, const T *tau, T *work) {
    if (colwise) {
        if (m >= k) {
            b_org2r(m, n, k, A, lda, tau, work);
            return;
        }
        // shift the vectors one column right; first row and column of Q are the unit's
        for (i64 i = TID; i < m; i += NT) {
            for (i64 j = i - 1; j >= 1; j--) A_(i, j) = A_(i, j - 1);
            A_(i, 0) = i == 0 ? one<T>() : zero<T>();
        }
        __syncthreads();
        for (i64 j = 1 + TID; j < m; j += NT) A_(0, j) = zero<T>();
        __syncthreads();
        if (m > 1) b_org2r(m - 1, m - 1, m - 1, &A_(1, 1), lda, tau, work);
    } else {
        if (k < n) {
            b_orgl2(m, n, k, A, lda, tau, work);
            return;
        }
        for (i64 j = TID; j < n; j += NT) {
            for (i64 i = j - 1; i >= 1; i--) A_(i, j) = A_(i - 1, j);
            A_(0, j) = j == 0 ? one<T>() : zero<T>();
        }
        __syncthreads();
        for (i64 i = 1 + TID; i < n; i += NT) A_(i, 0) = zero<T>();
        __syncthreads();
        if (n > 1) b_orgl2(n - 1, n - 1, n - 1, &A_(1, 1), lda, tau, work);
    }
}

// Q of sytrd (LAPACK's orgtr).
template <class T> __device__ void b_orgtr(bool upper, i64 n, T *A, i64 lda, const T *tau, T *work) {
    if (n <= 0) return;
    if (upper) {
        for (i64 i = TID; i < n - 1; i += NT)
            for (i64 j = i + 1; j < n - 1; j++) A_(i, j) = A_(i, j + 1);
        __syncthreads();
        for (i64 j = TID; j < n; j += NT) {
            A_(n - 1, j) = j == n - 1 ? one<T>() : zero<T>();
            A_(j, n - 1) = j == n - 1 ? one<T>() : zero<T>();
        }
        __syncthreads();
        b_org2l(n - 1, n - 1, n - 1, A, lda, tau, work);
    } else {
        for (i64 i = TID; i < n; i += NT) {
            for (i64 j = i - 1; j >= 1; j--) A_(i, j) = A_(i, j - 1);
            A_(i, 0) = i == 0 ? one<T>() : zero<T>();
        }
        __syncthreads();
        for (i64 j = 1 + TID; j < n; j += NT) A_(0, j) = zero<T>();
        __syncthreads();
        if (n > 1) b_org2r(n - 1, n - 1, n - 1, &A_(1, 1), lda, tau, work);
    }
}

// C := op(Q) C, C op(Q), op(P) C or C op(P) with Q or P of gebrd (LAPACK's ormbr).
template <class T>
__device__ void b_ormbr(bool colwise, bool left, char trans, i64 m, i64 n, i64 k, T *A, i64 lda, const T *tau, T *C,
                        i64 ldc, T *work) {
    i64 nq = left ? m : n;
    i64 mi = left ? m - 1 : m, ni = left ? n : n - 1, i1 = left ? 1 : 0, i2 = left ? 0 : 1;
    if (colwise) {
        if (nq >= k)
            b_orm2r(left, trans, m, n, k, A, lda, tau, C, ldc, work);
        else if (nq > 1)
            b_orm2r(left, trans, mi, ni, nq - 1, &A_(1, 0), lda, tau, &C[i1 + i2 * ldc], ldc, work);
    } else {
        char transt = trans == 'N' ? 'C' : 'N';
        if (nq > k)
            b_orml2(left, transt, m, n, k, A, lda, tau, C, ldc, work);
        else if (nq > 1)
            b_orml2(left, transt, mi, ni, nq - 1, &A_(0, 1), lda, tau, &C[i1 + i2 * ldc], ldc, work);
    }
}

// C := op(Q) C or C op(Q) with Q of sytrd (LAPACK's ormtr).
template <class T>
__device__ void b_ormtr(bool left, bool upper, char trans, i64 m, i64 n, T *A, i64 lda, const T *tau, T *C, i64 ldc,
                        T *work) {
    i64 nq = left ? m : n;
    if (nq <= 1) return;
    i64 mi = left ? m - 1 : m, ni = left ? n : n - 1;
    if (upper) {
        b_orm2l(left, trans, mi, ni, nq - 1, &A_(0, 1), lda, tau, C, ldc, work);
    } else {
        i64 i1 = left ? 1 : 0, i2 = left ? 0 : 1;
        b_orm2r(left, trans, mi, ni, nq - 1, &A_(1, 0), lda, tau, &C[i1 + i2 * ldc], ldc, work);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Reductions to condensed forms: bidiagonal (gebd2), tridiagonal (sytd2 / hetd2), and the generalized
// eigenproblem's standard form (sygs2 / hegs2).

template <class T, class R>
__device__ void b_gebd2(i64 m, i64 n, T *A, i64 lda, R *D, R *E, T *tauq, T *taup, T *work) {
    if (m >= n) {
        for (i64 i = 0; i < n; i++) {
            b_larfg(m - i, &A_(i, i), &A_(i + 1 < m ? i + 1 : m - 1, i), 1, &tauq[i]);
            R d = re(A_(i, i));
            if (TID == 0) D[i] = d;
            b_put(&A_(i, i), one<T>());
            if (i < n - 1) b_larf(true, m - i, n - i - 1, &A_(i, i), 1, conj(tauq[i]), &A_(i, i + 1), lda, work);
            b_put(&A_(i, i), mk<T>(d));
            if (i < n - 1) {
                b_lacgv(n - i - 1, &A_(i, i + 1), lda);
                b_larfg(n - i - 1, &A_(i, i + 1), &A_(i, i + 2 < n ? i + 2 : n - 1), lda, &taup[i]);
                R e = re(A_(i, i + 1));
                if (TID == 0) E[i] = e;
                b_put(&A_(i, i + 1), one<T>());
                b_larf(false, m - i - 1, n - i - 1, &A_(i, i + 1), lda, taup[i], &A_(i + 1, i + 1), lda, work);
                b_lacgv(n - i - 1, &A_(i, i + 1), lda);
                b_put(&A_(i, i + 1), mk<T>(e));
            } else {
                b_put(&taup[i], zero<T>());
            }
        }
    } else {
        for (i64 i = 0; i < m; i++) {
            b_lacgv(n - i, &A_(i, i), lda);
            b_larfg(n - i, &A_(i, i), &A_(i, i + 1 < n ? i + 1 : n - 1), lda, &taup[i]);
            R d = re(A_(i, i));
            if (TID == 0) D[i] = d;
            b_put(&A_(i, i), one<T>());
            if (i < m - 1) b_larf(false, m - i - 1, n - i, &A_(i, i), lda, taup[i], &A_(i + 1, i), lda, work);
            b_lacgv(n - i, &A_(i, i), lda);
            b_put(&A_(i, i), mk<T>(d));
            if (i < m - 1) {
                b_larfg(m - i - 1, &A_(i + 1, i), &A_(i + 2 < m ? i + 2 : m - 1, i), 1, &tauq[i]);
                R e = re(A_(i + 1, i));
                if (TID == 0) E[i] = e;
                b_put(&A_(i + 1, i), one<T>());
                b_larf(true, m - i - 1, n - i - 1, &A_(i + 1, i), 1, conj(tauq[i]), &A_(i + 1, i + 1), lda, work);
                b_put(&A_(i + 1, i), mk<T>(e));
            } else {
                b_put(&tauq[i], zero<T>());
            }
        }
    }
}

// work: 2 n elements.
template <class T, class R> __device__ void b_sytd2(bool upper, i64 n, T *A, i64 lda, R *D, R *E, T *tau, T *work) {
    if (n <= 0) return;
    T *x = work;
    if (upper) {
        b_put(&A_(n - 1, n - 1), mk<T>(re(A_(n - 1, n - 1))));
        for (i64 i = n - 2; i >= 0; i--) {
            __shared__ alignas(16) char raw[sizeof(T)];
            T &taui = *(T *)raw;
            b_larfg(i + 1, &A_(i, i + 1), &A_(0, i + 1), 1, &taui);
            T t = taui;
            R e = re(A_(i, i + 1));
            if (TID == 0) E[i] = e;
            if (t != zero<T>()) {
                b_put(&A_(i, i + 1), one<T>());
                b_hemv(true, i + 1, t, A, lda, &A_(0, i + 1), 1, zero<T>(), x, 1);
                T alpha = mk<T>(-0.5) * t * b_dotc(i + 1, x, 1, &A_(0, i + 1), 1);
                b_axpy(i + 1, alpha, &A_(0, i + 1), 1, x, 1);
                b_her2(true, i + 1, -one<T>(), &A_(0, i + 1), 1, x, 1, A, lda);
                b_put(&A_(i, i + 1), mk<T>(e));
            } else {
                b_put(&A_(i, i), mk<T>(re(A_(i, i))));
            }
            if (TID == 0) {
                D[i + 1] = re(A_(i + 1, i + 1));
                tau[i] = t;
            }
            __syncthreads();
        }
        if (TID == 0) D[0] = re(A_(0, 0));
    } else {
        b_put(&A_(0, 0), mk<T>(re(A_(0, 0))));
        for (i64 i = 0; i < n - 1; i++) {
            __shared__ alignas(16) char raw[sizeof(T)];
            T &taui = *(T *)raw;
            b_larfg(n - i - 1, &A_(i + 1, i), &A_(i + 2 < n ? i + 2 : n - 1, i), 1, &taui);
            T t = taui;
            R e = re(A_(i + 1, i));
            if (TID == 0) E[i] = e;
            if (t != zero<T>()) {
                b_put(&A_(i + 1, i), one<T>());
                b_hemv(false, n - i - 1, t, &A_(i + 1, i + 1), lda, &A_(i + 1, i), 1, zero<T>(), x, 1);
                T alpha = mk<T>(-0.5) * t * b_dotc(n - i - 1, x, 1, &A_(i + 1, i), 1);
                b_axpy(n - i - 1, alpha, &A_(i + 1, i), 1, x, 1);
                b_her2(false, n - i - 1, -one<T>(), &A_(i + 1, i), 1, x, 1, &A_(i + 1, i + 1), lda);
                b_put(&A_(i + 1, i), mk<T>(e));
            } else {
                b_put(&A_(i + 1, i + 1), mk<T>(re(A_(i + 1, i + 1))));
            }
            if (TID == 0) {
                D[i] = re(A_(i, i));
                tau[i] = t;
            }
            __syncthreads();
        }
        if (TID == 0) D[n - 1] = re(A_(n - 1, n - 1));
    }
    __syncthreads();
}

#define B_(i, j) B[(i) + (j) * ldb]

// work: n elements.
template <class T> __device__ void b_sygs2(int itype, bool upper, i64 n, T *A, i64 lda, const T *Bc, i64 ldb, T *work) {
    typedef typename tr<T>::R R;
    T *B = (T *)Bc; // conjugated in place and back, as LAPACK does
    if (itype == 1) {
        for (i64 k = 0; k < n; k++) {
            R bkk = re(B_(k, k));
            R akk = re(A_(k, k)) / (bkk * bkk);
            b_put(&A_(k, k), mk<T>(akk));
            if (k < n - 1) {
                i64 r = n - k - 1;
                T ct = mk<T>(-0.5 * akk);
                if (upper) {
                    b_scal(r, mk<T>(1 / bkk), &A_(k, k + 1), lda);
                    b_lacgv(r, &A_(k, k + 1), lda);
                    b_lacgv(r, &B_(k, k + 1), ldb);
                    b_axpy(r, ct, &B_(k, k + 1), ldb, &A_(k, k + 1), lda);
                    b_her2(true, r, -one<T>(), &A_(k, k + 1), lda, &B_(k, k + 1), ldb, &A_(k + 1, k + 1), lda);
                    b_axpy(r, ct, &B_(k, k + 1), ldb, &A_(k, k + 1), lda);
                    b_lacgv(r, &B_(k, k + 1), ldb);
                    b_trsv(true, 'C', false, r, &B_(k + 1, k + 1), ldb, &A_(k, k + 1), lda);
                    b_lacgv(r, &A_(k, k + 1), lda);
                } else {
                    b_scal(r, mk<T>(1 / bkk), &A_(k + 1, k), 1);
                    b_axpy(r, ct, &B_(k + 1, k), 1, &A_(k + 1, k), 1);
                    b_her2(false, r, -one<T>(), &A_(k + 1, k), 1, &B_(k + 1, k), 1, &A_(k + 1, k + 1), lda);
                    b_axpy(r, ct, &B_(k + 1, k), 1, &A_(k + 1, k), 1);
                    b_trsv(false, 'N', false, r, &B_(k + 1, k + 1), ldb, &A_(k + 1, k), 1);
                }
            }
        }
    } else {
        for (i64 k = 0; k < n; k++) {
            R akk = re(A_(k, k)), bkk = re(B_(k, k));
            T ct = mk<T>(0.5 * akk);
            if (upper) {
                b_trmv(true, 'N', false, k, B, ldb, &A_(0, k), 1, work);
                b_axpy(k, ct, &B_(0, k), 1, &A_(0, k), 1);
                b_her2(true, k, one<T>(), &A_(0, k), 1, &B_(0, k), 1, A, lda);
                b_axpy(k, ct, &B_(0, k), 1, &A_(0, k), 1);
                b_scal(k, mk<T>(bkk), &A_(0, k), 1);
            } else {
                b_lacgv(k, &A_(k, 0), lda);
                b_trmv(false, 'C', false, k, B, ldb, &A_(k, 0), lda, work);
                b_lacgv(k, &B_(k, 0), ldb);
                b_axpy(k, ct, &B_(k, 0), ldb, &A_(k, 0), lda);
                b_her2(false, k, one<T>(), &A_(k, 0), lda, &B_(k, 0), ldb, A, lda);
                b_axpy(k, ct, &B_(k, 0), ldb, &A_(k, 0), lda);
                b_lacgv(k, &B_(k, 0), ldb);
                b_scal(k, mk<T>(bkk), &A_(k, 0), lda);
                b_lacgv(k, &A_(k, 0), lda);
            }
            b_put(&A_(k, k), mk<T>(akk * bkk * bkk));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Bunch-Kaufman factorization of a symmetric (not Hermitian) matrix, LAPACK's sytf2. work: 2 n elements.

template <class T> __device__ i64 b_sytf2(bool upper, i64 n, T *A, i64 lda, Ints ipiv, T *work) {
    typedef typename tr<T>::R R;
    const R alpha = (1 + sqrt(17.0)) / 8;
    i64 info = 0;
    T *w1 = work, *w2 = work + n;
    if (upper) {
        i64 k = n - 1;
        while (k >= 0) {
            i64 kstep = 1, kp;
            R absakk = abs1(A_(k, k)), colmax = 0;
            i64 imax = 0;
            if (k > 0) {
                imax = b_iamax(k, &A_(0, k), 1);
                colmax = abs1(A_(imax, k));
            }
            if ((absakk > colmax ? absakk : colmax) == 0 || absakk != absakk) {
                if (info == 0) info = k + 1;
                kp = k;
            } else {
                if (absakk >= alpha * colmax) {
                    kp = k;
                } else {
                    i64 jmax = imax + 1 + b_iamax(k - imax, &A_(imax, imax + 1), lda);
                    R rowmax = abs1(A_(imax, jmax));
                    if (imax > 0) {
                        jmax = b_iamax(imax, &A_(0, imax), 1);
                        R v = abs1(A_(jmax, imax));
                        rowmax = rowmax > v ? rowmax : v;
                    }
                    if (absakk >= alpha * colmax * (colmax / rowmax))
                        kp = k;
                    else if (abs1(A_(imax, imax)) >= alpha * rowmax)
                        kp = imax;
                    else
                        kp = imax, kstep = 2;
                }
                i64 kk = k - kstep + 1;
                if (kp != kk) {
                    b_swap(kp, &A_(0, kk), 1, &A_(0, kp), 1);
                    b_swap(kk - kp - 1, &A_(kp + 1, kk), 1, &A_(kp, kp + 1), lda);
                    if (TID == 0) {
                        swapv(A_(kk, kk), A_(kp, kp));
                        if (kstep == 2) swapv(A_(k - 1, k), A_(kp, k));
                    }
                    __syncthreads();
                }
                if (kstep == 1) {
                    T r1 = one<T>() / A_(k, k);
                    b_syr(true, k, -r1, &A_(0, k), 1, A, lda);
                    b_scal(k, r1, &A_(0, k), 1);
                } else if (k > 1) {
                    T d12 = A_(k - 1, k);
                    T d22 = A_(k - 1, k - 1) / d12;
                    T d11 = A_(k, k) / d12;
                    T t = one<T>() / (d11 * d22 - one<T>());
                    d12 = t / d12;
                    for (i64 j = TID; j < k - 1; j += NT) {
                        w2[j] = d12 * (d11 * A_(j, k - 1) - A_(j, k)); // wkm1
                        w1[j] = d12 * (d22 * A_(j, k) - A_(j, k - 1)); // wk
                    }
                    __syncthreads();
                    for (i64 e = TID; e < (k - 1) * (k - 1); e += NT) {
                        i64 i = e % (k - 1), j = e / (k - 1);
                        if (i <= j) A_(i, j) -= A_(i, k) * w1[j] + A_(i, k - 1) * w2[j];
                    }
                    __syncthreads();
                    for (i64 j = TID; j < k - 1; j += NT) {
                        A_(j, k) = w1[j];
                        A_(j, k - 1) = w2[j];
                    }
                    __syncthreads();
                }
            }
            if (TID == 0) {
                if (kstep == 1) {
                    ipiv.set(k, kp + 1);
                } else {
                    ipiv.set(k, -(kp + 1));
                    ipiv.set(k - 1, -(kp + 1));
                }
            }
            __syncthreads();
            k -= kstep;
        }
    } else {
        i64 k = 0;
        while (k < n) {
            i64 kstep = 1, kp;
            R absakk = abs1(A_(k, k)), colmax = 0;
            i64 imax = k;
            if (k < n - 1) {
                imax = k + 1 + b_iamax(n - k - 1, &A_(k + 1, k), 1);
                colmax = abs1(A_(imax, k));
            }
            if ((absakk > colmax ? absakk : colmax) == 0 || absakk != absakk) {
                if (info == 0) info = k + 1;
                kp = k;
            } else {
                if (absakk >= alpha * colmax) {
                    kp = k;
                } else {
                    i64 jmax = k + b_iamax(imax - k, &A_(imax, k), lda);
                    R rowmax = abs1(A_(imax, jmax));
                    if (imax < n - 1) {
                        jmax = imax + 1 + b_iamax(n - imax - 1, &A_(imax + 1, imax), 1);
                        R v = abs1(A_(jmax, imax));
                        rowmax = rowmax > v ? rowmax : v;
                    }
                    if (absakk >= alpha * colmax * (colmax / rowmax))
                        kp = k;
                    else if (abs1(A_(imax, imax)) >= alpha * rowmax)
                        kp = imax;
                    else
                        kp = imax, kstep = 2;
                }
                i64 kk = k + kstep - 1;
                if (kp != kk) {
                    if (kp < n - 1) b_swap(n - kp - 1, &A_(kp + 1, kk), 1, &A_(kp + 1, kp), 1);
                    b_swap(kp - kk - 1, &A_(kk + 1, kk), 1, &A_(kp, kk + 1), lda);
                    if (TID == 0) {
                        swapv(A_(kk, kk), A_(kp, kp));
                        if (kstep == 2) swapv(A_(k + 1, k), A_(kp, k));
                    }
                    __syncthreads();
                }
                if (kstep == 1) {
                    if (k < n - 1) {
                        T d11 = one<T>() / A_(k, k);
                        b_syr(false, n - k - 1, -d11, &A_(k + 1, k), 1, &A_(k + 1, k + 1), lda);
                        b_scal(n - k - 1, d11, &A_(k + 1, k), 1);
                    }
                } else if (k < n - 2) {
                    T d21 = A_(k + 1, k);
                    T d11 = A_(k + 1, k + 1) / d21;
                    T d22 = A_(k, k) / d21;
                    T t = one<T>() / (d11 * d22 - one<T>());
                    d21 = t / d21;
                    for (i64 j = k + 2 + TID; j < n; j += NT) {
                        w1[j] = d21 * (d11 * A_(j, k) - A_(j, k + 1));     // wk
                        w2[j] = d21 * (d22 * A_(j, k + 1) - A_(j, k));     // wkp1
                    }
                    __syncthreads();
                    i64 r = n - k - 2;
                    for (i64 e = TID; e < r * r; e += NT) {
                        i64 i = k + 2 + e % r, j = k + 2 + e / r;
                        if (i >= j) A_(i, j) -= A_(i, k) * w1[j] + A_(i, k + 1) * w2[j];
                    }
                    __syncthreads();
                    for (i64 j = k + 2 + TID; j < n; j += NT) {
                        A_(j, k) = w1[j];
                        A_(j, k + 1) = w2[j];
                    }
                    __syncthreads();
                }
            }
            if (TID == 0) {
                if (kstep == 1) {
                    ipiv.set(k, kp + 1);
                } else {
                    ipiv.set(k, -(kp + 1));
                    ipiv.set(k + 1, -(kp + 1));
                }
            }
            __syncthreads();
            k += kstep;
        }
    }
    return info;
}

#undef B_
#undef A_
