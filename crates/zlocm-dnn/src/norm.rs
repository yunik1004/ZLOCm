//! MIOpen's layer normalizations (plain, fused with an addition, T5's) and group normalization, as
//! `kernels/new_norm.cu`. The modes say whether weight and bias apply (`MIOPEN_ELEMENTWISE_AFFINE*` modes: ones and
//! zeros instead). Tensors may have any strides; a row is the last dimensions from `normalized_dim` on, and mean and
//! rstd hold one value a row in the data type. The backward passes need no workspace.

use crate::entry::{R, Status, check, status};
use crate::kernels::suffix;
use crate::newop::{Arg, applicable, arg, blocks, numel, put, req, run};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenNormMode_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::{Kernels, args};

/// `kernels/new_norm.cu`.
static NORM: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/new_norm.fatbin")));

const THREADS: u32 = 256;

/// The rows (product of the first `dim` lengths) and the row length (the rest) of `lens`.
fn split(lens: &[usize], dim: usize) -> (usize, usize) {
    (numel(&lens[..dim]), numel(&lens[dim..]))
}

/// The normalized dimension of `x`: in [0, dimensions].
fn norm_dim(x: &[usize], d: i32) -> R<usize> {
    applicable(d >= 0 && d as usize <= x.len(), "normalized dim out of range")?;
    Ok(d as usize)
}

