//! Arrays and mipmapped arrays, as CUDA arrays: `hipArray_t` is a `CUarray`, and HIP's array descriptors, formats
//! and flags are CUDA's. Copies to and from arrays are CUDA 2D copies with an array side; array offsets and widths
//! are in bytes, as in CUDA's runtime API.

use super::copy::{per_thread, place};
use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uint, c_ulonglong, c_void};
use zlocm_cuda::{CUarray, Memcpy2D, Memcpy3D, memory_type};
use zlocm_hip_sys::*;

/// The array format and channel count of a channel description.
fn format(desc: &hipChannelFormatDesc) -> Result<(hipArray_Format, c_uint), hipError_t> {
    let bits = [desc.x, desc.y, desc.z, desc.w];
    let channels = bits.iter().take_while(|&&b| b > 0).count() as c_uint;
    if channels == 0 || bits[1..channels as usize].iter().any(|&b| b != desc.x) {
        return Err(hipErrorInvalidValue);
    }
    let f = match (desc.f, desc.x) {
        (hipChannelFormatKindUnsigned, 8) => HIP_AD_FORMAT_UNSIGNED_INT8,
        (hipChannelFormatKindUnsigned, 16) => HIP_AD_FORMAT_UNSIGNED_INT16,
        (hipChannelFormatKindUnsigned, 32) => HIP_AD_FORMAT_UNSIGNED_INT32,
        (hipChannelFormatKindSigned, 8) => HIP_AD_FORMAT_SIGNED_INT8,
        (hipChannelFormatKindSigned, 16) => HIP_AD_FORMAT_SIGNED_INT16,
        (hipChannelFormatKindSigned, 32) => HIP_AD_FORMAT_SIGNED_INT32,
        (hipChannelFormatKindFloat, 16) => HIP_AD_FORMAT_HALF,
        (hipChannelFormatKindFloat, 32) => HIP_AD_FORMAT_FLOAT,
        _ => return Err(hipErrorInvalidValue),
    };
    Ok((f, channels))
}

/// The channel description of an array format and channel count.
fn channel_desc(f: hipArray_Format, channels: c_uint) -> hipChannelFormatDesc {
    let (kind, bits) = match f {
        HIP_AD_FORMAT_UNSIGNED_INT8 => (hipChannelFormatKindUnsigned, 8),
        HIP_AD_FORMAT_UNSIGNED_INT16 => (hipChannelFormatKindUnsigned, 16),
        HIP_AD_FORMAT_UNSIGNED_INT32 => (hipChannelFormatKindUnsigned, 32),
        HIP_AD_FORMAT_SIGNED_INT8 => (hipChannelFormatKindSigned, 8),
        HIP_AD_FORMAT_SIGNED_INT16 => (hipChannelFormatKindSigned, 16),
        HIP_AD_FORMAT_SIGNED_INT32 => (hipChannelFormatKindSigned, 32),
        HIP_AD_FORMAT_HALF => (hipChannelFormatKindFloat, 16),
        _ => (hipChannelFormatKindFloat, 32),
    };
    let b = |k: c_uint| if channels > k { bits } else { 0 };
    hipChannelFormatDesc { x: b(0), y: b(1), z: b(2), w: b(3), f: kind }
}

fn descriptor(array: hipArray_const_t) -> Result<HIP_ARRAY3D_DESCRIPTOR, hipError_t> {
    let d = ctx::bind()?;
    let mut desc = HIP_ARRAY3D_DESCRIPTOR::default();
    // SAFETY: CUDA_ARRAY3D_DESCRIPTOR is HIP_ARRAY3D_DESCRIPTOR.
    match unsafe { (d.cuArray3DGetDescriptor_v2)((&raw mut desc).cast(), array as CUarray) } {
        0 => Ok(desc),
        r => Err(ctx::hip(r)),
    }
}

pub unsafe fn hipArrayCreate(pHandle: *mut hipArray_t, pAllocateArray: *const HIP_ARRAY_DESCRIPTOR) -> hipError_t {
    if pHandle.is_null() || pAllocateArray.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuArrayCreate_v2)(pHandle.cast(), pAllocateArray.cast()));
    hipSuccess
}

