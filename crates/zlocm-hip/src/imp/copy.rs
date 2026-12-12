//! Strided copies and fills (2D, 3D, peer), pitched and managed allocations, and pointer queries. HIP's copy
//! descriptors are CUDA's with other memory-type numbers (and no reserved fields); a pointer CUDA knows is a
//! unified address, and one it does not is pageable host memory.

use super::conv::{dptr, hip_ptr, location, per_thread, sync_per_thread};
use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uchar, c_uint, c_ushort, c_void};
use zlocm_cuda::{CUarray, CUdeviceptr, MemLocation, Memcpy2D, Memcpy3D, Memcpy3DPeer, memory_type, pointer_attr};
use zlocm_hip_sys::*;

/// The CUDA memory type of a HIP one.
fn cu_memory_type(t: hipMemoryType) -> c_uint {
    match t {
        hipMemoryTypeDevice => memory_type::DEVICE,
        hipMemoryTypeArray => memory_type::ARRAY,
        hipMemoryTypeUnified | hipMemoryTypeManaged => memory_type::UNIFIED,
        _ => memory_type::HOST,
    }
}

/// What CUDA knows of the memory at an address: its memory type (0 for memory CUDA does not know, such as
/// unregistered host memory), device, whether it is managed, and its device and host addresses.
#[derive(Default)]
pub(crate) struct PointerInfo {
    pub memory_type: c_uint,
    pub device: c_int,
    pub managed: c_int,
    pub device_pointer: CUdeviceptr,
    pub host_pointer: usize,
}

/// What CUDA knows of the memory at `p`. `cuPointerGetAttributes` answers for any address, without the error
/// `cuPointerGetAttribute` returns for memory CUDA does not know.
pub(crate) fn pointer_info(d: &zlocm_cuda::Driver, p: CUdeviceptr) -> Result<PointerInfo, hipError_t> {
    let mut i = PointerInfo::default();
    let mut attrs = [
        pointer_attr::MEMORY_TYPE,
        pointer_attr::DEVICE_ORDINAL,
        pointer_attr::IS_MANAGED,
        pointer_attr::DEVICE_POINTER,
        pointer_attr::HOST_POINTER,
    ];
    let mut data: [*mut c_void; 5] = [
        (&raw mut i.memory_type).cast(),
        (&raw mut i.device).cast(),
        (&raw mut i.managed).cast(),
        (&raw mut i.device_pointer).cast(),
        (&raw mut i.host_pointer).cast(),
    ];
    // SAFETY: each data pointer is to a field of the attribute's type.
    ctx::check(unsafe { (d.cuPointerGetAttributes)(5, attrs.as_mut_ptr(), data.as_mut_ptr(), p) })?;
    Ok(i)
}

/// Where a pointer lives, as a copy wants it: (memory type, host pointer, device pointer).
pub(crate) fn place(p: *const c_void) -> (c_uint, *const c_void, CUdeviceptr) {
    let Ok(d) = ctx::bind() else { return (memory_type::HOST, p, 0) };
    match pointer_info(d, dptr(p)) {
        Ok(i) if i.memory_type != 0 => (memory_type::UNIFIED, p, dptr(p)),
        _ => (memory_type::HOST, p, 0),
    }
}

/// One end of a strided copy, as CUDA's copy descriptors take it: its memory type and host address, device
/// address or array; its position (x in bytes, row, slice, mipmap level); its rows' pitch and slices' height.
#[derive(Clone, Copy)]
pub(crate) struct End {
    pub memory_type: c_uint,
    pub host: *const c_void,
    pub device: CUdeviceptr,
    pub array: CUarray,
    pub x: usize,
    pub y: usize,
    pub z: usize,
    pub lod: usize,
    pub pitch: usize,
    pub height: usize,
}

impl End {
    const NONE: End = End {
        memory_type: 0,
        host: std::ptr::null(),
        device: 0,
        array: std::ptr::null_mut(),
        x: 0,
        y: 0,
        z: 0,
        lod: 0,
        pitch: 0,
        height: 0,
    };

    /// Memory at `p` (`place` says where it lives), rows `pitch` bytes apart, slices `height` rows apart.
    pub fn memory(p: *const c_void, pitch: usize, height: usize) -> End {
        let (memory_type, host, device) = place(p);
        End { memory_type, host, device, pitch, height, ..End::NONE }
    }

