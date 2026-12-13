//! The regular dense API (`hipsolverSgetrf`, ...) as AMD's `hipsolver.cpp` writes it for each precision, generic
//! over it here: a `_bufferSize` function asks rocSOLVER for its device memory size in a rocBLAS size query; the
//! function sets the caller's workspace on the handle (`rocblas_set_workspace`), or without one lets rocBLAS manage
//! the handle's memory, zeroes the info where hipSOLVER does, and calls rocSOLVER. Workspace sizes are bytes for
//! gebrd, geqrf, getrf, getrs, potrf, potri, potrs (and their batches), gels and gesv, elements of the matrix type for
//! the rest unless `HIPSOLVER_BUFFERSIZE_RETURN_BYTES` is set. Argument checks, conversions and their order are
//! AMD's; a size query ends on every return path, a refused enum or job letter included.
#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::handle::Jacobi;
use crate::roc::*;
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_rocsolver_sys::rocblas_esort_::*;
use zlocm_rocsolver_sys::rocblas_fill_::rocblas_fill_upper;
use zlocm_rocsolver_sys::rocblas_operation_::rocblas_operation_none;
use zlocm_rocsolver_sys::rocblas_workmode_::rocblas_outofplace;
use zlocm_solver_sys::hipsolverStatus_t::*;

type I = c_int;

fn nul<P>() -> *mut P {
    null_mut()
}

/// The checks every `_bufferSize` function starts with, and its `*lwork = 0`.
pub(crate) unsafe fn begin<L: Default>(handle: H, lwork: *mut L) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if lwork.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointer.
    unsafe { *lwork = L::default() };
    HIPSOLVER_STATUS_SUCCESS
}

/// [`begin`] of a Jacobi function, whose parameter object is checked before `*lwork = 0`.
unsafe fn begin_info(handle: H, lwork: *mut I, info: bool) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if lwork.is_null() || !info {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointer.
    unsafe { *lwork = 0 };
    HIPSOLVER_STATUS_SUCCESS
}

/// The end of an `int` `_bufferSize` function: the size in elements of `T` unless `HIPSOLVER_BUFFERSIZE_RETURN_BYTES`
/// is set, if `elems`.
pub(crate) unsafe fn finish<T>(status: Hs, mut sz: usize, lwork: *mut I, elems: bool) -> Hs {
    if elems && !bytes_env() {
        sz /= size_of::<T>();
    }
    if status != HIPSOLVER_STATUS_SUCCESS {
        return status;
    }
    if sz > I::MAX as usize {
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    // SAFETY: the caller's pointer, checked by `begin`.
    unsafe { *lwork = sz as I };
    status
}

/// The bytes of a workspace of `lwork` elements of `T` (see [`ws_bytes`]).
fn elems<T>(lwork: I) -> usize {
    ws_bytes::<T>(lwork)
}

/// The bytes of a workspace sized in bytes.
fn bytes(lwork: I) -> usize {
    lwork as usize
}

/// The workspace of a call: the caller's (`work` and `lwork` given), else rocBLAS's own, the size asked of `size`.
pub(crate) unsafe fn workspace(
    h: H,
    work: *mut c_void,
    lwork: I,
    unit: fn(I) -> usize,
    size: impl FnOnce(&mut I) -> Hs,
) -> Hs {
    if !work.is_null() && lwork != 0 {
        check_roc!(set_workspace(h, work, unit(lwork)));
    } else {
        let mut lwork = lwork;
        check!(size(&mut lwork));
        check_roc!(manage_workspace(h, unit(lwork)));
    }
    HIPSOLVER_STATUS_SUCCESS
}

/// The size of `f`'s device memory in a rocBLAS size query, and `f`'s status; `Err` for a conversion `f` refuses.
/// The query ends either way.
fn query(h: H, f: impl FnOnce() -> Result<Hs, Hs>) -> Result<(Hs, usize), Hs> {
    let q = Query::start(h);
    let st = f();
    let sz = q.stop();
    Ok((st?, sz))
}

/// The `Ok` value of a conversion in a size query, or its status as `Err` (see [`query`]).
macro_rules! cvq {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(s) => return Err(s),
        }
    };
}

/// `sz` with `extra` more pieces, as rocBLAS sizes them (`rocblas_set_optimal_device_memory_size`).
fn with_extra(h: H, sz: usize, extra: &[usize]) -> usize {
    let mut sizes = vec![sz];
    sizes.extend_from_slice(extra);
    let q = Query::start(h);
    set_optimal(h, &sizes);
    q.stop()
}

/// The caller's workspace `work` of `total` bytes less a head of `head` bytes hipSOLVER keeps for itself: the rest
/// and its size. AMD's hipSOLVER starts the rest right after the head, which AMD's GPUs access at any alignment;
/// NVIDIA's fault on misaligned accesses, so the rest starts at the head rounded up to rocBLAS's 64-byte chunk, which
/// the `_bufferSize` functions' sizes have room for (`rocblas_set_optimal_device_memory_size` rounds each piece up
/// to it).
pub(crate) fn split(work: *mut c_void, head: usize, total: usize) -> (*mut c_void, usize) {
    let head = head.next_multiple_of(64);
    (work.cast::<u8>().wrapping_add(head).cast(), total.saturating_sub(head))
}

/// `lda * n`, a stride C computes in `int`.
fn stride(a: I, b: I) -> i64 {
    i64::from(a.wrapping_mul(b))
}

// ORGBR/UNGBR

pub unsafe fn orgbr_bufferSize<T: Prec>(
    h: H,
    side: u32,
    m: I,
    n: I,
    k: I,
    _A: *mut T,
    lda: I,
    _tau: *mut T,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "orgbr"(h, cvq!(conv::side2storev(side)), m, n, k, nul::<T>(), lda, nul::<T>())
            as (H, u32, I, I, I, *mut T, I, *mut T))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn orgbr<T: Prec>(
    h: H,
    side: u32,
    m: I,
    n: I,
    k: I,
    A: *mut T,
    lda: I,
    tau: *mut T,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| orgbr_bufferSize(h, side, m, n, k, A, lda, tau, l))
    });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "orgbr"(
            h, cv!(conv::side2storev(side)), m, n, k, A, lda, tau,
        ) as (H, u32, I, I, I, *mut T, I, *mut T)))
}

pub use orgbr as ungbr;
pub use orgbr_bufferSize as ungbr_bufferSize;

