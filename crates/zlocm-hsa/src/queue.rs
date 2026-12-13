//! AQL queues. A queue is an `amd_queue_v2_t` and its ring of 64-byte packets in page-locked host memory (the
//! `hsa_queue_t*` programs get is its address, as ROCr's is), with a doorbell signal. A packet processor thread per
//! queue plays the command processor: it waits for the packet at the read index to get a valid header, runs it in
//! order (kernel dispatches through HIP on the queue's stream, barrier-AND/OR and AMD barrier-value packets on the
//! host), signals its completion signal, then marks it invalid and advances the read index, as ROCr's packet
//! processors do. An error (a packet of an unknown format, a dispatch of an unknown kernel object or one HIP
//! rejects) inactivates the queue and calls its error callback (ROCr's default prints the error and aborts).

use crate::hip::{self, check};
use crate::runtime::{Agent, Kind, agent, bad_ptr, is_open};
use crate::signal;
use std::ffi::{c_int, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, Ordering};
use zlocm_hip_sys::{hipEvent_t, hipStream_t};
use zlocm_hsa_sys::*;

/// `GpuAgent::minAqlSize_` and `maxAqlSize_`, in packets.
pub const MIN_SIZE: u32 = 0x40;
pub const MAX_SIZE: u32 = 0x20000;
const PACKET: usize = 64;

/// `kInvalidHeader`: the header a consumed packet gets.
const INVALID_HEADER: u16 = (HSA_PACKET_TYPE_INVALID as u16) << HSA_PACKET_HEADER_TYPE | 1 << HSA_PACKET_HEADER_BARRIER;

type Callback = unsafe extern "C" fn(status: hsa_status_t, source: *mut hsa_queue_t, data: *mut c_void);

/// A queue: its packets' memory and what processes them.
pub struct Queue {
    amd: *mut amd_queue_v2_t,
    pub agent: &'static Agent,
    doorbell: hsa_signal_t,
    /// Whether this runtime created the doorbell (and destroys it with the queue).
    own_doorbell: bool,
    callback: Option<Callback>,
    data: usize,
    /// For a GPU queue: its HIP stream; null for a soft queue.
    stream: usize,
    stop: AtomicBool,
    active: AtomicBool,
    profiling: AtomicBool,
    cu_mask: Mutex<Vec<u32>>,
    priority: AtomicU32,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

// SAFETY: the queue's memory is shared with the program and its kernels by design; its fields are atomics,
// mutexes or set once.
unsafe impl Send for Queue {}
unsafe impl Sync for Queue {}

impl Queue {
    fn hsa(&self) -> *mut hsa_queue_t {
        self.amd.cast()
    }

    fn write_index(&self) -> &AtomicU64 {
        // SAFETY: an aligned u64 of the queue's memory, alive as long as the queue.
        unsafe { AtomicU64::from_ptr(&raw mut (*self.amd).write_dispatch_id) }
    }

    fn read_index(&self) -> &AtomicU64 {
        // SAFETY: as `write_index`.
        unsafe { AtomicU64::from_ptr(&raw mut (*self.amd).read_dispatch_id) }
    }

    fn size(&self) -> u64 {
        // SAFETY: set at creation.
        unsafe { (*self.amd).hsa_queue.size as u64 }
    }

    /// The packet at an index (modulo the ring's size).
    fn packet(&self, index: u64) -> *mut u8 {
        // SAFETY: the ring holds `size` packets.
        unsafe { (*self.amd).hsa_queue.base_address.cast::<u8>().add((index % self.size()) as usize * PACKET) }
    }
}

static QUEUES: Mutex<Vec<&'static Queue>> = Mutex::new(Vec::new());

/// The queue of a `hsa_queue_t*`, if it is one of this runtime's.
pub fn of(q: *const hsa_queue_t) -> Option<&'static Queue> {
    QUEUES.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().find(|x| x.amd as *const hsa_queue_t == q)
}

macro_rules! queue {
    ($q:expr) => {
        match of($q) {
            Some(q) => q,
            None => return HSA_STATUS_ERROR_INVALID_QUEUE,
        }
    };
}

