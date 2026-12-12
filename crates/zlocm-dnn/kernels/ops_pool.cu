// MIOpen's max pooling over 2 or 3 spatial dimensions (a 2-dimensional one has depth 1): the forward saves the index
// of each maximum in MIOpen's workspace (within the window, or within the input image), the backward sends each
// gradient to the input its index names. Tensors are N, C, D, H, W.
#include "common.cuh"

struct Pool {
    int k[3];
    int pad[3];
    int stride[3];
};

template <class I>
__device__ void store_index(void* ws, int width, int64_t i, int64_t v) {
    ((I*)ws)[i] = (I)v;
}

__device__ __forceinline__ int64_t load_index(const void* ws, int width, int64_t i) {
    switch (width) {
    case 1: return ((const uint8_t*)ws)[i];
    case 2: return ((const uint16_t*)ws)[i];
    case 4: return ((const uint32_t*)ws)[i];
    default: return (int64_t)((const uint64_t*)ws)[i];
    }
}

// The workspace holds one index per output element, in the order of the output's lengths.
template <class T>
__device__ void maxpool_fwd_impl(Tensor x, const T* xp, Tensor y, T* yp, Pool p, void* ws, int width, int image,
                                 float alpha, float beta) {
    const int64_t D = x.lens[2], H = x.lens[3], W = x.lens[4];
    const int64_t OD = y.lens[2], OH = y.lens[3], OW = y.lens[4];
    GRID_LOOP(i, y.numel()) {
        int64_t ow = i % OW, oh = (i / OW) % OH, od = (i / (OW * OH)) % OD;
        int64_t c = (i / (OW * OH * OD)) % y.lens[1], n = i / (OW * OH * OD * y.lens[1]);
        float best = -3.402823466e+38f;
        int64_t idx = 0;
        for (int kd = 0; kd < p.k[0]; ++kd)
            for (int kh = 0; kh < p.k[1]; ++kh)
                for (int kw = 0; kw < p.k[2]; ++kw) {
                    int64_t d = od * p.stride[0] + kd - p.pad[0];
                    int64_t h = oh * p.stride[1] + kh - p.pad[1];
                    int64_t w = ow * p.stride[2] + kw - p.pad[2];
                    if (d < 0 || d >= D || h < 0 || h >= H || w < 0 || w >= W) continue;
                    float v = to_f(xp[n * x.strides[0] + c * x.strides[1] + d * x.strides[2] + h * x.strides[3] +
                                      w * x.strides[4]]);
                    if (v > best) {
                        best = v;
                        idx = image ? (w + W * (h + H * d)) : (kw + p.k[2] * (kh + p.k[1] * kd));
                    }
                }
        T* o = yp + y.offset(i);
        float r = alpha * best;
        if (beta != 0.f) r += beta * to_f(*o);
        *o = from_f<T>(r);
        if (ws) {
            switch (width) {
            case 1: store_index<uint8_t>(ws, width, i, idx); break;
            case 2: store_index<uint16_t>(ws, width, i, idx); break;
            case 4: store_index<uint32_t>(ws, width, i, idx); break;
            default: store_index<uint64_t>(ws, width, i, idx); break;
            }
        }
    }
}
INSTANTIATE(maxpool_fwd,
            (Tensor x, const T* xp, Tensor y, T* yp, Pool p, void* ws, int width, int image, float alpha,
             float beta),
            (x, xp, y, yp, p, ws, width, image, alpha, beta))

// Each input element gathers the gradients of the outputs whose windows cover it and whose index names it.
template <class T>
__device__ void maxpool_bwd_impl(Tensor dy, const T* dyp, Tensor dx, T* dxp, Pool p, const void* ws, int width,
                                 int image, float alpha, float beta) {
    const int64_t D = dx.lens[2], H = dx.lens[3], W = dx.lens[4];
    const int64_t OD = dy.lens[2], OH = dy.lens[3], OW = dy.lens[4];
    GRID_LOOP(i, dx.numel()) {
        int64_t w = i % W, h = (i / W) % H, d = (i / (W * H)) % D;
        int64_t c = (i / (W * H * D)) % dx.lens[1], n = i / (W * H * D * dx.lens[1]);
        float sum = 0.f;
        // Outputs o with o * stride - pad <= pos < o * stride - pad + k.
        int64_t lo[3], hi[3];
        int64_t pos[3] = {d, h, w}, outs[3] = {OD, OH, OW};
        for (int a = 0; a < 3; ++a) {
            int64_t q = pos[a] + p.pad[a];
            int64_t l = q - p.k[a] + 1;
            lo[a] = l <= 0 ? 0 : (l + p.stride[a] - 1) / p.stride[a];
            hi[a] = q / p.stride[a];
            if (hi[a] > outs[a] - 1) hi[a] = outs[a] - 1;
        }
        for (int64_t od = lo[0]; od <= hi[0]; ++od)
            for (int64_t oh = lo[1]; oh <= hi[1]; ++oh)
                for (int64_t ow = lo[2]; ow <= hi[2]; ++ow) {
                    int64_t oi = ((((n * dy.lens[1]) + c) * OD + od) * OH + oh) * OW + ow;
                    int64_t idx = load_index(ws, width, oi);
                    int64_t want = image ? (w + W * (h + H * d))
                                         : ((w - (ow * p.stride[2] - p.pad[2])) +
                                            p.k[2] * ((h - (oh * p.stride[1] - p.pad[1])) +
                                                      p.k[1] * (d - (od * p.stride[0] - p.pad[0]))));
                    if (idx == want)
                        sum += to_f(dyp[n * dy.strides[0] + c * dy.strides[1] + od * dy.strides[2] +
                                        oh * dy.strides[3] + ow * dy.strides[4]]);
                }
        T* o = dxp + dx.offset(i);
        float r = alpha * sum;
        if (beta != 0.f) r += beta * to_f(*o);
        *o = from_f<T>(r);
    }
}
INSTANTIATE(maxpool_bwd,
            (Tensor dy, const T* dyp, Tensor dx, T* dxp, Pool p, const void* ws, int width, int image, float alpha,
             float beta),
            (dy, dyp, dx, dxp, p, ws, width, image, alpha, beta))
