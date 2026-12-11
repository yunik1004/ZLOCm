//! Virtual memory management, stream-ordered memory pools and IPC. Handles, attribute numbers, location and
//! handle types are CUDA's; `hipMemAllocationProp` has 4 bytes of allocation flags where CUDA has 8, so it is
//! copied field by field.

use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uint, c_ulonglong, c_void};
use zlocm_cuda::{IpcHandle, MemAccessDesc, MemAllocationProp, MemLocation, MemPoolProps};
use zlocm_hip_sys::*;

fn dptr<T>(p: *const T) -> zlocm_cuda::CUdeviceptr {
    p as usize as zlocm_cuda::CUdeviceptr
}

fn location(l: hipMemLocation) -> MemLocation {
    MemLocation { kind: l.type_ as c_int, id: l.id }
}

fn prop(p: &hipMemAllocationProp) -> MemAllocationProp {
    MemAllocationProp {
        kind: p.type_ as c_int,
        // SAFETY: both union members are the same enum.
        requested_handle_types: unsafe { p.__bindgen_anon_1.requestedHandleTypes } as c_int,
        location: location(p.location),
        win32_handle_meta_data: p.win32HandleMetaData,
        compression_type: p.allocFlags.compressionType,
        gpu_direct_rdma_capable: p.allocFlags.gpuDirectRDMACapable,
        usage: p.allocFlags.usage,
        reserved: [0; 4],
    }
}

fn hip_prop(p: &MemAllocationProp) -> hipMemAllocationProp {
    hipMemAllocationProp {
        type_: p.kind as hipMemAllocationType,
        __bindgen_anon_1: hipMemAllocationProp__bindgen_ty_1 {
            requestedHandleTypes: p.requested_handle_types as hipMemAllocationHandleType,
        },
        location: hipMemLocation { type_: p.location.kind as hipMemLocationType, id: p.location.id },
        win32HandleMetaData: p.win32_handle_meta_data,
        allocFlags: hipMemAllocationProp__bindgen_ty_2 {
            compressionType: p.compression_type,
            gpuDirectRDMACapable: p.gpu_direct_rdma_capable,
            usage: p.usage,
        },
    }
}

/// CUDA access descriptors for HIP ones (the same layout, but kept separate from the generated type).
fn access(desc: *const hipMemAccessDesc, count: usize) -> Result<Vec<MemAccessDesc>, hipError_t> {
    if desc.is_null() && count > 0 {
        return Err(hipErrorInvalidValue);
    }
    Ok((0..count)
        .map(|k| {
            let a = unsafe { *desc.add(k) };
            MemAccessDesc { location: location(a.location), flags: a.flags as c_int }
        })
        .collect())
}

pub unsafe fn hipMemCreate(
    handle: *mut hipMemGenericAllocationHandle_t,
    size: usize,
    p: *const hipMemAllocationProp,
    flags: c_ulonglong,
) -> hipError_t {
    let Some(p) = (unsafe { p.as_ref() }) else { return hipErrorInvalidValue };
    if handle.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut h = 0u64;
    cu!((d.cuMemCreate)(&mut h, size, &prop(p), flags));
    unsafe { handle.write(h as usize as hipMemGenericAllocationHandle_t) };
    hipSuccess
}

pub unsafe fn hipMemRelease(handle: hipMemGenericAllocationHandle_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemRelease)(handle as usize as u64));
    hipSuccess
}

pub unsafe fn hipMemAddressReserve(
    ptr: *mut *mut c_void,
    size: usize,
    alignment: usize,
    addr: *mut c_void,
    flags: c_ulonglong,
) -> hipError_t {
    if ptr.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuMemAddressReserve)(&mut p, size, alignment, dptr(addr), flags));
    unsafe { ptr.write(p as usize as *mut c_void) };
    hipSuccess
}

pub unsafe fn hipMemAddressFree(devPtr: *mut c_void, size: usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemAddressFree)(dptr(devPtr), size));
    hipSuccess
}

pub unsafe fn hipMemMap(
    ptr: *mut c_void,
    size: usize,
    offset: usize,
    handle: hipMemGenericAllocationHandle_t,
    flags: c_ulonglong,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemMap)(dptr(ptr), size, offset, handle as usize as u64, flags));
    hipSuccess
}

pub unsafe fn hipMemUnmap(ptr: *mut c_void, size: usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemUnmap)(dptr(ptr), size));
    hipSuccess
}

pub unsafe fn hipMemSetAccess(
    ptr: *mut c_void,
    size: usize,
    desc: *const hipMemAccessDesc,
    count: usize,
) -> hipError_t {
    let a = tri!(access(desc, count));
    let d = tri!(ctx::bind());
    cu!((d.cuMemSetAccess)(dptr(ptr), size, a.as_ptr(), a.len()));
    hipSuccess
}

