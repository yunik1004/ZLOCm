//! The HIP runtime the HSA runtime runs on: zlocm's `libamdhip64.so.7`, the one the process has loaded or else
//! loaded here, its functions looked up once.

use std::ffi::{c_char, c_int, c_uint, c_void};
use std::sync::OnceLock;
use zlocm_hip_sys::*;

macro_rules! hip_functions {
    ($($name:ident: fn($($arg:ty),*) -> $ret:ty;)*) => {
        /// The HIP functions the HSA runtime calls.
        #[allow(non_snake_case)]
        pub struct Hip {
            _lib: libloading::Library,
            $(pub $name: unsafe extern "C" fn($($arg),*) -> $ret,)*
        }

        impl Hip {
            fn load(lib: libloading::Library) -> Result<Self, String> {
                // SAFETY: each symbol has the signature HIP's headers declare.
                unsafe {
                    Ok(Self {
                        $($name: *lib
                            .get(concat!(stringify!($name), "\0").as_bytes())
                            .map_err(|e| e.to_string())?,)*
                        _lib: lib,
                    })
                }
            }
        }
    };
}

hip_functions! {
    hipGetDeviceCount: fn(*mut c_int) -> hipError_t;
    hipGetDevice: fn(*mut c_int) -> hipError_t;
    hipSetDevice: fn(c_int) -> hipError_t;
    hipDeviceGetAttribute: fn(*mut c_int, hipDeviceAttribute_t, c_int) -> hipError_t;
    hipGetDevicePropertiesR0600: fn(*mut hipDeviceProp_tR0600, c_int) -> hipError_t;
    hipDeviceGetUuid: fn(*mut hipUUID, c_int) -> hipError_t;
    hipDeviceCanAccessPeer: fn(*mut c_int, c_int, c_int) -> hipError_t;
    hipDeviceEnablePeerAccess: fn(c_int, c_uint) -> hipError_t;
    hipMemGetInfo: fn(*mut usize, *mut usize) -> hipError_t;
    hipMalloc: fn(*mut *mut c_void, usize) -> hipError_t;
    hipExtMallocWithFlags: fn(*mut *mut c_void, usize, c_uint) -> hipError_t;
    hipFree: fn(*mut c_void) -> hipError_t;
    hipHostMalloc: fn(*mut *mut c_void, usize, c_uint) -> hipError_t;
    hipHostFree: fn(*mut c_void) -> hipError_t;
    hipHostRegister: fn(*mut c_void, usize, c_uint) -> hipError_t;
    hipHostUnregister: fn(*mut c_void) -> hipError_t;
    hipHostGetDevicePointer: fn(*mut *mut c_void, *mut c_void, c_uint) -> hipError_t;
    hipPointerGetAttributes: fn(*mut hipPointerAttribute_t, *const c_void) -> hipError_t;
    hipMemGetAddressRange: fn(*mut hipDeviceptr_t, *mut usize, hipDeviceptr_t) -> hipError_t;
    hipMemcpy: fn(*mut c_void, *const c_void, usize, hipMemcpyKind) -> hipError_t;
    hipMemcpyAsync: fn(*mut c_void, *const c_void, usize, hipMemcpyKind, hipStream_t) -> hipError_t;
    hipMemsetD32: fn(hipDeviceptr_t, c_int, usize) -> hipError_t;
    hipMemPrefetchAsync: fn(*const c_void, usize, c_int, hipStream_t) -> hipError_t;
    hipMemAdvise: fn(*const c_void, usize, hipMemoryAdvise, c_int) -> hipError_t;
    hipStreamCreateWithFlags: fn(*mut hipStream_t, c_uint) -> hipError_t;
    hipStreamCreateWithPriority: fn(*mut hipStream_t, c_uint, c_int) -> hipError_t;
    hipDeviceGetStreamPriorityRange: fn(*mut c_int, *mut c_int) -> hipError_t;
    hipStreamDestroy: fn(hipStream_t) -> hipError_t;
    hipStreamSynchronize: fn(hipStream_t) -> hipError_t;
    hipEventCreateWithFlags: fn(*mut hipEvent_t, c_uint) -> hipError_t;
    hipEventElapsedTime: fn(*mut f32, hipEvent_t, hipEvent_t) -> hipError_t;
    hipEventDestroy: fn(hipEvent_t) -> hipError_t;
    hipModuleLoadData: fn(*mut hipModule_t, *const c_void) -> hipError_t;
    hipModuleUnload: fn(hipModule_t) -> hipError_t;
    hipModuleGetFunction: fn(*mut hipFunction_t, hipModule_t, *const c_char) -> hipError_t;
    hipModuleGetGlobal: fn(*mut hipDeviceptr_t, *mut usize, hipModule_t, *const c_char) -> hipError_t;
    hipExtModuleLaunchKernel: fn(hipFunction_t, u32, u32, u32, u32, u32, u32, usize, hipStream_t,
        *mut *mut c_void, *mut *mut c_void, hipEvent_t, hipEvent_t, u32) -> hipError_t;
    hipIpcGetMemHandle: fn(*mut hipIpcMemHandle_t, *mut c_void) -> hipError_t;
    hipIpcOpenMemHandle: fn(*mut *mut c_void, hipIpcMemHandle_t, c_uint) -> hipError_t;
    hipIpcCloseMemHandle: fn(*mut c_void) -> hipError_t;
    hipMemAddressReserve: fn(*mut *mut c_void, usize, usize, *mut c_void, u64) -> hipError_t;
    hipMemAddressFree: fn(*mut c_void, usize) -> hipError_t;
    hipMemCreate: fn(*mut hipMemGenericAllocationHandle_t, usize, *const hipMemAllocationProp, u64) -> hipError_t;
    hipMemRelease: fn(hipMemGenericAllocationHandle_t) -> hipError_t;
    hipMemMap: fn(*mut c_void, usize, usize, hipMemGenericAllocationHandle_t, u64) -> hipError_t;
    hipMemUnmap: fn(*mut c_void, usize) -> hipError_t;
    hipMemSetAccess: fn(*mut c_void, usize, *const hipMemAccessDesc, usize) -> hipError_t;
    hipMemGetAccess: fn(*mut u64, *const hipMemLocation, *mut c_void) -> hipError_t;
    hipMemGetAllocationGranularity: fn(*mut usize, *const hipMemAllocationProp, hipMemAllocationGranularity_flags)
        -> hipError_t;
    hipMemExportToShareableHandle: fn(*mut c_void, hipMemGenericAllocationHandle_t, hipMemAllocationHandleType, u64)
        -> hipError_t;
    hipMemImportFromShareableHandle: fn(*mut hipMemGenericAllocationHandle_t, *mut c_void,
        hipMemAllocationHandleType) -> hipError_t;
    hipMemRetainAllocationHandle: fn(*mut hipMemGenericAllocationHandle_t, *mut c_void) -> hipError_t;
}

