// The pieces of rocSOLVER's blocked algorithms (src/imp/blk.rs) that are not level-3 BLAS: whole-GPU level-2
// operations (gemv, hemv, ger, scal), masked matrix copies, the triangular factor of a block reflector (larft's
// kernels), getri's, trtri's and sytrd's (latrd's) steps, and the one-block Bunch-Kaufman driver of sytrf.
//
// Unlike the one-problem-per-block kernels of the other files, the kernels here spread one problem over a grid:
// blockIdx.x (and .y) tile the problem, blockIdx.z walks the batch (ZBATCH). Kernels named `*_1` still solve one
// problem per block (BATCH over blockIdx.x), as rocSOLVER's own kernels for those steps do.
#include "lasyf.cuh"

#define ZBATCH for (i64 bj = blockIdx.z; bj < batch; bj += gridDim.z)

// The scalar re + i im of type T, times the first element of `s` (conjugated when sconj) when s is given.
template <class T> __device__ __forceinline__ T scalar(double r, double i, const Buf &s, i64 bj, int sconj) {
    T a = mk<T>((typename tr<T>::R)r, (typename tr<T>::R)i);
    if (s.p) {
        T v = *ptr<T>(s, bj);
        a = a * (sconj ? conj(v) : v);
    }
    return a;
}

// out[j] = the address of problem j's array of `a` (cuBLAS's batched calls take arrays of pointers).
template <class T> __device__ void mk_ptrs(Buf a, Buf out, i64 batch) {
    i64 j = (i64)blockIdx.x * NT + TID;
    if (j < batch) ((T **)out.p)[j] = ptr<T>(a, j);
}
INST(mk_ptrs, (Buf a, Buf out, i64 batch), (a, out, batch))

// Whether (i, j) is in `region`: 0 all, 1 upper, 2 lower, 3 strictly upper, 4 strictly lower.
__device__ __forceinline__ bool in_region(int region, i64 i, i64 j) {
    switch (region) {
    case 1: return i <= j;
    case 2: return i >= j;
    case 3: return i < j;
    case 4: return i > j;
    default: return true;
    }
}

// B := op(A) on `region` of the m x n B (op 0 none, 1 transpose, 2 conjugate transpose); the diagonal (when in the
// region) becomes 1 (diag 1) or its real part (diag 2). Outside the region B is kept (outside 0), zeroed (1), or set
// to the conjugate (2) or the value (3) of the mirrored element of A (making a Hermitian / symmetric matrix of a
// triangle). mask 1: only the problems whose `info` is 0; mask 2: only those whose `info` is not 0.
template <class T>
__device__ void mcopy(i64 m, i64 n, Buf Ab, i64 lda, Buf Bb, i64 ldb, int region, int outside, int diag, int op,
                      Buf info, int mask, i64 batch) {
    ZBATCH {
        if (mask) {
            i64 v = iptr(info, bj).get(0);
            if ((mask == 1) != (v == 0)) continue;
        }
        const T *A = ptr<T>(Ab, bj);
        T *B = ptr<T>(Bb, bj);
        for (i64 e = (i64)blockIdx.x * NT + TID; e < m * n; e += (i64)gridDim.x * NT) {
            i64 i = e % m, j = e / m;
            T v;
            if (in_region(region, i, j)) {
                if (diag == 1 && i == j) {
                    v = one<T>();
                } else {
                    v = op == 0 ? A[i + j * lda] : op == 1 ? A[j + i * lda] : conj(A[j + i * lda]);
                    if (diag == 2 && i == j) v = mk<T>(re(v));
                }
            } else if (outside == 1) {
                v = zero<T>();
            } else if (outside == 2) {
                v = conj(A[j + i * lda]);
            } else if (outside == 3) {
                v = A[j + i * lda];
            } else {
                continue;
            }
            B[i + j * ldb] = v;
        }
    }
}
INST(mcopy,
     (i64 m, i64 n, Buf A, i64 lda, Buf B, i64 ldb, int region, int outside, int diag, int op, Buf info, int mask,
      i64 batch),
     (m, n, A, lda, B, ldb, region, outside, diag, op, info, mask, batch))

// The m x n A := value (re, im) off the diagonal and (dre, dim) on it.
template <class T> __device__ void mset(i64 m, i64 n, Buf Ab, i64 lda, double r, double i, double dr, double di, i64 batch) {
    ZBATCH {
        T *A = ptr<T>(Ab, bj);
        T v = mk<T>((typename tr<T>::R)r, (typename tr<T>::R)i), d = mk<T>((typename tr<T>::R)dr, (typename tr<T>::R)di);
        for (i64 e = (i64)blockIdx.x * NT + TID; e < m * n; e += (i64)gridDim.x * NT) {
            i64 r0 = e % m, c = e / m;
            A[r0 + c * lda] = r0 == c ? d : v;
        }
    }
}
INST(mset, (i64 m, i64 n, Buf A, i64 lda, double r, double i, double dr, double di, i64 batch), (m, n, A, lda, r, i, dr, di, batch))

