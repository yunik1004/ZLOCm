//! Virtual memory management, stream-ordered memory pools and IPC. Handles, attribute numbers, location and
//! handle types are CUDA's; `hipMemAllocationProp` has 4 bytes of allocation flags where CUDA has 8, so it is
//! copied field by field.

use super::conv::{dptr, hip_ptr, location};
use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uint, c_ulonglong, c_void};
use std::sync::OnceLock;
use zlocm_cuda::{IpcHandle, MemAccessDesc, MemAllocationProp, MemPoolProps};
use zlocm_hip_sys::*;

fn prop(p: &hipMemAllocationProp) -> MemAllocationProp {
    MemAllocationProp {
        kind: allocation_kind(p) as c_int,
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

fn allocation_kind(p: &hipMemAllocationProp) -> hipMemAllocationType {
    static ROCM_RCCL: OnceLock<bool> = OnceLock::new();
    let rocm_rccl = || std::env::var("ZLOCM_RCCL_BACKEND").is_ok_and(|backend| backend == "rocm");
    // RCCL uses pinned VMM when the HIP build lacks its uncached allocation extension.
    // Use CUDA's pinned VMM for that device allocation and preserve its sharing and RDMA flags.
    if p.type_ == hipMemAllocationTypeUncached
        && p.location.type_ == hipMemLocationTypeDevice
        && *ROCM_RCCL.get_or_init(rocm_rccl)
    {
        hipMemAllocationTypePinned
    } else {
        p.type_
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
    handle: Option<&mut hipMemGenericAllocationHandle_t>,
    size: usize,
    p: Option<&hipMemAllocationProp>,
    flags: c_ulonglong,
) -> hipError_t {
    let Some(handle) = handle else { return hipErrorInvalidValue };
    let Some(p) = p else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut h = 0u64;
    cu!((d.cuMemCreate)(&mut h, size, &prop(p), flags));
    *handle = h as usize as hipMemGenericAllocationHandle_t;
    hipSuccess
}

pub unsafe fn hipMemRelease(handle: hipMemGenericAllocationHandle_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemRelease)(handle as usize as u64));
    hipSuccess
}

pub unsafe fn hipMemAddressReserve(
    ptr: Option<&mut *mut c_void>,
    size: usize,
    alignment: usize,
    addr: *mut c_void,
    flags: c_ulonglong,
) -> hipError_t {
    let Some(ptr) = ptr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuMemAddressReserve)(&mut p, size, alignment, dptr(addr), flags));
    *ptr = hip_ptr(p);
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

pub unsafe fn hipMemGetAccess(flags: *mut c_ulonglong, loc: Option<&hipMemLocation>, ptr: *mut c_void) -> hipError_t {
    let Some(l) = loc else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemGetAccess)(flags.cast(), &location(*l), dptr(ptr)));
    hipSuccess
}

pub unsafe fn hipMemGetAllocationGranularity(
    granularity: *mut usize,
    p: Option<&hipMemAllocationProp>,
    option: hipMemAllocationGranularity_flags,
) -> hipError_t {
    let Some(p) = p else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemGetAllocationGranularity)(granularity, &prop(p), option as c_int));
    hipSuccess
}

pub unsafe fn hipMemGetAllocationPropertiesFromHandle(
    p: Option<&mut hipMemAllocationProp>,
    handle: hipMemGenericAllocationHandle_t,
) -> hipError_t {
    let Some(p) = p else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // SAFETY: CUDA fills the whole struct; zero is a valid value of every field.
    let mut c: MemAllocationProp = unsafe { std::mem::zeroed() };
    cu!((d.cuMemGetAllocationPropertiesFromHandle)(&mut c, handle as usize as u64));
    *p = hip_prop(&c);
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
    handle: Option<&mut hipMemGenericAllocationHandle_t>,
    osHandle: *mut c_void,
    shHandleType: hipMemAllocationHandleType,
) -> hipError_t {
    let Some(handle) = handle else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut h = 0u64;
    cu!((d.cuMemImportFromShareableHandle)(&mut h, osHandle, shHandleType as c_int));
    *handle = h as usize as hipMemGenericAllocationHandle_t;
    hipSuccess
}

