//! Statuses by name, error objects, and rocSPARSE's debugging and ROCTX switches (`rocsparse-debugging.h`,
//! `rocsparse-roctx.h`), read from the same environment variables (`ROCSPARSE_DEBUG`, ...) at first use, with
//! rocSPARSE's effects: argument checks recorded into the argument descriptor and printed (stderr), failed entry
//! points traced (stdout, verbose), launches checked (`DEBUG_KERNEL_LAUNCH`), and ROCTX ranges per entry point as
//! NVTX ranges.

use crate::core::*;
use crate::descr::unbox;
use std::ffi::{CStr, c_char, c_int};
use std::sync::atomic::{AtomicU32, Ordering};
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

/// rocSPARSE's debugging switches, one bit each.
const DEBUG: u32 = 1;
const ARGUMENTS: u32 = 2;
const VERBOSE: u32 = 4;
const ARGUMENTS_VERBOSE: u32 = 8;
const KERNEL_LAUNCH: u32 = 16;
const FORCE_HOST_ASSERT: u32 = 32;
const WARNINGS: u32 = 64;
const ROCTX: u32 = 128;
/// The switches have been read from the environment.
const READ: u32 = 1 << 31;

/// `ROCSPARSE_<name>`: `Some(true)` for 1, `Some(false)` for anything else set (rocSPARSE refuses values other than
/// 0 and 1, reading them as 0), `None` when unset.
fn env(name: &str) -> Option<bool> {
    std::env::var(format!("ROCSPARSE_{name}")).ok().map(|v| v.trim().parse::<i64>().is_ok_and(|v| v == 1))
}

/// The switches as rocSPARSE sets them from the environment (`rocsparse_debug.hpp`, `rocsparse_roctx.hpp`), its
/// quirks included: the argument checks follow `ROCSPARSE_DEBUG` alone, and verbosity follows
/// `ROCSPARSE_DEBUG_WARNINGS` (else `ROCSPARSE_DEBUG`), which it sets last; the warnings switch starts off.
fn from_env() -> u32 {
    let debug = env("DEBUG").unwrap_or(false);
    let bit = |on: bool, b: u32| if on { b } else { 0 };
    bit(debug, DEBUG | ARGUMENTS)
        | bit(env("DEBUG_WARNINGS").unwrap_or(debug), VERBOSE)
        | bit(env("DEBUG_ARGUMENTS_VERBOSE").unwrap_or(debug), ARGUMENTS_VERBOSE)
        | bit(env("DEBUG_KERNEL_LAUNCH").unwrap_or(false), KERNEL_LAUNCH)
        | bit(env("DEBUG_FORCE_HOST_ASSERT").unwrap_or(debug), FORCE_HOST_ASSERT)
        | bit(env("ROCTX").unwrap_or(false), ROCTX)
}

static SWITCHES: AtomicU32 = AtomicU32::new(0);

/// The switches, read from the environment at first use.
fn switches() -> u32 {
    let s = SWITCHES.load(Ordering::Acquire);
    if s & READ != 0 {
        return s;
    }
    let _ = SWITCHES.compare_exchange(0, from_env() | READ, Ordering::AcqRel, Ordering::Acquire);
    SWITCHES.load(Ordering::Acquire)
}

fn on(bits: u32) -> bool {
    switches() & bits != 0
}

/// Turns `set` on and `clear` off.
fn change(set: u32, clear: u32) {
    switches();
    SWITCHES.fetch_and(!clear, Ordering::AcqRel);
    SWITCHES.fetch_or(set, Ordering::AcqRel);
}

fn state(bit: u32) -> c_int {
    on(bit).into()
}

/// Whether launches check for errors and return them (`ROCSPARSE_DEBUG_KERNEL_LAUNCH`): rocSPARSE's
/// `RETURN_IF_HIPLAUNCHKERNELGGL_ERROR` otherwise drops what a launch reports.
pub fn kernel_launch() -> bool {
    on(KERNEL_LAUNCH)
}

