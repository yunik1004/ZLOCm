//! Memory: device allocations are CUDA device pointers, host allocations CUDA pinned memory. With unified
//! addressing every pointer says where it lives, so each copy is one `cuMemcpy` whatever its `hipMemcpyKind`.

use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uchar, c_uint, c_void};
use zlocm_cuda::CUdeviceptr;
use zlocm_hip_sys::*;

fn dptr<T>(p: *const T) -> CUdeviceptr {
    p as usize as CUdeviceptr
}

/// `CU_MEMHOSTALLOC_PORTABLE | CU_MEMHOSTALLOC_DEVICEMAP`: HIP host memory is visible to every device.
const HOST_ALLOC_DEFAULT: c_uint = 0x1 | 0x2;
/// `hipHostMallocWriteCombined` = `CU_MEMHOSTALLOC_WRITECOMBINED`.
const HOST_ALLOC_WRITE_COMBINED: c_uint = 0x4;

pub unsafe fn hipMalloc(ptr: *mut *mut c_void, size: usize) -> hipError_t {
    if ptr.is_null() {
        return hipErrorInvalidValue;
    }
    if size == 0 {
        unsafe { ptr.write(std::ptr::null_mut()) };
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuMemAlloc_v2)(&mut p, size));
    unsafe { ptr.write(p as usize as *mut c_void) };
    hipSuccess
}

/// Fine-grained memory (hipDeviceMallocFinegrained, the uncached form that includes its bit, signal memory), which
/// the host sees coherently and system-scope atomics work on, is CUDA's managed memory; other flags allocate as
/// hipMalloc does.
pub unsafe fn hipExtMallocWithFlags(ptr: *mut *mut c_void, sizeBytes: usize, flags: c_uint) -> hipError_t {
    let known =
        hipDeviceMallocFinegrained | hipMallocSignalMemory | hipDeviceMallocUncached | hipDeviceMallocContiguous;
    if flags & !known != 0 {
        return hipErrorInvalidValue;
    }
    if flags & (hipDeviceMallocFinegrained | hipMallocSignalMemory) == 0 {
        return unsafe { hipMalloc(ptr, sizeBytes) };
    }
    if ptr.is_null() {
        return hipErrorInvalidValue;
    }
    if sizeBytes == 0 {
        unsafe { ptr.write(std::ptr::null_mut()) };
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    let mut p = 0;
    // CU_MEM_ATTACH_GLOBAL: any stream and the host may reach it.
    cu!((d.cuMemAllocManaged)(&mut p, sizeBytes, 1));
    unsafe { ptr.write(p as usize as *mut c_void) };
    hipSuccess
}

pub unsafe fn hipFree(ptr: *mut c_void) -> hipError_t {
    if ptr.is_null() {
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuMemFree_v2)(dptr(ptr)));
    hipSuccess
}

pub unsafe fn hipMallocAsync(dev_ptr: Option<&mut *mut c_void>, size: usize, stream: hipStream_t) -> hipError_t {
    let Some(dev_ptr) = dev_ptr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuMemAllocAsync)(&mut p, size, stream.cast()));
    *dev_ptr = p as usize as *mut c_void;
    hipSuccess
}

pub unsafe fn hipFreeAsync(dev_ptr: *mut c_void, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemFreeAsync)(dptr(dev_ptr), stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemGetInfo(free: *mut usize, total: *mut usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemGetInfo_v2)(free, total));
    hipSuccess
}

pub unsafe fn hipHostMalloc(ptr: Option<&mut *mut c_void>, size: usize, flags: c_uint) -> hipError_t {
    let Some(ptr) = ptr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemHostAlloc)(ptr, size, HOST_ALLOC_DEFAULT | (flags & HOST_ALLOC_WRITE_COMBINED)));
    hipSuccess
}

pub unsafe fn hipMallocHost(ptr: Option<&mut *mut c_void>, size: usize) -> hipError_t {
    unsafe { hipHostMalloc(ptr, size, 0) }
}

pub unsafe fn hipHostFree(ptr: *mut c_void) -> hipError_t {
    if ptr.is_null() {
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuMemFreeHost)(ptr));
    hipSuccess
}

pub unsafe fn hipFreeHost(ptr: *mut c_void) -> hipError_t {
    unsafe { hipHostFree(ptr) }
}

pub unsafe fn hipHostRegister(hostPtr: *mut c_void, sizeBytes: usize, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    // Portable, mapped, I/O memory and read-only have the same bits in both APIs.
    cu!((d.cuMemHostRegister_v2)(hostPtr, sizeBytes, flags & 0xf));
    hipSuccess
}

pub unsafe fn hipHostUnregister(hostPtr: *mut c_void) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemHostUnregister)(hostPtr));
    hipSuccess
}

