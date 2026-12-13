// zlocm-rocblas's generic BLAS kernels: rocBLAS's operations over operands as its internal templates take them (a
// base pointer or an array of pointers, an element offset, an increment or leading dimension and a batch stride),
// batched over the grid's z dimension, of any element type the operand's type code names, computed in the kernel's
// execution type (the name's suffix: h, s, d, c, z). They serve rocBLAS's `rocblas_internal_*` templates
// (csrc/internal.cpp, src/internal), its strided-batched functions and its `_ex` level-1 functions.
//
// Conventions, as rocBLAS's: a vector of negative increment starts at its last element; a scalar is a device
// pointer (with a per-batch stride) or a value; beta == 0 does not read the output; alpha == 0 does not read the
// inputs.

#include "blas.cuh"

// ---- level 1 ----

// y = alpha x + y.
template <typename E> __device__ void axpy(int64_t n, Sc alpha, Op x, Op y, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        E a = scalar<E>(alpha, bi);
        if (is_zero(a)) continue;
        const char* xb = base(x, bi);
        char* yb = base(y, bi);
        int64_t x0 = start(n, x.ld), y0 = start(n, y.ld);
        GRID_LOOP(i, n) {
            int64_t yi = y0 + i * y.ld;
            E v = fma_(a, ld<E>(xb, x.type, x0 + i * x.ld), ld<E>(yb, y.type, yi));
            st<E>(yb, y.type, yi, v);
        }
    }
}

// x = alpha x; a real alpha scales a complex x's parts.
template <typename E> __device__ void scal(int64_t n, Sc alpha, Op x, int64_t batch) {
    bool real = is_real_type(alpha.type);
    BATCH_LOOP(bi, batch) {
        E a = scalar<E>(alpha, bi);
        char* xb = base(x, bi);
        GRID_LOOP(i, n) {
            int64_t xi = i * x.ld;
            E v = ld<E>(xb, x.type, xi);
            st<E>(xb, x.type, xi, real ? scale_real(re(a), v) : a * v);
        }
    }
}

// x = c x + s y, y = c y - conj(s) x; c real, s real (scaling the parts) or of x's type.
template <typename E> __device__ void rot(int64_t n, Op x, Op y, Sc c, Sc s, int64_t batch) {
    bool s_real = is_real_type(s.type);
    BATCH_LOOP(bi, batch) {
        E cc = scalar<E>(c, bi), ss = scalar<E>(s, bi);
        char* xb = base(x, bi);
        char* yb = base(y, bi);
        int64_t x0 = start(n, x.ld), y0 = start(n, y.ld);
        GRID_LOOP(i, n) {
            int64_t xi = x0 + i * x.ld, yi = y0 + i * y.ld;
            E tx = ld<E>(xb, x.type, xi), ty = ld<E>(yb, y.type, yi);
            E nx, ny;
            if (s_real) {
                nx = scale_real(re(cc), tx) + scale_real(re(ss), ty);
                ny = scale_real(re(cc), ty) - scale_real(re(ss), tx);
            } else {
                nx = scale_real(re(cc), tx) + ss * ty;
                ny = scale_real(re(cc), ty) - conj_(ss) * tx;
            }
            st<E>(xb, x.type, xi, nx);
            st<E>(yb, y.type, yi, ny);
        }
    }
}

// The five values of a host's rotm param (flag, h11, h21, h12, h22).
struct Param5 {
    double v[5];
};
// The modified Givens rotation of param (rocBLAS's rotm kernel: flag -2 does nothing); a null param.p takes the
// host's `hp` for every batch.
template <typename E> __device__ void rotm(int64_t n, Op x, Op y, Op param, Param5 hp, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        const char* pb = base(param, bi);
        E v[5];
        for (int i = 0; i < 5; i++) v[i] = pb ? ld<E>(pb, param.type, i) : E(hp.v[i]);
        E flag = v[0];
        if (re(flag) == -2) continue;
        E h11 = v[1], h21 = v[2], h12 = v[3], h22 = v[4];
        char* xb = base(x, bi);
        char* yb = base(y, bi);
        int64_t x0 = start(n, x.ld), y0 = start(n, y.ld);
        GRID_LOOP(i, n) {
            int64_t xi = x0 + i * x.ld, yi = y0 + i * y.ld;
            E w = ld<E>(xb, x.type, xi), z = ld<E>(yb, y.type, yi);
            E nx, ny;
            if (re(flag) < 0) {
                nx = w * h11 + z * h12;
                ny = w * h21 + z * h22;
            } else if (re(flag) == 0) {
                nx = w + z * h12;
                ny = w * h21 + z;
            } else {
                nx = w * h11 + z;
                ny = -w + h22 * z;
            }
            st<E>(xb, x.type, xi, nx);
            st<E>(yb, y.type, yi, ny);
        }
    }
}

#define LEVEL1(E)                                                                                                   \
    extern "C" __global__ void zl_axpy_##E(int64_t n, Sc alpha, Op x, Op y, int64_t batch) {                        \
        axpy<E>(n, alpha, x, y, batch);                                                                             \
    }                                                                                                               \
    extern "C" __global__ void zl_scal_##E(int64_t n, Sc alpha, Op x, int64_t batch) { scal<E>(n, alpha, x, batch); } \
    extern "C" __global__ void zl_rot_##E(int64_t n, Op x, Op y, Sc cs, Sc sn, int64_t batch) {                       \
        rot<E>(n, x, y, cs, sn, batch);                                                                             \
    }
LEVEL1(h)
LEVEL1(s)
LEVEL1(d)
LEVEL1(c)
LEVEL1(z)
extern "C" __global__ void zl_rotm_s(int64_t n, Op x, Op y, Op param, Param5 hp, int64_t batch) {
    rotm<s>(n, x, y, param, hp, batch);
}
extern "C" __global__ void zl_rotm_d(int64_t n, Op x, Op y, Op param, Param5 hp, int64_t batch) {
    rotm<d>(n, x, y, param, hp, batch);
}

// y = x (swap: exchanged), element by element of `bytes` bytes.
template <typename W> __device__ void copy_swap(int64_t n, Op x, Op y, int swap, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        W* xb = reinterpret_cast<W*>(base(x, bi));
        W* yb = reinterpret_cast<W*>(base(y, bi));
        int64_t x0 = start(n, x.ld), y0 = start(n, y.ld);
        GRID_LOOP(i, n) {
            int64_t xi = x0 + i * x.ld, yi = y0 + i * y.ld;
            W v = xb[xi];
            if (swap) xb[xi] = yb[yi];
            yb[yi] = v;
        }
    }
}
struct __align__(16) W16 {
    double a, b;
};
extern "C" __global__ void zl_copy(int64_t n, Op x, Op y, int swap, int64_t batch) {
    switch (esize(x.type)) {
    case 1: copy_swap<uint8_t>(n, x, y, swap, batch); break;
    case 2: copy_swap<uint16_t>(n, x, y, swap, batch); break;
    case 4: copy_swap<uint32_t>(n, x, y, swap, batch); break;
    case 8: copy_swap<uint64_t>(n, x, y, swap, batch); break;
    default: copy_swap<W16>(n, x, y, swap, batch); break;
    }
}

// ---- reductions: `blocks` blocks a batch write partial results to the workspace, then one block a batch reduces
// them ----

template <typename E> __device__ E block_sum(E v) {
    __shared__ unsigned char raw[1024 * sizeof(E)];
    E* buf = reinterpret_cast<E*>(raw);
    buf[threadIdx.x] = v;
    __syncthreads();
    for (unsigned w = blockDim.x / 2; w > 0; w /= 2) {
        if (threadIdx.x < w) buf[threadIdx.x] = buf[threadIdx.x] + buf[threadIdx.x + w];
        __syncthreads();
    }
    E r = buf[0];
    __syncthreads();
    return r;
}

