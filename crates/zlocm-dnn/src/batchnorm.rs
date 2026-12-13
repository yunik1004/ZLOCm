//! MIOpen 7.2.4's batch normalization (spatial and per-activation) on zlocm's ports of the kernels MIOpen runs on
//! gfx950 (`kernels/ops_bn.cu`), chosen as MIOpen's solvers choose them (`bn_select.rs` for the spatial heuristics):
//! the same sums in the same order, the same fused multiply-adds, roundings and reciprocal square roots, so results
//! match MIOpen's bit for bit up to v_rsq / v_rcp, taken as the exact value rounded once. Fusion plans run MIOpen's
//! fused kernels instead (`bn_fused.rs`). No workspace and no allocation, as MIOpen's; the kernels index packed NCHW
//! or NHWC memory as MIOpen's do.
//!
//! The checks are MIOpen's (`projects/miopen/src/ocl/batchnormocl.cpp`): null buffers, dimension counts and types
//! that differ, an unpacked x in training, fewer than 3 dimensions and scaling factors other than 1 and 0 are
//! `miopenStatusBadParm` (training's factors `miopenStatusUnknownError`, a message-only throw); then MIOpen's solvers
//! decide (`projects/miopen/src/solver/batchnorm/*.cpp`), and no applicable solver is `miopenStatusNotImplemented`:
//! x and y float, half or bfloat16 alike with float parameters (`IsOCL*TypeValid`), 4 dimensions (5 are reshaped to
//! 4 by the API) except for per-activation training, and an activation, where the kernel applies one (spatial
//! training, backward and inference), of PASTHRU, RELU, CLIPPEDRELU or CLAMP; per-activation kernels apply none.

use crate::activation::{Activation, activation};
use crate::bn_select::{Kid, Problem};
use crate::entry::{R, Status, check, status};
use crate::handle::{Handle, handle};
use crate::kernels::{launch, linear, suffix};
use crate::ops::{BN, addr, factor};
use crate::tensor::{TensorDesc, tensor, tensor_mut};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenActivationMode_t::*;
use zlocm_dnn_sys::miopenBatchNormMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorLayout_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::Shape;

/// `struct BnAct` of `ops_bn.cu`: an activation applied after the normalization (mode 0, PASTHRU, for none).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BnAct {
    mode: i32,
    a: f32,
    b: f32,
    g: f32,
}

impl BnAct {
    /// No activation.
    pub const NONE: Self = Self { mode: 0, a: 0.0, b: 0.0, g: 0.0 };

    /// The activation `a`, its parameters as the kernels' floats.
    pub fn of(a: &Activation) -> Self {
        Self { mode: a.mode as i32, a: a.alpha as f32, b: a.beta as f32, g: a.gamma as f32 }
    }
}

/// A batch normalization's input and output and its scale and bias (device addresses as `u64`), epsilon, the
/// activation after it.
#[derive(Clone, Copy)]
pub struct BnForward<'a> {
    pub mode: u32,
    pub x: &'a TensorDesc,
    pub xp: u64,
    pub y: &'a TensorDesc,
    pub yp: u64,
    pub scale: u64,
    pub bias: u64,
    pub eps: f64,
    pub act: BnAct,
}

/// A batch normalization's backward: `x`, `dy` and `dx`, the scale and bias (the bias read only for an activation),
/// the gradients of scale and bias, the saved statistics (0 for none: recomputed), and the activation whose
/// derivative is taken first.
#[derive(Clone, Copy)]
pub struct BnBackward<'a> {
    pub mode: u32,
    pub x: &'a TensorDesc,
    pub xp: u64,
    pub dy: &'a TensorDesc,
    pub dyp: u64,
    pub dx: &'a TensorDesc,
    pub dxp: u64,
    pub scale: u64,
    pub bias: u64,
    pub dscale: u64,
    pub dbias: u64,
    pub eps: f64,
    pub saved_mean: u64,
    pub saved_inv_var: u64,
    pub act: BnAct,
}

/// The parameter tensor's lengths for `x` in `mode` (MIOpen's `DeriveBNTensorDescriptor`).
pub fn param_lens(x: &TensorDesc, mode: u32) -> Vec<usize> {
    let mut l = vec![1; x.lens.len()];
    l[1] = x.lens[1];
    if mode != miopenBNSpatial {
        l[2..].copy_from_slice(&x.lens[2..]);
    }
    l
}

/// `struct BnCfg` of `ops_bn.cu`: the MIO_BN_* defines of one kernel build.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BnCfg {
    pub(crate) n: u32,
    pub(crate) c: u32,
    pub(crate) hw: u32,
    pub(crate) nhw: u32,
    pub(crate) chw: u32,
    pub(crate) nchw: u32,
    pub(crate) grp: [u32; 3],
    pub(crate) fgrp: [u32; 3],
    pub(crate) ngrps: u32,
    pub(crate) ngrps2: u32,
    pub(crate) nelem: u32,
    pub(crate) ldsgcn: u32,
    pub(crate) nhwc: i32,
    pub(crate) vx: i32,
    pub(crate) vy: i32,
    pub(crate) stash: i32,
    pub(crate) gcn: i32,
    pub(crate) act: i32,
    pub(crate) alpha: f32,
    pub(crate) beta: f32,
    pub(crate) inhw: f32,
    pub(crate) eps: f64,
    pub(crate) factor: f64,
    pub(crate) previous_mean: u64,
    pub(crate) previous_var: u64,
}

