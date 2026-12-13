//! The typed hipsolverDn functions: AMD's `hipsolver_dense_common.cpp` passes each to the regular function of its
//! name (the same arguments, `const` cast away), and the few whose arguments differ to it with the workspace
//! arguments it lacks; `hipsolver_dense.cpp` sizes gesvd's workspace for every job and getrf's before calling, and
//! `hipsolver.cpp` has gesvdaStridedBatched, with no regular form, on rocSOLVER's gesvdx.
#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::roc::*;
use crate::typed::{self, begin, finish, split};
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_rocsolver_sys::rocblas_srange_::rocblas_srange_index;
use zlocm_solver_sys::hipsolverStatus_t::*;

pub use typed::{
    gebrd, gebrd_bufferSize, gels, geqrf, geqrf_bufferSize, gesv, gesvd, gesvdj, gesvdj_bufferSize, gesvdjBatched,
    gesvdjBatched_bufferSize, getrf_bufferSize, heevd, heevd_bufferSize, heevdx, heevdx_bufferSize, heevj,
    heevj_bufferSize, heevjBatched, heevjBatched_bufferSize, hegvd, hegvd_bufferSize, hegvdx, hegvdx_bufferSize, hegvj,
    hegvj_bufferSize, hetrd, hetrd_bufferSize, orgbr, orgbr_bufferSize, orgqr, orgqr_bufferSize, orgtr,
    orgtr_bufferSize, ormqr, ormqr_bufferSize, ormtr, ormtr_bufferSize, potrf, potrf_bufferSize, potri,
    potri_bufferSize, syevd, syevd_bufferSize, syevdx, syevdx_bufferSize, syevj, syevj_bufferSize, syevjBatched,
    syevjBatched_bufferSize, sygvd, sygvd_bufferSize, sygvdx, sygvdx_bufferSize, sygvj, sygvj_bufferSize, sytrd,
    sytrd_bufferSize, sytrf, sytrf_bufferSize, ungbr, ungbr_bufferSize, ungqr, ungqr_bufferSize, ungtr,
    ungtr_bufferSize, unmqr, unmqr_bufferSize, unmtr, unmtr_bufferSize,
};

type I = c_int;

pub unsafe fn gels_bufferSize<T: Prec>(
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
    _work: *mut c_void,
    lwork: *mut usize,
) -> Hs {
    // SAFETY: the caller's.
    unsafe { typed::gels_bufferSize(h, m, n, nrhs, A, lda, B, ldb, X, ldx, lwork) }
}

pub unsafe fn gesv_bufferSize<T: Prec>(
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
    _work: *mut c_void,
    lwork: *mut usize,
) -> Hs {
    // SAFETY: the caller's.
    unsafe { typed::gesv_bufferSize(h, n, nrhs, A, lda, devIpiv, B, ldb, X, ldx, lwork) }
}

