//! ROCm 7.14.1's chunk profiler, using CUPTI for device activities and its external correlation IDs.

#![allow(non_snake_case, clippy::missing_safety_doc)]

use crate::imp::ctx;
use crate::profiler_cupti::{self as cupti, Activity, Correlation, RECORD_TOKEN, Record};
use crate::profiler_file;
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{CString, c_void};
use std::sync::{
    Arc, Condvar, Mutex, MutexGuard, OnceLock,
    atomic::{AtomicBool, Ordering},
};
use zlocm_cuda::CUstream;
use zlocm_hip_sys::*;

const CHUNK_SIZE: usize = 10_000;
const MAX_CHUNKS: usize = 100_000;

// Pointer fields are pointer-sized integers internally so record storage is Send. These definitions use the
// LP64 C layout in hip/amd_detail/hip_profiler_ext.h. Reserved bytes are always zero.
#[repr(C)]
pub struct ApiRecord {
    pub api_name: usize,
    pub flags: u64,
    pub thread_id: u64,
    pub start_ns: u64,
    pub end_ns: u64,
    pub stream: usize,
    spill_tail: usize,
    pub memory1: usize,
    pub memory2: usize,
    pub size: u64,
    pub chunk_id: u32,
    reserved: [u8; 44],
    pub gpu: GpuRecord,
}

#[repr(C)]
pub struct GpuRecord {
    pub flags: u64,
    pub begin_ns: u64,
    pub end_ns: u64,
    pub detail: u64,
    pub gpu_op_count: u32,
    reserved: u32,
    pub next: usize,
    pub payload: [u64; 5],
    padding: [u8; 40],
}

impl ApiRecord {
    fn empty() -> Self {
        // SAFETY: all fields are integers and arrays of integers.
        unsafe { std::mem::zeroed() }
    }
}

const _: () = {
    assert!(size_of::<GpuRecord>() == 128);
    assert!(size_of::<ApiRecord>() == 256);
    assert!(std::mem::offset_of!(ApiRecord, gpu) == 128);
};

type Callback = unsafe extern "C" fn(*const ApiRecord, u32, u32, *mut c_void);

struct Chunk {
    rows: Box<[ApiRecord]>,
    names: Vec<CString>,
    args: Vec<Box<[u8]>>,
    #[allow(clippy::vec_box)] // C pointers into individual spill nodes must stay valid.
    spill: Vec<Box<GpuRecord>>,
}

impl Chunk {
    fn new() -> Self {
        Self {
            rows: std::iter::repeat_with(ApiRecord::empty).take(CHUNK_SIZE).collect(),
            names: Vec::new(),
            args: Vec::new(),
            spill: Vec::new(),
        }
    }

    fn append(&mut self, index: usize, record: GpuRecord) {
        let row = &mut self.rows[index];
        row.flags = 1;
        if row.gpu.gpu_op_count == 0 {
            row.gpu = record;
        } else {
            let new = Box::new(record);
            let address = (&*new as *const GpuRecord) as usize;
            if row.spill_tail == 0 {
                row.gpu.next = address;
            } else {
                // SAFETY: the tail belongs to this chunk and no other thread mutates it.
                unsafe { (*(row.spill_tail as *mut GpuRecord)).next = address };
            }
            row.spill_tail = address;
            self.spill.push(new);
        }
        row.gpu.gpu_op_count += 1;
    }
}

#[derive(Clone, Default)]
pub(crate) struct Hint {
    pub(crate) name: Option<CString>,
    pub(crate) args: Option<Box<[u8]>>,
    pub(crate) dims: Option<[u32; 6]>,
    pub(crate) source: usize,
    pub(crate) destination: usize,
    pub(crate) copy_kind: Option<u8>,
}

struct GpuCall {
    row: usize,
    hint: Hint,
    graph: Option<Arc<NodeHints>>,
}

