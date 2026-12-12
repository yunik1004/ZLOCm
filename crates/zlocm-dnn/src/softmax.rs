//! MIOpen's softmax, forward and backward, on cuDNN's (the algorithms FAST, ACCURATE and LOG and the modes INSTANCE
//! and CHANNEL have the same values in both), and the softmax descriptors of the problem API.

use crate::cudnn::{self, CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::object::{self, Kind};
use crate::ops::{addr, desc, factor, scale};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenSoftmaxAlgorithm_t::*;
use zlocm_dnn_sys::miopenSoftmaxMode_t::*;
use zlocm_dnn_sys::*;

cudnn_fns! {
    pub struct Fns {
        fn cudnnSoftmaxForward(h: cudnn::Handle, algo: u32, mode: u32, alpha: *const c_void, xd: Desc,
            x: *const c_void, beta: *const c_void, yd: Desc, y: *mut c_void) -> CudnnStatus;
        fn cudnnSoftmaxBackward(h: cudnn::Handle, algo: u32, mode: u32, alpha: *const c_void, yd: Desc,
            y: *const c_void, dyd: Desc, dy: *const c_void, beta: *const c_void, dxd: Desc, dx: *mut c_void)
            -> CudnnStatus;
    }
}

/// A MIOpen softmax descriptor: the scaling factors, algorithm and mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Softmax {
    pub alpha: f32,
    pub beta: f32,
    pub algorithm: u32,
    pub mode: u32,
}

impl Kind for Softmax {
    const TAG: u64 = 0x7a6c_6f63_6d73_6d78;
}

impl Default for Softmax {
    fn default() -> Self {
        Self { alpha: 1.0, beta: 0.0, algorithm: MIOPEN_SOFTMAX_ACCURATE, mode: MIOPEN_SOFTMAX_MODE_CHANNEL }
    }
}

/// The softmax descriptor `d`.
pub fn softmax<'a>(d: miopenSoftmaxDescriptor_t) -> R<&'a Softmax> {
    object::get::<Softmax, _>(d)
}

fn check_modes(algorithm: u32, mode: u32) -> R {
    check(algorithm <= MIOPEN_SOFTMAX_LOG && mode <= MIOPEN_SOFTMAX_MODE_CHANNEL, "softmax algorithm or mode")
}

/// `y = alpha * softmax(x) + beta * y` (log-softmax for `MIOPEN_SOFTMAX_LOG`) over C (CHANNEL) or C and the spatial
/// dimensions (INSTANCE) of N, C, ... tensors.
#[allow(clippy::too_many_arguments)]
pub fn softmax_forward(
    h: &mut Handle,
    alpha: f32,
    x: &TensorDesc,
    xp: u64,
    beta: f32,
    y: &TensorDesc,
    yp: u64,
    algorithm: u32,
    mode: u32,
) -> R {
    check_modes(algorithm, mode)?;
    check(x.lens == y.lens, "softmax: x and y differ")?;
    let f = Fns::get()?;
    let (xd, yd) = (desc(x)?, desc(y)?);
    let (al, be) = (scale(alpha, x.dtype), scale(beta, x.dtype));
    let ch = h.cudnn()?;
    call!(f.cudnnSoftmaxForward(ch, algorithm, mode, al.ptr(), xd.0, xp as _, be.ptr(), yd.0, yp as _))
}

/// The gradient of `softmax_forward`, from its output `y` and the gradient `dy`.
#[allow(clippy::too_many_arguments)]
pub fn softmax_backward(
    h: &mut Handle,
    alpha: f32,
    y: &TensorDesc,
    yp: u64,
    dy: &TensorDesc,
    dyp: u64,
    beta: f32,
    dx: &TensorDesc,
    dxp: u64,
    algorithm: u32,
    mode: u32,
) -> R {
    check_modes(algorithm, mode)?;
    check(y.lens == dy.lens && y.lens == dx.lens, "softmax: shapes differ")?;
    let f = Fns::get()?;
    let (yd, dyd, dxd) = (desc(y)?, desc(dy)?, desc(dx)?);
    let (al, be) = (scale(alpha, y.dtype), scale(beta, y.dtype));
    let ch = h.cudnn()?;
    call!(f.cudnnSoftmaxBackward(
        ch,
        algorithm,
        mode,
        al.ptr(),
        yd.0,
        yp as _,
        dyd.0,
        dyp as _,
        be.ptr(),
        dxd.0,
        dxp as _
    ))
}