pub unsafe fn hipArray3DCreate(array: *mut hipArray_t, pAllocateArray: *const HIP_ARRAY3D_DESCRIPTOR) -> hipError_t {
    if array.is_null() || pAllocateArray.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuArray3DCreate_v2)(array.cast(), pAllocateArray.cast()));
    hipSuccess
}

pub unsafe fn hipArrayDestroy(array: hipArray_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuArrayDestroy)(array.cast()));
    hipSuccess
}

pub unsafe fn hipFreeArray(array: hipArray_t) -> hipError_t {
    unsafe { hipArrayDestroy(array) }
}

pub unsafe fn hipArrayGetDescriptor(pArrayDescriptor: *mut HIP_ARRAY_DESCRIPTOR, array: hipArray_t) -> hipError_t {
    if pArrayDescriptor.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuArrayGetDescriptor_v2)(pArrayDescriptor.cast(), array.cast()));
    hipSuccess
}

pub unsafe fn hipArray3DGetDescriptor(pArrayDescriptor: *mut HIP_ARRAY3D_DESCRIPTOR, array: hipArray_t) -> hipError_t {
    if pArrayDescriptor.is_null() {
        return hipErrorInvalidValue;
    }
    unsafe { pArrayDescriptor.write(tri!(descriptor(array))) };
    hipSuccess
}

pub unsafe fn hipArrayGetInfo(
    desc: *mut hipChannelFormatDesc,
    extent: *mut hipExtent,
    flags: *mut c_uint,
    array: hipArray_t,
) -> hipError_t {
    let a = tri!(descriptor(array));
    unsafe {
        if !desc.is_null() {
            desc.write(channel_desc(a.Format, a.NumChannels));
        }
        if !extent.is_null() {
            extent.write(hipExtent { width: a.Width, height: a.Height, depth: a.Depth });
        }
        if !flags.is_null() {
            flags.write(a.Flags);
        }
    }
    hipSuccess
}

pub unsafe fn hipGetChannelDesc(desc: *mut hipChannelFormatDesc, array: hipArray_const_t) -> hipError_t {
    if desc.is_null() {
        return hipErrorInvalidValue;
    }
    let a = tri!(descriptor(array));
    unsafe { desc.write(channel_desc(a.Format, a.NumChannels)) };
    hipSuccess
}

/// The description of `x`, `y`, `z`, `w` bits per channel of kind `f`; computes, so it never fails.
pub unsafe fn hipCreateChannelDesc(
    x: c_int,
    y: c_int,
    z: c_int,
    w: c_int,
    f: hipChannelFormatKind,
) -> hipChannelFormatDesc {
    hipChannelFormatDesc { x, y, z, w, f }
}

fn array_3d(
    desc: &hipChannelFormatDesc,
    extent: hipExtent,
    flags: c_uint,
) -> Result<HIP_ARRAY3D_DESCRIPTOR, hipError_t> {
    let (f, channels) = format(desc)?;
    Ok(HIP_ARRAY3D_DESCRIPTOR {
        Width: extent.width,
        Height: extent.height,
        Depth: extent.depth,
        Format: f,
        NumChannels: channels,
        Flags: flags,
    })
}

pub unsafe fn hipMallocArray(
    array: *mut hipArray_t,
    desc: *const hipChannelFormatDesc,
    width: usize,
    height: usize,
    flags: c_uint,
) -> hipError_t {
    let Some(desc) = (unsafe { desc.as_ref() }) else { return hipErrorInvalidValue };
    let a = tri!(array_3d(desc, hipExtent { width, height, depth: 0 }, flags));
    unsafe { hipArray3DCreate(array, &a) }
}

pub unsafe fn hipMalloc3DArray(
    array: *mut hipArray_t,
    desc: *const hipChannelFormatDesc,
    extent: hipExtent,
    flags: c_uint,
) -> hipError_t {
    let Some(desc) = (unsafe { desc.as_ref() }) else { return hipErrorInvalidValue };
    let a = tri!(array_3d(desc, extent, flags));
    unsafe { hipArray3DCreate(array, &a) }
}