impl BnCfg {
    /// The lengths of `x` as MIOpen's kernels take them (5 dimensions reshaped to 4: the spatial ones as one),
    /// `inhw` = `float(1.0 / (N * HW))`, the activation and epsilon.
    fn of(x: &TensorDesc, act: &BnAct, eps: f64) -> Self {
        let (n, c) = (x.lens[0] as u32, x.lens[1] as u32);
        let hw = x.lens[2..].iter().product::<usize>() as u32;
        let nhw = n.wrapping_mul(hw);
        Self {
            n,
            c,
            hw,
            nhw,
            chw: c.wrapping_mul(hw),
            nchw: nhw.wrapping_mul(c),
            act: act.mode,
            alpha: act.a,
            beta: act.b,
            inhw: (1.0 / f64::from(nhw.max(1))) as f32,
            eps,
            ldsgcn: 1,
            nelem: 1,
            vx: 1,
            vy: 1,
            ..Self::default()
        }
    }

    /// One work-group of `threads` per channel (variants 0, 1 and 3), `gcn_reduce2`'s waves.
    fn single(mut self, threads: u32) -> (Self, Shape) {
        self.grp = [threads, 1, 1];
        self.ldsgcn = threads / 64;
        (self, Shape { grid: (self.c, 1, 1), block: (threads, 1, 1), shared: 2 * threads * 4 })
    }
}

/// Variant 2's kernels of `kid` for problem `p` with `stash_values` (forward_spatial.cpp:257-297,
/// backward_spatial.cpp:248-288): the config, the launch of the per-group kernels and that of the final ones, and the
/// shared memory the per-group kernels' parameter copies take before their reduction.
fn multiple(mut k: BnCfg, p: &Problem, kid: Kid, stash_values: usize) -> (BnCfg, Shape, Shape) {
    let Kid::Multiple { vec, xl, yl, zl, nelem } = kid else { unreachable!("a variant 2 kernel id") };
    let (n, c, hw) = (p.n, p.c, p.hw);
    let (xg, yg) = if p.nhwc {
        (xl * (c / vec).div_ceil(xl), yl * hw.div_ceil(yl))
    } else {
        (xl * c.div_ceil(xl), yl * (hw / vec).div_ceil(yl))
    };
    let zg = zl * (n / nelem).div_ceil(zl);
    let (mut xf, mut yf, mut zf) = (xl, yl, zl);
    if p.nhwc && c.is_multiple_of(2) && xl.is_multiple_of(2) {
        xf = 2;
        zf = zg / zl * zl;
        yf = xl * yl * zl / xf / zf;
    }
    k.grp = [xl as u32, yl as u32, zl as u32];
    k.fgrp = [xf as u32, yf as u32, zf as u32];
    k.ngrps = (yg / yl) as u32;
    k.ngrps2 = (zg / zl) as u32;
    k.nelem = nelem as u32;
    k.ldsgcn = (xl * yl * zl / 64) as u32;
    k.nhwc = i32::from(p.nhwc);
    (k.vx, k.vy) = if p.nhwc { (vec as i32, 1) } else { (1, vec as i32) };
    k.stash = p.stash_method(stash_values, yl, zl, nelem);
    // `#if !MIOPEN_USE_AMDGCN || MIO_BN_GRP0 > 1 || MIO_BN_LDSGCN_SIZE == 1 || VEC_SIZE_X > 1` picks lds_reduce2_2d.
    k.gcn = i32::from(xl == 1 && k.ldsgcn != 1 && k.vx == 1);
    let red = |t: usize| (2 * t * vec * 4) as u32;
    let main = Shape {
        grid: ((xg / xl) as u32, (yg / yl) as u32, (zg / zl) as u32),
        block: (xl as u32, yl as u32, zl as u32),
        shared: red(xl * yl * zl) + (6 * xl * vec * 4) as u32,
    };
    let fin =
        Shape { grid: ((xg / xf) as u32, 1, 1), block: (xf as u32, yf as u32, zf as u32), shared: red(xf * yf * zf) };
    (k, main, fin)
}

/// What MIOpen's spatial heuristics read of a problem over `data` (x, y or dy, dx), `min_workgroups` asked of the
/// device only for NHWC, the one layout that reads it.
fn problem(h: &mut Handle, k: &BnCfg, data: &[&TensorDesc], backward: bool) -> R<Problem> {
    let nhwc = data.iter().all(|d| d.layout_is_nhwc());
    let min_wg = if nhwc { (0.6f32 * crate::newop::compute_units(h)? as f32) as usize } else { 0 };
    let t = data[0].dtype;
    Ok(Problem {
        n: k.n as usize,
        c: k.c as usize,
        hw: k.hw as usize,
        nhwc,
        float: t == miopenFloat,
        half: t == miopenHalf,
        backward,
        min_wg,
    })
}

