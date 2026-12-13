//! Graph memory nodes as CLR makes them (hip_graph_internal.hpp `GraphMemAllocNode` / `GraphMemFreeNode`,
//! hip_graph.cpp, `hip::Device`'s graph memory pool), not as CUDA's memory nodes: CUDA neither clones a graph with
//! memory nodes nor instantiates it twice, so such a graph could not run on a CU mask's partition.
//!
//! An allocation node reserves its virtual address when it is made (CLR's `ReserveAddress`, aligned to the
//! allocation granularity) and is a host node in the CUDA graph whose function is zlocm's (`alloc_executed`) and
//! whose argument is the allocation's record; a free node likewise (`free_executed`). A graph of them clones, nests
//! and copies as any graph. Device memory backs the address from a launch that runs the allocation node until the
//! free node has run (or the memory was freed outside the graph), taken from the device's graph pool, which keeps
//! freed memory for later allocations until `hipDeviceGraphMemTrim` (CLR's `TrimTo(0)`). CUDA calls cannot run in
//! stream order, so the memory is mapped when the launch is enqueued and given back on the host after the free node
//! ran; the nodes' functions do the pool's accounting in stream order, as CLR's commands do when they run (used
//! memory and its high watermark). Until memory backs it the address is mapped to one placeholder block per device,
//! so CUDA takes it for device memory when copies are made (a copy captured on an unmapped address is a host copy).

use super::ctx::{self, cu, tri};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use zlocm_cuda::{CUstream, Driver, MemAccessDesc, MemAllocationProp, MemLocation};
use zlocm_hip_sys::*;

/// An allocation of graph memory: its address range, device and node parameters, and its state.
pub(crate) struct Rec {
    va: u64,
    size: u64,
    device: c_int,
    granularity: u64,
    params: hipMemAllocNodeParams,
    /// Launches enqueued that ran (or will run) the allocation and whose free has not run.
    holds: AtomicI64,
    /// Allocated (its node ran) and not freed: counted as used memory.
    live: AtomicBool,
    /// Whether `hipGraphAddMemFreeNode` may still free it (CLR's `memAllocNodePtrs_`).
    freeable: AtomicBool,
}

// SAFETY: the parameters' pointers are only handed back to the caller; the state is atomic.
unsafe impl Send for Rec {}
unsafe impl Sync for Rec {}

impl Drop for Rec {
    fn drop(&mut self) {
        let Ok(d) = ctx::initialized() else { return };
        // SAFETY: the record's own range, mapped only to the placeholder now (backed records are kept), freed once.
        unsafe {
            unplace(d, self.va, self.size, self.granularity);
            (d.cuMemAddressFree)(self.va, self.size as usize);
        }
    }
}

/// A graph's (or execution's) memory node: the allocation, and whether the node frees it; `direct` for a node of
/// the graph itself, not of a graph it nests.
#[derive(Clone)]
struct Entry {
    rec: Arc<Rec>,
    free: bool,
    direct: bool,
}

struct ExecMem {
    entries: Vec<Entry>,
    auto_free: bool,
    launched: bool,
}

/// A device's graph pool: memory held (backing allocations or kept for them) and its high watermark, the blocks
/// kept, the placeholder and the allocation granularity.
#[derive(Default)]
struct Pool {
    reserved: u64,
    reserved_high: u64,
    kept: Vec<(u64, u64)>,
    placeholder: u64,
    granularity: u64,
}

#[derive(Default)]
struct State {
    graphs: HashMap<usize, Vec<Entry>>,
    /// Graphs instantiated once (CLR refuses a second instantiation of a graph with memory nodes).
    instantiated: HashSet<usize>,
    execs: HashMap<usize, ExecMem>,
    by_va: BTreeMap<u64, Weak<Rec>>,
    /// Allocations memory backs: the record and the block.
    backed: HashMap<u64, (Arc<Rec>, u64)>,
    pools: HashMap<c_int, Pool>,
    /// Records a child graph set on a node holds, kept for good (the node's graph is not known).
    kept: Vec<Arc<Rec>>,
    /// Executions instantiated with `hipGraphInstantiateFlagAutoFreeOnLaunch`, which CUDA is not given.
    auto_free: HashSet<usize>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);