#[allow(clippy::too_many_arguments)]
unsafe fn forward(
    h: miopenHandle_t,
    alpha: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    beta: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    algorithm: u32,
    mode: u32,
) -> Status {
    status((|| {
        let (h, xd, yd) = (handle(h)?, tensor(x_desc)?, tensor(y_desc)?);
        check(!x.is_null() && !y.is_null(), "null data")?;
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        h.timed(|h| softmax_forward(h, al, xd, addr(x), be, yd, addr(y), algorithm, mode))
    })())
}

#[allow(clippy::too_many_arguments)]
unsafe fn backward(
    h: miopenHandle_t,
    alpha: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *const c_void,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    beta: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    algorithm: u32,
    mode: u32,
) -> Status {
    status((|| {
        let (h, yd, dyd, dxd) = (handle(h)?, tensor(y_desc)?, tensor(dy_desc)?, tensor(dx_desc)?);
        check(!y.is_null() && !dy.is_null() && !dx.is_null(), "null data")?;
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        h.timed(|h| softmax_backward(h, al, yd, addr(y), dyd, addr(dy), be, dxd, addr(dx), algorithm, mode))
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSoftmaxForward(
    h: miopenHandle_t,
    alpha: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    beta: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe { forward(h, alpha, x_desc, x, beta, y_desc, y, MIOPEN_SOFTMAX_ACCURATE, MIOPEN_SOFTMAX_MODE_CHANNEL) }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSoftmaxForward_V2(
    h: miopenHandle_t,
    alpha: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    beta: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    algorithm: miopenSoftmaxAlgorithm_t::Type,
    mode: miopenSoftmaxMode_t::Type,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe { forward(h, alpha, x_desc, x, beta, y_desc, y, algorithm, mode) }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSoftmaxBackward(
    h: miopenHandle_t,
    alpha: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *const c_void,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    beta: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        backward(
            h,
            alpha,
            y_desc,
            y,
            dy_desc,
            dy,
            beta,
            dx_desc,
            dx,
            MIOPEN_SOFTMAX_ACCURATE,
            MIOPEN_SOFTMAX_MODE_CHANNEL,
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSoftmaxBackward_V2(
    h: miopenHandle_t,
    alpha: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *const c_void,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    beta: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    algorithm: miopenSoftmaxAlgorithm_t::Type,
    mode: miopenSoftmaxMode_t::Type,
) -> Status {
    // SAFETY: the caller's arguments, passed on.
    unsafe { backward(h, alpha, y_desc, y, dy_desc, dy, beta, dx_desc, dx, algorithm, mode) }
}

pub fn miopenCreateSoftmaxDescriptor(d: Option<&mut miopenSoftmaxDescriptor_t>) -> Status {
    status(object::create(d, Softmax::default()))
}

pub unsafe fn miopenSetSoftmaxDescriptor(
    d: miopenSoftmaxDescriptor_t,
    alpha: f32,
    beta: f32,
    algorithm: miopenSoftmaxAlgorithm_t::Type,
    mode: miopenSoftmaxMode_t::Type,
) -> Status {
    status((|| {
        check_modes(algorithm, mode)?;
        *object::get_mut::<Softmax, _>(d)? = Softmax { alpha, beta, algorithm, mode };
        Ok(())
    })())
}

pub unsafe fn miopenGetSoftmaxDescriptor(
    d: miopenSoftmaxDescriptor_t,
    alpha: Option<&mut f32>,
    beta: Option<&mut f32>,
    algorithm: Option<&mut miopenSoftmaxAlgorithm_t::Type>,
    mode: Option<&mut miopenSoftmaxMode_t::Type>,
) -> Status {
    status((|| {
        let s = softmax(d)?;
        *deref(alpha)? = s.alpha;
        *deref(beta)? = s.beta;
        *deref(algorithm)? = s.algorithm;
        *deref(mode)? = s.mode;
        Ok(())
    })())
}
