// MIOpen's normalizations cuDNN lacks: layer normalization (forward, backward, weight and bias gradients), the same
// on the sum of two tensors (AddLayerNorm), T5's root-mean-square layer normalization (forward, backward, weight
// gradient), group normalization, and the Composable Kernel layer normalization MIOpen runs instead of its own
// forward kernel on some devices. A row is what one mean and rstd cover; every tensor is addressed through its
// strides (`Tensor`), the host ordering rows and elements as MIOpen's kernels index them. The algorithms are
// MIOpen 7.2.4's (MIOpenLayerNorm.cpp, MIOpenAddLayerNorm.cpp, MIOpenT5LayerNorm.cpp, MIOpenGroupNorm.cpp) and
// Composable Kernel's: each thread's strided partial sums, the shared-memory halving tree, one-pass variance. Each
// rounding is explicit (nvcc fuses nothing): products and sums are fused or not as hiprtc fuses them for gfx950, and
// rstd is their rsqrt.
#include "amd_math.h"
#include "common.cuh"

#define NORM_THREADS 256
#define GN_THREADS 1024
#define CK_THREADS 64

__device__ __forceinline__ float add_rn(float a, float b) { return __fadd_rn(a, b); }
__device__ __forceinline__ double add_rn(double a, double b) { return __dadd_rn(a, b); }
__device__ __forceinline__ float sub_rn(float a, float b) { return __fsub_rn(a, b); }
__device__ __forceinline__ double sub_rn(double a, double b) { return __dsub_rn(a, b); }
__device__ __forceinline__ float mul_rn(float a, float b) { return __fmul_rn(a, b); }
__device__ __forceinline__ double mul_rn(double a, double b) { return __dmul_rn(a, b); }
__device__ __forceinline__ float div_rn(float a, float b) { return __fdiv_rn(a, b); }
__device__ __forceinline__ double div_rn(double a, double b) { return __ddiv_rn(a, b); }
__device__ __forceinline__ float fma_rn(float a, float b, float c) { return __fmaf_rn(a, b, c); }
__device__ __forceinline__ double fma_rn(double a, double b, double c) { return __fma_rn(a, b, c); }

// `n` as the accumulation type, rounded to nearest (C's conversion of MIOpen's size_t operands).
template <class A> __device__ __forceinline__ A count_as(int64_t n) { return (A)n; }

// MIOpen's `rsqrt(v)` of a float: HIP has no float overload of rsqrt, so the float goes to ocml's rsqrt of double
// and the result is rounded back (MIOpenLayerNorm.cpp:99 and the others).
__device__ __forceinline__ float rsqrt_acc(float v) { return __double2float_rn(zlocm_amd::rsqrt((double)v)); }
__device__ __forceinline__ double rsqrt_acc(double v) { return zlocm_amd::rsqrt(v); }

// MIOpen's reduction of `l[0..LOCAL)` into l[0] (MIOpenLayerNorm.cpp:88-96 and the others): for i = LOCAL / 2
// down to 1, slot j += slot j + i for j < i, a barrier after each step. The block has LOCAL threads.
template <int LOCAL, class A> __device__ void tree(A* l) {
    __syncthreads();
    for (int i = LOCAL >> 1; i > 0; i >>= 1) {
        if ((int)threadIdx.x < i) l[threadIdx.x] = add_rn(l[threadIdx.x], l[threadIdx.x + i]);
        __syncthreads();
    }
}

// The same over two arrays at once.
template <int LOCAL, class A> __device__ void tree2(A* l1, A* l2) {
    __syncthreads();
    for (int i = LOCAL >> 1; i > 0; i >>= 1) {
        if ((int)threadIdx.x < i) {
            l1[threadIdx.x] = add_rn(l1[threadIdx.x], l1[threadIdx.x + i]);
            l2[threadIdx.x] = add_rn(l2[threadIdx.x], l2[threadIdx.x + i]);
        }
        __syncthreads();
    }
}

// Mean, variance sum(x^2) / n - mean^2 (fused, as hiprtc fuses it) and rstd of a row from its two tree sums.
template <class A> __device__ void moments(A s, A q, int64_t n, float eps, A* m, A* r) {
    A cnt = count_as<A>(n);
    *m = div_rn(s, cnt);
    *r = rsqrt_acc(add_rn(fma_rn(-*m, *m, div_rn(q, cnt)), A(eps)));
}

