//! The CUDA driver calls zlocm-rand makes (through zlocm-cuda's table) and its kernels (`cu/rand.cu`), each failure
//! as the rocRAND status rocRAND answers it with: allocations `ROCRAND_STATUS_ALLOCATION_FAILED`, launches
//! `ROCRAND_STATUS_LAUNCH_FAILURE`, the rest `ROCRAND_STATUS_INTERNAL_ERROR`.

use std::ffi::c_void;
use zlocm_cuda::{CUDA_SUCCESS, CUdeviceptr, CUresult, CUstream, driver};
use zlocm_kernels::{Kernels, Shape};
use zlocm_rand_sys::rocrand_status::*;

pub type Status = zlocm_rand_sys::rocrand_status::Type;

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/rand.fatbin")));

fn check(r: CUresult, status: Status) -> Result<(), Status> {
    if r == CUDA_SUCCESS { Ok(()) } else { Err(status) }
}

/// Makes a context current when none is: device 0's primary one, as HIP's runtime does on first use.
pub fn ensure_context() -> Result<(), Status> {
    let d = driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: writes the current context.
    if unsafe { (d.cuCtxGetCurrent)(&mut ctx) } == CUDA_SUCCESS && !ctx.is_null() {
        return Ok(());
    }
    // SAFETY: initializes the driver and makes device 0's primary context current.
    unsafe {
        check((d.cuInit)(0), ROCRAND_STATUS_INTERNAL_ERROR)?;
        check((d.cuDevicePrimaryCtxRetain)(&mut ctx, 0), ROCRAND_STATUS_INTERNAL_ERROR)?;
        check((d.cuCtxSetCurrent)(ctx), ROCRAND_STATUS_INTERNAL_ERROR)
    }
}

/// `bytes` of device memory (at least one), kept until [`free`].
pub fn alloc(bytes: usize) -> Result<CUdeviceptr, Status> {
    let d = driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
    let mut p = 0;
    // SAFETY: writes the allocation.
    check(unsafe { (d.cuMemAlloc_v2)(&mut p, bytes.max(1)) }, ROCRAND_STATUS_ALLOCATION_FAILED)?;
    Ok(p)
}

/// Frees what [`alloc`] returned, once the device's work is done (as `cuMemFree` waits).
pub fn free(p: CUdeviceptr) -> Result<(), Status> {
    if p == 0 {
        return Ok(());
    }
    let d = driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
    // SAFETY: `p` came from `alloc`.
    check(unsafe { (d.cuMemFree_v2)(p) }, ROCRAND_STATUS_INTERNAL_ERROR)
}

/// Device memory of `bytes` (at least one) in stream order, 256-byte aligned, until [`Scratch`] drops.
pub struct Scratch {
    pub ptr: CUdeviceptr,
    stream: CUstream,
}

impl Scratch {
    pub fn new(bytes: usize, stream: CUstream) -> Result<Self, Status> {
        let d = driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
        let mut ptr = 0;
        // SAFETY: writes the allocation, made in `stream`'s order.
        check(unsafe { (d.cuMemAllocAsync)(&mut ptr, bytes.max(1), stream) }, ROCRAND_STATUS_ALLOCATION_FAILED)?;
        Ok(Self { ptr, stream })
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Ok(d) = driver() {
            // SAFETY: frees the allocation after the work enqueued on its stream so far.
            unsafe { (d.cuMemFreeAsync)(self.ptr, self.stream) };
        }
    }
}

/// Copies `src` to device memory `dst` in `stream`'s order; `src` may be dropped when this returns (pageable
/// memory is staged before the call returns).
pub fn upload<T: Copy>(dst: CUdeviceptr, src: &[T], stream: CUstream) -> Result<(), Status> {
    if src.is_empty() {
        return Ok(());
    }
    let d = driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
    // SAFETY: `src` is valid for its size; `dst` is the caller's device memory of at least that size.
    check(
        unsafe { (d.cuMemcpyHtoDAsync_v2)(dst, src.as_ptr().cast(), size_of_val(src), stream) },
        ROCRAND_STATUS_INTERNAL_ERROR,
    )
}

/// Copies `bytes` from device memory `src` to host memory `dst` once `stream`'s work is done, and waits for it.
///
/// # Safety
/// `dst` is host memory writable for `bytes`.
pub unsafe fn download(dst: *mut c_void, src: CUdeviceptr, bytes: usize, stream: CUstream) -> Result<(), Status> {
    let d = driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
    // SAFETY: the caller's.
    unsafe {
        check((d.cuMemcpyDtoHAsync_v2)(dst, src, bytes, stream), ROCRAND_STATUS_INTERNAL_ERROR)?;
        check((d.cuStreamSynchronize)(stream), ROCRAND_STATUS_INTERNAL_ERROR)
    }
}

/// Copies a value from device memory, waiting for the context's work.
pub fn read<T: Copy + Default>(src: CUdeviceptr) -> Result<T, Status> {
    let d = driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
    let mut v = T::default();
    // SAFETY: `v` is writable for its size; `src` holds a `T`.
    check(
        unsafe { (d.cuMemcpy)(&mut v as *mut T as CUdeviceptr, src, size_of::<T>()) },
        ROCRAND_STATUS_INTERNAL_ERROR,
    )?;
    Ok(v)
}

/// Copies a value to device memory, synchronously.
pub fn write<T: Copy>(dst: CUdeviceptr, v: &T) -> Result<(), Status> {
    let d = driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
    // SAFETY: `v` is readable for its size; `dst` has room for a `T`.
    check(unsafe { (d.cuMemcpy)(dst, v as *const T as CUdeviceptr, size_of::<T>()) }, ROCRAND_STATUS_INTERNAL_ERROR)
}

/// Launches kernel `name` of `cu/rand.cu` on `grid` blocks of 256 threads.
///
/// # Safety
/// `args` are the kernel's parameters, in order, each of its type; the memory they refer to is valid for what the
/// kernel does with it.
pub unsafe fn launch(name: &str, grid: u32, stream: CUstream, args: &[*const c_void]) -> Result<(), Status> {
    // SAFETY: the caller's.
    unsafe { launch_grid(name, (grid, 1), 256, stream, args) }
}

/// Launches kernel `name` of `cu/rand.cu` on a grid of `grid` blocks (x and y) of `threads` threads.
///
/// # Safety
/// As [`launch`]'s.
pub unsafe fn launch_grid(
    name: &str,
    grid: (u32, u32),
    threads: u32,
    stream: CUstream,
    args: &[*const c_void],
) -> Result<(), Status> {
    let shape = Shape { grid: (grid.0.max(1), grid.1.max(1), 1), block: (threads, 1, 1), shared: 0 };
    // SAFETY: the caller's.
    unsafe { KERNELS.launch(name, shape, stream, args) }.map_err(|_| ROCRAND_STATUS_LAUNCH_FAILURE)
}
