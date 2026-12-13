// What rocSOLVER's kernel sources take from HIP, rocBLAS and rocSOLVER's helpers, for the kernels copied from them
// (`jacobi_rocsolver.cuh`): rocBLAS's integer and enumeration types, a complex type with rocBLAS's
// `rocblas_complex_num` arithmetic (constructible from scalars, mixed with reals, `abs` as rocBLAS computes it),
// rocSOLVER's `lartg`, `ceil`, `get_epsilon` / `get_safemin`, and `load_ptr_batch` over this crate's `Buf`.
#pragma once
#include "common.cuh"
#include <assert.h>
#include <type_traits>

typedef int rocblas_int;
typedef i64 rocblas_stride;
typedef int rocblas_esort;
typedef int rocblas_evect;
typedef int rocblas_fill;

constexpr int rocblas_fill_upper = 121;
constexpr int rocblas_fill_lower = 122;
constexpr int rocblas_evect_original = 211;
constexpr int rocblas_evect_tridiagonal = 212;
constexpr int rocblas_evect_none = 213;
constexpr int rocblas_esort_none = 251;
constexpr int rocblas_esort_ascending = 252;

#define BS1 256
#define BS2 32

// rocBLAS's complex numbers: (re, im) with the arithmetic of rocblas_complex_num.
template <class R> struct jcx {
    R x, y;
    jcx() = default;
    template <class U, class = typename std::enable_if<std::is_arithmetic<U>::value>::type>
    __device__ jcx(U r) : x(R(r)), y(0) {}
    __device__ jcx(R r, R i) : x(r), y(i) {}
    __device__ R real() const { return x; }
    __device__ R imag() const { return y; }
};
template <class R> __device__ __forceinline__ jcx<R> operator+(jcx<R> a, jcx<R> b) { return {a.x + b.x, a.y + b.y}; }
template <class R> __device__ __forceinline__ jcx<R> operator-(jcx<R> a, jcx<R> b) { return {a.x - b.x, a.y - b.y}; }
template <class R> __device__ __forceinline__ jcx<R> operator-(jcx<R> a) { return {-a.x, -a.y}; }
template <class R> __device__ __forceinline__ jcx<R> operator*(jcx<R> a, jcx<R> b) {
    return {a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x};
}
template <class R> __device__ __forceinline__ jcx<R> operator*(jcx<R> a, R b) { return {a.x * b, a.y * b}; }
template <class R> __device__ __forceinline__ jcx<R> operator*(R b, jcx<R> a) { return {b * a.x, b * a.y}; }
template <class R> __device__ __forceinline__ jcx<R> operator/(jcx<R> a, R b) { return {a.x / b, a.y / b}; }
template <class R> __device__ __forceinline__ jcx<R> &operator+=(jcx<R> &a, jcx<R> b) { return a = a + b; }
template <class R> __device__ __forceinline__ jcx<R> &operator-=(jcx<R> &a, jcx<R> b) { return a = a - b; }
template <class R> __device__ __forceinline__ bool operator==(jcx<R> a, jcx<R> b) { return a.x == b.x && a.y == b.y; }
template <class R> __device__ __forceinline__ bool operator!=(jcx<R> a, jcx<R> b) { return !(a == b); }

template <class R> __device__ __forceinline__ jcx<R> conj(jcx<R> a) { return {a.x, -a.y}; }
__device__ __forceinline__ float j_real(float a) { return a; }
__device__ __forceinline__ double j_real(double a) { return a; }
template <class R> __device__ __forceinline__ R j_real(jcx<R> a) { return a.x; }
__device__ __forceinline__ float j_norm(float a) { return a * a; }
__device__ __forceinline__ double j_norm(double a) { return a * a; }
template <class R> __device__ __forceinline__ R j_norm(jcx<R> a) { return a.x * a.x + a.y * a.y; }
__device__ __forceinline__ float j_abs(float a) { return fabsf(a); }
__device__ __forceinline__ double j_abs(double a) { return fabs(a); }
// rocblas_complex_num's abs: the larger part times sqrt(1 + ratio^2).
template <class R> __device__ __forceinline__ R j_abs(jcx<R> z) {
    R tr = fabs(z.x), ti = fabs(z.y);
    return tr > ti ? (ti /= tr, tr * sqrt(ti * ti + 1)) : ti ? (tr /= ti, ti * sqrt(tr * tr + 1)) : 0;
}
template <class A, class B> __device__ __forceinline__ auto j_min(A a, B b) { return a < b ? a : b; }
template <class A, class B> __device__ __forceinline__ auto j_max(A a, B b) { return a < b ? b : a; }
template <class X> __device__ __forceinline__ void j_swap(X &a, X &b) {
    X t = a;
    a = b;
    b = t;
}

__device__ __forceinline__ int ceil(int n, int nb) { return (n - 1) / nb + 1; }

// common_host_helpers.hpp: the machine epsilon, and the smallest normal number (1 / max is smaller here).
template <class S> __device__ constexpr double get_epsilon();
template <> __device__ constexpr double get_epsilon<float>() { return 1.1920928955078125e-07; }
template <> __device__ constexpr double get_epsilon<double>() { return 2.220446049250313e-16; }
template <class S> __device__ constexpr double get_safemin();
template <> __device__ constexpr double get_safemin<float>() { return 1.1754943508222875e-38; }
template <> __device__ constexpr double get_safemin<double>() { return 2.2250738585072014e-308; }

// lapack_device_functions.hpp's lartg.
template <class T> __device__ void lartg(T &f, T &g, T &c, T &s, T &r) {
    if (g == 0) {
        c = 1;
        s = 0;
        r = f;
    } else if (f == 0) {
        c = 0;
        s = 1;
        r = -g;
    } else {
        T t;
        if (fabs(g) > fabs(f)) {
            t = -f / g;
            s = 1 / sqrt(1 + t * t);
            c = s * t;
        } else {
            t = -g / f;
            c = 1 / sqrt(1 + t * t);
            s = c * t;
        }
        r = c * f - s * g;
    }
}

// Problem `bid` of the batch `b` (rocSOLVER's shift and stride are this crate's `Buf` offset and stride).
template <class T> __device__ __forceinline__ T *load_ptr_batch(const Buf &b, i64 bid, i64 shift, i64) {
    return ptr<T>(b, bid) + shift;
}
