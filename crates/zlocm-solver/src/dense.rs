//! hipSOLVER's dense operations on cuSOLVER, generic over the element type: the regular API (`hipsolverSgetrf`)
//! and the hipsolverDn functions without a regular one call these (`forward.rs`).
//!
//! As on AMD's hipSOLVER, a workspace is optional: without one (null, or smaller than the `_bufferSize` function
//! asks for) the function takes device memory of its own on the handle's stream. Workspace sizes are in elements of
//! the matrix type, as cuSOLVER's (gels's and gesv's in bytes, as their `size_t` says).
//!
//! Where cuSOLVER does less than hipSOLVER, zlocm composes: gesvd and gebrd of wide matrices work on the
//! conjugate transpose, gesvdaStridedBatched of wide matrices too, gels and gesv are QR / LU solves, potrsBatched is
//! two batched triangular solves (cuSOLVER's takes one right-hand side), and gesvdjBatched and syevjBatched of
//! matrices larger than cuSOLVER's batched limit (32) loop over the batch.
#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::handle::{Dn, Scratch, get};
use crate::nv::{Element, Lapack, blas, check, check_blas};
use std::ffi::{c_char, c_int, c_longlong, c_void};
use zlocm_kernels::{Kernels, Shape, args};
use zlocm_solver_sys::hipblasFillMode_t::*;
use zlocm_solver_sys::hipblasOperation_t::*;
use zlocm_solver_sys::hipblasSideMode_t::*;
use zlocm_solver_sys::hipsolverEigMode_t::*;
use zlocm_solver_sys::hipsolverEigRange_t::*;
use zlocm_solver_sys::hipsolverEigType_t::*;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::*;

/// `lwork` of a hipsolverDn function that takes a workspace but no size: the workspace holds what its
/// `_bufferSize` function asked for.
pub const SIZED: c_int = c_int::MAX;

/// The largest matrices cuSOLVER's gesvdjBatched and syevjBatched take.
const BATCHED_MAX: c_int = 32;

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/solver.fatbin")));

type R<T> = <T as Element>::Real;

/// The status of `f`'s result.
fn run(f: impl FnOnce() -> Result<(), u32>) -> u32 {
    f().err().unwrap_or(HIPSOLVER_STATUS_SUCCESS)
}

/// The size a cuSOLVER `_bufferSize` call writes.
fn size(f: impl FnOnce(*mut c_int) -> u32) -> Result<c_int, u32> {
    let mut n = 0;
    check(f(&mut n))?;
    Ok(n)
}

/// Writes `v` through the caller's `lwork`.
fn put<V>(lwork: *mut V, v: V) -> Result<(), u32> {
    if lwork.is_null() {
        return Err(HIPSOLVER_STATUS_INVALID_VALUE);
    }
    // SAFETY: the caller's pointer to the size.
    unsafe { *lwork = v };
    Ok(())
}

/// The workspace of `need` elements to give cuSOLVER: the caller's when it holds that many, else scratch (kept
/// alive by the second value).
fn workspace<T>(h: &Dn, work: *mut T, lwork: c_int, need: c_int) -> Result<(*mut T, Option<Scratch>), u32> {
    if !work.is_null() && (lwork == SIZED || lwork >= need) {
        return Ok((work, None));
    }
    let s = Scratch::of::<T>(need.max(0) as usize, h.stream())?;
    Ok((s.ptr(), Some(s)))
}

/// cuBLAS's fill mode of hipSOLVER's `uplo`.
pub(crate) fn fill(uplo: u32) -> Result<u32, u32> {
    match uplo {
        HIPBLAS_FILL_MODE_UPPER => Ok(blas::UPPER),
        HIPBLAS_FILL_MODE_LOWER => Ok(blas::LOWER),
        _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
    }
}

/// cuBLAS's operation of hipSOLVER's `op` on a complex matrix or not (a conjugate transpose of a real matrix is its
/// transpose).
pub(crate) fn op_of(op: u32, complex: bool) -> Result<u32, u32> {
    match op {
        HIPBLAS_OP_N => Ok(blas::OP_N),
        HIPBLAS_OP_T => Ok(blas::OP_T),
        HIPBLAS_OP_C if complex => Ok(blas::OP_C),
        HIPBLAS_OP_C => Ok(blas::OP_T),
        _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
    }
}

/// `op_of` for element type `T`.
fn op<T: Element>(op: u32) -> Result<u32, u32> {
    op_of(op, T::COMPLEX)
}

fn side(side: u32) -> Result<u32, u32> {
    match side {
        HIPBLAS_SIDE_LEFT => Ok(blas::LEFT),
        HIPBLAS_SIDE_RIGHT => Ok(blas::RIGHT),
        _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
    }
}

/// cuSOLVER's `cusolverEigMode_t`.
fn evect(jobz: u32) -> Result<u32, u32> {
    match jobz {
        HIPSOLVER_EIG_MODE_NOVECTOR => Ok(0),
        HIPSOLVER_EIG_MODE_VECTOR => Ok(1),
        _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
    }
}

/// cuSOLVER's `cusolverEigType_t`.
fn etype(itype: u32) -> Result<u32, u32> {
    match itype {
        HIPSOLVER_EIG_TYPE_1 => Ok(1),
        HIPSOLVER_EIG_TYPE_2 => Ok(2),
        HIPSOLVER_EIG_TYPE_3 => Ok(3),
        _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
    }
}

/// cuSOLVER's `cusolverEigRange_t`.
fn erange(range: u32) -> Result<u32, u32> {
    match range {
        HIPSOLVER_EIG_RANGE_ALL => Ok(1001),
        HIPSOLVER_EIG_RANGE_I => Ok(1002),
        HIPSOLVER_EIG_RANGE_V => Ok(1003),
        _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
    }
}

/// How `move_matrix` copies.
#[derive(Clone, Copy)]
enum Move {
    Copy = 0,
    ConjTranspose = 2,
}

/// Copies the `rows` x `cols` matrix `src` (leading dimension `lds`) to `dst`, or its conjugate transpose, for
/// `batch` matrices `strides` / `strided` elements apart, on the handle's stream.
unsafe fn move_matrix<T: Element>(
    h: &Dn,
    how: Move,
    rows: c_int,
    cols: c_int,
    src: *const T,
    lds: i64,
    strides: i64,
    dst: *mut T,
    ldd: i64,
    strided: i64,
    batch: c_int,
) -> Result<(), u32> {
    if rows <= 0 || cols <= 0 || batch <= 0 {
        return Ok(());
    }
    let shape = Shape {
        grid: ((rows as u32).div_ceil(16), (cols as u32).div_ceil(16), batch as u32),
        block: (16, 16, 1),
        shared: 0,
    };
    let mode = how as c_int;
    let name = format!("move_{}", T::KERNEL);
    // SAFETY: the kernel's parameters; the matrices are the caller's.
    unsafe { KERNELS.launch(&name, shape, h.stream(), &args![src, lds, strides, dst, ldd, strided, rows, cols, mode]) }
        .map_err(|_| HIPSOLVER_STATUS_EXECUTION_FAILED)
}

