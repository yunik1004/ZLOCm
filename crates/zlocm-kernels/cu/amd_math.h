// AMD's device math as ROCm 7.2.4 compiles it for gfx950, for zlocm's CUDA ports of AMD's kernels: each function is
// the code AMD's compiler emits for it, operation for operation (each rounding an explicit `__*_rn` intrinsic, so nvcc
// contracts nothing), as llvm-objdump shows it in the real kernels and ROCm 7.2.4's clang emits it for gfx950.
//
// - rocRAND (crates/zlocm-rand/cu/rand.cu) takes the functions librocrand's kernels call, built by hipcc (clang -O3,
//   IEEE mode, f32 and f16 denormals kept, no fast math): `logf`, `expf`, `__sincosf` and the half functions are
//   LLVM's AMDGPU lowerings of the builtins ROCm-Device-Libs' ocml maps them to; double `log`, `exp` and `sincospi`
//   are ocml's own code (amd/device-libs/ocml/src of ROCm 7.2.4: logD_base.h over ep.h, expD_base.h, sincospiD.cl,
//   trigpiredD.cl, sincospiredD.cl; for half, sinH.cl, cosH.cl, trigredH.cl, sincosredH.cl).
// - MIOpen's OpenCL kernels (zlocm-dnn) take the OpenCL built-ins as MIOpen 7.2.4 builds them through comgr
//   (src/comgr.cpp:170-196: -cl-std=CL2.0 -O3, without -cl-fast-relaxed-math or -cl-denorms-are-zero, which are
//   `#if 0`, so no fast math, f32 denormals kept and OpenCL's default precision): `exp`, `log`, `exp2`, `log2`,
//   `sqrt` of float are LLVM's lowerings (as for HIP); `rsqrt`, `tanh`, `pow`, `expm1`, `log1p`, `erf` of float,
//   `exp`, `log`, `tanh`, `pow`, `rsqrt` of half and `rsqrt`, `pow` of double are ocml's code (rsqrtF.cl, tanhF.cl,
//   powF.cl over powF_base.h, eplnF.cl and expepF.cl, expm1F.cl, log1pF.cl over lnepF.cl, erfF.cl; expH.cl,
//   logH.cl, tanhH.cl, powH.cl over powH_base.h, rsqrtH.cl; rsqrtD.cl, powD.cl over powD_base.h, eplnD.cl and
//   expepD.cl; the pairs of ep.h), without ocml's
//   EXTRA_ACCURACY, its unsafe-math and finite-only controls off; float and half division are LLVM's sequences for
//   OpenCL's 2.5-ulp float division and for half's. MIOpen's HIP kernels (hiprtc -O3, src/comgr.cpp:920-955, no fast
//   math) take the same `expf`, `logf`, `rsqrtf` and `log1pf`. A kernel's compiler may still rewrite a combination
//   (half `rsqrt(x)` beside `sqrt(x)` becomes v_rcp_f16 of v_sqrt_f16); the functions are the built-ins alone.
//
// The gfx950 instructions they take whose results AMD does not specify to the bit (v_log_f32, v_exp_f32, v_rcp_f32,
// v_rsq_f32, v_sqrt_f32, v_sin_f32, v_cos_f32, v_rsq_f16, v_rsq_f64, v_rcp_f64) are computed as zlocm's translator
// runs them (crates/zlocm-ptx/src/trans.rs: the same PTX, which its unit test `amd_math_copy_is_the_translation` keeps
// so), so these functions give the bits of the real kernels as zlocm runs them; the correctly rounded ones (v_sqrt_f16,
// fma, ldexp, frexp, fract, rndne, trunc) are exact. tests/integration/common/ocml.rs computes the same functions on
// the host.
#ifndef ZLOCM_KERNELS_AMD_MATH_H_
#define ZLOCM_KERNELS_AMD_MATH_H_

#include <cuda_fp16.h>

#include <math.h>
#include <stdint.h>

namespace zlocm_amd
{

// ---------------------------------------------------------------------------------------------------------------
// gfx950 instructions, as crates/zlocm-ptx/src/trans.rs translates them.

/// `v_log_f32`: log2.
__device__ __forceinline__ float v_log_f32(float x)
{
    unsigned r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b32 %%tc, %1; mov.b32 %%tf, %1; "
        "mul.rn.ftz.f32 %%tf, %%tf, 0f3F800000; mov.b32 %%tb, %%tf; sub.s32 %%td, %%tb, 0x3F3504F3; "
        "shr.s32 %%td, %%td, 23; shl.b32 %%te, %%td, 23; sub.s32 %%tb, %%tb, %%te; mov.b32 %%tg, %%tb; "
        "cvt.f64.f32 %%tz, %%tg; sub.rn.f64 %%tp, %%tz, 0d3FF0000000000000; "
        "add.rn.f64 %%tq, %%tz, 0d3FF0000000000000; div.rn.f64 %%tp, %%tp, %%tq; "
        "mul.rn.f64 %%tq, %%tp, %%tp; mov.f64 %%ty, 0d3FBD8BE0817F5FFE; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3FC00ECD7E080215; fma.rn.f64 %%ty, %%ty, %%tq, 0d3FC1964EC6FC9491; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3FC3703C1F4D0FFE; fma.rn.f64 %%ty, %%ty, %%tq, 0d3FC5B9AC9B743F0D; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3FC89F3B1694CFFE; fma.rn.f64 %%ty, %%ty, %%tq, 0d3FCC68F568D31761; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3FD0C9A84994022D; fma.rn.f64 %%ty, %%ty, %%tq, 0d3FD484B13D7C02A9; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3FDA61762A7ADED9; fma.rn.f64 %%ty, %%ty, %%tq, 0d3FE2776C50EF9BFF; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3FEEC709DC3A03FD; fma.rn.f64 %%ty, %%ty, %%tq, 0d40071547652B82FE; "
        "mul.rn.f64 %%ty, %%ty, %%tp; cvt.rn.f64.s32 %%tz, %%td; add.rn.f64 %%ty, %%ty, %%tz; "
        "setp.eq.f32 %%tP, %%tf, 0f00000000; @%%tP mov.f64 %%ty, 0dFFF0000000000000; "
        "setp.lt.f32 %%tP, %%tf, 0f00000000; @%%tP mov.f64 %%ty, 0dFFF8000000000000; "
        "setp.eq.f32 %%tP, %%tf, 0f7F800000; @%%tP mov.f64 %%ty, 0d7FF0000000000000; "
        "cvt.rn.f32.f64 %%tg, %%ty; mov.b32 %%tb, %%tg; setp.nan.f32 %%tP, %%tg, %%tg; "
        "@%%tP mov.b32 %%tb, 0xFFC00000; mov.b32 %%tf, %%tc; setp.nan.f32 %%tQ, %%tf, %%tf; "
        "or.b32 %%tc, %%tc, 0x400000; @%%tQ mov.b32 %%tb, %%tc; mov.b32 %0, %%tb; }"
        : "=r"(r)
        : "r"(__float_as_uint(x)));
    return __uint_as_float(r);
}

