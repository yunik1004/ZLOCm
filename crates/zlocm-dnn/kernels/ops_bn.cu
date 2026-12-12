// MIOpen's batch normalization over N, C, spatial... tensors of any strides with float parameters, for what cuDNN's
// does not take. A feature is a channel (spatial mode: statistics over N and the spatial dimensions) or a channel
// and spatial position (per-activation mode: statistics over N). One block of 256 threads per feature.
#include "common.cuh"

#define BN_BLOCK 256

struct Bn {
    int64_t n, c, s;  // batch, channels, spatial elements
    int spatial;
};

__device__ __forceinline__ int64_t bn_features(Bn b) { return b.spatial ? b.c : b.c * b.s; }
__device__ __forceinline__ int64_t bn_members(Bn b) { return b.spatial ? b.n * b.s : b.n; }

// The row-major index over the lengths of member `m` of feature `f`.
__device__ __forceinline__ int64_t bn_index(Bn b, int64_t f, int64_t m) {
    int64_t n, c, s;
    if (b.spatial) {
        c = f;
        n = m / b.s;
        s = m % b.s;
    } else {
        c = f / b.s;
        s = f % b.s;
        n = m;
    }
    return (n * b.c + c) * b.s + s;
}

// The feature of the row-major index `i`.
__device__ __forceinline__ int64_t bn_feature(Bn b, int64_t i) {
    int64_t c = (i / b.s) % b.c;
    return b.spatial ? c : c * b.s + i % b.s;
}

// The sum of `v` over the block, in every thread.
__device__ double block_sum(double v) {
    __shared__ double buf[BN_BLOCK];
    __syncthreads();
    buf[threadIdx.x] = v;
    __syncthreads();
    for (int k = BN_BLOCK / 2; k > 0; k >>= 1) {
        if (threadIdx.x < k) buf[threadIdx.x] += buf[threadIdx.x + k];
        __syncthreads();
    }
    return buf[0];
}

// Mean and variance (biased) of feature f.
template <class T> __device__ void bn_stats(Bn b, Tensor x, const T* xp, int64_t f, double& mean, double& var) {
    const int64_t M = bn_members(b);
    double s = 0;
    for (int64_t m = threadIdx.x; m < M; m += BN_BLOCK) s += to_acc(xp[x.offset(bn_index(b, f, m))]);
    mean = block_sum(s) / M;
    double q = 0;
    for (int64_t m = threadIdx.x; m < M; m += BN_BLOCK) {
        double d = to_acc(xp[x.offset(bn_index(b, f, m))]) - mean;
        q += d * d;
    }
    var = block_sum(q) / M;
}

// Training: y from the batch statistics; running averages (variance unbiased) and saved mean and 1/sqrt(var + eps)
// updated where given.
template <class T>
__device__ void bn_train_impl(Bn b, Tensor x, const T* xp, Tensor y, T* yp, const float* scale, const float* bias,
                              double factor, float* rmean, float* rvar, double eps, float* smean, float* sinv) {
    const int64_t f = blockIdx.x, M = bn_members(b);
    double mean, var;
    bn_stats(b, x, xp, f, mean, var);
    const double inv = 1.0 / sqrt(var + eps);
    const double g = scale[f], be = bias[f];
    for (int64_t m = threadIdx.x; m < M; m += BN_BLOCK) {
        int64_t i = bn_index(b, f, m);
        double v = to_acc(xp[x.offset(i)]);
        yp[y.offset(i)] = from_f<T>((float)(g * (v - mean) * inv + be));
    }
    if (threadIdx.x == 0) {
        if (rmean) rmean[f] = (float)((1 - factor) * rmean[f] + factor * mean);
        if (rvar) rvar[f] = (float)((1 - factor) * rvar[f] + factor * var * (M > 1 ? (double)M / (M - 1) : 1.0));
        if (smean) smean[f] = (float)mean;
        if (sinv) sinv[f] = (float)inv;
    }
}
INSTANTIATE(bn_train,
            (Bn b, Tensor x, const T* xp, Tensor y, T* yp, const float* scale, const float* bias, double factor,
             float* rmean, float* rvar, double eps, float* smean, float* sinv),
            (b, x, xp, y, yp, scale, bias, factor, rmean, rvar, eps, smean, sinv))