/// Allocations whose free ran since the host last looked (pushed by `free_executed`).
static PENDING: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// Used memory and its high watermark by device, kept by the nodes' functions.
static USED: [AtomicU64; 64] = [const { AtomicU64::new(0) }; 64];
static USED_HIGH: [AtomicU64; 64] = [const { AtomicU64::new(0) }; 64];

fn used(device: c_int) -> (&'static AtomicU64, &'static AtomicU64) {
    let k = device.clamp(0, 63) as usize;
    (&USED[k], &USED_HIGH[k])
}

/// Takes one hold, if there is one.
fn release(holds: &AtomicI64) {
    let mut h = holds.load(Ordering::SeqCst);
    while h > 0 {
        match holds.compare_exchange(h, h - 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return,
            Err(now) => h = now,
        }
    }
}

/// The allocation node's function, run in stream order when the node runs: the memory is used.
unsafe extern "C" fn alloc_executed(rec: *mut c_void) {
    // SAFETY: a record kept alive by the graph or execution that runs the node.
    let rec = unsafe { &*(rec as *const Rec) };
    if !rec.live.swap(true, Ordering::SeqCst) {
        let (cur, high) = used(rec.device);
        let now = cur.fetch_add(rec.size, Ordering::SeqCst) + rec.size;
        high.fetch_max(now, Ordering::SeqCst);
    }
}

/// The free node's function (and a stream's free of graph memory): the memory goes back to the pool once the host
/// sees it. No CUDA call can run here.
unsafe extern "C" fn free_executed(rec: *mut c_void) {
    // SAFETY: as in `alloc_executed`.
    let rec = unsafe { &*(rec as *const Rec) };
    if rec.live.swap(false, Ordering::SeqCst) {
        used(rec.device).0.fetch_sub(rec.size, Ordering::SeqCst);
    }
    release(&rec.holds);
    PENDING.lock().unwrap().push(rec.va);
}

fn prop(device: c_int) -> MemAllocationProp {
    MemAllocationProp {
        kind: 1,
        requested_handle_types: 0,
        location: MemLocation { kind: 1, id: device },
        win32_handle_meta_data: std::ptr::null_mut(),
        compression_type: 0,
        gpu_direct_rdma_capable: 0,
        usage: 0,
        reserved: [0; 4],
    }
}

/// `device`'s pool, its granularity and placeholder made on first use.
fn pool<'a>(st: &'a mut State, d: &Driver, device: c_int) -> Result<&'a mut Pool, hipError_t> {
    let p = st.pools.entry(device).or_default();
    if p.granularity == 0 {
        let prop = prop(device);
        let mut g = 0usize;
        // SAFETY: plain queries and a block of the granularity's size.
        unsafe {
            ctx::check((d.cuMemGetAllocationGranularity)(&mut g, &prop, 0))?;
            let mut h = 0;
            ctx::check((d.cuMemCreate)(&mut h, g, &prop, 0))?;
            p.placeholder = h;
        }
        p.granularity = g as u64;
    }
    Ok(p)
}

/// Read-write access to `[va, va + size)` for `device`, and for the other devices that can have it (CLR's
/// `ReserveAddress` gives every device access).
unsafe fn access(d: &Driver, va: u64, size: u64, device: c_int) -> Result<(), hipError_t> {
    let desc = |id| MemAccessDesc { location: MemLocation { kind: 1, id }, flags: 3 };
    // SAFETY: a mapped range.
    unsafe {
        ctx::check((d.cuMemSetAccess)(va, size as usize, &desc(device), 1))?;
        for other in (0..ctx::device_count()).filter(|&o| o != device) {
            (d.cuMemSetAccess)(va, size as usize, &desc(other), 1);
        }
    }
    Ok(())
}

