//! Graphs, as CUDA graphs: graphs, nodes and executable graphs are CUDA's handles, and node types, instantiation
//! flags and results, update results, user-object flags and kernel node attributes have CUDA's numbers. Kernel
//! nodes run the kernel's translation with the parameters a launch would have; memcpy and memset nodes take
//! CUDA's descriptors. CUDA copies kernel parameters when it takes a node's, so the HIP parameters of kernel and
//! memcpy nodes are kept to be read back.

use super::conv::{dptr, hip_ptr, per_thread};
use super::copy::parms_3d;
use super::ctx::{self, cu, tri};
use super::graph_resources;
use crate::kernel::{self, Args, Prepared, Program};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use zlocm_cuda::{CUgraphNode, ExecUpdateResultInfo, InstantiateParams, KernelNodeParams, MemsetNodeParams};
use zlocm_hip_sys::*;

/// HIP parameters of a node, as given.
#[derive(Clone, Copy)]
enum Saved {
    Kernel(hipKernelNodeParams),
    Memcpy(hipMemcpy3DParms),
}

// SAFETY: the saved parameters are plain values; their pointers are only handed back to the caller.
unsafe impl Send for Saved {}

static SAVED: Mutex<Option<HashMap<usize, Saved>>> = Mutex::new(None);

fn save(node: hipGraphNode_t, s: Saved) {
    SAVED.lock().unwrap().get_or_insert_with(HashMap::new).insert(node as usize, s);
}

fn saved(node: hipGraphNode_t) -> Option<Saved> {
    SAVED.lock().unwrap().as_ref()?.get(&(node as usize)).copied()
}

/// Drops what was saved of `nodes`: they are gone, or their parameters were set another way.
fn forget(nodes: &[CUgraphNode]) {
    if let Some(m) = SAVED.lock().unwrap().as_mut() {
        for node in nodes {
            m.remove(&(*node as usize));
        }
    }
    let mut pointers = ARG_POINTERS.lock().unwrap();
    for node in nodes {
        pointers.remove(&(*node as usize));
    }
}

/// A kernel node's CUDA parameters, with what they point at.
struct KernelNode {
    prepared: Prepared,
    /// Pointers into `prepared`, set by `cuda` once it no longer moves.
    params: [*mut c_void; 4],
}

impl KernelNode {
    fn new(p: &hipKernelNodeParams) -> Result<KernelNode, hipError_t> {
        // The function is a host stub, or (as HIP also takes) a module function handle.
        let l = kernel::loaded(p.func)?;
        let args = Args::new(p.kernelParams, p.extra);
        let prepared = kernel::prepare(&l, p.gridDim, p.blockDim, p.sharedMemBytes, args, 0)?;
        Ok(KernelNode { prepared, params: [std::ptr::null_mut(); 4] })
    }

