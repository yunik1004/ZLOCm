//! Streams and events, passed through as CUDA streams and events: creation flags (non-blocking; blocking sync,
//! disable timing, interprocess) have the same bits in both APIs.

use super::conv::{dptr, per_thread};
use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uint, c_ulonglong, c_void};
use zlocm_hip_sys::*;

pub unsafe fn hipStreamCreate(stream: *mut hipStream_t) -> hipError_t {
    unsafe { hipStreamCreateWithFlags(stream, 0) }
}

/// HIP's stream priorities (CLR's `hip::Stream::Priority`): high, normal (every stream's but those created with a
/// priority), low; `hipDeviceGetStreamPriorityRange` reports low and high.
const HIGH: c_int = -1;
const LOW: c_int = 1;

/// The CUDA priority of a HIP one: low is CUDA's least, high its greatest, normal halfway, so that the three keep
/// their order.
fn cuda_priority(d: &zlocm_cuda::Driver, priority: c_int) -> Result<c_int, hipError_t> {
    let (mut least, mut greatest) = (0, 0);
    ctx::check(unsafe { (d.cuCtxGetStreamPriorityRange)(&mut least, &mut greatest) })?;
    Ok(match priority {
        HIGH => greatest,
        LOW => least,
        _ => (least + greatest) / 2,
    })
}

/// As CLR's `ihipStreamCreate`: only the default and non-blocking flags; at normal priority.
pub unsafe fn hipStreamCreateWithFlags(stream: *mut hipStream_t, flags: c_uint) -> hipError_t {
    unsafe { hipStreamCreateWithPriority(stream, flags, 0) }
}

/// As CLR's: a priority at or above high is high, at or below low is low, between is normal.
pub unsafe fn hipStreamCreateWithPriority(stream: *mut hipStream_t, flags: c_uint, priority: c_int) -> hipError_t {
    if stream.is_null() || (flags != hipStreamDefault && flags != hipStreamNonBlocking) {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let priority = if priority <= HIGH {
        HIGH
    } else if priority >= LOW {
        LOW
    } else {
        0
    };
    cu!((d.cuStreamCreateWithPriority)(stream.cast(), flags, tri!(cuda_priority(d, priority))));
    super::reset::stream_created(unsafe { *stream }.cast());
    hipSuccess
}

pub unsafe fn hipStreamDestroy(stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamDestroy_v2)(stream.cast()));
    super::reset::stream_destroyed(stream.cast());
    super::capture::ended(stream as usize);
    // Its CU mask goes with it (CUDA may reuse the stream's address).
    super::cumask::forget_cu_mask(stream as usize);
    hipSuccess
}

/// As CLR's: refused during a capture as `capture::ongoing` says.
pub unsafe fn hipStreamSynchronize(stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    let _capture = tri!(super::capture::ongoing(stream));
    cu!((d.cuStreamSynchronize)(stream.cast()));
    hipSuccess
}

/// As CLR's: refused during a capture as `capture::ongoing` says.
pub unsafe fn hipStreamQuery(stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    let _capture = tri!(super::capture::ongoing(stream));
    ctx::hip(unsafe { (d.cuStreamQuery)(stream.cast()) })
}

pub unsafe fn hipStreamWaitEvent(stream: hipStream_t, event: hipEvent_t, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuStreamWaitEvent)(stream.cast(), event.cast(), flags));
    hipSuccess
}

/// The HIP priority of a stream: normal for the null, legacy and per-thread streams (as CLR's), else the one whose
/// CUDA priority it has.
pub unsafe fn hipStreamGetPriority(stream: hipStream_t, priority: *mut c_int) -> hipError_t {
    if priority.is_null() {
        return hipErrorInvalidValue;
    }
    if stream as usize <= 2 {
        unsafe { priority.write(0) };
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuStreamGetPriority)(stream.cast(), &mut p));
    let hip = [HIGH, LOW, 0].into_iter().find(|&h| cuda_priority(d, h) == Ok(p)).unwrap_or(0);
    unsafe { priority.write(hip) };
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

