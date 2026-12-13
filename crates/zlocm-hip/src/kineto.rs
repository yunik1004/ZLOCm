//! On first PyTorch GPU use, register the optional profiler built against its Kineto C++ ABI.

use crate::profiler_ext::{ApiRecord, hipProfilerDisableExt, hipProfilerEnableExt, hipProfilerGetRecordsExt};
use libloading::os::unix::{Library, RTLD_LAZY, RTLD_LOCAL};
use std::ffi::c_int;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use zlocm_hip_sys::hipError_t;

#[repr(C)]
struct Api {
    enable: unsafe extern "C" fn(*mut u64, u64) -> hipError_t,
    disable: unsafe extern "C" fn(*mut u64) -> hipError_t,
    records: unsafe extern "C" fn(*mut *const *const ApiRecord, *mut usize, *mut usize, *mut usize) -> hipError_t,
}

static API: Api =
    Api { enable: hipProfilerEnableExt, disable: hipProfilerDisableExt, records: hipProfilerGetRecordsExt };

static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
static PLUGIN: OnceLock<Option<Library>> = OnceLock::new();
static REGISTERING: AtomicBool = AtomicBool::new(false);

struct Registering;

impl Drop for Registering {
    fn drop(&mut self) {
        REGISTERING.store(false, Ordering::Release);
    }
}

fn sidecar() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("ZLOCM_KINETO_PLUGIN").filter(|path| !path.is_empty()) {
        return Some(PathBuf::from(path));
    }
    let location = zlocm_entry::own_path()?;
    let library = Path::new(&location).parent()?.join("libzlocm-kineto.so");
    library.is_file().then_some(library)
}

pub(crate) fn register_for(name: &str) {
    if !matches!(
        name,
        "hipGetDeviceCount" | "hipInit" | "hipGetDevicePropertiesR0600" | "hipSetDevice" | "hipGetDevice"
    ) || PLUGIN.get().is_some()
    {
        return;
    }
    let Some(path) = PATH.get_or_init(sidecar) else { return };
    const RTLD_NOLOAD: c_int = 4;
    // SAFETY: checks whether PyTorch's library is already mapped. Do not initialize a consumer from HIP.
    let Ok(_torch) = (unsafe { Library::open(Some("libtorch_cpu.so"), RTLD_LAZY | RTLD_NOLOAD) }) else { return };
    // Kineto initialization may itself call HIP. Neither that call nor another submitter should wait here.
    if REGISTERING.swap(true, Ordering::AcqRel) {
        return;
    }
    let _registering = Registering;
    PLUGIN.get_or_init(|| {
        let result = (|| {
            // SAFETY: the caller selected the plugin path. Its torch dependency is already loaded.
            let library = unsafe { Library::open(Some(path), RTLD_LAZY | RTLD_LOCAL) }.ok()?;
            // SAFETY: the sidecar API is declared in kineto/profiler.cpp and checks the consumer's build ID.
            let register = unsafe {
                library.get::<unsafe extern "C" fn(*const Api) -> c_int>(b"zlocm_register_kineto_profiler\0")
            }
            .ok()?;
            crate::imp::graph_resources::keep_library_loaded().ok()?;
            (unsafe { register(&API) } == 0).then_some(library)
        })();
        if result.is_none() {
            crate::entry::warn_once("the Kineto sidecar could not register with the loaded PyTorch library");
        }
        result
    });
}
