//! Graphs, as CUDA graphs: graphs, nodes and executable graphs are CUDA's handles, and node types, instantiation
//! flags and results, update results, user-object flags and kernel node attributes have CUDA's numbers. Kernel
//! nodes run the kernel's translation with the parameters a launch would have; memcpy and memset nodes take
//! CUDA's descriptors. Kernel nodes read back the HIP arguments copied by CUDA and keep metadata that is not
//! represented in its parameters, including the requested cluster dimensions.

use super::conv::{dptr, hip_ptr, per_thread};
use super::copy::parms_3d;
use super::ctx::{self, cu, tri};
use super::graph_resources;
use crate::kernel::{self, Args, Prepared, Program};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use zlocm_cuda::{
    CUgraph, CUgraphNode, Driver, ExecUpdateResultInfo, InstantiateParams, KernelNodeParams, MemsetNodeParams,
};
use zlocm_hip_sys::*;
use zlocm_loader::kernel::Kernel;

#[path = "graph_workspace.rs"]
mod workspace;

pub(crate) fn remember_wide_launch(d: &Driver, prepared: &Prepared) -> Result<(), hipError_t> {
    workspace::remember(d, prepared)
}

/// HIP state associated with a node.
#[derive(Clone)]
enum Saved {
    Kernel(KernelSource),
    Memcpy(hipMemcpy3DParms),
}

// SAFETY: the saved parameters are plain values; their pointers are only handed back to the caller.
unsafe impl Send for Saved {}

static SAVED: Mutex<Option<HashMap<usize, Saved>>> = Mutex::new(None);

fn save_metadata(node: hipGraphNode_t, s: Saved) {
    SAVED.lock().unwrap().get_or_insert_with(HashMap::new).insert(node as usize, s);
}

fn save(node: hipGraphNode_t, s: Saved) {
    save_metadata(node, s);
    RETURNED_ARGS.lock().unwrap().remove(&(node as usize));
}

fn saved(node: hipGraphNode_t) -> Option<Saved> {
    SAVED.lock().unwrap().as_ref()?.get(&(node as usize)).cloned()
}

/// Drops what was saved of `nodes`: they are gone, or their parameters were set another way.
fn forget(nodes: &[CUgraphNode]) {
    if let Some(m) = SAVED.lock().unwrap().as_mut() {
        for node in nodes {
            m.remove(&(*node as usize));
        }
    }
    let mut pointers = RETURNED_ARGS.lock().unwrap();
    for node in nodes {
        pointers.remove(&(*node as usize));
    }
}

// ROCm 7.14 adds this ID to both the launch and graph attribute APIs. Its value begins with three u32s.
const CLUSTER_DIMENSION: hipLaunchAttributeID = 4;
const UNIT_CLUSTER: [u32; 3] = [1; 3];
static NEXT_KERNEL_NODE_ID: AtomicU64 = AtomicU64::new(1);

/// A HIP kernel and its requested parameters that cannot be recovered from the CUDA function and launch.
#[derive(Clone)]
struct KernelSource {
    /// The graph itself owns the program, including its variants.
    program: Weak<Program>,
    kernel: Arc<Kernel>,
    func: usize,
    shared: u32,
    cluster: [u32; 3],
    wide: bool,
    cooperative: bool,
    /// Packed argument bytes to return in the same ABI form, if supplied as extra.
    extra: Option<Arc<[u8]>>,
    /// Identifies corresponding kernels even when their handles in a cloned graph differ.
    id: u64,
}

impl KernelSource {
    fn get(node: hipGraphNode_t) -> Option<Self> {
        match saved(node)? {
            Saved::Kernel(source) => Some(source),
            Saved::Memcpy(_) => None,
        }
    }

    fn prepare(&self, sizes: kernel::Sizes, args: Args) -> Result<KernelNode, hipError_t> {
        if [sizes.grid.x, sizes.grid.y, sizes.grid.z]
            .into_iter()
            .zip(self.cluster)
            .any(|(grid, cluster)| cluster == 0 || grid % cluster != 0)
        {
            return Err(hipErrorInvalidConfiguration);
        }
        let program = self.program.upgrade().ok_or(hipErrorInvalidResourceHandle)?;
        // CLR records the graph attribute separately. The fixed size, if any, takes effect at launch.
        let effective = self.kernel.cluster_dims.unwrap_or(self.cluster);
        let loaded = program.load_with_cluster(&self.kernel.name, (effective != UNIT_CLUSTER).then_some(effective))?;
        let prepared = kernel::prepare_sized(&loaded, sizes, self.shared, args, 0)?;
        Ok(KernelNode { prepared, params: [std::ptr::null_mut(); 5], scratch: 0 })
    }
}

/// A kernel node's CUDA parameters, with what they point at.
struct KernelNode {
    prepared: Prepared,
    /// Pointers into `prepared`, set by `cuda` once it no longer moves.
    params: [*mut c_void; 5],
    scratch: u64,
}

impl KernelNode {
    fn new(
        p: &hipKernelNodeParams,
        cluster: [u32; 3],
        id: u64,
        cooperative: bool,
    ) -> Result<(Self, KernelSource), hipError_t> {
        // The function is a host stub, or (as HIP also takes) a module function handle.
        let (program, name) = kernel::kernel_of(p.func)?;
        let args = Args::new(p.kernelParams, p.extra);
        let extra = match args.extra_buffer()? {
            Some((buf, size)) if id != 0 => {
                if size > isize::MAX as usize || (buf.is_null() && size != 0) {
                    return Err(hipErrorInvalidValue);
                }
                // SAFETY: HIP receives a readable packed buffer of this length from the caller.
                let bytes = if size == 0 { &[] } else { unsafe { std::slice::from_raw_parts(buf, size) } };
                Some(Arc::from(bytes))
            }
            _ => None,
        };
        let mut source = KernelSource {
            program: Arc::downgrade(&program),
            kernel: program.kernels.get(&name).ok_or(hipErrorNotFound)?.clone(),
            func: p.func as usize,
            shared: p.sharedMemBytes,
            cluster,
            wide: false,
            cooperative,
            extra,
            id,
        };
        let node = source.prepare(kernel::Sizes::whole(p.gridDim, p.blockDim), args)?;
        source.wide = node.prepared.cluster_bytes != 0;
        Ok((node, source))
    }

    fn cuda(&mut self, d: &Driver) -> Result<KernelNodeParams, hipError_t> {
        self.params[..4].copy_from_slice(&self.prepared.params());
        if let Some((slot, _)) = self.prepared.graph_cluster_layout() {
            workspace::remember(d, &self.prepared)?;
            self.params[slot] = (&raw mut self.scratch).cast();
        }
        Ok(self.prepared.node_params(self.params.as_mut_ptr()))
    }
}

fn set_cooperative(d: &Driver, node: CUgraphNode, enabled: bool) -> Result<(), hipError_t> {
    let mut value = hipLaunchAttributeValue::default();
    value.cooperative = c_int::from(enabled);
    // SAFETY: the HIP and CUDA cooperative attributes have the same type and number.
    ctx::check(unsafe {
        (d.cuGraphKernelNodeSetAttribute)(node, hipLaunchAttributeCooperative as c_int, (&raw const value).cast())
    })
}

fn set_cluster_params(
    d: &Driver,
    node: hipGraphNode_t,
    params: &KernelNodeParams,
    before: bool,
    after: bool,
) -> Result<(), hipError_t> {
    if before != after {
        set_cooperative(d, node.cast(), after)?;
    }
    // SAFETY: live source node and parameters which CUDA copies in this call.
    let status = ctx::check(unsafe { (d.cuGraphKernelNodeSetParams)(node.cast(), params) });
    if status.is_err() && before != after {
        let _ = set_cooperative(d, node.cast(), before);
    }
    status
}

fn memset_params(p: &hipMemsetParams) -> MemsetNodeParams {
    MemsetNodeParams {
        dst: dptr(p.dst),
        pitch: p.pitch,
        value: p.value,
        element_size: p.elementSize,
        width: p.width,
        height: p.height,
    }
}

/// A 1D copy as a 3D one.
fn copy_1d(dst: *mut c_void, src: *const c_void, count: usize, kind: hipMemcpyKind) -> hipMemcpy3DParms {
    let pitched = |p: *mut c_void| hipPitchedPtr { ptr: p, pitch: count, xsize: count, ysize: 1 };
    hipMemcpy3DParms {
        srcPtr: pitched(src.cast_mut()),
        dstPtr: pitched(dst),
        extent: hipExtent { width: count, height: 1, depth: 1 },
        kind,
        ..Default::default()
    }
}

/// The context a node's copy or fill runs in: `ctx` when given, else the current device's primary context.
fn node_context(d: &zlocm_cuda::Driver, ctx: hipCtx_t) -> Result<zlocm_cuda::CUcontext, hipError_t> {
    if ctx.is_null() { ctx::primary(d, ctx::current()) } else { Ok(ctx.cast()) }
}

pub unsafe fn hipGraphCreate(pGraph: Option<&mut hipGraph_t>, flags: c_uint) -> hipError_t {
    let Some(pGraph) = pGraph else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuGraphCreate)(std::ptr::from_mut(pGraph).cast(), flags));
    hipSuccess
}

pub(super) fn graph_nodes(d: &zlocm_cuda::Driver, graph: hipGraph_t) -> Result<Vec<CUgraphNode>, hipError_t> {
    let mut n = 0;
    // SAFETY: CUDA writes the count and then the nodes belonging to this graph.
    ctx::check(unsafe { (d.cuGraphGetNodes)(graph.cast(), std::ptr::null_mut(), &mut n) })?;
    let mut nodes = vec![std::ptr::null_mut(); n];
    if n > 0 {
        ctx::check(unsafe { (d.cuGraphGetNodes)(graph.cast(), nodes.as_mut_ptr(), &mut n) })?;
    }
    nodes.truncate(n);
    Ok(nodes)
}

fn embedded_graph(d: &Driver, node: CUgraphNode) -> Option<CUgraph> {
    let mut kind = 0;
    let mut child = std::ptr::null_mut();
    // SAFETY: CUDA inspects the live node and writes its type and, for a child node, its embedded graph.
    unsafe {
        ((d.cuGraphNodeGetType)(node, &mut kind) == 0
            && kind == hipGraphNodeTypeGraph as c_int
            && (d.cuGraphChildGraphNodeGetGraph)(node, &mut child) == 0)
            .then_some(child)
    }
}