// B += alpha A, both m x n.
template <class T> __device__ void madd(i64 m, i64 n, double ar, double ai, Buf Ab, i64 lda, Buf Bb, i64 ldb, i64 batch) {
    ZBATCH {
        const T *A = ptr<T>(Ab, bj);
        T *B = ptr<T>(Bb, bj);
        T a = mk<T>((typename tr<T>::R)ar, (typename tr<T>::R)ai);
        for (i64 e = (i64)blockIdx.x * NT + TID; e < m * n; e += (i64)gridDim.x * NT) {
            i64 i = e % m, j = e / m;
            B[i + j * ldb] += a * A[i + j * lda];
        }
    }
}
INST(madd, (i64 m, i64 n, double ar, double ai, Buf A, i64 lda, Buf B, i64 ldb, i64 batch), (m, n, ar, ai, A, lda, B, ldb, batch))

// --------------------------------------------------------------------------------------------------------------
// Level 2 over the whole GPU.

// Element (i, j) of A as gemv reads it: general (mode 0), or of the Hermitian (symmetric for real T) matrix of its
// lower (1) or upper (2) triangle, the diagonal taken as real.
template <class T> __device__ __forceinline__ T gelem(const T *A, i64 lda, int mode, i64 i, i64 j) {
    if (mode == 0) return A[i + j * lda];
    if (i == j) return mk<T>(re(A[i + i * lda]));
    bool stored = mode == 1 ? i > j : i < j;
    return stored ? A[i + j * lda] : conj(A[j + i * lda]);
}

// y := alpha A x + beta y, A m x n (mode as gelem), x conjugated when conjx; 16 rows per block, the columns split
// over 16 groups of threads and summed in a fixed order. y is not read when beta is 0.
template <class T>
__device__ void gemv_n(i64 m, i64 n, double ar, double ai, Buf Ab, i64 lda, int mode, Buf xb, i64 incx, int conjx,
                       double br, double bi, Buf yb, i64 incy, i64 batch) {
    __shared__ alignas(16) char raw[NT * sizeof(T)];
    T *part = (T *)raw;
    const int r = TID % 16, g = TID / 16;
    ZBATCH {
        const T *A = ptr<T>(Ab, bj), *x = ptr<T>(xb, bj);
        T *y = ptr<T>(yb, bj);
        for (i64 i0 = (i64)blockIdx.x * 16; i0 < m; i0 += (i64)gridDim.x * 16) {
            i64 i = i0 + r;
            T s = zero<T>();
            if (i < m)
                for (i64 j = g; j < n; j += 16) {
                    T xv = x[j * incx];
                    s += gelem(A, lda, mode, i, j) * (conjx ? conj(xv) : xv);
                }
            part[TID] = s;
            __syncthreads();
            if (g == 0 && i < m) {
                T t = part[r];
                for (int q = 1; q < 16; q++) t += part[r + 16 * q];
                T a = mk<T>((typename tr<T>::R)ar, (typename tr<T>::R)ai);
                T b = mk<T>((typename tr<T>::R)br, (typename tr<T>::R)bi);
                y[i * incy] = a * t + (b == zero<T>() ? zero<T>() : b * y[i * incy]);
            }
            __syncthreads();
        }
    }
}
INST(gemv_n,
     (i64 m, i64 n, double ar, double ai, Buf A, i64 lda, int mode, Buf x, i64 incx, int conjx, double br, double bi,
      Buf y, i64 incy, i64 batch),
     (m, n, ar, ai, A, lda, mode, x, incx, conjx, br, bi, y, incy, batch))

