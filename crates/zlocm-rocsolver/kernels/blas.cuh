// Block-wide BLAS-like routines on one problem (every thread of the block calls them; each returns after a barrier,
// with its results visible to the whole block). Vector increments are positive; arguments do not alias, as BLAS
// requires.
#pragma once
#include "common.cuh"

template <class T> __device__ __forceinline__ T one() { return mk<T>(1); }
template <class T> __device__ __forceinline__ T zero() { return mk<T>(0); }
template <class T> __device__ __forceinline__ T op(char trans, T a) { return trans == 'C' ? conj(a) : a; }

template <class T> __device__ void b_lacgv(i64 n, T *x, i64 inc) {
    if (tr<T>::cx)
        for (i64 i = TID; i < n; i += NT) x[i * inc] = conj(x[i * inc]);
    __syncthreads();
}

template <class T> __device__ void b_scal(i64 n, T a, T *x, i64 inc) {
    for (i64 i = TID; i < n; i += NT) x[i * inc] = a * x[i * inc];
    __syncthreads();
}

template <class T> __device__ void b_axpy(i64 n, T a, const T *x, i64 incx, T *y, i64 incy) {
    for (i64 i = TID; i < n; i += NT) y[i * incy] += a * x[i * incx];
    __syncthreads();
}

template <class T> __device__ void b_copy(i64 n, const T *x, i64 incx, T *y, i64 incy) {
    for (i64 i = TID; i < n; i += NT) y[i * incy] = x[i * incx];
    __syncthreads();
}

template <class T> __device__ void b_swap(i64 n, T *x, i64 incx, T *y, i64 incy) {
    for (i64 i = TID; i < n; i += NT) swapv(x[i * incx], y[i * incy]);
    __syncthreads();
}

// sum conj(x_i) y_i
template <class T> __device__ T b_dotc(i64 n, const T *x, i64 incx, const T *y, i64 incy) {
    T s = zero<T>();
    for (i64 i = TID; i < n; i += NT) s += conj(x[i * incx]) * y[i * incy];
    return b_sum(s);
}

// The 0-based index of the first element of largest |re| + |im| (0 when n <= 0).
template <class T> __device__ i64 b_iamax(i64 n, const T *x, i64 inc) {
    typedef typename tr<T>::R R;
    R best = -1;
    i64 bi = -1;
    for (i64 i = TID; i < n; i += NT) {
        R v = abs1(x[i * inc]);
        if (bi < 0 || v > best) best = v, bi = i;
    }
    i64 r = b_argmax(best, bi);
    return r < 0 ? 0 : r;
}

// y := alpha op(A) x + beta y, A m x n.
template <class T>
__device__ void b_gemv(char trans, i64 m, i64 n, T alpha, const T *A, i64 lda, const T *x, i64 incx, T beta, T *y,
                       i64 incy) {
    if (m <= 0 || n <= 0) {
        __syncthreads();
        return;
    }
    if (trans == 'N') {
        for (i64 i = TID; i < m; i += NT) {
            T s = zero<T>();
            for (i64 j = 0; j < n; j++) s += A[i + j * lda] * x[j * incx];
            y[i * incy] = (beta == zero<T>() ? zero<T>() : beta * y[i * incy]) + alpha * s;
        }
    } else {
        for (i64 j = TID; j < n; j += NT) {
            T s = zero<T>();
            for (i64 i = 0; i < m; i++) s += op(trans, A[i + j * lda]) * x[i * incx];
            y[j * incy] = (beta == zero<T>() ? zero<T>() : beta * y[j * incy]) + alpha * s;
        }
    }
    __syncthreads();
}

// y := alpha H x + beta y, H Hermitian with its `upper` or lower triangle in A (diagonal taken as real).
template <class T>
__device__ void b_hemv(bool upper, i64 n, T alpha, const T *A, i64 lda, const T *x, i64 incx, T beta, T *y,
                       i64 incy) {
    for (i64 i = TID; i < n; i += NT) {
        T s = zero<T>();
        for (i64 j = 0; j < n; j++) {
            T h;
            if (i == j)
                h = mk<T>(re(A[i + i * lda]));
            else if ((i < j) == upper)
                h = A[i + j * lda];
            else
                h = conj(A[j + i * lda]);
            s += h * x[j * incx];
        }
        y[i * incy] = (beta == zero<T>() ? zero<T>() : beta * y[i * incy]) + alpha * s;
    }
    __syncthreads();
}