/// `v_exp_f32`: 2^x.
__device__ __forceinline__ float v_exp_f32(float x)
{
    unsigned r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b32 %%tc, %1; mov.b32 %%tf, %1; "
        "cvt.rni.f32.f32 %%tg, %%tf; sub.rn.f32 %%th, %%tf, %%tg; cvt.f64.f32 %%tz, %%th; "
        "mul.rn.f64 %%tz, %%tz, 0d3FE62E42FEFA39EF; mov.f64 %%tp, 0d3D6AE7F3E733B81F; "
        "fma.rn.f64 %%tp, %%tp, %%tz, 0d3DA93974A8C07C9D; fma.rn.f64 %%tp, %%tp, %%tz, 0d3DE6124613A86D09; "
        "fma.rn.f64 %%tp, %%tp, %%tz, 0d3E21EED8EFF8D898; fma.rn.f64 %%tp, %%tp, %%tz, 0d3E5AE64567F544E4; "
        "fma.rn.f64 %%tp, %%tp, %%tz, 0d3E927E4FB7789F5C; fma.rn.f64 %%tp, %%tp, %%tz, 0d3EC71DE3A556C734; "
        "fma.rn.f64 %%tp, %%tp, %%tz, 0d3EFA01A01A01A01A; fma.rn.f64 %%tp, %%tp, %%tz, 0d3F2A01A01A01A01A; "
        "fma.rn.f64 %%tp, %%tp, %%tz, 0d3F56C16C16C16C17; fma.rn.f64 %%tp, %%tp, %%tz, 0d3F81111111111111; "
        "fma.rn.f64 %%tp, %%tp, %%tz, 0d3FA5555555555555; fma.rn.f64 %%tp, %%tp, %%tz, 0d3FC5555555555555; "
        "fma.rn.f64 %%tp, %%tp, %%tz, 0d3FE0000000000000; fma.rn.f64 %%tp, %%tp, %%tz, 0d3FF0000000000000; "
        "fma.rn.f64 %%tp, %%tp, %%tz, 0d3FF0000000000000; min.f32 %%tg, %%tg, 0f43960000; "
        "max.f32 %%tg, %%tg, 0fC3960000; cvt.rzi.s32.f32 %%tb, %%tg; add.s32 %%tb, %%tb, 1023; "
        "cvt.u64.u32 %%tB, %%tb; shl.b64 %%tB, %%tB, 52; mov.b64 %%tq, %%tB; mul.rn.f64 %%ty, %%tp, %%tq; "
        "setp.eq.f32 %%tP, %%tf, 0fFF800000; @%%tP mov.f64 %%ty, 0d0000000000000000; "
        "setp.eq.f32 %%tP, %%tf, 0f7F800000; @%%tP mov.f64 %%ty, 0d7FF0000000000000; "
        "cvt.rn.ftz.f32.f64 %%tg, %%ty; mov.b32 %%tb, %%tg; setp.nan.f32 %%tP, %%tg, %%tg; "
        "@%%tP mov.b32 %%tb, 0xFFC00000; mov.b32 %%tf, %%tc; setp.nan.f32 %%tQ, %%tf, %%tf; "
        "or.b32 %%tc, %%tc, 0x400000; @%%tQ mov.b32 %%tb, %%tc; mov.b32 %0, %%tb; }"
        : "=r"(r)
        : "r"(__float_as_uint(x)));
    return __uint_as_float(r);
}

/// `v_sin_f32`: the sine of x revolutions.
__device__ __forceinline__ float v_sin_f32(float x)
{
    unsigned r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b32 %%tc, %1; mov.b32 %%tf, %1; "
        "cvt.rni.f32.f32 %%tg, %%tf; sub.rn.f32 %%th, %%tf, %%tg; mul.rn.f32 %%tg, %%th, 0f40800000; "
        "cvt.rni.f32.f32 %%tg, %%tg; fma.rn.f32 %%th, %%tg, 0fBE800000, %%th; cvt.rzi.s32.f32 %%tb, %%tg; "
        "cvt.f64.f32 %%tz, %%th; mul.rn.f64 %%tz, %%tz, 0d401921FB54442D18; mul.rn.f64 %%tq, %%tz, %%tz; "
        "mov.f64 %%tp, 0d3CE952C77030AD4A; fma.rn.f64 %%tp, %%tp, %%tq, 0dBD6AE7F3E733B81F; "
        "fma.rn.f64 %%tp, %%tp, %%tq, 0d3DE6124613A86D09; fma.rn.f64 %%tp, %%tp, %%tq, 0dBE5AE64567F544E4; "
        "fma.rn.f64 %%tp, %%tp, %%tq, 0d3EC71DE3A556C734; fma.rn.f64 %%tp, %%tp, %%tq, 0dBF2A01A01A01A01A; "
        "fma.rn.f64 %%tp, %%tp, %%tq, 0d3F81111111111111; fma.rn.f64 %%tp, %%tp, %%tq, 0dBFC5555555555555; "
        "fma.rn.f64 %%tp, %%tp, %%tq, 0d3FF0000000000000; mul.rn.f64 %%tp, %%tp, %%tz; "
        "mov.f64 %%ty, 0dBCA6827863B97D97; fma.rn.f64 %%ty, %%ty, %%tq, 0d3D2AE7F3E733B81F; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0dBDA93974A8C07C9D; fma.rn.f64 %%ty, %%ty, %%tq, 0d3E21EED8EFF8D898; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0dBE927E4FB7789F5C; fma.rn.f64 %%ty, %%ty, %%tq, 0d3EFA01A01A01A01A; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0dBF56C16C16C16C17; fma.rn.f64 %%ty, %%ty, %%tq, 0d3FA5555555555555; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0dBFE0000000000000; fma.rn.f64 %%ty, %%ty, %%tq, 0d3FF0000000000000; "
        "and.b32 %%td, %%tb, 1; setp.ne.u32 %%tP, %%td, 0; selp.f64 %%ty, %%ty, %%tp, %%tP; "
        "and.b32 %%td, %%tb, 2; setp.ne.u32 %%tP, %%td, 0; @%%tP neg.f64 %%ty, %%ty; "
        "setp.eq.f64 %%tP, %%ty, 0d0000000000000000; @%%tP mov.f64 %%ty, 0d0000000000000000; "
        "setp.eq.f32 %%tP, %%tf, 0f00000000; @%%tP cvt.f64.f32 %%ty, %%tf; cvt.rn.f32.f64 %%tg, %%ty; "
        "mov.b32 %%tb, %%tg; setp.nan.f32 %%tP, %%tg, %%tg; @%%tP mov.b32 %%tb, 0xFFC00000; "
        "mov.b32 %%tf, %%tc; setp.nan.f32 %%tQ, %%tf, %%tf; or.b32 %%tc, %%tc, 0x400000; "
        "@%%tQ mov.b32 %%tb, %%tc; mov.b32 %0, %%tb; }"
        : "=r"(r)
        : "r"(__float_as_uint(x)));
    return __uint_as_float(r);
}

/// `v_cos_f32`: the cosine of x revolutions.
__device__ __forceinline__ float v_cos_f32(float x)
{
    unsigned r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b32 %%tc, %1; mov.b32 %%tf, %1; "
        "cvt.rni.f32.f32 %%tg, %%tf; sub.rn.f32 %%th, %%tf, %%tg; mul.rn.f32 %%tg, %%th, 0f40800000; "
        "cvt.rni.f32.f32 %%tg, %%tg; fma.rn.f32 %%th, %%tg, 0fBE800000, %%th; cvt.rzi.s32.f32 %%tb, %%tg; "
        "add.s32 %%tb, %%tb, 1; cvt.f64.f32 %%tz, %%th; mul.rn.f64 %%tz, %%tz, 0d401921FB54442D18; "
        "mul.rn.f64 %%tq, %%tz, %%tz; mov.f64 %%tp, 0d3CE952C77030AD4A; "
        "fma.rn.f64 %%tp, %%tp, %%tq, 0dBD6AE7F3E733B81F; fma.rn.f64 %%tp, %%tp, %%tq, 0d3DE6124613A86D09; "
        "fma.rn.f64 %%tp, %%tp, %%tq, 0dBE5AE64567F544E4; fma.rn.f64 %%tp, %%tp, %%tq, 0d3EC71DE3A556C734; "
        "fma.rn.f64 %%tp, %%tp, %%tq, 0dBF2A01A01A01A01A; fma.rn.f64 %%tp, %%tp, %%tq, 0d3F81111111111111; "
        "fma.rn.f64 %%tp, %%tp, %%tq, 0dBFC5555555555555; fma.rn.f64 %%tp, %%tp, %%tq, 0d3FF0000000000000; "
        "mul.rn.f64 %%tp, %%tp, %%tz; mov.f64 %%ty, 0dBCA6827863B97D97; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3D2AE7F3E733B81F; fma.rn.f64 %%ty, %%ty, %%tq, 0dBDA93974A8C07C9D; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3E21EED8EFF8D898; fma.rn.f64 %%ty, %%ty, %%tq, 0dBE927E4FB7789F5C; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3EFA01A01A01A01A; fma.rn.f64 %%ty, %%ty, %%tq, 0dBF56C16C16C16C17; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3FA5555555555555; fma.rn.f64 %%ty, %%ty, %%tq, 0dBFE0000000000000; "
        "fma.rn.f64 %%ty, %%ty, %%tq, 0d3FF0000000000000; and.b32 %%td, %%tb, 1; setp.ne.u32 %%tP, %%td, 0; "
        "selp.f64 %%ty, %%ty, %%tp, %%tP; and.b32 %%td, %%tb, 2; setp.ne.u32 %%tP, %%td, 0; "
        "@%%tP neg.f64 %%ty, %%ty; setp.eq.f64 %%tP, %%ty, 0d0000000000000000; "
        "@%%tP mov.f64 %%ty, 0d0000000000000000; cvt.rn.f32.f64 %%tg, %%ty; mov.b32 %%tb, %%tg; "
        "setp.nan.f32 %%tP, %%tg, %%tg; @%%tP mov.b32 %%tb, 0xFFC00000; mov.b32 %%tf, %%tc; "
        "setp.nan.f32 %%tQ, %%tf, %%tf; or.b32 %%tc, %%tc, 0x400000; @%%tQ mov.b32 %%tb, %%tc; "
        "mov.b32 %0, %%tb; }"
        : "=r"(r)
        : "r"(__float_as_uint(x)));
    return __uint_as_float(r);
}

