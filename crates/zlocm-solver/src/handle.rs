//! hipSOLVER's handles, streams and determinism, and the gesvdj / syevj parameter objects, as AMD's `hipsolver.cpp`
//! has them: a hipSOLVER handle is a rocBLAS handle (torch casts it to one, for rocSOLVER's strided-batched syevd),
//! its stream rocBLAS's, its deterministic mode rocBLAS's atomics mode.
#![allow(non_snake_case)]

use crate::roc::{H, Hs, call, check_roc, conv, cv, log_begin, log_end, status};
use std::ffi::{c_int, c_void};
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::*;

pub unsafe fn hipsolverCreate(handle: *mut hipsolverHandle_t) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_HANDLE_IS_NULLPTR;
    }
    log_begin();
    let s = status(call!(Rocblas: "rocblas_create_handle"(handle) as (*mut H)));
    if s == HIPSOLVER_STATUS_SUCCESS {
        // SAFETY: rocBLAS wrote the handle. Its calls run in the context it was made in.
        crate::entry::HANDLES.insert(unsafe { *handle }.cast());
    }
    s
}

pub unsafe fn hipsolverDestroy(handle: hipsolverHandle_t) -> Hs {
    log_end();
    crate::entry::HANDLES.remove(handle.cast());
    status(call!(Rocblas: "rocblas_destroy_handle"(handle) as (H)))
}

pub unsafe fn hipsolverSetStream(handle: hipsolverHandle_t, streamId: hipStream_t) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    status(call!(Rocblas: "rocblas_set_stream"(handle, streamId.cast()) as (H, *mut c_void)))
}

pub unsafe fn hipsolverGetStream(handle: hipsolverHandle_t, streamId: *mut hipStream_t) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    status(call!(Rocblas: "rocblas_get_stream"(handle, streamId.cast()) as (H, *mut *mut c_void)))
}

pub unsafe fn hipsolverSetDeterministicMode(handle: hipsolverHandle_t, mode: hipsolverDeterministicMode_t::Type) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    status(call!(Rocblas: "rocblas_set_atomics_mode"(handle, cv!(conv::deterministic(mode))) as (H, u32)))
}

pub unsafe fn hipsolverGetDeterministicMode(
    handle: hipsolverHandle_t,
    mode: *mut hipsolverDeterministicMode_t::Type,
) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    if mode.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    let mut dmode = 0u32;
    check_roc!(call!(Rocblas: "rocblas_get_atomics_mode"(handle, &mut dmode as *mut u32) as (H, *mut u32)));
    // SAFETY: the caller's pointer.
    unsafe { *mode = cv!(conv::deterministic_back(dmode)) };
    HIPSOLVER_STATUS_SUCCESS
}

/// `hipsolverGesvdjInfo` and `hipsolverSyevjInfo`: the Jacobi methods' parameters, and device memory for the sweeps
/// and residual of each problem of the last call (a residual of `float` precision is written as a `float`).
pub struct Jacobi {
    pub capacity: c_int,
    pub batch_count: c_int,
    pub n_sweeps: *mut c_int,
    pub residual: *mut f64,
    pub max_sweeps: c_int,
    pub tolerance: f64,
    pub is_batched: bool,
    pub is_float: bool,
    pub sort_eig: bool,
}

impl Jacobi {
    fn new() -> Self {
        Self {
            capacity: 0,
            batch_count: 0,
            n_sweeps: std::ptr::null_mut(),
            residual: std::ptr::null_mut(),
            max_sweeps: 100,
            tolerance: 0.0,
            is_batched: false,
            is_float: false,
            sort_eig: true,
        }
    }

