// Direct convolutions: the fallback when cuDNN has no algorithm for a problem (layouts, data types it does not take).
// Tensors are 5-dimensional (N, C, D, H, W; fewer spatial dimensions padded with length 1), any strides. Roles are
// cuDNN's: x [N, C, ...] is the forward input, w [K, C / groups, ...] the filter, y [N, K, ...] the forward output.
// Each kernel computes out = alpha * result + beta * out, accumulating in float (double for double data).
#include "common.cuh"

struct ConvParams {
    int32_t groups;
    int32_t pad[3];
    int32_t stride[3];
    int32_t dilation[3];
};

template <class T> struct Out { typedef T type; };

// y = conv(x, w); one thread per element of y.
template <class TI, class TO, class A>
__device__ void conv_fwd(Tensor x, const TI* xp, Tensor w, const TI* wp, Tensor y, TO* yp, ConvParams p, A alpha,
                         A beta) {
    const int64_t K = y.lens[1], C = x.lens[1], Cg = w.lens[1], Kg = K / p.groups;
    GRID_LOOP(i, y.numel()) {
        int64_t idx[5], t = i;
        for (int d = 4; d >= 0; --d) { idx[d] = t % y.lens[d]; t /= y.lens[d]; }
        const int64_t n = idx[0], k = idx[1], g = k / Kg;
        A acc = 0;
        for (int64_t c = 0; c < Cg; ++c)
            for (int64_t r0 = 0; r0 < w.lens[2]; ++r0) {
                int64_t i0 = idx[2] * p.stride[0] - p.pad[0] + r0 * p.dilation[0];
                if (i0 < 0 || i0 >= x.lens[2]) continue;
                for (int64_t r1 = 0; r1 < w.lens[3]; ++r1) {
                    int64_t i1 = idx[3] * p.stride[1] - p.pad[1] + r1 * p.dilation[1];
                    if (i1 < 0 || i1 >= x.lens[3]) continue;
                    for (int64_t r2 = 0; r2 < w.lens[4]; ++r2) {
                        int64_t i2 = idx[4] * p.stride[2] - p.pad[2] + r2 * p.dilation[2];
                        if (i2 < 0 || i2 >= x.lens[4]) continue;
                        int64_t xi[5] = {n, g * Cg + c, i0, i1, i2}, wi[5] = {k, c, r0, r1, r2};
                        acc += (A)to_acc(xp[x.at(xi)]) * (A)to_acc(wp[w.at(wi)]);
                    }
                }
            }
        (void)C;
        TO* o = yp + y.offset(i);
        A v = alpha * acc;
        if (beta != (A)0) v += beta * (A)to_acc(*o);
        *o = from_acc<TO>(v);
    }
}

// dx = conv_backward_data(dy, w); one thread per element of dx.
template <class T, class A>
__device__ void conv_bwd_data(Tensor x, T* xp, Tensor w, const T* wp, Tensor y, const T* yp, ConvParams p, A alpha,
                              A beta) {
    const int64_t K = y.lens[1], Cg = w.lens[1], Kg = K / p.groups;
    GRID_LOOP(i, x.numel()) {
        int64_t idx[5], t = i;
        for (int d = 4; d >= 0; --d) { idx[d] = t % x.lens[d]; t /= x.lens[d]; }
        const int64_t n = idx[0], c = idx[1], g = c / Cg, cg = c % Cg;
        A acc = 0;
        for (int64_t kk = 0; kk < Kg; ++kk) {
            const int64_t k = g * Kg + kk;
            for (int64_t r0 = 0; r0 < w.lens[2]; ++r0) {
                int64_t q0 = idx[2] + p.pad[0] - r0 * p.dilation[0];
                if (q0 < 0 || q0 % p.stride[0]) continue;
                q0 /= p.stride[0];
                if (q0 >= y.lens[2]) continue;
                for (int64_t r1 = 0; r1 < w.lens[3]; ++r1) {
                    int64_t q1 = idx[3] + p.pad[1] - r1 * p.dilation[1];
                    if (q1 < 0 || q1 % p.stride[1]) continue;
                    q1 /= p.stride[1];
                    if (q1 >= y.lens[3]) continue;
                    for (int64_t r2 = 0; r2 < w.lens[4]; ++r2) {
                        int64_t q2 = idx[4] + p.pad[2] - r2 * p.dilation[2];
                        if (q2 < 0 || q2 % p.stride[2]) continue;
                        q2 /= p.stride[2];
                        if (q2 >= y.lens[4]) continue;
                        int64_t yi[5] = {n, k, q0, q1, q2}, wi[5] = {k, cg, r0, r1, r2};
                        acc += (A)to_acc(yp[y.at(yi)]) * (A)to_acc(wp[w.at(wi)]);
                    }
                }
            }
        }
        T* o = xp + x.offset(i);
        A v = alpha * acc;
        if (beta != (A)0) v += beta * (A)to_acc(*o);
        *o = from_acc<T>(v);
    }
}