    /// `array` from byte `x` of row `y` of slice `z`.
    pub fn array(array: CUarray, x: usize, y: usize, z: usize) -> End {
        End { memory_type: memory_type::ARRAY, array, x, y, z, ..End::NONE }
    }

    /// An end given as HIP's driver-style descriptors give it: by HIP memory type.
    fn given(
        t: hipMemoryType,
        host: *const c_void,
        device: hipDeviceptr_t,
        array: hipArray_t,
        (x, y, z, lod): (usize, usize, usize, usize),
        pitch: usize,
        height: usize,
    ) -> End {
        let memory_type = cu_memory_type(t);
        End { memory_type, host, device: dptr(device), array: array.cast(), x, y, z, lod, pitch, height }
    }
}

/// A 2D copy of `width` bytes by `height` rows.
pub(crate) fn copy_2d(src: End, dst: End, width: usize, height: usize) -> Memcpy2D {
    Memcpy2D {
        src_x_in_bytes: src.x,
        src_y: src.y,
        src_memory_type: src.memory_type,
        src_host: src.host,
        src_device: src.device,
        src_array: src.array,
        src_pitch: src.pitch,
        dst_x_in_bytes: dst.x,
        dst_y: dst.y,
        dst_memory_type: dst.memory_type,
        dst_host: dst.host.cast_mut(),
        dst_device: dst.device,
        dst_array: dst.array,
        dst_pitch: dst.pitch,
        width_in_bytes: width,
        height,
    }
}

/// A 3D copy of `width` bytes by `height` rows by `depth` slices.
pub(crate) fn copy_3d(src: End, dst: End, width: usize, height: usize, depth: usize) -> Memcpy3D {
    Memcpy3D {
        src_x_in_bytes: src.x,
        src_y: src.y,
        src_z: src.z,
        src_lod: src.lod,
        src_memory_type: src.memory_type,
        src_host: src.host,
        src_device: src.device,
        src_array: src.array,
        reserved0: std::ptr::null_mut(),
        src_pitch: src.pitch,
        src_height: src.height,
        dst_x_in_bytes: dst.x,
        dst_y: dst.y,
        dst_z: dst.z,
        dst_lod: dst.lod,
        dst_memory_type: dst.memory_type,
        dst_host: dst.host.cast_mut(),
        dst_device: dst.device,
        dst_array: dst.array,
        reserved1: std::ptr::null_mut(),
        dst_pitch: dst.pitch,
        dst_height: dst.height,
        width_in_bytes: width,
        height,
        depth,
    }
}

/// A 2D copy between two pointers.
fn copy_2d_memory(dst: *mut c_void, dpitch: usize, src: *const c_void, spitch: usize, w: usize, h: usize) -> Memcpy2D {
    copy_2d(End::memory(src, spitch, 0), End::memory(dst, dpitch, 0), w, h)
}

pub unsafe fn hipMemcpy2D(
    dst: *mut c_void,
    dpitch: usize,
    src: *const c_void,
    spitch: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let c = copy_2d_memory(dst, dpitch, src, spitch, width, height);
    cu!((d.cuMemcpy2D_v2)(&c));
    hipSuccess
}

pub unsafe fn hipMemcpy2DAsync(
    dst: *mut c_void,
    dpitch: usize,
    src: *const c_void,
    spitch: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let c = copy_2d_memory(dst, dpitch, src, spitch, width, height);
    cu!((d.cuMemcpy2DAsync_v2)(&c, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemcpy2D_spt(
    dst: *mut c_void,
    dpitch: usize,
    src: *const c_void,
    spitch: usize,
    width: usize,
    height: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    sync_per_thread(|s| unsafe { hipMemcpy2DAsync_spt(dst, dpitch, src, spitch, width, height, kind, s.cast()) })
}

pub unsafe fn hipMemcpy2DAsync_spt(
    dst: *mut c_void,
    dpitch: usize,
    src: *const c_void,
    spitch: usize,
    width: usize,
    height: usize,
    kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    unsafe { hipMemcpy2DAsync(dst, dpitch, src, spitch, width, height, kind, per_thread(stream).cast()) }
}

/// The CUDA form of a HIP 2D copy descriptor.
fn param_2d(p: &hip_Memcpy2D) -> Memcpy2D {
    let at = |x, y| (x, y, 0, 0);
    let (st, dt) = (p.srcMemoryType, p.dstMemoryType);
    let src = End::given(st, p.srcHost, p.srcDevice, p.srcArray, at(p.srcXInBytes, p.srcY), p.srcPitch, 0);
    let dst = End::given(dt, p.dstHost, p.dstDevice, p.dstArray, at(p.dstXInBytes, p.dstY), p.dstPitch, 0);
    copy_2d(src, dst, p.WidthInBytes, p.Height)
}

pub fn hipMemcpyParam2D(pCopy: Option<&hip_Memcpy2D>) -> hipError_t {
    let Some(p) = pCopy else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy2D_v2)(&param_2d(p)));
    hipSuccess
}

pub unsafe fn hipMemcpyParam2DAsync(pCopy: Option<&hip_Memcpy2D>, stream: hipStream_t) -> hipError_t {
    let Some(p) = pCopy else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy2DAsync_v2)(&param_2d(p), stream.cast()));
    hipSuccess
}