// One block of LOCAL threads a row of `inner` elements (row `blockIdx.x`; AddLayerNorm's x + x2 when `x2` is set):
// thread t sums elements t, t + LOCAL, ... and their squares (unfused), the tree adds the threads' sums, then mean,
// rstd and y = fma((x - mean) rstd, weight, bias), weight and bias indexed by the element's place in the row
// (`affine`), or 1 and 0 (MIOpenLayerNorm.cpp:34-125, MIOpenAddLayerNorm.cpp:12-83, MIOpenGroupNorm.cpp:34-123).
// `channels` > 0 is group normalization: weight and bias of channel (element / spatial) % channels.
template <int LOCAL, class T>
__device__ void norm_fwd(Tensor xt, const T* x, Tensor x2t, const T* x2, Tensor wt, const T* w, Tensor bt,
                         const T* b, Tensor yt, T* y, Tensor mt, T* mean, Tensor rt, T* rstd, float eps,
                         int64_t inner, int affine, int64_t channels, int64_t spatial) {
    typedef typename Acc<T>::type A;
    __shared__ A l1[LOCAL], l2[LOCAL];
    int64_t row = blockIdx.x;
    int64_t base = row * inner;
    A s = 0, q = 0;
    for (int64_t i = threadIdx.x; i < inner; i += LOCAL) {
        A v = to_acc(x[xt.offset(base + i)]);
        if (x2) v = add_rn(v, to_acc(x2[x2t.offset(base + i)]));
        s = add_rn(s, v);
        q = add_rn(q, mul_rn(v, v));
    }
    l1[threadIdx.x] = s;
    l2[threadIdx.x] = q;
    tree2<LOCAL>(l1, l2);
    A m, r;
    moments(l1[0], l2[0], inner, eps, &m, &r);
    if (threadIdx.x == 0) {
        if (mean) mean[mt.offset(row)] = from_acc<T>(m);
        if (rstd) rstd[rt.offset(row)] = from_acc<T>(r);
    }
    for (int64_t i = threadIdx.x; i < inner; i += LOCAL) {
        A v = to_acc(x[xt.offset(base + i)]);
        if (x2) v = add_rn(v, to_acc(x2[x2t.offset(base + i)]));
        int64_t k = channels ? ((base + i) / spatial) % channels : i;
        A wv = affine ? to_acc(w[wt.offset(k)]) : A(1);
        A bv = affine ? to_acc(b[bt.offset(k)]) : A(0);
        y[yt.offset(base + i)] = from_acc<T>(fma_rn(mul_rn(sub_rn(v, m), r), wv, bv));
    }
}

template <class T>
__device__ void ln_fwd_impl(Tensor xt, const T* x, Tensor x2t, const T* x2, Tensor wt, const T* w, Tensor bt,
                            const T* b, Tensor yt, T* y, Tensor mt, T* mean, Tensor rt, T* rstd, float eps,
                            int64_t inner, int affine) {
    norm_fwd<NORM_THREADS>(xt, x, x2t, x2, wt, w, bt, b, yt, y, mt, mean, rt, rstd, eps, inner, affine, 0, 1);
}
INSTANTIATE(ln_fwd,
            (Tensor xt, const T* x, Tensor x2t, const T* x2, Tensor wt, const T* w, Tensor bt, const T* b, Tensor yt,
             T* y, Tensor mt, T* mean, Tensor rt, T* rstd, float eps, int64_t inner, int affine),
            (xt, x, x2t, x2, wt, w, bt, b, yt, y, mt, mean, rt, rstd, eps, inner, affine))