// ORGQR/UNGQR

pub unsafe fn orgqr_bufferSize<T: Prec>(h: H, m: I, n: I, k: I, _A: *mut T, lda: I, _tau: *mut T, lwork: *mut I) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "orgqr"(h, m, n, k, nul::<T>(), lda, nul::<T>()) as (H, I, I, I, *mut T, I, *mut T))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn orgqr<T: Prec>(
    h: H,
    m: I,
    n: I,
    k: I,
    A: *mut T,
    lda: I,
    tau: *mut T,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe { workspace(h, work.cast(), lwork, elems::<T>, |l| orgqr_bufferSize(h, m, n, k, A, lda, tau, l)) });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "orgqr"(h, m, n, k, A, lda, tau) as (H, I, I, I, *mut T, I, *mut T)))
}

pub use orgqr as ungqr;
pub use orgqr_bufferSize as ungqr_bufferSize;

// ORGTR/UNGTR

pub unsafe fn orgtr_bufferSize<T: Prec>(h: H, uplo: u32, n: I, _A: *mut T, lda: I, _tau: *mut T, lwork: *mut I) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "orgtr"(
                h, cvq!(conv::fill(uplo)), n, nul::<T>(), lda, nul::<T>(),
            ) as (H, u32, I, *mut T, I, *mut T))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn orgtr<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    tau: *mut T,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe { workspace(h, work.cast(), lwork, elems::<T>, |l| orgtr_bufferSize(h, uplo, n, A, lda, tau, l)) });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "orgtr"(h, cv!(conv::fill(uplo)), n, A, lda, tau) as (H, u32, I, *mut T, I, *mut T)))
}

pub use orgtr as ungtr;
pub use orgtr_bufferSize as ungtr_bufferSize;

// ORMQR/UNMQR

pub unsafe fn ormqr_bufferSize<T: Prec>(
    h: H,
    side: u32,
    trans: u32,
    m: I,
    n: I,
    k: I,
    _A: *mut T,
    lda: I,
    _tau: *mut T,
    _C: *mut T,
    ldc: I,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "ormqr"(
                h, cvq!(conv::side(side)), cvq!(conv::operation(trans)), m, n, k, nul::<T>(), lda, nul::<T>(),
                nul::<T>(), ldc,
            )
            as (H, u32, u32, I, I, I, *mut T, I, *mut T, *mut T, I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn ormqr<T: Prec>(
    h: H,
    side: u32,
    trans: u32,
    m: I,
    n: I,
    k: I,
    A: *mut T,
    lda: I,
    tau: *mut T,
    C: *mut T,
    ldc: I,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| {
            ormqr_bufferSize(h, side, trans, m, n, k, A, lda, tau, C, ldc, l)
        })
    });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "ormqr"(h, cv!(conv::side(side)), cv!(conv::operation(trans)), m, n, k, A, lda, tau, C, ldc)
        as (H, u32, u32, I, I, I, *mut T, I, *mut T, *mut T, I)))
}

pub use ormqr as unmqr;
pub use ormqr_bufferSize as unmqr_bufferSize;

// ORMTR/UNMTR

pub unsafe fn ormtr_bufferSize<T: Prec>(
    h: H,
    side: u32,
    uplo: u32,
    trans: u32,
    m: I,
    n: I,
    _A: *mut T,
    lda: I,
    _tau: *mut T,
    _C: *mut T,
    ldc: I,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "ormtr"(
                h, cvq!(conv::side(side)), cvq!(conv::fill(uplo)), cvq!(conv::operation(trans)), m, n, nul::<T>(), lda,
                nul::<T>(), nul::<T>(), ldc,
            )
            as (H, u32, u32, u32, I, I, *mut T, I, *mut T, *mut T, I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn ormtr<T: Prec>(
    h: H,
    side: u32,
    uplo: u32,
    trans: u32,
    m: I,
    n: I,
    A: *mut T,
    lda: I,
    tau: *mut T,
    C: *mut T,
    ldc: I,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| {
            ormtr_bufferSize(h, side, uplo, trans, m, n, A, lda, tau, C, ldc, l)
        })
    });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "ormtr"(
            h, cv!(conv::side(side)), cv!(conv::fill(uplo)), cv!(conv::operation(trans)), m, n, A, lda, tau, C, ldc,
        )
        as (H, u32, u32, u32, I, I, *mut T, I, *mut T, *mut T, I)))
}

pub use ormtr as unmtr;
pub use ormtr_bufferSize as unmtr_bufferSize;

// GEBRD

pub unsafe fn gebrd_bufferSize<T: Prec>(h: H, m: I, n: I, lwork: *mut I) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        // AMD passes m as the leading dimension.
        Ok(status(call!(T: "gebrd"(h, m, n, nul::<T>(), m, nul::<T::Real>(), nul::<T::Real>(), nul::<T>(), nul::<T>())
            as (H, I, I, *mut T, I, *mut T::Real, *mut T::Real, *mut T, *mut T))))
    }));
    unsafe { finish::<T>(st, sz, lwork, false) }
}

pub unsafe fn gebrd<T: Prec>(
    h: H,
    m: I,
    n: I,
    A: *mut T,
    lda: I,
    D: *mut T::Real,
    E: *mut T::Real,
    tauq: *mut T,
    taup: *mut T,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe { workspace(h, work.cast(), lwork, bytes, |l| gebrd_bufferSize::<T>(h, m, n, l)) });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "gebrd"(
            h, m, n, A, lda, D, E, tauq, taup,
        ) as (H, I, I, *mut T, I, *mut T::Real, *mut T::Real, *mut T, *mut T)))
}

// GELS

pub unsafe fn gels_bufferSize<T: Prec>(
    h: H,
    m: I,
    n: I,
    nrhs: I,
    _A: *mut T,
    lda: I,
    _B: *mut T,
    ldb: I,
    _X: *mut T,
    ldx: I,
    lwork: *mut usize,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        let st = status(call!(T: "gels_outofplace"(
                h, rocblas_operation_none, m, n, nrhs, nul::<T>(), lda, nul::<T>(), ldb, nul::<T>(), ldx, nul::<I>(),
            )
            as (H, u32, I, I, I, *mut T, I, *mut T, I, *mut T, I, *mut I)));
        call!(T: "gels"(h, rocblas_operation_none, m, n, nrhs, nul::<T>(), lda, nul::<T>(), ldb, nul::<I>())
            as (H, u32, I, I, I, *mut T, I, *mut T, I, *mut I));
        Ok(st)
    }));
    // SAFETY: the caller's pointer, checked by `begin`.
    unsafe { *lwork = sz };
    st
}