/// Page-locked host memory of `bytes`, zeroed (HIP's, else the heap's, page aligned).
fn pinned(bytes: usize) -> Option<*mut u8> {
    let mut p: *mut c_void = std::ptr::null_mut();
    let h = hip::hip().ok()?;
    // SAFETY: a valid out-pointer.
    if unsafe { (h.hipHostMalloc)(&mut p, bytes, 0) } != zlocm_hip_sys::hipSuccess || p.is_null() {
        return None;
    }
    // SAFETY: `bytes` of fresh memory.
    unsafe { p.cast::<u8>().write_bytes(0, bytes) };
    Some(p.cast())
}

fn unpin(p: *mut u8) {
    if let Ok(h) = hip::hip() {
        // SAFETY: memory of `pinned`.
        unsafe { (h.hipHostFree)(p.cast()) };
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// A queue of `size` packets in the agent's name with `doorbell` (none: a new one).
fn make(
    agent: &'static Agent,
    size: u32,
    ty: u32,
    features: u32,
    doorbell: Option<hsa_signal_t>,
) -> Option<&'static Queue> {
    let amd = pinned(size_of::<amd_queue_v2_t>())?.cast::<amd_queue_v2_t>();
    let Some(ring) = pinned(size as usize * PACKET) else {
        unpin(amd.cast());
        return None;
    };
    for i in 0..size as usize {
        // SAFETY: the ring's packets.
        unsafe { AtomicU16::from_ptr(ring.add(i * PACKET).cast()).store(INVALID_HEADER, Ordering::Relaxed) };
    }
    let own = doorbell.is_none();
    let doorbell = doorbell.unwrap_or_else(|| signal::create(0, AMD_SIGNAL_KIND_USER as i64).handle());
    // SAFETY: the queue's fresh memory.
    unsafe {
        let q = &mut *amd;
        q.hsa_queue.type_ = ty;
        q.hsa_queue.features = features;
        q.hsa_queue.base_address = ring.cast();
        q.hsa_queue.doorbell_signal = doorbell;
        q.hsa_queue.size = size;
        q.hsa_queue.id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        q.queue_properties = AMD_QUEUE_PROPERTIES_IS_PTR64 as u32;
        if agent.kind != Kind::Cpu {
            q.max_cu_id = agent.gpu.compute_units.saturating_sub(1);
            q.max_wave_id = agent.gpu.threads_per_cu / agent.gpu.wave.max(1) - 1;
        }
    }
    let q: &'static Queue = Box::leak(Box::new(Queue {
        amd,
        agent,
        doorbell,
        own_doorbell: own,
        callback: None,
        data: 0,
        stream: 0,
        stop: AtomicBool::new(false),
        active: AtomicBool::new(true),
        profiling: AtomicBool::new(false),
        cu_mask: Mutex::new(Vec::new()),
        priority: AtomicU32::new(HSA_AMD_QUEUE_PRIORITY_NORMAL),
        thread: Mutex::new(None),
    }));
    Some(q)
}

