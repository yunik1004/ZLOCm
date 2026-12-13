// MIOpen's soft margin and multi-class margin losses, and its sum/product and min/max/argmin/argmax reductions
// along one dimension. The losses' float arithmetic is MIOpen's (MIOpenSoftMarginLoss.cpp, MIOpenMultiMarginLoss.cpp)
// as hiprtc compiles it for gfx950, each rounding explicit: ocml's exp and log1p (amd_math.h) and the products and
// sums fused as there. A reduced loss is MIOpen's two phases: each item's loss (over the item count, in float, for
// the mean) into a float of the workspace, then MIOpenReduceSum.cpp's passes adding 256 floats a block until one
// block is left.
#include "amd_math.h"
#include "common.cuh"

#define LOSS_THREADS 256

// MIOpen's `block_reduce` of a block of 256 threads as gfx950 runs it (kernels/block_reduce.hpp:44-85,
// warp_reduce.hpp:50-56, wavefronts of 64): in each wavefront lane l adds lane l + d for d = 32 down to 1, then lane 0
// of the first does the same over the four wavefronts' sums followed by zeros. Thread 0 gets the sum.
__device__ float block_reduce(float v) {
    __shared__ float s[LOSS_THREADS];
    __shared__ float w[64];
    int t = threadIdx.x;
    s[t] = v;
    __syncthreads();
    for (int d = 32; d > 0; d >>= 1) {
        if ((t & 63) < d) s[t] = __fadd_rn(s[t], s[t + d]);
        __syncthreads();
    }
    if (t < 64) w[t] = t < LOSS_THREADS / 64 ? s[t * 64] : 0.f;
    __syncthreads();
    for (int d = 32; d > 0; d >>= 1) {
        if (t < d) w[t] = __fadd_rn(w[t], w[t + d]);
        __syncthreads();
    }
    return w[0];
}

// ReduceSumFLOATACCUM (MIOpenReduceSum.cpp:58-69): out[block] = the block's sum of in[0..n) (zeros past n).
extern "C" __global__ void loss_reduce(const float* in, float* out, int64_t n) {
    int64_t g = (int64_t)blockIdx.x * LOSS_THREADS + threadIdx.x;
    float s = block_reduce(g < n ? in[g] : 0.f);
    if (threadIdx.x == 0) out[blockIdx.x] = s;
}

// ReduceSum (MIOpenReduceSum.cpp:36-56), one block: out[0] = the sum of in[0..n), n <= 256, in the data type.
template <class T> __device__ void loss_finish_impl(const float* in, int64_t n, Tensor ot, T* out) {
    float s = block_reduce((int64_t)threadIdx.x < n ? in[threadIdx.x] : 0.f);
    if (threadIdx.x == 0) out[ot.offset(0)] = from_f<T>(s);
}
INSTANTIATE(loss_finish, (const float* in, int64_t n, Tensor ot, T* out), (in, n, ot, out))

// An item's loss into the unreduced output (`ws` null) or the workspace, divided by `mean_n` (as a float) when
// that is not 0 (MIOpenSoftMarginLoss.cpp:55-64, MIOpenMultiMarginLoss.cpp:78-85).
template <class T>
__device__ __forceinline__ void put_item(float v, int64_t i, Tensor ot, T* out, float* ws, uint64_t mean_n) {
    if (!ws) out[ot.offset(i)] = from_f<T>(v);
    else ws[i] = mean_n ? __fdiv_rn(v, __ull2float_rn(mean_n)) : v;
}

// Soft margin loss log1p(exp(-input target)) of each item (MIOpenSoftMarginLoss.cpp:52).
template <class T>
__device__ void soft_margin_fwd_impl(Tensor it, const T* in, Tensor tt, const T* tg, Tensor ot, T* out, float* ws,
                                     uint64_t mean_n) {
    GRID_LOOP(i, it.numel()) {
        float v = zlocm_amd::log1pf(zlocm_amd::expf(__fmul_rn(-to_f(in[it.offset(i)]), to_f(tg[tt.offset(i)]))));
        put_item(v, i, ot, out, ws, mean_n);
    }
}
INSTANTIATE(soft_margin_fwd,
            (Tensor it, const T* in, Tensor tt, const T* tg, Tensor ot, T* out, float* ws, uint64_t mean_n),
            (it, in, tt, tg, ot, out, ws, mean_n))

