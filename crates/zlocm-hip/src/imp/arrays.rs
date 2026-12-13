//! Arrays and mipmapped arrays, as CUDA arrays: `hipArray_t` is a `CUarray`, and HIP's array descriptors, formats
//! and flags are CUDA's. Copies to and from arrays are CUDA 2D copies with an array side; array offsets and widths
//! are in bytes, as in CUDA's runtime API.

use super::conv::{per_thread, sync_per_thread};
use super::copy::{End, copy_2d, copy_3d};
use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uint, c_ulonglong, c_void};
use zlocm_cuda::{CUarray, Memcpy2D};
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

/// Bytes of one element of an array described by `a`: its format's, times its channels.
pub(crate) fn element_bytes(a: &HIP_ARRAY3D_DESCRIPTOR) -> usize {
    let bytes = match a.Format {
        HIP_AD_FORMAT_UNSIGNED_INT8 | HIP_AD_FORMAT_SIGNED_INT8 => 1,
        HIP_AD_FORMAT_UNSIGNED_INT16 | HIP_AD_FORMAT_SIGNED_INT16 | HIP_AD_FORMAT_HALF => 2,
        _ => 4,
    };
    bytes * a.NumChannels.max(1) as usize
}

pub(crate) fn descriptor(array: hipArray_const_t) -> Result<HIP_ARRAY3D_DESCRIPTOR, hipError_t> {
    let d = ctx::bind()?;
    let mut desc = HIP_ARRAY3D_DESCRIPTOR::default();
    // SAFETY: CUDA_ARRAY3D_DESCRIPTOR is HIP_ARRAY3D_DESCRIPTOR.
    ctx::check(unsafe { (d.cuArray3DGetDescriptor_v2)((&raw mut desc).cast(), array as CUarray) })?;
    Ok(desc)
}

pub unsafe fn hipArrayCreate(
    pHandle: Option<&mut hipArray_t>,
    pAllocateArray: *const HIP_ARRAY_DESCRIPTOR,
) -> hipError_t {
    // As CLR's: a null descriptor first, then the capture check.
    if pAllocateArray.is_null() {
        return hipErrorInvalidValue;
    }
    let _capture = tri!(super::capture::supported());
    let Some(pHandle) = pHandle else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuArrayCreate_v2)(std::ptr::from_mut(pHandle).cast(), pAllocateArray.cast()));
    hipSuccess
}

pub unsafe fn hipArray3DCreate(
    array: Option<&mut hipArray_t>,
    pAllocateArray: *const HIP_ARRAY3D_DESCRIPTOR,
) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    let Some(array) = array else { return hipErrorInvalidValue };
    if pAllocateArray.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuArray3DCreate_v2)(std::ptr::from_mut(array).cast(), pAllocateArray.cast()));
    hipSuccess
}

pub unsafe fn hipArrayDestroy(array: hipArray_t) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    let d = tri!(ctx::bind());
    cu!((d.cuArrayDestroy)(array.cast()));
    hipSuccess
}

pub unsafe fn hipFreeArray(array: hipArray_t) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    unsafe { hipArrayDestroy(array) }
}

pub unsafe fn hipArrayGetDescriptor(
    pArrayDescriptor: Option<&mut HIP_ARRAY_DESCRIPTOR>,
    array: hipArray_t,
) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    let Some(pArrayDescriptor) = pArrayDescriptor else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuArrayGetDescriptor_v2)(std::ptr::from_mut(pArrayDescriptor).cast(), array.cast()));
    hipSuccess
}

pub unsafe fn hipArray3DGetDescriptor(
    pArrayDescriptor: Option<&mut HIP_ARRAY3D_DESCRIPTOR>,
    array: hipArray_t,
) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    let Some(pArrayDescriptor) = pArrayDescriptor else { return hipErrorInvalidValue };
    *pArrayDescriptor = tri!(descriptor(array));
    hipSuccess
}