pub unsafe fn hsa_queue_create(
    agent: hsa_agent_t,
    size: u32,
    ty: hsa_queue_type32_t,
    callback: Option<Callback>,
    data: *mut c_void,
    private_segment_size: u32,
    group_segment_size: u32,
    queue: *mut *mut hsa_queue_t,
) -> hsa_status_t {
    let _ = (private_segment_size, group_segment_size);
    is_open!();
    if queue.is_null() || size == 0 || !size.is_power_of_two() || ty > HSA_QUEUE_TYPE_COOPERATIVE {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let a = agent!(agent);
    let Some(device) = a.device() else {
        // No packet processor on the CPU (`CpuAgent::QueueCreate`).
        return HSA_STATUS_ERROR;
    };
    if size > MAX_SIZE {
        return HSA_STATUS_ERROR_INVALID_QUEUE_CREATION;
    }
    if ty == HSA_QUEUE_TYPE_COOPERATIVE && !a.gpu.cooperative {
        return HSA_STATUS_ERROR_INVALID_QUEUE_CREATION;
    }
    let size = size.max(MIN_SIZE);
    let Ok(stream) = hip::on_device(device, |h| {
        let mut s: hipStream_t = std::ptr::null_mut();
        // SAFETY: a valid out-pointer.
        check(unsafe { (h.hipStreamCreateWithFlags)(&mut s, zlocm_hip_sys::hipStreamNonBlocking) }).map(|_| s)
    })
    .and_then(|r| r) else {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    };
    let Some(q) = make(a, size, ty, HSA_QUEUE_FEATURE_KERNEL_DISPATCH, None) else {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    };
    // SAFETY: `make` returns a leaked queue only this function refers to so far.
    unsafe {
        let m = q as *const Queue as *mut Queue;
        (*m).callback = callback;
        (*m).data = data as usize;
        (*m).stream = stream as usize;
    }
    QUEUES.lock().unwrap_or_else(|e| e.into_inner()).push(q);
    let thread = std::thread::Builder::new()
        .name("zlocm-hsa-aql".into())
        .spawn(move || process(q, device))
        .expect("a queue's packet processor starts");
    *q.thread.lock().unwrap_or_else(|e| e.into_inner()) = Some(thread);
    // SAFETY: checked not null.
    unsafe { *queue = q.hsa() };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_soft_queue_create(
    region: hsa_region_t,
    size: u32,
    ty: hsa_queue_type32_t,
    features: u32,
    doorbell_signal: hsa_signal_t,
    queue: *mut *mut hsa_queue_t,
) -> hsa_status_t {
    is_open!();
    if queue.is_null() || size == 0 || !size.is_power_of_two() || ty > HSA_QUEUE_TYPE_COOPERATIVE || features == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Some(p) = crate::runtime::Pool::of(region.handle) else { return HSA_STATUS_ERROR_INVALID_REGION };
    if signal::of(doorbell_signal).is_none() {
        return HSA_STATUS_ERROR_INVALID_SIGNAL;
    }
    let Some(q) = make(p.owner, size, ty, features, Some(doorbell_signal)) else {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    };
    QUEUES.lock().unwrap_or_else(|e| e.into_inner()).push(q);
    // SAFETY: checked not null.
    unsafe { *queue = q.hsa() };
    HSA_STATUS_SUCCESS
}

/// Stops a queue's processor (when it has one) and waits for it.
fn halt(q: &'static Queue) {
    q.stop.store(true, Ordering::Release);
    signal::notify();
    let t = q.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(t) = t
        && t.thread().id() != std::thread::current().id()
    {
        let _ = t.join();
    }
}

pub unsafe fn hsa_queue_destroy(queue: *mut hsa_queue_t) -> hsa_status_t {
    is_open!();
    bad_ptr!(queue);
    let q = queue!(queue);
    QUEUES.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| !std::ptr::eq(*x, q));
    halt(q);
    if q.stream != 0 {
        let _ = hip::hip().map(|h| {
            // SAFETY: the queue's own stream.
            unsafe {
                (h.hipStreamSynchronize)(q.stream as hipStream_t);
                (h.hipStreamDestroy)(q.stream as hipStream_t)
            }
        });
    }
    if q.own_doorbell {
        let _ = signal::hsa_signal_destroy(q.doorbell);
    }
    // SAFETY: the queue's memory, which nothing of this runtime uses any more.
    unsafe {
        unpin((*q.amd).hsa_queue.base_address.cast());
    }
    unpin(q.amd.cast());
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_queue_inactivate(queue: *mut hsa_queue_t) -> hsa_status_t {
    is_open!();
    bad_ptr!(queue);
    let q = queue!(queue);
    q.active.store(false, Ordering::Release);
    halt(q);
    HSA_STATUS_SUCCESS
}

/// The queue's read index; 0 for a pointer that is no queue (ROCr reads through any pointer).
fn read_of(queue: *const hsa_queue_t) -> &'static AtomicU64 {
    static ZERO: AtomicU64 = AtomicU64::new(0);
    if queue.is_null() {
        return &ZERO;
    }
    // SAFETY: a queue's `amd_queue_t`, which every AQL queue (this runtime's or a program's own) starts with.
    unsafe { AtomicU64::from_ptr(&raw mut (*queue.cast_mut().cast::<amd_queue_t>()).read_dispatch_id) }
}

fn write_of(queue: *const hsa_queue_t) -> &'static AtomicU64 {
    static ZERO: AtomicU64 = AtomicU64::new(0);
    if queue.is_null() {
        return &ZERO;
    }
    // SAFETY: as `read_of`.
    unsafe { AtomicU64::from_ptr(&raw mut (*queue.cast_mut().cast::<amd_queue_t>()).write_dispatch_id) }
}

