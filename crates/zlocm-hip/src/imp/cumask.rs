//! CU masks as SM partitions of CUDA green contexts.
//!
//! CLR gives a masked stream a hardware queue of its own and sets the queue's CU mask
//! (rocclr/device/rocm/rocdevice.cpp `Device::acquireQueue`, `hsa_amd_queue_cu_set_mask`): its dispatches run only
//! on those CUs. `ROC_GLOBAL_CU_MASK` masks every queue of the process: the stream's mask and'ed with it (the global
//! mask alone when that leaves none, or when the stream has none), and the device reports only the CUs left
//! (`Device::getGlobalCUMask`). ROCr applies any `HSA_CU_MASK` below CLR's masks. CUDA cannot confine a stream
//! to chosen SMs, but a green context runs its streams'
//! work on an SM partition of the device. Each device's SMs are split once into the smallest groups CUDA allows
//! (the device's `minSmPartitionSize`, aligned to `smCoscheduledAlignment`: 2 SMs before compute capability 9.0, 8
//! after), and the physical CUs are spread over the groups in order: a mask selects every group one of its CUs falls
//! in, and a green context made of those groups (one per set of groups, kept for the process) runs the kernels.
//! Masks with disjoint CUs get disjoint SMs; the share of the device a mask gets is its share of the CUs, rounded
//! up to whole groups. A mask covering every group (or none) runs on the whole device.
//!
//! A stream stays an ordinary CUDA stream, created as CLR creates it, so copies, events, callbacks, queries and
//! captures behave as on any stream. Each kernel, and each graph, launched on a masked stream runs on a stream of
//! the green context made for that stream, ordered with it by two events: the green stream waits for what the
//! stream has before, the stream for the kernel or graph. A launch captured into a graph is a plain node: as in
//! CLR, where a graph's kernels run on the queue of the stream it is launched on, the mask is the launching
//! stream's. A cooperative launch is checked by CLR against `maxComputeUnits_`, the CUs the global mask leaves, but
//! not against a stream's mask: it runs on the global mask's partition, else on the whole device.

use super::ctx::{self, tri};
use std::collections::BTreeMap;
use std::ffi::c_int;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use zlocm_cuda::{CUevent, CUstream, DevResource, Driver};
use zlocm_hip_sys::*;

/// `CU_EVENT_DISABLE_TIMING`.
const EVENT_DISABLE_TIMING: u32 = 0x2;

/// The green-context stream a masked stream's kernels run on, and the events that order the two.
pub(crate) struct Partition {
    device: c_int,
    green: usize,
    /// Recorded on the masked stream before a kernel; the green stream waits for it.
    before: usize,
    /// Recorded on the green stream after the kernel; the masked stream waits for it.
    after: usize,
    /// Held over a launch's records and waits, so that launches from several threads keep their order.
    order: Mutex<()>,
}

impl Drop for Partition {
    fn drop(&mut self) {
        // SAFETY: made by `partition` and dropped once; CUDA destroys a stream with work pending when the work ends.
        ctx::on_device(self.device, |d| unsafe {
            (d.cuStreamDestroy_v2)(self.green as CUstream);
            (d.cuEventDestroy_v2)(self.before as CUevent);
            (d.cuEventDestroy_v2)(self.after as CUevent);
        });
    }
}

#[derive(Clone)]
enum StreamMask {
    Hip(Vec<u32>),
    /// HSA already resolved the effective mask. An empty mask uses only the HIP device baseline.
    Hsa(Vec<u32>),
}

impl StreamMask {
    fn words(&self) -> &[u32] {
        match self {
            Self::Hip(words) | Self::Hsa(words) => words,
        }
    }
}

/// The mask given at stream creation or staged by HSA, by stream.
static MASKED: Mutex<Vec<(usize, StreamMask)>> = Mutex::new(Vec::new());
/// A partition made for a stream: the stream, the groups it runs on, the partition.
type Made = (usize, Vec<bool>, Arc<Partition>);
/// Partitions made, by stream and the groups they run on.
static PARTITIONS: Mutex<Vec<Made>> = Mutex::new(Vec::new());
/// How many streams have masks: launches look for a partition only when some do or a global mask is set.
static MASKED_COUNT: AtomicUsize = AtomicUsize::new(0);

/// A device's SMs split into the smallest groups, and the green contexts made of sets of them.
struct Groups {
    device: c_int,
    groups: Vec<DevResource>,
    contexts: Vec<(Vec<bool>, usize)>,
}

// SAFETY: the resources are plain descriptions, and green-context handles may be used from any thread.
unsafe impl Send for Groups {}

static DEVICES: Mutex<Vec<Groups>> = Mutex::new(Vec::new());

/// The SM groups of `device` (split once).
fn groups<'a>(g: &zlocm_cuda::Green, all: &'a mut Vec<Groups>, device: c_int) -> Option<&'a mut Groups> {
    if let Some(i) = all.iter().position(|x| x.device == device) {
        return Some(&mut all[i]);
    }
    let mut whole = DevResource::default();
    // SAFETY: plain queries of the device's SM resource into owned structures.
    unsafe {
        if (g.cuDeviceGetDevResource)(device, &mut whole, zlocm_cuda::DEV_RESOURCE_TYPE_SM) != 0 {
            return None;
        }
        let size = whole.sm.min_sm_partition_size.max(whole.sm.sm_coscheduled_alignment).max(1);
        let mut n = 0;
        let none = std::ptr::null_mut();
        if (g.cuDevSmResourceSplitByCount)(none, &mut n, &whole, none, 0, size) != 0 || n == 0 {
            return None;
        }
        let mut groups = vec![DevResource::default(); n as usize];
        if (g.cuDevSmResourceSplitByCount)(groups.as_mut_ptr(), &mut n, &whole, none, 0, size) != 0 {
            return None;
        }
        groups.truncate(n as usize);
        all.push(Groups { device, groups, contexts: Vec::new() });
    }
    all.last_mut()
}

/// The groups a CU mask selects, of `n` groups over `cus` CUs (bits past the CUs are not CUs, as ROCr clips them).
fn selected(mask: &[u32], cus: usize, n: usize) -> Vec<bool> {
    let mut sel = vec![false; n];
    for cu in 0..cus.min(mask.len() * 32) {
        if mask[cu / 32] >> (cu % 32) & 1 != 0 {
            sel[cu * n / cus] = true;
        }
    }
    sel
}

