//! MIOpen's local response normalization over N, C, H, W tensors: `y = x * (K + alpha / area * sum(x^2))^-beta`,
//! the sum over n channels (cross-channel, area n) or an n x n window of the channel (within-channel, area n^2),
//! windows starting (n - 1) / 2 before the element. Cross-channel normalization with the parameters cuDNN takes
//! runs on cuDNN's, the rest on the kernels of `ops_lrn.cu`; the backward recomputes the scale, so the workspace is
//! filled (with the scale, as MIOpen's) but never read.

use crate::cudnn::{self, CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::{TensorInfo, launch, linear, suffix};
use crate::object::{self, Kind};
use crate::ops::{LRN, addr, desc, factor, scale};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_int, c_uint, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenLRNMode_t::*;
use zlocm_dnn_sys::*;

cudnn_fns! {
    pub struct Fns {
        fn cudnnCreateLRNDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnSetLRNDescriptor(d: Desc, n: c_uint, alpha: f64, beta: f64, k: f64) -> CudnnStatus;
        fn cudnnDestroyLRNDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnLRNCrossChannelForward(h: cudnn::Handle, d: Desc, mode: u32, alpha: *const c_void, xd: Desc,
            x: *const c_void, beta: *const c_void, yd: Desc, y: *mut c_void) -> CudnnStatus;
        fn cudnnLRNCrossChannelBackward(h: cudnn::Handle, d: Desc, mode: u32, alpha: *const c_void, yd: Desc,
            y: *const c_void, dyd: Desc, dy: *const c_void, xd: Desc, x: *const c_void, beta: *const c_void,
            dxd: Desc, dx: *mut c_void) -> CudnnStatus;
    }
}

/// A MIOpen LRN descriptor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lrn {
    pub mode: u32,
    pub n: c_uint,
    pub alpha: f64,
    pub beta: f64,
    pub k: f64,
}

impl Kind for Lrn {
    const TAG: u64 = 0x7a6c_6f63_6d6c_726e;
}

/// `struct Lrn` of `ops_lrn.cu`.
#[repr(C)]
#[derive(Clone, Copy)]
struct LrnArgs {
    cross: c_int,
    n: c_int,
    alpha_over_area: f32,
    beta: f32,
    k: f32,
}

