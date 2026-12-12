// MIOpen's normalizations cuDNN lacks: layer normalization (forward, backward, weight and bias gradients), the same
// on the sum of two tensors (AddLayerNorm), T5's root-mean-square layer normalization (forward, backward, weight
// gradient) and group normalization. A row is what one mean and rstd cover: the elements of the last dimensions in
// row-major order; every tensor is addressed through its strides (`Tensor`), so any layout works.
#include "common.cuh"

#define NORM_THREADS 256

// The sum of `v` over the block (NORM_THREADS threads); every thread gets it. `sh` holds NORM_THREADS / 32 values.
template <class A> __device__ A block_sum(A v, A* sh) {
    for (int o = 16; o > 0; o >>= 1) v += __shfl_down_sync(0xffffffffu, v, o);
    int lane = threadIdx.x & 31, warp = threadIdx.x >> 5;
    __syncthreads();
    if (lane == 0) sh[warp] = v;
    __syncthreads();
    A t = 0;
    if (threadIdx.x < 32) {
        t = threadIdx.x < NORM_THREADS / 32 ? sh[threadIdx.x] : A(0);
        for (int o = 16; o > 0; o >>= 1) t += __shfl_down_sync(0xffffffffu, t, o);
        if (threadIdx.x == 0) sh[0] = t;
    }
    __syncthreads();
    return sh[0];
}

// One block a row of `inner` elements (row `blockIdx.x`): mean and rstd = 1 / sqrt(var + eps), then
// y = (x [+ x2] - mean) * rstd * weight + bias, weight and bias indexed by the element's place in the row
// (`affine`), or 1 and 0. `mean` and `rstd` may be null; `x2` is null for plain layer normalization.
template <class T>
__device__ void ln_fwd_impl(Tensor xt, const T* x, Tensor x2t, const T* x2, Tensor wt, const T* w, Tensor bt,
                            const T* b, Tensor yt, T* y, Tensor mt, T* mean, Tensor rt, T* rstd, float eps,
                            int64_t inner, int affine) {
    typedef typename Acc<T>::type A;
    __shared__ A sh[NORM_THREADS / 32];
    int64_t row = blockIdx.x;
    int64_t base = row * inner;
    A s = 0;
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A v = to_acc(x[xt.offset(base + i)]);
        if (x2) v += to_acc(x2[x2t.offset(base + i)]);
        s += v;
    }
    A m = block_sum(s, sh) / A(inner);
    A q = 0;
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A v = to_acc(x[xt.offset(base + i)]);
        if (x2) v += to_acc(x2[x2t.offset(base + i)]);
        q += (v - m) * (v - m);
    }
    A var = block_sum(q, sh) / A(inner);
    A r = A(1) / sqrt(var + A(eps));
    if (threadIdx.x == 0) {
        if (mean) mean[mt.offset(row)] = from_acc<T>(m);
        if (rstd) rstd[rt.offset(row)] = from_acc<T>(r);
    }
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A v = to_acc(x[xt.offset(base + i)]);
        if (x2) v += to_acc(x2[x2t.offset(base + i)]);
        A wv = affine ? to_acc(w[wt.offset(i)]) : A(1);
        A bv = affine ? to_acc(b[bt.offset(i)]) : A(0);
        y[yt.offset(base + i)] = from_acc<T>((v - m) * r * wv + bv);
    }
}
INSTANTIATE(ln_fwd,
            (Tensor xt, const T* x, Tensor x2t, const T* x2, Tensor wt, const T* w, Tensor bt, const T* b, Tensor yt,
             T* y, Tensor mt, T* mean, Tensor rt, T* rstd, float eps, int64_t inner, int affine),
            (xt, x, x2t, x2, wt, w, bt, b, yt, y, mt, mean, rt, rstd, eps, inner, affine))