// Group normalization of x {N, C, spatial...}, one block of GN_THREADS (MIOpen's LOCAL_SIZE 1024,
// solver/groupnorm/forward_groupnorm.cpp:35) a (sample, group) row of C / groups channels by `spatial` elements.
template <class T>
__device__ void gn_fwd_impl(Tensor xt, const T* x, Tensor wt, const T* w, Tensor bt, const T* b, Tensor yt, T* y,
                            Tensor mt, T* mean, Tensor rt, T* rstd, float eps, int64_t groups, int64_t channels,
                            int64_t spatial, int affine) {
    norm_fwd<GN_THREADS>(xt, x, Tensor{}, (const T*)nullptr, wt, w, bt, b, yt, y, mt, mean, rt, rstd, eps,
                         channels / groups * spatial, affine, channels, spatial);
}
INSTANTIATE(gn_fwd,
            (Tensor xt, const T* x, Tensor wt, const T* w, Tensor bt, const T* b, Tensor yt, T* y, Tensor mt,
             T* mean, Tensor rt, T* rstd, float eps, int64_t groups, int64_t channels, int64_t spatial, int affine),
            (xt, x, wt, w, bt, b, yt, y, mt, mean, rt, rstd, eps, groups, channels, spatial, affine))

// Layer normalization's input gradient, one block a row, as MIOpen computes it from the saved mean and rstd
// (MIOpenLayerNorm.cpp:127-196): per thread sum(dy w) and sum(dy w x) (unfused), the tree, then with s = 1 / n,
// a = rstd rstd rstd s fma(-sum(dy w), mean, sum(dy w x)), b = fma(rstd sum(dy w), s, -(a mean)),
// dx = rstd dy w - a x - b, unfused. A null `dy` is zeros.
template <class T>
__device__ void ln_bwd_impl(Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor wt, const T* w, Tensor mt,
                            const T* mean, Tensor rt, const T* rstd, Tensor dxt, T* dx, int64_t inner, int affine) {
    typedef typename Acc<T>::type A;
    __shared__ A l1[NORM_THREADS], l2[NORM_THREADS];
    int64_t row = blockIdx.x;
    int64_t base = row * inner;
    A s1 = 0, s2 = 0;
    if (dy) {
        for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
            A g = mul_rn(to_acc(dy[dyt.offset(base + i)]), affine ? to_acc(w[wt.offset(i)]) : A(1));
            s1 = add_rn(s1, g);
            s2 = add_rn(s2, mul_rn(g, to_acc(x[xt.offset(base + i)])));
        }
    }
    l1[threadIdx.x] = s1;
    l2[threadIdx.x] = s2;
    tree2<NORM_THREADS>(l1, l2);
    A sum_g = l1[0], sum_gx = l2[0];
    A scale = div_rn(A(1), count_as<A>(inner));
    A r = to_acc(rstd[rt.offset(row)]);
    A m = to_acc(mean[mt.offset(row)]);
    A a = mul_rn(mul_rn(mul_rn(mul_rn(r, r), r), scale), fma_rn(-sum_g, m, sum_gx));
    A b = fma_rn(mul_rn(r, sum_g), scale, -mul_rn(a, m));
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A g = dy ? to_acc(dy[dyt.offset(base + i)]) : A(0);
        A wv = affine ? to_acc(w[wt.offset(i)]) : A(1);
        A t = sub_rn(mul_rn(mul_rn(r, g), wv), mul_rn(a, to_acc(x[xt.offset(base + i)])));
        dx[dxt.offset(base + i)] = from_acc<T>(sub_rn(t, b));
    }
}
INSTANTIATE(ln_bwd,
            (Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor wt, const T* w, Tensor mt, const T* mean,
             Tensor rt, const T* rstd, Tensor dxt, T* dx, int64_t inner, int affine),
            (dyt, dy, xt, x, wt, w, mt, mean, rt, rstd, dxt, dx, inner, affine))

// The weight-gradient term of row `o` at element `e`, added to `sum`: layer normalization's rstd dy (x - mean),
// fused into the sum when `fused` (with `mean`), T5's fma(rstd, dy x, sum) (without; MIOpenLayerNorm.cpp:224, 271; MIOpenT5LayerNorm.cpp:145, 181).
template <class T, class A>
__device__ __forceinline__ A dw_term(A sum, const T* dy, Tensor dyt, const T* x, Tensor xt, const T* mean,
                                     Tensor mt, const T* rstd, Tensor rt, int64_t o, int64_t e, int fused) {
    A g = dy ? to_acc(dy[dyt.offset(e)]) : A(0);
    A xv = to_acc(x[xt.offset(e)]);
    A r = to_acc(rstd[rt.offset(o)]);
    if (!mean) return fma_rn(r, mul_rn(g, xv), sum);
    A d = sub_rn(xv, to_acc(mean[mt.offset(o)]));
    return fused ? fma_rn(d, mul_rn(r, g), sum) : add_rn(sum, mul_rn(mul_rn(r, g), d));
}

