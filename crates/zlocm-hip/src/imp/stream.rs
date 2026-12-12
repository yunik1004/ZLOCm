//! Streams and events, passed through as CUDA streams and events: creation flags (non-blocking; blocking sync,
//! disable timing, interprocess) have the same bits in both APIs.

use super::conv::{dptr, per_thread};
use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uint, c_ulonglong, c_void};
use zlocm_hip_sys::*;

pub unsafe fn hipStreamCreate(stream: *mut hipStream_t) -> hipError_t {
    unsafe { hipStreamCreateWithFlags(stream, 0) }
}

pub unsafe fn hipStreamCreateWithFlags(stream: *mut hipStream_t, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamCreate)(stream.cast(), flags));
    hipSuccess
}

pub unsafe fn hipStreamCreateWithPriority(stream: *mut hipStream_t, flags: c_uint, priority: c_int) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamCreateWithPriority)(stream.cast(), flags, priority));
    hipSuccess
}

pub unsafe fn hipStreamDestroy(stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamDestroy_v2)(stream.cast()));
    // Its CU mask goes with it (CUDA may reuse the stream's address).
    CU_MASKS.lock().unwrap().retain(|(s, _)| *s != stream as usize);
    hipSuccess
}

pub unsafe fn hipStreamSynchronize(stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamSynchronize)(stream.cast()));
    hipSuccess
}

pub unsafe fn hipStreamQuery(stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    ctx::hip(unsafe { (d.cuStreamQuery)(stream.cast()) })
}

pub unsafe fn hipStreamWaitEvent(stream: hipStream_t, event: hipEvent_t, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamWaitEvent)(stream.cast(), event.cast(), flags));
    hipSuccess
}

pub unsafe fn hipStreamGetPriority(stream: hipStream_t, priority: *mut c_int) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamGetPriority)(stream.cast(), priority));
    hipSuccess
}

pub unsafe fn hipStreamGetFlags(stream: hipStream_t, flags: *mut c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamGetFlags)(stream.cast(), flags));
    hipSuccess
}

/// The device of the stream's context; the null stream's is the current device.
pub unsafe fn hipStreamGetDevice(stream: hipStream_t, device: Option<&mut hipDevice_t>) -> hipError_t {
    let Some(device) = device else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let found = if stream.is_null() {
        ctx::current()
    } else {
        let mut c = std::ptr::null_mut();
        cu!((d.cuStreamGetCtx)(stream.cast(), &mut c));
        match ctx::device_of(c) {
            Some(dev) => dev,
            None => return hipErrorContextIsDestroyed,
        }
    };
    *device = found;
    hipSuccess
}

pub unsafe fn hipEventCreate(event: *mut hipEvent_t) -> hipError_t {
    unsafe { hipEventCreateWithFlags(event, 0) }
}

pub unsafe fn hipEventCreateWithFlags(event: *mut hipEvent_t, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuEventCreate)(event.cast(), flags & 0x7));
    hipSuccess
}

pub unsafe fn hipEventRecord(event: hipEvent_t, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuEventRecord)(event.cast(), stream.cast()));
    hipSuccess
}

pub unsafe fn hipEventSynchronize(event: hipEvent_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuEventSynchronize)(event.cast()));
    hipSuccess
}

pub unsafe fn hipEventQuery(event: hipEvent_t) -> hipError_t {
    let d = tri!(ctx::bind());
    ctx::hip(unsafe { (d.cuEventQuery)(event.cast()) })
}

pub unsafe fn hipEventElapsedTime(ms: *mut f32, start: hipEvent_t, stop: hipEvent_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuEventElapsedTime)(ms, start.cast(), stop.cast()));
    hipSuccess
}

pub unsafe fn hipEventDestroy(event: hipEvent_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuEventDestroy_v2)(event.cast()));
    hipSuccess
}

// Capture statuses and modes have the same values in both APIs.

pub unsafe fn hipStreamIsCapturing(stream: hipStream_t, pCaptureStatus: *mut hipStreamCaptureStatus) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamIsCapturing)(stream.cast(), pCaptureStatus));
    hipSuccess
}

pub unsafe fn hipStreamGetCaptureInfo(
    stream: hipStream_t,
    pCaptureStatus: *mut hipStreamCaptureStatus,
    pId: *mut c_ulonglong,
) -> hipError_t {
    let d = tri!(ctx::bind());
    use std::ptr::null_mut as n;
    cu!((d.cuStreamGetCaptureInfo_v3)(stream.cast(), pCaptureStatus, pId, n(), n(), n(), n()));
    hipSuccess
}

