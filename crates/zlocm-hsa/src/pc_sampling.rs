//! HSA host-trap-format samples collected at AMD instruction boundaries on translated AQL dispatches.

use crate::hip::{self, Hip, check};
use crate::runtime::{Agent, is_open};
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::ffi::{c_int, c_void};
use std::sync::{Arc, Condvar, Mutex};
use zlocm_hip_sys::{hipMemcpyDeviceToHost, hipMemcpyHostToDevice};
use zlocm_hsa_sys::*;

const CONFIG: hsa_ven_amd_pcs_configuration_t = hsa_ven_amd_pcs_configuration_t {
    method: HSA_VEN_AMD_PCS_METHOD_HOSTTRAP_V1,
    units: HSA_VEN_AMD_PCS_INTERVAL_UNITS_MICRO_SECONDS,
    min_interval: 1,
    max_interval: 10_000_000,
    flags: 0,
};
const MAX_BYTES: usize = 64 * 1024 * 1024;
const SAMPLE_BYTES: usize = size_of::<Sample>();

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Sample {
    pc: u64,
    exec: u64,
    workgroup: [u32; 3],
    wave: u32,
    hardware_id: u32,
    reserved0: u32,
    reserved1: u64,
    timestamp: u64,
    correlation: u64,
}

const _: () = {
    assert!(SAMPLE_BYTES == 64);
    assert!(std::mem::offset_of!(Sample, timestamp) == 48);
    assert!(std::mem::offset_of!(Sample, correlation) == 56);
};

#[derive(Default)]
struct State {
    active: bool,
    stopping: bool,
    destroyed: bool,
    next: u64,
    inflight: BTreeSet<u64>,
    ready: Vec<Sample>,
    lost: usize,
    notify_at: usize,
}

struct Session {
    device: c_int,
    interval: u64,
    latency: u64,
    capacity: usize,
    callback: unsafe extern "C" fn(*mut c_void, usize, usize, hsa_ven_amd_pcs_data_copy_callback_t, *mut c_void),
    client_data: usize,
    state: Mutex<State>,
    idle: Condvar,
    delivery: Mutex<()>,
}

#[derive(Default)]
struct Registry {
    next: u64,
    sessions: HashMap<u64, Arc<Session>>,
}

static REGISTRY: Mutex<Option<Registry>> = Mutex::new(None);

