//! AQL queues. A queue is an `amd_queue_v2_t` and its ring of 64-byte packets in page-locked host memory (the
//! `hsa_queue_t*` programs get is its address, as ROCr's is), with a doorbell signal. A packet processor thread per
//! queue plays the command processor: it waits for the packet at the read index to get a valid header, runs it in
//! order (kernel dispatches through HIP on the queue's stream, barrier-AND/OR and AMD barrier-value packets on the
//! host), signals its completion signal, then marks it invalid and advances the read index, as ROCr's packet
//! processors do. An error (a packet of an unknown format, a dispatch of an unknown kernel object or one HIP
//! rejects) inactivates the queue and calls its error callback (ROCr's default prints the error and aborts).

use crate::hip::{self, check};
use crate::runtime::{Agent, Kind, agent, bad_ptr, is_open};
use crate::{metadata, signal};
use std::collections::BTreeMap;
use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use zlocm_hip_sys::{hipEvent_t, hipStream_t};
use zlocm_hsa_sys::*;

/// `GpuAgent::minAqlSize_` and `maxAqlSize_`, in packets.
pub const MIN_SIZE: u32 = 0x40;
pub const MAX_SIZE: u32 = 0x20000;
const PACKET: usize = 64;

/// `kInvalidHeader`: the header a consumed packet gets.
const INVALID_HEADER: u16 = (HSA_PACKET_TYPE_INVALID as u16) << HSA_PACKET_HEADER_TYPE | 1 << HSA_PACKET_HEADER_BARRIER;

type Callback = unsafe extern "C" fn(status: hsa_status_t, source: *mut hsa_queue_t, data: *mut c_void);

/// The stream and the scheduler settings applied to it. An executing packet retains its stream through completion.
struct QueueStream {
    address: usize,
    device: c_int,
    priority: hsa_amd_queue_priority_t,
    mask: Vec<u32>,
}

impl QueueStream {
    fn new(device: c_int, priority: hsa_amd_queue_priority_t, mask: Vec<u32>) -> Result<Arc<Self>, hsa_status_t> {
        use zlocm_hip_sys::{
            hipErrorInvalidValue as HIP_ERROR_INVALID_VALUE, hipErrorNotSupported as HIP_ERROR_NOT_SUPPORTED,
            hipStreamNonBlocking,
        };
        let address = hip::on_device(device, |h| {
            let mut stream = std::ptr::null_mut();
            let priority = if priority == HSA_AMD_QUEUE_PRIORITY_NORMAL {
                0
            } else {
                let (mut least, mut greatest) = (0, 0);
                // SAFETY: CUDA's priority bounds are written to these two outputs.
                check(unsafe { (h.hipDeviceGetStreamPriorityRange)(&mut least, &mut greatest) })?;
                if priority == HSA_AMD_QUEUE_PRIORITY_HIGH { greatest } else { least }
            };
            // SAFETY: the queue's stream is created on its device.
            check(unsafe { (h.hipStreamCreateWithPriority)(&mut stream, hipStreamNonBlocking, priority) })?;
            if let Err(error) = check(h.set_stream_cu_mask(stream, &mask)) {
                // SAFETY: this stream was created here and has no submitted work.
                unsafe { (h.hipStreamDestroy)(stream) };
                return Err(error);
            }
            Ok(stream as usize)
        })
        .and_then(|result| result)
        .map_err(|error| match error {
            HIP_ERROR_INVALID_VALUE => HSA_STATUS_ERROR_INVALID_ARGUMENT,
            HIP_ERROR_NOT_SUPPORTED => HSA_STATUS_ERROR_NOT_SUPPORTED,
            _ => HSA_STATUS_ERROR_OUT_OF_RESOURCES,
        })?;
        Ok(Arc::new(Self { address, device, priority, mask }))
    }
}

impl Drop for QueueStream {
    fn drop(&mut self) {
        let _ = hip::on_device(self.device, |h| {
            // SAFETY: this owner created the stream. Executing packets hold an Arc through synchronization.
            unsafe {
                (h.hipStreamSynchronize)(self.address as hipStream_t);
                (h.hipStreamDestroy)(self.address as hipStream_t)
            }
        });
    }
}

/// A queue: its packets' memory and what processes them.
pub struct Queue {
    amd: *mut amd_queue_v2_t,
    id: u64,
    pub agent: &'static Agent,
    doorbell: hsa_signal_t,
    /// Whether this runtime created the doorbell (and destroys it with the queue).
    own_doorbell: bool,
    callback: Option<Callback>,
    data: usize,
    /// The stream selected for the next packet. Soft queues have no GPU stream.
    stream: Mutex<Option<Arc<QueueStream>>>,
    metadata: bool,
    counted: bool,
    users: AtomicU32,
    reclaim_on_exit: AtomicBool,
    stop: AtomicBool,
    active: AtomicBool,
    profiling: AtomicBool,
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