// A := alpha x y^H + conj(alpha) y x^H + A on the `upper` or lower triangle, the diagonal kept real.
template <class T>
__device__ void b_her2(bool upper, i64 n, T alpha, const T *x, i64 incx, const T *y, i64 incy, T *A, i64 lda) {
    for (i64 e = TID; e < n * n; e += NT) {
        i64 i = e % n, j = e / n;
        if (upper ? i > j : i < j) continue;
        T v = A[i + j * lda] + alpha * x[i * incx] * conj(y[j * incy]) + conj(alpha) * y[i * incy] * conj(x[j * incx]);
        if (i == j) v = mk<T>(re(v));
        A[i + j * lda] = v;
    }
    __syncthreads();
}

// A := alpha x x^T + A on the `upper` or lower triangle (symmetric, no conjugation).
template <class T> __device__ void b_syr(bool upper, i64 n, T alpha, const T *x, i64 incx, T *A, i64 lda) {
    for (i64 e = TID; e < n * n; e += NT) {
        i64 i = e % n, j = e / n;
        if (upper ? i > j : i < j) continue;
        A[i + j * lda] += alpha * x[i * incx] * x[j * incx];
    }
    __syncthreads();
}

// A := alpha x y^T (conjugating y when `conjy`) + A, A m x n.
template <class T>
__device__ void b_ger(i64 m, i64 n, T alpha, const T *x, i64 incx, const T *y, i64 incy, T *A, i64 lda, bool conjy) {
    for (i64 e = TID; e < m * n; e += NT) {
        i64 i = e % m, j = e / m;
        T yj = y[j * incy];
        A[i + j * lda] += alpha * x[i * incx] * (conjy ? conj(yj) : yj);
    }
    __syncthreads();
}

// x := op(A)^-1 x for the triangular A.
template <class T>
__device__ void b_trsv(bool upper, char trans, bool unit, i64 n, const T *A, i64 lda, T *x, i64 incx) {
    bool lower_eff = (trans == 'N') != upper; // op(A) is lower triangular
    for (i64 s = 0; s < n; s++) {
        i64 j = lower_eff ? s : n - 1 - s;
        if (TID == 0 && !unit) x[j * incx] = x[j * incx] / op(trans, A[j + j * lda]);
        __syncthreads();
        T xj = x[j * incx];
        if (lower_eff) {
            for (i64 i = j + 1 + TID; i < n; i += NT)
                x[i * incx] -= (trans == 'N' ? A[i + j * lda] : op(trans, A[j + i * lda])) * xj;
        } else {
            for (i64 i = TID; i < j; i += NT)
                x[i * incx] -= (trans == 'N' ? A[i + j * lda] : op(trans, A[j + i * lda])) * xj;
        }
        __syncthreads();
    }
}

// x := op(A) x for the triangular A (work: n elements).
template <class T>
__device__ void b_trmv(bool upper, char trans, bool unit, i64 n, const T *A, i64 lda, T *x, i64 incx, T *work) {
    for (i64 i = TID; i < n; i += NT) {
        T s = zero<T>();
        for (i64 k = 0; k < n; k++) {
            i64 r = trans == 'N' ? i : k, c = trans == 'N' ? k : i; // element (i, k) of op(A) is op(A[r, c])
            if (upper ? r > c : r < c) continue;
            T a = r == c && unit ? one<T>() : op(trans, A[r + c * lda]);
            s += a * x[k * incx];
        }
        work[i] = s;
    }
    __syncthreads();
    for (i64 i = TID; i < n; i += NT) x[i * incx] = work[i];
    __syncthreads();
}

// B := op(A)^-1 B for the triangular n x n A and n x nrhs B.
template <class T>
__device__ void b_trsm_left(bool upper, char trans, bool unit, i64 n, i64 nrhs, const T *A, i64 lda, T *B, i64 ldb) {
    bool lower_eff = (trans == 'N') != upper;
    for (i64 s = 0; s < n; s++) {
        i64 j = lower_eff ? s : n - 1 - s;
        if (!unit) {
            T d = op(trans, A[j + j * lda]);
            for (i64 c = TID; c < nrhs; c += NT) B[j + c * ldb] = B[j + c * ldb] / d;
            __syncthreads();
        }
        i64 r0 = lower_eff ? j + 1 : 0, r1 = lower_eff ? n : j, rows = r1 - r0;
        for (i64 e = TID; e < rows * nrhs; e += NT) {
            i64 i = r0 + e % rows, c = e / rows;
            T a = trans == 'N' ? A[i + j * lda] : op(trans, A[j + i * lda]);
            B[i + c * ldb] -= a * B[j + c * ldb];
        }
        __syncthreads();
    }
}