pub fn hipDrvMemcpy2DUnaligned(pCopy: Option<&hip_Memcpy2D>) -> hipError_t {
    let Some(p) = pCopy else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy2DUnaligned_v2)(&param_2d(p)));
    hipSuccess
}

/// The CUDA form of a driver-style 3D copy descriptor.
pub(crate) fn drv_3d(p: &HIP_MEMCPY3D) -> Memcpy3D {
    let src_at = (p.srcXInBytes, p.srcY, p.srcZ, p.srcLOD);
    let dst_at = (p.dstXInBytes, p.dstY, p.dstZ, p.dstLOD);
    let (st, dt) = (p.srcMemoryType, p.dstMemoryType);
    let src = End::given(st, p.srcHost, p.srcDevice, p.srcArray, src_at, p.srcPitch, p.srcHeight);
    let dst = End::given(dt, p.dstHost, p.dstDevice, p.dstArray, dst_at, p.dstPitch, p.dstHeight);
    copy_3d(src, dst, p.WidthInBytes, p.Height, p.Depth)
}

/// The HIP form of a CUDA 3D copy descriptor.
pub(crate) fn hip_drv_3d(c: &Memcpy3D) -> HIP_MEMCPY3D {
    HIP_MEMCPY3D {
        srcXInBytes: c.src_x_in_bytes,
        srcY: c.src_y,
        srcZ: c.src_z,
        srcLOD: c.src_lod,
        srcMemoryType: hip_memory_type(c.src_memory_type),
        srcHost: c.src_host,
        srcDevice: hip_ptr(c.src_device),
        srcArray: c.src_array.cast(),
        srcPitch: c.src_pitch,
        srcHeight: c.src_height,
        dstXInBytes: c.dst_x_in_bytes,
        dstY: c.dst_y,
        dstZ: c.dst_z,
        dstLOD: c.dst_lod,
        dstMemoryType: hip_memory_type(c.dst_memory_type),
        dstHost: c.dst_host,
        dstDevice: hip_ptr(c.dst_device),
        dstArray: c.dst_array.cast(),
        dstPitch: c.dst_pitch,
        dstHeight: c.dst_height,
        WidthInBytes: c.width_in_bytes,
        Height: c.height,
        Depth: c.depth,
    }
}

/// The CUDA form of a runtime-style 3D copy (`hipMemcpy3DParms`): positions and widths are in elements for arrays
/// and bytes for pitched pointers.
pub(crate) fn parms_3d(p: &hipMemcpy3DParms) -> Memcpy3D {
    // An end and the bytes of its elements.
    let end = |array: hipArray_t, pos: &hipPos, ptr: &hipPitchedPtr| {
        if array.is_null() {
            (End { x: pos.x, y: pos.y, z: pos.z, ..End::memory(ptr.ptr, ptr.pitch, ptr.ysize) }, 1)
        } else {
            let e = super::arrays::descriptor(array.cast()).map_or(1, |a| super::arrays::element_bytes(&a));
            (End::array(array.cast(), pos.x * e, pos.y, pos.z), e)
        }
    };
    let (src, se) = end(p.srcArray, &p.srcPos, &p.srcPtr);
    let (dst, de) = end(p.dstArray, &p.dstPos, &p.dstPtr);
    // The extent's width is in elements when either side is an array.
    copy_3d(src, dst, p.extent.width * se.max(de), p.extent.height, p.extent.depth)
}

