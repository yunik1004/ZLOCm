//! ROCm 7.2.4's own librocfft, run on zlocm's HIP (which translates its kernels) for what cuFFT does not compute as
//! rocFFT does: half precision at any length in half arithmetic, planar data and strides cuFFT cannot address, the
//! transform of a plan with fields outside the multi-device plan (made without its fields, which zlocm gathers and
//! scatters), and callbacks fused into its kernels. Every plan zlocm makes has
//! one of rocFFT's beside it when the library is found, so work buffer sizes, the plan logging layers and the kernel
//! tree are rocFFT's own.
//!
//! The library is ROCm 7.2.4's package's, which zlocm's build puts in `target/zlocm/rocm` (zlocm-cli's
//! `rocm_rocfft`): `ZLOCM_ROCFFT` (a path; `cargo zlocm-run` mounts that directory at /zlocm/rocm and names it),
//! else `rocm/librocfft.so.0` beside zlocm's librocfft as built (links resolved: `cargo zlocm-install` links to it),
//! else /zlocm/rocm/librocfft.so.0. It is opened with `RTLD_DEEPBIND`, so its calls to its own exported functions
//! stay its own rather than zlocm's of the same names. Its ahead-of-time kernel cache is the package's,
//! `rocfft/rocfft_kernel_cache.db` beside it (`ROCFFT_RTC_SYS_CACHE_PATH` when unset). Without it zlocm's plans
//! are cuFFT's alone, which is not rocFFT's arithmetic: that is said once on stderr.

use crate::transform::{Description, Status};
use libloading::os::unix::{Library, Symbol};
use std::ffi::{c_int, c_void};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use zlocm_fft_sys::rocfft_status_e::*;

type H = *mut c_void;

/// The functions of the real librocfft zlocm calls.
#[allow(clippy::type_complexity)]
pub struct Lib {
    _lib: Library,
    setup: unsafe extern "C" fn() -> Status,
    cleanup: unsafe extern "C" fn() -> Status,
    plan_create: unsafe extern "C" fn(*mut H, u32, u32, u32, usize, *const usize, usize, H) -> Status,
    plan_destroy: unsafe extern "C" fn(H) -> Status,
    plan_get_work_buffer_size: unsafe extern "C" fn(H, *mut usize) -> Status,
    execute: unsafe extern "C" fn(H, *mut *mut c_void, *mut *mut c_void, H) -> Status,
    description_create: unsafe extern "C" fn(*mut H) -> Status,
    description_destroy: unsafe extern "C" fn(H) -> Status,
    description_set_scale_factor: unsafe extern "C" fn(H, f64) -> Status,
    description_set_data_layout: unsafe extern "C" fn(
        H,
        u32,
        u32,
        *const usize,
        *const usize,
        usize,
        *const usize,
        usize,
        usize,
        *const usize,
        usize,
    ) -> Status,
    description_add_infield: unsafe extern "C" fn(H, H) -> Status,
    description_add_outfield: unsafe extern "C" fn(H, H) -> Status,
    field_create: unsafe extern "C" fn(*mut H) -> Status,
    field_destroy: unsafe extern "C" fn(H) -> Status,
    field_add_brick: unsafe extern "C" fn(H, H) -> Status,
    brick_create: unsafe extern "C" fn(*mut H, *const usize, *const usize, *const usize, usize, c_int) -> Status,
    brick_destroy: unsafe extern "C" fn(H) -> Status,
    info_create: unsafe extern "C" fn(*mut H) -> Status,
    info_destroy: unsafe extern "C" fn(H) -> Status,
    info_set_work_buffer: unsafe extern "C" fn(H, *mut c_void, usize) -> Status,
    info_set_stream: unsafe extern "C" fn(H, *mut c_void) -> Status,
    info_set_load_callback: unsafe extern "C" fn(H, *mut *mut c_void, *mut *mut c_void, usize) -> Status,
    info_set_store_callback: unsafe extern "C" fn(H, *mut *mut c_void, *mut *mut c_void, usize) -> Status,
}

// SAFETY: the library's functions may be called from any thread, as rocFFT's.
unsafe impl Send for Lib {}
// SAFETY: as above.
unsafe impl Sync for Lib {}

