//! HIP's tracing interface (`hipRegisterTracerCallback`), which roctracer hooks: AMD's runtime calls the registered
//! function around each traced API call (`ACTIVITY_DOMAIN_HIP_API`, CLR's `api_callbacks_spawner_t`) and for each
//! kernel dispatch, copy and marker it runs (`ACTIVITY_DOMAIN_HIP_OPS`, ROCclr's `activity_prof`).
//!
//! An API call asks the function whether its id is traced (`function(HIP_API, id, &trace_data) == 0`), and when it
//! is, takes the correlation id the tracer wrote, records its arguments and calls the tracer's `phase_enter`, then
//! `phase_exit` when it returns. An operation asks whether its kind is traced (`function(HIP_OPS, op, null)`),
//! commits to a record (`function(HIP_OPS, op, 1)`), and delivers the record when it completes, timed in the host's
//! `CLOCK_BOOTTIME` nanoseconds as ROCr's `os::ReadSystemClock` gives them (the clock of ROCclr's command
//! timestamps): zlocm times it with a host function enqueued before and one after it on its stream. Operations
//! enqueued while their stream captures a graph run as graph nodes, not commands, and report nothing.

use crate::profiler_ext::{self, Hint};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void};
use std::mem::MaybeUninit;
use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, Ordering};
use zlocm_cuda::CUstream;
use zlocm_hip_sys::{hip_api_data_s__bindgen_ty_1, hip_api_data_t, hip_api_id_t};

/// `activity_domain_t`'s HIP operations domain.
const HIP_OPS: u32 = 2;
/// `activity_domain_t`'s HIP API domain.
const HIP_API: u32 = 3;
/// ROCclr's `kCommitRecordSentinel`: an operation commits to delivering a record.
const COMMIT: *mut c_void = std::ptr::without_provenance_mut(1);

/// ROCclr's `activity_prof::OpId`.
#[derive(Clone, Copy)]
pub enum OpId {
    Dispatch = 0,
    Copy = 1,
    Barrier = 2,
}

/// OpenCL's command types, which a record's `kind` holds (`cl_command_type`).
pub mod kind {
    pub const KERNEL: u32 = 0x11F0;
    pub const READ: u32 = 0x11F3;
    pub const WRITE: u32 = 0x11F4;
    pub const COPY: u32 = 0x11F5;
    pub const READ_RECT: u32 = 0x1201;
    pub const WRITE_RECT: u32 = 0x1202;
    pub const COPY_RECT: u32 = 0x1203;
    pub const FILL: u32 = 0x1207;
    pub const READ_IMAGE: u32 = 0x11F6;
    pub const WRITE_IMAGE: u32 = 0x11F7;
    pub const COPY_IMAGE: u32 = 0x11F8;
    pub const COPY_IMAGE_TO_BUFFER: u32 = 0x11F9;
    pub const COPY_BUFFER_TO_IMAGE: u32 = 0x11FA;
    pub const MARKER: u32 = 0x11FE;
}

/// The registered function: `int (*)(activity_domain_t, uint32_t operation_id, void* data)`.
type Report = unsafe extern "C" fn(u32, u32, *mut c_void) -> c_int;

static REPORT: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

thread_local! {
    /// ROCclr's `activity_prof::correlation_id`: the traced API call this thread is in, 0 outside one.
    static CORRELATION_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// `hipRegisterTracerCallback`: stores `function` (null to stop tracing).
pub fn register(function: *const c_void) {
    REPORT.store(function.cast_mut(), Ordering::Release);
}

fn report() -> Option<Report> {
    let f = REPORT.load(Ordering::Acquire);
    // SAFETY: a function of this type, as hipRegisterTracerCallback's caller declares it.
    (!f.is_null()).then(|| unsafe { std::mem::transmute::<*mut c_void, Report>(f) })
}

/// CLR's `hip_api_trace_data_t`: what a traced API call passes the tracer.
#[repr(C)]
pub struct TraceData {
    pub api_data: hip_api_data_t,
    pub phase_enter_timestamp: u64,
    pub phase_data: u64,
    pub phase_enter: Option<unsafe extern "C" fn(hip_api_id_t, *mut TraceData)>,
    pub phase_exit: Option<unsafe extern "C" fn(hip_api_id_t, *mut TraceData)>,
}

/// The trace of an API call, on its stack: untouched unless a tracer is registered.
pub struct Api {
    data: MaybeUninit<TraceData>,
}

/// An API call the tracer follows: calls `phase_exit` when dropped.
pub struct Entered<'a> {
    data: Option<&'a mut TraceData>,
    id: hip_api_id_t,
}

