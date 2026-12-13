// rocSPARSE's own arithmetic, operation by operation, for kernels whose results must round as AMD's do: every
// operation explicitly rounded (no contraction the compiler would choose), complex numbers as
// rocsparse_complex_num of rocSPARSE 7.2.4 (library/include/rocsparse-complex-types.h) computes them, and the
// wavefront reductions of a 64-lane wavefront (rocsparse_common.hpp, `wfreduce_sum`) on 32-lane warps.
#pragma once
#include "common.cuh"

namespace amd {

__device__ __forceinline__ float add(float a, float b) { return __fadd_rn(a, b); }
__device__ __forceinline__ double add(double a, double b) { return __dadd_rn(a, b); }
__device__ __forceinline__ float sub(float a, float b) { return __fsub_rn(a, b); }
__device__ __forceinline__ double sub(double a, double b) { return __dsub_rn(a, b); }
__device__ __forceinline__ float mul(float a, float b) { return __fmul_rn(a, b); }
__device__ __forceinline__ double mul(double a, double b) { return __dmul_rn(a, b); }
__device__ __forceinline__ float div(float a, float b) { return __fdiv_rn(a, b); }
__device__ __forceinline__ double div(double a, double b) { return __ddiv_rn(a, b); }
__device__ __forceinline__ float fma(float a, float b, float c) { return __fmaf_rn(a, b, c); }
__device__ __forceinline__ double fma(double a, double b, double c) { return __fma_rn(a, b, c); }
__device__ __forceinline__ float sqrt(float a) { return __fsqrt_rn(a); }
__device__ __forceinline__ double sqrt(double a) { return __dsqrt_rn(a); }

template <class R> __device__ __forceinline__ cplx<R> add(cplx<R> a, cplx<R> b) { return {add(a.x, b.x), add(a.y, b.y)}; }
template <class R> __device__ __forceinline__ cplx<R> sub(cplx<R> a, cplx<R> b) { return {sub(a.x, b.x), sub(a.y, b.y)}; }
// operator*=: real = fma(x, rx, -y * ry), imag = fma(y, rx, x * ry).
template <class R> __device__ __forceinline__ cplx<R> mul(cplx<R> a, cplx<R> b) {
    return {fma(a.x, b.x, mul(-a.y, b.y)), fma(a.y, b.x, mul(a.x, b.y))};
}
// operator/=: s = 1 / fma(rx, rx, ry * ry), real = fma(x, rx, y * ry) * s, imag = fma(y, rx, -x * ry) * s.
template <class R> __device__ __forceinline__ cplx<R> div(cplx<R> a, cplx<R> b) {
    R s = div(R(1), fma(b.x, b.x, mul(b.y, b.y)));
    return {mul(fma(a.x, b.x, mul(a.y, b.y)), s), mul(fma(a.y, b.x, mul(-a.x, b.y)), s)};
}
// std::fma: real = fma(-p.y, q.y, fma(p.x, q.x, r.x)), imag = fma(p.x, q.y, fma(p.y, q.x, r.y)).
template <class R> __device__ __forceinline__ cplx<R> fma(cplx<R> p, cplx<R> q, cplx<R> r) {
    return {fma(-p.y, q.y, fma(p.x, q.x, r.x)), fma(p.x, q.y, fma(p.y, q.x, r.y))};
}

// rocsparse::abs: x < 0 ? -x : x for reals; std::abs of rocsparse_complex_num for complex numbers (the larger part
// times sqrt(r * r + 1), r the ratio of the parts, the r * r + 1 contracted to one fma as hipcc does).
__device__ __forceinline__ float abs(float a) { return a < 0.0f ? -a : a; }
__device__ __forceinline__ double abs(double a) { return a < 0.0 ? -a : a; }
template <class R> __device__ __forceinline__ R abs(cplx<R> z) {
    R re = abs(z.x), im = abs(z.y);
    if (re > im) {
        im = div(im, re);
        return mul(re, sqrt(fma(im, im, R(1))));
    }
    if (im != R(0)) {
        re = div(re, im);
        return mul(im, sqrt(fma(re, re, R(1))));
    }
    return R(0);
}

// The sum over a 64-lane wavefront `wfreduce_sum` makes (DPP row_shr 1, 2, 4, 8, then row_bcast 15 and 31): a
// balanced tree over neighbouring lanes. Lane l of AMD's wavefront is `lo` (l < 32) or `hi` (l >= 32) of thread
// l % 32 of the warp; every thread gets the sum.
__device__ __forceinline__ float wf64_sum(float lo, float hi) {
    for (int o = 1; o < 32; o <<= 1) {
        lo = add(lo, __shfl_xor_sync(0xffffffffu, lo, o));
        hi = add(hi, __shfl_xor_sync(0xffffffffu, hi, o));
    }
    return add(hi, lo);
}
__device__ __forceinline__ double wf64_sum(double lo, double hi) {
    for (int o = 1; o < 32; o <<= 1) {
        lo = add(lo, __shfl_xor_sync(0xffffffffu, lo, o));
        hi = add(hi, __shfl_xor_sync(0xffffffffu, hi, o));
    }
    return add(hi, lo);
}
// Complex sums reduce their parts separately.
template <class R> __device__ __forceinline__ cplx<R> wf64_sum(cplx<R> lo, cplx<R> hi) {
    return {wf64_sum(lo.x, hi.x), wf64_sum(lo.y, hi.y)};
}

} // namespace amd

// y - a * b as hipcc compiles `y -= a * b`: one fma for real values (contracted), a complex product then a
// difference for complex ones.
__device__ __forceinline__ float sub_mul(float y, float a, float b) { return amd::fma(-a, b, y); }
__device__ __forceinline__ double sub_mul(double y, double a, double b) { return amd::fma(-a, b, y); }
template <class R> __device__ __forceinline__ cplx<R> sub_mul(cplx<R> y, cplx<R> a, cplx<R> b) {
    return amd::sub(y, amd::mul(a, b));
}
__device__ __forceinline__ float neg(float a) { return -a; }
__device__ __forceinline__ double neg(double a) { return -a; }
template <class R> __device__ __forceinline__ cplx<R> neg(cplx<R> a) { return {-a.x, -a.y}; }
// y + a * b as hipcc compiles `y += a * b`: one fma for real values, a complex product then a sum for complex
// ones.
__device__ __forceinline__ float add_mul(float y, float a, float b) { return amd::fma(a, b, y); }
__device__ __forceinline__ double add_mul(double y, double a, double b) { return amd::fma(a, b, y); }
template <class R> __device__ __forceinline__ cplx<R> add_mul(cplx<R> y, cplx<R> a, cplx<R> b) {
    return amd::add(y, amd::mul(a, b));
}