/// The CUs of `device` before any global mask (CLR's `maxPhysicalComputeUnits_`).
fn physical(device: c_int) -> usize {
    super::device::physical_compute_units(device).unwrap_or(0).max(0) as usize
}

/// The global CU mask of a device with `cus` physical CUs, parsed from `ROC_GLOBAL_CU_MASK` as CLR's
/// `Device::getGlobalCUMask` parses it (hex, an optional 0x, read in pieces of 8 digits from the right, as many
/// digits as the CUs need), with the CUs it leaves; none when it is unset, unreadable, or leaves every CU or none.
pub(crate) fn global_mask(cus: usize) -> Option<(Vec<u32>, usize)> {
    let text = std::env::var("ROC_GLOBAL_CU_MASK").ok().filter(|t| !t.is_empty())?;
    let text = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")).unwrap_or(&text);
    let digits = cus / 4;
    let mut end = text.len() as isize;
    let (mut mask, mut avail) = (Vec::new(), 0usize);
    let mut i = 0;
    while i < text.len().min(digits) {
        // CLR's count for the last piece is the digits less 8, not less those read.
        let n = if i + 8 <= digits { 8 } else { digits as isize - 8 };
        let start = (end - n).max(0) as usize;
        let len = n.min(end).max(0) as usize;
        let piece = text.get(start..(start + len).min(text.len())).unwrap_or("");
        end -= n;
        let v = stoul16(piece)?;
        mask.push(v as u32);
        avail += v.count_ones() as usize;
        i += 8;
    }
    (avail != 0 && avail < digits * 4).then_some((mask, avail))
}

/// `std::stoul(s, 0, 16)`: leading space, a sign, an optional 0x and the longest run of hex digits; none is an error.
fn stoul16(s: &str) -> Option<u64> {
    let s = s.trim_start();
    let (neg, s) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let s = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(r) if r.starts_with(|c: char| c.is_ascii_hexdigit()) => r,
        _ => s,
    };
    let n = s.bytes().take_while(u8::is_ascii_hexdigit).count();
    let v = u64::from_str_radix(s.get(..n).filter(|d| !d.is_empty())?, 16).ok()?;
    Some(if neg { v.wrapping_neg() } else { v })
}

/// The global mask of `device`, cached.
fn global_of(device: c_int) -> Option<Vec<u32>> {
    static GLOBAL: Mutex<Vec<(c_int, Option<Vec<u32>>)>> = Mutex::new(Vec::new());
    let mut all = GLOBAL.lock().unwrap();
    if let Some((_, m)) = all.iter().find(|(d, _)| *d == device) {
        return m.clone();
    }
    let m = global_mask(physical(device)).map(|(m, _)| m);
    all.push((device, m.clone()));
    m
}

fn hsa_limit(device: c_int) -> Option<(&'static [u32], bool)> {
    type HsaLimits = (BTreeMap<u32, Vec<u32>>, bool);
    static HSA_LIMITS: OnceLock<HsaLimits> = OnceLock::new();
    let (limits, skip) = HSA_LIMITS.get_or_init(|| {
        let Some(text) = std::env::var("HSA_CU_MASK").ok().filter(|text| !text.is_empty()) else {
            return (BTreeMap::new(), false);
        };
        let count = ctx::device_count().max(0);
        let cus = (0..count).map(physical).max().unwrap_or(0) as u32;
        let skip = std::env::var("HSA_CU_MASK_SKIP_INIT").is_ok_and(|value| value == "1");
        (zlocm_isa::hsa_cu_mask::parse(&text, count as u32, cus), skip)
    });
    Some((limits.get(&(device as u32))?, *skip))
}

/// The CUs `device` reports: those the global mask leaves, else `cus`.
pub(crate) fn reported_cus(cus: usize) -> usize {
    global_mask(cus).map_or(cus, |(_, avail)| avail)
}

/// The mask CLR sets on a queue: the stream's and'ed with the global one, the global one alone when that leaves
/// none or the stream has no mask, the stream's when there is no global one.
fn queue_mask(stream: Option<&[u32]>, global: Option<&[u32]>) -> Option<Vec<u32>> {
    match (stream, global) {
        (Some(s), None) => Some(s.to_vec()),
        (Some(s), Some(g)) => {
            let m: Vec<u32> = s.iter().zip(g).map(|(a, b)| a & b).collect();
            Some(if m.iter().all(|&w| w == 0) { g.to_vec() } else { m })
        }
        (None, g) => g.map(<[u32]>::to_vec),
    }
}

/// The groups `mask` selects on `device`, if the CUDA backend can split its SMs.
fn selection(device: c_int, mask: &[u32]) -> Option<Vec<bool>> {
    let g = zlocm_cuda::green()?;
    let mut all = DEVICES.lock().unwrap();
    let groups = groups(g, &mut all, device)?;
    Some(selected(mask, physical(device), groups.groups.len()))
}

/// The green context of `device` on the groups `sel` (made once).
fn green_context(device: c_int, sel: &[bool]) -> Option<usize> {
    let g = zlocm_cuda::green()?;
    let mut all = DEVICES.lock().unwrap();
    let groups = groups(g, &mut all, device)?;
    if let Some(&(_, c)) = groups.contexts.iter().find(|(s, _)| *s == sel) {
        return Some(c);
    }
    let mut picked: Vec<DevResource> = groups.groups.iter().zip(sel).filter(|(_, s)| **s).map(|(r, _)| *r).collect();
    let (mut desc, mut c) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: groups of one split of this device, as cuDevResourceGenerateDesc requires.
    unsafe {
        if (g.cuDevResourceGenerateDesc)(&mut desc, picked.as_mut_ptr(), picked.len() as u32) != 0
            || (g.cuGreenCtxCreate)(&mut c, desc, device, zlocm_cuda::GREEN_CTX_DEFAULT_STREAM) != 0
        {
            return None;
        }
    }
    groups.contexts.push((sel.to_vec(), c as usize));
    Some(c as usize)
}

