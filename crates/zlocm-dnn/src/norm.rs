//! MIOpen's layer normalizations (plain, fused with an addition, T5's) and group normalization, as
//! `kernels/new_norm.cu`. The modes say whether weight and bias apply (`MIOPEN_ELEMENTWISE_AFFINE*` modes: ones and
//! zeros instead). A row is the last dimensions from `normalized_dim` on (T5: the last dimension), and mean and rstd
//! hold one value a row in the data type. The backward passes sum the weight and bias gradients in one pass or, with
//! MIOpen's workspace, in two, as MIOpen 7.2.4's solvers choose.
//!
//! The layer normalizations take what MIOpen 7.2.4's solvers take (`solver/layernorm/*.cpp`, release build: a
//! failed check is "No solver found", `miopenStatusNotImplemented`), and walk x as MIOpen's kernels do: in memory
//! order, except that LayernormFwd and LayernormBwd walk an NHWC or NDHWC x's own layout when `normalized_dim` > 1.
//! Every other tensor is read at its own element of x's (`Order`), where MIOpen's kernels take x's memory offsets
//! for them whatever their strides; tensors of another type than the data are refused. Every descriptor is required, as
//! MIOpen's API dereferences them all (`miopenStatusBadParm` for a null one); memory may be null where MIOpen's
//! kernels test for it (mean and rstd of the forward passes, dy, and the outputs of the backward passes).

use crate::entry::{R, Status, check, status};
use crate::handle::Handle;
use crate::kernels::suffix;
use crate::newop::{Arg, applicable, blocks, compute_units, numel, of, parallelism, put, req, run};
use crate::tensor::{TensorDesc, type_size};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenNormMode_t::*;
use zlocm_dnn_sys::miopenTensorLayout_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::{Kernels, args};

/// `kernels/new_norm.cu`.
pub(crate) static NORM: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/new_norm.fatbin")));

/// MIOpen's LOCAL_SIZE for the layer normalizations (include/miopen/layernorm/utils.hpp:35).
const THREADS: u32 = 256;

/// GroupNormForward's LOCAL_SIZE (solver/groupnorm/forward_groupnorm.cpp:35).
const GN_THREADS: u32 = 1024;

/// The threads a row of Composable Kernel's layer normalization (`ck_ln_fwd`).
const CK_THREADS: u32 = 64;

/// The rows (product of the first `dim` lengths) and the row length (the rest) of `lens`.
fn split(lens: &[usize], dim: usize) -> (usize, usize) {
    (numel(&lens[..dim]), numel(&lens[dim..]))
}

/// The normalized dimension of `x`: in [0, dimensions] (`IsRightNormDim`,
/// `include/miopen/layernorm/problem_description.hpp:224-238`).
fn norm_dim(x: &[usize], d: i32) -> R<usize> {
    applicable(d >= 0 && d as usize <= x.len(), "normalized dim out of range")?;
    Ok(d as usize)
}

/// `IsAllPacked` of the layer normalizations' problem description
/// (`include/miopen/layernorm/problem_description.hpp:240-270`) over the tensors the direction checks.
fn packed(ts: &[&TensorDesc]) -> R {
    applicable(ts.iter().all(|d| d.is_packed()), "tensors not packed")
}

/// The suffix of the kernels for the data type `t`. MIOpen builds its layer-normalization kernels
/// (`MIOpenLayerNorm.cpp`, `MIOpenAddLayerNorm.cpp`, `MIOpenT5LayerNorm.cpp`) for half, float and bfloat16 only:
/// `float_types.h` defines `CVT_FLOAT2ACCUM` for no other, so the build fails, `miopenStatusUnknownError`.
fn built(t: u32) -> R<&'static str> {
    match t {
        miopenDataType_t::miopenHalf | miopenDataType_t::miopenFloat | miopenDataType_t::miopenBFloat16 => suffix(t),
        _ => Err(miopenStatus_t::miopenStatusUnknownError),
    }
}

/// Refuses (`miopenStatusBadParm`) memory MIOpen's kernels would read past: `d` must span `n` elements of type `t`,
/// as they read it whatever its own type and shape.
fn spans(d: &TensorDesc, n: usize, t: u32, what: &str) -> R {
    check(d.bytes() >= n * type_size(t), what)
}

/// The elements of `lens` in row-major order, as one dimension of the type `t` (so any number of dimensions).
fn linear(t: u32, lens: &[usize]) -> TensorDesc {
    TensorDesc { dtype: t, lens: vec![numel(lens)], strides: vec![1], layout: None, vector: 1, cast: None }
}

/// The order in which the normalizations walk x's dimensions (`perm`, the first `dim` of them the rows', so a
/// row's elements follow each other), and STRIDE. MIOpen's kernels walk a packed x in memory order and read every
/// other tensor at x's memory offsets (`kernels/MIOpenLayerNorm.cpp:34-310`): when x is NHWC or NDHWC and
/// `normalized_dim` > 1 (LayernormFwd and LayernormBwd only, `nhwc`), STRIDE is C
/// (`solver/layernorm/forward_layernorm.cpp:72-79`, `backward_layernorm.cpp:71-77`) and row o * C + s (o over N and
/// the spatial dimensions before `normalized_dim`, s over C) is elements o * inner * C + i * C + s of x: the order
/// N, those spatial ones, C, the rest. Otherwise x's memory order, which keeps MIOpen's order of the sums wherever
/// a row's elements are contiguous; where they are not, the dimensions in order. Each tensor is then addressed by
/// its own strides in that order (`Order::view`), where MIOpen's kernels take x's memory offsets for all of them.
struct Order {
    perm: Vec<usize>,
    stride: usize,
}