// y := alpha op(A) x + beta y, op transpose (cj 0) or conjugate transpose (cj 1), A m x n, y of n: a block per
// element of y. y is not read when beta is 0.
template <class T>
__device__ void gemv_t(int cj, i64 m, i64 n, double ar, double ai, Buf Ab, i64 lda, Buf xb, i64 incx, int conjx,
                       double br, double bi, Buf yb, i64 incy, i64 batch) {
    ZBATCH {
        const T *A = ptr<T>(Ab, bj), *x = ptr<T>(xb, bj);
        T *y = ptr<T>(yb, bj);
        for (i64 j = blockIdx.x; j < n; j += gridDim.x) {
            T s = zero<T>();
            for (i64 i = TID; i < m; i += NT) {
                T a = A[i + j * lda], xv = x[i * incx];
                s += (cj ? conj(a) : a) * (conjx ? conj(xv) : xv);
            }
            s = b_sum(s);
            if (TID == 0) {
                T a = mk<T>((typename tr<T>::R)ar, (typename tr<T>::R)ai);
                T b = mk<T>((typename tr<T>::R)br, (typename tr<T>::R)bi);
                y[j * incy] = a * s + (b == zero<T>() ? zero<T>() : b * y[j * incy]);
            }
        }
    }
}
INST(gemv_t,
     (int cj, i64 m, i64 n, double ar, double ai, Buf A, i64 lda, Buf x, i64 incx, int conjx, double br, double bi,
      Buf y, i64 incy, i64 batch),
     (cj, m, n, ar, ai, A, lda, x, incx, conjx, br, bi, y, incy, batch))

// A += alpha x op(y)^T (op conjugates y when conjy), A m x n; alpha = (ar, ai) times s[0] (see `scalar`).
template <class T>
__device__ void ger(i64 m, i64 n, double ar, double ai, Buf s, int sconj, Buf xb, i64 incx, Buf yb, i64 incy, int conjy,
                    Buf Ab, i64 lda, i64 batch) {
    ZBATCH {
        T a = scalar<T>(ar, ai, s, bj, sconj);
        const T *x = ptr<T>(xb, bj), *y = ptr<T>(yb, bj);
        T *A = ptr<T>(Ab, bj);
        for (i64 j = blockIdx.y; j < n; j += gridDim.y) {
            T yv = y[j * incy];
            T t = a * (conjy ? conj(yv) : yv);
            for (i64 i = (i64)blockIdx.x * NT + TID; i < m; i += (i64)gridDim.x * NT) A[i + j * lda] += x[i * incx] * t;
        }
    }
}
INST(ger,
     (i64 m, i64 n, double ar, double ai, Buf s, int sconj, Buf x, i64 incx, Buf y, i64 incy, int conjy, Buf A,
      i64 lda, i64 batch),
     (m, n, ar, ai, s, sconj, x, incx, y, incy, conjy, A, lda, batch))

// x := alpha x, alpha = (ar, ai) times s[0] (see `scalar`).
template <class T> __device__ void scal(i64 n, double ar, double ai, Buf s, int sconj, Buf xb, i64 incx, i64 batch) {
    ZBATCH {
        T a = scalar<T>(ar, ai, s, bj, sconj);
        T *x = ptr<T>(xb, bj);
        for (i64 i = (i64)blockIdx.x * NT + TID; i < n; i += (i64)gridDim.x * NT) x[i * incx] = a * x[i * incx];
    }
}
INST(scal, (i64 n, double ar, double ai, Buf s, int sconj, Buf x, i64 incx, i64 batch), (n, ar, ai, s, sconj, x, incx, batch))

// The conjugate of the n elements of x.
template <class T> __device__ void conjv(i64 n, Buf xb, i64 incx, i64 batch) {
    ZBATCH {
        T *x = ptr<T>(xb, bj);
        for (i64 i = (i64)blockIdx.x * NT + TID; i < n; i += (i64)gridDim.x * NT) x[i * incx] = conj(x[i * incx]);
    }
}
INST(conjv, (i64 n, Buf x, i64 incx, i64 batch), (n, x, incx, batch))

// rocSOLVER's set_diag: d[0] = re(a[0]), and a[0] = 1 when `one`. restore: a[i (lda + 1)] = d[i] for i < n.
template <class T> __device__ void set_diag(Buf db, Buf ab, int setone, i64 batch) {
    typedef typename tr<T>::R R;
    ZBATCH {
        if (blockIdx.x == 0 && TID == 0) {
            T *a = ptr<T>(ab, bj);
            *ptr<R>(db, bj) = re(*a);
            if (setone) *a = one<T>();
        }
    }
}
INST(set_diag, (Buf d, Buf a, int setone, i64 batch), (d, a, setone, batch))

template <class T> __device__ void restore_diag(i64 n, Buf db, Buf ab, i64 lda, i64 batch) {
    typedef typename tr<T>::R R;
    ZBATCH {
        const R *d = ptr<R>(db, bj);
        T *a = ptr<T>(ab, bj);
        for (i64 i = (i64)blockIdx.x * NT + TID; i < n; i += (i64)gridDim.x * NT) a[i * (lda + 1)] = mk<T>(d[i]);
    }
}
INST(restore_diag, (i64 n, Buf d, Buf a, i64 lda, i64 batch), (n, d, a, lda, batch))