// Weight and bias gradients in one pass (LayernormBwdWeightBias, MIOpenLayerNorm.cpp:198-238;
// T5LayernormBwdWeightContiguous, MIOpenT5LayerNorm.cpp:127-152, with `mean` null and no `db`): thread `i` of the
// grid sums column i over the `outer` rows in order, the dw term of row o fused when o / `stride` >= `from` and
// o % `stride` < `fused`. Either output may be null; a null `dy` is zeros.
template <class T>
__device__ void ln_wb_impl(Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor mt, const T* mean, Tensor rt,
                           const T* rstd, Tensor dwt, T* dw, Tensor dbt, T* db, int64_t outer, int64_t inner,
                           int64_t stride, int64_t from, int64_t fused) {
    typedef typename Acc<T>::type A;
    int64_t i = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= inner) return;
    A sw = 0, sb = 0;
    for (int64_t o = 0; o < outer; ++o) {
        int64_t e = o * inner + i;
        sw = dw_term<T, A>(sw, dy, dyt, x, xt, mean, mt, rstd, rt, o, e, o / stride >= from && o % stride < fused);
        sb = add_rn(sb, dy ? to_acc(dy[dyt.offset(e)]) : A(0));
    }
    if (dw) dw[dwt.offset(i)] = from_acc<T>(sw);
    if (db) db[dbt.offset(i)] = from_acc<T>(sb);
}
INSTANTIATE(ln_wb,
            (Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor mt, const T* mean, Tensor rt, const T* rstd,
             Tensor dwt, T* dw, Tensor dbt, T* db, int64_t outer, int64_t inner, int64_t stride, int64_t from,
             int64_t fused),
            (dyt, dy, xt, x, mt, mean, rt, rstd, dwt, dw, dbt, db, outer, inner, stride, from, fused))

// The first of two passes (LayernormBwdWeightBiasParallel, MIOpenLayerNorm.cpp:240-278;
// T5LayernormBwdWeightContiguousParallel, MIOpenT5LayerNorm.cpp:154-187): thread g < inner * parts sums column
// g % inner over rows g / inner, + parts, ... (unfused for layer normalization) into ws[g] and, with `mean`, the
// bias sum into ws[g + parts * inner], both rounded to the data type. A null `dy` sums nothing.
template <class T>
__device__ void ln_wb_part_impl(Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor mt, const T* mean, Tensor rt,
                                const T* rstd, T* ws, int64_t outer, int64_t inner, int64_t parts) {
    typedef typename Acc<T>::type A;
    int64_t g = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (g >= inner * parts) return;
    int64_t i = g % inner;
    A sw = 0, sb = 0;
    if (dy) {
        for (int64_t o = g / inner; o < outer; o += parts) {
            int64_t e = o * inner + i;
            sw = dw_term<T, A>(sw, dy, dyt, x, xt, mean, mt, rstd, rt, o, e, 0);
            sb = add_rn(sb, to_acc(dy[dyt.offset(e)]));
        }
    }
    ws[g] = from_acc<T>(sw);
    if (mean) ws[g + parts * inner] = from_acc<T>(sb);
}
INSTANTIATE(ln_wb_part,
            (Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor mt, const T* mean, Tensor rt, const T* rstd,
             T* ws, int64_t outer, int64_t inner, int64_t parts),
            (dyt, dy, xt, x, mt, mean, rt, rstd, ws, outer, inner, parts))

