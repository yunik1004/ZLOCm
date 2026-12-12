//! Sparse level 1 (a sparse vector `xVal`, `xInd` against a dense `y`), which cuSPARSE 12 dropped: zlocm's kernels,
//! on the handle's stream, scalars by its pointer mode.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::nv::{Ctx, Scalar, Status, ensure, kernel, status};
use std::ffi::c_int;
use zlocm_kernels::args;
use zlocm_sparse_sys::hipsparseIndexBase_t::*;
use zlocm_sparse_sys::*;

type Base = hipsparseIndexBase_t::Type;

fn base(b: Base) -> Result<i32, Status> {
    match b {
        HIPSPARSE_INDEX_BASE_ZERO => Ok(0),
        HIPSPARSE_INDEX_BASE_ONE => Ok(1),
        _ => Err(zlocm_sparse_sys::hipsparseStatus_t::HIPSPARSE_STATUS_INVALID_VALUE),
    }
}

/// The context of a level-1 call on `nnz` entries: `None` when there is nothing to do.
fn begin(handle: hipsparseHandle_t, nnz: c_int, b: Base) -> Result<Option<(Ctx, i32)>, Status> {
    let ctx = Ctx::new(handle)?;
    ensure(nnz >= 0)?;
    let b = base(b)?;
    Ok((nnz > 0).then_some((ctx, b)))
}

unsafe fn axpyi<T: Scalar>(
    handle: hipsparseHandle_t,
    nnz: c_int,
    alpha: *const T,
    x: *const T,
    ind: *const c_int,
    y: *mut T,
    b: Base,
) -> Result<(), Status> {
    let Some((ctx, b)) = begin(handle, nnz, b)? else { return Ok(()) };
    ensure(!alpha.is_null() && !x.is_null() && !ind.is_null() && !y.is_null())?;
    // SAFETY: the caller's pointers, valid for the pointer mode and `nnz` entries.
    unsafe {
        let (ad, ah) = ctx.scalar(alpha);
        ctx.launch(&kernel::<T>("axpyi"), nnz as u64, &args![nnz, ad, ah, x, ind, y, b])
    }
}

/// `x = y[ind]`, zeroing `y[ind]` when `zero`.
unsafe fn gthr<T: Scalar>(
    handle: hipsparseHandle_t,
    nnz: c_int,
    y: *const T,
    x: *mut T,
    ind: *const c_int,
    b: Base,
    zero: bool,
) -> Result<(), Status> {
    let Some((ctx, b)) = begin(handle, nnz, b)? else { return Ok(()) };
    ensure(!x.is_null() && !ind.is_null() && !y.is_null())?;
    let z = zero as i32;
    // SAFETY: as in `axpyi`.
    unsafe { ctx.launch(&kernel::<T>("gthr"), nnz as u64, &args![nnz, y, x, ind, b, z]) }
}

unsafe fn sctr<T: Scalar>(
    handle: hipsparseHandle_t,
    nnz: c_int,
    x: *const T,
    ind: *const c_int,
    y: *mut T,
    b: Base,
) -> Result<(), Status> {
    let Some((ctx, b)) = begin(handle, nnz, b)? else { return Ok(()) };
    ensure(!x.is_null() && !ind.is_null() && !y.is_null())?;
    // SAFETY: as in `axpyi`.
    unsafe { ctx.launch(&kernel::<T>("sctr"), nnz as u64, &args![nnz, x, ind, y, b]) }
}

/// `result = sum (conj) x * y[ind]`, to a host or a device pointer by the pointer mode (a host result waits).
unsafe fn doti<T: Scalar>(
    handle: hipsparseHandle_t,
    nnz: c_int,
    x: *const T,
    ind: *const c_int,
    y: *const T,
    result: *mut T,
    b: Base,
    conj: bool,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(nnz >= 0 && !result.is_null())?;
    let b = base(b)?;
    let cj = conj as i32;
    let tmp = ctx.scratch(size_of::<T>())?;
    let r: *mut T = if ctx.device { result } else { tmp.ptr() };
    let shape = zlocm_kernels::Shape { grid: (1, 1, 1), block: (256, 1, 1), shared: 0 };
    // SAFETY: as in `axpyi`; `r` holds one T.
    unsafe {
        ctx.launch_shape(&kernel::<T>("doti"), shape, &args![nnz, x, ind, y, b, cj, r])?;
        if !ctx.device {
            *result = ctx.read(r)?;
        }
    }
    Ok(())
}

