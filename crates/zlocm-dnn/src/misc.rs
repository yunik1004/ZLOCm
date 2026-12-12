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
static MISC: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/new_misc.fatbin")));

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

/// MIOpen's `get_inner_expanded_tv<5>`: the tensor's lengths and strides, padded with ones.
fn view5(t: &TensorDesc) -> R<View5> {
    applicable(t.lens.len() <= 5 && t.vector == 1, "more than 5 dimensions")?;
    let mut v = View5::default();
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
        let ws = getitem_workspace(&idx);
        check(count == 0 || (!workspace.is_null() && workspace_size >= ws), "workspace too small")?;
        let dy_tv = view5(dyd)?;
        let mut dx_tv = view5(dxd)?;
        for s in slices.chunks(4) {
            let (d, start, mut end, step) = (s[0], s[1], s[2], s[3]);
            check((0..5).contains(&d) && step > 0, "bad slice")?;
            let d = d as usize;
            if end > dx_tv.size[d] as i32 {
                end = dx_tv.size[d] as i32;
            }
            let len = end - start;
            dx_tv.size[d] = ((len + step - 1) / step).max(0) as u64;
            dx_tv.stride[d] *= step as u64;
        }
        let start_dim = dims.first().copied().unwrap_or(0);
        let index_count = count as i32;
        let dim_info_offset = if count > 0 { count as i32 * idx[0].lens[0] as i32 } else { 0 };
        let ws_p = workspace as u64;
        let (ed, ep) = (opt(error_desc)?, error as u64);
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
        let (dyp, dxp, offset) = (dy as u64, dx as u64, offset as i32);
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
        applicable(xd.dtype == yd.dtype && cd.dtype == xd.dtype && sd.dtype == xd.dtype, "types differ")?;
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

pub unsafe fn miopenGetPReLUBackwardWorkspaceSize(
    h: miopenHandle_t,
    x_desc: miopenTensorDescriptor_t,
    w_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        crate::handle::handle(h)?;
        prelu_shape(req(x_desc)?, req(w_desc)?)?;
        put(size, 0)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenPReLUBackward(
    h: miopenHandle_t,
    _workspace: *mut c_void,
    _workspace_size: usize,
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
        let (channels, inner) = prelu_shape(xd, wd)?;
        let (dxa, dxd) = arg(dx_desc, dx)?;
        let (dwa, dwd) = arg(dw_desc, dw)?;
        if let Some(d) = dxd.filter(|_| dxa.p != 0) {
            check(d.lens == xd.lens && d.dtype == xd.dtype, "input gradient differs from the input")?;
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
                blocks(
                    &MISC,
                    h,
                    &format!("prelu_dw{sfx}"),
                    channels as u64,
                    256,
                    &args![xa.t, xa.p, ga.t, ga.p, dwa.t, dwa.p, channels, inner],
                )?;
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
        applicable(xd.dtype == yd.dtype && xd.dtype != miopenDouble, "types")?;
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
        applicable(xd.dtype == gd.dtype && xd.dtype == dxd.dtype && xd.dtype != miopenDouble, "types")?;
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