/// `v_rcp_f32`: 1 / x.
__device__ __forceinline__ float v_rcp_f32(float x)
{
    unsigned r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b32 %%tc, %1; mov.b32 %%tf, %1; "
        "rcp.rn.ftz.f32 %%tg, %%tf; mov.b32 %%tb, %%tg; setp.nan.f32 %%tP, %%tg, %%tg; "
        "@%%tP mov.b32 %%tb, 0xFFC00000; mov.b32 %%tf, %%tc; setp.nan.f32 %%tQ, %%tf, %%tf; "
        "or.b32 %%tc, %%tc, 0x400000; @%%tQ mov.b32 %%tb, %%tc; mov.b32 %0, %%tb; }"
        : "=r"(r)
        : "r"(__float_as_uint(x)));
    return __uint_as_float(r);
}

/// `v_sqrt_f32`: sqrt(x).
__device__ __forceinline__ float v_sqrt_f32(float x)
{
    unsigned r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b32 %%tc, %1; mov.b32 %%tf, %1; "
        "sqrt.rn.ftz.f32 %%tg, %%tf; mov.b32 %%tb, %%tg; setp.nan.f32 %%tP, %%tg, %%tg; "
        "@%%tP mov.b32 %%tb, 0xFFC00000; mov.b32 %%tf, %%tc; setp.nan.f32 %%tQ, %%tf, %%tf; "
        "or.b32 %%tc, %%tc, 0x400000; @%%tQ mov.b32 %%tb, %%tc; mov.b32 %0, %%tb; }"
        : "=r"(r)
        : "r"(__float_as_uint(x)));
    return __uint_as_float(r);
}

/// `v_rsq_f32`: 1 / sqrt(x).
__device__ __forceinline__ float v_rsq_f32(float x)
{
    unsigned r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b32 %%tc, %1; mov.b32 %%tf, %1; "
        "mul.rn.ftz.f32 %%tf, %%tf, 0f3F800000; cvt.f64.f32 %%tz, %%tf; sqrt.rn.f64 %%tp, %%tz; "
        "rcp.rn.f64 %%ty, %%tp; cvt.rn.f32.f64 %%tg, %%ty; mov.b32 %%tb, %%tg; setp.nan.f32 %%tP, %%tg, %%tg; "
        "@%%tP mov.b32 %%tb, 0xFFC00000; mov.b32 %%tf, %%tc; setp.nan.f32 %%tQ, %%tf, %%tf; "
        "or.b32 %%tc, %%tc, 0x400000; @%%tQ mov.b32 %%tb, %%tc; mov.b32 %0, %%tb; }"
        : "=r"(r)
        : "r"(__float_as_uint(x)));
    return __uint_as_float(r);
}

/// `v_rsq_f16`: 1 / sqrt(x).
__device__ __forceinline__ __half v_rsq_f16(__half x)
{
    unsigned r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b32 %%tc, %1; cvt.u16.u32 %%tH, %1; "
        "cvt.f32.f16 %%tf, %%tH; cvt.f64.f32 %%tz, %%tf; sqrt.rn.f64 %%tp, %%tz; rcp.rn.f64 %%ty, %%tp; "
        "cvt.rz.f32.f64 %%tg, %%ty; cvt.f64.f32 %%tz, %%tg; setp.ne.f64 %%tP, %%tz, %%ty; mov.b32 %%tb, %%tg; "
        "@%%tP or.b32 %%tb, %%tb, 1; mov.b32 %%tg, %%tb; cvt.rn.f16.f32 %%tH, %%tg; cvt.u32.u16 %%tb, %%tH; "
        "setp.nan.f32 %%tP, %%tg, %%tg; @%%tP mov.b32 %%tb, 0xFE00; cvt.u16.u32 %%tH, %%tc; "
        "cvt.f32.f16 %%tf, %%tH; setp.nan.f32 %%tQ, %%tf, %%tf; and.b32 %%tc, %%tc, 0xFFFF; "
        "or.b32 %%tc, %%tc, 0x200; @%%tQ mov.b32 %%tb, %%tc; mov.b32 %0, %%tb; }"
        : "=r"(r)
        : "r"(static_cast<unsigned>(__half_as_ushort(x))));
    return __ushort_as_half(static_cast<unsigned short>(r));
}

/// `v_rsq_f64`: 1 / sqrt(x).
__device__ __forceinline__ double v_rsq_f64(double x)
{
    unsigned long long r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b64 %%tC, %1; mov.b64 %%tz, %1; "
        "sqrt.rn.f64 %%tp, %%tz; rcp.rn.f64 %%ty, %%tp; mov.b64 %%tB, %%ty; setp.nan.f64 %%tP, %%ty, %%ty; "
        "@%%tP mov.b64 %%tB, 0xFFF8000000000000; setp.nan.f64 %%tQ, %%tz, %%tz; "
        "or.b64 %%tC, %%tC, 0x0008000000000000; @%%tQ mov.b64 %%tB, %%tC; mov.b64 %0, %%tB; }"
        : "=l"(r)
        : "l"(static_cast<unsigned long long>(__double_as_longlong(x))));
    return __longlong_as_double(static_cast<long long>(r));
}

/// `v_rcp_f64`: 1 / x.
__device__ __forceinline__ double v_rcp_f64(double x)
{
    unsigned long long r;
    asm("{ .reg .f64 %%ty, %%tz, %%tp, %%tq; .reg .f32 %%tf, %%tg, %%th; .reg .b32 %%tb, %%tc, %%td, %%te; "
        ".reg .b64 %%tB, %%tC; .reg .pred %%tP, %%tQ; .reg .b16 %%tH; mov.b64 %%tC, %1; mov.b64 %%tz, %1; "
        "rcp.rn.f64 %%ty, %%tz; mov.b64 %%tB, %%ty; setp.nan.f64 %%tP, %%ty, %%ty; "
        "@%%tP mov.b64 %%tB, 0xFFF8000000000000; setp.nan.f64 %%tQ, %%tz, %%tz; "
        "or.b64 %%tC, %%tC, 0x0008000000000000; @%%tQ mov.b64 %%tB, %%tC; mov.b64 %0, %%tB; }"
        : "=l"(r)
        : "l"(static_cast<unsigned long long>(__double_as_longlong(x))));
    return __longlong_as_double(static_cast<long long>(r));
}

/// `v_fract_f64`: x - floor(x), below 1.
__device__ __forceinline__ double v_fract_f64(double x)
{
    return fmin(__dsub_rn(x, floor(x)), __longlong_as_double(0x3fefffffffffffffll));
}

__device__ __forceinline__ float  f32(uint32_t bits) { return __uint_as_float(bits); }
__device__ __forceinline__ double f64(uint64_t bits) { return __longlong_as_double(static_cast<long long>(bits)); }

// ---------------------------------------------------------------------------------------------------------------
// Single precision: LLVM's AMDGPU lowerings of llvm.log.f32 and llvm.exp.f32 (no afn), and the native sine and
// cosine of HIP's __sincosf.

/// `logf`: log2 by v_log_f32 (of x scaled by 2^32 when it is denormal) times ln 2 in extended precision: the
/// product's rounding error and low part added to the rounded product.
__device__ __forceinline__ float logf(float x)
{
    const bool  scaled = x < f32(0x00800000);
    const float y      = v_log_f32(ldexpf(x, scaled ? 32 : 0));
    const float c = f32(0x3f317217), cc = f32(0x3377d1cf);
    const float h = __fmul_rn(y, c);
    float       r = __fadd_rn(h, __fmaf_rn(y, cc, __fmaf_rn(y, c, -h)));
    r             = fabsf(y) < f32(0x7f800000) ? r : y;
    return __fsub_rn(r, scaled ? f32(0x41b17218) : 0.0f);
}

