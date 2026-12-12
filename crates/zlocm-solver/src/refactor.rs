//! hipSOLVER's refactorization API on cuSOLVER's (a hipsolverRf handle is a cuSOLVER one, and hipSOLVER's enums of
//! the API have cuSOLVER's values): the functions `forward.rs` does not forward. These check their enums as
//! hipSOLVER does, and the solves take any number of right-hand sides (cuSOLVER's one at a time).
#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::nv::{self, check, cusolver};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use std::sync::{LazyLock, Mutex, MutexGuard};
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::*;

pub unsafe fn hipsolverRfSetAlgs(
    handle: hipsolverRfHandle_t,
    fact_alg: hipsolverRfFactorization_t::Type,
    solve_alg: hipsolverRfTriangularSolve_t::Type,
) -> hipsolverStatus_t::Type {
    if fact_alg > 2 || !(1..=3).contains(&solve_alg) {
        return HIPSOLVER_STATUS_INVALID_ENUM;
    }
    // SAFETY: a handle hipsolverRfCreate made.
    nv::status(unsafe { (or_return!(cusolver()).cusolverRfSetAlgs)(handle, fact_alg, solve_alg) })
}

pub unsafe fn hipsolverRfSetMatrixFormat(
    handle: hipsolverRfHandle_t,
    format: hipsolverRfMatrixFormat_t::Type,
    diag: hipsolverRfUnitDiagonal_t::Type,
) -> hipsolverStatus_t::Type {
    if format > 1 || diag > 3 {
        return HIPSOLVER_STATUS_INVALID_ENUM;
    }
    // SAFETY: as above.
    nv::status(unsafe { (or_return!(cusolver()).cusolverRfSetMatrixFormat)(handle, format, diag) })
}

pub unsafe fn hipsolverRfSetResetValuesFastMode(
    handle: hipsolverRfHandle_t,
    fastMode: hipsolverRfResetValuesFastMode_t::Type,
) -> hipsolverStatus_t::Type {
    if fastMode > 1 {
        return HIPSOLVER_STATUS_INVALID_ENUM;
    }
    // SAFETY: as above.
    nv::status(unsafe { (or_return!(cusolver()).cusolverRfSetResetValuesFastMode)(handle, fastMode) })
}

pub unsafe fn hipsolverRfSolve(
    handle: hipsolverRfHandle_t,
    P: *mut c_int,
    Q: *mut c_int,
    nrhs: c_int,
    Temp: *mut f64,
    ldt: c_int,
    XF: *mut f64,
    ldxf: c_int,
) -> hipsolverStatus_t::Type {
    let s = or_return!(cusolver());
    if nrhs < 0 || ldxf < 0 {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    for j in 0..nrhs.max(1) as usize {
        let x = XF.wrapping_add(j * ldxf as usize);
        // SAFETY: the caller's handle, permutations and right-hand side `j`.
        or_return!(check(unsafe { (s.cusolverRfSolve)(handle, P, Q, nrhs.min(1), Temp, ldt, x, ldxf) }));
    }
    HIPSOLVER_STATUS_SUCCESS
}

// The batched API: cuSOLVER's batched analysis (cusolverRfBatchAnalyze) writes through a device pointer from the
// host and faults, so a batch is one cuSOLVER handle per matrix, set up like the user's handle, each refactored and
// solved by the non-batched functions.

/// The matrices' order and per-matrix handles of a batch.
type Batch = (usize, Vec<Handle>);

/// The batches of the handles hipsolverRfBatchSetupHost set up, by handle address.
fn batches() -> MutexGuard<'static, HashMap<usize, Batch>> {
    static BATCHES: LazyLock<Mutex<HashMap<usize, Batch>>> = LazyLock::new(Default::default);
    BATCHES.lock().unwrap_or_else(|e| e.into_inner())
}

/// A cuSOLVER refactorization handle, destroyed on drop.
struct Handle(nv::Handle);

// SAFETY: a cuSOLVER handle is not tied to a thread.
unsafe impl Send for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        if let Ok(s) = cusolver() {
            // SAFETY: a handle `like` made.
            unsafe { (s.cusolverRfDestroy)(self.0) };
        }
    }
}

