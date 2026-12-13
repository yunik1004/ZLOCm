//! Memory: device allocations are CUDA device pointers, host allocations CUDA pinned memory. With unified
//! addressing every pointer says where it lives, so each copy is one `cuMemcpy` whatever its `hipMemcpyKind`.

use super::conv::{dptr, hip_ptr};
use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uchar, c_uint, c_void};
use zlocm_hip_sys::*;

/// `CU_MEMHOSTALLOC_PORTABLE | CU_MEMHOSTALLOC_DEVICEMAP`: HIP host memory is visible to every device.
const HOST_ALLOC_DEFAULT: c_uint = 0x1 | 0x2;

/// As CLR's: refused during a capture as `capture::supported` says.
pub unsafe fn hipMalloc(ptr: *mut *mut c_void, size: usize) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    unsafe { malloc(ptr, size) }
}

/// `hipMalloc` without its capture check (`hipExtMallocWithFlags` has none).
unsafe fn malloc(ptr: *mut *mut c_void, size: usize) -> hipError_t {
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
    super::reset::allocated(p, super::reset::Kind::Device);
    unsafe { ptr.write(hip_ptr(p)) };
    crate::profiler_ext::memory(p as usize, 0, size as u64, std::ptr::null_mut());
    hipSuccess
}

/// Fine-grained memory (hipDeviceMallocFinegrained, the uncached form that includes its bit, signal memory), which
/// the host sees coherently and system-scope atomics work on, is CUDA's managed memory; other flags allocate as
/// hipMalloc does. CLR takes it from the GPU's fine-grained pool: device memory the host maps, on which the host's
/// atomics and a kernel's system-scope ones are atomic together. CUDA cannot map device memory to the host, and its
/// host memory (`cuMemHostAlloc` with DEVICEMAP | PORTABLE, `cuMemCreate` at a host location) is not that: on a
/// device without `CU_DEVICE_ATTRIBUTE_HOST_NATIVE_ATOMIC_SUPPORTED` (any PCIe GPU) a kernel's atomics to it are not
/// atomic with the host's, and increments are lost. Managed memory with concurrent managed access keeps both kinds
/// of access coherent (a page moves to where it is accessed). tests/integration/hip_semantics.rs races host and system-scope device increments on it.
pub unsafe fn hipExtMallocWithFlags(ptr: *mut *mut c_void, sizeBytes: usize, flags: c_uint) -> hipError_t {
    let known =
        hipDeviceMallocFinegrained | hipMallocSignalMemory | hipDeviceMallocUncached | hipDeviceMallocContiguous;
    if flags & !known != 0 {
        return hipErrorInvalidValue;
    }
    if flags & (hipDeviceMallocFinegrained | hipMallocSignalMemory) == 0 {
        return unsafe { malloc(ptr, sizeBytes) };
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
    super::reset::allocated(p, super::reset::Kind::Device);
    unsafe { ptr.write(hip_ptr(p)) };
    hipSuccess
}

pub unsafe fn hipFree(ptr: *mut c_void) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    if ptr.is_null() {
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    if let Some(r) = super::graphmem::free(d, dptr(ptr), None) {
        return r;
    }
    cu!((d.cuMemFree_v2)(dptr(ptr)));
    super::reset::freed(dptr(ptr));
    hipSuccess
}

pub unsafe fn hipMallocAsync(dev_ptr: Option<&mut *mut c_void>, size: usize, stream: hipStream_t) -> hipError_t {
    let Some(dev_ptr) = dev_ptr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    if let Some(r) = super::graphmem::captured_malloc(d, stream.cast(), size) {
        *dev_ptr = hip_ptr(tri!(r));
        crate::profiler_ext::memory(*dev_ptr as usize, 0, size as u64, stream.cast());
        return hipSuccess;
    }
    let mut p = 0;
    cu!((d.cuMemAllocAsync)(&mut p, size, stream.cast()));
    super::reset::allocated(p, super::reset::Kind::Device);
    *dev_ptr = hip_ptr(p);
    crate::profiler_ext::memory(p as usize, 0, size as u64, stream.cast());
    hipSuccess
}

pub unsafe fn hipFreeAsync(dev_ptr: *mut c_void, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    if let Some(r) = super::graphmem::free(d, dptr(dev_ptr), Some(stream.cast())) {
        return r;
    }
    cu!((d.cuMemFreeAsync)(dptr(dev_ptr), stream.cast()));
    super::reset::freed(dptr(dev_ptr));
    hipSuccess
}

pub unsafe fn hipMemGetInfo(free: *mut usize, total: *mut usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemGetInfo_v2)(free, total));
    hipSuccess
}