// B := B op(A)^-1 for the triangular n x n A and m x n B.
template <class T>
__device__ void b_trsm_right(bool upper, char trans, bool unit, i64 m, i64 n, const T *A, i64 lda, T *B, i64 ldb) {
    // X op(A) = B: column j of X depends on the columns before it when op(A) is upper triangular.
    bool upper_eff = (trans == 'N') == upper;
    for (i64 s = 0; s < n; s++) {
        i64 j = upper_eff ? s : n - 1 - s;
        if (!unit) {
            T d = op(trans, A[j + j * lda]);
            for (i64 r = TID; r < m; r += NT) B[r + j * ldb] = B[r + j * ldb] / d;
            __syncthreads();
        }
        i64 c0 = upper_eff ? j + 1 : 0, c1 = upper_eff ? n : j, cols = c1 - c0;
        for (i64 e = TID; e < m * cols; e += NT) {
            i64 r = e % m, c = c0 + e / m;
            T a = trans == 'N' ? A[j + c * lda] : op(trans, A[c + j * lda]); // op(A)[j, c]
            B[r + c * ldb] -= B[r + j * ldb] * a;
        }
        __syncthreads();
    }
}

// C := alpha op(A) op(B) + beta C, C m x n, k the inner dimension.
template <class T>
__device__ void b_gemm(char ta, char tb, i64 m, i64 n, i64 k, T alpha, const T *A, i64 lda, const T *B, i64 ldb,
                       T beta, T *C, i64 ldc) {
    for (i64 e = TID; e < m * n; e += NT) {
        i64 i = e % m, j = e / m;
        T s = zero<T>();
        for (i64 l = 0; l < k; l++) {
            T a = ta == 'N' ? A[i + l * lda] : op(ta, A[l + i * lda]);
            T b = tb == 'N' ? B[l + j * ldb] : op(tb, B[j + l * ldb]);
            s += a * b;
        }
        C[i + j * ldc] = (beta == zero<T>() ? zero<T>() : beta * C[i + j * ldc]) + alpha * s;
    }
    __syncthreads();
}

// Generates the elementary reflector H with H^H (alpha; x) = (beta; 0), as rocSOLVER's larfg: tau = 0 when x is 0
// and alpha is real; x (n - 1 elements) becomes v without its leading 1, alpha becomes beta.
template <class T> __device__ void b_larfg(i64 n, T *alpha, T *x, i64 incx, T *tau) {
    typedef typename tr<T>::R R;
    __shared__ alignas(16) char raw[sizeof(T)];
    T &scale = *(T *)raw;
    if (n <= 0) {
        if (TID == 0) *tau = zero<T>();
        __syncthreads();
        return;
    }
    R s = 0;
    for (i64 i = TID; i < n - 1; i += NT) s += norm2(x[i * incx]);
    s = b_sum(s);
    if (TID == 0) {
        T a = *alpha;
        R ar = re(a), ai = im(a);
        if (s > 0 || ai * ai > 0) {
            R nrm = sqrt(s + ar * ar + ai * ai);
            if (ar >= 0) nrm = -nrm;
            scale = one<T>() / (a - mk<T>(nrm));
            *tau = mk<T>((nrm - ar) / nrm, -ai / nrm);
            *alpha = mk<T>(nrm);
        } else {
            scale = one<T>();
            *tau = zero<T>();
        }
    }
    __syncthreads();
    T sc = scale;
    if (sc != one<T>())
        for (i64 i = TID; i < n - 1; i += NT) x[i * incx] = sc * x[i * incx];
    __syncthreads();
}

// C := H C (left) or C H with H = I - tau v v^H, C m x n, v of m (left) or n elements; work: n (left) or m.
template <class T>
__device__ void b_larf(bool left, i64 m, i64 n, const T *v, i64 incv, T tau, T *C, i64 ldc, T *work) {
    if (tau == zero<T>() || m <= 0 || n <= 0) {
        __syncthreads();
        return;
    }
    if (left) {
        for (i64 j = TID; j < n; j += NT) {
            T s = zero<T>();
            for (i64 i = 0; i < m; i++) s += conj(C[i + j * ldc]) * v[i * incv];
            work[j] = s;
        }
        __syncthreads();
        for (i64 e = TID; e < m * n; e += NT) {
            i64 i = e % m, j = e / m;
            C[i + j * ldc] -= tau * v[i * incv] * conj(work[j]);
        }
    } else {
        for (i64 i = TID; i < m; i += NT) {
            T s = zero<T>();
            for (i64 j = 0; j < n; j++) s += C[i + j * ldc] * v[j * incv];
            work[i] = s;
        }
        __syncthreads();
        for (i64 e = TID; e < m * n; e += NT) {
            i64 i = e % m, j = e / m;
            C[i + j * ldc] -= tau * work[i] * conj(v[j * incv]);
        }
    }
    __syncthreads();
}

// Writes v at A[i] (thread 0), then a barrier.
template <class T> __device__ __forceinline__ void b_put(T *a, T v) {
    __syncthreads();
    if (TID == 0) *a = v;
    __syncthreads();
}