// sytrd's set_tridiag: d[i] = re(A(i, i)), and the off-diagonal (sub-diagonal when lower) element of column i
// becomes e[i].
template <class T> __device__ void set_tridiag(int upper, i64 n, Buf Ab, i64 lda, Buf db, Buf eb, i64 batch) {
    typedef typename tr<T>::R R;
    ZBATCH {
        T *A = ptr<T>(Ab, bj);
        R *d = ptr<R>(db, bj), *e = ptr<R>(eb, bj);
        for (i64 i = (i64)blockIdx.x * NT + TID; i < n; i += (i64)gridDim.x * NT) {
            d[i] = re(A[i + i * lda]);
            if (i < n - 1) {
                if (upper)
                    A[i + (i + 1) * lda] = mk<T>(e[i]);
                else
                    A[(i + 1) + i * lda] = mk<T>(e[i]);
            }
        }
    }
}
INST(set_tridiag, (int upper, i64 n, Buf A, i64 lda, Buf d, Buf e, i64 batch), (upper, n, A, lda, d, e, batch))

// latrd's: e[0] = re(a[0]), a[0] = 1 (after larfg made a[0] beta).
template <class T> __device__ void take_beta(Buf ab, Buf eb, i64 batch) {
    typedef typename tr<T>::R R;
    ZBATCH {
        if (blockIdx.x == 0 && TID == 0) {
            T *a = ptr<T>(ab, bj);
            *ptr<R>(eb, bj) = re(*a);
            *a = one<T>();
        }
    }
}
INST(take_beta, (Buf a, Buf e, i64 batch), (a, e, batch))

// a[0] := re(a[0]) (the diagonal of a Hermitian matrix).
template <class T> __device__ void real_part(Buf ab, i64 batch) {
    ZBATCH {
        if (blockIdx.x == 0 && TID == 0) {
            T *a = ptr<T>(ab, bj);
            *a = mk<T>(re(*a));
        }
    }
}
INST(real_part, (Buf a, i64 batch), (a, batch))

// latrd's last step of a column: w := w - (tau / 2) (w^H v) v, w and v of n (one block per problem).
template <class T> __device__ void dot_scale_axpy_1(i64 n, Buf vb, Buf wb, Buf taub, i64 batch) {
    BATCH {
        const T *v = ptr<T>(vb, bj);
        T *w = ptr<T>(wb, bj);
        T s = zero<T>();
        for (i64 i = TID; i < n; i += NT) s += conj(w[i]) * v[i];
        s = b_sum(s);
        T alpha = mk<T>(-0.5) * *ptr<T>(taub, bj) * s;
        for (i64 i = TID; i < n; i += NT) w[i] += alpha * v[i];
        __syncthreads();
    }
}
INST(dot_scale_axpy_1, (i64 n, Buf v, Buf w, Buf tau, i64 batch), (n, v, w, tau, batch))

// --------------------------------------------------------------------------------------------------------------
// larft: the triangular factor F of a block of k reflectors (rocSOLVER's set_triangular, set_tau and
// larft_kernel_forward / _backward, the latter with F and its work vector in global memory).

// Element (r, c) of V (ldv) of the reflectors stored column-wise (or row-wise, transposed).
template <class T> __device__ __forceinline__ T vel(const T *V, i64 ldv, int colwise, i64 r, i64 c) {
    return colwise ? V[r + c * ldv] : V[c + r * ldv];
}

template <class T>
__device__ void larft_settri(i64 n, i64 k, Buf Vb, i64 ldv, Buf taub, Buf Fb, i64 ldf, int fwd, int colwise, int add,
                             i64 batch) {
    ZBATCH {
        const T *V = ptr<T>(Vb, bj), *tau = ptr<T>(taub, bj);
        T *F = ptr<T>(Fb, bj);
        for (i64 e = (i64)blockIdx.x * NT + TID; e < k * k; e += (i64)gridDim.x * NT) {
            i64 j = e % k, i = e / k;
            T &f = F[j + i * ldf];
            if (j == i) {
                f = tau[i];
            } else if (fwd ? j < i : j > i) {
                // the unit part: V(i, j) column-wise (conjugated) or V(j, i) row-wise; backward, row n - k + i
                T v = fwd ? (colwise ? conj(V[i + j * ldv]) : V[j + i * ldv])
                          : (colwise ? conj(V[(n - k + i) + j * ldv]) : V[j + (n - k + i) * ldv]);
                f = add ? -tau[i] * (f + v) : -tau[i] * v;
            } else {
                f = zero<T>();
            }
        }
    }
}
INST(larft_settri,
     (i64 n, i64 k, Buf V, i64 ldv, Buf tau, Buf F, i64 ldf, int fwd, int colwise, int add, i64 batch),
     (n, k, V, ldv, tau, F, ldf, fwd, colwise, add, batch))