fn graph_tree_nodes(d: &Driver, graph: hipGraph_t) -> Result<Vec<CUgraphNode>, hipError_t> {
    let mut nodes = graph_nodes(d, graph)?;
    let mut index = 0;
    while let Some(node) = nodes.get(index).copied() {
        index += 1;
        if let Some(child) = embedded_graph(d, node) {
            nodes.extend(graph_nodes(d, child.cast())?);
        }
    }
    Ok(nodes)
}

fn copy_metadata(d: &Driver, original: hipGraph_t, copy: hipGraph_t) {
    let mut pending = vec![(original, copy)];
    while let Some((src, dst)) = pending.pop() {
        for node in graph_nodes(d, src).unwrap_or_default() {
            let data = saved(node.cast());
            let child = embedded_graph(d, node);
            if data.is_none() && child.is_none() {
                continue;
            }
            let mut target = std::ptr::null_mut();
            // SAFETY: the source node and its corresponding clone are still live.
            if unsafe { (d.cuGraphNodeFindInClone)(&mut target, node, dst.cast()) } == 0 {
                if let Some(data) = data {
                    save(target.cast(), data);
                }
                if let Some((from, to)) = child.zip(embedded_graph(d, target)) {
                    pending.push((from.cast(), to.cast()));
                }
            }
        }
    }
}

pub unsafe fn hipGraphDestroy(graph: hipGraph_t) -> hipError_t {
    let d = tri!(ctx::bind());
    // Its nodes' HIP parameters go with it (CUDA may reuse the nodes' addresses).
    let nodes = tri!(graph_tree_nodes(d, graph));
    cu!((d.cuGraphDestroy)(graph.cast()));
    forget(&nodes);
    super::graphmem::graph_destroyed(graph);
    hipSuccess
}

pub unsafe fn hipGraphClone(pGraphClone: *mut hipGraph_t, originalGraph: hipGraph_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphClone)(pGraphClone.cast(), originalGraph.cast()));
    let copy = unsafe { *pGraphClone };
    super::graphmem::graph_cloned(originalGraph, copy);
    copy_metadata(d, originalGraph, copy);
    hipSuccess
}

pub unsafe fn hipGraphAddKernelNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    pNodeParams: Option<&hipKernelNodeParams>,
) -> hipError_t {
    let Some(p) = pNodeParams else { return hipErrorInvalidValue };
    let id = NEXT_KERNEL_NODE_ID.fetch_add(1, Ordering::Relaxed);
    let (mut k, source) = tri!(KernelNode::new(p, UNIT_CLUSTER, id, false));
    let d = tri!(ctx::bind());
    let hold = tri!(graph_resources::retain(d, graph.cast(), k.prepared.owner()));
    let c = tri!(k.cuda(d));
    cu!((d.cuGraphAddKernelNode)(pGraphNode.cast(), graph.cast(), pDependencies.cast(), numDependencies, &c));
    if source.wide
        && let Err(status) = set_cooperative(d, unsafe { *pGraphNode }.cast(), true)
    {
        // SAFETY: the node was just made and has no dependents.
        unsafe {
            (d.cuGraphDestroyNode)((*pGraphNode).cast());
            *pGraphNode = std::ptr::null_mut();
        }
        return status;
    }
    hold.commit();
    save(unsafe { *pGraphNode }, Saved::Kernel(source));
    hipSuccess
}

/// Reads the HIP function, sizes and explicit arguments of a node or captured launch.
pub unsafe fn hipGraphKernelNodeGetParams(
    node: hipGraphNode_t,
    pNodeParams: Option<&mut hipKernelNodeParams>,
) -> hipError_t {
    let Some(pNodeParams) = pNodeParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // SAFETY: CUDA fills the struct; zero is a valid value of every field.
    let mut c: KernelNodeParams = unsafe { std::mem::zeroed() };
    cu!((d.cuGraphKernelNodeGetParams)(node.cast(), &mut c));
    let source = KernelSource::get(node);
    let (func, kernel) = source
        .as_ref()
        .map(|s| (s.func as *const c_void, s.kernel.clone()))
        .or_else(|| kernel::handle_of(c.func))
        .map_or((std::ptr::null(), None), |(f, k)| (f, Some(k)));
    // The explicit arguments in CUDA's copy of the translation's kernarg bytes (its first parameter), which lives
    // as long as the node's parameters (as CLR's node keeps its copies).
    let (mut kernel_params, mut extra) = (std::ptr::null_mut(), std::ptr::null_mut());
    let mut grid = dim3 { x: c.grid_dim_x, y: c.grid_dim_y, z: c.grid_dim_z };
    let mut block = dim3 { x: c.block_dim_x, y: c.block_dim_y, z: c.block_dim_z };
    let mut shared = c.shared_mem_bytes;
    if let (Some(k), false) = (kernel, c.kernel_params.is_null()) {
        // SAFETY: this is a known translation and CUDA owns its parameters until the node changes.
        let (sizes, lds, args) = unsafe { kernel_node_args(&c, &k) };
        block = sizes.block;
        grid = sizes.grid;
        shared = source.as_ref().map_or(lds.saturating_sub(k.group_segment_fixed_size), |s| s.shared);
        let mut all = RETURNED_ARGS.lock().unwrap();
        let view = all.entry(node as usize).or_default();
        if let Some(bytes) = source.as_ref().and_then(|s| s.extra.as_deref()) {
            extra = view.extra.get_or_insert_with(|| PackedArguments::new(bytes)).fields.as_mut_ptr().cast();
        } else {
            view.pointers.clear();
            view.pointers.extend(args.into_iter().map(|arg| arg as usize));
            kernel_params = view.pointers.as_mut_ptr().cast();
        }
    }
    let p = hipKernelNodeParams {
        blockDim: block,
        extra,
        func: func as *mut c_void,
        gridDim: grid,
        kernelParams: kernel_params,
        sharedMemBytes: shared,
    };
    *pNodeParams = p;
    hipSuccess
}

/// Reads the logical geometry and argument addresses from a translated kernel's CUDA-owned parameter list.
unsafe fn kernel_node_args(c: &KernelNodeParams, k: &Kernel) -> (kernel::Sizes, u32, Vec<*mut c_void>) {
    // SAFETY: a known translation's first two parameters are the kernarg bytes and its AQL dispatch packet.
    let (kernarg, packet) = unsafe { (*c.kernel_params as *mut u8, *c.kernel_params.add(1) as *const u8) };
    let u16_at = |o: usize| u16::from_le(unsafe { packet.add(o).cast::<u16>().read_unaligned() }) as u32;
    let u32_at = |o: usize| u32::from_le(unsafe { packet.add(o).cast::<u32>().read_unaligned() });
    let block = kernel::dim(u16_at(4), u16_at(6), u16_at(8));
    let sizes = kernel::Sizes::global([u32_at(12), u32_at(16), u32_at(20)], block);
    let args = k
        .args
        .iter()
        .filter(|arg| !arg.hidden())
        .map(|arg| unsafe { kernarg.add(arg.offset as usize).cast() })
        .collect();
    (sizes, u32_at(28), args)
}

#[derive(Default)]
struct ReturnedArguments {
    pointers: Vec<usize>,
    extra: Option<Box<PackedArguments>>,
}

struct PackedArguments {
    bytes: Box<[u8]>,
    size: usize,
    fields: [usize; 5],
}

impl PackedArguments {
    fn new(bytes: &[u8]) -> Box<Self> {
        let mut extra = Box::new(Self { bytes: bytes.into(), size: bytes.len(), fields: [0; 5] });
        extra.fields = [
            kernel::LAUNCH_PARAM_BUFFER_POINTER,
            extra.bytes.as_mut_ptr() as usize,
            kernel::LAUNCH_PARAM_BUFFER_SIZE,
            (&raw mut extra.size) as usize,
            kernel::LAUNCH_PARAM_END,
        ];
        extra
    }
}

/// The argument pointer lists returned to callers, by node.
static RETURNED_ARGS: Mutex<std::collections::BTreeMap<usize, ReturnedArguments>> =
    Mutex::new(std::collections::BTreeMap::new());

pub unsafe fn hipGraphKernelNodeSetParams(
    node: hipGraphNode_t,
    pNodeParams: Option<&hipKernelNodeParams>,
) -> hipError_t {
    let Some(p) = pNodeParams else { return hipErrorInvalidValue };
    let previous = KernelSource::get(node);
    let (cluster, id, cooperative) = previous.as_ref().map_or_else(
        || (UNIT_CLUSTER, NEXT_KERNEL_NODE_ID.fetch_add(1, Ordering::Relaxed), false),
        |s| (s.cluster, s.id, s.cooperative),
    );
    let (mut k, source) = tri!(KernelNode::new(p, cluster, id, cooperative));
    let d = tri!(ctx::bind());
    // SAFETY: `node` is the caller's kernel graph node.
    let graph = tri!(unsafe { zlocm_cuda::containing_graph(d, node.cast()) }.transpose().map_err(ctx::hip));
    let hold = tri!(graph.map(|g| graph_resources::retain(d, g, k.prepared.owner())).transpose());
    let c = tri!(k.cuda(d));
    let before = previous.as_ref().is_some_and(|s| s.wide || s.cooperative);
    tri!(set_cluster_params(d, node, &c, before, source.wide || source.cooperative));
    if let Some(hold) = hold {
        hold.commit();
    } else {
        k.prepared.keep_legacy_graph();
    }
    save(node, Saved::Kernel(source));
    hipSuccess
}

struct ExecState {
    owners: Mutex<Vec<Arc<Program>>>,
    buffers: workspace::Buffers,
    wide: AtomicBool,
    /// Direct edits name nodes in the graph originally used to instantiate the executable.
    originals: Arc<HashMap<usize, u64>>,
    kernels: HashMap<usize, ExecKernel>,
}

struct ExecKernel {
    /// An independent replacement graph can have several applicable nodes with distinct shapes.
    cluster: Option<[u32; 3]>,
    /// The corresponding node in the latest source graph, needed for the CU mask clone.
    mirror: Option<usize>,
}