/// A new partition of `device` on the groups `sel`, for one stream.
fn partition(d: &Driver, device: c_int, sel: &[bool], source: CUstream) -> Option<Arc<Partition>> {
    let g = zlocm_cuda::green()?;
    let green = green_context(device, sel)?;
    let (mut stream, mut before, mut after) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: a stream of the green context made above, and two events of the current (primary) context.
    unsafe {
        let mut priority = 0;
        if !source.is_null() {
            (d.cuStreamGetPriority)(source, &mut priority);
        }
        if (g.cuGreenCtxStreamCreate)(&mut stream, green as _, zlocm_cuda::STREAM_NON_BLOCKING, priority) != 0 {
            return None;
        }
        if (d.cuEventCreate)(&mut before, EVENT_DISABLE_TIMING) != 0 {
            (d.cuStreamDestroy_v2)(stream);
            return None;
        }
        if (d.cuEventCreate)(&mut after, EVENT_DISABLE_TIMING) != 0 {
            (d.cuStreamDestroy_v2)(stream);
            (d.cuEventDestroy_v2)(before);
            return None;
        }
    }
    Some(Arc::new(Partition {
        device,
        green: stream as usize,
        before: before as usize,
        after: after as usize,
        order: Mutex::new(()),
    }))
}

/// ROCr's physical CU limit below the CLR queue mask. With initialization skipped, it still applies when CLR
/// explicitly sets a stream or global mask on the queue.
fn inherit_hsa_limit(device: c_int, hip: Option<Vec<u32>>) -> Result<(Option<Vec<u32>>, bool), hipError_t> {
    let Some((limit, skip)) = hsa_limit(device) else { return Ok((hip, false)) };
    if skip && hip.is_none() {
        return Ok((None, false));
    }
    let cus = physical(device);
    let mut mask = Vec::new();
    for (word, &limit) in limit.iter().take(cus.div_ceil(32)).enumerate() {
        let bits = (cus - word * 32).min(32);
        let physical = ((1u64 << bits) - 1) as u32;
        let hip = hip.as_ref().map_or(physical, |words| words.get(word).copied().unwrap_or(0));
        mask.push(limit & physical & hip);
    }
    if mask.iter().all(|&word| word == 0) {
        return Err(hipErrorInvalidValue);
    }
    if ctx::profile().family == zlocm_isa::Family::Gfx12 && !zlocm_isa::hsa_cu_mask::enables_complete_wgps(&mask) {
        // ROCr's queue constructor ignores a failed initial mask. The explicit CLR setter must succeed.
        return if hip.is_some() { Err(hipErrorInvalidValue) } else { Ok((None, false)) };
    }
    Ok((Some(mask), true))
}

struct StreamSelection {
    device: c_int,
    groups: Vec<bool>,
    /// An inherited ROCr restriction should not fall back to execution on every SM if CUDA cannot apply it.
    required: bool,
}

/// The groups a launch on `stream` runs on, or none for the whole device.
fn stream_selection(stream: CUstream, cooperative: bool) -> Result<Option<StreamSelection>, hipError_t> {
    let device = ctx::current();
    let global = global_of(device);
    let own = if MASKED_COUNT.load(Ordering::Relaxed) == 0 {
        None
    } else {
        MASKED.lock().unwrap().iter().rev().find(|(s, _)| *s == stream as usize).map(|(_, m)| m.clone())
    };
    let (mask, required) = match own {
        Some(StreamMask::Hsa(mask)) => (if mask.is_empty() { global } else { Some(mask) }, false),
        Some(StreamMask::Hip(mask)) if !cooperative => {
            inherit_hsa_limit(device, queue_mask(Some(&mask), global.as_deref()))?
        }
        _ => inherit_hsa_limit(device, global)?,
    };
    let Some(mask) = mask else { return Ok(None) };
    let Some(groups) = selection(device, &mask) else {
        return if required { Err(hipErrorNotSupported) } else { Ok(None) };
    };
    if groups.iter().all(|&on| on) {
        return Ok(None);
    }
    if groups.iter().all(|&on| !on) {
        return if required { Err(hipErrorInvalidValue) } else { Ok(None) };
    }
    Ok(Some(StreamSelection { device, groups, required }))
}

/// The partition a launch on `stream` (of the current device) runs on: the stream's queue mask's, or for a
/// cooperative launch the global mask's; none for the whole device.
pub(crate) fn partition_of(
    d: &Driver,
    stream: CUstream,
    cooperative: bool,
) -> Result<Option<Arc<Partition>>, hipError_t> {
    let Some(StreamSelection { device, groups, required }) = stream_selection(stream, cooperative)? else {
        return Ok(None);
    };
    let mut all = PARTITIONS.lock().unwrap();
    if let Some((_, _, p)) = all.iter().find(|(s, g, p)| *s == stream as usize && *g == groups && p.device == device) {
        return Ok(Some(p.clone()));
    }
    let Some(p) = partition(d, device, &groups, stream) else {
        return if required { Err(hipErrorNotSupported) } else { Ok(None) };
    };
    all.push((stream as usize, groups, p.clone()));
    Ok(Some(p))
}

/// Stages the queue mask before the stream begins processing AQL packets.
pub(crate) unsafe fn stage_hsa_stream(stream: hipStream_t, words: u32, mask: *const u32) -> hipError_t {
    if stream.is_null() || words != 0 && mask.is_null() {
        return hipErrorInvalidValue;
    }
    let effective = if words == 0 {
        Vec::new()
    } else {
        let d = tri!(ctx::bind());
        let device = ctx::current();
        // SAFETY: the caller supplies the documented mask. Keep it independently of the descriptor.
        let original = unsafe { std::slice::from_raw_parts(mask, words as usize) };
        let effective = queue_mask(Some(original), global_of(device).as_deref()).unwrap();
        let Some(groups) = selection(device, &effective) else { return hipErrorNotSupported };
        if groups.iter().all(|&on| !on) {
            return hipErrorInvalidValue;
        }
        if !groups.iter().all(|&on| on) {
            let Some(p) = partition(d, device, &groups, stream.cast()) else { return hipErrorNotSupported };
            PARTITIONS.lock().unwrap().push((stream as usize, groups, p));
        }
        effective
    };
    MASKED.lock().unwrap().push((stream as usize, StreamMask::Hsa(effective)));
    MASKED_COUNT.fetch_add(1, Ordering::Relaxed);
    hipSuccess
}

