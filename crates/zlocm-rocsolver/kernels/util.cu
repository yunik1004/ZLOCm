// Small kernels the routines compose with NVIDIA's: integer array conversion, identity and copies of matrices.
#include "lapack.cuh"

// dst[i] = src[i] + add for i < n, each a 32- or 64-bit integer array (n = 1: one value per problem).
extern "C" __global__ void __launch_bounds__(NT) ints_copy(i64 n, Buf src, Buf dst, i64 add, i64 batch) {
    BATCH {
        Ints s = iptr(src, bj), d = iptr(dst, bj);
        for (i64 i = TID; i < n; i += NT) d.set(i, s.get(i) + add);
    }
}

// dst[i] = i + 1 for i < n (the pivots of no interchange).
extern "C" __global__ void __launch_bounds__(NT) ints_iota(i64 n, Buf dst, i64 batch) {
    BATCH {
        Ints d = iptr(dst, bj);
        for (i64 i = TID; i < n; i += NT) d.set(i, i + 1);
    }
}

// The m x n identity in A.
template <class T> __device__ void set_ident(i64 m, i64 n, Buf A, i64 lda, i64 batch) {
    BATCH {
        T *a = ptr<T>(A, bj);
        for (i64 e = TID; e < m * n; e += NT) a[e % m + (e / m) * lda] = e % m == e / m ? one<T>() : zero<T>();
    }
}
INST(set_ident, (i64 m, i64 n, Buf A, i64 lda, i64 batch), (m, n, A, lda, batch))

// B := op(A), B m x n: op 0 A, 1 A^T, 2 A^H; only the problems whose `when` integer is not 0 when `when` is given.
template <class T> __device__ void lacpy(i64 m, i64 n, Buf A, i64 lda, Buf B, i64 ldb, int op, Buf when, i64 batch) {
    BATCH {
        if (when.p && iptr(when, bj).get(0) == 0) continue;
        const T *a = ptr<T>(A, bj);
        T *b = ptr<T>(B, bj);
        for (i64 e = TID; e < m * n; e += NT) {
            i64 i = e % m, j = e / m;
            b[i + j * ldb] = op == 0 ? a[i + j * lda] : op == 1 ? a[j + i * lda] : conj(a[j + i * lda]);
        }
    }
}
INST(lacpy, (i64 m, i64 n, Buf A, i64 lda, Buf B, i64 ldb, int op, Buf when, i64 batch),
     (m, n, A, lda, B, ldb, op, when, batch))

// info := the first zero on the diagonal of the n x n A (1-based), or 0.
template <class T> __device__ void zero_diag(i64 n, Buf A, i64 lda, Buf info, i64 batch) {
    BATCH {
        i64 r = b_first_zero_diag(n, ptr<T>(A, bj), lda);
        if (TID == 0) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST(zero_diag, (i64 n, Buf A, i64 lda, Buf info, i64 batch), (n, A, lda, info, batch))

// The first k diagonal elements of the triangular factor R in A, real parts into d (real type).
template <class T> __device__ void real_diag(i64 k, Buf A, i64 lda, Buf d, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        const T *a = ptr<T>(A, bj);
        R *o = ptr<R>(d, bj);
        for (i64 i = TID; i < k; i += NT) o[i] = re(a[i + i * lda]);
    }
}
INST(real_diag, (i64 k, Buf A, i64 lda, Buf d, i64 batch), (k, A, lda, d, batch))

// Fills n elements of x (real type when real != 0) with 0.
template <class T> __device__ void zero_fill(i64 n, Buf x, int real, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        if (real) {
            R *p = ptr<R>(x, bj);
            for (i64 i = TID; i < n; i += NT) p[i] = 0;
        } else {
            T *p = ptr<T>(x, bj);
            for (i64 i = TID; i < n; i += NT) p[i] = zero<T>();
        }
    }
}
INST(zero_fill, (i64 n, Buf x, int real, i64 batch), (n, x, real, batch))

// dst[i] = value for i < n.
extern "C" __global__ void __launch_bounds__(NT) ints_set(i64 n, Buf dst, i64 value, i64 batch) {
    BATCH {
        Ints d = iptr(dst, bj);
        for (i64 i = TID; i < n; i += NT) d.set(i, value);
    }
}

// B := op(A)^-1 B for the triangular n x n A (trans 'N', 'T' or 'C').
template <class T>
__device__ void trsm(int upper, int trans, int unit, i64 n, i64 nrhs, Buf A, i64 lda, Buf B, i64 ldb, i64 batch) {
    BATCH b_trsm_left<T>(upper, (char)trans, unit, n, nrhs, ptr<T>(A, bj), lda, ptr<T>(B, bj), ldb);
}
INST(trsm, (int upper, int trans, int unit, i64 n, i64 nrhs, Buf A, i64 lda, Buf B, i64 ldb, i64 batch),
     (upper, trans, unit, n, nrhs, A, lda, B, ldb, batch))