// Soft margin loss's gradient: -target / (exp(input target) + 1) times the output gradient (its single element
// when `dot` has one), divided by `mean_n` (as a float) when that is not 0 (MIOpenSoftMarginLoss.cpp:99-104).
template <class T>
__device__ void soft_margin_bwd_impl(Tensor it, const T* in, Tensor tt, const T* tg, Tensor gt, const T* g,
                                     Tensor dt, T* d, uint64_t mean_n) {
    int64_t single = gt.numel() == 1;
    GRID_LOOP(i, it.numel()) {
        float t = to_f(tg[tt.offset(i)]);
        float gv = to_f(g[gt.offset(single ? 0 : i)]);
        float e = zlocm_amd::expf(__fmul_rn(to_f(in[it.offset(i)]), t));
        float v = __fmul_rn(__fdiv_rn(-t, __fadd_rn(e, 1.f)), gv);
        if (mean_n) v = __fdiv_rn(v, __ull2float_rn(mean_n));
        d[dt.offset(i)] = from_f<T>(v);
    }
}
INSTANTIATE(soft_margin_bwd,
            (Tensor it, const T* in, Tensor tt, const T* tg, Tensor gt, const T* g, Tensor dt, T* d, uint64_t mean_n),
            (it, in, tt, tg, gt, g, dt, d, mean_n))

// Multi-class margin loss of each sample n of input {N, C}: the sum over classes c other than its target y of
// weight[y] max(0, margin - input[n, y] + input[n, c])^p, each term fused into the sum, over C
// (MIOpenMultiMarginLoss.cpp:52-77). A sample whose target is outside [0, C) has loss 0.
template <class T>
__device__ void multi_margin_impl(Tensor it, const T* in, Tensor tt, const int64_t* tg, Tensor wt, const T* w,
                                  int64_t p, float margin, Tensor ot, T* out, float* ws, uint64_t mean_n) {
    int64_t n_ = it.lens[0], c_ = it.lens[1];
    GRID_LOOP(n, n_) {
        uint64_t y = (uint64_t)tg[tt.offset(n)];
        if (y >= (uint64_t)c_) {
            put_item(0.f, n, ot, out, ws, mean_n);
            continue;
        }
        int64_t iy[2] = {n, (int64_t)y};
        float iny = to_f(in[it.at(iy)]);
        float wy = to_f(w[wt.offset(y)]);
        float loss = 0.f;
        for (int64_t c = 0; c < c_; ++c) {
            if ((uint64_t)c == y) continue;
            int64_t ic[2] = {n, c};
            float t = __fadd_rn(__fsub_rn(margin, iny), to_f(in[it.at(ic)]));
            if (t < 0.f) continue;
            if (p == 2) t = __fmul_rn(t, t);
            loss = __fmaf_rn(wy, t, loss);
        }
        put_item(__fdiv_rn(loss, __ull2float_rn((uint64_t)c_)), n, ot, out, ws, mean_n);
    }
}
INSTANTIATE(multi_margin,
            (Tensor it, const T* in, Tensor tt, const int64_t* tg, Tensor wt, const T* w, int64_t p, float margin,
             Tensor ot, T* out, float* ws, uint64_t mean_n),
            (it, in, tt, tg, wt, w, p, margin, ot, out, ws, mean_n))

// `CVT_ACCUM2FLOAT` of the reductions' HIP kernels (float_types.h): half rounded to nearest, bfloat16 by
// bfloat16_dev.hpp's `float_to_bfloat16` without MIOPEN_USE_RNE_BFLOAT16 (their build defines none): the high half
// kept, a NaN or infinity with low bits set given bit 16.
template <class T> __device__ __forceinline__ T calc_out(typename Acc<T>::type v) { return from_acc<T>(v); }
template <> __device__ __forceinline__ __nv_bfloat16 calc_out<__nv_bfloat16>(float v) {
    unsigned u = __float_as_uint(v);
    if ((~u & 0x7f800000u) == 0 && (u & 0xffffu) != 0) u |= 0x10000u;
    return __ushort_as_bfloat16((unsigned short)(u >> 16));
}