// Inference: y = scale * (x - mean) / sqrt(var + eps) + bias, element by element; `var` holds 1 / sqrt(var + eps)
// itself when `is_inv`.
template <class T>
__device__ void bn_infer_impl(Bn b, Tensor x, const T* xp, Tensor y, T* yp, const float* scale, const float* bias,
                              const float* mean, const float* var, double eps, int is_inv) {
    GRID_LOOP(i, x.numel()) {
        int64_t f = bn_feature(b, i);
        float inv = is_inv ? var[f] : (float)(1.0 / sqrt((double)var[f] + eps));
        float v = to_f(xp[x.offset(i)]);
        yp[y.offset(i)] = from_f<T>(scale[f] * (v - mean[f]) * inv + bias[f]);
    }
}
INSTANTIATE(bn_infer,
            (Bn b, Tensor x, const T* xp, Tensor y, T* yp, const float* scale, const float* bias, const float* mean,
             const float* var, double eps, int is_inv),
            (b, x, xp, y, yp, scale, bias, mean, var, eps, is_inv))

// Backward: dbias = sum dy, dscale = sum dy * xhat, dx = scale * inv / M * (M dy - dbias - xhat dscale), blended
// with alpha and beta (data and parameters apart). The saved statistics are used when given, else recomputed.
template <class T>
__device__ void bn_bwd_impl(Bn b, Tensor x, const T* xp, Tensor dy, const T* dyp, Tensor dx, T* dxp,
                            const float* scale, float* dscale, float* dbias, const float* smean, const float* sinv,
                            double eps, float ad, float bd, float ap, float bp) {
    const int64_t f = blockIdx.x, M = bn_members(b);
    double mean, inv;
    if (smean && sinv) {
        mean = smean[f];
        inv = sinv[f];
    } else {
        double var;
        bn_stats(b, x, xp, f, mean, var);
        inv = 1.0 / sqrt(var + eps);
    }
    double sdy = 0, sdyx = 0;
    for (int64_t m = threadIdx.x; m < M; m += BN_BLOCK) {
        int64_t i = bn_index(b, f, m);
        double g = to_acc(dyp[dy.offset(i)]);
        sdy += g;
        sdyx += g * (to_acc(xp[x.offset(i)]) - mean) * inv;
    }
    sdy = block_sum(sdy);
    sdyx = block_sum(sdyx);
    const double k = scale[f] * inv / M;
    for (int64_t m = threadIdx.x; m < M; m += BN_BLOCK) {
        int64_t i = bn_index(b, f, m);
        double xhat = (to_acc(xp[x.offset(i)]) - mean) * inv;
        double v = k * (M * (double)to_acc(dyp[dy.offset(i)]) - sdy - xhat * sdyx);
        T* o = dxp + dx.offset(i);
        double r = ad * v;
        if (bd != 0.f) r += bd * (double)to_acc(*o);
        *o = from_f<T>((float)r);
    }
    if (threadIdx.x == 0) {
        dscale[f] = (float)(ap * sdyx + (bp != 0.f ? bp * dscale[f] : 0.0));
        dbias[f] = (float)(ap * sdy + (bp != 0.f ? bp * dbias[f] : 0.0));
    }
}
INSTANTIATE(bn_bwd,
            (Bn b, Tensor x, const T* xp, Tensor dy, const T* dyp, Tensor dx, T* dxp, const float* scale,
             float* dscale, float* dbias, const float* smean, const float* sinv, double eps, float ad, float bd,
             float ap, float bp),
            (b, x, xp, dy, dyp, dx, dxp, scale, dscale, dbias, smean, sinv, eps, ad, bd, ap, bp))