/// `expf`: v_exp_f32 of x log2(e) less its nearest integer n (in extended precision), times 2^n.
__device__ __forceinline__ float expf(float x)
{
    const float c = f32(0x3fb8aa3b);
    const float ph = __fmul_rn(x, c);
    const float pl = __fmaf_rn(x, f32(0x32a5705f), __fmaf_rn(x, c, -ph));
    const float e  = rintf(ph);
    float       r  = ldexpf(v_exp_f32(__fadd_rn(__fsub_rn(ph, e), pl)), static_cast<int>(e));
    r              = x < f32(0xc2ce8ed0) ? 0.0f : r;
    return x > f32(0x42b17218) ? f32(0x7f800000) : r;
}

/// `__sincosf`: v_sin_f32 and v_cos_f32 of x / 2pi.
__device__ __forceinline__ void __sincosf(float x, float* s, float* c)
{
    const float t = __fmul_rn(x, f32(0x3e22f983));
    *s            = v_sin_f32(t);
    *c            = v_cos_f32(t);
}

// ---------------------------------------------------------------------------------------------------------------
// Double precision: ocml's ep.h (pairs of doubles, hi and lo) as log takes it.

struct dd
{
    double hi, lo;
};

__device__ __forceinline__ dd fadd(double a, double b)
{
    const double s = __dadd_rn(a, b);
    return {s, __dsub_rn(b, __dsub_rn(s, a))};
}

__device__ __forceinline__ dd nrm(dd a)
{
    return fadd(a.hi, a.lo);
}

__device__ __forceinline__ dd fsub(double a, double b)
{
    const double d = __dsub_rn(a, b);
    return {d, __dsub_rn(__dsub_rn(a, d), b)};
}

__device__ __forceinline__ dd add(double a, double b)
{
    const double s = __dadd_rn(a, b);
    const double d = __dsub_rn(s, a);
    return {s, __dadd_rn(__dsub_rn(a, __dsub_rn(s, d)), __dsub_rn(b, d))};
}

__device__ __forceinline__ dd mul(double a, double b)
{
    const double p = __dmul_rn(a, b);
    return {p, __fma_rn(a, b, -p)};
}

__device__ __forceinline__ dd fadd(dd a, double b)
{
    dd s = fadd(a.hi, b);
    s.lo = __dadd_rn(s.lo, a.lo);
    return nrm(s);
}

__device__ __forceinline__ dd fadd(double a, dd b)
{
    dd s = fadd(a, b.hi);
    s.lo = __dadd_rn(s.lo, b.lo);
    return nrm(s);
}

__device__ __forceinline__ dd add(dd a, dd b)
{
    dd       s = add(a.hi, b.hi);
    const dd t = add(a.lo, b.lo);
    s.lo       = __dadd_rn(s.lo, t.hi);
    s          = nrm(s);
    s.lo       = __dadd_rn(s.lo, t.lo);
    return nrm(s);
}

__device__ __forceinline__ dd ldx(dd a, int e)
{
    return {ldexp(a.hi, e), ldexp(a.lo, e)};
}

__device__ __forceinline__ dd mul(dd a, double b)
{
    dd p = mul(a.hi, b);
    p.lo = __fma_rn(a.lo, b, p.lo);
    return nrm(p);
}

__device__ __forceinline__ dd mul(double a, dd b)
{
    dd p = mul(a, b.hi);
    p.lo = __fma_rn(a, b.lo, p.lo);
    return nrm(p);
}

/// MATH_FAST_RCP: v_rcp_f64 and two Newton-Raphson steps.
__device__ __forceinline__ double fast_rcp(double x)
{
    double r = v_rcp_f64(x);
    r        = __fma_rn(__fma_rn(-x, r, 1.0), r, r);
    return __fma_rn(__fma_rn(-x, r, 1.0), r, r);
}

__device__ __forceinline__ dd div(double a, dd b)
{
    const double r   = fast_rcp(b.hi);
    const double qhi = __dmul_rn(a, r);
    const dd     p   = mul(qhi, b);
    dd           d   = fsub(a, p.hi);
    d.lo             = __dsub_rn(d.lo, p.lo);
    const double qlo = __dmul_rn(__dadd_rn(d.hi, d.lo), r);
    return fadd(qhi, qlo);
}

/// ocml's `log` (logD_base.h).
__device__ __forceinline__ double log(double a)
{
    int          ea;
    double       m = frexp(a, &ea);
    const int    b = m < (2.0 / 3.0);
    m              = ldexp(m, b);
    const int e    = ea - b;
    const dd  x    = div(__dsub_rn(m, 1.0), fadd(1.0, m));
    const double s = __dmul_rn(x.hi, x.hi);
    double       p = __fma_rn(s, f64(0x3fc3ab76bf559e2bull), f64(0x3fc385386b47b09aull));
    p              = __fma_rn(s, p, f64(0x3fc7474dd7f4df2eull));
    p              = __fma_rn(s, p, f64(0x3fcc71c016291751ull));
    p              = __fma_rn(s, p, f64(0x3fd249249b27acf1ull));
    p              = __fma_rn(s, p, f64(0x3fd99999998ef7b6ull));
    p              = __fma_rn(s, p, f64(0x3fe5555555555780ull));
    dd r           = fadd(ldx(x, 1), __dmul_rn(__dmul_rn(s, x.hi), p));
    r = add(mul(dd{f64(0x3fe62e42fefa39efull), f64(0x3c7abc9e3b39803full)}, static_cast<double>(e)), r);
    double ret = r.hi;
    ret        = isinf(a) ? a : ret;
    ret        = a < 0.0 ? f64(0x7ff8000000000000ull) : ret;
    return a == 0.0 ? f64(0xfff0000000000000ull) : ret;
}

/// ocml's `exp` (expD_base.h).
__device__ __forceinline__ double exp(double x)
{
    const double dn = rint(__dmul_rn(x, f64(0x3ff71547652b82feull)));
    const double t
        = __fma_rn(-dn, f64(0x3c7abc9e3b39803full), __fma_rn(-dn, f64(0x3fe62e42fefa39efull), x));
    double p = __fma_rn(t, f64(0x3e5ade156a5dcb37ull), f64(0x3e928af3fca7ab0cull));
    p        = __fma_rn(t, p, f64(0x3ec71dee623fde64ull));
    p        = __fma_rn(t, p, f64(0x3efa01997c89e6b0ull));
    p        = __fma_rn(t, p, f64(0x3f2a01a014761f6eull));
    p        = __fma_rn(t, p, f64(0x3f56c16c1852b7b0ull));
    p        = __fma_rn(t, p, f64(0x3f81111111122322ull));
    p        = __fma_rn(t, p, f64(0x3fa55555555502a1ull));
    p        = __fma_rn(t, p, f64(0x3fc5555555555511ull));
    p        = __fma_rn(t, p, f64(0x3fe000000000000bull));
    p        = __fma_rn(t, p, 1.0);
    p        = __fma_rn(t, p, 1.0);
    double z = ldexp(p, static_cast<int>(dn));
    z        = x > 1024.0 ? f64(0x7ff0000000000000ull) : z;
    return x < -1075.0 ? 0.0 : z;
}

/// `sqrt`: LLVM's AMDGPU lowering of llvm.sqrt.f64, v_rsq_f64 (of x scaled by 2^256 below 2^-767) and Newton-Raphson
/// steps.
__device__ __forceinline__ double sqrt(double x)
{
    const bool   scaled = x < f64(0x1000000000000000ull);
    const double xs     = ldexp(x, scaled ? 256 : 0);
    const double y      = v_rsq_f64(xs);
    double       g      = __dmul_rn(xs, y);
    double       h      = __dmul_rn(y, 0.5);
    const double r      = __fma_rn(-h, g, 0.5);
    g                   = __fma_rn(g, r, g);
    double d            = __fma_rn(-g, g, xs);
    h                   = __fma_rn(h, r, h);
    g                   = __fma_rn(d, h, g);
    d                   = __fma_rn(-g, g, xs);
    g                   = __fma_rn(d, h, g);
    g                   = ldexp(g, scaled ? -128 : 0);
    // v_cmp_class_f64 with +-0 and +inf
    return xs == 0.0 || xs == f64(0x7ff0000000000000ull) ? xs : g;
}

