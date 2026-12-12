//! MIOpen activations: `y = alpha * f(x) + beta * y` and its gradient for MIOpen's eleven modes with their
//! parameters (MIOpenNeuron.cl's formulas). cuDNN runs logistic, ReLU, clipped ReLU, ELU and tanh with unit
//! parameters; the kernels of `ops_activ.cu` run the rest, and whatever cuDNN refuses.

use crate::cudnn::{CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::{TensorInfo, launch, linear, suffix};
use crate::object::{self, Kind};
use crate::ops::{ACTIV, addr, desc, factor, scale};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenActivationMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::miopenHalf;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;

cudnn_fns! {
    pub struct Fns {
        fn cudnnCreateActivationDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnSetActivationDescriptor(d: Desc, mode: u32, nan: u32, coef: f64) -> CudnnStatus;
        fn cudnnDestroyActivationDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnActivationForward(h: crate::cudnn::Handle, d: Desc, alpha: *const c_void, xd: Desc, x: *const c_void,
            beta: *const c_void, yd: Desc, y: *mut c_void) -> CudnnStatus;
        fn cudnnActivationBackward(h: crate::cudnn::Handle, d: Desc, alpha: *const c_void, yd: Desc,
            y: *const c_void, dyd: Desc, dy: *const c_void, xd: Desc, x: *const c_void, beta: *const c_void,
            dxd: Desc, dx: *mut c_void) -> CudnnStatus;
    }
}

/// A MIOpen activation descriptor: the mode and its alpha, beta and gamma.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Activation {
    pub mode: u32,
    pub alpha: f64,
    pub beta: f64,
    pub gamma: f64,
}

impl Kind for Activation {
    const TAG: u64 = 0x7a6c_6f63_6d61_6374;
}

impl Default for Activation {
    fn default() -> Self {
        Self { mode: miopenActivationPASTHRU, alpha: 0.0, beta: 0.0, gamma: 0.0 }
    }
}

/// The activation descriptor `d`.
pub fn activation<'a>(d: miopenActivationDescriptor_t) -> R<&'a Activation> {
    object::get::<Activation, _>(d)
}

/// A cuDNN activation descriptor, destroyed on drop.
struct CudnnActivation(Desc);

impl Drop for CudnnActivation {
    fn drop(&mut self) {
        if let Ok(f) = Fns::get() {
            // SAFETY: a descriptor this value owns.
            unsafe { (f.cudnnDestroyActivationDescriptor)(self.0) };
        }
    }
}

impl Activation {
    /// cuDNN's mode and coefficient for this activation, when cuDNN computes it with MIOpen's formula.
    fn cudnn_mode(&self) -> Option<(u32, f64)> {
        match self.mode {
            miopenActivationLOGISTIC => Some((0, 0.0)),
            miopenActivationRELU => Some((1, 0.0)),
            miopenActivationTANH if self.alpha == 1.0 && self.beta == 1.0 => Some((2, 0.0)),
            miopenActivationCLIPPEDRELU => Some((3, self.alpha)),
            miopenActivationELU => Some((4, self.alpha)),
            _ => None,
        }
    }

    fn cudnn(&self) -> R<Option<(&'static Fns, CudnnActivation)>> {
        let Some((mode, coef)) = self.cudnn_mode() else { return Ok(None) };
        let f = Fns::get()?;
        let mut d = std::ptr::null_mut();
        call!(f.cudnnCreateActivationDescriptor(&mut d))?;
        let a = CudnnActivation(d);
        call!(f.cudnnSetActivationDescriptor(d, mode, 0, coef))?;
        Ok(Some((f, a)))
    }

    /// The parameters the kernels take: alpha, beta, gamma and the threshold of the power mode.
    fn params(&self, t: u32) -> (f64, f64, f64, f64) {
        let eps = if t == miopenHalf { 1e-4 } else { 1e-6 };
        (self.alpha, self.beta, self.gamma, eps)
    }
}

/// `y = alpha * f(x) + beta * y` over `x` and `y` of the same lengths, any strides.
#[allow(clippy::too_many_arguments)]
pub fn activation_forward(
    h: &mut Handle,
    a: &Activation,
    alpha: f32,
    x: &TensorDesc,
    xp: u64,
    beta: f32,
    y: &TensorDesc,
    yp: u64,
) -> R {
    check(x.lens == y.lens && x.dtype == y.dtype, "activation: x and y differ")?;
    if let Some((f, d)) = a.cudnn()? {
        let (xd, yd) = (desc(x)?, desc(y)?);
        let (al, be) = (scale(alpha, x.dtype), scale(beta, x.dtype));
        let ch = h.cudnn()?;
        let r = call!(f.cudnnActivationForward(ch, d.0, al.ptr(), xd.0, xp as _, be.ptr(), yd.0, yp as _));
        if r != Err(miopenStatusUnsupportedOp) {
            return r;
        }
    }
    let (pa, pb, pg, eps) = a.params(x.dtype);
    let (xi, yi) = (TensorInfo::of(x)?, TensorInfo::of(y)?);
    let (mode, alpha, beta) = (a.mode as c_int, f64::from(alpha), f64::from(beta));
    let name = format!("activ_fwd{}", suffix(x.dtype)?);
    // SAFETY: `xp` and `yp` are the tensors' device memory.
    unsafe {
        launch(
            &ACTIV,
            h,
            &name,
            linear(yi.numel()),
            &zlocm_kernels::args![xi, xp, yi, yp, mode, pa, pb, pg, eps, alpha, beta],
        )
    }
}

