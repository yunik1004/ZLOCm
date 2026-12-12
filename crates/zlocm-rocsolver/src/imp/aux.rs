//! rocSOLVER's untyped functions: handles and streams (rocBLAS's), host-device copies, the version, logging,
//! algorithm modes and refactorization info objects.
#![allow(non_upper_case_globals)]

use crate::Status;
use crate::rocblas::rocblas;
use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::io::Write;
use std::sync::Mutex;
use std::time::Instant;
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

use zlocm_rocsolver_sys::rocsolver_alg_mode_::*;
use zlocm_rocsolver_sys::rocsolver_function_::*;

pub unsafe fn rocsolver_set_alg_mode(handle: rocblas_handle, func: u32, mode: u32) -> Status {
    if handle.is_null() {
        return rocblas_status_invalid_handle;
    }
    if mode != rocsolver_alg_mode_gpu && mode != rocsolver_alg_mode_hybrid {
        return rocblas_status_invalid_value;
    }
    let mut all = MODES.lock().unwrap_or_else(|e| e.into_inner());
    let gpu = rocsolver_alg_mode_gpu;
    let m = all.get_or_insert_with(HashMap::new).entry(handle as usize).or_insert(Modes {
        bdsqr: gpu,
        sterf: gpu,
        steqr: gpu,
    });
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
    let gpu = rocsolver_alg_mode_gpu;
    let m = all.as_ref().and_then(|a| a.get(&(handle as usize)).copied()).unwrap_or(Modes {
        bdsqr: gpu,
        sterf: gpu,
        steqr: gpu,
    });
    let v = match func {
        rocsolver_function_gesvd | rocsolver_function_bdsqr => m.bdsqr,
        rocsolver_function_sterf => m.sterf,
        rocsolver_function_steqr => m.steqr,
        rocsolver_function_syev_heev if m.sterf == m.steqr => m.sterf,
        rocsolver_function_syev_heev => rocsolver_alg_mode_mixed,
        _ => return rocblas_status_invalid_value,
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
// Logging: rocSOLVER's multi-level logger, configured by rocsolver_log_* and ROCSOLVER_LAYER, ROCSOLVER_LEVELS and
// ROCSOLVER_LOG_{TRACE,BENCH,PROFILE}_PATH / ROCSOLVER_LOG_PATH. zlocm logs the API calls (it has no internal
// calls): trace lines name the function; bench lines name it too; the profile counts calls and their host time.

struct Logger {
    layer: u32,
    max_levels: i32,
    trace: Box<dyn Write + Send>,
    bench: Box<dyn Write + Send>,
    profile: Box<dyn Write + Send>,
    calls: HashMap<String, (u64, f64)>,
}

static LOGGER: Mutex<Option<Logger>> = Mutex::new(None);

fn stream(var: &str) -> Option<Box<dyn Write + Send>> {
    match std::env::var(var).or_else(|_| std::env::var("ROCSOLVER_LOG_PATH")) {
        Ok(path) => std::fs::File::create(path).ok().map(|f| Box::new(f) as Box<dyn Write + Send>),
        Err(_) => Some(Box::new(std::io::stderr())),
    }
}

fn env_num(var: &str) -> Result<Option<i64>, ()> {
    match std::env::var(var) {
        Ok(v) => {
            let v = v.trim();
            let parsed = if let Some(h) = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
                i64::from_str_radix(h, 16)
            } else {
                v.parse()
            };
            parsed.map(Some).map_err(|_| ())
        }
        Err(_) => Ok(None),
    }
}

pub unsafe fn rocsolver_log_begin() -> Status {
    let mut l = LOGGER.lock().unwrap_or_else(|e| e.into_inner());
    if l.is_some() {
        return rocblas_status_internal_error;
    }
    let layer = match env_num("ROCSOLVER_LAYER") {
        Ok(Some(v)) if (0..=u32::MAX as i64).contains(&v) => v as u32,
        Ok(None) => 0,
        _ => return rocblas_status_internal_error,
    };
    let max_levels = match env_num("ROCSOLVER_LEVELS") {
        Ok(Some(v)) if (1..=i32::MAX as i64).contains(&v) => v as i32,
        Ok(None) => 1,
        _ => return rocblas_status_internal_error,
    };
    let (Some(trace), Some(bench), Some(profile)) =
        (stream("ROCSOLVER_LOG_TRACE_PATH"), stream("ROCSOLVER_LOG_BENCH_PATH"), stream("ROCSOLVER_LOG_PROFILE_PATH"))
    else {
        return rocblas_status_internal_error;
    };
    *l = Some(Logger { layer, max_levels, trace, bench, profile, calls: HashMap::new() });
    rocblas_status_success
}

fn write_profile(l: &mut Logger) {
    if l.layer & 4 == 0 {
        return;
    }
    let mut calls: Vec<_> = l.calls.iter().collect();
    calls.sort_by(|a, b| a.0.cmp(b.0));
    let _ = writeln!(l.profile, "------- PROFILE -------");
    for (name, (count, ms)) in calls {
        let _ = writeln!(l.profile, "{name}: Calls: {count}, Total Time: {ms:.3} ms");
    }
    let _ = l.profile.flush();
}

pub unsafe fn rocsolver_log_end() -> Status {
    let mut l = LOGGER.lock().unwrap_or_else(|e| e.into_inner());
    match l.as_mut() {
        Some(lg) => {
            write_profile(lg);
            *l = None;
            rocblas_status_success
        }
        None => rocblas_status_internal_error,
    }
}

pub unsafe fn rocsolver_log_set_layer_mode(layer_mode: u32) -> Status {
    match LOGGER.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        Some(l) => {
            l.layer = layer_mode;
            rocblas_status_success
        }
        None => rocblas_status_internal_error,
    }
}

