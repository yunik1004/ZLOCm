//! MIOpen's softmax, forward and backward, as MIOpen 7.2.4's kernels compute it (`kernels/ops_softmax.cu`), and
//! the softmax descriptors of the problem API.

use crate::entry::{R, Status, check, deref, status};
use crate::env;
use crate::handle::{Handle, handle};
use crate::kernels::launch;
use crate::object::{self, Kind};
use crate::ops::{SOFTMAX, addr, factor};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenSoftmaxAlgorithm_t::*;
use zlocm_dnn_sys::miopenSoftmaxMode_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::Shape;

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

/// A tensor as the softmax kernels (`kernels/ops_softmax.cu`) address it: N, C, H, W lengths and strides, fewer
/// dimensions taken as followed by ones and dimensions 2 to the last but one of a longer tensor as one H (their
/// strides must be those of one dimension, else the tensor is refused). MIOpen 7.2.4 takes the first four lengths
/// and strides as they are (`tien<4>`, solver/softmax/softmax.cpp:68, 265-304), reading past the descriptor's for
/// fewer than four and leaving out the rest of a longer tensor (ARCHITECTURE.md, MIOpen's deviations).
fn four(t: &TensorDesc) -> R<([usize; 4], [usize; 4])> {
    let r = t.lens.len();
    let (mut l, mut s) = ([1; 4], [1; 4]);
    if r <= 4 {
        for (i, (&len, &st)) in t.lens.iter().zip(&t.strides).enumerate() {
            l[i] = len;
            s[i] = st;
        }
        return Ok((l, s));
    }
    l[..2].copy_from_slice(&t.lens[..2]);
    s[..2].copy_from_slice(&t.strides[..2]);
    (l[3], s[3]) = (t.lens[r - 1], t.strides[r - 1]);
    // H: the dimensions between, innermost first, each the next's stride times the next's length.
    let (mut h, mut hstr) = (1usize, None);
    for i in (2..r - 1).rev() {
        if t.lens[i] == 1 {
            continue;
        }
        let first = *hstr.get_or_insert(t.strides[i]);
        check(t.strides[i] == first * h, "softmax: the dimensions past C and before the last are not one")?;
        h *= t.lens[i];
    }
    (l[2], s[2]) = (h, hstr.unwrap_or(1));
    Ok((l, s))
}

/// MIOpenSoftmax.cl's addressing of a tensor (`IS_*_PACKED` and its strides), W's stride included: MIOpen takes it
/// as 1 whatever the descriptor says (softmax.cpp:265-304, `std::ignore`; ARCHITECTURE.md, MIOpen's deviations).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct SmAddr {
    packed: i64,
    nstr: i64,
    cstr: i64,
    hstr: i64,
    wstr: i64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct SmShape {
    vs: i32,
    grid: i32,
    spatial: i32,
    h: i32,
    w: i32,
    instance: i32,
}

fn sm_addr(t: &TensorDesc) -> R<SmAddr> {
    let (_, s) = four(t)?;
    let [nstr, cstr, hstr, wstr] = s.map(|v| v as i64);
    Ok(SmAddr { packed: i64::from(t.is_packed()), nstr, cstr, hstr, wstr })
}

/// `getParams` (softmax.cpp:58-108): the rows, their length and the launch, as (shape, threads per row, blocks).
fn params(y: &TensorDesc, mode: u32, forward: bool) -> R<(SmShape, i32, u32)> {
    let ([n, c, h, w], _) = four(y)?;
    let instance = mode == MIOPEN_SOFTMAX_MODE_INSTANCE;
    let grid = if instance { n } else { n * h * w };
    let spatial = if instance { 1 } else { h * w };
    let vs = if instance { c * h * w } else { c };
    let next_pow2 = |v: usize| if v == 1 { 2 } else { v.next_power_of_two() };
    let batches = if vs < 256 { next_pow2(256 / vs.max(1)) } else { 1 };
    // The kernels count rows, their elements and positions in int (MIOpen's wrap past them).
    check([grid, vs, h * w].iter().all(|&v| v <= i32::MAX as usize), "softmax: more than 2^31 - 1 rows or elements")?;
    let shape = SmShape {
        vs: vs as i32,
        grid: grid as i32,
        spatial: spatial as i32,
        h: h as i32,
        w: w as i32,
        instance: i32::from(instance),
    };
    if batches == 1 {
        return Ok((shape, 256, grid.min(64 * 40 * 8) as u32));
    }
    let batch = 256 / batches;
    let u_batch = if vs > batch { next_pow2(vs / batch) } else { 1 };
    // softmax.cpp:150-163: half keeps U_BATCH_SIZE values per thread in local memory.
    let lds = if forward { u_batch + 1 } else { 2 * u_batch + 1 };
    if y.dtype == miopenDataType_t::miopenHalf && lds * 256 > 65536 {
        return Err(miopenStatus_t::miopenStatusBadParm);
    }
    Ok((shape, batch as i32, grid.div_ceil(batches) as u32))
}