pub fn hipMemcpy3D(p: Option<&hipMemcpy3DParms>) -> hipError_t {
    let Some(p) = p else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy3D_v2)(&parms_3d(p)));
    hipSuccess
}

pub unsafe fn hipMemcpy3DAsync(p: Option<&hipMemcpy3DParms>, stream: hipStream_t) -> hipError_t {
    let Some(p) = p else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy3DAsync_v2)(&parms_3d(p), stream.cast()));
    hipSuccess
}

pub fn hipMemcpy3D_spt(p: Option<&hipMemcpy3DParms>) -> hipError_t {
    sync_per_thread(|s| unsafe { hipMemcpy3DAsync(p, s.cast()) })
}

pub unsafe fn hipMemcpy3DAsync_spt(p: Option<&hipMemcpy3DParms>, stream: hipStream_t) -> hipError_t {
    unsafe { hipMemcpy3DAsync(p, per_thread(stream).cast()) }
}

pub fn hipDrvMemcpy3D(pCopy: Option<&HIP_MEMCPY3D>) -> hipError_t {
    let Some(p) = pCopy else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy3D_v2)(&drv_3d(p)));
    hipSuccess
}

pub unsafe fn hipDrvMemcpy3DAsync(pCopy: Option<&HIP_MEMCPY3D>, stream: hipStream_t) -> hipError_t {
    let Some(p) = pCopy else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy3DAsync_v2)(&drv_3d(p), stream.cast()));
    hipSuccess
}

/// The CUDA form of a peer 3D copy: a runtime-style copy between the devices' primary contexts.
fn peer_3d(p: &hipMemcpy3DPeerParms) -> Result<Memcpy3DPeer, hipError_t> {
    let d = ctx::bind()?;
    let parms = hipMemcpy3DParms {
        srcArray: p.srcArray,
        srcPos: p.srcPos,
        srcPtr: p.srcPtr,
        dstArray: p.dstArray,
        dstPos: p.dstPos,
        dstPtr: p.dstPtr,
        extent: p.extent,
        kind: 0,
    };
    let c = parms_3d(&parms);
    Ok(Memcpy3DPeer {
        src_x_in_bytes: c.src_x_in_bytes,
        src_y: c.src_y,
        src_z: c.src_z,
        src_lod: c.src_lod,
        src_memory_type: c.src_memory_type,
        src_host: c.src_host,
        src_device: c.src_device,
        src_array: c.src_array,
        src_context: ctx::primary(d, p.srcDevice)?,
        src_pitch: c.src_pitch,
        src_height: c.src_height,
        dst_x_in_bytes: c.dst_x_in_bytes,
        dst_y: c.dst_y,
        dst_z: c.dst_z,
        dst_lod: c.dst_lod,
        dst_memory_type: c.dst_memory_type,
        dst_host: c.dst_host,
        dst_device: c.dst_device,
        dst_array: c.dst_array,
        dst_context: ctx::primary(d, p.dstDevice)?,
        dst_pitch: c.dst_pitch,
        dst_height: c.dst_height,
        width_in_bytes: c.width_in_bytes,
        height: c.height,
        depth: c.depth,
    })
}

pub unsafe fn hipMemcpy3DPeer(p: *mut hipMemcpy3DPeerParms) -> hipError_t {
    let Some(p) = (unsafe { p.as_ref() }) else { return hipErrorInvalidValue };
    let c = tri!(peer_3d(p));
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy3DPeer)(&c));
    hipSuccess
}