pub unsafe fn rocsolver_log_set_max_levels(max_levels: i32) -> Status {
    if max_levels < 1 {
        return rocblas_status_invalid_value;
    }
    match LOGGER.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        Some(l) => {
            l.max_levels = max_levels;
            rocblas_status_success
        }
        None => rocblas_status_internal_error,
    }
}

pub unsafe fn rocsolver_log_restore_defaults() -> Status {
    match LOGGER.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        Some(l) => {
            l.layer = 0;
            l.max_levels = 1;
            rocblas_status_success
        }
        None => rocblas_status_internal_error,
    }
}

pub unsafe fn rocsolver_log_write_profile() -> Status {
    match LOGGER.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        Some(l) => {
            write_profile(l);
            rocblas_status_success
        }
        None => rocblas_status_internal_error,
    }
}

pub unsafe fn rocsolver_log_flush_profile() -> Status {
    match LOGGER.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        Some(l) => {
            write_profile(l);
            l.calls.clear();
            rocblas_status_success
        }
        None => rocblas_status_internal_error,
    }
}

/// Logs a call of the typed function `name` (when a logger is active), taking `start` as its start.
pub fn log_call(name: &str, start: Instant) {
    let Ok(mut l) = LOGGER.lock() else { return };
    let Some(l) = l.as_mut() else { return };
    if l.max_levels < 1 {
        return;
    }
    if l.layer & 1 != 0 {
        let _ = writeln!(l.trace, "{name}");
    }
    if l.layer & 2 != 0 {
        let _ = writeln!(l.bench, "rocsolver-bench -f {}", name.trim_start_matches("rocsolver_"));
    }
    if l.layer & 4 != 0 {
        let e = l.calls.entry(name.to_string()).or_default();
        e.0 += 1;
        e.1 += start.elapsed().as_secs_f64() * 1e3;
    }
}

/// Whether a logger is active (callers time their calls only then).
pub fn logging() -> bool {
    LOGGER.lock().map(|l| l.is_some()).unwrap_or(false)
}

// ---------------------------------------------------------------------------------------------------------------
// Refactorization info (rocsolver_rfinfo): the mode and the analysis of rocsolver_csrrf_analysis.

/// What `rocsolver_rfinfo` points at.
pub struct RfInfo {
    pub handle: rocblas_handle,
    pub mode: u32,
    /// The analysis: set by csrrf_analysis for this n and pattern size.
    pub analysed: Option<(i64, i64)>,
    /// The mode the analysis was done in.
    pub analysed_mode: u32,
}

pub unsafe fn rocsolver_create_rfinfo(rfinfo: *mut rocsolver_rfinfo, handle: rocblas_handle) -> Status {
    if handle.is_null() {
        return rocblas_status_invalid_handle;
    }
    if rfinfo.is_null() {
        return rocblas_status_invalid_pointer;
    }
    let lu = rocsolver_rfinfo_mode_::rocsolver_rfinfo_mode_lu;
    let b = Box::new(RfInfo { handle, mode: lu, analysed: None, analysed_mode: lu });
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