pub unsafe fn gels<T: Prec>(
    h: H,
    m: I,
    n: I,
    nrhs: I,
    A: *mut T,
    lda: I,
    B: *mut T,
    ldb: I,
    X: *mut T,
    ldx: I,
    work: *mut c_void,
    lwork: usize,
    _niters: *mut I,
    devInfo: *mut I,
) -> Hs {
    let mut lwork = lwork;
    if !work.is_null() && lwork != 0 {
        check_roc!(set_workspace(h, work, lwork));
    } else {
        check!(unsafe { gels_bufferSize(h, m, n, nrhs, A, lda, B, ldb, X, ldx, &mut lwork) });
        check_roc!(manage_workspace(h, lwork));
    }
    if B == X {
        status(call!(T: "gels"(h, rocblas_operation_none, m, n, nrhs, A, lda, B, ldb, devInfo)
            as (H, u32, I, I, I, *mut T, I, *mut T, I, *mut I)))
    } else {
        status(call!(T: "gels_outofplace"(h, rocblas_operation_none, m, n, nrhs, A, lda, B, ldb, X, ldx, devInfo)
            as (H, u32, I, I, I, *mut T, I, *mut T, I, *mut T, I, *mut I)))
    }
}

// GEQRF

pub unsafe fn geqrf_bufferSize<T: Prec>(h: H, m: I, n: I, _A: *mut T, lda: I, lwork: *mut I) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || Ok(status(
        call!(T: "geqrf"(h, m, n, nul::<T>(), lda, nul::<T>()) as (H, I, I, *mut T, I, *mut T))
    ))));
    unsafe { finish::<T>(st, sz, lwork, false) }
}

pub unsafe fn geqrf<T: Prec>(
    h: H,
    m: I,
    n: I,
    A: *mut T,
    lda: I,
    tau: *mut T,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe { workspace(h, work.cast(), lwork, bytes, |l| geqrf_bufferSize(h, m, n, A, lda, l)) });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "geqrf"(h, m, n, A, lda, tau) as (H, I, I, *mut T, I, *mut T)))
}

// GESV

pub unsafe fn gesv_bufferSize<T: Prec>(
    h: H,
    n: I,
    nrhs: I,
    _A: *mut T,
    lda: I,
    _devIpiv: *mut I,
    _B: *mut T,
    ldb: I,
    _X: *mut T,
    ldx: I,
    lwork: *mut usize,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        let st = status(call!(T: "gesv_outofplace"(
                h, n, nrhs, nul::<T>(), lda, nul::<I>(), nul::<T>(), ldb, nul::<T>(), ldx, nul::<I>(),
            )
            as (H, I, I, *mut T, I, *mut I, *mut T, I, *mut T, I, *mut I)));
        call!(T: "gesv"(h, n, nrhs, nul::<T>(), lda, nul::<I>(), nul::<T>(), ldb, nul::<I>())
            as (H, I, I, *mut T, I, *mut I, *mut T, I, *mut I));
        Ok(st)
    }));
    if st != HIPSOLVER_STATUS_SUCCESS {
        return st;
    }
    // SAFETY: the caller's pointer, checked by `begin`.
    unsafe { *lwork = sz };
    st
}

pub unsafe fn gesv<T: Prec>(
    h: H,
    n: I,
    nrhs: I,
    A: *mut T,
    lda: I,
    devIpiv: *mut I,
    B: *mut T,
    ldb: I,
    X: *mut T,
    ldx: I,
    work: *mut c_void,
    lwork: usize,
    _niters: *mut I,
    devInfo: *mut I,
) -> Hs {
    let mut lwork = lwork;
    if !work.is_null() && lwork != 0 {
        check_roc!(set_workspace(h, work, lwork));
    } else {
        check!(unsafe { gesv_bufferSize(h, n, nrhs, A, lda, devIpiv, B, ldb, X, ldx, &mut lwork) });
        check_roc!(manage_workspace(h, lwork));
    }
    if B == X {
        status(call!(T: "gesv"(
                h, n, nrhs, A, lda, devIpiv, B, ldb, devInfo,
            ) as (H, I, I, *mut T, I, *mut I, *mut T, I, *mut I)))
    } else {
        status(call!(T: "gesv_outofplace"(h, n, nrhs, A, lda, devIpiv, B, ldb, X, ldx, devInfo)
            as (H, I, I, *mut T, I, *mut I, *mut T, I, *mut T, I, *mut I)))
    }
}

// GESVD

pub unsafe fn gesvd_bufferSize<T: Prec>(h: H, jobu: i8, jobv: i8, m: I, n: I, lwork: *mut I) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "gesvd"(
                h, cvq!(conv::svect(jobu)), cvq!(conv::svect(jobv)), m, n, nul::<T>(), m, nul::<T::Real>(), nul::<T>(),
                m.max(1), nul::<T>(), n.max(1), nul::<T::Real>(), rocblas_outofplace, nul::<I>(),
            )
            as (H, u32, u32, I, I, *mut T, I, *mut T::Real, *mut T, I, *mut T, I, *mut T::Real, u32, *mut I))))
    }));
    // space for E array (aka rwork)
    let size_e = if m.min(n) > 0 { size_of::<T::Real>() * m.min(n) as usize } else { 0 };
    let sz = with_extra(h, sz, &[size_e]);
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn gesvd<T: Prec>(
    h: H,
    jobu: i8,
    jobv: i8,
    m: I,
    n: I,
    A: *mut T,
    lda: I,
    S: *mut T::Real,
    U: *mut T,
    ldu: I,
    V: *mut T,
    ldv: I,
    work: *mut T,
    lwork: I,
    rwork: *mut T::Real,
    devInfo: *mut I,
) -> Hs {
    let mut mem = DeviceMalloc::none();
    let (mut work, mut rwork, mut lwork) = (work, rwork, lwork);
    let k = m.min(n);
    if !work.is_null() && lwork != 0 {
        if rwork.is_null() && k > 1 {
            rwork = work.cast();
            let (rest, bytes) = split(work.cast(), size_of::<T::Real>() * k as usize, elems::<T>(lwork));
            work = rest.cast();
            check_roc!(set_workspace(h, work.cast(), bytes));
        } else {
            check_roc!(set_workspace(h, work.cast(), elems::<T>(lwork)));
        }
    } else {
        check!(unsafe { gesvd_bufferSize::<T>(h, jobu, jobv, m, n, &mut lwork) });
        check_roc!(manage_workspace(h, elems::<T>(lwork)));
        if rwork.is_null() && k > 1 {
            mem = match DeviceMalloc::new(h, &[size_of::<T::Real>() * k as usize]) {
                Ok(mem) if mem.ok() => mem,
                _ => return HIPSOLVER_STATUS_ALLOC_FAILED,
            };
            rwork = mem.get(0).cast();
        }
    }
    let st = status(call!(T: "gesvd"(
            h, cv!(conv::svect(jobu)), cv!(conv::svect(jobv)), m, n, A, lda, S, U, ldu, V, ldv, rwork,
            rocblas_outofplace, devInfo,
        )
        as (H, u32, u32, I, I, *mut T, I, *mut T::Real, *mut T, I, *mut T, I, *mut T::Real, u32, *mut I)));
    drop(mem);
    st
}

