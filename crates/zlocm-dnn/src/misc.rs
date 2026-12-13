//! MIOpen's concatenation, getitem backward, rotary embedding, PReLU backward, GLU and k-th value, as
//! `kernels/new_misc.cu`. Inputs may have any strides, except getitem's, which follows MIOpen's five-dimensional
//! views (`tensor_view_t<5>`) and its index workspace exactly.

use crate::entry::{R, Status, check, status};
use crate::kernels::{TensorInfo, linear, suffix};
use crate::newop::{applicable, arg, blocks, numel, of, opt, put, req, run};
use crate::tensor::{TensorDesc, type_size};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::{Kernels, args};

/// `kernels/new_misc.cu`.
pub(crate) static MISC: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/new_misc.fatbin")));

/// Launches a grid-stride kernel over `n` elements.
///
/// # Safety
/// As `kernels::launch`.
unsafe fn elementwise(h: &crate::handle::Handle, name: &str, n: u64, a: &[*const c_void]) -> R {
    if n == 0 {
        return Ok(());
    }
    // SAFETY: the caller's.
    unsafe { crate::kernels::launch(&MISC, h, name, linear(n), a) }
}

pub unsafe fn miopenCatForward(
    h: miopenHandle_t,
    count: i32,
    x_descs: *const miopenTensorDescriptor_t,
    xs: *const *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    dim: i32,
) -> Status {
    run(h, |h| {
        let yd = req(y_desc)?;
        check(!y.is_null(), "null y")?;
        check(dim >= 0 && (dim as usize) < yd.lens.len(), "dim out of range")?;
        let dim = dim as usize;
        // SAFETY: `count` descriptors and pointers (the API's contract).
        let (descs, ptrs) = unsafe { (crate::tensor::slice(x_descs, count)?, crate::tensor::slice(xs, count)?) };
        let xds = descs.iter().map(|&d| req(d)).collect::<R<Vec<_>>>()?;
        let mut total = 0;
        for x in &xds {
            check(x.dtype == yd.dtype, "types differ")?;
            check(x.lens.len() == yd.lens.len(), "lengths differ")?;
            for (j, (&a, &b)) in x.lens.iter().zip(&yd.lens).enumerate() {
                check(j == dim || a == b, "lengths differ")?;
            }
            total += x.lens[dim];
        }
        check(total == yd.lens[dim], "lengths differ")?;
        // MIOpen 7.2.4's one cat solver (projects/miopen/src/solver/cat/forward_cat.cpp:41-72).
        applicable(xds.len() <= 8, "more than 8 inputs")?;
        applicable(xds.iter().all(|x| x.is_packed()) && yd.is_packed(), "unpacked tensors")?;
        applicable(yd.elements() >= 1_000_000, "output under 1000000 elements")?;
        let es = type_size(yd.dtype);
        let mut off = 0;
        for (x, &p) in xds.iter().zip(ptrs) {
            let mut lens = yd.lens.clone();
            lens[dim] = x.lens[dim];
            let dst = TensorInfo::new(&lens, &yd.strides)?;
            let dp = y as u64 + (off * yd.strides[dim] * es) as u64;
            off += x.lens[dim];
            if p.is_null() {
                continue;
            }
            let src = TensorInfo::of(x)?;
            let (sp, esize) = (p as u64, es as c_int);
            // SAFETY: the input's memory and the output's slice for it.
            unsafe { elementwise(h, "copy_elems", src.numel(), &args![src, sp, dst, dp, esize])? };
        }
        Ok(())
    })
}

/// MIOpen's `tensor_view_t<5>`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct View5 {
    stride: [u64; 5],
    size: [u64; 5],
}

/// MIOpen's `get_inner_expanded_tv<5>`: the tensor's lengths and strides, padded with ones; no dimension, all zero.
/// Past five dimensions MIOpen's view addresses the wrong elements and leaves the tensor; zlocm refuses them
/// (`miopenStatusBadParm`).
fn view5(t: &TensorDesc) -> R<View5> {
    applicable(t.vector == 1, "vectorized tensor")?;
    check(t.lens.len() <= 5, "getitem: more than 5 dimensions")?;
    let mut v = View5::default();
    if t.lens.is_empty() {
        return Ok(v);
    }
    for i in 0..5 {
        if i < t.lens.len() {
            v.stride[i] = t.strides[i] as u64;
            v.size[i] = t.lens[i] as u64;
        } else {
            v.stride[i] = if i == 0 { 1 } else { v.stride[i - 1] };
            v.size[i] = 1;
        }
    }
    Ok(v)
}

