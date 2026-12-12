//! MIOpen's batch normalization (spatial and per-activation, 3 to 5 dimensions, any layout) on cuDNN's: both keep
//! an unbiased running variance and save the mean and 1 / sqrt(variance + epsilon). The kernels of `ops_bn.cu` run
//! what cuDNN refuses (and double data with float parameters, as `miopenDeriveBNTensorDescriptor` gives). The
//! `*Activation` variants compose batch normalization with an activation.

use crate::activation::{Activation, activation, activation_backward, activation_forward};
use crate::cudnn::{self, CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{BAD_PARM, R, Status, check, status};
use crate::handle::{Handle, handle};
use crate::kernels::{TensorInfo, launch, linear, suffix};
use crate::ops::{BN, addr, desc, factor};
use crate::tensor::{TensorDesc, tensor, tensor_mut};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenBatchNormMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::Shape;

cudnn_fns! {
    pub struct Fns {
        fn cudnnBatchNormalizationForwardTraining(h: cudnn::Handle, mode: u32, alpha: *const c_void,
            beta: *const c_void, xd: Desc, x: *const c_void, yd: Desc, y: *mut c_void, pd: Desc,
            scale: *const c_void, bias: *const c_void, factor: f64, rmean: *mut c_void, rvar: *mut c_void,
            eps: f64, smean: *mut c_void, sinv: *mut c_void) -> CudnnStatus;
        fn cudnnBatchNormalizationForwardInference(h: cudnn::Handle, mode: u32, alpha: *const c_void,
            beta: *const c_void, xd: Desc, x: *const c_void, yd: Desc, y: *mut c_void, pd: Desc,
            scale: *const c_void, bias: *const c_void, mean: *const c_void, var: *const c_void, eps: f64)
            -> CudnnStatus;
        fn cudnnBatchNormalizationBackward(h: cudnn::Handle, mode: u32, ad: *const c_void, bd: *const c_void,
            ap: *const c_void, bp: *const c_void, xd: Desc, x: *const c_void, dyd: Desc, dy: *const c_void,
            dxd: Desc, dx: *mut c_void, pd: Desc, scale: *const c_void, dscale: *mut c_void, dbias: *mut c_void,
            eps: f64, smean: *const c_void, sinv: *const c_void) -> CudnnStatus;
    }
}

/// `struct Bn` of `ops_bn.cu`.
#[repr(C)]
#[derive(Clone, Copy)]
struct BnShape {
    n: i64,
    c: i64,
    s: i64,
    spatial: i32,
}

/// A batch normalization's input, output and parameters (scale and bias, and the statistics, described by
/// `param`); device addresses as `u64`.
#[derive(Clone, Copy)]
pub struct BnForward<'a> {
    pub mode: u32,
    pub x: &'a TensorDesc,
    pub xp: u64,
    pub y: &'a TensorDesc,
    pub yp: u64,
    pub param: &'a TensorDesc,
    pub scale: u64,
    pub bias: u64,
    pub eps: f64,
}

/// A batch normalization's backward: `x`, `dy` and `dx`, the scale and the gradients of scale and bias (described by
/// `param`), the saved statistics (0 for none: recomputed), and the blending factors of the data gradient and the
/// parameter gradients.
#[derive(Clone, Copy)]
pub struct BnBackward<'a> {
    pub mode: u32,
    pub x: &'a TensorDesc,
    pub xp: u64,
    pub dy: &'a TensorDesc,
    pub dyp: u64,
    pub dx: &'a TensorDesc,
    pub dxp: u64,
    pub param: &'a TensorDesc,
    pub scale: u64,
    pub dscale: u64,
    pub dbias: u64,
    pub eps: f64,
    pub saved_mean: u64,
    pub saved_inv_var: u64,
    pub alpha_data: f32,
    pub beta_data: f32,
    pub alpha_param: f32,
    pub beta_param: f32,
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

fn check_tensors(mode: u32, x: &TensorDesc, y: &TensorDesc, param: &TensorDesc) -> R {
    check(mode <= miopenBNSpatial, "batch norm mode")?;
    check((3..=5).contains(&x.lens.len()), "batch norm: 3 to 5 dimensions")?;
    check(x.lens == y.lens && x.dtype == y.dtype, "batch norm: x and y differ")?;
    let want: usize = param_lens(x, mode).iter().product();
    check(param.elements() == want, "batch norm: parameter tensor")?;
    check(
        param.dtype == miopenFloat || (param.dtype == miopenDouble && x.dtype == miopenDouble),
        "batch norm: parameters must be float (or double for double data)",
    )
}