pub unsafe fn hipMemcpy3DPeerAsync(p: *mut hipMemcpy3DPeerParms, stream: hipStream_t) -> hipError_t {
    let Some(p) = (unsafe { p.as_ref() }) else { return hipErrorInvalidValue };
    let c = tri!(peer_3d(p));
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpy3DPeerAsync)(&c, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemcpyPeer(
    dst: *mut c_void,
    dstDeviceId: c_int,
    src: *const c_void,
    srcDeviceId: c_int,
    sizeBytes: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let (dc, sc) = (tri!(ctx::primary(d, dstDeviceId)), tri!(ctx::primary(d, srcDeviceId)));
    cu!((d.cuMemcpyPeer)(dptr(dst), dc, dptr(src), sc, sizeBytes));
    hipSuccess
}

pub unsafe fn hipMemcpyPeerAsync(
    dst: *mut c_void,
    dstDeviceId: c_int,
    src: *const c_void,
    srcDevice: c_int,
    sizeBytes: usize,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let (dc, sc) = (tri!(ctx::primary(d, dstDeviceId)), tri!(ctx::primary(d, srcDevice)));
    cu!((d.cuMemcpyPeerAsync)(dptr(dst), dc, dptr(src), sc, sizeBytes, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemcpy_spt(dst: *mut c_void, src: *const c_void, sizeBytes: usize, kind: hipMemcpyKind) -> hipError_t {
    sync_per_thread(|s| unsafe { super::hipMemcpyAsync(dst, src, sizeBytes, kind, s.cast()) })
}

pub unsafe fn hipMemcpyAsync_spt(
    dst: *mut c_void,
    src: *const c_void,
    sizeBytes: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyAsync)(dptr(dst), dptr(src), sizeBytes, per_thread(stream)));
    hipSuccess
}

pub unsafe fn hipMemcpyToSymbol_spt(
    symbol: *const c_void,
    src: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    sync_per_thread(|s| unsafe { super::hipMemcpyToSymbolAsync(symbol, src, sizeBytes, offset, kind, s.cast()) })
}

pub unsafe fn hipMemcpyFromSymbol_spt(
    dst: *mut c_void,
    symbol: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    sync_per_thread(|s| unsafe { super::hipMemcpyFromSymbolAsync(dst, symbol, sizeBytes, offset, kind, s.cast()) })
}

pub unsafe fn hipMemcpyToSymbolAsync_spt(
    symbol: *const c_void,
    src: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    unsafe { super::hipMemcpyToSymbolAsync(symbol, src, sizeBytes, offset, kind, per_thread(stream).cast()) }
}

pub unsafe fn hipMemcpyFromSymbolAsync_spt(
    dst: *mut c_void,
    symbol: *const c_void,
    sizeBytes: usize,
    offset: usize,
    kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    unsafe { super::hipMemcpyFromSymbolAsync(dst, symbol, sizeBytes, offset, kind, per_thread(stream).cast()) }
}

pub unsafe fn hipMemset_spt(dst: *mut c_void, value: c_int, sizeBytes: usize) -> hipError_t {
    sync_per_thread(|s| unsafe { super::hipMemsetAsync(dst, value, sizeBytes, s.cast()) })
}

pub unsafe fn hipMemsetAsync_spt(dst: *mut c_void, value: c_int, sizeBytes: usize, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD8Async)(dptr(dst), value as u8, sizeBytes, per_thread(stream)));
    hipSuccess
}

pub unsafe fn hipMemsetD16(dest: hipDeviceptr_t, value: c_ushort, count: usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD16_v2)(dptr(dest), value, count));
    hipSuccess
}

pub unsafe fn hipMemsetD16Async(
    dest: hipDeviceptr_t,
    value: c_ushort,
    count: usize,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD16Async)(dptr(dest), value, count, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemsetD2D8(
    dst: hipDeviceptr_t,
    dstPitch: usize,
    value: c_uchar,
    width: usize,
    height: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD2D8_v2)(dptr(dst), dstPitch, value, width, height));
    hipSuccess
}

pub unsafe fn hipMemsetD2D8Async(
    dst: hipDeviceptr_t,
    dstPitch: usize,
    value: c_uchar,
    width: usize,
    height: usize,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD2D8Async)(dptr(dst), dstPitch, value, width, height, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemsetD2D16(
    dst: hipDeviceptr_t,
    dstPitch: usize,
    value: c_ushort,
    width: usize,
    height: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD2D16_v2)(dptr(dst), dstPitch, value, width, height));
    hipSuccess
}

pub unsafe fn hipMemsetD2D16Async(
    dst: hipDeviceptr_t,
    dstPitch: usize,
    value: c_ushort,
    width: usize,
    height: usize,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD2D16Async)(dptr(dst), dstPitch, value, width, height, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemsetD2D32(
    dst: hipDeviceptr_t,
    dstPitch: usize,
    value: c_uint,
    width: usize,
    height: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD2D32_v2)(dptr(dst), dstPitch, value, width, height));
    hipSuccess
}