/// The workspace getitem's index building takes: every index value, then the indexed dimensions.
fn getitem_workspace(indexes: &[&TensorDesc]) -> usize {
    match indexes.first() {
        Some(first) => (indexes.len() * first.elements() + indexes.len()) * type_size(first.dtype),
        None => 0,
    }
}

/// The index descriptors of a getitem.
///
/// # Safety
/// `descs` is null or has `count` descriptors.
unsafe fn index_descs<'a>(count: u32, descs: *const miopenTensorDescriptor_t) -> R<Vec<&'a TensorDesc>> {
    if count == 0 {
        return Ok(Vec::new());
    }
    check(!descs.is_null(), "null index descriptors")?;
    // SAFETY: the caller's.
    let descs = unsafe { std::slice::from_raw_parts(descs, count as usize) };
    let v = descs.iter().map(|&d| req(d)).collect::<R<Vec<_>>>()?;
    for d in &v {
        check(d.lens == v[0].lens, "index lengths differ")?;
        applicable(matches!(d.dtype, miopenInt32 | miopenInt64) && d.dtype == v[0].dtype, "index type")?;
    }
    Ok(v)
}

pub unsafe fn miopenGetGetitemWorkspaceSize(
    h: miopenHandle_t,
    count: u32,
    descs: *const miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        crate::handle::handle(h)?;
        // SAFETY: the API's contract.
        let v = unsafe { index_descs(count, descs) }?;
        put(size, getitem_workspace(&v))
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetitemBackward(
    h: miopenHandle_t,
    workspace: *mut c_void,
    workspace_size: usize,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    count: u32,
    index_descs_p: *const miopenTensorDescriptor_t,
    indexes: *const *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    error_desc: miopenTensorDescriptor_t,
    error: *mut c_void,
    dim_count: u32,
    dims: *const i32,
    slice_count: u32,
    slices: *const i32,
    offset: u32,
) -> Status {
    run(h, |h| {
        let (dyd, dxd) = (req(dy_desc)?, req(dx_desc)?);
        check(!dy.is_null() && !dx.is_null(), "null dy or dx")?;
        // SAFETY: the API's contract for each array.
        let idx = unsafe { index_descs(count, index_descs_p) }?;
        check(dim_count == 0 || !dims.is_null(), "null dims")?;
        check(slice_count == 0 || !slices.is_null(), "null slices")?;
        check(count == 0 || !indexes.is_null(), "null indexes")?;
        check(count <= dim_count, "fewer dims than indexes")?;
        // MIOpen 7.2.4's one getitem solver (projects/miopen/src/solver/getitem/backward_getitem.cpp:44-66).
        applicable(dyd.dtype == dxd.dtype, "dy and dx types differ")?;
        // SAFETY: as above.
        let dims =
            if dim_count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(dims, dim_count as usize) } };
        let slices = if slice_count == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(slices, 4 * slice_count as usize) }
        };
        let ptrs = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(indexes, count as usize) } };
        for &d in dims {
            check(d >= 0 && (d as usize) < dxd.lens.len(), "dim out of range")?;
        }
        // MIOpen's kernel places index j's values at dimension dims[0] + j of dx and takes dy's later dimensions
        // in order after them (MIOpenGetitem.cpp:96-113); other orders address wrong elements, so zlocm refuses them.
        for (j, &d) in dims.iter().enumerate().take(count as usize) {
            check(d == dims[0] + j as i32, "indexed dims not consecutive")?;
        }
        // Its `IsLargeIndex`: dy's length over dx's at most 400 along each dimension indexed.
        let ratio_ok = |&d: &i32| dyd.lens.get(d as usize).is_none_or(|&l| l / dxd.lens[d as usize].max(1) <= 400);
        applicable(dims.iter().all(ratio_ok), "dy over 400 times dx")?;
        let ws = getitem_workspace(&idx);
        check(count == 0 || (!workspace.is_null() && workspace_size >= ws), "workspace too small")?;
        let dy_tv = view5(dyd)?;
        let mut dx_tv = view5(dxd)?;
        // A slice start..end by step of a dimension: dx's elements start, start + step, ... (MIOpen's `slice_tv`
        // drops `start`, tensor_view_utils.hpp:66-80; zlocm starts there).
        let mut dx_at = dx as u64;
        for s in slices.chunks(4) {
            let (d, start, mut end, step) = (s[0], s[1], s[2], s[3]);
            check(d >= 0 && (d as usize) < dxd.lens.len() && step > 0 && start >= 0, "bad slice")?;
            let d = d as usize;
            if end > dx_tv.size[d] as i32 {
                end = dx_tv.size[d] as i32;
            }
            let len = end - start;
            dx_at += start as u64 * dx_tv.stride[d] * type_size(dxd.dtype) as u64;
            dx_tv.size[d] = ((len + step - 1) / step).max(0) as u64;
            dx_tv.stride[d] *= step as u64;
        }
        let start_dim = dims.first().copied().unwrap_or(0);
        let index_count = count as i32;
        // The workspace holds each index's values, element by element, then the indexed dimensions
        // (`getitem_workspace`); MIOpen places the dimensions after count times the first length only, over the values
        // of a multi-dimensional index (backward_getitem.cpp:182-183).
        let values = idx.first().map_or(0, |d| d.elements());
        check(count as usize * values < i32::MAX as usize, "getitem: index too large")?;
        let dim_info_offset = (count as usize * values) as i32;
        if count > 0 {
            // dy's position along the first indexed dimension selects the index value (MIOpenGetitem.cpp:98-106).
            let along = dyd.lens.get(start_dim as usize).copied().unwrap_or(1);
            check(along <= values, "dy longer than the index along its dimension")?;
        }
        if count == 0 || start_dim != 0 {
            check(dy_tv.size[0] + offset as u64 <= dx_tv.size[0], "offset leaves dx")?;
        }
        let ws_p = workspace as u64;
        let (ed, ep) = (opt(error_desc)?, error as u64);
        if !error.is_null() {
            let e = ed.ok_or(crate::entry::BAD_PARM)?;
            check(e.elements() >= count as usize, "error tensor smaller than the indexes")?;
            check(matches!(e.dtype, miopenInt32 | miopenInt64 | miopenFloat), "error tensor type")?;
        }
        let err_kind: c_int = match ed.map(|e| e.dtype) {
            Some(miopenInt64) => 1,
            Some(miopenFloat) => 2,
            _ => 0,
        };
        let isfx = if idx.first().is_some_and(|d| d.dtype == miopenInt64) { "i64" } else { "i32" };
        for (i, (d, &p)) in idx.iter().zip(ptrs).enumerate() {
            check(!p.is_null(), "null index")?;
            let index_tv = view5(d)?;
            let index_dim = dims[i];
            let dim_size = dxd.lens[dims[i] as usize] as i32;
            let (dim_offset, pp) = (i as i32, p as u64);
            let n = d.elements() as u64;
            // SAFETY: the index, the workspace sized above, and the error tensor.
            unsafe {
                blocks(
                    &MISC,
                    h,
                    &format!("getitem_build_{isfx}"),
                    n.div_ceil(256),
                    256,
                    &args![
                        pp,
                        ws_p,
                        ep,
                        err_kind,
                        index_dim,
                        index_count,
                        dim_size,
                        index_tv,
                        dim_offset,
                        dim_info_offset
                    ],
                )?;
            }
        }
        let name = format!("getitem_bwd_{isfx}{}", suffix(dyd.dtype)?);
        let (dyp, dxp, offset) = (dy as u64, dx_at, offset as i32);
        let n = dyd.elements() as u64;
        // SAFETY: dy, the workspace and dx.
        unsafe {
            blocks(
                &MISC,
                h,
                &name,
                n.div_ceil(256),
                256,
                &args![dyp, ws_p, dxp, start_dim, index_count, dy_tv, dx_tv, dim_info_offset, offset],
            )
        }
    })
}