    /// An aligned virtual doorbell byte address with the same units as ROCr's hardware doorbell pointer.
    fn doorbell_address(&self) -> u64 {
        self.id.wrapping_add(1) << 3
    }

    /// The packet at an index (modulo the ring's size).
    fn packet(&self, index: u64) -> *mut u8 {
        // SAFETY: the ring holds `size` packets.
        unsafe { (*self.amd).hsa_queue.base_address.cast::<u8>().add((index % self.size()) as usize * PACKET) }
    }

    fn metadata_ring(&self) -> Option<*mut u8> {
        // SAFETY: when enabled, the metadata storage follows the dispatch ring in the same allocation.
        self.metadata.then(|| unsafe { self.packet(0).add(self.size() as usize * PACKET) })
    }

    fn metadata_slot(&self, index: u64) -> Option<*mut [u8; metadata::BYTES]> {
        self.metadata_ring().map(|base| {
            // SAFETY: the metadata ring has one slot for every dispatch ring slot.
            unsafe { base.add((index % self.size()) as usize * metadata::BYTES).cast() }
        })
    }
}

static QUEUES: Mutex<Vec<&'static Queue>> = Mutex::new(Vec::new());

struct CountedPools {
    settings: Option<(u32, u32)>,
    queues: BTreeMap<(c_int, hsa_amd_queue_priority_t), Vec<&'static Queue>>,
    aliases: BTreeMap<usize, CountedAlias>,
}

impl CountedPools {
    const EMPTY: Self = Self { settings: None, queues: BTreeMap::new(), aliases: BTreeMap::new() };
}

static COUNTED_POOLS: Mutex<CountedPools> = Mutex::new(CountedPools::EMPTY);
static COUNTED_HANDLES: AtomicU32 = AtomicU32::new(0);

struct CountedAlias {
    address: usize,
    queue: &'static Queue,
}

impl CountedAlias {
    fn new(q: &'static Queue) -> Option<Self> {
        // SAFETY: allocate one descriptor, initialized before it is published.
        let address =
            unsafe { std::alloc::alloc(std::alloc::Layout::new::<amd_queue_v2_t>()) }.cast::<amd_queue_v2_t>();
        if address.is_null() {
            return None;
        }
        let mut properties = AMD_QUEUE_PROPERTIES_IS_PTR64 as u32;
        if q.profiling.load(Ordering::Acquire) {
            properties |= AMD_QUEUE_PROPERTIES_ENABLE_PROFILING as u32;
        }
        // SAFETY: the backing queue is live. Mutable counters are sampled atomically. All index APIs resolve
        // to the backing counters instead of operating on this descriptor's snapshot.
        unsafe {
            address.write(amd_queue_v2_t {
                hsa_queue: (*q.amd).hsa_queue,
                max_cu_id: (*q.amd).max_cu_id,
                max_wave_id: (*q.amd).max_wave_id,
                read_dispatch_id: q.read_index().load(Ordering::Relaxed),
                write_dispatch_id: q.write_index().load(Ordering::Relaxed),
                queue_properties: properties,
                ..Default::default()
            });
        }
        Some(Self { address: address as usize, queue: q })
    }
}

impl Drop for CountedAlias {
    fn drop(&mut self) {
        // SAFETY: this alias owns only its descriptor. The backing queue owns the ring and doorbell.
        unsafe { std::alloc::dealloc(self.address as *mut u8, std::alloc::Layout::new::<amd_queue_v2_t>()) };
    }
}

fn counted_setting(name: &str, default: u32) -> u32 {
    use std::os::unix::ffi::OsStrExt;
    let Some(value) = std::env::var_os(name).filter(|s| !s.is_empty()) else { return default };
    let value = std::ffi::CString::new(value.as_bytes()).expect("process environment has no embedded NUL");
    // SAFETY: ROCr reads these settings using atoi; this is a terminated environment value.
    unsafe { libc::atoi(value.as_ptr()) as u32 }
}