/// Whether cuDNN's batch normalization takes these types (parameters float for half, bfloat16 and float data,
/// double for double).
fn cudnn_types(x: &TensorDesc, param: &TensorDesc) -> bool {
    (x.dtype == miopenDouble) == (param.dtype == miopenDouble)
}

/// A cuDNN descriptor of the parameters: packed, with x's dimensions.
fn param_desc(x: &TensorDesc, mode: u32, param: &TensorDesc) -> R<cudnn::Tensor> {
    let mut lens = param_lens(x, mode);
    lens.resize(lens.len().max(4), 1);
    let strides = crate::tensor::packed_strides(&lens, 1);
    cudnn::Tensor::with(&lens, &strides, cudnn::data_type(param.dtype)?)
}

/// Whether to fall back from cuDNN's result to the kernels.
fn refused(r: R) -> bool {
    matches!(r, Err(miopenStatusUnsupportedOp | miopenStatusBadParm))
}

fn shape(x: &TensorDesc, mode: u32) -> BnShape {
    BnShape {
        n: x.lens[0] as i64,
        c: x.lens[1] as i64,
        s: x.lens[2..].iter().product::<usize>() as i64,
        spatial: i32::from(mode == miopenBNSpatial),
    }
}

/// Training: `y` from the batch statistics; the running mean and variance (`rmean`, `rvar`, 0 for none) updated by
/// `factor`, the batch mean and 1 / sqrt(variance + eps) saved (`smean`, `sinv`, 0 for none).
pub fn bn_forward_training(
    h: &mut Handle,
    b: &BnForward,
    factor: f64,
    rmean: u64,
    rvar: u64,
    smean: u64,
    sinv: u64,
) -> R {
    check_tensors(b.mode, b.x, b.y, b.param)?;
    check(b.xp != 0 && b.yp != 0 && b.scale != 0 && b.bias != 0, "batch norm: null data")?;
    check((rmean == 0) == (rvar == 0) && (smean == 0) == (sinv == 0), "batch norm: half the statistics")?;
    if cudnn_types(b.x, b.param) {
        let f = Fns::get()?;
        let (xd, yd, pd) = (desc(b.x)?, desc(b.y)?, param_desc(b.x, b.mode, b.param)?);
        let dt = cudnn::data_type(b.x.dtype)?;
        let (one, zero) = (cudnn::Scale::new(1.0, dt), cudnn::Scale::new(0.0, dt));
        let ch = h.cudnn()?;
        let r = call!(f.cudnnBatchNormalizationForwardTraining(
            ch,
            b.mode,
            one.ptr(),
            zero.ptr(),
            xd.0,
            b.xp as _,
            yd.0,
            b.yp as _,
            pd.0,
            b.scale as _,
            b.bias as _,
            factor,
            rmean as _,
            rvar as _,
            b.eps,
            smean as _,
            sinv as _
        ));
        if !refused(r) || b.param.dtype != miopenFloat {
            return r;
        }
    }
    let s = shape(b.x, b.mode);
    let (xi, yi) = (TensorInfo::of(b.x)?, TensorInfo::of(b.y)?);
    let features = if s.spatial != 0 { s.c } else { s.c * s.s } as u32;
    let name = format!("bn_train{}", suffix(b.x.dtype)?);
    let (scale, bias, eps) = (b.scale, b.bias, b.eps);
    // SAFETY: the tensors' device memory; the parameters hold a float per feature.
    unsafe {
        launch(
            &BN,
            h,
            &name,
            Shape { grid: (features, 1, 1), block: (256, 1, 1), shared: 0 },
            &zlocm_kernels::args![s, xi, b.xp, yi, b.yp, scale, bias, factor, rmean, rvar, eps, smean, sinv],
        )
    }
}

