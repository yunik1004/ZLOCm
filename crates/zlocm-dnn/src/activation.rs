//! MIOpen activations: the eleven modes with their parameters, forward and backward, as MIOpen 7.2.4 runs them
//! (`projects/miopen/src/ocl/activ_ocl.cpp`, the solvers of `src/solver/activ/`, the formulas of
//! `src/kernels/activation_functions.h` in `kernels/ops_activ.cu`): its solvers' choice, their addressing of the
//! tensors, their refusals, and the parameters in the data type's precision.

use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::{TensorInfo, launch, linear, suffix};
use crate::numerics::Param;
use crate::object::{self, Kind};
use crate::ops::{ACTIV, addr, factor};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenActivationMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;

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

fn fail(s: miopenStatus_t::Type, what: &str) -> R {
    if zlocm_entry::tracing() {
        eprintln!("zlocm: MIOpen: activation: {what}");
    }
    Err(s)
}

/// `t` as `MIOpenActiveFwd2DLite` / `MIOpenActiveBwd2DLite` address it: rows of the second-last dimension at that
/// dimension's stride, `width` contiguous elements each.
fn rows(t: &TensorDesc, height: usize, width: usize) -> R<TensorInfo> {
    let n = t.lens.len();
    TensorInfo::new(&[height, width], &[t.strides[n - 2], 1])
}

/// `t` as `MIOpenNeuronFwd` addresses it (`ActivFwdSolver1`, `src/solver/activ/fwd_1.cpp:70-140`, MIOpenNeuron.cl):
/// at its strides when its batch stride exceeds C * H * W of its lengths made 4-D (`n_in_stride > c_in * h_in * w_in`),
/// else the `i`-th element of memory.
fn neuron(t: &TensorDesc) -> R<TensorInfo> {
    let (l, s) = (&t.lens, &t.strides);
    let (c, h, w, ns) = match l.len() {
        1 => (1, 1, l[0], l[0] * s[0]),
        2 => (1, l[0], l[1], l[0] * s[0]),
        3 => (l[0], l[1], l[2], l[0] * s[0]),
        _ => (l[1], l[2], l[3], s[0]),
    };
    if ns > c * h * w && c != 0 && h != 0 && w != 0 {
        TensorInfo::of(t)
    } else {
        TensorInfo::new(&[t.elements()], &[1])
    }
}

/// Whether the tensors of `ts` take a 2-D Lite kernel: same rank, a padded second-last dimension in one of them, and
/// every dimension before it of length 1 (`ActivFwdSolver0::IsApplicable`, `ActivBwdSolver0::IsApplicable`).
fn lite_2d(ts: &[&TensorDesc]) -> bool {
    let n = ts[0].lens.len();
    (2..=5).contains(&n)
        && ts.iter().all(|t| t.lens.len() == n)
        && ts.iter().any(|t| t.strides[n - 2] != t.lens[n - 1])
        && ts.iter().all(|t| t.lens[..n - 2].iter().all(|&l| l == 1))
}

/// The tensors' layouts as the solver MIOpen picks for a forward activation addresses them.
fn forward_views(x: &TensorDesc, y: &TensorDesc) -> R<(TensorInfo, TensorInfo)> {
    if x.elements() != y.elements() {
        fail(miopenStatusNotImplemented, "no solver: x and y differ in size")?;
    }
    if x.is_packed() && y.is_packed() {
        let n = [x.elements()];
        return Ok((TensorInfo::new(&n, &[1])?, TensorInfo::new(&n, &[1])?));
    }
    if lite_2d(&[x, y]) {
        let n = x.lens.len();
        return Ok((rows(x, x.lens[n - 2], x.lens[n - 1])?, rows(y, x.lens[n - 2], x.lens[n - 1])?));
    }
    if x.lens.len() > 4 || y.lens.len() > 4 {
        fail(miopenStatusNotImplemented, "more than 4 dimensions")?;
    }
    Ok((neuron(x)?, neuron(y)?))
}

/// The tensors' layouts as `ActivBwdSolver0` addresses them; its problem takes x and y for dx and dy
/// (`src/include/miopen/activ/problem_description.hpp`, `GetDXDesc`), so x and y alone decide.
fn backward_views(x: &TensorDesc, y: &TensorDesc, dx: &TensorDesc, dy: &TensorDesc) -> R<[TensorInfo; 4]> {
    if x.elements() != y.elements() {
        fail(miopenStatusNotImplemented, "no solver: x and y differ in size")?;
    }
    if x.is_packed() && y.is_packed() {
        let one = TensorInfo::new(&[x.elements()], &[1])?;
        return Ok([one, one, one, one]);
    }
    if !lite_2d(&[x, y]) {
        fail(miopenStatusNotImplemented, "no solver for these layouts")?;
    }
    let n = x.lens.len();
    let (h, w) = (x.lens[n - 2], x.lens[n - 1]);
    for t in [dx, dy] {
        if t.lens.len() < 2 {
            fail(miopenStatusNotImplemented, "no solver for these layouts")?;
        }
    }
    let r = |t: &TensorDesc| TensorInfo::new(&[h, w], &[t.strides[t.lens.len() - 2], 1]);
    Ok([r(x)?, r(y)?, r(dx)?, r(dy)?])
}