pub unsafe fn hipThreadExchangeStreamCaptureMode(mode: *mut hipStreamCaptureMode) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuThreadExchangeStreamCaptureMode)(mode));
    hipSuccess
}

pub unsafe fn hipLaunchHostFunc(stream: hipStream_t, fn_: hipHostFn_t, userData: *mut c_void) -> hipError_t {
    if fn_.is_none() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuLaunchHostFunc)(stream.cast(), fn_, userData));
    hipSuccess
}

pub unsafe fn hipLaunchHostFunc_spt(stream: hipStream_t, fn_: hipHostFn_t, userData: *mut c_void) -> hipError_t {
    unsafe { hipLaunchHostFunc(per_thread(stream).cast(), fn_, userData) }
}

pub unsafe fn hipStreamAddCallback(
    stream: hipStream_t,
    callback: hipStreamCallback_t,
    userData: *mut c_void,
    flags: c_uint,
) -> hipError_t {
    let Some(cb) = callback else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // The callback's stream and status arguments are CUDA's, which are HIP's.
    // SAFETY: the two function types differ only in the names of their pointer and integer arguments.
    let cb: unsafe extern "C" fn(zlocm_cuda::CUstream, zlocm_cuda::CUresult, *mut c_void) =
        unsafe { std::mem::transmute(cb) };
    cu!((d.cuStreamAddCallback)(stream.cast(), Some(cb), userData, flags));
    hipSuccess
}

pub unsafe fn hipStreamAddCallback_spt(
    stream: hipStream_t,
    callback: hipStreamCallback_t,
    userData: *mut c_void,
    flags: c_uint,
) -> hipError_t {
    unsafe { hipStreamAddCallback(per_thread(stream).cast(), callback, userData, flags) }
}

/// HIP's wait conditions (Gte, Eq, And, Nor) and a pointer are required, as AMD's runtime checks.
fn wait_checked(ptr: *mut c_void, flags: c_uint) -> Result<(), hipError_t> {
    if ptr.is_null() || flags > hipStreamWaitValueNor { Err(hipErrorInvalidValue) } else { Ok(()) }
}

/// Waits CUDA's own wait does (with an and's mask folded into its value), else `wait::poll`'s.
pub unsafe fn hipStreamWaitValue32(
    stream: hipStream_t,
    ptr: *mut c_void,
    value: u32,
    flags: c_uint,
    mask: u32,
) -> hipError_t {
    tri!(wait_checked(ptr, flags));
    tri!(super::wait::ready());
    if !super::wait::native(flags, mask as u64, u32::MAX as u64) {
        // SAFETY: the caller's memory, as the API requires.
        return unsafe { super::wait::poll(stream, ptr, value as u64, mask as u64, flags, false) };
    }
    let v = if flags == hipStreamWaitValueAnd { value & mask } else { value };
    let d = tri!(ctx::bind());
    cu!((d.cuStreamWaitValue32_v2)(stream.cast(), dptr(ptr), v, flags));
    hipSuccess
}

/// As `hipStreamWaitValue32`.
pub unsafe fn hipStreamWaitValue64(
    stream: hipStream_t,
    ptr: *mut c_void,
    value: u64,
    flags: c_uint,
    mask: u64,
) -> hipError_t {
    tri!(wait_checked(ptr, flags));
    tri!(super::wait::ready());
    if !super::wait::native(flags, mask, u64::MAX) {
        // SAFETY: the caller's memory, as the API requires.
        return unsafe { super::wait::poll(stream, ptr, value, mask, flags, true) };
    }
    let v = if flags == hipStreamWaitValueAnd { value & mask } else { value };
    let d = tri!(ctx::bind());
    cu!((d.cuStreamWaitValue64_v2)(stream.cast(), dptr(ptr), v, flags));
    hipSuccess
}

pub unsafe fn hipStreamWriteValue32(stream: hipStream_t, ptr: *mut c_void, value: u32, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamWriteValue32_v2)(stream.cast(), dptr(ptr), value, flags));
    hipSuccess
}

pub unsafe fn hipStreamWriteValue64(stream: hipStream_t, ptr: *mut c_void, value: u64, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamWriteValue64_v2)(stream.cast(), dptr(ptr), value, flags));
    hipSuccess
}