// GESVDJ

pub unsafe fn gesvdj_bufferSize<T: Prec>(
    h: H,
    jobz: u32,
    econ: I,
    m: I,
    n: I,
    _A: *const T,
    lda: I,
    _S: *const T::Real,
    _U: *const T,
    ldu: I,
    _V: *const T,
    ldv: I,
    lwork: *mut I,
    info: *mut c_void,
) -> Hs {
    // SAFETY: the caller's parameter object.
    let params = unsafe { Jacobi::get(info) };
    check!(unsafe { begin_info(h, lwork, params.is_some()) });
    let params = params.expect("checked");
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "gesvdj_notransv"(
            h, cvq!(conv::evect2svect(jobz, econ)), cvq!(conv::evect2svect(jobz, econ)), m, n, nul::<T>(), lda,
            T::real(params.tolerance), nul::<T::Real>(), params.max_sweeps, nul::<I>(), nul::<T::Real>(),
            nul::<T>(), ldu, nul::<T>(), ldv, nul::<I>(),
        )
        as (
            H, u32, u32, I, I, *mut T, I, T::Real, *mut T::Real, I, *mut I, *mut T::Real, *mut T, I, *mut T, I,
            *mut I,
        ))))
    }));
    let sz = with_extra(h, sz, &[]);
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn gesvdj<T: Prec>(
    h: H,
    jobz: u32,
    econ: I,
    m: I,
    n: I,
    A: *mut T,
    lda: I,
    S: *mut T::Real,
    U: *mut T,
    ldu: I,
    V: *mut T,
    ldv: I,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
    info: *mut c_void,
) -> Hs {
    if h.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if info.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| {
            gesvdj_bufferSize(h, jobz, econ, m, n, A, lda, S, U, ldu, V, ldv, l, info)
        })
    });
    // SAFETY: the caller's parameter object, not null.
    let params = unsafe { Jacobi::get(info) }.expect("checked");
    check!(params.malloc(1));
    params.is_batched = false;
    params.is_float = T::FLOAT;
    status(call!(T: "gesvdj_notransv"(
        h, cv!(conv::evect2svect(jobz, econ)), cv!(conv::evect2svect(jobz, econ)), m, n, A, lda,
        T::real(params.tolerance), params.residual.cast::<T::Real>(), params.max_sweeps, params.n_sweeps, S, U, ldu,
        V, ldv, devInfo,
    )
    as (
        H, u32, u32, I, I, *mut T, I, T::Real, *mut T::Real, I, *mut I, *mut T::Real, *mut T, I, *mut T, I, *mut I,
    )))
}

// GESVDJ_BATCHED

pub unsafe fn gesvdjBatched_bufferSize<T: Prec>(
    h: H,
    jobz: u32,
    m: I,
    n: I,
    _A: *const T,
    lda: I,
    _S: *const T::Real,
    _U: *const T,
    ldu: I,
    _V: *const T,
    ldv: I,
    lwork: *mut I,
    info: *mut c_void,
    batch_count: I,
) -> Hs {
    // SAFETY: the caller's parameter object.
    let params = unsafe { Jacobi::get(info) };
    check!(unsafe { begin_info(h, lwork, params.is_some()) });
    let params = params.expect("checked");
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "gesvdj_notransv_strided_batched"(
            h, cvq!(conv::evect2svect(jobz, 0)), cvq!(conv::evect2svect(jobz, 0)), m, n, nul::<T>(), lda,
            stride(lda, n), T::real(params.tolerance), nul::<T::Real>(), params.max_sweeps, nul::<I>(),
            nul::<T::Real>(), i64::from(m.min(n)), nul::<T>(), ldu, stride(ldu, m), nul::<T>(), ldv, stride(ldv, n),
            nul::<I>(), batch_count,
        )
        as (
            H, u32, u32, I, I, *mut T, I, i64, T::Real, *mut T::Real, I, *mut I, *mut T::Real, i64, *mut T, I, i64,
            *mut T, I, i64, *mut I, I,
        ))))
    }));
    let sz = with_extra(h, sz, &[]);
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn gesvdjBatched<T: Prec>(
    h: H,
    jobz: u32,
    m: I,
    n: I,
    A: *mut T,
    lda: I,
    S: *mut T::Real,
    U: *mut T,
    ldu: I,
    V: *mut T,
    ldv: I,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
    info: *mut c_void,
    batch_count: I,
) -> Hs {
    if h.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if info.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| {
            gesvdjBatched_bufferSize(h, jobz, m, n, A, lda, S, U, ldu, V, ldv, l, info, batch_count)
        })
    });
    // SAFETY: the caller's parameter object, not null.
    let params = unsafe { Jacobi::get(info) }.expect("checked");
    check!(params.malloc(batch_count));
    params.is_batched = true;
    params.is_float = T::FLOAT;
    status(call!(T: "gesvdj_notransv_strided_batched"(
        h, cv!(conv::evect2svect(jobz, 0)), cv!(conv::evect2svect(jobz, 0)), m, n, A, lda, stride(lda, n),
        T::real(params.tolerance), params.residual.cast::<T::Real>(), params.max_sweeps, params.n_sweeps, S,
        i64::from(m.min(n)), U, ldu, stride(ldu, m), V, ldv, stride(ldv, n), devInfo, batch_count,
    )
    as (
        H, u32, u32, I, I, *mut T, I, i64, T::Real, *mut T::Real, I, *mut I, *mut T::Real, i64, *mut T, I, i64,
        *mut T, I, i64, *mut I, I,
    )))
}