/// What a graph execution was instantiated from, kept to make it again with its kernels bound to green contexts:
/// a copy of its graph as the execution has it (its parameter changes mirrored), its flags, the copy's nodes it
/// disabled, the copy's child graph nodes made again (by the source graph's node), and the executions made per green
/// context (the context, the execution, the graph it was made from).
struct ExecSource {
    graph: usize,
    flags: u64,
    disabled: Vec<usize>,
    replaced: Vec<(usize, usize)>,
    made: Vec<(usize, usize, usize)>,
    /// An event recorded after the last launch, and the execution launched then (the execution itself or one made
    /// of it; none after an update).
    last: usize,
    last_run: usize,
}

impl ExecSource {
    /// The copy's node for the source graph's `node`.
    fn find(&self, d: &Driver, node: hipGraphNode_t) -> Option<zlocm_cuda::CUgraphNode> {
        if self.graph == 0 {
            return None;
        }
        if let Some(&(_, n)) = self.replaced.iter().find(|(o, _)| *o == node as usize) {
            return Some(n as _);
        }
        let mut n = std::ptr::null_mut();
        // SAFETY: a node of the graph the execution was made from, looked up in the copy.
        (unsafe { (d.cuGraphNodeFindInClone)(&mut n, node.cast(), self.graph as _) } == 0).then_some(n)
    }

    /// Makes the copy's child graph node for `node` again, holding a clone of `child`, with its edges.
    fn replace_child(&mut self, d: &Driver, node: hipGraphNode_t, child: hipGraph_t) -> bool {
        let Some(old) = self.find(d, node) else { return false };
        let Some(new) = replace_child(d, self.graph as _, old, child.cast()) else { return false };
        for x in &mut self.disabled {
            if *x == old as usize {
                *x = new as usize;
            }
        }
        self.replaced.retain(|(o, _)| *o != node as usize);
        self.replaced.push((node as usize, new as usize));
        true
    }
}

/// Graph executions' sources, by execution. An execution whose changes could not be mirrored has none, and runs on
/// the whole device.
static EXECS: Mutex<Vec<(usize, ExecSource)>> = Mutex::new(Vec::new());

/// Destroys the executions made from `src` (and their graphs).
fn unmake(d: &Driver, src: &mut ExecSource) {
    for (_, exec, graph) in src.made.drain(..) {
        // SAFETY: made by `exec_for` and destroyed once.
        unsafe {
            (d.cuGraphExecDestroy)(exec as _);
            (d.cuGraphDestroy)(graph as _);
        }
    }
}

fn unmirror(d: &Driver, src: &mut ExecSource) {
    unmake(d, src);
    let graph = std::mem::take(&mut src.graph);
    if graph != 0 {
        // SAFETY: the copy belongs to the partition bookkeeping.
        unsafe { (d.cuGraphDestroy)(graph as _) };
    }
    src.disabled.clear();
    src.replaced.clear();
}

/// Drops a stale source but retains the completion event of any launch on its old partition.
pub(super) fn exec_unmirrored(d: &Driver, exec: hipGraphExec_t) {
    let mut all = EXECS.lock().unwrap();
    if let Some((_, src)) = all.iter_mut().find(|(e, _)| *e == exec as usize) {
        unmirror(d, src);
    }
}

/// Forgets the source of `exec`, destroying what was made of it.
pub(crate) fn exec_destroyed(d: &Driver, exec: hipGraphExec_t) {
    if let Some(last) = forget(d, exec) {
        // SAFETY: the execution's event, destroyed once (CUDA destroys it once the work it records is done).
        unsafe { (d.cuEventDestroy_v2)(last as _) };
    }
}

/// Forgets the source of `exec` as `exec_destroyed` does, but for its event, if it has one.
fn forget(d: &Driver, exec: hipGraphExec_t) -> Option<usize> {
    let mut all = EXECS.lock().unwrap();
    let i = all.iter().position(|(e, _)| *e == exec as usize)?;
    let (_, mut src) = all.remove(i);
    unmirror(d, &mut src);
    (src.last != 0).then_some(src.last)
}

/// CUDA cannot clone graphs containing its allocation or free nodes.
fn cloneable(d: &Driver, graph: zlocm_cuda::CUgraph) -> bool {
    let Ok(nodes) = super::graph::graph_nodes(d, graph.cast()) else { return false };
    nodes.into_iter().all(|node| {
        let mut kind = 0;
        // SAFETY: the node belongs to the same graph, and the memory node types have HIP's values.
        (unsafe { (d.cuGraphNodeGetType)(node, &mut kind) } == 0)
            && !matches!(kind as hipGraphNodeType, hipGraphNodeTypeMemAlloc | hipGraphNodeTypeMemFree)
    })
}

/// Records `exec`, instantiated from `graph` with `flags` (or updated to `graph`): a copy of the graph.
pub(crate) fn exec_instantiated(d: &Driver, exec: hipGraphExec_t, graph: hipGraph_t, flags: u64) {
    let flags = EXECS.lock().unwrap().iter().find(|(e, _)| *e == exec as usize).map_or(flags, |(_, s)| s.flags);
    // An update keeps the event: the next launch is ordered after the last one, whatever it ran.
    let last = forget(d, exec).unwrap_or(0);
    let mut copy = std::ptr::null_mut();
    // SAFETY: the caller's graph, just instantiated.
    if cloneable(d, graph.cast()) && unsafe { (d.cuGraphClone)(&mut copy, graph.cast()) } != 0 {
        copy = std::ptr::null_mut();
    }
    if !copy.is_null() || last != 0 {
        let src = ExecSource {
            graph: copy as usize,
            flags,
            disabled: Vec::new(),
            replaced: Vec::new(),
            made: Vec::new(),
            last,
            last_run: 0,
        };
        EXECS.lock().unwrap().push((exec as usize, src));
    }
}