/// `info` = the first zero of the `n` diagonal elements of `a`, 0 when none is.
unsafe fn zero_diagonal<T: Element>(h: &Dn, a: *const T, lda: i64, n: c_int, info: *mut c_int) -> Result<(), u32> {
    let name = format!("zero_diagonal_{}", T::KERNEL);
    // SAFETY: the kernel's parameters; `a` and `info` are the caller's.
    unsafe { KERNELS.launch(&name, Shape::linear(1, 1), h.stream(), &args![a, lda, n, info]) }
        .map_err(|_| HIPSOLVER_STATUS_EXECUTION_FAILED)
}

/// Sets `n` ints of `p` to 0 on the handle's stream.
fn zero_ints(h: &Dn, p: *mut c_int, n: c_int) -> Result<(), u32> {
    if p.is_null() || n <= 0 {
        return Ok(());
    }
    let d = zlocm_cuda::driver().map_err(|_| HIPSOLVER_STATUS_NOT_INITIALIZED)?;
    // SAFETY: the caller's `n` ints.
    match unsafe { (d.cuMemsetD32Async)(p as u64, 0, n as usize, h.stream()) } {
        zlocm_cuda::CUDA_SUCCESS => Ok(()),
        _ => Err(HIPSOLVER_STATUS_EXECUTION_FAILED),
    }
}

/// Byte offsets of buffers of the sizes given, each 256-byte aligned, and their total.
fn carve(sizes: &[usize]) -> (Vec<usize>, usize) {
    let mut at = 0;
    let offsets = sizes
        .iter()
        .map(|s| {
            let o = at;
            at += s.div_ceil(256) * 256;
            o
        })
        .collect();
    (offsets, at)
}

/// The bytes of `sizes` (as `carve`) in the caller's workspace when it holds them all, else in scratch.
fn arena(h: &Dn, work: *mut c_void, lwork: usize, sizes: &[usize]) -> Result<(Vec<*mut u8>, Option<Scratch>), u32> {
    let (offsets, total) = carve(sizes);
    let (base, keep) = if !work.is_null() && lwork >= total {
        (work.cast::<u8>(), None)
    } else {
        let s = Scratch::new(total, h.stream())?;
        (s.ptr::<u8>(), Some(s))
    };
    Ok((offsets.iter().map(|&o| base.wrapping_add(o)).collect(), keep))
}

// orgbr, orgqr, orgtr, ormqr, ormtr: cuSOLVER's.

pub unsafe fn orgbr_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    side_: hipsolverSideMode_t,
    m: c_int,
    n: c_int,
    k: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let s = side(side_)?;
        put(lwork, size(|lw| unsafe { T::orgbr_bufferSize(h.dn(), s, m, n, k, A, lda, tau, lw) })?)
    })
}

pub unsafe fn orgbr<T: Lapack>(
    handle: hipsolverHandle_t,
    side_: hipsolverSideMode_t,
    m: c_int,
    n: c_int,
    k: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let s = side(side_)?;
        let need = size(|lw| unsafe { T::orgbr_bufferSize(h.dn(), s, m, n, k, A, lda, tau, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::orgbr(h.dn(), s, m, n, k, A, lda, tau, w, need, devInfo) })
    })
}

pub unsafe fn orgqr_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        put(lwork, size(|lw| unsafe { T::orgqr_bufferSize(h.dn(), m, n, k, A, lda, tau, lw) })?)
    })
}

pub unsafe fn orgqr<T: Lapack>(
    handle: hipsolverHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let need = size(|lw| unsafe { T::orgqr_bufferSize(h.dn(), m, n, k, A, lda, tau, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::orgqr(h.dn(), m, n, k, A, lda, tau, w, need, devInfo) })
    })
}

pub unsafe fn orgtr_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        put(lwork, size(|lw| unsafe { T::orgtr_bufferSize(h.dn(), u, n, A, lda, tau, lw) })?)
    })
}

pub unsafe fn orgtr<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        let need = size(|lw| unsafe { T::orgtr_bufferSize(h.dn(), u, n, A, lda, tau, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::orgtr(h.dn(), u, n, A, lda, tau, w, need, devInfo) })
    })
}

pub unsafe fn ormqr_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    side_: hipsolverSideMode_t,
    trans: hipsolverOperation_t,
    m: c_int,
    n: c_int,
    k: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    C: *mut T,
    ldc: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (s, t) = (side(side_)?, op::<T>(trans)?);
        put(lwork, size(|lw| unsafe { T::ormqr_bufferSize(h.dn(), s, t, m, n, k, A, lda, tau, C, ldc, lw) })?)
    })
}

pub unsafe fn ormqr<T: Lapack>(
    handle: hipsolverHandle_t,
    side_: hipsolverSideMode_t,
    trans: hipsolverOperation_t,
    m: c_int,
    n: c_int,
    k: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    C: *mut T,
    ldc: c_int,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (s, t) = (side(side_)?, op::<T>(trans)?);
        let need = size(|lw| unsafe { T::ormqr_bufferSize(h.dn(), s, t, m, n, k, A, lda, tau, C, ldc, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::ormqr(h.dn(), s, t, m, n, k, A, lda, tau, C, ldc, w, need, devInfo) })
    })
}

pub unsafe fn ormtr_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    side_: hipsolverSideMode_t,
    uplo: hipsolverFillMode_t,
    trans: hipsolverOperation_t,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    C: *mut T,
    ldc: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (s, u, t) = (side(side_)?, fill(uplo)?, op::<T>(trans)?);
        put(lwork, size(|lw| unsafe { T::ormtr_bufferSize(h.dn(), s, u, t, m, n, A, lda, tau, C, ldc, lw) })?)
    })
}

pub unsafe fn ormtr<T: Lapack>(
    handle: hipsolverHandle_t,
    side_: hipsolverSideMode_t,
    uplo: hipsolverFillMode_t,
    trans: hipsolverOperation_t,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    C: *mut T,
    ldc: c_int,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (s, u, t) = (side(side_)?, fill(uplo)?, op::<T>(trans)?);
        let need = size(|lw| unsafe { T::ormtr_bufferSize(h.dn(), s, u, t, m, n, A, lda, tau, C, ldc, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::ormtr(h.dn(), s, u, t, m, n, A, lda, tau, C, ldc, w, need, devInfo) })
    })
}

// gebrd: cuSOLVER's takes m >= n; a wide matrix is reduced through its conjugate transpose, whose reduction,
// conjugate-transposed back with the two tau arrays swapped, is LAPACK's lower bidiagonal form of the matrix.