/// The Givens rotation of `x` and `y[ind]` by `c` and `s`.
#[allow(clippy::too_many_arguments)]
unsafe fn roti<T: Scalar>(
    handle: hipsparseHandle_t,
    nnz: c_int,
    x: *mut T,
    ind: *const c_int,
    y: *mut T,
    c: *const T,
    s: *const T,
    b: Base,
) -> Result<(), Status> {
    let Some((ctx, b)) = begin(handle, nnz, b)? else { return Ok(()) };
    ensure(!x.is_null() && !ind.is_null() && !y.is_null() && !c.is_null() && !s.is_null())?;
    // SAFETY: as in `axpyi`.
    unsafe {
        let ((cd, ch), (sd, sh)) = (ctx.scalar(c), ctx.scalar(s));
        ctx.launch(&kernel::<T>("roti"), nnz as u64, &args![nnz, x, ind, y, cd, ch, sd, sh, b])
    }
}

macro_rules! typed {
    ($($t:ty: $axpyi:ident $doti:ident $gthr:ident $gthrz:ident $sctr:ident;)*) => {$(
        pub unsafe fn $axpyi(h: hipsparseHandle_t, nnz: c_int, alpha: *const $t, xVal: *const $t,
            xInd: *const c_int, y: *mut $t, idxBase: Base) -> Status {
            status(unsafe { axpyi(h, nnz, alpha, xVal, xInd, y, idxBase) })
        }
        pub unsafe fn $doti(h: hipsparseHandle_t, nnz: c_int, xVal: *const $t, xInd: *const c_int, y: *const $t,
            result: *mut $t, idxBase: Base) -> Status {
            status(unsafe { doti(h, nnz, xVal, xInd, y, result, idxBase, false) })
        }
        pub unsafe fn $gthr(h: hipsparseHandle_t, nnz: c_int, y: *const $t, xVal: *mut $t, xInd: *const c_int,
            idxBase: Base) -> Status {
            status(unsafe { gthr(h, nnz, y, xVal, xInd, idxBase, false) })
        }
        pub unsafe fn $gthrz(h: hipsparseHandle_t, nnz: c_int, y: *mut $t, xVal: *mut $t, xInd: *const c_int,
            idxBase: Base) -> Status {
            status(unsafe { gthr(h, nnz, y, xVal, xInd, idxBase, true) })
        }
        pub unsafe fn $sctr(h: hipsparseHandle_t, nnz: c_int, xVal: *const $t, xInd: *const c_int, y: *mut $t,
            idxBase: Base) -> Status {
            status(unsafe { sctr(h, nnz, xVal, xInd, y, idxBase) })
        }
    )*};
}

typed! {
    f32: hipsparseSaxpyi hipsparseSdoti hipsparseSgthr hipsparseSgthrz hipsparseSsctr;
    f64: hipsparseDaxpyi hipsparseDdoti hipsparseDgthr hipsparseDgthrz hipsparseDsctr;
    hipComplex: hipsparseCaxpyi hipsparseCdoti hipsparseCgthr hipsparseCgthrz hipsparseCsctr;
    hipDoubleComplex: hipsparseZaxpyi hipsparseZdoti hipsparseZgthr hipsparseZgthrz hipsparseZsctr;
}

pub unsafe fn hipsparseCdotci(
    h: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const hipComplex,
    xInd: *const c_int,
    y: *const hipComplex,
    result: *mut hipComplex,
    idxBase: Base,
) -> Status {
    status(unsafe { doti(h, nnz, xVal, xInd, y, result, idxBase, true) })
}

pub unsafe fn hipsparseZdotci(
    h: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const hipDoubleComplex,
    xInd: *const c_int,
    y: *const hipDoubleComplex,
    result: *mut hipDoubleComplex,
    idxBase: Base,
) -> Status {
    status(unsafe { doti(h, nnz, xVal, xInd, y, result, idxBase, true) })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipsparseSroti(
    h: hipsparseHandle_t,
    nnz: c_int,
    xVal: *mut f32,
    xInd: *const c_int,
    y: *mut f32,
    c: *const f32,
    s: *const f32,
    idxBase: Base,
) -> Status {
    status(unsafe { roti(h, nnz, xVal, xInd, y, c, s, idxBase) })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipsparseDroti(
    h: hipsparseHandle_t,
    nnz: c_int,
    xVal: *mut f64,
    xInd: *const c_int,
    y: *mut f64,
    c: *const f64,
    s: *const f64,
    idxBase: Base,
) -> Status {
    status(unsafe { roti(h, nnz, xVal, xInd, y, c, s, idxBase) })
}