/// Inference with the estimated mean and variance; with neither (0), from the batch's statistics.
pub fn bn_inference(h: &mut Handle, b: &BnForward, mean: u64, var: u64) -> R {
    if mean == 0 || var == 0 {
        return bn_forward_training(h, b, 0.0, 0, 0, 0, 0);
    }
    check_tensors(b.mode, b.x, b.y, b.param)?;
    check(b.xp != 0 && b.yp != 0 && b.scale != 0 && b.bias != 0, "batch norm: null data")?;
    if cudnn_types(b.x, b.param) {
        let f = Fns::get()?;
        let (xd, yd, pd) = (desc(b.x)?, desc(b.y)?, param_desc(b.x, b.mode, b.param)?);
        let dt = cudnn::data_type(b.x.dtype)?;
        let (one, zero) = (cudnn::Scale::new(1.0, dt), cudnn::Scale::new(0.0, dt));
        let ch = h.cudnn()?;
        let r = call!(f.cudnnBatchNormalizationForwardInference(
            ch,
            b.mode,
            one.ptr(),
            zero.ptr(),
            xd.0,
            b.xp as _,
            yd.0,
            b.yp as _,
            pd.0,
            b.scale as _,
            b.bias as _,
            mean as _,
            var as _,
            b.eps
        ));
        if !refused(r) || b.param.dtype != miopenFloat {
            return r;
        }
    }
    infer_kernel(h, b, mean, var, false)
}

/// `bn_inference` by `ops_bn.cu` (float parameters); `var` holds the saved 1 / sqrt(variance + eps) when `is_inv`.
fn infer_kernel(h: &Handle, b: &BnForward, mean: u64, var: u64, is_inv: bool) -> R {
    let s = shape(b.x, b.mode);
    let (xi, yi) = (TensorInfo::of(b.x)?, TensorInfo::of(b.y)?);
    let name = format!("bn_infer{}", suffix(b.x.dtype)?);
    let (scale, bias, eps, is_inv) = (b.scale, b.bias, b.eps, i32::from(is_inv));
    // SAFETY: as `bn_forward_training`.
    unsafe {
        launch(
            &BN,
            h,
            &name,
            linear(xi.numel()),
            &zlocm_kernels::args![s, xi, b.xp, yi, b.yp, scale, bias, mean, var, eps, is_inv],
        )
    }
}

/// The gradients of x, scale and bias.
pub fn bn_backward(h: &mut Handle, b: &BnBackward) -> R {
    check_tensors(b.mode, b.x, b.dx, b.param)?;
    check(b.dy.lens == b.x.lens && b.dy.dtype == b.x.dtype, "batch norm: dy and x differ")?;
    check(b.xp != 0 && b.dyp != 0 && b.dxp != 0 && b.scale != 0, "batch norm: null data")?;
    check(b.dscale != 0 && b.dbias != 0, "batch norm: null parameter gradients")?;
    check((b.saved_mean == 0) == (b.saved_inv_var == 0), "batch norm: half the saved statistics")?;
    if cudnn_types(b.x, b.param) {
        let f = Fns::get()?;
        let (xd, dyd, dxd) = (desc(b.x)?, desc(b.dy)?, desc(b.dx)?);
        let pd = param_desc(b.x, b.mode, b.param)?;
        let dt = cudnn::data_type(b.x.dtype)?;
        let ad = cudnn::Scale::new(f64::from(b.alpha_data), dt);
        let bd = cudnn::Scale::new(f64::from(b.beta_data), dt);
        let ap = cudnn::Scale::new(f64::from(b.alpha_param), dt);
        let bp = cudnn::Scale::new(f64::from(b.beta_param), dt);
        let ch = h.cudnn()?;
        let r = call!(f.cudnnBatchNormalizationBackward(
            ch,
            b.mode,
            ad.ptr(),
            bd.ptr(),
            ap.ptr(),
            bp.ptr(),
            xd.0,
            b.xp as _,
            dyd.0,
            b.dyp as _,
            dxd.0,
            b.dxp as _,
            pd.0,
            b.scale as _,
            b.dscale as _,
            b.dbias as _,
            b.eps,
            b.saved_mean as _,
            b.saved_inv_var as _
        ));
        if !refused(r) || b.param.dtype != miopenFloat {
            return r;
        }
    }
    let s = shape(b.x, b.mode);
    let (xi, dyi, dxi) = (TensorInfo::of(b.x)?, TensorInfo::of(b.dy)?, TensorInfo::of(b.dx)?);
    let features = if s.spatial != 0 { s.c } else { s.c * s.s } as u32;
    let name = format!("bn_bwd{}", suffix(b.x.dtype)?);
    let (scale, dscale, dbias, smean, sinv, eps) = (b.scale, b.dscale, b.dbias, b.saved_mean, b.saved_inv_var, b.eps);
    let (ad, bd, ap, bp) = (b.alpha_data, b.beta_data, b.alpha_param, b.beta_param);
    // SAFETY: as `bn_forward_training`.
    unsafe {
        launch(
            &BN,
            h,
            &name,
            Shape { grid: (features, 1, 1), block: (256, 1, 1), shared: 0 },
            &zlocm_kernels::args![
                s, xi, b.xp, dyi, b.dyp, dxi, b.dxp, scale, dscale, dbias, smean, sinv, eps, ad, bd, ap, bp
            ],
        )
    }
}