// dw = conv_backward_weights(x, dy); one thread per element of dw.
template <class T, class A>
__device__ void conv_bwd_weights(Tensor x, const T* xp, Tensor w, T* wp, Tensor y, const T* yp, ConvParams p, A alpha,
                                 A beta) {
    const int64_t K = y.lens[1], Cg = w.lens[1], Kg = K / p.groups;
    GRID_LOOP(i, w.numel()) {
        int64_t idx[5], t = i;
        for (int d = 4; d >= 0; --d) { idx[d] = t % w.lens[d]; t /= w.lens[d]; }
        const int64_t k = idx[0], c = (k / Kg) * Cg + idx[1];
        A acc = 0;
        for (int64_t n = 0; n < y.lens[0]; ++n)
            for (int64_t q0 = 0; q0 < y.lens[2]; ++q0) {
                int64_t i0 = q0 * p.stride[0] - p.pad[0] + idx[2] * p.dilation[0];
                if (i0 < 0 || i0 >= x.lens[2]) continue;
                for (int64_t q1 = 0; q1 < y.lens[3]; ++q1) {
                    int64_t i1 = q1 * p.stride[1] - p.pad[1] + idx[3] * p.dilation[1];
                    if (i1 < 0 || i1 >= x.lens[3]) continue;
                    for (int64_t q2 = 0; q2 < y.lens[4]; ++q2) {
                        int64_t i2 = q2 * p.stride[2] - p.pad[2] + idx[4] * p.dilation[2];
                        if (i2 < 0 || i2 >= x.lens[4]) continue;
                        int64_t xi[5] = {n, c, i0, i1, i2}, yi[5] = {n, k, q0, q1, q2};
                        acc += (A)to_acc(xp[x.at(xi)]) * (A)to_acc(yp[y.at(yi)]);
                    }
                }
            }
        T* o = wp + w.offset(i);
        A v = alpha * acc;
        if (beta != (A)0) v += beta * (A)to_acc(*o);
        *o = from_acc<T>(v);
    }
}

#define CONV_TYPES(SUFFIX, T, A)                                                                                     \
    extern "C" __global__ void conv_fwd_##SUFFIX(Tensor x, const T* xp, Tensor w, const T* wp, Tensor y, T* yp,      \
                                                 ConvParams p, A alpha, A beta) {                                    \
        conv_fwd<T, T, A>(x, xp, w, wp, y, yp, p, alpha, beta);                                                     \
    }                                                                                                                \
    extern "C" __global__ void conv_bwd_data_##SUFFIX(Tensor x, T* xp, Tensor w, const T* wp, Tensor y, const T* yp, \
                                                      ConvParams p, A alpha, A beta) {                               \
        conv_bwd_data<T, A>(x, xp, w, wp, y, yp, p, alpha, beta);                                                   \
    }                                                                                                                \
    extern "C" __global__ void conv_bwd_weights_##SUFFIX(Tensor x, const T* xp, Tensor w, T* wp, Tensor y,           \
                                                         const T* yp, ConvParams p, A alpha, A beta) {               \
        conv_bwd_weights<T, A>(x, xp, w, wp, y, yp, p, alpha, beta);                                                \
    }

CONV_TYPES(f32, float, float)
CONV_TYPES(f16, __half, float)
CONV_TYPES(bf16, __nv_bfloat16, float)
CONV_TYPES(f64, double, double)

// int8 forward convolutions: int8 data and filter, int32 or float output.
template <> __device__ __forceinline__ int32_t from_f<int32_t>(float v) { return (int32_t)rintf(v); }
extern "C" __global__ void conv_fwd_i8_i32(Tensor x, const int8_t* xp, Tensor w, const int8_t* wp, Tensor y,
                                           int32_t* yp, ConvParams p, float alpha, float beta) {
    conv_fwd<int8_t, int32_t, float>(x, xp, w, wp, y, yp, p, alpha, beta);
}
extern "C" __global__ void conv_fwd_i8_f32(Tensor x, const int8_t* xp, Tensor w, const int8_t* wp, Tensor y,
                                           float* yp, ConvParams p, float alpha, float beta) {
    conv_fwd<int8_t, float, float>(x, xp, w, wp, y, yp, p, alpha, beta);
}