/// As CLR's `ihipEventCreateWithFlags`: only HIP's event flags, at most one of the release flags, interprocess only
/// with timing disabled; anything else is `hipErrorInvalidValue`. The release flags choose how far the event's
/// record makes earlier writes visible; a CUDA event's record makes them visible to the host and every device, which
/// is what each of them asks for or more.
pub unsafe fn hipEventCreateWithFlags(event: *mut hipEvent_t, flags: c_uint) -> hipError_t {
    let release = hipEventReleaseToDevice | hipEventReleaseToSystem | hipEventDisableSystemFence;
    let supported = hipEventBlockingSync | hipEventDisableTiming | hipEventInterprocess | release;
    if event.is_null()
        || flags & !supported != 0
        || (flags & release).count_ones() > 1
        || (flags & hipEventInterprocess != 0 && flags & hipEventDisableTiming == 0)
    {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    // HIP's blocking-sync, disable-timing and interprocess flags are CUDA's.
    cu!((d.cuEventCreate)(event.cast(), flags & (hipEventBlockingSync | hipEventDisableTiming | hipEventInterprocess)));
    hipSuccess
}

pub unsafe fn hipEventRecord(event: hipEvent_t, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    crate::tracer::marker(stream.cast(), || ctx::hip(unsafe { (d.cuEventRecord)(event.cast(), stream.cast()) }))
}

/// As CLR's: a null event is `hipErrorInvalidHandle`; refused during a capture as `capture::event` says.
pub unsafe fn hipEventSynchronize(event: hipEvent_t) -> hipError_t {
    if event.is_null() {
        return hipErrorInvalidHandle;
    }
    let d = tri!(ctx::bind());
    let _capture = tri!(super::capture::event(event));
    cu!((d.cuEventSynchronize)(event.cast()));
    hipSuccess
}

/// As CLR's: a null event is `hipErrorInvalidHandle`; refused during a capture as `capture::event` says.
pub unsafe fn hipEventQuery(event: hipEvent_t) -> hipError_t {
    if event.is_null() {
        return hipErrorInvalidHandle;
    }
    let d = tri!(ctx::bind());
    let _capture = tri!(super::capture::event(event));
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

/// As CLR's: one of the three modes, else `hipErrorInvalidValue`; CUDA's mode of the thread is HIP's, and kept for
/// CLR's capture checks (`capture`).
pub unsafe fn hipThreadExchangeStreamCaptureMode(mode: *mut hipStreamCaptureMode) -> hipError_t {
    let d = tri!(ctx::initialized());
    // SAFETY: the caller's mode, when not null.
    if mode.is_null() || unsafe { *mode } > hipStreamCaptureModeRelaxed {
        return hipErrorInvalidValue;
    }
    // SAFETY: as above.
    let new = unsafe { *mode };
    cu!((d.cuThreadExchangeStreamCaptureMode)(mode));
    super::capture::set_mode(new);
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
    if flags != 0 {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let _capture = tri!(super::capture::callback(stream));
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
    if !super::wait::native(flags, mask as u64, u32::MAX as u64) || !super::wait::cuda_reaches(ptr) {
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
    if !super::wait::native(flags, mask, u64::MAX) || !super::wait::cuda_reaches(ptr) {
        // SAFETY: the caller's memory, as the API requires.
        return unsafe { super::wait::poll(stream, ptr, value, mask, flags, true) };
    }
    let v = if flags == hipStreamWaitValueAnd { value & mask } else { value };
    let d = tri!(ctx::bind());
    cu!((d.cuStreamWaitValue64_v2)(stream.cast(), dptr(ptr), v, flags));
    hipSuccess
}

// Extension flags in ROCm's hip_runtime_api.h, implemented by CLR's __amd_streamOpsIncrement/Decrement.
const WRITE_INCREMENT: c_uint = 0x1000;
const WRITE_DECREMENT: c_uint = 0x1001;

/// HIP writes with the default flag and atomic increments or decrements by the supplied operand.
unsafe fn write_value(stream: hipStream_t, ptr: *mut c_void, value: u64, flags: c_uint, wide: bool) -> hipError_t {
    if ptr.is_null() || !matches!(flags, 0 | WRITE_INCREMENT | WRITE_DECREMENT) {
        return hipErrorInvalidValue;
    }
    if flags != 0 || !super::wait::cuda_reaches(ptr) {
        let operand = if flags == WRITE_DECREMENT { value.wrapping_neg() } else { value };
        // SAFETY: the caller's GPU-accessible memory, as the API requires.
        return unsafe { super::wait::write(stream, ptr, operand, wide, flags != 0) };
    }
    let d = tri!(ctx::bind());
    if wide {
        cu!((d.cuStreamWriteValue64_v2)(stream.cast(), dptr(ptr), value, 0));
    } else {
        cu!((d.cuStreamWriteValue32_v2)(stream.cast(), dptr(ptr), value as u32, 0));
    }
    hipSuccess
}

pub unsafe fn hipStreamWriteValue32(stream: hipStream_t, ptr: *mut c_void, value: u32, flags: c_uint) -> hipError_t {
    // SAFETY: the caller's memory and stream.
    unsafe { write_value(stream, ptr, u64::from(value), flags, false) }
}

pub unsafe fn hipStreamWriteValue64(stream: hipStream_t, ptr: *mut c_void, value: u64, flags: c_uint) -> hipError_t {
    // SAFETY: the caller's memory and stream.
    unsafe { write_value(stream, ptr, value, flags, true) }
}

/// CLR batches use unsigned greater-or-equal and also accept coherent and managed memory.
pub unsafe fn hipStreamBatchMemOp(
    stream: hipStream_t,
    count: c_uint,
    paramArray: *mut hipStreamBatchMemOpParams,
    flags: c_uint,
) -> hipError_t {
    if flags != 0 || !(1..=256).contains(&count) || paramArray.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    // SAFETY: the caller's array of `count` operations.
    let ops = unsafe { std::slice::from_raw_parts(paramArray, count as usize) };
    // CLR accepts 256 operations. CUDA requires fewer than 256.
    let mut native = count < 256;
    for op in ops {
        // SAFETY: every union member starts with its operation type.
        let (wait, wide) = match unsafe { op.operation } {
            hipStreamMemOpWaitValue32 => (true, false),
            hipStreamMemOpWaitValue64 => (true, true),
            hipStreamMemOpWriteValue32 => (false, false),
            hipStreamMemOpWriteValue64 => (false, true),
            _ => return hipErrorInvalidValue,
        };
        // SAFETY: waits and writes have the same ABI layout. The caller may leave the other fields uninitialized.
        let (address, flags) = unsafe { (op.writeValue.address, op.writeValue.flags) };
        if address.is_null() || (wait && flags > hipStreamWaitValueNor) {
            return hipErrorInvalidValue;
        }
        let full = if wide { u64::MAX } else { u64::from(u32::MAX) };
        // CLR ignores the flags on batch writes. CUDA interprets them as memory ordering flags.
        let native_op = if wait { super::wait::native(flags, full, full) } else { flags == 0 };
        native &= native_op && super::wait::cuda_reaches(address);
    }
    if native {
        // CUDA's 48-byte union has the same layout and operation numbers for these waits and writes.
        cu!((d.cuStreamBatchMemOp_v2)(stream.cast(), count, paramArray.cast(), 0));
    } else {
        let mut list = Vec::with_capacity(ops.len());
        for op in ops {
            // SAFETY: the previous pass accepted only waits and writes.
            let (kind, address, flags) = unsafe { (op.operation, op.writeValue.address, op.writeValue.flags) };
            let wide = matches!(kind, hipStreamMemOpWaitValue64 | hipStreamMemOpWriteValue64);
            // SAFETY: only the selected width is required to be initialized.
            let value = unsafe {
                if wide {
                    op.writeValue.__bindgen_anon_1.value64
                } else {
                    u64::from(op.writeValue.__bindgen_anon_1.value)
                }
            };
            let address = tri!(super::wait::address(d, address, wide));
            list.push((kind, flags, address, value));
        }
        tri!(super::wait::ready());
        for chunk in list.chunks(super::wait::BATCH_OPS) {
            // SAFETY: the caller's validated GPU addresses, which must stay live while the batch executes.
            let r = unsafe { super::wait::batch(stream, chunk) };
            if r != hipSuccess {
                return r;
            }
        }
    }
    hipSuccess
}

/// As CLR's: a stream in capture is `hipErrorIllegalState`, its capture untouched. The capture is recorded as CLR's
/// (`capture`), for the functions refused while it lasts.
pub unsafe fn hipStreamBeginCapture(stream: hipStream_t, mode: hipStreamCaptureMode) -> hipError_t {
    let d = tri!(ctx::bind());
    tri!(not_capturing(d, stream));
    let blocking = blocking(d, stream);
    cu!((d.cuStreamBeginCapture_v2)(stream.cast(), mode));
    super::capture::begun(stream as usize, mode, blocking);
    hipSuccess
}

/// `hipErrorIllegalState` for a stream in capture, as CLR's `hipStreamBeginCapture_common` (CUDA's beginning or a
/// query of its flags would invalidate the capture).
fn not_capturing(d: &zlocm_cuda::Driver, stream: hipStream_t) -> Result<(), hipError_t> {
    if stream as usize <= 1 {
        return Ok(());
    }
    let mut status = hipStreamCaptureStatusNone;
    // SAFETY: writes one status.
    unsafe { (d.cuStreamIsCapturing)(stream.cast(), &mut status) };
    if status == hipStreamCaptureStatusActive { Err(hipErrorIllegalState) } else { Ok(()) }
}

/// Whether `stream` is a blocking one, asked in relaxed mode: in another, CUDA's query of a capturing stream's flags
/// invalidates captures.
fn blocking(d: &'static zlocm_cuda::Driver, stream: hipStream_t) -> bool {
    let _relaxed = ctx::RelaxedCapture::new(d);
    let mut flags = 0;
    // SAFETY: writes one flags word.
    unsafe { (d.cuStreamGetFlags)(stream.cast(), &mut flags) };
    flags & hipStreamNonBlocking == 0
}

pub unsafe fn hipStreamBeginCapture_spt(stream: hipStream_t, mode: hipStreamCaptureMode) -> hipError_t {
    unsafe { hipStreamBeginCapture(per_thread(stream).cast(), mode) }
}

/// As CLR's: edge data is `hipErrorNotSupported` before anything else is looked at; a null graph, or dependencies
/// without a count or a count without them, `hipErrorInvalidValue`. The capture is recorded as
/// `hipStreamBeginCapture`'s.
pub unsafe fn hipStreamBeginCaptureToGraph(
    stream: hipStream_t,
    graph: hipGraph_t,
    dependencies: *const hipGraphNode_t,
    dependencyData: *const hipGraphEdgeData,
    numDependencies: usize,
    mode: hipStreamCaptureMode,
) -> hipError_t {
    if !dependencyData.is_null() {
        return hipErrorNotSupported;
    }
    if graph.is_null() || dependencies.is_null() != (numDependencies == 0) {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    tri!(not_capturing(d, stream));
    let blocking = blocking(d, stream);
    cu!((d.cuStreamBeginCaptureToGraph)(
        stream.cast(),
        graph.cast(),
        dependencies.cast(),
        std::ptr::null(),
        numDependencies,
        mode
    ));
    super::capture::begun(stream as usize, mode, blocking);
    hipSuccess
}

/// A recorded capture is forgotten once CUDA's has ended, which an invalidated or unjoined one has too.
pub unsafe fn hipStreamEndCapture(stream: hipStream_t, pGraph: *mut hipGraph_t) -> hipError_t {
    let d = tri!(ctx::bind());
    let r = unsafe { (d.cuStreamEndCapture)(stream.cast(), pGraph.cast()) };
    if super::capture::recorded(stream as usize) {
        let mut status = hipStreamCaptureStatusActive;
        // SAFETY: writes one status.
        if unsafe { (d.cuStreamIsCapturing)(stream.cast(), &mut status) } == zlocm_cuda::CUDA_SUCCESS
            && status == hipStreamCaptureStatusNone
        {
            super::capture::ended(stream as usize);
        }
    }
    ctx::hip(r)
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

/// As CLR's: refused during a capture as `capture::ongoing` says, after a null value.
pub unsafe fn hipStreamSetAttribute(
    stream: hipStream_t,
    attr: hipLaunchAttributeID,
    value: *const hipLaunchAttributeValue,
) -> hipError_t {
    if value.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let _capture = tri!(super::capture::ongoing(stream));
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
    crate::tracer::marker(stream.cast(), || {
        ctx::hip(unsafe { (d.cuEventRecordWithFlags)(event.cast(), stream.cast(), flags) })
    })
}