/// `y = f(x)`: MIOpen takes alpha 1 and beta 0 only (`activ_ocl.cpp:47-51`, otherwise `miopenStatusUnknownError`)
/// and float or half data; the clamp mode's forward kernel calls a function MIOpen's source does not define
/// (`ActivationFunction_ClampU`, activation_functions.h:266), so its build fails with `miopenStatusUnknownError`.
/// Within zlocm (fusion plans, batch normalization) bfloat16 and double run too.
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
    if alpha != 1.0 || beta != 0.0 {
        fail(miopenStatusUnknownError, "only alpha=1 and beta=0 is supported")?;
    }
    check(x.dtype == y.dtype, "activation: x and y differ in type")?;
    let (xi, yi) = forward_views(x, y)?;
    let mode = a.mode as c_int;
    let t = x.dtype;
    let (pa, pb, pg) = (Param::of(a.alpha, t), Param::of(a.beta, t), Param::of(a.gamma, t));
    let name = format!("activ_fwd{}", suffix(t)?);
    let args = [
        (&raw const xi).cast(),
        (&raw const xp).cast(),
        (&raw const yi).cast(),
        (&raw const yp).cast(),
        (&raw const mode).cast::<c_void>(),
        pa.arg(),
        pb.arg(),
        pg.arg(),
    ];
    // SAFETY: `xp` and `yp` are the tensors' device memory, addressed as `xi` and `yi` say.
    unsafe { launch(&ACTIV, h, &name, linear(yi.numel()), &args) }
}

/// `dx = f'(x, y) dy`, as `activation_forward` takes its factors; `y` and `x` may be null (0) where the mode does
/// not read them.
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
    if alpha != 1.0 || beta != 0.0 {
        fail(miopenStatusUnknownError, "only alpha=1 and beta=0 is supported")?;
    }
    check(dy.dtype == dx.dtype, "activation: dy and dx differ in type")?;
    let [xi, yi, dxi, dyi] = backward_views(x, y, dx, dy)?;
    let mode = a.mode as c_int;
    let t = dx.dtype;
    let (pa, pb) = (Param::of(a.alpha, t), Param::of(a.beta, t));
    let ds = Param::of(a.beta * a.gamma, t);
    let name = format!("activ_bwd{}", suffix(t)?);
    let args = [
        (&raw const yi).cast(),
        (&raw const yp).cast(),
        (&raw const dyi).cast(),
        (&raw const dyp).cast(),
        (&raw const xi).cast(),
        (&raw const xp).cast(),
        (&raw const dxi).cast(),
        (&raw const dxp).cast(),
        (&raw const mode).cast::<c_void>(),
        pa.arg(),
        pb.arg(),
        ds.arg(),
    ];
    // SAFETY: the pointers are the tensors' device memory (or null where the mode reads nothing).
    unsafe { launch(&ACTIV, h, &name, linear(dxi.numel()), &args) }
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
        // MIOpen's API (`src/activ_api.cpp:120-125`) and solvers (`fwd_0.cpp:111-123`, `fwd_1.cpp`) refuse other
        // types with `miopenStatusNotImplemented`, its kernel build the clamp mode with `miopenStatusUnknownError`.
        if xd.dtype == miopenBFloat16 || yd.dtype == miopenBFloat16 {
            return Err(miopenStatusNotImplemented);
        }
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        if al != 1.0 || be != 0.0 {
            return fail(miopenStatusUnknownError, "only alpha=1 and beta=0 is supported");
        }
        check(!x.is_null() && !y.is_null(), "null data")?;
        if !matches!(xd.dtype, miopenFloat | miopenHalf) || xd.dtype != yd.dtype {
            return fail(miopenStatusNotImplemented, "no solver for this data type");
        }
        if a.mode == miopenActivationCLAMP {
            return fail(miopenStatusUnknownError, "code object build failed: MIOpenNeuron.cl");
        }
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
        // MIOpen's API refuses bfloat16 (`src/activ_api.cpp:150-157`); its kernel has no `_FLOAT` but for float
        // and half (MIOpenNeuron.cl), so a build of another type fails.
        if [yd, dyd, xd, dxd].iter().any(|t| t.dtype == miopenBFloat16) {
            return Err(miopenStatusNotImplemented);
        }
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        if al != 1.0 || be != 0.0 {
            return fail(miopenStatusUnknownError, "only alpha=1 and beta=0 is supported");
        }
        check(!dy.is_null() && !dx.is_null(), "null data")?;
        if !matches!(xd.dtype, miopenFloat | miopenHalf) {
            return fail(miopenStatusUnknownError, "code object build failed: MIOpenNeuron.cl");
        }
        h.timed(|h| activation_backward(h, a, al, yd, addr(y), dyd, addr(dy), xd, addr(x), be, dxd, addr(dx)))
    })())
}