pub unsafe fn hipMemsetD2D32Async(
    dst: hipDeviceptr_t,
    dstPitch: usize,
    value: c_uint,
    width: usize,
    height: usize,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemsetD2D32Async)(dptr(dst), dstPitch, value, width, height, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemset2D(dst: *mut c_void, pitch: usize, value: c_int, width: usize, height: usize) -> hipError_t {
    unsafe { hipMemsetD2D8(dst, pitch, value as u8, width, height) }
}

pub unsafe fn hipMemset2DAsync(
    dst: *mut c_void,
    pitch: usize,
    value: c_int,
    width: usize,
    height: usize,
    stream: hipStream_t,
) -> hipError_t {
    unsafe { hipMemsetD2D8Async(dst, pitch, value as u8, width, height, stream) }
}

pub unsafe fn hipMemset2D_spt(dst: *mut c_void, pitch: usize, value: c_int, width: usize, height: usize) -> hipError_t {
    sync_per_thread(|s| unsafe { hipMemsetD2D8Async(dst, pitch, value as u8, width, height, s.cast()) })
}

pub unsafe fn hipMemset2DAsync_spt(
    dst: *mut c_void,
    pitch: usize,
    value: c_int,
    width: usize,
    height: usize,
    stream: hipStream_t,
) -> hipError_t {
    unsafe { hipMemsetD2D8Async(dst, pitch, value as u8, width, height, per_thread(stream).cast()) }
}

/// Fills a pitched 3D region, one 2D fill per slice (`pitch * ysize` bytes apart).
fn fill_3d(p: hipPitchedPtr, value: c_int, e: hipExtent, stream: Option<zlocm_cuda::CUstream>) -> hipError_t {
    let d = tri!(ctx::bind());
    if e.width == 0 || e.height == 0 || e.depth == 0 {
        return hipSuccess;
    }
    let slice = p.pitch * p.ysize.max(e.height);
    for z in 0..e.depth {
        let base = dptr(p.ptr) + (z * slice) as u64;
        match stream {
            Some(s) => cu!((d.cuMemsetD2D8Async)(base, p.pitch, value as u8, e.width, e.height, s)),
            None => cu!((d.cuMemsetD2D8_v2)(base, p.pitch, value as u8, e.width, e.height)),
        }
    }
    hipSuccess
}

pub fn hipMemset3D(pitchedDevPtr: hipPitchedPtr, value: c_int, extent: hipExtent) -> hipError_t {
    fill_3d(pitchedDevPtr, value, extent, None)
}

pub unsafe fn hipMemset3DAsync(
    pitchedDevPtr: hipPitchedPtr,
    value: c_int,
    extent: hipExtent,
    stream: hipStream_t,
) -> hipError_t {
    fill_3d(pitchedDevPtr, value, extent, Some(stream.cast()))
}

pub fn hipMemset3D_spt(pitchedDevPtr: hipPitchedPtr, value: c_int, extent: hipExtent) -> hipError_t {
    sync_per_thread(|s| fill_3d(pitchedDevPtr, value, extent, Some(s)))
}

pub unsafe fn hipMemset3DAsync_spt(
    pitchedDevPtr: hipPitchedPtr,
    value: c_int,
    extent: hipExtent,
    stream: hipStream_t,
) -> hipError_t {
    fill_3d(pitchedDevPtr, value, extent, Some(per_thread(stream)))
}

pub unsafe fn hipMemAllocPitch(
    dptr_out: Option<&mut hipDeviceptr_t>,
    pitch: Option<&mut usize>,
    widthInBytes: usize,
    height: usize,
    elementSizeBytes: c_uint,
) -> hipError_t {
    let Some(dptr_out) = dptr_out else { return hipErrorInvalidValue };
    let Some(pitch) = pitch else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuMemAllocPitch_v2)(&mut p, pitch, widthInBytes, height, elementSizeBytes));
    *dptr_out = hip_ptr(p);
    hipSuccess
}

pub unsafe fn hipMallocPitch(
    ptr: Option<&mut *mut c_void>,
    pitch: Option<&mut usize>,
    width: usize,
    height: usize,
) -> hipError_t {
    unsafe { hipMemAllocPitch(ptr, pitch, width, height, 4) }
}

