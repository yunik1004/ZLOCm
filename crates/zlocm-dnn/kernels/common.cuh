// What zlocm-dnn's kernels share: element types as float for arithmetic, and strided tensors (`Tensor`, the layout
// of zlocm_dnn::kernels::TensorInfo) addressed by a linear index over their lengths.
#pragma once
#include <cuda_bf16.h>
#include <cuda_fp16.h>
#include <stdint.h>

#define ZLOCM_MAX_DIMS 8

// A strided tensor: lengths and strides in elements, outermost first.
struct Tensor {
    int32_t ndim;
    int32_t pad;
    int64_t lens[ZLOCM_MAX_DIMS];
    int64_t strides[ZLOCM_MAX_DIMS];

    // The element offset of the `i`-th element in row-major order of the lengths.
    __device__ __forceinline__ int64_t offset(int64_t i) const {
        int64_t off = 0;
        for (int d = ndim - 1; d >= 0; --d) {
            int64_t l = lens[d];
            off += (i % l) * strides[d];
            i /= l;
        }
        return off;
    }

    // The offset of the element at the multi-index `idx`.
    __device__ __forceinline__ int64_t at(const int64_t* idx) const {
        int64_t off = 0;
        for (int d = 0; d < ndim; ++d) off += idx[d] * strides[d];
        return off;
    }

    __device__ __forceinline__ int64_t numel() const {
        int64_t n = 1;
        for (int d = 0; d < ndim; ++d) n *= lens[d];
        return n;
    }
};

template <class T> __device__ __forceinline__ float to_f(T v) { return static_cast<float>(v); }
template <> __device__ __forceinline__ float to_f<__half>(__half v) { return __half2float(v); }
template <> __device__ __forceinline__ float to_f<__nv_bfloat16>(__nv_bfloat16 v) { return __bfloat162float(v); }

template <class T> __device__ __forceinline__ T from_f(float v) { return static_cast<T>(v); }
template <> __device__ __forceinline__ __half from_f<__half>(float v) { return __float2half(v); }
template <> __device__ __forceinline__ __nv_bfloat16 from_f<__nv_bfloat16>(float v) { return __float2bfloat16(v); }

// Accumulation type: double for double, float for the rest.
template <class T> struct Acc { typedef float type; };
template <> struct Acc<double> { typedef double type; };

template <class T> __device__ __forceinline__ typename Acc<T>::type to_acc(T v) { return to_f(v); }
template <> __device__ __forceinline__ double to_acc<double>(double v) { return v; }
template <class T> __device__ __forceinline__ T from_acc(typename Acc<T>::type v) { return from_f<T>(v); }
template <> __device__ __forceinline__ double from_acc<double>(double v) { return v; }

// Grid-stride loop over `n` items.
#define GRID_LOOP(i, n)                                                                                              \
    for (int64_t i = (int64_t)blockIdx.x * blockDim.x + threadIdx.x; i < (int64_t)(n);                               \
         i += (int64_t)blockDim.x * gridDim.x)

// Defines `extern "C"` kernels NAME_f32, NAME_f16, NAME_bf16 and NAME_f64 calling the device function template
// NAME_impl<T>: INSTANTIATE(NAME, (parameters, which may use T), (arguments)). T names the element type inside both.
#define ZLOCM_INSTANCE_T(NAME, SUFFIX, TYPE, PARAMS, ARGS)                                                            \
    namespace NAME##_ns_##SUFFIX {                                                                                    \
    typedef TYPE T;                                                                                                   \
    extern "C" __global__ void NAME##_##SUFFIX PARAMS { NAME##_impl<T> ARGS; }                                        \
    }
#define INSTANTIATE(NAME, PARAMS, ARGS)                                                                               \
    ZLOCM_INSTANCE_T(NAME, f32, float, PARAMS, ARGS)                                                                  \
    ZLOCM_INSTANCE_T(NAME, f16, __half, PARAMS, ARGS)                                                                 \
    ZLOCM_INSTANCE_T(NAME, bf16, __nv_bfloat16, PARAMS, ARGS)                                                         \
    ZLOCM_INSTANCE_T(NAME, f64, double, PARAMS, ARGS)
