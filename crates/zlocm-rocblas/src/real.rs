//! ROCm 7.2.4's own librocblas beside zlocm's: the GEMM solutions rocBLAS lists (`rocblas_gemm_*ex_get_solutions`),
//! whether a solution index names one for the problem (`rocblas_gemm_flags_check_solution_index`, and every index a
//! product is given) and the fitness query's answer are AMD's, from AMD's host code over its gfx950 Tensile
//! libraries; zlocm computes the products on cuBLAS and its own kernels (`gemm.rs`), unless `ZLOCM_TENSILE=1` asks
//! for ROCm's own (`exact`): then the GEMMs (`rocblas_[hsdcz]gemm*`, `rocblas_gemm*_ex*`) run on the real library and
//! Tensile's kernels, which zlocm's HIP translates.
//!
//! Each zlocm handle has a real one, made on first use and given the handle's stream, pointer, atomics and math
//! modes and fitness query before each call. The library is ROCm's package's (zlocm-cli's `ROCBLAS`; its
//! libhipblaslt renamed `libhipblaslt.rocm`, so that the real one, not zlocm's, is what it loads): `ZLOCM_ROCBLAS`
//! (a path), else `rocm/librocblas.so.5` beside zlocm's build, else /zlocm/rocm; opened with `RTLD_DEEPBIND`, so
//! that its calls to rocBLAS's functions stay its own. ROCm 7.2.4 has no gfx1250 library: there
//! (`ZLOCM_ARCH=gfx1250`) zlocm lists and takes no solutions but the default. Without the library, the answers that
//! are AMD's fail (`rocblas_status_not_implemented`), saying so once.

use crate::handle::Handle;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::{rocblas_handle, rocblas_status};

type H = *mut c_void;

/// The real library and the functions every call needs.
pub struct Lib {
    lib: &'static libloading::os::unix::Library,
    create: unsafe extern "C" fn(*mut H) -> rocblas_status,
    destroy: unsafe extern "C" fn(H) -> rocblas_status,
    set_stream: unsafe extern "C" fn(H, H) -> rocblas_status,
    set_pointer_mode: unsafe extern "C" fn(H, u32) -> rocblas_status,
    set_atomics_mode: unsafe extern "C" fn(H, u32) -> rocblas_status,
    set_math_mode: unsafe extern "C" fn(H, u32) -> rocblas_status,
    set_fitness: unsafe extern "C" fn(H, *mut f64) -> rocblas_status,
    /// Other functions, by name, as found.
    found: Mutex<HashMap<&'static str, usize>>,
}

// SAFETY: rocBLAS's functions may be called from any thread.
unsafe impl Send for Lib {}
// SAFETY: as above.
unsafe impl Sync for Lib {}

/// The real library, loaded once; `None` without one (said once).
pub fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(|| {
        let missing = |why: String| {
            zlocm_entry::warn_once(&format!(
                "zlocm-rocblas: ROCm 7.2.4's librocblas is missing ({why}; zlocm's build puts it in \
                 target/zlocm/rocm, and ZLOCM_ROCBLAS names it): rocBLAS's GEMM solutions, which are AMD's, are not \
                 available"
            ));
        };
        let Some(path) = zlocm_entry::rocm_path("ZLOCM_ROCBLAS", "librocblas.so.5") else {
            missing("no librocblas.so.5".into());
            return None;
        };
        let deps =
            ["libamdhip64.so.7", "libamd_comgr.so.3", "libroctx64.so.4", "librocroller.so.1", "libhipblaslt.rocm"];
        let lib = match zlocm_entry::open_rocm(&path, &deps) {
            Ok(l) => l,
            Err(e) => {
                missing(e);
                return None;
            }
        };
        macro_rules! f {
            ($name:literal) => {{
                // SAFETY: the real library's function of that name, with the signature its header declares.
                match unsafe { lib.get(concat!($name, "\0").as_bytes()) } {
                    Ok(s) => *s,
                    Err(e) => {
                        missing(e.to_string());
                        return None;
                    }
                }
            }};
        }
        Some(Lib {
            lib,
            create: f!("rocblas_create_handle"),
            destroy: f!("rocblas_destroy_handle"),
            set_stream: f!("rocblas_set_stream"),
            set_pointer_mode: f!("rocblas_set_pointer_mode"),
            set_atomics_mode: f!("rocblas_set_atomics_mode"),
            set_math_mode: f!("rocblas_set_math_mode"),
            set_fitness: f!("rocblas_set_solution_fitness_query"),
            found: Mutex::new(HashMap::new()),
        })
    })
    .as_ref()
}

/// Whether AMD's library has solutions for the architecture zlocm presents: gfx950's (ROCm 7.2.4 has none for
/// gfx1250).
pub fn amd_arch() -> bool {
    std::env::var("ZLOCM_ARCH").map_or(true, |a| a.is_empty() || a == "gfx950")
}

/// Where AMD's answers apply: the real library, when the architecture has AMD's solutions; `Err` with the status
/// to return when it is missing; `Ok(None)` for an architecture without AMD's solutions.
pub fn amd() -> Result<Option<&'static Lib>, rocblas_status> {
    if !amd_arch() {
        return Ok(None);
    }
    lib().map(Some).ok_or(rocblas_status_not_implemented)
}