impl ExecState {
    /// An executable keeps the attributes it was instantiated or updated with, independently of later graph edits.
    fn snapshot(
        d: &Driver,
        graph: hipGraph_t,
        previous: Option<&Self>,
        buffers: workspace::Buffers,
    ) -> Result<Arc<Self>, hipError_t> {
        let mut kernels = HashMap::new();
        if ctx::profile().family == zlocm_isa::Family::Gfx12 {
            for node in graph_nodes(d, graph)? {
                if let Some(source) = KernelSource::get(node.cast()) {
                    kernels.insert(node as usize, (source.id, source.cluster));
                    continue;
                }
                let mut kind = 0;
                // SAFETY: node belongs to the graph being instantiated or updated.
                ctx::check(unsafe { (d.cuGraphNodeGetType)(node, &mut kind) })?;
                if kind == hipGraphNodeTypeKernel as c_int {
                    kernels.insert(node as usize, (0, UNIT_CLUSTER));
                }
            }
        }
        let (originals, kernels) = if let Some(old) = previous {
            (old.originals.clone(), old.updated_kernels(kernels))
        } else {
            let originals = Arc::new(kernels.iter().map(|(&node, &(id, _))| (node, id)).collect());
            let kernels = kernels
                .into_iter()
                .map(|(node, (_, shape))| (node, ExecKernel { cluster: Some(shape), mirror: Some(node) }))
                .collect();
            (originals, kernels)
        };
        let wide = AtomicBool::new(!buffers.is_empty());
        Ok(Arc::new(Self { owners: Mutex::default(), buffers, wide, originals, kernels }))
    }

    fn updated_kernels(&self, mut kernels: HashMap<usize, (u64, [u32; 3])>) -> HashMap<usize, ExecKernel> {
        let by_id: HashMap<_, _> =
            kernels.iter().filter(|&(_, &(id, _))| id != 0).map(|(&node, &(id, _))| (id, node)).collect();
        let mut updated = HashMap::new();
        for (&node, id) in self.originals.iter() {
            let same = kernels.remove(&node).map(|(_, shape)| (node, shape));
            let replacement = same.or_else(|| {
                let mirror = *by_id.get(id)?;
                kernels.remove(&mirror).map(|(_, shape)| (mirror, shape))
            });
            if let Some((mirror, shape)) = replacement {
                updated.insert(node, ExecKernel { cluster: Some(shape), mirror: Some(mirror) });
            }
        }
        // CUDA pairs independent replacement graphs by ordered edges and sinks, not by its node listing order.
        // All unresolved pairs still have a known shape when every remaining candidate has that shape.
        let mut remaining = kernels.into_iter();
        let first = remaining.next();
        let mirror = first.filter(|_| remaining.len() == 0).map(|(node, _)| node);
        let shape =
            first.map(|(_, (_, shape))| shape).filter(|shape| remaining.all(|(_, (_, candidate))| candidate == *shape));
        for &node in self.originals.keys() {
            updated.entry(node).or_insert(ExecKernel { cluster: shape, mirror });
        }
        updated
    }
}

/// CUDA holds the state as a user object, so replacement programs survive edits and queued work.
static EXEC_STATE: Mutex<Option<HashMap<usize, Weak<ExecState>>>> = Mutex::new(None);

fn exec_state(exec: hipGraphExec_t) -> Option<Arc<ExecState>> {
    EXEC_STATE.lock().unwrap_or_else(PoisonError::into_inner).as_ref()?.get(&(exec as usize))?.upgrade()
}

fn register_exec(exec: hipGraphExec_t, state: &Arc<ExecState>) {
    EXEC_STATE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(exec as usize, Arc::downgrade(state));
}

pub unsafe fn hipGraphExecKernelNodeSetParams(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    pNodeParams: Option<&hipKernelNodeParams>,
) -> hipError_t {
    let Some(p) = pNodeParams else { return hipErrorInvalidValue };
    let state = exec_state(hGraphExec);
    let (cluster, mirror) = match state.as_ref().and_then(|s| s.kernels.get(&(node as usize))) {
        Some(k) => {
            let Some(cluster) = k.cluster else { return hipErrorNotSupported };
            (cluster, k.mirror.map(|node| node as hipGraphNode_t))
        }
        None => (UNIT_CLUSTER, Some(node)),
    };
    let (mut k, _) = tri!(KernelNode::new(p, cluster, 0, false));
    let d = tri!(ctx::bind());
    let scratch = state.as_ref().and_then(|s| s.kernels.get(&(node as usize))?.mirror.and_then(|n| s.buffers.get(&n)));
    if (k.prepared.cluster_bytes != 0) != scratch.is_some() {
        // CUDA's executable parameter setter cannot change the cooperative kernel attribute.
        return hipErrorNotSupported;
    }
    k.scratch = scratch.map_or(0, |s| s.address);
    let c = tri!(k.cuda(d));
    cu!((d.cuGraphExecKernelNodeSetParams)(hGraphExec.cast(), node.cast(), &c));
    if crate::profiler_ext::active() {
        crate::profiler_ext::update_kernel_node(hGraphExec, node.cast(), k.prepared.profile_hint());
    }
    if let Some(state) = state {
        let owner = k.prepared.owner();
        let mut list = state.owners.lock().unwrap_or_else(PoisonError::into_inner);
        if !list.iter().any(|p| Arc::ptr_eq(p, &owner)) {
            list.push(owner);
        }
    } else {
        // An executable instantiated directly through CUDA has no user object that can own this program.
        k.prepared.keep_legacy_graph();
    }
    if let Some(mirror) = mirror {
        // A green executable uses private scratch. Its source copy keeps the placeholder and the program's owner.
        k.scratch = 0;
        let c = k.prepared.node_params(k.params.as_mut_ptr());
        super::cumask::exec_changed(d, hGraphExec, mirror, |n| {
            // SAFETY: `n` is the clone's corresponding kernel node and `c` refers to live parameters.
            ctx::hip(unsafe { (d.cuGraphKernelNodeSetParams)(n.cast(), &c) })
        });
    } else {
        super::cumask::exec_unmirrored(d, hGraphExec);
    }
    hipSuccess
}

/// Specializes a new CUDA kernel using the existing node's logical packet and copied HIP arguments.
fn prepare_cluster_attribute(
    d: &zlocm_cuda::Driver,
    node: hipGraphNode_t,
    source: &mut KernelSource,
    cluster: [u32; 3],
) -> Result<Option<KernelNode>, hipError_t> {
    if cluster == source.cluster {
        return Ok(None);
    }
    // SAFETY: CUDA fills the struct and the argument list lives until the node's parameters change.
    let mut c: KernelNodeParams = unsafe { std::mem::zeroed() };
    ctx::check(unsafe { (d.cuGraphKernelNodeGetParams)(node.cast(), &mut c) })?;
    if c.kernel_params.is_null() {
        return Err(hipErrorInvalidValue);
    }
    // SAFETY: source describes this translated kernel node and CUDA's owned argument block.
    let (sizes, _, mut args) = unsafe { kernel_node_args(&c, &source.kernel) };
    source.cluster = cluster;
    let updated = source.prepare(sizes, Args::Pointers(args.as_mut_ptr()))?;
    source.wide = updated.prepared.cluster_bytes != 0;
    Ok(Some(updated))
}

pub unsafe fn hipGraphKernelNodeGetAttribute(
    hNode: hipGraphNode_t,
    attr: hipLaunchAttributeID,
    value: *mut hipLaunchAttributeValue,
) -> hipError_t {
    if attr == hipLaunchAttributeCooperative
        && let Some(source) = KernelSource::get(hNode)
    {
        if value.is_null() {
            return hipErrorInvalidValue;
        }
        // SAFETY: the caller provided space for the cooperative member of the attribute union.
        unsafe { value.cast::<c_int>().write(c_int::from(source.cooperative)) };
        return hipSuccess;
    }
    if attr == CLUSTER_DIMENSION
        && let Some(source) = KernelSource::get(hNode)
    {
        if value.is_null() {
            return hipErrorInvalidValue;
        }
        // SAFETY: this HIP 7.14 attribute's union member is its three unsigned dimensions.
        unsafe { value.cast::<[u32; 3]>().write(source.cluster) };
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuGraphKernelNodeGetAttribute)(hNode.cast(), attr as c_int, value.cast()));
    hipSuccess
}

pub unsafe fn hipGraphKernelNodeSetAttribute(
    hNode: hipGraphNode_t,
    attr: hipLaunchAttributeID,
    value: *const hipLaunchAttributeValue,
) -> hipError_t {
    let d = tri!(ctx::bind());
    if attr == hipLaunchAttributeCooperative
        && let Some(mut source) = KernelSource::get(hNode)
    {
        if value.is_null() {
            return hipErrorInvalidValue;
        }
        // SAFETY: the attribute's active union member is the cooperative flag.
        let requested = unsafe { value.cast::<c_int>().read() };
        if !matches!(requested, 0 | 1) {
            return hipErrorInvalidValue;
        }
        source.cooperative = requested != 0;
        tri!(set_cooperative(d, hNode.cast(), source.wide || source.cooperative));
        save_metadata(hNode, Saved::Kernel(source));
        return hipSuccess;
    }
    if attr == CLUSTER_DIMENSION
        && let Some(mut source) = KernelSource::get(hNode)
    {
        if value.is_null() {
            return hipErrorInvalidValue;
        }
        // SAFETY: this HIP 7.14 attribute's union member is its three unsigned dimensions.
        let cluster = unsafe { value.cast::<[u32; 3]>().read() };
        let before = source.wide || source.cooperative;
        if let Some(mut k) = tri!(prepare_cluster_attribute(d, hNode, &mut source, cluster)) {
            let c = tri!(k.cuda(d));
            tri!(set_cluster_params(d, hNode, &c, before, source.wide || source.cooperative));
            save(hNode, Saved::Kernel(source));
        }
        return hipSuccess;
    }
    cu!((d.cuGraphKernelNodeSetAttribute)(hNode.cast(), attr as c_int, value.cast()));
    hipSuccess
}

