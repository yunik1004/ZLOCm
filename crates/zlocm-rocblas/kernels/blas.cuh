// What blas.cu's kernels share: operands, scalars, element types and their arithmetic in each execution type.
#pragma once

#include <cuda_bf16.h>
#include <cuda_fp16.h>
#include <stdint.h>

#include "rot_calc.h"

typedef __half h;
typedef float s;
typedef double d;
typedef zl_complex<float> c;
typedef zl_complex<double> z;

// Element types (`Op::type`, `Sc::type`), as src/internal's `Ty`.
enum { T_H = 0, T_B = 1, T_S = 2, T_D = 3, T_C = 4, T_Z = 5, T_I32 = 6, T_I64 = 7, T_I8 = 8 };

__device__ inline int esize(int t) {
    switch (t) {
    case T_H:
    case T_B: return 2;
    case T_S:
    case T_I32: return 4;
    case T_D:
    case T_C:
    case T_I64: return 8;
    case T_Z: return 16;
    default: return 1;
    }
}
__device__ inline bool is_real_type(int t) { return t != T_C && t != T_Z; }

// An operand: element (offset + i) of batch b's vector or matrix, whose base is `p` + b * stride (strided) or
// `((T**)p)[b]` (an array of pointers); `ld` is a vector's increment or a matrix's leading dimension.
struct Op {
    const char* p;
    int64_t off, ld, stride;
    int32_t array, type;
};

// A scalar: batch b's is at `p` + b * stride (device pointer mode), or `host` (a value) when `p` is null.
struct Sc {
    const char* p;
    int64_t stride;
    int32_t type, pad;
    unsigned long long host[2];
};

// Batch b's first element of `o`.
__device__ inline char* base(const Op& o, int64_t b) {
    if (!o.p) return nullptr;
    int64_t es = esize(o.type);
    if (o.array) return const_cast<char*>(reinterpret_cast<const char* const*>(o.p)[b]) + o.off * es;
    return const_cast<char*>(o.p) + (o.off + b * o.stride) * es;
}

// The index of a vector's first element: its last for a negative increment.
__device__ inline int64_t start(int64_t n, int64_t inc) { return inc < 0 ? (1 - n) * inc : 0; }

#define GRID_LOOP(i, n)                                                                                             \
    for (int64_t i = blockIdx.x * (int64_t)blockDim.x + threadIdx.x; i < (n); i += (int64_t)blockDim.x * gridDim.x)
#define BATCH_LOOP(b, batch) for (int64_t b = blockIdx.z; b < (batch); b += gridDim.z)

// ---- arithmetic: real types as themselves, complex ones zl_complex; half in half ----
template <typename E> __device__ inline E zero() { return E(0); }
template <> __device__ inline h zero<h>() { return __float2half(0.f); }
template <> __device__ inline c zero<c>() { return c(0.f, 0.f); }
template <> __device__ inline z zero<z>() { return z(0., 0.); }
template <typename E> __device__ inline E one() { return E(1); }
template <> __device__ inline h one<h>() { return __float2half(1.f); }
template <> __device__ inline c one<c>() { return c(1.f, 0.f); }
template <> __device__ inline z one<z>() { return z(1., 0.); }

__device__ inline bool is_zero(h v) { return __half2float(v) == 0.f; }
__device__ inline bool is_zero(float v) { return v == 0.f; }
__device__ inline bool is_zero(double v) { return v == 0.; }
__device__ inline bool is_zero(c v) { return v.x == 0.f && v.y == 0.f; }
__device__ inline bool is_zero(z v) { return v.x == 0. && v.y == 0.; }

__device__ inline h conj_(h v) { return v; }
__device__ inline float conj_(float v) { return v; }
__device__ inline double conj_(double v) { return v; }
__device__ inline c conj_(c v) { return c(v.x, -v.y); }
__device__ inline z conj_(z v) { return z(v.x, -v.y); }

// The real part, as the execution type's real type (re) or as the execution type (real_part).
__device__ inline float re(h v) { return __half2float(v); }
__device__ inline float re(float v) { return v; }
__device__ inline double re(double v) { return v; }
__device__ inline float re(c v) { return v.x; }
__device__ inline double re(z v) { return v.x; }
template <typename E> __device__ inline E real_part(E v) { return v; }
template <> __device__ inline c real_part<c>(c v) { return c(v.x, 0.f); }
template <> __device__ inline z real_part<z>(z v) { return z(v.x, 0.); }