/// Whether GEMMs run on ROCm's own library (`ZLOCM_TENSILE=1`, an architecture with AMD's solutions).
pub fn exact() -> Option<&'static Lib> {
    if zlocm_entry::tensile() && amd_arch() { lib() } else { None }
}

impl Lib {
    /// The real library's function `name`, of type `F` (an `unsafe extern "C" fn` with the header's signature).
    ///
    /// # Safety
    /// `F` is the function's type.
    pub unsafe fn function<F: Copy>(&self, name: &'static str) -> Option<F> {
        assert_eq!(size_of::<F>(), size_of::<usize>());
        let mut found = self.found.lock().unwrap_or_else(|e| e.into_inner());
        let addr = match found.get(name) {
            Some(&a) => a,
            None => {
                let mut z = name.as_bytes().to_vec();
                z.push(0);
                // SAFETY: looking a symbol up.
                let s: libloading::os::unix::Symbol<*mut c_void> = unsafe { self.lib.get(&z) }.ok()?;
                let a = *s as usize;
                found.insert(name, a);
                a
            }
        };
        // SAFETY: a function's address, of the type the caller promises.
        (addr != 0).then(|| unsafe { std::mem::transmute_copy::<usize, F>(&addr) })
    }

    /// The real handle of zlocm's `h`, made on first use, with `h`'s stream, modes and fitness query.
    pub fn handle(&self, h: &Handle) -> Result<H, rocblas_status> {
        let mut r = h.real.get();
        // SAFETY: the real library's handle functions, on its own handle.
        unsafe {
            if r.is_null() {
                let s = (self.create)(&mut r);
                if s != rocblas_status_success {
                    return Err(s);
                }
                h.real.set(r);
                h.real_stream.set(std::ptr::null_mut());
            }
            if h.real_stream.get() != h.stream.cast() {
                let s = (self.set_stream)(r, h.stream.cast());
                if s != rocblas_status_success {
                    return Err(s);
                }
                h.real_stream.set(h.stream.cast());
            }
            (self.set_pointer_mode)(r, h.pointer_mode);
            (self.set_atomics_mode)(r, h.atomics_mode);
            (self.set_math_mode)(r, h.math_mode);
            // rocBLAS writes the lowest double to the query when it is set; zlocm did when the caller set it.
            if !h.fitness.is_null() {
                let keep = *h.fitness;
                (self.set_fitness)(r, h.fitness);
                *h.fitness = keep;
            } else {
                (self.set_fitness)(r, std::ptr::null_mut());
            }
        }
        Ok(r)
    }
}

/// Destroys the real handle of a zlocm handle being destroyed, if one was made.
pub fn destroyed(h: &Handle) {
    let r = h.real.replace(std::ptr::null_mut());
    if !r.is_null()
        && let Some(l) = lib()
    {
        // SAFETY: the real handle made for `h`.
        zlocm_kernels::device::outside(|| unsafe { (l.destroy)(r) });
    }
}

/// Calls the real library's `name` (of type `F`) as `call(f, real handle)` for zlocm's `handle`: the status, or the
/// status saying why it cannot.
///
/// # Safety
/// `F` is the function's type; `handle` is zlocm's handle or invalid; `call` passes the caller's arguments.
pub unsafe fn call<F: Copy>(
    l: &Lib,
    handle: rocblas_handle,
    name: &'static str,
    call: impl FnOnce(F, H) -> rocblas_status,
) -> rocblas_status {
    // SAFETY: as the caller promises.
    unsafe {
        let Some(f) = l.function::<F>(name) else { return rocblas_status_not_implemented };
        // Outside the contexts zlocm's entry pushed, as a program's own calls into ROCm's library would be (its HIP
        // calls keep their own idea of the thread's context).
        Handle::with(handle, |h| {
            zlocm_kernels::device::outside(|| match l.handle(h) {
                Ok(r) => call(f, r),
                Err(s) => s,
            })
        })
    }
}

/// The real call of a rocBLAS function, with the same arguments, the handle the real one: `real_call!(lib, name(handle,
/// arg: type, ...))`.
macro_rules! real_call {
    ($l:expr, $name:ident($handle:expr $(, $arg:ident: $ty:ty)* $(,)?)) => {{
        type F = unsafe extern "C" fn(*mut std::ffi::c_void $(, $ty)*) -> zlocm_rocblas_sys::rocblas_status;
        // SAFETY: the function's type is its header's; the caller's arguments.
        unsafe { crate::real::call::<F>($l, $handle, stringify!($name), |f, r| f(r $(, $arg)*)) }
    }};
}
pub(crate) use real_call;

/// Whether `name` is one of the GEMMs exact mode runs on the real library: `rocblas_[sdcz]gemm`, batched,
/// strided-batched and `_64` (hgemm's and the `_ex` forms are `gemm.rs`'s).
pub fn tensile_gemm(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("rocblas_").and_then(|r| r.strip_prefix(['s', 'd', 'c', 'z'])) else {
        return false;
    };
    let rest = rest.strip_suffix("_64").unwrap_or(rest);
    matches!(rest, "gemm" | "gemm_batched" | "gemm_strided_batched")
}