// Partial sums of x_i y_i (x conjugated with `conj`), or of |x_i|^2 (nrm2: `kind` 1) or |re x_i| + |im x_i| (asum:
// `kind` 2), into work[batch * blocks + block].
template <typename E> __device__ void dot_partial(int64_t n, Op x, Op y, int conj, int kind, E* work, int64_t batch) {
    int64_t blocks = gridDim.x;
    BATCH_LOOP(bi, batch) {
        const char* xb = base(x, bi);
        const char* yb = kind == 0 ? base(y, bi) : nullptr;
        int64_t x0 = start(n, x.ld), y0 = kind == 0 ? start(n, y.ld) : 0;
        E acc = zero<E>();
        for (int64_t i = blockIdx.x * (int64_t)blockDim.x + threadIdx.x; i < n; i += blocks * blockDim.x) {
            E xi = ld<E>(xb, x.type, x0 + i * x.ld);
            if (kind == 0) {
                if (conj) xi = conj_(xi);
                acc = fma_(xi, ld<E>(yb, y.type, y0 + i * y.ld), acc);
            } else if (kind == 1) {
                acc = acc + abs2(xi);
            } else {
                acc = acc + abs1(xi);
            }
        }
        E sum = block_sum(acc);
        if (threadIdx.x == 0) work[bi * blocks + blockIdx.x] = sum;
    }
}

// result[batch] (of `rtype`) = the sum of the batch's `blocks` partials (nrm2: its square root).
template <typename E> __device__ void dot_final(const E* work, int64_t blocks, int sqrt_, Op result, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        E acc = zero<E>();
        for (int64_t i = threadIdx.x; i < blocks; i += blockDim.x) acc = acc + work[bi * blocks + i];
        E sum = block_sum(acc);
        if (threadIdx.x == 0) {
            if (sqrt_) sum = sqrt_real(sum);
            st<E>(base(result, 0), result.type, bi * result.ld, sum);
        }
    }
}

#define REDUCE(E)                                                                                                   \
    extern "C" __global__ void zl_dot_partial_##E(int64_t n, Op x, Op y, int conj, int kind, E* work,              \
                                                  int64_t batch) {                                                  \
        dot_partial<E>(n, x, y, conj, kind, work, batch);                                                           \
    }                                                                                                               \
    extern "C" __global__ void zl_dot_final_##E(const E* work, int64_t blocks, int sqrt_, Op result, int64_t batch) { \
        dot_final<E>(work, blocks, sqrt_, result, batch);                                                           \
    }
REDUCE(h)
REDUCE(s)
REDUCE(d)
REDUCE(c)
REDUCE(z)

// iamax / iamin: the first index (1-based) of the largest (smallest) |re| + |im|; partials as rocBLAS's
// rocblas_index_value_t (an index and a value of the real type R), the result an int32 or int64 index.
template <typename R> struct IndexValue {
    int64_t index;
    R value;
};
template <typename R> __device__ inline bool better(int64_t i, R v, int64_t j, R w, int min) {
    if (j == 0) return i != 0;
    if (i == 0) return false;
    if (min ? v < w : v > w) return true;
    return v == w && i < j;
}
template <typename R> __device__ IndexValue<R> block_best(IndexValue<R> v, int min) {
    __shared__ int64_t idx[1024];
    __shared__ R val[1024];
    idx[threadIdx.x] = v.index;
    val[threadIdx.x] = v.value;
    __syncthreads();
    for (unsigned w = blockDim.x / 2; w > 0; w /= 2) {
        if (threadIdx.x < w && better(idx[threadIdx.x + w], val[threadIdx.x + w], idx[threadIdx.x], val[threadIdx.x], min)) {
            idx[threadIdx.x] = idx[threadIdx.x + w];
            val[threadIdx.x] = val[threadIdx.x + w];
        }
        __syncthreads();
    }
    IndexValue<R> r{idx[0], val[0]};
    __syncthreads();
    return r;
}
// A partial result in the workspace, laid out as rocblas_index_value_t<R> (an int index: `wide` 0) or
// rocblas_index_64_value_t<R> (an int64 one): the value after the index, aligned to its size.
template <typename R> __device__ inline int64_t iv_size(int wide) { return (wide || sizeof(R) == 8) ? 16 : 8; }
template <typename R> __device__ inline void iv_put(char* w, int wide, IndexValue<R> v) {
    if (wide)
        *reinterpret_cast<int64_t*>(w) = v.index;
    else
        *reinterpret_cast<int32_t*>(w) = (int32_t)v.index;
    *reinterpret_cast<R*>(w + iv_size<R>(wide) / 2) = v.value;
}
template <typename R> __device__ inline IndexValue<R> iv_get(const char* w, int wide) {
    int64_t i = wide ? *reinterpret_cast<const int64_t*>(w) : *reinterpret_cast<const int32_t*>(w);
    return {i, *reinterpret_cast<const R*>(w + iv_size<R>(wide) / 2)};
}
// x's elements are of x.type, complex ones measured by |re| + |im| in R.
template <typename E, typename R>
__device__ void amax_partial(int64_t n, Op x, int min, char* work, int wide, int64_t batch) {
    int64_t blocks = gridDim.x;
    BATCH_LOOP(bi, batch) {
        const char* xb = base(x, bi);
        IndexValue<R> best{0, R(0)};
        for (int64_t i = blockIdx.x * (int64_t)blockDim.x + threadIdx.x; i < n; i += blocks * blockDim.x) {
            R v = re(abs1(ld<E>(xb, x.type, i * x.ld)));
            if (better(i + 1, v, best.index, best.value, min)) best = {i + 1, v};
        }
        IndexValue<R> r = block_best(best, min);
        if (threadIdx.x == 0) iv_put(work + (bi * blocks + blockIdx.x) * iv_size<R>(wide), wide, r);
    }
}
template <typename R>
__device__ void amax_final(const char* work, int wide, int64_t blocks, int min, Op result, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        IndexValue<R> best{0, R(0)};
        for (int64_t i = threadIdx.x; i < blocks; i += blockDim.x) {
            IndexValue<R> v = iv_get<R>(work + (bi * blocks + i) * iv_size<R>(wide), wide);
            if (better(v.index, v.value, best.index, best.value, min)) best = v;
        }
        IndexValue<R> r = block_best(best, min);
        if (threadIdx.x == 0) {
            char* out = base(result, 0);
            if (result.type == T_I64)
                reinterpret_cast<int64_t*>(out)[bi * result.ld] = r.index;
            else
                reinterpret_cast<int32_t*>(out)[bi * result.ld] = (int32_t)r.index;
        }
    }
}
#define AMAX(E, R)                                                                                                  \
    extern "C" __global__ void zl_amax_partial_##E(int64_t n, Op x, int min, char* work, int wide, int64_t batch) { \
        amax_partial<E, R>(n, x, min, work, wide, batch);                                                           \
    }
AMAX(s, float)
AMAX(d, double)
AMAX(c, float)
AMAX(z, double)
extern "C" __global__ void zl_amax_final_s(const char* work, int wide, int64_t blocks, int min, Op result,
                                          int64_t batch) {
    amax_final<float>(work, wide, blocks, min, result, batch);
}
extern "C" __global__ void zl_amax_final_d(const char* work, int wide, int64_t blocks, int min, Op result,
                                          int64_t batch) {
    amax_final<double>(work, wide, blocks, min, result, batch);
}

// ---- rotg, rotmg (one thread a batch; rot_calc.h, as rocBLAS computes them) ----

