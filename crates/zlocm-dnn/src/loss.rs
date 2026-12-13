//! MIOpen's soft margin and multi-class margin losses and its sum/product and extreme reductions along one
//! dimension, as `kernels/new_loss.cu`. Tensors may have any strides. A summed or averaged loss takes MIOpen's
//! workspace and phases: each item's loss as a float, then sums of 256 floats a pass.

use crate::entry::{R, Status, check, status};
use crate::handle::Handle;
use crate::kernels::{TensorInfo, linear, suffix};
use crate::newop::{Arg, arg, blocks, of, put, req, run};
use crate::tensor::{TensorDesc, type_size};
use std::ffi::{c_int, c_long, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenLossReductionMode_t::*;
use zlocm_dnn_sys::miopenReduceCalculationNanPropagation_t::*;
use zlocm_dnn_sys::miopenReduceCalculationOp_t::*;
use zlocm_dnn_sys::miopenReduceExtremeOp_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::{Kernels, args};

/// `kernels/new_loss.cu`.
pub(crate) static LOSS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/new_loss.fatbin")));

const THREADS: u32 = 256;

/// The workspace a loss over `n` items reduced by `reduction` takes (forward_softmarginloss.cpp:263-275,
/// forward_multimarginloss.cpp:305-317): none unreduced, else `MultiBufferWorkspaceTraits` of a float per item and
/// a float per 256 items.
fn loss_workspace(n: usize, reduction: u32) -> usize {
    if reduction == MIOPEN_LOSS_REDUCTION_NONE { 0 } else { crate::newop::multi_buffer(&[n * 4, n.div_ceil(256) * 4]) }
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

/// Runs a loss's first pass `name` over `items` (whose last arguments are its output, the workspace and the item
/// count dividing each item for the mean, 0 otherwise) and, when reduced, MIOpen's second phase
/// (forward_softmarginloss.cpp:101-157, 219-239; forward_multimarginloss.cpp:130-188, 261-281): while more than 256
/// floats are left, ReduceSumFLOATACCUM adds each 256 into the other buffer of the workspace, then ReduceSum adds
/// the last ones into the output.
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
    reduction: u32,
) -> R {
    let sfx = suffix(dtype)?;
    let reduced = reduction != MIOPEN_LOSS_REDUCTION_NONE;
    let mean_n = if reduction == MIOPEN_LOSS_REDUCTION_MEAN { items as u64 } else { 0 };
    let ws = if reduced { ws } else { 0 };
    let mut a = head.to_vec();
    a.extend_from_slice(&args![out.t, out.p, ws, mean_n]);
    // SAFETY: the caller's.
    unsafe {
        if items > 0 {
            crate::kernels::launch(&LOSS, h, &format!("{name}{sfx}"), linear(items as u64), &a)?;
        }
        if reduced {
            let (mut src, mut dst) = (ws, ws + crate::newop::multi_buffer(&[items * 4]) as u64);
            let mut n = items;
            while n > THREADS as usize {
                let len = n as i64;
                blocks(&LOSS, h, "loss_reduce", n.div_ceil(THREADS as usize) as u64, THREADS, &args![src, dst, len])?;
                std::mem::swap(&mut src, &mut dst);
                n = n.div_ceil(THREADS as usize);
            }
            let len = n as i64;
            blocks(&LOSS, h, &format!("loss_finish{sfx}"), 1, THREADS, &args![src, len, out.t, out.p])?;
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
        // Every element by its own index in each tensor, at any rank (docs/ARCHITECTURE.md, MIOpen's deviations).
        let (ia, ta, oa) = (of(id, input)?, of(td, target)?, of(od, output)?);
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
                reduction,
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
        // The mean's gradient divides each item by n as a float (MIOpenSoftMarginLoss.cpp:104).
        let mean_n = if reduction == MIOPEN_LOSS_REDUCTION_MEAN { n as u64 } else { 0 };
        // Every element by its own index in each tensor, at any rank (docs/ARCHITECTURE.md, MIOpen's deviations); an
        // output gradient of one element is read once.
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
                    &args![ia.t, ia.p, ta.t, ta.p, ga.t, ga.p, da.t, da.p, mean_n],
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
                reduction,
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

/// The workspace MIOpen's ReduceCalculationForward asks for, which zlocm's kernel leaves unused: SumForward's or
/// ProdForward's `GetWorkspaceSize` (solver/reduce/forward_sum.cpp:255-275, forward_prod.cpp:255-275), a partial
/// result of each output per split of the reduced dimension ([`crate::newop::parallelism`]) in x's type, or 0
/// unsplit; `SIZE_MAX` when the solver does not apply (reducecalculation.cpp:53-55, 66-68): x and y of one type, both
/// contiguous, not reducing the last dimension, and not a problem MIOpen leaves to ROCm's PyTorch.
pub unsafe fn miopenGetReduceCalculationWorkspaceSize(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    dim: i32,
    op: miopenReduceCalculationOp_t::Type,
    y_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        let h = crate::handle::handle(h)?;
        let (xd, yd) = (req(x_desc)?, req(y_desc)?);
        check(matches!(op, MIOPEN_REDUCE_CALCULATION_PROD | MIOPEN_REDUCE_CALCULATION_SUM), "bad op")?;
        rows(xd, dim, yd)?;
        let (len, outputs) = (xd.lens[dim as usize], yd.elements());
        let cus = crate::newop::compute_units(h)?;
        let split = crate::newop::parallelism(cus, outputs, len);
        // IsImprovementOverROCm (include/miopen/reduce/utils.hpp:72-91): split, fewer than 64 * `need` values
        // and rows longer than 64 is left to ROCm's PyTorch.
        let rocm = split.is_some() && outputs * len < 256 * cus * 4 * 64 && len > 64;
        let applies = xd.dtype == yd.dtype
            && xd.is_contiguous()
            && yd.is_contiguous()
            && dim as usize != xd.lens.len() - 1
            && !rocm;
        let bytes = if applies { split.unwrap_or(0) * outputs * type_size(xd.dtype) } else { usize::MAX };
        put(size, bytes)
    })())
}

/// SumForward's and ProdForward's `IsApplicable` (solver/reduce/forward_sum.cpp:44-60, forward_prod.cpp:44-60 of
/// MIOpen 7.2.4), the only solvers of ReduceCalculationForward: x and y of one type, then a valid dimension and y's
/// lengths x's without it (both `miopenStatusBadParm`, include/miopen/reduce/problem_description.hpp:214-245),
/// then both contiguous, not the last dimension reduced, and not a problem left to ROCm's PyTorch
/// (`IsImprovementOverROCm`, include/miopen/reduce/utils.hpp:66-91); a failed condition is
/// `miopenStatusNotImplemented` ("No solver found", find_solution.hpp:482). The kernels build for half, float and
/// bfloat16 only; another type fails to compile (`miopenStatusUnknownError`).
fn reduce_calc_applicable(h: &mut Handle, xd: &TensorDesc, dim: i32, yd: &TensorDesc) -> R {
    if xd.dtype != yd.dtype {
        return Err(miopenStatusNotImplemented);
    }
    check(dim >= 0 && (dim as usize) < xd.lens.len(), "dim out of range")?;
    let dim = dim as usize;
    if xd.lens.len() > 1 {
        let kept: Vec<usize> = xd.lens.iter().enumerate().filter(|&(i, _)| i != dim).map(|(_, &l)| l).collect();
        check(yd.lens.len() >= kept.len() && yd.lens[..kept.len()] == kept[..], "y lengths are not x's without dim")?;
    }
    let (len, outputs) = (xd.lens[dim], yd.elements());
    let cus = crate::newop::compute_units(h)?;
    let rocm = crate::newop::parallelism(cus, outputs, len).is_some() && outputs * len < 256 * cus * 4 * 64 && len > 64;
    if !xd.is_contiguous() || !yd.is_contiguous() || dim == xd.lens.len() - 1 || rocm {
        return Err(miopenStatusNotImplemented);
    }
    if !matches!(xd.dtype, miopenHalf | miopenFloat | miopenBFloat16) {
        return Err(miopenStatusUnknownError);
    }
    Ok(())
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
        // An op other than sum and product: reducecalculation.cpp:139.
        if !matches!(op, MIOPEN_REDUCE_CALCULATION_PROD | MIOPEN_REDUCE_CALCULATION_SUM) {
            return Err(miopenStatusUnsupportedOp);
        }
        reduce_calc_applicable(h, xd, dim, yd)?;
        check(!x.is_null() && !y.is_null(), "null tensor")?;
        let (base, stride, len) = rows(xd, dim, yd)?;
        let (xp, ya) = (x as u64, of(yd, y)?);
        // NaNs propagate unless MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN skips them. Deliberately not MIOpen
        // 7.2.4's kernels, which zero them when asked to propagate them (MIOpenReduceCalculation.cpp:61-64, 103-106).
        let (op, nan_skip) = (op as c_int, c_int::from(nan != MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN));
        // SumForward's and ProdForward's split into partials (forward_sum.cpp:81-83, reduce/utils.hpp:49-65).
        let cus = crate::newop::compute_units(h)?;
        let split = crate::newop::parallelism(cus, yd.elements(), len as usize).unwrap_or(0) as i64;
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
                    &args![base, xp, stride, len, ya.t, ya.p, op, nan_skip, split],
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