/// cuSOLVER's gebrd workspace for an m x n matrix.
fn gebrd_size<T: Lapack>(h: &Dn, m: c_int, n: c_int) -> Result<c_int, u32> {
    size(|lw| unsafe { T::gebrd_bufferSize(h.dn(), m.max(n), m.min(n), lw) })
}

pub unsafe fn gebrd_bufferSize<T: Lapack>(handle: hipsolverHandle_t, m: c_int, n: c_int, lwork: *mut c_int) -> u32 {
    run(|| {
        let h = get(handle)?;
        put(lwork, gebrd_size::<T>(&h, m, n)?)
    })
}

pub unsafe fn gebrd<T: Lapack>(
    handle: hipsolverHandle_t,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    D: *mut R<T>,
    E: *mut R<T>,
    tauq: *mut T,
    taup: *mut T,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let need = gebrd_size::<T>(&h, m, n)?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        if m >= n || m < 0 || lda < m.max(1) {
            return check(unsafe { T::gebrd(h.dn(), m, n, A, lda, D, E, tauq, taup, w, need, devInfo) });
        }
        let t = Scratch::of::<T>(n as usize * m as usize, h.stream())?;
        let at = t.ptr::<T>();
        unsafe {
            move_matrix(&h, Move::ConjTranspose, m, n, A, lda.into(), 0, at, n.into(), 0, 1)?;
            check(T::gebrd(h.dn(), n, m, at, n, D, E, taup, tauq, w, need, devInfo))?;
            move_matrix(&h, Move::ConjTranspose, n, m, at, n.into(), 0, A, lda.into(), 0, 1)
        }
    })
}

// gels and gesv: least squares through QR, and LU solves (hipSOLVER's gels / gesv are rocSOLVER's, not cuSOLVER's
// iterative refinement; `niters` is left as it is, as AMD's leaves it).

/// The buffers of gels: tau, the right-hand sides being solved, the conjugate transpose of a wide A, cuSOLVER's
/// workspace (elements of T), and the info of the steps; and cuSOLVER's workspace size.
fn gels_sizes<T: Lapack>(h: &Dn, m: c_int, n: c_int, nrhs: c_int) -> Result<([usize; 5], c_int), u32> {
    let (big, small) = (m.max(n).max(1), m.min(n).max(1));
    let null = std::ptr::null_mut::<T>();
    let (rows, cols) = (big, small); // the factored matrix: A, or A^H when wide
    let (side_, trans) = if m >= n { (blas::LEFT, op::<T>(HIPBLAS_OP_C)?) } else { (blas::LEFT, blas::OP_N) };
    let geqrf = size(|lw| unsafe { T::geqrf_bufferSize(h.dn(), rows, cols, null, rows, lw) })?;
    let ormqr = size(|lw| unsafe {
        T::ormqr_bufferSize(h.dn(), side_, trans, big, nrhs.max(1), small, null, rows, null, null, big, lw)
    })?;
    let work = geqrf.max(ormqr);
    let t = size_of::<T>();
    let sizes = [
        small as usize * t,
        big as usize * nrhs.max(1) as usize * t,
        if m < n { big as usize * small as usize * t } else { 0 },
        work as usize * t,
        2 * size_of::<c_int>(),
    ];
    Ok((sizes, work))
}

pub unsafe fn gels_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    m: c_int,
    n: c_int,
    nrhs: c_int,
    _A: *mut T,
    _lda: c_int,
    _B: *mut T,
    _ldb: c_int,
    _X: *mut T,
    _ldx: c_int,
    lwork: *mut usize,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (sizes, _) = gels_sizes::<T>(&h, m, n, nrhs)?;
        put(lwork, carve(&sizes).1)
    })
}

pub unsafe fn gels<T: Lapack>(
    handle: hipsolverHandle_t,
    m: c_int,
    n: c_int,
    nrhs: c_int,
    A: *mut T,
    lda: c_int,
    B: *mut T,
    ldb: c_int,
    X: *mut T,
    ldx: c_int,
    work: *mut c_void,
    lwork: usize,
    _niters: *mut c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (big, small) = (m.max(n), m.min(n));
        if m < 0 || n < 0 || nrhs < 0 || lda < m.max(1) || ldb < big.max(1) || ldx < n.max(1) {
            return Err(HIPSOLVER_STATUS_INVALID_VALUE);
        }
        if devInfo.is_null() {
            return Err(HIPSOLVER_STATUS_INVALID_VALUE);
        }
        zero_ints(&h, devInfo, 1)?;
        if small == 0 || nrhs == 0 {
            return Ok(());
        }
        let (sizes, need) = gels_sizes::<T>(&h, m, n, nrhs)?;
        let (bufs, _keep) = arena(&h, work, lwork, &sizes)?;
        let (tau, w, at, cu, infos) =
            (bufs[0].cast::<T>(), bufs[1].cast::<T>(), bufs[2].cast::<T>(), bufs[3].cast::<T>(), bufs[4].cast());
        let one = T::real(1.0);
        unsafe {
            if m >= n {
                // A = Q R: X = R^-1 (Q^H B)(1:n).
                check(T::geqrf(h.dn(), m, n, A, lda, tau, cu, need, infos))?;
                move_matrix(&h, Move::Copy, m, nrhs, B, ldb.into(), 0, w, m.into(), 0, 1)?;
                let t = op::<T>(HIPBLAS_OP_C)?;
                check(T::ormqr(h.dn(), blas::LEFT, t, m, nrhs, n, A, lda, tau, w, m, cu, need, infos))?;
                zero_diagonal(&h, A, lda.into(), n, devInfo)?;
                check_blas(T::trsm(
                    h.blas(),
                    blas::LEFT,
                    blas::UPPER,
                    blas::OP_N,
                    blas::NON_UNIT,
                    n,
                    nrhs,
                    &one,
                    A,
                    lda,
                    w,
                    m,
                ))?;
                move_matrix(&h, Move::Copy, n, nrhs, w, m.into(), 0, X, ldx.into(), 0, 1)
            } else {
                // A^H = Q R: X = Q (R^-H B; 0), the solution of least norm.
                move_matrix(&h, Move::ConjTranspose, m, n, A, lda.into(), 0, at, n.into(), 0, 1)?;
                check(T::geqrf(h.dn(), n, m, at, n, tau, cu, need, infos))?;
                zero_ints(&h, w.cast(), (n as usize * nrhs as usize * size_of::<T>() / 4) as c_int)?;
                move_matrix(&h, Move::Copy, m, nrhs, B, ldb.into(), 0, w, n.into(), 0, 1)?;
                zero_diagonal(&h, at, n.into(), m, devInfo)?;
                let t = op::<T>(HIPBLAS_OP_C)?;
                check_blas(T::trsm(h.blas(), blas::LEFT, blas::UPPER, t, blas::NON_UNIT, m, nrhs, &one, at, n, w, n))?;
                check(T::ormqr(h.dn(), blas::LEFT, blas::OP_N, n, nrhs, m, at, n, tau, w, n, cu, need, infos))?;
                move_matrix(&h, Move::Copy, n, nrhs, w, n.into(), 0, X, ldx.into(), 0, 1)
            }
        }
    })
}

