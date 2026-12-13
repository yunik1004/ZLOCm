//! rocSOLVER's untyped functions: handles and streams (rocBLAS's), host-device copies, the version, logging,
//! algorithm modes and refactorization info objects.
#![allow(non_upper_case_globals)]

use crate::Status;
use crate::rocblas::rocblas;
use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::sync::Mutex;
use zlocm_rocsolver_sys::rocblas_status_::*;
use zlocm_rocsolver_sys::*;

macro_rules! rb {
    ($f:ident($($a:expr),*)) => {
        match rocblas() {
            // SAFETY: rocBLAS's function with the caller's arguments.
            Ok(rb) => unsafe { (rb.$f)($($a),*) },
            Err(_) => rocblas_status_internal_error,
        }
    };
}

pub unsafe fn rocsolver_create_handle(handle: *mut rocblas_handle) -> Status {
    rb!(rocblas_create_handle(handle))
}

pub unsafe fn rocsolver_destroy_handle(handle: rocblas_handle) -> Status {
    forget_handle(handle);
    rb!(rocblas_destroy_handle(handle))
}

pub unsafe fn rocsolver_set_stream(handle: rocblas_handle, stream: hipStream_t) -> Status {
    rb!(rocblas_set_stream(handle, stream.cast()))
}

pub unsafe fn rocsolver_get_stream(handle: rocblas_handle, stream: *mut hipStream_t) -> Status {
    rb!(rocblas_get_stream(handle, stream.cast()))
}

pub unsafe fn rocsolver_set_vector(
    n: i32,
    elem: i32,
    x: *const c_void,
    incx: i32,
    y: *mut c_void,
    incy: i32,
) -> Status {
    rb!(rocblas_set_vector(n, elem, x, incx, y, incy))
}

pub unsafe fn rocsolver_get_vector(
    n: i32,
    elem: i32,
    x: *const c_void,
    incx: i32,
    y: *mut c_void,
    incy: i32,
) -> Status {
    rb!(rocblas_get_vector(n, elem, x, incx, y, incy))
}

pub unsafe fn rocsolver_set_matrix(
    rows: i32,
    cols: i32,
    elem: i32,
    a: *const c_void,
    lda: i32,
    b: *mut c_void,
    ldb: i32,
) -> Status {
    rb!(rocblas_set_matrix(rows, cols, elem, a, lda, b, ldb))
}

pub unsafe fn rocsolver_get_matrix(
    rows: i32,
    cols: i32,
    elem: i32,
    a: *const c_void,
    lda: i32,
    b: *mut c_void,
    ldb: i32,
) -> Status {
    rb!(rocblas_get_matrix(rows, cols, elem, a, lda, b, ldb))
}

/// The version of rocSOLVER this library stands in for, as its `rocsolver_get_version_string` gives it.
pub const VERSION: &str = "3.32.0.dabb6df2b9";

pub unsafe fn rocsolver_get_version_string(buf: *mut c_char, len: usize) -> Status {
    if buf.is_null() {
        return rocblas_status_invalid_pointer;
    }
    if len < VERSION.len() + 1 {
        return rocblas_status_invalid_size;
    }
    // SAFETY: the caller's buffer of len bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(VERSION.as_ptr(), buf.cast(), VERSION.len());
        *buf.add(VERSION.len()) = 0;
    }
    rocblas_status_success
}