// Layer normalization's input gradient, one block a row, as MIOpen computes it from the saved mean and rstd:
// a = rstd^3 / n * (sum(dy w x) - sum(dy w) mean), b = rstd sum(dy w) / n - a mean, dx = rstd dy w - a x - b.
// A null `dy` is zeros.
template <class T>
__device__ void ln_bwd_impl(Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor wt, const T* w, Tensor mt,
                            const T* mean, Tensor rt, const T* rstd, Tensor dxt, T* dx, int64_t inner, int affine) {
    typedef typename Acc<T>::type A;
    __shared__ A sh[NORM_THREADS / 32];
    int64_t row = blockIdx.x;
    int64_t base = row * inner;
    A s1 = 0, s2 = 0;
    if (dy) {
        for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
            A g = to_acc(dy[dyt.offset(base + i)]) * (affine ? to_acc(w[wt.offset(i)]) : A(1));
            s1 += g;
            s2 += g * to_acc(x[xt.offset(base + i)]);
        }
    }
    A sum_g = block_sum(s1, sh);
    A sum_gx = block_sum(s2, sh);
    A scale = A(1) / A(inner);
    A r = to_acc(rstd[rt.offset(row)]);
    A m = to_acc(mean[mt.offset(row)]);
    A a = r * r * r * scale * (sum_gx - sum_g * m);
    A b = r * sum_g * scale - a * m;
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A g = dy ? to_acc(dy[dyt.offset(base + i)]) : A(0);
        A wv = affine ? to_acc(w[wt.offset(i)]) : A(1);
        dx[dxt.offset(base + i)] = from_acc<T>(r * g * wv - a * to_acc(x[xt.offset(base + i)]) - b);
    }
}
INSTANTIATE(ln_bwd,
            (Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor wt, const T* w, Tensor mt, const T* mean,
             Tensor rt, const T* rstd, Tensor dxt, T* dx, int64_t inner, int affine),
            (dyt, dy, xt, x, wt, w, mt, mean, rt, rstd, dxt, dx, inner, affine))

// Weight and bias gradients of layer normalization (and of T5's, with `mean` null and no `db`): one block a column
// `i` of the rows, dw = sum(dy (x - mean) rstd), db = sum(dy) over the `outer` rows. Either output may be null.
template <class T>
__device__ void ln_bwd_wb_impl(Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor mt, const T* mean, Tensor rt,
                               const T* rstd, Tensor dwt, T* dw, Tensor dbt, T* db, int64_t outer, int64_t inner) {
    typedef typename Acc<T>::type A;
    __shared__ A sh[NORM_THREADS / 32];
    int64_t i = blockIdx.x;
    A sw = 0, sb = 0;
    if (dy) {
        for (int64_t o = threadIdx.x; o < outer; o += NORM_THREADS) {
            int64_t e = o * inner + i;
            A g = to_acc(dy[dyt.offset(e)]);
            A m = mean ? to_acc(mean[mt.offset(o)]) : A(0);
            sw += g * (to_acc(x[xt.offset(e)]) - m) * to_acc(rstd[rt.offset(o)]);
            sb += g;
        }
    }
    sw = block_sum(sw, sh);
    sb = block_sum(sb, sh);
    if (threadIdx.x == 0) {
        if (dw) dw[dwt.offset(i)] = from_acc<T>(sw);
        if (db) db[dbt.offset(i)] = from_acc<T>(sb);
    }
}
INSTANTIATE(ln_bwd_wb,
            (Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor mt, const T* mean, Tensor rt, const T* rstd,
             Tensor dwt, T* dw, Tensor dbt, T* db, int64_t outer, int64_t inner),
            (dyt, dy, xt, x, mt, mean, rt, rstd, dwt, dw, dbt, db, outer, inner))

// T5's layer normalization, one block a row of the last dimension: rstd = 1 / sqrt(mean(x^2) + eps),
// y = x rstd weight (`affine`) or x rstd. `rstd` may be null.
template <class T>
__device__ void t5_fwd_impl(Tensor xt, const T* x, Tensor wt, const T* w, Tensor yt, T* y, Tensor rt, T* rstd,
                            float eps, int64_t inner, int affine) {
    typedef typename Acc<T>::type A;
    __shared__ A sh[NORM_THREADS / 32];
    int64_t row = blockIdx.x;
    int64_t base = row * inner;
    A q = 0;
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A v = to_acc(x[xt.offset(base + i)]);
        q += v * v;
    }
    A r = A(1) / sqrt(block_sum(q, sh) / A(inner) + A(eps));
    if (threadIdx.x == 0 && rstd) rstd[rt.offset(row)] = from_acc<T>(r);
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A wv = affine ? to_acc(w[wt.offset(i)]) : A(1);
        y[yt.offset(base + i)] = from_acc<T>(to_acc(x[xt.offset(base + i)]) * r * wv);
    }
}
INSTANTIATE(t5_fwd,
            (Tensor xt, const T* x, Tensor wt, const T* w, Tensor yt, T* y, Tensor rt, T* rstd, float eps,
             int64_t inner, int affine),
            (xt, x, wt, w, yt, y, rt, rstd, eps, inner, affine))