pub unsafe fn hipGraphKernelNodeCopyAttributes(hSrc: hipGraphNode_t, hDst: hipGraphNode_t) -> hipError_t {
    let d = tri!(ctx::bind());
    match (KernelSource::get(hSrc), KernelSource::get(hDst)) {
        (Some(src), Some(mut dst)) => {
            let changed = tri!(prepare_cluster_attribute(d, hDst, &mut dst, src.cluster));
            cu!((d.cuGraphKernelNodeCopyAttributes)(hDst.cast(), hSrc.cast()));
            dst.cooperative = src.cooperative;
            if let Some(mut k) = changed {
                let c = tri!(k.cuda(d));
                tri!(set_cluster_params(d, hDst, &c, src.wide || src.cooperative, dst.wide || dst.cooperative));
                save(hDst, Saved::Kernel(dst));
            } else {
                if (src.wide || src.cooperative) != (dst.wide || dst.cooperative) {
                    tri!(set_cooperative(d, hDst.cast(), dst.wide || dst.cooperative));
                }
                save_metadata(hDst, Saved::Kernel(dst));
            }
        }
        (Some(s), None) | (None, Some(s)) if s.cluster != UNIT_CLUSTER => return hipErrorNotSupported,
        _ => cu!((d.cuGraphKernelNodeCopyAttributes)(hDst.cast(), hSrc.cast())),
    }
    hipSuccess
}

pub unsafe fn hipGraphAddMemcpyNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    pCopyParams: Option<&hipMemcpy3DParms>,
) -> hipError_t {
    let Some(p) = pCopyParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(node_context(d, std::ptr::null_mut()));
    cu!((d.cuGraphAddMemcpyNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        &parms_3d(p),
        c
    ));
    save(unsafe { *pGraphNode }, Saved::Memcpy(*p));
    hipSuccess
}

pub unsafe fn hipGraphAddMemcpyNode1D(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    dst: *mut c_void,
    src: *const c_void,
    count: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let p = copy_1d(dst, src, count, kind);
    unsafe { hipGraphAddMemcpyNode(pGraphNode, graph, pDependencies, numDependencies, Some(&p)) }
}

pub unsafe fn hipGraphAddMemcpyNodeFromSymbol(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    dst: *mut c_void,
    symbol: *const c_void,
    count: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let src = tri!(kernel::symbol_range(symbol, offset, count));
    unsafe { hipGraphAddMemcpyNode1D(pGraphNode, graph, pDependencies, numDependencies, dst, src, count, kind) }
}

pub unsafe fn hipGraphAddMemcpyNodeToSymbol(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    symbol: *const c_void,
    src: *const c_void,
    count: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let dst = tri!(kernel::symbol_range(symbol, offset, count));
    unsafe { hipGraphAddMemcpyNode1D(pGraphNode, graph, pDependencies, numDependencies, dst, src, count, kind) }
}

pub unsafe fn hipGraphMemcpyNodeGetParams(
    node: hipGraphNode_t,
    pNodeParams: Option<&mut hipMemcpy3DParms>,
) -> hipError_t {
    let Some(pNodeParams) = pNodeParams else { return hipErrorInvalidValue };
    match saved(node) {
        Some(Saved::Memcpy(p)) => {
            *pNodeParams = p;
            hipSuccess
        }
        // A captured copy: CUDA's description of it, as HIP's parameters (CLR's captured copy keeps the kind it
        // was given; this one is hipMemcpyDefault, which copies the same).
        _ => {
            let d = tri!(ctx::bind());
            // SAFETY: CUDA fills the struct; zero is a valid value of every field.
            let mut c: zlocm_cuda::Memcpy3D = unsafe { std::mem::zeroed() };
            cu!((d.cuGraphMemcpyNodeGetParams)(node.cast(), &mut c));
            *pNodeParams = hip_parms_3d(&c);
            hipSuccess
        }
    }
}

/// HIP's parameters of CUDA's 3D copy: arrays with positions and widths in their elements, memory with positions
/// in bytes.
fn hip_parms_3d(c: &zlocm_cuda::Memcpy3D) -> hipMemcpy3DParms {
    use zlocm_cuda::memory_type::{ARRAY, HOST};
    let element = |array: zlocm_cuda::CUarray| {
        super::arrays::descriptor(array.cast()).map_or(1, |a| super::arrays::element_bytes(&a))
    };
    let side = |kind, host: *const c_void, device: u64, array, x, y, z, pitch, height| {
        if kind == ARRAY {
            let e = element(array);
            (array as hipArray_t, hipPos { x: x / e, y, z }, hipPitchedPtr::default(), e)
        } else {
            let ptr = if kind == HOST { host as *mut c_void } else { device as *mut c_void };
            let width = pitch;
            (std::ptr::null_mut(), hipPos { x, y, z }, hipPitchedPtr { ptr, pitch, xsize: width, ysize: height }, 1)
        }
    };
    let (src_array, src_pos, src_ptr, se) = side(
        c.src_memory_type,
        c.src_host,
        c.src_device,
        c.src_array,
        c.src_x_in_bytes,
        c.src_y,
        c.src_z,
        c.src_pitch,
        c.src_height,
    );
    let (dst_array, dst_pos, dst_ptr, de) = side(
        c.dst_memory_type,
        c.dst_host,
        c.dst_device,
        c.dst_array,
        c.dst_x_in_bytes,
        c.dst_y,
        c.dst_z,
        c.dst_pitch,
        c.dst_height,
    );
    hipMemcpy3DParms {
        srcArray: src_array,
        srcPos: src_pos,
        srcPtr: src_ptr,
        dstArray: dst_array,
        dstPos: dst_pos,
        dstPtr: dst_ptr,
        extent: hipExtent { width: c.width_in_bytes / se.max(de), height: c.height, depth: c.depth },
        kind: hipMemcpyDefault,
    }
}

pub unsafe fn hipGraphMemcpyNodeSetParams(node: hipGraphNode_t, pNodeParams: Option<&hipMemcpy3DParms>) -> hipError_t {
    let Some(p) = pNodeParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuGraphMemcpyNodeSetParams)(node.cast(), &parms_3d(p)));
    save(node, Saved::Memcpy(*p));
    hipSuccess
}

pub unsafe fn hipGraphMemcpyNodeSetParams1D(
    node: hipGraphNode_t,
    dst: *mut c_void,
    src: *const c_void,
    count: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let p = copy_1d(dst, src, count, kind);
    unsafe { hipGraphMemcpyNodeSetParams(node, Some(&p)) }
}

pub unsafe fn hipGraphMemcpyNodeSetParamsFromSymbol(
    node: hipGraphNode_t,
    dst: *mut c_void,
    symbol: *const c_void,
    count: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let src = tri!(kernel::symbol_range(symbol, offset, count));
    unsafe { hipGraphMemcpyNodeSetParams1D(node, dst, src, count, kind) }
}

pub unsafe fn hipGraphMemcpyNodeSetParamsToSymbol(
    node: hipGraphNode_t,
    symbol: *const c_void,
    src: *const c_void,
    count: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let dst = tri!(kernel::symbol_range(symbol, offset, count));
    unsafe { hipGraphMemcpyNodeSetParams1D(node, dst, src, count, kind) }
}

pub unsafe fn hipGraphExecMemcpyNodeSetParams(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    pNodeParams: *mut hipMemcpy3DParms,
) -> hipError_t {
    let Some(p) = (unsafe { pNodeParams.as_ref() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(node_context(d, std::ptr::null_mut()));
    cu!((d.cuGraphExecMemcpyNodeSetParams)(hGraphExec.cast(), node.cast(), &parms_3d(p), c));
    super::cumask::exec_changed(d, hGraphExec, node, |n| unsafe { hipGraphMemcpyNodeSetParams(n, Some(p)) });
    hipSuccess
}

pub unsafe fn hipGraphExecMemcpyNodeSetParams1D(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    dst: *mut c_void,
    src: *const c_void,
    count: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let mut p = copy_1d(dst, src, count, kind);
    unsafe { hipGraphExecMemcpyNodeSetParams(hGraphExec, node, &mut p) }
}

pub unsafe fn hipGraphExecMemcpyNodeSetParamsFromSymbol(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    dst: *mut c_void,
    symbol: *const c_void,
    count: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let src = tri!(kernel::symbol_range(symbol, offset, count));
    unsafe { hipGraphExecMemcpyNodeSetParams1D(hGraphExec, node, dst, src, count, kind) }
}

pub unsafe fn hipGraphExecMemcpyNodeSetParamsToSymbol(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    symbol: *const c_void,
    src: *const c_void,
    count: usize,
    offset: usize,
    kind: hipMemcpyKind,
) -> hipError_t {
    let dst = tri!(kernel::symbol_range(symbol, offset, count));
    unsafe { hipGraphExecMemcpyNodeSetParams1D(hGraphExec, node, dst, src, count, kind) }
}

pub unsafe fn hipDrvGraphAddMemcpyNode(
    phGraphNode: *mut hipGraphNode_t,
    hGraph: hipGraph_t,
    dependencies: *const hipGraphNode_t,
    numDependencies: usize,
    copyParams: Option<&HIP_MEMCPY3D>,
    ctx: hipCtx_t,
) -> hipError_t {
    let Some(p) = copyParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(node_context(d, ctx));
    let copy = super::copy::drv_3d(p);
    cu!((d.cuGraphAddMemcpyNode)(phGraphNode.cast(), hGraph.cast(), dependencies.cast(), numDependencies, &copy, c));
    hipSuccess
}

/// The node's copy; memory types are CUDA's numbers turned back into HIP's.
pub unsafe fn hipDrvGraphMemcpyNodeGetParams(hNode: hipGraphNode_t, nodeParams: *mut HIP_MEMCPY3D) -> hipError_t {
    let Some(out) = (unsafe { nodeParams.as_mut() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // SAFETY: CUDA fills the struct; zero is a valid value of every field.
    let mut c: zlocm_cuda::Memcpy3D = unsafe { std::mem::zeroed() };
    cu!((d.cuGraphMemcpyNodeGetParams)(hNode.cast(), &mut c));
    *out = super::copy::hip_drv_3d(&c);
    hipSuccess
}

pub unsafe fn hipDrvGraphMemcpyNodeSetParams(hNode: hipGraphNode_t, nodeParams: Option<&HIP_MEMCPY3D>) -> hipError_t {
    let Some(p) = nodeParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuGraphMemcpyNodeSetParams)(hNode.cast(), &super::copy::drv_3d(p)));
    // The runtime-style parameters saved before are not the node's any more.
    forget(&[hNode.cast()]);
    hipSuccess
}

pub unsafe fn hipDrvGraphExecMemcpyNodeSetParams(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    copyParams: Option<&HIP_MEMCPY3D>,
    ctx: hipCtx_t,
) -> hipError_t {
    let Some(p) = copyParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(node_context(d, ctx));
    cu!((d.cuGraphExecMemcpyNodeSetParams)(hGraphExec.cast(), hNode.cast(), &super::copy::drv_3d(p), c));
    hipSuccess
}

pub unsafe fn hipGraphAddMemsetNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    pMemsetParams: Option<&hipMemsetParams>,
) -> hipError_t {
    unsafe {
        hipDrvGraphAddMemsetNode(pGraphNode, graph, pDependencies, numDependencies, pMemsetParams, std::ptr::null_mut())
    }
}

pub unsafe fn hipDrvGraphAddMemsetNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    pMemsetParams: Option<&hipMemsetParams>,
    ctx: hipCtx_t,
) -> hipError_t {
    let Some(p) = pMemsetParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(node_context(d, ctx));
    cu!((d.cuGraphAddMemsetNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        &memset_params(p),
        c
    ));
    hipSuccess
}