/// Whether `rocfft_setup` of the real library has run since its last `rocfft_cleanup`.
static SET_UP: Mutex<bool> = Mutex::new(false);

/// The path zlocm's librocfft (the library this code is linked into) was loaded by.
fn own_path() -> Option<PathBuf> {
    let mut info: libc_dl::Dl_info = unsafe { std::mem::zeroed() };
    // SAFETY: an address in this library; dladdr writes `info`.
    let found = unsafe { libc_dl::dladdr(own_dir as *const c_void, &mut info) } != 0;
    if !found || info.dli_fname.is_null() {
        return None;
    }
    // SAFETY: dladdr's path, a C string.
    let path = unsafe { std::ffi::CStr::from_ptr(info.dli_fname) };
    Some(PathBuf::from(path.to_str().ok()?))
}

/// The directory of zlocm's librocfft.
fn own_dir() -> Option<PathBuf> {
    own_path()?.parent().map(PathBuf::from)
}

/// ROCm's librocfft: `ZLOCM_ROCFFT`, else `rocm/librocfft.so.0` beside zlocm's build, else /zlocm/rocm's.
fn real_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ZLOCM_ROCFFT").filter(|p| !p.is_empty()) {
        return Some(p.into());
    }
    let built = own_path().and_then(|p| std::fs::canonicalize(p).ok()).and_then(|p| Some(p.parent()?.join("rocm")));
    built.into_iter().chain([PathBuf::from("/zlocm/rocm")]).map(|d| d.join("librocfft.so.0")).find(|p| p.is_file())
}

mod libc_dl {
    use std::ffi::{c_char, c_int, c_void};
    #[repr(C)]
    pub struct Dl_info {
        pub dli_fname: *const c_char,
        pub dli_fbase: *mut c_void,
        pub dli_sname: *const c_char,
        pub dli_saddr: *mut c_void,
    }
    unsafe extern "C" {
        pub fn dladdr(addr: *const c_void, info: *mut Dl_info) -> c_int;
    }
}

/// rocFFT's ahead-of-time kernel cache for the real library, when `ROCFFT_RTC_SYS_CACHE_PATH` does not name one.
fn kernel_cache() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = real_path()
        .and_then(|p| Some(p.parent()?.to_path_buf()))
        .into_iter()
        .chain(own_dir())
        .chain(own_dir().and_then(|d| std::fs::canonicalize(d).ok()))
        .collect();
    if let Some(rocm) = std::env::var_os("ROCM_PATH") {
        dirs.push(PathBuf::from(rocm).join("lib"));
    }
    dirs.push("/opt/rocm/lib".into());
    if let Ok(entries) = std::fs::read_dir("/opt") {
        let mut rocms: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("rocm-")))
            .map(|p| p.join("lib"))
            .collect();
        rocms.sort();
        dirs.extend(rocms.into_iter().rev());
    }
    dirs.into_iter()
        .flat_map(|d| [d.join("rocfft").join("rocfft_kernel_cache.db"), d.join("rocfft_kernel_cache.db")])
        .find(|p| p.is_file())
}

/// What `rocfft_setup` and plan creation return without the real library, which zlocm-fft needs: it says so once.
pub fn absent() -> Status {
    zlocm_entry::warn_once(&format!(
        "zlocm-fft: ROCm 7.2.4's librocfft is missing ({}; zlocm's build puts it in target/zlocm/rocm, and \
         ZLOCM_ROCFFT names it): rocfft_setup and plan creation fail",
        real_path().map_or_else(|| "no path".into(), |p| p.to_string_lossy().into_owned()),
    ));
    rocfft_status_failure
}