impl Api {
    #[inline]
    pub fn new() -> Self {
        Self { data: MaybeUninit::uninit() }
    }

    /// Reports API `id` entered, with the arguments `args` records when the tracer follows it.
    #[inline]
    pub fn enter(&mut self, id: hip_api_id_t, args: impl FnOnce(&mut hip_api_data_s__bindgen_ty_1)) -> Entered<'_> {
        let Some(report) = report() else { return Entered { data: None, id } };
        let data = self.data.write(TraceData {
            // SAFETY: plain data (integers, pointers and unions of them), for which zero is valid.
            api_data: unsafe { std::mem::zeroed() },
            phase_enter_timestamp: 0,
            phase_data: 0,
            phase_enter: None,
            phase_exit: None,
        });
        // SAFETY: the registered function takes the trace data of a HIP API call.
        if unsafe { report(HIP_API, id, (data as *mut TraceData).cast()) } != 0 {
            return Entered { data: None, id };
        }
        CORRELATION_ID.with(|c| c.set(data.api_data.correlation_id));
        if let Some(enter) = data.phase_enter {
            args(&mut data.api_data.args);
            // SAFETY: the tracer's own callback, on the data it filled.
            unsafe { enter(id, data) };
        }
        Entered { data: Some(data), id }
    }
}

impl Default for Api {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Entered<'_> {
    fn drop(&mut self) {
        if let Some(data) = self.data.take() {
            if let Some(exit) = data.phase_exit {
                // SAFETY: as for phase_enter.
                unsafe { exit(self.id, data) };
            }
            CORRELATION_ID.with(|c| c.set(0));
        }
    }
}

/// An argument as its traced field holds it: the same value, at most differing in constness or signedness.
#[inline]
pub fn field<S: Copy, T>(s: S) -> T {
    const { assert!(size_of::<S>() == size_of::<T>()) };
    // SAFETY: same size; the field's type is the parameter's as hip_prof_str.h declares it.
    unsafe { std::mem::transmute_copy(&s) }
}

unsafe extern "C" {
    fn strdup(s: *const c_char) -> *mut c_char;
}

/// A traced C string argument: a copy the trace keeps (`strdup`, as CLR's argument records make it), null for null.
///
/// # Safety
/// `s` is null or a C string.
#[inline]
pub unsafe fn copy_c_str(s: *const c_char) -> *const c_char {
    if s.is_null() { s } else { unsafe { strdup(s) } }
}

/// `activity_record_t` of `prof_protocol.h`.
#[repr(C)]
struct Record {
    domain: u32,
    kind: u32,
    op: u32,
    correlation_id: u64,
    begin_ns: u64,
    end_ns: u64,
    device_id: c_int,
    queue_id: u64,
    /// Bytes copied, or the kernel's name.
    detail: usize,
    /// The kernel's name `detail` points at.
    name: Option<std::ffi::CString>,
}

/// What a record's last word holds.
pub enum Detail<'a> {
    Bytes(usize),
    Name(&'a str),
    None,
}

/// `CLOCK_BOOTTIME` in nanoseconds: ROCr's `os::ReadSystemClock`, `HSA_SYSTEM_INFO_TIMESTAMP`.
fn now() -> u64 {
    let mut ts = MaybeUninit::<[i64; 2]>::uninit();
    unsafe extern "C" {
        fn clock_gettime(clock: c_int, ts: *mut [i64; 2]) -> c_int;
    }
    const CLOCK_BOOTTIME: c_int = 7;
    // SAFETY: a timespec (two longs) to write.
    unsafe { clock_gettime(CLOCK_BOOTTIME, ts.as_mut_ptr()) };
    // SAFETY: written by clock_gettime.
    let [s, ns] = unsafe { ts.assume_init() };
    s as u64 * 1_000_000_000 + ns as u64
}

/// The queue id of `stream` in records: ROCclr's virtual device index, numbered per stream as first seen (0 for the
/// null stream).
fn queue_id(stream: CUstream) -> u64 {
    static IDS: Mutex<Option<HashMap<usize, u64>>> = Mutex::new(None);
    if stream.is_null() {
        return 0;
    }
    let mut ids = IDS.lock().unwrap();
    let ids = ids.get_or_insert_default();
    let next = ids.len() as u64 + 1;
    *ids.entry(stream as usize).or_insert(next)
}