/// As CLR's `ihipHostMalloc` (hipamd/src/hip_memory.cpp): coherent with non-coherent, or uncached with either, is
/// `hipErrorInvalidValue`, and a size of 0 gives null. CLR allocates fine-grained host memory, coherent (with
/// atomics, `CL_MEM_SVM_ATOMICS`) for no flags, the coherent, mapped, NUMA-user or uncached flags, or, without the
/// non-coherent flag, when `HIP_HOST_COHERENT` is set; never with the non-coherent flag. It ignores
/// `hipHostMallocWriteCombined` (its memory stays cached on the host), as here.
///
/// Coherent memory is the host's, the host's atomics and a kernel's system-scope ones atomic together. CUDA's pinned
/// memory is not that on a GPU without native host atomics (any PCIe GPU: increments are lost), so coherent memory is
/// CUDA managed memory that prefers to stay on the host and that every device maps (`coherent_host`); pointer
/// queries report it as host memory, as CLR's (`hipMemoryTypeHost`, not managed, its device and host addresses the
/// same). Copies to and from it still use the copy engines, more slowly than from pinned memory (about 16 against
/// 25 GB/s on PCIe 4). Non-coherent memory is pinned memory every device maps; on NVIDIA, whose devices do not cache
/// host memory across kernels, uncached memory is coherent memory.
pub unsafe fn hipHostMalloc(ptr: Option<&mut *mut c_void>, size: usize, flags: c_uint) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    let Some(ptr) = ptr else { return hipErrorInvalidValue };
    let coherence = hipHostMallocCoherent | hipHostMallocNonCoherent;
    if flags & coherence == coherence || (flags & hipHostMallocUncached != 0 && flags & coherence != 0) {
        return hipErrorInvalidValue;
    }
    if size == 0 {
        *ptr = std::ptr::null_mut();
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    if coherent(flags) {
        let mut p = 0;
        // CU_MEM_ATTACH_GLOBAL: any stream and the host may reach it.
        cu!((d.cuMemAllocManaged)(&mut p, size, 1));
        if let Err(e) = coherent_host(d, p, size) {
            unsafe { (d.cuMemFree_v2)(p) };
            return e;
        }
        *ptr = hip_ptr(p);
        super::reset::allocated(p, super::reset::Kind::CoherentHost);
        COHERENT.lock().unwrap().insert(p as usize, (size, ctx::current()));
    } else {
        cu!((d.cuMemHostAlloc)(ptr, size, HOST_ALLOC_DEFAULT));
        super::reset::allocated(*ptr as u64, super::reset::Kind::Host);
    }
    HOST_FLAGS.lock().unwrap().insert(*ptr as usize, (size, flags));
    hipSuccess
}

/// Whether hipHostMalloc's `flags` ask for coherent memory, as CLR's `ihipHostMalloc` decides.
fn coherent(flags: c_uint) -> bool {
    if flags & hipHostMallocNonCoherent != 0 {
        return false;
    }
    let host_coherent = std::env::var("HIP_HOST_COHERENT").is_ok_and(|v| v.trim().parse::<u32>().is_ok_and(|n| n != 0));
    flags == 0
        || flags & (hipHostMallocCoherent | hipHostMallocMapped | hipHostMallocNumaUser | hipHostMallocUncached) != 0
        || host_coherent
}