pub unsafe fn hipArrayGetInfo(
    desc: *mut hipChannelFormatDesc,
    extent: *mut hipExtent,
    flags: *mut c_uint,
    array: hipArray_t,
) -> hipError_t {
    let _capture = tri!(super::capture::supported());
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

pub unsafe fn hipGetChannelDesc(desc: Option<&mut hipChannelFormatDesc>, array: hipArray_const_t) -> hipError_t {
    let Some(desc) = desc else { return hipErrorInvalidValue };
    let a = tri!(descriptor(array));
    *desc = channel_desc(a.Format, a.NumChannels);
    hipSuccess
}

/// The description of `x`, `y`, `z`, `w` bits per channel of kind `f`; computes, so it never fails.
pub fn hipCreateChannelDesc(x: c_int, y: c_int, z: c_int, w: c_int, f: hipChannelFormatKind) -> hipChannelFormatDesc {
    hipChannelFormatDesc { x, y, z, w, f }
}

pub(super) fn array_3d(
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
    array: Option<&mut hipArray_t>,
    desc: Option<&hipChannelFormatDesc>,
    width: usize,
    height: usize,
    flags: c_uint,
) -> hipError_t {
    // As CLR's: null arguments first, then the capture check.
    let (Some(array), Some(desc)) = (array, desc) else { return hipErrorInvalidValue };
    let _capture = tri!(super::capture::supported());
    let a = tri!(array_3d(desc, hipExtent { width, height, depth: 0 }, flags));
    unsafe { hipArray3DCreate(Some(array), &a) }
}

pub unsafe fn hipMalloc3DArray(
    array: Option<&mut hipArray_t>,
    desc: Option<&hipChannelFormatDesc>,
    extent: hipExtent,
    flags: c_uint,
) -> hipError_t {
    // As CLR's: null arguments first, then the capture check.
    let (Some(array), Some(desc)) = (array, desc) else { return hipErrorInvalidValue };
    let _capture = tri!(super::capture::supported());
    let a = tri!(array_3d(desc, extent, flags));
    unsafe { hipArray3DCreate(Some(array), &a) }
}

pub unsafe fn hipMipmappedArrayCreate(
    pHandle: Option<&mut hipMipmappedArray_t>,
    pMipmappedArrayDesc: Option<&mut HIP_ARRAY3D_DESCRIPTOR>,
    numMipmapLevels: c_uint,
) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    let Some(pHandle) = pHandle else { return hipErrorInvalidValue };
    let Some(pMipmappedArrayDesc) = pMipmappedArrayDesc else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMipmappedArrayCreate)(
        std::ptr::from_mut(pHandle).cast(),
        std::ptr::from_mut(pMipmappedArrayDesc).cast(),
        numMipmapLevels
    ));
    hipSuccess
}

pub unsafe fn hipMallocMipmappedArray(
    mipmappedArray: Option<&mut hipMipmappedArray_t>,
    desc: Option<&hipChannelFormatDesc>,
    extent: hipExtent,
    numLevels: c_uint,
    flags: c_uint,
) -> hipError_t {
    // As CLR's: null arguments first, then the capture check.
    let (Some(mipmappedArray), Some(desc)) = (mipmappedArray, desc) else { return hipErrorInvalidValue };
    let _capture = tri!(super::capture::supported());
    let mut a = tri!(array_3d(desc, extent, flags));
    unsafe { hipMipmappedArrayCreate(Some(mipmappedArray), Some(&mut a), numLevels) }
}

pub unsafe fn hipMipmappedArrayDestroy(hMipmappedArray: hipMipmappedArray_t) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    let d = tri!(ctx::bind());
    cu!((d.cuMipmappedArrayDestroy)(hMipmappedArray.cast()));
    hipSuccess
}

pub unsafe fn hipFreeMipmappedArray(mipmappedArray: hipMipmappedArray_t) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    unsafe { hipMipmappedArrayDestroy(mipmappedArray) }
}

pub unsafe fn hipMipmappedArrayGetLevel(
    pLevelArray: Option<&mut hipArray_t>,
    hMipMappedArray: hipMipmappedArray_t,
    level: c_uint,
) -> hipError_t {
    let Some(pLevelArray) = pLevelArray else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuMipmappedArrayGetLevel)(std::ptr::from_mut(pLevelArray).cast(), hMipMappedArray.cast(), level));
    hipSuccess
}

pub unsafe fn hipGetMipmappedArrayLevel(
    levelArray: Option<&mut hipArray_t>,
    mipmappedArray: hipMipmappedArray_const_t,
    level: c_uint,
) -> hipError_t {
    let _capture = tri!(super::capture::supported());
    unsafe { hipMipmappedArrayGetLevel(levelArray, mipmappedArray.cast_mut(), level) }
}

/// A memory end of a 2D copy: rows `pitch` bytes apart.
fn mem_end(p: *const c_void, pitch: usize) -> End {
    End::memory(p, pitch, 0)
}

/// An array end of a 2D copy: from byte `x` of row `y`.
fn array_end(a: hipArray_const_t, x: usize, y: usize) -> End {
    End::array(a as CUarray, x, y, 0)
}

