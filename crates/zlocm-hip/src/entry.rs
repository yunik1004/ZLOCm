//! libamdhip64's side of what every entry point shares (`zlocm_entry`): its return values, and the per-thread
//! last error that `hipGetLastError` reads.

use std::cell::Cell;
use std::ffi::c_char;
use zlocm_hip_sys::*;

pub use zlocm_entry::{FromC, tracing, warn_once};

/// libamdhip64, the library whose return values `Ret` gives.
pub struct Hip;

/// A return type of libamdhip64's entry points.
pub trait Ret: zlocm_entry::Ret<Hip> {}
impl<R: zlocm_entry::Ret<Hip>> Ret for R {}

thread_local! {
    static LAST_ERROR: Cell<hipError_t> = const { Cell::new(hipSuccess) };
}

pub fn take_last_error() -> hipError_t {
    LAST_ERROR.with(|e| e.replace(hipSuccess))
}

pub fn peek_last_error() -> hipError_t {
    LAST_ERROR.with(Cell::get)
}

// `hipError_t` is `c_uint`.
impl zlocm_entry::Ret<Hip> for hipError_t {
    fn unimplemented() -> Self {
        hipErrorNotSupported
    }
    fn panicked() -> Self {
        hipErrorUnknown
    }
    fn failure(&self) -> Option<i64> {
        (*self != hipSuccess).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<Hip> for *const c_char {
    fn unimplemented() -> Self {
        c"(zlocm: unimplemented)".as_ptr()
    }
}

impl zlocm_entry::Ret<Hip> for std::ffi::c_int {
    fn unimplemented() -> Self {
        -1
    }
}

impl zlocm_entry::Ret<Hip> for hipChannelFormatDesc {
    fn unimplemented() -> Self {
        Self::default()
    }
}

impl zlocm_entry::Ret<Hip> for () {
    fn unimplemented() -> Self {}
}

/// Keeps a failure as the thread's last error; the calls that read it leave it alone.
fn record<R: Ret>(name: &str, r: &R) {
    if let Some(e) = r.failure()
        && !matches!(name, "hipGetLastError" | "hipPeekAtLastError" | "hipExtGetLastError")
    {
        let error = e as hipError_t;
        LAST_ERROR.with(|l| l.set(error));
        if error != hipErrorNotReady {
            notify_debugger(error);
        }
    }
}

fn notify_debugger(error: hipError_t) {
    // Version 1 of CLR's debugger error record (hipamd/src/hip_internal.hpp).
    #[repr(C)]
    struct ErrorInfo {
        version: u32,
        error: hipError_t,
        name: *const c_char,
        message: *const c_char,
    }
    // SAFETY: these functions take an error code and return static strings.
    let (name, message) = unsafe { (crate::imp::hipGetErrorName(error), crate::imp::hipGetErrorString(error)) };
    let info = ErrorInfo { version: 1, error, name, message };
    crate::extra::__hipOnError((&raw const info).cast());
}

/// Runs an implemented entry point.
pub fn call<R: Ret>(name: &'static str, f: impl FnOnce() -> R) -> R {
    let r = zlocm_entry::call::<Hip, R>(name, || {
        crate::kineto::register_for(name);
        let _profile = crate::profiler_ext::enter(name);
        f()
    });
    record(name, &r);
    r
}

/// An entry point zlocm does not implement yet: logged once (every time with `ZLOCM_LOG=trace`).
pub fn unimplemented<R: Ret>(name: &str) -> R {
    let r = zlocm_entry::unimplemented::<Hip, R>(name);
    record(name, &r);
    r
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-hip/entry.rs"]
mod tests;