/// The real librocfft, loaded once; `None` without one.
pub fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(|| {
        let path = real_path().filter(|p| p.is_file())?;
        // Its libhiprtc.so.7 (needed, used only to compile kernels its cache lacks): the program's, else one
        // beside zlocm's librocfft as the program loaded it (torch's own, for zlocm-install).
        const RTLD_GLOBAL: c_int = 0x100;
        // SAFETY: loading a library by name; it is never unloaded.
        let hiprtc = unsafe { Library::open(Some("libhiprtc.so.7"), libloading::os::unix::RTLD_NOW | RTLD_GLOBAL) }
            .or_else(|_| {
                let beside = own_dir().ok_or(())?.join("libhiprtc.so.7");
                // SAFETY: as above.
                unsafe { Library::open(Some(&beside), libloading::os::unix::RTLD_NOW | RTLD_GLOBAL) }.map_err(|_| ())
            });
        if let Ok(h) = hiprtc {
            std::mem::forget(h);
        }
        if std::env::var_os("ROCFFT_RTC_SYS_CACHE_PATH").is_none()
            && let Some(cache) = kernel_cache()
        {
            // SAFETY: set once, while the library is loaded, before it reads its environment.
            unsafe { std::env::set_var("ROCFFT_RTC_SYS_CACHE_PATH", cache) };
        }
        const RTLD_DEEPBIND: c_int = 8;
        let flags = libloading::os::unix::RTLD_NOW | libloading::os::unix::RTLD_LOCAL | RTLD_DEEPBIND;
        // SAFETY: ROCm's librocfft; its initializers run once.
        let lib = match unsafe { Library::open(Some(&path), flags) } {
            Ok(l) => l,
            Err(e) => {
                zlocm_entry::warn_once(&format!("zlocm-fft: {}: {e}", path.to_string_lossy()));
                return None;
            }
        };
        macro_rules! f {
            ($name:literal) => {{
                // SAFETY: rocFFT's function of that name and signature (rocfft.h).
                let s: Symbol<_> = unsafe { lib.get(concat!($name, "\0").as_bytes()) }.ok()?;
                *s
            }};
        }
        Some(Lib {
            setup: f!("rocfft_setup"),
            cleanup: f!("rocfft_cleanup"),
            plan_create: f!("rocfft_plan_create"),
            plan_destroy: f!("rocfft_plan_destroy"),
            plan_get_work_buffer_size: f!("rocfft_plan_get_work_buffer_size"),
            execute: f!("rocfft_execute"),
            description_create: f!("rocfft_plan_description_create"),
            description_destroy: f!("rocfft_plan_description_destroy"),
            description_set_scale_factor: f!("rocfft_plan_description_set_scale_factor"),
            description_set_data_layout: f!("rocfft_plan_description_set_data_layout"),
            description_add_infield: f!("rocfft_plan_description_add_infield"),
            description_add_outfield: f!("rocfft_plan_description_add_outfield"),
            field_create: f!("rocfft_field_create"),
            field_destroy: f!("rocfft_field_destroy"),
            field_add_brick: f!("rocfft_field_add_brick"),
            brick_create: f!("rocfft_brick_create"),
            brick_destroy: f!("rocfft_brick_destroy"),
            info_create: f!("rocfft_execution_info_create"),
            info_destroy: f!("rocfft_execution_info_destroy"),
            info_set_work_buffer: f!("rocfft_execution_info_set_work_buffer"),
            info_set_stream: f!("rocfft_execution_info_set_stream"),
            info_set_load_callback: f!("rocfft_execution_info_set_load_callback"),
            info_set_store_callback: f!("rocfft_execution_info_set_store_callback"),
            _lib: lib,
        })
    })
    .as_ref()
}

/// The real library's `rocfft_setup`, its logging layers those of `ROCFFT_LAYER` but the trace and bench layers,
/// which zlocm writes for its own handles (`log`); its status, `absent`'s without the library.
pub fn setup() -> Status {
    let Some(l) = lib() else { return absent() };
    let mut set_up = SET_UP.lock().unwrap_or_else(|e| e.into_inner());
    if *set_up {
        return rocfft_status_success;
    }
    let layer = std::env::var("ROCFFT_LAYER").ok();
    if let Some(layer) = &layer {
        let mode = crate::log::strtol(layer) & !(crate::log::TRACE | crate::log::BENCH);
        // SAFETY: rocFFT reads its environment in `rocfft_setup`; the value is restored after.
        unsafe { std::env::set_var("ROCFFT_LAYER", mode.to_string()) };
    }
    // SAFETY: rocFFT's setup.
    let status = zlocm_kernels::device::outside(|| unsafe { (l.setup)() });
    if let Some(layer) = layer {
        // SAFETY: as above.
        unsafe { std::env::set_var("ROCFFT_LAYER", layer) };
    }
    *set_up = status == rocfft_status_success;
    status
}