    /// Room for `bc` problems (`malloc`): reallocated only when larger than before.
    pub fn malloc(&mut self, bc: c_int) -> Hs {
        if self.capacity < bc {
            if self.capacity > 0 && !crate::roc::free(self.n_sweeps.cast()) {
                return HIPSOLVER_STATUS_INTERNAL_ERROR;
            }
            // AMD's puts the residuals right after the sweeps, at 4-byte alignment, which AMD's GPUs store doubles
            // at; NVIDIA's fault on it, so the residuals start at the next multiple of 8.
            let sweeps = (size_of::<c_int>() * bc as usize).next_multiple_of(size_of::<f64>());
            let bytes = sweeps + size_of::<f64>() * bc as usize;
            let Some(p) = crate::roc::malloc(bytes) else {
                self.capacity = 0;
                return HIPSOLVER_STATUS_ALLOC_FAILED;
            };
            self.n_sweeps = p.cast();
            self.residual = p.cast::<u8>().wrapping_add(sweeps).cast();
            self.capacity = bc;
            self.batch_count = bc;
        }
        HIPSOLVER_STATUS_SUCCESS
    }

    fn free(&mut self) {
        if self.capacity > 0 {
            crate::roc::free(self.n_sweeps.cast());
            self.capacity = 0;
        }
    }

    /// The object `info` points at, if not null.
    pub unsafe fn get<'a>(info: *mut c_void) -> Option<&'a mut Jacobi> {
        // SAFETY: a pointer `create` returned, the API's contract.
        unsafe { info.cast::<Jacobi>().as_mut() }
    }

    unsafe fn create(info: *mut *mut c_void) -> Hs {
        if info.is_null() {
            return HIPSOLVER_STATUS_INVALID_VALUE;
        }
        // SAFETY: the caller's pointer.
        unsafe { *info = Box::into_raw(Box::new(Jacobi::new())).cast() };
        HIPSOLVER_STATUS_SUCCESS
    }

    unsafe fn destroy(info: *mut c_void) -> Hs {
        if info.is_null() {
            return HIPSOLVER_STATUS_INVALID_VALUE;
        }
        // SAFETY: made by `create`.
        let mut params = unsafe { Box::from_raw(info.cast::<Jacobi>()) };
        params.free();
        HIPSOLVER_STATUS_SUCCESS
    }

    unsafe fn set(info: *mut c_void, f: impl FnOnce(&mut Jacobi) -> Hs) -> Hs {
        // SAFETY: the caller's.
        match unsafe { Jacobi::get(info) } {
            Some(p) => f(p),
            None => HIPSOLVER_STATUS_INVALID_VALUE,
        }
    }

    unsafe fn residual(handle: H, info: *mut c_void, residual: *mut f64) -> Hs {
        if handle.is_null() {
            return HIPSOLVER_STATUS_HANDLE_IS_NULLPTR;
        }
        // SAFETY: the caller's.
        let Some(params) = (unsafe { Jacobi::get(info) }) else { return HIPSOLVER_STATUS_INVALID_VALUE };
        if residual.is_null() {
            return HIPSOLVER_STATUS_INVALID_VALUE;
        }
        if params.is_batched {
            return HIPSOLVER_STATUS_NOT_SUPPORTED;
        }
        if params.capacity <= 0 {
            return HIPSOLVER_STATUS_INTERNAL_ERROR;
        }
        if params.is_float {
            let mut result = 0f32;
            if !crate::roc::memcpy((&mut result as *mut f32).cast(), params.residual.cast(), size_of::<f32>()) {
                return HIPSOLVER_STATUS_INTERNAL_ERROR;
            }
            // SAFETY: the caller's pointer.
            unsafe { *residual = f64::from(result) };
        } else if !crate::roc::memcpy(residual.cast(), params.residual.cast(), size_of::<f64>()) {
            return HIPSOLVER_STATUS_INTERNAL_ERROR;
        }
        HIPSOLVER_STATUS_SUCCESS
    }