pub unsafe fn hipMipmappedArrayCreate(
    pHandle: *mut hipMipmappedArray_t,
    pMipmappedArrayDesc: *mut HIP_ARRAY3D_DESCRIPTOR,
    numMipmapLevels: c_uint,
) -> hipError_t {
    if pHandle.is_null() || pMipmappedArrayDesc.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuMipmappedArrayCreate)(pHandle.cast(), pMipmappedArrayDesc.cast(), numMipmapLevels));
    hipSuccess
}

pub unsafe fn hipMallocMipmappedArray(
    mipmappedArray: *mut hipMipmappedArray_t,
    desc: *const hipChannelFormatDesc,
    extent: hipExtent,
    numLevels: c_uint,
    flags: c_uint,
) -> hipError_t {
    let Some(desc) = (unsafe { desc.as_ref() }) else { return hipErrorInvalidValue };
    let mut a = tri!(array_3d(desc, extent, flags));
    unsafe { hipMipmappedArrayCreate(mipmappedArray, &mut a, numLevels) }
}

pub unsafe fn hipMipmappedArrayDestroy(hMipmappedArray: hipMipmappedArray_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMipmappedArrayDestroy)(hMipmappedArray.cast()));
    hipSuccess
}

pub unsafe fn hipFreeMipmappedArray(mipmappedArray: hipMipmappedArray_t) -> hipError_t {
    unsafe { hipMipmappedArrayDestroy(mipmappedArray) }
}

pub unsafe fn hipMipmappedArrayGetLevel(
    pLevelArray: *mut hipArray_t,
    hMipMappedArray: hipMipmappedArray_t,
    level: c_uint,
) -> hipError_t {
    if pLevelArray.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuMipmappedArrayGetLevel)(pLevelArray.cast(), hMipMappedArray.cast(), level));
    hipSuccess
}

pub unsafe fn hipGetMipmappedArrayLevel(
    levelArray: *mut hipArray_t,
    mipmappedArray: hipMipmappedArray_const_t,
    level: c_uint,
) -> hipError_t {
    unsafe { hipMipmappedArrayGetLevel(levelArray, mipmappedArray.cast_mut(), level) }
}

/// One side of a 2D copy: an array at a byte offset and row, or memory with a pitch.
#[derive(Clone, Copy)]
enum Side {
    Array(hipArray_const_t, usize, usize),
    Memory(*const c_void, usize),
}

/// A 2D copy of `width` bytes by `height` rows.
fn copy(src: Side, dst: Side, width: usize, height: usize) -> Memcpy2D {
    let mut c = Memcpy2D {
        src_x_in_bytes: 0,
        src_y: 0,
        src_memory_type: 0,
        src_host: std::ptr::null(),
        src_device: 0,
        src_array: std::ptr::null_mut(),
        src_pitch: 0,
        dst_x_in_bytes: 0,
        dst_y: 0,
        dst_memory_type: 0,
        dst_host: std::ptr::null_mut(),
        dst_device: 0,
        dst_array: std::ptr::null_mut(),
        dst_pitch: 0,
        width_in_bytes: width,
        height,
    };
    match src {
        Side::Array(a, x, y) => {
            (c.src_memory_type, c.src_array, c.src_x_in_bytes, c.src_y) = (memory_type::ARRAY, a as CUarray, x, y)
        }
        Side::Memory(p, pitch) => {
            (c.src_memory_type, c.src_host, c.src_device) = place(p);
            c.src_pitch = pitch;
        }
    }
    match dst {
        Side::Array(a, x, y) => {
            (c.dst_memory_type, c.dst_array, c.dst_x_in_bytes, c.dst_y) = (memory_type::ARRAY, a as CUarray, x, y)
        }
        Side::Memory(p, pitch) => {
            let (t, h, dv) = place(p);
            (c.dst_memory_type, c.dst_host, c.dst_device) = (t, h.cast_mut(), dv);
            c.dst_pitch = pitch;
        }
    }
    c
}