/// A new cuSOLVER handle with `handle`'s algorithms, matrix format, numeric properties and reset mode.
fn like(s: &nv::Cusolver, handle: hipsolverRfHandle_t) -> Result<Handle, u32> {
    let mut h = null_mut();
    // SAFETY: cuSOLVER writes the new handle.
    check(unsafe { (s.cusolverRfCreate)(&mut h) })?;
    let new = Handle(h);
    let (mut fact, mut solve, mut format, mut diag, mut zero, mut boost, mut fast) = (0, 0, 0, 0, 0.0, 0.0, 0);
    // SAFETY: the caller's handle and the new one; the settings are read into locals.
    unsafe {
        check((s.cusolverRfGetAlgs)(handle, &mut fact, &mut solve))?;
        check((s.cusolverRfSetAlgs)(h, fact, solve))?;
        check((s.cusolverRfGetMatrixFormat)(handle, &mut format, &mut diag))?;
        check((s.cusolverRfSetMatrixFormat)(h, format, diag))?;
        check((s.cusolverRfGetNumericProperties)(handle, &mut zero, &mut boost))?;
        check((s.cusolverRfSetNumericProperties)(h, zero, boost))?;
        check((s.cusolverRfGetResetValuesFastMode)(handle, &mut fast))?;
        check((s.cusolverRfSetResetValuesFastMode)(h, fast))?;
    }
    Ok(new)
}

