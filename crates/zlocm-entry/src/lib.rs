//! What the entry points of zlocm's libraries (libamdhip64, libhipblas, libhipblaslt, librccl) share: logging
//! (`ZLOCM_LOG`), panics turned into errors instead of unwinding into C, arguments taken from C, and finding the
//! libraries they load. Each library names its return values with a marker type `L`: `Ret<L>` says what its
//! unimplemented and panicked calls return.

use std::collections::HashSet;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, OnceLock};

/// `ZLOCM_LOG`: `off`, `unimplemented` (the default: each unimplemented function and each warning once), or
/// `trace` (every call, and every failure).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Log {
    Off,
    Unimplemented,
    Trace,
}

/// The level `value` of `ZLOCM_LOG` names.
pub fn parse_level(value: Option<&str>) -> Log {
    match value {
        Some("off") => Log::Off,
        Some("trace") => Log::Trace,
        _ => Log::Unimplemented,
    }
}

/// The level `ZLOCM_LOG` set, read once.
pub fn log_level() -> Log {
    static LEVEL: OnceLock<Log> = OnceLock::new();
    *LEVEL.get_or_init(|| parse_level(std::env::var("ZLOCM_LOG").ok().as_deref()))
}

/// Whether every call is traced (`ZLOCM_LOG=trace`).
pub fn tracing() -> bool {
    log_level() >= Log::Trace
}

/// Something zlocm cannot do as the program asks: logged once per message (every time with `ZLOCM_LOG=trace`;
/// never with `off`).
pub fn warn_once(message: &str) {
    static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let level = log_level();
    let first = SEEN.lock().map(|mut s| s.get_or_insert_with(HashSet::new).insert(message.to_string())).unwrap_or(true);
    if level >= Log::Trace || (level >= Log::Unimplemented && first) {
        eprintln!("zlocm: {message}");
    }
}

/// A return type of library `L`'s entry points.
pub trait Ret<L>: Sized {
    /// What an unimplemented function returns.
    fn unimplemented() -> Self;
    /// What a function that panicked returns.
    fn panicked() -> Self {
        Self::unimplemented()
    }
    /// The failure this result reports, traced.
    fn failure(&self) -> Option<i64> {
        None
    }
}

/// Runs an implemented entry point of library `L`.
pub fn call<L, R: Ret<L>>(name: &str, f: impl FnOnce() -> R) -> R {
    if tracing() {
        eprintln!("zlocm: {name}");
    }
    let r = catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| {
        eprintln!("zlocm: {name} panicked");
        R::panicked()
    });
    trace_failure(name, &r);
    r
}

/// An entry point of library `L` zlocm does not implement: logged once (every time with `ZLOCM_LOG=trace`).
pub fn unimplemented<L, R: Ret<L>>(name: &str) -> R {
    warn_once(&format!("unimplemented {name}"));
    let r = R::unimplemented();
    trace_failure(name, &r);
    r
}

fn trace_failure<L, R: Ret<L>>(name: &str, r: &R) {
    if let Some(e) = r.failure()
        && tracing()
    {
        eprintln!("zlocm: {name} -> {e}");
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

/// The first of `paths` that loads; `Err` lists why each did not.
pub fn open_first(paths: impl IntoIterator<Item = String>) -> Result<libloading::Library, String> {
    let mut errors = Vec::new();
    for path in paths {
        // SAFETY: loading a library runs its initializers, which is what using it means.
        match unsafe { libloading::Library::new(&path) } {
            Ok(lib) => return Ok(lib),
            Err(e) => errors.push(e.to_string()),
        }
    }
    Err(errors.join("; "))
}

/// An NVIDIA library by its soname (`libcudnn.so.9`): from each directory of `ZLOCM_NVIDIA_LIBS` (colon-separated;
/// `tools/run.sh` mounts the host's libraries in one), then by name from the loader's path, then from the CUDA
/// toolkit (`/usr/local/cuda/lib64`).
pub fn open_nvidia(soname: &str) -> Result<libloading::Library, String> {
    let dirs = std::env::var("ZLOCM_NVIDIA_LIBS").unwrap_or_default();
    let places = dirs.split(':').filter(|d| !d.is_empty()).map(|d| format!("{d}/{soname}"));
    open_first(places.chain([soname.to_string(), format!("/usr/local/cuda/lib64/{soname}")]))
        .map_err(|e| format!("{soname} not found ({e})"))
}

/// The path the library holding this code (the zlocm library linked with this crate) was loaded by.
pub fn own_path() -> Option<String> {
    #[repr(C)]
    struct DlInfo {
        fname: *const c_char,
        fbase: *mut c_void,
        sname: *const c_char,
        saddr: *mut c_void,
    }
    unsafe extern "C" {
        fn dladdr(addr: *const c_void, info: *mut DlInfo) -> c_int;
    }
    let mut info = DlInfo {
        fname: std::ptr::null(),
        fbase: std::ptr::null_mut(),
        sname: std::ptr::null(),
        saddr: std::ptr::null_mut(),
    };
    // SAFETY: `info` is written by the call; `fname`, when set, is a NUL-terminated path the loader keeps.
    unsafe {
        if dladdr(own_path as *const c_void, &mut info) == 0 || info.fname.is_null() {
            return None;
        }
        CStr::from_ptr(info.fname).to_str().ok().map(str::to_string)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-entry/lib.rs"]
mod tests;