/// Maps the placeholder over `[va, va + size)`, a block at a time.
unsafe fn place(d: &Driver, p: &Pool, va: u64, size: u64, device: c_int) -> Result<(), hipError_t> {
    let mut at = va;
    while at < va + size {
        // SAFETY: a reserved range of whole blocks.
        unsafe {
            ctx::check((d.cuMemMap)(at, p.granularity as usize, 0, p.placeholder, 0))?;
            access(d, at, p.granularity, device)?;
        }
        at += p.granularity;
    }
    Ok(())
}

/// Unmaps the placeholder from `[va, va + size)`.
unsafe fn unplace(d: &Driver, va: u64, size: u64, granularity: u64) {
    if granularity == 0 {
        return;
    }
    let mut at = va;
    while at < va + size {
        // SAFETY: a block of the range, mapped to the placeholder.
        unsafe { (d.cuMemUnmap)(at, granularity as usize) };
        at += granularity;
    }
}

/// Reserves an allocation's address (CLR's `ReserveAddress`) and records it.
fn reserve(d: &Driver, mut params: hipMemAllocNodeParams, freeable: bool) -> Result<Arc<Rec>, hipError_t> {
    let device = params.poolProps.location.id;
    let mut st = STATE.lock().unwrap();
    let p = pool(&mut st, d, device)?;
    let size = (params.bytesize as u64).max(1).next_multiple_of(p.granularity);
    let mut va = 0;
    // SAFETY: a fresh range, mapped to the placeholder.
    unsafe {
        ctx::check((d.cuMemAddressReserve)(&mut va, size as usize, p.granularity as usize, 0, 0))?;
        if let Err(e) = place(d, p, va, size, device) {
            unplace(d, va, size, p.granularity);
            (d.cuMemAddressFree)(va, size as usize);
            return Err(e);
        }
    }
    params.dptr = va as *mut c_void;
    let rec = Arc::new(Rec {
        va,
        size,
        device,
        granularity: p.granularity,
        params,
        holds: AtomicI64::new(0),
        live: AtomicBool::new(false),
        freeable: AtomicBool::new(freeable),
    });
    st.by_va.retain(|_, w| w.strong_count() > 0);
    st.by_va.insert(va, Arc::downgrade(&rec));
    Ok(rec)
}

/// The record of the allocation containing `ptr` (or starting at it, with `exact`).
fn find(st: &State, ptr: u64, exact: bool) -> Option<Arc<Rec>> {
    let r = st.by_va.range(..=ptr).rev().find_map(|(_, w)| w.upgrade())?;
    (if exact { r.va == ptr } else { ptr < r.va + r.size }).then_some(r)
}

fn register(st: &mut State, graph: usize, entry: Entry) {
    st.graphs.entry(graph).or_default().push(entry);
}

/// Adds a host node with zlocm's function for `rec` to `graph`.
unsafe fn host_node(
    d: &Driver,
    node: *mut hipGraphNode_t,
    graph: hipGraph_t,
    deps: *const hipGraphNode_t,
    n: usize,
    f: unsafe extern "C" fn(*mut c_void),
    rec: &Arc<Rec>,
) -> Result<(), hipError_t> {
    let params: [*const c_void; 2] = [f as *const c_void, Arc::as_ptr(rec).cast()];
    // SAFETY: `CUDA_HOST_NODE_PARAMS`: the function and its argument.
    ctx::check(unsafe { (d.cuGraphAddHostNode)(node.cast(), graph.cast(), deps.cast(), n, params.as_ptr().cast()) })
}