__device__ inline h scale_real(float a, h v) { return __float2half(a) * v; }
__device__ inline float scale_real(float a, float v) { return a * v; }
__device__ inline double scale_real(double a, double v) { return a * v; }
__device__ inline c scale_real(float a, c v) { return c(a * v.x, a * v.y); }
__device__ inline z scale_real(double a, z v) { return z(a * v.x, a * v.y); }

// a b + acc.
__device__ inline h fma_(h a, h b, h acc) { return __hfma(a, b, acc); }
__device__ inline float fma_(float a, float b, float acc) { return fmaf(a, b, acc); }
__device__ inline double fma_(double a, double b, double acc) { return fma(a, b, acc); }
__device__ inline c fma_(c a, c b, c acc) { return acc + a * b; }
__device__ inline z fma_(z a, z b, z acc) { return acc + a * b; }

// |v|^2 and |re v| + |im v|, as the execution type.
__device__ inline h abs2(h v) { return v * v; }
__device__ inline float abs2(float v) { return v * v; }
__device__ inline double abs2(double v) { return v * v; }
__device__ inline c abs2(c v) { return c(v.x * v.x + v.y * v.y, 0.f); }
__device__ inline z abs2(z v) { return z(v.x * v.x + v.y * v.y, 0.); }
__device__ inline h abs1(h v) { return __habs(v); }
__device__ inline float abs1(float v) { return fabsf(v); }
__device__ inline double abs1(double v) { return fabs(v); }
__device__ inline c abs1(c v) { return c(fabsf(v.x) + fabsf(v.y), 0.f); }
__device__ inline z abs1(z v) { return z(fabs(v.x) + fabs(v.y), 0.); }
__device__ inline h sqrt_real(h v) { return hsqrt(v); }
__device__ inline float sqrt_real(float v) { return sqrtf(v); }
__device__ inline double sqrt_real(double v) { return sqrt(v); }
__device__ inline c sqrt_real(c v) { return c(sqrtf(v.x), 0.f); }
__device__ inline z sqrt_real(z v) { return z(sqrt(v.x), 0.); }

template <typename E> __device__ inline E shfl_down(E v, int o) { return __shfl_down_sync(0xffffffffu, v, o); }
template <> __device__ inline c shfl_down<c>(c v, int o) {
    return c(__shfl_down_sync(0xffffffffu, v.x, o), __shfl_down_sync(0xffffffffu, v.y, o));
}
template <> __device__ inline z shfl_down<z>(z v, int o) {
    return z(__shfl_down_sync(0xffffffffu, v.x, o), __shfl_down_sync(0xffffffffu, v.y, o));
}
// The sum of a warp's values, in lane 0.
template <typename E> __device__ inline E warp_sum(E v) {
    for (int o = 16; o > 0; o /= 2) v = v + shfl_down(v, o);
    return v;
}

// ---- loads and stores of any element type in an execution type ----
template <typename E> __device__ inline E from_real(double v);
template <> __device__ inline h from_real<h>(double v) { return __double2half(v); }
template <> __device__ inline float from_real<float>(double v) { return (float)v; }
template <> __device__ inline double from_real<double>(double v) { return v; }
template <> __device__ inline c from_real<c>(double v) { return c((float)v, 0.f); }
template <> __device__ inline z from_real<z>(double v) { return z(v, 0.); }
template <typename E> __device__ inline E from_complex(double x, double y) { return from_real<E>(x); }
template <> __device__ inline c from_complex<c>(double x, double y) { return c((float)x, (float)y); }
template <> __device__ inline z from_complex<z>(double x, double y) { return z(x, y); }