/// Acquires a descriptor for the least-used eligible hardware queue once the pool reaches its limit.
pub(crate) fn acquire_counted(
    agent: &'static Agent,
    priority: hsa_amd_queue_priority_t,
    callback: Option<Callback>,
    data: *mut c_void,
) -> Result<*mut hsa_queue_t, hsa_status_t> {
    let device = agent.device().ok_or(HSA_STATUS_ERROR_INVALID_AGENT)?;
    let mut pools = COUNTED_POOLS.lock().unwrap_or_else(|e| e.into_inner());
    if !crate::runtime::initialized() {
        return Err(HSA_STATUS_ERROR_NOT_INITIALIZED);
    }
    let (limit, size) = *pools.settings.get_or_insert_with(|| {
        (counted_setting("GPU_MAX_HW_QUEUES", 4), counted_setting("HSA_COUNTED_QUEUE_SIZE", 16_384))
    });
    if !size.is_power_of_two() || !(MIN_SIZE..=MAX_SIZE).contains(&size) {
        return Err(HSA_STATUS_ERROR_OUT_OF_RESOURCES);
    }
    let queues = pools.queues.entry((device, priority)).or_default();
    let q = if queues.len() < limit as usize {
        let (mask, _) = normalize_mask(agent, &[], true)?;
        let stream = QueueStream::new(device, priority, mask)?;
        // ROCr installs the first acquirer's callback when it creates the backing queue.
        let q = start(agent, size, HSA_QUEUE_TYPE_MULTI, callback, data, stream, true)
            .ok_or(HSA_STATUS_ERROR_OUT_OF_RESOURCES)?;
        queues.push(q);
        q
    } else {
        queues
            .iter()
            .min_by_key(|q| q.users.load(Ordering::Relaxed))
            .copied()
            .ok_or(HSA_STATUS_ERROR_OUT_OF_RESOURCES)?
    };
    if q.users.load(Ordering::Relaxed) == u32::MAX {
        return Err(HSA_STATUS_ERROR_OUT_OF_RESOURCES);
    }
    let alias = CountedAlias::new(q).ok_or(HSA_STATUS_ERROR_OUT_OF_RESOURCES)?;
    let address = alias.address;
    pools.aliases.insert(address, alias);
    q.users.fetch_add(1, Ordering::Relaxed);
    COUNTED_HANDLES.fetch_add(1, Ordering::Release);
    Ok(address as *mut hsa_queue_t)
}

/// Invalidates the public handle while its already-published work drains on the shared stream.
pub(crate) fn release_counted(queue: *mut hsa_queue_t) -> hsa_status_t {
    let mut pools = COUNTED_POOLS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(alias) = pools.aliases.remove(&(queue as usize)) {
        alias.queue.users.fetch_sub(1, Ordering::Relaxed);
        COUNTED_HANDLES.fetch_sub(1, Ordering::Release);
        return HSA_STATUS_SUCCESS;
    }
    match direct_queue(queue) {
        Some(q) if q.agent.device().is_none() => HSA_STATUS_ERROR_INVALID_AGENT,
        Some(_) => HSA_STATUS_ERROR,
        None => HSA_STATUS_ERROR_INVALID_ARGUMENT,
    }
}

pub(crate) struct CountedShutdown {
    queues: Vec<&'static Queue>,
    _pools: CountedPools,
}

impl CountedShutdown {
    pub(crate) fn finish(self) {
        signal::notify();
        for q in self.queues {
            stop_and_reclaim(q);
        }
    }
}

/// Removes the active generation from both registries before waiting for its workers outside runtime locks.
pub(crate) fn detach_counted() -> CountedShutdown {
    let mut pools = COUNTED_POOLS.lock().unwrap_or_else(|e| e.into_inner());
    let mut queues = QUEUES.lock().unwrap_or_else(|e| e.into_inner());
    let counted: Vec<_> = queues.extract_if(.., |q| q.counted).collect();
    for q in &counted {
        q.stop.store(true, Ordering::Release);
        q.users.store(0, Ordering::Relaxed);
    }
    COUNTED_HANDLES.store(0, Ordering::Release);
    CountedShutdown { queues: counted, _pools: std::mem::replace(&mut *pools, CountedPools::EMPTY) }
}

/// The queue of a `hsa_queue_t*`, if it is one of this runtime's.
pub fn of(q: *const hsa_queue_t) -> Option<&'static Queue> {
    direct_queue(q).or_else(|| backing_queue(q))
}

fn direct_queue(q: *const hsa_queue_t) -> Option<&'static Queue> {
    QUEUES.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().find(|x| x.amd as *const hsa_queue_t == q)
}