pub unsafe fn hipGraphMemsetNodeGetParams(node: hipGraphNode_t, pNodeParams: *mut hipMemsetParams) -> hipError_t {
    let Some(out) = (unsafe { pNodeParams.as_mut() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // SAFETY: CUDA fills the struct; zero is a valid value of every field.
    let mut c: MemsetNodeParams = unsafe { std::mem::zeroed() };
    cu!((d.cuGraphMemsetNodeGetParams)(node.cast(), &mut c));
    *out = hipMemsetParams {
        dst: hip_ptr(c.dst),
        elementSize: c.element_size,
        height: c.height,
        pitch: c.pitch,
        value: c.value,
        width: c.width,
    };
    hipSuccess
}

pub unsafe fn hipGraphMemsetNodeSetParams(node: hipGraphNode_t, pNodeParams: Option<&hipMemsetParams>) -> hipError_t {
    let Some(p) = pNodeParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuGraphMemsetNodeSetParams)(node.cast(), &memset_params(p)));
    hipSuccess
}

pub unsafe fn hipGraphExecMemsetNodeSetParams(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    pNodeParams: Option<&hipMemsetParams>,
) -> hipError_t {
    unsafe { hipDrvGraphExecMemsetNodeSetParams(hGraphExec, node, pNodeParams, std::ptr::null_mut()) }
}

pub unsafe fn hipDrvGraphExecMemsetNodeSetParams(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    memsetParams: Option<&hipMemsetParams>,
    ctx: hipCtx_t,
) -> hipError_t {
    let Some(p) = memsetParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(node_context(d, ctx));
    cu!((d.cuGraphExecMemsetNodeSetParams)(hGraphExec.cast(), hNode.cast(), &memset_params(p), c));
    super::cumask::exec_changed(d, hGraphExec, hNode, |n| unsafe { hipGraphMemsetNodeSetParams(n, Some(p)) });
    hipSuccess
}

/// Host node parameters are `CUDA_HOST_NODE_PARAMS`: a function and its argument.
pub unsafe fn hipGraphAddHostNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    pNodeParams: *const hipHostNodeParams,
) -> hipError_t {
    if pNodeParams.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddHostNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        pNodeParams.cast()
    ));
    hipSuccess
}

pub unsafe fn hipGraphHostNodeGetParams(node: hipGraphNode_t, pNodeParams: *mut hipHostNodeParams) -> hipError_t {
    let d = tri!(ctx::bind());
    if super::graphmem::marker(d, node).is_some() {
        return hipErrorInvalidValue;
    }
    cu!((d.cuGraphHostNodeGetParams)(node.cast(), pNodeParams.cast()));
    hipSuccess
}

pub unsafe fn hipGraphHostNodeSetParams(node: hipGraphNode_t, pNodeParams: *const hipHostNodeParams) -> hipError_t {
    let d = tri!(ctx::bind());
    if super::graphmem::marker(d, node).is_some() {
        return hipErrorInvalidValue;
    }
    cu!((d.cuGraphHostNodeSetParams)(node.cast(), pNodeParams.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExecHostNodeSetParams(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    pNodeParams: *const hipHostNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    if super::graphmem::marker(d, node).is_some() {
        return hipErrorInvalidValue;
    }
    cu!((d.cuGraphExecHostNodeSetParams)(hGraphExec.cast(), node.cast(), pNodeParams.cast()));
    super::cumask::exec_changed(d, hGraphExec, node, |n| unsafe { hipGraphHostNodeSetParams(n, pNodeParams) });
    hipSuccess
}

pub unsafe fn hipGraphAddChildGraphNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    childGraph: hipGraph_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddChildGraphNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        childGraph.cast()
    ));
    if let Some(copy) = embedded_graph(d, unsafe { *pGraphNode }.cast()) {
        copy_metadata(d, childGraph, copy.cast());
    }
    super::graphmem::graph_nested(graph, childGraph);
    hipSuccess
}

pub unsafe fn hipGraphChildGraphNodeGetGraph(node: hipGraphNode_t, pGraph: *mut hipGraph_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphChildGraphNodeGetGraph)(node.cast(), pGraph.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExecChildGraphNodeSetParams(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    childGraph: hipGraph_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let plan = tri!(workspace::Plan::find(d, childGraph.cast()));
    let wide = !plan.is_empty();
    let copy = if wide {
        let buffers = tri!(plan.buffers(d, false));
        let copy = tri!(plan.patched_clone(d, &buffers));
        tri!(graph_resources::retain(d, copy.graph as CUgraph, buffers)).commit();
        Some(copy)
    } else {
        None
    };
    let replacement = copy.as_ref().map_or(childGraph.cast(), |g| g.graph as CUgraph);
    cu!((d.cuGraphExecChildGraphNodeSetParams)(hGraphExec.cast(), node.cast(), replacement));
    if wide && let Some(state) = exec_state(hGraphExec) {
        state.wide.store(true, Ordering::Release);
    }
    super::graphmem::exec_nested(hGraphExec, childGraph);
    super::cumask::exec_child_changed(d, hGraphExec, node, childGraph);
    hipSuccess
}

pub unsafe fn hipGraphAddEmptyNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddEmptyNode)(pGraphNode.cast(), graph.cast(), pDependencies.cast(), numDependencies));
    hipSuccess
}

pub unsafe fn hipGraphAddEventRecordNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    event: hipEvent_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddEventRecordNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        event.cast()
    ));
    hipSuccess
}

pub unsafe fn hipGraphEventRecordNodeGetEvent(node: hipGraphNode_t, event_out: *mut hipEvent_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphEventRecordNodeGetEvent)(node.cast(), event_out.cast()));
    hipSuccess
}

pub unsafe fn hipGraphEventRecordNodeSetEvent(node: hipGraphNode_t, event: hipEvent_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphEventRecordNodeSetEvent)(node.cast(), event.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExecEventRecordNodeSetEvent(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    event: hipEvent_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExecEventRecordNodeSetEvent)(hGraphExec.cast(), hNode.cast(), event.cast()));
    super::cumask::exec_changed(d, hGraphExec, hNode, |n| unsafe { hipGraphEventRecordNodeSetEvent(n, event) });
    hipSuccess
}

pub unsafe fn hipGraphAddEventWaitNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    event: hipEvent_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddEventWaitNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        event.cast()
    ));
    hipSuccess
}

pub unsafe fn hipGraphEventWaitNodeGetEvent(node: hipGraphNode_t, event_out: *mut hipEvent_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphEventWaitNodeGetEvent)(node.cast(), event_out.cast()));
    hipSuccess
}

pub unsafe fn hipGraphEventWaitNodeSetEvent(node: hipGraphNode_t, event: hipEvent_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphEventWaitNodeSetEvent)(node.cast(), event.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExecEventWaitNodeSetEvent(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    event: hipEvent_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExecEventWaitNodeSetEvent)(hGraphExec.cast(), hNode.cast(), event.cast()));
    super::cumask::exec_changed(d, hGraphExec, hNode, |n| unsafe { hipGraphEventWaitNodeSetEvent(n, event) });
    hipSuccess
}

/// Memory nodes are zlocm's (`imp::graphmem`), as CLR's: the address is reserved when the node is made.
pub unsafe fn hipGraphAddMemAllocNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    pNodeParams: Option<&mut hipMemAllocNodeParams>,
) -> hipError_t {
    unsafe { super::graphmem::add_alloc_node(pGraphNode, graph, pDependencies, numDependencies, pNodeParams) }
}

pub unsafe fn hipGraphMemAllocNodeGetParams(
    node: hipGraphNode_t,
    pNodeParams: *mut hipMemAllocNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    super::graphmem::alloc_params(d, node, pNodeParams)
}

pub unsafe fn hipGraphAddMemFreeNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    dev_ptr: *mut c_void,
) -> hipError_t {
    unsafe { super::graphmem::add_free_node(pGraphNode, graph, pDependencies, numDependencies, dev_ptr, false) }
}

pub unsafe fn hipDrvGraphAddMemFreeNode(
    phGraphNode: *mut hipGraphNode_t,
    hGraph: hipGraph_t,
    dependencies: *const hipGraphNode_t,
    numDependencies: usize,
    dptr: hipDeviceptr_t,
) -> hipError_t {
    unsafe { super::graphmem::add_free_node(phGraphNode, hGraph, dependencies, numDependencies, dptr, true) }
}

/// Writes the address the node frees to `dev_ptr`, which points at a pointer.
pub unsafe fn hipGraphMemFreeNodeGetParams(node: hipGraphNode_t, dev_ptr: *mut c_void) -> hipError_t {
    let d = tri!(ctx::bind());
    super::graphmem::free_params(d, node, dev_ptr)
}

/// `hipBatchMemOpNodeParams` is `CUDA_BATCH_MEM_OP_NODE_PARAMS`.
pub unsafe fn hipGraphAddBatchMemOpNode(
    phGraphNode: *mut hipGraphNode_t,
    hGraph: hipGraph_t,
    dependencies: *const hipGraphNode_t,
    numDependencies: usize,
    nodeParams: *const hipBatchMemOpNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddBatchMemOpNode)(
        phGraphNode.cast(),
        hGraph.cast(),
        dependencies.cast(),
        numDependencies,
        nodeParams.cast()
    ));
    hipSuccess
}