const RTLD_NOW: c_int = 2;
const RTLD_NOLOAD: c_int = 4;

/// The HIP runtime: the `libamdhip64.so.7` already loaded, else the program's own (HIP linked in), else the one the
/// loader finds (ROCm's directory last).
/// `Err` says why there is none.
pub fn hip() -> Result<&'static Hip, &'static str> {
    static HIP: OnceLock<Result<Hip, String>> = OnceLock::new();
    HIP.get_or_init(|| {
        use libloading::os::unix::Library;
        // SAFETY: loading the HIP runtime runs its initializers, which is what using it means.
        let lib = unsafe {
            Library::open(Some("libamdhip64.so.7"), RTLD_NOW | RTLD_NOLOAD)
                .or_else(|e| {
                    // A program with HIP linked in (as zlocm's tests link zlocm-hip) has its functions itself.
                    let this = Library::this();
                    if this.get::<unsafe extern "C" fn()>(b"hipGetDeviceCount\0").is_ok() { Ok(this) } else { Err(e) }
                })
                .or_else(|_| Library::open(Some("libamdhip64.so.7"), RTLD_NOW))
                .or_else(|_| Library::open(Some("/opt/rocm/lib/libamdhip64.so.7"), RTLD_NOW))
        }
        .map_err(|e| format!("libamdhip64.so.7: {e}"))?;
        Hip::load(lib.into())
    })
    .as_ref()
    .map_err(|e| e.as_str())
}

/// Whether the process has loaded the HIP runtime: the HIP runtime initializes the HSA runtime it runs on, so
/// with it loaded the HSA runtime counts as initialized (see `runtime::initialized`).
pub fn loaded() -> bool {
    use libloading::os::unix::Library;
    // SAFETY: with RTLD_NOLOAD nothing is loaded; the handle only refers to a library already there.
    unsafe { Library::open(Some("libamdhip64.so.7"), RTLD_NOW | RTLD_NOLOAD) }.is_ok()
}

/// Runs `f` with `device` the calling thread's current HIP device, restoring the one it had.
pub fn on_device<R>(device: c_int, f: impl FnOnce(&'static Hip) -> R) -> Result<R, hipError_t> {
    let hip = hip().map_err(|_| hipErrorNoDevice)?;
    let mut previous = 0;
    // SAFETY: plain HIP calls with valid out-pointers.
    unsafe {
        check((hip.hipGetDevice)(&mut previous))?;
        if previous != device {
            check((hip.hipSetDevice)(device))?;
        }
    }
    let r = f(hip);
    if previous != device {
        // SAFETY: as above.
        unsafe { (hip.hipSetDevice)(previous) };
    }
    Ok(r)
}

/// `Ok` for `hipSuccess`.
pub fn check(e: hipError_t) -> Result<(), hipError_t> {
    if e == hipSuccess { Ok(()) } else { Err(e) }
}