thread_local! {
    static IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

pub fn available() -> bool {
    hip::hip().ok().is_some_and(|h| h.aql_dispatch().is_some())
}

fn device(agent: hsa_agent_t) -> Result<c_int, hsa_status_t> {
    Agent::of(agent).and_then(Agent::device).ok_or(HSA_STATUS_ERROR_INVALID_AGENT)
}

fn session(handle: hsa_ven_amd_pcs_t) -> Option<Arc<Session>> {
    REGISTRY.lock().unwrap().as_ref()?.sessions.get(&handle.handle).cloned()
}

pub unsafe fn hsa_ven_amd_pcs_iterate_configuration(
    agent: hsa_agent_t,
    callback: hsa_ven_amd_pcs_iterate_configuration_callback_t,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    if let Err(status) = device(agent) {
        return status;
    }
    let Some(callback) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    if !available() {
        return HSA_STATUS_ERROR_NOT_SUPPORTED;
    }
    // SAFETY: the caller provides the callback and its user data.
    unsafe { callback(&CONFIG, data) }
}

pub unsafe fn hsa_ven_amd_pcs_create(
    agent: hsa_agent_t,
    method: hsa_ven_amd_pcs_method_kind_t,
    units: hsa_ven_amd_pcs_units_t,
    interval: usize,
    latency: usize,
    buffer_size: usize,
    callback: hsa_ven_amd_pcs_data_ready_callback_t,
    client_data: *mut c_void,
    out: *mut hsa_ven_amd_pcs_t,
) -> hsa_status_t {
    is_open!();
    let device = match device(agent) {
        Ok(d) => d,
        Err(e) => return e,
    };
    let Some(callback) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    if out.is_null()
        || !(CONFIG.min_interval..=CONFIG.max_interval).contains(&interval)
        || buffer_size == 0
        || !buffer_size.is_multiple_of(SAMPLE_BYTES)
    {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if method != CONFIG.method || units != CONFIG.units || !available() {
        return HSA_STATUS_ERROR_NOT_SUPPORTED;
    }
    if buffer_size > MAX_BYTES {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    }
    let mut registry = REGISTRY.lock().unwrap();
    let registry = registry.get_or_insert_with(Registry::default);
    if registry.sessions.values().any(|session| session.device == device) {
        return HSA_STATUS_ERROR_RESOURCE_BUSY;
    }
    let capacity = buffer_size / SAMPLE_BYTES;
    registry.next += 1;
    registry.sessions.insert(
        registry.next,
        Arc::new(Session {
            device,
            interval: interval as u64 * 1000,
            latency: (latency as u64).saturating_mul(1000),
            capacity,
            callback,
            client_data: client_data as usize,
            state: Mutex::new(State { notify_at: capacity, ..Default::default() }),
            idle: Condvar::new(),
            delivery: Mutex::new(()),
        }),
    );
    // SAFETY: the non-null output points to one handle supplied by the caller.
    unsafe { out.write(hsa_ven_amd_pcs_t { handle: registry.next }) };
    HSA_STATUS_SUCCESS
}

pub fn hsa_ven_amd_pcs_create_from_id(
    _id: u32,
    agent: hsa_agent_t,
    _method: hsa_ven_amd_pcs_method_kind_t,
    _units: hsa_ven_amd_pcs_units_t,
    _interval: usize,
    _latency: usize,
    _size: usize,
    _callback: hsa_ven_amd_pcs_data_ready_callback_t,
    _data: *mut c_void,
    _out: *mut hsa_ven_amd_pcs_t,
) -> hsa_status_t {
    is_open!();
    device(agent).err().unwrap_or(HSA_STATUS_ERROR_NOT_SUPPORTED)
}

pub fn hsa_ven_amd_pcs_start(handle: hsa_ven_amd_pcs_t) -> hsa_status_t {
    is_open!();
    let Some(session) = session(handle) else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let mut state = session.state.lock().unwrap();
    if state.destroyed {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if state.stopping {
        return HSA_STATUS_ERROR_RESOURCE_BUSY;
    }
    state.active = true;
    HSA_STATUS_SUCCESS
}

pub fn hsa_ven_amd_pcs_stop(handle: hsa_ven_amd_pcs_t) -> hsa_status_t {
    is_open!();
    if IN_CALLBACK.get() {
        return HSA_STATUS_ERROR_RESOURCE_BUSY;
    }
    let Some(session) = session(handle) else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let mut state = session.state.lock().unwrap();
    if state.destroyed {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if !state.active {
        return HSA_STATUS_SUCCESS;
    }
    state.active = false;
    state.stopping = true;
    while !state.inflight.is_empty() {
        state = session.idle.wait(state).unwrap();
    }
    state.stopping = false;
    HSA_STATUS_SUCCESS
}

pub fn hsa_ven_amd_pcs_destroy(handle: hsa_ven_amd_pcs_t) -> hsa_status_t {
    is_open!();
    if IN_CALLBACK.get() {
        return HSA_STATUS_ERROR_RESOURCE_BUSY;
    }
    let Some(session) = session(handle) else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let mut state = session.state.lock().unwrap();
    if state.destroyed {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    state.active = false;
    state.destroyed = true;
    while !state.inflight.is_empty() {
        state = session.idle.wait(state).unwrap();
    }
    drop(state);
    let _delivery = session.delivery.lock().unwrap();
    REGISTRY.lock().unwrap().as_mut().unwrap().sessions.remove(&handle.handle);
    HSA_STATUS_SUCCESS
}

pub fn hsa_ven_amd_pcs_flush(handle: hsa_ven_amd_pcs_t) -> hsa_status_t {
    is_open!();
    if IN_CALLBACK.get() {
        return HSA_STATUS_ERROR_RESOURCE_BUSY;
    }
    let Some(session) = session(handle) else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let mut state = session.state.lock().unwrap();
    let cutoff = state.next;
    while state.inflight.first().is_some_and(|id| *id <= cutoff) && !state.destroyed {
        state = session.idle.wait(state).unwrap();
    }
    if state.destroyed {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    drop(state);
    session.deliver(true);
    HSA_STATUS_SUCCESS
}

struct CopyTask {
    samples: Vec<Sample>,
    bytes: usize,
    stopped: bool,
}

unsafe extern "C" fn copy(data: *mut c_void, size: usize, dst: *mut c_void) -> hsa_status_t {
    if data.is_null() || size != 0 && dst.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the task is borrowed through the client callback and the output is writable for size bytes.
    let task = unsafe { &mut *data.cast::<CopyTask>() };
    if size == 0 {
        task.stopped = true;
        return HSA_STATUS_SUCCESS;
    }
    let total = task.samples.len() * SAMPLE_BYTES;
    if task.stopped || !size.is_multiple_of(SAMPLE_BYTES) || size > total - task.bytes {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: both ranges are disjoint and cover the checked size.
    unsafe {
        std::ptr::copy_nonoverlapping(task.samples.as_ptr().cast::<u8>().add(task.bytes), dst.cast::<u8>(), size)
    };
    task.bytes += size;
    HSA_STATUS_SUCCESS
}

impl Session {
    fn notification_threshold(&self, samples: u64, observed_ns: u64) -> usize {
        // Estimate the records that can arrive while the client prepares its destination buffer.
        let reserve = (u128::from(samples) * u128::from(self.latency)).div_ceil(u128::from(observed_ns));
        self.capacity - reserve.min((self.capacity - 1) as u128) as usize
    }

    fn deliver(&self, partial: bool) {
        let _serial = self.delivery.lock().unwrap();
        let (samples, lost) = {
            let mut state = self.state.lock().unwrap();
            if state.destroyed || state.ready.len() < state.notify_at && !partial {
                return;
            }
            (std::mem::take(&mut state.ready), std::mem::take(&mut state.lost))
        };
        if samples.is_empty() && lost == 0 {
            return;
        }
        let mut task = CopyTask { samples, bytes: 0, stopped: false };
        IN_CALLBACK.set(true);
        // SAFETY: this callback and its data were registered by the client. CopyTask remains live until it returns.
        unsafe {
            (self.callback)(
                self.client_data as *mut c_void,
                task.samples.len() * SAMPLE_BYTES,
                lost,
                Some(copy),
                (&raw mut task).cast(),
            );
        }
        IN_CALLBACK.set(false);
        if task.bytes != task.samples.len() * SAMPLE_BYTES {
            task.samples.drain(..task.bytes / SAMPLE_BYTES);
            let mut state = self.state.lock().unwrap();
            if state.destroyed {
                return;
            }
            task.samples.append(&mut state.ready);
            if task.samples.len() > self.capacity * 4 {
                state.lost = state.lost.saturating_add(task.samples.len() - self.capacity * 4);
                task.samples.truncate(self.capacity * 4);
            }
            state.ready = task.samples;
        }
    }
}

pub(crate) struct Capture {
    session: Arc<Session>,
    id: u64,
    hip: &'static Hip,
    pub(crate) buffer: u64,
}

pub(crate) fn begin(device: c_int, hip: &'static Hip) -> Option<Capture> {
    let session = REGISTRY.lock().unwrap().as_ref()?.sessions.values().find(|s| s.device == device)?.clone();
    let id = {
        let mut state = session.state.lock().unwrap();
        if !state.active {
            return None;
        }
        state.next += 1;
        let id = state.next;
        state.inflight.insert(id);
        id
    };
    let mut capture = Capture { session, id, hip, buffer: 0 };
    let capacity = capture.session.capacity as u64;
    let header = [0u64, capture.session.interval, capacity, 0];
    let mut buffer = std::ptr::null_mut();
    // SAFETY: the current queue thread owns this dispatch's buffer on its device.
    unsafe {
        check((hip.hipMalloc)(&mut buffer, size_of_val(&header) + capacity as usize * SAMPLE_BYTES)).ok()?;
        capture.buffer = buffer as u64;
        check((hip.hipMemcpy)(buffer, header.as_ptr().cast(), size_of_val(&header), hipMemcpyHostToDevice)).ok()?;
    }
    Some(capture)
}

impl Capture {
    pub(crate) fn collect(self, start: u64, end: u64, correlation: u64) {
        let mut header = [0u64; 4];
        // SAFETY: the queue has synchronized and the allocation stays alive until Capture is dropped.
        let read = unsafe {
            (self.hip.hipMemcpy)(
                header.as_mut_ptr().cast(),
                self.buffer as *const c_void,
                size_of_val(&header),
                hipMemcpyDeviceToHost,
            )
        };
        if check(read).is_err() {
            return;
        }
        let count = header[0].min(header[2]) as usize;
        let lost = header[0].saturating_sub(count as u64) as usize;
        let mut data = vec![Sample::default(); count];
        // SAFETY: the device buffer has count initialized records after the header. The queue has synchronized.
        let read = unsafe {
            (self.hip.hipMemcpy)(
                data.as_mut_ptr().cast(),
                (self.buffer + size_of_val(&header) as u64) as *const c_void,
                count * SAMPLE_BYTES,
                hipMemcpyDeviceToHost,
            )
        };
        if check(read).is_err() {
            return;
        }
        // Align the last exiting wave's timer with the queue's observed completion. This excludes JIT time.
        let last = header[3].max(data.iter().map(|sample| sample.timestamp).max().unwrap_or(0));
        let first = data.iter().map(|sample| sample.timestamp).min();
        for sample in &mut data {
            let ns = end.saturating_sub(last.saturating_sub(sample.timestamp)).max(start);
            sample.timestamp = crate::queue::gpu_ticks(ns);
            sample.correlation = correlation;
        }
        let session = self.session.clone();
        {
            let mut state = session.state.lock().unwrap();
            if state.destroyed {
                return;
            }
            if let Some(first) = first {
                // Include the first interval before the earliest sample. The device's count includes overflow.
                let span = last.saturating_sub(first).saturating_add(session.interval);
                state.notify_at = session.notification_threshold(header[0], span);
            }
            let room = (session.capacity * 4).saturating_sub(state.ready.len());
            state.lost = state.lost.saturating_add(lost).saturating_add(data.len().saturating_sub(room));
            state.ready.extend(data.into_iter().take(room));
        }
        drop(self);
        session.deliver(false);
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        if self.buffer != 0 {
            // SAFETY: this owns the allocation, which is still on the current queue's device.
            unsafe { (self.hip.hipFree)(self.buffer as *mut c_void) };
        }
        let mut state = self.session.state.lock().unwrap();
        state.inflight.remove(&self.id);
        self.session.idle.notify_all();
    }
}