/// ocml's `rsqrt` of double (rsqrtD.cl): v_rsq_f64 and one Newton-Raphson step where the estimate is positive and
/// finite and not zero, else the estimate.
__device__ __forceinline__ double rsqrt(double x)
{
    const double y0 = v_rsq_f64(x);
    const double e  = __fma_rn(__dmul_rn(y0, -x), y0, 1.0);
    const double y1 = __fma_rn(__dmul_rn(y0, e), __fma_rn(e, 0.375, 0.5), y0);
    return y0 > 0.0 && y0 < f64(0x7ff0000000000000ull) ? y1 : y0;
}

/// ocml's `sincospi` (sincospiD.cl over trigpiredD.cl and sincospiredD.cl).
__device__ __forceinline__ void sincospi(double x, double* sp, double* cp)
{
    // trigpired of |x|
    double       ax = fabs(x);
    const double tf = __dmul_rn(2.0, v_fract_f64(__dmul_rn(0.5, ax)));
    ax              = ax > 1.0 ? tf : ax;
    const double tr = rint(__dmul_rn(2.0, ax));
    const double rh = __fma_rn(tr, -0.5, ax);
    const int    ri = static_cast<int>(tr) & 0x3;
    // sincospired
    const double t  = __dmul_rn(rh, rh);
    double       sx = __fma_rn(t, f64(0x3f3e357ef99eb0bbull), f64(0xbf7e2fe76fdffd2bull));
    sx              = __fma_rn(t, sx, f64(0x3fb50782d5f14825ull));
    sx              = __fma_rn(t, sx, f64(0xbfe32d2ccdfe9424ull));
    sx              = __fma_rn(t, sx, f64(0x400466bc67754fffull));
    sx              = __fma_rn(t, sx, f64(0xc014abbce625be09ull));
    sx              = __dmul_rn(__dmul_rn(rh, t), sx);
    sx              = __fma_rn(rh, f64(0x400921fb54442d18ull), sx);
    double cx       = __fma_rn(t, f64(0xbf1b167302e21c33ull), f64(0x3f5f9c89ca1d4f33ull));
    cx              = __fma_rn(t, cx, f64(0xbf9a6d1e7294bff9ull));
    cx              = __fma_rn(t, cx, f64(0x3fce1f5067b90b37ull));
    cx              = __fma_rn(t, cx, f64(0xbff55d3c7e3c325bull));
    cx              = __fma_rn(t, cx, f64(0x40103c1f081b5a67ull));
    cx              = __fma_rn(t, cx, f64(0xc013bd3cc9be45deull));
    cx              = __fma_rn(t, cx, 1.0);
    // sincospi
    const uint64_t flip = ri > 1 ? 0x8000000000000000ull : 0;
    const bool     odd  = (ri & 1) != 0;
    uint64_t       s    = __double_as_longlong(odd ? cx : sx);
    s ^= flip ^ (__double_as_longlong(x) & 0x8000000000000000ull);
    uint64_t c = __double_as_longlong(odd ? -sx : cx);
    c ^= flip;
    const bool finite = isfinite(x);
    *sp               = finite ? f64(s) : f64(0x7ff8000000000000ull);
    *cp               = finite ? f64(c) : f64(0x7ff8000000000000ull);
}

/// ocml's private `epln` of double (eplnD.cl): ln a as a pair.
__device__ __forceinline__ dd epln(double a)
{
    int ea;
    const double m0 = frexp(a, &ea);
    const bool b = m0 < f64(0x3fe5555555555555ull);
    const double m = __dmul_rn(m0, b ? 2.0 : 1.0);
    const int e = ea - (b ? 1 : 0);
    // x = (m - 1) / (m + 1) as a pair: the denominator a pair (dp, dl), the quotient refined once.
    const double nm = __dadd_rn(m, -1.0);
    const double dp = __dadd_rn(m, 1.0);
    const double dl = __dsub_rn(m, __dadd_rn(dp, -1.0));
    const double r = fast_rcp(dp);
    const double q = __dmul_rn(nm, r);
    const double pq = __dmul_rn(dp, q);
    const double pql = __fma_rn(q, dl, __fma_rn(q, dp, -pq));
    const dd p = fadd(pq, pql);
    const double t28 = __dsub_rn(nm, p.hi);
    const double t31 = __dsub_rn(__dsub_rn(__dsub_rn(nm, t28), p.hi), p.lo);
    const dd x = fadd(q, __dmul_rn(r, __dadd_rn(t28, t31)));
    // s = x * x as a pair.
    const double xx = __dmul_rn(x.hi, x.hi);
    const double x2l = __dmul_rn(x.lo, 2.0);
    const dd s = fadd(xx, __fma_rn(x.hi, x2l, __fma_rn(x.hi, x.hi, -xx)));
    double c = __fma_rn(s.hi, f64(0x3fbdee674222de17ull), f64(0x3fba6564968915a9ull));
    c = __fma_rn(s.hi, c, f64(0x3fbe25e43abe935aull));
    c = __fma_rn(s.hi, c, f64(0x3fc110ef47e6c9c2ull));
    c = __fma_rn(s.hi, c, f64(0x3fc3b13bcfa74449ull));
    c = __fma_rn(s.hi, c, f64(0x3fc745d171bf3c30ull));
    c = __fma_rn(s.hi, c, f64(0x3fcc71c71c7792ceull));
    c = __fma_rn(s.hi, c, f64(0x3fd24924924920daull));
    c = __fma_rn(s.hi, c, f64(0x3fd999999999999cull));
    // e ln 2 as a pair.
    const double de = static_cast<double>(e);
    const double l2 = f64(0x3fe62e42fefa39efull);
    const double el = __dmul_rn(de, l2);
    const dd le = fadd(el, __fma_rn(de, f64(0x3c7abc9e3b39803full), __fma_rn(de, l2, -el)));
    // x^3 = x s, and s c + 2/3 as pairs.
    const double xs = __dmul_rn(x.hi, s.hi);
    const dd x3 = fadd(xs, __fma_rn(s.lo, x.hi, __fma_rn(s.hi, x.lo, __fma_rn(s.hi, x.hi, -xs))));
    const double sc = __dmul_rn(s.hi, c);
    const dd scp = fadd(sc, __fma_rn(s.lo, c, __fma_rn(s.hi, c, -sc)));
    const double t77 = __dadd_rn(scp.hi, f64(0x3fe5555555555555ull));
    const double t79 = __dsub_rn(scp.hi, __dadd_rn(t77, f64(0xbfe5555555555555ull)));
    const dd pc = fadd(t77, __dadd_rn(__dadd_rn(scp.lo, f64(0x3c8543b0d5df274dull)), t79));
    // x^3 (s c + 2/3), plus 2x, plus e ln 2.
    const double t85 = __dmul_rn(x3.hi, pc.hi);
    const dd y = fadd(t85, __fma_rn(x3.lo, pc.hi, __fma_rn(x3.hi, pc.lo, __fma_rn(x3.hi, pc.hi, -t85))));
    const dd z0 = fadd(__dmul_rn(x.hi, 2.0), y.hi);
    const dd z = fadd(z0.hi, __dadd_rn(__dadd_rn(x2l, y.lo), z0.lo));
    const dd h = add(le.hi, z.hi);
    const dd l = add(le.lo, z.lo);
    const dd u = fadd(h.hi, __dadd_rn(l.hi, h.lo));
    return fadd(u.hi, __dadd_rn(l.lo, u.lo));
}

/// ocml's private `expep` of double (expepD.cl): e^(x.hi + x.lo).
__device__ __forceinline__ double expep(dd x)
{
    const double z = exp(x.hi);
    return isinf(z) ? z : __fma_rn(z, x.lo, z);
}

