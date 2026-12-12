//! What every entry point shares: logging (`ZLOCM_LOG`), panics turned into errors instead of unwinding into C,
//! and the per-thread last error that `hipGetLastError` reads.

use std::cell::Cell;
use std::collections::HashSet;
use std::ffi::c_char;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, OnceLock};
use zlocm_hip_sys::*;

/// `ZLOCM_LOG`: `off`, `unimplemented` (the default: each unimplemented function once), or `trace` (every call).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Log {
    Off,
    Unimplemented,
    Trace,
}

fn log_level() -> Log {
    static LEVEL: OnceLock<Log> = OnceLock::new();
    *LEVEL.get_or_init(|| match std::env::var("ZLOCM_LOG").as_deref() {
        Ok("off") => Log::Off,
        Ok("trace") => Log::Trace,
        _ => Log::Unimplemented,
    })
}

thread_local! {
    static LAST_ERROR: Cell<hipError_t> = const { Cell::new(hipSuccess) };
}

pub fn take_last_error() -> hipError_t {
    LAST_ERROR.with(|e| e.replace(hipSuccess))
}

pub fn peek_last_error() -> hipError_t {
    LAST_ERROR.with(Cell::get)
}

/// A return type of an entry point.
pub trait Ret: Sized {
    /// What an unimplemented function returns.
    fn unimplemented() -> Self;
    /// What a function that panicked returns.
    fn panicked() -> Self {
        Self::unimplemented()
    }
    /// The error this result reports, for the last error.
    fn error(&self) -> Option<hipError_t> {
        None
    }
}

// `hipError_t` is `c_uint`.
impl Ret for hipError_t {
    fn unimplemented() -> Self {
        hipErrorNotSupported
    }
    fn panicked() -> Self {
        hipErrorUnknown
    }
    fn error(&self) -> Option<hipError_t> {
        (*self != hipSuccess).then_some(*self)
    }
}

impl Ret for *const c_char {
    fn unimplemented() -> Self {
        c"(zlocm: unimplemented)".as_ptr()
    }
}

impl Ret for std::ffi::c_int {
    fn unimplemented() -> Self {
        -1
    }
}

impl Ret for hipChannelFormatDesc {
    fn unimplemented() -> Self {
        Self::default()
    }
}

impl Ret for () {
    fn unimplemented() -> Self {}
}

/// Whether every call is traced (`ZLOCM_LOG=trace`).
pub fn tracing() -> bool {
    log_level() >= Log::Trace
}

/// Keeps a failure as the thread's last error, and traces it.
fn record<R: Ret>(name: &str, r: &R) {
    if let Some(e) = r.error()
        && !matches!(name, "hipGetLastError" | "hipPeekAtLastError" | "hipExtGetLastError")
    {
        LAST_ERROR.with(|l| l.set(e));
        if log_level() >= Log::Trace {
            eprintln!("zlocm: {name} -> {e}");
        }
    }
}

/// An entry point's argument as its implementation takes it: as C passed it, or a pointer argument as a reference
/// (`None` for null), which spares the implementation unsafe code. Converting trusts the C caller as the API does:
/// a pointer that is not null points at a valid value that no other argument refers to while the call runs.
pub trait FromC<T> {
    /// # Safety
    /// `t`, if a pointer, is null or valid for the call, and not aliased by another argument.
    unsafe fn from_c(t: T) -> Self;
}

impl<T> FromC<T> for T {
    unsafe fn from_c(t: T) -> T {
        t
    }
}

impl<T> FromC<*mut T> for Option<&mut T> {
    unsafe fn from_c(p: *mut T) -> Self {
        // SAFETY: the caller's.
        unsafe { p.as_mut() }
    }
}

impl<T> FromC<*const T> for Option<&T> {
    unsafe fn from_c(p: *const T) -> Self {
        // SAFETY: the caller's.
        unsafe { p.as_ref() }
    }
}

/// Runs an implemented entry point.
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    if log_level() >= Log::Trace {
        eprintln!("zlocm: {name}");
    }
    let r = catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        eprintln!("zlocm: {name} panicked");
        R::panicked()
    });
    record(name, &r);
    r
}

/// Something zlocm cannot do as the program asks, though the call is implemented: logged once per message
/// (every time with `ZLOCM_LOG=trace`; never with `off`).
pub fn warn_once(message: &str) {
    static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let level = log_level();
    let first = SEEN.lock().map(|mut s| s.get_or_insert_with(HashSet::new).insert(message.to_string())).unwrap_or(true);
    if level >= Log::Trace || (level >= Log::Unimplemented && first) {
        eprintln!("zlocm: {message}");
    }
}

/// An entry point zlocm does not implement yet: logged once (every time with `ZLOCM_LOG=trace`).
pub fn unimplemented<R: Ret>(name: &str) -> R {
    static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let level = log_level();
    let first = SEEN.lock().map(|mut s| s.get_or_insert_with(HashSet::new).insert(name.to_string())).unwrap_or(true);
    if level >= Log::Trace || (level >= Log::Unimplemented && first) {
        eprintln!("zlocm: unimplemented {name}");
    }
    let r = R::unimplemented();
    record(name, &r);
    r
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-hip/entry.rs"]
mod tests;
