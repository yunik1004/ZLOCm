// Set, scale and transform of integer tensors (cuDNN's tensor operations take floating-point ones), and MIOpen's
// int8 channel-padding copy.
#include "common.cuh"

template <class T> __device__ void set_int_impl(Tensor y, T* yp, long long v) {
    GRID_LOOP(i, y.numel()) yp[y.offset(i)] = (T)v;
}
template <class T> __device__ void scale_int_impl(Tensor y, T* yp, long long a) {
    GRID_LOOP(i, y.numel()) {
        T* p = yp + y.offset(i);
        *p = (T)(*p * a);
    }
}
template <class T>
__device__ void transform_int_impl(Tensor x, const T* xp, Tensor y, T* yp, float alpha, float beta) {
    GRID_LOOP(i, y.numel()) {
        T* p = yp + y.offset(i);
        double v = (double)alpha * (double)xp[x.offset(i)];
        if (beta != 0.f) v += (double)beta * (double)*p;
        *p = (T)v;
    }
}

#define INT_INSTANCES(NAME, PARAMS, ARGS)                                                                             \
    ZLOCM_INSTANCE_T(NAME, i8, int8_t, PARAMS, ARGS)                                                                  \
    ZLOCM_INSTANCE_T(NAME, i32, int32_t, PARAMS, ARGS)                                                                \
    ZLOCM_INSTANCE_T(NAME, i64, int64_t, PARAMS, ARGS)

INT_INSTANCES(set_int, (Tensor y, T* yp, long long v), (y, yp, v))
INT_INSTANCES(scale_int, (Tensor y, T* yp, long long a), (y, yp, a))
INT_INSTANCES(transform_int, (Tensor x, const T* xp, Tensor y, T* yp, float alpha, float beta),
              (x, xp, y, yp, alpha, beta))
