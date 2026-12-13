//! Signals: an `amd_signal_t` in page-locked host memory (the handle is its address, as ROCr's is), so kernels can
//! read and write its value too; waits as ROCr's `Signal::WaitMultiple` (conditions, timeouts in system clock
//! ticks), sleeping between polls when the wait state allows; signal groups; asynchronous handlers run by one
//! thread as ROCr's async events thread runs them; IPC signals in shared memory.

use crate::hip;
use crate::runtime::{bad_ptr, is_open};
use std::ffi::c_void;
use std::sync::atomic::{AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use zlocm_hsa_sys::*;

const MAGIC: u64 = 0x7a6c_6f63_6d53_6967;
const BLOCKS_PER_SLAB: usize = 64;

/// A signal: the `amd_signal_t` programs and kernels see, then zlocm's own fields.
#[repr(C, align(64))]
pub struct Block {
    pub amd: amd_signal_t,
    magic: AtomicU64,
    /// The IPC name (`/zlocm-hsa-<pid>-<n>`) of a signal in shared memory, 0 for others.
    ipc: u64,
    _pad: [u64; 6],
}

impl Block {
    pub fn value(&self) -> &AtomicI64 {
        // SAFETY: the value field of the union, an aligned i64 that lives as long as the block.
        unsafe { AtomicI64::from_ptr((&raw const self.amd.__bindgen_anon_1.value).cast_mut()) }
    }

    pub fn handle(&self) -> hsa_signal_t {
        hsa_signal_t { handle: self as *const Block as u64 }
    }

    /// Stores the start and end of the work it completes, in system clock ticks.
    pub fn set_times(&self, start: u64, end: u64) {
        let p = self as *const Block as *mut Block;
        // SAFETY: plain stores to the block's timestamp fields, read only after the signal is completed.
        unsafe {
            (*p).amd.start_ts = start;
            (*p).amd.end_ts = end;
        }
    }

    pub fn times(&self) -> (u64, u64) {
        (self.amd.start_ts, self.amd.end_ts)
    }
}

/// The signal of a handle, if it is one (a live signal's block carries `MAGIC`).
pub fn of(signal: hsa_signal_t) -> Option<&'static Block> {
    if signal.handle == 0 || !signal.handle.is_multiple_of(64) {
        return None;
    }
    // SAFETY: the handle of a signal is the address of its block; ROCr dereferences any handle it is given too.
    let b = unsafe { &*(signal.handle as *const Block) };
    (b.magic.load(Ordering::Acquire) == MAGIC).then_some(b)
}

/// Free blocks, and the slabs of page-locked memory they come from.
static FREE: Mutex<Vec<usize>> = Mutex::new(Vec::new());

fn allocate() -> &'static Block {
    let mut free = FREE.lock().unwrap_or_else(|e| e.into_inner());
    if free.is_empty() {
        let bytes = BLOCKS_PER_SLAB * size_of::<Block>();
        let mut p: *mut c_void = std::ptr::null_mut();
        let pinned = hip::hip()
            // SAFETY: a valid out-pointer; HIP's host allocations are page-locked, mapped and portable.
            .map(|h| unsafe { (h.hipHostMalloc)(&mut p, bytes, 0) } == zlocm_hip_sys::hipSuccess)
            .unwrap_or(false);
        if !pinned {
            let layout = std::alloc::Layout::from_size_align(bytes, 4096).expect("a valid layout");
            // SAFETY: a non-zero size.
            p = unsafe { std::alloc::alloc_zeroed(layout) }.cast();
            assert!(!p.is_null(), "out of memory");
        }
        for i in (0..BLOCKS_PER_SLAB).rev() {
            free.push(p as usize + i * size_of::<Block>());
        }
    }
    let b = free.pop().expect("a free block") as *mut Block;
    // SAFETY: a free block of a slab, which lives for the process.
    unsafe {
        b.write_bytes(0, 1);
        &*b
    }
}

/// A new signal of `kind` with `initial` as its value.
pub fn create(initial: i64, kind: i64) -> &'static Block {
    let b = allocate();
    let p = b as *const Block as *mut Block;
    // SAFETY: a block nothing else refers to yet.
    unsafe {
        (*p).amd.kind = kind;
        (*p).amd.__bindgen_anon_1.value = initial;
    }
    b.magic.store(MAGIC, Ordering::Release);
    b
}

