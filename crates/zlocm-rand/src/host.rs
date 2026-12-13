//! The host generators' side of zlocm-rand: their memory (host memory, which rocRAND's `host_system` allocates with
//! `new`), their launches (rocRAND's host kernels in `host/host.cpp`, by the names of their device kernels), and the
//! HIP runtime calls rocRAND's host system makes (`hipLaunchHostFunc` and the like, `host/hip/hip_runtime_api.h`),
//! made over the CUDA driver.

use crate::gpu::Status;
use std::ffi::{CString, c_char, c_int, c_uint, c_void};
use zlocm_cuda::{CUDA_SUCCESS, CUstream, driver};
use zlocm_rand_sys::rocrand_status::*;

unsafe extern "C" {
    /// `host/host.cpp`.
    fn zlocm_rand_host_launch(
        name: *const c_char,
        use_host_func: c_int,
        stream: CUstream,
        grid_x: c_uint,
        grid_y: c_uint,
        args: *const *const c_void,
    ) -> Status;
    fn posix_memalign(out: *mut *mut c_void, alignment: usize, size: usize) -> c_int;
    fn free(p: *mut c_void);
}

/// `bytes` of host memory (at least one), aligned for any engine, kept until [`free_memory`].
pub fn alloc(bytes: usize) -> Result<u64, Status> {
    let mut p = std::ptr::null_mut();
    // SAFETY: writes the allocation.
    if unsafe { posix_memalign(&mut p, 256, bytes.max(1)) } != 0 {
        return Err(ROCRAND_STATUS_ALLOCATION_FAILED);
    }
    Ok(p as u64)
}

/// Frees what [`alloc`] returned.
pub fn free_memory(p: u64) {
    // SAFETY: `p` is null or came from `alloc`.
    unsafe { free(p as *mut c_void) }
}

/// Runs host kernel `name` (that of the device kernel doing the same) with `args`, its parameters as the device
/// kernel's: on this thread, or with `use_host_func` in a host function enqueued in `stream`. `grid` is the Sobol
/// kernels' grid (the others' is rocRAND's for the type).
///
/// # Safety
/// As the device kernel's launch: `args` are its parameters, the memory they refer to host memory valid for what the
/// kernel does with it (until the host function has run, with `use_host_func`).
pub unsafe fn launch(
    name: &str,
    use_host_func: bool,
    stream: CUstream,
    grid: (u32, u32),
    args: &[*const c_void],
) -> Result<(), Status> {
    let name = CString::new(name).map_err(|_| ROCRAND_STATUS_LAUNCH_FAILURE)?;
    // SAFETY: the caller's; the host kernels copy the parameters before returning.
    let status = unsafe {
        zlocm_rand_host_launch(name.as_ptr(), c_int::from(use_host_func), stream, grid.0, grid.1, args.as_ptr())
    };
    if status == ROCRAND_STATUS_SUCCESS { Ok(()) } else { Err(status) }
}

/// `hipDeviceSynchronize`, which rocRAND's host system calls before it allocates, copies or frees host memory.
pub fn device_synchronize() -> Result<(), Status> {
    let d = driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
    // SAFETY: no arguments.
    if unsafe { (d.cuCtxSynchronize)() } == CUDA_SUCCESS { Ok(()) } else { Err(ROCRAND_STATUS_INTERNAL_ERROR) }
}

/// `hipLaunchHostFunc` for `host/host.cpp` (HIP's `hipError_t`: 0 on success).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocm_rand_launch_host_func(
    stream: CUstream,
    f: Option<unsafe extern "C" fn(*mut c_void)>,
    data: *mut c_void,
) -> c_int {
    let Ok(d) = driver() else { return 999 };
    // SAFETY: the caller's stream and function.
    unsafe { (d.cuLaunchHostFunc)(stream, f, data) as c_int }
}

/// `hipDeviceSynchronize` for `host/host.cpp`.
#[unsafe(no_mangle)]
pub extern "C" fn zlocm_rand_device_synchronize() -> c_int {
    if device_synchronize().is_ok() { 0 } else { 999 }
}

/// `hipStreamGetFlags` for `host/host.cpp`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocm_rand_stream_get_flags(stream: CUstream, flags: *mut c_uint) -> c_int {
    let Ok(d) = driver() else { return 999 };
    // SAFETY: the caller's stream and output.
    unsafe { (d.cuStreamGetFlags)(stream, flags) as c_int }
}