/// Launches `name` (with the data type's suffix of `x`) of the batch normalization kernels.
///
/// # Safety
/// As `launch`'s.
pub(crate) unsafe fn run(h: &Handle, x: &TensorDesc, name: &str, shape: Shape, args: &[*const c_void]) -> R {
    // SAFETY: the caller's.
    unsafe { launch(&BN, h, &format!("{name}{}", suffix(x.dtype)?), shape, args) }
}

/// Training: `y` from the batch statistics; the running mean and variance (`rmean`, `rvar`, both or neither)
/// updated by `factor`, the batch mean and 1 / sqrt(variance + eps) saved (`smean`, `sinv`, both or neither). The
/// kernels are those MIOpen's solver picks by default (`BnFwdTrainingSpatial`, `BnFwdTrainingPerActivation`).
fn bn_forward_training(h: &mut Handle, b: &BnForward, factor: f64, running: [u64; 4], smean: u64, sinv: u64) -> R {
    let [previous_mean, previous_var, rmean, rvar] = running;
    let (rmean, rvar) = if running.contains(&0) { (0, 0) } else { (rmean, rvar) };
    let (smean, sinv) = if smean != 0 && sinv != 0 { (smean, sinv) } else { (0, 0) };
    let mut k = BnCfg::of(b.x, &b.act, b.eps);
    k.factor = factor;
    k.previous_mean = previous_mean;
    k.previous_var = previous_var;
    let (x, y, scale, bias) = (b.xp, b.yp, b.scale, b.bias);
    if b.mode != miopenBNSpatial {
        let shape = Shape { grid: (k.hw.div_ceil(256), k.c, 1), block: (256, 1, 1), shared: 0 };
        // SAFETY: packed x and y of the problem's lengths; parameters and statistics a float per feature.
        return unsafe {
            run(h, b.x, "bn_fwd_pa", shape, &zlocm_kernels::args![k, x, y, scale, bias, rmean, rvar, smean, sinv])
        };
    }
    let p = problem(h, &k, &[b.x, b.y], false)?;
    let kid = p.default_kid(2);
    match kid {
        Kid::Single(v) => {
            let small = (k.hw < 256 && k.n < 256) || (k.hw < 100 && k.n <= 256);
            let (k, shape) = BnCfg { nhwc: i32::from(p.nhwc), ..k }.single(if small { 256 } else { 1024 });
            // SAFETY: as above, a float per channel.
            unsafe {
                run(
                    h,
                    b.x,
                    &format!("bn_fwd{v}"),
                    shape,
                    &zlocm_kernels::args![k, x, y, scale, bias, rmean, rvar, smean, sinv],
                )
            }
        }
        Kid::Multiple { .. } => {
            let (k, main, fin) = multiple(k, &p, kid, 2);
            // SAFETY: as above; y holds the stash between the kernels.
            unsafe {
                run(h, b.x, "bn_mv", main, &zlocm_kernels::args![k, x, y])?;
                run(h, b.x, "bn_final_mv", fin, &zlocm_kernels::args![k, y, rmean, rvar, smean, sinv])?;
                run(h, b.x, "bn_norm", main, &zlocm_kernels::args![k, x, y, scale, bias])
            }
        }
    }
}

/// Inference with the estimated mean and variance (`BnFwdInference`): per element, as MIOpenBatchNormFwdInfer*.cl.
fn bn_inference(h: &mut Handle, b: &BnForward, mean: u64, var: u64, inverse_variance: bool) -> R {
    // The kernel's strides follow x's `GetLayout_t` (forward_inference.cpp:204), of the API's 4-D reshape for 5-D x.
    let k = BnCfg {
        nhwc: i32::from(matches!(b.x.layout_enum(), Some(miopenTensorNHWC | miopenTensorNDHWC))),
        ..BnCfg::of(b.x, &b.act, b.eps)
    };
    let (x, y, scale, bias, spatial) = (b.xp, b.yp, b.scale, b.bias, i32::from(b.mode == miopenBNSpatial));
    let shape = linear(u64::from(k.c) * u64::from(k.hw));
    let inverse = i32::from(inverse_variance);
    // SAFETY: packed x and y of the problem's lengths; the parameters a float per channel or feature.
    unsafe { run(h, b.x, "bn_infer", shape, &zlocm_kernels::args![k, x, y, mean, var, scale, bias, spatial, inverse]) }
}