/// The parameters are `CUstreamBatchMemOpParams`: the same 48-byte union with the same operation numbers.
pub unsafe fn hipStreamBatchMemOp(
    stream: hipStream_t,
    count: c_uint,
    paramArray: *mut hipStreamBatchMemOpParams,
    flags: c_uint,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamBatchMemOp_v2)(stream.cast(), count, paramArray.cast(), flags));
    hipSuccess
}

pub unsafe fn hipStreamBeginCapture(stream: hipStream_t, mode: hipStreamCaptureMode) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamBeginCapture_v2)(stream.cast(), mode));
    hipSuccess
}

pub unsafe fn hipStreamBeginCapture_spt(stream: hipStream_t, mode: hipStreamCaptureMode) -> hipError_t {
    unsafe { hipStreamBeginCapture(per_thread(stream).cast(), mode) }
}

/// Edge data (`hipGraphEdgeData`, the same 8 bytes as `CUgraphEdgeData`) passes through.
pub unsafe fn hipStreamBeginCaptureToGraph(
    stream: hipStream_t,
    graph: hipGraph_t,
    dependencies: *const hipGraphNode_t,
    dependencyData: *const hipGraphEdgeData,
    numDependencies: usize,
    mode: hipStreamCaptureMode,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamBeginCaptureToGraph)(
        stream.cast(),
        graph.cast(),
        dependencies.cast(),
        dependencyData.cast(),
        numDependencies,
        mode
    ));
    hipSuccess
}

pub unsafe fn hipStreamEndCapture(stream: hipStream_t, pGraph: *mut hipGraph_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamEndCapture)(stream.cast(), pGraph.cast()));
    hipSuccess
}

pub unsafe fn hipStreamEndCapture_spt(stream: hipStream_t, pGraph: *mut hipGraph_t) -> hipError_t {
    unsafe { hipStreamEndCapture(per_thread(stream).cast(), pGraph) }
}

pub unsafe fn hipStreamIsCapturing_spt(stream: hipStream_t, pCaptureStatus: *mut hipStreamCaptureStatus) -> hipError_t {
    unsafe { hipStreamIsCapturing(per_thread(stream).cast(), pCaptureStatus) }
}

pub unsafe fn hipStreamGetCaptureInfo_spt(
    stream: hipStream_t,
    pCaptureStatus: *mut hipStreamCaptureStatus,
    pId: *mut c_ulonglong,
) -> hipError_t {
    unsafe { hipStreamGetCaptureInfo(per_thread(stream).cast(), pCaptureStatus, pId) }
}

pub unsafe fn hipStreamGetCaptureInfo_v2(
    stream: hipStream_t,
    captureStatus_out: *mut hipStreamCaptureStatus,
    id_out: *mut c_ulonglong,
    graph_out: *mut hipGraph_t,
    dependencies_out: *mut *const hipGraphNode_t,
    numDependencies_out: *mut usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamGetCaptureInfo_v2)(
        stream.cast(),
        captureStatus_out,
        id_out,
        graph_out.cast(),
        dependencies_out.cast(),
        numDependencies_out
    ));
    hipSuccess
}

pub unsafe fn hipStreamGetCaptureInfo_v2_spt(
    stream: hipStream_t,
    captureStatus_out: *mut hipStreamCaptureStatus,
    id_out: *mut c_ulonglong,
    graph_out: *mut hipGraph_t,
    dependencies_out: *mut *const hipGraphNode_t,
    numDependencies_out: *mut usize,
) -> hipError_t {
    unsafe {
        hipStreamGetCaptureInfo_v2(
            per_thread(stream).cast(),
            captureStatus_out,
            id_out,
            graph_out,
            dependencies_out,
            numDependencies_out,
        )
    }
}

pub unsafe fn hipStreamUpdateCaptureDependencies(
    stream: hipStream_t,
    dependencies: *mut hipGraphNode_t,
    numDependencies: usize,
    flags: c_uint,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamUpdateCaptureDependencies)(stream.cast(), dependencies.cast(), numDependencies, flags));
    hipSuccess
}

/// Launch attribute numbers and the 64-byte value union are CUDA's.
pub unsafe fn hipStreamGetAttribute(
    stream: hipStream_t,
    attr: hipLaunchAttributeID,
    value_out: *mut hipLaunchAttributeValue,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamGetAttribute)(stream.cast(), attr as c_int, value_out.cast()));
    hipSuccess
}

pub unsafe fn hipStreamSetAttribute(
    stream: hipStream_t,
    attr: hipLaunchAttributeID,
    value: *const hipLaunchAttributeValue,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamSetAttribute)(stream.cast(), attr as c_int, value.cast()));
    hipSuccess
}

