// Small kernels the other modules share: strided copy with scaling (y = alpha * x + beta * y over two strided
// tensors of the same lengths), used where cuDNN needs a layout it can take, and MIOpen's float-to-half and
// float-to-bfloat16 `CastTensor`.
#include "common.cuh"

template <class T>
__device__ void copy_scaled_impl(Tensor x, const T* xp, Tensor y, T* yp, float alpha, float beta) {
    GRID_LOOP(i, y.numel()) {
        float v = alpha * to_f(xp[x.offset(i)]);
        T* o = yp + y.offset(i);
        if (beta != 0.f) v += beta * to_f(*o);
        *o = from_f<T>(v);
    }
}
INSTANTIATE(copy_scaled, (Tensor x, const T* xp, Tensor y, T* yp, float alpha, float beta),
            (x, xp, y, yp, alpha, beta))

// `CastTensor` with alpha 1 of `n` packed floats into half (`SubTensorOpWithCastTensor*d` of
// MIOpenSubTensorOpWithCastTensorKernel.cl): rounded to nearest even, values from 65504 up written as 65504 when
// `clamp`.
extern "C" __global__ void cast_f32_f16(const float* x, __half* y, int64_t n, int32_t clamp) {
    GRID_LOOP(i, n) {
        float v = x[i];
        y[i] = __float2half_rn(clamp != 0 && v >= 65504.f ? 65504.f : v);
    }
}

// `CastTensor` with alpha 1 of `n` packed floats into bfloat16: `float_to_bfloat16` with MIOPEN_USE_RNE_BFLOAT16
// (bfloat16_dev.hpp): rounded to nearest even, infinities kept, NaN payloads kept (a signaling NaN's low mantissa
// bits folded into bit 16).
extern "C" __global__ void cast_f32_bf16(const float* x, uint16_t* y, int64_t n) {
    GRID_LOOP(i, n) {
        uint32_t u = __float_as_uint(x[i]);
        if ((~u & 0x7f800000u) == 0) {
            if ((u & 0xffffu) != 0) u |= 0x10000u;
        } else {
            u += 0x7fffu + ((u >> 16) & 1u);
        }
        y[i] = (uint16_t)(u >> 16);
    }
}