impl Order {
    fn new(x: &TensorDesc, dim: usize, nhwc: bool) -> Order {
        let n = x.lens.len();
        // Whether x's dimensions in `perm` are row-major and packed (dimensions of length 1 aside).
        let row_major = |perm: &[usize]| {
            let mut want = 1;
            for &k in perm.iter().rev() {
                if x.lens[k] != 1 && x.strides[k] != want {
                    return false;
                }
                want *= x.lens[k];
            }
            true
        };
        let by_stride = |ks: std::ops::Range<usize>| {
            let mut v: Vec<usize> = ks.collect();
            v.sort_by_key(|&k| std::cmp::Reverse(if x.lens[k] == 1 { usize::MAX } else { x.strides[k] }));
            v
        };
        let memory: Vec<usize> = by_stride(0..dim).into_iter().chain(by_stride(dim..n)).collect();
        if nhwc && dim > 1 && matches!(x.layout_enum(), Some(miopenTensorNHWC | miopenTensorNDHWC)) {
            // The channels innermost, the other dimensions in order.
            let mut want = vec![0; n];
            let mut s = x.lens[1];
            want[1] = 1;
            for k in (0..n).rev().filter(|&k| k != 1) {
                want[k] = s;
                s *= x.lens[k];
            }
            if (0..n).all(|k| x.lens[k] == 1 || x.strides[k] == want[k]) {
                let order: Vec<usize> = std::iter::once(0).chain(2..dim).chain([1]).chain(dim..n).collect();
                return Order { perm: order, stride: x.lens[1] };
            }
        }
        if row_major(&memory) {
            return Order { perm: memory, stride: 1 };
        }
        Order { perm: (0..n).collect(), stride: 1 }
    }

    /// The view of `d`, a tensor of x's dimensions `range` (x's own, a row's, or the rows'), in this order: `d`'s
    /// own strides when its lengths are those dimensions', else `d` read as the packed row-major tensor of them.
    fn view(&self, x: &TensorDesc, d: &TensorDesc, range: std::ops::Range<usize>) -> TensorDesc {
        let lens = &x.lens[range.clone()];
        let strides = if d.lens == lens {
            d.strides.clone()
        } else {
            let mut s = vec![1; lens.len()];
            for k in (0..lens.len().saturating_sub(1)).rev() {
                s[k] = s[k + 1] * lens[k + 1];
            }
            s
        };
        // In `perm`'s order, dimensions of length 1 dropped and neighbours one stride apart merged (the same
        // addresses for every row-major index, in no more dimensions than the kernels take).
        let (mut vl, mut vs): (Vec<usize>, Vec<usize>) = (vec![], vec![]);
        for k in self.perm.iter().filter(|k| range.contains(k)).map(|k| k - range.start) {
            if lens[k] == 1 {
                continue;
            }
            match (vl.last_mut(), vs.last_mut()) {
                (Some(l), Some(s)) if *s == strides[k] * lens[k] => {
                    *l *= lens[k];
                    *s = strides[k];
                }
                _ => {
                    vl.push(lens[k]);
                    vs.push(strides[k]);
                }
            }
        }
        if vl.is_empty() {
            (vl, vs) = (vec![1], vec![1]);
        }
        TensorDesc { dtype: d.dtype, lens: vl, strides: vs, layout: None, vector: 1, cast: None }
    }
}

/// Refuses (`miopenStatusBadParm`) tensors of another type than `t`: MIOpen's kernels read and write them as `t`.
fn typed(ds: &[&TensorDesc], t: u32) -> R {
    check(ds.iter().all(|d| d.dtype == t), "tensor types differ")
}

/// Whether MIOpen 7.2.4's LayerNormForward runs its Composable Kernel solver, Layernorm2DCKForward or
/// Layernorm4DCKForward, ahead of LayernormForward (layernorm.cpp:74-76; IsApplicable in
/// solver/layernorm/forward_layernorm2d_ck.cpp:212-248, forward_layernorm4d_ck.cpp:221-257): with x and y of one type
/// and lengths and every tensor packed (checked before), x of rank 2 or 4 normalized from dimension 1, more than 32
/// rows (`ProblemDescription::IsLargeSize`), a device CK takes (`ck_utility::is_ck_whitelist`: gfx908, gfx90a,
/// gfx942, gfx950; zlocm's is `ZLOCM_ARCH`, gfx950 when unset), the solver's
/// `MIOPEN_DEBUG_LAYERNORM{2D,4D}CKFORWARD_CONV_CK_LN` not disabling it, and float data: for half the solvers ask
/// for instances saving mean and rstd as float, of which the instance factory
/// (kernels/ck_header_only/layernorm/normalization_fwd.hpp) has none. The solvers run the first instance that takes
/// the problem, the generic one, which takes any (`ck_ln_fwd`); it reads x in memory order (packed strides of x's
/// lengths, `CKArgs`) and skips a null mean or rstd. MIOpen's CK solvers apply weight and bias whatever the mode
/// (`CKArgs::MakeArgPtr` passes them as given); zlocm honours `MIOPEN_ELEMENTWISE_AFFINE`.
fn ck_layernorm(x: &TensorDesc, dim: i32) -> bool {
    let var = match x.lens.len() {
        2 => "MIOPEN_DEBUG_LAYERNORM2DCKFORWARD_CONV_CK_LN",
        4 => "MIOPEN_DEBUG_LAYERNORM4DCKFORWARD_CONV_CK_LN",
        _ => return false,
    };
    // MIOpen's `env::disabled`: "0", or "disable", "disabled", "no", "off" or "false" in any case.
    let disabled = std::env::var(var).is_ok_and(|v| {
        v == "0" || ["disable", "disabled", "no", "off", "false"].contains(&v.to_ascii_lowercase().as_str())
    });
    let arch = std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty()).unwrap_or_else(|| "gfx950".into());
    let ck_device = ["gfx908", "gfx90a", "gfx942", "gfx950"].iter().any(|g| arch.starts_with(g));
    dim == 1 && x.lens[0] > 32 && x.dtype == miopenDataType_t::miopenFloat && ck_device && !disabled
}