/// `hipGraphAddMemAllocNode`, as CLR checks and makes it.
pub(crate) unsafe fn add_alloc_node(
    node: *mut hipGraphNode_t,
    graph: hipGraph_t,
    deps: *const hipGraphNode_t,
    n: usize,
    params: Option<&mut hipMemAllocNodeParams>,
) -> hipError_t {
    let Some(params) = params else { return hipErrorInvalidValue };
    if node.is_null() || graph.is_null() || (n > 0 && deps.is_null()) {
        return hipErrorInvalidValue;
    }
    if params.bytesize == 0
        || params.poolProps.allocType != hipMemAllocationTypePinned
        || params.poolProps.location.type_ != hipMemLocationTypeDevice
    {
        params.dptr = std::ptr::null_mut();
        return hipErrorInvalidValue;
    }
    if ctx::check_device(params.poolProps.location.id).is_err() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    params.dptr = std::ptr::null_mut();
    let rec = tri!(reserve(d, *params, true));
    // SAFETY: the caller's node array and graph.
    tri!(unsafe { host_node(d, node, graph, deps, n, alloc_executed, &rec) });
    params.dptr = rec.va as *mut c_void;
    register(&mut STATE.lock().unwrap(), graph as usize, Entry { rec, free: false, direct: true });
    hipSuccess
}

/// `hipGraphAddMemFreeNode` (`drv`: `hipDrvGraphAddMemFreeNode`), as CLR checks it: the address of an allocation
/// node not freed by a node yet (any graph memory for the driver form).
pub(crate) unsafe fn add_free_node(
    node: *mut hipGraphNode_t,
    graph: hipGraph_t,
    deps: *const hipGraphNode_t,
    n: usize,
    ptr: *mut c_void,
    drv: bool,
) -> hipError_t {
    if node.is_null() || graph.is_null() || (n > 0 && deps.is_null()) || (!deps.is_null() && n == 0) || ptr.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let rec = {
        let st = STATE.lock().unwrap();
        let Some(rec) = find(&st, ptr as u64, !drv) else { return hipErrorInvalidValue };
        if !drv && !rec.freeable.swap(false, Ordering::SeqCst) {
            return hipErrorInvalidValue;
        }
        rec
    };
    // SAFETY: as in `add_alloc_node`.
    tri!(unsafe { host_node(d, node, graph, deps, n, free_executed, &rec) });
    register(&mut STATE.lock().unwrap(), graph as usize, Entry { rec, free: true, direct: true });
    hipSuccess
}

/// What a memory node of zlocm's is: an allocation (true) or a free, and its record.
pub(crate) fn marker(d: &Driver, node: hipGraphNode_t) -> Option<(bool, *const Rec)> {
    let mut kind = -1;
    let mut params: [*mut c_void; 2] = [std::ptr::null_mut(); 2];
    // SAFETY: queries of the caller's node into buffers of their types.
    unsafe {
        if node.is_null() || (d.cuGraphNodeGetType)(node.cast(), &mut kind) != 0 || kind != 3 {
            return None;
        }
        if (d.cuGraphHostNodeGetParams)(node.cast(), params.as_mut_ptr().cast()) != 0 {
            return None;
        }
    }
    let f = params[0] as usize;
    let rec = params[1] as *const Rec;
    if f == alloc_executed as *const () as usize {
        Some((true, rec))
    } else if f == free_executed as *const () as usize {
        Some((false, rec))
    } else {
        None
    }
}

/// `hipGraphMemAllocNodeGetParams`: CLR's node parameters, its address set.
pub(crate) fn alloc_params(d: &Driver, node: hipGraphNode_t, out: *mut hipMemAllocNodeParams) -> hipError_t {
    if out.is_null() {
        return hipErrorInvalidValue;
    }
    if let Some((true, rec)) = marker(d, node) {
        // SAFETY: the memory node keeps the record alive and the caller supplies the output buffer.
        unsafe { out.write((*rec).params) };
        return hipSuccess;
    }
    let mut kind = 0;
    // SAFETY: CUDA writes the type of the supplied graph node.
    cu!((d.cuGraphNodeGetType)(node.cast(), &mut kind));
    if kind as hipGraphNodeType != hipGraphNodeTypeMemAlloc {
        return hipErrorInvalidValue;
    }
    // SAFETY: every field accepts zero before CUDA fills the descriptor.
    let mut native: zlocm_cuda::MemAllocNodeParams = unsafe { std::mem::zeroed() };
    cu!((d.cuGraphMemAllocNodeGetParams)(node.cast(), &mut native));
    let params = hipMemAllocNodeParams {
        poolProps: hipMemPoolProps {
            allocType: native.pool.alloc_type as hipMemAllocationType,
            handleTypes: native.pool.handle_types as hipMemAllocationHandleType,
            location: hipMemLocation {
                type_: native.pool.location.kind as hipMemLocationType,
                id: native.pool.location.id,
            },
            win32SecurityAttributes: native.pool.win32_security_attributes,
            maxSize: native.pool.max_size,
            ..Default::default()
        },
        accessDescs: native.access.cast(),
        accessDescCount: native.access_count,
        bytesize: native.bytes,
        dptr: native.address as *mut c_void,
    };
    // SAFETY: the caller supplies the output buffer.
    unsafe { out.write(params) };
    hipSuccess
}

