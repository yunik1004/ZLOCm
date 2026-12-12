//! Sparse refactorization (csrrf_*): bundling and splitting LU factors, the analysis recorded in the rfinfo, the
//! LU and Cholesky refactorizations on the analysed pattern, and the solve, by this crate's kernels (cuSOLVER's Rf
//! is gone from CUDA 13).

use super::aux::RfInfo;
use super::common::*;
use crate::Ctx;
use crate::run::{RF, Sizes};
use zlocm_rocsolver_sys::rocsolver_rfinfo_mode_::*;
use zlocm_rocsolver_sys::{rocblas_handle, rocsolver_rfinfo};

pub fn csrrf_sumlu<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nnz_l: i64,
    ptr_l: Ints,
    ind_l: Ints,
    val_l: Buf<T>,
    nnz_u: i64,
    ptr_u: Ints,
    ind_u: Ints,
    val_u: Buf<T>,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    _batch: i64,
) -> Status {
    crate::ck!(
        handle,
        true,
        n >= 0 && nnz_l >= n && nnz_u >= 0,
        has(&ptr_l)
            && has(&ptr_u)
            && has(&ptr_t)
            && (nnz_l == 0 || (has(&ind_l) && has(&val_l)))
            && (nnz_u == 0 || (has(&ind_u) && has(&val_u)))
            && (nnz_l - n + nnz_u == 0 || (has(&ind_t) && has(&val_t)))
    );
    let run = crate::start!(handle, 0);
    st(run.launch(&RF, "sumlu", T::P, 1, &args![n, ptr_l, ind_l, val_l, ptr_u, ind_u, val_u, ptr_t, ind_t, val_t]))
}

pub fn csrrf_splitlu<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    ptr_l: Ints,
    ind_l: Ints,
    val_l: Buf<T>,
    ptr_u: Ints,
    ind_u: Ints,
    val_u: Buf<T>,
    _batch: i64,
) -> Status {
    crate::ck!(
        handle,
        true,
        n >= 0 && nnz_t >= 0,
        has(&ptr_t)
            && has(&ptr_l)
            && has(&ptr_u)
            && (nnz_t == 0 || (has(&ind_t) && has(&val_t)))
            && (n == 0 || (has(&ind_l) && has(&val_l)))
            && (nnz_t == 0 || (has(&ind_u) && has(&val_u)))
    );
    let run = crate::start!(handle, 0);
    st(run.launch(&RF, "splitlu", T::P, 1, &args![n, ptr_t, ind_t, val_t, ptr_l, ind_l, val_l, ptr_u, ind_u, val_u]))
}

/// The rfinfo behind the handle (checked by the caller to be valid or null).
fn info<'a>(rfinfo: rocsolver_rfinfo) -> Option<&'a mut RfInfo> {
    // SAFETY: an info of rocsolver_create_rfinfo, or null.
    unsafe { rfinfo.cast::<RfInfo>().as_mut() }
}

pub fn csrrf_analysis<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nrhs: i64,
    nnz_m: i64,
    ptr_m: Ints,
    ind_m: Ints,
    val_m: Buf<T>,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_p: Ints,
    piv_q: Ints,
    b: Buf<T>,
    ldb: i64,
    rfinfo: rocsolver_rfinfo,
    _batch: i64,
) -> Status {
    let lu = info(rfinfo).is_none_or(|r| r.mode == rocsolver_rfinfo_mode_lu);
    crate::ck!(
        handle,
        true,
        n >= 0 && nnz_m >= 0 && nnz_t >= 0 && nrhs >= 0 && ldb >= n,
        !rfinfo.is_null()
            && has(&ptr_m)
            && has(&ptr_t)
            && (nnz_m == 0 || (has(&ind_m) && has(&val_m)))
            && (nnz_t == 0 || (has(&ind_t) && has(&val_t)))
            && (n * nrhs == 0 || has(&b))
            && (n == 0 || ((!lu || has(&piv_p)) && has(&piv_q)))
    );
    let _run = crate::start!(handle, 0);
    let Some(r) = info(rfinfo) else { return rocblas_status_invalid_pointer };
    // The kernels need no symbolic analysis beyond the pattern itself: the info records that one was done, in
    // which mode, for which order and pattern size.
    r.analysed = Some((n, nnz_t));
    r.analysed_mode = r.mode;
    rocblas_status_success
}