template <class T> __device__ void negate(i64 k, Buf xb, i64 batch) {
    ZBATCH {
        T *x = ptr<T>(xb, bj);
        for (i64 i = (i64)blockIdx.x * NT + TID; i < k; i += (i64)gridDim.x * NT) x[i] = -x[i];
    }
}
INST(negate, (i64 k, Buf x, i64 batch), (k, x, batch))

// The rest of F (one block per problem): V of the u1 = n part (the first k rows of a forward block, the V passed
// starts at the last k rows of a backward one); tau negated; work: k elements.
template <class T>
__device__ void larft_tri_1(int fwd, int colwise, i64 n, i64 k, Buf Vb, i64 ldv, Buf taub, Buf Fb, i64 ldf, Buf wb,
                            i64 batch) {
    BATCH {
        const T *V = ptr<T>(Vb, bj), *tau = ptr<T>(taub, bj);
        T *F = ptr<T>(Fb, bj), *work = ptr<T>(wb, bj);
        if (fwd) {
            for (i64 kk = 1; kk < k; kk++) {
                const i64 mm = kk, nn = n - 1 - kk;
                T *Fx = F + kk * ldf;
                for (i64 i = TID; i < mm; i += NT) {
                    T temp = zero<T>();
                    for (i64 j = 0; j < nn; j++) {
                        // column-wise: conj(V(kk + 1 + j, i)) V(kk + 1 + j, kk); row-wise: V(i, kk + 1 + j)
                        // conj(V(kk, kk + 1 + j))
                        if (colwise)
                            temp += conj(V[(kk + 1 + j) + i * ldv]) * V[(kk + 1 + j) + kk * ldv];
                        else
                            temp += V[i + (kk + 1 + j) * ldv] * conj(V[kk + (kk + 1 + j) * ldv]);
                    }
                    work[i] = tau[kk] * temp + Fx[i];
                }
                __syncthreads();
                for (i64 i = TID; i < mm; i += NT) {
                    T temp = zero<T>();
                    for (i64 j = i; j < mm; j++) temp += F[i + j * ldf] * work[j];
                    Fx[i] = temp;
                }
                __syncthreads();
            }
        } else {
            for (i64 kk = k - 2; kk >= 0; kk--) {
                const i64 mm = k - kk - 1, nn = n - k + kk;
                T *Fm = F + (kk + 1) + (kk + 1) * ldf, *Fx = F + (kk + 1) + kk * ldf;
                for (i64 i = TID; i < mm; i += NT) {
                    T temp = zero<T>();
                    for (i64 j = 0; j < nn; j++) {
                        if (colwise)
                            temp += conj(V[j + (kk + 1 + i) * ldv]) * V[j + kk * ldv];
                        else
                            temp += V[(kk + 1 + i) + j * ldv] * conj(V[kk + j * ldv]);
                    }
                    work[i] = tau[kk] * temp + Fx[i];
                }
                __syncthreads();
                for (i64 i = TID; i < mm; i += NT) {
                    T temp = zero<T>();
                    for (i64 j = 0; j <= i; j++) temp += Fm[i + j * ldf] * work[j];
                    Fx[i] = temp;
                }
                __syncthreads();
            }
        }
    }
}
INST(larft_tri_1,
     (int fwd, int colwise, i64 n, i64 k, Buf V, i64 ldv, Buf tau, Buf F, i64 ldf, Buf work, i64 batch),
     (fwd, colwise, n, k, V, ldv, tau, F, ldf, work, batch))

// --------------------------------------------------------------------------------------------------------------
// getri (rocSOLVER's getri_kernel_large1 / large2)

// W (n x jb at row j, leading dimension n) := the strictly lower part of the jb columns of A from (j, j), which
// become 0; zeros for the problems whose info is not 0.
template <class T> __device__ void getri_take(i64 n, i64 j, i64 jb, Buf Ab, i64 lda, Buf info, Buf Wb, i64 batch) {
    ZBATCH {
        T *A = ptr<T>(Ab, bj) + j + j * lda, *W = ptr<T>(Wb, bj) + j;
        bool sing = iptr(info, bj).get(0) != 0;
        const i64 m = n - j;
        for (i64 e = (i64)blockIdx.x * NT + TID; e < m * jb; e += (i64)gridDim.x * NT) {
            i64 i = e % m, c = e / m;
            if (sing) {
                W[i + c * n] = zero<T>();
            } else if (i > c) {
                W[i + c * n] = A[i + c * lda];
                A[i + c * lda] = zero<T>();
            }
        }
    }
}
INST(getri_take, (i64 n, i64 j, i64 jb, Buf A, i64 lda, Buf info, Buf W, i64 batch), (n, j, jb, A, lda, info, W, batch))

