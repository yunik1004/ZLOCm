// Set, scale and operations (add, multiply, minimum, maximum) of integer tensors (cuDNN's tensor operations
// take floating-point ones), and MIOpen's int8 channel-padding copy.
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
// C = op(alpha1 * A, alpha2 * B) + beta * C in integers, stored truncated to T (MIOpen's HIP tensor kernels with
// MIOPEN_TYPE an integer type).
template <class T>
__device__ void op_tensor_int_impl(int op, Tensor a, const T* ap, Tensor b, const T* bp, Tensor c, T* cp,
                                   long long a1, long long a2, long long beta) {
    // In int, wrapping, as MIOpenTensorKernelsHip.cpp's arithmetic on int8_t and int (promoted to int).
    const unsigned u1 = (unsigned)(int)a1, u2 = (unsigned)(int)a2, ub = (unsigned)(int)beta;
    GRID_LOOP(i, c.numel()) {
        int x = (int)((unsigned)(int)ap[a.offset(i)] * u1), y = (int)((unsigned)(int)bp[b.offset(i)] * u2);
        int r = op == 0 ? (int)((unsigned)x + (unsigned)y) : op == 1 ? (int)((unsigned)x * (unsigned)y)
                : op == 2 ? (x < y ? x : y) : (x > y ? x : y);
        T* p = cp + c.offset(i);
        if (beta != 0) r = (int)((unsigned)(int)*p * ub + (unsigned)r);
        *p = (T)r;
    }
}

#define INT_INSTANCES(NAME, PARAMS, ARGS)                                                                             \
    ZLOCM_INSTANCE_T(NAME, i8, int8_t, PARAMS, ARGS)                                                                  \
    ZLOCM_INSTANCE_T(NAME, i32, int32_t, PARAMS, ARGS)                                                                \
    ZLOCM_INSTANCE_T(NAME, i64, int64_t, PARAMS, ARGS)

INT_INSTANCES(set_int, (Tensor y, T* yp, long long v), (y, yp, v))
// The 16-bit fill of half and bfloat16 tensors (their bits).
ZLOCM_INSTANCE_T(set_int, i16, int16_t, (Tensor y, T* yp, long long v), (y, yp, v))
INT_INSTANCES(scale_int, (Tensor y, T* yp, long long a), (y, yp, a))
INT_INSTANCES(op_tensor_int,
              (int op, Tensor a, const T* ap, Tensor b, const T* bp, Tensor c, T* cp, long long a1, long long a2,
               long long beta),
              (op, a, ap, b, bp, c, cp, a1, a2, beta))
