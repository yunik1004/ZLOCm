//! The 64-bit dense API (`hipsolverDnXgetrf`, ...) as AMD's `hipsolver_dense64.cpp` has it: the data types pick
//! rocSOLVER's `_64` routine (getrf and potrf in their `_info32` forms, potrs in its 32-bit one), the device workspace
//! is rocBLAS's as in the regular API, and the host workspace is unused. `hipsolverDnSetAdvOptions` is
//! `HIPSOLVER_STATUS_NOT_SUPPORTED`, as AMD's.
#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::roc::*;
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_solver_sys::hipDataType::*;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::*;

type I = c_int;

/// `hipsolverParams`: the function and algorithm (which AMD's hipSOLVER keeps but does not use).
struct Params {
    _func: u32,
    _alg: u32,
}

pub unsafe fn hipsolverDnCreateParams(info: *mut hipsolverDnParams_t) -> Hs {
    if info.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    let params = Params { _func: hipsolverDnFunction_t::HIPSOLVERDN_GETRF, _alg: hipsolverAlgMode_t::HIPSOLVER_ALG_0 };
    // SAFETY: the caller's pointer.
    unsafe { *info = Box::into_raw(Box::new(params)).cast() };
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverDnDestroyParams(info: hipsolverDnParams_t) -> Hs {
    if info.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: made by hipsolverDnCreateParams, the API's contract.
    drop(unsafe { Box::from_raw(info.cast::<Params>()) });
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverDnSetAdvOptions(_params: hipsolverDnParams_t, _func: u32, _alg: u32) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

/// The precision all of `types` name (0 to 3 for S, D, C, Z), if they agree on one AMD's hipSOLVER takes.
fn precision(types: &[u32]) -> Option<usize> {
    [HIP_R_32F, HIP_R_64F, HIP_C_32F, HIP_C_64F].iter().position(|&t| types.iter().all(|&x| x == t))
}

/// Calls `$f::<T>(args)` for the precision `$p` (see [`precision`]), or returns `HIPSOLVER_STATUS_INVALID_ENUM`.
macro_rules! by_precision {
    ($p:expr, $f:ident($($a:expr),*)) => {
        match $p {
            Some(0) => $f::<f32>($($a),*),
            Some(1) => $f::<f64>($($a),*),
            Some(2) => $f::<hipFloatComplex>($($a),*),
            Some(3) => $f::<hipDoubleComplex>($($a),*),
            _ => return HIPSOLVER_STATUS_INVALID_ENUM,
        }
    };
}

/// The checks of the `_bufferSize` functions, and their zeroed sizes.
unsafe fn begin(h: H, params: *mut c_void, device: *mut usize, host: *mut usize) -> Hs {
    if h.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if params.is_null() || device.is_null() || host.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointers.
    unsafe {
        *device = 0;
        *host = 0;
    }
    HIPSOLVER_STATUS_SUCCESS
}

/// The device workspace of a call (as the regular API's, in bytes).
unsafe fn workspace(h: H, work: *mut c_void, lwork: usize, size: impl FnOnce(&mut usize) -> Hs) -> Hs {
    if !work.is_null() && lwork != 0 {
        check_roc!(set_workspace(h, work, lwork));
    } else {
        let mut lwork = lwork;
        check!(size(&mut lwork));
        check_roc!(manage_workspace(h, lwork));
    }
    HIPSOLVER_STATUS_SUCCESS
}

// GEQRF

fn geqrf_64<T: Prec>(h: H, m: i64, n: i64, A: *mut c_void, lda: i64, tau: *mut c_void) -> St {
    call!(T: "geqrf_64"(h, m, n, A.cast::<T>(), lda, tau.cast::<T>()) as (H, i64, i64, *mut T, i64, *mut T))
}

pub unsafe fn hipsolverDnXgeqrf_bufferSize(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    m: i64,
    n: i64,
    dataTypeA: u32,
    _A: *const c_void,
    lda: i64,
    dataTypeTau: u32,
    _tau: *const c_void,
    computeType: u32,
    lworkOnDevice: *mut usize,
    lworkOnHost: *mut usize,
) -> Hs {
    check!(unsafe { begin(handle, params, lworkOnDevice, lworkOnHost) });
    let q = Query::start(handle);
    let p = precision(&[dataTypeA, dataTypeTau, computeType]);
    let st = status(by_precision!(p, geqrf_64(handle, m, n, null_mut(), lda, null_mut())));
    let sz = q.stop();
    // SAFETY: the caller's pointer, checked.
    unsafe { *lworkOnDevice = sz };
    st
}

pub unsafe fn hipsolverDnXgeqrf(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    m: i64,
    n: i64,
    dataTypeA: u32,
    A: *mut c_void,
    lda: i64,
    dataTypeTau: u32,
    tau: *mut c_void,
    computeType: u32,
    workOnDevice: *mut c_void,
    lworkOnDevice: usize,
    _workOnHost: *mut c_void,
    lworkOnHost: usize,
    devInfo: *mut I,
) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if params.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    check!(unsafe {
        workspace(handle, workOnDevice, lworkOnDevice, |l| {
            let mut host = lworkOnHost;
            hipsolverDnXgeqrf_bufferSize(
                handle,
                params,
                m,
                n,
                dataTypeA,
                A,
                lda,
                dataTypeTau,
                tau,
                computeType,
                l,
                &mut host,
            )
        })
    });
    check_roc!(zero_info(handle, devInfo, 1));
    let p = precision(&[dataTypeA, dataTypeTau, computeType]);
    status(by_precision!(p, geqrf_64(handle, m, n, A, lda, tau)))
}

// GETRF

fn getrf_info32<T: Prec>(h: H, m: i64, n: i64, A: *mut c_void, lda: i64, ipiv: *mut i64, info: *mut I) -> St {
    call!(T: "getrf_info32"(h, m, n, A.cast::<T>(), lda, ipiv, info) as (H, i64, i64, *mut T, i64, *mut i64, *mut I))
}

fn getrf_npvt_info32<T: Prec>(h: H, m: i64, n: i64, A: *mut c_void, lda: i64, info: *mut I) -> St {
    call!(T: "getrf_npvt_info32"(h, m, n, A.cast::<T>(), lda, info) as (H, i64, i64, *mut T, i64, *mut I))
}

fn getrf_sizes<T: Prec>(h: H, m: i64, n: i64, lda: i64) -> St {
    let st = getrf_info32::<T>(h, m, n, null_mut(), lda, null_mut(), null_mut());
    getrf_npvt_info32::<T>(h, m, n, null_mut(), lda, null_mut());
    st
}

pub unsafe fn hipsolverDnXgetrf_bufferSize(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    m: i64,
    n: i64,
    dataTypeA: u32,
    _A: *const c_void,
    lda: i64,
    computeType: u32,
    lworkOnDevice: *mut usize,
    lworkOnHost: *mut usize,
) -> Hs {
    check!(unsafe { begin(handle, params, lworkOnDevice, lworkOnHost) });
    let q = Query::start(handle);
    let p = precision(&[dataTypeA, computeType]);
    let st = status(by_precision!(p, getrf_sizes(handle, m, n, lda)));
    let sz = q.stop();
    // SAFETY: the caller's pointer, checked.
    unsafe { *lworkOnDevice = sz };
    st
}

pub unsafe fn hipsolverDnXgetrf(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    m: i64,
    n: i64,
    dataTypeA: u32,
    A: *mut c_void,
    lda: i64,
    devIpiv: *mut i64,
    computeType: u32,
    workOnDevice: *mut c_void,
    lworkOnDevice: usize,
    _workOnHost: *mut c_void,
    lworkOnHost: usize,
    devInfo: *mut I,
) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if params.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    check!(unsafe {
        workspace(handle, workOnDevice, lworkOnDevice, |l| {
            let mut host = lworkOnHost;
            hipsolverDnXgetrf_bufferSize(handle, params, m, n, dataTypeA, A, lda, computeType, l, &mut host)
        })
    });
    let p = precision(&[dataTypeA, computeType]);
    if !devIpiv.is_null() {
        status(by_precision!(p, getrf_info32(handle, m, n, A, lda, devIpiv, devInfo)))
    } else {
        status(by_precision!(p, getrf_npvt_info32(handle, m, n, A, lda, devInfo)))
    }
}