fn destroy(b: &'static Block) {
    b.magic.store(0, Ordering::Release);
    if b.ipc != 0 {
        // A shared memory signal stays mapped: another process may still use it.
        return;
    }
    FREE.lock().unwrap_or_else(|e| e.into_inner()).push(b as *const Block as usize);
}

/// Waiters sleep on this between polls; a change of any signal through the API wakes them.
static WAKE: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());
static WAITERS: AtomicUsize = AtomicUsize::new(0);

/// Wakes every waiter: a signal (or a queue's write index) changed.
pub fn notify() {
    if WAITERS.load(Ordering::Acquire) > 0 {
        let mut g = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
        *g = g.wrapping_add(1);
        WAKE.1.notify_all();
    }
}

/// Sleeps until `notify` or `timeout`, whichever is first.
pub fn sleep(timeout: Duration) {
    WAITERS.fetch_add(1, Ordering::AcqRel);
    let g = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
    let start = *g;
    let _ = WAKE.1.wait_timeout_while(g, timeout, |g| *g == start);
    WAITERS.fetch_sub(1, Ordering::AcqRel);
}

/// Polls `ready` until it returns `Some` or `timeout` passes (`None`); with `active`, without sleeping. Sleeps
/// grow from 20 µs to 1 ms between polls, since a kernel's writes wake nobody.
pub fn poll<T>(timeout: Option<Duration>, active: bool, mut ready: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    // ROCr polls without sleeping for the first 200 µs.
    let spin = Duration::from_micros(200);
    let mut nap = Duration::from_micros(20);
    loop {
        if let Some(v) = ready() {
            return Some(v);
        }
        let elapsed = start.elapsed();
        if timeout.is_some_and(|t| elapsed > t) {
            return None;
        }
        if active || elapsed < spin {
            std::hint::spin_loop();
            std::thread::yield_now();
            continue;
        }
        let left = timeout.map(|t| t.saturating_sub(elapsed)).unwrap_or(nap);
        sleep(nap.min(left));
        nap = (nap * 2).min(Duration::from_millis(1));
    }
}

/// Whether `value` meets a condition; `None` for an invalid condition.
pub fn met(condition: hsa_signal_condition_t, value: i64, compare: i64) -> Option<bool> {
    Some(match condition {
        HSA_SIGNAL_CONDITION_EQ => value == compare,
        HSA_SIGNAL_CONDITION_NE => value != compare,
        HSA_SIGNAL_CONDITION_LT => value < compare,
        HSA_SIGNAL_CONDITION_GTE => value >= compare,
        _ => return None,
    })
}

/// A timeout hint in system clock ticks as a duration; `None` for none (`u64::MAX`).
fn timeout(ticks: u64) -> Option<Duration> {
    if ticks == u64::MAX {
        return None;
    }
    let freq = crate::system::system_clock_frequency().max(1);
    Some(Duration::from_secs_f64(ticks as f64 / freq as f64))
}

/// `Signal::WaitMultiple`: the index of the signal that meets its condition first (with `all`, 0 once all have),
/// or `u32::MAX` on timeout or an invalid signal or condition; `values` gets the satisfying values.
fn wait_multiple(
    signals: &[hsa_signal_t],
    conds: &[hsa_signal_condition_t],
    compare: &[i64],
    timeout_ticks: u64,
    state: hsa_wait_state_t,
    values: &mut [i64],
    all: bool,
) -> u32 {
    let mut unmet: Vec<usize> = (0..signals.len()).collect();
    poll(timeout(timeout_ticks), state == HSA_WAIT_STATE_ACTIVE, || {
        let mut k = 0;
        while k < unmet.len() {
            let i = unmet[k];
            let Some(b) = of(signals[i]) else { return Some(u32::MAX) };
            let v = b.value().load(Ordering::Relaxed);
            match met(conds[i], v, compare[i]) {
                None => return Some(u32::MAX),
                Some(true) => {
                    values[i] = v;
                    unmet.remove(k);
                    if !all {
                        return Some(i as u32);
                    }
                    if unmet.is_empty() {
                        return Some(0);
                    }
                }
                Some(false) => k += 1,
            }
        }
        None
    })
    .unwrap_or(u32::MAX)
}

