//! Statuses by name, error objects, and rocSPARSE's debugging and ROCTX switches (`rocsparse-debugging.h`,
//! `rocsparse-roctx.h`). The switches hold what rocSPARSE's do, read from the same environment variables
//! (`ROCSPARSE_DEBUG`, ...) at first use; zlocm's calls log through `ZLOCM_LOG`, not through them.

use crate::core::*;
use crate::descr::unbox;
use std::ffi::{CStr, c_char, c_int};
use std::sync::Mutex;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    destroy_error => [rocsparse_destroy_error],
    error_get_message => [rocsparse_error_get_message],
    get_status_name => [rocsparse_get_status_name],
    get_status_description => [rocsparse_get_status_description],
    enable_debug_kernel_launch => [rocsparse_enable_debug_kernel_launch],
    disable_debug_kernel_launch => [rocsparse_disable_debug_kernel_launch],
    state_debug_kernel_launch => [rocsparse_state_debug_kernel_launch],
    enable_debug_arguments => [rocsparse_enable_debug_arguments],
    disable_debug_arguments => [rocsparse_disable_debug_arguments],
    state_debug_arguments => [rocsparse_state_debug_arguments],
    enable_debug_arguments_verbose => [rocsparse_enable_debug_arguments_verbose],
    disable_debug_arguments_verbose => [rocsparse_disable_debug_arguments_verbose],
    state_debug_arguments_verbose => [rocsparse_state_debug_arguments_verbose],
    enable_debug => [rocsparse_enable_debug],
    disable_debug => [rocsparse_disable_debug],
    state_debug => [rocsparse_state_debug],
    enable_debug_warnings => [rocsparse_enable_debug_warnings],
    disable_debug_warnings => [rocsparse_disable_debug_warnings],
    enable_debug_verbose => [rocsparse_enable_debug_verbose],
    disable_debug_verbose => [rocsparse_disable_debug_verbose],
    state_debug_verbose => [rocsparse_state_debug_verbose],
    enable_debug_force_host_assert => [rocsparse_enable_debug_force_host_assert],
    disable_debug_force_host_assert => [rocsparse_disable_debug_force_host_assert],
    state_debug_force_host_assert => [rocsparse_state_debug_force_host_assert],
    enable_roctx => [rocsparse_enable_roctx],
    disable_roctx => [rocsparse_disable_roctx],
    state_roctx => [rocsparse_state_roctx],
);

/// `rocsparse_error`: the status it reports. rocSPARSE's functions taking a `rocsparse_error*` never make one; the
/// type exists for the API.
#[allow(dead_code)] // never made: rocSPARSE functions taking a `rocsparse_error*` leave it untouched
pub struct Error {
    pub status: rocsparse_status,
}

unsafe fn destroy_error(error: rocsparse_error) -> Result {
    // SAFETY: an error object or null, the API's contract.
    unsafe { unbox::<Error, _>(error) };
    Ok(())
}

/// The short text of a status (rocSPARSE's `enum_utils::to_string`).
pub fn status_text(s: rocsparse_status) -> &'static CStr {
    match s {
        0 => c"success",
        1 => c"invalid handle",
        2 => c"not implemented",
        3 => c"invalid pointer",
        4 => c"invalid size",
        5 => c"memory error",
        6 => c"internal error",
        7 => c"invalid value",
        8 => c"arch mismatch",
        9 => c"zero pivot",
        10 => c"not initialized",
        11 => c"type mismatch",
        12 => c"requires sorted storage",
        13 => c"thrown exception",
        14 => c"continue",
        _ => c"invalid",
    }
}

unsafe fn error_get_message(error: rocsparse_error) -> *const c_char {
    // SAFETY: an error object or null, the API's contract.
    match unsafe { (error as *const Error).as_ref() } {
        Some(e) => status_text(e.status).as_ptr(),
        None => std::ptr::null(),
    }
}

fn get_status_name(status: rocsparse_status) -> *const c_char {
    let name: &CStr = match status {
        0 => c"rocsparse_status_success",
        1 => c"rocsparse_status_invalid_handle",
        2 => c"rocsparse_status_not_implemented",
        3 => c"rocsparse_status_invalid_pointer",
        4 => c"rocsparse_status_invalid_size",
        5 => c"rocsparse_status_memory_error",
        6 => c"rocsparse_status_internal_error",
        7 => c"rocsparse_status_invalid_value",
        8 => c"rocsparse_status_arch_mismatch",
        9 => c"rocsparse_status_zero_pivot",
        10 => c"rocsparse_status_not_initialized",
        11 => c"rocsparse_status_type_mismatch",
        12 => c"rocsparse_status_requires_sorted_storage",
        13 => c"rocsparse_status_thrown_exception",
        14 => c"rocsparse_status_continue",
        _ => c"Unrecognized status code",
    };
    name.as_ptr()
}