#[derive(Default)]
struct State {
    refs: u64,
    automatic: bool,
    scope_count: usize,
    total: usize,
    chunks: Vec<Option<Chunk>>,
    /// Allocated once so the C array and the chunk rows keep their addresses across sessions.
    table: Option<Box<[usize]>>,
    names: HashMap<&'static str, CString>,
    next_gpu: u64,
    calls: HashMap<u64, GpuCall>,
    associations: HashMap<u32, u64>,
    activities: Vec<Activity>,
    clock_offset: i128,
    dropped: bool,
    callbacks: Vec<(Callback, usize)>,
    next_delivery: usize,
    dispatching: bool,
    delivery_limit: usize,
    delivery_partial: bool,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<State>> = Mutex::new(None);
static IDLE: Condvar = Condvar::new();
static CONTROL: Mutex<()> = Mutex::new(());
static DELIVERY: OnceLock<Option<std::sync::mpsc::SyncSender<()>>> = OnceLock::new();

fn start_delivery_thread() -> bool {
    DELIVERY
        .get_or_init(|| {
            let (sender, receiver) = std::sync::mpsc::sync_channel(1);
            std::thread::Builder::new()
                .name("zlocm-hip-profiler".into())
                .spawn(move || {
                    for () in receiver {
                        collect_completed_chunks();
                    }
                })
                .ok()?;
            Some(sender)
        })
        .is_some()
}

thread_local! {
    static CURRENT: Cell<Option<usize>> = const { Cell::new(None) };
    static IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

pub(super) fn now() -> u64 {
    unsafe extern "C" {
        fn clock_gettime(clock: i32, ts: *mut [i64; 2]) -> i32;
    }
    let mut times = [0, 0];
    // SAFETY: CLOCK_REALTIME and a writable timespec.
    unsafe { clock_gettime(0, &mut times) };
    (times[0] as u64) * 1_000_000_000 + times[1] as u64
}

pub(crate) struct Call {
    id: usize,
    previous: Option<usize>,
}

pub(crate) fn enter(name: &'static str) -> Option<Call> {
    if name.starts_with("hipProfiler") && name.ends_with("Ext") {
        return None;
    }
    profiler_file::activate();
    if !active() {
        return None;
    }
    let mut state = state();
    let s = state.as_mut()?;
    if (s.refs == 0 && !s.automatic) || !active() {
        return None;
    }
    if s.total == CHUNK_SIZE * MAX_CHUNKS {
        s.dropped = true;
        return None;
    }
    let id = s.total;
    let slab = id / CHUNK_SIZE;
    if slab == s.chunks.len() {
        let chunk = Chunk::new();
        s.table.as_mut()?[slab] = chunk.rows.as_ptr() as usize;
        s.chunks.push(Some(chunk));
    }
    let c_name = s.names.entry(name).or_insert_with(|| CString::new(name).unwrap()).as_ptr() as usize;
    let rec = &mut s.chunks[slab].as_mut()?.rows[id % CHUNK_SIZE];
    rec.api_name = c_name;
    unsafe extern "C" {
        fn gettid() -> i32;
    }
    // SAFETY: Linux's thread ID query.
    rec.thread_id = unsafe { gettid() } as u64;
    rec.start_ns = now();
    rec.chunk_id = id as u32;
    s.total += 1;
    s.scope_count += 1;
    Some(Call { id, previous: CURRENT.replace(Some(id)) })
}

impl Drop for Call {
    fn drop(&mut self) {
        CURRENT.set(self.previous);
        if let Some(s) = state().as_mut() {
            if let Some(chunk) = s.chunks[self.id / CHUNK_SIZE].as_mut() {
                chunk.rows[self.id % CHUNK_SIZE].end_ns = now();
            }
            s.scope_count -= 1;
            IDLE.notify_all();
            if !s.callbacks.is_empty()
                && s.total >= (s.next_delivery + 1) * CHUNK_SIZE
                && let Some(sender) = DELIVERY.get().and_then(Option::as_ref)
            {
                let _ = sender.try_send(());
            }
        }
    }
}

pub(crate) fn memory(destination: usize, source: usize, size: u64, stream: CUstream) {
    let Some(id) = CURRENT.get() else { return };
    let mut state = state();
    if let Some(s) = state.as_mut()
        && let Some(chunk) = s.chunks[id / CHUNK_SIZE].as_mut()
    {
        let r = &mut chunk.rows[id % CHUNK_SIZE];
        r.memory1 = destination;
        r.memory2 = source;
        r.size = size;
        r.stream = stream as usize;
    }
}

type NodeHints = HashMap<u64, Hint>;
static GRAPHS: Mutex<Option<HashMap<usize, Arc<NodeHints>>>> = Mutex::new(None);

pub(crate) fn remember_graph(exec: hipGraphExec_t, hints: NodeHints) {
    GRAPHS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_default()
        .insert(exec as usize, Arc::new(hints));
}

pub(crate) fn forget_graph(exec: hipGraphExec_t) {
    if let Some(graphs) = GRAPHS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
        graphs.remove(&(exec as usize));
    }
}

pub(crate) fn update_kernel_node(exec: hipGraphExec_t, node: zlocm_cuda::CUgraphNode, hint: Hint) {
    let Some(id) = cupti::graph_node(node) else { return };
    let execution = cupti::executable_node(exec.cast(), id);
    if let Some(graph) = GRAPHS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_mut()
        .and_then(|graphs| graphs.get_mut(&(exec as usize)))
    {
        let graph = Arc::make_mut(graph);
        if let Some(execution) = execution
            && graph.contains_key(&execution)
        {
            graph.insert(execution, hint.clone());
        }
        graph.insert(id, hint);
    }
}

pub(crate) fn graph_launch(exec: hipGraphExec_t, stream: CUstream) -> Option<Correlation> {
    CURRENT.get()?;
    memory(exec as usize, 0, 0, stream);
    let hints = GRAPHS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(|graphs| graphs.get(&(exec as usize)))
        .cloned()
        .unwrap_or_default();
    gpu(stream, Hint::default(), Some(hints))
}

pub(crate) fn gpu(stream: CUstream, hint: Hint, graph: Option<Arc<NodeHints>>) -> Option<Correlation> {
    let id = CURRENT.get()?;
    let token = {
        let mut state = state();
        let s = state.as_mut()?;
        let chunk = s.chunks[id / CHUNK_SIZE].as_mut()?;
        chunk.rows[id % CHUNK_SIZE].stream = stream as usize;
        let token = RECORD_TOKEN | s.next_gpu;
        s.next_gpu += 1;
        s.calls.insert(token, GpuCall { row: id, hint, graph });
        token
    };
    let scope = Correlation::push(token);
    if scope.is_none()
        && let Some(s) = state().as_mut()
    {
        s.dropped = true;
    }
    scope
}

pub(super) fn accept(records: Vec<Record>, dropped: usize) {
    if let Some(s) = state().as_mut() {
        s.dropped |= dropped != 0;
        for r in records {
            match r {
                Record::Correlation(id, token) => {
                    s.associations.insert(id, token);
                }
                Record::Activity(a) => s.activities.push(a),
            }
        }
    }
}

fn resolve(s: &mut State, limit: usize) {
    s.activities.sort_unstable_by_key(|op| op.start);
    let mut pending = Vec::new();
    for a in s.activities.drain(..) {
        let call = s.associations.get(&a.correlation).and_then(|id| s.calls.get(id));
        let Some(call) = call.filter(|call| call.row < limit) else {
            if limit != usize::MAX {
                pending.push(a);
            }
            continue;
        };
        let Some(chunk) = s.chunks[call.row / CHUNK_SIZE].as_mut() else { continue };
        if a.start == 0 || a.end < a.start || a.device > u16::MAX.into() || a.stream > u16::MAX.into() {
            s.dropped = true;
            continue;
        }
        let graph = call.graph.is_some();
        let hint = call.graph.as_ref().and_then(|nodes| nodes.get(&a.node)).unwrap_or(&call.hint);
        let stamp = |t| u64::try_from(i128::from(t) + s.clock_offset).unwrap_or(0);
        let [x, y, z, bx, by, bz] = hint.dims.unwrap_or(a.dims);
        let mut record = GpuRecord {
            flags: u64::from(a.op)
                | (u64::from(graph) << 3)
                | (u64::from(hint.copy_kind.unwrap_or(a.direction)) << 4)
                | (u64::from(a.device) << 16)
                | (u64::from(a.stream) << 32),
            begin_ns: stamp(a.start),
            end_ns: stamp(a.end),
            detail: a.bytes,
            gpu_op_count: 0,
            reserved: 0,
            next: 0,
            payload: [0; 5],
            padding: [0; 40],
        };
        match a.op {
            0 => {
                if let Some(name) = hint.name.clone().or(a.name) {
                    record.detail = name.as_ptr() as u64;
                    chunk.names.push(name);
                }
                let xy = |x, y| u64::from(x) | (u64::from(y) << 32);
                record.payload[..3].copy_from_slice(&[xy(x, y), xy(z, bx), xy(by, bz)]);
                if let Some(args) = hint.args.clone() {
                    record.payload[3] = args.as_ptr() as u64;
                    record.payload[4] = args.len() as u64;
                    chunk.args.push(args);
                }
            }
            1 => {
                record.payload[0] = hint.source as u64;
                record.payload[1] = hint.destination as u64;
            }
            _ => {}
        }
        chunk.append(call.row % CHUNK_SIZE, record);
    }
    s.activities = pending;
    s.calls.retain(|_, call| call.row >= limit);
    s.associations.retain(|_, token| s.calls.contains_key(token));
}

fn drain_device_work() -> bool {
    let Ok(d) = ctx::initialized() else { return true }; // CPU-only process.
    let mut count = 0;
    // SAFETY: writable device count.
    if unsafe { (d.cuDeviceGetCount)(&mut count) } != 0 {
        return false;
    }
    for device in 0..count {
        let mut flags = 0;
        let mut active = 0;
        // SAFETY: queries the device's primary context without creating it.
        if unsafe { (d.cuDevicePrimaryCtxGetState)(device, &mut flags, &mut active) } != 0 {
            return false;
        }
        if active != 0 {
            let mut result = 1;
            ctx::on_device(device, |d| {
                // SAFETY: on_device has bound this device's primary context.
                result = unsafe { (d.cuCtxSynchronize)() };
            });
            if result != 0 {
                return false;
            }
        }
    }
    true
}

fn collect_completed_chunks() {
    let control = CONTROL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !active() {
        return;
    }
    let last_complete = {
        let guard = state();
        let Some(s) = guard.as_ref() else { return };
        let mut complete = s.next_delivery;
        for (slab, chunk) in s.chunks.iter().enumerate().take(s.total / CHUNK_SIZE).skip(s.next_delivery) {
            let Some(chunk) = chunk else { break };
            if chunk.rows.iter().any(|row| row.end_ns == 0) {
                break;
            }
            complete = slab + 1;
        }
        if complete == s.next_delivery {
            return;
        }
        complete * CHUNK_SIZE
    };
    // Only this worker waits on outstanding work. HIP callers remain free to submit GPU work.
    let flushed = drain_device_work() && cupti::flush();
    if let Some(s) = state().as_mut() {
        s.dropped |= !flushed;
        resolve(s, last_complete);
    }
    drop(control);
    deliver(last_complete, false);
}

type RecordVisitor = unsafe extern "C" fn(&ApiRecord, *mut c_void);

/// Visits fully measured records since `first` and returns the next record index.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocmProfilerVisitGpuRecordsV1(
    first: u64,
    visit: Option<RecordVisitor>,
    data: *mut c_void,
    next: *mut u64,
) -> hipError_t {
    crate::entry::call("hipProfilerGetRecordsExt", || {
        let Some(visit) = visit else { return hipErrorInvalidValue };
        if IN_CALLBACK.get() || CURRENT.get().is_some() || next.is_null() {
            return hipErrorIllegalState;
        }
        let _control = CONTROL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let limit = {
            let guard = state();
            let Some(s) = guard.as_ref() else { return hipErrorIllegalState };
            let mut limit = (s.next_delivery * CHUNK_SIZE).min(s.total);
            'scan: for chunk in s.chunks.iter().flatten() {
                for row in &chunk.rows {
                    if limit >= s.total || row.end_ns == 0 {
                        break 'scan;
                    }
                    limit += 1;
                }
            }
            limit
        };
        if active() && (!drain_device_work() || !cupti::flush()) {
            return hipErrorUnknown;
        }
        let mut guard = state();
        let s = guard.as_mut().unwrap();
        if s.dropped {
            return hipErrorUnknown;
        }
        resolve(s, limit);
        let lower = first as usize;
        if lower > limit || lower < s.next_delivery * CHUNK_SIZE && lower < s.total {
            return hipErrorInvalidValue;
        }
        for i in lower..limit {
            let Some(chunk) = s.chunks[i / CHUNK_SIZE].as_ref() else { break };
            // SAFETY: the caller supplies the visitor. The borrowed row and its data stay live until it returns.
            unsafe { visit(&chunk.rows[i % CHUNK_SIZE], data) };
        }
        // SAFETY: the caller supplies writable storage for the index.
        unsafe { next.write(limit as u64) };
        hipSuccess
    })
}