pub unsafe fn rocsolver_get_version_string_size(len: *mut usize) -> Status {
    // SAFETY: the caller's pointer, checked.
    match unsafe { len.as_mut() } {
        Some(l) => {
            *l = VERSION.len() + 1;
            rocblas_status_success
        }
        None => rocblas_status_invalid_pointer,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Algorithm modes, per handle (rocSOLVER keeps them in the handle's user data; zlocm keeps them by handle address,
// dropped when rocsolver_destroy_handle destroys the handle).

#[derive(Clone, Copy)]
struct Modes {
    bdsqr: u32,
    sterf: u32,
    steqr: u32,
}

static MODES: Mutex<Option<HashMap<usize, Modes>>> = Mutex::new(None);

fn forget_handle(handle: rocblas_handle) {
    if let Ok(mut m) = MODES.lock()
        && let Some(m) = m.as_mut()
    {
        m.remove(&(handle as usize));
    }
}

/// The routines whose algorithm mode a handle sets.
#[derive(Clone, Copy)]
pub enum Alg {
    Bdsqr,
    Sterf,
    Steqr,
}

/// Whether `handle` runs `alg` in rocSOLVER's hybrid mode (its iterations on the host).
pub fn hybrid(handle: rocblas_handle, alg: Alg) -> bool {
    let all = MODES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(m) = all.as_ref().and_then(|a| a.get(&(handle as usize))) else {
        return false;
    };
    let mode = match alg {
        Alg::Bdsqr => m.bdsqr,
        Alg::Sterf => m.sterf,
        Alg::Steqr => m.steqr,
    };
    mode == zlocm_rocsolver_sys::rocsolver_alg_mode_::rocsolver_alg_mode_hybrid
}

use zlocm_rocsolver_sys::rocsolver_alg_mode_::*;
use zlocm_rocsolver_sys::rocsolver_function_::*;

pub unsafe fn rocsolver_set_alg_mode(handle: rocblas_handle, func: u32, mode: u32) -> Status {
    if handle.is_null() {
        return rocblas_status_invalid_handle;
    }
    if mode == rocsolver_alg_mode_mixed {
        return rocblas_status_invalid_value;
    }
    // as rocSOLVER: the handle's modes exist from here on, even when the function or the mode is invalid
    let mut all = MODES.lock().unwrap_or_else(|e| e.into_inner());
    let gpu = rocsolver_alg_mode_gpu;
    let m = all.get_or_insert_with(HashMap::new).entry(handle as usize).or_insert(Modes {
        bdsqr: gpu,
        sterf: gpu,
        steqr: gpu,
    });
    if mode != rocsolver_alg_mode_gpu && mode != rocsolver_alg_mode_hybrid {
        return rocblas_status_invalid_value;
    }
    match func {
        rocsolver_function_gesvd | rocsolver_function_bdsqr => m.bdsqr = mode,
        rocsolver_function_sterf => m.sterf = mode,
        rocsolver_function_steqr => m.steqr = mode,
        rocsolver_function_syev_heev => (m.sterf, m.steqr) = (mode, mode),
        _ => return rocblas_status_invalid_value,
    }
    rocblas_status_success
}

pub unsafe fn rocsolver_get_alg_mode(handle: rocblas_handle, func: u32, mode: *mut u32) -> Status {
    if handle.is_null() {
        return rocblas_status_invalid_handle;
    }
    let all = MODES.lock().unwrap_or_else(|e| e.into_inner());
    // as rocSOLVER: a handle whose modes were never set answers gpu for every function
    let v = match all.as_ref().and_then(|a| a.get(&(handle as usize)).copied()) {
        None => rocsolver_alg_mode_gpu,
        Some(m) => match func {
            rocsolver_function_gesvd | rocsolver_function_bdsqr => m.bdsqr,
            rocsolver_function_sterf => m.sterf,
            rocsolver_function_steqr => m.steqr,
            rocsolver_function_syev_heev if m.sterf == m.steqr => m.sterf,
            rocsolver_function_syev_heev => rocsolver_alg_mode_mixed,
            _ => return rocblas_status_invalid_value,
        },
    };
    // SAFETY: the caller's pointer, checked.
    match unsafe { mode.as_mut() } {
        Some(p) => {
            *p = v;
            rocblas_status_success
        }
        None => rocblas_status_invalid_pointer,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Logging: rocSOLVER's logger (`crate::log`).

pub unsafe fn rocsolver_log_begin() -> Status {
    crate::log::begin()
}

pub unsafe fn rocsolver_log_end() -> Status {
    crate::log::end()
}

pub unsafe fn rocsolver_log_set_layer_mode(layer_mode: u32) -> Status {
    crate::log::set_layer_mode(layer_mode)
}

pub unsafe fn rocsolver_log_set_max_levels(max_levels: i32) -> Status {
    crate::log::set_max_levels(max_levels)
}

pub unsafe fn rocsolver_log_restore_defaults() -> Status {
    crate::log::restore_defaults()
}

pub unsafe fn rocsolver_log_write_profile() -> Status {
    crate::log::write_profile_now(false)
}

pub unsafe fn rocsolver_log_flush_profile() -> Status {
    crate::log::write_profile_now(true)
}

// ---------------------------------------------------------------------------------------------------------------
// Refactorization info (rocsolver_rfinfo): the mode, the stream of rocSPARSE's work and the analysis of
// rocsolver_csrrf_analysis.

/// What `rocsolver_rfinfo` points at (rocSOLVER's `rocsolver_rfinfo_`, `refact/rocsolver_rfinfo.hpp`).
pub struct RfInfo {
    pub handle: rocblas_handle,
    /// The stream of rocSPARSE's work: the rocBLAS handle's at creation (rocSOLVER's rocSPARSE handle's).
    pub stream: zlocm_cuda::CUstream,
    pub mode: u32,
    /// Whether an analysis was done (rocSOLVER's `analyzed`), and in which mode.
    pub analysed: bool,
    pub analysed_mode: u32,
    /// The latest analysis's device data (diagonal positions, level orders, T's transpose).
    pub analysis: Option<super::rf::Analysis>,
    /// The triangular solves rocSPARSE's mat infos hold an analysis for (`super::rf::slot`).
    pub slots: u8,
}

pub unsafe fn rocsolver_create_rfinfo(rfinfo: *mut rocsolver_rfinfo, handle: rocblas_handle) -> Status {
    if handle.is_null() {
        return rocblas_status_invalid_handle;
    }
    if rfinfo.is_null() {
        return rocblas_status_invalid_pointer;
    }
    // the rocSPARSE handle's stream: the rocBLAS handle's now (`refact/rocsolver_rfinfo.cpp:242-245`)
    let Ok(rb) = rocblas() else { return rocblas_status_internal_error };
    let mut stream = std::ptr::null_mut();
    // SAFETY: rocBLAS's API on the caller's handle.
    let s = unsafe { (rb.rocblas_get_stream)(handle, &mut stream) };
    if s != rocblas_status_success {
        return s;
    }
    let lu = rocsolver_rfinfo_mode_::rocsolver_rfinfo_mode_lu;
    let b = Box::new(RfInfo { handle, stream, mode: lu, analysed: false, analysed_mode: lu, analysis: None, slots: 0 });
    // SAFETY: the caller's pointer, checked.
    unsafe { *rfinfo = Box::into_raw(b).cast() };
    rocblas_status_success
}

pub unsafe fn rocsolver_destroy_rfinfo(rfinfo: rocsolver_rfinfo) -> Status {
    if rfinfo.is_null() {
        return rocblas_status_invalid_pointer;
    }
    // SAFETY: an info of rocsolver_create_rfinfo, destroyed once.
    drop(unsafe { Box::from_raw(rfinfo.cast::<RfInfo>()) });
    rocblas_status_success
}

pub unsafe fn rocsolver_set_rfinfo_mode(rfinfo: rocsolver_rfinfo, mode: u32) -> Status {
    use zlocm_rocsolver_sys::rocsolver_rfinfo_mode_::*;
    // SAFETY: an info of rocsolver_create_rfinfo or null.
    let Some(r) = (unsafe { rfinfo.cast::<RfInfo>().as_mut() }) else { return rocblas_status_invalid_pointer };
    if mode != rocsolver_rfinfo_mode_lu && mode != rocsolver_rfinfo_mode_cholesky {
        return rocblas_status_invalid_value;
    }
    r.mode = mode;
    rocblas_status_success
}

pub unsafe fn rocsolver_get_rfinfo_mode(rfinfo: rocsolver_rfinfo, mode: *mut u32) -> Status {
    // SAFETY: an info of rocsolver_create_rfinfo or null; the caller's pointer.
    let (Some(r), Some(m)) = (unsafe { rfinfo.cast::<RfInfo>().as_ref() }, unsafe { mode.as_mut() }) else {
        return rocblas_status_invalid_pointer;
    };
    *m = r.mode;
    rocblas_status_success
}