unsafe extern "C" fn begin(record: *mut c_void) {
    // SAFETY: the record `op` leaked for this pair of host functions; the end one has not run.
    unsafe { (*record.cast::<Record>()).begin_ns = now() };
}

unsafe extern "C" fn end(record: *mut c_void) {
    // SAFETY: as for `begin`; this is its last use.
    let mut record = unsafe { Box::from_raw(record.cast::<Record>()) };
    record.end_ns = now();
    if record.begin_ns == 0 {
        record.begin_ns = record.end_ns;
    }
    if let Some(report) = report() {
        // SAFETY: the registered function takes an activity record of HIP's operations domain.
        unsafe { report(HIP_OPS, record.op, (&mut *record as *mut Record).cast()) };
    }
}

/// Runs `enqueue`, which enqueues operation `op` of command type `kind` on `stream`, and reports it to the tracer
/// when it follows the operation.
pub fn op(
    stream: CUstream,
    op: OpId,
    kind: impl FnOnce() -> u32,
    detail: Detail,
    enqueue: impl FnOnce() -> zlocm_hip_sys::hipError_t,
) -> zlocm_hip_sys::hipError_t {
    op_with_hint(stream, op, kind, detail, Hint::default(), enqueue)
}

fn op_with_hint(
    stream: CUstream,
    op: OpId,
    kind: impl FnOnce() -> u32,
    detail: Detail,
    hint: Hint,
    enqueue: impl FnOnce() -> zlocm_hip_sys::hipError_t,
) -> zlocm_hip_sys::hipError_t {
    let enqueue = || {
        let _gpu = profiler_ext::gpu(stream, hint, None);
        enqueue()
    };
    let Some(report) = report() else { return enqueue() };
    // SAFETY: a query, null data.
    if unsafe { report(HIP_OPS, op as u32, std::ptr::null_mut()) } != 0 {
        return enqueue();
    }
    let Ok(d) = crate::imp::ctx::bind() else { return enqueue() };
    let mut capturing = 0;
    // SAFETY: a stream of the current context, or a null or special one.
    if unsafe { (d.cuStreamIsCapturing)(stream, &mut capturing) } != 0 || capturing != 0 {
        return enqueue();
    }
    let mut device = crate::imp::ctx::current();
    // SAFETY: a stream of the caller's.
    unsafe { crate::imp::hipStreamGetDevice(stream.cast(), Some(&mut device)) };
    // SAFETY: the commitment, sentinel data.
    unsafe { report(HIP_OPS, op as u32, COMMIT) };
    let name = match detail {
        Detail::Name(n) => std::ffi::CString::new(n).ok(),
        _ => None,
    };
    let record = Box::into_raw(Box::new(Record {
        domain: HIP_OPS,
        kind: kind(),
        op: op as u32,
        correlation_id: CORRELATION_ID.with(|c| c.get()),
        begin_ns: 0,
        end_ns: 0,
        // The device's HSA agent node (ROCclr's `driverNodeId_`): the CPU is node 0.
        device_id: device + 1,
        queue_id: queue_id(stream),
        detail: match (&detail, &name) {
            (Detail::Bytes(b), _) => *b,
            (_, Some(n)) => n.as_ptr() as usize,
            _ => 0,
        },
        name,
    }));
    // A marker takes no time: it begins when it ends, without a host function before it on the stream.
    // SAFETY: `begin` and `end` run in this order on the stream and own the record between them.
    if !matches!(op, OpId::Barrier) && unsafe { (d.cuLaunchHostFunc)(stream, Some(begin), record.cast()) } != 0 {
        // SAFETY: never enqueued.
        unsafe { (*record).begin_ns = now() };
    }
    let r = enqueue();
    // SAFETY: as above.
    if unsafe { (d.cuLaunchHostFunc)(stream, Some(end), record.cast()) } != 0 {
        // SAFETY: never enqueued: deliver it now.
        unsafe { end(record.cast()) };
    }
    r
}

/// Whether `p` is device memory, as a copy's command type tells it (host memory, pinned or not, is not).
fn on_device(p: *const c_void) -> bool {
    let Ok(d) = crate::imp::ctx::bind() else { return false };
    if crate::imp::memory::coherent_host_of(p).is_some() {
        return false;
    }
    let mut kind = 0u32;
    let mut attribute = zlocm_cuda::pointer_attr::MEMORY_TYPE;
    let mut data = (&raw mut kind).cast();
    // SAFETY: writes the memory type, which defaults to zero for pageable host memory.
    let status = unsafe { (d.cuPointerGetAttributes)(1, &mut attribute, &mut data, p as u64) };
    status == 0 && kind != 0 && kind != zlocm_cuda::memory_type::HOST
}