/// Waits on one signal: its value when the condition is met or the timeout passes.
pub fn wait(b: &'static Block, condition: hsa_signal_condition_t, compare: i64, ticks: u64, state: u32) -> i64 {
    let r = poll(timeout(ticks), state == HSA_WAIT_STATE_ACTIVE, || {
        let v = b.value().load(Ordering::Acquire);
        met(condition, v, compare).unwrap_or(true).then_some(v)
    });
    r.unwrap_or_else(|| b.value().load(Ordering::Acquire))
}

pub unsafe fn hsa_signal_create(
    initial_value: hsa_signal_value_t,
    num_consumers: u32,
    consumers: *const hsa_agent_t,
    signal: *mut hsa_signal_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(signal);
    if num_consumers != 0 {
        bad_ptr!(consumers);
        // SAFETY: the caller's array of `num_consumers` agents.
        let c = unsafe { std::slice::from_raw_parts(consumers, num_consumers as usize) };
        let mut handles: Vec<u64> = c.iter().map(|a| a.handle).collect();
        handles.sort_unstable();
        handles.dedup();
        if handles.len() != c.len() {
            return HSA_STATUS_ERROR_INVALID_ARGUMENT;
        }
    }
    // SAFETY: checked not null.
    unsafe { *signal = create(initial_value, AMD_SIGNAL_KIND_USER as i64).handle() };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_amd_signal_create(
    initial_value: hsa_signal_value_t,
    num_consumers: u32,
    consumers: *const hsa_agent_t,
    attributes: u64,
    signal: *mut hsa_signal_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(signal);
    if attributes & HSA_AMD_SIGNAL_IPC as u64 != 0 {
        return match crate::memory::signal_create(initial_value) {
            Ok(b) => {
                // SAFETY: checked not null.
                unsafe { *signal = b.handle() };
                HSA_STATUS_SUCCESS
            }
            Err(e) => e,
        };
    }
    // SAFETY: the caller's arguments.
    unsafe { hsa_signal_create(initial_value, num_consumers, consumers, signal) }
}

/// A shared memory block made a signal (`ipc`: its name's number).
pub fn adopt(p: *mut Block, initial: Option<i64>, ipc: u64) -> &'static Block {
    // SAFETY: a block of shared memory mapped for the life of the process.
    unsafe {
        if let Some(v) = initial {
            p.write_bytes(0, 1);
            (*p).amd.kind = AMD_SIGNAL_KIND_USER as i64;
            (*p).amd.__bindgen_anon_1.value = v;
        }
        (*p).ipc = ipc;
        (*p).magic.store(MAGIC, Ordering::Release);
        &*p
    }
}

/// The IPC name number of a signal, 0 for one not in shared memory.
pub fn ipc_of(b: &Block) -> u64 {
    b.ipc
}

pub fn hsa_signal_destroy(signal: hsa_signal_t) -> hsa_status_t {
    is_open!();
    retire(signal)
}

/// Retires a runtime-owned signal, including during final runtime shutdown.
pub(crate) fn retire(signal: hsa_signal_t) -> hsa_status_t {
    match of(signal) {
        Some(b) => {
            destroy(b);
            HSA_STATUS_SUCCESS
        }
        None => HSA_STATUS_ERROR_INVALID_SIGNAL,
    }
}

pub unsafe fn hsa_amd_signal_value_pointer(
    signal: hsa_signal_t,
    value_ptr: *mut *mut hsa_signal_value_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value_ptr);
    let Some(b) = of(signal) else { return HSA_STATUS_ERROR_INVALID_SIGNAL };
    // SAFETY: checked not null.
    unsafe { *value_ptr = b.value().as_ptr() };
    HSA_STATUS_SUCCESS
}

/// Applies `f` to the signal's value and wakes waiters.
pub fn modify(signal: hsa_signal_t, f: impl FnOnce(&AtomicI64) -> i64) -> i64 {
    match of(signal) {
        Some(b) => {
            let r = f(b.value());
            notify();
            r
        }
        None => 0,
    }
}

pub fn load(signal: hsa_signal_t) -> i64 {
    of(signal).map(|b| b.value().load(Ordering::SeqCst)).unwrap_or(0)
}