pub unsafe fn hipGraphBatchMemOpNodeGetParams(
    hNode: hipGraphNode_t,
    nodeParams_out: *mut hipBatchMemOpNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphBatchMemOpNodeGetParams)(hNode.cast(), nodeParams_out.cast()));
    hipSuccess
}

pub unsafe fn hipGraphBatchMemOpNodeSetParams(
    hNode: hipGraphNode_t,
    nodeParams: *mut hipBatchMemOpNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphBatchMemOpNodeSetParams)(hNode.cast(), nodeParams.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExecBatchMemOpNodeSetParams(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    nodeParams: *const hipBatchMemOpNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExecBatchMemOpNodeSetParams)(hGraphExec.cast(), hNode.cast(), nodeParams.cast()));
    super::cumask::exec_changed(d, hGraphExec, hNode, |n| unsafe {
        hipGraphBatchMemOpNodeSetParams(n, nodeParams.cast_mut())
    });
    hipSuccess
}

/// A node from generic parameters: the type picks the kind-specific call.
pub unsafe fn hipGraphAddNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    nodeParams: *mut hipGraphNodeParams,
) -> hipError_t {
    let Some(p) = (unsafe { nodeParams.as_mut() }) else { return hipErrorInvalidValue };
    let (n, g, deps, nd) = (pGraphNode, graph, pDependencies, numDependencies);
    // SAFETY: the type says which member of the union is set.
    unsafe {
        let u = &mut p.__bindgen_anon_1;
        match p.type_ {
            hipGraphNodeTypeKernel => hipGraphAddKernelNode(n, g, deps, nd, Some(&u.kernel)),
            hipGraphNodeTypeMemcpy => hipGraphAddMemcpyNode(n, g, deps, nd, Some(&u.memcpy.copyParams)),
            hipGraphNodeTypeMemset => hipGraphAddMemsetNode(n, g, deps, nd, Some(&u.memset)),
            hipGraphNodeTypeHost => hipGraphAddHostNode(n, g, deps, nd, &u.host),
            hipGraphNodeTypeGraph => hipGraphAddChildGraphNode(n, g, deps, nd, u.graph.graph),
            hipGraphNodeTypeEmpty => hipGraphAddEmptyNode(n, g, deps, nd),
            hipGraphNodeTypeWaitEvent => hipGraphAddEventWaitNode(n, g, deps, nd, u.eventWait.event),
            hipGraphNodeTypeEventRecord => hipGraphAddEventRecordNode(n, g, deps, nd, u.eventRecord.event),
            hipGraphNodeTypeExtSemaphoreSignal => {
                super::hipGraphAddExternalSemaphoresSignalNode(n, g, deps, nd, &u.extSemSignal)
            }
            hipGraphNodeTypeExtSemaphoreWait => {
                super::hipGraphAddExternalSemaphoresWaitNode(n, g, deps, nd, &u.extSemWait)
            }
            hipGraphNodeTypeMemAlloc => hipGraphAddMemAllocNode(n, g, deps, nd, Some(&mut u.alloc)),
            hipGraphNodeTypeMemFree => hipGraphAddMemFreeNode(n, g, deps, nd, u.free.dptr),
            _ => hipErrorInvalidValue,
        }
    }
}

/// As CLR's `ihipGraphNodeSetParams`: a host node needs a function and user data, an event node an event; a child
/// graph node takes another graph; memory allocation and free nodes are
/// `hipErrorNotSupported`.
pub unsafe fn hipGraphNodeSetParams(node: hipGraphNode_t, nodeParams: *mut hipGraphNodeParams) -> hipError_t {
    let Some(p) = (unsafe { nodeParams.as_mut() }) else { return hipErrorInvalidValue };
    if node.is_null() {
        return hipErrorInvalidValue;
    }
    // SAFETY: the type says which member of the union is set.
    unsafe {
        let u = &mut p.__bindgen_anon_1;
        match p.type_ {
            hipGraphNodeTypeKernel => hipGraphKernelNodeSetParams(node, Some(&u.kernel)),
            hipGraphNodeTypeMemcpy => hipGraphMemcpyNodeSetParams(node, Some(&u.memcpy.copyParams)),
            hipGraphNodeTypeMemset => hipGraphMemsetNodeSetParams(node, Some(&u.memset)),
            hipGraphNodeTypeHost if u.host.fn_.is_none() || u.host.userData.is_null() => hipErrorInvalidValue,
            hipGraphNodeTypeHost => hipGraphHostNodeSetParams(node, &u.host),
            hipGraphNodeTypeGraph => child_graph_set(node, u.graph.graph),
            hipGraphNodeTypeWaitEvent | hipGraphNodeTypeEventRecord if u.eventWait.event.is_null() => {
                hipErrorInvalidValue
            }
            hipGraphNodeTypeMemAlloc | hipGraphNodeTypeMemFree => hipErrorNotSupported,
            hipGraphNodeTypeWaitEvent => hipGraphEventWaitNodeSetEvent(node, u.eventWait.event),
            hipGraphNodeTypeEventRecord => hipGraphEventRecordNodeSetEvent(node, u.eventRecord.event),
            hipGraphNodeTypeExtSemaphoreSignal => {
                super::hipGraphExternalSemaphoresSignalNodeSetParams(node, &u.extSemSignal)
            }
            hipGraphNodeTypeExtSemaphoreWait => super::hipGraphExternalSemaphoresWaitNodeSetParams(node, &u.extSemWait),
            _ => hipErrorInvalidValue,
        }
    }
}

/// Gives child graph node `node` the graph `graph` (CUDA's generic node parameters, `CUgraphNodeParams`: the type
/// at 0, the child graph at 16), as CLR's `ChildGraphNode::SetParams` (CUDA refuses its own parent graph, which CLR
/// reports as `hipErrorUnknown`).
unsafe fn child_graph_set(node: hipGraphNode_t, graph: hipGraph_t) -> hipError_t {
    if graph.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut kind = 0;
    cu!((d.cuGraphNodeGetType)(node.cast(), &mut kind));
    if kind != hipGraphNodeTypeGraph as c_int {
        return hipErrorInvalidValue;
    }
    let mut params = [0u64; 32];
    params[0] = hipGraphNodeTypeGraph as u64;
    params[2] = graph as u64;
    cu!((d.cuGraphNodeSetParams)(node.cast(), params.as_mut_ptr().cast()));
    super::graphmem::child_set(graph);
    hipSuccess
}

pub unsafe fn hipGraphExecNodeSetParams(
    graphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    nodeParams: *mut hipGraphNodeParams,
) -> hipError_t {
    let Some(p) = (unsafe { nodeParams.as_mut() }) else { return hipErrorInvalidValue };
    let e = graphExec;
    // SAFETY: the type says which member of the union is set.
    unsafe {
        let u = &mut p.__bindgen_anon_1;
        match p.type_ {
            hipGraphNodeTypeKernel => hipGraphExecKernelNodeSetParams(e, node, Some(&u.kernel)),
            hipGraphNodeTypeMemcpy => hipGraphExecMemcpyNodeSetParams(e, node, &mut u.memcpy.copyParams),
            hipGraphNodeTypeMemset => hipGraphExecMemsetNodeSetParams(e, node, Some(&u.memset)),
            hipGraphNodeTypeHost => hipGraphExecHostNodeSetParams(e, node, &u.host),
            hipGraphNodeTypeGraph => hipGraphExecChildGraphNodeSetParams(e, node, u.graph.graph),
            hipGraphNodeTypeWaitEvent => hipGraphExecEventWaitNodeSetEvent(e, node, u.eventWait.event),
            hipGraphNodeTypeEventRecord => hipGraphExecEventRecordNodeSetEvent(e, node, u.eventRecord.event),
            hipGraphNodeTypeExtSemaphoreSignal => {
                super::hipGraphExecExternalSemaphoresSignalNodeSetParams(e, node, &u.extSemSignal)
            }
            hipGraphNodeTypeExtSemaphoreWait => {
                super::hipGraphExecExternalSemaphoresWaitNodeSetParams(e, node, &u.extSemWait)
            }
            _ => hipErrorInvalidValue,
        }
    }
}

/// Lists nodes the CUDA way: with a null array, only the count.
unsafe fn list(
    f: unsafe extern "C" fn(*mut c_void, *mut CUgraphNode, *mut usize) -> zlocm_cuda::CUresult,
    of: *mut c_void,
    out: *mut hipGraphNode_t,
    n: *mut usize,
) -> hipError_t {
    if n.is_null() {
        return hipErrorInvalidValue;
    }
    tri!(ctx::bind());
    cu!(f(of, out.cast(), n));
    hipSuccess
}

pub unsafe fn hipGraphGetNodes(graph: hipGraph_t, nodes: *mut hipGraphNode_t, numNodes: *mut usize) -> hipError_t {
    let d = tri!(ctx::bind());
    unsafe { list(d.cuGraphGetNodes, graph.cast(), nodes, numNodes) }
}

pub unsafe fn hipGraphGetRootNodes(
    graph: hipGraph_t,
    pRootNodes: *mut hipGraphNode_t,
    pNumRootNodes: *mut usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    unsafe { list(d.cuGraphGetRootNodes, graph.cast(), pRootNodes, pNumRootNodes) }
}

pub unsafe fn hipGraphNodeGetDependencies(
    node: hipGraphNode_t,
    pDependencies: *mut hipGraphNode_t,
    pNumDependencies: *mut usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    unsafe { list(d.cuGraphNodeGetDependencies, node.cast(), pDependencies, pNumDependencies) }
}

pub unsafe fn hipGraphNodeGetDependentNodes(
    node: hipGraphNode_t,
    pDependentNodes: *mut hipGraphNode_t,
    pNumDependentNodes: *mut usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    unsafe { list(d.cuGraphNodeGetDependentNodes, node.cast(), pDependentNodes, pNumDependentNodes) }
}

pub unsafe fn hipGraphGetEdges(
    graph: hipGraph_t,
    from: *mut hipGraphNode_t,
    to: *mut hipGraphNode_t,
    numEdges: Option<&mut usize>,
) -> hipError_t {
    let Some(numEdges) = numEdges else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuGraphGetEdges)(graph.cast(), from.cast(), to.cast(), numEdges));
    hipSuccess
}