// rocSOLVER's getri_kernel_small (n <= 64; one block per problem, thread i on row i of A, in place): `complete`:
// info := the first zero on U's diagonal (A kept where it is not 0) and U := U^-1, column by column; then (where
// info is 0) inv(A) from inv(U) and L, column n - 2 down to 0, and the column interchanges.
template <class T> __device__ void getri_small_1(i64 n, Buf Ab, i64 lda, Buf ipivb, Buf info, int complete, i64 batch) {
    __shared__ alignas(16) char raw[2 * 64 * sizeof(T)];
    T *common = (T *)raw, *diag = common + 64;
    const i64 i = TID;
    const bool row = i < n;
    BATCH {
        T *A = ptr<T>(Ab, bj);
        if (complete) {
            i64 r = b_first_zero_diag(n, A, lda);
            if (TID == 0) iptr(info, bj).set(0, r);
            if (r != 0) continue;
            if (row) {
                A[i + i * lda] = one<T>() / A[i + i * lda];
                diag[i] = zero<T>() - A[i + i * lda];
            }
            for (i64 j = 1; j < n; j++) {
                if (row) common[i] = A[i + j * lda];
                __syncthreads();
                if (i < j) {
                    T t = zero<T>();
                    for (i64 ii = i; ii < j; ii++) t = t + A[i + ii * lda] * common[ii];
                    A[i + j * lda] = diag[j] * t;
                }
                __syncthreads();
            }
        }
        __syncthreads();
        if (iptr(info, bj).get(0) != 0) continue;
        for (i64 j = n - 2; j >= 0; j--) {
            if (row && i > j) {
                common[i] = A[i + j * lda];
                A[i + j * lda] = zero<T>();
            }
            __syncthreads();
            if (row) {
                T t = zero<T>();
                for (i64 ii = j + 1; ii < n; ii++) t = t + A[i + ii * lda] * common[ii];
                A[i + j * lda] = A[i + j * lda] - t;
            }
            __syncthreads();
        }
        if (ipivb.p && row) {
            Ints p = iptr(ipivb, bj);
            for (i64 j = n - 2; j >= 0; j--) {
                i64 jp = p.get(j) - 1;
                if (jp != j) swapv(A[i + j * lda], A[i + jp * lda]);
            }
        }
        __syncthreads();
    }
}
INST(getri_small_1, (i64 n, Buf A, i64 lda, Buf ipiv, Buf info, int complete, i64 batch),
     (n, A, lda, ipiv, info, complete, batch))

// The column interchanges of getri, last pivot first (one block per problem; none where info is not 0).
template <class T> __device__ void getri_pivot_1(i64 n, Buf Ab, i64 lda, Buf ipivb, Buf info, i64 batch) {
    BATCH {
        if (iptr(info, bj).get(0) != 0) continue;
        T *A = ptr<T>(Ab, bj);
        Ints p = iptr(ipivb, bj);
        for (i64 j = n - 2; j >= 0; j--) {
            i64 jp = p.get(j) - 1;
            if (jp != j) {
                for (i64 i = TID; i < n; i += NT) swapv(A[i + j * lda], A[i + jp * lda]);
                __syncthreads();
            }
        }
    }
}
INST(getri_pivot_1, (i64 n, Buf A, i64 lda, Buf ipiv, Buf info, i64 batch), (n, A, lda, ipiv, info, batch))

// The inverse of the n x n triangular diagonal block of A (trti2, one block per problem); singular blocks are left
// as they are (the caller restores the matrices of singular problems). work: n elements.
template <class T> __device__ void trti2_1(int upper, int unit, i64 n, Buf Ab, i64 lda, Buf wb, i64 batch) {
    BATCH b_trtri(upper, unit, n, ptr<T>(Ab, bj), lda, ptr<T>(wb, bj));
}
INST(trti2_1, (int upper, int unit, i64 n, Buf A, i64 lda, Buf work, i64 batch), (upper, unit, n, A, lda, work, batch))