/// The command type of a copy from `src` to `dst` (a rectangle's when `rect`): a read when it leaves the device, a
/// write when it enters it, else a copy.
fn copy_kind(dst: *const c_void, src: *const c_void, rect: bool) -> u32 {
    match (on_device(dst), on_device(src), rect) {
        (false, true, false) => kind::READ,
        (false, true, true) => kind::READ_RECT,
        (true, false, false) => kind::WRITE,
        (true, false, true) => kind::WRITE_RECT,
        (_, _, false) => kind::COPY,
        (_, _, true) => kind::COPY_RECT,
    }
}

/// `op` for a copy of `bytes` from `src` to `dst` (a rectangle's when `rect`).
pub fn copy(
    stream: CUstream,
    dst: *const c_void,
    src: *const c_void,
    bytes: usize,
    rect: bool,
    enqueue: impl FnOnce() -> zlocm_hip_sys::hipError_t,
) -> zlocm_hip_sys::hipError_t {
    let hint = copy_hint(stream, dst as usize, src as usize, bytes, None);
    op_with_hint(stream, OpId::Copy, || copy_kind(dst, src, rect), Detail::Bytes(bytes), hint, enqueue)
}

/// Whether an end of a CUDA copy descriptor (its memory type and pointers) is in device memory.
fn end_on_device(memory_type: u32, host: *const c_void, device: u64) -> bool {
    const DEVICE: u32 = 2;
    const ARRAY: u32 = 3;
    const UNIFIED: u32 = 4;
    match memory_type {
        DEVICE | ARRAY => true,
        UNIFIED => on_device(device as *const c_void),
        _ => !host.is_null() && on_device(host),
    }
}

/// The command type of a copy between the ends of a descriptor: an array end makes it an image command.
fn rect_kind(src: (u32, *const c_void, u64), dst: (u32, *const c_void, u64)) -> u32 {
    const ARRAY: u32 = 3;
    match (src.0 == ARRAY, dst.0 == ARRAY) {
        (true, true) => kind::COPY_IMAGE,
        (true, false) if end_on_device(dst.0, dst.1, dst.2) => kind::COPY_IMAGE_TO_BUFFER,
        (true, false) => kind::READ_IMAGE,
        (false, true) if end_on_device(src.0, src.1, src.2) => kind::COPY_BUFFER_TO_IMAGE,
        (false, true) => kind::WRITE_IMAGE,
        (false, false) => match (end_on_device(dst.0, dst.1, dst.2), end_on_device(src.0, src.1, src.2)) {
            (false, true) => kind::READ_RECT,
            (true, false) => kind::WRITE_RECT,
            _ => kind::COPY_RECT,
        },
    }
}

fn copy_hint(stream: CUstream, dst: usize, src: usize, bytes: usize, kind: Option<u8>) -> Hint {
    profiler_ext::memory(dst, src, bytes as u64, stream);
    Hint { source: src, destination: dst, copy_kind: kind, ..Default::default() }
}

pub(crate) fn copy_address(memory_type: u32, host: *const c_void, device: u64, array: usize) -> usize {
    match memory_type {
        1 => host as usize,
        2 | 4 => device as usize,
        3 => array,
        _ => 0,
    }
}

pub(crate) fn copy_kind_ext(kind: u32) -> Option<u8> {
    match kind {
        kind::WRITE => Some(1),
        kind::WRITE_RECT => Some(2),
        kind::WRITE_IMAGE => Some(3),
        kind::READ => Some(4),
        kind::READ_RECT => Some(5),
        kind::READ_IMAGE => Some(6),
        kind::COPY => Some(7),
        kind::COPY_RECT => Some(8),
        kind::COPY_IMAGE => Some(9),
        kind::COPY_BUFFER_TO_IMAGE => Some(10),
        kind::COPY_IMAGE_TO_BUFFER => Some(11),
        kind::FILL => Some(12),
        _ => None,
    }
}