// GETRF

pub unsafe fn getrf_bufferSize<T: Prec>(h: H, m: I, n: I, _A: *mut T, lda: I, lwork: *mut I) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        let st = status(
            call!(T: "getrf"(h, m, n, nul::<T>(), lda, nul::<I>(), nul::<I>()) as (H, I, I, *mut T, I, *mut I, *mut I)),
        );
        call!(T: "getrf_npvt"(h, m, n, nul::<T>(), lda, nul::<I>()) as (H, I, I, *mut T, I, *mut I));
        Ok(st)
    }));
    unsafe { finish::<T>(st, sz, lwork, false) }
}

pub unsafe fn getrf<T: Prec>(
    h: H,
    m: I,
    n: I,
    A: *mut T,
    lda: I,
    work: *mut T,
    lwork: I,
    devIpiv: *mut I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe { workspace(h, work.cast(), lwork, bytes, |l| getrf_bufferSize(h, m, n, A, lda, l)) });
    if !devIpiv.is_null() {
        status(call!(T: "getrf"(h, m, n, A, lda, devIpiv, devInfo) as (H, I, I, *mut T, I, *mut I, *mut I)))
    } else {
        status(call!(T: "getrf_npvt"(h, m, n, A, lda, devInfo) as (H, I, I, *mut T, I, *mut I)))
    }
}

// GETRS

pub unsafe fn getrs_bufferSize<T: Prec>(
    h: H,
    trans: u32,
    n: I,
    nrhs: I,
    _A: *mut T,
    lda: I,
    _devIpiv: *mut I,
    _B: *mut T,
    ldb: I,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(
            call!(T: "getrs"(h, cvq!(conv::operation(trans)), n, nrhs, nul::<T>(), lda, nul::<I>(), nul::<T>(), ldb)
            as (H, u32, I, I, *mut T, I, *mut I, *mut T, I)),
        ))
    }));
    unsafe { finish::<T>(st, sz, lwork, false) }
}

pub unsafe fn getrs<T: Prec>(
    h: H,
    trans: u32,
    n: I,
    nrhs: I,
    A: *mut T,
    lda: I,
    devIpiv: *mut I,
    B: *mut T,
    ldb: I,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, bytes, |l| getrs_bufferSize(h, trans, n, nrhs, A, lda, devIpiv, B, ldb, l))
    });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "getrs"(
            h, cv!(conv::operation(trans)), n, nrhs, A, lda, devIpiv, B, ldb,
        ) as (H, u32, I, I, *mut T, I, *mut I, *mut T, I)))
}

// POTRF

pub unsafe fn potrf_bufferSize<T: Prec>(h: H, uplo: u32, n: I, _A: *mut T, lda: I, lwork: *mut I) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "potrf"(
                h, cvq!(conv::fill(uplo)), n, nul::<T>(), lda, nul::<I>(),
            ) as (H, u32, I, *mut T, I, *mut I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, false) }
}

pub unsafe fn potrf<T: Prec>(h: H, uplo: u32, n: I, A: *mut T, lda: I, work: *mut T, lwork: I, devInfo: *mut I) -> Hs {
    check!(unsafe { workspace(h, work.cast(), lwork, bytes, |l| potrf_bufferSize(h, uplo, n, A, lda, l)) });
    status(call!(T: "potrf"(h, cv!(conv::fill(uplo)), n, A, lda, devInfo) as (H, u32, I, *mut T, I, *mut I)))
}

// POTRF_BATCHED

pub unsafe fn potrfBatched_bufferSize<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    _A: *mut *mut T,
    lda: I,
    lwork: *mut I,
    batch_count: I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(
            call!(T: "potrf_batched"(h, cvq!(conv::fill(uplo)), n, nul::<*mut T>(), lda, nul::<I>(), batch_count)
            as (H, u32, I, *mut *mut T, I, *mut I, I)),
        ))
    }));
    unsafe { finish::<T>(st, sz, lwork, false) }
}

pub unsafe fn potrfBatched<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    A: *mut *mut T,
    lda: I,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
    batch_count: I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, bytes, |l| potrfBatched_bufferSize(h, uplo, n, A, lda, l, batch_count))
    });
    status(call!(T: "potrf_batched"(
            h, cv!(conv::fill(uplo)), n, A, lda, devInfo, batch_count,
        ) as (H, u32, I, *mut *mut T, I, *mut I, I)))
}

// POTRI

pub unsafe fn potri_bufferSize<T: Prec>(h: H, uplo: u32, n: I, _A: *mut T, lda: I, lwork: *mut I) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "potri"(
                h, cvq!(conv::fill(uplo)), n, nul::<T>(), lda, nul::<I>(),
            ) as (H, u32, I, *mut T, I, *mut I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, false) }
}

pub unsafe fn potri<T: Prec>(h: H, uplo: u32, n: I, A: *mut T, lda: I, work: *mut T, lwork: I, devInfo: *mut I) -> Hs {
    check!(unsafe { workspace(h, work.cast(), lwork, bytes, |l| potri_bufferSize(h, uplo, n, A, lda, l)) });
    status(call!(T: "potri"(h, cv!(conv::fill(uplo)), n, A, lda, devInfo) as (H, u32, I, *mut T, I, *mut I)))
}

// POTRS

pub unsafe fn potrs_bufferSize<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    nrhs: I,
    _A: *mut T,
    lda: I,
    _B: *mut T,
    ldb: I,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "potrs"(
                h, cvq!(conv::fill(uplo)), n, nrhs, nul::<T>(), lda, nul::<T>(), ldb,
            ) as (H, u32, I, I, *mut T, I, *mut T, I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, false) }
}

pub unsafe fn potrs<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    nrhs: I,
    A: *mut T,
    lda: I,
    B: *mut T,
    ldb: I,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, bytes, |l| potrs_bufferSize(h, uplo, n, nrhs, A, lda, B, ldb, l))
    });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "potrs"(h, cv!(conv::fill(uplo)), n, nrhs, A, lda, B, ldb) as (H, u32, I, I, *mut T, I, *mut T, I)))
}