/// gesv's cuSOLVER workspace (elements of T) and the bytes of its buffers: that workspace, getrs's info, and the
/// pivots when the caller gives none.
fn gesv_sizes<T: Lapack>(h: &Dn, n: c_int, lda: c_int) -> Result<([usize; 3], c_int), u32> {
    let null = std::ptr::null_mut::<T>();
    let need = size(|lw| unsafe { T::getrf_bufferSize(h.dn(), n.max(1), n.max(1), null, lda.max(1), lw) })?;
    Ok(([need as usize * size_of::<T>(), size_of::<c_int>(), n.max(1) as usize * size_of::<c_int>()], need))
}

pub unsafe fn gesv_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    n: c_int,
    _nrhs: c_int,
    _A: *mut T,
    lda: c_int,
    _devIpiv: *mut c_int,
    _B: *mut T,
    _ldb: c_int,
    _X: *mut T,
    _ldx: c_int,
    lwork: *mut usize,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        put(lwork, carve(&gesv_sizes::<T>(&h, n, lda)?.0).1)
    })
}

pub unsafe fn gesv<T: Lapack>(
    handle: hipsolverHandle_t,
    n: c_int,
    nrhs: c_int,
    A: *mut T,
    lda: c_int,
    devIpiv: *mut c_int,
    B: *mut T,
    ldb: c_int,
    X: *mut T,
    ldx: c_int,
    work: *mut c_void,
    lwork: usize,
    _niters: *mut c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        if n < 0 || nrhs < 0 || lda < n.max(1) || ldb < n.max(1) || ldx < n.max(1) || devInfo.is_null() {
            return Err(HIPSOLVER_STATUS_INVALID_VALUE);
        }
        zero_ints(&h, devInfo, 1)?;
        if n == 0 {
            return Ok(());
        }
        let (sizes, _) = gesv_sizes::<T>(&h, n, lda)?;
        let (bufs, _keep) = arena(&h, work, lwork, &sizes)?;
        let ipiv = if devIpiv.is_null() { bufs[2].cast() } else { devIpiv };
        unsafe {
            check(T::getrf(h.dn(), n, n, A, lda, bufs[0].cast(), ipiv, devInfo))?;
            if nrhs == 0 {
                return Ok(());
            }
            move_matrix(&h, Move::Copy, n, nrhs, B, ldb.into(), 0, X, ldx.into(), 0, 1)?;
            check(T::getrs(h.dn(), blas::OP_N, n, nrhs, A, lda, ipiv, X, ldx, bufs[1].cast()))
        }
    })
}

pub unsafe fn geqrf_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        put(lwork, size(|lw| unsafe { T::geqrf_bufferSize(h.dn(), m, n, A, lda, lw) })?)
    })
}

pub unsafe fn geqrf<T: Lapack>(
    handle: hipsolverHandle_t,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    tau: *mut T,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let need = size(|lw| unsafe { T::geqrf_bufferSize(h.dn(), m, n, A, lda, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::geqrf(h.dn(), m, n, A, lda, tau, w, need, devInfo) })
    })
}

// gesvd: cuSOLVER's takes m >= n; a wide matrix's SVD is its conjugate transpose's, with U and V^H exchanged and
// conjugate-transposed.

/// The upper case of a job letter.
fn job(c: c_char) -> c_char {
    (c as u8).to_ascii_uppercase() as c_char
}

fn gesvd_size<T: Lapack>(h: &Dn, m: c_int, n: c_int) -> Result<c_int, u32> {
    size(|lw| unsafe { T::gesvd_bufferSize(h.dn(), m.max(n), m.min(n), lw) })
}

pub unsafe fn gesvd_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    _jobu: c_char,
    _jobv: c_char,
    m: c_int,
    n: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        put(lwork, gesvd_size::<T>(&h, m, n)?)
    })
}

pub unsafe fn gesvd<T: Lapack>(
    handle: hipsolverHandle_t,
    jobu: c_char,
    jobv: c_char,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    S: *mut R<T>,
    U: *mut T,
    ldu: c_int,
    V: *mut T,
    ldv: c_int,
    work: *mut T,
    lwork: c_int,
    rwork: *mut R<T>,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (ju, jv) = (job(jobu), job(jobv));
        let need = gesvd_size::<T>(&h, m, n)?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        if m >= n || m < 0 || n < 0 || lda < m.max(1) {
            return check(unsafe {
                T::gesvd(h.dn(), ju, jv, m, n, A, lda, S, U, ldu, V, ldv, w, need, rwork, devInfo)
            });
        }
        let valid = |c: c_char| matches!(c as u8, b'A' | b'S' | b'O' | b'N');
        if !valid(ju) || !valid(jv) || (ju == b'O' as c_char && jv == b'O' as c_char) {
            return Err(HIPSOLVER_STATUS_INVALID_VALUE);
        }
        // A^H (n x m, n > m) = U' S V'^H: U = V' = VT'^H (m x m), V^H = U'^H (n x n, or its first m rows).
        let at = Scratch::of::<T>(n as usize * m as usize, h.stream())?;
        let (wants_u, wants_v) = (ju != b'N' as c_char, jv != b'N' as c_char);
        let vt = Scratch::of::<T>(if wants_u { m as usize * m as usize } else { 0 }, h.stream())?;
        let u_cols = if jv == b'A' as c_char { n } else { m };
        let u = Scratch::of::<T>(if wants_v { n as usize * u_cols as usize } else { 0 }, h.stream())?;
        let ju2 = match jv as u8 {
            b'A' => b'A',
            b'N' => b'N',
            _ => b'S',
        } as c_char;
        let jv2 = if wants_u { b'A' } else { b'N' } as c_char;
        unsafe {
            move_matrix(&h, Move::ConjTranspose, m, n, A, lda.into(), 0, at.ptr(), n.into(), 0, 1)?;
            check(T::gesvd(h.dn(), ju2, jv2, n, m, at.ptr(), n, S, u.ptr(), n, vt.ptr(), m, w, need, rwork, devInfo))?;
            if wants_u {
                let (dst, ld) = if ju == b'O' as c_char { (A, lda) } else { (U, ldu) };
                move_matrix(&h, Move::ConjTranspose, m, m, vt.ptr::<T>(), m.into(), 0, dst, ld.into(), 0, 1)?;
            }
            if wants_v {
                let (dst, ld) = if jv == b'O' as c_char { (A, lda) } else { (V, ldv) };
                move_matrix(&h, Move::ConjTranspose, n, u_cols, u.ptr::<T>(), n.into(), 0, dst, ld.into(), 0, 1)?;
            }
        }
        Ok(())
    })
}