/// `hipGraphMemFreeNodeGetParams`: the address freed, written where `out` points.
pub(crate) fn free_params(d: &Driver, node: hipGraphNode_t, out: *mut c_void) -> hipError_t {
    if out.is_null() {
        return hipErrorInvalidValue;
    }
    if let Some((false, rec)) = marker(d, node) {
        // SAFETY: the memory node keeps the record alive and the caller supplies the output word.
        unsafe { out.cast::<u64>().write((*rec).va) };
        return hipSuccess;
    }
    let mut kind = 0;
    cu!((d.cuGraphNodeGetType)(node.cast(), &mut kind));
    if kind as hipGraphNodeType != hipGraphNodeTypeMemFree {
        return hipErrorInvalidValue;
    }
    cu!((d.cuGraphMemFreeNodeGetParams)(node.cast(), out.cast()));
    hipSuccess
}

pub(crate) fn graph_destroyed(graph: hipGraph_t) {
    let mut st = STATE.lock().unwrap();
    st.graphs.remove(&(graph as usize));
    st.instantiated.remove(&(graph as usize));
}

/// A clone has its original's memory nodes (the same allocations, as CLR's clones keep their address).
pub(crate) fn graph_cloned(from: hipGraph_t, to: hipGraph_t) {
    let mut st = STATE.lock().unwrap();
    if let Some(e) = st.graphs.get(&(from as usize)).cloned() {
        st.graphs.insert(to as usize, e);
    }
}

/// `graph` nests `child` (a child graph node).
pub(crate) fn graph_nested(graph: hipGraph_t, child: hipGraph_t) {
    let mut st = STATE.lock().unwrap();
    let Some(e) = st.graphs.get(&(child as usize)).cloned() else { return };
    let all = st.graphs.entry(graph as usize).or_default();
    all.extend(e.into_iter().map(|x| Entry { direct: false, ..x }));
}

/// A child graph set on a node of an unknown graph: its allocations are kept for good.
pub(crate) fn child_set(child: hipGraph_t) {
    let mut st = STATE.lock().unwrap();
    let Some(e) = st.graphs.get(&(child as usize)).cloned() else { return };
    st.kept.extend(e.into_iter().map(|x| x.rec));
}

/// An execution's child graph node set to `child`.
pub(crate) fn exec_nested(exec: hipGraphExec_t, child: hipGraph_t) {
    let mut st = STATE.lock().unwrap();
    let Some(e) = st.graphs.get(&(child as usize)).cloned() else { return };
    if let Some(x) = st.execs.get_mut(&(exec as usize)) {
        x.entries.extend(e.into_iter().map(|x| Entry { direct: false, ..x }));
    }
}

/// An execution launched into a capture: the capture's graph nests its memory nodes.
pub(crate) fn exec_captured(d: &Driver, exec: hipGraphExec_t, stream: CUstream) {
    let Some(graph) = capture_graph(d, stream) else { return };
    let mut st = STATE.lock().unwrap();
    let Some(e) = st.execs.get(&(exec as usize)).map(|x| x.entries.clone()) else { return };
    let all = st.graphs.entry(graph).or_default();
    all.extend(e.into_iter().map(|x| Entry { direct: false, ..x }));
}