macro_rules! index_ops {
    ($($load_read:ident, $load_write:ident;)*) => {
        $(
            pub fn $load_read(queue: *const hsa_queue_t) -> u64 {
                read_of(queue).load(Ordering::SeqCst)
            }
            pub fn $load_write(queue: *const hsa_queue_t) -> u64 {
                write_of(queue).load(Ordering::SeqCst)
            }
        )*
    };
}

index_ops! {
    hsa_queue_load_read_index_acquire, hsa_queue_load_write_index_acquire;
    hsa_queue_load_read_index_relaxed, hsa_queue_load_write_index_relaxed;
    hsa_queue_load_read_index_scacquire, hsa_queue_load_write_index_scacquire;
}

macro_rules! store_ops {
    ($($store_read:ident, $store_write:ident;)*) => {
        $(
            pub fn $store_read(queue: *const hsa_queue_t, value: u64) {
                read_of(queue).store(value, Ordering::SeqCst);
                signal::notify();
            }
            pub fn $store_write(queue: *const hsa_queue_t, value: u64) {
                write_of(queue).store(value, Ordering::SeqCst);
            }
        )*
    };
}

store_ops! {
    hsa_queue_store_read_index_relaxed, hsa_queue_store_write_index_relaxed;
    hsa_queue_store_read_index_release, hsa_queue_store_write_index_release;
    hsa_queue_store_read_index_screlease, hsa_queue_store_write_index_screlease;
}

macro_rules! rmw_ops {
    ($($add:ident, $cas:ident;)*) => {
        $(
            pub fn $add(queue: *const hsa_queue_t, value: u64) -> u64 {
                write_of(queue).fetch_add(value, Ordering::SeqCst)
            }
            pub fn $cas(queue: *const hsa_queue_t, expected: u64, value: u64) -> u64 {
                write_of(queue).compare_exchange(expected, value, Ordering::SeqCst, Ordering::SeqCst).unwrap_or_else(|x| x)
            }
        )*
    };
}

rmw_ops! {
    hsa_queue_add_write_index_acq_rel, hsa_queue_cas_write_index_acq_rel;
    hsa_queue_add_write_index_acquire, hsa_queue_cas_write_index_acquire;
    hsa_queue_add_write_index_relaxed, hsa_queue_cas_write_index_relaxed;
    hsa_queue_add_write_index_release, hsa_queue_cas_write_index_release;
    hsa_queue_add_write_index_scacq_screl, hsa_queue_cas_write_index_scacq_screl;
    hsa_queue_add_write_index_scacquire, hsa_queue_cas_write_index_scacquire;
    hsa_queue_add_write_index_screlease, hsa_queue_cas_write_index_screlease;
}

pub unsafe fn hsa_amd_queue_cu_set_mask(
    queue: *const hsa_queue_t,
    num_cu_mask_count: u32,
    cu_mask: *const u32,
) -> hsa_status_t {
    is_open!();
    let q = queue!(queue);
    if num_cu_mask_count != 0 {
        bad_ptr!(cu_mask);
    }
    if !num_cu_mask_count.is_multiple_of(32) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let words = (num_cu_mask_count / 32) as usize;
    // SAFETY: the caller's mask of `num_cu_mask_count` bits.
    let mask = if words == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(cu_mask, words) }.to_vec() };
    // Bits past the device's compute units are dropped: `HSA_STATUS_CU_MASK_REDUCED` as ROCr says it.
    let cus = q.agent.gpu.compute_units as usize;
    let reduced = mask.iter().enumerate().any(|(w, &m)| (0..32).any(|b| m >> b & 1 != 0 && w * 32 + b >= cus));
    *q.cu_mask.lock().unwrap_or_else(|e| e.into_inner()) = mask;
    if reduced { HSA_STATUS_CU_MASK_REDUCED } else { HSA_STATUS_SUCCESS }
}