fn run(c: &Memcpy2D, stream: Option<zlocm_cuda::CUstream>) -> hipError_t {
    let d = tri!(ctx::bind());
    match stream {
        Some(s) => {
            let r = crate::tracer::copy_2d(s, c, || ctx::hip(unsafe { (d.cuMemcpy2DAsync_v2)(c, s) }));
            if r != hipSuccess {
                return r;
            }
        }
        None => {
            let r = crate::tracer::copy_2d(std::ptr::null_mut(), c, || ctx::hip(unsafe { (d.cuMemcpy2D_v2)(c) }));
            if r != hipSuccess {
                return r;
            }
        }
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
    tri!(super::capture::capturing());
    run(&copy_2d(mem_end(src, spitch), array_end(dst, wOffset, hOffset), width, height), None)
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
    run(&copy_2d(mem_end(src, spitch), array_end(dst, wOffset, hOffset), width, height), Some(stream.cast()))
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
    tri!(super::capture::capturing());
    run(&copy_2d(array_end(src, wOffset, hOffset), mem_end(dst, dpitch), width, height), None)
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
    run(&copy_2d(array_end(src, wOffset, hOffset), mem_end(dst, dpitch), width, height), Some(stream.cast()))
}

/// The `_spt` copies run on the per-thread stream and wait for it.
fn on_per_thread(c: &Memcpy2D) -> hipError_t {
    sync_per_thread(|s| run(c, Some(s)))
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
    tri!(super::capture::capturing());
    on_per_thread(&copy_2d(mem_end(src, spitch), array_end(dst, wOffset, hOffset), width, height))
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
    run(&copy_2d(mem_end(src, spitch), array_end(dst, wOffset, hOffset), width, height), Some(per_thread(stream)))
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
    tri!(super::capture::capturing());
    on_per_thread(&copy_2d(array_end(src, wOffset, hOffset), mem_end(dst, dpitch), width, height))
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
    run(&copy_2d(array_end(src, wOffset, hOffset), mem_end(dst, dpitch), width, height), Some(per_thread(stream)))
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
    tri!(super::capture::capturing());
    run(&copy_2d(array_end(src, wOffsetSrc, hOffsetSrc), array_end(dst, wOffsetDst, hOffsetDst), width, height), None)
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
    let element = element_bytes(&a);
    let row = a.Width * element;
    let (mut x, mut y, mut done) = (x, y, 0);
    while done < count {
        if x >= row {
            return hipErrorInvalidValue;
        }
        let n = (row - x).min(count - done);
        let p = (memory as usize + done) as *const c_void;
        let c = if to_array {
            copy_2d(mem_end(p, n), array_end(array, x, y), n, 1)
        } else {
            copy_2d(array_end(array, x, y), mem_end(p, n), n, 1)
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
    tri!(super::capture::capturing());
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
    tri!(super::capture::capturing());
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
    tri!(super::capture::capturing());
    sync_per_thread(|s| copy_linear(src, wOffsetSrc, hOffset, dst, count, false, Some(s)))
}

pub unsafe fn hipMemcpyAtoA(
    dstArray: hipArray_t,
    dstOffset: usize,
    srcArray: hipArray_t,
    srcOffset: usize,
    ByteCount: usize,
) -> hipError_t {
    tri!(super::capture::capturing());
    let d = tri!(ctx::bind());
    crate::tracer::op(
        std::ptr::null_mut(),
        crate::tracer::OpId::Copy,
        || crate::tracer::kind::COPY_IMAGE,
        crate::tracer::Detail::None,
        || ctx::hip(unsafe { (d.cuMemcpyAtoA_v2)(dstArray.cast(), dstOffset, srcArray.cast(), srcOffset, ByteCount) }),
    )
}

pub unsafe fn hipMemcpyAtoD(
    dstDevice: hipDeviceptr_t,
    srcArray: hipArray_t,
    srcOffset: usize,
    ByteCount: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    crate::tracer::op(
        std::ptr::null_mut(),
        crate::tracer::OpId::Copy,
        || crate::tracer::kind::COPY_IMAGE_TO_BUFFER,
        crate::tracer::Detail::None,
        || {
            ctx::hip(unsafe {
                (d.cuMemcpyAtoD_v2)(super::conv::dptr(dstDevice), srcArray.cast(), srcOffset, ByteCount)
            })
        },
    )
}

pub unsafe fn hipMemcpyDtoA(
    dstArray: hipArray_t,
    dstOffset: usize,
    srcDevice: hipDeviceptr_t,
    ByteCount: usize,
) -> hipError_t {
    tri!(super::capture::capturing());
    let d = tri!(ctx::bind());
    crate::tracer::op(
        std::ptr::null_mut(),
        crate::tracer::OpId::Copy,
        || crate::tracer::kind::COPY_BUFFER_TO_IMAGE,
        crate::tracer::Detail::None,
        || {
            ctx::hip(unsafe {
                (d.cuMemcpyDtoA_v2)(dstArray.cast(), dstOffset, super::conv::dptr(srcDevice), ByteCount)
            })
        },
    )
}

pub unsafe fn hipMemcpyAtoH(dst: *mut c_void, srcArray: hipArray_t, srcOffset: usize, count: usize) -> hipError_t {
    tri!(super::capture::capturing());
    let d = tri!(ctx::bind());
    crate::tracer::op(
        std::ptr::null_mut(),
        crate::tracer::OpId::Copy,
        || crate::tracer::kind::READ_IMAGE,
        crate::tracer::Detail::None,
        || ctx::hip(unsafe { (d.cuMemcpyAtoH_v2)(dst, srcArray.cast(), srcOffset, count) }),
    )
}

pub unsafe fn hipMemcpyAtoHAsync(
    dstHost: *mut c_void,
    srcArray: hipArray_t,
    srcOffset: usize,
    ByteCount: usize,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    crate::tracer::op(
        stream.cast(),
        crate::tracer::OpId::Copy,
        || crate::tracer::kind::READ_IMAGE,
        crate::tracer::Detail::None,
        || ctx::hip(unsafe { (d.cuMemcpyAtoHAsync_v2)(dstHost, srcArray.cast(), srcOffset, ByteCount, stream.cast()) }),
    )
}

pub unsafe fn hipMemcpyHtoA(
    dstArray: hipArray_t,
    dstOffset: usize,
    srcHost: *const c_void,
    count: usize,
) -> hipError_t {
    tri!(super::capture::capturing());
    let d = tri!(ctx::bind());
    crate::tracer::op(
        std::ptr::null_mut(),
        crate::tracer::OpId::Copy,
        || crate::tracer::kind::WRITE_IMAGE,
        crate::tracer::Detail::None,
        || ctx::hip(unsafe { (d.cuMemcpyHtoA_v2)(dstArray.cast(), dstOffset, srcHost, count) }),
    )
}

pub unsafe fn hipMemcpyHtoAAsync(
    dstArray: hipArray_t,
    dstOffset: usize,
    srcHost: *const c_void,
    ByteCount: usize,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    crate::tracer::op(
        stream.cast(),
        crate::tracer::OpId::Copy,
        || crate::tracer::kind::WRITE_IMAGE,
        crate::tracer::Detail::None,
        || ctx::hip(unsafe { (d.cuMemcpyHtoAAsync_v2)(dstArray.cast(), dstOffset, srcHost, ByteCount, stream.cast()) }),
    )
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
    devPtr: Option<&mut *mut c_void>,
    size: *mut usize,
    resource: hipGraphicsResource_t,
) -> hipError_t {
    let Some(devPtr) = devPtr else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuGraphicsResourceGetMappedPointer_v2)(&mut p, size, resource.cast()));
    *devPtr = super::conv::hip_ptr(p);
    hipSuccess
}

pub unsafe fn hipGraphicsUnregisterResource(resource: hipGraphicsResource_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphicsUnregisterResource)(resource.cast()));
    hipSuccess
}