/// `op` for a 2D copy, of `width_in_bytes * height` bytes.
pub fn copy_2d(
    stream: CUstream,
    c: &zlocm_cuda::Memcpy2D,
    enqueue: impl FnOnce() -> zlocm_hip_sys::hipError_t,
) -> zlocm_hip_sys::hipError_t {
    let kind =
        || rect_kind((c.src_memory_type, c.src_host, c.src_device), (c.dst_memory_type, c.dst_host, c.dst_device));
    let bytes = c.width_in_bytes * c.height;
    let hint = if profiler_ext::active() {
        let dst = copy_address(c.dst_memory_type, c.dst_host, c.dst_device, c.dst_array as usize);
        let src = copy_address(c.src_memory_type, c.src_host, c.src_device, c.src_array as usize);
        copy_hint(stream, dst, src, bytes, copy_kind_ext(kind()))
    } else {
        Hint::default()
    };
    op_with_hint(stream, OpId::Copy, kind, Detail::Bytes(bytes), hint, enqueue)
}

/// `op` for a 3D copy, of `width_in_bytes * height * depth` bytes.
pub fn copy_3d(
    stream: CUstream,
    c: &zlocm_cuda::Memcpy3D,
    enqueue: impl FnOnce() -> zlocm_hip_sys::hipError_t,
) -> zlocm_hip_sys::hipError_t {
    let kind =
        || rect_kind((c.src_memory_type, c.src_host, c.src_device), (c.dst_memory_type, c.dst_host, c.dst_device));
    let bytes = c.width_in_bytes * c.height * c.depth;
    let hint = if profiler_ext::active() {
        let dst = copy_address(c.dst_memory_type, c.dst_host, c.dst_device, c.dst_array as usize);
        let src = copy_address(c.src_memory_type, c.src_host, c.src_device, c.src_array as usize);
        copy_hint(stream, dst, src, bytes, copy_kind_ext(kind()))
    } else {
        Hint::default()
    };
    op_with_hint(stream, OpId::Copy, kind, Detail::Bytes(bytes), hint, enqueue)
}

/// `copy_3d` between devices.
pub fn copy_3d_peer(
    stream: CUstream,
    c: &zlocm_cuda::Memcpy3DPeer,
    enqueue: impl FnOnce() -> zlocm_hip_sys::hipError_t,
) -> zlocm_hip_sys::hipError_t {
    let kind =
        || rect_kind((c.src_memory_type, c.src_host, c.src_device), (c.dst_memory_type, c.dst_host, c.dst_device));
    let bytes = c.width_in_bytes * c.height * c.depth;
    let hint = if profiler_ext::active() {
        let dst = copy_address(c.dst_memory_type, c.dst_host, c.dst_device, c.dst_array as usize);
        let src = copy_address(c.src_memory_type, c.src_host, c.src_device, c.src_array as usize);
        copy_hint(stream, dst, src, bytes, copy_kind_ext(kind()))
    } else {
        Hint::default()
    };
    op_with_hint(stream, OpId::Copy, kind, Detail::Bytes(bytes), hint, enqueue)
}

/// `op` for a fill of `bytes` at `destination`.
pub fn fill(
    stream: CUstream,
    destination: usize,
    bytes: usize,
    enqueue: impl FnOnce() -> zlocm_hip_sys::hipError_t,
) -> zlocm_hip_sys::hipError_t {
    let hint = copy_hint(stream, destination, 0, bytes, Some(12));
    op_with_hint(stream, OpId::Copy, || kind::FILL, Detail::Bytes(bytes), hint, enqueue)
}

/// `op` for a dispatch of the kernel `name`.
pub fn dispatch(
    stream: CUstream,
    name: &str,
    hint: Hint,
    enqueue: impl FnOnce() -> zlocm_hip_sys::hipError_t,
) -> zlocm_hip_sys::hipError_t {
    op_with_hint(stream, OpId::Dispatch, || kind::KERNEL, Detail::Name(name), hint, enqueue)
}

/// `op` for a marker (an event recorded).
pub fn marker(stream: CUstream, enqueue: impl FnOnce() -> zlocm_hip_sys::hipError_t) -> zlocm_hip_sys::hipError_t {
    op(stream, OpId::Barrier, || kind::MARKER, Detail::None, enqueue)
}

/// Reports a hand-written entry point to the tracer for the rest of the enclosing block, as the generated ones do:
/// `traced!(HIP_API_ID_<api>, <api> { field: argument, ... })`.
macro_rules! traced {
    ($id:ident, $api:ident { $($field:ident: $arg:expr),* $(,)? }) => {
        let mut trace = $crate::tracer::Api::new();
        let _trace = trace.enter(zlocm_hip_sys::$id, |a| { $(a.$api.$field = $crate::tracer::field($arg);)* });
    };
}
pub(crate) use traced;