pub unsafe fn gesvdj_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    econ: c_int,
    m: c_int,
    n: c_int,
    A: *const T,
    lda: c_int,
    S: *const R<T>,
    U: *const T,
    ldu: c_int,
    V: *const T,
    ldv: c_int,
    lwork: *mut c_int,
    params: hipsolverGesvdjInfo_t,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let j = evect(jobz)?;
        put(
            lwork,
            size(|lw| unsafe { T::gesvdj_bufferSize(h.dn(), j, econ, m, n, A, lda, S, U, ldu, V, ldv, lw, params) })?,
        )
    })
}

pub unsafe fn gesvdj<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    econ: c_int,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    S: *mut R<T>,
    U: *mut T,
    ldu: c_int,
    V: *mut T,
    ldv: c_int,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
    params: hipsolverGesvdjInfo_t,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let j = evect(jobz)?;
        let need =
            size(|lw| unsafe { T::gesvdj_bufferSize(h.dn(), j, econ, m, n, A, lda, S, U, ldu, V, ldv, lw, params) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::gesvdj(h.dn(), j, econ, m, n, A, lda, S, U, ldu, V, ldv, w, need, devInfo, params) })
    })
}

/// gesvdjBatched's workspace: cuSOLVER's batched one for matrices it takes, else gesvdj's for one matrix.
unsafe fn gesvdj_batched_size<T: Lapack>(
    h: &Dn,
    j: u32,
    m: c_int,
    n: c_int,
    A: *const T,
    lda: c_int,
    S: *const R<T>,
    U: *const T,
    ldu: c_int,
    V: *const T,
    ldv: c_int,
    params: hipsolverGesvdjInfo_t,
    batch_count: c_int,
) -> Result<c_int, u32> {
    if m <= BATCHED_MAX && n <= BATCHED_MAX {
        size(|lw| unsafe {
            T::gesvdjBatched_bufferSize(h.dn(), j, m, n, A, lda, S, U, ldu, V, ldv, lw, params, batch_count)
        })
    } else {
        size(|lw| unsafe { T::gesvdj_bufferSize(h.dn(), j, 0, m, n, A, lda, S, U, ldu, V, ldv, lw, params) })
    }
}

pub unsafe fn gesvdjBatched_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    m: c_int,
    n: c_int,
    A: *const T,
    lda: c_int,
    S: *const R<T>,
    U: *const T,
    ldu: c_int,
    V: *const T,
    ldv: c_int,
    lwork: *mut c_int,
    params: hipsolverGesvdjInfo_t,
    batch_count: c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let j = evect(jobz)?;
        put(lwork, unsafe { gesvdj_batched_size(&h, j, m, n, A, lda, S, U, ldu, V, ldv, params, batch_count) }?)
    })
}

pub unsafe fn gesvdjBatched<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    S: *mut R<T>,
    U: *mut T,
    ldu: c_int,
    V: *mut T,
    ldv: c_int,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
    params: hipsolverGesvdjInfo_t,
    batch_count: c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let j = evect(jobz)?;
        let need = unsafe { gesvdj_batched_size(&h, j, m, n, A, lda, S, U, ldu, V, ldv, params, batch_count) }?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        if m <= BATCHED_MAX && n <= BATCHED_MAX {
            return check(unsafe {
                T::gesvdjBatched(h.dn(), j, m, n, A, lda, S, U, ldu, V, ldv, w, need, devInfo, params, batch_count)
            });
        }
        if m < 0 || n < 0 || batch_count < 0 {
            return Err(HIPSOLVER_STATUS_INVALID_VALUE);
        }
        let (a, s, u, v) =
            (lda as usize * n as usize, m.min(n) as usize, ldu as usize * m as usize, ldv as usize * n as usize);
        for b in 0..batch_count as usize {
            check(unsafe {
                T::gesvdj(
                    h.dn(),
                    j,
                    0,
                    m,
                    n,
                    A.wrapping_add(b * a),
                    lda,
                    S.wrapping_add(b * s),
                    U.wrapping_add(b * u),
                    ldu,
                    V.wrapping_add(b * v),
                    ldv,
                    w,
                    need,
                    devInfo.wrapping_add(b),
                    params,
                )
            })?;
        }
        Ok(())
    })
}

// gesvdaStridedBatched: cuSOLVER's takes m >= n; a wide matrix's is its conjugate transpose's with U and V
// exchanged (gesvda returns V, not V^H).

pub unsafe fn gesvdaStridedBatched_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    rank: c_int,
    m: c_int,
    n: c_int,
    A: *const T,
    lda: c_int,
    strideA: c_longlong,
    S: *const R<T>,
    strideS: c_longlong,
    U: *const T,
    ldu: c_int,
    strideU: c_longlong,
    V: *const T,
    ldv: c_int,
    strideV: c_longlong,
    lwork: *mut c_int,
    batch_count: c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let j = evect(jobz)?;
        let n = size(|lw| unsafe {
            if m >= n {
                T::gesvdaStridedBatched_bufferSize(
                    h.dn(),
                    j,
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
                    lw,
                    batch_count,
                )
            } else {
                let sa = n as i64 * m as i64;
                T::gesvdaStridedBatched_bufferSize(
                    h.dn(),
                    j,
                    rank,
                    n,
                    m,
                    A,
                    n,
                    sa,
                    S,
                    strideS,
                    V,
                    ldv,
                    strideV,
                    U,
                    ldu,
                    strideU,
                    lw,
                    batch_count,
                )
            }
        })?;
        put(lwork, n)
    })
}