// POTRS_BATCHED

pub unsafe fn potrsBatched_bufferSize<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    nrhs: I,
    _A: *mut *mut T,
    lda: I,
    _B: *mut *mut T,
    ldb: I,
    lwork: *mut I,
    batch_count: I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "potrs_batched"(
                h, cvq!(conv::fill(uplo)), n, nrhs, nul::<*mut T>(), lda, nul::<*mut T>(), ldb, batch_count,
            )
            as (H, u32, I, I, *mut *mut T, I, *mut *mut T, I, I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, false) }
}

pub unsafe fn potrsBatched<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    nrhs: I,
    A: *mut *mut T,
    lda: I,
    B: *mut *mut T,
    ldb: I,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
    batch_count: I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, bytes, |l| {
            potrsBatched_bufferSize(h, uplo, n, nrhs, A, lda, B, ldb, l, batch_count)
        })
    });
    check_roc!(zero_info(h, devInfo, batch_count));
    status(call!(T: "potrs_batched"(h, cv!(conv::fill(uplo)), n, nrhs, A, lda, B, ldb, batch_count)
        as (H, u32, I, I, *mut *mut T, I, *mut *mut T, I, I)))
}

// SYEVD/HEEVD

pub unsafe fn syevd_bufferSize<T: Prec>(
    h: H,
    jobz: u32,
    uplo: u32,
    n: I,
    _A: *mut T,
    lda: I,
    _W: *mut T::Real,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "syevd"(
                h, cvq!(conv::evect(jobz)), cvq!(conv::fill(uplo)), n, nul::<T>(), lda, nul::<T::Real>(),
                nul::<T::Real>(), nul::<I>(),
            )
            as (H, u32, u32, I, *mut T, I, *mut T::Real, *mut T::Real, *mut I))))
    }));
    // space for E array
    let size_e = if n > 0 { size_of::<T::Real>() * n as usize } else { 0 };
    let sz = with_extra(h, sz, &[size_e]);
    unsafe { finish::<T>(st, sz, lwork, true) }
}

/// The real array `E` of syevd and sygvd: the head of the caller's workspace (which then starts after it), or memory
/// borrowed from the handle, with the workspace set as [`workspace`] does.
unsafe fn split_e<T: Prec>(
    h: H,
    n: I,
    work: *mut T,
    lwork: I,
    size: impl FnOnce(&mut I) -> Hs,
) -> Result<(*mut T::Real, DeviceMalloc), Hs> {
    if !work.is_null() && lwork != 0 {
        let e: *mut T::Real = work.cast();
        let (rest, bytes) = if n > 0 {
            split(work.cast(), size_of::<T::Real>() * n as usize, elems::<T>(lwork))
        } else {
            (work.cast(), elems::<T>(lwork))
        };
        let s = set_workspace(h, rest, bytes);
        if s != zlocm_rocsolver_sys::rocblas_status_::rocblas_status_success {
            return Err(status(s));
        }
        Ok((e, DeviceMalloc::none()))
    } else {
        let mut lwork = lwork;
        let s = size(&mut lwork);
        if s != HIPSOLVER_STATUS_SUCCESS {
            return Err(s);
        }
        let s = manage_workspace(h, elems::<T>(lwork));
        if s != zlocm_rocsolver_sys::rocblas_status_::rocblas_status_success {
            return Err(status(s));
        }
        match DeviceMalloc::new(h, &[size_of::<T::Real>().wrapping_mul(n as usize)]) {
            Ok(mem) if mem.ok() => Ok((mem.get(0).cast(), mem)),
            _ => Err(HIPSOLVER_STATUS_ALLOC_FAILED),
        }
    }
}

pub unsafe fn syevd<T: Prec>(
    h: H,
    jobz: u32,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    W: *mut T::Real,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    let (e, mem) = cv!(unsafe { split_e(h, n, work, lwork, |l| syevd_bufferSize(h, jobz, uplo, n, A, lda, W, l)) });
    let st = status(call!(T: "syevd"(h, cv!(conv::evect(jobz)), cv!(conv::fill(uplo)), n, A, lda, W, e, devInfo)
        as (H, u32, u32, I, *mut T, I, *mut T::Real, *mut T::Real, *mut I)));
    drop(mem);
    st
}

pub use syevd as heevd;
pub use syevd_bufferSize as heevd_bufferSize;

// SYEVDX/HEEVDX

pub unsafe fn syevdx_bufferSize<T: Prec>(
    h: H,
    jobz: u32,
    range: u32,
    uplo: u32,
    n: I,
    _A: *const T,
    lda: I,
    vl: T::Real,
    vu: T::Real,
    il: I,
    iu: I,
    _nev: *mut I,
    _W: *const T::Real,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "syevdx_inplace"(
                h, cvq!(conv::evect(jobz)), cvq!(conv::erange(range)), cvq!(conv::fill(uplo)), n, nul::<T>(), lda, vl,
                vu, il, iu, T::real(0.0), nul::<I>(), nul::<T::Real>(), nul::<I>(),
            )
            as (H, u32, u32, u32, I, *mut T, I, T::Real, T::Real, I, I, T::Real, *mut I, *mut T::Real, *mut I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn syevdx<T: Prec>(
    h: H,
    jobz: u32,
    range: u32,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    vl: T::Real,
    vu: T::Real,
    il: I,
    iu: I,
    nev: *mut I,
    W: *mut T::Real,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| {
            syevdx_bufferSize(h, jobz, range, uplo, n, A, lda, vl, vu, il, iu, nev, W, l)
        })
    });
    status(call!(T: "syevdx_inplace"(
            h, cv!(conv::evect(jobz)), cv!(conv::erange(range)), cv!(conv::fill(uplo)), n, A, lda, vl, vu, il, iu,
            T::real(0.0), nev, W, devInfo,
        )
        as (H, u32, u32, u32, I, *mut T, I, T::Real, T::Real, I, I, T::Real, *mut I, *mut T::Real, *mut I)))
}

pub use syevdx as heevdx;
pub use syevdx_bufferSize as heevdx_bufferSize;

// SYEVJ/HEEVJ