/// The real library's `rocfft_cleanup`, when set up.
pub fn cleanup() {
    let Some(l) = lib() else { return };
    let mut set_up = SET_UP.lock().unwrap_or_else(|e| e.into_inner());
    if *set_up {
        // SAFETY: rocFFT's cleanup.
        let _ = zlocm_kernels::device::outside(|| unsafe { (l.cleanup)() });
        *set_up = false;
    }
}

/// A plan of the real library, with its execution infos (one without a work buffer, one with), used one execution
/// at a time.
pub struct RealPlan {
    plan: H,
    infos: Mutex<[H; 2]>,
}

// SAFETY: rocFFT's plans may be used from any thread; the infos are used under their lock.
unsafe impl Send for RealPlan {}
// SAFETY: as above.
unsafe impl Sync for RealPlan {}

impl Drop for RealPlan {
    fn drop(&mut self) {
        let Some(l) = lib() else { return };
        let infos = self.infos.get_mut().unwrap_or_else(|e| e.into_inner());
        let plan = self.plan;
        // SAFETY: the plan and infos are this one's, destroyed once.
        zlocm_kernels::device::outside(|| unsafe {
            infos.iter().for_each(|&i| {
                (l.info_destroy)(i);
            });
            (l.plan_destroy)(plan);
        });
    }
}

fn ok(s: Status) -> Result<(), Status> {
    if s == rocfft_status_success { Ok(()) } else { Err(s) }
}

/// A description of the real library holding `d` as the program gave it.
///
/// # Safety
/// `l` is the loaded library.
unsafe fn description(l: &Lib, d: &Description) -> Result<H, Status> {
    let mut h: H = std::ptr::null_mut();
    // SAFETY: rocFFT's functions on handles this function makes.
    unsafe {
        ok((l.description_create)(&mut h))?;
        let strides = |s: &Vec<usize>| if s.is_empty() { std::ptr::null() } else { s.as_ptr() };
        let r = (|| {
            ok((l.description_set_data_layout)(
                h,
                d.in_array,
                d.out_array,
                d.in_offset.as_ptr(),
                d.out_offset.as_ptr(),
                d.in_strides.len(),
                strides(&d.in_strides),
                d.in_dist,
                d.out_strides.len(),
                strides(&d.out_strides),
                d.out_dist,
            ))?;
            ok((l.description_set_scale_factor)(h, d.scale))?;
            for (fields, input) in [(&d.in_fields, true), (&d.out_fields, false)] {
                for f in fields {
                    let mut field: H = std::ptr::null_mut();
                    ok((l.field_create)(&mut field))?;
                    for b in &f.bricks {
                        let mut brick: H = std::ptr::null_mut();
                        let n = b.lower.len();
                        let r = (l.brick_create)(
                            &mut brick,
                            b.lower.as_ptr(),
                            b.upper.as_ptr(),
                            b.stride.as_ptr(),
                            n,
                            b.device,
                        );
                        if r == rocfft_status_success {
                            (l.field_add_brick)(field, brick);
                            (l.brick_destroy)(brick);
                        }
                    }
                    if input {
                        (l.description_add_infield)(h, field);
                    } else {
                        (l.description_add_outfield)(h, field);
                    }
                    (l.field_destroy)(field);
                }
            }
            Ok(())
        })();
        if let Err(e) = r {
            (l.description_destroy)(h);
            return Err(e);
        }
    }
    Ok(h)
}