// --------------------------------------------------------------------------------------------------------------
// orgbr / orgtr: the reflectors shifted one column right (dir 0), left (1) or one row down (2), with the first
// (last, for left) row and column those of the identity (the second pass; the first copies A to W, n x n).
template <class T> __device__ void shift(int dir, i64 n, Buf Ab, i64 lda, Buf Wb, i64 batch) {
    ZBATCH {
        T *A = ptr<T>(Ab, bj);
        const T *W = ptr<T>(Wb, bj);
        for (i64 e = (i64)blockIdx.x * NT + TID; e < n * n; e += (i64)gridDim.x * NT) {
            i64 i = e % n, j = e / n;
            T v;
            if (dir == 0) {
                if (j == 0 || i == 0) v = i == j ? one<T>() : zero<T>();
                else if (i > j) v = W[i + (j - 1) * n];
                else continue;
            } else if (dir == 1) {
                if (j == n - 1 || i == n - 1) v = i == j ? one<T>() : zero<T>();
                else if (i < j) v = W[i + (j + 1) * n];
                else continue;
            } else {
                if (j == 0 || i == 0) v = i == j ? one<T>() : zero<T>();
                else if (i < j) v = W[(i - 1) + j * n];
                else continue;
            }
            A[i + j * lda] = v;
        }
    }
}
INST(shift, (int dir, i64 n, Buf A, i64 lda, Buf W, i64 batch), (dir, n, A, lda, W, batch))

// --------------------------------------------------------------------------------------------------------------
// sytrf: rocSOLVER's sytrf_kernel_upper / _lower, one block per problem: lasyf on blocks of SYTRF_BLOCKSIZE (64)
// columns while at least SYTRF_SYTF2_SWITCHSIZE (128) columns remain, then sytf2. W: n x 64.
template <class T> __device__ void sytrf_1(int upper, i64 n, Buf Ab, i64 lda, Buf ipivb, Buf infob, Buf Wb, i64 batch) {
    const i64 NB = 64, SWITCH = 128;
    BATCH {
        T *A = ptr<T>(Ab, bj), *W = ptr<T>(Wb, bj);
        Ints ipiv = iptr(ipivb, bj);
        i64 info = 0;
        if (upper) {
            i64 k = n - 1;
            while (k >= 0) {
                i64 iinfo, kb;
                if (k >= SWITCH) {
                    iinfo = b_lasyf(true, k + 1, NB, A, lda, ipiv, W, &kb);
                    k -= kb;
                } else {
                    iinfo = b_sytf2(true, k + 1, A, lda, ipiv, W);
                    k = -1;
                }
                if (iinfo != 0 && info == 0) info = iinfo;
            }
        } else {
            i64 k = 0;
            while (k < n) {
                i64 iinfo, kb, kt;
                Ints p = ipiv;
                p.p = (char *)p.p + k * (p.wide ? 8 : 4);
                if (k < n - SWITCH) {
                    iinfo = b_lasyf(false, n - k, NB, A + k + k * lda, lda, p, W, &kb);
                    kt = k + kb;
                } else {
                    iinfo = b_sytf2(false, n - k, A + k + k * lda, lda, p, W);
                    kt = n;
                }
                if (iinfo != 0 && info == 0) info = iinfo + k;
                __syncthreads();
                for (i64 j = k + TID; j < kt; j += NT) {
                    i64 v = ipiv.get(j);
                    ipiv.set(j, v > 0 ? v + k : v - k);
                }
                __syncthreads();
                k = kt;
            }
        }
        if (TID == 0) iptr(infob, bj).set(0, info);
        __syncthreads();
    }
}
INST(sytrf_1, (int upper, i64 n, Buf A, i64 lda, Buf ipiv, Buf info, Buf W, i64 batch), (upper, n, A, lda, ipiv, info, W, batch))

// --------------------------------------------------------------------------------------------------------------
// geblttrf / geblttrs: blocks whose rows are `inc` elements apart.

// C := C - A B (nb x nc, inner nb), each with its own row increment and leading dimension.
template <class T>
__device__ void blt_gemm(i64 m, i64 n, i64 k, Buf Ab, i64 inca, i64 lda, Buf Bb, i64 incb, i64 ldb, Buf Cb, i64 incc,
                         i64 ldc, i64 batch) {
    ZBATCH {
        const T *A = ptr<T>(Ab, bj), *B = ptr<T>(Bb, bj);
        T *C = ptr<T>(Cb, bj);
        for (i64 e = (i64)blockIdx.x * NT + TID; e < m * n; e += (i64)gridDim.x * NT) {
            i64 i = e % m, j = e / m;
            T s = zero<T>();
            for (i64 l = 0; l < k; l++) s += A[i * inca + l * lda] * B[l * incb + j * ldb];
            C[i * incc + j * ldc] -= s;
        }
    }
}
INST(blt_gemm,
     (i64 m, i64 n, i64 k, Buf A, i64 inca, i64 lda, Buf B, i64 incb, i64 ldb, Buf C, i64 incc, i64 ldc, i64 batch),
     (m, n, k, A, inca, lda, B, incb, ldb, C, incc, ldc, batch))