pub unsafe fn hsa_amd_queue_cu_get_mask(
    queue: *const hsa_queue_t,
    num_cu_mask_count: u32,
    cu_mask: *mut u32,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(cu_mask);
    let q = queue!(queue);
    if num_cu_mask_count == 0 || !num_cu_mask_count.is_multiple_of(32) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let words = (num_cu_mask_count / 32) as usize;
    let set = q.cu_mask.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let cus = q.agent.gpu.compute_units as usize;
    // SAFETY: the caller's array of `words` words.
    let out = unsafe { std::slice::from_raw_parts_mut(cu_mask, words) };
    for (w, o) in out.iter_mut().enumerate() {
        // An unset mask is every compute unit.
        let all = (0..32).filter(|b| w * 32 + b < cus).fold(0u32, |m, b| m | 1 << b);
        *o = if set.is_empty() { all } else { set.get(w).copied().unwrap_or(0) & all };
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_queue_set_priority(queue: *mut hsa_queue_t, priority: hsa_amd_queue_priority_t) -> hsa_status_t {
    is_open!();
    bad_ptr!(queue);
    let q = queue!(queue);
    if priority > HSA_AMD_QUEUE_PRIORITY_HIGH {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    q.priority.store(priority, Ordering::Release);
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_queue_get_info(
    queue: *mut hsa_queue_t,
    attribute: hsa_queue_info_attribute_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(queue, value);
    let q = queue!(queue);
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match attribute {
            HSA_AMD_QUEUE_INFO_AGENT => *value.cast::<hsa_agent_t>() = q.agent.handle(),
            HSA_AMD_QUEUE_INFO_DOORBELL_ID => *value.cast::<u64>() = (*q.amd).hsa_queue.id,
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_profiling_set_profiler_enabled(queue: *mut hsa_queue_t, enable: c_int) -> hsa_status_t {
    is_open!();
    let q = queue!(queue);
    q.profiling.store(enable != 0, Ordering::Release);
    // SAFETY: the queue's own memory.
    unsafe {
        let p = &mut (*q.amd).queue_properties;
        if enable != 0 {
            *p |= AMD_QUEUE_PROPERTIES_ENABLE_PROFILING as u32;
        } else {
            *p &= !(AMD_QUEUE_PROPERTIES_ENABLE_PROFILING as u32);
        }
    }
    HSA_STATUS_SUCCESS
}

/// The scratch memory a dispatch may use: what CUDA gives a thread's local memory is not limited by the runtime.
pub fn scratch_limit(a: &Agent) -> u64 {
    a.gpu.memory / 4
}

/// The GPU's clock (100 MHz) at a system clock time.
pub fn gpu_ticks(system_ns: u64) -> u64 {
    system_ns / (1_000_000_000 / crate::info::GPU_WALLCLOCK_HZ)
}

/// Waits for a dependency signal to reach 0 (a null signal is met); `false` when the queue stops first.
fn wait_zero(q: &Queue, s: hsa_signal_t) -> bool {
    if s.handle == 0 {
        return true;
    }
    signal::poll(None, false, || {
        if q.stop.load(Ordering::Acquire) {
            return Some(false);
        }
        match signal::of(s) {
            None => Some(true),
            Some(b) => (b.value().load(Ordering::Acquire) == 0).then_some(true),
        }
    })
    .unwrap_or(false)
}

/// Decrements a completion signal (none for a null handle) after recording the times of the work it completes.
fn complete(s: hsa_signal_t, start: u64, end: u64) {
    if let Some(b) = signal::of(s) {
        b.set_times(start, end);
        b.value().fetch_sub(1, Ordering::AcqRel);
        signal::notify();
    }
}

/// The packet processor of a queue on `device`.
fn process(q: &'static Queue, device: c_int) {
    let Ok(h) = hip::hip() else { return };
    // SAFETY: the processor's own thread runs on the queue's device.
    unsafe { (h.hipSetDevice)(device) };
    let (mut start_ev, mut stop_ev): (hipEvent_t, hipEvent_t) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: valid out-pointers.
    unsafe {
        (h.hipEventCreateWithFlags)(&mut start_ev, 0);
        (h.hipEventCreateWithFlags)(&mut stop_ev, 0);
    }
    loop {
        if q.stop.load(Ordering::Acquire) {
            break;
        }
        let read = q.read_index().load(Ordering::Acquire);
        let packet = q.packet(read);
        // SAFETY: the ring's packet header.
        let header = unsafe { AtomicU16::from_ptr(packet.cast()) };
        let ready = signal::poll(None, false, || {
            if q.stop.load(Ordering::Acquire) {
                return Some(false);
            }
            let w = q.write_index().load(Ordering::Acquire);
            let ty = header.load(Ordering::Acquire) as u32 >> HSA_PACKET_HEADER_TYPE & 0xff;
            (w > read && ty != HSA_PACKET_TYPE_INVALID).then_some(true)
        });
        if ready != Some(true) {
            break;
        }
        let ty = header.load(Ordering::Acquire) as u32 >> HSA_PACKET_HEADER_TYPE & 0xff;
        // SAFETY: a packet the program published (its header is valid), of the type its header says.
        let r = unsafe {
            match ty {
                HSA_PACKET_TYPE_KERNEL_DISPATCH => {
                    dispatch(q, h, &*packet.cast::<hsa_kernel_dispatch_packet_t>(), start_ev, stop_ev)
                }
                HSA_PACKET_TYPE_BARRIER_AND | HSA_PACKET_TYPE_BARRIER_OR => {
                    let p = &*packet.cast::<hsa_barrier_and_packet_t>();
                    let start = crate::system::system_clock();
                    let deps = p.dep_signal;
                    let ok = if ty == HSA_PACKET_TYPE_BARRIER_AND {
                        deps.iter().all(|&s| wait_zero(q, s))
                    } else if deps.iter().all(|s| s.handle == 0) {
                        true
                    } else {
                        signal::poll(None, false, || {
                            if q.stop.load(Ordering::Acquire) {
                                return Some(false);
                            }
                            deps.iter()
                                .any(|s| signal::of(*s).is_some_and(|b| b.value().load(Ordering::Acquire) == 0))
                                .then_some(true)
                        })
                        .unwrap_or(false)
                    };
                    if !ok {
                        break;
                    }
                    let end = crate::system::system_clock();
                    complete(p.completion_signal, gpu_ticks(start), gpu_ticks(end));
                    Ok(())
                }
                HSA_PACKET_TYPE_VENDOR_SPECIFIC => {
                    let p = &*packet.cast::<hsa_amd_barrier_value_packet_t>();
                    if p.header.AmdFormat as u32 != HSA_AMD_PACKET_TYPE_BARRIER_VALUE {
                        Err(HSA_STATUS_ERROR_INVALID_PACKET_FORMAT)
                    } else {
                        let start = crate::system::system_clock();
                        let ok = signal::poll(None, false, || {
                            if q.stop.load(Ordering::Acquire) {
                                return Some(false);
                            }
                            let v = signal::of(p.signal).map(|b| b.value().load(Ordering::Acquire)).unwrap_or(0);
                            signal::met(p.cond, v & p.mask, p.value).unwrap_or(true).then_some(true)
                        })
                        .unwrap_or(false);
                        if !ok {
                            break;
                        }
                        complete(p.completion_signal, gpu_ticks(start), gpu_ticks(crate::system::system_clock()));
                        Ok(())
                    }
                }
                _ => Err(HSA_STATUS_ERROR_INVALID_PACKET_FORMAT),
            }
        };
        if let Err(status) = r {
            fail(q, status);
            break;
        }
        header.store(INVALID_HEADER, Ordering::Release);
        q.read_index().store(read + 1, Ordering::Release);
        signal::notify();
    }
    // SAFETY: the processor's own events.
    unsafe {
        (h.hipEventDestroy)(start_ev);
        (h.hipEventDestroy)(stop_ev);
    }
}

/// Inactivates a queue after an error and tells the program (ROCr's default handler prints it and aborts).
fn fail(q: &'static Queue, status: hsa_status_t) {
    q.active.store(false, Ordering::Release);
    q.stop.store(true, Ordering::Release);
    match q.callback {
        // SAFETY: the program's callback with its data.
        Some(cb) => unsafe { cb(status, q.hsa(), q.data as *mut c_void) },
        None => {
            let mut msg: *const std::ffi::c_char = std::ptr::null();
            let _ = crate::system::hsa_status_string(status, Some(&mut msg));
            let text = if msg.is_null() {
                "UNKNOWN ERROR".into()
            } else {
                // SAFETY: a status string of this runtime.
                unsafe { std::ffi::CStr::from_ptr(msg) }.to_string_lossy()
            };
            eprintln!("Queue at {:p} inactivated due to async error:\n\t{text}", q.hsa());
            std::process::abort();
        }
    }
}

/// `HIP_LAUNCH_PARAM_BUFFER_POINTER`, `_BUFFER_SIZE` and `_END`.
const PARAM_BUFFER_POINTER: usize = 1;
const PARAM_BUFFER_SIZE: usize = 2;
const PARAM_END: usize = 3;

/// Runs a kernel dispatch packet on the queue's stream and waits for it.
fn dispatch(
    q: &'static Queue,
    h: &'static hip::Hip,
    p: &hsa_kernel_dispatch_packet_t,
    start_ev: hipEvent_t,
    stop_ev: hipEvent_t,
) -> Result<(), hsa_status_t> {
    let Some(k) = crate::exec::kernel(p.kernel_object) else { return Err(HSA_STATUS_ERROR_ILLEGAL_INSTRUCTION) };
    // SAFETY: the header and setup words of a packet, plain integers either way.
    let setup = unsafe { p.__bindgen_anon_1.__bindgen_anon_1.setup };
    let dims = (setup >> HSA_KERNEL_DISPATCH_PACKET_SETUP_DIMENSIONS) & 3;
    let pick = |v: u32, d: u16| if (dims as u32) > d as u32 { v.max(1) } else { 1 };
    let grid = [pick(p.grid_size_x, 0), pick(p.grid_size_y, 1), pick(p.grid_size_z, 2)];
    let block =
        [pick(p.workgroup_size_x as u32, 0), pick(p.workgroup_size_y as u32, 1), pick(p.workgroup_size_z as u32, 2)];
    let mut args = vec![0u8; k.kernarg_size as usize];
    if !args.is_empty() && !p.kernarg_address.is_null() {
        // SAFETY: the kernel's kernarg segment the packet points at, host or device memory.
        let e = unsafe {
            (h.hipMemcpy)(args.as_mut_ptr().cast(), p.kernarg_address, args.len(), zlocm_hip_sys::hipMemcpyDefault)
        };
        check(e).map_err(|_| HSA_STATUS_ERROR_INVALID_ARGUMENT)?;
    }
    let mut size = args.len();
    let mut extra = [
        PARAM_BUFFER_POINTER as *mut c_void,
        args.as_mut_ptr().cast(),
        PARAM_BUFFER_SIZE as *mut c_void,
        (&raw mut size).cast(),
        PARAM_END as *mut c_void,
    ];
    let dynamic = p.group_segment_size.saturating_sub(k.group_fixed) as usize;
    let stream = q.stream as hipStream_t;
    let host_start = crate::system::system_clock();
    // SAFETY: a kernel of the device's module with its arguments; the stream and events are the queue's.
    let e = unsafe {
        (h.hipExtModuleLaunchKernel)(
            k.function,
            grid[0],
            grid[1],
            grid[2],
            block[0],
            block[1],
            block[2],
            dynamic,
            stream,
            std::ptr::null_mut(),
            extra.as_mut_ptr(),
            start_ev,
            stop_ev,
            // zlocm-hip's `DISPATCH_PACKET`: partial workgroups as ROCr's packet processor runs them.
            1 << 31,
        )
    };
    check(e).map_err(|_| HSA_STATUS_ERROR_INVALID_ISA)?;
    // SAFETY: the queue's stream.
    check(unsafe { (h.hipStreamSynchronize)(stream) }).map_err(|_| HSA_STATUS_ERROR_EXCEPTION)?;
    let end = crate::system::system_clock();
    let mut ms = 0f32;
    // SAFETY: both events were recorded around the launch.
    let start = if unsafe { (h.hipEventElapsedTime)(&mut ms, start_ev, stop_ev) } == zlocm_hip_sys::hipSuccess {
        end.saturating_sub((ms as f64 * 1e6) as u64).max(host_start)
    } else {
        host_start
    };
    complete(p.completion_signal, gpu_ticks(start), gpu_ticks(end));
    Ok(())
}