/// Mirrors a change of `exec`'s `node` on its source: `set` applies it to the source's node. A change that cannot be
/// mirrored drops the source; either way the executions made from it are made again.
pub(crate) fn exec_changed(
    d: &Driver,
    exec: hipGraphExec_t,
    node: hipGraphNode_t,
    set: impl FnOnce(hipGraphNode_t) -> hipError_t,
) {
    let mut all = EXECS.lock().unwrap();
    let Some((_, src)) = all.iter_mut().find(|(e, _)| *e == exec as usize) else { return };
    let ok = match src.find(d, node) {
        Some(n) => set(n.cast()) == hipSuccess,
        None => false,
    };
    if ok {
        unmake(d, src);
    } else {
        unmirror(d, src);
    }
}

type Node = zlocm_cuda::CUgraphNode;
type Edge = zlocm_cuda::GraphEdgeData;

/// `node`'s dependencies (or its dependents), with the data of the edges to them.
fn edges_of(node: Node, dependents: bool) -> Option<Vec<(Node, Edge)>> {
    let g = zlocm_cuda::green()?;
    let f = if dependents { g.cuGraphNodeGetDependentNodes_v2 } else { g.cuGraphNodeGetDependencies_v2 };
    let mut n = 0usize;
    // SAFETY: a node of a graph of zlocm's own, into buffers of the size given (none for none: CUDA refuses them).
    unsafe {
        if f(node, std::ptr::null_mut(), std::ptr::null_mut(), &mut n) != 0 {
            return None;
        }
        if n == 0 {
            return Some(Vec::new());
        }
        let (mut v, mut e) = (vec![std::ptr::null_mut(); n], vec![Edge::default(); n]);
        (f(node, v.as_mut_ptr(), e.as_mut_ptr(), &mut n) == 0).then(|| v.into_iter().zip(e).take(n).collect())
    }
}

/// `graph`'s edges (from, to, data).
fn edges_in(graph: zlocm_cuda::CUgraph) -> Option<Vec<(Node, Node, Edge)>> {
    let g = zlocm_cuda::green()?;
    let null: *mut Node = std::ptr::null_mut();
    let none: Node = std::ptr::null_mut();
    let mut n = 0usize;
    // SAFETY: a graph of zlocm's own, into buffers of the size given.
    unsafe {
        if (g.cuGraphGetEdges_v2)(graph, null, null, std::ptr::null_mut(), &mut n) != 0 {
            return None;
        }
        if n == 0 {
            return Some(Vec::new());
        }
        let (mut from, mut to, mut e) = (vec![none; n], vec![none; n], vec![Edge::default(); n]);
        if (g.cuGraphGetEdges_v2)(graph, from.as_mut_ptr(), to.as_mut_ptr(), e.as_mut_ptr(), &mut n) != 0 {
            return None;
        }
        Some((0..n).map(|k| (from[k], to[k], e[k])).collect())
    }
}

/// Adds the edge `from` to `to` of `graph`, with its data.
fn add_edge(graph: zlocm_cuda::CUgraph, from: Node, to: Node, data: Edge) -> bool {
    let Some(g) = zlocm_cuda::green() else { return false };
    // SAFETY: nodes of a graph of zlocm's own.
    unsafe { (g.cuGraphAddDependencies_v2)(graph, &from, &to, &data, 1) == 0 }
}

/// Replaces `graph`'s child graph node `old` by one holding a clone of `child`, with the same dependencies and
/// dependents, over edges with the same data.
fn replace_child(d: &Driver, graph: zlocm_cuda::CUgraph, old: Node, child: zlocm_cuda::CUgraph) -> Option<Node> {
    let (before, after) = (edges_of(old, false)?, edges_of(old, true)?);
    let mut new = std::ptr::null_mut();
    // SAFETY: the copy's node, made again in its place.
    unsafe {
        if (d.cuGraphDestroyNode)(old) != 0
            || (d.cuGraphAddChildGraphNode)(&mut new, graph, std::ptr::null(), 0, child) != 0
        {
            return None;
        }
    }
    let ok = before.iter().all(|&(b, e)| add_edge(graph, b, new, e))
        && after.iter().all(|&(a, e)| add_edge(graph, new, a, e));
    ok.then_some(new)
}

/// Mirrors `hipGraphExecChildGraphNodeSetParams` of `exec`'s `node`: the copy's node is made again holding a clone
/// of `child` (CUDA sets a child graph only on executions), and the executions made from the copy are made again.
/// If that fails, the execution's source is dropped, and it runs on the whole device.
pub(crate) fn exec_child_changed(d: &Driver, exec: hipGraphExec_t, node: hipGraphNode_t, child: hipGraph_t) {
    let mut all = EXECS.lock().unwrap();
    let Some((_, src)) = all.iter_mut().find(|(e, _)| *e == exec as usize) else { return };
    if src.replace_child(d, node, child) {
        unmake(d, src);
    } else {
        unmirror(d, src);
    }
}

/// Mirrors `hipGraphNodeSetEnabled` of `exec`'s `node`.
pub(crate) fn exec_enabled(d: &Driver, exec: hipGraphExec_t, node: hipGraphNode_t, enabled: bool) {
    let mut all = EXECS.lock().unwrap();
    let Some((_, src)) = all.iter_mut().find(|(e, _)| *e == exec as usize) else { return };
    unmake(d, src);
    if let Some(n) = src.find(d, node) {
        src.disabled.retain(|&x| x != n as usize);
        if !enabled {
            src.disabled.push(n as usize);
        }
    } else {
        unmirror(d, src);
    }
}

/// Snapshots the executable's current mirror so a capture can instantiate its own resources later.
pub(super) fn capture_source(
    d: &Driver,
    exec: hipGraphExec_t,
) -> Result<super::graph_resources::GraphClone, hipError_t> {
    let all = EXECS.lock().unwrap();
    let (_, source) =
        all.iter().find(|(key, source)| *key == exec as usize && source.graph != 0).ok_or(hipErrorNotSupported)?;
    let mut copy = std::ptr::null_mut();
    // SAFETY: the current mirror is owned by the locked source and the caller supplies a live output.
    ctx::check(unsafe { (d.cuGraphClone)(&mut copy, source.graph as _) })?;
    let copied = super::graph_resources::GraphClone { device: ctx::current(), graph: copy as usize };
    for &disabled in &source.disabled {
        let mut node = std::ptr::null_mut();
        // SAFETY: disabled names a node of the source mirror.
        ctx::check(unsafe { (d.cuGraphNodeFindInClone)(&mut node, disabled as _, copy) })?;
        let before = edges_of(node, false).ok_or(hipErrorNotSupported)?;
        let after = edges_of(node, true).ok_or(hipErrorNotSupported)?;
        let mut empty = std::ptr::null_mut();
        // SAFETY: this is a private clone. Reconnect the disabled node's edges to an empty node.
        unsafe {
            ctx::check((d.cuGraphAddEmptyNode)(&mut empty, copy, std::ptr::null(), 0))?;
            ctx::check((d.cuGraphDestroyNode)(node))?;
        }
        if !before.iter().all(|&(n, e)| add_edge(copy, n, empty, e))
            || !after.iter().all(|&(n, e)| add_edge(copy, empty, n, e))
        {
            return Err(hipErrorNotSupported);
        }
    }
    Ok(copied)
}