pub unsafe fn gesvdaStridedBatched<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    rank: c_int,
    m: c_int,
    n: c_int,
    A: *const T,
    lda: c_int,
    strideA: c_longlong,
    S: *mut R<T>,
    strideS: c_longlong,
    U: *mut T,
    ldu: c_int,
    strideU: c_longlong,
    V: *mut T,
    ldv: c_int,
    strideV: c_longlong,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
    hRnrmF: *mut f64,
    batch_count: c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let j = evect(jobz)?;
        // hipSOLVER takes hRnrmF null (and leaves it untouched); cuSOLVER writes it.
        let mut norms = vec![0f64; batch_count.max(0) as usize];
        let hRnrmF = if hRnrmF.is_null() { norms.as_mut_ptr() } else { hRnrmF };
        // cuSOLVER reads and writes min(m, n) singular values per matrix; hipSOLVER's strideS may be less (rank).
        let k = i64::from(m.min(n).max(0));
        let narrow = strideS < k && batch_count > 0 && !S.is_null();
        let s_scratch =
            if narrow { Some(Scratch::of::<R<T>>(k as usize * batch_count as usize, h.stream())?) } else { None };
        let (user_s, user_stride) = (S, strideS);
        let (S, strideS) = match &s_scratch {
            Some(t) => (t.ptr::<R<T>>(), k),
            None => (S, strideS),
        };
        let solve = || -> Result<(), u32> {
            if m >= n || n < 0 || m < 0 || batch_count < 0 || lda < m.max(1) {
                let need = size(|lw| unsafe {
                    T::gesvdaStridedBatched_bufferSize(
                        h.dn(),
                        j,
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
                        lw,
                        batch_count,
                    )
                })?;
                let (w, _s) = workspace(&h, work, lwork, need)?;
                return check(unsafe {
                    T::gesvdaStridedBatched(
                        h.dn(),
                        j,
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
                        w,
                        need,
                        devInfo,
                        hRnrmF,
                        batch_count,
                    )
                });
            }
            let sa = n as i64 * m as i64;
            let at = Scratch::of::<T>(sa as usize * batch_count as usize, h.stream())?;
            let need = size(|lw| unsafe {
                T::gesvdaStridedBatched_bufferSize(
                    h.dn(),
                    j,
                    rank,
                    n,
                    m,
                    at.ptr(),
                    n,
                    sa,
                    S,
                    strideS,
                    V,
                    ldv,
                    strideV,
                    U,
                    ldu,
                    strideU,
                    lw,
                    batch_count,
                )
            })?;
            let (w, _s) = workspace(&h, work, lwork, need)?;
            unsafe {
                move_matrix(
                    &h,
                    Move::ConjTranspose,
                    m,
                    n,
                    A,
                    lda.into(),
                    strideA,
                    at.ptr(),
                    n.into(),
                    sa,
                    batch_count,
                )?;
                check(T::gesvdaStridedBatched(
                    h.dn(),
                    j,
                    rank,
                    n,
                    m,
                    at.ptr(),
                    n,
                    sa,
                    S,
                    strideS,
                    V,
                    ldv,
                    strideV,
                    U,
                    ldu,
                    strideU,
                    w,
                    need,
                    devInfo,
                    hRnrmF,
                    batch_count,
                ))
            }
        };
        solve()?;
        if narrow {
            // The first `rank` values of each matrix's, at the caller's stride.
            let width = rank.clamp(0, k as c_int).min(user_stride.max(0) as c_int) as usize * size_of::<R<T>>();
            let copy = zlocm_cuda::Memcpy2D {
                src_x_in_bytes: 0,
                src_y: 0,
                src_memory_type: zlocm_cuda::memory_type::DEVICE,
                src_host: std::ptr::null(),
                src_device: S as u64,
                src_array: std::ptr::null_mut(),
                src_pitch: k as usize * size_of::<R<T>>(),
                dst_x_in_bytes: 0,
                dst_y: 0,
                dst_memory_type: zlocm_cuda::memory_type::DEVICE,
                dst_host: std::ptr::null_mut(),
                dst_device: user_s as u64,
                dst_array: std::ptr::null_mut(),
                dst_pitch: user_stride.max(1) as usize * size_of::<R<T>>(),
                width_in_bytes: width,
                height: batch_count as usize,
            };
            let d = zlocm_cuda::driver().map_err(|_| HIPSOLVER_STATUS_NOT_INITIALIZED)?;
            // SAFETY: the scratch values and the caller's array of `batch_count` strides.
            if width > 0 && unsafe { (d.cuMemcpy2DAsync_v2)(&copy, h.stream()) } != zlocm_cuda::CUDA_SUCCESS {
                return Err(HIPSOLVER_STATUS_EXECUTION_FAILED);
            }
        }
        Ok(())
    })
}

pub unsafe fn getrf_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        put(lwork, size(|lw| unsafe { T::getrf_bufferSize(h.dn(), m, n, A, lda, lw) })?)
    })
}

/// LU with partial pivoting, or without pivoting when `devIpiv` is null (as rocSOLVER's getrf_npvt; cuSOLVER's
/// getrf does the same with no pivot array).
pub unsafe fn getrf<T: Lapack>(
    handle: hipsolverHandle_t,
    m: c_int,
    n: c_int,
    A: *mut T,
    lda: c_int,
    work: *mut T,
    lwork: c_int,
    devIpiv: *mut c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let need = size(|lw| unsafe { T::getrf_bufferSize(h.dn(), m, n, A, lda, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::getrf(h.dn(), m, n, A, lda, w, devIpiv, devInfo) })
    })
}

pub unsafe fn getrs_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    _trans: hipsolverOperation_t,
    _n: c_int,
    _nrhs: c_int,
    _A: *mut T,
    _lda: c_int,
    _devIpiv: *mut c_int,
    _B: *mut T,
    _ldb: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        get(handle)?;
        put(lwork, 0)
    })
}

pub unsafe fn getrs<T: Lapack>(
    handle: hipsolverHandle_t,
    trans: hipsolverOperation_t,
    n: c_int,
    nrhs: c_int,
    A: *mut T,
    lda: c_int,
    devIpiv: *mut c_int,
    B: *mut T,
    ldb: c_int,
    _work: *mut T,
    _lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let t = op::<T>(trans)?;
        check(unsafe { T::getrs(h.dn(), t, n, nrhs, A, lda, devIpiv, B, ldb, devInfo) })
    })
}

pub unsafe fn potrf_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        put(lwork, size(|lw| unsafe { T::potrf_bufferSize(h.dn(), u, n, A, lda, lw) })?)
    })
}

pub unsafe fn potrf<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        let need = size(|lw| unsafe { T::potrf_bufferSize(h.dn(), u, n, A, lda, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::potrf(h.dn(), u, n, A, lda, w, need, devInfo) })
    })
}

pub unsafe fn potrfBatched_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    _uplo: hipsolverFillMode_t,
    _n: c_int,
    _A: *mut *mut T,
    _lda: c_int,
    lwork: *mut c_int,
    _batch_count: c_int,
) -> u32 {
    run(|| {
        get(handle)?;
        put(lwork, 0)
    })
}

pub unsafe fn potrfBatched<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut *mut T,
    lda: c_int,
    _work: *mut T,
    _lwork: c_int,
    devInfo: *mut c_int,
    batch_count: c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        check(unsafe { T::potrfBatched(h.dn(), u, n, A, lda, devInfo, batch_count) })
    })
}

pub unsafe fn potri_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        put(lwork, size(|lw| unsafe { T::potri_bufferSize(h.dn(), u, n, A, lda, lw) })?)
    })
}