struct CudnnLrn(&'static Fns, Desc);

impl Drop for CudnnLrn {
    fn drop(&mut self) {
        // SAFETY: a descriptor this value owns.
        unsafe { (self.0.cudnnDestroyLRNDescriptor)(self.1) };
    }
}

impl Lrn {
    fn args(&self) -> LrnArgs {
        let n = self.n as f64;
        let area = if self.mode == miopenLRNCrossChannel { n } else { n * n };
        LrnArgs {
            cross: c_int::from(self.mode == miopenLRNCrossChannel),
            n: self.n as c_int,
            alpha_over_area: (self.alpha / area) as f32,
            beta: self.beta as f32,
            k: self.k as f32,
        }
    }

    /// cuDNN's descriptor, for cross-channel normalization within cuDNN's limits (n 1 to 16, K at least 1e-5,
    /// beta at least 0.01) of half or float data.
    fn cudnn(&self, t: u32) -> R<Option<CudnnLrn>> {
        let ok = self.mode == miopenLRNCrossChannel
            && (1..=16).contains(&self.n)
            && self.k >= 1e-5
            && self.beta >= 0.01
            && matches!(t, miopenFloat | miopenHalf);
        if !ok {
            return Ok(None);
        }
        let f = Fns::get()?;
        let mut d = std::ptr::null_mut();
        call!(f.cudnnCreateLRNDescriptor(&mut d))?;
        let l = CudnnLrn(f, d);
        call!(f.cudnnSetLRNDescriptor(d, self.n, self.alpha, self.beta, self.k))?;
        Ok(Some(l))
    }
}

fn lrn<'a>(d: miopenLRNDescriptor_t) -> R<&'a Lrn> {
    object::get::<Lrn, _>(d)
}

fn check_shapes(l: &Lrn, x: &TensorDesc, y: &TensorDesc) -> R {
    check(l.n >= 1 && l.k != 0.0, "LRN: n must be positive and K non-zero")?;
    check(x.lens.len() == 4, "LRN: 4 dimensions")?;
    check(x.lens == y.lens && x.dtype == y.dtype, "LRN: x and y differ")
}

/// `y = alpha * lrn(x) + beta * y`; the scale saved in `ws` (a float per element of y) when not 0.
#[allow(clippy::too_many_arguments)]
pub fn lrn_forward(
    h: &mut Handle,
    l: &Lrn,
    alpha: f32,
    x: &TensorDesc,
    xp: u64,
    beta: f32,
    y: &TensorDesc,
    yp: u64,
    ws: u64,
) -> R {
    check_shapes(l, x, y)?;
    let (xi, yi, a) = (TensorInfo::of(x)?, TensorInfo::of(y)?, l.args());
    let (mut alpha, mut beta) = (alpha, beta);
    if let Some(d) = l.cudnn(x.dtype)? {
        let (xd, yd) = (desc(x)?, desc(y)?);
        let (al, be) = (scale(alpha, x.dtype), scale(beta, x.dtype));
        let ch = h.cudnn()?;
        let f = d.0;
        call!(f.cudnnLRNCrossChannelForward(ch, d.1, 0, al.ptr(), xd.0, xp as _, be.ptr(), yd.0, yp as _))?;
        if ws == 0 {
            return Ok(());
        }
        // The kernel then only fills the workspace: y = 0 * lrn(x) + 1 * y keeps cuDNN's result.
        (alpha, beta) = (0.0, 1.0);
    }
    let name = format!("lrn_fwd{}", suffix(x.dtype)?);
    // SAFETY: the tensors' device memory; `ws` holds a float per element when not 0.
    unsafe { launch(&LRN, h, &name, linear(yi.numel()), &zlocm_kernels::args![xi, xp, yi, yp, a, ws, alpha, beta]) }
}

/// `dx = alpha * lrn'(x, y, dy) + beta * dx`.
#[allow(clippy::too_many_arguments)]
pub fn lrn_backward(
    h: &mut Handle,
    l: &Lrn,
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
    check_shapes(l, x, y)?;
    check(dy.lens == x.lens && dx.lens == x.lens, "LRN: gradients differ from x")?;
    if let Some(d) = l.cudnn(x.dtype)? {
        let (yd, dyd, xd, dxd) = (desc(y)?, desc(dy)?, desc(x)?, desc(dx)?);
        let (al, be) = (scale(alpha, x.dtype), scale(beta, x.dtype));
        let ch = h.cudnn()?;
        let f = d.0;
        return call!(f.cudnnLRNCrossChannelBackward(
            ch,
            d.1,
            0,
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
    }
    let (yi, dyi, xi, dxi, a) =
        (TensorInfo::of(y)?, TensorInfo::of(dy)?, TensorInfo::of(x)?, TensorInfo::of(dx)?, l.args());
    let name = format!("lrn_bwd{}", suffix(x.dtype)?);
    // SAFETY: the tensors' device memory.
    unsafe {
        launch(
            &LRN,
            h,
            &name,
            linear(dxi.numel()),
            &zlocm_kernels::args![yi, yp, dyi, dyp, xi, xp, dxi, dxp, a, alpha, beta],
        )
    }
}

pub fn miopenCreateLRNDescriptor(d: Option<&mut miopenLRNDescriptor_t>) -> Status {
    status(object::create(d, Lrn::default()))
}

pub unsafe fn miopenDestroyLRNDescriptor(d: miopenLRNDescriptor_t) -> Status {
    status(object::destroy::<Lrn, _>(d))
}

pub unsafe fn miopenSetLRNDescriptor(
    d: miopenLRNDescriptor_t,
    mode: miopenLRNMode_t::Type,
    n: c_uint,
    alpha: f64,
    beta: f64,
    k: f64,
) -> Status {
    status((|| {
        check(mode <= miopenLRNCrossChannel, "LRN mode")?;
        *object::get_mut::<Lrn, _>(d)? = Lrn { mode, n, alpha, beta, k };
        Ok(())
    })())
}

pub unsafe fn miopenGetLRNDescriptor(
    d: miopenLRNDescriptor_t,
    mode: Option<&mut miopenLRNMode_t::Type>,
    n: Option<&mut c_uint>,
    alpha: Option<&mut f64>,
    beta: Option<&mut f64>,
    k: Option<&mut f64>,
) -> Status {
    status((|| {
        let l = lrn(d)?;
        *deref(mode)? = l.mode;
        *deref(n)? = l.n;
        *deref(alpha)? = l.alpha;
        *deref(beta)? = l.beta;
        *deref(k)? = l.k;
        Ok(())
    })())
}

/// MIOpen's workspace: a float per element of y's whole extent (`lens[0] * strides[0]`).
pub unsafe fn miopenLRNGetWorkSpaceSize(y_desc: miopenTensorDescriptor_t, size: Option<&mut usize>) -> Status {
    status((|| {
        let y = tensor(y_desc)?;
        *deref(size)? = (y.lens[0] * y.strides[0]).max(y.elements()) * 4;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenLRNForward(
    h: miopenHandle_t,
    d: miopenLRNDescriptor_t,
    alpha: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    beta: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    do_backward: bool,
    ws: *mut c_void,
) -> Status {
    status((|| {
        let (h, l, xd, yd) = (handle(h)?, lrn(d)?, tensor(x_desc)?, tensor(y_desc)?);
        check(!x.is_null() && !y.is_null(), "null data")?;
        check(!do_backward || !ws.is_null(), "LRN: workspace missing")?;
        let ws = if do_backward { addr(ws) } else { 0 };
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        h.timed(|h| lrn_forward(h, l, al, xd, addr(x), be, yd, addr(y), ws))
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenLRNBackward(
    h: miopenHandle_t,
    d: miopenLRNDescriptor_t,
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
    _ws: *const c_void,
) -> Status {
    status((|| {
        let (h, l) = (handle(h)?, lrn(d)?);
        let (yd, dyd, xd, dxd) = (tensor(y_desc)?, tensor(dy_desc)?, tensor(x_desc)?, tensor(dx_desc)?);
        check(!y.is_null() && !dy.is_null() && !x.is_null() && !dx.is_null(), "null data")?;
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        h.timed(|h| lrn_backward(h, l, al, yd, addr(y), dyd, addr(dy), xd, addr(x), be, dxd, addr(dx)))
    })())
}