template <typename T, typename U> __device__ void rotg_k(Op a, Op b, Op c, Op s, int64_t batch) {
    int64_t bi = blockIdx.x * (int64_t)blockDim.x + threadIdx.x;
    if (bi >= batch) return;
    zl_rotg_calc(*reinterpret_cast<T*>(base(a, bi)), *reinterpret_cast<T*>(base(b, bi)),
                 *reinterpret_cast<U*>(base(c, bi)), *reinterpret_cast<T*>(base(s, bi)));
}
extern "C" __global__ void zl_rotg_s(Op a, Op b, Op c, Op s, int64_t batch) { rotg_k<float, float>(a, b, c, s, batch); }
extern "C" __global__ void zl_rotg_d(Op a, Op b, Op c, Op s, int64_t batch) { rotg_k<double, double>(a, b, c, s, batch); }
extern "C" __global__ void zl_rotg_c(Op a, Op b, Op c, Op s, int64_t batch) {
    rotg_k<zl_complex<float>, float>(a, b, c, s, batch);
}
extern "C" __global__ void zl_rotg_z(Op a, Op b, Op c, Op s, int64_t batch) {
    rotg_k<zl_complex<double>, double>(a, b, c, s, batch);
}
template <typename T> __device__ void rotmg_k(Op d1, Op d2, Op x1, Op y1, Op param, int64_t batch) {
    int64_t bi = blockIdx.x * (int64_t)blockDim.x + threadIdx.x;
    if (bi >= batch) return;
    zl_rotmg_calc(*reinterpret_cast<T*>(base(d1, bi)), *reinterpret_cast<T*>(base(d2, bi)),
                  *reinterpret_cast<T*>(base(x1, bi)), *reinterpret_cast<const T*>(base(y1, bi)),
                  reinterpret_cast<T*>(base(param, bi)));
}
extern "C" __global__ void zl_rotmg_s(Op d1, Op d2, Op x1, Op y1, Op param, int64_t batch) {
    rotmg_k<float>(d1, d2, x1, y1, param, batch);
}
extern "C" __global__ void zl_rotmg_d(Op d1, Op d2, Op x1, Op y1, Op param, int64_t batch) {
    rotmg_k<double>(d1, d2, x1, y1, param, batch);
}

// ---- level 2 ----

// y = alpha op(A) x + beta y, op(A) m x n of A (trans 0 none, 1 transpose, 2 conjugate transpose). Transposed: a
// warp a y element; else a thread one.
template <typename E>
__device__ void gemv(int trans, int64_t m, int64_t n, Sc alpha, Op A, Op x, Sc beta, Op y, int64_t batch) {
    int64_t rows = trans ? n : m, cols = trans ? m : n;
    BATCH_LOOP(bi, batch) {
        E a = scalar<E>(alpha, bi), bt = scalar<E>(beta, bi);
        const char* Ab = base(A, bi);
        const char* xb = base(x, bi);
        char* yb = base(y, bi);
        int64_t x0 = start(cols, x.ld), y0 = start(rows, y.ld);
        if (trans == 0) {
            GRID_LOOP(i, rows) {
                E acc = zero<E>();
                if (!is_zero(a))
                    for (int64_t j = 0; j < cols; j++)
                        acc = fma_(ld<E>(Ab, A.type, i + j * A.ld), ld<E>(xb, x.type, x0 + j * x.ld), acc);
                int64_t yi = y0 + i * y.ld;
                E v = a * acc;
                if (!is_zero(bt)) v = v + bt * ld<E>(yb, y.type, yi);
                st<E>(yb, y.type, yi, v);
            }
        } else {
            int lane = threadIdx.x & 31;
            int64_t warp = (blockIdx.x * (int64_t)blockDim.x + threadIdx.x) >> 5;
            int64_t warps = ((int64_t)gridDim.x * blockDim.x) >> 5;
            for (int64_t i = warp; i < rows; i += warps) {
                E acc = zero<E>();
                if (!is_zero(a))
                    for (int64_t j = lane; j < cols; j += 32) {
                        E aij = ld<E>(Ab, A.type, j + i * A.ld);
                        if (trans == 2) aij = conj_(aij);
                        acc = fma_(aij, ld<E>(xb, x.type, x0 + j * x.ld), acc);
                    }
                acc = warp_sum(acc);
                if (lane == 0) {
                    int64_t yi = y0 + i * y.ld;
                    E v = a * acc;
                    if (!is_zero(bt)) v = v + bt * ld<E>(yb, y.type, yi);
                    st<E>(yb, y.type, yi, v);
                }
            }
        }
    }
}

// A = alpha x y^T + A (y conjugated with `conj`), A m x n.
template <typename E> __device__ void ger(int conj, int64_t m, int64_t n, Sc alpha, Op x, Op y, Op A, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        E a = scalar<E>(alpha, bi);
        if (is_zero(a)) continue;
        const char* xb = base(x, bi);
        const char* yb = base(y, bi);
        char* Ab = base(A, bi);
        int64_t x0 = start(m, x.ld), y0 = start(n, y.ld);
        GRID_LOOP(t, m * n) {
            int64_t i = t % m, j = t / m;
            E yj = ld<E>(yb, y.type, y0 + j * y.ld);
            if (conj) yj = conj_(yj);
            int64_t ai = i + j * A.ld;
            st<E>(Ab, A.type, ai, fma_(a * ld<E>(xb, x.type, x0 + i * x.ld), yj, ld<E>(Ab, A.type, ai)));
        }
    }
}

// The element (i, j) of the symmetric (Hermitian: `herm`) matrix of A's `upper` (else lower) triangle.
template <typename E> __device__ inline E sym_at(const char* Ab, const Op& A, int upper, int herm, int64_t i, int64_t j) {
    bool stored = upper ? i <= j : i >= j;
    E v = stored ? ld<E>(Ab, A.type, i + j * A.ld) : ld<E>(Ab, A.type, j + i * A.ld);
    if (herm) {
        if (i == j) v = real_part(v);
        else if (!stored) v = conj_(v);
    }
    return v;
}

// y = alpha A x + beta y, A symmetric (Hermitian) of order n.
template <typename E>
__device__ void symv(int herm, int upper, int64_t n, Sc alpha, Op A, Op x, Sc beta, Op y, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        E a = scalar<E>(alpha, bi), bt = scalar<E>(beta, bi);
        const char* Ab = base(A, bi);
        const char* xb = base(x, bi);
        char* yb = base(y, bi);
        int64_t x0 = start(n, x.ld), y0 = start(n, y.ld);
        GRID_LOOP(i, n) {
            E acc = zero<E>();
            if (!is_zero(a))
                for (int64_t j = 0; j < n; j++)
                    acc = fma_(sym_at<E>(Ab, A, upper, herm, i, j), ld<E>(xb, x.type, x0 + j * x.ld), acc);
            int64_t yi = y0 + i * y.ld;
            E v = a * acc;
            if (!is_zero(bt)) v = v + bt * ld<E>(yb, y.type, yi);
            st<E>(yb, y.type, yi, v);
        }
    }
}

// A's triangle += alpha x y^T + alpha y x^T (two) or alpha x x^T (her, her2: conjugates, and alpha's conjugate in
// the second term; the diagonal's imaginary parts zeroed).
template <typename E>
__device__ void syr2(int herm, int two, int upper, int64_t n, Sc alpha, Op x, Op y, Op A, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        E a = scalar<E>(alpha, bi);
        if (is_zero(a)) continue;
        const char* xb = base(x, bi);
        const char* yb = two ? base(y, bi) : nullptr;
        char* Ab = base(A, bi);
        int64_t x0 = start(n, x.ld), y0 = two ? start(n, y.ld) : 0;
        GRID_LOOP(t, n * n) {
            int64_t i = t % n, j = t / n;
            if (upper ? i > j : i < j) continue;
            E xi = ld<E>(xb, x.type, x0 + i * x.ld), xj = ld<E>(xb, x.type, x0 + j * x.ld);
            int64_t ai = i + j * A.ld;
            E v = ld<E>(Ab, A.type, ai);
            if (two) {
                E yi = ld<E>(yb, y.type, y0 + i * y.ld), yj = ld<E>(yb, y.type, y0 + j * y.ld);
                if (herm) v = v + a * xi * conj_(yj) + conj_(a) * yi * conj_(xj);
                else v = v + a * xi * yj + a * yi * xj;
            } else {
                v = herm ? v + a * xi * conj_(xj) : fma_(a * xi, xj, v);
            }
            if (herm && i == j) v = real_part(v);
            st<E>(Ab, A.type, ai, v);
        }
    }
}