#[allow(clippy::too_many_arguments)]
unsafe fn rope(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    c_desc: miopenTensorDescriptor_t,
    c: *const c_void,
    s_desc: miopenTensorDescriptor_t,
    s: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    backward: c_int,
) -> Status {
    run(h, |h| {
        let (xd, cd, sd, yd) = (req(x_desc)?, req(c_desc)?, req(s_desc)?, req(y_desc)?);
        check(![x, c, s, y.cast_const()].iter().any(|p| p.is_null()), "null tensor")?;
        check(xd.lens == yd.lens, "x and y lengths differ")?;
        check(cd.lens == sd.lens, "cos and sin lengths differ")?;
        // MIOpen 7.2.4's RoPE solvers (projects/miopen/src/solver/rope/forward_rope.cpp:42-52, backward_rope.cpp):
        // IsSameType of x and y only (include/miopen/rope/problem_description.hpp:72-79), IsAllContiguous of all
        // four. The kernel reads cos and sin as x's type; zlocm refuses (BadParm) ones whose memory is smaller.
        applicable(xd.dtype == yd.dtype, "x and y types differ")?;
        applicable([xd, cd, sd, yd].iter().all(|d| d.is_contiguous()), "non-contiguous tensor")?;
        for d in [cd, sd] {
            check(d.bytes() >= d.elements() * crate::tensor::type_size(xd.dtype), "cos or sin smaller than read")?;
        }
        let rotary = cd.elements() as i64;
        let (xa, ca, sa, ya) = (of(xd, x)?, of(cd, c)?, of(sd, s)?, of(yd, y)?);
        let name = format!("rope{}", suffix(xd.dtype)?);
        // SAFETY: the tensors' memory.
        unsafe {
            elementwise(
                h,
                &name,
                xa.t.numel(),
                &args![xa.t, xa.p, ca.t, ca.p, sa.t, sa.p, ya.t, ya.p, rotary, backward],
            )
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRoPEForward(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    c_desc: miopenTensorDescriptor_t,
    c: *const c_void,
    s_desc: miopenTensorDescriptor_t,
    s: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
) -> Status {
    // SAFETY: the caller's arguments.
    unsafe { rope(h, x_desc, x, c_desc, c, s_desc, s, y_desc, y, 0) }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRoPEBackward(
    h: miopenHandle_t,
    dy_desc: miopenTensorDescriptor_t,
    dy: *const c_void,
    c_desc: miopenTensorDescriptor_t,
    c: *const c_void,
    s_desc: miopenTensorDescriptor_t,
    s: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
) -> Status {
    // SAFETY: the caller's arguments.
    unsafe { rope(h, dy_desc, dy, c_desc, c, s_desc, s, dx_desc, dx, 1) }
}

/// PReLU's weight count and the elements a channel spans: one weight for all, or one per channel (dimension 1).
fn prelu_shape(x: &TensorDesc, w: &TensorDesc) -> R<(usize, usize)> {
    check(w.lens.len() == 1, "weight must have 1 dimension")?;
    let n = w.elements();
    if n == 1 {
        return Ok((1, 1));
    }
    check(x.lens.len() > 1 && x.lens[1] == n, "weight length is neither 1 nor the channels")?;
    Ok((n, numel(&x.lens[2..])))
}

/// The workspace MIOpen's PReLUBackward asks for and zlocm's kernels use as its do: SingleWeightBackward's
/// float per element and per 256 elements as `MultiBufferWorkspaceTraits`
/// (solver/prelu/backward_prelu_single_weight.cpp:48-54, 194-199) for one weight, MultiWeightsBackward's float per
/// element (backward_prelu_multi_weights.cpp:171-178) otherwise; for a vector length over 5 neither solver applies
/// and the query answers `SIZE_MAX` (prelu.cpp:46-48).
fn prelu_workspace(x: &TensorDesc, weights: usize) -> usize {
    let n = x.elements();
    // Both solvers refuse a vector length over 5 (backward_prelu_single_weight.cpp:61, multi_weights.cpp:50).
    if x.vector > 5 {
        usize::MAX
    } else if weights == 1 {
        crate::newop::multi_buffer(&[n * 4, n.div_ceil(256) * 4])
    } else {
        n * 4
    }
}

pub unsafe fn miopenGetPReLUBackwardWorkspaceSize(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    w_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        crate::handle::handle(h)?;
        let x = req(x_desc)?;
        let (weights, _) = prelu_shape(x, req(w_desc)?)?;
        put(size, prelu_workspace(x, weights))
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenPReLUBackward(
    h: miopenHandle_t,
    workspace: *mut c_void,
    workspace_size: usize,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    g_desc: miopenTensorDescriptor_t,
    g: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    dw_desc: miopenTensorDescriptor_t,
    dw: *mut c_void,
) -> Status {
    run(h, |h| {
        let (xd, wd, gd) = (req(x_desc)?, req(w_desc)?, req(g_desc)?);
        check(!x.is_null() && !w.is_null() && !g.is_null(), "null input, weight or output gradient")?;
        check(xd.dtype == wd.dtype, "input and weight types differ")?;
        check(gd.lens == xd.lens, "output gradient lengths differ")?;
        // Every element by its own index in each tensor, at any rank (docs/ARCHITECTURE.md, MIOpen's deviations), the
        // weight of an element that of its index along dimension 1 (kernels/MIOpenPReLU.cpp:50-58).
        let (channels, inner) = prelu_shape(xd, wd)?;
        let (mut dxa, dxd) = arg(dx_desc, dx)?;
        let (dwa, dwd) = arg(dw_desc, dw)?;
        if let Some(d) = dxd.filter(|_| dxa.p != 0) {
            check(d.lens == xd.lens && d.dtype == xd.dtype, "input gradient differs from the input")?;
            dxa = of(d, dx)?;
        }
        if let Some(d) = dwd.filter(|_| dwa.p != 0) {
            check(d.lens == wd.lens && d.dtype == wd.dtype, "weight gradient differs from the weight")?;
        }
        applicable(gd.dtype == xd.dtype, "output gradient type differs")?;
        let (xa, wa, ga) = (of(xd, x)?, of(wd, w)?, of(gd, g)?);
        let sfx = suffix(xd.dtype)?;
        let (channels, inner) = (channels as i64, inner as i64);
        // SAFETY: the tensors' memory.
        unsafe {
            if dxa.p != 0 {
                elementwise(
                    h,
                    &format!("prelu_dx{sfx}"),
                    xa.t.numel(),
                    &args![xa.t, xa.p, wa.t, wa.p, ga.t, ga.p, dxa.t, dxa.p, channels, inner],
                )?;
            }
            if dwa.p != 0 {
                // MIOpen's two phases through its workspace: per-element gradients, then its reductions.
                let need = prelu_workspace(xd, channels as usize);
                check(!workspace.is_null() && workspace_size >= need, "PReLU backward: workspace too small")?;
                let ws = workspace as u64;
                let n = xa.t.numel();
                elementwise(h, &format!("prelu_collect{sfx}"), n, &args![xa.t, xa.p, ga.t, ga.p, ws])?;
                if channels == 1 {
                    let (mut a, mut b) = (ws, ws + ((n as usize) * 4).next_multiple_of(256) as u64);
                    let mut size = n;
                    while size > 256 {
                        blocks(&MISC, h, "prelu_reduce_acc", size.div_ceil(256), 256, &args![a, b, size])?;
                        size = size.div_ceil(256);
                        std::mem::swap(&mut a, &mut b);
                    }
                    blocks(&MISC, h, &format!("prelu_reduce_out{sfx}"), 1, 256, &args![a, dwa.t, dwa.p, size])?;
                } else {
                    // Outer and inner sizes of the descriptor's own lengths, not the view's
                    // (backward_prelu_multi_weights.cpp:155-158).
                    let (numel, outer) = (channels as u64, (xd.lens[0] as u64).max(1));
                    let inner = xd.elements() as u64 / outer / numel;
                    let a = args![ws, dwa.t, dwa.p, numel, inner, outer];
                    // Reduce1dSum's blocks of a wavefront (backward_prelu_multi_weights.cpp:38, 91-96).
                    blocks(&MISC, h, &format!("prelu_reduce_1d{sfx}"), numel, 64, &a)?;
                }
            }
        }
        Ok(())
    })
}

/// The two halves of `x` along `dim` as views of the halved lengths: (first, second).
fn halves(x: &TensorDesc, p: *const c_void, dim: usize) -> R<(TensorInfo, u64, TensorInfo, u64)> {
    let mut lens = x.lens.clone();
    check(lens[dim].is_multiple_of(2), "the split dimension is odd")?;
    lens[dim] /= 2;
    let t = TensorInfo::new(&lens, &x.strides)?;
    let second = p as u64 + (lens[dim] * x.strides[dim] * x.type_size()) as u64;
    Ok((t, p as u64, t, second))
}

pub unsafe fn miopenGLUForward(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    dim: u32,
) -> Status {
    run(h, |h| {
        let (xd, yd) = (req(x_desc)?, req(y_desc)?);
        check(!x.is_null() && !y.is_null(), "null tensor")?;
        let dim = dim as usize;
        check(dim < xd.lens.len(), "dim out of range")?;
        let mut half = xd.lens.clone();
        half[dim] /= 2;
        check(yd.lens == half, "output lengths are not the input's halved")?;
        check(xd.dtype == yd.dtype, "types differ")?;
        // MIOpen 7.2.4's GLU solver (projects/miopen/src/solver/glu/forward_glu.cpp:45-60).
        applicable(xd.is_contiguous() && yd.is_contiguous(), "non-contiguous tensor")?;
        applicable(dim == 0 && matches!(xd.dtype, miopenFloat | miopenHalf | miopenBFloat16), "dimension or type")?;
        let (at, ap, bt, bp) = halves(xd, x, dim)?;
        let ya = of(yd, y)?;
        let name = format!("glu_fwd{}", suffix(xd.dtype)?);
        // SAFETY: the tensors' memory.
        unsafe { elementwise(h, &name, ya.t.numel(), &args![at, ap, bt, bp, ya.t, ya.p]) }
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGLUBackward(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    g_desc: miopenTensorDescriptor_t,
    g: *const c_void,
    dx_desc: miopenTensorDescriptor_t,
    dx: *mut c_void,
    dim: u32,
) -> Status {
    run(h, |h| {
        let (xd, gd, dxd) = (req(x_desc)?, req(g_desc)?, req(dx_desc)?);
        check(!x.is_null() && !g.is_null() && !dx.is_null(), "null tensor")?;
        let dim = dim as usize;
        check(dim < xd.lens.len(), "dim out of range")?;
        let mut half = xd.lens.clone();
        half[dim] /= 2;
        check(gd.lens == half && dxd.lens == xd.lens, "lengths")?;
        check(xd.dtype == gd.dtype && xd.dtype == dxd.dtype, "types differ")?;
        // MIOpen 7.2.4's GLU solver (projects/miopen/src/solver/glu/backward_glu.cpp).
        applicable([xd, gd, dxd].iter().all(|d| d.is_contiguous()), "non-contiguous tensor")?;
        applicable(dim == 0 && matches!(xd.dtype, miopenFloat | miopenHalf | miopenBFloat16), "dimension or type")?;
        let (at, ap, bt, bp) = halves(xd, x, dim)?;
        let (dat, dap, dbt, dbp) = halves(dxd, dx, dim)?;
        let ga = of(gd, g)?;
        let name = format!("glu_bwd{}", suffix(xd.dtype)?);
        // SAFETY: the tensors' memory.
        unsafe { elementwise(h, &name, ga.t.numel(), &args![at, ap, bt, bp, ga.t, ga.p, dat, dap, dbt, dbp]) }
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenKthvalueForward(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    i_desc: miopenTensorDescriptor_t,
    indices: *mut usize,
    k: usize,
    dim: i32,
    keep_dim: bool,
) -> Status {
    run(h, |h| {
        let (xd, yd, id) = (req(x_desc)?, req(y_desc)?, req(i_desc)?);
        check(!x.is_null() && !y.is_null() && !indices.is_null(), "null tensor")?;
        // A negative dim counts from the last (kthvalue.cpp:49-51; the header's default -1).
        let dim = if dim < 0 { dim + xd.lens.len() as i32 } else { dim };
        check(dim >= 0 && (dim as usize) < xd.lens.len(), "dim doesn't exist")?;
        let dim = dim as usize;
        check(k >= 1 && k <= xd.lens[dim], "k out of range")?;
        check(xd.dtype == yd.dtype, "input and output types differ")?;
        check(yd.lens == id.lens, "output and indices lengths differ")?;
        if xd.lens.len() > 1 {
            let mut want: Vec<usize> = xd.lens.clone();
            if keep_dim {
                want[dim] = 1;
            } else {
                want.remove(dim);
            }
            check(yd.lens == want, "output lengths")?;
        }
        // MIOpen 7.2.4's one kthvalue solver (projects/miopen/src/solver/kthvalue/forward_kthvalue.cpp:42-60).
        let (n, len, stride) = (xd.lens.len(), xd.lens[dim], xd.strides[dim]);
        applicable(n >= 2 && stride == 1 && len >= 300, "not an improvement over ROCm")?;
        applicable(n <= 5, "more than 5 dimensions")?;
        let mut base_lens = xd.lens.clone();
        base_lens[dim] = 1;
        let base = TensorInfo::new(&base_lens, &xd.strides)?;
        let rows = numel(&base_lens) as u64;
        let (stride, len, k) = (xd.strides[dim] as i64, xd.lens[dim] as i64, k as u64);
        let (xp, ya, ia) = (x as u64, of(yd, y)?, of(id, indices.cast())?);
        let name = format!("kthvalue{}", suffix(xd.dtype)?);
        // SAFETY: the tensors' memory.
        unsafe { blocks(&MISC, h, &name, rows, 256, &args![base, xp, stride, len, k, ya.t, ya.p, ia.t, ia.p]) }
    })
}