/// What an argument check found wrong, as rocSPARSE's `ROCSPARSE_CHECKARG*` macros word it.
pub enum Wrong<'a> {
    Handle,
    Pointer,
    Size,
    /// An invalid enumeration value.
    Enum,
    /// A null array of the size named (an expression) with the value given.
    Array(&'a str, i64),
    /// A condition (what had to hold) that did not.
    Cond(&'a str),
    /// rocSPARSE's failing condition, as its source spells it.
    Failed(&'a str),
}

impl Wrong<'_> {
    /// The message rocSPARSE logs; `name` is the argument's.
    fn msg(&self, name: &str) -> String {
        match self {
            Wrong::Handle => "handle is null.".to_string(),
            Wrong::Pointer => "pointer is null.".to_string(),
            Wrong::Size => "size is negative.".to_string(),
            Wrong::Enum => "enum has an invalid value.".to_string(),
            Wrong::Array(size, v) => format!("array pointer is {name} null with ('{size} = {v}' > 0)"),
            Wrong::Cond(cond) => format!("failed on condition '!({cond})'"),
            Wrong::Failed(cond) => format!("failed on condition '{cond}'"),
        }
    }
}

/// The parameter of entry point `e` an expression names by its leading identifier: that parameter, or the one
/// whose name extends it by a `_` part (`count` for `batch_count`); its name and index.
fn param(e: &crate::entry::Entry, expr: &str) -> Option<(&'static str, usize)> {
    let lead: String = expr.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    if lead.is_empty() {
        return None;
    }
    let (suffix, prefix) = (format!("_{lead}"), format!("{lead}_"));
    let i = e
        .params
        .iter()
        .position(|p| *p == lead)
        .or_else(|| e.params.iter().position(|p| p.ends_with(&suffix) || p.starts_with(&prefix)))?;
    Some((e.params[i], i))
}

/// An argument check of the running entry point refusing `arg` (an expression naming a parameter) with `status`
/// at `file`:`line`, as `rocsparse::argdescr_log` records it when argument checks are on: into the argument
/// descriptor, and on stderr when they are verbose. The argument is named and numbered as the header's parameter;
/// an expression naming none is logged under its own text at index -1, a condition naming none is not an argument
/// check and is not logged.
#[cold]
pub fn arg_error(arg: &str, status: rocsparse_status, wrong: Wrong, file: &str, line: u32) {
    if !on(ARGUMENTS) {
        return;
    }
    let Some(e) = crate::entry::current() else { return };
    let (name, index) = match &wrong {
        Wrong::Cond(cond) => {
            let words = cond.split(|c: char| !(c.is_alphanumeric() || c == '_'));
            let Some(p) = words.into_iter().find_map(|w| param(e, w)) else { return };
            (p.0.to_string(), p.1 as c_int)
        }
        _ => match param(e, arg) {
            Some((p, i)) => (p.to_string(), i as c_int),
            None => (arg.to_string(), -1),
        },
    };
    let wrong = match wrong {
        Wrong::Array(size, v) => Wrong::Array(param(e, size).map_or(size, |p| p.0), v),
        w => w,
    };
    arg_log(&name, index, status, &wrong.msg(&name), file, line);
}

/// A `ROCSPARSE_CHECKARG*` of the running function refusing argument `arg`, its `ith` as rocSPARSE's source gives
/// it, with `status` at `file`:`line`: logged as `rocsparse::argdescr_log` logs it when argument checks are on.
#[cold]
pub fn checkarg_error(ith: c_int, arg: &str, status: rocsparse_status, wrong: Wrong, file: &str, line: u32) {
    if on(ARGUMENTS) {
        arg_log(arg, ith, status, &wrong.msg(arg), file, line);
    }
}

/// `rocsparse::argdescr_log` in the running function: into the argument descriptor, and on stderr when argument
/// checks are verbose.
fn arg_log(name: &str, index: c_int, status: rocsparse_status, msg: &str, file: &str, line: u32) {
    let Some(function) = crate::entry::function() else { return };
    crate::extra::record_arg(function, file, line, name, index, status, msg);
    if on(ARGUMENTS_VERBOSE) {
        let s = status_text(status).to_string_lossy();
        let p = "//                             ";
        eprint!(
            "// rocSPARSE.argument.error: {{ \"function\"  : \"{function}\",\n{p}\"file\"      : \"{file}\",\n\
             {p}\"line\"      : \"{line}\",\n{p}\"arg\"       : \"{name}\",\n{p}\"arg_index\" : \"{index}\",\n\
             {p}\"status\"    : \"{s}\",\n{p}\"msg\"       : \"{msg}\" }}\n"
        );
    }
}

/// `rocsparse::error_message` in function `function` failing with `status` at `file`:`line`: on stdout when
/// debugging is verbose.
pub fn error_trace(function: &str, status: rocsparse_status, msg: &str, file: &str, line: u32) {
    if !on(VERBOSE) {
        return;
    }
    let s = status_text(status).to_string_lossy();
    let p = "//                            ";
    print!(
        "// rocSPARSE.error.trace:   {{ \"function\": \"{function}\",\n{p}\"line\"    : \"{line}\",\n\
         {p}\"file\"    : \"{file}\",\n{p}\"status\"  : \"{s}\",\n{p}\"msg\"     : \"{msg}\" }}\n"
    );
}

/// A HIP function of the process's libamdhip64, when one is loaded.
fn hip_fn<F: Copy>(name: &[u8]) -> Option<F> {
    let lib = libloading::os::unix::Library::this();
    // SAFETY: HIP's function of that name, of the signature `F` its header gives.
    unsafe { lib.get::<F>(name).ok().map(|f| *f) }
}

/// `hipGetLastError()`: the thread's last HIP error, which this resets; `hipSuccess` without HIP.
pub fn hip_last_error() -> i32 {
    hip_fn::<unsafe extern "C" fn() -> i32>(b"hipGetLastError\0").map_or(0, |f| unsafe { f() })
}

/// HIP's text for `e` from `hipGetErrorName` or `hipGetErrorString`, "unknown" without HIP.
fn hip_text(f: &[u8], e: i32) -> String {
    let Some(f) = hip_fn::<unsafe extern "C" fn(i32) -> *const c_char>(f) else { return "unknown".to_string() };
    // SAFETY: HIP returns a static string.
    let p = unsafe { f(e) };
    if p.is_null() {
        return "unknown".to_string();
    }
    // SAFETY: a nul-terminated string, as above.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// `rocsparse::get_rocsparse_status_for_hip_status` (rocsparse_handle.cpp).
pub fn hip_status(e: i32) -> rocsparse_status {
    match e {
        0 => SUCCESS,
        // hipErrorMemoryAllocation, hipErrorLaunchOutOfResources
        2 | 701 => MEMORY_ERROR,
        // hipErrorInvalidDevicePointer
        17 => INVALID_POINTER,
        // hipErrorInvalidDevice, hipErrorInvalidResourceHandle
        101 | 400 => INVALID_HANDLE,
        _ => INTERNAL_ERROR,
    }
}

thread_local! {
    /// Whether the running code throws its HIP errors (`THROW_IF_HIP*`) rather than returning them.
    static THROWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` as rocSPARSE code that throws its HIP errors (`THROW_IF_HIPLAUNCHKERNELGGL_ERROR`,
/// `THROW_IF_HIP_ERROR`): traced as "throwing exception due to hip error detected".
pub fn throwing<T>(f: impl FnOnce() -> T) -> T {
    let prev = THROWING.with(|c| c.replace(true));
    let r = f();
    THROWING.with(|c| c.set(prev));
    r
}

/// `RETURN_IF_HIP_ERROR` (or `RETURN_WITH_MESSAGE_IF_HIP_ERROR` with `message`; their `THROW_*` forms inside
/// `throwing`) in the running function: HIP error `e` traced with its code, name and description, as the status
/// rocSPARSE gives it.
#[track_caller]
pub fn hip_check(e: i32, message: Option<&str>) -> Result {
    if e == 0 {
        return Ok(());
    }
    let status = hip_status(e);
    if on(VERBOSE)
        && let Some(f) = crate::entry::function()
    {
        let (name, desc) = (hip_text(b"hipGetErrorName\0", e), hip_text(b"hipGetErrorString\0", e));
        let throw = if THROWING.with(std::cell::Cell::get) { "throwing exception due to " } else { "" };
        let detected = format!("{throw}hip error detected: code '{e}', name '{name}', description '{desc}'");
        let msg = message.map_or_else(|| detected.clone(), |m| format!("{m}, {detected}"));
        let at = std::panic::Location::caller();
        error_trace(f, status, &msg, at.file(), at.line());
    }
    Err(status)
}

/// Opens an NVTX range named `name` when ROCTX is on (rocSPARSE's `internal_roctx`); whether it did.
pub fn roctx_push(name: &str) -> bool {
    on(ROCTX) && crate::nvtx::push(name)
}

/// Closes the range `roctx_push` opened (`pushed`).
pub fn roctx_pop(pushed: bool) {
    if pushed {
        crate::nvtx::pop();
    }
}

fn enable_debug_kernel_launch() {
    change(KERNEL_LAUNCH, 0)
}

fn disable_debug_kernel_launch() {
    change(0, KERNEL_LAUNCH)
}

fn state_debug_kernel_launch() -> c_int {
    state(KERNEL_LAUNCH)
}

fn enable_debug_arguments() {
    change(ARGUMENTS | ARGUMENTS_VERBOSE, 0)
}

fn disable_debug_arguments() {
    change(0, ARGUMENTS | ARGUMENTS_VERBOSE)
}

fn state_debug_arguments() -> c_int {
    state(ARGUMENTS)
}

fn enable_debug_arguments_verbose() {
    change(ARGUMENTS_VERBOSE, 0)
}

fn disable_debug_arguments_verbose() {
    change(0, ARGUMENTS_VERBOSE)
}

fn state_debug_arguments_verbose() -> c_int {
    state(ARGUMENTS_VERBOSE)
}

/// Debugging turns on verbosity and argument checks (and what they turn on).
fn enable_debug() {
    change(DEBUG | VERBOSE | ARGUMENTS_VERBOSE | WARNINGS | ARGUMENTS, 0)
}

fn disable_debug() {
    change(0, DEBUG | VERBOSE | ARGUMENTS_VERBOSE | WARNINGS | ARGUMENTS)
}

fn state_debug() -> c_int {
    state(DEBUG)
}

fn enable_debug_warnings() {
    change(WARNINGS, 0)
}

fn disable_debug_warnings() {
    change(0, WARNINGS)
}

/// Verbosity turns on verbose argument checks and warnings.
fn enable_debug_verbose() {
    change(VERBOSE | ARGUMENTS_VERBOSE | WARNINGS, 0)
}

fn disable_debug_verbose() {
    change(0, VERBOSE | ARGUMENTS_VERBOSE | WARNINGS)
}

fn state_debug_verbose() -> c_int {
    state(VERBOSE)
}

fn enable_debug_force_host_assert() {
    change(FORCE_HOST_ASSERT, 0)
}

fn disable_debug_force_host_assert() {
    change(0, FORCE_HOST_ASSERT)
}

fn state_debug_force_host_assert() -> c_int {
    state(FORCE_HOST_ASSERT)
}

fn enable_roctx() {
    change(ROCTX, 0)
}

fn disable_roctx() {
    change(0, ROCTX)
}

fn state_roctx() -> c_int {
    state(ROCTX)
}