pub unsafe fn hipStreamCopyAttributes(dst: hipStream_t, src: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamCopyAttributes)(dst.cast(), src.cast()));
    hipSuccess
}

pub unsafe fn hipStreamGetId(stream: hipStream_t, streamId: Option<&mut c_ulonglong>) -> hipError_t {
    let Some(streamId) = streamId else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuStreamGetId)(stream.cast(), std::ptr::from_mut(streamId).cast()));
    hipSuccess
}

/// The device of a stream, or -1 for an invalid one.
pub unsafe fn hipGetStreamDeviceId(stream: hipStream_t) -> c_int {
    let mut device = -1;
    if unsafe { hipStreamGetDevice(stream, Some(&mut device)) } != hipSuccess {
        return -1;
    }
    device
}

/// A stream for a CU mask. NVIDIA has no way to confine a stream to some SMs, so the mask is kept only to be read
/// back.
pub unsafe fn hipExtStreamCreateWithCUMask(
    stream: *mut hipStream_t,
    cuMaskSize: u32,
    cuMask: *const u32,
) -> hipError_t {
    if stream.is_null() || (cuMaskSize > 0 && cuMask.is_null()) {
        return hipErrorInvalidValue;
    }
    let r = unsafe { hipStreamCreate(stream) };
    if r == hipSuccess {
        let mask = unsafe { std::slice::from_raw_parts(cuMask, cuMaskSize as usize) }.to_vec();
        CU_MASKS.lock().unwrap().push((unsafe { *stream } as usize, mask));
    }
    r
}

/// CU masks given at stream creation, by stream.
static CU_MASKS: std::sync::Mutex<Vec<(usize, Vec<u32>)>> = std::sync::Mutex::new(Vec::new());

/// The CU mask of a stream: the one it was created with, or every CU.
pub unsafe fn hipExtStreamGetCUMask(stream: hipStream_t, cuMaskSize: u32, cuMask: Option<&mut u32>) -> hipError_t {
    let Some(cuMask) = cuMask else { return hipErrorInvalidValue };
    let out = unsafe { std::slice::from_raw_parts_mut(cuMask, cuMaskSize as usize) };
    out.fill(0);
    let masks = CU_MASKS.lock().unwrap();
    if let Some((_, m)) = masks.iter().rev().find(|(s, _)| *s == stream as usize) {
        for (o, v) in out.iter_mut().zip(m) {
            *o = *v;
        }
        return hipSuccess;
    }
    let mut n = 0;
    let r = super::hipDeviceGetAttribute(Some(&mut n), hipDeviceAttributeMultiprocessorCount, ctx::current());
    if r != hipSuccess {
        return r;
    }
    for k in 0..n.max(0) as usize {
        if let Some(o) = out.get_mut(k / 32) {
            *o |= 1 << (k % 32);
        }
    }
    hipSuccess
}

pub unsafe fn hipStreamSynchronize_spt(stream: hipStream_t) -> hipError_t {
    unsafe { hipStreamSynchronize(per_thread(stream).cast()) }
}

pub unsafe fn hipStreamQuery_spt(stream: hipStream_t) -> hipError_t {
    unsafe { hipStreamQuery(per_thread(stream).cast()) }
}

pub unsafe fn hipStreamWaitEvent_spt(stream: hipStream_t, event: hipEvent_t, flags: c_uint) -> hipError_t {
    unsafe { hipStreamWaitEvent(per_thread(stream).cast(), event, flags) }
}

pub unsafe fn hipStreamGetFlags_spt(stream: hipStream_t, flags: *mut c_uint) -> hipError_t {
    unsafe { hipStreamGetFlags(per_thread(stream).cast(), flags) }
}

pub unsafe fn hipStreamGetPriority_spt(stream: hipStream_t, priority: *mut c_int) -> hipError_t {
    unsafe { hipStreamGetPriority(per_thread(stream).cast(), priority) }
}

pub unsafe fn hipEventRecord_spt(event: hipEvent_t, stream: hipStream_t) -> hipError_t {
    unsafe { hipEventRecord(event, per_thread(stream).cast()) }
}

/// `hipEventRecordDefault` and `hipEventRecordExternal` are CUDA's 0 and 1.
pub unsafe fn hipEventRecordWithFlags(event: hipEvent_t, stream: hipStream_t, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuEventRecordWithFlags)(event.cast(), stream.cast(), flags));
    hipSuccess
}