fn run(c: &Memcpy2D, stream: Option<zlocm_cuda::CUstream>) -> hipError_t {
    let d = tri!(ctx::bind());
    match stream {
        Some(s) => cu!((d.cuMemcpy2DAsync_v2)(c, s)),
        None => cu!((d.cuMemcpy2D_v2)(c)),
    }
    hipSuccess
}

pub unsafe fn hipMemcpy2DToArray(
    dst: hipArray_t,
    wOffset: usize,
    hOffset: usize,
    src: *const c_void,
    spitch: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
) -> hipError_t {
    run(&copy(Side::Memory(src, spitch), Side::Array(dst, wOffset, hOffset), width, height), None)
}

pub unsafe fn hipMemcpy2DToArrayAsync(
    dst: hipArray_t,
    wOffset: usize,
    hOffset: usize,
    src: *const c_void,
    spitch: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    run(&copy(Side::Memory(src, spitch), Side::Array(dst, wOffset, hOffset), width, height), Some(stream.cast()))
}

pub unsafe fn hipMemcpy2DFromArray(
    dst: *mut c_void,
    dpitch: usize,
    src: hipArray_const_t,
    wOffset: usize,
    hOffset: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
) -> hipError_t {
    run(&copy(Side::Array(src, wOffset, hOffset), Side::Memory(dst, dpitch), width, height), None)
}

pub unsafe fn hipMemcpy2DFromArrayAsync(
    dst: *mut c_void,
    dpitch: usize,
    src: hipArray_const_t,
    wOffset: usize,
    hOffset: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    run(&copy(Side::Array(src, wOffset, hOffset), Side::Memory(dst, dpitch), width, height), Some(stream.cast()))
}

/// The `_spt` copies run on the per-thread stream and wait for it.
fn on_per_thread(c: &Memcpy2D) -> hipError_t {
    let s = per_thread(std::ptr::null_mut());
    let r = run(c, Some(s));
    if r != hipSuccess {
        return r;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuStreamSynchronize)(s));
    hipSuccess
}

pub unsafe fn hipMemcpy2DToArray_spt(
    dst: hipArray_t,
    wOffset: usize,
    hOffset: usize,
    src: *const c_void,
    spitch: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
) -> hipError_t {
    on_per_thread(&copy(Side::Memory(src, spitch), Side::Array(dst, wOffset, hOffset), width, height))
}

pub unsafe fn hipMemcpy2DToArrayAsync_spt(
    dst: hipArray_t,
    wOffset: usize,
    hOffset: usize,
    src: *const c_void,
    spitch: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    run(&copy(Side::Memory(src, spitch), Side::Array(dst, wOffset, hOffset), width, height), Some(per_thread(stream)))
}

pub unsafe fn hipMemcpy2DFromArray_spt(
    dst: *mut c_void,
    dpitch: usize,
    src: hipArray_const_t,
    wOffset: usize,
    hOffset: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
) -> hipError_t {
    on_per_thread(&copy(Side::Array(src, wOffset, hOffset), Side::Memory(dst, dpitch), width, height))
}

pub unsafe fn hipMemcpy2DFromArrayAsync_spt(
    dst: *mut c_void,
    dpitch: usize,
    src: hipArray_const_t,
    wOffset: usize,
    hOffset: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
    stream: hipStream_t,
) -> hipError_t {
    run(&copy(Side::Array(src, wOffset, hOffset), Side::Memory(dst, dpitch), width, height), Some(per_thread(stream)))
}

pub unsafe fn hipMemcpy2DArrayToArray(
    dst: hipArray_t,
    wOffsetDst: usize,
    hOffsetDst: usize,
    src: hipArray_const_t,
    wOffsetSrc: usize,
    hOffsetSrc: usize,
    width: usize,
    height: usize,
    _kind: hipMemcpyKind,
) -> hipError_t {
    run(&copy(Side::Array(src, wOffsetSrc, hOffsetSrc), Side::Array(dst, wOffsetDst, hOffsetDst), width, height), None)
}