/// The gradients of x, scale and bias, dy first taken through the activation's derivative (`BnBwdTrainingSpatial`,
/// `BnBwdTrainingPerActivation`).
pub fn bn_backward(h: &mut Handle, b: &BnBackward) -> R {
    let (smean, sinv) =
        if b.saved_mean != 0 && b.saved_inv_var != 0 { (b.saved_mean, b.saved_inv_var) } else { (0, 0) };
    let k = BnCfg::of(b.x, &b.act, b.eps);
    let (x, dy, dx, scale, bias, dscale, dbias) = (b.xp, b.dyp, b.dxp, b.scale, b.bias, b.dscale, b.dbias);
    if b.mode != miopenBNSpatial || !spatial_backward(&b.act) {
        let threads = if k.hw <= 64 { 64 } else { 256 };
        let shape = Shape { grid: (k.hw.div_ceil(threads), k.c, 1), block: (threads, 1, 1), shared: 0 };
        // SAFETY: packed tensors of the problem's lengths; parameters and gradients a float per feature.
        return unsafe {
            run(h, b.x, "bn_bwd_pa", shape, &zlocm_kernels::args![k, x, dy, dx, scale, dscale, dbias, smean, sinv])
        };
    }
    let p = problem(h, &k, &[b.x, b.dy, b.dx], true)?;
    let saved = smean != 0;
    let stash_values = if saved { 2 } else { 4 };
    match p.default_kid(stash_values) {
        Kid::Single(v) => {
            let (k, shape) = BnCfg { nhwc: i32::from(p.nhwc), ..k }.single(1024);
            // SAFETY: as above, a float per channel.
            unsafe {
                run(
                    h,
                    b.x,
                    &format!("bn_bwd{v}"),
                    shape,
                    &zlocm_kernels::args![k, x, dy, dx, scale, bias, dscale, dbias, smean, sinv],
                )
            }
        }
        kid => {
            let (k, main, fin) = multiple(k, &p, kid, stash_values);
            let (none, saved_i) = (0u64, i32::from(saved));
            // SAFETY: as above; dx holds the stash between the kernels.
            unsafe {
                if !saved {
                    run(h, b.x, "bn_mv", main, &zlocm_kernels::args![k, x, dx])?;
                    run(h, b.x, "bn_final_mv", fin, &zlocm_kernels::args![k, dx, none, none, none, none])?;
                }
                run(h, b.x, "bn_dsdb", main, &zlocm_kernels::args![k, x, dy, dx, scale, bias, smean, sinv])?;
                run(h, b.x, "bn_final_dsdb", fin, &zlocm_kernels::args![k, dx, dscale, dbias, saved_i])?;
                run(h, b.x, "bn_dx", main, &zlocm_kernels::args![k, x, dy, dx, scale, bias, dscale, dbias, smean, sinv])
            }
        }
    }
}

/// Whether `BnBwdTrainingSpatial` takes an activation (else MIOpen falls to `BnBwdTrainingPerActivation`).
fn spatial_backward(act: &BnAct) -> bool {
    [miopenActivationPASTHRU, miopenActivationRELU, miopenActivationCLIPPEDRELU, miopenActivationCLAMP]
        .contains(&(act.mode as u32))
}

/// Whether a type is one of MIOpen's batch normalization data types (`IsOCL*TypeValid`): float, half, bfloat16.
fn data_type(t: u32) -> bool {
    matches!(t, miopenFloat | miopenHalf | miopenBFloat16)
}

/// MIOpen's checks of a problem's solvers: the data types of `data` alike and supported, the parameters float, 4
/// dimensions (or 5, reshaped) unless `any_dims`, and the activation one the kernel has when it applies one.
fn solvable(data: &[&TensorDesc], params: &[&TensorDesc; 4], any_dims: bool, act: Option<&BnAct>) -> R {
    let t = data[0].dtype;
    let ok = data_type(t)
        && data.iter().all(|d| d.dtype == t)
        && params.iter().all(|p| p.dtype == miopenFloat)
        && (any_dims || matches!(data[0].lens.len(), 4 | 5))
        && act.is_none_or(|a| {
            [miopenActivationPASTHRU, miopenActivationRELU, miopenActivationCLIPPEDRELU, miopenActivationCLAMP]
                .contains(&(a.mode as u32))
        });
    if ok { Ok(()) } else { Err(miopenStatusNotImplemented) }
}

/// The dimension counts MIOpen compares: every descriptor's as x's.
fn same_dims(x: &TensorDesc, others: &[&TensorDesc]) -> R {
    check(others.iter().all(|d| d.lens.len() == x.lens.len()), "batch norm: dimension counts differ")
}

/// The scaling factors, checked to be 1 and 0 (`miopenStatusBadParm` otherwise, `err` for training).
fn unit(alpha: *const c_void, beta: *const c_void, err: u32) -> R {
    if factor(alpha, 1.0) == 1.0 && factor(beta, 0.0) == 0.0 { Ok(()) } else { Err(err) }
}

/// An activation descriptor, PASTHRU for null (MIOpen's API).
fn act_of(d: miopenActivationDescriptor_t) -> R<BnAct> {
    if d.is_null() { Ok(BnAct::NONE) } else { activation(d).map(BnAct::of) }
}

/// The four parameter descriptors (scale, bias, mean, variance).
fn params(ds: [miopenTensorDescriptor_t; 4]) -> R<[&'static TensorDesc; 4]> {
    Ok([tensor(ds[0])?, tensor(ds[1])?, tensor(ds[2])?, tensor(ds[3])?])
}