impl RealPlan {
    /// The real library's plan of the arguments of `rocfft_plan_create` (`lengths` as the program gave them), or
    /// its status (`absent`'s without the library).
    pub fn create(
        placement: u32,
        kind: u32,
        precision: u32,
        lengths: &[usize],
        batch: usize,
        desc: Option<&Description>,
    ) -> Result<RealPlan, Status> {
        let Some(l) = lib() else { return Err(absent()) };
        zlocm_kernels::device::outside(|| {
            ok(setup())?;
            // SAFETY: rocFFT's functions on handles made here.
            unsafe {
                let d = match desc {
                    Some(d) => description(l, d)?,
                    None => std::ptr::null_mut(),
                };
                let mut plan: H = std::ptr::null_mut();
                let s =
                    (l.plan_create)(&mut plan, placement, kind, precision, lengths.len(), lengths.as_ptr(), batch, d);
                if !d.is_null() {
                    (l.description_destroy)(d);
                }
                ok(s)?;
                let mut infos: [H; 2] = [std::ptr::null_mut(); 2];
                for i in &mut infos {
                    if let Err(e) = ok((l.info_create)(i)) {
                        (l.plan_destroy)(plan);
                        return Err(e);
                    }
                }
                Ok(RealPlan { plan, infos: Mutex::new(infos) })
            }
        })
    }

    /// `rocfft_plan_get_work_buffer_size` of the real plan.
    pub fn work_bytes(&self) -> usize {
        let mut n = 0;
        if let Some(l) = lib() {
            // SAFETY: this plan.
            zlocm_kernels::device::outside(|| unsafe { (l.plan_get_work_buffer_size)(self.plan, &mut n) });
        }
        n
    }

    /// `rocfft_execute` of the real plan on `stream`, with a work buffer (0: none, which rocFFT allocates when it
    /// needs one) and rocFFT's arrays of callbacks and their data per side (null: none).
    ///
    /// # Safety
    /// The buffers hold the plan's data; the arrays hold an entry per brick (or one) as rocFFT reads them;
    /// `functions` are the callbacks' functions among them.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn execute(
        &self,
        input: &[u64],
        output: &[u64],
        stream: *mut c_void,
        work: u64,
        work_bytes: usize,
        load: [*mut *mut c_void; 2],
        store: [*mut *mut c_void; 2],
        functions: &[u64],
    ) -> Result<(), Status> {
        // The callbacks are the program's device functions, which rocFFT's kernels call through pointers: zlocm's HIP
        // translates those kernels with the program holding them.
        let calling = if functions.is_empty() { None } else { crate::device::calling() };
        if !functions.is_empty() && calling.is_none() {
            zlocm_entry::warn_once("zlocm-fft: callbacks need zlocm's libamdhip64 loaded; the execution fails");
            return Err(rocfft_status_failure);
        }
        struct Clear(Option<unsafe extern "C" fn(*const u64, usize) -> c_int>);
        impl Drop for Clear {
            fn drop(&mut self) {
                if let Some(f) = self.0 {
                    // SAFETY: names no function.
                    unsafe { f(std::ptr::null(), 0) };
                }
            }
        }
        if let Some(f) = calling {
            // SAFETY: the addresses, for the launches below on this thread.
            unsafe { f(functions.as_ptr(), functions.len()) };
        }
        let _clear = Clear(calling);
        let l = lib().ok_or(rocfft_status_failure)?;
        let infos = self.infos.lock().unwrap_or_else(|e| e.into_inner());
        let info = infos[usize::from(work != 0)];
        let mut ins: Vec<*mut c_void> = input.iter().map(|&p| p as *mut c_void).collect();
        let mut outs: Vec<*mut c_void> = output.iter().map(|&p| p as *mut c_void).collect();
        // SAFETY: the caller's buffers and arrays; this plan's info, used under its lock.
        unsafe {
            if work != 0 {
                ok((l.info_set_work_buffer)(info, work as *mut c_void, work_bytes))?;
            }
            ok((l.info_set_stream)(info, stream))?;
            ok((l.info_set_load_callback)(info, load[0], load[1], 0))?;
            ok((l.info_set_store_callback)(info, store[0], store[1], 0))?;
            let out = if outs.is_empty() { std::ptr::null_mut() } else { outs.as_mut_ptr() };
            zlocm_kernels::device::outside(|| ok((l.execute)(self.plan, ins.as_mut_ptr(), out, info)))
        }
    }
}