/// Copies `count` bytes between memory and an array starting at (`x`, `y`), row after row: the deprecated 1D
/// array copies continue on the next row at the end of one.
fn copy_linear(
    array: hipArray_const_t,
    x: usize,
    y: usize,
    memory: *const c_void,
    count: usize,
    to_array: bool,
    stream: Option<zlocm_cuda::CUstream>,
) -> hipError_t {
    let a = tri!(descriptor(array));
    let element = match a.Format {
        HIP_AD_FORMAT_UNSIGNED_INT8 | HIP_AD_FORMAT_SIGNED_INT8 => 1,
        HIP_AD_FORMAT_UNSIGNED_INT16 | HIP_AD_FORMAT_SIGNED_INT16 | HIP_AD_FORMAT_HALF => 2,
        _ => 4,
    } * a.NumChannels.max(1) as usize;
    let row = a.Width * element;
    let (mut x, mut y, mut done) = (x, y, 0);
    while done < count {
        if x >= row {
            return hipErrorInvalidValue;
        }
        let n = (row - x).min(count - done);
        let p = (memory as usize + done) as *const c_void;
        let c = if to_array {
            copy(Side::Memory(p, n), Side::Array(array, x, y), n, 1)
        } else {
            copy(Side::Array(array, x, y), Side::Memory(p, n), n, 1)
        };
        let r = run(&c, stream);
        if r != hipSuccess {
            return r;
        }
        done += n;
        (x, y) = (0, y + 1);
    }
    hipSuccess
}

pub unsafe fn hipMemcpyToArray(
    dst: hipArray_t,
    wOffset: usize,
    hOffset: usize,
    src: *const c_void,
    count: usize,
    _kind: hipMemcpyKind,
) -> hipError_t {
    copy_linear(dst, wOffset, hOffset, src, count, true, None)
}

pub unsafe fn hipMemcpyFromArray(
    dst: *mut c_void,
    srcArray: hipArray_const_t,
    wOffset: usize,
    hOffset: usize,
    count: usize,
    _kind: hipMemcpyKind,
) -> hipError_t {
    copy_linear(srcArray, wOffset, hOffset, dst, count, false, None)
}

pub unsafe fn hipMemcpyFromArray_spt(
    dst: *mut c_void,
    src: hipArray_const_t,
    wOffsetSrc: usize,
    hOffset: usize,
    count: usize,
    _kind: hipMemcpyKind,
) -> hipError_t {
    let s = per_thread(std::ptr::null_mut());
    let r = copy_linear(src, wOffsetSrc, hOffset, dst, count, false, Some(s));
    if r != hipSuccess {
        return r;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuStreamSynchronize)(s));
    hipSuccess
}

pub unsafe fn hipMemcpyAtoA(
    dstArray: hipArray_t,
    dstOffset: usize,
    srcArray: hipArray_t,
    srcOffset: usize,
    ByteCount: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyAtoA_v2)(dstArray.cast(), dstOffset, srcArray.cast(), srcOffset, ByteCount));
    hipSuccess
}

pub unsafe fn hipMemcpyAtoD(
    dstDevice: hipDeviceptr_t,
    srcArray: hipArray_t,
    srcOffset: usize,
    ByteCount: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyAtoD_v2)(dstDevice as usize as u64, srcArray.cast(), srcOffset, ByteCount));
    hipSuccess
}

pub unsafe fn hipMemcpyDtoA(
    dstArray: hipArray_t,
    dstOffset: usize,
    srcDevice: hipDeviceptr_t,
    ByteCount: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyDtoA_v2)(dstArray.cast(), dstOffset, srcDevice as usize as u64, ByteCount));
    hipSuccess
}

pub unsafe fn hipMemcpyAtoH(dst: *mut c_void, srcArray: hipArray_t, srcOffset: usize, count: usize) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyAtoH_v2)(dst, srcArray.cast(), srcOffset, count));
    hipSuccess
}