// GETRS

fn getrs_64<T: Prec>(
    h: H,
    op: u32,
    n: i64,
    nrhs: i64,
    A: *mut c_void,
    lda: i64,
    ipiv: *mut i64,
    B: *mut c_void,
    ldb: i64,
) -> St {
    call!(T: "getrs_64"(h, op, n, nrhs, A.cast::<T>(), lda, ipiv, B.cast::<T>(), ldb)
        as (H, u32, i64, i64, *mut T, i64, *mut i64, *mut T, i64))
}

/// `hipsolverInternalXgetrs_bufferSize`, which AMD's hipSOLVER does not export.
unsafe fn getrs_bufferSize(
    handle: H,
    params: *mut c_void,
    trans: u32,
    n: i64,
    nrhs: i64,
    dataTypeA: u32,
    lda: i64,
    dataTypeB: u32,
    ldb: i64,
    lwork: *mut usize,
) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if params.is_null() || lwork.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointer.
    unsafe { *lwork = 0 };
    let q = Query::start(handle);
    let p = precision(&[dataTypeA, dataTypeB]);
    let st = status(by_precision!(
        p,
        getrs_64(handle, cv!(conv::operation(trans)), n, nrhs, null_mut(), lda, null_mut(), null_mut(), ldb)
    ));
    let sz = q.stop();
    // SAFETY: as above.
    unsafe { *lwork = sz };
    st
}

