//! Kernels of zlocm's own libraries that call a device function of the program's code (rocFFT's and hipFFT's load
//! and store callbacks): `zlocmLaunchWithFunction`, which those libraries get from `hipGetProcAddress`, as no HIP
//! export may be added. The function's address is in a program's image on the current device; the caller's code
//! object is translated with that image (`Program::with_code`), so its calls through the function's address go to
//! the function's translation, with the calling convention every call has, and it runs on the program's memory.

use crate::kernel::{self, Args, Program};
use std::ffi::{c_char, c_void};
use zlocm_hip_sys::*;

/// The name `hipGetProcAddress` gives `launch_with_function` under.
pub const NAME: &str = "zlocmLaunchWithFunction";

/// What `launch_with_function` launches.
#[repr(C)]
pub struct Request {
    /// The code object (or offload bundle) holding the kernel, for the architectures zlocm runs as.
    pub code: *const u8,
    pub code_bytes: usize,
    /// The kernel's name, NUL-terminated.
    pub kernel: *const c_char,
    /// The device function the kernel calls: an address in a program's image on the current device.
    pub function: u64,
    /// The kernel's explicit arguments, laid out as its kernarg segment has them.
    pub args: *const u8,
    pub args_bytes: usize,
    pub grid: u32,
    pub block: u32,
    pub stream: hipStream_t,
}

/// Launches `request`'s kernel, translated with the program holding its function, on its stream.
/// `hipErrorInvalidDeviceFunction` when no program's image on the current device has a function at that address.
///
/// # Safety
/// `request` points at a `Request` whose pointers are valid for their sizes; the arguments are what the kernel
/// takes.
pub unsafe extern "C" fn launch_with_function(request: *const Request) -> hipError_t {
    crate::entry::call(NAME, || {
        // SAFETY: the caller's.
        let Some(r) = (unsafe { request.as_ref() }) else { return hipErrorInvalidValue };
        if r.code.is_null() || r.kernel.is_null() || r.args.is_null() {
            return hipErrorInvalidValue;
        }
        // SAFETY: the caller's.
        let (code, args) = unsafe {
            (std::slice::from_raw_parts(r.code, r.code_bytes), std::slice::from_raw_parts(r.args, r.args_bytes))
        };
        let Ok(name) = kernel::c_name(r.kernel) else { return hipErrorInvalidValue };
        match run(code, &name, r.function, args, r.grid, r.block, r.stream) {
            Ok(()) => hipSuccess,
            Err(e) => e,
        }
    })
}

fn run(
    code: &[u8],
    name: &str,
    function: u64,
    args: &[u8],
    grid: u32,
    block: u32,
    stream: hipStream_t,
) -> Result<(), hipError_t> {
    let (program, offset) = Program::containing(function).ok_or(hipErrorInvalidDeviceFunction)?;
    if !program.has_function(offset) {
        return Err(hipErrorInvalidDeviceFunction);
    }
    let derived = program.with_code(code, offset)?;
    let loaded = derived.load(name)?;
    let mut arg = args.as_ptr() as *mut c_void;
    let dims = |n: u32| dim3 { x: n, y: 1, z: 1 };
    let args = Args::Pointers(&mut arg);
    let r = kernel::launch(&loaded, dims(grid), dims(block), 0, stream.cast(), args);
    if r == hipSuccess { Ok(()) } else { Err(r) }
}