pub unsafe fn hipGraphAddDependencies(
    graph: hipGraph_t,
    from: *const hipGraphNode_t,
    to: *const hipGraphNode_t,
    numDependencies: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddDependencies)(graph.cast(), from.cast(), to.cast(), numDependencies));
    hipSuccess
}

pub unsafe fn hipGraphRemoveDependencies(
    graph: hipGraph_t,
    from: *const hipGraphNode_t,
    to: *const hipGraphNode_t,
    numDependencies: usize,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphRemoveDependencies)(graph.cast(), from.cast(), to.cast(), numDependencies));
    hipSuccess
}

pub unsafe fn hipGraphDestroyNode(node: hipGraphNode_t) -> hipError_t {
    let d = tri!(ctx::bind());
    let mut nodes = vec![node.cast()];
    if let Some(child) = embedded_graph(d, node.cast()) {
        nodes.extend(tri!(graph_tree_nodes(d, child.cast())));
    }
    cu!((d.cuGraphDestroyNode)(node.cast()));
    forget(&nodes);
    hipSuccess
}

pub unsafe fn hipGraphNodeFindInClone(
    pNode: *mut hipGraphNode_t,
    originalNode: hipGraphNode_t,
    clonedGraph: hipGraph_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphNodeFindInClone)(pNode.cast(), originalNode.cast(), clonedGraph.cast()));
    hipSuccess
}

/// CUDA's node types are HIP's but for batch memory operations (CUDA 12, HIP 14).
pub unsafe fn hipGraphNodeGetType(node: hipGraphNode_t, pType: Option<&mut hipGraphNodeType>) -> hipError_t {
    let Some(pType) = pType else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    if let Some((alloc, _)) = super::graphmem::marker(d, node) {
        *pType = if alloc { hipGraphNodeTypeMemAlloc } else { hipGraphNodeTypeMemFree };
        return hipSuccess;
    }
    let mut t = 0;
    cu!((d.cuGraphNodeGetType)(node.cast(), &mut t));
    let t = match t {
        12 => hipGraphNodeTypeBatchMemOp,
        t if (0..12).contains(&t) => t as hipGraphNodeType,
        _ => hipGraphNodeTypeCount,
    };
    *pType = t;
    hipSuccess
}

pub unsafe fn hipGraphNodeSetEnabled(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    isEnabled: c_uint,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphNodeSetEnabled)(hGraphExec.cast(), hNode.cast(), isEnabled));
    let mirror = exec_state(hGraphExec)
        .and_then(|s| s.kernels.get(&(hNode as usize))?.mirror)
        .map_or(hNode, |n| n as hipGraphNode_t);
    super::cumask::exec_enabled(d, hGraphExec, mirror, isEnabled != 0);
    hipSuccess
}

pub unsafe fn hipGraphNodeGetEnabled(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    isEnabled: *mut c_uint,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphNodeGetEnabled)(hGraphExec.cast(), hNode.cast(), isEnabled));
    hipSuccess
}

pub unsafe fn hipGraphInstantiate(
    pGraphExec: Option<&mut hipGraphExec_t>,
    graph: hipGraph_t,
    pErrorNode: *mut hipGraphNode_t,
    pLogBuffer: *mut c_char,
    bufferSize: usize,
) -> hipError_t {
    if !pErrorNode.is_null() {
        unsafe { pErrorNode.write(std::ptr::null_mut()) };
    }
    if !pLogBuffer.is_null() && bufferSize > 0 {
        unsafe { pLogBuffer.write(0) };
    }
    unsafe { hipGraphInstantiateWithFlags(pGraphExec, graph, 0) }
}

/// Snapshots the HIP metadata that is not carried in CUPTI's graph activity records.
fn profile_graph(d: &zlocm_cuda::Driver, exec: hipGraphExec_t, graph: hipGraph_t) {
    use crate::profiler_ext::{self, Hint};
    if !profiler_ext::active() {
        return;
    }
    let top = graph.cast();
    let mut graphs = vec![top];
    let mut hints = HashMap::new();
    while let Some(graph) = graphs.pop() {
        let mut n = 0;
        // SAFETY: graphs and child graphs belong to the caller and survive this snapshot.
        unsafe {
            if (d.cuGraphGetNodes)(graph, std::ptr::null_mut(), &mut n) != 0 || n == 0 {
                continue;
            }
            let mut nodes = vec![std::ptr::null_mut(); n];
            if (d.cuGraphGetNodes)(graph, nodes.as_mut_ptr(), &mut n) != 0 {
                continue;
            }
            for &node in &nodes[..n] {
                let mut kind = -1;
                if (d.cuGraphNodeGetType)(node, &mut kind) != 0 {
                    continue;
                }
                let hint = match kind as hipGraphNodeType {
                    hipGraphNodeTypeKernel => profile_kernel_node(d, node),
                    hipGraphNodeTypeMemcpy => {
                        let mut copy = std::mem::zeroed::<zlocm_cuda::Memcpy3D>();
                        if (d.cuGraphMemcpyNodeGetParams)(node, &mut copy) != 0 {
                            continue;
                        }
                        let address = crate::tracer::copy_address;
                        Some(Hint {
                            source: address(
                                copy.src_memory_type,
                                copy.src_host,
                                copy.src_device,
                                copy.src_array as usize,
                            ),
                            destination: address(
                                copy.dst_memory_type,
                                copy.dst_host,
                                copy.dst_device,
                                copy.dst_array as usize,
                            ),
                            ..Default::default()
                        })
                    }
                    hipGraphNodeTypeMemset => {
                        let mut fill = std::mem::zeroed::<zlocm_cuda::MemsetNodeParams>();
                        if (d.cuGraphMemsetNodeGetParams)(node, &mut fill) != 0 {
                            continue;
                        }
                        Some(Hint { destination: fill.dst as usize, copy_kind: Some(12), ..Default::default() })
                    }
                    hipGraphNodeTypeGraph => {
                        let mut child = std::ptr::null_mut();
                        if (d.cuGraphChildGraphNodeGetGraph)(node, &mut child) == 0 {
                            graphs.push(child);
                        }
                        None
                    }
                    _ => None,
                };
                if let Some(hint) = hint
                    && let Some(id) = crate::profiler_cupti::graph_node(node)
                {
                    if graph == top
                        && let Some(exec_id) = crate::profiler_cupti::executable_node(exec.cast(), id)
                    {
                        hints.insert(exec_id, hint.clone());
                    }
                    hints.insert(id, hint);
                }
            }
        }
    }
    profiler_ext::remember_graph(exec, hints);
}

unsafe fn profile_kernel_node(d: &zlocm_cuda::Driver, node: CUgraphNode) -> Option<crate::profiler_ext::Hint> {
    use crate::profiler_ext::Hint;

    // SAFETY: node belongs to the caller's graph; the queried parameters live while the graph lives.
    let c = unsafe {
        let mut c = std::mem::zeroed::<KernelNodeParams>();
        if (d.cuGraphKernelNodeGetParams)(node, &mut c) != 0 {
            return None;
        }
        c
    };
    let k = KernelSource::get(node.cast())
        .map(|source| source.kernel)
        .or_else(|| kernel::handle_of(c.func).map(|(_, k)| k))?;
    if c.kernel_params.is_null() {
        return None;
    }
    // SAFETY: only a known translated kernel gets here. Its first two parameters are the used kernarg and packet.
    let (sizes, _, args) = unsafe { kernel_node_args(&c, &k) };
    let mut packed = Vec::new();
    for (a, arg) in k.args.iter().filter(|a| !a.hidden()).zip(args) {
        packed.extend_from_slice(&a.size.to_ne_bytes());
        // SAFETY: metadata describes the parameter bytes CUDA copied from the translated launch.
        packed.extend_from_slice(unsafe { std::slice::from_raw_parts(arg.cast(), a.size as usize) });
    }
    let (g, b) = (sizes.grid, sizes.block);
    Some(Hint {
        name: std::ffi::CString::new(k.name.as_str()).ok(),
        args: (!packed.is_empty()).then(|| packed.into_boxed_slice()),
        dims: Some([g.x, g.y, g.z, b.x, b.y, b.z]),
        ..Default::default()
    })
}

pub unsafe fn hipGraphInstantiateWithFlags(
    pGraphExec: Option<&mut hipGraphExec_t>,
    graph: hipGraph_t,
    flags: c_ulonglong,
) -> hipError_t {
    let Some(pGraphExec) = pGraphExec else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    tri!(super::graphmem::may_instantiate(graph));
    let plan = tri!(workspace::Plan::find(d, graph.cast()));
    let state = tri!(ExecState::snapshot(d, graph, None, tri!(plan.buffers(d, true))));
    // Only the executable and its internal clones inherit this reference.
    let _hold = tri!(graph_resources::retain(d, graph.cast(), state.clone()));
    // CUDA's auto-free flag is for its own memory nodes; zlocm's are host nodes.
    let cuda_flags = flags & !(hipGraphInstantiateFlagAutoFreeOnLaunch as c_ulonglong);
    let mut exec = std::ptr::null_mut();
    cu!((d.cuGraphInstantiateWithFlags)(&mut exec, graph.cast(), cuda_flags));
    tri!(finish_wide_instantiation(d, exec, &plan, &state));
    *pGraphExec = exec.cast();
    register_exec(*pGraphExec, &state);
    super::graphmem::instantiated(*pGraphExec, graph, flags);
    super::cumask::exec_instantiated(d, *pGraphExec, graph, cuda_flags);
    profile_graph(d, *pGraphExec, graph);
    hipSuccess
}

fn finish_wide_instantiation(
    d: &Driver,
    exec: zlocm_cuda::CUgraphExec,
    plan: &workspace::Plan,
    state: &ExecState,
) -> Result<(), hipError_t> {
    let status = plan.patch_exec(d, exec, &state.buffers);
    if status.is_err() {
        // SAFETY: this candidate has not been published to the caller.
        unsafe { (d.cuGraphExecDestroy)(exec) };
    }
    status
}