/// CLR's `ihipGraphInstantiate`: a graph with memory nodes is instantiated once.
pub(crate) fn may_instantiate(graph: hipGraph_t) -> Result<(), hipError_t> {
    let st = STATE.lock().unwrap();
    let mem = st.graphs.get(&(graph as usize)).is_some_and(|e| e.iter().any(|x| x.direct));
    if mem && st.instantiated.contains(&(graph as usize)) { Err(hipErrorNotSupported) } else { Ok(()) }
}

pub(crate) fn instantiated(exec: hipGraphExec_t, graph: hipGraph_t, flags: u64) {
    let mut st = STATE.lock().unwrap();
    if flags & hipGraphInstantiateFlagAutoFreeOnLaunch as u64 != 0 {
        st.auto_free.insert(exec as usize);
    } else {
        st.auto_free.remove(&(exec as usize));
    }
    let entries = st.graphs.get(&(graph as usize)).cloned().unwrap_or_default();
    if entries.is_empty() {
        st.execs.remove(&(exec as usize));
        return;
    }
    st.instantiated.insert(graph as usize);
    let auto_free = flags & hipGraphInstantiateFlagAutoFreeOnLaunch as u64 != 0;
    st.execs.insert(exec as usize, ExecMem { entries, auto_free, launched: false });
}

/// `exec` updated to `graph`: its memory nodes are the graph's.
pub(crate) fn updated(exec: hipGraphExec_t, graph: hipGraph_t) {
    let mut st = STATE.lock().unwrap();
    let entries = st.graphs.get(&(graph as usize)).cloned().unwrap_or_default();
    match st.execs.get_mut(&(exec as usize)) {
        Some(x) => x.entries = entries,
        None if !entries.is_empty() => {
            st.execs.insert(exec as usize, ExecMem { entries, auto_free: false, launched: false });
        }
        None => {}
    }
}

pub(crate) fn exec_destroyed(exec: hipGraphExec_t) {
    let mut st = STATE.lock().unwrap();
    st.execs.remove(&(exec as usize));
    st.auto_free.remove(&(exec as usize));
}

/// The flags zlocm keeps from CUDA that `exec` was instantiated with.
pub(crate) fn exec_flags(exec: hipGraphExec_t) -> u64 {
    if STATE.lock().unwrap().auto_free.contains(&(exec as usize)) {
        hipGraphInstantiateFlagAutoFreeOnLaunch as u64
    } else {
        0
    }
}

/// Gives back the memory of allocations freed since the host last looked: the placeholder backs them again and
/// the block is kept in the pool.
fn settle(st: &mut State, d: &Driver) {
    let freed = std::mem::take(&mut *PENDING.lock().unwrap());
    for va in freed {
        let Some((rec, _)) = st.backed.get(&va) else { continue };
        if rec.holds.load(Ordering::SeqCst) > 0 {
            continue;
        }
        let (rec, block) = st.backed.remove(&va).unwrap();
        let Some(p) = st.pools.get_mut(&rec.device) else { continue };
        // SAFETY: the allocation's range, its memory no longer used (its free ran, no launch holds it).
        unsafe {
            (d.cuMemUnmap)(rec.va, rec.size as usize);
            let _ = place(d, p, rec.va, rec.size, rec.device);
        }
        p.kept.push((rec.size, block));
    }
}