/// Makes managed memory `[p, p + size)` host memory every device reaches: preferred on the host, accessed by each
/// device that can access managed memory concurrently.
pub(crate) fn coherent_host(d: &zlocm_cuda::Driver, p: u64, size: usize) -> Result<(), hipError_t> {
    use zlocm_cuda::MemLocation;
    const SET_PREFERRED_LOCATION: c_int = 3;
    const SET_ACCESSED_BY: c_int = 5;
    const HOST: c_int = 2;
    const DEVICE: c_int = 1;
    // SAFETY: advice on a managed range just allocated.
    ctx::check(unsafe { (d.cuMemAdvise_v2)(p, size, SET_PREFERRED_LOCATION, MemLocation { kind: HOST, id: 0 }) })?;
    for dev in 0..ctx::device_count() {
        if ctx::attribute(dev, zlocm_cuda::attr::CONCURRENT_MANAGED_ACCESS) == Ok(1) {
            ctx::check(unsafe { (d.cuMemAdvise_v2)(p, size, SET_ACCESSED_BY, MemLocation { kind: DEVICE, id: dev }) })?;
        }
    }
    Ok(())
}

/// hipHostMalloc's coherent allocations (managed memory): start to size and the device current when made.
static COHERENT: std::sync::Mutex<std::collections::BTreeMap<usize, (usize, c_int)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The coherent host allocation holding `p`: its start and the device current when it was made.
pub(crate) fn coherent_host_of(p: *const c_void) -> Option<(usize, c_int)> {
    let all = COHERENT.lock().unwrap();
    let (&at, &(size, device)) = all.range(..=p as usize).next_back()?;
    (p as usize - at < size).then_some((at, device))
}

/// hipHostMalloc's allocations and registered host memory: their sizes and the flags they were made with, which hipHostGetFlags returns (as
/// CLR keeps them with the allocation).
static HOST_FLAGS: std::sync::Mutex<std::collections::BTreeMap<usize, (usize, c_uint)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Forgets the flags of host memory at `p`, freed.
pub(super) fn forget_host(p: usize) {
    HOST_FLAGS.lock().unwrap().remove(&p);
    COHERENT.lock().unwrap().remove(&p);
}

/// The flags hipHostMalloc or hipHostRegister gave the host memory holding `p`.
pub(super) fn host_flags(p: *const c_void) -> Option<c_uint> {
    let all = HOST_FLAGS.lock().unwrap();
    let (&at, &(size, flags)) = all.range(..=p as usize).next_back()?;
    (p as usize - at < size).then_some(flags)
}

pub unsafe fn hipMallocHost(ptr: Option<&mut *mut c_void>, size: usize) -> hipError_t {
    unsafe { hipHostMalloc(ptr, size, 0) }
}

pub unsafe fn hipHostFree(ptr: *mut c_void) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    if ptr.is_null() {
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    if COHERENT.lock().unwrap().contains_key(&(ptr as usize)) {
        cu!((d.cuMemFree_v2)(dptr(ptr)));
    } else {
        cu!((d.cuMemFreeHost)(ptr));
    }
    forget_host(ptr as usize);
    super::reset::freed(ptr as u64);
    hipSuccess
}

pub unsafe fn hipFreeHost(ptr: *mut c_void) -> hipError_t {
    unsafe { hipHostFree(ptr) }
}

pub unsafe fn hipHostRegister(hostPtr: *mut c_void, sizeBytes: usize, flags: c_uint) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    let d = tri!(ctx::bind());
    // Portable, mapped, I/O memory and read-only have the same bits in both APIs.
    cu!((d.cuMemHostRegister_v2)(hostPtr, sizeBytes, flags & 0xf));
    HOST_FLAGS.lock().unwrap().insert(hostPtr as usize, (sizeBytes, flags));
    hipSuccess
}

pub unsafe fn hipHostUnregister(hostPtr: *mut c_void) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    let d = tri!(ctx::bind());
    cu!((d.cuMemHostUnregister)(hostPtr));
    HOST_FLAGS.lock().unwrap().remove(&(hostPtr as usize));
    hipSuccess
}