fn backing_queue(q: *const hsa_queue_t) -> Option<&'static Queue> {
    if COUNTED_HANDLES.load(Ordering::Acquire) == 0 {
        return None;
    }
    COUNTED_POOLS.lock().unwrap_or_else(|e| e.into_inner()).aliases.get(&(q as usize)).map(|a| a.queue)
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
    counted: bool,
) -> Option<&'static Queue> {
    let amd = pinned(size_of::<amd_queue_v2_t>())?.cast::<amd_queue_v2_t>();
    let has_metadata = doorbell.is_none()
        && agent.device().is_some_and(|device| hip::hip().is_ok_and(|h| h.prefetch_regions(device) != 0));
    let packets = size as usize;
    let metadata_bytes = if has_metadata { packets * metadata::BYTES } else { 0 };
    let Some(ring) = pinned(packets * PACKET + metadata_bytes) else {
        unpin(amd.cast());
        return None;
    };
    for i in 0..packets {
        // SAFETY: the ring's packets.
        unsafe { AtomicU16::from_ptr(ring.add(i * PACKET).cast()).store(INVALID_HEADER, Ordering::Relaxed) };
        if has_metadata {
            // SAFETY: the associated metadata record is inside this allocation and still private.
            let slot = unsafe { ring.add(packets * PACKET + i * metadata::BYTES) };
            reset_metadata(slot);
        }
    }
    let own = doorbell.is_none();
    let doorbell = doorbell.unwrap_or_else(|| signal::create(0, AMD_SIGNAL_KIND_USER as i64).handle());
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the queue's fresh memory.
    unsafe {
        let q = &mut *amd;
        q.hsa_queue.type_ = ty;
        q.hsa_queue.features = features;
        q.hsa_queue.base_address = ring.cast();
        q.hsa_queue.doorbell_signal = doorbell;
        q.hsa_queue.size = size;
        q.hsa_queue.id = id;
        q.queue_properties = AMD_QUEUE_PROPERTIES_IS_PTR64 as u32;
        if counted {
            q.queue_properties |= AMD_QUEUE_PROPERTIES_ENABLE_PROFILING as u32;
        }
        if agent.kind != Kind::Cpu {
            q.max_cu_id = agent.gpu.physical_cus.saturating_sub(1);
            q.max_wave_id = agent.gpu.threads_per_cu / agent.gpu.wave.max(1) - 1;
        }
    }
    let q: &'static Queue = Box::leak(Box::new(Queue {
        amd,
        id,
        agent,
        doorbell,
        own_doorbell: own,
        callback: None,
        data: 0,
        stream: Mutex::new(None),
        metadata: has_metadata,
        counted,
        users: AtomicU32::new(0),
        reclaim_on_exit: AtomicBool::new(false),
        stop: AtomicBool::new(false),
        active: AtomicBool::new(true),
        profiling: AtomicBool::new(counted),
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
    create_with_schedule(agent, size, ty, callback, data, HSA_AMD_QUEUE_PRIORITY_NORMAL, &[], queue)
}

pub(crate) fn create_with_schedule(
    agent: hsa_agent_t,
    size: u32,
    ty: hsa_queue_type32_t,
    callback: Option<Callback>,
    data: *mut c_void,
    priority: hsa_amd_queue_priority_t,
    mask: &[u32],
    queue: *mut *mut hsa_queue_t,
) -> hsa_status_t {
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
    let mask = match normalize_mask(a, mask, true) {
        Ok((mask, _)) => mask,
        Err(status) => return status,
    };
    let stream = match QueueStream::new(device, priority, mask) {
        Ok(stream) => stream,
        Err(status) => return status,
    };
    let Some(q) = start(a, size, ty, callback, data, stream, false) else {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    };
    // SAFETY: checked not null.
    unsafe { *queue = q.hsa() };
    HSA_STATUS_SUCCESS
}

fn start(
    agent: &'static Agent,
    size: u32,
    ty: hsa_queue_type32_t,
    callback: Option<Callback>,
    data: *mut c_void,
    stream: Arc<QueueStream>,
    counted: bool,
) -> Option<&'static Queue> {
    let device = stream.device;
    let q = make(agent, size, ty, HSA_QUEUE_FEATURE_KERNEL_DISPATCH, None, counted)?;
    // SAFETY: `make` returns a leaked queue only this function refers to so far.
    unsafe {
        let m = q as *const Queue as *mut Queue;
        (*m).callback = callback;
        (*m).data = data as usize;
        *(*m).stream.get_mut().unwrap() = Some(stream);
    }
    let thread = match std::thread::Builder::new().name("zlocm-hsa-aql".into()).spawn(move || {
        process(q, device);
        if q.reclaim_on_exit.load(Ordering::Acquire) {
            q.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
            reclaim(q);
        }
    }) {
        Ok(thread) => thread,
        Err(_) => {
            reclaim(q);
            return None;
        }
    };
    *q.thread.lock().unwrap_or_else(|e| e.into_inner()) = Some(thread);
    QUEUES.lock().unwrap_or_else(|e| e.into_inner()).push(q);
    Some(q)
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
    let Some(q) = make(p.owner, size, ty, features, Some(doorbell_signal), false) else {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    };
    QUEUES.lock().unwrap_or_else(|e| e.into_inner()).push(q);
    // SAFETY: checked not null.
    unsafe { *queue = q.hsa() };
    HSA_STATUS_SUCCESS
}