pub unsafe fn hipMemRetainAllocationHandle(
    handle: Option<&mut hipMemGenericAllocationHandle_t>,
    addr: *mut c_void,
) -> hipError_t {
    let Some(handle) = handle else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut h = 0u64;
    cu!((d.cuMemRetainAllocationHandle)(&mut h, addr));
    *handle = h as usize as hipMemGenericAllocationHandle_t;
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

pub unsafe fn hipMemPoolCreate(
    mem_pool: Option<&mut hipMemPool_t>,
    pool_props: Option<&hipMemPoolProps>,
) -> hipError_t {
    let Some(mem_pool) = mem_pool else { return hipErrorInvalidValue };
    let Some(p) = pool_props else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // As CLR's: pinned memory of a device, outside a capture CLR refuses it in.
    if p.allocType != hipMemAllocationTypePinned
        || p.location.type_ != hipMemLocationTypeDevice
        || !(0..ctx::device_count()).contains(&p.location.id)
    {
        return hipErrorInvalidValue;
    }
    tri!(super::capture::refused());
    let c = MemPoolProps {
        alloc_type: p.allocType as c_int,
        handle_types: p.handleTypes as c_int,
        location: location(p.location),
        win32_security_attributes: p.win32SecurityAttributes,
        max_size: p.maxSize,
        usage: 0,
        reserved: [0; 54],
    };
    cu!((d.cuMemPoolCreate)(std::ptr::from_mut(mem_pool).cast(), &c));
    super::reset::pool_created((*mem_pool).cast(), p.location.id);
    hipSuccess
}

/// As CLR's: a pool, outside a capture CLR refuses it in.
pub unsafe fn hipMemPoolDestroy(mem_pool: hipMemPool_t) -> hipError_t {
    let d = tri!(ctx::bind());
    if mem_pool.is_null() {
        return hipErrorInvalidValue;
    }
    tri!(super::capture::refused());
    cu!((d.cuMemPoolDestroy)(mem_pool.cast()));
    super::reset::pool_destroyed(mem_pool.cast());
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
    dev_ptr: Option<&mut *mut c_void>,
    mem_pool: hipMemPool_t,
    export_data: *mut hipMemPoolPtrExportData,
) -> hipError_t {
    let Some(dev_ptr) = dev_ptr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuMemPoolImportPointer)(&mut p, mem_pool.cast(), export_data.cast()));
    *dev_ptr = hip_ptr(p);
    hipSuccess
}

pub unsafe fn hipMallocFromPoolAsync(
    dev_ptr: Option<&mut *mut c_void>,
    size: usize,
    mem_pool: hipMemPool_t,
    stream: hipStream_t,
) -> hipError_t {
    let Some(dev_ptr) = dev_ptr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    if let Some(r) = super::graphmem::captured_malloc(d, stream.cast(), size) {
        *dev_ptr = hip_ptr(tri!(r));
        return hipSuccess;
    }
    let mut p = 0;
    cu!((d.cuMemAllocFromPoolAsync)(&mut p, size, mem_pool.cast(), stream.cast()));
    super::reset::allocated(p, super::reset::Kind::Device);
    *dev_ptr = hip_ptr(p);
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

/// As CLR's: a pool and a device (`hipErrorInvalidValue` otherwise), outside a capture CLR refuses it in.
pub unsafe fn hipDeviceSetMemPool(device: c_int, mem_pool: hipMemPool_t) -> hipError_t {
    let d = tri!(ctx::bind());
    if mem_pool.is_null() || !(0..ctx::device_count()).contains(&device) {
        return hipErrorInvalidValue;
    }
    tri!(super::capture::refused());
    cu!((d.cuDeviceSetMemPool)(device, mem_pool.cast()));
    hipSuccess
}

pub unsafe fn hipIpcGetMemHandle(handle: Option<&mut hipIpcMemHandle_t>, devPtr: *mut c_void) -> hipError_t {
    let Some(handle) = handle else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuIpcGetMemHandle)(std::ptr::from_mut(handle).cast(), dptr(devPtr)));
    hipSuccess
}

pub unsafe fn hipIpcOpenMemHandle(
    devPtr: Option<&mut *mut c_void>,
    handle: hipIpcMemHandle_t,
    flags: c_uint,
) -> hipError_t {
    let Some(devPtr) = devPtr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // SAFETY: both are 64 opaque bytes.
    let h: IpcHandle = unsafe { std::mem::transmute(handle) };
    let mut p = 0;
    // hipIpcMemLazyEnablePeerAccess is CU_IPC_MEM_LAZY_ENABLE_PEER_ACCESS.
    cu!((d.cuIpcOpenMemHandle_v2)(&mut p, h, flags.max(1)));
    *devPtr = hip_ptr(p);
    hipSuccess
}

pub unsafe fn hipIpcCloseMemHandle(devPtr: *mut c_void) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuIpcCloseMemHandle)(dptr(devPtr)));
    hipSuccess
}

pub unsafe fn hipIpcGetEventHandle(handle: Option<&mut hipIpcEventHandle_t>, event: hipEvent_t) -> hipError_t {
    let Some(handle) = handle else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuIpcGetEventHandle)(std::ptr::from_mut(handle).cast(), event.cast()));
    hipSuccess
}

pub unsafe fn hipIpcOpenEventHandle(event: Option<&mut hipEvent_t>, handle: hipIpcEventHandle_t) -> hipError_t {
    let Some(event) = event else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // SAFETY: both are 64 opaque bytes.
    let h: IpcHandle = unsafe { std::mem::transmute(handle) };
    cu!((d.cuIpcOpenEventHandle)(std::ptr::from_mut(event).cast(), h));
    hipSuccess
}