/// Backs `rec` with memory from its pool (or new memory) in place of the placeholder.
fn back(st: &mut State, d: &Driver, rec: &Arc<Rec>) -> Result<(), hipError_t> {
    if st.backed.contains_key(&rec.va) {
        return Ok(());
    }
    let p = pool(st, d, rec.device)?;
    let block = match p.kept.iter().position(|&(s, _)| s == rec.size) {
        Some(k) => p.kept.swap_remove(k).1,
        None => {
            let mut h = 0;
            // SAFETY: a fresh block.
            ctx::check(unsafe { (d.cuMemCreate)(&mut h, rec.size as usize, &prop(rec.device), 0) })?;
            p.reserved += rec.size;
            p.reserved_high = p.reserved_high.max(p.reserved);
            h
        }
    };
    // SAFETY: the allocation's range, the placeholder's mapping replaced by the block.
    let r = unsafe {
        unplace(d, rec.va, rec.size, p.granularity);
        ctx::check((d.cuMemMap)(rec.va, rec.size as usize, 0, block, 0))
            .and_then(|()| access(d, rec.va, rec.size, rec.device))
    };
    if let Err(e) = r {
        // SAFETY: as above, the placeholder mapped back.
        unsafe {
            (d.cuMemUnmap)(rec.va, rec.size as usize);
            let _ = place(d, p, rec.va, rec.size, rec.device);
        }
        p.kept.push((rec.size, block));
        return Err(e);
    }
    st.backed.insert(rec.va, (rec.clone(), block));
    Ok(())
}

/// Before `exec` is launched: CLR refuses a launch again while allocations of its graph are not freed (unless it
/// frees them on launch, `hipGraphInstantiateFlagAutoFreeOnLaunch`), and memory backs its allocations.
pub(crate) fn before_launch(d: &Driver, exec: hipGraphExec_t) -> Result<(), hipError_t> {
    let mut st = STATE.lock().unwrap();
    settle(&mut st, d);
    let Some(x) = st.execs.get(&(exec as usize)) else { return Ok(()) };
    let (auto_free, launched) = (x.auto_free, x.launched);
    let entries = x.entries.clone();
    let frees: Vec<*const Rec> = entries.iter().filter(|e| e.free).map(|e| Arc::as_ptr(&e.rec)).collect();
    let allocs: Vec<&Entry> = entries.iter().filter(|e| !e.free).collect();
    let unfreed = allocs.iter().any(|e| e.direct && !frees.contains(&Arc::as_ptr(&e.rec)));
    if launched && unfreed && !auto_free {
        return Err(hipErrorInvalidValue);
    }
    for e in allocs {
        if auto_free && e.rec.live.swap(false, Ordering::SeqCst) {
            used(e.rec.device).0.fetch_sub(e.rec.size, Ordering::SeqCst);
            release(&e.rec.holds);
        }
        back(&mut st, d, &e.rec)?;
        e.rec.holds.fetch_add(1, Ordering::SeqCst);
    }
    if let Some(x) = st.execs.get_mut(&(exec as usize)) {
        x.launched = true;
    }
    Ok(())
}

/// The graph a stream is capturing into, if it is.
fn capture_graph(d: &Driver, stream: CUstream) -> Option<usize> {
    let (mut status, mut id, mut graph, mut deps, mut n) = (0, 0, std::ptr::null_mut(), std::ptr::null(), 0);
    // SAFETY: queries of the caller's stream.
    let r = unsafe { (d.cuStreamGetCaptureInfo_v2)(stream, &mut status, &mut id, &mut graph, &mut deps, &mut n) };
    (r == 0 && status == 1).then_some(graph as usize)
}

/// `hipMallocAsync` (or from a pool) on a stream capturing: an allocation node of the capture (CLR's
/// `capturehipMallocAsync`), its address; `None` when the stream is not capturing.
pub(crate) fn captured_malloc(d: &Driver, stream: CUstream, size: usize) -> Option<Result<u64, hipError_t>> {
    let graph = capture_graph(d, stream)?;
    Some((|| {
        let mut params: hipMemAllocNodeParams = unsafe { std::mem::zeroed() };
        params.poolProps.allocType = hipMemAllocationTypePinned;
        params.poolProps.location.type_ = hipMemLocationTypeDevice;
        params.poolProps.location.id = ctx::current();
        params.bytesize = size;
        let rec = reserve(d, params, false)?;
        // SAFETY: a host function captured into the stream's graph; the graph keeps the record.
        ctx::check(unsafe { (d.cuLaunchHostFunc)(stream, Some(alloc_executed), Arc::as_ptr(&rec).cast_mut().cast()) })?;
        let va = rec.va;
        register(&mut STATE.lock().unwrap(), graph, Entry { rec, free: false, direct: true });
        Ok(va)
    })())
}

