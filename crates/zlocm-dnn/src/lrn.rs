//! MIOpen's local response normalization over N, C, H, W tensors: `y = x * (K + alpha / area * sum(x^2))^-beta`,
//! the sum over n channels (cross-channel, area n) or an n x n window of the channel (within-channel, area n^2),
//! windows starting (n - 1) / 2 before the element, on the kernels of `ops_lrn.cu`, which compute as MIOpen 7.2.4's:
//! the forward saves the scale in the workspace once, the backward reads it back.

use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::{launch, linear, suffix};
use crate::numerics::Param;
use crate::object::{self, Kind};
use crate::ops::{LRN, addr, factor};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_int, c_uint, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenLRNMode_t::*;
use zlocm_dnn_sys::*;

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

/// `struct Lrn` of `ops_lrn.cu`: the window and its elements before and after the centre (mloNorm.cpp:55-59).
#[repr(C)]
#[derive(Clone, Copy)]
struct LrnArgs {
    n: c_int,
    pre: c_int,
    pad: c_int,
}

impl Lrn {
    fn args(&self) -> LrnArgs {
        let n = self.n as c_int;
        let pre = (n - 1) / 2;
        LrnArgs { n, pre, pad: n - pre - 1 }
    }
}

fn lrn<'a>(d: miopenLRNDescriptor_t) -> R<&'a Lrn> {
    object::get::<Lrn, _>(d)
}

/// Fails with `miopenStatusUnknownError` unless `c`: a `MIOPEN_THROW` without a status, or a kernel that does not
/// build.
fn unknown(c: bool, what: &str) -> R {
    check(c, what).map_err(|_| miopenStatus_t::miopenStatusUnknownError)
}

/// MIOpen's conditions (projects/miopen/src/ocl/lrn_ocl.cpp, ocl/mloNorm.cpp, mlo_dir_conv.cpp:350-365): a
/// window of at least 1, K not 0, float or half data of one type (the kernels' `_FLOAT` names no other type).
fn check_lrn(l: &Lrn, ts: &[&TensorDesc]) -> R {
    unknown(l.n >= 1, "LRN: wrong kernel size")?;
    check(ts.iter().all(|t| t.lens.len() == 4 && t.lens == ts[0].lens), "LRN: 4 dimensions, the same lengths")?;
    let t = ts[0].dtype;
    unknown(matches!(t, miopenFloat | miopenHalf) && ts.iter().all(|d| d.dtype == t), "LRN: unsupported types")
}

/// `p` as the kernels take it: MIOpen's double parameter made a float, then the data's type (`as_float`).
fn par(v: f64, t: u32) -> Param {
    Param::of(f64::from(v as f32), t)
}

/// `y = lrn(x)` as MIOpen 7.2.4 computes it (`kernels/ops_lrn.cu`), its scale saved in `ws` (an element of the
/// data's type per element of y) when not 0. MIOpen reads neither factor: `y` is overwritten.
#[allow(clippy::too_many_arguments)]
pub fn lrn_forward(
    h: &mut Handle,
    l: &Lrn,
    _alpha: f32,
    x: &TensorDesc,
    xp: u64,
    _beta: f32,
    y: &TensorDesc,
    yp: u64,
    ws: u64,
) -> R {
    check_lrn(l, &[x, y])?;
    // lrn_ocl.cpp:41-42, 99-100.
    unknown(x.is_packed() && y.is_packed(), "LRN: only packed tensors")?;
    let cross = l.mode == miopenLRNCrossChannel;
    // mlo_internal.hpp:550-552: alpha over the window's area, n or n * n.
    let area = f64::from(if cross { l.n } else { l.n * l.n });
    unknown(l.k as f32 != 0.0, "LRN: expect non-zero bias/K")?;
    let t = x.dtype;
    let (aoa, beta, k) = (par(l.alpha / area, t), par(l.beta, t), par(l.k, t));
    let a = l.args();
    let [bn, c, hh, ww] = [x.lens[0], x.lens[1], x.lens[2], x.lens[3]];
    let sfx = suffix(t)?;
    if cross {
        let (bn, c, hw) = (bn as c_int, c as c_int, (hh * ww) as c_int);
        let args = [
            (&xp as *const u64).cast(),
            (&yp as *const u64).cast(),
            (&ws as *const u64).cast(),
            (&bn as *const c_int).cast(),
            (&c as *const c_int).cast(),
            (&hw as *const c_int).cast(),
            (&a as *const LrnArgs).cast(),
            aoa.arg(),
            beta.arg(),
            k.arg(),
        ];
        // SAFETY: packed tensors' device memory; `ws` holds an element per element of y when not 0.
        return unsafe { launch(&LRN, h, &format!("lrn_across_fwd{sfx}"), linear((bn * hw) as u64), &args) };
    }
    // mloNorm.cpp:84-88: tiles of 2 outputs along a dimension longer than 8.
    let (nv, nh) = (if hh <= 8 { 1 } else { 2 }, if ww <= 8 { 1 } else { 2 });
    let tiles = (bn * c) as u64 * hh.div_ceil(nv as usize) as u64 * ww.div_ceil(nh as usize) as u64;
    let (nc, hh, ww) = ((bn * c) as c_int, hh as c_int, ww as c_int);
    let args = [
        (&xp as *const u64).cast(),
        (&yp as *const u64).cast(),
        (&ws as *const u64).cast(),
        (&nc as *const c_int).cast(),
        (&hh as *const c_int).cast(),
        (&ww as *const c_int).cast(),
        (&nv as *const c_int).cast(),
        (&nh as *const c_int).cast(),
        (&a as *const LrnArgs).cast(),
        aoa.arg(),
        beta.arg(),
        k.arg(),
    ];
    // SAFETY: as above.
    unsafe { launch(&LRN, h, &format!("lrn_within_fwd{sfx}"), linear(tiles), &args) }
}