/// ocml's `pow` of double (powD.cl over powD_base.h, unsafe math off): e^(y ln|x|) in pairs of doubles, then the
/// special cases. HIP's pow of mixed float and integer arguments promotes both to double and takes it.
__device__ __forceinline__ double pow(double x, double y)
{
    if (x == 1.0)
        y = 1.0;
    if (y == 0.0)
        x = 1.0;
    const double ax = fabs(x);
    const dd l = epln(ax);
    // omul(y, l): y l.hi with y l.lo fused into its error, renormalized keeping infinities.
    const double ph = __dmul_rn(y, l.hi);
    const double pl = __fma_rn(y, l.lo, __fma_rn(y, l.hi, -ph));
    const double sh = __dadd_rn(ph, pl);
    const double sl = __dsub_rn(pl, __dsub_rn(sh, ph));
    const double hi = isinf(ph) ? ph : sh;
    const double expylnx = expep(dd{hi, isinf(hi) ? 0.0 : sl});
    const bool is_int = trunc(y) == y;
    const bool is_odd = is_int && trunc(__dmul_rn(y, 0.5)) != __dmul_rn(y, 0.5);
    double ret = copysign(expylnx, is_odd ? x : 1.0);
    if (!is_int && x < 0.0)
        ret = f64(0x7ff8000000000000ull);
    const double ay = fabs(y);
    if (isinf(ay))
        ret = ax == 1.0 ? 1.0 : (((y != ay) ^ (ax < 1.0)) ? 0.0 : ay);
    if (x == 0.0 || isinf(ax))
        ret = copysign(((y < 0.0) ^ (x == 0.0)) ? 0.0 : f64(0x7ff0000000000000ull), is_odd ? x : 0.0);
    if (isnan(x) || isnan(y))
        ret = f64(0x7ff8000000000000ull);
    return ret;
}


// ---------------------------------------------------------------------------------------------------------------
// Half precision: ocml's f16 functions, f32 ones through v_*_f32, and the v_fma_mix forms (an f32 fma rounded to
// f16).

__device__ __forceinline__ __half hlog(__half x)
{
    return __float2half_rn(__fmaf_rn(v_log_f32(__half2float(x)), f32(0x3f317218), 0.0f));
}

__device__ __forceinline__ __half hsqrt(__half x)
{
    return __float2half_rn(__fsqrt_rn(__half2float(x)));
}

__device__ __forceinline__ __half h_of(uint16_t bits) { return __ushort_as_half(bits); }

/// ocml's trigred and sincosred of |x| (trigredH.cl, sincosredH.cl): the quadrant, the sine and the cosine.
__device__ __forceinline__ void sincos_red(__half ax, int* i, __half* s, __half* c)
{
    const float x  = __half2float(ax);
    const float fn = rintf(__fmul_rn(x, f32(0x3f22f983)));
    const __half r = __float2half_rn(__fmaf_rn(fn,
                                               -f32(0x35aa2217),
                                               __fmaf_rn(fn, -f32(0x39fd0000), __fmaf_rn(fn, -f32(0x3fc90000), x))));
    *i             = static_cast<int>(fn) & 0x3;
    const __half t = __hmul_rn(r, r);
    *s             = __hfma(r, __hmul_rn(t, __hfma(t, h_of(0x202c), h_of(0xb155))), r);
    *c             = __hfma(t, __hfma(t, h_of(0x292d), h_of(0xb7ff)), h_of(0x3c00));
}

/// ocml's `sin` (sinH.cl).
__device__ __forceinline__ __half hsin(__half x)
{
    const __half ax = __habs(x);
    int          i;
    __half       s, c;
    sincos_red(ax, &i, &s, &c);
    uint16_t r = __half_as_ushort((i & 1) == 0 ? s : c);
    r ^= (i > 1 ? 0x8000 : 0) ^ (__half_as_ushort(x) & 0x8000);
    return __hisinf(ax) || __hisnan(ax) ? h_of(0x7e00) : __ushort_as_half(r);
}

/// ocml's `cos` (cosH.cl).
__device__ __forceinline__ __half hcos(__half x)
{
    const __half ax = __habs(x);
    int          i;
    __half       s, c;
    sincos_red(ax, &i, &s, &c);
    uint16_t r = __half_as_ushort((i & 1) == 0 ? c : __hneg(s));
    r ^= i > 1 ? 0x8000 : 0;
    return __hisinf(ax) || __hisnan(ax) ? h_of(0x7e00) : __ushort_as_half(r);
}

/// `h2exp`: v_exp_f32 of x log2(e), each half.
__device__ __forceinline__ __half2 h2exp(__half2 x)
{
    const float2 f = __half22float2(x);
    return __halves2half2(__float2half_rn(v_exp_f32(__fmul_rn(f.x, f32(0x3fb8aa3b)))),
                          __float2half_rn(v_exp_f32(__fmul_rn(f.y, f32(0x3fb8aa3b)))));
}

// ---------------------------------------------------------------------------------------------------------------
// OpenCL's float built-ins in MIOpen's kernels (see the top). `ldx32` is v_ldexp_f32 (exact, then rounded once).

__device__ __forceinline__ float ldx32(float x, int e)
{
    return __double2float_rn(ldexp(static_cast<double>(x), max(-400, min(400, e))));
}

/// v_frexp_mant_f32: the significand in [0.5, 1) of a finite nonzero x, else x.
__device__ __forceinline__ float frexp_mant(float x)
{
    int e;
    return isfinite(x) && x != 0.0f ? frexpf(x, &e) : x;
}

/// v_frexp_exp_i32_f32: the exponent of a finite nonzero x, else 0.
__device__ __forceinline__ int frexp_exp(float x)
{
    int e = 0;
    if (isfinite(x) && x != 0.0f)
        frexpf(x, &e);
    return e;
}

/// `exp2`: LLVM's lowering of llvm.exp2.f32, v_exp_f32 of x + 64 below -126, times 2^-64.
__device__ __forceinline__ float exp2f(float x)
{
    const bool scaled = x < -126.0f;
    return ldx32(v_exp_f32(__fadd_rn(x, scaled ? 64.0f : 0.0f)), scaled ? -64 : 0);
}

/// `log2`: LLVM's lowering of llvm.log2.f32, v_log_f32 of x scaled by 2^32 when it is denormal, less 32.
__device__ __forceinline__ float log2f(float x)
{
    const bool scaled = x < f32(0x00800000);
    return __fsub_rn(v_log_f32(ldx32(x, scaled ? 32 : 0)), scaled ? 32.0f : 0.0f);
}

/// OpenCL's `sqrt` (not correctly rounded): v_sqrt_f32 of x scaled by 2^32 when it is denormal, times 2^-16.
__device__ __forceinline__ float sqrtf(float x)
{
    const bool scaled = x < f32(0x00800000);
    return ldx32(v_sqrt_f32(ldx32(x, scaled ? 32 : 0)), scaled ? -16 : 0);
}

/// ocml's `rsqrt` (rsqrtF.cl): v_rsq_f32 of x scaled by 2^24 when it is denormal, times 2^12.
__device__ __forceinline__ float rsqrtf(float x)
{
    const bool  scaled = x < f32(0x00800000);
    const float r      = v_rsq_f32(scaled ? __fmul_rn(x, f32(0x4b800000)) : x);
    return scaled ? __fmul_rn(r, f32(0x45800000)) : r;
}

/// OpenCL's float division a / b (2.5 ulp): frexp_mant(a) * v_rcp_f32(frexp_mant(b)), times 2^(ea - eb).
__device__ __forceinline__ float divf(float a, float b)
{
    return ldx32(__fmul_rn(frexp_mant(a), v_rcp_f32(frexp_mant(b))), frexp_exp(a) - frexp_exp(b));
}

/// ocml's `tanh` (tanhF.cl): an odd polynomial below 0.625, else 1 - 2 / (exp(2|x|) + 1) by v_rcp_f32.
__device__ __forceinline__ float tanhf(float x)
{
    const float y = fabsf(x);
    float       z;
    if (y < 0.625f) {
        const float y2 = __fmul_rn(y, y);
        float       p  = __fmaf_rn(y2, f32(0xbbbac73d), f32(0x3ca908c9));
        p              = __fmaf_rn(y2, p, f32(0xbd5c1c4e));
        p              = __fmaf_rn(y2, p, f32(0x3e088382));
        p              = __fmaf_rn(y2, p, f32(0xbeaaaa99));
        z              = __fmaf_rn(y2, __fmul_rn(y, p), y);
    } else {
        const float t = expf(__fmul_rn(2.0f, y));
        z             = __fmaf_rn(-2.0f, v_rcp_f32(__fadd_rn(t, 1.0f)), 1.0f);
    }
    return copysignf(z, x);
}