pub fn hipMalloc3D(pitchedDevPtr: Option<&mut hipPitchedPtr>, extent: hipExtent) -> hipError_t {
    let Some(pitchedDevPtr) = pitchedDevPtr else { return hipErrorInvalidValue };
    let (mut p, mut pitch) = (std::ptr::null_mut(), 0);
    let r =
        unsafe { hipMallocPitch(Some(&mut p), Some(&mut pitch), extent.width, extent.height * extent.depth.max(1)) };
    if r != hipSuccess {
        return r;
    }
    let out = hipPitchedPtr { ptr: p, pitch, xsize: extent.width, ysize: extent.height };
    *pitchedDevPtr = out;
    hipSuccess
}

pub unsafe fn hipMallocManaged(dev_ptr: Option<&mut *mut c_void>, size: usize, flags: c_uint) -> hipError_t {
    let Some(dev_ptr) = dev_ptr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut p = 0;
    // hipMemAttachGlobal / Host are CU_MEM_ATTACH_GLOBAL / HOST.
    let flags = if flags == 0 { 1 } else { flags };
    cu!((d.cuMemAllocManaged)(&mut p, size, flags));
    *dev_ptr = hip_ptr(p);
    hipSuccess
}

pub unsafe fn hipStreamAttachMemAsync(
    stream: hipStream_t,
    dev_ptr: *mut c_void,
    length: usize,
    flags: c_uint,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamAttachMemAsync)(stream.cast(), dptr(dev_ptr), length, flags));
    hipSuccess
}

/// A CUDA location for a HIP device number (`hipCpuDeviceId` = -1 is the host).
fn device_location(device: c_int) -> MemLocation {
    if device < 0 { MemLocation { kind: 2, id: 0 } } else { MemLocation { kind: 1, id: device } }
}

/// The CUDA advice of a HIP one; AMD's coarse-grain advice has no CUDA counterpart (CUDA memory is coherent).
fn advice(a: hipMemoryAdvise) -> Option<c_int> {
    (1..=6).contains(&a).then_some(a as c_int)
}

pub unsafe fn hipMemAdvise(dev_ptr: *const c_void, count: usize, advise: hipMemoryAdvise, device: c_int) -> hipError_t {
    let Some(a) = advice(advise) else { return hipSuccess };
    let d = tri!(ctx::bind());
    cu!((d.cuMemAdvise_v2)(dptr(dev_ptr), count, a, device_location(device)));
    hipSuccess
}

pub unsafe fn hipMemAdvise_v2(
    dev_ptr: *const c_void,
    count: usize,
    advise: hipMemoryAdvise,
    loc: hipMemLocation,
) -> hipError_t {
    let Some(a) = advice(advise) else { return hipSuccess };
    let d = tri!(ctx::bind());
    cu!((d.cuMemAdvise_v2)(dptr(dev_ptr), count, a, location(loc)));
    hipSuccess
}