/// One operand of a batched 3D copy, whose elements are `element` bytes.
fn operand(o: &hipMemcpy3DOperand, element: usize, extent: &hipExtent) -> Result<End, hipError_t> {
    // SAFETY: the type says which member of the union is set.
    unsafe {
        match o.type_ {
            hipMemcpyOperandTypePointer => {
                let p = o.op.ptr;
                let row = if p.rowLength == 0 { extent.width } else { p.rowLength };
                let layer = if p.layerHeight == 0 { extent.height } else { p.layerHeight };
                Ok(End::memory(p.ptr, row * element, layer))
            }
            hipMemcpyOperandTypeArray => {
                let a = o.op.array;
                Ok(End::array(a.array.cast(), a.offset.x * element, a.offset.y, a.offset.z))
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
            .map(|a| element_bytes(&a))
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
        let e = &op.extent;
        let c = copy_3d(s, t, e.width * element, e.height.max(1), e.depth.max(1));
        let r = crate::tracer::copy_3d(stream.cast(), &c, || {
            ctx::hip(unsafe { (d.cuMemcpy3DAsync_v2)(&c, stream.cast()) })
        });
        if r != hipSuccess {
            return fail(r);
        }
    }
    hipSuccess
}

/// The widest 1D texture over linear memory of `desc`'s format: CUDA's limit for the device.
pub fn hipDeviceGetTexture1DLinearMaxWidth(
    max_width: Option<&mut usize>,
    desc: Option<&hipChannelFormatDesc>,
    device: c_int,
) -> hipError_t {
    let Some(max_width) = max_width else { return hipErrorInvalidValue };
    let Some(desc) = desc else { return hipErrorInvalidValue };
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
    if s.is_null() {
        return hipSuccess;
    }
    // As CLR's: refused during a capture CLR refuses it in, before the object is looked at.
    tri!(super::capture::refused());
    hipErrorInvalidValue
}
