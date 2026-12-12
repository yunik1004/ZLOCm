// MIOpen's local response normalization over N, C, H, W tensors: y = x * scale^-beta with
// scale = K + alpha_over_area * (sum of x^2 over the window), across channels (a window of n channels, alpha / n)
// or within a channel (an n x n window, alpha / n^2), windows starting (n - 1) / 2 before the element, zero outside.
// The forward stores scale in MIOpen's workspace when asked; the backward recomputes it.
#include "common.cuh"

struct Lrn {
    int cross;
    int n;
    float alpha_over_area;
    float beta;
    float k;
};

template <class T>
__device__ float lrn_scale(Tensor x, const T* xp, Lrn l, int64_t n, int64_t c, int64_t h, int64_t w) {
    const int pad = (l.n - 1) / 2;
    float sum = 0.f;
    if (l.cross) {
        for (int64_t cc = c - pad; cc < c - pad + l.n; ++cc) {
            if (cc < 0 || cc >= x.lens[1]) continue;
            float v = to_f(xp[n * x.strides[0] + cc * x.strides[1] + h * x.strides[2] + w * x.strides[3]]);
            sum += v * v;
        }
    } else {
        for (int64_t hh = h - pad; hh < h - pad + l.n; ++hh)
            for (int64_t ww = w - pad; ww < w - pad + l.n; ++ww) {
                if (hh < 0 || hh >= x.lens[2] || ww < 0 || ww >= x.lens[3]) continue;
                float v = to_f(xp[n * x.strides[0] + c * x.strides[1] + hh * x.strides[2] + ww * x.strides[3]]);
                sum += v * v;
            }
    }
    return l.k + sum * l.alpha_over_area;
}

template <class T>
__device__ void lrn_fwd_impl(Tensor x, const T* xp, Tensor y, T* yp, Lrn l, float* scale, float alpha, float beta) {
    GRID_LOOP(i, y.numel()) {
        int64_t w = i % x.lens[3], h = (i / x.lens[3]) % x.lens[2], c = (i / (x.lens[3] * x.lens[2])) % x.lens[1];
        int64_t n = i / (x.lens[3] * x.lens[2] * x.lens[1]);
        float s = lrn_scale(x, xp, l, n, c, h, w);
        float xv = to_f(xp[x.offset(i)]);
        T* o = yp + y.offset(i);
        float r = alpha * xv * __powf(s, -l.beta);
        if (beta != 0.f) r += beta * to_f(*o);
        *o = from_f<T>(r);
        if (scale) scale[i] = s;
    }
}
INSTANTIATE(lrn_fwd, (Tensor x, const T* xp, Tensor y, T* yp, Lrn l, float* scale, float alpha, float beta),
            (x, xp, y, yp, l, scale, alpha, beta))

// dx = dy * scale^-beta - 2 * alpha_over_area * beta * x * sum over the windows holding x of dy * y / scale.
template <class T>
__device__ void lrn_bwd_impl(Tensor y, const T* yp, Tensor dy, const T* dyp, Tensor x, const T* xp, Tensor dx,
                             T* dxp, Lrn l, float alpha, float beta) {
    const int pad = (l.n - 1) / 2;
    GRID_LOOP(i, dx.numel()) {
        int64_t w = i % x.lens[3], h = (i / x.lens[3]) % x.lens[2], c = (i / (x.lens[3] * x.lens[2])) % x.lens[1];
        int64_t n = i / (x.lens[3] * x.lens[2] * x.lens[1]);
        float acc = 0.f;
        if (l.cross) {
            for (int64_t cc = c + pad - l.n + 1; cc <= c + pad; ++cc) {
                if (cc < 0 || cc >= x.lens[1]) continue;
                int64_t yo = n * y.strides[0] + cc * y.strides[1] + h * y.strides[2] + w * y.strides[3];
                int64_t dyo = n * dy.strides[0] + cc * dy.strides[1] + h * dy.strides[2] + w * dy.strides[3];
                acc += to_f(dyp[dyo]) * to_f(yp[yo]) / lrn_scale(x, xp, l, n, cc, h, w);
            }
        } else {
            for (int64_t hh = h + pad - l.n + 1; hh <= h + pad; ++hh)
                for (int64_t ww = w + pad - l.n + 1; ww <= w + pad; ++ww) {
                    if (hh < 0 || hh >= x.lens[2] || ww < 0 || ww >= x.lens[3]) continue;
                    int64_t yo = n * y.strides[0] + c * y.strides[1] + hh * y.strides[2] + ww * y.strides[3];
                    int64_t dyo = n * dy.strides[0] + c * dy.strides[1] + hh * dy.strides[2] + ww * dy.strides[3];
                    acc += to_f(dyp[dyo]) * to_f(yp[yo]) / lrn_scale(x, xp, l, n, c, hh, ww);
                }
        }
        float s = lrn_scale(x, xp, l, n, c, h, w);
        float xv = to_f(xp[x.offset(i)]);
        float v = to_f(dyp[dy.offset(i)]) * __powf(s, -l.beta) - 2.f * l.alpha_over_area * l.beta * xv * acc;
        T* o = dxp + dx.offset(i);
        float r = alpha * v;
        if (beta != 0.f) r += beta * to_f(*o);
        *o = from_f<T>(r);
    }
}
INSTANTIATE(lrn_bwd,
            (Tensor y, const T* yp, Tensor dy, const T* dyp, Tensor x, const T* xp, Tensor dx, T* dxp, Lrn l,
             float alpha, float beta),
            (y, yp, dy, dyp, x, xp, dx, dxp, l, alpha, beta))