/// `dx = lrn'(x, y, dy)` as MIOpen 7.2.4 computes it from the scale its forward saved in `ws` (MIOpen reads
/// neither factor: `dx` is overwritten).
#[allow(clippy::too_many_arguments)]
pub fn lrn_backward(
    h: &mut Handle,
    l: &Lrn,
    _alpha: f32,
    y: &TensorDesc,
    yp: u64,
    dy: &TensorDesc,
    dyp: u64,
    x: &TensorDesc,
    xp: u64,
    _beta: f32,
    dx: &TensorDesc,
    dxp: u64,
    ws: u64,
) -> R {
    check_lrn(l, &[x, y, dy, dx])?;
    // lrn_ocl.cpp:290 (`norm_K`, a double).
    unknown(l.k != 0.0, "LRN: expect non-zero bias/K")?;
    check(ws != 0, "LRN: the backward reads the forward's workspace")?;
    check([x, y, dy, dx].iter().all(|t| t.is_packed()), "LRN: packed tensors")?;
    let t = x.dtype;
    let a = l.args();
    let [bn, c, hh, ww] = [x.lens[0], x.lens[1], x.lens[2], x.lens[3]];
    let sfx = suffix(t)?;
    let beta = par(l.beta, t);
    if l.mode == miopenLRNCrossChannel {
        // lrn_ocl.cpp:286-287: 2 * alpha * beta / n in double, made a float.
        let ratio = par(2.0 * l.alpha * l.beta / f64::from(l.n), t);
        let (bn, c, hw) = (bn as c_int, c as c_int, (hh * ww) as c_int);
        let args = [
            (&yp as *const u64).cast(),
            (&xp as *const u64).cast(),
            (&dyp as *const u64).cast(),
            (&ws as *const u64).cast(),
            (&dxp as *const u64).cast(),
            (&bn as *const c_int).cast(),
            (&c as *const c_int).cast(),
            (&hw as *const c_int).cast(),
            (&a as *const LrnArgs).cast(),
            ratio.arg(),
            beta.arg(),
        ];
        // SAFETY: packed tensors' device memory; `ws` the forward's scale.
        return unsafe { launch(&LRN, h, &format!("lrn_across_bwd{sfx}"), linear((bn * hw) as u64), &args) };
    }
    let alpha = par(l.alpha, t);
    let (nc, hh, ww) = ((bn * c) as c_int, hh as c_int, ww as c_int);
    let args = [
        (&yp as *const u64).cast(),
        (&xp as *const u64).cast(),
        (&dyp as *const u64).cast(),
        (&ws as *const u64).cast(),
        (&dxp as *const u64).cast(),
        (&nc as *const c_int).cast(),
        (&hh as *const c_int).cast(),
        (&ww as *const c_int).cast(),
        (&a as *const LrnArgs).cast(),
        alpha.arg(),
        beta.arg(),
    ];
    // SAFETY: as above.
    unsafe { launch(&LRN, h, &format!("lrn_within_bwd{sfx}"), linear(x.elements() as u64), &args) }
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
    ws: *const c_void,
) -> Status {
    status((|| {
        let (h, l) = (handle(h)?, lrn(d)?);
        let (yd, dyd, xd, dxd) = (tensor(y_desc)?, tensor(dy_desc)?, tensor(x_desc)?, tensor(dx_desc)?);
        check(!y.is_null() && !dy.is_null() && !x.is_null() && !dx.is_null(), "null data")?;
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        h.timed(|h| lrn_backward(h, l, al, yd, addr(y), dyd, addr(dy), xd, addr(x), be, dxd, addr(dx), addr(ws)))
    })())
}