/// Replaces `graph`'s graph node `node` by a copy of its graph's nodes and edges, made in the current context: its
/// first nodes after the node's dependencies, its dependents after its last nodes, every edge with its data.
fn inline(d: &Driver, graph: zlocm_cuda::CUgraph, node: Node) -> bool {
    let (Some(before), Some(after)) = (edges_of(node, false), edges_of(node, true)) else { return false };
    let (mut child, mut copy) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: zlocm's copies of graphs, their nodes read and made again in `graph`.
    unsafe {
        if (d.cuGraphChildGraphNodeGetGraph)(node, &mut child) != 0 || (d.cuGraphClone)(&mut copy, child) != 0 {
            return false;
        }
        let owner = super::graph_resources::GraphClone { device: ctx::current(), graph: copy as usize };
        let Ok(hold) = super::graph_resources::retain(d, graph, owner) else { return false };
        if rebind(d, copy) && inline_copy(d, graph, copy, node, &before, &after) {
            hold.commit();
            true
        } else {
            false
        }
    }
}

/// The work of `inline` once `copy` (the node's graph, its own graph nodes inlined) is made.
fn inline_copy(
    d: &Driver,
    graph: zlocm_cuda::CUgraph,
    copy: zlocm_cuda::CUgraph,
    node: Node,
    before: &[(Node, Edge)],
    after: &[(Node, Edge)],
) -> bool {
    let mut n = 0;
    let mut nodes = Vec::new();
    // SAFETY: a graph of zlocm's own, into a buffer of the size given.
    let listed = unsafe {
        (d.cuGraphGetNodes)(copy, std::ptr::null_mut(), &mut n) == 0 && {
            nodes.resize(n, std::ptr::null_mut());
            n == 0 || (d.cuGraphGetNodes)(copy, nodes.as_mut_ptr(), &mut n) == 0
        }
    };
    let Some(edges) = edges_in(copy) else { return false };
    // SAFETY: nodes of `copy`, made again in `graph`.
    let made: Option<Vec<Node>> =
        if listed { nodes.iter().map(|&x| unsafe { node_like(d, graph, x) }).collect() } else { None };
    let Some(mut made) = made else { return false };
    let at = |x: Node| nodes.iter().position(|&y| y == x);
    let mut ok = edges.iter().all(|&(f, t, e)| match (at(f), at(t)) {
        (Some(f), Some(t)) => add_edge(graph, made[f], made[t], e),
        _ => false,
    });
    let mut first: Vec<Node> = nodes
        .iter()
        .enumerate()
        .filter(|(_, x)| !edges.iter().any(|(_, t, _)| t == *x))
        .map(|(i, _)| made[i])
        .collect();
    let mut last: Vec<Node> = nodes
        .iter()
        .enumerate()
        .filter(|(_, x)| !edges.iter().any(|(f, _, _)| f == *x))
        .map(|(i, _)| made[i])
        .collect();
    if made.is_empty() {
        let mut empty = std::ptr::null_mut();
        // SAFETY: a node of zlocm's own graph.
        ok = ok && unsafe { (d.cuGraphAddEmptyNode)(&mut empty, graph, std::ptr::null(), 0) } == 0;
        made.push(empty);
        first.push(empty);
        last.push(empty);
    }
    ok = ok && first.iter().all(|&f| before.iter().all(|&(b, e)| add_edge(graph, b, f, e)));
    ok = ok && last.iter().all(|&l| after.iter().all(|&(a, e)| add_edge(graph, l, a, e)));
    // SAFETY: the graph node just replaced.
    ok && unsafe { (d.cuGraphDestroyNode)(node) } == 0
}

/// A node of `graph` like `node` (of another graph, its own graph nodes already inlined), without edges; made in
/// the current context.
unsafe fn node_like(
    d: &Driver,
    graph: zlocm_cuda::CUgraph,
    node: zlocm_cuda::CUgraphNode,
) -> Option<zlocm_cuda::CUgraphNode> {
    let mut kind = -1;
    let mut new = std::ptr::null_mut();
    let none = std::ptr::null();
    let mut context = std::ptr::null_mut();
    // SAFETY: the parameters of `node` read into buffers of their types (or larger), and made again.
    let r = unsafe {
        (d.cuGraphNodeGetType)(node, &mut kind);
        (d.cuCtxGetCurrent)(&mut context);
        match kind {
            0 => {
                let mut p: zlocm_cuda::KernelNodeParams = std::mem::zeroed();
                let r = (d.cuGraphKernelNodeGetParams)(node, &mut p);
                if r != 0 { r } else { (d.cuGraphAddKernelNode)(&mut new, graph, none, 0, &p) }
            }
            1 => {
                let mut p: zlocm_cuda::Memcpy3D = std::mem::zeroed();
                let r = (d.cuGraphMemcpyNodeGetParams)(node, &mut p);
                if r != 0 { r } else { (d.cuGraphAddMemcpyNode)(&mut new, graph, none, 0, &p, context) }
            }
            2 => {
                let mut p: zlocm_cuda::MemsetNodeParams = std::mem::zeroed();
                let r = (d.cuGraphMemsetNodeGetParams)(node, &mut p);
                if r != 0 { r } else { (d.cuGraphAddMemsetNode)(&mut new, graph, none, 0, &p, context) }
            }
            5 => (d.cuGraphAddEmptyNode)(&mut new, graph, none, 0),
            6 | 7 => {
                let mut e = std::ptr::null_mut();
                if kind == 6 {
                    let r = (d.cuGraphEventWaitNodeGetEvent)(node, &mut e);
                    if r != 0 { r } else { (d.cuGraphAddEventWaitNode)(&mut new, graph, none, 0, e) }
                } else {
                    let r = (d.cuGraphEventRecordNodeGetEvent)(node, &mut e);
                    if r != 0 { r } else { (d.cuGraphAddEventRecordNode)(&mut new, graph, none, 0, e) }
                }
            }
            3 | 8 | 9 | 12 => {
                // Host: function and data; semaphores: two arrays and a count; batches: context, count, array,
                // flags. The arrays are the node's, copied by the node made.
                let mut p = [0u64; 8];
                let (get, add): (unsafe extern "C" fn(_, _) -> _, unsafe extern "C" fn(_, _, _, _, _) -> _) = match kind
                {
                    3 => (d.cuGraphHostNodeGetParams, d.cuGraphAddHostNode),
                    8 => (d.cuGraphExternalSemaphoresSignalNodeGetParams, d.cuGraphAddExternalSemaphoresSignalNode),
                    9 => (d.cuGraphExternalSemaphoresWaitNodeGetParams, d.cuGraphAddExternalSemaphoresWaitNode),
                    _ => (d.cuGraphBatchMemOpNodeGetParams, d.cuGraphAddBatchMemOpNode),
                };
                let r = get(node, p.as_mut_ptr().cast());
                if r != 0 { r } else { add(&mut new, graph, none, 0, p.as_ptr().cast()) }
            }
            _ => 1,
        }
    };
    (r == 0).then_some(new)
}