/// The largest workspace of the fifteen job pairs (all but `'O'`, `'O'`).
pub unsafe fn gesvd_bufferSize<T: Prec>(h: H, m: I, n: I, lwork: *mut I) -> Hs {
    let mut most = 0;
    for jobu in *b"NASO" {
        for jobv in *b"NASO" {
            if (jobu, jobv) == (b'O', b'O') {
                continue;
            }
            let mut size = 0;
            // SAFETY: the caller's handle.
            check!(unsafe { typed::gesvd_bufferSize::<T>(h, jobu as i8, jobv as i8, m, n, &mut size) });
            most = most.max(size);
        }
    }
    // SAFETY: the caller's pointer, which AMD's hipSOLVER writes unchecked.
    unsafe { *lwork = most };
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn getrf<T: Prec>(
    h: H,
    m: I,
    n: I,
    A: *mut T,
    lda: I,
    work: *mut T,
    devIpiv: *mut I,
    devInfo: *mut I,
) -> Hs {
    let mut lwork = 0;
    // SAFETY: the caller's.
    check!(unsafe { typed::getrf_bufferSize(h, m, n, A, lda, &mut lwork) });
    // SAFETY: the caller's.
    unsafe { typed::getrf(h, m, n, A, lda, work, lwork, devIpiv, devInfo) }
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
    devInfo: *mut I,
) -> Hs {
    // SAFETY: the caller's.
    unsafe { typed::getrs(h, trans, n, nrhs, A, lda, devIpiv, B, ldb, null_mut(), 0, devInfo) }
}

pub unsafe fn potrfBatched<T: Prec>(
    h: H,
    uplo: u32,
    n: I,
    A: *mut *mut T,
    lda: I,
    devInfo: *mut I,
    batch_count: I,
) -> Hs {
    // SAFETY: the caller's.
    unsafe { typed::potrfBatched(h, uplo, n, A, lda, null_mut(), 0, devInfo, batch_count) }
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
    devInfo: *mut I,
) -> Hs {
    // SAFETY: the caller's.
    unsafe { typed::potrs(h, uplo, n, nrhs, A, lda, B, ldb, null_mut(), 0, devInfo) }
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
    devInfo: *mut I,
    batch_count: I,
) -> Hs {
    // SAFETY: the caller's.
    unsafe { typed::potrsBatched(h, uplo, n, nrhs, A, lda, B, ldb, null_mut(), 0, devInfo, batch_count) }
}

// GESVDA_STRIDED_BATCHED: rocSOLVER's gesvdx of the `rank` largest singular values; `hRnrmF` is not written.

pub unsafe fn gesvdaStridedBatched_bufferSize<T: Prec>(
    h: H,
    jobz: u32,
    rank: I,
    m: I,
    n: I,
    _A: *const T,
    lda: I,
    strideA: i64,
    _S: *const T::Real,
    strideS: i64,
    _U: *const T,
    ldu: I,
    strideU: i64,
    _V: *const T,
    ldv: I,
    strideV: i64,
    lwork: *mut I,
    batch_count: I,
) -> Hs {
    // SAFETY: the caller's pointer.
    check!(unsafe { begin(h, lwork) });
    let q = Query::start(h);
    let st = status(call!(T: "gesvdx_notransv_strided_batched"(
        h, cv!(conv::evect2svect(jobz, 1)), cv!(conv::evect2svect(jobz, 1)), rocblas_srange_index, m, n,
        null_mut::<T>(), lda, strideA, T::real(0.0), T::real(0.0), 1, rank, null_mut::<I>(), null_mut::<T::Real>(),
        strideS, null_mut::<T>(), ldu, strideU, null_mut::<T>(), ldv, strideV, null_mut::<I>(), i64::from(n),
        null_mut::<I>(), batch_count,
    )
    as (
        H, u32, u32, u32, I, I, *mut T, I, i64, T::Real, T::Real, I, I, *mut I, *mut T::Real, i64, *mut T, I, i64,
        *mut T, I, i64, *mut I, i64, *mut I, I,
    )));
    let sz = q.stop();
    // space for the nsv and ifail arrays
    let size_nsv = size_of::<I>().wrapping_mul(batch_count as usize);
    let size_ifail = size_of::<I>().wrapping_mul(m.min(n) as usize).wrapping_mul(batch_count as usize);
    let q = Query::start(h);
    set_optimal(h, &[sz, size_nsv, size_ifail]);
    let sz = q.stop();
    // SAFETY: the caller's pointer.
    unsafe { finish::<T>(st, sz, lwork, true) }
}

pub unsafe fn gesvdaStridedBatched<T: Prec>(
    h: H,
    jobz: u32,
    rank: I,
    m: I,
    n: I,
    A: *const T,
    lda: I,
    strideA: i64,
    S: *mut T::Real,
    strideS: i64,
    U: *mut T,
    ldu: I,
    strideU: i64,
    V: *mut T,
    ldv: I,
    strideV: i64,
    work: *mut T,
    lwork: I,
    devInfo: *mut I,
    _hRnrmF: *mut f64,
    batch_count: I,
) -> Hs {
    if h.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    let mut mem = DeviceMalloc::none();
    let (nsv, ifail): (*mut I, *mut I);
    let k = m.min(n);
    if !work.is_null() && lwork != 0 {
        // AMD's split of the caller's workspace: nsv, ifail, then rocSOLVER's (each piece aligned, see `split`).
        nsv = work.cast();
        let (mut w, mut bytes) = (work.cast::<c_void>(), ws_bytes::<T>(lwork));
        if batch_count > 0 {
            (w, bytes) = split(w, size_of::<I>() * batch_count as usize, bytes);
        }
        ifail = w.cast();
        if k.wrapping_mul(batch_count) > 0 {
            (w, bytes) = split(w, size_of::<I>() * k.wrapping_mul(batch_count) as usize, bytes);
        }
        check_roc!(set_workspace(h, w, bytes));
    } else {
        let mut lwork = lwork;
        check!(unsafe {
            gesvdaStridedBatched_bufferSize::<T>(
                h,
                jobz,
                rank,
                m,
                n,
                A,
                lda,
                strideA,
                S,
                strideS,
                U,
                ldu,
                strideU,
                V,
                ldv,
                strideV,
                &mut lwork,
                batch_count,
            )
        });
        check_roc!(manage_workspace(h, ws_bytes::<T>(lwork)));
        let sizes = [
            size_of::<I>().wrapping_mul(batch_count as usize),
            size_of::<I>().wrapping_mul(k as usize).wrapping_mul(batch_count as usize),
        ];
        mem = match DeviceMalloc::new(h, &sizes) {
            Ok(mem) if mem.ok() => mem,
            _ => return HIPSOLVER_STATUS_ALLOC_FAILED,
        };
        nsv = mem.get(0).cast();
        ifail = mem.get(1).cast();
    }
    let st = status(call!(T: "gesvdx_notransv_strided_batched"(
        h, cv!(conv::evect2svect(jobz, 1)), cv!(conv::evect2svect(jobz, 1)), rocblas_srange_index, m, n,
        A.cast_mut(), lda, strideA, T::real(0.0), T::real(0.0), 1, rank, nsv, S, strideS, U, ldu, strideU, V, ldv,
        strideV, ifail, i64::from(k), devInfo, batch_count,
    )
    as (
        H, u32, u32, u32, I, I, *mut T, I, i64, T::Real, T::Real, I, I, *mut I, *mut T::Real, i64, *mut T, I, i64,
        *mut T, I, i64, *mut I, i64, *mut I, I,
    )));
    drop(mem);
    st
}