pub unsafe fn hipHostGetDevicePointer(
    devPtr: Option<&mut *mut c_void>,
    hstPtr: *mut c_void,
    _flags: c_uint,
) -> hipError_t {
    let Some(devPtr) = devPtr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuMemHostGetDevicePointer_v2)(&mut p, hstPtr, 0));
    *devPtr = p as usize as *mut c_void;
    hipSuccess
}

pub unsafe fn hipPointerGetAttributes(
    attributes: Option<&mut hipPointerAttribute_t>,
    ptr: *const c_void,
) -> hipError_t {
    let Some(attributes) = attributes else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let i = tri!(super::copy::pointer_info(d, dptr(ptr)));
    let mut out = hipPointerAttribute_t::default();
    // Memory CUDA does not know is unregistered host memory, which HIP reports without an error.
    if i.memory_type != 0 {
        out.type_ = match (i.managed, i.memory_type) {
            (1, _) => hipMemoryTypeManaged,
            (_, 1) => hipMemoryTypeHost,
            (_, 2) => hipMemoryTypeDevice,
            _ => hipMemoryTypeUnregistered,
        };
        out.device = i.device;
        out.isManaged = i.managed;
        out.devicePointer = i.device_pointer as usize as *mut c_void;
        out.hostPointer = i.host_pointer as *mut c_void;
    }
    *attributes = out;
    hipSuccess
}

pub unsafe fn hipMemcpy(dst: *mut c_void, src: *const c_void, sizeBytes: usize, _kind: hipMemcpyKind) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy)(dptr(dst), dptr(src), sizeBytes));
    hipSuccess
}

pub unsafe fn hipMemcpyAsync(
    dst: *mut c_void,
    src: *const c_void,
    sizeBytes: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyAsync)(dptr(dst), dptr(src), sizeBytes, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemcpyWithStream(
    dst: *mut c_void,
    src: *const c_void,
    sizeBytes: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyAsync)(dptr(dst), dptr(src), sizeBytes, stream.cast()));
    cu!((d.cuStreamSynchronize)(stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemcpyHtoD(dst: hipDeviceptr_t, src: *const c_void, sizeBytes: usize) -> hipError_t {
    unsafe { hipMemcpy(dst, src, sizeBytes, 0) }
}

pub unsafe fn hipMemcpyDtoH(dst: *mut c_void, src: hipDeviceptr_t, sizeBytes: usize) -> hipError_t {
    unsafe { hipMemcpy(dst, src, sizeBytes, 0) }
}

pub unsafe fn hipMemcpyDtoD(dst: hipDeviceptr_t, src: hipDeviceptr_t, sizeBytes: usize) -> hipError_t {
    unsafe { hipMemcpy(dst, src, sizeBytes, 0) }
}

pub unsafe fn hipMemcpyHtoDAsync(
    dst: hipDeviceptr_t,
    src: *const c_void,
    sizeBytes: usize,
    stream: hipStream_t,
) -> hipError_t {
    unsafe { hipMemcpyAsync(dst, src, sizeBytes, 0, stream) }
}

pub unsafe fn hipMemcpyDtoHAsync(
    dst: *mut c_void,
    src: hipDeviceptr_t,
    sizeBytes: usize,
    stream: hipStream_t,
) -> hipError_t {
    unsafe { hipMemcpyAsync(dst, src, sizeBytes, 0, stream) }
}

pub unsafe fn hipMemcpyDtoDAsync(
    dst: hipDeviceptr_t,
    src: hipDeviceptr_t,
    sizeBytes: usize,
    stream: hipStream_t,
) -> hipError_t {
    unsafe { hipMemcpyAsync(dst, src, sizeBytes, 0, stream) }
}

pub unsafe fn hipMemset(dst: *mut c_void, value: c_int, sizeBytes: usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD8_v2)(dptr(dst), value as u8, sizeBytes));
    hipSuccess
}

pub unsafe fn hipMemsetAsync(dst: *mut c_void, value: c_int, sizeBytes: usize, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD8Async)(dptr(dst), value as u8, sizeBytes, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemsetD8(dest: hipDeviceptr_t, value: c_uchar, count: usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD8_v2)(dptr(dest), value, count));
    hipSuccess
}

pub unsafe fn hipMemsetD8Async(dest: hipDeviceptr_t, value: c_uchar, count: usize, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD8Async)(dptr(dest), value, count, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemsetD32(dest: hipDeviceptr_t, value: c_int, count: usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD32_v2)(dptr(dest), value as c_uint, count));
    hipSuccess
}

pub unsafe fn hipMemsetD32Async(dst: hipDeviceptr_t, value: c_int, count: usize, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD32Async)(dptr(dst), value as c_uint, count, stream.cast()));
    hipSuccess
}