    unsafe fn sweeps(handle: H, info: *mut c_void, executed_sweeps: *mut c_int) -> Hs {
        if handle.is_null() {
            return HIPSOLVER_STATUS_HANDLE_IS_NULLPTR;
        }
        // SAFETY: the caller's.
        let Some(params) = (unsafe { Jacobi::get(info) }) else { return HIPSOLVER_STATUS_INVALID_VALUE };
        if executed_sweeps.is_null() {
            return HIPSOLVER_STATUS_INVALID_VALUE;
        }
        if params.is_batched {
            return HIPSOLVER_STATUS_NOT_SUPPORTED;
        }
        if params.capacity <= 0 {
            return HIPSOLVER_STATUS_INTERNAL_ERROR;
        }
        if !crate::roc::memcpy(executed_sweeps.cast(), params.n_sweeps.cast(), size_of::<c_int>()) {
            return HIPSOLVER_STATUS_INTERNAL_ERROR;
        }
        HIPSOLVER_STATUS_SUCCESS
    }
}

fn max_sweeps(p: &mut Jacobi, max_sweeps: c_int) -> Hs {
    if max_sweeps <= 0 {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    p.max_sweeps = max_sweeps;
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverCreateGesvdjInfo(info: *mut hipsolverGesvdjInfo_t) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::create(info) }
}

pub unsafe fn hipsolverDestroyGesvdjInfo(info: hipsolverGesvdjInfo_t) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::destroy(info) }
}

pub unsafe fn hipsolverXgesvdjSetMaxSweeps(info: hipsolverGesvdjInfo_t, sweeps: c_int) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::set(info, |p| max_sweeps(p, sweeps)) }
}

pub unsafe fn hipsolverXgesvdjSetSortEig(info: hipsolverGesvdjInfo_t, sort_eig: c_int) -> Hs {
    // SAFETY: the caller's.
    unsafe {
        Jacobi::set(info, |p| {
            p.sort_eig = sort_eig != 0;
            HIPSOLVER_STATUS_SUCCESS
        })
    }
}

pub unsafe fn hipsolverXgesvdjSetTolerance(info: hipsolverGesvdjInfo_t, tolerance: f64) -> Hs {
    // SAFETY: the caller's.
    unsafe {
        Jacobi::set(info, |p| {
            p.tolerance = tolerance;
            HIPSOLVER_STATUS_SUCCESS
        })
    }
}

pub unsafe fn hipsolverXgesvdjGetResidual(handle: H, info: hipsolverGesvdjInfo_t, residual: *mut f64) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::residual(handle, info, residual) }
}

pub unsafe fn hipsolverXgesvdjGetSweeps(handle: H, info: hipsolverGesvdjInfo_t, executed_sweeps: *mut c_int) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::sweeps(handle, info, executed_sweeps) }
}

pub unsafe fn hipsolverCreateSyevjInfo(info: *mut hipsolverSyevjInfo_t) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::create(info) }
}

pub unsafe fn hipsolverDestroySyevjInfo(info: hipsolverSyevjInfo_t) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::destroy(info) }
}

pub unsafe fn hipsolverXsyevjSetMaxSweeps(info: hipsolverSyevjInfo_t, sweeps: c_int) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::set(info, |p| max_sweeps(p, sweeps)) }
}

pub unsafe fn hipsolverXsyevjSetSortEig(info: hipsolverSyevjInfo_t, sort_eig: c_int) -> Hs {
    // SAFETY: the caller's.
    unsafe {
        Jacobi::set(info, |p| {
            p.sort_eig = sort_eig != 0;
            HIPSOLVER_STATUS_SUCCESS
        })
    }
}

pub unsafe fn hipsolverXsyevjSetTolerance(info: hipsolverSyevjInfo_t, tolerance: f64) -> Hs {
    // SAFETY: the caller's.
    unsafe {
        Jacobi::set(info, |p| {
            p.tolerance = tolerance;
            HIPSOLVER_STATUS_SUCCESS
        })
    }
}