pub fn store(signal: hsa_signal_t, value: i64) {
    if let Some(b) = of(signal) {
        b.value().store(value, Ordering::SeqCst);
        notify();
    }
}

pub fn silent_store(signal: hsa_signal_t, value: i64) {
    if let Some(b) = of(signal) {
        b.value().store(value, Ordering::SeqCst);
    }
}

pub fn hsa_signal_wait_scacquire(
    signal: hsa_signal_t,
    condition: hsa_signal_condition_t,
    compare_value: hsa_signal_value_t,
    timeout_hint: u64,
    wait_state_hint: hsa_wait_state_t,
) -> hsa_signal_value_t {
    match of(signal) {
        Some(b) => wait(b, condition, compare_value, timeout_hint, wait_state_hint),
        None => 0,
    }
}

pub fn hsa_signal_wait_relaxed(
    signal: hsa_signal_t,
    condition: hsa_signal_condition_t,
    compare_value: hsa_signal_value_t,
    timeout_hint: u64,
    wait_state_hint: hsa_wait_state_t,
) -> hsa_signal_value_t {
    hsa_signal_wait_scacquire(signal, condition, compare_value, timeout_hint, wait_state_hint)
}

pub fn hsa_signal_wait_acquire(
    signal: hsa_signal_t,
    condition: hsa_signal_condition_t,
    compare_value: hsa_signal_value_t,
    timeout_hint: u64,
    wait_state_hint: hsa_wait_state_t,
) -> hsa_signal_value_t {
    hsa_signal_wait_scacquire(signal, condition, compare_value, timeout_hint, wait_state_hint)
}

/// A signal group: its signals.
pub struct Group(Vec<hsa_signal_t>);

static GROUPS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

fn group_of(g: hsa_signal_group_t) -> Option<&'static Group> {
    let groups = GROUPS.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: a live group's handle is the address of its leaked `Group`.
    groups.contains(&(g.handle as usize)).then(|| unsafe { &*(g.handle as *const Group) })
}

pub unsafe fn hsa_signal_group_create(
    num_signals: u32,
    signals: *const hsa_signal_t,
    num_consumers: u32,
    consumers: *const hsa_agent_t,
    signal_group: *mut hsa_signal_group_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(signal_group);
    if num_signals == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    bad_ptr!(signals);
    if num_consumers != 0 {
        bad_ptr!(consumers);
    }
    // SAFETY: the caller's array of `num_signals` signals.
    let s = unsafe { std::slice::from_raw_parts(signals, num_signals as usize) };
    if s.iter().any(|&x| of(x).is_none()) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let g = Box::into_raw(Box::new(Group(s.to_vec())));
    GROUPS.lock().unwrap_or_else(|e| e.into_inner()).push(g as usize);
    // SAFETY: checked not null.
    unsafe { (*signal_group).handle = g as u64 };
    HSA_STATUS_SUCCESS
}