fn deliver(limit: usize, partial: bool) {
    {
        let mut state = state();
        let Some(s) = state.as_mut() else { return };
        s.delivery_limit = s.delivery_limit.max(limit.min(s.total));
        s.delivery_partial |= partial;
        if s.dispatching {
            return;
        }
        s.dispatching = true;
    }
    loop {
        let work = {
            let mut state = state();
            let s = state.as_mut().unwrap();
            let next = s.next_delivery * CHUNK_SIZE;
            let count = s.delivery_limit.saturating_sub(next).min(CHUNK_SIZE);
            if s.dropped || s.callbacks.is_empty() || count == 0 || count < CHUNK_SIZE && !s.delivery_partial {
                s.dispatching = false;
                IDLE.notify_all();
                return;
            }
            let slab = s.next_delivery;
            let chunk = s.chunks[slab].take().expect("the next completed chunk is still owned");
            s.table.as_mut().unwrap()[slab] = 0;
            s.next_delivery += 1;
            (chunk, count, slab, s.callbacks.clone(), s.automatic)
        };
        let (chunk, count, slab, callbacks, automatic) = work;
        if automatic {
            profiler_file::append(&chunk.rows[..count]);
        }
        for (callback, data) in callbacks {
            IN_CALLBACK.set(true);
            // SAFETY: the chunk, including its GPU payloads, stays owned through the call.
            unsafe { callback(chunk.rows.as_ptr(), count as u32, slab as u32, data as *mut c_void) };
            IN_CALLBACK.set(false);
        }
    }
}