pub unsafe fn hipsolverDnXgetrs(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    trans: u32,
    n: i64,
    nrhs: i64,
    dataTypeA: u32,
    A: *const c_void,
    lda: i64,
    devIpiv: *const i64,
    dataTypeB: u32,
    B: *mut c_void,
    ldb: i64,
    devInfo: *mut I,
) -> Hs {
    let mut lwork = 0;
    check!(unsafe { getrs_bufferSize(handle, params, trans, n, nrhs, dataTypeA, lda, dataTypeB, ldb, &mut lwork) });
    check_roc!(manage_workspace(handle, lwork));
    check_roc!(zero_info(handle, devInfo, 1));
    let p = precision(&[dataTypeA, dataTypeB]);
    status(by_precision!(
        p,
        getrs_64(handle, cv!(conv::operation(trans)), n, nrhs, A.cast_mut(), lda, devIpiv.cast_mut(), B, ldb)
    ))
}

// POTRF

fn potrf_64<T: Prec>(h: H, uplo: u32, n: i64, lda: i64) -> St {
    call!(T: "potrf_64"(h, uplo, n, null_mut::<T>(), lda, null_mut::<i64>()) as (H, u32, i64, *mut T, i64, *mut i64))
}

fn potrf_info32<T: Prec>(h: H, uplo: u32, n: i64, A: *mut c_void, lda: i64, info: *mut I) -> St {
    call!(T: "potrf_info32"(h, uplo, n, A.cast::<T>(), lda, info) as (H, u32, i64, *mut T, i64, *mut I))
}

pub unsafe fn hipsolverDnXpotrf_bufferSize(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    uplo: u32,
    n: i64,
    dataTypeA: u32,
    _A: *const c_void,
    lda: i64,
    computeType: u32,
    lworkOnDevice: *mut usize,
    lworkOnHost: *mut usize,
) -> Hs {
    check!(unsafe { begin(handle, params, lworkOnDevice, lworkOnHost) });
    let q = Query::start(handle);
    let p = precision(&[dataTypeA, computeType]);
    let st = status(by_precision!(p, potrf_64(handle, cv!(conv::fill(uplo)), n, lda)));
    let sz = q.stop();
    // SAFETY: the caller's pointer, checked.
    unsafe { *lworkOnDevice = sz };
    st
}

pub unsafe fn hipsolverDnXpotrf(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    uplo: u32,
    n: i64,
    dataTypeA: u32,
    A: *mut c_void,
    lda: i64,
    computeType: u32,
    workOnDevice: *mut c_void,
    lworkOnDevice: usize,
    _workOnHost: *mut c_void,
    lworkOnHost: usize,
    info: *mut I,
) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if params.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    check!(unsafe {
        workspace(handle, workOnDevice, lworkOnDevice, |l| {
            let mut host = lworkOnHost;
            hipsolverDnXpotrf_bufferSize(handle, params, uplo, n, dataTypeA, A, lda, computeType, l, &mut host)
        })
    });
    let p = precision(&[dataTypeA, computeType]);
    status(by_precision!(p, potrf_info32(handle, cv!(conv::fill(uplo)), n, A, lda, info)))
}

// POTRS: rocSOLVER's 32-bit potrs, the sizes converted to `int` as C converts them; no workspace is set up.

fn potrs<T: Prec>(h: H, uplo: u32, n: i64, nrhs: i64, A: *mut c_void, lda: i64, B: *mut c_void, ldb: i64) -> St {
    call!(T: "potrs"(h, uplo, n as I, nrhs as I, A.cast::<T>(), lda as I, B.cast::<T>(), ldb as I)
        as (H, u32, I, I, *mut T, I, *mut T, I))
}

pub unsafe fn hipsolverDnXpotrs(
    handle: hipsolverDnHandle_t,
    params: hipsolverDnParams_t,
    uplo: u32,
    n: i64,
    nrhs: i64,
    dataTypeA: u32,
    A: *const c_void,
    lda: i64,
    dataTypeB: u32,
    B: *mut c_void,
    ldb: i64,
    _info: *mut I,
) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if params.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    let p = precision(&[dataTypeA, dataTypeB]);
    status(by_precision!(p, potrs(handle, cv!(conv::fill(uplo)), n, nrhs, A.cast_mut(), lda, B, ldb)))
}