#[allow(clippy::too_many_arguments)]
unsafe fn layernorm_fwd(
    h: miopenHandle_t,
    affine: bool,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    x2: Option<(miopenTensorDescriptor_t, *const c_void)>,
    w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    b_desc: miopenTensorDescriptor_t,
    b: *const c_void,
    eps: f32,
    dim: i32,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    m_desc: miopenTensorDescriptor_t,
    mean: *mut c_void,
    r_desc: miopenTensorDescriptor_t,
    rstd: *mut c_void,
) -> Status {
    run(h, |h| {
        let (xd, wd, bd, yd, md, rd) =
            (req(x_desc)?, req(w_desc)?, req(b_desc)?, req(y_desc)?, req(m_desc)?, req(r_desc)?);
        let x2d = x2.map(|(d, _)| req(d)).transpose()?;
        // LayernormForward and AddLayernormForward's IsApplicable (solver/layernorm/forward_layernorm.cpp:43-56,
        // forward_addlayernorm.cpp:43-55): IsSameType, IsSameLength, IsAllPacked, IsRightNormDim; x2 unchecked.
        applicable(xd.dtype == yd.dtype, "x and y types differ")?;
        applicable(xd.lens == yd.lens, "x and y lengths differ")?;
        packed(&[xd, wd, bd, yd, md, rd])?;
        let ck = x2.is_none() && ck_layernorm(xd, dim);
        let dim = norm_dim(&xd.lens, dim)?;
        let sfx = built(xd.dtype)?;
        check(!x.is_null() && !y.is_null(), "null x or y")?;
        let t = xd.dtype;
        let (outer, inner) = split(&xd.lens, dim);
        if affine {
            check(!w.is_null() && !b.is_null(), "null weight or bias")?;
            typed(&[wd, bd], t)?;
            spans(wd, inner, t, "weight smaller than a row")?;
            spans(bd, inner, t, "bias smaller than a row")?;
        }
        for (d, p) in [(md, mean), (rd, rstd)] {
            if !p.is_null() {
                typed(&[d], t)?;
                spans(d, outer, t, "mean or rstd smaller than the rows")?;
            }
        }
        // AddLayerNorm's kernel (MIOpenAddLayerNorm.cpp) and Composable Kernel's have no STRIDE.
        let n = xd.lens.len();
        let order = Order::new(xd, dim, x2.is_none() && !ck);
        let x2a = match (x2, x2d) {
            (Some((_, p)), Some(d)) => {
                check(!p.is_null(), "null x2")?;
                typed(&[d], t)?;
                spans(d, xd.elements(), t, "x2 smaller than x")?;
                of(&order.view(xd, d, 0..n), p)?
            }
            _ => Arg::default(),
        };
        let (wa, ba) = if affine {
            (of(&order.view(xd, wd, dim..n), w)?, of(&order.view(xd, bd, dim..n), b)?)
        } else {
            (Arg::default(), Arg::default())
        };
        let (xa, ya) = (of(&order.view(xd, xd, 0..n), x)?, of(&order.view(xd, yd, 0..n), y)?);
        let (ma, ra) = (of(&order.view(xd, md, 0..dim), mean)?, of(&order.view(xd, rd, 0..dim), rstd)?);
        let name = format!("ln_fwd{sfx}");
        let (inner, affine) = (inner as i64, i32::from(affine));
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says, spanning what the
        // views address.
        unsafe {
            if ck {
                return blocks(
                    &NORM,
                    h,
                    "ck_ln_fwd",
                    outer as u64,
                    CK_THREADS,
                    &args![xa.t, xa.p, wa.t, wa.p, ba.t, ba.p, ya.t, ya.p, ma.t, ma.p, ra.t, ra.p, eps, inner],
                );
            }
            blocks(
                &NORM,
                h,
                &name,
                outer as u64,
                THREADS,
                &args![
                    xa.t, xa.p, x2a.t, x2a.p, wa.t, wa.p, ba.t, ba.p, ya.t, ya.p, ma.t, ma.p, ra.t, ra.p, eps, inner,
                    affine
                ],
            )
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenLayerNormForward(
    h: miopenHandle_t,
    mode: miopenNormMode_t::Type,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    b_desc: miopenTensorDescriptor_t,
    b: *const c_void,
    eps: f32,
    dim: i32,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    m_desc: miopenTensorDescriptor_t,
    mean: *mut c_void,
    r_desc: miopenTensorDescriptor_t,
    rstd: *mut c_void,
) -> Status {
    let affine = mode != MIOPEN_ELEMENTWISE_AFFINE;
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        layernorm_fwd(h, affine, x_desc, x, None, w_desc, w, b_desc, b, eps, dim, y_desc, y, m_desc, mean, r_desc, rstd)
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenAddLayerNormForward(
    h: miopenHandle_t,
    mode: miopenNormMode_t::Type,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    x2_desc: miopenTensorDescriptor_t,
    x2: *const c_void,
    w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    b_desc: miopenTensorDescriptor_t,
    b: *const c_void,
    eps: f32,
    dim: i32,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    m_desc: miopenTensorDescriptor_t,
    mean: *mut c_void,
    r_desc: miopenTensorDescriptor_t,
    rstd: *mut c_void,
) -> Status {
    let affine = mode != MIOPEN_ELEMENTWISE_AFFINE_FUSED_ADD;
    // SAFETY: the caller's arguments, passed on.
    unsafe {
        layernorm_fwd(
            h,
            affine,
            x_desc,
            x,
            Some((x2_desc, x2)),
            w_desc,
            w,
            b_desc,
            b,
            eps,
            dim,
            y_desc,
            y,
            m_desc,
            mean,
            r_desc,
            rstd,
        )
    }
}

/// LayernormBackward's IsApplicable (`solver/layernorm/backward_layernorm.cpp:44-56`): IsSameType and
/// IsSameLength of dy and dx, IsAllPacked of dy, x, weight, rstd, dx, dw and db, IsRightNormDim.
#[allow(clippy::too_many_arguments)]
fn ln_bwd_applicable(
    dy: &TensorDesc,
    x: &TensorDesc,
    w: &TensorDesc,
    r: &TensorDesc,
    dx: &TensorDesc,
    dw: &TensorDesc,
    db: &TensorDesc,
    dim: i32,
) -> R<usize> {
    applicable(dy.dtype == dx.dtype, "dy and dx types differ")?;
    applicable(dy.lens == dx.lens, "dy and dx lengths differ")?;
    packed(&[dy, x, w, r, dx, dw, db])?;
    norm_dim(&x.lens, dim)
}

/// The workspace MIOpen's LayerNormBackward asks for: LayernormBackward's `GetWorkspaceSize`
/// (solver/layernorm/backward_layernorm.cpp:397-418), two partial sums of each of a row's elements per split of the
/// rows ([`parallelism`]) in x's type, or 0 unsplit; 0 when the solver does not apply (`layernorm.cpp:110-112`).
#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetLayerNormBackwardWorkspaceSize(
    h: miopenHandle_t,
    _mode: miopenNormMode_t::Type,
    dy_desc: miopenTensorDescriptor_t,
    x_desc: miopenTensorDescriptor_t,
    w_desc: miopenTensorDescriptor_t,
    m_desc: miopenTensorDescriptor_t,
    r_desc: miopenTensorDescriptor_t,
    dim: i32,
    dx_desc: miopenTensorDescriptor_t,
    dw_desc: miopenTensorDescriptor_t,
    db_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        let h = crate::handle::handle(h)?;
        let (dy, x, w, _, r) = (req(dy_desc)?, req(x_desc)?, req(w_desc)?, req(m_desc)?, req(r_desc)?);
        let (dx, dw, db) = (req(dx_desc)?, req(dw_desc)?, req(db_desc)?);
        let Ok(dim) = ln_bwd_applicable(dy, x, w, r, dx, dw, db, dim) else { return put(size, 0) };
        let (outer, inner) = split(&dy.lens, dim);
        let split = parallelism(compute_units(h)?, inner, outer).unwrap_or(0);
        put(size, 2 * split * inner * type_size(x.dtype))
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenLayerNormBackward(
    h: miopenHandle_t,
    mode: miopenNormMode_t::Type,
    workspace: *mut c_void,
    workspace_size: usize,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    m_desc: miopenTensorDescriptor_t,
    mean: *const c_void,
    r_desc: miopenTensorDescriptor_t,
    rstd: *const c_void,
    dim: i32,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    dw_desc: miopenTensorDescriptor_t,
    dw: *mut c_void,
    db_desc: miopenTensorDescriptor_t,
    db: *mut c_void,
) -> Status {
    let affine = mode != MIOPEN_ELEMENTWISE_AFFINE;
    run(h, |h| {
        let (dyd, xd, wd, md, rd) = (req(dy_desc)?, req(x_desc)?, req(w_desc)?, req(m_desc)?, req(r_desc)?);
        let (dxd, dwd, dbd) = (req(dx_desc)?, req(dw_desc)?, req(db_desc)?);
        let dim = ln_bwd_applicable(dyd, xd, wd, rd, dxd, dwd, dbd, dim)?;
        let sfx = built(dyd.dtype)?;
        // MIOpen sizes the problem by dy and reads x as dy's shape.
        check(xd.lens == dyd.lens, "x and dy lengths differ")?;
        check(!x.is_null() && !mean.is_null() && !rstd.is_null(), "null x, mean or rstd")?;
        let t = dyd.dtype;
        let (outer, inner) = split(&dyd.lens, dim);
        typed(&[xd, md, rd], t)?;
        spans(md, outer, t, "mean smaller than the rows")?;
        spans(rd, outer, t, "rstd smaller than the rows")?;
        if affine {
            check(!w.is_null(), "null weight")?;
            typed(&[wd], t)?;
            spans(wd, inner, t, "weight smaller than a row")?;
        }
        for (d, p) in [(dwd, dw), (dbd, db)] {
            if !p.is_null() {
                typed(&[d], t)?;
                spans(d, inner, t, "dw or db smaller than a row")?;
            }
        }
        let n = xd.lens.len();
        let order = Order::new(xd, dim, true);
        let stride = order.stride;
        let v = |d: &TensorDesc, r: std::ops::Range<usize>| order.view(xd, d, r);
        let (dya, xa, dxa) = (of(&v(dyd, 0..n), dy)?, of(&v(xd, 0..n), x)?, of(&v(dxd, 0..n), dx)?);
        let wa = if affine { of(&v(wd, dim..n), w)? } else { Arg::default() };
        let (ma, ra) = (of(&v(md, 0..dim), mean)?, of(&v(rd, 0..dim), rstd)?);
        let (dwa, dba) = (of(&v(dwd, dim..n), dw)?, of(&v(dbd, dim..n), db)?);
        // The solver splits the rows by its own count of them, without C when STRIDE is C
        // (backward_layernorm.cpp:79-90, 137-140), never more than the workspace query's count does.
        let split = parallelism(compute_units(h)?, inner, outer / stride);
        let ws = match split {
            Some(p) if dwa.p != 0 || dba.p != 0 => {
                check(!workspace.is_null() && workspace_size >= 2 * p * inner * type_size(t), "workspace too small")?;
                workspace as u64
            }
            _ => 0,
        };
        let (inner_i, affine) = (inner as i64, i32::from(affine));
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says, spanning what the
        // views address; the workspace holds two partial sums of each column per split.
        unsafe {
            if dxa.p != 0 {
                blocks(
                    &NORM,
                    h,
                    &format!("ln_bwd{sfx}"),
                    outer as u64,
                    THREADS,
                    &args![dya.t, dya.p, xa.t, xa.p, wa.t, wa.p, ma.t, ma.p, ra.t, ra.p, dxa.t, dxa.p, inner_i, affine],
                )?;
            }
            if dwa.p != 0 || dba.p != 0 {
                let head = args![dya.t, dya.p, xa.t, xa.p, ma.t, ma.p, ra.t, ra.p];
                wb_passes(
                    h,
                    sfx,
                    &head,
                    split,
                    ws,
                    [dwa, dba],
                    outer,
                    inner,
                    (stride, wb_fused(t, outer / stride, stride, inner)),
                )?;
            }
        }
        Ok(())
    })
}

/// Runs the weight and bias gradients of layer normalization into `dwa` and `dba` (either may be null), or T5's
/// weight gradient (mean null in `head`, `dba` none): with `split` (the solvers' `is_parallelism`), the partial sums into the workspace `ws` and their sums
/// (LayernormBwdWeightBiasParallel and LayernormBwdReduceSum, backward_layernorm.cpp:137-230;
/// T5LayernormBwdWeightContiguousParallel and T5LayernormBwdContiguousReduceSum, backward_t5layernorm.cpp:116-202),
/// else one pass (LayernormBwdWeightBias, backward_layernorm.cpp:231-273; T5LayernormBwdWeightContiguous,
/// backward_t5layernorm.cpp:203-241), each thread a column, with `fused` (STRIDE, (g, f)) the dw term of row r
/// fused when r / STRIDE >= g and r % STRIDE < f.
///
/// # Safety
/// `head` are dy, x, mean and rstd (`Arg` pairs); `ws` spans 2 (T5: 1) times `split` times `inner` elements.
#[allow(clippy::too_many_arguments)]
unsafe fn wb_passes(
    h: &Handle,
    sfx: &str,
    head: &[*const c_void],
    split: Option<usize>,
    ws: u64,
    [dwa, dba]: [Arg; 2],
    outer: usize,
    inner: usize,
    (stride, (from, fused)): (usize, (usize, usize)),
) -> R {
    let (outer, inner_i) = (outer as i64, inner as i64);
    let cols = |n: usize| n.div_ceil(THREADS as usize) as u64;
    let mut a = head.to_vec();
    // SAFETY: the caller's.
    unsafe {
        match split {
            Some(p) => {
                let parts = p as i64;
                a.extend_from_slice(&args![ws, outer, inner_i, parts]);
                blocks(&NORM, h, &format!("ln_wb_part{sfx}"), cols(p * inner), THREADS, &a)?;
                let sum = args![ws, dwa.t, dwa.p, dba.t, dba.p, inner_i, parts];
                blocks(&NORM, h, &format!("ln_wb_sum{sfx}"), cols(inner), THREADS, &sum)
            }
            None => {
                let (stride, from, fused) = (stride as i64, from as i64, fused as i64);
                a.extend_from_slice(&args![dwa.t, dwa.p, dba.t, dba.p, outer, inner_i, stride, from, fused]);
                blocks(&NORM, h, &format!("ln_wb{sfx}"), cols(inner), THREADS, &a)
            }
        }
    }
}

/// How hiprtc's -O3 build of LayernormBwdWeightBias for gfx950 (MIOpenLayerNorm.cpp:198-238, with the problem's
/// OUTER_SIZE `outer`, STRIDE and INNER_SIZE as constants) sums the dw terms: (g, f), the term of row o * STRIDE + s
/// fused into its sum, fma(x - mean, rstd dy, sum), when o >= g and s < f, and the rounded product added otherwise.
/// Where 7.2.4's compiler unrolls both loops whole (`wb_unrolled`) it fuses every term. A loop it keeps fuses none,
/// its SLP vectorizer pairing the dw and db sums into packed adds, except that from STRIDE 12 up to 31 (half: 25,
/// bfloat16: 21) it pairs only the last 11 terms of each row group and fuses the first STRIDE - 11; and that
/// bfloat16 with STRIDE 27 or 28 and OUTER_SIZE up to 7 keeps the loop over the first group's row only, fusing
/// every term after it.
fn wb_fused(t: u32, outer: usize, stride: usize, inner: usize) -> (usize, usize) {
    use miopenDataType_t::*;
    if outer <= wb_unrolled(t, stride, inner) {
        return (0, stride);
    }
    let window = match t {
        miopenHalf => 25,
        miopenBFloat16 => 21,
        _ => 31,
    };
    match stride {
        27 | 28 if t == miopenBFloat16 && outer <= 7 => (1, stride),
        12.. if stride <= window => (0, stride - 11),
        _ => (0, 0),
    }
}

/// The largest OUTER_SIZE for which LLVM 7.2.4 unrolls LayernormBwdWeightBias's loops whole for gfx950, by type,
/// STRIDE and whether INNER_SIZE is 1, another power of two or neither (its multiples being shifts or multiplies
/// changes the loop's cost), as hiprtc's builds show for STRIDE 1 to 64.
fn wb_unrolled(t: u32, stride: usize, inner: usize) -> usize {
    use miopenDataType_t::*;
    const FLOAT: [&[usize]; 3] = [
        &[32, 18, 10, 8, 6, 5, 4, 4, 3, 3, 3, 2, 2, 2, 2, 2],
        &[32, 20, 19, 9, 9, 7, 6, 4, 4, 4, 3, 3, 3, 2, 2, 2, 2, 2],
        &[32, 27, 19, 11, 9, 7, 6, 4, 4, 4, 3, 3, 3, 2, 2, 2, 2, 2],
    ];
    const HALF: [&[usize]; 3] = [
        &[32, 14, 8, 7, 5, 4, 3, 3, 2, 2, 2, 2, 2],
        &[32, 15, 14, 7, 7, 5, 4, 3, 3, 3, 2, 2, 2, 2],
        &[32, 20, 14, 8, 7, 5, 4, 3, 3, 3, 2, 2, 2, 2],
    ];
    const BFLOAT16: [&[usize]; 3] = [
        &[26, 12, 7, 5, 4, 3, 3, 2, 2, 2, 2],
        &[27, 12, 11, 5, 5, 4, 3, 2, 2, 2, 2, 2],
        &[32, 16, 11, 6, 5, 4, 3, 3, 2, 2, 2, 2],
    ];
    let class = match inner {
        1 => 0,
        _ if inner.is_power_of_two() => 1,
        _ => 2,
    };
    let table = match t {
        miopenHalf => HALF[class],
        miopenBFloat16 => BFLOAT16[class],
        _ => FLOAT[class],
    };
    match (t, stride) {
        (_, 1..) if stride <= table.len() => table[stride - 1],
        (miopenHalf, 26..=31) | (miopenBFloat16, 22..=26) => 7,
        (miopenHalf, 32) => [11, 11, 9][class],
        (miopenFloat, 32) => [13, 13, 10][class],
        (miopenBFloat16, 27..) => 0,
        (_, ..=31) => 1,
        _ => 0,
    }
}

/// T5's modes: `MIOPEN_ELEMENTWISE_AFFINE_T5` scales by one, the others by the weight.
fn t5_affine(mode: u32) -> bool {
    mode != MIOPEN_ELEMENTWISE_AFFINE_T5
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenT5LayerNormForward(
    h: miopenHandle_t,
    mode: miopenNormMode_t::Type,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    eps: f32,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    r_desc: miopenTensorDescriptor_t,
    rstd: *mut c_void,
) -> Status {
    let affine = t5_affine(mode);
    run(h, |h| {
        let (xd, wd, yd, rd) = (req(x_desc)?, req(w_desc)?, req(y_desc)?, req(r_desc)?);
        // T5LayernormForward's IsApplicable (solver/layernorm/forward_t5layernorm.cpp:43-53): IsSameType,
        // IsSameLength, IsAllPacked of x, weight, y and rstd.
        applicable(xd.dtype == yd.dtype, "x and y types differ")?;
        applicable(xd.lens == yd.lens, "x and y lengths differ")?;
        packed(&[xd, wd, yd, rd])?;
        let sfx = built(xd.dtype)?;
        check(!x.is_null() && !y.is_null(), "null x or y")?;
        let t = xd.dtype;
        let dim = xd.lens.len() - 1;
        let (outer, inner) = split(&xd.lens, dim);
        if affine {
            check(!w.is_null(), "null weight")?;
            typed(&[wd], t)?;
            spans(wd, inner, t, "weight smaller than a row")?;
        }
        if !rstd.is_null() {
            typed(&[rd], t)?;
            spans(rd, outer, t, "rstd smaller than the rows")?;
        }
        let (n, order) = (xd.lens.len(), Order::new(xd, dim, false));
        let v = |d: &TensorDesc, r: std::ops::Range<usize>| order.view(xd, d, r);
        let wa = if affine { of(&v(wd, dim..n), w)? } else { Arg::default() };
        let (xa, ya, ra) = (of(&v(xd, 0..n), x)?, of(&v(yd, 0..n), y)?, of(&v(rd, 0..dim), rstd)?);
        let (inner, affine) = (inner as i64, i32::from(affine));
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says, spanning what the
        // views address.
        unsafe {
            blocks(
                &NORM,
                h,
                &format!("t5_fwd{sfx}"),
                outer as u64,
                THREADS,
                &args![xa.t, xa.p, wa.t, wa.p, ya.t, ya.p, ra.t, ra.p, eps, inner, affine],
            )
        }
    })
}

/// The workspace MIOpen's T5LayerNormBackward asks for: T5LayernormBackward's `GetWorkspaceSize`
/// (solver/layernorm/backward_t5layernorm.cpp:357-377), a partial sum of each of a row's elements per split of the
/// rows ([`parallelism`]) in x's type, or 0 unsplit; 0 when the solver does not apply (`t5layernorm.cpp:89-91`).
#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetT5LayerNormBackwardWorkspaceSize(
    h: miopenHandle_t,
    _mode: miopenNormMode_t::Type,
    dy_desc: miopenTensorDescriptor_t,
    x_desc: miopenTensorDescriptor_t,
    w_desc: miopenTensorDescriptor_t,
    r_desc: miopenTensorDescriptor_t,
    dx_desc: miopenTensorDescriptor_t,
    dw_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        let h = crate::handle::handle(h)?;
        let (dy, x, w, r) = (req(dy_desc)?, req(x_desc)?, req(w_desc)?, req(r_desc)?);
        let (dx, dw) = (req(dx_desc)?, req(dw_desc)?);
        if t5_bwd_applicable(dy, x, w, r, dx, dw).is_err() {
            return put(size, 0);
        }
        let inner = dy.lens.last().copied().unwrap_or(1);
        let split = parallelism(compute_units(h)?, inner, numel(&dy.lens[..dy.lens.len().saturating_sub(1)]));
        put(size, split.unwrap_or(0) * inner * type_size(x.dtype))
    })())
}

/// T5LayernormBackward's IsApplicable (solver/layernorm/backward_t5layernorm.cpp:44-54): IsSameType and
/// IsSameLength of dy and dx, IsAllPacked of dy, x, weight, rstd, dx and dw.
fn t5_bwd_applicable(
    dy: &TensorDesc,
    x: &TensorDesc,
    w: &TensorDesc,
    r: &TensorDesc,
    dx: &TensorDesc,
    dw: &TensorDesc,
) -> R {
    applicable(dy.dtype == dx.dtype, "dy and dx types differ")?;
    applicable(dy.lens == dx.lens, "dy and dx lengths differ")?;
    packed(&[dy, x, w, r, dx, dw])
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenT5LayerNormBackward(
    h: miopenHandle_t,
    mode: miopenNormMode_t::Type,
    workspace: *mut c_void,
    workspace_size: usize,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    r_desc: miopenTensorDescriptor_t,
    rstd: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    dw_desc: miopenTensorDescriptor_t,
    dw: *mut c_void,
) -> Status {
    let affine = t5_affine(mode);
    run(h, |h| {
        let (dyd, xd, wd, rd) = (req(dy_desc)?, req(x_desc)?, req(w_desc)?, req(r_desc)?);
        let (dxd, dwd) = (req(dx_desc)?, req(dw_desc)?);
        t5_bwd_applicable(dyd, xd, wd, rd, dxd, dwd)?;
        let sfx = built(dyd.dtype)?;
        check(xd.lens == dyd.lens, "x and dy lengths differ")?;
        check(!x.is_null() && !rstd.is_null(), "null x or rstd")?;
        let t = dyd.dtype;
        let dim = dyd.lens.len() - 1;
        let (outer, inner) = split(&dyd.lens, dim);
        typed(&[xd, rd], t)?;
        spans(rd, outer, t, "rstd smaller than the rows")?;
        if affine {
            check(!w.is_null(), "null weight")?;
            typed(&[wd], t)?;
            spans(wd, inner, t, "weight smaller than a row")?;
        }
        if !dw.is_null() {
            typed(&[dwd], t)?;
            spans(dwd, inner, t, "dw smaller than a row")?;
        }
        let (n, order) = (xd.lens.len(), Order::new(xd, dim, false));
        let v = |d: &TensorDesc, r: std::ops::Range<usize>| order.view(xd, d, r);
        let (dya, xa, dxa) = (of(&v(dyd, 0..n), dy)?, of(&v(xd, 0..n), x)?, of(&v(dxd, 0..n), dx)?);
        let (ra, dwa) = (of(&v(rd, 0..dim), rstd)?, of(&v(dwd, dim..n), dw)?);
        let wa = if affine { of(&v(wd, dim..n), w)? } else { Arg::default() };
        let split = parallelism(compute_units(h)?, inner, outer);
        let ws = match split {
            Some(p) if dwa.p != 0 => {
                check(!workspace.is_null() && workspace_size >= p * inner * type_size(t), "workspace too small")?;
                workspace as u64
            }
            _ => 0,
        };
        let (inner_i, affine) = (inner as i64, i32::from(affine));
        let none = Arg::default();
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says, spanning what the
        // views address; the workspace holds a partial sum of each column per split.
        unsafe {
            if dxa.p != 0 {
                blocks(
                    &NORM,
                    h,
                    &format!("t5_bwd{sfx}"),
                    outer as u64,
                    THREADS,
                    &args![dya.t, dya.p, xa.t, xa.p, wa.t, wa.p, ra.t, ra.p, dxa.t, dxa.p, inner_i, affine],
                )?;
            }
            if dwa.p != 0 {
                let head = args![dya.t, dya.p, xa.t, xa.p, none.t, none.p, ra.t, ra.p];
                wb_passes(h, sfx, &head, split, ws, [dwa, none], outer, inner, (1, (0, 1)))?;
            }
        }
        Ok(())
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGroupNormForward(
    h: miopenHandle_t,
    mode: miopenNormMode_t::Type,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    b_desc: miopenTensorDescriptor_t,
    b: *const c_void,
    groups: u64,
    eps: f32,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    m_desc: miopenTensorDescriptor_t,
    mean: *mut c_void,
    r_desc: miopenTensorDescriptor_t,
    rstd: *mut c_void,
) -> Status {
    let affine = mode != MIOPEN_ELEMENTWISE_AFFINE;
    run(h, |h| {
        // MIOpen 7.2.4's miopenGroupNormForward dereferences all six descriptors (groupnorm_api.cpp:121-137), then
        // its problem description throws `miopenStatusBadParm` for x and y of other lengths, a channel count not a
        // multiple of the groups (or no group), and fewer than 3 dimensions (problem_description.hpp:63-79).
        let (xd, wd, bd, yd) = (req(x_desc)?, req(w_desc)?, req(b_desc)?, req(y_desc)?);
        let (md, rd) = (req(m_desc)?, req(r_desc)?);
        check(xd.lens == yd.lens, "x and y lengths differ")?;
        check(xd.lens.len() >= 2, "x has no channel dimension")?;
        let (n, c) = (xd.lens[0], xd.lens[1]);
        check(groups >= 1 && (c as u64).is_multiple_of(groups), "channels are not a multiple of the groups")?;
        check(xd.lens.len() >= 3, "x has fewer than 3 dimensions")?;
        // Its one solver, GroupNormForward (solver/groupnorm/forward_groupnorm.cpp:54-67): IsValidType (x, y,
        // weight and bias of one type, mean and rstd of one type), IsAllPacked (all six), batch times groups at
        // least 32 and fewer than 64 channels a group; its local memory (1024 accumulators of mean's type, twice)
        // fits any device.
        applicable(
            xd.dtype == yd.dtype && yd.dtype == wd.dtype && wd.dtype == bd.dtype && md.dtype == rd.dtype,
            "tensor types differ",
        )?;
        packed(&[xd, wd, bd, yd, md, rd])?;
        applicable(
            n * groups as usize >= 32 && (c as u64) / groups < 64,
            "batch times groups under 32 or 64 channels",
        )?;
        check(!x.is_null() && !y.is_null(), "null x or y")?;
        // GroupNormFwdContiguous (kernels/MIOpenGroupNorm.cpp:34-140) reads x and writes y in memory order, reads
        // weight and bias (with an affine mode) as the input type and writes a non-null mean and rstd as the output
        // type, whatever their descriptors say. zlocm addresses each tensor by its own strides (the same for
        // NCHW-ordered ones), refuses mean and rstd of another type than x, and refuses memory it would read or
        // write past.
        let t = xd.dtype;
        let spatial = numel(&xd.lens[2..]);
        let rows = n * groups as usize;
        if affine {
            check(!w.is_null() && !b.is_null(), "null weight or bias")?;
            spans(wd, c, t, "weight smaller than the channels")?;
            spans(bd, c, t, "bias smaller than the channels")?;
        }
        for (d, p) in [(md, mean as *const c_void), (rd, rstd as *const c_void)] {
            if !p.is_null() {
                typed(&[d], t)?;
                spans(d, rows, t, "mean or rstd smaller than the groups")?;
            }
        }
        let own = |d: &TensorDesc, lens: &[usize]| if d.lens == lens { d.clone() } else { linear(t, lens) };
        let logical = Order { perm: (0..xd.lens.len()).collect(), stride: 1 };
        let all = 0..xd.lens.len();
        let (xa, ya) = (of(&logical.view(xd, xd, all.clone()), x)?, of(&logical.view(xd, yd, all), y)?);
        let (wa, ba) =
            if affine { (of(&own(wd, &[c]), w)?, of(&own(bd, &[c]), b)?) } else { (Arg::default(), Arg::default()) };
        let (ma, ra) = (of(&own(md, &[n, groups as usize]), mean)?, of(&own(rd, &[n, groups as usize]), rstd)?);
        let name = format!("gn_fwd{}", suffix(xd.dtype)?);
        let (groups, c, spatial, affine) = (groups as i64, c as i64, spatial as i64, i32::from(affine));
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says.
        unsafe {
            blocks(
                &NORM,
                h,
                &name,
                rows as u64,
                GN_THREADS,
                &args![
                    xa.t, xa.p, wa.t, wa.p, ba.t, ba.p, ya.t, ya.p, ma.t, ma.p, ra.t, ra.p, eps, groups, c, spatial,
                    affine
                ],
            )
        }
    })
}