fn finish(disable_activities: bool) -> hipError_t {
    ACTIVE.store(false, Ordering::Release);
    {
        let mut guard = state();
        while guard.as_ref().is_some_and(|s| s.scope_count != 0) {
            guard = IDLE.wait(guard).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
    // A consumer may already have drained every tracked launch before CUDA tears down.
    let pending = state().as_ref().is_some_and(|s| !s.calls.is_empty());
    let flushed = !pending || drain_device_work() && cupti::flush();
    if disable_activities {
        cupti::stop();
    }
    let mut guard = state();
    let s = guard.as_mut().unwrap();
    resolve(s, usize::MAX);
    s.dropped |= !flushed;
    if s.dropped { hipErrorUnknown } else { hipSuccess }
}

extern "C" fn at_exit(_: *mut c_void) {
    let _ = std::panic::catch_unwind(|| {
        let control = CONTROL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if active() {
            let status = finish(false);
            if status != hipSuccess && state().as_ref().is_some_and(|s| s.automatic) {
                eprintln!("[zlocm] HIP profiling could not complete its GPU activity trace ({status})");
            }
        }
        drop(control);
        deliver(usize::MAX, true);
        if !IN_CALLBACK.get() {
            let mut guard = state();
            while guard.as_ref().is_some_and(|s| s.dispatching) {
                guard = IDLE.wait(guard).unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            if let Some(s) = guard.as_ref().filter(|s| s.automatic && s.callbacks.is_empty() && !s.dropped) {
                // The SDK may flush after our exit handler runs, so leave the shared chunks in place.
                for (i, chunk) in s.chunks.iter().enumerate() {
                    if let Some(chunk) = chunk {
                        let count = (s.total - i * CHUNK_SIZE).min(CHUNK_SIZE);
                        profiler_file::append(&chunk.rows[..count]);
                    }
                }
            }
        }
        profiler_file::finish();
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipProfilerEnableExt(first: *mut u64, _session_state: u64) -> hipError_t {
    crate::entry::call("hipProfilerEnableExt", || {
        match enable(false) {
            Ok(start) => {
                if !first.is_null() {
                    // SAFETY: the caller supplied a pointer to one u64.
                    unsafe { first.write(start) };
                }
                hipSuccess
            }
            Err(error) => error,
        }
    })
}

pub(super) fn enable(automatic: bool) -> Result<u64, hipError_t> {
    if CURRENT.get().is_some() {
        return Err(hipErrorIllegalState);
    }
    let _control = CONTROL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (start, stream_chunks) = {
        let mut guard = state();
        let s = guard.get_or_insert_with(State::default);
        if s.dropped {
            return Err(hipErrorUnknown);
        }
        if !automatic && s.refs == u64::MAX {
            return Err(hipErrorOutOfMemory);
        }
        (!s.automatic && s.refs == 0, !s.callbacks.is_empty())
    };
    if start {
        if let Ok(driver) = zlocm_cuda::driver() {
            // SAFETY: initialize CUDA before registering our drain, so CUDA's exit handlers run afterwards.
            unsafe { (driver.cuInit)(0) };
        }
        if !cupti::start() {
            return Err(hipErrorNotSupported);
        }
        let Some(offset) = cupti::clock_offset() else {
            cupti::stop();
            return Err(hipErrorNotSupported);
        };
        if stream_chunks && !start_delivery_thread() {
            cupti::stop();
            return Err(hipErrorOperatingSystem);
        }
        let mut guard = state();
        let s = guard.as_mut().unwrap();
        s.clock_offset = offset;
        if s.table.is_none() {
            unsafe extern "C" {
                fn __cxa_atexit(callback: extern "C" fn(*mut c_void), data: *mut c_void, owner: *mut c_void) -> i32;
            }
            // SAFETY: CUPTI registration pins the HIP library. A process callback runs before DSO teardown.
            if unsafe { __cxa_atexit(at_exit, std::ptr::null_mut(), std::ptr::null_mut()) } != 0 {
                drop(guard);
                cupti::stop();
                return Err(hipErrorOperatingSystem);
            }
            s.table = Some(vec![0; MAX_CHUNKS].into_boxed_slice());
        }
    }
    let mut guard = state();
    let s = guard.as_mut().unwrap();
    if automatic {
        s.automatic = true;
    } else {
        s.refs += 1;
    }
    ACTIVE.store(true, Ordering::Release);
    Ok(s.total as u64)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipProfilerDisableExt(end: *mut u64) -> hipError_t {
    crate::entry::call("hipProfilerDisableExt", || {
        if CURRENT.get().is_some() {
            return hipErrorIllegalState;
        }
        let control = CONTROL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let last = {
            let mut guard = state();
            let s = guard.get_or_insert_with(State::default);
            let last = s.refs == 1 && !s.automatic;
            s.refs = s.refs.saturating_sub(1);
            last
        };
        let result = if last && active() { finish(true) } else { hipSuccess };
        if !end.is_null() {
            // SAFETY: the caller supplies a writable output.
            unsafe { end.write(state().as_ref().unwrap().total as u64) };
        }
        drop(control);
        if last && result == hipSuccess {
            deliver(usize::MAX, false);
        }
        result
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipProfilerGetRecordsExt(
    chunks: *mut *const *const ApiRecord,
    count: *mut usize,
    capacity: *mut usize,
    total: *mut usize,
) -> hipError_t {
    crate::entry::call("hipProfilerGetRecordsExt", || {
        if chunks.is_null() || count.is_null() || capacity.is_null() || total.is_null() {
            return hipErrorInvalidValue;
        }
        if CURRENT.get().is_some() {
            return hipErrorIllegalState;
        }
        let _control = CONTROL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let guard = state();
        let s = guard.as_ref();
        if s.is_some_and(|s| s.dropped) {
            return hipErrorUnknown;
        }
        // SAFETY: all pointers are writable outputs, checked above.
        unsafe {
            chunks.write(s.and_then(|s| s.table.as_ref()).map_or(std::ptr::null(), |p| p.as_ptr().cast()));
            count.write(s.map_or(0, |s| s.chunks.len()));
            capacity.write(CHUNK_SIZE);
            total.write(s.map_or(0, |s| s.total));
        }
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipProfilerRegisterChunkCallbackExt(
    callback: Option<Callback>,
    data: *mut c_void,
) -> hipError_t {
    crate::entry::call("hipProfilerRegisterChunkCallbackExt", || {
        let Some(callback) = callback else { return hipErrorInvalidValue }; // CLR 7.14.1 rejects NULL.
        let mut guard = state();
        let s = guard.get_or_insert_with(State::default);
        if s.refs != 0 || s.automatic || s.total != 0 {
            return hipErrorIllegalState;
        }
        s.callbacks.push((callback, data as usize));
        hipSuccess
    })
}