pub unsafe fn miopenDeriveBNTensorDescriptor(
    derived: miopenTensorDescriptor_t,
    x_desc: miopenTensorDescriptor_t,
    mode: miopenBatchNormMode_t::Type,
) -> Status {
    status((|| {
        check(mode <= miopenBNSpatial, "batch norm mode")?;
        let x = tensor(x_desc)?;
        check(x.lens.len() >= 3, "batch norm: 3 or more dimensions")?;
        let d = TensorDesc::packed(miopenFloat, &param_lens(x, mode))?;
        *tensor_mut(derived)? = d;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
unsafe fn forward_training(
    h: miopenHandle_t,
    mode: u32,
    alpha: *const c_void,
    beta: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    param_descs: [miopenTensorDescriptor_t; 4],
    scale: *mut c_void,
    bias: *mut c_void,
    exp_avg: f64,
    running: [u64; 4],
    eps: f64,
    smean: *mut c_void,
    sinv: *mut c_void,
    act: miopenActivationDescriptor_t,
    require_multiple_samples: bool,
) -> Status {
    status((|| {
        let (xd, yd, pd) = (tensor(x_desc)?, tensor(y_desc)?, params(param_descs)?);
        let act = act_of(act)?;
        let h = handle(h)?;
        check(!x.is_null() && !y.is_null() && !scale.is_null() && !bias.is_null(), "batch norm: null data")?;
        same_dims(xd, &[yd, pd[0], pd[1], pd[2], pd[3]])?;
        check(xd.dtype == yd.dtype, "batch norm: x and y types differ")?;
        check(xd.is_packed(), "batch norm: only fully packed tensors")?;
        check(xd.lens.len() >= 3, "batch norm: 3 or more dimensions")?;
        let spatial = mode == miopenBNSpatial;
        if require_multiple_samples {
            let multiple = xd.lens[0] > 1 || (spatial && xd.lens[2..].iter().any(|&dim| dim > 1));
            check(multiple, "batch norm training requires more than one sample per feature")?;
        }
        unit(alpha, beta, miopenStatusUnknownError)?;
        check(mode <= miopenBNSpatial, "batch norm mode").map_err(|_| miopenStatusNotImplemented)?;
        solvable(&[xd, yd], &pd, !spatial, spatial.then_some(&act))?;
        let b = BnForward {
            mode,
            x: xd,
            xp: addr(x),
            y: yd,
            yp: addr(y),
            scale: addr(scale),
            bias: addr(bias),
            eps,
            act: if spatial { act } else { BnAct::NONE },
        };
        // `BatchNormForwardTraining`'s numerics checks (`batchnormocl.cpp:111-170`).
        let inputs = [(xd, addr(x)), (pd[0], addr(scale)), (pd[1], addr(bias))];
        let outputs =
            [(yd, addr(y)), (pd[2], running[2]), (pd[3], running[3]), (pd[2], addr(smean)), (pd[3], addr(sinv))];
        crate::check_numerics::around(h, &inputs, &outputs, |h| {
            h.timed(|h| bn_forward_training(h, &b, exp_avg, running, addr(smean), addr(sinv)))
        })
    })())
}

#[allow(clippy::too_many_arguments)]
unsafe fn forward_inference(
    h: miopenHandle_t,
    mode: u32,
    alpha: *const c_void,
    beta: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    param_descs: [miopenTensorDescriptor_t; 4],
    scale: *mut c_void,
    bias: *mut c_void,
    mean: *mut c_void,
    var: *mut c_void,
    epsilon: Option<f64>,
    act: miopenActivationDescriptor_t,
) -> Status {
    let eps = epsilon.unwrap_or(1e-5);
    if mean.is_null() || var.is_null() {
        // MIOpen recomputes the statistics with its training kernels.
        // SAFETY: the caller's arguments, passed on.
        return unsafe {
            forward_training(
                h,
                mode,
                alpha,
                beta,
                x_desc,
                x,
                y_desc,
                y,
                param_descs,
                scale,
                bias,
                0.0,
                [0; 4],
                eps,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                act,
                epsilon.is_none(),
            )
        };
    }
    status((|| {
        let (xd, yd, pd) = (tensor(x_desc)?, tensor(y_desc)?, params(param_descs)?);
        let act = act_of(act)?;
        let h = handle(h)?;
        check(!x.is_null() && !y.is_null() && !scale.is_null() && !bias.is_null(), "batch norm: null data")?;
        same_dims(xd, &[yd, pd[0], pd[1], pd[2], pd[3]])?;
        check(xd.dtype == yd.dtype, "batch norm: x and y types differ")?;
        check(xd.lens.len() >= 3, "batch norm: 3 or more dimensions")?;
        unit(alpha, beta, miopenStatusBadParm)?;
        check(mode <= miopenBNSpatial, "batch norm mode").map_err(|_| miopenStatusNotImplemented)?;
        solvable(&[xd, yd], &pd, false, Some(&act))?;
        let b = BnForward {
            mode,
            x: xd,
            xp: addr(x),
            y: yd,
            yp: addr(y),
            scale: addr(scale),
            bias: addr(bias),
            eps,
            // MIOpenBatchNormFwdInferPerAct.cl has no activation.
            act: if mode == miopenBNSpatial { act } else { BnAct::NONE },
        };
        // `BatchNormForwardInference`'s numerics checks (`batchnormocl.cpp:200-300`).
        let inputs =
            [(xd, addr(x)), (pd[0], addr(scale)), (pd[1], addr(bias)), (pd[2], addr(mean)), (pd[3], addr(var))];
        crate::check_numerics::around(h, &inputs, &[(yd, addr(y))], |h| {
            h.timed(|h| bn_inference(h, &b, addr(mean), addr(var), epsilon.is_none()))
        })
    })())
}

#[allow(clippy::too_many_arguments)]
unsafe fn backward(
    h: miopenHandle_t,
    mode: u32,
    alphas: [*const c_void; 4],
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    param_descs: [miopenTensorDescriptor_t; 4],
    scale: *const c_void,
    bias: *const c_void,
    dscale: *mut c_void,
    dbias: *mut c_void,
    eps: f64,
    smean: *const c_void,
    sinv: *const c_void,
    act: miopenActivationDescriptor_t,
) -> Status {
    status((|| {
        let (xd, dyd, dxd, pd) = (tensor(x_desc)?, tensor(dy_desc)?, tensor(dx_desc)?, params(param_descs)?);
        let act = act_of(act)?;
        let h = handle(h)?;
        check(!x.is_null() && !dy.is_null() && !scale.is_null() && !dx.is_null(), "batch norm: null data")?;
        same_dims(xd, &[dyd, pd[0], pd[1], pd[2], pd[3]])?;
        check(dxd.dtype == dyd.dtype, "batch norm: dx and dy types differ")?;
        check(xd.lens.len() >= 3, "batch norm: 3 or more dimensions")?;
        unit(alphas[0], alphas[1], miopenStatusBadParm)?;
        unit(alphas[2], alphas[3], miopenStatusBadParm)?;
        check(mode <= miopenBNSpatial, "batch norm mode").map_err(|_| miopenStatusNotImplemented)?;
        let spatial = mode == miopenBNSpatial;
        // BnBwdTrainingPerActivation::IsApplicable (backward_per_activation.cpp:46) also takes spatial problems
        // whose activation the spatial solver lacks; its kernel then writes C * HW gradients of scale and bias, so
        // only HW = 1, where those are C, runs it here.
        let hw1 = xd.lens[2..].iter().product::<usize>() == 1;
        let per_act = spatial && hw1 && !spatial_backward(&act);
        solvable(&[xd, dxd, dyd], &pd, false, (spatial && !per_act).then_some(&act))?;
        let act = if spatial { act } else { BnAct::NONE };
        check(!dscale.is_null() && !dbias.is_null(), "batch norm: null parameter gradients")?;
        check(act.mode == 0 || !bias.is_null(), "batch norm: an activation needs the bias")?;
        let b = BnBackward {
            mode,
            x: xd,
            xp: addr(x),
            dy: dyd,
            dyp: addr(dy),
            dx: dxd,
            dxp: addr(dx),
            scale: addr(scale),
            bias: addr(bias),
            dscale: addr(dscale),
            dbias: addr(dbias),
            eps,
            saved_mean: addr(smean),
            saved_inv_var: addr(sinv),
            act,
        };
        // `BatchNormBackward`'s numerics checks (`batchnormocl.cpp:329-419`), the bias descriptor checked over the
        // scale as MIOpen does.
        let inputs = [
            (xd, addr(x)),
            (dyd, addr(dy)),
            (pd[0], addr(scale)),
            (pd[1], addr(scale)),
            (pd[2], addr(smean)),
            (pd[3], addr(sinv)),
        ];
        let outputs = [(dxd, addr(dx)), (pd[0], addr(dscale)), (pd[1], addr(dbias))];
        crate::check_numerics::around(h, &inputs, &outputs, |h| h.timed(|h| bn_backward(h, &b)))
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenBatchNormalizationForwardTraining(
    h: miopenHandle_t,
    mode: miopenBatchNormMode_t::Type,
    alpha: *mut c_void,
    beta: *mut c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    param_desc: miopenTensorDescriptor_t,
    scale: *mut c_void,
    bias: *mut c_void,
    exp_avg: f64,
    rmean: *mut c_void,
    rvar: *mut c_void,
    eps: f64,
    smean: *mut c_void,
    sinv: *mut c_void,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        forward_training(
            h,
            mode,
            alpha,
            beta,
            x_desc,
            x,
            y_desc,
            y,
            [param_desc; 4],
            scale,
            bias,
            exp_avg,
            [addr(rmean), addr(rvar), addr(rmean), addr(rvar)],
            eps,
            smean,
            sinv,
            std::ptr::null_mut(),
            false,
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenBatchNormalizationForwardTraining_V2(
    h: miopenHandle_t,
    mode: miopenBatchNormMode_t::Type,
    alpha: *mut c_void,
    beta: *mut c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    scale_desc: miopenTensorDescriptor_t,
    bias_desc: miopenTensorDescriptor_t,
    mean_desc: miopenTensorDescriptor_t,
    var_desc: miopenTensorDescriptor_t,
    scale: *mut c_void,
    bias: *mut c_void,
    exp_avg: f64,
    rmean: *mut c_void,
    rvar: *mut c_void,
    eps: f64,
    smean: *mut c_void,
    sinv: *mut c_void,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        forward_training(
            h,
            mode,
            alpha,
            beta,
            x_desc,
            x,
            y_desc,
            y,
            [scale_desc, bias_desc, mean_desc, var_desc],
            scale,
            bias,
            exp_avg,
            [addr(rmean), addr(rvar), addr(rmean), addr(rvar)],
            eps,
            smean,
            sinv,
            std::ptr::null_mut(),
            false,
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenBatchNormForwardTrainingActivation(
    h: miopenHandle_t,
    mode: miopenBatchNormMode_t::Type,
    alpha: *mut c_void,
    beta: *mut c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    scale_desc: miopenTensorDescriptor_t,
    bias_desc: miopenTensorDescriptor_t,
    mean_desc: miopenTensorDescriptor_t,
    var_desc: miopenTensorDescriptor_t,
    scale: *mut c_void,
    bias: *mut c_void,
    exp_avg: f64,
    rmean: *mut c_void,
    rvar: *mut c_void,
    eps: f64,
    smean: *mut c_void,
    sinv: *mut c_void,
    act: miopenActivationDescriptor_t,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        forward_training(
            h,
            mode,
            alpha,
            beta,
            x_desc,
            x,
            y_desc,
            y,
            [scale_desc, bias_desc, mean_desc, var_desc],
            scale,
            bias,
            exp_avg,
            [addr(rmean), addr(rvar), addr(rmean), addr(rvar)],
            eps,
            smean,
            sinv,
            act,
            false,
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenBatchNormalizationForwardInference(
    h: miopenHandle_t,
    mode: miopenBatchNormMode_t::Type,
    alpha: *mut c_void,
    beta: *mut c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    param_desc: miopenTensorDescriptor_t,
    scale: *mut c_void,
    bias: *mut c_void,
    mean: *mut c_void,
    var: *mut c_void,
    eps: f64,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        forward_inference(
            h,
            mode,
            alpha,
            beta,
            x_desc,
            x,
            y_desc,
            y,
            [param_desc; 4],
            scale,
            bias,
            mean,
            var,
            Some(eps),
            std::ptr::null_mut(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenBatchNormalizationForwardInference_V2(
    h: miopenHandle_t,
    mode: miopenBatchNormMode_t::Type,
    alpha: *mut c_void,
    beta: *mut c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    scale_desc: miopenTensorDescriptor_t,
    bias_desc: miopenTensorDescriptor_t,
    mean_desc: miopenTensorDescriptor_t,
    var_desc: miopenTensorDescriptor_t,
    scale: *mut c_void,
    bias: *mut c_void,
    mean: *mut c_void,
    var: *mut c_void,
    eps: f64,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        forward_inference(
            h,
            mode,
            alpha,
            beta,
            x_desc,
            x,
            y_desc,
            y,
            [scale_desc, bias_desc, mean_desc, var_desc],
            scale,
            bias,
            mean,
            var,
            Some(eps),
            std::ptr::null_mut(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenBatchNormForwardInferenceActivation(
    h: miopenHandle_t,
    mode: miopenBatchNormMode_t::Type,
    alpha: *mut c_void,
    beta: *mut c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    scale_desc: miopenTensorDescriptor_t,
    bias_desc: miopenTensorDescriptor_t,
    mean_desc: miopenTensorDescriptor_t,
    var_desc: miopenTensorDescriptor_t,
    scale: *mut c_void,
    bias: *mut c_void,
    mean: *mut c_void,
    var: *mut c_void,
    eps: f64,
    act: miopenActivationDescriptor_t,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        forward_inference(
            h,
            mode,
            alpha,
            beta,
            x_desc,
            x,
            y_desc,
            y,
            [scale_desc, bias_desc, mean_desc, var_desc],
            scale,
            bias,
            mean,
            var,
            Some(eps),
            act,
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenBatchNormalizationBackward(
    h: miopenHandle_t,
    mode: miopenBatchNormMode_t::Type,
    alpha_data: *const c_void,
    beta_data: *const c_void,
    alpha_param: *const c_void,
    beta_param: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    param_desc: miopenTensorDescriptor_t,
    scale: *const c_void,
    dscale: *mut c_void,
    dbias: *mut c_void,
    eps: f64,
    smean: *const c_void,
    sinv: *const c_void,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        backward(
            h,
            mode,
            [alpha_data, beta_data, alpha_param, beta_param],
            x_desc,
            x,
            dy_desc,
            dy,
            dx_desc,
            dx,
            [param_desc; 4],
            scale,
            std::ptr::null(),
            dscale,
            dbias,
            eps,
            smean,
            sinv,
            std::ptr::null_mut(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenBatchNormalizationBackward_V2(
    h: miopenHandle_t,
    mode: miopenBatchNormMode_t::Type,
    alpha_data: *const c_void,
    beta_data: *const c_void,
    alpha_param: *const c_void,
    beta_param: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    scale_desc: miopenTensorDescriptor_t,
    bias_desc: miopenTensorDescriptor_t,
    mean_desc: miopenTensorDescriptor_t,
    var_desc: miopenTensorDescriptor_t,
    scale: *const c_void,
    dscale: *mut c_void,
    dbias: *mut c_void,
    eps: f64,
    smean: *const c_void,
    sinv: *const c_void,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        backward(
            h,
            mode,
            [alpha_data, beta_data, alpha_param, beta_param],
            x_desc,
            x,
            dy_desc,
            dy,
            dx_desc,
            dx,
            [scale_desc, bias_desc, mean_desc, var_desc],
            scale,
            std::ptr::null(),
            dscale,
            dbias,
            eps,
            smean,
            sinv,
            std::ptr::null_mut(),
        )
    }
}

/// The backward of batch normalization and an activation: one kernel, as MIOpen's (null `act`: none).
#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenBatchNormBackwardActivation(
    h: miopenHandle_t,
    mode: miopenBatchNormMode_t::Type,
    alpha_data: *const c_void,
    beta_data: *const c_void,
    alpha_param: *const c_void,
    beta_param: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    scale_desc: miopenTensorDescriptor_t,
    bias_desc: miopenTensorDescriptor_t,
    mean_desc: miopenTensorDescriptor_t,
    var_desc: miopenTensorDescriptor_t,
    scale: *const c_void,
    bias: *const c_void,
    dscale: *mut c_void,
    dbias: *mut c_void,
    eps: f64,
    smean: *const c_void,
    sinv: *const c_void,
    act: miopenActivationDescriptor_t,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        backward(
            h,
            mode,
            [alpha_data, beta_data, alpha_param, beta_param],
            x_desc,
            x,
            dy_desc,
            dy,
            dx_desc,
            dx,
            [scale_desc, bias_desc, mean_desc, var_desc],
            scale,
            bias,
            dscale,
            dbias,
            eps,
            smean,
            sinv,
            act,
        )
    }
}

// The 7.14 APIs use the existing normalization paths with different statistics inputs.
macro_rules! inference_inv_variance {
    ($name:ident $(, $activation:ident)?) => {
        #[allow(clippy::missing_safety_doc, clippy::too_many_arguments)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(
            h: miopenHandle_t,
            mode: miopenBatchNormMode_t::Type,
            alpha: *mut c_void,
            beta: *mut c_void,
            x_desc: miopenTensorDescriptor_t,
            x: *const c_void,
            y_desc: miopenTensorDescriptor_t,
            y: *mut c_void,
            scale_desc: miopenTensorDescriptor_t,
            bias_desc: miopenTensorDescriptor_t,
            mean_desc: miopenTensorDescriptor_t,
            var_desc: miopenTensorDescriptor_t,
            scale: *mut c_void,
            bias: *mut c_void,
            mean: *mut c_void,
            inverse_variance: *mut c_void,
            $($activation: miopenActivationDescriptor_t,)?
        ) -> Status {
            crate::entry::call(stringify!($name), || unsafe {
                forward_inference(
                    h, mode, alpha, beta, x_desc, x, y_desc, y,
                    [scale_desc, bias_desc, mean_desc, var_desc], scale, bias,
                    mean, inverse_variance, None, bn_activation!($($activation)?),
                )
            })
        }
    };
}

macro_rules! bn_activation {
    () => {
        std::ptr::null_mut()
    };
    ($descriptor:ident) => {
        $descriptor
    };
}

macro_rules! training_separate_running_stats {
    ($name:ident $(, $activation:ident)?) => {
        #[allow(clippy::missing_safety_doc, clippy::too_many_arguments)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(
            h: miopenHandle_t,
            mode: miopenBatchNormMode_t::Type,
            alpha: *mut c_void,
            beta: *mut c_void,
            x_desc: miopenTensorDescriptor_t,
            x: *const c_void,
            y_desc: miopenTensorDescriptor_t,
            y: *mut c_void,
            scale_desc: miopenTensorDescriptor_t,
            bias_desc: miopenTensorDescriptor_t,
            mean_desc: miopenTensorDescriptor_t,
            var_desc: miopenTensorDescriptor_t,
            scale: *mut c_void,
            bias: *mut c_void,
            exp_avg: f64,
            previous_mean: *const c_void,
            previous_var: *const c_void,
            next_mean: *mut c_void,
            next_var: *mut c_void,
            eps: f64,
            saved_mean: *mut c_void,
            saved_inverse_var: *mut c_void,
            $($activation: miopenActivationDescriptor_t,)?
        ) -> Status {
            crate::entry::call(stringify!($name), || unsafe {
                forward_training(
                    h, mode, alpha, beta, x_desc, x, y_desc, y,
                    [scale_desc, bias_desc, mean_desc, var_desc], scale, bias, exp_avg,
                    [addr(previous_mean), addr(previous_var), addr(next_mean), addr(next_var)],
                    eps, saved_mean, saved_inverse_var, bn_activation!($($activation)?), true,
                )
            })
        }
    };
}

inference_inv_variance!(miopenBatchNormalizationForwardInferenceInvVariance);
inference_inv_variance!(miopenBatchNormForwardInferenceActivationInvVariance, activation);
training_separate_running_stats!(miopenBatchNormalizationForwardTraining_V3);
training_separate_running_stats!(miopenBatchNormForwardTrainingActivation_V2, activation);