/// The rfinfo's state for a refactorization or solve in `mode`: analysed in that mode.
fn ready(rfinfo: rocsolver_rfinfo, mode: u32) -> bool {
    info(rfinfo).is_some_and(|r| r.analysed.is_some() && r.analysed_mode == mode && r.mode == mode)
}

fn refact<T: Elem>(
    handle: rocblas_handle,
    chol: bool,
    n: i64,
    nnz_a: i64,
    ptr_a: Ints,
    ind_a: Ints,
    val_a: Buf<T>,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_p: Ints,
    piv_q: Ints,
    rfinfo: rocsolver_rfinfo,
) -> Status {
    crate::ck!(
        handle,
        true,
        n >= 0 && nnz_a >= 0 && nnz_t >= 0,
        !rfinfo.is_null()
            && has(&ptr_a)
            && has(&ptr_t)
            && (n == 0 || ((chol || has(&piv_p)) && has(&piv_q)))
            && (nnz_a == 0 || (has(&ind_a) && has(&val_a)))
            && (nnz_t == 0 || (has(&ind_t) && has(&val_t)))
    );
    let mut sz = Sizes::default();
    sz.work::<i32>(n, 1);
    let mut run = crate::start!(handle, sz.0);
    if n == 0 {
        return rocblas_status_success;
    }
    let mode = if chol { rocsolver_rfinfo_mode_cholesky } else { rocsolver_rfinfo_mode_lu };
    if !ready(rfinfo, mode) {
        return rocblas_status_internal_error;
    }
    let w = run.work::<i32>(n, 1);
    st(run.launch(
        &RF,
        "refact",
        T::P,
        1,
        &args![chol as i32, n, ptr_a, ind_a, val_a, ptr_t, ind_t, val_t, piv_p, piv_q, w],
    ))
}

pub fn csrrf_refactlu<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nnz_a: i64,
    ptr_a: Ints,
    ind_a: Ints,
    val_a: Buf<T>,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_p: Ints,
    piv_q: Ints,
    rfinfo: rocsolver_rfinfo,
    _batch: i64,
) -> Status {
    refact(handle, false, n, nnz_a, ptr_a, ind_a, val_a, nnz_t, ptr_t, ind_t, val_t, piv_p, piv_q, rfinfo)
}

pub fn csrrf_refactchol<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nnz_a: i64,
    ptr_a: Ints,
    ind_a: Ints,
    val_a: Buf<T>,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_q: Ints,
    rfinfo: rocsolver_rfinfo,
    _batch: i64,
) -> Status {
    refact(handle, true, n, nnz_a, ptr_a, ind_a, val_a, nnz_t, ptr_t, ind_t, val_t, Ints::null(), piv_q, rfinfo)
}

pub fn csrrf_solve<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nrhs: i64,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_p: Ints,
    piv_q: Ints,
    b: Buf<T>,
    ldb: i64,
    rfinfo: rocsolver_rfinfo,
    _batch: i64,
) -> Status {
    let chol = info(rfinfo).is_some_and(|r| r.mode == rocsolver_rfinfo_mode_cholesky);
    crate::ck!(
        handle,
        true,
        n >= 0 && nrhs >= 0 && nnz_t >= 0 && ldb >= n,
        !rfinfo.is_null()
            && has(&ptr_t)
            && (nnz_t == 0 || (has(&ind_t) && has(&val_t)))
            && (n == 0 || ((chol || has(&piv_p)) && has(&piv_q)))
            && (n * nrhs == 0 || has(&b))
    );
    let mut sz = Sizes::default();
    sz.work::<T>(n * nrhs, 1);
    let mut run = crate::start!(handle, sz.0);
    if n == 0 || nrhs == 0 {
        return rocblas_status_success;
    }
    let mode = if chol { rocsolver_rfinfo_mode_cholesky } else { rocsolver_rfinfo_mode_lu };
    if !ready(rfinfo, mode) {
        return rocblas_status_internal_error;
    }
    let w = run.work::<T>(n * nrhs, 1);
    st(run.launch(&RF, "rfsolve", T::P, 1, &args![chol as i32, n, nrhs, ptr_t, ind_t, val_t, piv_p, piv_q, b, ldb, w]))
}