/// Frees graph memory outside a graph: on `stream` in its order (a free node when it is capturing, CLR's
/// `capturehipFreeAsync`), or at once after the device is done (`hipFree`). `None` for other memory.
pub(crate) fn free(d: &Driver, ptr: u64, stream: Option<CUstream>) -> Option<hipError_t> {
    let rec = find(&STATE.lock().unwrap(), ptr, true)?;
    let arg = Arc::as_ptr(&rec).cast_mut().cast();
    Some(match stream {
        Some(s) => {
            let graph = capture_graph(d, s);
            // SAFETY: the record lives while memory backs it or a graph holds it.
            match ctx::check(unsafe { (d.cuLaunchHostFunc)(s, Some(free_executed), arg) }) {
                Ok(()) => {
                    if let Some(g) = graph {
                        register(&mut STATE.lock().unwrap(), g, Entry { rec, free: true, direct: true });
                    }
                    hipSuccess
                }
                Err(e) => e,
            }
        }
        None => {
            // SAFETY: waits for the device, as CLR's hipFree does.
            if let Err(e) = ctx::check(unsafe { (d.cuCtxSynchronize)() }) {
                return Some(e);
            }
            // SAFETY: the record is alive (`rec`).
            unsafe { free_executed(arg) };
            settle(&mut STATE.lock().unwrap(), d);
            hipSuccess
        }
    })
}

/// `hipDeviceGetGraphMemAttribute`, as CLR answers from the device's graph pool.
pub(crate) unsafe fn get_attribute(device: c_int, attr: hipGraphMemAttributeType, value: *mut c_void) -> hipError_t {
    tri!(ctx::check_device(device));
    if value.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut st = STATE.lock().unwrap();
    settle(&mut st, d);
    let p = st.pools.get(&device);
    let (cur, high) = used(device);
    let v = match attr {
        hipGraphMemAttrUsedMemCurrent => cur.load(Ordering::SeqCst),
        hipGraphMemAttrUsedMemHigh => high.load(Ordering::SeqCst),
        hipGraphMemAttrReservedMemCurrent => p.map_or(0, |p| p.reserved),
        hipGraphMemAttrReservedMemHigh => p.map_or(0, |p| p.reserved_high),
        _ => return hipErrorInvalidValue,
    };
    // SAFETY: the caller's 64-bit value.
    unsafe { value.cast::<u64>().write(v) };
    hipSuccess
}

/// `hipDeviceSetGraphMemAttribute`: a high watermark is reset, to 0 only (CLR's `MemoryPool::SetAttribute`).
pub(crate) unsafe fn set_attribute(device: c_int, attr: hipGraphMemAttributeType, value: *mut c_void) -> hipError_t {
    tri!(ctx::check_device(device));
    if value.is_null() {
        return hipErrorInvalidValue;
    }
    // SAFETY: the caller's 64-bit value.
    if unsafe { value.cast::<u64>().read() } != 0 {
        return hipErrorInvalidValue;
    }
    match attr {
        hipGraphMemAttrUsedMemHigh => used(device).1.store(0, Ordering::SeqCst),
        hipGraphMemAttrReservedMemHigh => {
            if let Some(p) = STATE.lock().unwrap().pools.get_mut(&device) {
                p.reserved_high = 0;
            }
        }
        _ => return hipErrorInvalidValue,
    }
    hipSuccess
}

/// `hipDeviceGraphMemTrim`: the memory the pool keeps unused goes back to the device (CLR's `TrimTo(0)`).
pub(crate) fn trim(device: c_int) -> hipError_t {
    tri!(ctx::check_device(device));
    let d = tri!(ctx::bind());
    let mut st = STATE.lock().unwrap();
    settle(&mut st, d);
    if let Some(p) = st.pools.get_mut(&device) {
        for (size, h) in p.kept.drain(..) {
            // SAFETY: a block no allocation is mapped to.
            unsafe { (d.cuMemRelease)(h) };
            p.reserved -= size;
        }
    }
    hipSuccess
}