// Element i of `p` (of type t) in the execution type E.
template <typename E> __device__ inline E ld(const char* p, int t, int64_t i) {
    switch (t) {
    case T_H: {
        h v = reinterpret_cast<const h*>(p)[i];
        if constexpr (sizeof(E) == sizeof(h)) return v;
        else if constexpr (sizeof(E) == sizeof(float) && !__is_same(E, c)) return __half2float(v);
        else return from_real<E>(__half2float(v));
    }
    case T_B: {
        float v = __bfloat162float(reinterpret_cast<const __nv_bfloat16*>(p)[i]);
        if constexpr (__is_same(E, float)) return v;
        else return from_real<E>(v);
    }
    case T_S: {
        float v = reinterpret_cast<const float*>(p)[i];
        if constexpr (__is_same(E, float)) return v;
        else if constexpr (__is_same(E, c)) return c(v, 0.f);
        else if constexpr (__is_same(E, h)) return __float2half(v);
        else return from_real<E>(v);
    }
    case T_D: return from_real<E>(reinterpret_cast<const double*>(p)[i]);
    case T_C: {
        const float* q = reinterpret_cast<const float*>(p) + 2 * i;
        if constexpr (__is_same(E, c)) return c(q[0], q[1]);
        else return from_complex<E>(q[0], q[1]);
    }
    case T_Z: {
        const double* q = reinterpret_cast<const double*>(p) + 2 * i;
        return from_complex<E>(q[0], q[1]);
    }
    case T_I32: return from_real<E>(reinterpret_cast<const int32_t*>(p)[i]);
    case T_I64: return from_real<E>((double)reinterpret_cast<const int64_t*>(p)[i]);
    default: return from_real<E>(reinterpret_cast<const int8_t*>(p)[i]);
    }
}

__device__ inline double to_double(h v) { return __half2float(v); }
__device__ inline double to_double(float v) { return v; }
__device__ inline double to_double(double v) { return v; }
__device__ inline double to_double(c v) { return v.x; }
__device__ inline double to_double(z v) { return v.x; }
__device__ inline double imag_double(h) { return 0; }
__device__ inline double imag_double(float) { return 0; }
__device__ inline double imag_double(double) { return 0; }
__device__ inline double imag_double(c v) { return v.y; }
__device__ inline double imag_double(z v) { return v.y; }

// Stores v (execution type E) as element i of `p` (of type t), rounded to nearest.
template <typename E> __device__ inline void st(char* p, int t, int64_t i, E v) {
    switch (t) {
    case T_H:
        if constexpr (__is_same(E, h)) reinterpret_cast<h*>(p)[i] = v;
        else if constexpr (__is_same(E, float)) reinterpret_cast<h*>(p)[i] = __float2half(v);
        else reinterpret_cast<h*>(p)[i] = __double2half(to_double(v));
        break;
    case T_B:
        if constexpr (__is_same(E, float)) reinterpret_cast<__nv_bfloat16*>(p)[i] = __float2bfloat16(v);
        else reinterpret_cast<__nv_bfloat16*>(p)[i] = __double2bfloat16(to_double(v));
        break;
    case T_S:
        if constexpr (__is_same(E, float)) reinterpret_cast<float*>(p)[i] = v;
        else if constexpr (__is_same(E, c)) reinterpret_cast<float*>(p)[i] = v.x;
        else reinterpret_cast<float*>(p)[i] = (float)to_double(v);
        break;
    case T_D: reinterpret_cast<double*>(p)[i] = to_double(v); break;
    case T_C: {
        float* q = reinterpret_cast<float*>(p) + 2 * i;
        if constexpr (__is_same(E, c)) {
            q[0] = v.x;
            q[1] = v.y;
        } else {
            q[0] = (float)to_double(v);
            q[1] = (float)imag_double(v);
        }
        break;
    }
    case T_Z: {
        double* q = reinterpret_cast<double*>(p) + 2 * i;
        q[0] = to_double(v);
        q[1] = imag_double(v);
        break;
    }
    case T_I32: reinterpret_cast<int32_t*>(p)[i] = (int32_t)to_double(v); break;
    case T_I64: reinterpret_cast<int64_t*>(p)[i] = (int64_t)to_double(v); break;
    default: reinterpret_cast<int8_t*>(p)[i] = (int8_t)to_double(v); break;
    }
}

// Batch b's value of the scalar.
template <typename E> __device__ inline E scalar(const Sc& s, int64_t b) {
    if (s.p) return ld<E>(s.p + b * s.stride * esize(s.type), s.type, 0);
    return ld<E>(reinterpret_cast<const char*>(s.host), s.type, 0);
}
