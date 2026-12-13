//! MIOpen 7.2.4's fused batch normalization and activation: the fusion solvers `BnFwdInferActivationFused`,
//! `BnFwdTrgActivationFused` and `BnBwdTrgActivationFused` (`projects/miopen/src/solver/batchnorm/`
//! `forward_inference_fused.cpp`, `forward_per_activation_fused.cpp`, `backward_per_activation_fused.cpp`) on
//! zlocm's ports of the kernels they build (`kernels/ops_bn.cu`, `bnf_*`, from `MIOpenBatchNormActiv*.cl`): the
//! variant and work-group size each solver picks, its kernel arguments as the solver's invoker converts them, and
//! the kernels' sums in their order, and the activations' exp, log, tanh, pow and divisions as ROCm 7.2.4's ocml and
//! LLVM compute them (`crates/zlocm-kernels/cu/amd_math.h`). Results are MIOpen's bit for bit with the gfx950
//! instructions AMD does not specify to the bit (v_rsq, v_rcp, v_exp, v_log) taken as zlocm's translator takes them.
//!
//! The kernels address x, y, dy and dx as packed NCHW of `tien<4>` of x's lengths: N, C and H * W of the first four
//! (a 5-D tensor's D and H, as MIOpen's solvers read it). Nothing is allocated; nothing waits on the device.
//!
//! Double data fails to compile (`miopenStatusUnknownError`, as MIOpen's kernel build fails: the kernels define
//! `_FLOAT` only for float, half and bfloat16, batchnorm_functions.h:21-86, and the plans are documented for FP32,
//! FP16 and BFP16 only). Where MIOpen 7.2.4 fails to build documented plans, zlocm builds them (ARCHITECTURE.md,
//! deliberate deviations): bfloat16 data with float arithmetic (its solvers define only MIOPEN_USE_FP16 or
//! MIOPEN_USE_FP32; zlocm takes batchnorm_functions.h's MIOPEN_USE_BFPMIX, the parameters bfloat16), the forward
//! activation CLAMP (activation_functions.h:266 calls an undefined `ActivationFunction_ClampU` for the defined
//! `ActivationFunction_Clamp`), and backward per activation (MIOpenBatchNormActivBwdPerAct.cl:141 calls an undefined
//! `FLOAT2FLOAPREC` for `FLOAT2FLOATPREC`).

use crate::activation::Activation;
use crate::batchnorm::{BnCfg, run};
use crate::entry::R;
use crate::handle::Handle;
use crate::kernels::linear;
use crate::numerics::Param;
use crate::optensor::half_to_f32;
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenBatchNormMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_kernels::Shape;

/// Whether the solver's kernel builds for data type `dtype`: `miopenStatusUnknownError` for double, in every
/// direction, batch normalization mode and activation.
pub fn builds(dtype: u32) -> R {
    if matches!(dtype, miopenFloat | miopenHalf | miopenBFloat16) { Ok(()) } else { Err(miopenStatusUnknownError) }
}

/// `struct FAct` of `ops_bn.cu`: the activation as the kernel takes it. Its alpha, beta, gamma and diff_scale are
/// `_FLOAT`s the invoker converts from double (`static_cast<float>`, or `half_float::half` through float: rounded
/// toward zero; for bfloat16 `miopen::bfloat16` through float: rounded to nearest even), the kernel widening them
/// to float; EPSILON is `(_FLOAT)0.000001` (a float under BFPMIX).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FAct {
    mode: i32,
    alpha: f32,
    beta: f32,
    gamma: f32,
    ds: f32,
    eps: f32,
}

impl FAct {
    /// Activation `a` for data type `t`.
    pub fn of(a: &Activation, t: u32) -> Self {
        let p = |v: f64| match Param::of(v, t) {
            Param::H(h) => half_to_f32(h),
            Param::F(f) if t == miopenBFloat16 => f32::from_bits(u32::from(bf16_rne(f)) << 16),
            Param::F(f) => f,
            Param::D(d) => d as f32,
        };
        // 1e-6 as half is 17 * 2^-24, the subnormal 0x0011.
        let eps = if t == miopenHalf { half_to_f32(0x0011) } else { 1e-6 };
        Self {
            mode: a.mode as i32,
            alpha: p(a.alpha),
            beta: p(a.beta),
            gamma: p(a.gamma),
            ds: p(a.beta * a.gamma),
            eps,
        }
    }
}