/// The kernel instance for MIOpen's type `t`: `MIOPEN_USE_FP16` for half, else `MIOPEN_USE_FP32`, so double data
/// runs the float kernel as MIOpen's does (softmax.cpp:82-89).
fn sm_suffix(t: u32) -> &'static str {
    if t == miopenDataType_t::miopenHalf { "_f16" } else { "_f32" }
}

/// MIOpen's kernel switches: alpha used unless 1, beta unless 0 (`float_equal`, softmax.cpp:206-209).
fn use_ab(alpha: f32, beta: f32) -> (i32, i32) {
    (i32::from(alpha != 1.0), i32::from(beta != 0.0))
}

/// `AttnSoftmax`'s registry id.
pub const ATTN_SOFTMAX: u64 = 158;

/// Whether the problem fits `AttnSoftmax::IsApplicable` (`attn_softmax.cpp:68-86`), its switch aside: packed float
/// rows of ACCURATE INSTANCE softmax with alpha 1 and beta 0, at most `u32::MAX` long, longer than 16 or at most
/// 1024 of them.
fn attn_fits(alpha: f32, x: &TensorDesc, y: &TensorDesc, beta: f32, algorithm: u32, mode: u32) -> bool {
    let rows = x.lens.first().copied().unwrap_or(1);
    let len = x.strides.first().copied().unwrap_or(1);
    algorithm == MIOPEN_SOFTMAX_ACCURATE
        && mode == MIOPEN_SOFTMAX_MODE_INSTANCE
        && x.dtype == miopenDataType_t::miopenFloat
        && y.dtype == miopenDataType_t::miopenFloat
        && x.is_packed()
        && y.is_packed()
        && alpha == 1.0
        && beta == 0.0
        && len <= u32::MAX as usize
        && (len > 16 || rows <= 1024)
}

/// `Softmax::IsApplicable` (`solver/softmax/softmax.cpp:126-131`): unless `MIOPEN_DEBUG_OCL_SOFTMAX` is set false.
fn regular_enabled() -> bool {
    !env::disabled("MIOPEN_DEBUG_OCL_SOFTMAX")
}

/// `ExecutePrimitive` with no solver applying (`find_solution.hpp:482`).
fn no_solver() -> miopenStatus_t::Type {
    crate::errors::throw(
        miopenStatus_t::miopenStatusNotImplemented,
        "include/miopen/find_solution.hpp",
        482,
        "No solver found.",
    )
}

/// The solvers find 2.0 reports for a softmax problem (`Problem::FindSolutionsImpl`, problem.cpp:547-595), in its
/// order, with MIOpen's times (1 for `AttnSoftmax`, 2 for `Softmax`): `AttnSoftmax` for a forward problem fitting
/// it unless `MIOPEN_DEBUG_ATTN_SOFTMAX` is set false, then `Softmax` unless `MIOPEN_DEBUG_OCL_SOFTMAX` is.
pub fn find_solvers(forward: bool, sm: &Softmax, x: &TensorDesc, y: &TensorDesc) -> Vec<(u64, f32)> {
    let mut out = Vec::new();
    if forward
        && attn_fits(sm.alpha, x, y, sm.beta, sm.algorithm, sm.mode)
        && !env::disabled("MIOPEN_DEBUG_ATTN_SOFTMAX")
    {
        out.push((ATTN_SOFTMAX, 1.0));
    }
    if regular_enabled() {
        out.push((crate::solvers::ids::SOFTMAX, 2.0));
    }
    out
}