/// ocml's `expm1` (expm1F.cl).
__device__ __forceinline__ float expm1f(float x)
{
    const float fn = rintf(__fmul_rn(x, f32(0x3fb8aa3b)));
    const float t  = __fmaf_rn(-fn, f32(0xb102e308), __fmaf_rn(-fn, f32(0x3f317218), x));
    float       p  = __fmaf_rn(t, f32(0x395133b1), f32(0x3ab69700));
    p              = __fmaf_rn(t, p, f32(0x3c0887f9));
    p              = __fmaf_rn(t, p, f32(0x3d2aaa81));
    p              = __fmaf_rn(t, p, f32(0x3e2aaaab));
    p              = __fmaf_rn(t, p, 0.5f);
    p              = __fmaf_rn(t, __fmul_rn(t, p), t);
    const float s  = fn == 128.0f ? f32(0x7f000000) : ldx32(1.0f, __float2int_rz(fn));
    float       z  = __fmaf_rn(s, p, __fsub_rn(s, 1.0f));
    z              = fn == 128.0f ? __fmul_rn(2.0f, z) : z;
    z              = x > f32(0x42b17217) ? f32(0x7f800000) : z;
    return x < -17.0f ? -1.0f : z;
}

/// ocml's `erf` (erfF.cl).
__device__ __forceinline__ float erff(float x)
{
    const float ax = fabsf(x);
    float       r;
    if (ax < 1.0f) {
        const float t = __fmul_rn(ax, ax);
        float       p = __fmaf_rn(t, f32(0xba1345e1), f32(0x3ba10414));
        p             = __fmaf_rn(t, p, f32(0xbcdac9b8));
        p             = __fmaf_rn(t, p, f32(0x3de703be));
        p             = __fmaf_rn(t, p, f32(0xbec09330));
        p             = __fmaf_rn(t, p, f32(0x3e0375d0));
        r             = __fmaf_rn(ax, p, ax);
    } else {
        float p = __fmaf_rn(ax, f32(0x378e98ab), f32(0xb9c68948));
        p       = __fmaf_rn(ax, p, f32(0x3b7cd369));
        p       = __fmaf_rn(ax, p, f32(0xbcc618b2));
        p       = __fmaf_rn(ax, p, f32(0x3dda74e4));
        p       = __fmaf_rn(ax, p, f32(0x3f228afd));
        p       = __fmaf_rn(ax, p, f32(0x3e03c728));
        p       = __fmaf_rn(ax, p, ax);
        r       = __fsub_rn(1.0f, expf(-p));
    }
    return copysignf(r, x);
}

// ocml's ep.h for float: pairs of floats (hi, lo), as eplnF.cl, lnepF.cl and expepF.cl take them.

struct ff
{
    float hi, lo;
};

__device__ __forceinline__ ff fadd(float a, float b)
{
    const float s = __fadd_rn(a, b);
    return {s, __fsub_rn(b, __fsub_rn(s, a))};
}

__device__ __forceinline__ ff nrm(ff a)
{
    return fadd(a.hi, a.lo);
}

/// onrm: nrm keeping an infinite hi (and a zero lo beside an infinite sum).
__device__ __forceinline__ ff onrm(ff a)
{
    float       s = __fadd_rn(a.hi, a.lo);
    const float t = __fsub_rn(a.lo, __fsub_rn(s, a.hi));
    s             = isinf(a.hi) ? a.hi : s;
    return {s, isinf(s) ? 0.0f : t};
}

__device__ __forceinline__ ff fsub(float a, float b)
{
    const float d = __fsub_rn(a, b);
    return {d, __fsub_rn(__fsub_rn(a, d), b)};
}

__device__ __forceinline__ ff add(float a, float b)
{
    const float s = __fadd_rn(a, b);
    const float d = __fsub_rn(s, a);
    return {s, __fadd_rn(__fsub_rn(a, __fsub_rn(s, d)), __fsub_rn(b, d))};
}

__device__ __forceinline__ ff mul(float a, float b)
{
    const float p = __fmul_rn(a, b);
    return {p, __fmaf_rn(a, b, -p)};
}

__device__ __forceinline__ ff sqr(float a)
{
    const float p = __fmul_rn(a, a);
    return {p, __fmaf_rn(a, a, -p)};
}

__device__ __forceinline__ ff fadd(ff a, float b)
{
    ff s = fadd(a.hi, b);
    s.lo = __fadd_rn(s.lo, a.lo);
    return nrm(s);
}

__device__ __forceinline__ ff fadd(float a, ff b)
{
    ff s = fadd(a, b.hi);
    s.lo = __fadd_rn(s.lo, b.lo);
    return nrm(s);
}

__device__ __forceinline__ ff add(ff a, ff b)
{
    ff       s = add(a.hi, b.hi);
    const ff t = add(a.lo, b.lo);
    s.lo       = __fadd_rn(s.lo, t.hi);
    s          = nrm(s);
    s.lo       = __fadd_rn(s.lo, t.lo);
    return nrm(s);
}

__device__ __forceinline__ ff fadd(ff a, ff b)
{
    ff s = fadd(a.hi, b.hi);
    s.lo = __fadd_rn(s.lo, __fadd_rn(a.lo, b.lo));
    return nrm(s);
}

__device__ __forceinline__ ff fsub(ff a, ff b)
{
    ff d = fsub(a.hi, b.hi);
    d.lo = __fsub_rn(__fadd_rn(d.lo, a.lo), b.lo);
    return nrm(d);
}

__device__ __forceinline__ ff ldx(ff a, int e)
{
    return {ldx32(a.hi, e), ldx32(a.lo, e)};
}

__device__ __forceinline__ ff mul(ff a, float b)
{
    ff p = mul(a.hi, b);
    p.lo = __fmaf_rn(a.lo, b, p.lo);
    return nrm(p);
}

__device__ __forceinline__ ff mul(float a, ff b)
{
    ff p = mul(a, b.hi);
    p.lo = __fmaf_rn(a, b.lo, p.lo);
    return nrm(p);
}

__device__ __forceinline__ ff omul(float a, ff b)
{
    ff p = mul(a, b.hi);
    p.lo = __fmaf_rn(a, b.lo, p.lo);
    return onrm(p);
}

__device__ __forceinline__ ff mul(ff a, ff b)
{
    ff p = mul(a.hi, b.hi);
    p.lo = __fmaf_rn(a.lo, b.hi, __fmaf_rn(a.hi, b.lo, p.lo));
    return nrm(p);
}

__device__ __forceinline__ ff sqr(ff a)
{
    ff p = sqr(a.hi);
    p.lo = __fmaf_rn(a.hi, __fmul_rn(2.0f, a.lo), p.lo);
    return nrm(p);
}

__device__ __forceinline__ ff div(float a, ff b)
{
    const float r   = v_rcp_f32(b.hi);
    const float qhi = __fmul_rn(a, r);
    const ff    p   = mul(qhi, b);
    ff          d   = fsub(a, p.hi);
    d.lo            = __fsub_rn(d.lo, p.lo);
    const float qlo = __fmul_rn(__fadd_rn(d.hi, d.lo), r);
    return fadd(qhi, qlo);
}

__device__ __forceinline__ ff div(ff a, ff b)
{
    const float y   = v_rcp_f32(b.hi);
    const float qhi = __fmul_rn(a.hi, y);
    ff          r   = fsub(a, mul(qhi, b));
    const float qmi = __fmul_rn(r.hi, y);
    r               = fsub(r, mul(qmi, b));
    const float qlo = __fmul_rn(r.hi, y);
    ff          q   = fadd(qhi, qmi);
    q.lo            = __fadd_rn(q.lo, qlo);
    return nrm(q);
}

/// ln 2 as a pair.
__device__ __forceinline__ ff ln2f() { return {f32(0x3f317218), f32(0xb102e308)}; }

/// ocml's private `epln` (eplnF.cl): ln a as a pair.
__device__ __forceinline__ ff epln(float a)
{
    float       m = frexp_mant(a);
    const int   b = m < f32(0x3f2aaaab);
    m             = ldx32(m, b);
    const int e   = frexp_exp(a) - b;
    const ff  x   = div(__fsub_rn(m, 1.0f), fadd(1.0f, m));
    const ff  s   = sqr(x);
    const float t = s.hi;
    const float p = __fmaf_rn(t, __fmaf_rn(t, f32(0x3e76c4e1), f32(0x3e91f4c4)), f32(0x3ecccdef));
    return add(mul(ln2f(), static_cast<float>(e)),
               fadd(ldx(x, 1), mul(mul(s, x), fadd(ff{f32(0x3f2aaaaa), f32(0x31739010)}, mul(s, p)))));
}

