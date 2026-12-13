//! The original RCCL host stubs launch their registered AMD kernels through HIP.

use super::{call, result};
use libloading::os::unix::{Library, RTLD_NOW};
use std::ffi::{CStr, c_void};
use std::mem::MaybeUninit;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::AtomicPtr;
use zlocm_hip_sys::{dim3, hipError_t, hipStream_t, hipSuccess};

// Both ncclDevKernelArgsStorage<4096> and ncclSymkDevWorkArgs4K are passed by value.
// Unused packet bytes can be uninitialized.
#[repr(C, align(16))]
struct Packet([MaybeUninit<u8>; 4096]);

type Stub = unsafe extern "C" fn(Packet);

pub(super) fn original() -> Result<&'static Library, &'static str> {
    static LIBRARY: OnceLock<Result<&'static Library, String>> = OnceLock::new();
    LIBRARY
        .get_or_init(|| {
            let own = zlocm_entry::own_path().map(PathBuf::from);
            let path = if let Some(path) = std::env::var_os("ZLOCM_RCCL_ORIGINAL").filter(|p| !p.is_empty()) {
                Some(PathBuf::from(path))
            } else {
                own.as_ref()
                    .map(|path| {
                        let mut backup = path.clone().into_os_string();
                        backup.push(".rocm");
                        PathBuf::from(backup)
                    })
                    .filter(|backup| backup.is_file())
                    .or_else(|| zlocm_entry::rocm_path("ZLOCM_RCCL_ORIGINAL", "librccl.so.1"))
            };
            let path = path.ok_or("original RCCL not found; set ZLOCM_RCCL_ORIGINAL to its library path")?;
            let canonical = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
            if own.and_then(|path| path.canonicalize().ok()).as_ref() == Some(&canonical) {
                return Err(format!("{} is the replacement RCCL library", path.display()));
            }
            let dependencies: &[&str] = if super::use_rocm() {
                &["libamdhip64.so.7", "libhsa-runtime64.so.1", "libamd_smi.so.26"]
            } else {
                &["libamdhip64.so.7"]
            };
            zlocm_entry::open_rocm(&canonical, dependencies)
        })
        .as_ref()
        .copied()
        .map_err(String::as_str)
}

fn resolve(name: &CStr) -> Option<Stub> {
    match original() {
        // SAFETY: the device stub list contains only functions with this packet ABI.
        Ok(library) => match unsafe { library.get::<Stub>(name.to_bytes_with_nul()) } {
            Ok(stub) => Some(*stub),
            Err(err) => {
                zlocm_entry::warn_once(&format!("librccl: {err}"));
                None
            }
        },
        Err(err) => {
            zlocm_entry::warn_once(&format!("librccl: {err}"));
            None
        }
    }
}

fn reject_launch() {
    type Pop = unsafe extern "C" fn(*mut dim3, *mut dim3, *mut usize, *mut hipStream_t) -> hipError_t;
    type Launch = unsafe extern "C" fn(*const c_void, dim3, dim3, *mut *mut c_void, usize, hipStream_t) -> hipError_t;
    const RTLD_NOLOAD: i32 = 4;

    // SAFETY: obtains the HIP library already used by the caller to configure the launch.
    let Ok(hip) = (unsafe { Library::open(Some("libamdhip64.so.7"), RTLD_NOW | RTLD_NOLOAD) }) else { return };
    // SAFETY: these are HIP's compiler launch entry points.
    unsafe {
        let Ok(pop) = hip.get::<Pop>(b"__hipPopCallConfiguration\0") else { return };
        let Ok(launch) = hip.get::<Launch>(b"hipLaunchKernel\0") else { return };
        let mut grid = dim3 { x: 1, y: 1, z: 1 };
        let mut block = grid;
        let mut shared = 0;
        let mut stream = null_mut();
        if pop(&mut grid, &mut block, &mut shared, &mut stream) == hipSuccess {
            // A missing registered kernel reports the failure through HIP's last-error state.
            launch(null(), grid, block, null_mut(), shared, stream);
        }
    }
}

macro_rules! device_stubs {
    ($($function:ident, $token:ident, $export:literal, $data:literal;)*) => {$(
        #[allow(non_upper_case_globals)]
        #[unsafe(export_name = $data)]
        static $token: AtomicPtr<c_void> = AtomicPtr::new($function as *mut c_void);

        #[unsafe(export_name = $export)]
        extern "C" fn $function(packet: Packet) {
            static STUB: OnceLock<Option<Stub>> = OnceLock::new();
            call($export, || {
                let name = CStr::from_bytes_with_nul(concat!($export, "\0").as_bytes()).unwrap();
                let Some(stub) = STUB.get_or_init(|| resolve(name)) else {
                    reject_launch();
                    return result::INVALID_USAGE;
                };
                // SAFETY: the caller supplies the original RCCL packet and HIP launch configuration.
                unsafe { stub(packet) };
                result::SUCCESS
            });
        }
    )*

    #[unsafe(no_mangle)]
    extern "C" fn zlocmRcclResolveLaunchToken(address: *const c_void) -> *const c_void {
        let mut resolved = null();
        call("zlocmRcclResolveLaunchToken", || {
            let name = match address {
                $(pointer if pointer == (&raw const $token).cast() || pointer == $function as *const c_void =>
                    CStr::from_bytes_with_nul(concat!($data, "\0").as_bytes()).unwrap(),)*
                _ => return result::INVALID_ARGUMENT,
            };
            let Ok(library) = original() else { return result::INVALID_USAGE };
            // SAFETY: each named symbol is a static kernel launch token in the pinned RCCL ABI.
            if let Ok(symbol) = unsafe { library.get::<*const c_void>(name.to_bytes_with_nul()) } {
                resolved = *symbol;
                result::SUCCESS
            } else {
                result::INVALID_USAGE
            }
        });
        resolved
    }
    };
}

include!(concat!(env!("OUT_DIR"), "/device_stubs.rs"));