/// Runs `f` on each of the batch's handles (with the matrices' order), stopping at the first failure.
fn each(handle: hipsolverRfHandle_t, mut f: impl FnMut(usize, usize, nv::Handle) -> u32) -> hipsolverStatus_t::Type {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    let batches = batches();
    let Some((n, batch)) = batches.get(&(handle as usize)) else {
        return HIPSOLVER_STATUS_INTERNAL_ERROR; // not set up for a batch
    };
    for (i, h) in batch.iter().enumerate() {
        let s = f(i, *n, h.0);
        if s != HIPSOLVER_STATUS_SUCCESS {
            return s;
        }
    }
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfCreate(handle: *mut hipsolverRfHandle_t) -> hipsolverStatus_t::Type {
    if handle.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: cuSOLVER writes the new handle.
    nv::status(unsafe { (or_return!(cusolver()).cusolverRfCreate)(handle) })
}

pub unsafe fn hipsolverRfDestroy(handle: hipsolverRfHandle_t) -> hipsolverStatus_t::Type {
    if handle.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    batches().remove(&(handle as usize));
    // SAFETY: a handle hipsolverRfCreate made.
    nv::status(unsafe { (or_return!(cusolver()).cusolverRfDestroy)(handle) })
}

pub unsafe fn hipsolverRfBatchSetupHost(
    batchSize: c_int,
    n: c_int,
    nnzA: c_int,
    h_csrRowPtrA: *mut c_int,
    h_csrColIndA: *mut c_int,
    h_csrValA_array: *mut *mut f64,
    nnzL: c_int,
    h_csrRowPtrL: *mut c_int,
    h_csrColIndL: *mut c_int,
    h_csrValL: *mut f64,
    nnzU: c_int,
    h_csrRowPtrU: *mut c_int,
    h_csrColIndU: *mut c_int,
    h_csrValU: *mut f64,
    h_P: *mut c_int,
    h_Q: *mut c_int,
    handle: hipsolverRfHandle_t,
) -> hipsolverStatus_t::Type {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if batchSize < 1 || h_csrValA_array.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    let s = or_return!(cusolver());
    // SAFETY: the caller's array of `batchSize` matrices' values.
    let values = unsafe { std::slice::from_raw_parts(h_csrValA_array, batchSize as usize) };
    let mut batch = Vec::with_capacity(values.len());
    for &v in values {
        let h = or_return!(like(s, handle));
        // SAFETY: the caller's matrices and factors, on the new handle.
        or_return!(check(unsafe {
            (s.cusolverRfSetupHost)(
                n,
                nnzA,
                h_csrRowPtrA,
                h_csrColIndA,
                v,
                nnzL,
                h_csrRowPtrL,
                h_csrColIndL,
                h_csrValL,
                nnzU,
                h_csrRowPtrU,
                h_csrColIndU,
                h_csrValU,
                h_P,
                h_Q,
                h.0,
            )
        }));
        batch.push(h);
    }
    batches().insert(handle as usize, (n.max(0) as usize, batch));
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfBatchAnalyze(handle: hipsolverRfHandle_t) -> hipsolverStatus_t::Type {
    let s = or_return!(cusolver());
    // SAFETY: handles hipsolverRfBatchSetupHost set up.
    each(handle, |_, _, h| nv::status(unsafe { (s.cusolverRfAnalyze)(h) }))
}

pub unsafe fn hipsolverRfBatchRefactor(handle: hipsolverRfHandle_t) -> hipsolverStatus_t::Type {
    let s = or_return!(cusolver());
    // A zero pivot is not an error here: hipsolverRfBatchZeroPivot reports it.
    // SAFETY: as above.
    each(handle, |_, _, h| match nv::status(unsafe { (s.cusolverRfRefactor)(h) }) {
        HIPSOLVER_STATUS_ZERO_PIVOT => HIPSOLVER_STATUS_SUCCESS,
        st => st,
    })
}

pub unsafe fn hipsolverRfBatchResetValues(
    batchSize: c_int,
    n: c_int,
    nnzA: c_int,
    csrRowPtrA: *mut c_int,
    csrColIndA: *mut c_int,
    csrValA_array: *mut *mut f64,
    P: *mut c_int,
    Q: *mut c_int,
    handle: hipsolverRfHandle_t,
) -> hipsolverStatus_t::Type {
    let s = or_return!(cusolver());
    let size = batches().get(&(handle as usize)).map_or(0, |b| b.1.len());
    if csrValA_array.is_null() || (size != 0 && batchSize as usize != size) {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's array of the batch's values (checked to be the batch's size).
    let values = unsafe { std::slice::from_raw_parts(csrValA_array, size) };
    // SAFETY: the caller's matrices, on the batch's handles.
    each(handle, |i, _, h| {
        nv::status(unsafe { (s.cusolverRfResetValues)(n, nnzA, csrRowPtrA, csrColIndA, values[i], P, Q, h) })
    })
}

pub unsafe fn hipsolverRfBatchSolve(
    handle: hipsolverRfHandle_t,
    P: *mut c_int,
    Q: *mut c_int,
    nrhs: c_int,
    Temp: *mut f64,
    ldt: c_int,
    XF_array: *mut *mut f64,
    ldxf: c_int,
) -> hipsolverStatus_t::Type {
    let size = batches().get(&(handle as usize)).map_or(0, |b| b.1.len());
    if XF_array.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's array of the batch's right-hand sides.
    let xs = unsafe { std::slice::from_raw_parts(XF_array, size) };
    // SAFETY: the batch's handles; the caller's permutations, scratch and right-hand sides of matrix `i`.
    each(handle, |i, _, h| unsafe { hipsolverRfSolve(h, P, Q, nrhs, Temp, ldt, xs[i], ldxf) })
}

pub unsafe fn hipsolverRfBatchZeroPivot(handle: hipsolverRfHandle_t, position: *mut c_int) -> hipsolverStatus_t::Type {
    let s = or_return!(cusolver());
    if position.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    let mut any = false;
    let st = each(handle, |i, n, h| {
        // The first diagonal element of U at most the handle's effective zero (cuSOLVER's zero pivot), from the
        // bundled factors L - I + U.
        let (mut zero, mut boost) = (0.0, 0.0);
        let (mut nnz, mut rows, mut cols, mut vals) = (0, null_mut(), null_mut(), null_mut());
        // SAFETY: the batch's handle; cuSOLVER allocates the host copies, freed below.
        let st = nv::status(unsafe {
            match (s.cusolverRfGetNumericProperties)(h, &mut zero, &mut boost) {
                0 => (s.cusolverRfExtractBundledFactorsHost)(h, &mut nnz, &mut rows, &mut cols, &mut vals),
                e => e,
            }
        });
        if st != HIPSOLVER_STATUS_SUCCESS {
            return st;
        }
        let mut found = -1;
        // SAFETY: the CSR arrays cuSOLVER copied: `n` rows, `nnz` entries.
        unsafe {
            for r in 0..n {
                for k in *rows.add(r) as usize..*rows.add(r + 1) as usize {
                    if *cols.add(k) as usize == r && (*vals.add(k)).abs() <= zero && found < 0 {
                        found = r as c_int;
                    }
                }
            }
            free(rows.cast());
            free(cols.cast());
            free(vals.cast());
            *position.add(i) = found;
        }
        any |= found >= 0;
        HIPSOLVER_STATUS_SUCCESS
    });
    if st == HIPSOLVER_STATUS_SUCCESS && any { HIPSOLVER_STATUS_ZERO_PIVOT } else { st }
}

unsafe extern "C" {
    fn free(p: *mut c_void);
}