pub unsafe fn potri<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        let need = size(|lw| unsafe { T::potri_bufferSize(h.dn(), u, n, A, lda, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::potri(h.dn(), u, n, A, lda, w, need, devInfo) })
    })
}

pub unsafe fn potrs_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    _uplo: hipsolverFillMode_t,
    _n: c_int,
    _nrhs: c_int,
    _A: *mut T,
    _lda: c_int,
    _B: *mut T,
    _ldb: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        get(handle)?;
        put(lwork, 0)
    })
}

pub unsafe fn potrs<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    nrhs: c_int,
    A: *mut T,
    lda: c_int,
    B: *mut T,
    ldb: c_int,
    _work: *mut T,
    _lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        check(unsafe { T::potrs(h.dn(), u, n, nrhs, A, lda, B, ldb, devInfo) })
    })
}

pub unsafe fn potrsBatched_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    _uplo: hipsolverFillMode_t,
    _n: c_int,
    _nrhs: c_int,
    _A: *mut *mut T,
    _lda: c_int,
    _B: *mut *mut T,
    _ldb: c_int,
    lwork: *mut c_int,
    _batch_count: c_int,
) -> u32 {
    run(|| {
        get(handle)?;
        put(lwork, 0)
    })
}

/// Two batched triangular solves with the Cholesky factors (`A = L L^H`: `L Y = B`, `L^H X = Y`; `A = U^H U`:
/// `U^H Y = B`, `U X = Y`), any number of right-hand sides; each matrix's info is 0, as rocSOLVER's potrs has none.
pub unsafe fn potrsBatched<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    nrhs: c_int,
    A: *mut *mut T,
    lda: c_int,
    B: *mut *mut T,
    ldb: c_int,
    _work: *mut T,
    _lwork: c_int,
    devInfo: *mut c_int,
    batch_count: c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        if n < 0 || nrhs < 0 || lda < n.max(1) || ldb < n.max(1) || batch_count < 0 {
            return Err(HIPSOLVER_STATUS_INVALID_VALUE);
        }
        zero_ints(&h, devInfo, batch_count)?;
        if n == 0 || nrhs == 0 || batch_count == 0 {
            return Ok(());
        }
        let c = op::<T>(HIPBLAS_OP_C)?;
        let (first, second) = if u == blas::LOWER { (blas::OP_N, c) } else { (c, blas::OP_N) };
        let one = T::real(1.0);
        let (a, b) = (A as *const *const T, B as *const *mut T);
        for t in [first, second] {
            check_blas(unsafe {
                T::trsmBatched(h.blas(), blas::LEFT, u, t, blas::NON_UNIT, n, nrhs, &one, a, lda, b, ldb, batch_count)
            })?;
        }
        Ok(())
    })
}

pub unsafe fn syevd_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    D: *mut R<T>,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (j, u) = (evect(jobz)?, fill(uplo)?);
        put(lwork, size(|lw| unsafe { T::syevd_bufferSize(h.dn(), j, u, n, A, lda, D, lw) })?)
    })
}

pub unsafe fn syevd<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    D: *mut R<T>,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (j, u) = (evect(jobz)?, fill(uplo)?);
        let need = size(|lw| unsafe { T::syevd_bufferSize(h.dn(), j, u, n, A, lda, D, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::syevd(h.dn(), j, u, n, A, lda, D, w, need, devInfo) })
    })
}

pub unsafe fn syevdx_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    range: hipsolverEigRange_t::Type,
    uplo: hipblasFillMode_t::Type,
    n: c_int,
    A: *const T,
    lda: c_int,
    vl: R<T>,
    vu: R<T>,
    il: c_int,
    iu: c_int,
    nev: *mut c_int,
    W: *const R<T>,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (j, r, u) = (evect(jobz)?, erange(range)?, fill(uplo)?);
        put(lwork, size(|lw| unsafe { T::syevdx_bufferSize(h.dn(), j, r, u, n, A, lda, vl, vu, il, iu, nev, W, lw) })?)
    })
}

pub unsafe fn syevdx<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    range: hipsolverEigRange_t::Type,
    uplo: hipblasFillMode_t::Type,
    n: c_int,
    A: *mut T,
    lda: c_int,
    vl: R<T>,
    vu: R<T>,
    il: c_int,
    iu: c_int,
    nev: *mut c_int,
    W: *mut R<T>,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (j, r, u) = (evect(jobz)?, erange(range)?, fill(uplo)?);
        let mut ignored = 0;
        let need = size(|lw| unsafe {
            T::syevdx_bufferSize(h.dn(), j, r, u, n, A, lda, vl, vu, il, iu, &mut ignored, W, lw)
        })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::syevdx(h.dn(), j, r, u, n, A, lda, vl, vu, il, iu, nev, W, w, need, devInfo) })
    })
}

pub unsafe fn syevj_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    W: *mut R<T>,
    lwork: *mut c_int,
    params: hipsolverSyevjInfo_t,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (j, u) = (evect(jobz)?, fill(uplo)?);
        put(lwork, size(|lw| unsafe { T::syevj_bufferSize(h.dn(), j, u, n, A, lda, W, lw, params) })?)
    })
}

pub unsafe fn syevj<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    W: *mut R<T>,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
    params: hipsolverSyevjInfo_t,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (j, u) = (evect(jobz)?, fill(uplo)?);
        let need = size(|lw| unsafe { T::syevj_bufferSize(h.dn(), j, u, n, A, lda, W, lw, params) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::syevj(h.dn(), j, u, n, A, lda, W, w, need, devInfo, params) })
    })
}

/// syevjBatched's workspace: cuSOLVER's batched one for matrices it takes, else syevj's for one matrix.
unsafe fn syevj_batched_size<T: Lapack>(
    h: &Dn,
    j: u32,
    u: u32,
    n: c_int,
    A: *mut T,
    lda: c_int,
    W: *mut R<T>,
    params: hipsolverSyevjInfo_t,
    batch_count: c_int,
) -> Result<c_int, u32> {
    if n <= BATCHED_MAX {
        size(|lw| unsafe { T::syevjBatched_bufferSize(h.dn(), j, u, n, A, lda, W, lw, params, batch_count) })
    } else {
        size(|lw| unsafe { T::syevj_bufferSize(h.dn(), j, u, n, A, lda, W, lw, params) })
    }
}

pub unsafe fn syevjBatched_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    W: *mut R<T>,
    lwork: *mut c_int,
    params: hipsolverSyevjInfo_t,
    batch_count: c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (j, u) = (evect(jobz)?, fill(uplo)?);
        put(lwork, unsafe { syevj_batched_size(&h, j, u, n, A, lda, W, params, batch_count) }?)
    })
}