/// `miopen::bfloat16(f)` (bfloat16.hpp:44-90): rounded to nearest even by adding 0x7fff plus the kept low bit; a NaN
/// keeps its high half, with the low mantissa bit set where the dropped half was not 0.
fn bf16_rne(f: f32) -> u16 {
    let u = f.to_bits();
    let u = if u & 0x7f80_0000 == 0x7f80_0000 {
        if u & 0xffff != 0 { u | 0x1_0000 } else { u }
    } else {
        u.wrapping_add(0x7fff + ((u >> 16) & 1))
    };
    (u >> 16) as u16
}

/// The MIO_BN_* defines of `x` (`tien<4>` of its lengths), epsilon and the running average's factor; INHW is the
/// invokers' `1.0f / (n * h * w)`, a float division.
fn cfg(x: &TensorDesc, eps: f64, factor: f64) -> BnCfg {
    let (n, c) = (x.lens[0] as u32, x.lens[1] as u32);
    let hw = x.lens[2..x.lens.len().min(4)].iter().product::<usize>() as u32;
    let nhw = n.wrapping_mul(hw);
    BnCfg {
        n,
        c,
        hw,
        nhw,
        chw: c.wrapping_mul(hw),
        nchw: nhw.wrapping_mul(c),
        inhw: 1.0f32 / nhw as i32 as f32,
        eps,
        factor,
        ldsgcn: 1,
        nelem: 1,
        vx: 1,
        vy: 1,
        ..BnCfg::default()
    }
}

/// A spatial kernel's launch: one work-group of `threads` per channel, gcn_reduce2's `threads / 64` waves.
fn spatial(mut k: BnCfg, threads: u32) -> (BnCfg, Shape) {
    k.grp = [threads, 1, 1];
    k.ldsgcn = threads / 64;
    (k, Shape { grid: (k.c, 1, 1), block: (threads, 1, 1), shared: 2 * threads * 4 })
}

/// 64 * ceil(hw / 64): the work-group a plane of 513 to 1024 elements takes.
fn waves(hw: u32) -> u32 {
    hw.div_ceil(64) * 64
}

/// The spatial training variant and work-group size (forward_per_activation_fused.cpp): variant 1 with 1024 threads
/// above 1024 positions per plane, variant 3 with a thread per position above 512, else variant 0 with 1024.
pub fn training_variant(hw: u32) -> (u32, u32) {
    match hw {
        1025.. => (1, 1024),
        513..=1024 => (3, waves(hw)),
        _ => (0, 1024),
    }
}

/// The spatial backward variant and work-group size (backward_per_activation_fused.cpp): variant 1 with 1024
/// threads above 1024 positions, above 512 a thread per position in variant 1 for N of 32 or more, else in variant
/// 3; variant 0 with 1024 below.
pub fn backward_variant(n: u32, hw: u32) -> (u32, u32) {
    match hw {
        1025.. => (1, 1024),
        513..=1024 => (if n >= 32 { 1 } else { 3 }, waves(hw)),
        _ => (0, 1024),
    }
}

/// A batch normalization's operands in a fusion plan (device addresses as `u64`).
pub struct Fwd<'a> {
    pub mode: u32,
    pub x: &'a TensorDesc,
    pub xp: u64,
    pub yp: u64,
    pub scale: u64,
    pub bias: u64,
    pub eps: f64,
    pub act: &'a Activation,
}