/// Stops a queue's processor and waits for it, unless called by a callback on the processor itself.
fn halt(q: &'static Queue) -> bool {
    q.stop.store(true, Ordering::Release);
    signal::notify();
    let mut thread = q.thread.lock().unwrap_or_else(|e| e.into_inner());
    if thread.as_ref().is_some_and(|t| t.thread().id() == std::thread::current().id()) {
        return false;
    }
    let pending = thread.take();
    drop(thread);
    if let Some(t) = pending {
        let _ = t.join();
    }
    true
}

fn reclaim(q: &Queue) {
    let stream = q.stream.lock().unwrap_or_else(|e| e.into_inner()).take();
    drop(stream);
    if q.own_doorbell {
        let _ = signal::retire(q.doorbell);
    }
    // SAFETY: no processor or caller may use the retired ring after this point.
    unpin(unsafe { (*q.amd).hsa_queue.base_address.cast() });
    unpin(q.amd.cast());
}

fn stop_and_reclaim(q: &'static Queue) {
    if halt(q) {
        reclaim(q);
    } else {
        q.reclaim_on_exit.store(true, Ordering::Release);
    }
}

pub unsafe fn hsa_queue_destroy(queue: *mut hsa_queue_t) -> hsa_status_t {
    is_open!();
    bad_ptr!(queue);
    let q = queue!(queue);
    if q.counted {
        return HSA_STATUS_ERROR_INVALID_QUEUE;
    }
    QUEUES.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| !std::ptr::eq(*x, q));
    q.active.store(false, Ordering::Release);
    stop_and_reclaim(q);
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
    if let Some(q) = backing_queue(queue) {
        return q.read_index();
    }
    // SAFETY: a queue's `amd_queue_t`, which every AQL queue (this runtime's or a program's own) starts with.
    unsafe { AtomicU64::from_ptr(&raw mut (*queue.cast_mut().cast::<amd_queue_t>()).read_dispatch_id) }
}

fn write_of(queue: *const hsa_queue_t) -> &'static AtomicU64 {
    static ZERO: AtomicU64 = AtomicU64::new(0);
    if queue.is_null() {
        return &ZERO;
    }
    if let Some(q) = backing_queue(queue) {
        return q.write_index();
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

fn normalize_mask(agent: &Agent, requested: &[u32], initial: bool) -> Result<(Vec<u32>, bool), hsa_status_t> {
    let gpu = &agent.gpu;
    let base = gpu.cu_mask.as_slice();
    let available = gpu.hsa_cu_mask.as_deref().unwrap_or(base);
    if requested.is_empty() && (available == base || initial && gpu.skip_cu_mask_init) {
        return Ok((Vec::new(), false));
    }
    let mut reduced = false;
    let mut mask = available.to_vec();
    if !requested.is_empty() {
        for (word, value) in mask.iter_mut().enumerate() {
            let requested = requested.get(word).copied().unwrap_or(0);
            reduced |= requested & !*value != 0;
            *value &= requested;
        }
        reduced |= requested.get(mask.len()..).is_some_and(|tail| tail.iter().any(|&word| word != 0));
    }
    if mask.iter().all(|&word| word == 0) {
        return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
    }
    // ROCr requires adjacent CU pairs on WGP devices. Queue construction ignores an invalid initial default.
    if gpu.arch.starts_with("gfx12") && !zlocm_isa::hsa_cu_mask::enables_complete_wgps(&mask) {
        return if initial && requested.is_empty() {
            Ok((Vec::new(), false))
        } else {
            Err(HSA_STATUS_ERROR_INVALID_ARGUMENT)
        };
    }
    if mask == base {
        mask.clear();
    }
    Ok((mask, reduced))
}

fn reconfigure(q: &Queue, priority: Option<hsa_amd_queue_priority_t>, mask: Option<&[u32]>) -> hsa_status_t {
    loop {
        let Some(old) = q.stream.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
            return HSA_STATUS_ERROR_INVALID_QUEUE;
        };
        if !q.active.load(Ordering::Acquire) {
            return HSA_STATUS_ERROR_INVALID_QUEUE;
        }
        let priority = priority.unwrap_or(old.priority);
        let mask = mask.unwrap_or(&old.mask);
        if priority == old.priority && mask == old.mask {
            return HSA_STATUS_SUCCESS;
        }
        let new = match QueueStream::new(old.device, priority, mask.to_vec()) {
            Ok(new) => new,
            Err(status) => return status,
        };
        let mut stream = q.stream.lock().unwrap_or_else(|e| e.into_inner());
        if !q.active.load(Ordering::Acquire) {
            return HSA_STATUS_ERROR_INVALID_QUEUE;
        }
        if stream.as_ref().is_some_and(|current| Arc::ptr_eq(current, &old)) {
            *stream = Some(new);
            return HSA_STATUS_SUCCESS;
        }
    }
}