// MIOpenReduceCalculation.cpp's fold of the elements `start`, `start + step`, ... below `len` of a row: from 0 for
// the sum and the product alike (so a product is a signed 0 or NaN), in float (double for double), a NaN element
// taken as 0 when `nan_zero` (the kernels' `nanPropagation`, MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN).
template <class T>
__device__ __forceinline__ typename Acc<T>::type calc_fold(const T* p, int64_t stride, int64_t start, int64_t step,
                                                           int64_t len, int op, int nan_skip) {
    typedef typename Acc<T>::type A;
    A acc = op == 1 ? A(1) : A(0);
    for (int64_t k = start; k < len; k += step) {
        A v = to_acc(p[k * stride]);
        if (nan_skip && v != v) continue;
        acc = op == 1 ? acc * v : acc + v;
    }
    return acc;
}

// The sum (`op` 2) or product (`op` 1) of each row along a dimension, one thread a row, in the order of MIOpen
// 7.2.4's CalculationFwdContiguous (MIOpenReduceCalculation.cpp:86-111); `base` addresses the rows (the input with
// that dimension's length 1), `stride` and `len` the dimension. With `split` > 0, SumForward's and ProdForward's
// two passes (solver/reduce/forward_sum.cpp:156-210): CalculationParallelFwdContiguous's `split` partials, partial
// p folding the elements p, p + split, ..., each stored in the data type, then CalculationFwdContiguous over them.
// Deliberately not MIOpen's: a product folds from 1 (MIOpen's from 0), and NaNs are skipped only when `nan_skip`
// (MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN) and propagate otherwise (MIOpen zeroes them when asked to
// propagate them).
template <class T>
__device__ void reduce_calc_impl(Tensor base, const T* x, int64_t stride, int64_t len, Tensor yt, T* y, int op,
                                 int nan_skip, int64_t split) {
    typedef typename Acc<T>::type A;
    GRID_LOOP(r, base.numel()) {
        const T* p = x + base.offset(r);
        A acc;
        if (split > 0) {
            acc = op == 1 ? A(1) : A(0);
            for (int64_t q = 0; q < split; ++q) {
                A v = to_acc(calc_out<T>(calc_fold(p, stride, q, split, len, op, nan_skip)));
                if (nan_skip && v != v) continue;
                acc = op == 1 ? acc * v : acc + v;
            }
        } else {
            acc = calc_fold(p, stride, 0, 1, len, op, nan_skip);
        }
        y[yt.offset(r)] = calc_out<T>(acc);
    }
}
INSTANTIATE(reduce_calc,
            (Tensor base, const T* x, int64_t stride, int64_t len, Tensor yt, T* y, int op, int nan_skip,
             int64_t split),
            (base, x, stride, len, yt, y, op, nan_skip, split))

// The extreme of each row along a dimension, one thread a row, as ExtremeFwdContiguous
// (MIOpenReduceExtreme.cpp:36-61): scanning from the first element, the minimum (`op` 1 argmin, 3 min) moves on a
// strictly smaller value, the maximum (2 argmax, 4 max) on a strictly larger one (so a NaN is kept only as the
// first element). The value goes to `y` when it is not null, as the element's own bits (its conversion to float and
// back is the identity, NaNs included), its position to `idx` when that is not null.
template <class T>
__device__ void reduce_ext_impl(Tensor base, const T* x, int64_t stride, int64_t len, Tensor yt, T* y, Tensor it,
                                int32_t* idx, int op) {
    typedef typename Acc<T>::type A;
    bool is_max = op == 2 || op == 4;
    GRID_LOOP(r, base.numel()) {
        const T* p = x + base.offset(r);
        A best = to_acc(p[0]);
        int32_t at = 0;
        for (int64_t k = 1; k < len; ++k) {
            A v = to_acc(p[k * stride]);
            if (is_max ? best < v : best > v) {
                best = v;
                at = (int32_t)k;
            }
        }
        if (y) y[yt.offset(r)] = p[at * stride];
        if (idx) idx[it.offset(r)] = at;
    }
}
INSTANTIATE(reduce_ext,
            (Tensor base, const T* x, int64_t stride, int64_t len, Tensor yt, T* y, Tensor it, int32_t* idx, int op),
            (base, x, stride, len, yt, y, it, idx, op))