// The element (i, j) of op(A), A triangular (`upper`, `unit` diagonal) of order n (op: 0 none, 1 T, 2 C).
template <typename E>
__device__ inline E tri_at(const char* Ab, const Op& A, int upper, int trans, int unit, int64_t i, int64_t j) {
    int64_t r = trans ? j : i, c = trans ? i : j;
    if (upper ? r > c : r < c) return zero<E>();
    if (r == c && unit) return one<E>();
    E v = ld<E>(Ab, A.type, r + c * A.ld);
    return trans == 2 ? conj_(v) : v;
}

// w = op(A) x (trmv's first pass, into workspace of stride ws a batch), then trmv_copy writes it to x.
template <typename E>
__device__ void trmv(int upper, int trans, int unit, int64_t n, Op A, Op x, E* w, int64_t ws, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        const char* Ab = base(A, bi);
        const char* xb = base(x, bi);
        int64_t x0 = start(n, x.ld);
        GRID_LOOP(i, n) {
            bool eff_upper = upper != (trans != 0);
            int64_t lo = eff_upper ? i : 0, hi = eff_upper ? n : i + 1;
            E acc = zero<E>();
            for (int64_t j = lo; j < hi; j++)
                acc = fma_(tri_at<E>(Ab, A, upper, trans, unit, i, j), ld<E>(xb, x.type, x0 + j * x.ld), acc);
            w[bi * ws + i] = acc;
        }
    }
}
template <typename E> __device__ void trmv_copy(int64_t n, const E* w, int64_t ws, Op x, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        char* xb = base(x, bi);
        int64_t x0 = start(n, x.ld);
        GRID_LOOP(i, n) st<E>(xb, x.type, x0 + i * x.ld, w[bi * ws + i]);
    }
}

// x = op(A)^-1 x, one block a batch: a column sweep of op(A)'s effective triangle.
template <typename E> __device__ void trsv(int upper, int trans, int unit, int64_t n, Op A, Op x, int64_t batch) {
    for (int64_t bi = blockIdx.x; bi < batch; bi += gridDim.x) {
        const char* Ab = base(A, bi);
        char* xb = base(x, bi);
        int64_t x0 = start(n, x.ld);
        bool lower = upper == (trans != 0);
        for (int64_t s = 0; s < n; s++) {
            int64_t i = lower ? s : n - 1 - s;
            __shared__ unsigned char raw[sizeof(E)];
            E& xi = *reinterpret_cast<E*>(raw);
            if (threadIdx.x == 0) {
                E v = ld<E>(xb, x.type, x0 + i * x.ld);
                if (!unit) v = v / tri_at<E>(Ab, A, upper, trans, 0, i, i);
                st<E>(xb, x.type, x0 + i * x.ld, v);
                xi = v;
            }
            __syncthreads();
            E v = xi;
            int64_t lo = lower ? i + 1 : 0, hi = lower ? n : i;
            for (int64_t k = lo + threadIdx.x; k < hi; k += blockDim.x) {
                int64_t xk = x0 + k * x.ld;
                st<E>(xb, x.type, xk, ld<E>(xb, x.type, xk) - tri_at<E>(Ab, A, upper, trans, unit, k, i) * v);
            }
            __syncthreads();
        }
    }
}

#define LEVEL2(E)                                                                                                   \
    extern "C" __global__ void zl_gemv_##E(int trans, int64_t m, int64_t n, Sc alpha, Op A, Op x, Sc beta, Op y,    \
                                           int64_t batch) {                                                         \
        gemv<E>(trans, m, n, alpha, A, x, beta, y, batch);                                                          \
    }                                                                                                               \
    extern "C" __global__ void zl_ger_##E(int conj, int64_t m, int64_t n, Sc alpha, Op x, Op y, Op A, int64_t batch) { \
        ger<E>(conj, m, n, alpha, x, y, A, batch);                                                                  \
    }                                                                                                               \
    extern "C" __global__ void zl_symv_##E(int herm, int upper, int64_t n, Sc alpha, Op A, Op x, Sc beta, Op y,     \
                                           int64_t batch) {                                                         \
        symv<E>(herm, upper, n, alpha, A, x, beta, y, batch);                                                       \
    }                                                                                                               \
    extern "C" __global__ void zl_syr2_##E(int herm, int two, int upper, int64_t n, Sc alpha, Op x, Op y, Op A,     \
                                           int64_t batch) {                                                         \
        syr2<E>(herm, two, upper, n, alpha, x, y, A, batch);                                                        \
    }                                                                                                               \
    extern "C" __global__ void zl_trmv_##E(int upper, int trans, int unit, int64_t n, Op A, Op x, E* w, int64_t ws, \
                                           int64_t batch) {                                                         \
        trmv<E>(upper, trans, unit, n, A, x, w, ws, batch);                                                         \
    }                                                                                                               \
    extern "C" __global__ void zl_trmv_copy_##E(int64_t n, const E* w, int64_t ws, Op x, int64_t batch) {          \
        trmv_copy<E>(n, w, ws, x, batch);                                                                           \
    }                                                                                                               \
    extern "C" __global__ void zl_trsv_##E(int upper, int trans, int unit, int64_t n, Op A, Op x, int64_t batch) {  \
        trsv<E>(upper, trans, unit, n, A, x, batch);                                                                \
    }
LEVEL2(s)
LEVEL2(d)
LEVEL2(c)
LEVEL2(z)
// Half and bfloat16 gemv (rocBLAS's hshgemv, hssgemv, tstgemv, tssgemv) compute in float.
extern "C" __global__ void zl_gemv_h(int trans, int64_t m, int64_t n, Sc alpha, Op A, Op x, Sc beta, Op y,
                                     int64_t batch) {
    gemv<s>(trans, m, n, alpha, A, x, beta, y, batch);
}

// ---- level 3 ----

// How an operand of the generic GEMM is read: a general matrix, the symmetric or Hermitian matrix of a triangle, or
// a triangle (zero outside it, unit diagonal with `unit`).
enum Mode { GENERAL = 0, SYMMETRIC = 1, HERMITIAN = 2, TRIANGULAR = 3 };
struct Shape {
    int mode, upper, unit, pad;
};

// The element (r, c) of the stored matrix M as `shape` reads it.
template <typename E> __device__ inline E shaped(const char* Mb, const Op& M, Shape sh, int64_t r, int64_t c) {
    switch (sh.mode) {
    case SYMMETRIC: return sym_at<E>(Mb, M, sh.upper, 0, r, c);
    case HERMITIAN: return sym_at<E>(Mb, M, sh.upper, 1, r, c);
    case TRIANGULAR:
        if (sh.upper ? r > c : r < c) return zero<E>();
        if (r == c && sh.unit) return one<E>();
        return ld<E>(Mb, M.type, r + c * M.ld);
    default: return ld<E>(Mb, M.type, r + c * M.ld);
    }
}

// The element (i, l) of op(M) (op 0 none, 1 T, 2 C).
template <typename E> __device__ inline E op_at(const char* Mb, const Op& M, Shape sh, int op, int64_t i, int64_t l) {
    if (op == 0) return shaped<E>(Mb, M, sh, i, l);
    E v = shaped<E>(Mb, M, sh, l, i);
    return op == 2 ? conj_(v) : v;
}