pub unsafe fn hipMemPrefetchAsync(
    dev_ptr: *const c_void,
    count: usize,
    device: c_int,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemPrefetchAsync_v2)(dptr(dev_ptr), count, device_location(device), 0, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemPrefetchAsync_v2(
    dev_ptr: *const c_void,
    count: usize,
    loc: hipMemLocation,
    flags: c_uint,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemPrefetchAsync_v2)(dptr(dev_ptr), count, location(loc), flags, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemRangeGetAttribute(
    data: *mut c_void,
    data_size: usize,
    attribute: hipMemRangeAttribute,
    dev_ptr: *const c_void,
    count: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    if attribute == hipMemRangeAttributeCoherencyMode {
        // CUDA's managed memory is coherent: hipMemRangeCoherencyModeFineGrain.
        if data.is_null() || data_size < 4 {
            return hipErrorInvalidValue;
        }
        unsafe { data.cast::<c_int>().write(0) };
        return hipSuccess;
    }
    cu!((d.cuMemRangeGetAttribute)(data, data_size, attribute as c_int, dptr(dev_ptr), count));
    hipSuccess
}

pub unsafe fn hipMemRangeGetAttributes(
    data: *mut *mut c_void,
    data_sizes: *mut usize,
    attributes: *mut hipMemRangeAttribute,
    num_attributes: usize,
    dev_ptr: *const c_void,
    count: usize,
) -> hipError_t {
    if data.is_null() || data_sizes.is_null() || attributes.is_null() {
        return hipErrorInvalidValue;
    }
    for k in 0..num_attributes {
        let r =
            unsafe { hipMemRangeGetAttribute(*data.add(k), *data_sizes.add(k), *attributes.add(k), dev_ptr, count) };
        if r != hipSuccess {
            return r;
        }
    }
    hipSuccess
}

pub unsafe fn hipMemGetAddressRange(pbase: *mut hipDeviceptr_t, psize: *mut usize, p: hipDeviceptr_t) -> hipError_t {
    let d = tri!(ctx::bind());
    let mut base = 0;
    cu!((d.cuMemGetAddressRange_v2)(&mut base, psize, dptr(p)));
    if !pbase.is_null() {
        unsafe { pbase.write(hip_ptr(base)) };
    }
    hipSuccess
}

pub unsafe fn hipMemPtrGetInfo(ptr: *mut c_void, size: Option<&mut usize>) -> hipError_t {
    let Some(size) = size else { return hipErrorInvalidValue };
    unsafe { hipMemGetAddressRange(std::ptr::null_mut(), size, ptr) }
}

/// A HIP memory type for a CUDA one.
fn hip_memory_type(t: c_uint) -> hipMemoryType {
    match t {
        memory_type::HOST => hipMemoryTypeHost,
        memory_type::DEVICE => hipMemoryTypeDevice,
        memory_type::ARRAY => hipMemoryTypeArray,
        memory_type::UNIFIED => hipMemoryTypeUnified,
        _ => hipMemoryTypeUnregistered,
    }
}

pub unsafe fn hipPointerGetAttribute(
    data: *mut c_void,
    attribute: hipPointer_attribute,
    ptr: hipDeviceptr_t,
) -> hipError_t {
    if data.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    // The attribute numbers are CUDA's.
    cu!((d.cuPointerGetAttribute)(data, attribute as c_int, dptr(ptr)));
    if attribute == HIP_POINTER_ATTRIBUTE_MEMORY_TYPE {
        unsafe { data.cast::<c_uint>().write(hip_memory_type(*data.cast::<c_uint>())) };
    }
    hipSuccess
}

pub unsafe fn hipPointerSetAttribute(
    value: *const c_void,
    attribute: hipPointer_attribute,
    ptr: hipDeviceptr_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuPointerSetAttribute)(value, attribute as c_int, dptr(ptr)));
    hipSuccess
}

pub unsafe fn hipDrvPointerGetAttributes(
    numAttributes: c_uint,
    attributes: *mut hipPointer_attribute,
    data: *mut *mut c_void,
    ptr: hipDeviceptr_t,
) -> hipError_t {
    if attributes.is_null() || data.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuPointerGetAttributes)(numAttributes, attributes.cast(), data, dptr(ptr)));
    for k in 0..numAttributes as usize {
        unsafe {
            if *attributes.add(k) == HIP_POINTER_ATTRIBUTE_MEMORY_TYPE && !(*data.add(k)).is_null() {
                let p = (*data.add(k)).cast::<c_uint>();
                p.write(hip_memory_type(*p));
            }
        }
    }
    hipSuccess
}

pub unsafe fn hipMemAllocHost(ptr: Option<&mut *mut c_void>, size: usize) -> hipError_t {
    unsafe { super::hipHostMalloc(ptr, size, 0) }
}

pub unsafe fn hipHostAlloc(ptr: Option<&mut *mut c_void>, size: usize, flags: c_uint) -> hipError_t {
    unsafe { super::hipHostMalloc(ptr, size, flags) }
}

pub unsafe fn hipHostGetFlags(flagsPtr: *mut c_uint, hostPtr: *mut c_void) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemHostGetFlags)(flagsPtr, hostPtr));
    hipSuccess
}

pub unsafe fn hipMemcpyBatchAsync(
    dsts: *mut *mut c_void,
    srcs: *mut *mut c_void,
    sizes: *mut usize,
    count: usize,
    _attrs: *mut hipMemcpyAttributes,
    _attrsIdxs: *mut usize,
    _numAttrs: usize,
    failIdx: *mut usize,
    stream: hipStream_t,
) -> hipError_t {
    if dsts.is_null() || srcs.is_null() || sizes.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    // The attributes are hints (source access order, location); each copy is one unified-address copy.
    for k in 0..count {
        let r = unsafe { (d.cuMemcpyAsync)(dptr(*dsts.add(k)), dptr(*srcs.add(k)), *sizes.add(k), stream.cast()) };
        if r != 0 {
            if !failIdx.is_null() {
                unsafe { failIdx.write(k) };
            }
            return ctx::hip(r);
        }
    }
    hipSuccess
}