pub fn hsa_signal_group_destroy(signal_group: hsa_signal_group_t) -> hsa_status_t {
    is_open!();
    let mut groups = GROUPS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(i) = groups.iter().position(|&g| g as u64 == signal_group.handle) else {
        return HSA_STATUS_ERROR_INVALID_SIGNAL_GROUP;
    };
    groups.remove(i);
    // SAFETY: the group's own box, no longer listed.
    drop(unsafe { Box::from_raw(signal_group.handle as *mut Group) });
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_signal_group_wait_any_scacquire(
    signal_group: hsa_signal_group_t,
    conditions: *const hsa_signal_condition_t,
    compare_values: *const hsa_signal_value_t,
    wait_state_hint: hsa_wait_state_t,
    signal: *mut hsa_signal_t,
    value: *mut hsa_signal_value_t,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(conditions, compare_values, signal, value);
    let Some(g) = group_of(signal_group) else { return HSA_STATUS_ERROR_INVALID_SIGNAL_GROUP };
    let n = g.0.len();
    // SAFETY: the caller's arrays of one entry per signal of the group.
    let (conds, cmp) =
        unsafe { (std::slice::from_raw_parts(conditions, n), std::slice::from_raw_parts(compare_values, n)) };
    let mut values = vec![0; n];
    let i = wait_multiple(&g.0, conds, cmp, u64::MAX, wait_state_hint, &mut values, false);
    if i == u32::MAX {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: checked not null.
    unsafe {
        *signal = g.0[i as usize];
        *value = values[i as usize];
    }
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_signal_group_wait_any_relaxed(
    signal_group: hsa_signal_group_t,
    conditions: *const hsa_signal_condition_t,
    compare_values: *const hsa_signal_value_t,
    wait_state_hint: hsa_wait_state_t,
    signal: *mut hsa_signal_t,
    value: *mut hsa_signal_value_t,
) -> hsa_status_t {
    // SAFETY: the caller's arguments.
    unsafe {
        hsa_signal_group_wait_any_scacquire(signal_group, conditions, compare_values, wait_state_hint, signal, value)
    }
}

/// The valid signals of an array (null and invalid ones are skipped, as ROCr skips them) and their indexes.
unsafe fn valid(count: u32, signals: *mut hsa_signal_t) -> (Vec<hsa_signal_t>, Vec<usize>) {
    if signals.is_null() {
        return (Vec::new(), Vec::new());
    }
    // SAFETY: the caller's array of `count` signals.
    let s = unsafe { std::slice::from_raw_parts(signals, count as usize) };
    s.iter().enumerate().filter(|(_, x)| of(**x).is_some()).map(|(i, x)| (*x, i)).unzip()
}

pub unsafe fn hsa_amd_signal_wait_all(
    signal_count: u32,
    signals: *mut hsa_signal_t,
    conds: *mut hsa_signal_condition_t,
    values: *mut hsa_signal_value_t,
    timeout_hint: u64,
    wait_hint: hsa_wait_state_t,
    satisfying_values: *mut hsa_signal_value_t,
) -> u32 {
    if !crate::runtime::initialized() {
        return u32::MAX;
    }
    // SAFETY: the caller's arrays of `signal_count` entries.
    let (sigs, ids) = unsafe { valid(signal_count, signals) };
    let mut out = vec![0; signal_count as usize];
    let r = if sigs.is_empty() {
        0
    } else {
        // SAFETY: as above.
        let (c, v) = unsafe {
            (
                std::slice::from_raw_parts(conds, signal_count as usize),
                std::slice::from_raw_parts(values, signal_count as usize),
            )
        };
        let c: Vec<u32> = ids.iter().map(|&i| c[i]).collect();
        let v: Vec<i64> = ids.iter().map(|&i| v[i]).collect();
        let mut got = vec![0; sigs.len()];
        let r = wait_multiple(&sigs, &c, &v, timeout_hint, wait_hint, &mut got, true);
        for (k, &i) in ids.iter().enumerate() {
            out[i] = got[k];
        }
        r
    };
    if !satisfying_values.is_null() {
        // SAFETY: the caller's array of `signal_count` values.
        unsafe { std::ptr::copy_nonoverlapping(out.as_ptr(), satisfying_values, out.len()) };
    }
    r
}

pub unsafe fn hsa_amd_signal_wait_any(
    signal_count: u32,
    signals: *mut hsa_signal_t,
    conds: *mut hsa_signal_condition_t,
    values: *mut hsa_signal_value_t,
    timeout_hint: u64,
    wait_hint: hsa_wait_state_t,
    satisfying_value: *mut hsa_signal_value_t,
) -> u32 {
    if !crate::runtime::initialized() {
        return u32::MAX;
    }
    // SAFETY: the caller's arrays of `signal_count` entries.
    let (sigs, ids) = unsafe { valid(signal_count, signals) };
    if sigs.is_empty() {
        return u32::MAX;
    }
    // SAFETY: as above.
    let (c, v) = unsafe {
        (
            std::slice::from_raw_parts(conds, signal_count as usize),
            std::slice::from_raw_parts(values, signal_count as usize),
        )
    };
    let c: Vec<u32> = ids.iter().map(|&i| c[i]).collect();
    let v: Vec<i64> = ids.iter().map(|&i| v[i]).collect();
    let mut got = vec![0; sigs.len()];
    let r = wait_multiple(&sigs, &c, &v, timeout_hint, wait_hint, &mut got, false);
    if r == u32::MAX {
        return r;
    }
    if !satisfying_value.is_null() {
        // SAFETY: checked not null.
        unsafe { *satisfying_value = got[r as usize] };
    }
    ids[r as usize] as u32
}

/// An asynchronous handler: its signal, condition, value to compare with, handler and argument.
struct Handler {
    signal: hsa_signal_t,
    cond: hsa_signal_condition_t,
    compare: i64,
    handler: unsafe extern "C" fn(i64, *mut c_void) -> bool,
    arg: usize,
}

static HANDLERS: Mutex<Vec<Handler>> = Mutex::new(Vec::new());

/// Starts the async events thread once: it runs each handler whose condition is met with the signal's value,
/// keeping it registered when it returns true.
fn async_thread() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        std::thread::Builder::new()
            .name("zlocm-hsa-async".into())
            .spawn(|| {
                loop {
                    let due: Vec<(Handler, i64)> = {
                        let mut h = HANDLERS.lock().unwrap_or_else(|e| e.into_inner());
                        let mut due = Vec::new();
                        let mut i = 0;
                        while i < h.len() {
                            match of(h[i].signal).map(|b| b.value().load(Ordering::Acquire)) {
                                // A destroyed signal's handler is dropped.
                                None => {
                                    h.remove(i);
                                }
                                Some(v) if met(h[i].cond, v, h[i].compare).unwrap_or(false) => {
                                    due.push((h.remove(i), v));
                                }
                                Some(_) => i += 1,
                            }
                        }
                        due
                    };
                    if due.is_empty() {
                        sleep(Duration::from_micros(200));
                        continue;
                    }
                    for (d, v) in due {
                        // SAFETY: the program's handler with its argument and the signal's value.
                        if unsafe { (d.handler)(v, d.arg as *mut c_void) } {
                            HANDLERS.lock().unwrap_or_else(|e| e.into_inner()).push(d);
                        }
                    }
                }
            })
            .expect("the async events thread starts");
    });
}