/// Binds the kernel nodes of `graph` to the current context, its graph nodes' graphs inlined (CUDA's graph nodes keep
/// the context their kernels were made in, whatever their graph's nodes are set to).
fn rebind(d: &Driver, graph: zlocm_cuda::CUgraph) -> bool {
    const KERNEL: c_int = 0;
    const GRAPH: c_int = 4;
    let Ok(nodes) = super::graph::graph_nodes(d, graph.cast()) else { return false };
    // SAFETY: queries of a graph of zlocm's own, into buffers of the sizes given.
    unsafe {
        for node in nodes {
            let mut kind = -1;
            (d.cuGraphNodeGetType)(node, &mut kind);
            match kind {
                KERNEL => {
                    let mut p: zlocm_cuda::KernelNodeParams = std::mem::zeroed();
                    if (d.cuGraphKernelNodeGetParams)(node, &mut p) != 0
                        || (d.cuGraphKernelNodeSetParams)(node, &p) != 0
                    {
                        return false;
                    }
                }
                GRAPH if !inline(d, graph, node) => return false,
                _ => {}
            }
        }
    }
    true
}

/// Launches `exec` on `stream`: the execution made of it for the stream's partition, if any. CUDA orders a launch
/// after the execution's previous ones (`cuGraphLaunch`), which the executions made of it, being others, are not:
/// a launch of another one than last time waits for the last launch's event.
pub(crate) fn launch(d: &Driver, exec: hipGraphExec_t, stream: CUstream, wide: bool) -> zlocm_cuda::CUresult {
    let run = match stream_selection(stream, false) {
        Ok(Some(StreamSelection { device, groups, required })) => match exec_for(d, exec, device, &groups, wide) {
            Ok(exec) => exec,
            Err(r) if wide || required => return r,
            Err(_) => exec.cast(),
        },
        Ok(None) => exec.cast(),
        Err(status) => return status as zlocm_cuda::CUresult,
    };
    let mut all = EXECS.lock().unwrap();
    // SAFETY: the caller's stream and execution, or one made of it; the execution's own event.
    unsafe {
        let Some((_, src)) = all.iter_mut().find(|(e, _)| *e == exec as usize) else {
            drop(all);
            return (d.cuGraphLaunch)(run, stream);
        };
        if src.last != 0 && src.last_run != run as usize {
            let r = (d.cuStreamWaitEvent)(stream, src.last as _, 0);
            if r != 0 {
                return r;
            }
        }
        let r = (d.cuGraphLaunch)(run, stream);
        if r != 0 {
            return r;
        }
        if src.last == 0 {
            let mut event = std::ptr::null_mut();
            // CU_EVENT_DISABLE_TIMING.
            if (d.cuEventCreate)(&mut event, 2) != 0 {
                return 0;
            }
            src.last = event as usize;
        }
        src.last_run = run as usize;
        (d.cuEventRecord)(src.last as _, stream)
    }
}