/// `y = alpha * softmax(x) + beta * y` (log-softmax for `MIOPEN_SOFTMAX_LOG`) over C (CHANNEL) or C and the spatial
/// dimensions (INSTANCE), as MIOpen 7.2.4 computes it (projects/miopen/src/softmax.cpp:113-140): `AttnSoftmax`
/// (solver/softmax/attn_softmax.cpp:66-82) for packed float rows of ACCURATE INSTANCE softmax with alpha 1 and beta
/// 0, longer than 16 or at most 1024 of them, else MIOpenSoftmax.cl's `SoftmaxForward` (solver/softmax/softmax.cpp),
/// computing in the data's precision; any algorithm other than LOG and FAST is ACCURATE, any mode other than INSTANCE
/// CHANNEL, as MIOpen's kernel switches take them. `solver` is the find 2.0 solution's (`AttnSoftmax` runs its
/// kernel when the problem fits it, any other `Softmax`'s), else the API's choice (`SoftmaxForward`,
/// softmax.cpp:103-128): the first of `AttnSoftmax` and `Softmax` that applies with MIOpen's switches, none failing
/// as MIOpen's `ExecutePrimitive` does.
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
    solver: Option<u64>,
) -> R {
    // projects/miopen/include/miopen/softmax/problem_description.hpp:56-64.
    check(x.dtype == y.dtype, "softmax: types differ")?;
    check(x.lens == y.lens, "softmax: x and y differ")?;
    let rows = x.lens.first().copied().unwrap_or(1);
    let len = x.strides.first().copied().unwrap_or(1);
    let fits = attn_fits(alpha, x, y, beta, algorithm, mode);
    let attn = match solver {
        Some(id) => id == ATTN_SOFTMAX && fits,
        None if fits && !env::disabled("MIOPEN_DEBUG_ATTN_SOFTMAX") => true,
        None if regular_enabled() => false,
        None => return Err(no_solver()),
    };
    if attn {
        // attn_softmax.cpp:96-112: a block of nextPow2(len), 64 to 256, threads per row.
        let threads = if len == 1 { 2 } else { len.next_power_of_two() }.clamp(64, 256) as u32;
        let shape = Shape { grid: (rows.clamp(1, 65535) as u32, 1, 1), block: (threads, 1, 1), shared: 0 };
        let (len, rows) = (len as u32, rows as u64);
        // SAFETY: the tensors' device memory.
        return unsafe { launch(&SOFTMAX, h, "softmax_attn", shape, &zlocm_kernels::args![xp, yp, len, rows]) };
    }
    let (sh, g, blocks) = params(y, mode, true)?;
    let (xa, ya) = (sm_addr(x)?, sm_addr(y)?);
    let alg = match algorithm {
        MIOPEN_SOFTMAX_FAST => 0i32,
        MIOPEN_SOFTMAX_LOG => 2,
        _ => 1,
    };
    let (ua, ub) = use_ab(alpha, beta);
    let name = format!("softmax_fwd{}", sm_suffix(x.dtype));
    let shape = Shape { grid: (blocks.max(1), 1, 1), block: (256, 1, 1), shared: 0 };
    // SAFETY: the tensors' device memory.
    unsafe { launch(&SOFTMAX, h, &name, shape, &zlocm_kernels::args![xp, yp, sh, xa, ya, g, alg, ua, ub, alpha, beta]) }
}

/// The gradient of `softmax_forward` from its output `y` and the gradient `dy`, as MIOpenSoftmax.cl's
/// `SoftmaxBackward` computes it (MIOpen's only backward solver, softmax.cpp:142-171), y's and dy's descriptors the
/// same (problem_description.hpp:83-96).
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
    check(y.dtype == dy.dtype && y.lens == dy.lens && y.strides == dy.strides, "softmax: y and dy differ")?;
    check(dx.dtype == dy.dtype && dx.lens == dy.lens, "softmax: dx and dy differ")?;
    // `SoftmaxBackward` (softmax.cpp:131-171) has `Softmax` alone.
    if !regular_enabled() {
        return Err(no_solver());
    }
    let (sh, g, blocks) = params(y, mode, false)?;
    let (ya, dya, dxa) = (sm_addr(y)?, sm_addr(dy)?, sm_addr(dx)?);
    let log = i32::from(algorithm == MIOPEN_SOFTMAX_LOG);
    let (ua, ub) = use_ab(alpha, beta);
    let name = if log == 1 && y.dtype == miopenDataType_t::miopenHalf {
        "softmax_bwd_log_f16".to_string()
    } else {
        format!("softmax_bwd{}", sm_suffix(y.dtype))
    };
    let shape = Shape { grid: (blocks.max(1), 1, 1), block: (256, 1, 1), shared: 0 };
    let args = zlocm_kernels::args![yp, dyp, dxp, sh, ya, dya, dxa, g, log, ua, ub, alpha, beta];
    // SAFETY: the tensors' device memory.
    unsafe { launch(&SOFTMAX, h, &name, shape, &args) }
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
        h.timed(|h| softmax_forward(h, al, xd, addr(x), be, yd, addr(y), algorithm, mode, None))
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
