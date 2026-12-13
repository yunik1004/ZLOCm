// MIOpen's kernels compute in the precision of their data type (`_FLOAT`): half arithmetic for half data, each
// operation rounded to half (a float operation rounded once to half is the half operation's result, float's 24
// bits being more than twice half's 11 plus 2), float for float, double for double. `Prec<T>` names that type
// (float for bfloat16, which MIOpen's OpenCL kernels have no arithmetic for); the overloads below are the OpenCL
// built-ins on it as MIOpen's kernels take them on gfx950 (amd_math.h: ROCm 7.2.4's ocml and LLVM's lowerings of
// float and half `exp`, `log`, `tanh`, `pow`, `sqrt` and of OpenCL's float and half division); double's are ocml's
// `exp` and `log` and CUDA's others, where MIOpen's kernels have none to follow.
#pragma once
#include "amd_math.h"
#include "common.cuh"

template <class T> struct Prec { typedef float type; };
template <> struct Prec<__half> { typedef __half type; };
template <> struct Prec<double> { typedef double type; };

template <class P> __device__ __forceinline__ P p_of(float v) { return (P)v; }
template <> __device__ __forceinline__ __half p_of<__half>(float v) { return __float2half_rn(v); }

template <class T> __device__ __forceinline__ typename Prec<T>::type to_p(T v) { return to_acc(v); }
template <> __device__ __forceinline__ __half to_p<__half>(__half v) { return v; }
template <class T> __device__ __forceinline__ T from_p(typename Prec<T>::type v) { return from_acc<T>(v); }
template <> __device__ __forceinline__ __half from_p<__half>(__half v) { return v; }

__device__ __forceinline__ float p_exp(float x) { return zlocm_amd::expf(x); }
__device__ __forceinline__ double p_exp(double x) { return zlocm_amd::exp(x); }
__device__ __forceinline__ __half p_exp(__half x) { return zlocm_amd::hexp(x); }
__device__ __forceinline__ float p_log(float x) { return zlocm_amd::logf(x); }
__device__ __forceinline__ double p_log(double x) { return zlocm_amd::log(x); }
__device__ __forceinline__ __half p_log(__half x) { return zlocm_amd::hlog(x); }
__device__ __forceinline__ float p_tanh(float x) { return zlocm_amd::tanhf(x); }
__device__ __forceinline__ double p_tanh(double x) { return tanh(x); }
__device__ __forceinline__ __half p_tanh(__half x) { return zlocm_amd::htanh(x); }
__device__ __forceinline__ float p_pow(float x, float y) { return zlocm_amd::powf(x, y); }
__device__ __forceinline__ double p_pow(double x, double y) { return pow(x, y); }
__device__ __forceinline__ __half p_pow(__half x, __half y) { return zlocm_amd::hpow(x, y); }
__device__ __forceinline__ float p_sqrt(float x) { return zlocm_amd::sqrtf(x); }
__device__ __forceinline__ double p_sqrt(double x) { return sqrt(x); }
__device__ __forceinline__ __half p_sqrt(__half x) { return hsqrt(x); }
// OpenCL's division: 2.5 ulp for float, LLVM's sequence for half, correctly rounded for double.
__device__ __forceinline__ float p_div(float x, float y) { return zlocm_amd::divf(x, y); }
__device__ __forceinline__ double p_div(double x, double y) { return x / y; }
__device__ __forceinline__ __half p_div(__half x, __half y) { return zlocm_amd::hdiv(x, y); }
__device__ __forceinline__ float p_fabs(float x) { return fabsf(x); }
__device__ __forceinline__ double p_fabs(double x) { return fabs(x); }
__device__ __forceinline__ __half p_fabs(__half x) { return __habs(x); }
// OpenCL's fmin / fmax: the other operand when one is NaN.
__device__ __forceinline__ float p_fmin(float x, float y) { return fminf(x, y); }
__device__ __forceinline__ double p_fmin(double x, double y) { return fmin(x, y); }
__device__ __forceinline__ __half p_fmin(__half x, __half y) { return __hmin(x, y); }
__device__ __forceinline__ float p_fmax(float x, float y) { return fmaxf(x, y); }
__device__ __forceinline__ double p_fmax(double x, double y) { return fmax(x, y); }
__device__ __forceinline__ __half p_fmax(__half x, __half y) { return __hmax(x, y); }
// a * b + c contracted, as AMD's compilers make it of `a * b + c` (FP_CONTRACT on).
__device__ __forceinline__ float p_fma(float a, float b, float c) { return fmaf(a, b, c); }
__device__ __forceinline__ double p_fma(double a, double b, double c) { return fma(a, b, c); }
__device__ __forceinline__ __half p_fma(__half a, __half b, __half c) { return __hfma(a, b, c); }

// A host-converted parameter of precision P, passed as its bits: float and double as themselves, half as 16 bits.
template <class P> struct Param { typedef P type; };
template <> struct Param<__half> { typedef unsigned short type; };
template <class P> __device__ __forceinline__ P param(typename Param<P>::type v) { return v; }
template <> __device__ __forceinline__ __half param<__half>(unsigned short v) { return __ushort_as_half(v); }