// The second pass (LayernormBwdReduceSum, MIOpenLayerNorm.cpp:280-310; T5LayernormBwdContiguousReduceSum,
// MIOpenT5LayerNorm.cpp:189-211): column i's `parts` partial sums of ws added in order from 0, the bias's from
// ws + parts * inner when `db` is set. Either output may be null.
template <class T>
__device__ void ln_wb_sum_impl(const T* ws, Tensor dwt, T* dw, Tensor dbt, T* db, int64_t inner, int64_t parts) {
    typedef typename Acc<T>::type A;
    int64_t i = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= inner) return;
    A sw = 0, sb = 0;
    for (int64_t p = 0; p < parts; ++p) {
        sw = add_rn(sw, to_acc(ws[p * inner + i]));
        if (db) sb = add_rn(sb, to_acc(ws[(parts + p) * inner + i]));
    }
    if (dw) dw[dwt.offset(i)] = from_acc<T>(sw);
    if (db) db[dbt.offset(i)] = from_acc<T>(sb);
}
INSTANTIATE(ln_wb_sum, (const T* ws, Tensor dwt, T* dw, Tensor dbt, T* db, int64_t inner, int64_t parts),
            (ws, dwt, dw, dbt, db, inner, parts))

// T5's layer normalization, one block a row of the last dimension (T5LayernormFwdContiguous,
// MIOpenT5LayerNorm.cpp:12-68): per thread sum(x^2) (fused), the tree, rstd = rsqrt(sum / n + eps),
// y = x rstd weight (`affine`) or x rstd. `rstd` may be null.
template <class T>
__device__ void t5_fwd_impl(Tensor xt, const T* x, Tensor wt, const T* w, Tensor yt, T* y, Tensor rt, T* rstd,
                            float eps, int64_t inner, int affine) {
    typedef typename Acc<T>::type A;
    __shared__ A l[NORM_THREADS];
    int64_t row = blockIdx.x;
    int64_t base = row * inner;
    A q = 0;
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A v = to_acc(x[xt.offset(base + i)]);
        q = fma_rn(v, v, q);
    }
    l[threadIdx.x] = q;
    tree<NORM_THREADS>(l);
    A r = rsqrt_acc(add_rn(div_rn(l[0], count_as<A>(inner)), A(eps)));
    if (threadIdx.x == 0 && rstd) rstd[rt.offset(row)] = from_acc<T>(r);
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A wv = affine ? to_acc(w[wt.offset(i)]) : A(1);
        y[yt.offset(base + i)] = from_acc<T>(mul_rn(mul_rn(to_acc(x[xt.offset(base + i)]), r), wv));
    }
}
INSTANTIATE(t5_fwd,
            (Tensor xt, const T* x, Tensor wt, const T* w, Tensor yt, T* y, Tensor rt, T* rstd, float eps,
             int64_t inner, int affine),
            (xt, x, wt, w, yt, y, rt, rstd, eps, inner, affine))

// T5's input gradient, one block a row (T5LayernormBwdContiguous, MIOpenT5LayerNorm.cpp:70-125): per thread
// sum(dy x w) (each term fused), the tree, a = sum rstd rstd rstd (1 / n), dx = rstd dy w - a x, unfused. A null
// `dy` is zeros.
template <class T>
__device__ void t5_bwd_impl(Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor wt, const T* w, Tensor rt,
                            const T* rstd, Tensor dxt, T* dx, int64_t inner, int affine) {
    typedef typename Acc<T>::type A;
    __shared__ A l[NORM_THREADS];
    int64_t row = blockIdx.x;
    int64_t base = row * inner;
    A s = 0;
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A g = dy ? to_acc(dy[dyt.offset(base + i)]) : A(0);
        A wv = affine ? to_acc(w[wt.offset(i)]) : A(1);
        s = fma_rn(mul_rn(g, to_acc(x[xt.offset(base + i)])), wv, s);
    }
    l[threadIdx.x] = s;
    tree<NORM_THREADS>(l);
    A r = to_acc(rstd[rt.offset(row)]);
    A a = mul_rn(mul_rn(mul_rn(mul_rn(l[0], r), r), r), div_rn(A(1), count_as<A>(inner)));
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A g = dy ? to_acc(dy[dyt.offset(base + i)]) : A(0);
        A wv = affine ? to_acc(w[wt.offset(i)]) : A(1);
        dx[dxt.offset(base + i)] =
            from_acc<T>(sub_rn(mul_rn(mul_rn(r, g), wv), mul_rn(a, to_acc(x[xt.offset(base + i)]))));
    }
}
INSTANTIATE(t5_bwd,
            (Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor wt, const T* w, Tensor rt, const T* rstd,
             Tensor dxt, T* dx, int64_t inner, int affine),
            (dyt, dy, xt, x, wt, w, rt, rstd, dxt, dx, inner, affine))

