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

/// The active log level. Reads `ZLOCM_LOG` once when no runtime override is present.
pub fn log_level() -> Log {
    static LEVEL: OnceLock<Log> = OnceLock::new();
    match OVERRIDE_LEVEL.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Log::Off,
        2 => Log::Unimplemented,
        3 => Log::Trace,
        _ => *LEVEL.get_or_init(|| parse_level(std::env::var("ZLOCM_LOG").ok().as_deref())),
    }
}

static OVERRIDE_LEVEL: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Changes the log level for the calling library.
pub fn set_log_level(level: Log) {
    OVERRIDE_LEVEL.store(level as u8 + 1, std::sync::atomic::Ordering::Relaxed);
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
/// zlocm-run mounts the host's libraries in one), then by name from the loader's path, then from the CUDA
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

/// ROCm 7.2.4's own library `file`, which a zlocm library runs beside itself (zlocm-cli's build puts ROCm's
/// libraries in `target/zlocm/rocm`, and `cargo zlocm-run` mounts that directory at /zlocm/rocm): the path the
/// environment variable `var` names, else `rocm/FILE` beside the zlocm library holding this code as built (links
/// resolved: `cargo zlocm-install` links to the build), else /zlocm/rocm/FILE; the first that is a file.
pub fn rocm_path(var: &str, file: &str) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if let Some(p) = std::env::var_os(var).filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p)).filter(|p| p.is_file());
    }
    let built = own_path().and_then(|p| std::fs::canonicalize(p).ok()).and_then(|p| Some(p.parent()?.join("rocm")));
    built.into_iter().chain([PathBuf::from("/zlocm/rocm")]).map(|d| d.join(file)).find(|p| p.is_file())
}

/// Opens ROCm's library at `path` with `RTLD_DEEPBIND`, so that its calls to functions it defines itself (which
/// zlocm's libraries define too, under the same names) stay its own; never unloaded. First each of `deps`, a
/// library it or one of its dependencies needs, unless the process has one of that soname: from `path`'s directory
/// if there, else beside the zlocm library holding this code (zlocm's own libamdhip64, rather than another HIP the
/// loader's path may find), else by soname, with `RTLD_DEEPBIND` too.
pub fn open_rocm(path: &std::path::Path, deps: &[&str]) -> Result<&'static libloading::os::unix::Library, String> {
    use libloading::os::unix::{Library, RTLD_LOCAL, RTLD_NOW};
    const RTLD_DEEPBIND: c_int = 8;
    const RTLD_NOLOAD: c_int = 4;
    let flags = RTLD_NOW | RTLD_LOCAL | RTLD_DEEPBIND;
    let dir = path.parent().unwrap_or(std::path::Path::new("."));
    for dep in deps {
        // SAFETY: only asks whether a library of that soname is loaded.
        if let Ok(l) = unsafe { Library::open(Some(dep), RTLD_NOW | RTLD_NOLOAD) } {
            std::mem::forget(l);
            continue;
        }
        let own = own_path().and_then(|p| Some(std::path::Path::new(&p).parent()?.join(dep)));
        let name = [Some(dir.join(dep)), own]
            .into_iter()
            .flatten()
            .find(|p| p.is_file())
            .map_or_else(|| dep.into(), std::path::PathBuf::into_os_string);
        // SAFETY: ROCm's library; its initializers run once and it stays loaded.
        let l = unsafe { Library::open(Some(&name), flags) }.map_err(|e| format!("{}: {e}", name.display()))?;
        std::mem::forget(l);
    }
    // SAFETY: as above.
    let lib = unsafe { Library::open(Some(path), flags) }.map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Box::leak(Box::new(lib)))
}

/// Whether `ZLOCM_TENSILE` asks for exact mode: the GEMMs of librocblas and libhipblaslt run on ROCm's own libraries
/// and Tensile's kernels (translated), as on AMD's GPU, rather than on cuBLAS.
pub fn tensile() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("ZLOCM_TENSILE").is_ok_and(|v| !v.is_empty() && v != "0"))
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-entry/lib.rs"]
mod tests;
