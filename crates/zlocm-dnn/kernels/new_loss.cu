// MIOpen's soft margin and multi-class margin losses, and its sum/product and min/max/argmin/argmax reductions
// along one dimension. A reduced loss is deterministic: each of a fixed number of blocks sums its share of the
// items into one double of the workspace, then one block sums those and writes the result.
#include "common.cuh"

#define LOSS_THREADS 256

// Sums `v` over the block into `ws[blockIdx.x]`.
__device__ void block_partial(double v, double* ws) {
    __shared__ double sh[LOSS_THREADS];
    sh[threadIdx.x] = v;
    __syncthreads();
    for (int o = LOSS_THREADS / 2; o > 0; o >>= 1) {
        if (threadIdx.x < o) sh[threadIdx.x] += sh[threadIdx.x + o];
        __syncthreads();
    }
    if (threadIdx.x == 0) ws[blockIdx.x] = sh[0];
}

// out[0] = scale * the sum of the `parts` partial sums of `ws`, one block.
template <class T> __device__ void loss_finish_impl(const double* ws, int64_t parts, double scale, Tensor ot, T* out) {
    __shared__ double sh[LOSS_THREADS];
    double s = 0;
    for (int64_t i = threadIdx.x; i < parts; i += LOSS_THREADS) s += ws[i];
    sh[threadIdx.x] = s;
    __syncthreads();
    for (int o = LOSS_THREADS / 2; o > 0; o >>= 1) {
        if (threadIdx.x < o) sh[threadIdx.x] += sh[threadIdx.x + o];
        __syncthreads();
    }
    if (threadIdx.x == 0) out[ot.offset(0)] = from_acc<T>((typename Acc<T>::type)(sh[0] * scale));
}
INSTANTIATE(loss_finish, (const double* ws, int64_t parts, double scale, Tensor ot, T* out), (ws, parts, scale, ot, out))

// Soft margin loss log(1 + exp(-input target)): element-wise into `out` when `ws` is null, else block sums.
template <class T>
__device__ void soft_margin_fwd_impl(Tensor it, const T* in, Tensor tt, const T* tg, Tensor ot, T* out, double* ws) {
    double s = 0;
    GRID_LOOP(i, it.numel()) {
        float v = log1pf(expf(-to_f(in[it.offset(i)]) * to_f(tg[tt.offset(i)])));
        if (ws) s += v;
        else out[ot.offset(i)] = from_f<T>(v);
    }
    if (ws) block_partial(s, ws);
}
INSTANTIATE(soft_margin_fwd, (Tensor it, const T* in, Tensor tt, const T* tg, Tensor ot, T* out, double* ws),
            (it, in, tt, tg, ot, out, ws))

// Soft margin loss's gradient: -target / (exp(input target) + 1) times the output gradient (its single element
// when `dot` has one) times `scale`.
template <class T>
__device__ void soft_margin_bwd_impl(Tensor it, const T* in, Tensor tt, const T* tg, Tensor gt, const T* g,
                                     Tensor dt, T* d, float scale) {
    int64_t single = gt.numel() == 1;
    GRID_LOOP(i, it.numel()) {
        float t = to_f(tg[tt.offset(i)]);
        float gv = to_f(g[gt.offset(single ? 0 : i)]);
        float v = -t / (expf(to_f(in[it.offset(i)]) * t) + 1.f) * gv * scale;
        d[dt.offset(i)] = from_f<T>(v);
    }
}
INSTANTIATE(soft_margin_bwd,
            (Tensor it, const T* in, Tensor tt, const T* tg, Tensor gt, const T* g, Tensor dt, T* d, float scale),
            (it, in, tt, tg, gt, g, dt, d, scale))

// Multi-class margin loss of each sample n of input {N, C}: the sum over classes c other than its target y of
// weight[y] max(0, margin - input[n, y] + input[n, c])^p, over C (0 for a target outside [0, C)). Into `out` when
// `ws` is null, else block sums.
template <class T>
__device__ void multi_margin_impl(Tensor it, const T* in, Tensor tt, const int64_t* tg, Tensor wt, const T* w,
                                  int64_t p, float margin, Tensor ot, T* out, double* ws) {
    int64_t n_ = it.lens[0], c_ = it.lens[1];
    double s = 0;
    GRID_LOOP(n, n_) {
        uint64_t y = (uint64_t)tg[tt.offset(n)];
        float loss = 0.f;
        if (y < (uint64_t)c_) {
            int64_t iy[2] = {n, (int64_t)y};
            float iny = to_f(in[it.at(iy)]);
            float wy = to_f(w[wt.offset(y)]);
            for (int64_t c = 0; c < c_; ++c) {
                if ((uint64_t)c == y) continue;
                int64_t ic[2] = {n, c};
                float t = margin - iny + to_f(in[it.at(ic)]);
                if (t < 0.f) continue;
                if (p == 2) t = t * t;
                loss += wy * t;
            }
            loss /= (float)c_;
        }
        if (ws) s += loss;
        else out[ot.offset(n)] = from_f<T>(loss);
    }
    if (ws) block_partial(s, ws);
}
INSTANTIATE(multi_margin,
            (Tensor it, const T* in, Tensor tt, const int64_t* tg, Tensor wt, const T* w, int64_t p, float margin,
             Tensor ot, T* out, double* ws),
            (it, in, tt, tg, wt, w, p, margin, ot, out, ws))

// The sum (`op` 2) or product (`op` 1) of each row along a dimension, one thread a row: `base` addresses the rows
// (the input with that dimension's length 1), `stride` and `len` the dimension. NaNs count as 0 unless `nan_keep`.
template <class T>
__device__ void reduce_calc_impl(Tensor base, const T* x, int64_t stride, int64_t len, Tensor yt, T* y, int op,
                                 int nan_keep) {
    typedef typename Acc<T>::type A;
    GRID_LOOP(r, base.numel()) {
        const T* p = x + base.offset(r);
        A acc = op == 1 ? A(1) : A(0);
        for (int64_t k = 0; k < len; ++k) {
            A v = to_acc(p[k * stride]);
            if (!nan_keep && v != v) v = 0;
            acc = op == 1 ? acc * v : acc + v;
        }
        y[yt.offset(r)] = from_acc<T>(acc);
    }
}
INSTANTIATE(reduce_calc,
            (Tensor base, const T* x, int64_t stride, int64_t len, Tensor yt, T* y, int op, int nan_keep),
            (base, x, stride, len, yt, y, op, nan_keep))

// The extreme of each row along a dimension, one thread a row, scanning from the first element: the minimum
// (`op` 1 argmin, 3 min) moves on a strictly smaller value, the maximum (2 argmax, 4 max) on a strictly larger one.
// The value goes to `y` when it is not null, its position to `idx` when that is not null.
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
        if (y) y[yt.offset(r)] = from_acc<T>(best);
        if (idx) idx[it.offset(r)] = at;
    }
}
INSTANTIATE(reduce_ext,
            (Tensor base, const T* x, int64_t stride, int64_t len, Tensor yt, T* y, Tensor it, int32_t* idx, int op),
            (base, x, stride, len, yt, y, it, idx, op))