/// ocml's private `lnep` (lnepF.cl): ln of the pair a, plus ea ln 2.
__device__ __forceinline__ float lnep(ff a, int ea)
{
    const int   b = frexp_mant(a.hi) < f32(0x3f2aaaab);
    const int   e = frexp_exp(a.hi) - b;
    const ff    m = ldx(a, -e);
    const ff    x = div(fadd(-1.0f, m), fadd(1.0f, m));
    const float s = __fmul_rn(x.hi, x.hi);
    const float p = __fmaf_rn(s, __fmaf_rn(s, f32(0x3e9b6dac), f32(0x3ecc95a3)), f32(0x3f2aaada));
    const ff    r = add(mul(ln2f(), static_cast<float>(e + ea)), fadd(ldx(x, 1), __fmul_rn(__fmul_rn(s, x.hi), p)));
    return r.hi;
}

/// ocml's private `expep` (expepF.cl, without EXTRA_ACCURACY): e to the pair x.
__device__ __forceinline__ float expep(ff x)
{
    const float d = x.hi == f32(0x42b17218) ? f32(0x37000000) : 0.0f;
    x.hi          = __fsub_rn(x.hi, d);
    x.lo          = __fadd_rn(x.lo, d);
    const float z = expf(x.hi);
    return isinf(z) ? z : __fmaf_rn(z, x.lo, z);
}

/// ocml's `log1p` (log1pF.cl).
__device__ __forceinline__ float log1pf(float x)
{
    float z = lnep(add(1.0f, x), 0);
    z       = x == f32(0x7f800000) ? x : z;
    z       = x < -1.0f ? f32(0x7fc00000) : z;
    z       = x == -1.0f ? f32(0xff800000) : z;
    return fabsf(x) < f32(0x33800000) ? x : z;
}

/// Whether x is an integer (powF_base.h's is_integer).
__device__ __forceinline__ bool is_integer(float x) { return truncf(x) == x; }

/// ocml's `pow` (powF.cl over powF_base.h, unsafe math off): e^(y ln|x|) in pairs of floats, then the special
/// cases.
__device__ __forceinline__ float powf(float x, float y)
{
    if (x == 1.0f)
        y = 1.0f;
    if (y == 0.0f)
        x = 1.0f;
    const float ax       = fabsf(x);
    const float expylnx  = expep(omul(y, epln(ax)));
    const bool  is_odd_y = is_integer(y) && !is_integer(__fmul_rn(0.5f, y));
    float       ret      = copysignf(expylnx, is_odd_y ? x : 1.0f);
    if (x < 0.0f && !is_integer(y))
        ret = f32(0x7fc00000);
    const float ay = fabsf(y);
    if (isinf(ay)) {
        const bool y_is_neg_inf = y != ay;
        ret                     = ax == 1.0f ? ax : ((ax < 1.0f) ^ y_is_neg_inf ? 0.0f : ay);
    }
    if (isinf(ax) || x == 0.0f)
        ret = copysignf((x == 0.0f) ^ (y < 0.0f) ? 0.0f : f32(0x7f800000), is_odd_y ? x : 0.0f);
    if (isnan(x) || isnan(y))
        ret = f32(0x7fc00000);
    return ret;
}

// ---------------------------------------------------------------------------------------------------------------
// OpenCL's half built-ins: ocml's f16 functions, through the f32 instructions, and half division.

/// ocml's `exp` (expH.cl): v_exp_f32 of x log2(e).
__device__ __forceinline__ __half hexp(__half x)
{
    return __float2half_rn(v_exp_f32(__fmul_rn(__half2float(x), f32(0x3fb8aa3b))));
}

/// ocml's `tanh` (tanhH.cl): (a - b) / (a + b) of a = 2^(x log2 e), b = 2^-(x log2 e) by v_rcp_f32, +-1 above 4.5.
__device__ __forceinline__ __half htanh(__half hx)
{
    const float x = __fmul_rn(__half2float(hx), f32(0x3fb8aa3b));
    const float a = v_exp_f32(x), b = v_exp_f32(-x);
    const __half r = __float2half_rn(__fmaf_rn(__fsub_rn(a, b), v_rcp_f32(__fadd_rn(a, b)), 0.0f));
    return __habs(hx) > __ushort_as_half(0x4480) ? __ushort_as_half((__half_as_ushort(hx) & 0x8000) | 0x3c00) : r;
}

/// ocml's `pow` (powH.cl over powH_base.h): v_exp_f32(y v_log_f32(|x|)) in float, then the special cases.
__device__ __forceinline__ __half hpow(__half x, __half y)
{
    const __half one = __ushort_as_half(0x3c00), zero = __ushort_as_half(0);
    if (__heq(x, one))
        y = one;
    if (__heq(y, zero))
        x = one;
    const __half ax = __habs(x);
    const float  p  = v_exp_f32(__fmul_rn(__half2float(y), v_log_f32(__half2float(ax))));
    const __half   half_y   = __hmul(__ushort_as_half(0x3800), y);
    const bool     is_int   = __heq(htrunc(y), y);
    const bool     is_odd_y = is_int && !__heq(htrunc(half_y), half_y);
    const uint16_t sgn      = is_odd_y ? __half_as_ushort(x) & 0x8000 : 0;
    uint16_t       ret      = (__half_as_ushort(__float2half_rn(p)) & 0x7fff) | sgn;
    if (__hlt(x, zero) && !is_int)
        ret = 0x7e00;
    const __half ay = __habs(y);
    if (__hisinf(ay)) {
        const bool y_is_neg_inf = __hne(y, ay);
        ret = __heq(ax, one) ? __half_as_ushort(ax)
                             : ((__hlt(ax, one) ^ y_is_neg_inf) ? 0 : __half_as_ushort(ay));
    }
    if (__hisinf(ax) || __heq(x, zero))
        ret = ((__heq(x, zero) ^ __hlt(y, zero)) ? 0 : 0x7c00) | sgn;
    if (__hisnan(x) || __hisnan(y))
        ret = 0x7e00;
    return __ushort_as_half(ret);
}

/// ocml's `rsqrt` (rsqrtH.cl): v_rsq_f16.
__device__ __forceinline__ __half hrsqrt(__half x) { return v_rsq_f16(x); }

/// v_div_fixup_f16 (CDNA 4 ISA, as crates/zlocm-ptx/src/trans.rs's `div_fixup` takes it): the quotient q's
/// magnitude with the sign of n / d, or the result of NaN, zero and infinite operands.
__device__ __forceinline__ __half div_fixup_f16(__half q, __half d, __half n)
{
    const uint16_t aq = __half_as_ushort(q) & 0x7fff, ad = __half_as_ushort(d) & 0x7fff;
    const uint16_t an = __half_as_ushort(n) & 0x7fff;
    const uint16_t sg = (__half_as_ushort(d) ^ __half_as_ushort(n)) & 0x8000;
    uint16_t       x  = sg | aq;
    if (ad == 0x7c00 || an == 0)
        x = sg;
    if (ad == 0 || an == 0x7c00)
        x = sg | 0x7c00;
    if ((ad == 0x7c00 && an == 0x7c00) || (ad == 0 && an == 0))
        x = 0xfe00;
    if (ad > 0x7c00)
        x = __half_as_ushort(d) | 0x200;
    if (an > 0x7c00)
        x = __half_as_ushort(n) | 0x200;
    return __ushort_as_half(x);
}

/// OpenCL's half division n / d (LLVM's f16 fdiv lowering for gfx950): a float quotient by v_rcp_f32 and two
/// v_fma_mix corrections, the last one's error truncated to its sign and exponent, rounded to half and fixed up.
__device__ __forceinline__ __half hdiv(__half n, __half d)
{
    const float fn = __half2float(n), fd = __half2float(d);
    const float r  = v_rcp_f32(fd);
    float       q  = __fmul_rn(fn, r);
    float       e  = __fmaf_rn(-fd, q, fn);
    q              = __fmaf_rn(e, r, q);
    e              = __fmaf_rn(-fd, q, fn);
    const float t  = __uint_as_float(__float_as_uint(__fmul_rn(e, r)) & 0xff800000u);
    return div_fixup_f16(__float2half_rn(__fadd_rn(t, q)), d, n);
}

} // namespace zlocm_amd

#endif // ZLOCM_KERNELS_AMD_MATH_H_