/// Checks an optional per-row or per-element tensor: present ones have `n` elements and the data type `t`.
fn sized(a: Option<&crate::tensor::TensorDesc>, p: *const c_void, n: usize, t: u32, what: &str) -> R {
    if let (Some(d), false) = (a, p.is_null()) {
        check(d.elements() == n, what)?;
        applicable(d.dtype == t, "tensor types differ")?;
    }
    Ok(())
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
        let (xd, yd) = (req(x_desc)?, req(y_desc)?);
        check(!x.is_null() && !y.is_null(), "null x or y")?;
        applicable(xd.dtype == yd.dtype, "x and y types differ")?;
        applicable(xd.lens == yd.lens, "x and y lengths differ")?;
        let dim = norm_dim(&xd.lens, dim)?;
        let (outer, inner) = split(&xd.lens, dim);
        let (xa, ya) = (crate::newop::of(xd, x)?, crate::newop::of(yd, y)?);
        let x2a = match x2 {
            Some((d, p)) => {
                let x2d = req(d)?;
                check(!p.is_null(), "null x2")?;
                applicable(x2d.lens == xd.lens && x2d.dtype == xd.dtype, "x2 differs from x")?;
                crate::newop::of(x2d, p)?
            }
            None => Arg::default(),
        };
        let (wa, wd) = if affine { arg(w_desc, w)? } else { (Arg::default(), None) };
        let (ba, bd) = if affine { arg(b_desc, b)? } else { (Arg::default(), None) };
        if affine {
            check(!w.is_null() && !b.is_null(), "null weight or bias")?;
        }
        sized(wd, w, inner, xd.dtype, "weight length")?;
        sized(bd, b, inner, xd.dtype, "bias length")?;
        let (ma, md) = arg(m_desc, mean)?;
        let (ra, rd) = arg(r_desc, rstd)?;
        sized(md, mean, outer, xd.dtype, "mean length")?;
        sized(rd, rstd, outer, xd.dtype, "rstd length")?;
        let name = format!("ln_fwd{}", suffix(xd.dtype)?);
        let (inner, affine) = (inner as i64, i32::from(affine));
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says.
        unsafe {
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

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetLayerNormBackwardWorkspaceSize(
    h: miopenHandle_t,
    _mode: miopenNormMode_t::Type,
    dy_desc: miopenTensorDescriptor_t,
    x_desc: miopenTensorDescriptor_t,
    _w_desc: miopenTensorDescriptor_t,
    _m_desc: miopenTensorDescriptor_t,
    _r_desc: miopenTensorDescriptor_t,
    dim: i32,
    dx_desc: miopenTensorDescriptor_t,
    _dw_desc: miopenTensorDescriptor_t,
    _db_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        crate::handle::handle(h)?;
        let (dyd, xd, dxd) = (req(dy_desc)?, req(x_desc)?, req(dx_desc)?);
        applicable(dyd.dtype == dxd.dtype && dyd.lens == dxd.lens && xd.lens == dyd.lens, "dy, x and dx differ")?;
        norm_dim(&xd.lens, dim)?;
        put(size, 0)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenLayerNormBackward(
    h: miopenHandle_t,
    mode: miopenNormMode_t::Type,
    _workspace: *mut c_void,
    _workspace_size: usize,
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
        let (xd, dxd) = (req(x_desc)?, req(dx_desc)?);
        check(!x.is_null() && !mean.is_null() && !rstd.is_null(), "null x, mean or rstd")?;
        let (dya, dyd) = arg(dy_desc, dy)?;
        if let Some(dyd) = dyd {
            applicable(dyd.dtype == dxd.dtype && dyd.lens == dxd.lens, "dy and dx differ")?;
        }
        applicable(xd.lens == dxd.lens && xd.dtype == dxd.dtype, "x and dx differ")?;
        let dim = norm_dim(&xd.lens, dim)?;
        let (outer, inner) = split(&xd.lens, dim);
        let xa = crate::newop::of(xd, x)?;
        let (wa, wd) = if affine { arg(w_desc, w)? } else { (Arg::default(), None) };
        if affine {
            check(!w.is_null(), "null weight")?;
        }
        sized(wd, w, inner, xd.dtype, "weight length")?;
        let (ma, md) = arg(m_desc, mean)?;
        let (ra, rd) = arg(r_desc, rstd)?;
        sized(md, mean, outer, xd.dtype, "mean length")?;
        sized(rd, rstd, outer, xd.dtype, "rstd length")?;
        let (dxa, _) = arg(dx_desc, dx)?;
        let (dwa, dwd) = arg(dw_desc, dw)?;
        let (dba, dbd) = arg(db_desc, db)?;
        sized(dwd, dw, inner, xd.dtype, "dw length")?;
        sized(dbd, db, inner, xd.dtype, "db length")?;
        let sfx = suffix(xd.dtype)?;
        let (inner_i, outer_i, affine) = (inner as i64, outer as i64, i32::from(affine));
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says.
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
                blocks(
                    &NORM,
                    h,
                    &format!("ln_bwd_wb{sfx}"),
                    inner as u64,
                    THREADS,
                    &args![
                        dya.t, dya.p, xa.t, xa.p, ma.t, ma.p, ra.t, ra.p, dwa.t, dwa.p, dba.t, dba.p, outer_i, inner_i
                    ],
                )?;
            }
        }
        Ok(())
    })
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
        let (xd, yd) = (req(x_desc)?, req(y_desc)?);
        check(!x.is_null() && !y.is_null(), "null x or y")?;
        applicable(xd.dtype == yd.dtype && xd.lens == yd.lens, "x and y differ")?;
        let (outer, inner) = split(&xd.lens, xd.lens.len() - 1);
        let (xa, ya) = (crate::newop::of(xd, x)?, crate::newop::of(yd, y)?);
        let (wa, wd) = if affine { arg(w_desc, w)? } else { (Arg::default(), None) };
        if affine {
            check(!w.is_null(), "null weight")?;
        }
        sized(wd, w, inner, xd.dtype, "weight length")?;
        let (ra, rd) = arg(r_desc, rstd)?;
        sized(rd, rstd, outer, xd.dtype, "rstd length")?;
        let name = format!("t5_fwd{}", suffix(xd.dtype)?);
        let (inner, affine) = (inner as i64, i32::from(affine));
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says.
        unsafe {
            blocks(
                &NORM,
                h,
                &name,
                outer as u64,
                THREADS,
                &args![xa.t, xa.p, wa.t, wa.p, ya.t, ya.p, ra.t, ra.p, eps, inner, affine],
            )
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetT5LayerNormBackwardWorkspaceSize(
    h: miopenHandle_t,
    _mode: miopenNormMode_t::Type,
    dy_desc: miopenTensorDescriptor_t,
    x_desc: miopenTensorDescriptor_t,
    _w_desc: miopenTensorDescriptor_t,
    _r_desc: miopenTensorDescriptor_t,
    dx_desc: miopenTensorDescriptor_t,
    _dw_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        crate::handle::handle(h)?;
        let (dyd, xd, dxd) = (req(dy_desc)?, req(x_desc)?, req(dx_desc)?);
        applicable(dyd.dtype == dxd.dtype && dyd.lens == dxd.lens && xd.lens == dyd.lens, "dy, x and dx differ")?;
        put(size, 0)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenT5LayerNormBackward(
    h: miopenHandle_t,
    mode: miopenNormMode_t::Type,
    _workspace: *mut c_void,
    _workspace_size: usize,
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
        let (xd, dxd) = (req(x_desc)?, req(dx_desc)?);
        check(!x.is_null() && !rstd.is_null(), "null x or rstd")?;
        let (dya, dyd) = arg(dy_desc, dy)?;
        if let Some(dyd) = dyd {
            applicable(dyd.dtype == dxd.dtype && dyd.lens == dxd.lens, "dy and dx differ")?;
        }
        applicable(xd.lens == dxd.lens && xd.dtype == dxd.dtype, "x and dx differ")?;
        let (outer, inner) = split(&xd.lens, xd.lens.len() - 1);
        let xa = crate::newop::of(xd, x)?;
        let (wa, wd) = if affine { arg(w_desc, w)? } else { (Arg::default(), None) };
        if affine {
            check(!w.is_null(), "null weight")?;
        }
        sized(wd, w, inner, xd.dtype, "weight length")?;
        let (ra, rd) = arg(r_desc, rstd)?;
        sized(rd, rstd, outer, xd.dtype, "rstd length")?;
        let (dxa, _) = arg(dx_desc, dx)?;
        let (dwa, dwd) = arg(dw_desc, dw)?;
        sized(dwd, dw, inner, xd.dtype, "dw length")?;
        let sfx = suffix(xd.dtype)?;
        let (inner_i, outer_i, affine) = (inner as i64, outer as i64, i32::from(affine));
        let none = Arg::default();
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says.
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
                blocks(
                    &NORM,
                    h,
                    &format!("ln_bwd_wb{sfx}"),
                    inner as u64,
                    THREADS,
                    &args![
                        dya.t, dya.p, xa.t, xa.p, none.t, none.p, ra.t, ra.p, dwa.t, dwa.p, none.t, none.p, outer_i,
                        inner_i
                    ],
                )?;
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
        let (xd, yd) = (req(x_desc)?, req(y_desc)?);
        check(!x.is_null() && !y.is_null(), "null x or y")?;
        check(xd.lens == yd.lens, "x and y lengths differ")?;
        check(xd.lens.len() >= 3, "x has fewer than 3 dimensions")?;
        let (n, c) = (xd.lens[0], xd.lens[1]);
        check(groups >= 1 && (c as u64).is_multiple_of(groups), "channels are not a multiple of the groups")?;
        applicable(xd.dtype == yd.dtype, "x and y types differ")?;
        let spatial = numel(&xd.lens[2..]);
        let rows = n * groups as usize;
        let (xa, ya) = (crate::newop::of(xd, x)?, crate::newop::of(yd, y)?);
        let (wa, wd) = if affine { arg(w_desc, w)? } else { (Arg::default(), None) };
        let (ba, bd) = if affine { arg(b_desc, b)? } else { (Arg::default(), None) };
        if affine {
            check(!w.is_null() && !b.is_null(), "null weight or bias")?;
        }
        sized(wd, w, c, xd.dtype, "weight length")?;
        sized(bd, b, c, xd.dtype, "bias length")?;
        let (ma, md) = arg(m_desc, mean)?;
        let (ra, rd) = arg(r_desc, rstd)?;
        if let (Some(m), Some(r)) = (md, rd) {
            applicable(m.dtype == r.dtype, "mean and rstd types differ")?;
        }
        sized(md, mean, rows, xd.dtype, "mean length")?;
        sized(rd, rstd, rows, xd.dtype, "rstd length")?;
        let name = format!("gn_fwd{}", suffix(xd.dtype)?);
        let (groups, c, spatial, affine) = (groups as i64, c as i64, spatial as i64, i32::from(affine));
        // SAFETY: each pointer is the device memory of its tensor, as the API's contract says.
        unsafe {
            blocks(
                &NORM,
                h,
                &name,
                rows as u64,
                THREADS,
                &args![
                    xa.t, xa.p, wa.t, wa.p, ba.t, ba.p, ya.t, ya.p, ma.t, ma.p, ra.t, ra.p, eps, groups, c, spatial,
                    affine
                ],
            )
        }
    })
}
