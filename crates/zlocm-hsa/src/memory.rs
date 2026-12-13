//! Memory: regions and pools allocate through HIP (a GPU's pools: `hipMalloc` / fine grained `hipExtMallocWithFlags`
//! on its device; the system's pools: page-locked, mapped `hipHostMalloc`), recorded in an allocation map that
//! pointer info, user data, deallocation callbacks and IPC read, as ROCr's `allocation_map_`. Copies go through
//! `hipMemcpy` (asynchronous ones on worker threads after their dependencies, then decrementing the completion
//! signal), fills through `hipMemsetD32`, locking through `hipHostRegister`, virtual memory through HIP's VMM
//! functions, and IPC memory and signals through shared memory files naming HIP's IPC handles.

use crate::hip::{self, check};
use crate::runtime::{Agent, Grain, Kind, Pool, agent, bad_ptr, is_open, topology};
use crate::signal;
use std::collections::BTreeMap;
use std::ffi::{c_int, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use zlocm_hip_sys::{hipDeviceptr_t, hipMemcpyDefault, hipPointerAttribute_t, hipSuccess};
use zlocm_hsa_sys::*;

/// What an address range of the map is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind2 {
    /// Allocated from a pool.
    Pool,
    /// Host memory locked (`hsa_amd_memory_lock*`, `hsa_memory_register`): `agent` is its device address.
    Locked { agent: usize, ours: bool },
    /// Attached IPC memory.
    Ipc,
}

/// An allocation of the map.
#[derive(Clone, Copy, Debug)]
pub struct Allocation {
    pub size: usize,
    pub pool: Option<&'static Pool>,
    pub kind: Kind2,
    pub user: usize,
}

static MAP: Mutex<BTreeMap<usize, Allocation>> = Mutex::new(BTreeMap::new());

fn allocation_at(map: &BTreeMap<usize, Allocation>, p: usize) -> Option<(usize, Allocation)> {
    let (&base, a) = map.range(..=p).next_back()?;
    (p - base < a.size.max(1)).then_some((base, *a))
}

/// The allocation holding an address: its base and itself.
pub fn find(p: usize) -> Option<(usize, Allocation)> {
    let m = MAP.lock().unwrap_or_else(|e| e.into_inner());
    allocation_at(&m, p)
}

/// Allocates `size` bytes of a pool.
pub fn allocate(p: &'static Pool, size: usize) -> Result<*mut c_void, hsa_status_t> {
    if p.grain == Grain::Group {
        return Err(HSA_STATUS_ERROR_INVALID_ALLOCATION);
    }
    if size as u64 > p.size {
        return Err(HSA_STATUS_ERROR_INVALID_ALLOCATION);
    }
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let r = match p.owner.device() {
        Some(d) => hip::on_device(d, |h| {
            // SAFETY: a valid out-pointer.
            check(unsafe {
                if p.grain == Grain::ExtendedFine || p.grain == Grain::Fine {
                    (h.hipExtMallocWithFlags)(&mut ptr, size, zlocm_hip_sys::hipDeviceMallocFinegrained)
                } else {
                    (h.hipMalloc)(&mut ptr, size)
                }
            })
        })
        .and_then(|r| r),
        None => hip::hip().map_err(|_| zlocm_hip_sys::hipErrorNoDevice).and_then(|h| {
            // SAFETY: a valid out-pointer; mapped and portable, as ROCr's system memory is for every GPU.
            check(unsafe { (h.hipHostMalloc)(&mut ptr, size, 0) })
        }),
    };
    if r.is_err() || ptr.is_null() {
        return Err(HSA_STATUS_ERROR_OUT_OF_RESOURCES);
    }
    MAP.lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(ptr as usize, Allocation { size, pool: Some(p), kind: Kind2::Pool, user: 0 });
    Ok(ptr)
}

/// Deallocation callbacks receive the registered pointer and the caller's data.
type Dealloc = unsafe extern "C" fn(ptr: *mut c_void, user_data: *mut c_void);
type DeallocEntry = (usize, Dealloc, usize);
static DEALLOC: Mutex<Vec<DeallocEntry>> = Mutex::new(Vec::new());

fn invoke_dealloc(callbacks: Vec<DeallocEntry>) {
    for (p, cb, user) in callbacks {
        // SAFETY: the program's registered callback and data.
        unsafe { cb(p as *mut c_void, user as *mut c_void) };
    }
}

/// Frees an allocation of a pool (`hsa_memory_free`); a null pointer is nothing to free.
pub fn free(ptr: *mut c_void) -> hsa_status_t {
    if ptr.is_null() {
        return HSA_STATUS_SUCCESS;
    }
    let a = {
        let mut m = MAP.lock().unwrap_or_else(|e| e.into_inner());
        match m.get(&(ptr as usize)) {
            Some(a) if a.kind == Kind2::Pool => m.remove(&(ptr as usize)),
            _ => None,
        }
    };
    let Some(a) = a else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
    let callbacks: Vec<_> = {
        let mut d = DEALLOC.lock().unwrap_or_else(|e| e.into_inner());
        let (mine, rest): (Vec<_>, Vec<_>) = d.drain(..).partition(|(p, _, _)| *p == ptr as usize);
        *d = rest;
        mine
    };
    invoke_dealloc(callbacks);
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    // SAFETY: memory of `allocate`.
    let e = unsafe {
        match a.pool.and_then(|p| p.owner.device()) {
            Some(_) => (h.hipFree)(ptr),
            None => (h.hipHostFree)(ptr),
        }
    };
    if e == hipSuccess { HSA_STATUS_SUCCESS } else { HSA_STATUS_ERROR_RESOURCE_FREE }
}

pub unsafe fn hsa_memory_allocate(region: hsa_region_t, size: usize, ptr: *mut *mut c_void) -> hsa_status_t {
    is_open!();
    if size == 0 || ptr.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Some(p) = Pool::of(region.handle) else { return HSA_STATUS_ERROR_INVALID_REGION };
    match allocate(p, size) {
        Ok(x) => {
            // SAFETY: checked not null.
            unsafe { *ptr = x };
            HSA_STATUS_SUCCESS
        }
        Err(e) => e,
    }
}

pub fn hsa_memory_free(ptr: *mut c_void) -> hsa_status_t {
    is_open!();
    free(ptr)
}

pub unsafe fn hsa_amd_memory_pool_allocate(
    memory_pool: hsa_amd_memory_pool_t,
    size: usize,
    flags: u32,
    ptr: *mut *mut c_void,
) -> hsa_status_t {
    let _ = flags;
    is_open!();
    if size == 0 || ptr.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Some(p) = Pool::of(memory_pool.handle) else { return HSA_STATUS_ERROR_INVALID_MEMORY_POOL };
    match allocate(p, size) {
        Ok(x) => {
            // SAFETY: checked not null.
            unsafe { *ptr = x };
            HSA_STATUS_SUCCESS
        }
        Err(e) => e,
    }
}

pub fn hsa_amd_memory_pool_free(ptr: *mut c_void) -> hsa_status_t {
    hsa_memory_free(ptr)
}