pub unsafe fn hipGraphInstantiateWithParams(
    pGraphExec: *mut hipGraphExec_t,
    graph: hipGraph_t,
    instantiateParams: *mut hipGraphInstantiateParams,
) -> hipError_t {
    let (Some(p), Some(pGraphExec)) = (unsafe { (instantiateParams.as_mut(), pGraphExec.as_mut()) }) else {
        return hipErrorInvalidValue;
    };
    let d = tri!(ctx::bind());
    tri!(super::graphmem::may_instantiate(graph));
    let plan = tri!(workspace::Plan::find(d, graph.cast()));
    let buffers = tri!(plan.buffers(d, true));
    let state = tri!(ExecState::snapshot(d, graph, None, buffers));
    let hold = graph_resources::retain(d, graph.cast(), state.clone());
    let mut c = InstantiateParams {
        flags: p.flags & !(hipGraphInstantiateFlagAutoFreeOnLaunch as u64),
        upload_stream: p.uploadStream.cast(),
        err_node_out: std::ptr::null_mut(),
        result_out: hipGraphInstantiateError as c_int,
    };
    let mut exec = std::ptr::null_mut();
    let status = match &hold {
        // SAFETY: the caller's graph and executable output, and the CUDA parameter block above.
        Ok(_) => ctx::hip(unsafe { (d.cuGraphInstantiateWithParams)(&mut exec, graph.cast(), &mut c) }),
        Err(e) => *e,
    };
    p.errNode_out = c.err_node_out.cast();
    p.result_out = c.result_out as hipGraphInstantiateResult;
    if status == hipSuccess {
        if let Err(error) = finish_wide_instantiation(d, exec, &plan, &state) {
            p.result_out = hipGraphInstantiateError;
            return error;
        }
        *pGraphExec = exec.cast();
        register_exec(*pGraphExec, &state);
        super::graphmem::instantiated(*pGraphExec, graph, p.flags);
        super::cumask::exec_instantiated(d, *pGraphExec, graph, c.flags);
        profile_graph(d, *pGraphExec, graph);
    }
    status
}

pub unsafe fn hipGraphExecGetFlags(graphExec: hipGraphExec_t, flags: *mut c_ulonglong) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExecGetFlags)(graphExec.cast(), flags.cast()));
    unsafe { *flags |= super::graphmem::exec_flags(graphExec) as c_ulonglong };
    hipSuccess
}

pub unsafe fn hipGraphExecUpdate(
    hGraphExec: hipGraphExec_t,
    hGraph: hipGraph_t,
    hErrorNode_out: *mut hipGraphNode_t,
    updateResult_out: *mut hipGraphExecUpdateResult,
) -> hipError_t {
    let d = tri!(ctx::bind());
    // CUDA keeps the old references for pending launches and takes this new list for subsequent edits.
    let old = exec_state(hGraphExec);
    let plan = tri!(workspace::Plan::find(d, hGraph.cast()));
    let buffers = tri!(plan.buffers(d, true));
    let copy = if plan.is_empty() { None } else { Some(tri!(plan.patched_clone(d, &buffers))) };
    let replacement = copy.as_ref().map_or(hGraph.cast(), |g| g.graph as CUgraph);
    let state = tri!(ExecState::snapshot(d, hGraph, old.as_deref(), buffers));
    let hold = graph_resources::retain(d, replacement, state.clone());
    let mut info = ExecUpdateResultInfo {
        result: hipGraphExecUpdateError as c_int,
        error_node: std::ptr::null_mut(),
        error_from_node: std::ptr::null_mut(),
    };
    let status = match &hold {
        // SAFETY: the caller's graph handles and writable result information.
        Ok(_) => ctx::hip(unsafe { (d.cuGraphExecUpdate_v2)(hGraphExec.cast(), replacement, &mut info) }),
        Err(e) => *e,
    };
    if !hErrorNode_out.is_null() {
        let node = if copy.is_some() {
            workspace::original_node(d, hGraph.cast(), replacement, info.error_node).unwrap_or(std::ptr::null_mut())
        } else {
            info.error_node
        };
        unsafe { hErrorNode_out.write(node.cast()) };
    }
    if !updateResult_out.is_null() {
        unsafe { updateResult_out.write(info.result as hipGraphExecUpdateResult) };
    }
    if status == hipSuccess {
        register_exec(hGraphExec, &state);
        super::graphmem::updated(hGraphExec, hGraph);
        super::cumask::exec_instantiated(d, hGraphExec, hGraph, 0);
        profile_graph(d, hGraphExec, hGraph);
    }
    status
}

pub unsafe fn hipGraphExecDestroy(graphExec: hipGraphExec_t) -> hipError_t {
    let d = tri!(ctx::bind());
    super::cumask::exec_destroyed(d, graphExec);
    super::graphmem::exec_destroyed(graphExec);
    cu!((d.cuGraphExecDestroy)(graphExec.cast()));
    crate::profiler_ext::forget_graph(graphExec);
    if let Some(execs) = EXEC_STATE.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        execs.remove(&(graphExec as usize));
    }
    hipSuccess
}

fn capture_wide_exec(
    d: &Driver,
    exec: hipGraphExec_t,
    stream: zlocm_cuda::CUstream,
    state: &ExecState,
) -> Result<(), hipError_t> {
    let copy = super::cumask::capture_source(d, exec)?;
    let (mut status, mut graph, mut deps, mut count) = (0, std::ptr::null_mut(), std::ptr::null(), 0);
    // SAFETY: CUDA returns the capture graph and its current dependency list for the given stream.
    ctx::check(unsafe {
        (d.cuStreamGetCaptureInfo_v2)(stream, &mut status, std::ptr::null_mut(), &mut graph, &mut deps, &mut count)
    })?;
    if status != hipStreamCaptureStatusActive {
        return Err(hipErrorStreamCaptureInvalidated);
    }
    // Direct executable edits can introduce programs absent from the original graph's user objects.
    let owners = state.owners.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let child = copy.graph as CUgraph;
    let _hold = (!owners.is_empty()).then(|| graph_resources::retain(d, child, owners)).transpose()?;
    let mut node = std::ptr::null_mut();
    // SAFETY: the dependencies are the capture's active frontier and CUDA clones the child before returning.
    ctx::check(unsafe { (d.cuGraphAddChildGraphNode)(&mut node, graph, deps, count, child) })?;
    // SAFETY: the newly added node belongs to this capture and now represents its preceding operations.
    let updated =
        unsafe { (d.cuStreamUpdateCaptureDependencies)(stream, &mut node, 1, hipStreamSetCaptureDependencies) };
    if let Err(error) = ctx::check(updated) {
        // SAFETY: no caller can access the provisional child and the capture did not adopt it as its frontier.
        if unsafe { (d.cuGraphDestroyNode)(node) } != 0 {
            super::capture::invalidate(&[stream as usize]);
        }
        return Err(error);
    }
    Ok(())
}

/// A graph launched on a CU-masked stream (or with `ROC_GLOBAL_CU_MASK` set) runs its kernels on the stream's SM
/// partition, as CLR runs a graph's kernels on the launching stream's queue: an execution made with its kernels on
/// that partition (`imp::cumask::exec_for`). A launch into a capture is a node of the execution itself.
pub unsafe fn hipGraphLaunch(graphExec: hipGraphExec_t, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    let state = exec_state(graphExec).filter(|s| s.wide.load(Ordering::Acquire));
    let mut capturing = 0;
    // SAFETY: a stream of the current context, or a null or special one, which CUDA answers for.
    let captured = unsafe { (d.cuStreamIsCapturing)(stream.cast(), &mut capturing) } != 0 || capturing != 0;
    if captured {
        if let Some(state) = state {
            tri!(capture_wide_exec(d, graphExec, stream.cast(), &state));
        } else {
            cu!((d.cuGraphLaunch)(graphExec.cast(), stream.cast()));
        }
        super::graphmem::exec_captured(d, graphExec, stream.cast());
    } else {
        tri!(super::graphmem::before_launch(d, graphExec));
        let _profile = crate::profiler_ext::graph_launch(graphExec, stream.cast());
        tri!(ctx::check(super::cumask::launch(d, graphExec, stream.cast(), state.is_some())));
    }
    hipSuccess
}

pub(super) fn attach_wide_workspaces(
    d: &Driver,
    source: CUgraph,
    copy: CUgraph,
    sms: Option<u32>,
) -> Result<(), hipError_t> {
    workspace::attach(d, source, copy, sms)
}

pub unsafe fn hipGraphLaunch_spt(graphExec: hipGraphExec_t, stream: hipStream_t) -> hipError_t {
    unsafe { hipGraphLaunch(graphExec, per_thread(stream).cast()) }
}

pub unsafe fn hipGraphUpload(graphExec: hipGraphExec_t, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphUpload)(graphExec.cast(), stream.cast()));
    hipSuccess
}

/// The DOT file is CUDA's description of the graph: the same structure, with CUDA's names for its parts.
pub unsafe fn hipGraphDebugDotPrint(graph: hipGraph_t, path: *const c_char, flags: c_uint) -> hipError_t {
    if path.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuGraphDebugDotPrint)(graph.cast(), path, flags));
    hipSuccess
}

/// User objects are CUDA's; `hipUserObjectNoDestructorSync` and `hipGraphUserObjectMove` are CUDA's flags.
pub unsafe fn hipUserObjectCreate(
    object_out: Option<&mut hipUserObject_t>,
    ptr: *mut c_void,
    destroy: hipHostFn_t,
    initialRefcount: c_uint,
    flags: c_uint,
) -> hipError_t {
    let Some(object_out) = object_out else { return hipErrorInvalidValue };
    if destroy.is_none() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuUserObjectCreate)(std::ptr::from_mut(object_out).cast(), ptr, destroy, initialRefcount, flags));
    hipSuccess
}

pub unsafe fn hipUserObjectRetain(object: hipUserObject_t, count: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuUserObjectRetain)(object.cast(), count));
    hipSuccess
}

pub unsafe fn hipUserObjectRelease(object: hipUserObject_t, count: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuUserObjectRelease)(object.cast(), count));
    hipSuccess
}

pub unsafe fn hipGraphRetainUserObject(
    graph: hipGraph_t,
    object: hipUserObject_t,
    count: c_uint,
    flags: c_uint,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphRetainUserObject)(graph.cast(), object.cast(), count, flags));
    hipSuccess
}

pub unsafe fn hipGraphReleaseUserObject(graph: hipGraph_t, object: hipUserObject_t, count: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphReleaseUserObject)(graph.cast(), object.cast(), count));
    hipSuccess
}