pub unsafe fn hipMemGetAccess(flags: *mut c_ulonglong, loc: *const hipMemLocation, ptr: *mut c_void) -> hipError_t {
    let Some(l) = (unsafe { loc.as_ref() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemGetAccess)(flags.cast(), &location(*l), dptr(ptr)));
    hipSuccess
}

pub unsafe fn hipMemGetAllocationGranularity(
    granularity: *mut usize,
    p: *const hipMemAllocationProp,
    option: hipMemAllocationGranularity_flags,
) -> hipError_t {
    let Some(p) = (unsafe { p.as_ref() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemGetAllocationGranularity)(granularity, &prop(p), option as c_int));
    hipSuccess
}

pub unsafe fn hipMemGetAllocationPropertiesFromHandle(
    p: *mut hipMemAllocationProp,
    handle: hipMemGenericAllocationHandle_t,
) -> hipError_t {
    if p.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    // SAFETY: CUDA fills the whole struct; zero is a valid value of every field.
    let mut c: MemAllocationProp = unsafe { std::mem::zeroed() };
    cu!((d.cuMemGetAllocationPropertiesFromHandle)(&mut c, handle as usize as u64));
    unsafe { p.write(hip_prop(&c)) };
    hipSuccess
}

pub unsafe fn hipMemExportToShareableHandle(
    shareableHandle: *mut c_void,
    handle: hipMemGenericAllocationHandle_t,
    handleType: hipMemAllocationHandleType,
    flags: c_ulonglong,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemExportToShareableHandle)(shareableHandle, handle as usize as u64, handleType as c_int, flags));
    hipSuccess
}

pub unsafe fn hipMemImportFromShareableHandle(
    handle: *mut hipMemGenericAllocationHandle_t,
    osHandle: *mut c_void,
    shHandleType: hipMemAllocationHandleType,
) -> hipError_t {
    if handle.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut h = 0u64;
    cu!((d.cuMemImportFromShareableHandle)(&mut h, osHandle, shHandleType as c_int));
    unsafe { handle.write(h as usize as hipMemGenericAllocationHandle_t) };
    hipSuccess
}

pub unsafe fn hipMemRetainAllocationHandle(
    handle: *mut hipMemGenericAllocationHandle_t,
    addr: *mut c_void,
) -> hipError_t {
    if handle.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut h = 0u64;
    cu!((d.cuMemRetainAllocationHandle)(&mut h, addr));
    unsafe { handle.write(h as usize as hipMemGenericAllocationHandle_t) };
    hipSuccess
}

pub unsafe fn hipMemGetHandleForAddressRange(
    handle: *mut c_void,
    p: hipDeviceptr_t,
    size: usize,
    handleType: hipMemRangeHandleType,
    flags: c_ulonglong,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemGetHandleForAddressRange)(handle, dptr(p), size, handleType as c_int, flags));
    hipSuccess
}

pub unsafe fn hipMemPoolCreate(mem_pool: *mut hipMemPool_t, pool_props: *const hipMemPoolProps) -> hipError_t {
    let Some(p) = (unsafe { pool_props.as_ref() }) else { return hipErrorInvalidValue };
    if mem_pool.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let c = MemPoolProps {
        alloc_type: p.allocType as c_int,
        handle_types: p.handleTypes as c_int,
        location: location(p.location),
        win32_security_attributes: p.win32SecurityAttributes,
        max_size: p.maxSize,
        usage: 0,
        reserved: [0; 54],
    };
    cu!((d.cuMemPoolCreate)(mem_pool.cast(), &c));
    hipSuccess
}

pub unsafe fn hipMemPoolDestroy(mem_pool: hipMemPool_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemPoolDestroy)(mem_pool.cast()));
    hipSuccess
}

pub unsafe fn hipMemPoolSetAttribute(mem_pool: hipMemPool_t, attr: hipMemPoolAttr, value: *mut c_void) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemPoolSetAttribute)(mem_pool.cast(), attr as c_int, value));
    hipSuccess
}

pub unsafe fn hipMemPoolGetAttribute(mem_pool: hipMemPool_t, attr: hipMemPoolAttr, value: *mut c_void) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemPoolGetAttribute)(mem_pool.cast(), attr as c_int, value));
    hipSuccess
}

pub unsafe fn hipMemPoolSetAccess(
    mem_pool: hipMemPool_t,
    desc_list: *const hipMemAccessDesc,
    count: usize,
) -> hipError_t {
    let a = tri!(access(desc_list, count));
    let d = tri!(ctx::bind());
    cu!((d.cuMemPoolSetAccess)(mem_pool.cast(), a.as_ptr(), a.len()));
    hipSuccess
}

pub unsafe fn hipMemPoolGetAccess(
    flags: *mut hipMemAccessFlags,
    mem_pool: hipMemPool_t,
    loc: *mut hipMemLocation,
) -> hipError_t {
    let Some(l) = (unsafe { loc.as_ref() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut c = location(*l);
    cu!((d.cuMemPoolGetAccess)(flags.cast(), mem_pool.cast(), &mut c));
    hipSuccess
}

pub unsafe fn hipMemPoolTrimTo(mem_pool: hipMemPool_t, min_bytes_to_hold: usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemPoolTrimTo)(mem_pool.cast(), min_bytes_to_hold));
    hipSuccess
}