pub unsafe fn hipMemcpyAtoHAsync(
    dstHost: *mut c_void,
    srcArray: hipArray_t,
    srcOffset: usize,
    ByteCount: usize,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyAtoHAsync_v2)(dstHost, srcArray.cast(), srcOffset, ByteCount, stream.cast()));
    hipSuccess
}

pub unsafe fn hipMemcpyHtoA(
    dstArray: hipArray_t,
    dstOffset: usize,
    srcHost: *const c_void,
    count: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyHtoA_v2)(dstArray.cast(), dstOffset, srcHost, count));
    hipSuccess
}

pub unsafe fn hipMemcpyHtoAAsync(
    dstArray: hipArray_t,
    dstOffset: usize,
    srcHost: *const c_void,
    ByteCount: usize,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemcpyHtoAAsync_v2)(dstArray.cast(), dstOffset, srcHost, ByteCount, stream.cast()));
    hipSuccess
}

/// `hipArrayMapInfo` is `CUarrayMapInfo`: sparse array mappings pass through.
pub unsafe fn hipMemMapArrayAsync(mapInfoList: *mut hipArrayMapInfo, count: c_uint, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuMemMapArrayAsync)(mapInfoList.cast(), count, stream.cast()));
    hipSuccess
}

pub unsafe fn hipGraphicsSubResourceGetMappedArray(
    array: *mut hipArray_t,
    resource: hipGraphicsResource_t,
    arrayIndex: c_uint,
    mipLevel: c_uint,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphicsSubResourceGetMappedArray)(array.cast(), resource.cast(), arrayIndex, mipLevel));
    hipSuccess
}

pub unsafe fn hipGraphicsMapResources(
    count: c_int,
    resources: *mut hipGraphicsResource_t,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphicsMapResources)(count as c_uint, resources.cast(), stream.cast()));
    hipSuccess
}

pub unsafe fn hipGraphicsUnmapResources(
    count: c_int,
    resources: *mut hipGraphicsResource_t,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphicsUnmapResources)(count as c_uint, resources.cast(), stream.cast()));
    hipSuccess
}

pub unsafe fn hipGraphicsResourceGetMappedPointer(
    devPtr: *mut *mut c_void,
    size: *mut usize,
    resource: hipGraphicsResource_t,
) -> hipError_t {
    if devPtr.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuGraphicsResourceGetMappedPointer_v2)(&mut p, size, resource.cast()));
    unsafe { devPtr.write(p as usize as *mut c_void) };
    hipSuccess
}

pub unsafe fn hipGraphicsUnregisterResource(resource: hipGraphicsResource_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphicsUnregisterResource)(resource.cast()));
    hipSuccess
}

/// One operand of a batched 3D copy, as (memory type, host, device, array, x in bytes, y, z, pitch, height).
type Operand = (c_uint, *const c_void, u64, CUarray, usize, usize, usize, usize, usize);

fn operand(o: &hipMemcpy3DOperand, element: usize, extent: &hipExtent) -> Result<Operand, hipError_t> {
    // SAFETY: the type says which member of the union is set.
    unsafe {
        match o.type_ {
            hipMemcpyOperandTypePointer => {
                let p = o.op.ptr;
                let (t, h, dv) = place(p.ptr);
                let row = if p.rowLength == 0 { extent.width } else { p.rowLength };
                let layer = if p.layerHeight == 0 { extent.height } else { p.layerHeight };
                Ok((t, h, dv, std::ptr::null_mut(), 0, 0, 0, row * element, layer))
            }
            hipMemcpyOperandTypeArray => {
                let a = o.op.array;
                let (x, y, z) = (a.offset.x * element, a.offset.y, a.offset.z);
                Ok((memory_type::ARRAY, std::ptr::null(), 0, a.array.cast(), x, y, z, 0, 0))
            }
            _ => Err(hipErrorInvalidValue),
        }
    }
}

