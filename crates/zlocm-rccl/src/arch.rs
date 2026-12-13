//! The AMD architecture of a device, as RCCL reads it: the `gcnArchName` of `hipGetDeviceProperties`
//! (`comm->archName`, `src/init.cc:1999-2020`), asked of the HIP runtime the process has loaded. Without one, the
//! name zlocm's HIP runtime would report: `ZLOCM_ARCH`'s, else gfx950's.

use std::ffi::{CStr, c_int, c_void};
use zlocm_hip_sys::hipDeviceProp_tR0600;

/// The address of the HIP runtime's function `name` (NUL-terminated): in the libamdhip64 the process has loaded,
/// else among the process's global symbols.
fn hip_symbol(name: &[u8]) -> Option<usize> {
    use libloading::os::unix::{Library, RTLD_LAZY};
    const RTLD_NOLOAD: c_int = 4;
    // SAFETY: opens a library the process has loaded (running no initializer), or the process itself; only an
    // address is taken, and neither is closed while it may be called (the handles are leaked).
    unsafe {
        let lib =
            Library::open(Some("libamdhip64.so.7"), RTLD_LAZY | RTLD_NOLOAD).or_else(|_| Ok::<_, ()>(Library::this()));
        let lib = lib.ok()?;
        let f = lib.get::<*mut c_void>(name).ok().map(|f| *f as usize);
        std::mem::forget(lib);
        f.filter(|&f| f != 0)
    }
}

/// The architecture name zlocm's HIP runtime reports without asking it (`ZLOCM_ARCH`, else gfx950).
fn configured() -> String {
    let arch = std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty()).unwrap_or_else(|| "gfx950".into());
    if arch.contains(':') { arch } else { format!("{arch}:sramecc+:xnack-") }
}

/// `device`'s `gcnArchName`.
pub fn of_device(device: c_int) -> String {
    type GetProps = unsafe extern "C" fn(*mut hipDeviceProp_tR0600, c_int) -> u32;
    let Some(f) = hip_symbol(b"hipGetDevicePropertiesR0600\0") else { return configured() };
    // SAFETY: hipGetDevicePropertiesR0600's signature.
    let f = unsafe { std::mem::transmute::<usize, GetProps>(f) };
    // SAFETY: the structure is plain data, zero a valid value of it.
    let mut props: hipDeviceProp_tR0600 = unsafe { std::mem::zeroed() };
    // SAFETY: the runtime fills the structure.
    if unsafe { f(&mut props, device) } != 0 {
        return configured();
    }
    // SAFETY: the name is NUL-terminated within its 256 bytes (the structure was zeroed).
    unsafe { CStr::from_ptr(props.gcnArchName.as_ptr()) }.to_string_lossy().into_owned()
}

/// RCCL's `IsArchMatch` (`src/misc/archinfo.cc:72-75`): the name begins with `target`.
pub fn matches(arch: &str, target: &str) -> bool {
    arch.starts_with(target)
}

/// Whether RCCL has all-reduce kernels with a bias for `arch` (`rcclIsArchSupportedForFunc`).
pub fn bias_supported(arch: &str) -> bool {
    matches(arch, "gfx942") || matches(arch, "gfx950")
}