// T5's input gradient, one block a row: a = sum(dy w x) rstd^3 / n, dx = rstd dy w - a x. A null `dy` is zeros.
template <class T>
__device__ void t5_bwd_impl(Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor wt, const T* w, Tensor rt,
                            const T* rstd, Tensor dxt, T* dx, int64_t inner, int affine) {
    typedef typename Acc<T>::type A;
    __shared__ A sh[NORM_THREADS / 32];
    int64_t row = blockIdx.x;
    int64_t base = row * inner;
    A s = 0;
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A g = dy ? to_acc(dy[dyt.offset(base + i)]) : A(0);
        A wv = affine ? to_acc(w[wt.offset(i)]) : A(1);
        s += g * to_acc(x[xt.offset(base + i)]) * wv;
    }
    A ds = block_sum(s, sh);
    A r = to_acc(rstd[rt.offset(row)]);
    A a = ds * r * r * r / A(inner);
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A g = dy ? to_acc(dy[dyt.offset(base + i)]) : A(0);
        A wv = affine ? to_acc(w[wt.offset(i)]) : A(1);
        dx[dxt.offset(base + i)] = from_acc<T>(r * g * wv - a * to_acc(x[xt.offset(base + i)]));
    }
}
INSTANTIATE(t5_bwd,
            (Tensor dyt, const T* dy, Tensor xt, const T* x, Tensor wt, const T* w, Tensor rt, const T* rstd,
             Tensor dxt, T* dx, int64_t inner, int affine),
            (dyt, dy, xt, x, wt, w, rt, rstd, dxt, dx, inner, affine))

// Group normalization of x {N, C, spatial...}, one block a (sample, group) row of C / groups channels by `spatial`
// elements: mean and rstd over the row, y = (x - mean) rstd weight[c] + bias[c] (`affine`), or without them.
template <class T>
__device__ void gn_fwd_impl(Tensor xt, const T* x, Tensor wt, const T* w, Tensor bt, const T* b, Tensor yt, T* y,
                            Tensor mt, T* mean, Tensor rt, T* rstd, float eps, int64_t groups, int64_t channels,
                            int64_t spatial, int affine) {
    typedef typename Acc<T>::type A;
    __shared__ A sh[NORM_THREADS / 32];
    int64_t row = blockIdx.x;
    int64_t inner = channels / groups * spatial;
    int64_t base = row * inner;
    A s = 0;
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) s += to_acc(x[xt.offset(base + i)]);
    A m = block_sum(s, sh) / A(inner);
    A q = 0;
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        A v = to_acc(x[xt.offset(base + i)]) - m;
        q += v * v;
    }
    A r = A(1) / sqrt(block_sum(q, sh) / A(inner) + A(eps));
    if (threadIdx.x == 0) {
        if (mean) mean[mt.offset(row)] = from_acc<T>(m);
        if (rstd) rstd[rt.offset(row)] = from_acc<T>(r);
    }
    for (int64_t i = threadIdx.x; i < inner; i += NORM_THREADS) {
        int64_t c = ((base + i) / spatial) % channels;
        A wv = affine ? to_acc(w[wt.offset(c)]) : A(1);
        A bv = affine ? to_acc(b[bt.offset(c)]) : A(0);
        y[yt.offset(base + i)] = from_acc<T>((to_acc(x[xt.offset(base + i)]) - m) * r * wv + bv);
    }
}
INSTANTIATE(gn_fwd,
            (Tensor xt, const T* x, Tensor wt, const T* w, Tensor bt, const T* b, Tensor yt, T* y, Tensor mt,
             T* mean, Tensor rt, T* rstd, float eps, int64_t groups, int64_t channels, int64_t spatial, int affine),
            (xt, x, wt, w, bt, b, yt, y, mt, mean, rt, rstd, eps, groups, channels, spatial, affine))