pub unsafe fn hsa_amd_signal_async_handler(
    signal: hsa_signal_t,
    cond: hsa_signal_condition_t,
    value: hsa_signal_value_t,
    handler: hsa_amd_signal_handler,
    arg: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(handler) = handler else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    if of(signal).is_none() {
        return HSA_STATUS_ERROR_INVALID_SIGNAL;
    }
    if met(cond, 0, 0).is_none() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    async_thread();
    HANDLERS.lock().unwrap_or_else(|e| e.into_inner()).push(Handler {
        signal,
        cond,
        compare: value,
        handler,
        arg: arg as usize,
    });
    notify();
    HSA_STATUS_SUCCESS
}

/// Jobs run on worker threads: asynchronous copies, fills, prefetches and functions. A job may block (on its
/// dependencies); a new worker starts whenever every worker is busy, so jobs never wait for each other.
type Job = Box<dyn FnOnce() + Send>;
static JOBS: (Mutex<Vec<Job>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());
static IDLE: AtomicUsize = AtomicUsize::new(0);

pub fn spawn(job: impl FnOnce() + Send + 'static) {
    let mut jobs = JOBS.0.lock().unwrap_or_else(|e| e.into_inner());
    jobs.push(Box::new(job));
    if IDLE.load(Ordering::Acquire) < jobs.len() {
        IDLE.fetch_add(1, Ordering::AcqRel);
        std::thread::Builder::new()
            .name("zlocm-hsa-worker".into())
            .spawn(|| {
                loop {
                    let job = {
                        let mut jobs = JOBS.0.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            if !jobs.is_empty() {
                                break jobs.remove(0);
                            }
                            jobs = JOBS.1.wait(jobs).unwrap_or_else(|e| e.into_inner());
                        }
                    };
                    IDLE.fetch_sub(1, Ordering::AcqRel);
                    job();
                    IDLE.fetch_add(1, Ordering::AcqRel);
                }
            })
            .expect("a worker thread starts");
    }
    JOBS.1.notify_one();
}

pub unsafe fn hsa_amd_async_function(
    callback: Option<unsafe extern "C" fn(arg: *mut c_void)>,
    arg: *mut c_void,
) -> hsa_status_t {
    is_open!();
    let Some(callback) = callback else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let arg = arg as usize;
    // SAFETY: the program's function with its argument.
    spawn(move || unsafe { callback(arg as *mut c_void) });
    HSA_STATUS_SUCCESS
}
