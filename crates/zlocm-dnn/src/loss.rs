//! MIOpen's soft margin and multi-class margin losses and its sum/product and extreme reductions along one
//! dimension, as `kernels/new_loss.cu`. Tensors may have any strides. A summed or averaged loss takes a workspace
//! of one double per block of the first pass, which makes it deterministic.

use crate::entry::{R, Status, check, status};
use crate::handle::Handle;
use crate::kernels::{TensorInfo, linear, suffix};
use crate::newop::{Arg, arg, blocks, of, put, req, run};
use crate::tensor::TensorDesc;
use std::ffi::{c_int, c_long, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenLossReductionMode_t::*;
use zlocm_dnn_sys::miopenReduceCalculationNanPropagation_t::*;
use zlocm_dnn_sys::miopenReduceCalculationOp_t::*;
use zlocm_dnn_sys::miopenReduceExtremeOp_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::{Kernels, args};

/// `kernels/new_loss.cu`.
static LOSS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/new_loss.fatbin")));

const THREADS: u32 = 256;

/// The most blocks a reduced loss's first pass has.
const MAX_PARTS: usize = 1024;

/// The blocks of a reduced loss's first pass over `n` items.
fn parts(n: usize) -> usize {
    n.div_ceil(THREADS as usize).clamp(1, MAX_PARTS)
}

/// The workspace a loss over `n` items reduced by `reduction` takes.
fn loss_workspace(n: usize, reduction: u32) -> usize {
    if reduction == MIOPEN_LOSS_REDUCTION_NONE { 0 } else { parts(n) * size_of::<f64>() }
}

/// Checks the reduction mode and the output's lengths for it: the items' for none, one element otherwise.
fn loss_output(o: &TensorDesc, items: &[usize], reduction: u32) -> R {
    check(reduction <= MIOPEN_LOSS_REDUCTION_MEAN, "bad reduction")?;
    if reduction == MIOPEN_LOSS_REDUCTION_NONE {
        check(o.lens == items, "output lengths differ")
    } else {
        check(o.elements() == 1, "output is not one element")
    }
}

/// Runs a loss's first pass `name` (whose last arguments are its output and the workspace) and, when reduced, the
/// pass writing `scale` times the sum.
///
/// # Safety
/// `head` are the kernel's other parameters; `out` and `ws` are the output's memory and a workspace of
/// `loss_workspace` bytes.
#[allow(clippy::too_many_arguments)]
unsafe fn loss_passes(
    h: &Handle,
    name: &str,
    dtype: u32,
    items: usize,
    head: &[*const c_void],
    out: Arg,
    ws: u64,
    reduced: bool,
    scale: f64,
) -> R {
    let sfx = suffix(dtype)?;
    let ws = if reduced { ws } else { 0 };
    let mut a = head.to_vec();
    a.extend_from_slice(&args![out.t, out.p, ws]);
    let grid = if reduced { parts(items) as u64 } else { linear(items as u64).grid.0 as u64 };
    // SAFETY: the caller's.
    unsafe {
        blocks(&LOSS, h, &format!("{name}{sfx}"), if items == 0 { 0 } else { grid }, THREADS, &a)?;
        if reduced {
            let n = if items == 0 { 0i64 } else { parts(items) as i64 };
            blocks(&LOSS, h, &format!("loss_finish{sfx}"), 1, THREADS, &args![ws, n, scale, out.t, out.p])?;
        }
    }
    Ok(())
}

pub unsafe fn miopenGetSoftMarginLossForwardWorkspaceSize(
    h: miopenHandle_t,
    i_desc: miopenTensorDescriptor_t,
    t_desc: miopenTensorDescriptor_t,
    o_desc: miopenTensorDescriptor_t,
    reduction: miopenLossReductionMode_t::Type,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        crate::handle::handle(h)?;
        let (id, td, od) = (req(i_desc)?, req(t_desc)?, req(o_desc)?);
        check(id.lens == td.lens, "input and target lengths differ")?;
        loss_output(od, &id.lens, reduction)?;
        put(size, loss_workspace(id.elements(), reduction))
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSoftMarginLossForward(
    h: miopenHandle_t,
    i_desc: miopenTensorDescriptor_t,
    input: *const c_void,
    t_desc: miopenTensorDescriptor_t,
    target: *const c_void,
    o_desc: miopenTensorDescriptor_t,
    output: *mut c_void,
    reduction: miopenLossReductionMode_t::Type,
    workspace: *mut c_void,
    workspace_size: usize,
) -> Status {
    run(h, |h| {
        let (id, td, od) = (req(i_desc)?, req(t_desc)?, req(o_desc)?);
        check(!input.is_null() && !target.is_null() && !output.is_null(), "null tensor")?;
        check(id.dtype == td.dtype && id.dtype == od.dtype, "types differ")?;
        check(id.lens == td.lens, "input and target lengths differ")?;
        loss_output(od, &id.lens, reduction)?;
        let n = id.elements();
        let reduced = reduction != MIOPEN_LOSS_REDUCTION_NONE;
        check(!reduced || (!workspace.is_null() && workspace_size >= loss_workspace(n, reduction)), "workspace")?;
        let (ia, ta, oa) = (of(id, input)?, of(td, target)?, of(od, output)?);
        let scale = if reduction == MIOPEN_LOSS_REDUCTION_MEAN { 1.0 / n as f64 } else { 1.0 };
        // SAFETY: the tensors' memory and the workspace checked above.
        unsafe {
            loss_passes(
                h,
                "soft_margin_fwd",
                id.dtype,
                n,
                &args![ia.t, ia.p, ta.t, ta.p],
                oa,
                workspace as u64,
                reduced,
                scale,
            )
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSoftMarginLossBackward(
    h: miopenHandle_t,
    i_desc: miopenTensorDescriptor_t,
    input: *const c_void,
    t_desc: miopenTensorDescriptor_t,
    target: *const c_void,
    g_desc: miopenTensorDescriptor_t,
    g: *const c_void,
    d_desc: miopenTensorDescriptor_t,
    d: *mut c_void,
    reduction: miopenLossReductionMode_t::Type,
) -> Status {
    run(h, |h| {
        let (id, td, gd, dd) = (req(i_desc)?, req(t_desc)?, req(g_desc)?, req(d_desc)?);
        check(![input, target, g, d.cast_const()].iter().any(|p| p.is_null()), "null tensor")?;
        check(id.dtype == td.dtype && id.dtype == gd.dtype && id.dtype == dd.dtype, "types differ")?;
        check(id.lens == td.lens && id.lens == dd.lens, "lengths differ")?;
        check(reduction <= MIOPEN_LOSS_REDUCTION_MEAN, "bad reduction")?;
        check(gd.lens == id.lens || gd.elements() == 1, "output gradient lengths")?;
        let n = id.elements();
        let scale = if reduction == MIOPEN_LOSS_REDUCTION_MEAN { 1.0 / n as f32 } else { 1.0 };
        let (ia, ta, ga, da) = (of(id, input)?, of(td, target)?, of(gd, g)?, of(dd, d)?);
        let name = format!("soft_margin_bwd{}", suffix(id.dtype)?);
        // SAFETY: the tensors' memory.
        unsafe {
            if n > 0 {
                crate::kernels::launch(
                    &LOSS,
                    h,
                    &name,
                    linear(n as u64),
                    &args![ia.t, ia.p, ta.t, ta.p, ga.t, ga.p, da.t, da.p, scale],
                )?;
            }
        }
        Ok(())
    })
}

/// Checks a multi-margin loss's tensors; its sample count.
fn multi_margin_check(
    i: &TensorDesc,
    t: &TensorDesc,
    w: &TensorDesc,
    o: &TensorDesc,
    p: c_long,
    reduction: u32,
) -> R<usize> {
    check(i.lens.len() == 2, "input is not {N, C}")?;
    let (n, c) = (i.lens[0], i.lens[1]);
    check(t.lens == [n], "target is not {N}")?;
    check(t.dtype == miopenInt64, "target is not int64")?;
    check(w.lens == [c], "weight is not {C}")?;
    check(i.dtype == w.dtype && i.dtype == o.dtype, "types differ")?;
    check(p == 1 || p == 2, "p is neither 1 nor 2")?;
    loss_output(o, &[n], reduction)?;
    Ok(n)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetMultiMarginLossForwardWorkspaceSize(
    h: miopenHandle_t,
    i_desc: miopenTensorDescriptor_t,
    t_desc: miopenTensorDescriptor_t,
    w_desc: miopenTensorDescriptor_t,
    o_desc: miopenTensorDescriptor_t,
    p: c_long,
    _margin: f32,
    reduction: miopenLossReductionMode_t::Type,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        crate::handle::handle(h)?;
        let n = multi_margin_check(req(i_desc)?, req(t_desc)?, req(w_desc)?, req(o_desc)?, p, reduction)?;
        put(size, loss_workspace(n, reduction))
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenMultiMarginLossForward(
    h: miopenHandle_t,
    i_desc: miopenTensorDescriptor_t,
    input: *const c_void,
    t_desc: miopenTensorDescriptor_t,
    target: *const c_void,
    w_desc: miopenTensorDescriptor_t,
    weight: *const c_void,
    o_desc: miopenTensorDescriptor_t,
    output: *mut c_void,
    p: c_long,
    margin: f32,
    reduction: miopenLossReductionMode_t::Type,
    workspace: *mut c_void,
    workspace_size: usize,
) -> Status {
    run(h, |h| {
        let (id, td, wd, od) = (req(i_desc)?, req(t_desc)?, req(w_desc)?, req(o_desc)?);
        check(![input, target, weight, output.cast_const()].iter().any(|p| p.is_null()), "null tensor")?;
        let n = multi_margin_check(id, td, wd, od, p, reduction)?;
        let reduced = reduction != MIOPEN_LOSS_REDUCTION_NONE;
        check(!reduced || (!workspace.is_null() && workspace_size >= loss_workspace(n, reduction)), "workspace")?;
        let (ia, ta, wa, oa) = (of(id, input)?, of(td, target)?, of(wd, weight)?, of(od, output)?);
        let scale = if reduction == MIOPEN_LOSS_REDUCTION_MEAN { 1.0 / n as f64 } else { 1.0 };
        // SAFETY: the tensors' memory and the workspace checked above.
        unsafe {
            loss_passes(
                h,
                "multi_margin",
                id.dtype,
                n,
                &args![ia.t, ia.p, ta.t, ta.p, wa.t, wa.p, p, margin],
                oa,
                workspace as u64,
                reduced,
                scale,
            )
        }
    })
}

/// The rows of a reduction of `x` along `dim`: `x` with that dimension's length 1, and the dimension's stride and
/// length. `y` must have `x`'s lengths without the dimension, or with it as 1.
fn rows(x: &TensorDesc, dim: i32, y: &TensorDesc) -> R<(TensorInfo, i64, i64)> {
    check(dim >= 0 && (dim as usize) < x.lens.len(), "dim out of range")?;
    let dim = dim as usize;
    let mut kept = x.lens.clone();
    kept[dim] = 1;
    let mut removed = x.lens.clone();
    removed.remove(dim);
    check(
        y.lens == kept || y.lens == removed || (removed.is_empty() && y.elements() == 1),
        "output lengths are not the input's without the dimension",
    )?;
    check(x.lens[dim] > 0, "empty dimension")?;
    Ok((TensorInfo::new(&kept, &x.strides)?, x.strides[dim] as i64, x.lens[dim] as i64))
}

pub unsafe fn miopenGetReduceCalculationWorkspaceSize(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    dim: i32,
    op: miopenReduceCalculationOp_t::Type,
    y_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        crate::handle::handle(h)?;
        let (xd, yd) = (req(x_desc)?, req(y_desc)?);
        check(matches!(op, MIOPEN_REDUCE_CALCULATION_PROD | MIOPEN_REDUCE_CALCULATION_SUM), "bad op")?;
        rows(xd, dim, yd)?;
        put(size, 0)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenReduceCalculationForward(
    h: miopenHandle_t,
    nan: miopenReduceCalculationNanPropagation_t::Type,
    _workspace: *mut c_void,
    _workspace_size: usize,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    dim: i32,
    op: miopenReduceCalculationOp_t::Type,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
) -> Status {
    run(h, |h| {
        let (xd, yd) = (req(x_desc)?, req(y_desc)?);
        check(!x.is_null() && !y.is_null(), "null tensor")?;
        check(matches!(op, MIOPEN_REDUCE_CALCULATION_PROD | MIOPEN_REDUCE_CALCULATION_SUM), "bad op")?;
        check(xd.dtype == yd.dtype, "types differ")?;
        let (base, stride, len) = rows(xd, dim, yd)?;
        let (xp, ya) = (x as u64, of(yd, y)?);
        let (op, keep) = (op as c_int, c_int::from(nan == MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN));
        let name = format!("reduce_calc{}", suffix(xd.dtype)?);
        let n = base.numel();
        // SAFETY: the tensors' memory.
        unsafe {
            if n > 0 {
                crate::kernels::launch(
                    &LOSS,
                    h,
                    &name,
                    linear(n),
                    &args![base, xp, stride, len, ya.t, ya.p, op, keep],
                )?;
            }
        }
        Ok(())
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenReduceExtremeForward(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    dim: i32,
    op: miopenReduceExtremeOp_t::Type,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    i_desc: miopenTensorDescriptor_t,
    indices: *mut c_void,
) -> Status {
    run(h, |h| {
        let xd = req(x_desc)?;
        check(!x.is_null(), "null x")?;
        check((MIOPEN_REDUCE_EXTREME_ARGMIN..=MIOPEN_REDUCE_EXTREME_MAX).contains(&op), "bad op")?;
        let values = matches!(op, MIOPEN_REDUCE_EXTREME_MIN | MIOPEN_REDUCE_EXTREME_MAX);
        check(!values || !y.is_null(), "min and max need y")?;
        check(!indices.is_null(), "null indices")?;
        let (ya, yd) = arg(y_desc, y)?;
        let (ia, idd) = arg(i_desc, indices)?;
        let idd = idd.ok_or(crate::entry::BAD_PARM)?;
        check(idd.dtype == miopenInt32, "indices are not int32")?;
        let (base, stride, len) = rows(xd, dim, idd)?;
        if let Some(yd) = yd.filter(|_| ya.p != 0) {
            check(yd.dtype == xd.dtype, "types differ")?;
            rows(xd, dim, yd)?;
        }
        let xp = x as u64;
        let name = format!("reduce_ext{}", suffix(xd.dtype)?);
        let (n, op) = (base.numel(), op as c_int);
        // SAFETY: the tensors' memory.
        unsafe {
            if n > 0 {
                crate::kernels::launch(
                    &LOSS,
                    h,
                    &name,
                    linear(n),
                    &args![base, xp, stride, len, ya.t, ya.p, ia.t, ia.p, op],
                )?;
            }
        }
        Ok(())
    })
}