// The unpivoted LU of the m x n block B with rows `incb` apart (one block per problem, through a copy in work, m n
// elements): where info is 0, info := its first zero pivot plus `off` (rocSOLVER's getf2 of a panel at column off).
template <class T>
__device__ void blt_getf2_1(i64 m, i64 n, Buf Bb, i64 incb, i64 ldb, Buf infob, i64 off, Buf wb, i64 batch) {
    BATCH {
        T *B = ptr<T>(Bb, bj), *w = ptr<T>(wb, bj);
        for (i64 e = TID; e < m * n; e += NT) w[e] = B[(e % m) * incb + (e / m) * ldb];
        __syncthreads();
        i64 r = b_getf2(m, n, w, m, Ints{nullptr, 0}, 0, false);
        for (i64 e = TID; e < m * n; e += NT) B[(e % m) * incb + (e / m) * ldb] = w[e];
        if (TID == 0) {
            Ints info = iptr(infob, bj);
            if (info.get(0) == 0 && r != 0) info.set(0, r + off);
        }
        __syncthreads();
    }
}
INST(blt_getf2_1, (i64 m, i64 n, Buf B, i64 incb, i64 ldb, Buf info, i64 off, Buf work, i64 batch),
     (m, n, B, incb, ldb, info, off, work, batch))

// B := A^-1 B (left, B m x n, A m x m) or B A^-1 (right, A n x n), A triangular (upper / lower, unit diagonal or
// not), rows `inc` apart (rocSOLVER's internal trsm for such matrices): one thread per independent column (left) or
// row (right) of B, blockIdx.z walking the batch.
template <class T>
__device__ void blt_trsm(int left, int upper, int unit, i64 m, i64 n, Buf Ab, i64 inca, i64 lda, Buf Bb, i64 incb,
                         i64 ldb, i64 batch) {
    ZBATCH {
        const T *A = ptr<T>(Ab, bj);
        T *B = ptr<T>(Bb, bj);
#define A_(i, j) A[(i) * inca + (j) * lda]
#define B_(i, j) B[(i) * incb + (j) * ldb]
        i64 v = (i64)blockIdx.x * NT + TID;
        if (left) {
            if (v >= n) continue;
            for (i64 s = 0; s < m; s++) {
                i64 i = upper ? m - 1 - s : s;
                T x = B_(i, v);
                if (upper) {
                    for (i64 k = i + 1; k < m; k++) x = x - A_(i, k) * B_(k, v);
                } else {
                    for (i64 k = 0; k < i; k++) x = x - A_(i, k) * B_(k, v);
                }
                B_(i, v) = unit ? x : x / A_(i, i);
            }
        } else {
            if (v >= m) continue;
            for (i64 s = 0; s < n; s++) {
                i64 j = upper ? s : n - 1 - s;
                T x = B_(v, j);
                if (upper) {
                    for (i64 k = 0; k < j; k++) x = x - B_(v, k) * A_(k, j);
                } else {
                    for (i64 k = j + 1; k < n; k++) x = x - B_(v, k) * A_(k, j);
                }
                B_(v, j) = unit ? x : x / A_(j, j);
            }
        }
#undef A_
#undef B_
    }
}
INST(blt_trsm,
     (int left, int upper, int unit, i64 m, i64 n, Buf A, i64 inca, i64 lda, Buf B, i64 incb, i64 ldb, i64 batch),
     (left, upper, unit, m, n, A, inca, lda, B, incb, ldb, batch))

// rocSOLVER's geblttrf_update_info: info := iinfo + off where info is 0 and iinfo is not.
template <class T> __device__ void blt_update_info(Buf infob, Buf iinfob, i64 off, i64 batch) {
    i64 bj = (i64)blockIdx.x * NT + TID;
    if (bj >= batch) return;
    Ints info = iptr(infob, bj), ii = iptr(iinfob, bj);
    i64 r = ii.get(0);
    if (info.get(0) == 0 && r != 0) info.set(0, r + off);
}
INST(blt_update_info, (Buf info, Buf iinfo, i64 off, i64 batch), (info, iinfo, off, batch))