/// Batched 3D copies, one CUDA 3D copy each. Extents and offsets are in elements: the array's for an array
/// operand, bytes between two pointers.
pub unsafe fn hipMemcpy3DBatchAsync(
    numOps: usize,
    opList: *mut hipMemcpy3DBatchOp,
    failIdx: *mut usize,
    _flags: c_ulonglong,
    stream: hipStream_t,
) -> hipError_t {
    if opList.is_null() && numOps > 0 {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    for k in 0..numOps {
        let op = unsafe { &*opList.add(k) };
        let element = [&op.src, &op.dst]
            .into_iter()
            .find(|o| o.type_ == hipMemcpyOperandTypeArray)
            .map(|o| unsafe { o.op.array.array })
            .and_then(|a| descriptor(a).ok())
            .map(|a| {
                (match a.Format {
                    HIP_AD_FORMAT_UNSIGNED_INT8 | HIP_AD_FORMAT_SIGNED_INT8 => 1,
                    HIP_AD_FORMAT_UNSIGNED_INT16 | HIP_AD_FORMAT_SIGNED_INT16 | HIP_AD_FORMAT_HALF => 2,
                    _ => 4,
                }) * a.NumChannels.max(1) as usize
            })
            .unwrap_or(1);
        let fail = |e: hipError_t| {
            if !failIdx.is_null() {
                unsafe { failIdx.write(k) };
            }
            e
        };
        let (s, t) = match (operand(&op.src, element, &op.extent), operand(&op.dst, element, &op.extent)) {
            (Ok(s), Ok(t)) => (s, t),
            _ => return fail(hipErrorInvalidValue),
        };
        let c = Memcpy3D {
            src_x_in_bytes: s.4,
            src_y: s.5,
            src_z: s.6,
            src_lod: 0,
            src_memory_type: s.0,
            src_host: s.1,
            src_device: s.2,
            src_array: s.3,
            reserved0: std::ptr::null_mut(),
            src_pitch: s.7,
            src_height: s.8,
            dst_x_in_bytes: t.4,
            dst_y: t.5,
            dst_z: t.6,
            dst_lod: 0,
            dst_memory_type: t.0,
            dst_host: t.1.cast_mut(),
            dst_device: t.2,
            dst_array: t.3,
            reserved1: std::ptr::null_mut(),
            dst_pitch: t.7,
            dst_height: t.8,
            width_in_bytes: op.extent.width * element,
            height: op.extent.height.max(1),
            depth: op.extent.depth.max(1),
        };
        let r = unsafe { (d.cuMemcpy3DAsync_v2)(&c, stream.cast()) };
        if r != 0 {
            return fail(ctx::hip(r));
        }
    }
    hipSuccess
}

/// The widest 1D texture over linear memory of `desc`'s format: CUDA's limit for the device.
pub unsafe fn hipDeviceGetTexture1DLinearMaxWidth(
    max_width: *mut usize,
    desc: *const hipChannelFormatDesc,
    device: c_int,
) -> hipError_t {
    let Some(desc) = (unsafe { desc.as_ref() }) else { return hipErrorInvalidValue };
    if max_width.is_null() {
        return hipErrorInvalidValue;
    }
    let (f, channels) = tri!(format(desc));
    tri!(ctx::check_device(device));
    let d = tri!(ctx::bind());
    cu!((d.cuDeviceGetTexture1DLinearMaxWidth)(max_width, f as c_int, channels, device));
    hipSuccess
}

/// No texture object can exist (creating one is not supported): destroying none succeeds.
pub unsafe fn hipDestroyTextureObject(t: hipTextureObject_t) -> hipError_t {
    if t.is_null() { hipSuccess } else { hipErrorInvalidValue }
}

/// The same as `hipDestroyTextureObject`.
pub unsafe fn hipTexObjectDestroy(t: hipTextureObject_t) -> hipError_t {
    unsafe { hipDestroyTextureObject(t) }
}

/// No surface object can exist (creating one is not supported): destroying none succeeds.
pub unsafe fn hipDestroySurfaceObject(s: hipSurfaceObject_t) -> hipError_t {
    if s.is_null() { hipSuccess } else { hipErrorInvalidValue }
}