pub unsafe fn hipHostGetDevicePointer(
    devPtr: Option<&mut *mut c_void>,
    hstPtr: *mut c_void,
    _flags: c_uint,
) -> hipError_t {
    let Some(devPtr) = devPtr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // Coherent host memory is managed memory: the same address on the device.
    if coherent_host_of(hstPtr).is_some() {
        *devPtr = hstPtr;
        return hipSuccess;
    }
    let mut p = 0;
    cu!((d.cuMemHostGetDevicePointer_v2)(&mut p, hstPtr, 0));
    *devPtr = hip_ptr(p);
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
        out.devicePointer = hip_ptr(i.device_pointer);
        out.hostPointer = i.host_pointer as *mut c_void;
    }
    *attributes = out;
    hipSuccess
}

pub unsafe fn hipMemcpy(dst: *mut c_void, src: *const c_void, sizeBytes: usize, _kind: hipMemcpyKind) -> hipError_t {
    tri!(super::capture::capturing());
    let d = tri!(ctx::bind());
    crate::tracer::copy(std::ptr::null_mut(), dst, src, sizeBytes, false, || {
        ctx::hip(unsafe { (d.cuMemcpy)(dptr(dst), dptr(src), sizeBytes) })
    })
}

pub unsafe fn hipMemcpyAsync(
    dst: *mut c_void,
    src: *const c_void,
    sizeBytes: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    crate::tracer::copy(stream.cast(), dst, src, sizeBytes, false, || {
        ctx::hip(unsafe { (d.cuMemcpyAsync)(dptr(dst), dptr(src), sizeBytes, stream.cast()) })
    })
}

pub unsafe fn hipMemcpyWithStream(
    dst: *mut c_void,
    src: *const c_void,
    sizeBytes: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let _capture = tri!(super::capture::ongoing(stream));
    let r = crate::tracer::copy(stream.cast(), dst, src, sizeBytes, false, || {
        ctx::hip(unsafe { (d.cuMemcpyAsync)(dptr(dst), dptr(src), sizeBytes, stream.cast()) })
    });
    if r != hipSuccess {
        return r;
    }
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
    tri!(super::capture::capturing());
    let d = tri!(ctx::bind());
    crate::tracer::fill(std::ptr::null_mut(), dst as usize, sizeBytes, || {
        ctx::hip(unsafe { (d.cuMemsetD8_v2)(dptr(dst), value as u8, sizeBytes) })
    })
}

pub unsafe fn hipMemsetAsync(dst: *mut c_void, value: c_int, sizeBytes: usize, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    crate::tracer::fill(stream.cast(), dst as usize, sizeBytes, || {
        ctx::hip(unsafe { (d.cuMemsetD8Async)(dptr(dst), value as u8, sizeBytes, stream.cast()) })
    })
}

pub unsafe fn hipMemsetD8(dest: hipDeviceptr_t, value: c_uchar, count: usize) -> hipError_t {
    tri!(super::capture::capturing());
    let d = tri!(ctx::bind());
    crate::tracer::fill(std::ptr::null_mut(), dest as usize, count, || {
        ctx::hip(unsafe { (d.cuMemsetD8_v2)(dptr(dest), value, count) })
    })
}

pub unsafe fn hipMemsetD8Async(dest: hipDeviceptr_t, value: c_uchar, count: usize, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    crate::tracer::fill(stream.cast(), dest as usize, count, || {
        ctx::hip(unsafe { (d.cuMemsetD8Async)(dptr(dest), value, count, stream.cast()) })
    })
}

pub unsafe fn hipMemsetD32(dest: hipDeviceptr_t, value: c_int, count: usize) -> hipError_t {
    tri!(super::capture::capturing());
    let d = tri!(ctx::bind());
    crate::tracer::fill(std::ptr::null_mut(), dest as usize, count * 4, || {
        ctx::hip(unsafe { (d.cuMemsetD32_v2)(dptr(dest), value as c_uint, count) })
    })
}

pub unsafe fn hipMemsetD32Async(dst: hipDeviceptr_t, value: c_int, count: usize, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    crate::tracer::fill(stream.cast(), dst as usize, count * 4, || {
        ctx::hip(unsafe { (d.cuMemsetD32Async)(dptr(dst), value as c_uint, count, stream.cast()) })
    })
}