pub unsafe fn hsa_memory_assign_agent(
    ptr: *mut c_void,
    agent: hsa_agent_t,
    access: hsa_access_permission_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(ptr);
    if !(HSA_ACCESS_PERMISSION_RO..=HSA_ACCESS_PERMISSION_RW).contains(&access) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let _ = agent!(agent);
    // Every agent reaches every allocation of this runtime.
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_agents_allow_access(
    num_agents: u32,
    agents: *const hsa_agent_t,
    flags: *const u32,
    ptr: *const c_void,
) -> hsa_status_t {
    is_open!();
    if num_agents == 0 || agents.is_null() || !flags.is_null() || ptr.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller's `num_agents` agents.
    let list = unsafe { std::slice::from_raw_parts(agents, num_agents as usize) };
    let mut devices = Vec::new();
    for a in list {
        let Some(a) = Agent::of(*a) else { return HSA_STATUS_ERROR_INVALID_AGENT };
        devices.extend(a.device());
    }
    if let Some(status) = vmem_allow_access(ptr as usize, &devices, devices.len() != list.len()) {
        return status;
    }
    // A GPU's memory reached from another GPU needs peer access.
    if let Some((_, alloc)) = find(ptr as usize)
        && let Some(owner) = alloc.pool.and_then(|p| p.owner.device())
    {
        for d in devices.into_iter().filter(|&d| d != owner) {
            let _ = hip::on_device(d, |h| {
                // SAFETY: plain HIP call; "already enabled" is fine.
                unsafe { (h.hipDeviceEnablePeerAccess)(owner, 0) }
            });
        }
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_memory_pool_can_migrate(
    src_memory_pool: hsa_amd_memory_pool_t,
    dst_memory_pool: hsa_amd_memory_pool_t,
    result: *mut bool,
) -> hsa_status_t {
    is_open!();
    if result.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if Pool::of(src_memory_pool.handle).is_none() || Pool::of(dst_memory_pool.handle).is_none() {
        return HSA_STATUS_ERROR_INVALID_MEMORY_POOL;
    }
    // ROCr's `MemoryRegion::CanMigrate`: not implemented there, false and out of resources.
    // SAFETY: checked not null.
    unsafe { *result = false };
    HSA_STATUS_ERROR_OUT_OF_RESOURCES
}

pub fn hsa_amd_memory_migrate(ptr: *const c_void, memory_pool: hsa_amd_memory_pool_t, flags: u32) -> hsa_status_t {
    is_open!();
    if ptr.is_null() || flags != 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if Pool::of(memory_pool.handle).is_none() {
        return HSA_STATUS_ERROR_INVALID_MEMORY_POOL;
    }
    // ROCr's `MemoryRegion::Migrate`: not implemented there.
    HSA_STATUS_ERROR_OUT_OF_RESOURCES
}

/// Copies `size` bytes between any two addresses HIP knows (or plain host memory).
pub fn copy(dst: *mut c_void, src: *const c_void, size: usize) -> hsa_status_t {
    if size == 0 {
        return HSA_STATUS_SUCCESS;
    }
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    // SAFETY: the caller's buffers of `size` bytes.
    if unsafe { (h.hipMemcpy)(dst, src, size, hipMemcpyDefault) } == hipSuccess {
        HSA_STATUS_SUCCESS
    } else {
        HSA_STATUS_ERROR_INVALID_ARGUMENT
    }
}

pub unsafe fn hsa_memory_copy(dst: *mut c_void, src: *const c_void, size: usize) -> hsa_status_t {
    is_open!();
    bad_ptr!(dst, src);
    copy(dst, src, size)
}

pub unsafe fn hsa_memory_register(ptr: *mut c_void, size: usize) -> hsa_status_t {
    is_open!();
    if size == 0 && !ptr.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if ptr.is_null() {
        return HSA_STATUS_SUCCESS;
    }
    let mut agent_ptr = std::ptr::null_mut();
    // SAFETY: the caller's memory.
    unsafe { lock(ptr, size, &mut agent_ptr) }
}

pub fn hsa_memory_deregister(ptr: *mut c_void, size: usize) -> hsa_status_t {
    let _ = size;
    is_open!();
    unlock(ptr)
}

/// Locks host memory for the GPUs; the device address it has.
unsafe fn lock(ptr: *mut c_void, size: usize, agent_ptr: &mut *mut c_void) -> hsa_status_t {
    if let Some((base, a)) = find(ptr as usize) {
        // Already reachable: an allocation of a system pool or locked memory.
        *agent_ptr = match a.kind {
            Kind2::Locked { agent, .. } => (agent + (ptr as usize - base)) as *mut c_void,
            _ => ptr,
        };
        if let Kind2::Locked { agent, ours } = a.kind {
            let _ = (agent, ours);
        }
        return HSA_STATUS_SUCCESS;
    }
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    // SAFETY: the caller's `size` bytes of host memory.
    let e = unsafe { (h.hipHostRegister)(ptr, size, zlocm_hip_sys::hipHostRegisterMapped) };
    let ours = e == hipSuccess;
    if !ours && e != zlocm_hip_sys::hipErrorHostMemoryAlreadyRegistered {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    }
    let mut d: *mut c_void = std::ptr::null_mut();
    // SAFETY: registered host memory and a valid out-pointer.
    if unsafe { (h.hipHostGetDevicePointer)(&mut d, ptr, 0) } != hipSuccess || d.is_null() {
        d = ptr;
    }
    MAP.lock().unwrap_or_else(|e| e.into_inner()).insert(
        ptr as usize,
        Allocation { size, pool: None, kind: Kind2::Locked { agent: d as usize, ours }, user: 0 },
    );
    *agent_ptr = d;
    HSA_STATUS_SUCCESS
}

fn unlock(ptr: *mut c_void) -> hsa_status_t {
    let a = {
        let mut m = MAP.lock().unwrap_or_else(|e| e.into_inner());
        match m.get(&(ptr as usize)) {
            Some(a) if matches!(a.kind, Kind2::Locked { .. }) => m.remove(&(ptr as usize)),
            _ => None,
        }
    };
    // ROCr: unlocking memory that is not locked is no error.
    if let Some(Allocation { kind: Kind2::Locked { ours: true, .. }, .. }) = a
        && let Ok(h) = hip::hip()
    {
        // SAFETY: memory registered by `lock`.
        unsafe { (h.hipHostUnregister)(ptr) };
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_memory_lock(
    host_ptr: *mut c_void,
    size: usize,
    agents: *mut hsa_agent_t,
    num_agent: c_int,
    agent_ptr: *mut *mut c_void,
) -> hsa_status_t {
    is_open!();
    if size == 0 || host_ptr.is_null() || agent_ptr.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: checked not null.
    unsafe { *agent_ptr = std::ptr::null_mut() };
    if (!agents.is_null() && num_agent == 0) || (agents.is_null() && num_agent != 0) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller's memory and out-pointer.
    unsafe { lock(host_ptr, size, &mut *agent_ptr) }
}

pub unsafe fn hsa_amd_memory_lock_to_pool(
    host_ptr: *mut c_void,
    size: usize,
    agents: *mut hsa_agent_t,
    num_agent: c_int,
    pool: hsa_amd_memory_pool_t,
    flags: u32,
    agent_ptr: *mut *mut c_void,
) -> hsa_status_t {
    let _ = flags;
    is_open!();
    if size == 0 || host_ptr.is_null() || agent_ptr.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: checked not null.
    unsafe { *agent_ptr = std::ptr::null_mut() };
    if (!agents.is_null() && num_agent == 0) || (agents.is_null() && num_agent != 0) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    match Pool::of(pool.handle) {
        Some(p) if p.owner.kind == Kind::Cpu => {}
        _ => return HSA_STATUS_ERROR_INVALID_MEMORY_POOL,
    }
    // SAFETY: the caller's memory and out-pointer.
    unsafe { lock(host_ptr, size, &mut *agent_ptr) }
}

pub fn hsa_amd_memory_unlock(host_ptr: *mut c_void) -> hsa_status_t {
    is_open!();
    unlock(host_ptr)
}

pub fn hsa_amd_memory_fill(ptr: *mut c_void, value: u32, count: usize) -> hsa_status_t {
    is_open!();
    if ptr.is_null() || !(ptr as usize).is_multiple_of(4) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if count == 0 {
        return HSA_STATUS_SUCCESS;
    }
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    // SAFETY: the caller's `count` words.
    if unsafe { (h.hipMemsetD32)(ptr as hipDeviceptr_t, value as c_int, count) } == hipSuccess {
        return HSA_STATUS_SUCCESS;
    }
    // Plain host memory HIP does not know.
    // SAFETY: as above, host memory.
    unsafe { std::slice::from_raw_parts_mut(ptr.cast::<u32>(), count) }.fill(value);
    HSA_STATUS_SUCCESS
}

static COPY_PROFILING: AtomicBool = AtomicBool::new(false);

/// Validates dependency signals and a completion signal as `hsa_amd_memory_async_copy` does.
unsafe fn deps(
    num: u32,
    list: *const hsa_signal_t,
    completion: hsa_signal_t,
) -> Result<Vec<hsa_signal_t>, hsa_status_t> {
    // SAFETY: the caller supplies num dependency signals.
    let dependencies = unsafe { dependency_signals(num, list) }?;
    if signal::of(completion).is_none() {
        return Err(HSA_STATUS_ERROR_INVALID_SIGNAL);
    }
    Ok(dependencies)
}

unsafe fn dependency_signals(num: u32, list: *const hsa_signal_t) -> Result<Vec<hsa_signal_t>, hsa_status_t> {
    if (num == 0 && !list.is_null()) || (num > 0 && list.is_null()) {
        return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
    }
    let d = if num == 0 {
        Vec::new()
    } else {
        // SAFETY: the caller's `num` signals.
        unsafe { std::slice::from_raw_parts(list, num as usize) }.to_vec()
    };
    if d.iter().any(|s| signal::of(*s).is_none()) {
        return Err(HSA_STATUS_ERROR_INVALID_SIGNAL);
    }
    Ok(d)
}

fn wait_dependencies(dependencies: &[hsa_signal_t]) {
    for &s in dependencies {
        if let Some(b) = signal::of(s) {
            signal::wait(b, HSA_SIGNAL_CONDITION_EQ, 0, u64::MAX, HSA_WAIT_STATE_BLOCKED);
        }
    }
}

fn complete_copy(completion: hsa_signal_t, start: u64, success: bool) {
    let end = crate::system::system_clock();
    if let Some(b) = signal::of(completion) {
        if COPY_PROFILING.load(Ordering::Acquire) {
            b.set_times(start, end);
        }
        if success {
            b.value().fetch_sub(1, Ordering::AcqRel);
        } else {
            b.value().store(-1, Ordering::Release);
        }
        signal::notify();
    }
}

/// Runs `work` on a worker once every dependency is 0, then decrements the completion signal with the times.
fn after(d: Vec<hsa_signal_t>, completion: hsa_signal_t, work: impl FnOnce() + Send + 'static) {
    signal::spawn(move || {
        wait_dependencies(&d);
        let start = crate::system::system_clock();
        work();
        complete_copy(completion, start, true);
    });
}

/// Schedules an already validated batch. Each completed operation decrements the shared signal once.
pub(crate) unsafe fn async_batch<T: Send + 'static>(
    batches: impl IntoIterator<Item = Vec<T>>,
    count: u32,
    dependencies: *const hsa_signal_t,
    completion: hsa_signal_t,
    execute: impl Fn(T) -> bool + Copy + Send + 'static,
) -> hsa_status_t {
    if completion.handle != 0 && signal::of(completion).is_none() {
        return HSA_STATUS_ERROR_INVALID_SIGNAL;
    }
    // SAFETY: the caller supplies the dependency signal array.
    let dependencies = match unsafe { dependency_signals(count, dependencies) } {
        Ok(dependencies) => dependencies,
        Err(status) => return status,
    };
    for operations in batches {
        let dependencies = dependencies.clone();
        signal::spawn(move || {
            wait_dependencies(&dependencies);
            for operation in operations {
                let start = crate::system::system_clock();
                let success = execute(operation);
                complete_copy(completion, start, success);
                if !success {
                    break;
                }
            }
        });
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_memory_async_copy(
    dst: *mut c_void,
    dst_agent: hsa_agent_t,
    src: *const c_void,
    src_agent: hsa_agent_t,
    size: usize,
    num_dep_signals: u32,
    dep_signals: *const hsa_signal_t,
    completion_signal: hsa_signal_t,
) -> hsa_status_t {
    bad_ptr!(dst, src);
    is_open!();
    let _ = agent!(dst_agent);
    let _ = agent!(src_agent);
    // SAFETY: the caller's signals.
    let d = match unsafe { deps(num_dep_signals, dep_signals, completion_signal) } {
        Ok(d) => d,
        Err(e) => return e,
    };
    let (dst, src) = (dst as usize, src as usize);
    after(d, completion_signal, move || {
        let _ = copy(dst as *mut c_void, src as *const c_void, size);
    });
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_memory_async_copy_on_engine(
    dst: *mut c_void,
    dst_agent: hsa_agent_t,
    src: *const c_void,
    src_agent: hsa_agent_t,
    size: usize,
    num_dep_signals: u32,
    dep_signals: *const hsa_signal_t,
    completion_signal: hsa_signal_t,
    engine_id: hsa_amd_sdma_engine_id_t,
    force_copy_on_sdma: bool,
) -> hsa_status_t {
    let _ = (engine_id, force_copy_on_sdma);
    // SAFETY: the caller's arguments.
    unsafe {
        hsa_amd_memory_async_copy(dst, dst_agent, src, src_agent, size, num_dep_signals, dep_signals, completion_signal)
    }
}

pub unsafe fn hsa_amd_memory_async_copy_rect(
    dst: *const hsa_pitched_ptr_t,
    dst_offset: *const hsa_dim3_t,
    src: *const hsa_pitched_ptr_t,
    src_offset: *const hsa_dim3_t,
    range: *const hsa_dim3_t,
    copy_agent: hsa_agent_t,
    dir: hsa_amd_copy_direction_t,
    num_dep_signals: u32,
    dep_signals: *const hsa_signal_t,
    completion_signal: hsa_signal_t,
) -> hsa_status_t {
    is_open!();
    if dst.is_null() || src.is_null() || dst_offset.is_null() || src_offset.is_null() || range.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if dir > hsaDeviceToDevice {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let _ = agent!(copy_agent);
    // SAFETY: checked not null.
    let (d, doff, s, soff, r) = unsafe { (*dst, *dst_offset, *src, *src_offset, *range) };
    // SAFETY: the caller's signals.
    let deps = match unsafe { deps(num_dep_signals, dep_signals, completion_signal) } {
        Ok(x) => x,
        Err(e) => return e,
    };
    let (db, sb) = (d.base as usize, s.base as usize);
    after(deps, completion_signal, move || {
        for z in 0..r.z as usize {
            for y in 0..r.y as usize {
                let to = db + (doff.z as usize + z) * d.slice + (doff.y as usize + y) * d.pitch + doff.x as usize;
                let from = sb + (soff.z as usize + z) * s.slice + (soff.y as usize + y) * s.pitch + soff.x as usize;
                let _ = copy(to as *mut c_void, from as *const c_void, r.x as usize);
            }
        }
    });
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_memory_copy_engine_status(
    dst_agent: hsa_agent_t,
    src_agent: hsa_agent_t,
    engine_ids_mask: *mut u32,
) -> hsa_status_t {
    let _ = agent!(dst_agent);
    let _ = agent!(src_agent);
    bad_ptr!(engine_ids_mask);
    // The agents report no SDMA engines (`HSA_AMD_AGENT_INFO_NUM_SDMA_ENG` 0): copies run as blits.
    // SAFETY: checked not null.
    unsafe { *engine_ids_mask = 0 };
    HSA_STATUS_ERROR_OUT_OF_RESOURCES
}

pub unsafe fn hsa_amd_memory_get_preferred_copy_engine(
    dst_agent: hsa_agent_t,
    src_agent: hsa_agent_t,
    recommended_ids_mask: *mut u32,
) -> hsa_status_t {
    let _ = agent!(dst_agent);
    let _ = agent!(src_agent);
    bad_ptr!(recommended_ids_mask);
    // SAFETY: checked not null.
    unsafe { *recommended_ids_mask = 0 };
    HSA_STATUS_SUCCESS
}

pub fn hsa_amd_profiling_async_copy_enable(enable: bool) -> hsa_status_t {
    is_open!();
    COPY_PROFILING.store(enable, Ordering::Release);
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_profiling_get_async_copy_time(
    signal: hsa_signal_t,
    time: *mut hsa_amd_profiling_async_copy_time_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(time);
    let Some(b) = signal::of(signal) else { return HSA_STATUS_ERROR_INVALID_SIGNAL };
    let (start, end) = b.times();
    // SAFETY: checked not null.
    unsafe { *time = hsa_amd_profiling_async_copy_time_t { start, end } };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_profiling_get_dispatch_time(
    agent: hsa_agent_t,
    signal: hsa_signal_t,
    time: *mut hsa_amd_profiling_dispatch_time_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(time);
    let a = agent!(agent);
    let Some(b) = signal::of(signal) else { return HSA_STATUS_ERROR_INVALID_SIGNAL };
    if a.kind == Kind::Cpu {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    let (start, end) = b.times();
    let to_system = |t: u64| t * (1_000_000_000 / crate::info::GPU_WALLCLOCK_HZ);
    // SAFETY: checked not null.
    unsafe { *time = hsa_amd_profiling_dispatch_time_t { start: to_system(start), end: to_system(end) } };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_profiling_convert_tick_to_system_domain(
    agent: hsa_agent_t,
    agent_tick: u64,
    system_tick: *mut u64,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(system_tick);
    let a = agent!(agent);
    if a.kind == Kind::Cpu {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    // SAFETY: checked not null.
    unsafe { *system_tick = agent_tick * (1_000_000_000 / crate::info::GPU_WALLCLOCK_HZ) };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_pointer_info(
    ptr: *const c_void,
    info: *mut hsa_amd_pointer_info_t,
    alloc: Option<unsafe extern "C" fn(usize) -> *mut c_void>,
    num_agents_accessible: *mut u32,
    accessible: *mut *mut hsa_agent_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(ptr, info);
    // SAFETY: checked not null; the caller sets its size.
    let given = unsafe { (*info).size } as usize;
    if given == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Ok(t) = topology() else { return HSA_STATUS_ERROR };
    let mut r =
        hsa_amd_pointer_info_t { size: given.min(size_of::<hsa_amd_pointer_info_t>()) as u32, ..Default::default() };
    let mut owners: Vec<hsa_agent_t> = Vec::new();
    let list_agents = alloc.is_some() && !num_agents_accessible.is_null() && !accessible.is_null();
    if let Some((base, a)) = find(ptr as usize) {
        r.registered = true;
        r.sizeInBytes = a.size;
        r.userData = a.user as *mut c_void;
        match a.kind {
            Kind2::Pool => {
                let p = a.pool.expect("a pool allocation has its pool");
                r.type_ = HSA_EXT_POINTER_TYPE_HSA;
                r.agentBaseAddress = base as *mut c_void;
                r.hostBaseAddress = if p.system() { base as *mut c_void } else { std::ptr::null_mut() };
                r.agentOwner = p.owner.handle();
                r.global_flags = match p.grain {
                    Grain::Coarse => HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED,
                    _ => HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED,
                };
            }
            Kind2::Locked { agent, .. } => {
                r.type_ = HSA_EXT_POINTER_TYPE_LOCKED;
                r.agentBaseAddress = agent as *mut c_void;
                r.hostBaseAddress = base as *mut c_void;
                r.agentOwner = t.cpu().handle();
                r.global_flags = HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED;
            }
            Kind2::Ipc => {
                r.type_ = HSA_EXT_POINTER_TYPE_IPC;
                r.agentBaseAddress = base as *mut c_void;
                r.agentOwner = t.agents.get(1).map(|a| a.handle()).unwrap_or_default();
                r.global_flags = HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED;
            }
        }
        owners = t.agents.iter().map(|a| a.handle()).collect();
    } else if !vmem_pointer_info(ptr, &mut r, &t.agents, list_agents.then_some(&mut owners))
        && let Ok(h) = hip::hip()
    {
        // Memory HIP allocated (the HIP runtime allocates through ROCr in AMD's stack).
        let mut attr = hipPointerAttribute_t {
            type_: 0,
            device: 0,
            devicePointer: std::ptr::null_mut(),
            hostPointer: std::ptr::null_mut(),
            isManaged: 0,
            allocationFlags: 0,
        };
        // SAFETY: a valid out-pointer.
        if unsafe { (h.hipPointerGetAttributes)(&mut attr, ptr) } == hipSuccess && attr.type_ != 0 {
            let (mut base, mut size): (hipDeviceptr_t, usize) = (std::ptr::null_mut(), 0);
            // SAFETY: valid out-pointers.
            let ranged =
                unsafe { (h.hipMemGetAddressRange)(&mut base, &mut size, ptr as hipDeviceptr_t) } == hipSuccess;
            r.registered = true;
            r.sizeInBytes = if ranged { size } else { 0 };
            let base = if ranged { base } else { ptr.cast_mut() };
            match attr.type_ {
                zlocm_hip_sys::hipMemoryTypeHost => {
                    r.type_ = HSA_EXT_POINTER_TYPE_HSA;
                    r.agentBaseAddress = base;
                    r.hostBaseAddress = base;
                    r.agentOwner = t.cpu().handle();
                    r.global_flags = HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED;
                }
                _ => {
                    r.type_ = HSA_EXT_POINTER_TYPE_HSA;
                    r.agentBaseAddress = base;
                    r.hostBaseAddress =
                        if attr.type_ == zlocm_hip_sys::hipMemoryTypeManaged { base } else { std::ptr::null_mut() };
                    r.agentOwner = t.gpu(attr.device).map(|a| a.handle()).unwrap_or_default();
                    r.global_flags = HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED;
                }
            }
            owners = t.agents.iter().map(|a| a.handle()).collect();
        }
    }
    if let (Some(alloc), false, false) = (alloc, num_agents_accessible.is_null(), accessible.is_null()) {
        // SAFETY: the program's allocator, then its `owners.len()` agents.
        unsafe {
            let p = if owners.is_empty() {
                std::ptr::null_mut()
            } else {
                let p = alloc(owners.len() * size_of::<hsa_agent_t>()).cast::<hsa_agent_t>();
                if p.is_null() {
                    return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
                }
                std::ptr::copy_nonoverlapping(owners.as_ptr(), p, owners.len());
                p
            };
            *accessible = p;
            *num_agents_accessible = owners.len() as u32;
        }
    }
    // SAFETY: the caller's struct of at least `r.size` bytes.
    unsafe { std::ptr::copy_nonoverlapping((&raw const r).cast::<u8>(), info.cast::<u8>(), r.size as usize) };
    HSA_STATUS_SUCCESS
}

pub fn hsa_amd_pointer_info_set_userdata(ptr: *const c_void, userdata: *mut c_void) -> hsa_status_t {
    is_open!();
    let mut m = MAP.lock().unwrap_or_else(|e| e.into_inner());
    match m.get_mut(&(ptr as usize)) {
        Some(a) => {
            a.user = userdata as usize;
            HSA_STATUS_SUCCESS
        }
        None => HSA_STATUS_ERROR_INVALID_ARGUMENT,
    }
}

pub fn hsa_amd_register_deallocation_callback(
    ptr: *mut c_void,
    callback: hsa_amd_deallocation_callback_t,
    user_data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(cb) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    if ptr.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let address = ptr as usize;
    let entry = (address, cb, user_data as usize);
    {
        let mut reserved = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(callbacks) = reservation_callbacks(&mut reserved, address) {
            callbacks.push(entry);
            return HSA_STATUS_SUCCESS;
        }
    }
    let map = MAP.lock().unwrap_or_else(|e| e.into_inner());
    if !map.contains_key(&address) {
        return HSA_STATUS_ERROR_INVALID_ALLOCATION;
    }
    DEALLOC.lock().unwrap_or_else(|e| e.into_inner()).push(entry);
    HSA_STATUS_SUCCESS
}

pub fn hsa_amd_deregister_deallocation_callback(
    ptr: *mut c_void,
    callback: hsa_amd_deallocation_callback_t,
) -> hsa_status_t {
    is_open!();
    let Some(cb) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let mut reserved = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
    let mut pool_callbacks;
    let callbacks = if let Some(callbacks) = reservation_callbacks(&mut reserved, ptr as usize) {
        callbacks
    } else {
        drop(reserved);
        pool_callbacks = DEALLOC.lock().unwrap_or_else(|e| e.into_inner());
        &mut pool_callbacks
    };
    let Some(i) = callbacks.iter().position(|(p, c, _)| *p == ptr as usize && std::ptr::fn_addr_eq(*c, cb)) else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    callbacks.remove(i);
    HSA_STATUS_SUCCESS
}

/// The coherency type each GPU was set to.
static COHERENCY: Mutex<Vec<(u64, u32)>> = Mutex::new(Vec::new());

pub unsafe fn hsa_amd_coherency_get_type(agent: hsa_agent_t, ty: *mut hsa_amd_coherency_type_t) -> hsa_status_t {
    is_open!();
    let a = agent!(agent);
    bad_ptr!(ty);
    if a.kind == Kind::Cpu {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    let c = COHERENCY.lock().unwrap_or_else(|e| e.into_inner());
    let v = c.iter().find(|(h, _)| *h == agent.handle).map(|(_, v)| *v).unwrap_or(HSA_AMD_COHERENCY_TYPE_COHERENT);
    // SAFETY: checked not null.
    unsafe { *ty = v };
    HSA_STATUS_SUCCESS
}

pub fn hsa_amd_coherency_set_type(agent: hsa_agent_t, ty: hsa_amd_coherency_type_t) -> hsa_status_t {
    is_open!();
    let a = agent!(agent);
    if ty > HSA_AMD_COHERENCY_TYPE_NONCOHERENT {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if a.kind == Kind::Cpu {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    let mut c = COHERENCY.lock().unwrap_or_else(|e| e.into_inner());
    c.retain(|(h, _)| *h != agent.handle);
    c.push((agent.handle, ty));
    HSA_STATUS_SUCCESS
}

/// SVM attributes set on ranges: (base, size, attribute, value).
static SVM: Mutex<Vec<(usize, usize, u64, u64)>> = Mutex::new(Vec::new());

pub unsafe fn hsa_amd_svm_attributes_set(
    ptr: *mut c_void,
    size: usize,
    attribute_list: *mut hsa_amd_svm_attribute_pair_t,
    attribute_count: usize,
) -> hsa_status_t {
    is_open!();
    if ptr.is_null() || size == 0 || attribute_list.is_null() || attribute_count == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller's `attribute_count` pairs.
    let list = unsafe { std::slice::from_raw_parts(attribute_list, attribute_count) };
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    for p in list {
        let device = |v: u64| -> Result<c_int, hsa_status_t> {
            match Agent::of(hsa_agent_t { handle: v }) {
                Some(a) => Ok(a.device().unwrap_or(HIP_CPU_DEVICE)),
                None => Err(HSA_STATUS_ERROR_INVALID_AGENT),
            }
        };
        // SAFETY: advice on the caller's managed range.
        let e = unsafe {
            match p.attribute as u32 {
                HSA_AMD_SVM_ATTRIB_PREFERRED_LOCATION => match device(p.value) {
                    Ok(d) => (h.hipMemAdvise)(ptr, size, zlocm_hip_sys::hipMemAdviseSetPreferredLocation, d),
                    Err(e) => return e,
                },
                HSA_AMD_SVM_ATTRIB_READ_MOSTLY => {
                    let advice = if p.value != 0 {
                        zlocm_hip_sys::hipMemAdviseSetReadMostly
                    } else {
                        zlocm_hip_sys::hipMemAdviseUnsetReadMostly
                    };
                    (h.hipMemAdvise)(ptr, size, advice, 0)
                }
                HSA_AMD_SVM_ATTRIB_AGENT_ACCESSIBLE | HSA_AMD_SVM_ATTRIB_AGENT_ACCESSIBLE_IN_PLACE => {
                    match device(p.value) {
                        Ok(d) => (h.hipMemAdvise)(ptr, size, zlocm_hip_sys::hipMemAdviseSetAccessedBy, d),
                        Err(e) => return e,
                    }
                }
                HSA_AMD_SVM_ATTRIB_GLOBAL_FLAG
                | HSA_AMD_SVM_ATTRIB_READ_ONLY
                | HSA_AMD_SVM_ATTRIB_HIVE_LOCAL
                | HSA_AMD_SVM_ATTRIB_MIGRATION_GRANULARITY
                | HSA_AMD_SVM_ATTRIB_PREFETCH_LOCATION
                | HSA_AMD_SVM_ATTRIB_GPU_EXEC
                | HSA_AMD_SVM_ATTRIB_AGENT_NO_ACCESS => hipSuccess,
                _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
            }
        };
        if e != hipSuccess {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
        let mut s = SVM.lock().unwrap_or_else(|e| e.into_inner());
        s.retain(|x| !(x.0 == ptr as usize && x.1 == size && x.2 == p.attribute));
        s.push((ptr as usize, size, p.attribute, p.value));
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_svm_attributes_get(
    ptr: *mut c_void,
    size: usize,
    attribute_list: *mut hsa_amd_svm_attribute_pair_t,
    attribute_count: usize,
) -> hsa_status_t {
    is_open!();
    if ptr.is_null() || size == 0 || attribute_list.is_null() || attribute_count == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller's `attribute_count` pairs.
    let list = unsafe { std::slice::from_raw_parts_mut(attribute_list, attribute_count) };
    let s = SVM.lock().unwrap_or_else(|e| e.into_inner());
    for p in list {
        let set = s
            .iter()
            .rev()
            .find(|x| x.2 == p.attribute && x.0 <= ptr as usize && ptr as usize + size <= x.0 + x.1)
            .map(|x| x.3);
        p.value = match p.attribute as u32 {
            HSA_AMD_SVM_ATTRIB_GLOBAL_FLAG => set.unwrap_or(HSA_AMD_SVM_GLOBAL_FLAG_COARSE_GRAINED as u64),
            HSA_AMD_SVM_ATTRIB_READ_ONLY | HSA_AMD_SVM_ATTRIB_HIVE_LOCAL | HSA_AMD_SVM_ATTRIB_READ_MOSTLY => {
                set.unwrap_or(0)
            }
            HSA_AMD_SVM_ATTRIB_MIGRATION_GRANULARITY => set.unwrap_or(9),
            HSA_AMD_SVM_ATTRIB_PREFERRED_LOCATION | HSA_AMD_SVM_ATTRIB_PREFETCH_LOCATION => set.unwrap_or(0),
            HSA_AMD_SVM_ATTRIB_GPU_EXEC => set.unwrap_or(1),
            // The value names an agent; the answer is how it reaches the range.
            HSA_AMD_SVM_ATTRIB_ACCESS_QUERY
            | HSA_AMD_SVM_ATTRIB_AGENT_ACCESSIBLE
            | HSA_AMD_SVM_ATTRIB_AGENT_ACCESSIBLE_IN_PLACE
            | HSA_AMD_SVM_ATTRIB_AGENT_NO_ACCESS => {
                if Agent::of(hsa_agent_t { handle: p.value }).is_none() {
                    return HSA_STATUS_ERROR_INVALID_AGENT;
                }
                p.attribute = HSA_AMD_SVM_ATTRIB_AGENT_ACCESSIBLE as u64;
                p.value
            }
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        };
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_svm_prefetch_async(
    ptr: *mut c_void,
    size: usize,
    agent: hsa_agent_t,
    num_dep_signals: u32,
    dep_signals: *const hsa_signal_t,
    completion_signal: hsa_signal_t,
) -> hsa_status_t {
    is_open!();
    if ptr.is_null() || size == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let a = agent!(agent);
    // SAFETY: the caller's signals.
    let d = match unsafe { deps(num_dep_signals, dep_signals, completion_signal) } {
        Ok(d) => d,
        Err(e) => return e,
    };
    let device = a.device().unwrap_or(HIP_CPU_DEVICE);
    let p = ptr as usize;
    after(d, completion_signal, move || {
        if let Ok(h) = hip::hip() {
            // SAFETY: the caller's managed range; the null stream, then waited for.
            unsafe {
                (h.hipMemPrefetchAsync)(p as *const c_void, size, device, std::ptr::null_mut());
                (h.hipStreamSynchronize)(std::ptr::null_mut());
            }
        }
    });
    SVM.lock().unwrap_or_else(|e| e.into_inner()).push((
        p,
        size,
        HSA_AMD_SVM_ATTRIB_PREFETCH_LOCATION as u64,
        agent.handle,
    ));
    HSA_STATUS_SUCCESS
}

// IPC memory: a shared memory file holding HIP's IPC handle and the offset; the HSA handle names the file.

const IPC_MAGIC: u32 = 0x7a68_6970;
static IPC_SEQ: AtomicU64 = AtomicU64::new(0);

fn ipc_path(pid: u32, n: u32, what: &str) -> String {
    format!("/dev/shm/zlocm-hsa-{what}-{pid}-{n}")
}

pub unsafe fn hsa_amd_ipc_memory_create(
    ptr: *mut c_void,
    len: usize,
    handle: *mut hsa_amd_ipc_memory_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(ptr, handle);
    if len > 0x7FF_FFFF_F000 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Some((base, a)) = find(ptr as usize) else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    if a.pool.is_none_or(|p| !p.local()) || ptr as usize - base + len > a.size {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    let mut ipc = zlocm_hip_sys::hipIpcMemHandle_t { reserved: [0; 64] };
    // SAFETY: a valid out-pointer and an allocation of HIP's.
    if unsafe { (h.hipIpcGetMemHandle)(&mut ipc, base as *mut c_void) } != hipSuccess {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let n = IPC_SEQ.fetch_add(1, Ordering::Relaxed) as u32;
    let pid = std::process::id();
    let mut file = Vec::with_capacity(80);
    file.extend(ipc.reserved.iter().map(|&c| c as u8));
    file.extend((ptr as usize - base).to_le_bytes());
    file.extend(len.to_le_bytes());
    if std::fs::write(ipc_path(pid, n, "mem"), &file).is_err() {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    }
    // SAFETY: checked not null.
    unsafe { (*handle).handle = [IPC_MAGIC, pid, n, 0, 0, 0, 0, 0] };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_ipc_memory_attach(
    handle: *const hsa_amd_ipc_memory_t,
    len: usize,
    num_agents: u32,
    mapping_agents: *const hsa_agent_t,
    mapped_ptr: *mut *mut c_void,
) -> hsa_status_t {
    let _ = len;
    is_open!();
    bad_ptr!(handle, mapped_ptr);
    if num_agents != 0 {
        bad_ptr!(mapping_agents);
    }
    // SAFETY: checked not null.
    let hd = unsafe { (*handle).handle };
    if hd[0] != IPC_MAGIC {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Ok(file) = std::fs::read(ipc_path(hd[1], hd[2], "mem")) else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    if file.len() < 80 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let mut ipc = zlocm_hip_sys::hipIpcMemHandle_t { reserved: [0; 64] };
    for (d, s) in ipc.reserved.iter_mut().zip(&file[..64]) {
        *d = *s as _;
    }
    let offset = usize::from_le_bytes(file[64..72].try_into().expect("8 bytes"));
    let size = usize::from_le_bytes(file[72..80].try_into().expect("8 bytes"));
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    let mut p: *mut c_void = std::ptr::null_mut();
    // SAFETY: a valid out-pointer and a handle of another process's allocation; LazyEnablePeerAccess.
    if unsafe { (h.hipIpcOpenMemHandle)(&mut p, ipc, 1) } != hipSuccess {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let at = p as usize + offset;
    MAP.lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(at, Allocation { size, pool: None, kind: Kind2::Ipc, user: p as usize });
    // SAFETY: checked not null.
    unsafe { *mapped_ptr = at as *mut c_void };
    HSA_STATUS_SUCCESS
}

pub fn hsa_amd_ipc_memory_detach(mapped_ptr: *mut c_void) -> hsa_status_t {
    is_open!();
    if mapped_ptr.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let a = {
        let mut m = MAP.lock().unwrap_or_else(|e| e.into_inner());
        match m.get(&(mapped_ptr as usize)) {
            Some(a) if a.kind == Kind2::Ipc => m.remove(&(mapped_ptr as usize)),
            _ => None,
        }
    };
    let Some(a) = a else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    if let Ok(h) = hip::hip() {
        // SAFETY: the base `hipIpcOpenMemHandle` returned (kept as the entry's user word).
        unsafe { (h.hipIpcCloseMemHandle)(a.user as *mut c_void) };
    }
    HSA_STATUS_SUCCESS
}

unsafe extern "C" {
    fn mmap(addr: *mut c_void, len: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
}

/// Maps a shared memory signal file (creating it with `create`), registered for the GPUs.
fn map_signal_file(path: &str, create: bool) -> Option<*mut signal::Block> {
    use std::os::fd::AsRawFd;
    let f = std::fs::OpenOptions::new().read(true).write(true).create(create).truncate(false).open(path).ok()?;
    if create {
        f.set_len(4096).ok()?;
    }
    // SAFETY: a shared mapping of the file's page (PROT_READ|PROT_WRITE, MAP_SHARED), kept for the process.
    let p = unsafe { mmap(std::ptr::null_mut(), 4096, 3, 1, f.as_raw_fd(), 0) };
    if p as isize == -1 {
        return None;
    }
    if let Ok(h) = hip::hip() {
        // SAFETY: the mapped page.
        unsafe { (h.hipHostRegister)(p, 4096, zlocm_hip_sys::hipHostRegisterMapped) };
    }
    Some(p.cast())
}

/// A new IPC signal in shared memory.
pub fn signal_create(initial: i64) -> Result<&'static signal::Block, hsa_status_t> {
    let n = IPC_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let p = map_signal_file(&ipc_path(pid, n as u32, "sig"), true).ok_or(HSA_STATUS_ERROR_OUT_OF_RESOURCES)?;
    Ok(signal::adopt(p, Some(initial), u64::from(pid) << 32 | n))
}

pub unsafe fn hsa_amd_ipc_signal_create(signal: hsa_signal_t, handle: *mut hsa_amd_ipc_signal_t) -> hsa_status_t {
    is_open!();
    bad_ptr!(handle);
    let Some(b) = signal::of(signal) else { return HSA_STATUS_ERROR_INVALID_SIGNAL };
    let id = signal::ipc_of(b);
    if id == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: checked not null.
    unsafe { (*handle).handle = [IPC_MAGIC + 1, (id >> 32) as u32, id as u32, 0, 0, 0, 0, 0] };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_ipc_signal_attach(
    handle: *const hsa_amd_ipc_signal_t,
    signal: *mut hsa_signal_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(handle, signal);
    // SAFETY: checked not null.
    let hd = unsafe { (*handle).handle };
    if hd[0] != IPC_MAGIC + 1 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Some(p) = map_signal_file(&ipc_path(hd[1], hd[2], "sig"), false) else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    let b = signal::adopt(p, None, u64::from(hd[1]) << 32 | u64::from(hd[2]));
    // SAFETY: checked not null.
    unsafe { *signal = b.handle() };
    HSA_STATUS_SUCCESS
}

// Virtual memory.

/// A physical allocation of `hsa_amd_vmem_handle_create`.
struct VmemHandle {
    hip: usize,
    pool: Option<&'static Pool>,
    ty: hsa_amd_memory_type_t,
    native_fabric: Option<&'static std::fs::File>,
    references: usize,
    mappings: usize,
    export: Option<crate::fabric::Export>,
}

impl VmemHandle {
    fn hip(&self) -> zlocm_hip_sys::hipMemGenericAllocationHandle_t {
        self.hip as _
    }

    fn release(&self, h: &hip::Hip) -> hsa_status_t {
        // SAFETY: the registry holds one HIP reference while either an explicit handle or a mapping exists.
        if unsafe { (h.hipMemRelease)(self.hip()) } == hipSuccess {
            HSA_STATUS_SUCCESS
        } else {
            HSA_STATUS_ERROR_INVALID_ALLOCATION
        }
    }
}

#[derive(Clone, Copy)]
struct VmemMapping {
    size: usize,
    handle: u64,
}

/// Explicit references and mappings share one underlying HIP allocation reference and the fabric export.
struct Vmem {
    next_handle: u64,
    handles: BTreeMap<u64, VmemHandle>,
    mapped: BTreeMap<usize, VmemMapping>,
}

impl Vmem {
    fn mapping_at(&self, addr: usize) -> Option<(usize, VmemMapping)> {
        self.mapped.range(..=addr).next_back().filter(|(start, map)| addr - **start < map.size).map(|(&s, &m)| (s, m))
    }
}

static VMEM: Mutex<Vmem> = Mutex::new(Vmem { next_handle: 1, handles: BTreeMap::new(), mapped: BTreeMap::new() });

/// Bytes left in an HSA allocation or virtual mapping containing the address.
pub(crate) fn allocation_remaining(address: usize) -> Option<usize> {
    if let Some((base, allocation)) = find(address) {
        return allocation.size.checked_sub(address - base);
    }
    let vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let (&base, mapping) = vmem.mapped.range(..=address).next_back()?;
    mapping.size.checked_sub(address - base).filter(|&remaining| remaining != 0)
}

fn register_vmem(
    hip: zlocm_hip_sys::hipMemGenericAllocationHandle_t,
    pool: Option<&'static Pool>,
    ty: hsa_amd_memory_type_t,
    native_fabric: Option<&'static std::fs::File>,
) -> u64 {
    let mut vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let handle = vmem.next_handle;
    vmem.next_handle += 1;
    vmem.handles.insert(
        handle,
        VmemHandle { hip: hip as usize, pool, ty, native_fabric, references: 1, mappings: 0, export: None },
    );
    handle
}
struct Reservation {
    sequence: u64,
    size: usize,
    host: bool,
    callbacks: Vec<DeallocEntry>,
}
static RESERVATION_SEQUENCE: AtomicU64 = AtomicU64::new(0);
static RESERVED: Mutex<BTreeMap<usize, Reservation>> = Mutex::new(BTreeMap::new());

fn vmem_pointer_info(
    ptr: *const c_void,
    info: &mut hsa_amd_pointer_info_t,
    agents: &[&'static Agent],
    owners: Option<&mut Vec<hsa_agent_t>>,
) -> bool {
    let address = ptr as usize;
    let reserved = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
    let Some((&base, range)) =
        reserved.range(..=address).next_back().filter(|(base, range)| address - **base < range.size)
    else {
        return false;
    };
    let vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let Some((start, mapping)) = vmem.mapping_at(address) else {
        info.type_ = HSA_EXT_POINTER_TYPE_RESERVED_ADDR;
        info.hostBaseAddress = base as *mut c_void;
        info.sizeInBytes = range.size;
        info.registered = !range.host;
        return true;
    };
    info.type_ = HSA_EXT_POINTER_TYPE_HSA_VMEM;
    info.agentBaseAddress = ptr.cast_mut();
    info.hostBaseAddress = ptr.cast_mut();
    info.sizeInBytes = mapping.size;
    info.registered = true;
    if let Some(pool) = vmem.handles.get(&mapping.handle).and_then(|handle| handle.pool) {
        info.agentOwner = pool.owner.handle();
        info.global_flags = match pool.grain {
            Grain::Coarse => HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED,
            Grain::Kernarg => {
                HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED | HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT
            }
            Grain::ExtendedFine => {
                HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED
                    | HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_EXTENDED_SCOPE_FINE_GRAINED
            }
            _ => HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED,
        };
    }
    if let (Some(owners), Ok(h)) = (owners, hip::hip()) {
        for agent in agents {
            let Some(device) = agent.device() else { continue };
            let location = zlocm_hip_sys::hipMemLocation { type_: zlocm_hip_sys::hipMemLocationTypeDevice, id: device };
            let mut flags = 0;
            // SAFETY: the location and output are live. The driver validates the queried virtual address.
            let status = unsafe { (h.hipMemGetAccess)(&mut flags, &location, start as *mut c_void) };
            if status == hipSuccess && flags != 0 {
                owners.push(agent.handle());
            }
        }
    }
    true
}

fn reservation_callbacks(
    reserved: &mut BTreeMap<usize, Reservation>,
    address: usize,
) -> Option<&mut Vec<DeallocEntry>> {
    let (&base, range) = reserved.range_mut(..=address).next_back()?;
    (address - base < range.size).then_some(&mut range.callbacks)
}

fn vmem_alloc_prop(device: c_int) -> zlocm_hip_sys::hipMemAllocationProp {
    zlocm_hip_sys::hipMemAllocationProp {
        type_: zlocm_hip_sys::hipMemAllocationTypePinned,
        location: zlocm_hip_sys::hipMemLocation { type_: zlocm_hip_sys::hipMemLocationTypeDevice, id: device },
        ..Default::default()
    }
}

fn granularity(prop: &zlocm_hip_sys::hipMemAllocationProp) -> usize {
    let mut g = 0usize;
    if let Ok(h) = hip::hip() {
        // SAFETY: valid pointers.
        unsafe { (h.hipMemGetAllocationGranularity)(&mut g, prop, zlocm_hip_sys::hipMemAllocationGranularityMinimum) };
    }
    if g == 0 { 2 << 20 } else { g }
}

pub unsafe fn hsa_amd_vmem_address_reserve_align(
    va: *mut *mut c_void,
    size: usize,
    address: u64,
    alignment: u64,
    flags: u64,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(va);
    const NO_REGISTER: u64 = HSA_AMD_VMEM_ADDRESS_NO_REGISTER as u64;
    if flags & !NO_REGISTER != 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let host = flags & NO_REGISTER != 0;
    let g = if host { host_page() } else { granularity(&vmem_alloc_prop(0)) };
    if size == 0 || !size.is_multiple_of(g) || (alignment != 0 && !alignment.is_power_of_two()) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let p = if host {
        let Some(p) = reserve_host(address as usize, size, (alignment as usize).max(g)) else {
            return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
        };
        p
    } else {
        let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
        let mut p = std::ptr::null_mut();
        // SAFETY: a valid out-pointer.
        if unsafe { (h.hipMemAddressReserve)(&mut p, size, alignment as usize, address as *mut c_void, 0) }
            != hipSuccess
        {
            return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
        }
        p
    };
    let sequence = RESERVATION_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    RESERVED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(p as usize, Reservation { sequence, size, host, callbacks: Vec::new() });
    // SAFETY: checked not null.
    unsafe { *va = p };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_vmem_address_reserve(
    va: *mut *mut c_void,
    size: usize,
    address: u64,
    flags: u64,
) -> hsa_status_t {
    // SAFETY: the caller's arguments.
    unsafe { hsa_amd_vmem_address_reserve_align(va, size, address, 0, flags) }
}

pub fn hsa_amd_vmem_address_free(va: *mut c_void, size: usize) -> hsa_status_t {
    is_open!();
    if va.is_null() || size == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let mut reserved = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
    let start = va as usize;
    let Some(reservation) = reserved.get(&start) else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
    if reservation.size != size {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // The reservation lock excludes new mappings until the address has been freed.
    if VMEM.lock().unwrap_or_else(|e| e.into_inner()).mapped.range(start..start + size).next().is_some() {
        return HSA_STATUS_ERROR_RESOURCE_FREE;
    }
    if reservation.host {
        // SAFETY: this is the whole mapping owned by the reservation.
        if unsafe { libc::munmap(va, size) } != 0 {
            return HSA_STATUS_ERROR;
        }
    } else {
        let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
        // SAFETY: a range of `hipMemAddressReserve`.
        if unsafe { (h.hipMemAddressFree)(va, size) } != hipSuccess {
            return HSA_STATUS_ERROR;
        }
    }
    let callbacks = reserved.remove(&start).unwrap().callbacks;
    drop(reserved);
    invoke_dealloc(callbacks);
    HSA_STATUS_SUCCESS
}

fn host_page() -> usize {
    // SAFETY: a fixed sysconf selector.
    usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(4096)
}

fn reserve_host(address: usize, size: usize, alignment: usize) -> Option<*mut c_void> {
    let page = host_page();
    let extra = alignment - page;
    let reserve = size.checked_add(extra)?;
    // SAFETY: the address is an mmap hint. The anonymous mapping has no backing file.
    let mapping = unsafe {
        libc::mmap(
            address as _,
            reserve,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    if mapping == libc::MAP_FAILED {
        return None;
    }
    let start = mapping as usize;
    let base = start.next_multiple_of(alignment);
    let prefix = base - start;
    // SAFETY: all discarded subranges are page aligned and inside our mapping.
    unsafe {
        if prefix != 0 {
            libc::munmap(mapping, prefix);
        }
        if extra > prefix {
            libc::munmap((base + size) as _, extra - prefix);
        }
        if size >= 2 << 20 {
            libc::madvise(base as _, size, libc::MADV_HUGEPAGE);
        }
    }
    Some(base as _)
}

struct DiscardRange {
    address: usize,
    size: usize,
    reservation: usize,
    sequence: u64,
}

pub(crate) unsafe fn svm_discard(
    ptrs: *mut *mut c_void,
    sizes: *mut usize,
    count: u32,
    num_deps: u32,
    dependencies: *const hsa_signal_t,
    completion: hsa_signal_t,
) -> hsa_status_t {
    if ptrs.is_null() || sizes.is_null() || count == 0 || (num_deps == 0) != dependencies.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller supplies both arrays of count items. The worker owns copies.
    let (ptrs, sizes) = unsafe {
        (std::slice::from_raw_parts(ptrs, count as usize), std::slice::from_raw_parts(sizes, count as usize))
    };
    let page = host_page();
    let mut spans = Vec::with_capacity(count as usize);
    let reserved = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
    for (&ptr, &size) in ptrs.iter().zip(sizes) {
        let ptr = ptr as usize;
        let base = ptr & !(page - 1);
        let limit = ptr.checked_add(size).and_then(|end| end.checked_next_multiple_of(page));
        let Some(limit) = limit else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
        let Some((&start, range)) = reserved.range(..=base).next_back() else {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        };
        if !range.host || ptr >= start + range.size || limit > start + range.size {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
        spans.push(DiscardRange { address: base, size: limit - base, reservation: start, sequence: range.sequence });
    }
    drop(reserved);
    // SAFETY: dependency handles are borrowed during scheduling and the batch owns its ranges.
    unsafe {
        async_batch([vec![spans]], num_deps, dependencies, completion, |spans| {
            let reserved = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
            if !spans.iter().all(|span| {
                reserved.get(&span.reservation).is_some_and(|reservation| reservation.sequence == span.sequence)
            }) {
                return false;
            }
            if let Some(device) = pageable_memory_device()
                && !prefetch_to_host(device, &spans)
            {
                return false;
            }
            // SAFETY: under the reservation lock every address is still a host mapping.
            spans.iter().all(|span| libc::madvise(span.address as _, span.size, libc::MADV_FREE) == 0)
        })
    }
}

fn pageable_memory_device() -> Option<c_int> {
    let hip = hip::hip().ok()?;
    let topology = topology().ok()?;
    topology.agents.iter().filter_map(|agent| agent.device()).find(|&device| {
        let mut accessible = 0;
        // SAFETY: the topology supplies a live device and accessible is a writable integer.
        let status = unsafe {
            (hip.hipDeviceGetAttribute)(&mut accessible, zlocm_hip_sys::hipDeviceAttributePageableMemoryAccess, device)
        };
        status == hipSuccess && accessible != 0
    })
}

fn prefetch_to_host(device: c_int, spans: &[DiscardRange]) -> bool {
    hip::on_device(device, |hip| {
        let mut stream = std::ptr::null_mut();
        // SAFETY: the caller holds the host reservations while the worker prefetches them.
        unsafe {
            if (hip.hipStreamCreateWithFlags)(&mut stream, zlocm_hip_sys::hipStreamNonBlocking) != hipSuccess {
                return false;
            }
            let submitted = spans.iter().filter(|span| span.size != 0).all(|span| {
                (hip.hipMemPrefetchAsync)(span.address as _, span.size, HIP_CPU_DEVICE, stream) == hipSuccess
            });
            // Drain any earlier successful submission before releasing the reservations.
            let synchronized = (hip.hipStreamSynchronize)(stream) == hipSuccess;
            (hip.hipStreamDestroy)(stream);
            submitted && synchronized
        }
    })
    .unwrap_or(false)
}

pub unsafe fn hsa_amd_vmem_handle_create(
    pool: hsa_amd_memory_pool_t,
    size: usize,
    ty: hsa_amd_memory_type_t,
    flags: u64,
    memory_handle: *mut hsa_amd_vmem_alloc_handle_t,
) -> hsa_status_t {
    let _ = flags;
    is_open!();
    bad_ptr!(memory_handle);
    if !matches!(ty, MEMORY_TYPE_NONE | MEMORY_TYPE_PINNED) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Some(p) = Pool::of(pool.handle) else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    if p.grain == Grain::Group {
        return HSA_STATUS_ERROR_INVALID_ALLOCATION;
    }
    let Some(device) = p.owner.device() else { return HSA_STATUS_ERROR_INVALID_MEMORY_POOL };
    let mut prop = vmem_alloc_prop(device);
    let Ok(native_fabric) = crate::fabric::native_directory() else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let mut handle_types = zlocm_hip_sys::hipMemHandleTypePosixFileDescriptor;
    if native_fabric.is_some() {
        handle_types |= crate::fabric::FABRIC_HANDLE_TYPE;
    }
    prop.__bindgen_anon_1.requestedHandleTypes = handle_types;
    if size == 0 || !size.is_multiple_of(granularity(&prop)) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let mut handle: zlocm_hip_sys::hipMemGenericAllocationHandle_t = std::ptr::null_mut();
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    // SAFETY: valid pointers.
    if unsafe { (h.hipMemCreate)(&mut handle, size, &prop, 0) } != hipSuccess {
        return HSA_STATUS_ERROR_OUT_OF_RESOURCES;
    }
    let handle = register_vmem(handle, Some(p), ty, native_fabric);
    // SAFETY: checked not null.
    unsafe { (*memory_handle).handle = handle };
    HSA_STATUS_SUCCESS
}

pub fn hsa_amd_vmem_handle_release(memory_handle: hsa_amd_vmem_alloc_handle_t) -> hsa_status_t {
    is_open!();
    let mut vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let Some(v) = vmem.handles.get_mut(&memory_handle.handle) else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
    if v.references == 0 {
        return HSA_STATUS_ERROR_INVALID_ALLOCATION;
    }
    if v.references == 1 && v.mappings == 0 {
        let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
        let status = v.release(h);
        if status != HSA_STATUS_SUCCESS {
            return status;
        }
        vmem.handles.remove(&memory_handle.handle);
    } else {
        v.references -= 1;
    }
    HSA_STATUS_SUCCESS
}

pub fn hsa_amd_vmem_map(
    va: *mut c_void,
    size: usize,
    in_offset: usize,
    memory_handle: hsa_amd_vmem_alloc_handle_t,
    flags: u64,
) -> hsa_status_t {
    is_open!();
    if flags != 0 || va.is_null() || size == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let start = va as usize;
    let reserved = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
    let Some((&base, range)) = reserved.range(..=start).next_back() else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let offset = start - base;
    if range.host || offset >= range.size || size > range.size - offset {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let mut vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let Some(v) = vmem.handles.get_mut(&memory_handle.handle) else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    // SAFETY: a reserved range and the handle's allocation.
    if unsafe { (h.hipMemMap)(va, size, in_offset, v.hip(), 0) } != hipSuccess {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    v.mappings += 1;
    vmem.mapped.insert(start, VmemMapping { size, handle: memory_handle.handle });
    HSA_STATUS_SUCCESS
}

pub fn hsa_amd_vmem_unmap(va: *mut c_void, size: usize) -> hsa_status_t {
    is_open!();
    let start = va as usize;
    let Some(end) = start.checked_add(size).filter(|_| !va.is_null() && size != 0) else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    let mut vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let mut offset = start;
    let mut mappings = Vec::new();
    while offset < end {
        let Some(&mapping) = vmem.mapped.get(&offset).filter(|mapping| mapping.size <= end - offset) else {
            return HSA_STATUS_ERROR_INVALID_ALLOCATION;
        };
        mappings.push((offset, mapping));
        offset += mapping.size;
    }
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    for (addr, mapping) in mappings {
        // SAFETY: each mapping has the exact address and size passed to HIP at map time.
        if unsafe { (h.hipMemUnmap)(addr as *mut c_void, mapping.size) } != hipSuccess {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
        vmem.mapped.remove(&addr);
        let v = vmem.handles.get_mut(&mapping.handle).unwrap();
        v.mappings -= 1;
        if v.references == 0 && v.mappings == 0 {
            let rest = vmem.handles.remove(&mapping.handle).unwrap();
            let status = rest.release(h);
            if status != HSA_STATUS_SUCCESS {
                return status;
            }
        }
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_vmem_set_access(
    va: *mut c_void,
    size: usize,
    desc: *const hsa_amd_memory_access_desc_t,
    desc_cnt: usize,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(va, desc);
    let start = va as usize;
    let Some(end) = start.checked_add(size).filter(|_| size != 0 && desc_cnt != 0) else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    // SAFETY: the caller's `desc_cnt` descriptors.
    let list = unsafe { std::slice::from_raw_parts(desc, desc_cnt) };
    let mut devices = BTreeMap::new();
    for d in list {
        let Some(a) = Agent::of(d.agent_handle) else { return HSA_STATUS_ERROR_INVALID_AGENT };
        let flags = match d.permissions {
            HSA_ACCESS_PERMISSION_NONE => zlocm_hip_sys::hipMemAccessFlagsProtNone,
            HSA_ACCESS_PERMISSION_RO => zlocm_hip_sys::hipMemAccessFlagsProtRead,
            HSA_ACCESS_PERMISSION_RW => zlocm_hip_sys::hipMemAccessFlagsProtReadWrite,
            // CUDA VMM cannot represent write-only access.
            HSA_ACCESS_PERMISSION_WO => return HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS,
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        };
        // The CPU reaches device memory only through copies here.
        let Some(dev) = a.device() else {
            if d.permissions == HSA_ACCESS_PERMISSION_NONE {
                continue;
            }
            return HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS;
        };
        devices.insert(dev, flags);
    }
    let reserved = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
    let Some((&base, reservation)) = reserved.range(..=start).next_back() else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    if end - base > reservation.size {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let mut addr = start;
    let mut mappings = Vec::new();
    // ROCr validates the entire range before assigning permissions. A range ending inside the last mapping
    // changes permissions for that mapping in full.
    while addr < end {
        let Some(mapping) = vmem.mapped.get(&addr) else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
        mappings.push((addr, mapping.size));
        addr += mapping.size;
    }
    apply_vmem_access(&mappings, devices)
}

/// Changes the given GPU permissions for complete mappings. The caller holds the VMEM lock for all the mappings.
fn apply_vmem_access(
    mappings: &[(usize, usize)],
    devices: BTreeMap<c_int, zlocm_hip_sys::hipMemAccessFlags>,
) -> hsa_status_t {
    let hd: Vec<_> = devices
        .into_iter()
        .map(|(id, flags)| zlocm_hip_sys::hipMemAccessDesc {
            location: zlocm_hip_sys::hipMemLocation { type_: zlocm_hip_sys::hipMemLocationTypeDevice, id },
            flags,
        })
        .collect();
    if hd.is_empty() {
        return HSA_STATUS_SUCCESS;
    }
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    for &(addr, size) in mappings {
        // SAFETY: a live complete mapping and the descriptors for its requested GPU locations.
        if unsafe { (h.hipMemSetAccess)(addr as *mut c_void, size, hd.as_ptr(), hd.len()) } != hipSuccess {
            return HSA_STATUS_ERROR;
        }
    }
    HSA_STATUS_SUCCESS
}

/// The VMM path of ROCr's agents_allow_access, which starts at the containing mapping and grants RW on
/// every contiguous mapping that follows it. None lets the caller use its regular allocation path.
fn vmem_allow_access(addr: usize, devices: &[c_int], cpu: bool) -> Option<hsa_status_t> {
    let reserved = RESERVED.lock().unwrap_or_else(|e| e.into_inner());
    reserved.range(..=addr).next_back().filter(|(start, range)| addr - **start < range.size)?;
    let vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let Some((mut start, _)) = vmem.mapping_at(addr) else { return Some(HSA_STATUS_ERROR_INVALID_ALLOCATION) };
    if cpu {
        return Some(HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS);
    }
    let mut mappings = Vec::new();
    while let Some(mapping) = vmem.mapped.get(&start) {
        mappings.push((start, mapping.size));
        start += mapping.size;
    }
    let permissions = devices.iter().map(|&d| (d, zlocm_hip_sys::hipMemAccessFlagsProtReadWrite)).collect();
    Some(apply_vmem_access(&mappings, permissions))
}

pub unsafe fn hsa_amd_vmem_get_access(
    va: *mut c_void,
    perms: *mut hsa_access_permission_t,
    agent_handle: hsa_agent_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(va, perms);
    // SAFETY: checked not null, matching ROCr's out value on an invalid mapping or agent.
    unsafe { *perms = HSA_ACCESS_PERMISSION_NONE };
    let vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let Some((start, _)) = vmem.mapping_at(va as usize) else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
    let a = agent!(agent_handle);
    let Some(dev) = a.device() else {
        return HSA_STATUS_SUCCESS;
    };
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    let loc = zlocm_hip_sys::hipMemLocation { type_: zlocm_hip_sys::hipMemLocationTypeDevice, id: dev };
    let mut f = 0u64;
    // SAFETY: the base of a live mapping under the VMEM lock and valid input and output pointers.
    if unsafe { (h.hipMemGetAccess)(&mut f, &loc, start as *mut c_void) } != hipSuccess {
        return HSA_STATUS_ERROR;
    }
    let access = match f as zlocm_hip_sys::hipMemAccessFlags {
        zlocm_hip_sys::hipMemAccessFlagsProtNone => HSA_ACCESS_PERMISSION_NONE,
        zlocm_hip_sys::hipMemAccessFlagsProtRead => HSA_ACCESS_PERMISSION_RO,
        zlocm_hip_sys::hipMemAccessFlagsProtReadWrite => HSA_ACCESS_PERMISSION_RW,
        _ => return HSA_STATUS_ERROR,
    };
    // SAFETY: checked not null.
    unsafe { *perms = access };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_vmem_export_shareable_handle(
    dmabuf_fd: *mut c_int,
    handle: hsa_amd_vmem_alloc_handle_t,
    flags: u64,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(dmabuf_fd);
    if flags != 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: checked not null. ROCr reports -1 when the handle cannot be exported.
    unsafe { *dmabuf_fd = -1 };
    let vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let Some(v) = vmem.handles.get(&handle.handle) else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
    let fd = match export_vmem_fd(v) {
        Ok(fd) => fd,
        Err(status) => return status,
    };
    // SAFETY: checked not null.
    unsafe { *dmabuf_fd = fd };
    HSA_STATUS_SUCCESS
}

fn export_vmem_fd(v: &VmemHandle) -> Result<c_int, hsa_status_t> {
    if v.pool.is_none() {
        return Err(HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS);
    }
    let h = hip::hip().map_err(|_| HSA_STATUS_ERROR)?;
    let mut fd: c_int = -1;
    // SAFETY: a valid out-pointer and the handle's allocation.
    if unsafe {
        (h.hipMemExportToShareableHandle)(
            (&raw mut fd).cast(),
            v.hip(),
            zlocm_hip_sys::hipMemHandleTypePosixFileDescriptor,
            0,
        )
    } != hipSuccess
    {
        return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
    }
    Ok(fd)
}

pub unsafe fn hsa_amd_vmem_import_shareable_handle(
    dmabuf_fd: c_int,
    handle: *mut hsa_amd_vmem_alloc_handle_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(handle);
    // SAFETY: the descriptor's value is passed as the handle, as for POSIX descriptors.
    unsafe {
        import_vmem(dmabuf_fd as isize as *mut c_void, zlocm_hip_sys::hipMemHandleTypePosixFileDescriptor, handle)
    }
}

unsafe fn import_vmem(
    external: *mut c_void,
    handle_type: zlocm_hip_sys::hipMemAllocationHandleType,
    handle: *mut hsa_amd_vmem_alloc_handle_t,
) -> hsa_status_t {
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    let mut hh: zlocm_hip_sys::hipMemGenericAllocationHandle_t = std::ptr::null_mut();
    // SAFETY: the caller supplies a handle of the given type and a writable output.
    if unsafe { (h.hipMemImportFromShareableHandle)(&mut hh, external, handle_type) } != hipSuccess {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let id = register_vmem(hh, None, MEMORY_TYPE_NONE, None);
    // SAFETY: checked not null.
    unsafe { (*handle).handle = id };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_vmem_retain_alloc_handle(
    memory_handle: *mut hsa_amd_vmem_alloc_handle_t,
    addr: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(memory_handle);
    let mut vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let Some(&VmemMapping { handle, .. }) = vmem.mapped.get(&(addr as usize)) else {
        return HSA_STATUS_ERROR_INVALID_ALLOCATION;
    };
    vmem.handles.get_mut(&handle).unwrap().references += 1;
    // SAFETY: checked not null.
    unsafe { (*memory_handle).handle = handle };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_vmem_get_alloc_properties_from_handle(
    memory_handle: hsa_amd_vmem_alloc_handle_t,
    pool: *mut hsa_amd_memory_pool_t,
    ty: *mut hsa_amd_memory_type_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(pool, ty);
    let vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let Some(v) = vmem.handles.get(&memory_handle.handle) else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
    // SAFETY: checked not null.
    unsafe {
        (*pool).handle = v.pool.map_or(0, Pool::handle);
        *ty = v.ty;
    }
    HSA_STATUS_SUCCESS
}

pub(crate) fn export_fabric(handle: hsa_amd_vmem_alloc_handle_t) -> Result<[u8; 16], hsa_status_t> {
    use std::os::fd::{FromRawFd, OwnedFd};
    let mut vmem = VMEM.lock().unwrap_or_else(|e| e.into_inner());
    let v = vmem.handles.get_mut(&handle.handle).ok_or(HSA_STATUS_ERROR_INVALID_ALLOCATION)?;
    if v.pool.is_none() {
        return Err(HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS);
    }
    if let Some(export) = &v.export {
        return Ok(export.token);
    }
    let export = match v.native_fabric {
        Some(directory) => {
            let h = hip::hip().map_err(|_| HSA_STATUS_ERROR)?;
            let mut native: crate::fabric::NativeHandle = [0; 64];
            // SAFETY: the allocation lives under the registry lock, and the buffer holds 64 writable bytes.
            let status = unsafe {
                (h.hipMemExportToShareableHandle)(
                    native.as_mut_ptr().cast(),
                    v.hip(),
                    crate::fabric::FABRIC_HANDLE_TYPE,
                    0,
                )
            };
            if status != hipSuccess {
                return Err(HSA_STATUS_ERROR_INVALID_ALLOCATION);
            }
            crate::fabric::Export::native(directory, &native)
        }
        None => {
            let fd = export_vmem_fd(v)?;
            // SAFETY: HIP exported a new descriptor and transferred ownership.
            crate::fabric::Export::new(unsafe { OwnedFd::from_raw_fd(fd) })
        }
    }
    .map_err(|_| HSA_STATUS_ERROR_OUT_OF_RESOURCES)?;
    let token = export.token;
    v.export = Some(export);
    Ok(token)
}

pub(crate) unsafe fn import_fabric(token: [u8; 16], output: *mut hsa_amd_vmem_alloc_handle_t) -> hsa_status_t {
    use std::os::fd::AsRawFd;
    match crate::fabric::native_directory() {
        Ok(Some(directory)) => {
            let Ok(mut native) = crate::fabric::import_native(directory, token) else {
                return HSA_STATUS_ERROR_INVALID_ALLOCATION;
            };
            // SAFETY: the native buffer lives through the import, and the caller checked the output.
            unsafe { import_vmem(native.as_mut_ptr().cast(), crate::fabric::FABRIC_HANDLE_TYPE, output) }
        }
        Ok(None) => {
            let Ok(fd) = crate::fabric::import(token) else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
            // SAFETY: the received descriptor lives through the import, and the caller checked the output.
            unsafe { hsa_amd_vmem_import_shareable_handle(fd.as_raw_fd(), output) }
        }
        Err(()) => HSA_STATUS_ERROR_INVALID_ARGUMENT,
    }
}

const MEMORY_TYPE_NONE: hsa_amd_memory_type_t = MEMORY_TYPE_NONE_;
const MEMORY_TYPE_NONE_: hsa_amd_memory_type_t = 0;

// dma-buf, graphics interop, AMD infinity storage.

pub(crate) fn dmabuf_supported(device: c_int) -> bool {
    let Ok(d) = zlocm_cuda::driver() else { return false };
    let mut supported = 0;
    // SAFETY: `device` belongs to the current topology and CUDA writes one integer.
    (unsafe { (d.cuDeviceGetAttribute)(&mut supported, zlocm_cuda::attr::DMA_BUF_SUPPORTED, device) } == 0)
        && supported != 0
}

pub unsafe fn hsa_amd_portable_export_dmabuf_v2(
    ptr: *const c_void,
    size: usize,
    dmabuf: *mut c_int,
    offset: *mut u64,
    flags: u64,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(ptr, dmabuf, offset);
    if size == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // Serialize export against freeing the allocation, as ROCr does.
    let map = MAP.lock().unwrap_or_else(|e| e.into_inner());
    let Some((base, a)) = allocation_at(&map, ptr as usize) else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
    let start = ptr as usize - base;
    let Some(p) = a.pool.filter(|_| size <= a.size.saturating_sub(start)) else {
        return HSA_STATUS_ERROR_INVALID_ALLOCATION;
    };
    let Some(device) = p.owner.device() else { return HSA_STATUS_ERROR_INVALID_AGENT };
    if !dmabuf_supported(device) {
        return HSA_STATUS_ERROR;
    }
    let Ok(d) = zlocm_cuda::driver() else { return HSA_STATUS_ERROR };
    // CUDA takes whole host pages. ROCr returns an offset into the allocation's dma-buf.
    let Some(export_size) = a.size.checked_next_multiple_of(host_page()) else { return HSA_STATUS_ERROR };
    let mut context = std::ptr::null_mut::<c_void>();
    const POINTER_CONTEXT: c_int = 1;
    // SAFETY: the allocation is live under `map`. CUDA writes its owning context.
    if unsafe { (d.cuPointerGetAttribute)((&raw mut context).cast(), POINTER_CONTEXT, base as u64) } != 0
        || context.is_null()
        || unsafe { (d.cuCtxPushCurrent_v2)(context) } != 0
    {
        return HSA_STATUS_ERROR;
    }
    let mut fd: c_int = -1;
    // Both APIs use bit zero for the PCIe mapping request. ROCr ignores other bits.
    let flags = flags & u64::from(HSA_AMD_DMABUF_MAPPING_TYPE_PCIE);
    // SAFETY: CUDA owns the allocation in the current context and writes one descriptor.
    let status = unsafe {
        (d.cuMemGetHandleForAddressRange)(
            (&raw mut fd).cast(),
            base as u64,
            export_size,
            zlocm_hip_sys::hipMemRangeHandleTypeDmaBufFd as c_int,
            flags,
        )
    };
    // SAFETY: this call pushed one context on this thread.
    unsafe { (d.cuCtxPopCurrent_v2)(&mut context) };
    drop(map);
    if status == 0 {
        // SAFETY: the outputs are nonnull and the caller owns the exported descriptor.
        unsafe {
            dmabuf.write(fd);
            offset.write(start as u64);
        }
        HSA_STATUS_SUCCESS
    } else if status == zlocm_hip_sys::hipErrorNotSupported as c_int && flags != 0 {
        HSA_STATUS_ERROR_NOT_SUPPORTED
    } else {
        HSA_STATUS_ERROR
    }
}

pub unsafe fn hsa_amd_portable_export_dmabuf(
    ptr: *const c_void,
    size: usize,
    dmabuf: *mut c_int,
    offset: *mut u64,
) -> hsa_status_t {
    // SAFETY: the caller's arguments.
    unsafe { hsa_amd_portable_export_dmabuf_v2(ptr, size, dmabuf, offset, 0) }
}

pub fn hsa_amd_portable_close_dmabuf(dmabuf: c_int) -> hsa_status_t {
    // SAFETY: closing the program's descriptor, as ROCr does.
    if unsafe { libc::close(dmabuf) } == 0 { HSA_STATUS_SUCCESS } else { HSA_STATUS_ERROR_RESOURCE_FREE }
}

pub unsafe fn hsa_amd_interop_map_buffer(
    num_agents: u32,
    agents: *mut hsa_agent_t,
    interop_handle: hsa_handle_t,
    flags: u32,
    size: *mut usize,
    ptr: *mut *mut c_void,
    metadata_size: *mut usize,
    metadata: *mut *const c_void,
) -> hsa_status_t {
    let _ = (interop_handle, flags, metadata_size, metadata);
    is_open!();
    bad_ptr!(agents, size, ptr);
    if num_agents == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // There is no amdgpu graphics driver to own the buffer: KFD rejects the handle.
    HSA_STATUS_ERROR_INVALID_ARGUMENT
}

pub fn hsa_amd_interop_unmap_buffer(ptr: *mut c_void) -> hsa_status_t {
    is_open!();
    if ptr.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    HSA_STATUS_ERROR_INVALID_ARGUMENT
}

pub fn hsa_amd_agent_set_async_scratch_limit(agent: hsa_agent_t, threshold: usize) -> hsa_status_t {
    let _ = threshold;
    is_open!();
    let a = agent!(agent);
    if a.kind == Kind::Cpu {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    // Scratch is CUDA's local memory, which the driver sizes itself.
    HSA_STATUS_SUCCESS
}

/// `hipCpuDeviceId`: the host as a location for advice and prefetches.
const HIP_CPU_DEVICE: c_int = -1;