pub unsafe fn syevjBatched<T: Lapack>(
    handle: hipsolverHandle_t,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    W: *mut R<T>,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
    params: hipsolverSyevjInfo_t,
    batch_count: c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (j, u) = (evect(jobz)?, fill(uplo)?);
        let need = unsafe { syevj_batched_size(&h, j, u, n, A, lda, W, params, batch_count) }?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        if n <= BATCHED_MAX {
            return check(unsafe {
                T::syevjBatched(h.dn(), j, u, n, A, lda, W, w, need, devInfo, params, batch_count)
            });
        }
        if batch_count < 0 || lda < n {
            return Err(HIPSOLVER_STATUS_INVALID_VALUE);
        }
        let (a, s) = (lda as usize * n as usize, n as usize);
        for b in 0..batch_count as usize {
            check(unsafe {
                T::syevj(
                    h.dn(),
                    j,
                    u,
                    n,
                    A.wrapping_add(b * a),
                    lda,
                    W.wrapping_add(b * s),
                    w,
                    need,
                    devInfo.wrapping_add(b),
                    params,
                )
            })?;
        }
        Ok(())
    })
}

pub unsafe fn sygvd_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    itype: hipsolverEigType_t::Type,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    B: *mut T,
    ldb: c_int,
    W: *mut R<T>,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (i, j, u) = (etype(itype)?, evect(jobz)?, fill(uplo)?);
        put(lwork, size(|lw| unsafe { T::sygvd_bufferSize(h.dn(), i, j, u, n, A, lda, B, ldb, W, lw) })?)
    })
}

pub unsafe fn sygvd<T: Lapack>(
    handle: hipsolverHandle_t,
    itype: hipsolverEigType_t::Type,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    B: *mut T,
    ldb: c_int,
    W: *mut R<T>,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (i, j, u) = (etype(itype)?, evect(jobz)?, fill(uplo)?);
        let need = size(|lw| unsafe { T::sygvd_bufferSize(h.dn(), i, j, u, n, A, lda, B, ldb, W, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::sygvd(h.dn(), i, j, u, n, A, lda, B, ldb, W, w, need, devInfo) })
    })
}

pub unsafe fn sygvdx_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    itype: hipsolverEigType_t::Type,
    jobz: hipsolverEigMode_t::Type,
    range: hipsolverEigRange_t::Type,
    uplo: hipblasFillMode_t::Type,
    n: c_int,
    A: *const T,
    lda: c_int,
    B: *const T,
    ldb: c_int,
    vl: R<T>,
    vu: R<T>,
    il: c_int,
    iu: c_int,
    nev: *mut c_int,
    W: *const R<T>,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (i, j, r, u) = (etype(itype)?, evect(jobz)?, erange(range)?, fill(uplo)?);
        put(
            lwork,
            size(|lw| unsafe {
                T::sygvdx_bufferSize(h.dn(), i, j, r, u, n, A, lda, B, ldb, vl, vu, il, iu, nev, W, lw)
            })?,
        )
    })
}

pub unsafe fn sygvdx<T: Lapack>(
    handle: hipsolverHandle_t,
    itype: hipsolverEigType_t::Type,
    jobz: hipsolverEigMode_t::Type,
    range: hipsolverEigRange_t::Type,
    uplo: hipblasFillMode_t::Type,
    n: c_int,
    A: *mut T,
    lda: c_int,
    B: *mut T,
    ldb: c_int,
    vl: R<T>,
    vu: R<T>,
    il: c_int,
    iu: c_int,
    nev: *mut c_int,
    W: *mut R<T>,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (i, j, r, u) = (etype(itype)?, evect(jobz)?, erange(range)?, fill(uplo)?);
        let mut ignored = 0;
        let need = size(|lw| unsafe {
            T::sygvdx_bufferSize(h.dn(), i, j, r, u, n, A, lda, B, ldb, vl, vu, il, iu, &mut ignored, W, lw)
        })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::sygvdx(h.dn(), i, j, r, u, n, A, lda, B, ldb, vl, vu, il, iu, nev, W, w, need, devInfo) })
    })
}

pub unsafe fn sygvj_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    itype: hipsolverEigType_t::Type,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    B: *mut T,
    ldb: c_int,
    W: *mut R<T>,
    lwork: *mut c_int,
    params: hipsolverSyevjInfo_t,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (i, j, u) = (etype(itype)?, evect(jobz)?, fill(uplo)?);
        put(lwork, size(|lw| unsafe { T::sygvj_bufferSize(h.dn(), i, j, u, n, A, lda, B, ldb, W, lw, params) })?)
    })
}

pub unsafe fn sygvj<T: Lapack>(
    handle: hipsolverHandle_t,
    itype: hipsolverEigType_t::Type,
    jobz: hipsolverEigMode_t::Type,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    B: *mut T,
    ldb: c_int,
    W: *mut R<T>,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
    params: hipsolverSyevjInfo_t,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let (i, j, u) = (etype(itype)?, evect(jobz)?, fill(uplo)?);
        let need = size(|lw| unsafe { T::sygvj_bufferSize(h.dn(), i, j, u, n, A, lda, B, ldb, W, lw, params) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::sygvj(h.dn(), i, j, u, n, A, lda, B, ldb, W, w, need, devInfo, params) })
    })
}

pub unsafe fn sytrd_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    D: *mut R<T>,
    E: *mut R<T>,
    tau: *mut T,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        put(lwork, size(|lw| unsafe { T::sytrd_bufferSize(h.dn(), u, n, A, lda, D, E, tau, lw) })?)
    })
}

pub unsafe fn sytrd<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    D: *mut R<T>,
    E: *mut R<T>,
    tau: *mut T,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        let need = size(|lw| unsafe { T::sytrd_bufferSize(h.dn(), u, n, A, lda, D, E, tau, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::sytrd(h.dn(), u, n, A, lda, D, E, tau, w, need, devInfo) })
    })
}

pub unsafe fn sytrf_bufferSize<T: Lapack>(
    handle: hipsolverHandle_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    lwork: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        put(lwork, size(|lw| unsafe { T::sytrf_bufferSize(h.dn(), n, A, lda, lw) })?)
    })
}

pub unsafe fn sytrf<T: Lapack>(
    handle: hipsolverHandle_t,
    uplo: hipsolverFillMode_t,
    n: c_int,
    A: *mut T,
    lda: c_int,
    ipiv: *mut c_int,
    work: *mut T,
    lwork: c_int,
    devInfo: *mut c_int,
) -> u32 {
    run(|| {
        let h = get(handle)?;
        let u = fill(uplo)?;
        let need = size(|lw| unsafe { T::sytrf_bufferSize(h.dn(), n, A, lda, lw) })?;
        let (w, _s) = workspace(&h, work, lwork, need)?;
        check(unsafe { T::sytrf(h.dn(), u, n, A, lda, ipiv, w, need, devInfo) })
    })
}