// Composable Kernel's float layer normalization as MIOpen's Layernorm2DCKForward and Layernorm4DCKForward run it:
// the first instance their factory lists, which takes any packed row (DeviceNormalizationFwdImpl<64 threads, one
// row, one element a thread, vectors of 1>, kernels/ck_header_only/layernorm/fwd/normalization_fwd_instance_common.hpp,
// device_normalization_f32_generic_instance), one block a row of `inner`. Thread t takes elements t, t + 64, ... in
// a Welford update (threadwise_welford.hpp: count += 1, delta = x - mean, mean += delta / count,
// var = fma(delta, x - mean, var); a NaN x sets both), the threads' (mean, var, count) merge in a halving tree over
// 64 slots (blockwise_welford.hpp: r = count_b / (count_a + count_b), delta = mean_b - mean_a,
// mean_a = fma(delta, r, mean_a), var_a += fma(delta delta count_a, r, var_b)), then var /= count,
// rstd = 1 / v_sqrt_f32(var + eps) (ck::math::sqrt is __builtin_amdgcn_sqrtf) and
// y = fma((x - mean) rstd, gamma, beta) (gridwise_normalization_welford_variance.hpp), or (x - mean) rstd with a
// null `w` (`MIOPEN_ELEMENTWISE_AFFINE`, which MIOpen's CK solvers disregard). Mean and rstd may be null.
__device__ void ck_merge(float* ma, float* va, int* ca, float mb, float vb, int cb) {
    int c = *ca + cb;
    float r = c == 0 ? 0.f : __fdiv_rn((float)cb, (float)c);
    float d = __fsub_rn(mb, *ma);
    *ma = __fmaf_rn(d, r, *ma);
    *va = __fadd_rn(*va, __fmaf_rn(__fmul_rn(__fmul_rn(d, d), (float)*ca), r, vb));
    *ca = c;
}

extern "C" __global__ void ck_ln_fwd(Tensor xt, const float* x, Tensor wt, const float* w, Tensor bt, const float* b,
                                     Tensor yt, float* y, Tensor mt, float* mean, Tensor rt, float* rstd, float eps,
                                     int64_t inner) {
    __shared__ float sm[CK_THREADS], sv[CK_THREADS];
    __shared__ int sc[CK_THREADS];
    int t = threadIdx.x;
    int64_t row = blockIdx.x;
    int64_t base = row * inner;
    float m = 0.f, v = 0.f;
    int c = 0;
    for (int64_t i = t; i < inner; i += CK_THREADS) {
        float xv = x[xt.offset(base + i)];
        ++c;
        if (isnan(xv)) {
            m = xv;
            v = xv;
        } else {
            float d = __fsub_rn(xv, m);
            m = __fadd_rn(m, __fdiv_rn(d, (float)c));
            v = __fmaf_rn(d, __fsub_rn(xv, m), v);
        }
    }
    sm[t] = m;
    sv[t] = v;
    sc[t] = c;
    __syncthreads();
    for (int o = CK_THREADS / 2; o > 0; o >>= 1) {
        if (t < o) {
            float m1 = sm[t], v1 = sv[t];
            int c1 = sc[t];
            ck_merge(&m1, &v1, &c1, sm[t + o], sv[t + o], sc[t + o]);
            sm[t] = m1;
            sv[t] = v1;
            sc[t] = c1;
        }
        __syncthreads();
    }
    m = sm[0];
    float r = __fdiv_rn(1.f, zlocm_amd::v_sqrt_f32(__fadd_rn(__fdiv_rn(sv[0], (float)sc[0]), eps)));
    if (t == 0) {
        if (mean) mean[mt.offset(row)] = m;
        if (rstd) rstd[rt.offset(row)] = r;
    }
    for (int64_t i = t; i < inner; i += CK_THREADS) {
        float d = __fmul_rn(__fsub_rn(x[xt.offset(base + i)], m), r);
        y[yt.offset(base + i)] = w ? __fmaf_rn(d, w[wt.offset(i)], b[bt.offset(i)]) : d;
    }
}