// C = alpha op(A) op(B) + beta C, op(A) m x k, op(B) k x n, over C's `fill` (0 all, 1 upper, 2 lower). `herm` bit 0:
// the diagonal's imaginary parts zeroed (Hermitian C); bit 1: alpha conjugated (her2k's second product). 64 x 64 tiles of C, 256 threads of 4 x 4 elements.
#define GEMM_BM 64
#define GEMM_BN 64
#define GEMM_BK 8
template <typename E>
__device__ void gemm(int ta, int tb, int64_t m, int64_t n, int64_t k, Sc alpha, Op A, Shape sa, Op B, Shape sb,
                     Sc beta, Op C, int fill, int herm, int64_t batch) {
    __shared__ unsigned char rawA[GEMM_BK * GEMM_BM * sizeof(E)], rawB[GEMM_BK * GEMM_BN * sizeof(E)];
    E(*As)[GEMM_BM] = reinterpret_cast<E(*)[GEMM_BM]>(rawA);
    E(*Bs)[GEMM_BN] = reinterpret_cast<E(*)[GEMM_BN]>(rawB);
    int tx = threadIdx.x % 16, ty = threadIdx.x / 16;
    int64_t row0 = blockIdx.x * (int64_t)GEMM_BM, col0 = blockIdx.y * (int64_t)GEMM_BN;
    // Tiles of C wholly outside the filled triangle do nothing.
    if (fill == 1 && row0 > col0 + GEMM_BN - 1) return;
    if (fill == 2 && col0 > row0 + GEMM_BM - 1) return;
    for (int64_t bi = blockIdx.z; bi < batch; bi += gridDim.z) {
        E a = scalar<E>(alpha, bi), bt = scalar<E>(beta, bi);
        if (herm & 2) a = conj_(a);
        const char* Ab = base(A, bi);
        const char* Bb = base(B, bi);
        char* Cb = base(C, bi);
        E acc[4][4];
#pragma unroll
        for (int i = 0; i < 4; i++)
#pragma unroll
            for (int j = 0; j < 4; j++) acc[i][j] = zero<E>();
        if (!is_zero(a)) {
            for (int64_t l0 = 0; l0 < k; l0 += GEMM_BK) {
                for (int t = threadIdx.x; t < GEMM_BK * GEMM_BM; t += blockDim.x) {
                    int li = t / GEMM_BM, ri = t % GEMM_BM;
                    int64_t r = row0 + ri, l = l0 + li;
                    As[li][ri] = (r < m && l < k) ? op_at<E>(Ab, A, sa, ta, r, l) : zero<E>();
                    int64_t c = col0 + ri;
                    // B is read as op(B)(l, c): for op none, B(l, c).
                    Bs[li][ri] = (c < n && l < k) ? op_at<E>(Bb, B, sb, tb, l, c) : zero<E>();
                }
                __syncthreads();
#pragma unroll
                for (int l = 0; l < GEMM_BK; l++) {
                    E av[4], bv[4];
#pragma unroll
                    for (int i = 0; i < 4; i++) av[i] = As[l][ty + 16 * i];
#pragma unroll
                    for (int j = 0; j < 4; j++) bv[j] = Bs[l][tx + 16 * j];
#pragma unroll
                    for (int i = 0; i < 4; i++)
#pragma unroll
                        for (int j = 0; j < 4; j++) acc[i][j] = fma_(av[i], bv[j], acc[i][j]);
                }
                __syncthreads();
            }
        }
#pragma unroll
        for (int i = 0; i < 4; i++)
#pragma unroll
            for (int j = 0; j < 4; j++) {
                int64_t r = row0 + ty + 16 * i, c = col0 + tx + 16 * j;
                if (r >= m || c >= n) continue;
                if (fill == 1 && r > c) continue;
                if (fill == 2 && r < c) continue;
                int64_t ci = r + c * C.ld;
                E v = a * acc[i][j];
                if (!is_zero(bt)) v = v + bt * ld<E>(Cb, C.type, ci);
                if ((herm & 1) && r == c) v = real_part(v);
                st<E>(Cb, C.type, ci, v);
            }
    }
}

// Small triangular blocks (order at most 32, the side's dimension): B (or C, from B) = alpha op(A) B, B op(A)
// (trmm), or alpha op(A)^-1 B, alpha B op(A)^-1 (trsm). A block of 32 x 32 threads: A's block in shared memory, each
// thread column (left) or row (right) of B a vector of the block.
#define TRI_NB 32
template <typename E>
__device__ void tri_small(int solve, int left, int upper, int trans, int unit, int64_t m, int64_t n, Sc alpha, Op A,
                          Op B, Op C, int64_t batch) {
    __shared__ unsigned char rawT[TRI_NB * TRI_NB * sizeof(E)], rawX[TRI_NB * TRI_NB * sizeof(E)];
    E(*T)[TRI_NB] = reinterpret_cast<E(*)[TRI_NB]>(rawT);  // T[i][j] = op(A)(i, j)
    E(*X)[TRI_NB] = reinterpret_cast<E(*)[TRI_NB]>(rawX);  // X[v][e]: element e of vector v
    int64_t order = left ? m : n, vectors = left ? n : m;
    int e = threadIdx.x, v = threadIdx.y;
    for (int64_t bi = blockIdx.z; bi < batch; bi += gridDim.z) {
        E a = scalar<E>(alpha, bi);
        const char* Ab = base(A, bi);
        const char* Bb = base(B, bi);
        char* Cb = base(C, bi);
        if (e < order && v < order) T[e][v] = tri_at<E>(Ab, A, upper, trans, unit, e, v);
        __syncthreads();
        for (int64_t v0 = blockIdx.x * (int64_t)TRI_NB; v0 < vectors; v0 += gridDim.x * (int64_t)TRI_NB) {
            int64_t vec = v0 + v;
            // Element e of vector vec: B(e, vec) on the left, B(vec, e) on the right.
            if (vec < vectors && e < order) {
                int64_t bi_ = left ? e + vec * B.ld : vec + e * B.ld;
                X[v][e] = is_zero(a) ? zero<E>() : a * ld<E>(Bb, B.type, bi_);
            }
            __syncthreads();
            if (vec < vectors && e == 0 && !is_zero(a)) {
                E* x = X[v];
                // Effective lower: op(A) lower on the left; on the right X op(A) = B runs over op(A)'s columns:
                // lower op(A) runs backwards.
                bool lower = upper == (trans != 0);
                bool forward = left ? lower : !lower;
                if (solve) {
                    for (int64_t s = 0; s < order; s++) {
                        int64_t i = forward ? s : order - 1 - s;
                        E acc = x[i];
                        for (int64_t q = 0; q < order; q++) {
                            if (q == i) continue;
                            bool before = forward ? q < i : q > i;
                            if (!before) continue;
                            acc = acc - (left ? T[i][q] * x[q] : x[q] * T[q][i]);
                        }
                        x[i] = unit ? acc : acc / T[i][i];
                    }
                } else {
                    // Out of place into the vector, in the order that keeps unread inputs: x = op(A) x on the
                    // left (lower: from the bottom), x = x op(A) on the right (lower: from the left).
                    for (int64_t s = 0; s < order; s++) {
                        int64_t i = left ? (lower ? order - 1 - s : s) : (lower ? s : order - 1 - s);
                        E acc = zero<E>();
                        for (int64_t q = 0; q < order; q++) acc = acc + (left ? T[i][q] * x[q] : x[q] * T[q][i]);
                        x[i] = acc;
                    }
                }
            }
            __syncthreads();
            if (vec < vectors && e < order) {
                int64_t ci = left ? e + vec * C.ld : vec + e * C.ld;
                st<E>(Cb, C.type, ci, X[v][e]);
            }
            __syncthreads();
        }
        __syncthreads();
    }
}