pub unsafe fn hipsolverXsyevjGetResidual(handle: H, info: hipsolverSyevjInfo_t, residual: *mut f64) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::residual(handle, info, residual) }
}

pub unsafe fn hipsolverXsyevjGetSweeps(handle: H, info: hipsolverSyevjInfo_t, executed_sweeps: *mut c_int) -> Hs {
    // SAFETY: the caller's.
    unsafe { Jacobi::sweeps(handle, info, executed_sweeps) }
}

/// The hipsolverDn functions of these: the regular ones of their names (`hipsolver_dense_common.cpp`).
macro_rules! dn {
    ($($dn:ident => $f:ident($($a:ident: $t:ty),*);)*) => {$(
        pub unsafe fn $dn($($a: $t),*) -> Hs {
            // SAFETY: the caller's.
            unsafe { $f($($a),*) }
        }
    )*};
}

dn! {
    hipsolverDnCreate => hipsolverCreate(handle: *mut hipsolverHandle_t);
    hipsolverDnDestroy => hipsolverDestroy(handle: hipsolverHandle_t);
    hipsolverDnSetStream => hipsolverSetStream(handle: hipsolverHandle_t, streamId: hipStream_t);
    hipsolverDnGetStream => hipsolverGetStream(handle: hipsolverHandle_t, streamId: *mut hipStream_t);
    hipsolverDnSetDeterministicMode => hipsolverSetDeterministicMode(handle: hipsolverHandle_t, mode: u32);
    hipsolverDnGetDeterministicMode => hipsolverGetDeterministicMode(handle: hipsolverHandle_t, mode: *mut u32);
    hipsolverDnCreateGesvdjInfo => hipsolverCreateGesvdjInfo(info: *mut hipsolverGesvdjInfo_t);
    hipsolverDnDestroyGesvdjInfo => hipsolverDestroyGesvdjInfo(info: hipsolverGesvdjInfo_t);
    hipsolverDnXgesvdjSetMaxSweeps => hipsolverXgesvdjSetMaxSweeps(info: hipsolverGesvdjInfo_t, sweeps: c_int);
    hipsolverDnXgesvdjSetSortEig => hipsolverXgesvdjSetSortEig(info: hipsolverGesvdjInfo_t, sort_eig: c_int);
    hipsolverDnXgesvdjSetTolerance => hipsolverXgesvdjSetTolerance(info: hipsolverGesvdjInfo_t, tolerance: f64);
    hipsolverDnXgesvdjGetResidual =>
        hipsolverXgesvdjGetResidual(handle: H, info: hipsolverGesvdjInfo_t, residual: *mut f64);
    hipsolverDnXgesvdjGetSweeps =>
        hipsolverXgesvdjGetSweeps(handle: H, info: hipsolverGesvdjInfo_t, executed_sweeps: *mut c_int);
    hipsolverDnCreateSyevjInfo => hipsolverCreateSyevjInfo(info: *mut hipsolverSyevjInfo_t);
    hipsolverDnDestroySyevjInfo => hipsolverDestroySyevjInfo(info: hipsolverSyevjInfo_t);
    hipsolverDnXsyevjSetMaxSweeps => hipsolverXsyevjSetMaxSweeps(info: hipsolverSyevjInfo_t, sweeps: c_int);
    hipsolverDnXsyevjSetSortEig => hipsolverXsyevjSetSortEig(info: hipsolverSyevjInfo_t, sort_eig: c_int);
    hipsolverDnXsyevjSetTolerance => hipsolverXsyevjSetTolerance(info: hipsolverSyevjInfo_t, tolerance: f64);
    hipsolverDnXsyevjGetResidual =>
        hipsolverXsyevjGetResidual(handle: H, info: hipsolverSyevjInfo_t, residual: *mut f64);
    hipsolverDnXsyevjGetSweeps =>
        hipsolverXsyevjGetSweeps(handle: H, info: hipsolverSyevjInfo_t, executed_sweeps: *mut c_int);
}