fn get_status_description(status: rocsparse_status) -> *const c_char {
    let text: &CStr = match status {
        0 => c"rocsparse operation was successful",
        1 => c"handle not initialized, invalid or null",
        2 => c"function is not implemented",
        3 => c"invalid pointer parameter",
        4 => c"invalid size parameter",
        5 => c"failed memory allocation, copy, dealloc",
        6 => c"other internal library failure",
        7 => c"invalid value parameter",
        8 => c"device arch is not supported",
        9 => c"encountered zero pivot",
        10 => c"descriptor has not been initialized",
        11 => c"index types do not match",
        12 => c"sorted storage required",
        13 => c"exception being thrown",
        14 => c"nothing preventing function to proceed",
        _ => c"Unrecognized status code",
    };
    text.as_ptr()
}

/// rocSPARSE's debugging switches.
#[derive(Clone, Copy, Default)]
struct Switches {
    debug: bool,
    arguments: bool,
    verbose: bool,
    arguments_verbose: bool,
    kernel_launch: bool,
    force_host_assert: bool,
    warnings: bool,
    roctx: bool,
}

/// `ROCSPARSE_<name>`: `Some(true)` for 1, `Some(false)` for anything else set (rocSPARSE refuses values other than
/// 0 and 1, reading them as 0), `None` when unset.
fn env(name: &str) -> Option<bool> {
    std::env::var(format!("ROCSPARSE_{name}")).ok().map(|v| v.trim().parse::<i64>().is_ok_and(|v| v == 1))
}

impl Switches {
    /// The switches as rocSPARSE sets them from the environment, its quirks included: the argument checks follow
    /// `ROCSPARSE_DEBUG` alone, and verbosity follows `ROCSPARSE_DEBUG_WARNINGS` (else `ROCSPARSE_DEBUG`), which it
    /// sets last; the warnings switch starts off.
    fn from_env() -> Self {
        let debug = env("DEBUG").unwrap_or(false);
        Self {
            debug,
            arguments: debug,
            verbose: env("DEBUG_WARNINGS").unwrap_or(debug),
            arguments_verbose: env("DEBUG_ARGUMENTS_VERBOSE").unwrap_or(debug),
            kernel_launch: env("DEBUG_KERNEL_LAUNCH").unwrap_or(false),
            force_host_assert: env("DEBUG_FORCE_HOST_ASSERT").unwrap_or(debug),
            warnings: false,
            roctx: env("ROCTX").unwrap_or(false),
        }
    }
}

/// Reads or changes the switches.
fn with<R>(f: impl FnOnce(&mut Switches) -> R) -> R {
    static SWITCHES: Mutex<Option<Switches>> = Mutex::new(None);
    let mut s = SWITCHES.lock().unwrap_or_else(|e| e.into_inner());
    f(s.get_or_insert_with(Switches::from_env))
}

fn state(f: impl FnOnce(&Switches) -> bool) -> c_int {
    with(|s| f(s)).into()
}

fn enable_debug_kernel_launch() {
    with(|s| s.kernel_launch = true)
}

fn disable_debug_kernel_launch() {
    with(|s| s.kernel_launch = false)
}

fn state_debug_kernel_launch() -> c_int {
    state(|s| s.kernel_launch)
}

fn enable_debug_arguments() {
    with(|s| (s.arguments, s.arguments_verbose) = (true, true))
}

fn disable_debug_arguments() {
    with(|s| (s.arguments, s.arguments_verbose) = (false, false))
}

fn state_debug_arguments() -> c_int {
    state(|s| s.arguments)
}

fn enable_debug_arguments_verbose() {
    with(|s| s.arguments_verbose = true)
}

fn disable_debug_arguments_verbose() {
    with(|s| s.arguments_verbose = false)
}

fn state_debug_arguments_verbose() -> c_int {
    state(|s| s.arguments_verbose)
}

/// Debugging turns on verbosity and argument checks (and what they turn on).
fn enable_debug() {
    with(|s| {
        s.debug = true;
        (s.verbose, s.arguments_verbose, s.warnings, s.arguments) = (true, true, true, true);
    })
}

fn disable_debug() {
    with(|s| {
        s.debug = false;
        (s.verbose, s.arguments_verbose, s.warnings, s.arguments) = (false, false, false, false);
    })
}

fn state_debug() -> c_int {
    state(|s| s.debug)
}

fn enable_debug_warnings() {
    with(|s| s.warnings = true)
}

fn disable_debug_warnings() {
    with(|s| s.warnings = false)
}

/// Verbosity turns on verbose argument checks and warnings.
fn enable_debug_verbose() {
    with(|s| (s.verbose, s.arguments_verbose, s.warnings) = (true, true, true))
}

fn disable_debug_verbose() {
    with(|s| (s.verbose, s.arguments_verbose, s.warnings) = (false, false, false))
}

fn state_debug_verbose() -> c_int {
    state(|s| s.verbose)
}

fn enable_debug_force_host_assert() {
    with(|s| s.force_host_assert = true)
}

fn disable_debug_force_host_assert() {
    with(|s| s.force_host_assert = false)
}

fn state_debug_force_host_assert() -> c_int {
    state(|s| s.force_host_assert)
}

fn enable_roctx() {
    with(|s| s.roctx = true)
}

fn disable_roctx() {
    with(|s| s.roctx = false)
}

fn state_roctx() -> c_int {
    state(|s| s.roctx)
}