// M (rows x cols, of `upper` / lower triangle with `fill` 1 / 2, else all) = alpha M; the identity with `identity`.
template <typename E>
__device__ void set_matrix(int64_t rows, int64_t cols, int fill, int identity, Sc alpha, Op M, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        char* Mb = base(M, bi);
        E a = scalar<E>(alpha, bi);
        GRID_LOOP(t, rows * cols) {
            int64_t i = t % rows, j = t / rows;
            if (fill == 1 && i > j) continue;
            if (fill == 2 && i < j) continue;
            int64_t mi = i + j * M.ld;
            if (identity) st<E>(Mb, M.type, mi, i == j ? one<E>() : zero<E>());
            else st<E>(Mb, M.type, mi, is_zero(a) ? zero<E>() : a * ld<E>(Mb, M.type, mi));
        }
    }
}

// D = C (rows x cols), of D's type.
template <typename E> __device__ void copy_matrix(int64_t rows, int64_t cols, Op C, Op D, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        const char* Cb = base(C, bi);
        char* Db = base(D, bi);
        GRID_LOOP(t, rows * cols) {
            int64_t i = t % rows, j = t / rows;
            st<E>(Db, D.type, i + j * D.ld, ld<E>(Cb, C.type, i + j * C.ld));
        }
    }
}

#define LEVEL3(E)                                                                                                   \
    extern "C" __global__ void __launch_bounds__(256)                                                              \
        zl_gemm_##E(int ta, int tb, int64_t m, int64_t n, int64_t k, Sc alpha, Op A, Shape sa, Op B, Shape sb,      \
                    Sc beta, Op C, int fill, int herm, int64_t batch) {                                             \
        gemm<E>(ta, tb, m, n, k, alpha, A, sa, B, sb, beta, C, fill, herm, batch);                                  \
    }                                                                                                               \
    extern "C" __global__ void zl_tri_small_##E(int solve, int left, int upper, int trans, int unit, int64_t m,     \
                                                int64_t n, Sc alpha, Op A, Op B, Op C, int64_t batch) {             \
        tri_small<E>(solve, left, upper, trans, unit, m, n, alpha, A, B, C, batch);                                 \
    }                                                                                                               \
    extern "C" __global__ void zl_set_matrix_##E(int64_t rows, int64_t cols, int fill, int identity, Sc alpha, Op M, \
                                                 int64_t batch) {                                                   \
        set_matrix<E>(rows, cols, fill, identity, alpha, M, batch);                                                 \
    }                                                                                                               \
    extern "C" __global__ void zl_copy_matrix_##E(int64_t rows, int64_t cols, Op C, Op D, int64_t batch) {         \
        copy_matrix<E>(rows, cols, C, D, batch);                                                                    \
    }
LEVEL3(s)
LEVEL3(d)
LEVEL3(c)
LEVEL3(z)
// Half and bfloat16 GEMMs accumulate in float, as rocBLAS's (Tensile's HHS and BBS kernels).
extern "C" __global__ void __launch_bounds__(256)
    zl_gemm_h(int ta, int tb, int64_t m, int64_t n, int64_t k, Sc alpha, Op A, Shape sa, Op B, Shape sb, Sc beta,
              Op C, int fill, int herm, int64_t batch) {
    gemm<s>(ta, tb, m, n, k, alpha, A, sa, B, sb, beta, C, fill, herm, batch);
}

// ---- geam_ex: D = the min-plus (op 0) or plus-min (op 1) product of op(A) (m x k) and op(B) (k x n), with beta C
// (rocblas.cu's geam_ex, of rocBLAS's geam_ex_source.hpp, over batches) ----
__device__ inline float geam_min(float a, float b) { return fminf(a, b); }
__device__ inline double geam_min(double a, double b) { return fmin(a, b); }
__device__ inline __half geam_min(__half a, __half b) { return __float2half(fminf(__half2float(a), __half2float(b))); }
template <typename T> __device__ inline T geam_max();
template <> __device__ inline float geam_max<float>() { return 3.402823466e+38f; }
template <> __device__ inline double geam_max<double>() { return 1.7976931348623158e+308; }
template <> __device__ inline __half geam_max<__half>() { return __ushort_as_half(0x7c00); }
template <typename T>
__device__ void geam_ex(int op, int ta, int tb, int64_t m, int64_t n, int64_t k, Sc alpha_s, Op A, Op B, Sc beta_s,
                        Op C, Op D, int64_t batch) {
    const T zero = T(0.f);
    BATCH_LOOP(bi, batch) {
        T alpha = scalar<T>(alpha_s, bi), beta = scalar<T>(beta_s, bi);
        const bool alpha_zero = !(alpha != zero), beta_zero = !(beta != zero), host_alpha = alpha_s.p == nullptr;
        const T* Ab = reinterpret_cast<const T*>(base(A, bi));
        const T* Bb = reinterpret_cast<const T*>(base(B, bi));
        const T* Cb = reinterpret_cast<const T*>(base(C, bi));
        T* Db = reinterpret_cast<T*>(base(D, bi));
        GRID_LOOP(idx, m * n) {
            int64_t i = idx % m, j = idx / m;
            T dc = beta_zero ? zero : beta * Cb[i + j * C.ld];
            T out;
            if (k == 0 || (host_alpha && alpha_zero && op == 1)) {
                out = dc;
            } else if (host_alpha && alpha_zero) {
                out = dc > zero ? zero : dc;
            } else if (op == 0) {
                T acc = geam_max<T>();
                for (int64_t p = 0; p < k; p++) {
                    T a = alpha_zero ? zero : alpha * Ab[ta ? p + i * A.ld : i + p * A.ld];
                    T bb = alpha_zero ? zero : alpha * Bb[tb ? j + p * B.ld : p + j * B.ld];
                    acc = geam_min(a + bb, acc);
                }
                out = geam_min(dc, acc);
            } else {
                T acc = zero;
                for (int64_t p = 0; p < k; p++) {
                    T a = alpha_zero ? zero : alpha * Ab[ta ? p + i * A.ld : i + p * A.ld];
                    T bb = alpha_zero ? zero : alpha * Bb[tb ? j + p * B.ld : p + j * B.ld];
                    acc = acc + geam_min(a, bb);
                }
                out = dc + acc;
            }
            Db[i + j * D.ld] = out;
        }
    }
}
#define GEAM_EX(E, T)                                                                                               \
    extern "C" __global__ void zl_geam_ex_##E(int op, int ta, int tb, int64_t m, int64_t n, int64_t k, Sc alpha,   \
                                              Op A, Op B, Sc beta, Op C, Op D, int64_t batch) {                     \
        geam_ex<T>(op, ta, tb, m, n, k, alpha, A, B, beta, C, D, batch);                                            \
    }
GEAM_EX(h, __half)
GEAM_EX(s, float)
GEAM_EX(d, double)