/// The backward of batch normalization followed by `act`: the normalized `z` recomputed (with the saved statistics,
/// or the batch's), the activation's gradient taken to dz, then `bn_backward` of dz.
pub fn bn_backward_activation(h: &mut Handle, b: &BnBackward, bias: u64, act: &Activation) -> R {
    check(bias != 0, "batch norm: null bias")?;
    let x = b.x;
    let packed = TensorDesc::packed(x.dtype, &x.lens)?;
    let bytes = packed.bytes();
    let (z, ya, dz) = (h.scratch(bytes)?, h.scratch(bytes)?, h.scratch(bytes)?);
    let fwd = BnForward {
        mode: b.mode,
        x,
        xp: b.xp,
        y: &packed,
        yp: z.ptr,
        param: b.param,
        scale: b.scale,
        bias,
        eps: b.eps,
    };
    let stats;
    let (smean, sinv) = if b.saved_mean != 0 && b.param.dtype == miopenFloat {
        check_tensors(b.mode, x, &packed, b.param)?;
        infer_kernel(h, &fwd, b.saved_mean, b.saved_inv_var, true)?;
        (b.saved_mean, b.saved_inv_var)
    } else {
        let n = b.param.elements() * b.param.type_size();
        stats = (h.scratch(n)?, h.scratch(n)?);
        bn_forward_training(h, &fwd, 0.0, 0, 0, stats.0.ptr, stats.1.ptr)?;
        (stats.0.ptr, stats.1.ptr)
    };
    activation_forward(h, act, 1.0, &packed, z.ptr, 0.0, &packed, ya.ptr)?;
    activation_backward(h, act, 1.0, &packed, ya.ptr, b.dy, b.dyp, &packed, z.ptr, 0.0, &packed, dz.ptr)?;
    bn_backward(h, &BnBackward { dy: &packed, dyp: dz.ptr, saved_mean: smean, saved_inv_var: sinv, ..*b })
}