// LAPACK's gels for a full-rank A: the least squares solution of op(A) X = B (m >= n for 'N', or the minimum norm
// solution otherwise) into B. A rank-deficient A (a zero on the triangular factor's diagonal, 1-based index into
// info) leaves B unchanged. work: max(m, n, nrhs) + min(m, n).
// B := op(A) B with A n x n triangular (upper or lower, trans 'N' or 'C'), not unit. work: n elements of T.
template <class T>
__device__ void trmm(int upper, int trans, i64 n, i64 nrhs, Buf A, i64 lda, Buf B, i64 ldb, Buf work, i64 batch) {
    BATCH {
        const T *a = ptr<T>(A, bj);
        T *b = ptr<T>(B, bj), *w = ptr<T>(work, bj);
        for (i64 c = 0; c < nrhs; c++) {
            T *x = b + c * ldb;
            for (i64 i = TID; i < n; i += NT) w[i] = x[i];
            __syncthreads();
            for (i64 i = TID; i < n; i += NT) {
                T s = zero<T>();
                if (trans == 'N') {
                    for (i64 k = upper ? i : 0; k < (upper ? n : i + 1); k++) s += a[i + k * lda] * w[k];
                } else {
                    for (i64 k = upper ? 0 : i; k < (upper ? i + 1 : n); k++) s += conj(a[k + i * lda]) * w[k];
                }
                x[i] = s;
            }
            __syncthreads();
        }
    }
}
INST(trmm, (int upper, int trans, i64 n, i64 nrhs, Buf A, i64 lda, Buf B, i64 ldb, Buf work, i64 batch),
     (upper, trans, n, nrhs, A, lda, B, ldb, work, batch))

template <class T>
__device__ void gels(int trans, i64 m, i64 n, i64 nrhs, Buf Ab, i64 lda, Buf Bb, i64 ldb, Buf info, Buf work,
                     i64 batch) {
    BATCH {
        T *A = ptr<T>(Ab, bj), *B = ptr<T>(Bb, bj), *w = ptr<T>(work, bj);
        i64 mx = m > n ? m : n;
        T *tau = w + (mx > nrhs ? mx : nrhs);
        bool notrans = trans == 'N';
        char ct = tr<T>::cx ? 'C' : 'T';
        i64 r;
        if (m >= n) {
            b_geqr2(m, n, A, lda, tau, w);
            r = b_first_zero_diag(n, A, lda);
            if (r == 0) {
                if (notrans) {
                    b_orm2r(true, ct, m, nrhs, n, A, lda, tau, B, ldb, w);
                    b_trsm_left(true, 'N', false, n, nrhs, A, lda, B, ldb);
                } else {
                    b_trsm_left(true, ct, false, n, nrhs, A, lda, B, ldb);
                    for (i64 e = TID; e < (m - n) * nrhs; e += NT) B[n + e % (m - n) + (e / (m - n)) * ldb] = zero<T>();
                    __syncthreads();
                    b_orm2r(true, 'N', m, nrhs, n, A, lda, tau, B, ldb, w);
                }
            }
        } else {
            b_gelq2(m, n, A, lda, tau, w);
            r = b_first_zero_diag(m, A, lda);
            if (r == 0) {
                if (notrans) {
                    b_trsm_left(false, 'N', false, m, nrhs, A, lda, B, ldb);
                    for (i64 e = TID; e < (n - m) * nrhs; e += NT) B[m + e % (n - m) + (e / (n - m)) * ldb] = zero<T>();
                    __syncthreads();
                    b_orml2(true, ct, n, nrhs, m, A, lda, tau, B, ldb, w);
                } else {
                    b_orml2(true, 'N', n, nrhs, m, A, lda, tau, B, ldb, w);
                    b_trsm_left(false, ct, false, m, nrhs, A, lda, B, ldb);
                }
            }
        }
        if (TID == 0 && info.p) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST(gels, (int trans, i64 m, i64 n, i64 nrhs, Buf A, i64 lda, Buf B, i64 ldb, Buf info, Buf work, i64 batch),
     (trans, m, n, nrhs, A, lda, B, ldb, info, work, batch))

// Swaps the n elements of x and y (strides incx, incy).
template <class T> __device__ void swap(i64 n, Buf X, i64 incx, Buf Y, i64 incy, i64 batch) {
    BATCH {
        T *x = ptr<T>(X, bj), *y = ptr<T>(Y, bj);
        for (i64 i = TID; i < n; i += NT) {
            T t = x[i * incx];
            x[i * incx] = y[i * incy];
            y[i * incy] = t;
        }
    }
}
INST(swap, (i64 n, Buf X, i64 incx, Buf Y, i64 incy, i64 batch), (n, X, incx, Y, incy, batch))