// ---- numerics: flags[0..3] = has NaN, zero, Inf, denormal (rocBLAS's rocblas_check_numerics_t, its
// rocblas_isnan, rocblas_iszero, rocblas_isinf and rocblas_isdenorm) over a rows x cols matrix (element (i, j) at
// i + j ld; a vector: rows 1, ld its increment), all of it (fill 0) or its upper (1) or lower (2) triangle ----
struct Class {
    bool nan, zero, inf, denorm;
};
__device__ inline Class class16(uint16_t b, uint16_t inf_bits, uint16_t normal_bits) {
    uint16_t a = b & 0x7fff;
    return {a > inf_bits, a == 0, a == inf_bits, a >= 1 && a < normal_bits};
}
template <typename R> __device__ inline Class classf(R v, R normal_min) {
    R a = v < 0 ? -v : v;
    return {isnan(v), v == 0, isinf(v), a > 0 && a < normal_min};
}
__device__ inline Class element_class(const char* p, int type) {
    switch (type) {
    case T_H: return class16(*reinterpret_cast<const uint16_t*>(p), 0x7c00, 0x0400);
    case T_B: return class16(*reinterpret_cast<const uint16_t*>(p), 0x7f80, 0x0080);
    case T_S: return classf(*reinterpret_cast<const float*>(p), 1.17549435e-38f);
    case T_D: return classf(*reinterpret_cast<const double*>(p), 2.2250738585072014e-308);
    case T_C:
    case T_Z: {
        Class r = type == T_C ? classf(reinterpret_cast<const float*>(p)[0], 1.17549435e-38f)
                              : classf(reinterpret_cast<const double*>(p)[0], 2.2250738585072014e-308);
        Class i = type == T_C ? classf(reinterpret_cast<const float*>(p)[1], 1.17549435e-38f)
                              : classf(reinterpret_cast<const double*>(p)[1], 2.2250738585072014e-308);
        return {r.nan || i.nan, r.zero && i.zero, r.inf || i.inf, r.denorm || i.denorm};
    }
    default: return {false, false, false, false};
    }
}
extern "C" __global__ void zl_numerics(int64_t rows, int64_t cols, int fill, Op M, unsigned* flags, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        const char* Mb = base(M, bi);
        GRID_LOOP(idx, rows * cols) {
            int64_t i = idx % rows, j = idx / rows;
            if ((fill == 1 && i > j) || (fill == 2 && i < j)) continue;
            Class k = element_class(Mb + (i + j * M.ld) * esize(M.type), M.type);
            if (k.nan) flags[0] = 1;
            if (k.zero) flags[1] = 1;
            if (k.inf) flags[2] = 1;
            if (k.denorm) flags[3] = 1;
        }
    }
}

// ---- banded and packed level 2 (rocBLAS's gbmv, sbmv, hbmv, tbmv, tbsv, spmv, hpmv, tpmv, tpsv, spr, spr2, hpr,
// hpr2), dgmm and geam, of strided-batched calls ----

// How a banded or packed matrix is stored: a general band (kl sub- and ku superdiagonals, element (i, j) at
// ku + i - j + j lda), the symmetric or Hermitian matrix of a band triangle (k = kl diagonals; upper: (i, j) at
// k + i - j + j lda, lower: at i - j + j lda), a triangular band, or the same three of a packed triangle (upper: (i, j)
// at i + j (j + 1) / 2, lower: at i + (2 n - j - 1) j / 2), as rocBLAS's blas2 kernels read them.
enum BandMode {
    BAND_GENERAL = 0,
    BAND_SYMMETRIC = 1,
    BAND_HERMITIAN = 2,
    BAND_TRIANGULAR = 3,
    PACKED_SYMMETRIC = 4,
    PACKED_HERMITIAN = 5,
    PACKED_TRIANGULAR = 6
};
struct Band {
    int32_t mode, upper, unit, pad;
    int64_t kl, ku;
};

__device__ inline int64_t packed_index(int upper, int64_t n, int64_t r, int64_t c) {
    return upper ? r + c * (c + 1) / 2 : r + (2 * n - c - 1) * c / 2;
}

// The element (r, c) of the stored triangle of a band (of k diagonals) or a packed matrix of order n.
template <typename E>
__device__ inline E stored_at(const char* Ab, const Op& A, const Band& M, int64_t n, int64_t r, int64_t c) {
    if (M.mode >= PACKED_SYMMETRIC) return ld<E>(Ab, A.type, packed_index(M.upper, n, r, c));
    int64_t d = r - c;
    if ((d < 0 ? -d : d) > M.kl) return zero<E>();
    return ld<E>(Ab, A.type, (M.upper ? M.kl + d : d) + c * A.ld);
}

// The element (i, j) of the matrix M (of order n when square).
template <typename E>
__device__ inline E band_at(const char* Ab, const Op& A, const Band& M, int64_t n, int64_t i, int64_t j) {
    switch (M.mode) {
    case BAND_GENERAL: {
        int64_t d = i - j;
        if (d > M.kl || -d > M.ku) return zero<E>();
        return ld<E>(Ab, A.type, M.ku + d + j * A.ld);
    }
    case BAND_TRIANGULAR:
    case PACKED_TRIANGULAR:
        if (M.upper ? i > j : i < j) return zero<E>();
        if (i == j && M.unit) return one<E>();
        return stored_at<E>(Ab, A, M, n, i, j);
    default: {
        // Symmetric or Hermitian: the stored triangle's element, or its transpose's (conjugated); a Hermitian
        // diagonal's real part (rocBLAS's hbmv and hpmv).
        bool stored = M.upper ? i <= j : i >= j;
        E v = stored ? stored_at<E>(Ab, A, M, n, i, j) : stored_at<E>(Ab, A, M, n, j, i);
        if (M.mode == BAND_HERMITIAN || M.mode == PACKED_HERMITIAN) {
            if (i == j) v = real_part(v);
            else if (!stored) v = conj_(v);
        }
        return v;
    }
    }
}

// The element (i, j) of op(M) (op 0 none, 1 T, 2 C).
template <typename E>
__device__ inline E band_op_at(const char* Ab, const Op& A, const Band& M, int trans, int64_t n, int64_t i, int64_t j) {
    if (!trans) return band_at<E>(Ab, A, M, n, i, j);
    E v = band_at<E>(Ab, A, M, n, j, i);
    return trans == 2 ? conj_(v) : v;
}

// The columns [lo, hi) of row i of op(M) (of `cols` columns) that may be nonzero.
__device__ inline void band_columns(const Band& M, int trans, int64_t i, int64_t cols, int64_t& lo, int64_t& hi) {
    if (M.mode >= PACKED_SYMMETRIC) {
        lo = 0;
        hi = cols;
        return;
    }
    int64_t below = M.kl, above = M.kl;
    if (M.mode == BAND_GENERAL) {
        below = trans ? M.ku : M.kl;
        above = trans ? M.kl : M.ku;
    }
    lo = i - below < 0 ? 0 : i - below;
    hi = i + above + 1 < cols ? i + above + 1 : cols;
}

// y = alpha op(M) x + beta y, op(M) of M (m x n, or of order n), a thread a row; a batch with alpha == 0 and
// beta == 1 does nothing, alpha == 0 reads neither M nor x and beta == 0 does not read y (rocBLAS's gbmv, sbmv,
// hbmv, spmv and hpmv kernels).
template <typename E>
__device__ void bmv(Band M, int trans, int64_t m, int64_t n, Sc alpha, Op A, Op x, Sc beta, Op y, int64_t batch) {
    int64_t rows = trans ? n : m, cols = trans ? m : n;
    BATCH_LOOP(bi, batch) {
        E a = scalar<E>(alpha, bi), bt = scalar<E>(beta, bi);
        if (is_zero(a) && is_zero(bt - one<E>())) continue;
        const char* Ab = base(A, bi);
        const char* xb = base(x, bi);
        char* yb = base(y, bi);
        int64_t x0 = start(cols, x.ld), y0 = start(rows, y.ld);
        GRID_LOOP(i, rows) {
            E acc = zero<E>();
            if (!is_zero(a)) {
                int64_t lo, hi;
                band_columns(M, trans, i, cols, lo, hi);
                for (int64_t j = lo; j < hi; j++)
                    acc = fma_(band_op_at<E>(Ab, A, M, trans, n, i, j), ld<E>(xb, x.type, x0 + j * x.ld), acc);
                acc = a * acc;
            }
            int64_t yi = y0 + i * y.ld;
            if (!is_zero(bt)) acc = acc + bt * ld<E>(yb, y.type, yi);
            st<E>(yb, y.type, yi, acc);
        }
    }
}