pub unsafe fn syevj_bufferSize<T: Prec>(
    h: H,
    jobz: u32,
    uplo: u32,
    n: I,
    _A: *mut T,
    lda: I,
    _W: *mut T::Real,
    lwork: *mut I,
    info: *mut c_void,
) -> Hs {
    // SAFETY: the caller's parameter object.
    let params = unsafe { Jacobi::get(info) };
    check!(unsafe { begin_info(h, lwork, params.is_some()) });
    let params = params.expect("checked");
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "syevj"(
                h, rocblas_esort_ascending, cvq!(conv::evect(jobz)), cvq!(conv::fill(uplo)), n, nul::<T>(), lda,
                T::real(params.tolerance), nul::<T::Real>(), params.max_sweeps, nul::<I>(), nul::<T::Real>(),
                nul::<I>(),
            )
            as (H, u32, u32, u32, I, *mut T, I, T::Real, *mut T::Real, I, *mut I, *mut T::Real, *mut I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn syevj<T: Prec>(
    h: H,
    jobz: u32,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    W: *mut T::Real,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
    info: *mut c_void,
) -> Hs {
    if h.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if info.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| syevj_bufferSize(h, jobz, uplo, n, A, lda, W, l, info))
    });
    // SAFETY: the caller's parameter object, not null.
    let params = unsafe { Jacobi::get(info) }.expect("checked");
    check!(params.malloc(1));
    params.is_batched = false;
    params.is_float = T::FLOAT;
    // AMD sorts the eigenvalues whatever the parameters say.
    status(call!(T: "syevj"(
            h, rocblas_esort_ascending, cv!(conv::evect(jobz)), cv!(conv::fill(uplo)), n, A, lda,
            T::real(params.tolerance), params.residual.cast::<T::Real>(), params.max_sweeps, params.n_sweeps, W,
            devInfo,
        )
        as (H, u32, u32, u32, I, *mut T, I, T::Real, *mut T::Real, I, *mut I, *mut T::Real, *mut I)))
}

pub use syevj as heevj;
pub use syevj_bufferSize as heevj_bufferSize;

// SYEVJ_BATCHED/HEEVJ_BATCHED

fn esort(sort_eig: bool) -> u32 {
    if sort_eig { rocblas_esort_ascending } else { rocblas_esort_none }
}

pub unsafe fn syevjBatched_bufferSize<T: Prec>(
    h: H,
    jobz: u32,
    uplo: u32,
    n: I,
    _A: *mut T,
    lda: I,
    _W: *mut T::Real,
    lwork: *mut I,
    info: *mut c_void,
    batch_count: I,
) -> Hs {
    // SAFETY: the caller's parameter object.
    let params = unsafe { Jacobi::get(info) };
    check!(unsafe { begin_info(h, lwork, params.is_some()) });
    let params = params.expect("checked");
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "syevj_strided_batched"(
                h, esort(params.sort_eig), cvq!(conv::evect(jobz)), cvq!(conv::fill(uplo)), n, nul::<T>(), lda,
                stride(lda, n), T::real(params.tolerance), nul::<T::Real>(), params.max_sweeps, nul::<I>(),
                nul::<T::Real>(), i64::from(n), nul::<I>(), batch_count,
            )
            as (H, u32, u32, u32, I, *mut T, I, i64, T::Real, *mut T::Real, I, *mut I, *mut T::Real, i64, *mut I, I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn syevjBatched<T: Prec>(
    h: H,
    jobz: u32,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    W: *mut T::Real,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
    info: *mut c_void,
    batch_count: I,
) -> Hs {
    if h.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if info.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| {
            syevjBatched_bufferSize(h, jobz, uplo, n, A, lda, W, l, info, batch_count)
        })
    });
    // SAFETY: the caller's parameter object, not null.
    let params = unsafe { Jacobi::get(info) }.expect("checked");
    check!(params.malloc(batch_count));
    params.is_batched = true;
    params.is_float = T::FLOAT;
    status(call!(T: "syevj_strided_batched"(
            h, esort(params.sort_eig), cv!(conv::evect(jobz)), cv!(conv::fill(uplo)), n, A, lda, stride(lda, n),
            T::real(params.tolerance), params.residual.cast::<T::Real>(), params.max_sweeps, params.n_sweeps, W,
            i64::from(n), devInfo, batch_count,
        )
        as (H, u32, u32, u32, I, *mut T, I, i64, T::Real, *mut T::Real, I, *mut I, *mut T::Real, i64, *mut I, I)))
}

pub use syevjBatched as heevjBatched;
pub use syevjBatched_bufferSize as heevjBatched_bufferSize;

// SYGVD/HEGVD

pub unsafe fn sygvd_bufferSize<T: Prec>(
    h: H,
    itype: u32,
    jobz: u32,
    uplo: u32,
    n: I,
    _A: *mut T,
    lda: I,
    _B: *mut T,
    ldb: I,
    _W: *mut T::Real,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "sygvd"(
                h, cvq!(conv::eform(itype)), cvq!(conv::evect(jobz)), cvq!(conv::fill(uplo)), n, nul::<T>(), lda,
                nul::<T>(), ldb, nul::<T::Real>(), nul::<T::Real>(), nul::<I>(),
            )
            as (H, u32, u32, u32, I, *mut T, I, *mut T, I, *mut T::Real, *mut T::Real, *mut I))))
    }));
    // space for E array
    let size_e = if n > 0 { size_of::<T::Real>() * n as usize } else { 0 };
    let sz = with_extra(h, sz, &[size_e]);
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn sygvd<T: Prec>(
    h: H,
    itype: u32,
    jobz: u32,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    B: *mut T,
    ldb: I,
    W: *mut T::Real,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    let (e, mem) =
        cv!(unsafe { split_e(h, n, work, lwork, |l| sygvd_bufferSize(h, itype, jobz, uplo, n, A, lda, B, ldb, W, l)) });
    let st = status(call!(T: "sygvd"(
            h, cv!(conv::eform(itype)), cv!(conv::evect(jobz)), cv!(conv::fill(uplo)), n, A, lda, B, ldb, W, e, devInfo,
        )
        as (H, u32, u32, u32, I, *mut T, I, *mut T, I, *mut T::Real, *mut T::Real, *mut I)));
    drop(mem);
    st
}

pub use sygvd as hegvd;
pub use sygvd_bufferSize as hegvd_bufferSize;

// SYGVDX/HEGVDX