/// The execution of `exec` to launch on `stream`: one made with its kernels on the stream's partition (as CLR runs a
/// graph's kernels on the launching stream's queue), or none for `exec` itself.
fn exec_for(
    d: &Driver,
    exec: hipGraphExec_t,
    device: c_int,
    sel: &[bool],
    wide: bool,
) -> Result<zlocm_cuda::CUgraphExec, zlocm_cuda::CUresult> {
    const UNSUPPORTED: zlocm_cuda::CUresult = hipErrorNotSupported as zlocm_cuda::CUresult;
    let green = green_context(device, sel).ok_or(UNSUPPORTED)?;
    let g = zlocm_cuda::green().ok_or(UNSUPPORTED)?;
    let mut all = EXECS.lock().unwrap();
    let (_, src) = all.iter_mut().find(|(e, _)| *e == exec as usize).ok_or(UNSUPPORTED)?;
    if src.graph == 0 {
        return Err(UNSUPPORTED);
    }
    if let Some(&(_, made, _)) = src.made.iter().find(|(c, _, _)| *c == green) {
        return Ok(made as _);
    }
    let (mut context, mut copy, mut made) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: a copy of the source, its kernels set again with the green context current (CUDA binds a kernel node
    // set without a context to the current one), instantiated in the primary context; the copy lives as long.
    unsafe {
        let sms = if wide {
            let mut resource = DevResource::default();
            let get = d.cuGreenCtxGetDevResource.ok_or(UNSUPPORTED)?;
            let r = get(green as _, &mut resource, zlocm_cuda::DEV_RESOURCE_TYPE_SM);
            if r != 0 {
                return Err(r);
            }
            Some(resource.sm.sm_count)
        } else {
            None
        };
        let r = (g.cuCtxFromGreenCtx)(&mut context, green as _);
        if r != 0 {
            return Err(r);
        }
        let r = (d.cuGraphClone)(&mut copy, src.graph as _);
        if r != 0 {
            return Err(r);
        }
        if let Err(status) = super::graph::attach_wide_workspaces(d, src.graph as _, copy, sms) {
            (d.cuGraphDestroy)(copy);
            return Err(status as zlocm_cuda::CUresult);
        }
        let bound = (d.cuCtxPushCurrent_v2)(context) == 0 && {
            let ok = rebind(d, copy);
            let mut popped = std::ptr::null_mut();
            (d.cuCtxPopCurrent_v2)(&mut popped);
            ok
        };
        let r = if bound { (d.cuGraphInstantiateWithFlags)(&mut made, copy, src.flags) } else { UNSUPPORTED };
        if r != 0 {
            (d.cuGraphDestroy)(copy);
            return Err(r);
        }
        for &n in &src.disabled {
            let mut m = std::ptr::null_mut();
            if (d.cuGraphNodeFindInClone)(&mut m, n as _, copy) == 0 {
                (d.cuGraphNodeSetEnabled)(made, m, 0);
            }
        }
    }
    src.made.push((green, made as usize, copy as usize));
    Ok(made)
}

impl Partition {
    /// The SMs available to the partition's stream for a cooperative grid.
    pub(crate) fn sm_count(&self, d: &Driver) -> Result<u32, hipError_t> {
        let get = d.cuStreamGetDevResource.ok_or(hipErrorNotSupported)?;
        let mut resource = DevResource::default();
        // SAFETY: the partition owns the live green stream, and CUDA fills the SM description.
        ctx::check(unsafe { get(self.green as CUstream, &mut resource, zlocm_cuda::DEV_RESOURCE_TYPE_SM) })?;
        Ok(resource.sm.sm_count)
    }

    /// Runs `launch` on the green stream, ordered after what `stream` has and before what it is given next.
    pub(crate) fn run(
        &self,
        d: &Driver,
        stream: CUstream,
        launch: impl FnOnce(CUstream) -> zlocm_cuda::CUresult,
    ) -> zlocm_cuda::CUresult {
        let _order = self.order.lock().unwrap();
        let (green, before, after) = (self.green as CUstream, self.before as CUevent, self.after as CUevent);
        // SAFETY: the partition's own stream and events, and the caller's stream.
        unsafe {
            for r in [(d.cuEventRecord)(before, stream), (d.cuStreamWaitEvent)(green, before, 0)] {
                if r != 0 {
                    return r;
                }
            }
            let r = launch(green);
            if r != 0 {
                return r;
            }
            match (d.cuEventRecord)(after, green) {
                0 => (d.cuStreamWaitEvent)(stream, after, 0),
                r => r,
            }
        }
    }
}

/// As CLR's (hipamd/src/hip_stream.cpp): a null `stream` is `hipErrorInvalidHandle`, an empty or null mask
/// `hipErrorInvalidValue`; the stream has default flags and normal priority.
pub unsafe fn hipExtStreamCreateWithCUMask(
    stream: *mut hipStream_t,
    cuMaskSize: u32,
    cuMask: *const u32,
) -> hipError_t {
    if stream.is_null() {
        return hipErrorInvalidHandle;
    }
    if cuMaskSize == 0 || cuMask.is_null() {
        return hipErrorInvalidValue;
    }
    let r = unsafe { super::hipStreamCreate(stream) };
    if r != hipSuccess {
        return r;
    }
    let mask = unsafe { std::slice::from_raw_parts(cuMask, cuMaskSize as usize) }.to_vec();
    MASKED.lock().unwrap().push((unsafe { *stream } as usize, StreamMask::Hip(mask)));
    MASKED_COUNT.fetch_add(1, Ordering::Relaxed);
    hipSuccess
}

/// Forgets the mask and partitions of a destroyed stream; CUDA may reuse its address.
pub(super) fn forget_cu_mask(stream: usize) {
    let mut all = MASKED.lock().unwrap();
    let before = all.len();
    all.retain(|(s, _)| *s != stream);
    MASKED_COUNT.fetch_sub(before - all.len(), Ordering::Relaxed);
    drop(all);
    PARTITIONS.lock().unwrap().retain(|(s, _, _)| *s != stream);
}

/// As CLR's: a null mask is `hipErrorInvalidValue`, as is room for fewer words than the device's reported CUs
/// need. The null and per-thread (2) streams have the global mask, else every reported CU. Another stream, without
/// a global mask, has its mask and'ed with every reported CU over as many words as both have, or every CU when that
/// leaves none (a stream without a mask among them); with a global mask CLR writes nothing, and returns success.
pub unsafe fn hipExtStreamGetCUMask(stream: hipStream_t, cuMaskSize: u32, cuMask: *mut u32) -> hipError_t {
    if cuMask.is_null() {
        return hipErrorInvalidValue;
    }
    tri!(ctx::bind());
    let device = ctx::current();
    let cus = reported_cus(physical(device));
    if (cuMaskSize as usize) < cus.div_ceil(32) {
        return hipErrorInvalidValue;
    }
    let every: Vec<u32> =
        (0..cus.div_ceil(32)).map(|w| if (w + 1) * 32 <= cus { u32::MAX } else { (1 << (cus % 32)) - 1 }).collect();
    let global = global_of(device);
    let mask = if stream.is_null() || stream as usize == 2 {
        global.unwrap_or(every)
    } else if global.is_some() {
        return hipSuccess;
    } else {
        let own =
            MASKED.lock().unwrap().iter().rev().find(|(s, _)| *s == stream as usize).map(|(_, m)| m.words().to_vec());
        let m: Vec<u32> = own.unwrap_or_default().iter().zip(&every).map(|(a, b)| a & b).collect();
        if m.iter().all(|&w| w == 0) { every } else { m }
    };
    let n = mask.len().min(cuMaskSize as usize);
    // SAFETY: the caller's array has `cuMaskSize` words.
    unsafe { std::ptr::copy_nonoverlapping(mask.as_ptr(), cuMask, n) };
    hipSuccess
}