// x = op(M)^-1 x, M triangular (band or packed) of order n, one block a batch: rocBLAS's tbsv and tpsv substitution,
// forward for an effective lower triangle and backward for an upper one, each solved element subtracted from those
// after it.
template <typename E> __device__ void bsv(Band M, int trans, int64_t n, Op A, Op x, int64_t batch) {
    __shared__ unsigned char raw[sizeof(E)];
    E& xi = *reinterpret_cast<E*>(raw);
    int64_t width = M.mode >= PACKED_SYMMETRIC ? n : M.kl;
    bool lower = M.upper == (trans != 0);
    for (int64_t bi = blockIdx.x; bi < batch; bi += gridDim.x) {
        const char* Ab = base(A, bi);
        char* xb = base(x, bi);
        int64_t x0 = start(n, x.ld);
        for (int64_t s = 0; s < n; s++) {
            int64_t i = lower ? s : n - 1 - s;
            if (threadIdx.x == 0) {
                E v = ld<E>(xb, x.type, x0 + i * x.ld);
                if (!M.unit) v = v / band_op_at<E>(Ab, A, M, trans, n, i, i);
                st<E>(xb, x.type, x0 + i * x.ld, v);
                xi = v;
            }
            __syncthreads();
            E v = xi;
            int64_t lo = lower ? i + 1 : (i - width < 0 ? 0 : i - width);
            int64_t hi = lower ? (i + width + 1 < n ? i + width + 1 : n) : i;
            for (int64_t k = lo + threadIdx.x; k < hi; k += blockDim.x) {
                int64_t xk = x0 + k * x.ld;
                st<E>(xb, x.type, xk, ld<E>(xb, x.type, xk) - band_op_at<E>(Ab, A, M, trans, n, k, i) * v);
            }
            __syncthreads();
        }
    }
}

// The packed triangle AP (of order n) += alpha x x^T (spr), alpha x y^T + alpha y x^T (spr2: `two`), alpha x x^H
// (hpr: `herm`; its diagonal real(AP) + alpha |x_i|^2) or alpha x y^H + conj(alpha) y x^H (hpr2; its diagonal from
// real(AP)), as rocBLAS's spr, spr2, hpr and hpr2 kernels; a batch with alpha == 0 does nothing.
template <typename E>
__device__ void packed_r2(int herm, int two, int upper, int64_t n, Sc alpha, Op x, Op y, Op AP, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        E a = scalar<E>(alpha, bi);
        if (is_zero(a)) continue;
        const char* xb = base(x, bi);
        const char* yb = two ? base(y, bi) : nullptr;
        char* Pb = base(AP, bi);
        int64_t x0 = start(n, x.ld), y0 = two ? start(n, y.ld) : 0;
        GRID_LOOP(t, n * n) {
            int64_t i = t % n, j = t / n;
            if (upper ? i > j : i < j) continue;
            int64_t pi = packed_index(upper, n, i, j);
            E xi = ld<E>(xb, x.type, x0 + i * x.ld), xj = ld<E>(xb, x.type, x0 + j * x.ld);
            E u;
            if (two) {
                E yi = ld<E>(yb, y.type, y0 + i * y.ld), yj = ld<E>(yb, y.type, y0 + j * y.ld);
                u = herm ? a * xi * conj_(yj) + conj_(a) * yi * conj_(xj) : a * xi * yj + a * yi * xj;
            } else {
                u = herm ? (i == j ? a * abs2(xi) : a * xi * conj_(xj)) : a * xi * xj;
            }
            E v = ld<E>(Pb, AP.type, pi);
            st<E>(Pb, AP.type, pi, (herm && i == j ? real_part(v) : v) + u);
        }
    }
}

// C = A diag(x) (right) or diag(x) A (left), A and C m x n (rocBLAS's dgmm kernel).
template <typename E> __device__ void dgmm(int left, int64_t m, int64_t n, Op A, Op x, Op C, int64_t batch) {
    BATCH_LOOP(bi, batch) {
        const char* Ab = base(A, bi);
        const char* xb = base(x, bi);
        char* Cb = base(C, bi);
        int64_t x0 = start(left ? m : n, x.ld);
        GRID_LOOP(t, m * n) {
            int64_t i = t % m, j = t / m;
            E xv = ld<E>(xb, x.type, x0 + (left ? i : j) * x.ld);
            st<E>(Cb, C.type, i + j * C.ld, ld<E>(Ab, A.type, i + j * A.ld) * xv);
        }
    }
}

// The element (i, j) of op(M) of a general matrix.
template <typename E> __device__ inline E geam_at(const char* Mb, const Op& M, int trans, int64_t i, int64_t j) {
    E v = ld<E>(Mb, M.type, trans ? j + i * M.ld : i + j * M.ld);
    return trans == 2 ? conj_(v) : v;
}

// C = alpha op(A) + beta op(B), m x n, as rocBLAS's geam kernels (rocblas_geam_kernels.cpp): `inplace` 1 when C is
// A (C = alpha C + beta op(B), its in-place kernel), 2 when C is B (the same with A and B, alpha and beta exchanged);
// a zero scalar's matrix is not read, both zero write zeros.
template <typename E>
__device__ void geam(int ta, int tb, int64_t m, int64_t n, Sc alpha, Op A, Sc beta, Op B, Op C, int inplace,
                     int64_t batch) {
    BATCH_LOOP(bi, batch) {
        E a = scalar<E>(alpha, bi), b = scalar<E>(beta, bi);
        const char* Ab = base(A, bi);
        const char* Bb = base(B, bi);
        char* Cb = base(C, bi);
        GRID_LOOP(t, m * n) {
            int64_t i = t % m, j = t / m, ci = i + j * C.ld;
            E v;
            if (inplace) {
                // C = s C + r op(M): s, r, M = alpha, beta, B (C is A) or beta, alpha, A (C is B).
                E s = inplace == 1 ? a : b, r = inplace == 1 ? b : a;
                if (is_zero(r)) {
                    v = is_zero(s) ? zero<E>() : s * ld<E>(Cb, C.type, ci);
                } else {
                    E mv = inplace == 1 ? geam_at<E>(Bb, B, tb, i, j) : geam_at<E>(Ab, A, ta, i, j);
                    v = is_zero(s) ? r * mv : r * mv + s * ld<E>(Cb, C.type, ci);
                }
            } else if (is_zero(b)) {
                v = is_zero(a) ? zero<E>() : a * geam_at<E>(Ab, A, ta, i, j);
            } else if (is_zero(a)) {
                v = b * geam_at<E>(Bb, B, tb, i, j);
            } else {
                v = b * geam_at<E>(Bb, B, tb, i, j) + a * geam_at<E>(Ab, A, ta, i, j);
            }
            st<E>(Cb, C.type, ci, v);
        }
    }
}

#define BANDED(E)                                                                                                   \
    extern "C" __global__ void zl_bmv_##E(Band M, int trans, int64_t m, int64_t n, Sc alpha, Op A, Op x, Sc beta,   \
                                          Op y, int64_t batch) {                                                    \
        bmv<E>(M, trans, m, n, alpha, A, x, beta, y, batch);                                                        \
    }                                                                                                               \
    extern "C" __global__ void zl_bsv_##E(Band M, int trans, int64_t n, Op A, Op x, int64_t batch) {                 \
        bsv<E>(M, trans, n, A, x, batch);                                                                           \
    }                                                                                                               \
    extern "C" __global__ void zl_packed_r2_##E(int herm, int two, int upper, int64_t n, Sc alpha, Op x, Op y,      \
                                                Op AP, int64_t batch) {                                             \
        packed_r2<E>(herm, two, upper, n, alpha, x, y, AP, batch);                                                  \
    }                                                                                                               \
    extern "C" __global__ void zl_dgmm_##E(int left, int64_t m, int64_t n, Op A, Op x, Op C, int64_t batch) {       \
        dgmm<E>(left, m, n, A, x, C, batch);                                                                        \
    }                                                                                                               \
    extern "C" __global__ void zl_geam_##E(int ta, int tb, int64_t m, int64_t n, Sc alpha, Op A, Sc beta, Op B,     \
                                           Op C, int inplace, int64_t batch) {                                      \
        geam<E>(ta, tb, m, n, alpha, A, beta, B, C, inplace, batch);                                                \
    }
BANDED(s)
BANDED(d)
BANDED(c)
BANDED(z)