    fn cuda(&mut self) -> KernelNodeParams {
        self.params = self.prepared.params();
        let p = &self.prepared;
        KernelNodeParams {
            func: p.func,
            grid_dim_x: p.grid.x,
            grid_dim_y: p.grid.y,
            grid_dim_z: p.grid.z,
            block_dim_x: p.threads,
            block_dim_y: 1,
            block_dim_z: 1,
            shared_mem_bytes: p.lds,
            kernel_params: self.params.as_mut_ptr(),
            extra: std::ptr::null_mut(),
        }
    }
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

pub unsafe fn hipGraphDestroy(graph: hipGraph_t) -> hipError_t {
    let d = tri!(ctx::bind());
    // Its nodes' HIP parameters go with it (CUDA may reuse the nodes' addresses).
    let mut n = 0;
    cu!((d.cuGraphGetNodes)(graph.cast(), std::ptr::null_mut(), &mut n));
    let mut nodes = vec![std::ptr::null_mut(); n];
    // CUDA refuses a buffer for no nodes.
    if n > 0 {
        cu!((d.cuGraphGetNodes)(graph.cast(), nodes.as_mut_ptr(), &mut n));
    }
    cu!((d.cuGraphDestroy)(graph.cast()));
    forget(&nodes[..n]);
    super::graphmem::graph_destroyed(graph);
    hipSuccess
}

pub unsafe fn hipGraphClone(pGraphClone: *mut hipGraph_t, originalGraph: hipGraph_t) -> hipError_t {
    let d = tri!(ctx::bind());
    // Read the source nodes before creating a clone. An empty graph needs only the count query.
    let mut n = 0;
    cu!((d.cuGraphGetNodes)(originalGraph.cast(), std::ptr::null_mut(), &mut n));
    let mut nodes = vec![std::ptr::null_mut(); n];
    if n > 0 {
        cu!((d.cuGraphGetNodes)(originalGraph.cast(), nodes.as_mut_ptr(), &mut n));
    }
    cu!((d.cuGraphClone)(pGraphClone.cast(), originalGraph.cast()));
    super::graphmem::graph_cloned(originalGraph, unsafe { *pGraphClone });
    // Kernel and memcpy nodes of the clone have the originals' HIP parameters.
    for &node in &nodes[..n] {
        if let Some(s) = saved(node.cast()) {
            let mut copy = std::ptr::null_mut();
            if unsafe { (d.cuGraphNodeFindInClone)(&mut copy, node, (*pGraphClone).cast()) } == 0 {
                save(copy.cast(), s);
            }
        }
    }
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
    let mut k = tri!(KernelNode::new(p));
    let d = tri!(ctx::bind());
    let hold = tri!(graph_resources::retain(d, graph.cast(), k.prepared.owner()));
    let c = k.cuda();
    cu!((d.cuGraphAddKernelNode)(pGraphNode.cast(), graph.cast(), pDependencies.cast(), numDependencies, &c));
    hold.commit();
    save(unsafe { *pGraphNode }, Saved::Kernel(*p));
    hipSuccess
}

/// The parameters given for the node; for a node HIP did not make (a captured launch), those of the launch, as
/// CLR's captured node keeps them: its function (host stub or function handle), sizes and explicit arguments.
pub unsafe fn hipGraphKernelNodeGetParams(
    node: hipGraphNode_t,
    pNodeParams: Option<&mut hipKernelNodeParams>,
) -> hipError_t {
    let Some(pNodeParams) = pNodeParams else { return hipErrorInvalidValue };
    if let Some(Saved::Kernel(p)) = saved(node) {
        *pNodeParams = p;
        return hipSuccess;
    }
    let d = tri!(ctx::bind());
    // SAFETY: CUDA fills the struct; zero is a valid value of every field.
    let mut c: KernelNodeParams = unsafe { std::mem::zeroed() };
    cu!((d.cuGraphKernelNodeGetParams)(node.cast(), &mut c));
    let (func, kernel) = kernel::handle_of(c.func).map_or((std::ptr::null(), None), |(f, k)| (f, Some(k)));
    // The explicit arguments in CUDA's copy of the translation's kernarg bytes (its first parameter), which lives
    // as long as the node's parameters (as CLR's node keeps its copies).
    let mut kernel_params = std::ptr::null_mut();
    let mut grid = dim3 { x: c.grid_dim_x, y: c.grid_dim_y, z: c.grid_dim_z };
    let mut block = dim3 { x: c.block_dim_x, y: c.block_dim_y, z: c.block_dim_z };
    let mut shared = c.shared_mem_bytes;
    if let (Some(k), false) = (kernel, c.kernel_params.is_null()) {
        // SAFETY: CUDA's parameter list starts with the kernarg bytes and the dispatch packet, whose workgroup size,
        // grid size in work-items and LDS bytes are the launch's (the CUDA block is the translation's).
        let (kernarg, packet) = unsafe { (*c.kernel_params as *mut u8, *c.kernel_params.add(1) as *const u8) };
        let u16_at = |o: usize| unsafe { packet.add(o).cast::<u16>().read_unaligned() } as u32;
        let u32_at = |o: usize| unsafe { packet.add(o).cast::<u32>().read_unaligned() };
        block = dim3 { x: u16_at(4), y: u16_at(6), z: u16_at(8) };
        grid = dim3 {
            x: u32_at(12).div_ceil(block.x.max(1)),
            y: u32_at(16).div_ceil(block.y.max(1)),
            z: u32_at(20).div_ceil(block.z.max(1)),
        };
        shared = u32_at(28).saturating_sub(k.group_segment_fixed_size);
        let args: Vec<usize> =
            k.args.iter().filter(|a| !a.hidden()).map(|a| unsafe { kernarg.add(a.offset as usize) } as usize).collect();
        let mut all = ARG_POINTERS.lock().unwrap();
        let list = all.entry(node as usize).or_default();
        *list = args;
        // Addresses as pointers, which they have the layout of.
        kernel_params = list.as_mut_ptr().cast();
    }
    let p = hipKernelNodeParams {
        blockDim: block,
        extra: std::ptr::null_mut(),
        func: func as *mut c_void,
        gridDim: grid,
        kernelParams: kernel_params,
        sharedMemBytes: shared,
    };
    *pNodeParams = p;
    hipSuccess
}

/// The lists of argument pointers handed out for kernel nodes HIP did not make, by node.
static ARG_POINTERS: Mutex<std::collections::BTreeMap<usize, Vec<usize>>> =
    Mutex::new(std::collections::BTreeMap::new());

pub unsafe fn hipGraphKernelNodeSetParams(
    node: hipGraphNode_t,
    pNodeParams: Option<&hipKernelNodeParams>,
) -> hipError_t {
    let Some(p) = pNodeParams else { return hipErrorInvalidValue };
    let mut k = tri!(KernelNode::new(p));
    let d = tri!(ctx::bind());
    // SAFETY: `node` is the caller's kernel graph node.
    let graph = tri!(unsafe { zlocm_cuda::containing_graph(d, node.cast()) }.transpose().map_err(ctx::hip));
    let hold = tri!(graph.map(|g| graph_resources::retain(d, g, k.prepared.owner())).transpose());
    let c = k.cuda();
    cu!((d.cuGraphKernelNodeSetParams)(node.cast(), &c));
    if let Some(hold) = hold {
        hold.commit();
    } else {
        k.prepared.keep_legacy_graph();
    }
    save(node, Saved::Kernel(*p));
    hipSuccess
}

type ExecOwners = Mutex<Vec<Arc<Program>>>;

/// Each executable owns a separate list of replacement programs for direct node edits. CUDA holds the list as a
/// user object, so old owners survive edits and the executable's queued work. The index only looks up that list.
static EXEC_OWNERS: Mutex<Option<HashMap<usize, Weak<ExecOwners>>>> = Mutex::new(None);

fn exec_owners(exec: hipGraphExec_t) -> Option<Arc<ExecOwners>> {
    EXEC_OWNERS.lock().unwrap_or_else(PoisonError::into_inner).as_ref()?.get(&(exec as usize))?.upgrade()
}

fn register_exec(exec: hipGraphExec_t, owners: &Arc<ExecOwners>) {
    EXEC_OWNERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(exec as usize, Arc::downgrade(owners));
}

pub unsafe fn hipGraphExecKernelNodeSetParams(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    pNodeParams: Option<&hipKernelNodeParams>,
) -> hipError_t {
    let Some(p) = pNodeParams else { return hipErrorInvalidValue };
    let mut k = tri!(KernelNode::new(p));
    let d = tri!(ctx::bind());
    let c = k.cuda();
    cu!((d.cuGraphExecKernelNodeSetParams)(hGraphExec.cast(), node.cast(), &c));
    if crate::profiler_ext::active() {
        crate::profiler_ext::update_kernel_node(hGraphExec, node.cast(), k.prepared.profile_hint());
    }
    if let Some(owners) = exec_owners(hGraphExec) {
        let owner = k.prepared.owner();
        let mut list = owners.lock().unwrap_or_else(PoisonError::into_inner);
        if !list.iter().any(|p| Arc::ptr_eq(p, &owner)) {
            list.push(owner);
        }
    } else {
        // An executable instantiated directly through CUDA has no user object that can own this program.
        k.prepared.keep_legacy_graph();
    }
    // The private clone inherits the executable's owner list and needs only the CUDA parameters.
    super::cumask::exec_changed(d, hGraphExec, node, |n| {
        // SAFETY: `n` is the clone's corresponding kernel node and `c` refers to live parameters.
        ctx::hip(unsafe { (d.cuGraphKernelNodeSetParams)(n.cast(), &c) })
    });
    hipSuccess
}

pub unsafe fn hipGraphKernelNodeGetAttribute(
    hNode: hipGraphNode_t,
    attr: hipLaunchAttributeID,
    value: *mut hipLaunchAttributeValue,
) -> hipError_t {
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
    cu!((d.cuGraphKernelNodeSetAttribute)(hNode.cast(), attr as c_int, value.cast()));
    hipSuccess
}

pub unsafe fn hipGraphKernelNodeCopyAttributes(hSrc: hipGraphNode_t, hDst: hipGraphNode_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphKernelNodeCopyAttributes)(hDst.cast(), hSrc.cast()));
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
    cu!((d.cuGraphExecChildGraphNodeSetParams)(hGraphExec.cast(), node.cast(), childGraph.cast()));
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
    cu!((d.cuGraphDestroyNode)(node.cast()));
    forget(&[node.cast()]);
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
    super::cumask::exec_enabled(d, hGraphExec, hNode, isEnabled != 0);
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
    let (_, k) = kernel::handle_of(c.func)?;
    if c.kernel_params.is_null() {
        return None;
    }
    // SAFETY: only a known translated kernel gets here. Its first two parameters are the used kernarg and packet.
    let (args, packet) = unsafe { (*c.kernel_params as *const u8, *c.kernel_params.add(1) as *const u8) };
    let mut packed = Vec::new();
    for a in k.args.iter().filter(|a| !a.hidden()) {
        packed.extend_from_slice(&a.size.to_ne_bytes());
        // SAFETY: metadata describes the parameter bytes CUDA copied from the translated launch.
        packed.extend_from_slice(unsafe { std::slice::from_raw_parts(args.add(a.offset as usize), a.size as usize) });
    }
    let block = std::array::from_fn::<_, 3, _>(|i| {
        // SAFETY: the dispatch packet holds the three original HIP block dimensions as u16.
        u32::from(unsafe { packet.add(4 + 2 * i).cast::<u16>().read_unaligned() })
    });
    Some(Hint {
        name: std::ffi::CString::new(k.name.as_str()).ok(),
        args: (!packed.is_empty()).then(|| packed.into_boxed_slice()),
        dims: Some([c.grid_dim_x, c.grid_dim_y, c.grid_dim_z, block[0], block[1], block[2]]),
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
    let owners = Arc::<ExecOwners>::default();
    // Only the executable and its internal clones inherit this reference.
    let _hold = tri!(graph_resources::retain(d, graph.cast(), owners.clone()));
    // CUDA's auto-free flag is for its own memory nodes; zlocm's are host nodes.
    let cuda_flags = flags & !(hipGraphInstantiateFlagAutoFreeOnLaunch as c_ulonglong);
    cu!((d.cuGraphInstantiateWithFlags)(std::ptr::from_mut(pGraphExec).cast(), graph.cast(), cuda_flags));
    register_exec(*pGraphExec, &owners);
    super::graphmem::instantiated(*pGraphExec, graph, flags);
    super::cumask::exec_instantiated(d, *pGraphExec, graph, cuda_flags);
    profile_graph(d, *pGraphExec, graph);
    hipSuccess
}

pub unsafe fn hipGraphInstantiateWithParams(
    pGraphExec: *mut hipGraphExec_t,
    graph: hipGraph_t,
    instantiateParams: *mut hipGraphInstantiateParams,
) -> hipError_t {
    let Some(p) = (unsafe { instantiateParams.as_mut() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    tri!(super::graphmem::may_instantiate(graph));
    let owners = Arc::<ExecOwners>::default();
    let hold = graph_resources::retain(d, graph.cast(), owners.clone());
    let mut c = InstantiateParams {
        flags: p.flags & !(hipGraphInstantiateFlagAutoFreeOnLaunch as u64),
        upload_stream: p.uploadStream.cast(),
        err_node_out: std::ptr::null_mut(),
        result_out: hipGraphInstantiateError as c_int,
    };
    let status = match &hold {
        // SAFETY: the caller's graph and executable output, and the CUDA parameter block above.
        Ok(_) => ctx::hip(unsafe { (d.cuGraphInstantiateWithParams)(pGraphExec.cast(), graph.cast(), &mut c) }),
        Err(e) => *e,
    };
    p.errNode_out = c.err_node_out.cast();
    p.result_out = c.result_out as hipGraphInstantiateResult;
    if status == hipSuccess {
        register_exec(unsafe { *pGraphExec }, &owners);
        super::graphmem::instantiated(unsafe { *pGraphExec }, graph, p.flags);
        super::cumask::exec_instantiated(d, unsafe { *pGraphExec }, graph, c.flags);
        profile_graph(d, unsafe { *pGraphExec }, graph);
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
    let owners = Arc::<ExecOwners>::default();
    let hold = graph_resources::retain(d, hGraph.cast(), owners.clone());
    let mut info = ExecUpdateResultInfo {
        result: hipGraphExecUpdateError as c_int,
        error_node: std::ptr::null_mut(),
        error_from_node: std::ptr::null_mut(),
    };
    let status = match &hold {
        // SAFETY: the caller's graph handles and writable result information.
        Ok(_) => ctx::hip(unsafe { (d.cuGraphExecUpdate_v2)(hGraphExec.cast(), hGraph.cast(), &mut info) }),
        Err(e) => *e,
    };
    if !hErrorNode_out.is_null() {
        unsafe { hErrorNode_out.write(info.error_node.cast()) };
    }
    if !updateResult_out.is_null() {
        unsafe { updateResult_out.write(info.result as hipGraphExecUpdateResult) };
    }
    if status == hipSuccess {
        register_exec(hGraphExec, &owners);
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
    if let Some(execs) = EXEC_OWNERS.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        execs.remove(&(graphExec as usize));
    }
    hipSuccess
}

/// A graph launched on a CU-masked stream (or with `ROC_GLOBAL_CU_MASK` set) runs its kernels on the stream's SM
/// partition, as CLR runs a graph's kernels on the launching stream's queue: an execution made with its kernels on
/// that partition (`imp::cumask::exec_for`). A launch into a capture is a node of the execution itself.
pub unsafe fn hipGraphLaunch(graphExec: hipGraphExec_t, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    let mut capturing = 0;
    // SAFETY: a stream of the current context, or a null or special one, which CUDA answers for.
    let captured = unsafe { (d.cuStreamIsCapturing)(stream.cast(), &mut capturing) } != 0 || capturing != 0;
    if captured {
        cu!((d.cuGraphLaunch)(graphExec.cast(), stream.cast()));
        super::graphmem::exec_captured(d, graphExec, stream.cast());
    } else {
        tri!(super::graphmem::before_launch(d, graphExec));
        let _profile = crate::profiler_ext::graph_launch(graphExec, stream.cast());
        tri!(ctx::check(super::cumask::launch(d, graphExec, stream.cast())));
    }
    hipSuccess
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