/// MIOpen's check that the forward scaling factors are 1 and 0.
fn unit(alpha: *const c_void, beta: *const c_void) -> R {
    check(factor(alpha, 1.0) == 1.0 && factor(beta, 0.0) == 0.0, "batch norm: only alpha 1 and beta 0")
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
    param_desc: miopenTensorDescriptor_t,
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
    status((|| {
        let h = handle(h)?;
        unit(alpha, beta)?;
        let (xd, yd, pd) = (tensor(x_desc)?, tensor(y_desc)?, tensor(param_desc)?);
        let act = if act.is_null() { None } else { Some(activation(act)?) };
        let b = BnForward {
            mode,
            x: xd,
            xp: addr(x),
            y: yd,
            yp: addr(y),
            param: pd,
            scale: addr(scale),
            bias: addr(bias),
            eps,
        };
        h.timed(|h| {
            bn_forward_training(h, &b, exp_avg, addr(rmean), addr(rvar), addr(smean), addr(sinv))?;
            match act {
                Some(a) => activation_forward(h, a, 1.0, yd, addr(y), 0.0, yd, addr(y)),
                None => Ok(()),
            }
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
    param_desc: miopenTensorDescriptor_t,
    scale: *mut c_void,
    bias: *mut c_void,
    mean: *mut c_void,
    var: *mut c_void,
    eps: f64,
    act: miopenActivationDescriptor_t,
) -> Status {
    status((|| {
        let h = handle(h)?;
        unit(alpha, beta)?;
        let (xd, yd, pd) = (tensor(x_desc)?, tensor(y_desc)?, tensor(param_desc)?);
        let act = if act.is_null() { None } else { Some(activation(act)?) };
        let b = BnForward {
            mode,
            x: xd,
            xp: addr(x),
            y: yd,
            yp: addr(y),
            param: pd,
            scale: addr(scale),
            bias: addr(bias),
            eps,
        };
        h.timed(|h| {
            bn_inference(h, &b, addr(mean), addr(var))?;
            match act {
                Some(a) => activation_forward(h, a, 1.0, yd, addr(y), 0.0, yd, addr(y)),
                None => Ok(()),
            }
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
    param_desc: miopenTensorDescriptor_t,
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
        let h = handle(h)?;
        let (xd, dyd, dxd, pd) = (tensor(x_desc)?, tensor(dy_desc)?, tensor(dx_desc)?, tensor(param_desc)?);
        let act = if act.is_null() { None } else { Some(activation(act)?) };
        let b = BnBackward {
            mode,
            x: xd,
            xp: addr(x),
            dy: dyd,
            dyp: addr(dy),
            dx: dxd,
            dxp: addr(dx),
            param: pd,
            scale: addr(scale),
            dscale: addr(dscale),
            dbias: addr(dbias),
            eps,
            saved_mean: addr(smean),
            saved_inv_var: addr(sinv),
            alpha_data: factor(alphas[0], 1.0),
            beta_data: factor(alphas[1], 0.0),
            alpha_param: factor(alphas[2], 1.0),
            beta_param: factor(alphas[3], 0.0),
        };
        h.timed(|h| match act {
            Some(a) => bn_backward_activation(h, &b, addr(bias), a),
            None => bn_backward(h, &b),
        })
    })())
}

/// The descriptors of the V2 functions describe the same parameter shape: MIOpen's own checks.
fn same_params(ds: &[miopenTensorDescriptor_t]) -> R {
    let first = tensor(ds[0])?;
    for &d in &ds[1..] {
        check(tensor(d)?.elements() == first.elements(), "batch norm: parameter descriptors differ")?;
    }
    Ok(())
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
            param_desc,
            scale,
            bias,
            exp_avg,
            rmean,
            rvar,
            eps,
            smean,
            sinv,
            std::ptr::null_mut(),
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
        miopenBatchNormForwardTrainingActivation(
            h,
            mode,
            alpha,
            beta,
            x_desc,
            x,
            y_desc,
            y,
            scale_desc,
            bias_desc,
            mean_desc,
            var_desc,
            scale,
            bias,
            exp_avg,
            rmean,
            rvar,
            eps,
            smean,
            sinv,
            std::ptr::null_mut(),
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
    if let Err(e) = same_params(&[scale_desc, bias_desc, mean_desc, var_desc]) {
        return e;
    }
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        forward_training(
            h, mode, alpha, beta, x_desc, x, y_desc, y, scale_desc, scale, bias, exp_avg, rmean, rvar, eps, smean,
            sinv, act,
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
            param_desc,
            scale,
            bias,
            mean,
            var,
            eps,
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
        miopenBatchNormForwardInferenceActivation(
            h,
            mode,
            alpha,
            beta,
            x_desc,
            x,
            y_desc,
            y,
            scale_desc,
            bias_desc,
            mean_desc,
            var_desc,
            scale,
            bias,
            mean,
            var,
            eps,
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
    if let Err(e) = same_params(&[scale_desc, bias_desc, mean_desc, var_desc]) {
        return e;
    }
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        forward_inference(h, mode, alpha, beta, x_desc, x, y_desc, y, scale_desc, scale, bias, mean, var, eps, act)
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
            param_desc,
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
    if let Err(e) = same_params(&[scale_desc, bias_desc, mean_desc, var_desc]) {
        return e;
    }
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
            scale_desc,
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
    if let Err(e) = same_params(&[scale_desc, bias_desc, mean_desc, var_desc]) {
        return e;
    }
    if act.is_null() {
        return BAD_PARM;
    }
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
            scale_desc,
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