pub unsafe fn hipMemPoolExportToShareableHandle(
    shared_handle: *mut c_void,
    mem_pool: hipMemPool_t,
    handle_type: hipMemAllocationHandleType,
    flags: c_uint,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemPoolExportToShareableHandle)(shared_handle, mem_pool.cast(), handle_type as c_int, flags as u64));
    hipSuccess
}

pub unsafe fn hipMemPoolImportFromShareableHandle(
    mem_pool: *mut hipMemPool_t,
    shared_handle: *mut c_void,
    handle_type: hipMemAllocationHandleType,
    flags: c_uint,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemPoolImportFromShareableHandle)(mem_pool.cast(), shared_handle, handle_type as c_int, flags as u64));
    hipSuccess
}

pub unsafe fn hipMemPoolExportPointer(export_data: *mut hipMemPoolPtrExportData, dev_ptr: *mut c_void) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemPoolExportPointer)(export_data.cast(), dptr(dev_ptr)));
    hipSuccess
}

pub unsafe fn hipMemPoolImportPointer(
    dev_ptr: *mut *mut c_void,
    mem_pool: hipMemPool_t,
    export_data: *mut hipMemPoolPtrExportData,
) -> hipError_t {
    if dev_ptr.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuMemPoolImportPointer)(&mut p, mem_pool.cast(), export_data.cast()));
    unsafe { dev_ptr.write(p as usize as *mut c_void) };
    hipSuccess
}

pub unsafe fn hipMallocFromPoolAsync(
    dev_ptr: *mut *mut c_void,
    size: usize,
    mem_pool: hipMemPool_t,
    stream: hipStream_t,
) -> hipError_t {
    if dev_ptr.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuMemAllocFromPoolAsync)(&mut p, size, mem_pool.cast(), stream.cast()));
    unsafe { dev_ptr.write(p as usize as *mut c_void) };
    hipSuccess
}

pub unsafe fn hipDeviceGetDefaultMemPool(mem_pool: *mut hipMemPool_t, device: c_int) -> hipError_t {
    tri!(ctx::check_device(device));
    let d = tri!(ctx::bind());
    cu!((d.cuDeviceGetDefaultMemPool)(mem_pool.cast(), device));
    hipSuccess
}

pub unsafe fn hipDeviceGetMemPool(mem_pool: *mut hipMemPool_t, device: c_int) -> hipError_t {
    tri!(ctx::check_device(device));
    let d = tri!(ctx::bind());
    cu!((d.cuDeviceGetMemPool)(mem_pool.cast(), device));
    hipSuccess
}

pub unsafe fn hipDeviceSetMemPool(device: c_int, mem_pool: hipMemPool_t) -> hipError_t {
    tri!(ctx::check_device(device));
    let d = tri!(ctx::bind());
    cu!((d.cuDeviceSetMemPool)(device, mem_pool.cast()));
    hipSuccess
}

pub unsafe fn hipIpcGetMemHandle(handle: *mut hipIpcMemHandle_t, devPtr: *mut c_void) -> hipError_t {
    if handle.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuIpcGetMemHandle)(handle.cast(), dptr(devPtr)));
    hipSuccess
}

pub unsafe fn hipIpcOpenMemHandle(devPtr: *mut *mut c_void, handle: hipIpcMemHandle_t, flags: c_uint) -> hipError_t {
    if devPtr.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    // SAFETY: both are 64 opaque bytes.
    let h: IpcHandle = unsafe { std::mem::transmute(handle) };
    let mut p = 0;
    // hipIpcMemLazyEnablePeerAccess is CU_IPC_MEM_LAZY_ENABLE_PEER_ACCESS.
    cu!((d.cuIpcOpenMemHandle_v2)(&mut p, h, flags.max(1)));
    unsafe { devPtr.write(p as usize as *mut c_void) };
    hipSuccess
}

pub unsafe fn hipIpcCloseMemHandle(devPtr: *mut c_void) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuIpcCloseMemHandle)(dptr(devPtr)));
    hipSuccess
}

pub unsafe fn hipIpcGetEventHandle(handle: *mut hipIpcEventHandle_t, event: hipEvent_t) -> hipError_t {
    if handle.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuIpcGetEventHandle)(handle.cast(), event.cast()));
    hipSuccess
}

pub unsafe fn hipIpcOpenEventHandle(event: *mut hipEvent_t, handle: hipIpcEventHandle_t) -> hipError_t {
    if event.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    // SAFETY: both are 64 opaque bytes.
    let h: IpcHandle = unsafe { std::mem::transmute(handle) };
    cu!((d.cuIpcOpenEventHandle)(event.cast(), h));
    hipSuccess
}
