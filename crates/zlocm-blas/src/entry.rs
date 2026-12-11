//! What every entry point shares: logging (`ZLOCM_LOG`, as in libamdhip64) and panics turned into errors instead
//! of unwinding into C.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, OnceLock};
use zlocm_blas_sys::hipblasStatus_t::*;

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

/// A return type of an entry point.
pub trait Ret: Sized {
    /// What an unimplemented function returns.
    fn unimplemented() -> Self;
    /// What a function that panicked returns.
    fn panicked() -> Self {
        Self::unimplemented()
    }
    /// The failure this result reports, for tracing.
    fn failure(&self) -> Option<u32> {
        None
    }
}

// `hipblasStatus_t` is `c_uint`.
impl Ret for u32 {
    fn unimplemented() -> Self {
        HIPBLAS_STATUS_NOT_SUPPORTED
    }
    fn panicked() -> Self {
        HIPBLAS_STATUS_INTERNAL_ERROR
    }
    fn failure(&self) -> Option<u32> {
        (*self != HIPBLAS_STATUS_SUCCESS).then_some(*self)
    }
}

impl Ret for *const std::ffi::c_char {
    fn unimplemented() -> Self {
        c"(zlocm: unimplemented)".as_ptr()
    }
}

impl Ret for () {
    fn unimplemented() -> Self {}
}

impl Ret for std::ffi::c_int {
    fn unimplemented() -> Self {
        0
    }
}

impl Ret for usize {
    fn unimplemented() -> Self {
        0
    }
}

impl Ret for f64 {
    fn unimplemented() -> Self {
        0.0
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
    if let Some(s) = r.failure()
        && log_level() >= Log::Trace
    {
        eprintln!("zlocm: {name} -> {s}");
    }
    r
}

/// An entry point zlocm does not implement yet: logged once (every time with `ZLOCM_LOG=trace`).
pub fn unimplemented<R: Ret>(name: &str) -> R {
    static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let level = log_level();
    let first = SEEN.lock().map(|mut s| s.get_or_insert_with(HashSet::new).insert(name.to_string())).unwrap_or(true);
    if level >= Log::Trace || (level >= Log::Unimplemented && first) {
        eprintln!("zlocm: unimplemented {name}");
    }
    R::unimplemented()
}