pub unsafe fn hsa_amd_queue_cu_set_mask(
    queue: *const hsa_queue_t,
    num_cu_mask_count: u32,
    cu_mask: *const u32,
) -> hsa_status_t {
    is_open!();
    let q = queue!(queue);
    if q.counted {
        return HSA_STATUS_ERROR_INVALID_QUEUE;
    }
    if num_cu_mask_count != 0 {
        bad_ptr!(cu_mask);
    }
    if !num_cu_mask_count.is_multiple_of(32) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let words = (num_cu_mask_count / 32) as usize;
    // SAFETY: the caller's mask of `num_cu_mask_count` bits.
    let requested = if words == 0 { &[] } else { unsafe { std::slice::from_raw_parts(cu_mask, words) } };
    let (mask, reduced) = match normalize_mask(q.agent, requested, false) {
        Ok(mask) => mask,
        Err(status) => return status,
    };
    let status = reconfigure(q, None, Some(&mask));
    if status == HSA_STATUS_SUCCESS && reduced { HSA_STATUS_CU_MASK_REDUCED } else { status }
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
    let stream = q.stream.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let set =
        stream.as_ref().filter(|stream| !stream.mask.is_empty()).map_or(&q.agent.gpu.cu_mask, |stream| &stream.mask);
    // SAFETY: the caller's array of `words` words.
    let out = unsafe { std::slice::from_raw_parts_mut(cu_mask, words) };
    for (w, o) in out.iter_mut().enumerate() {
        *o = set.get(w).copied().unwrap_or(0);
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_queue_set_priority(queue: *mut hsa_queue_t, priority: hsa_amd_queue_priority_t) -> hsa_status_t {
    is_open!();
    bad_ptr!(queue);
    let q = queue!(queue);
    if q.counted {
        return HSA_STATUS_ERROR_INVALID_QUEUE;
    }
    if priority > HSA_AMD_QUEUE_PRIORITY_HIGH {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    reconfigure(q, Some(priority), None)
}

pub unsafe fn hsa_amd_queue_get_info(
    queue: *mut hsa_queue_t,
    attribute: hsa_queue_info_attribute_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(queue, value);
    // These two attributes were added after the baseline header used to generate bindings.
    const HSA_QUEUE_INFO_USE_COUNT: hsa_queue_info_attribute_t = 2;
    const HSA_QUEUE_INFO_HW_ID: hsa_queue_info_attribute_t = 3;
    let Some(q) = of(queue) else {
        return if attribute == HSA_QUEUE_INFO_USE_COUNT {
            HSA_STATUS_ERROR_INVALID_ARGUMENT
        } else {
            HSA_STATUS_ERROR_INVALID_QUEUE
        };
    };
    // Queue info attributes added after the baseline HSA headers.
    const METADATA_DISPATCH_VERSION_MAJOR: u32 = 4;
    const METADATA_BARRIER_VERSION_MINOR: u32 = 7;
    const METADATA_RING_BUFFER: u32 = 8;
    const PROPERTIES: u32 = 9;
    // SAFETY: `value` points at the attribute's type.
    unsafe {
        match attribute {
            HSA_AMD_QUEUE_INFO_AGENT => *value.cast::<hsa_agent_t>() = q.agent.handle(),
            HSA_AMD_QUEUE_INFO_DOORBELL_ID => *value.cast::<u64>() = q.doorbell_address(),
            HSA_QUEUE_INFO_USE_COUNT => {
                let users = if q.counted { q.users.load(Ordering::Relaxed) } else { u32::MAX };
                if users == 0 {
                    return HSA_STATUS_ERROR_INVALID_ARGUMENT;
                }
                *value.cast::<u32>() = users;
            }
            HSA_QUEUE_INFO_HW_ID => *value.cast::<u32>() = q.id as u32,
            METADATA_DISPATCH_VERSION_MAJOR..=METADATA_BARRIER_VERSION_MINOR => {
                value.cast::<u8>().write(if q.metadata { 0 } else { u8::MAX })
            }
            METADATA_RING_BUFFER => value.cast::<u64>().write(q.metadata_ring().map_or(0, |p| p as u64)),
            PROPERTIES => value.cast::<[u8; 8]>().write([0; 8]),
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
fn reset_metadata(slot: *mut u8) {
    for offset in metadata::HEADERS {
        // SAFETY: the caller owns an aligned, complete metadata slot at this point in the queue lifecycle.
        unsafe { slot.add(offset).cast::<u32>().write(metadata::INVALID.to_le()) };
    }
}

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
        let metadata_slot = q.metadata_slot(read);
        // SAFETY: a packet the program published (its header is valid), of the type its header says.
        let r = unsafe {
            match ty {
                HSA_PACKET_TYPE_KERNEL_DISPATCH => dispatch(
                    q,
                    h,
                    Dispatch::standard(
                        &*packet.cast::<hsa_kernel_dispatch_packet_t>(),
                        &*packet.cast::<[u8; PACKET]>(),
                    ),
                    read,
                    metadata_slot.map(|slot| &*slot),
                    start_ev,
                    stop_ev,
                ),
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
                    let format = u32::from(*packet.add(2));
                    if format == EXT_KERNEL_DISPATCH {
                        let p = &*packet.cast::<ExtendedDispatch>();
                        match Dispatch::extended(p, &*packet.cast::<[u8; PACKET]>(), q.agent.cluster_workgroups()) {
                            Ok(d) => {
                                if !wait_zero(q, p.dependency) {
                                    break;
                                }
                                dispatch(q, h, d, read, metadata_slot.map(|slot| &*slot), start_ev, stop_ev)
                            }
                            Err(status) => Err(status),
                        }
                    } else if format != HSA_AMD_PACKET_TYPE_BARRIER_VALUE {
                        Err(HSA_STATUS_ERROR_INVALID_PACKET_FORMAT)
                    } else {
                        let p = &*packet.cast::<hsa_amd_barrier_value_packet_t>();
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
        if q.stop.load(Ordering::Acquire) {
            break;
        }
        if let Some(slot) = metadata_slot {
            reset_metadata(slot.cast());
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

/// `HSA_AMD_PACKET_TYPE_EXT_KERNEL_DISPATCH`, added after the baseline HSA ABI headers.
const EXT_KERNEL_DISPATCH: u32 = 3;

/// ROCr 7.14.1's `hsa_amd_ext_kernel_dispatch_packet_t`.
#[repr(C)]
struct ExtendedDispatch {
    header: u16,
    format: u8,
    setup: u8,
    block: [u16; 3],
    reserved: u16,
    clusters_x: u32,
    clusters_yz: [u16; 2],
    shape: [u8; 3],
    perf_hint: u8,
    private_segment_size: u32,
    group_segment_size: u32,
    kernel_object: u64,
    kernarg_address: *const c_void,
    dependency: hsa_signal_t,
    completion_signal: hsa_signal_t,
}

const _: () = {
    assert!(size_of::<hsa_kernel_dispatch_packet_t>() == PACKET);
    assert!(size_of::<ExtendedDispatch>() == PACKET);
    assert!(std::mem::offset_of!(ExtendedDispatch, clusters_x) == 12);
    assert!(std::mem::offset_of!(ExtendedDispatch, shape) == 20);
    assert!(std::mem::offset_of!(ExtendedDispatch, dependency) == 48);
};

struct Dispatch<'a> {
    grid: [u32; 3],
    block: [u32; 3],
    cluster: Option<[u32; 3]>,
    bytes: &'a [u8; PACKET],
    group_segment_size: u32,
    kernel_object: u64,
    kernarg_address: *const c_void,
    completion_signal: hsa_signal_t,
}

impl<'a> Dispatch<'a> {
    fn standard(p: &hsa_kernel_dispatch_packet_t, bytes: &'a [u8; PACKET]) -> Self {
        // SAFETY: the standard AQL packet's setup field.
        let setup = unsafe { p.__bindgen_anon_1.__bindgen_anon_1.setup };
        let dims = usize::from((setup >> HSA_KERNEL_DISPATCH_PACKET_SETUP_DIMENSIONS) & 3);
        let pick = |values: [u32; 3]| std::array::from_fn(|i| if i < dims { values[i].max(1) } else { 1 });
        Self {
            grid: pick([p.grid_size_x, p.grid_size_y, p.grid_size_z]),
            block: pick([p.workgroup_size_x, p.workgroup_size_y, p.workgroup_size_z].map(u32::from)),
            cluster: None,
            bytes,
            group_segment_size: p.group_segment_size,
            kernel_object: p.kernel_object,
            kernarg_address: p.kernarg_address,
            completion_signal: p.completion_signal,
        }
    }

    fn extended(p: &ExtendedDispatch, bytes: &'a [u8; PACKET], cluster_limit: u32) -> Result<Self, hsa_status_t> {
        let dims = usize::from(p.setup);
        let counts = [p.clusters_x, u32::from(p.clusters_yz[0]), u32::from(p.clusters_yz[1])];
        let block = p.block.map(u32::from);
        let shape = p.shape.map(u32::from);
        let invalid = HSA_STATUS_ERROR_INVALID_PACKET_FORMAT;
        if cluster_limit == 1
            || !(1..=3).contains(&dims)
            || p.reserved != 0
            || [counts, block, shape].iter().any(|v| v.contains(&0) || v[dims..].iter().any(|&n| n != 1))
            || shape.into_iter().product::<u32>() > cluster_limit
        {
            return Err(invalid);
        }
        let mut grid = [0; 3];
        for i in 0..3 {
            grid[i] = counts[i].checked_mul(shape[i]).and_then(|groups| groups.checked_mul(block[i])).ok_or(invalid)?;
        }
        Ok(Self {
            grid,
            block,
            cluster: Some(shape),
            bytes,
            group_segment_size: p.group_segment_size,
            kernel_object: p.kernel_object,
            kernarg_address: p.kernarg_address,
            completion_signal: p.completion_signal,
        })
    }
}

/// Runs a kernel dispatch packet on the queue's stream and waits for it.
fn dispatch(
    q: &'static Queue,
    h: &'static hip::Hip,
    p: Dispatch<'_>,
    packet_index: u64,
    metadata_slot: Option<&[u8; metadata::BYTES]>,
    start_ev: hipEvent_t,
    stop_ev: hipEvent_t,
) -> Result<(), hsa_status_t> {
    let Some(k) = crate::exec::kernel(p.kernel_object) else { return Err(HSA_STATUS_ERROR_ILLEGAL_INSTRUCTION) };
    if p.cluster.is_some() && p.group_segment_size < k.group_fixed {
        return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
    }
    let grid = p.grid;
    let block = p.block;
    let mut args = vec![0u8; k.kernarg_size as usize];
    if !args.is_empty() && !p.kernarg_address.is_null() {
        // SAFETY: the kernel's kernarg segment the packet points at, host or device memory.
        let e = unsafe {
            (h.hipMemcpy)(args.as_mut_ptr().cast(), p.kernarg_address, args.len(), zlocm_hip_sys::hipMemcpyDefault)
        };
        check(e).map_err(|_| HSA_STATUS_ERROR_INVALID_ARGUMENT)?;
    }
    let regions = if let Some(slot) = metadata_slot {
        let ty = if p.cluster.is_some() { HSA_PACKET_TYPE_VENDOR_SPECIFIC } else { HSA_PACKET_TYPE_KERNEL_DISPATCH };
        metadata::prefetch(slot, ty, &args)?
    } else {
        None
    };
    let mut size = args.len();
    let mut extra = [
        PARAM_BUFFER_POINTER as *mut c_void,
        args.as_mut_ptr().cast(),
        PARAM_BUFFER_SIZE as *mut c_void,
        (&raw mut size).cast(),
        PARAM_END as *mut c_void,
    ];
    let dynamic = p.group_segment_size.saturating_sub(k.group_fixed);
    let selected = q.stream.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or(HSA_STATUS_ERROR_INVALID_QUEUE)?;
    if q.stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let stream = selected.address as hipStream_t;
    let samples = q.agent.device().and_then(|device| crate::pc_sampling::begin(device, h));
    let mut attached = 0;
    let host_start = crate::system::system_clock();
    // SAFETY: a kernel of the device's module with its arguments; the stream and events are the queue's.
    let e = unsafe {
        if let Some(launch) = h.aql_dispatch() {
            launch(
                k.function,
                &grid,
                &block,
                p.cluster.as_ref(),
                p.bytes,
                dynamic,
                stream,
                extra.as_mut_ptr(),
                start_ev,
                stop_ev,
                samples.as_ref().map_or(0, |capture| capture.buffer),
                &mut attached,
                regions.as_ref(),
            )
        } else if p.cluster.is_some() {
            return Err(HSA_STATUS_ERROR_NOT_SUPPORTED);
        } else {
            (h.hipExtModuleLaunchKernel)(
                k.function,
                grid[0],
                grid[1],
                grid[2],
                block[0],
                block[1],
                block[2],
                dynamic as usize,
                stream,
                std::ptr::null_mut(),
                extra.as_mut_ptr(),
                start_ev,
                stop_ev,
                // Partial workgroups as ROCr's packet processor runs them.
                1 << 31,
            )
        }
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
    if attached != 0
        && let Some(capture) = samples
    {
        let doorbell = (q.doorbell_address() >> 3) & 0x3ff;
        let correlation = (doorbell << 32) | (packet_index % q.size());
        capture.collect(start, end, correlation);
    }
    Ok(())
}