/// `BnFwdInferActivationFused`: per element, MIOpenBatchNormActivInfer{Spatial,PerAct}Est.
pub fn inference(h: &Handle, b: &Fwd, mean: u64, var: u64) -> R {
    let k = cfg(b.x, b.eps, 0.0);
    let a = FAct::of(b.act, b.x.dtype);
    let (x, y, scale, bias, spatial) = (b.xp, b.yp, b.scale, b.bias, i32::from(b.mode == miopenBNSpatial));
    // SAFETY: packed x and y of the problem's lengths; the parameters a float per channel or feature.
    unsafe {
        run(
            h,
            b.x,
            "bnf_infer",
            linear(u64::from(k.nchw)),
            &zlocm_kernels::args![k, a, x, y, bias, scale, mean, var, spatial],
        )
    }
}

/// `BnFwdTrgActivationFused`: the running statistics (`rmean` and `rvar` 0 when the plan's operator keeps none)
/// updated by `factor`, the batch mean and 1 / sqrt(variance + eps) saved, y normalized and activated.
pub fn training(h: &Handle, b: &Fwd, factor: f64, rmean: u64, rvar: u64, smean: u64, sinv: u64) -> R {
    let k = cfg(b.x, b.eps, factor);
    let a = FAct::of(b.act, b.x.dtype);
    let (x, y, scale, bias) = (b.xp, b.yp, b.scale, b.bias);
    let (rmean, rvar) = if rmean != 0 && rvar != 0 { (rmean, rvar) } else { (0, 0) };
    let (name, k, shape) = if b.mode == miopenBNSpatial {
        let (v, threads) = training_variant(k.hw);
        let (k, shape) = spatial(k, threads);
        (format!("bnf_fwd{v}"), k, shape)
    } else {
        ("bnf_fwd_pa".to_string(), k, Shape { grid: (k.hw.div_ceil(256), k.c, 1), block: (256, 1, 1), shared: 0 })
    };
    // SAFETY: packed x and y of the problem's lengths; parameters and statistics a float per channel or feature.
    unsafe { run(h, b.x, &name, shape, &zlocm_kernels::args![k, a, x, y, bias, scale, rmean, rvar, smean, sinv]) }
}

/// A fused backward's operands: x and its saved statistics, the activation's output y, the plan's input dy and
/// output dx, scale and bias, and the gradients of scale and bias.
pub struct Bwd<'a> {
    pub x: &'a TensorDesc,
    pub xp: u64,
    pub yp: u64,
    pub dyp: u64,
    pub dxp: u64,
    pub scale: u64,
    pub bias: u64,
    pub dscale: u64,
    pub dbias: u64,
    pub smean: u64,
    pub sinv: u64,
    pub act: &'a Activation,
}

/// `BnBwdTrgActivationFused`: dy taken through the activation's derivative, then the gradients of x, scale and bias
/// from the saved statistics; per activation a thread per feature in work-groups of 64 (planes of up to 64) or 256.
pub fn backward(h: &Handle, b: &Bwd, mode: u32) -> R {
    let k = cfg(b.x, 0.0, 0.0);
    let a = FAct::of(b.act, b.x.dtype);
    let (name, k, shape) = if mode == miopenBNSpatial {
        let (v, threads) = backward_variant(k.n, k.hw);
        let (k, shape) = spatial(k, threads);
        (format!("bnf_bwd{v}"), k, shape)
    } else {
        let y = if k.hw <= 64 { 64 } else { 256 };
        ("bnf_bwd_pa".to_string(), k, Shape { grid: (k.c, k.hw.div_ceil(y), 1), block: (1, y, 1), shared: 0 })
    };
    let (x, y, dy, dx, scale, bias, dscale, dbias, smean, sinv) =
        (b.xp, b.yp, b.dyp, b.dxp, b.scale, b.bias, b.dscale, b.dbias, b.smean, b.sinv);
    // SAFETY: packed tensors of the problem's lengths; parameters, statistics and gradients a float per channel or
    // feature.
    unsafe {
        run(h, b.x, &name, shape, &zlocm_kernels::args![k, a, x, y, dy, dx, scale, bias, dscale, dbias, smean, sinv])
    }
}