/// `dx = alpha * f'(x, y) dy + beta * dx`; `y` and `x` may be null (0) where the mode does not read them.
#[allow(clippy::too_many_arguments)]
pub fn activation_backward(
    h: &mut Handle,
    a: &Activation,
    alpha: f32,
    y: &TensorDesc,
    yp: u64,
    dy: &TensorDesc,
    dyp: u64,
    x: &TensorDesc,
    xp: u64,
    beta: f32,
    dx: &TensorDesc,
    dxp: u64,
) -> R {
    check(dy.lens == dx.lens && dy.dtype == dx.dtype, "activation: dy and dx differ")?;
    if xp != 0
        && yp != 0
        && let Some((f, d)) = a.cudnn()?
    {
        let (yd, dyd, xd, dxd) = (desc(y)?, desc(dy)?, desc(x)?, desc(dx)?);
        let (al, be) = (scale(alpha, dx.dtype), scale(beta, dx.dtype));
        let ch = h.cudnn()?;
        let r = call!(f.cudnnActivationBackward(
            ch,
            d.0,
            al.ptr(),
            yd.0,
            yp as _,
            dyd.0,
            dyp as _,
            xd.0,
            xp as _,
            be.ptr(),
            dxd.0,
            dxp as _
        ));
        if r != Err(miopenStatusUnsupportedOp) {
            return r;
        }
    }
    let (pa, pb, pg, eps) = a.params(dx.dtype);
    let (yi, dyi, xi, dxi) = (TensorInfo::of(y)?, TensorInfo::of(dy)?, TensorInfo::of(x)?, TensorInfo::of(dx)?);
    let (mode, alpha, beta) = (a.mode as c_int, f64::from(alpha), f64::from(beta));
    let name = format!("activ_bwd{}", suffix(dx.dtype)?);
    // SAFETY: the pointers are the tensors' device memory (or null where the mode reads nothing).
    unsafe {
        launch(
            &ACTIV,
            h,
            &name,
            linear(dxi.numel()),
            &zlocm_kernels::args![yi, yp, dyi, dyp, xi, xp, dxi, dxp, mode, pa, pb, pg, eps, alpha, beta],
        )
    }
}

pub fn miopenCreateActivationDescriptor(d: Option<&mut miopenActivationDescriptor_t>) -> Status {
    status(object::create(d, Activation::default()))
}

pub unsafe fn miopenDestroyActivationDescriptor(d: miopenActivationDescriptor_t) -> Status {
    status(object::destroy::<Activation, _>(d))
}

pub unsafe fn miopenSetActivationDescriptor(
    d: miopenActivationDescriptor_t,
    mode: miopenActivationMode_t::Type,
    alpha: f64,
    beta: f64,
    gamma: f64,
) -> Status {
    status((|| {
        check(mode <= miopenActivationCLAMP, "activation mode")?;
        *object::get_mut::<Activation, _>(d)? = Activation { mode, alpha, beta, gamma };
        Ok(())
    })())
}

pub unsafe fn miopenGetActivationDescriptor(
    d: miopenActivationDescriptor_t,
    mode: Option<&mut miopenActivationMode_t::Type>,
    alpha: Option<&mut f64>,
    beta: Option<&mut f64>,
    gamma: Option<&mut f64>,
) -> Status {
    status((|| {
        let a = activation(d)?;
        *deref(mode)? = a.mode;
        *deref(alpha)? = a.alpha;
        *deref(beta)? = a.beta;
        *deref(gamma)? = a.gamma;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenActivationForward(
    h: miopenHandle_t,
    d: miopenActivationDescriptor_t,
    alpha: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    beta: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
) -> Status {
    status((|| {
        let (h, a, xd, yd) = (handle(h)?, activation(d)?, tensor(x_desc)?, tensor(y_desc)?);
        check(!x.is_null() && !y.is_null(), "null data")?;
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        h.timed(|h| activation_forward(h, a, al, xd, addr(x), be, yd, addr(y)))
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenActivationBackward(
    h: miopenHandle_t,
    d: miopenActivationDescriptor_t,
    alpha: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *const c_void,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    beta: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
) -> Status {
    status((|| {
        let (h, a) = (handle(h)?, activation(d)?);
        let (yd, dyd, xd, dxd) = (tensor(y_desc)?, tensor(dy_desc)?, tensor(x_desc)?, tensor(dx_desc)?);
        check(!dy.is_null() && !dx.is_null(), "null data")?;
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        h.timed(|h| activation_backward(h, a, al, yd, addr(y), dyd, addr(dy), xd, addr(x), be, dxd, addr(dx)))
    })())
}