pub unsafe fn sygvdx_bufferSize<T: Prec>(
    h: H,
    itype: u32,
    jobz: u32,
    range: u32,
    uplo: u32,
    n: I,
    _A: *const T,
    lda: I,
    _B: *const T,
    ldb: I,
    vl: T::Real,
    vu: T::Real,
    il: I,
    iu: I,
    _nev: *mut I,
    _W: *const T::Real,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "sygvdx_inplace"(
            h, cvq!(conv::eform(itype)), cvq!(conv::evect(jobz)), cvq!(conv::erange(range)), cvq!(conv::fill(uplo)),
            n, nul::<T>(), lda, nul::<T>(), ldb, vl, vu, il, iu, T::real(0.0), nul::<I>(), nul::<T::Real>(),
            nul::<I>(),
        )
        as (
            H, u32, u32, u32, u32, I, *mut T, I, *mut T, I, T::Real, T::Real, I, I, T::Real, *mut I, *mut T::Real,
            *mut I,
        ))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn sygvdx<T: Prec>(
    h: H,
    itype: u32,
    jobz: u32,
    range: u32,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    B: *mut T,
    ldb: I,
    vl: T::Real,
    vu: T::Real,
    il: I,
    iu: I,
    nev: *mut I,
    W: *mut T::Real,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| {
            sygvdx_bufferSize(h, itype, jobz, range, uplo, n, A, lda, B, ldb, vl, vu, il, iu, nev, W, l)
        })
    });
    status(call!(T: "sygvdx_inplace"(
        h, cv!(conv::eform(itype)), cv!(conv::evect(jobz)), cv!(conv::erange(range)), cv!(conv::fill(uplo)), n, A,
        lda, B, ldb, vl, vu, il, iu, T::real(0.0), nev, W, devInfo,
    )
    as (
        H, u32, u32, u32, u32, I, *mut T, I, *mut T, I, T::Real, T::Real, I, I, T::Real, *mut I, *mut T::Real,
        *mut I,
    )))
}

pub use sygvdx as hegvdx;
pub use sygvdx_bufferSize as hegvdx_bufferSize;

// SYGVJ/HEGVJ

pub unsafe fn sygvj_bufferSize<T: Prec>(
    h: H,
    itype: u32,
    jobz: u32,
    uplo: u32,
    n: I,
    _A: *mut T,
    lda: I,
    _B: *mut T,
    ldb: I,
    _W: *mut T::Real,
    lwork: *mut I,
    info: *mut c_void,
) -> Hs {
    // SAFETY: the caller's parameter object.
    let params = unsafe { Jacobi::get(info) };
    check!(unsafe { begin_info(h, lwork, params.is_some()) });
    let params = params.expect("checked");
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "sygvj"(
                h, cvq!(conv::eform(itype)), cvq!(conv::evect(jobz)), cvq!(conv::fill(uplo)), n, nul::<T>(), lda,
                nul::<T>(), ldb, T::real(params.tolerance), nul::<T::Real>(), params.max_sweeps, nul::<I>(),
                nul::<T::Real>(), nul::<I>(),
            )
            as (H, u32, u32, u32, I, *mut T, I, *mut T, I, T::Real, *mut T::Real, I, *mut I, *mut T::Real, *mut I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn sygvj<T: Prec>(
    h: H,
    itype: u32,
    jobz: u32,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    B: *mut T,
    ldb: I,
    W: *mut T::Real,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
    info: *mut c_void,
) -> Hs {
    if h.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if info.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| {
            sygvj_bufferSize(h, itype, jobz, uplo, n, A, lda, B, ldb, W, l, info)
        })
    });
    // SAFETY: the caller's parameter object, not null.
    let params = unsafe { Jacobi::get(info) }.expect("checked");
    check!(params.malloc(1));
    params.is_batched = false;
    params.is_float = T::FLOAT;
    status(call!(T: "sygvj"(
            h, cv!(conv::eform(itype)), cv!(conv::evect(jobz)), cv!(conv::fill(uplo)), n, A, lda, B, ldb,
            T::real(params.tolerance), params.residual.cast::<T::Real>(), params.max_sweeps, params.n_sweeps, W,
            devInfo,
        )
        as (H, u32, u32, u32, I, *mut T, I, *mut T, I, T::Real, *mut T::Real, I, *mut I, *mut T::Real, *mut I)))
}

pub use sygvj as hegvj;
pub use sygvj_bufferSize as hegvj_bufferSize;

// SYTRD/HETRD

pub unsafe fn sytrd_bufferSize<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    _A: *mut T,
    lda: I,
    _D: *mut T::Real,
    _E: *mut T::Real,
    _tau: *mut T,
    lwork: *mut I,
) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "sytrd"(
                h, cvq!(conv::fill(uplo)), n, nul::<T>(), lda, nul::<T::Real>(), nul::<T::Real>(), nul::<T>(),
            )
            as (H, u32, I, *mut T, I, *mut T::Real, *mut T::Real, *mut T))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn sytrd<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    D: *mut T::Real,
    E: *mut T::Real,
    tau: *mut T,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe {
        workspace(h, work.cast(), lwork, elems::<T>, |l| sytrd_bufferSize(h, uplo, n, A, lda, D, E, tau, l))
    });
    check_roc!(zero_info(h, devInfo, 1));
    status(call!(T: "sytrd"(
            h, cv!(conv::fill(uplo)), n, A, lda, D, E, tau,
        ) as (H, u32, I, *mut T, I, *mut T::Real, *mut T::Real, *mut T)))
}

pub use sytrd as hetrd;
pub use sytrd_bufferSize as hetrd_bufferSize;

// SYTRF

pub unsafe fn sytrf_bufferSize<T: Prec>(h: H, n: I, _A: *mut T, lda: I, lwork: *mut I) -> Hs {
    check!(unsafe { begin(h, lwork) });
    let (st, sz) = cv!(query(h, || {
        Ok(status(call!(T: "sytrf"(
                h, rocblas_fill_upper, n, nul::<T>(), lda, nul::<I>(), nul::<I>(),
            ) as (H, u32, I, *mut T, I, *mut I, *mut I))))
    }));
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn sytrf<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    A: *mut T,
    lda: I,
    ipiv: *mut I,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
) -> Hs {
    check!(unsafe { workspace(h, work.cast(), lwork, elems::<T>, |l| sytrf_bufferSize(h, n, A, lda, l)) });
    status(
        call!(T: "sytrf"(h, cv!(conv::fill(uplo)), n, A, lda, ipiv, devInfo) as (H, u32, I, *mut T, I, *mut I, *mut I)),
    )
}
