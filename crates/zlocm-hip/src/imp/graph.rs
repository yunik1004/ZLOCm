//! Graphs, as CUDA graphs: graphs, nodes and executable graphs are CUDA's handles, and node types, instantiation
//! flags and results, update results, user-object flags and kernel node attributes have CUDA's numbers. Kernel
//! nodes run the kernel's translation with the parameters a launch would have; memcpy and memset nodes take
//! CUDA's descriptors. CUDA copies kernel parameters when it takes a node's, so the HIP parameters of kernel and
//! memcpy nodes are kept to be read back.

use super::copy::{parms_3d, per_thread};
use super::ctx::{self, cu, tri};
use crate::kernel::{self, Args, Function, Prepared};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void};
use std::sync::Mutex;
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

/// A kernel node's CUDA parameters, with what they point at.
struct KernelNode {
    prepared: Prepared,
    /// Pointers into `prepared`, set by `cuda` once it no longer moves.
    params: [*mut c_void; 3],
}

impl KernelNode {
    fn new(p: &hipKernelNodeParams) -> Result<KernelNode, hipError_t> {
        // The function is a host stub, or (as HIP also takes) a module function handle.
        let l = match Function::of_handle(p.func) {
            Some(f) => f.program.load(&f.name)?,
            None => {
                let (program, name) = kernel::find(p.func)?;
                program.load(&name)?
            }
        };
        let args = match (p.kernelParams.is_null(), p.extra.is_null()) {
            (false, _) => Args::Pointers(p.kernelParams),
            (true, false) => Args::Extra(p.extra),
            (true, true) => Args::Pointers(std::ptr::null_mut()),
        };
        let prepared = kernel::prepare(&l, p.gridDim, p.blockDim, p.sharedMemBytes, args, 0)?;
        Ok(KernelNode { prepared, params: [std::ptr::null_mut(); 3] })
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
        dst: p.dst as usize as u64,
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

/// The device address `offset` bytes into a symbol's variable, with `count` bytes in range.
fn symbol_at(symbol: *const c_void, count: usize, offset: usize) -> Result<*mut c_void, hipError_t> {
    let (addr, size) = kernel::symbol(symbol)?;
    if offset.checked_add(count).is_none_or(|end| end > size) {
        return Err(hipErrorInvalidValue);
    }
    Ok((addr as usize + offset) as *mut c_void)
}

fn current_context(d: &zlocm_cuda::Driver) -> Result<zlocm_cuda::CUcontext, hipError_t> {
    ctx::primary(d, ctx::current())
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
    cu!((d.cuGraphGetNodes)(graph.cast(), nodes.as_mut_ptr(), &mut n));
    cu!((d.cuGraphDestroy)(graph.cast()));
    if let Some(m) = SAVED.lock().unwrap().as_mut() {
        for node in &nodes[..n] {
            m.remove(&(*node as usize));
        }
    }
    hipSuccess
}

pub unsafe fn hipGraphClone(pGraphClone: *mut hipGraph_t, originalGraph: hipGraph_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphClone)(pGraphClone.cast(), originalGraph.cast()));
    // Kernel and memcpy nodes of the clone have the originals' HIP parameters.
    let mut n = 0;
    cu!((d.cuGraphGetNodes)(originalGraph.cast(), std::ptr::null_mut(), &mut n));
    let mut nodes = vec![std::ptr::null_mut(); n];
    cu!((d.cuGraphGetNodes)(originalGraph.cast(), nodes.as_mut_ptr(), &mut n));
    for node in nodes {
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
    let c = k.cuda();
    cu!((d.cuGraphAddKernelNode)(pGraphNode.cast(), graph.cast(), pDependencies.cast(), numDependencies, &c));
    save(unsafe { *pGraphNode }, Saved::Kernel(*p));
    hipSuccess
}

/// The parameters given for the node; for a node HIP did not make (a captured launch), CUDA's dimensions with no
/// function.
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
    let p = hipKernelNodeParams {
        blockDim: dim3 { x: c.block_dim_x, y: c.block_dim_y, z: c.block_dim_z },
        extra: std::ptr::null_mut(),
        func: std::ptr::null_mut(),
        gridDim: dim3 { x: c.grid_dim_x, y: c.grid_dim_y, z: c.grid_dim_z },
        kernelParams: std::ptr::null_mut(),
        sharedMemBytes: c.shared_mem_bytes,
    };
    *pNodeParams = p;
    hipSuccess
}

pub unsafe fn hipGraphKernelNodeSetParams(
    node: hipGraphNode_t,
    pNodeParams: Option<&hipKernelNodeParams>,
) -> hipError_t {
    let Some(p) = pNodeParams else { return hipErrorInvalidValue };
    let mut k = tri!(KernelNode::new(p));
    let d = tri!(ctx::bind());
    let c = k.cuda();
    cu!((d.cuGraphKernelNodeSetParams)(node.cast(), &c));
    save(node, Saved::Kernel(*p));
    hipSuccess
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
    let c = tri!(current_context(d));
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
    let src = tri!(symbol_at(symbol, count, offset));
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
    let dst = tri!(symbol_at(symbol, count, offset));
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
        // A captured copy: HIP cannot say which of its arguments were arrays.
        _ => hipErrorInvalidValue,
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
    let src = tri!(symbol_at(symbol, count, offset));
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
    let dst = tri!(symbol_at(symbol, count, offset));
    unsafe { hipGraphMemcpyNodeSetParams1D(node, dst, src, count, kind) }
}

pub unsafe fn hipGraphExecMemcpyNodeSetParams(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    pNodeParams: *mut hipMemcpy3DParms,
) -> hipError_t {
    let Some(p) = (unsafe { pNodeParams.as_ref() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(current_context(d));
    cu!((d.cuGraphExecMemcpyNodeSetParams)(hGraphExec.cast(), node.cast(), &parms_3d(p), c));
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
    let src = tri!(symbol_at(symbol, count, offset));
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
    let dst = tri!(symbol_at(symbol, count, offset));
    unsafe { hipGraphExecMemcpyNodeSetParams1D(hGraphExec, node, dst, src, count, kind) }
}

pub unsafe fn hipDrvGraphAddMemcpyNode(
    phGraphNode: *mut hipGraphNode_t,
    hGraph: hipGraph_t,
    dependencies: *const hipGraphNode_t,
    numDependencies: usize,
    copyParams: Option<&HIP_MEMCPY3D>,
    _ctx: hipCtx_t,
) -> hipError_t {
    let Some(p) = copyParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(current_context(d));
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
    hipSuccess
}

pub unsafe fn hipDrvGraphExecMemcpyNodeSetParams(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    copyParams: Option<&HIP_MEMCPY3D>,
    _ctx: hipCtx_t,
) -> hipError_t {
    let Some(p) = copyParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(current_context(d));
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
    let Some(p) = pMemsetParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(current_context(d));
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

pub unsafe fn hipDrvGraphAddMemsetNode(
    phGraphNode: *mut hipGraphNode_t,
    hGraph: hipGraph_t,
    dependencies: *const hipGraphNode_t,
    numDependencies: usize,
    memsetParams: Option<&hipMemsetParams>,
    _ctx: hipCtx_t,
) -> hipError_t {
    unsafe { hipGraphAddMemsetNode(phGraphNode, hGraph, dependencies, numDependencies, memsetParams) }
}

pub unsafe fn hipGraphMemsetNodeGetParams(node: hipGraphNode_t, pNodeParams: *mut hipMemsetParams) -> hipError_t {
    let Some(out) = (unsafe { pNodeParams.as_mut() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    // SAFETY: CUDA fills the struct; zero is a valid value of every field.
    let mut c: MemsetNodeParams = unsafe { std::mem::zeroed() };
    cu!((d.cuGraphMemsetNodeGetParams)(node.cast(), &mut c));
    *out = hipMemsetParams {
        dst: c.dst as usize as *mut c_void,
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
    let Some(p) = pNodeParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let c = tri!(current_context(d));
    cu!((d.cuGraphExecMemsetNodeSetParams)(hGraphExec.cast(), node.cast(), &memset_params(p), c));
    hipSuccess
}

pub unsafe fn hipDrvGraphExecMemsetNodeSetParams(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    memsetParams: Option<&hipMemsetParams>,
    _ctx: hipCtx_t,
) -> hipError_t {
    unsafe { hipGraphExecMemsetNodeSetParams(hGraphExec, hNode, memsetParams) }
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
    cu!((d.cuGraphHostNodeGetParams)(node.cast(), pNodeParams.cast()));
    hipSuccess
}

pub unsafe fn hipGraphHostNodeSetParams(node: hipGraphNode_t, pNodeParams: *const hipHostNodeParams) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphHostNodeSetParams)(node.cast(), pNodeParams.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExecHostNodeSetParams(
    hGraphExec: hipGraphExec_t,
    node: hipGraphNode_t,
    pNodeParams: *const hipHostNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExecHostNodeSetParams)(hGraphExec.cast(), node.cast(), pNodeParams.cast()));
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
    hipSuccess
}

/// `hipMemAllocNodeParams` is `CUDA_MEM_ALLOC_NODE_PARAMS`: pool properties of the same size (HIP's reserved
/// bytes are CUDA's usage and reserved, zero), access descriptors, size and the address CUDA writes.
pub unsafe fn hipGraphAddMemAllocNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    pNodeParams: Option<&mut hipMemAllocNodeParams>,
) -> hipError_t {
    let Some(pNodeParams) = pNodeParams else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddMemAllocNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        std::ptr::from_mut(pNodeParams).cast()
    ));
    hipSuccess
}

pub unsafe fn hipGraphMemAllocNodeGetParams(
    node: hipGraphNode_t,
    pNodeParams: *mut hipMemAllocNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphMemAllocNodeGetParams)(node.cast(), pNodeParams.cast()));
    hipSuccess
}

pub unsafe fn hipGraphAddMemFreeNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    dev_ptr: *mut c_void,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddMemFreeNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        dev_ptr as usize as u64
    ));
    hipSuccess
}

pub unsafe fn hipDrvGraphAddMemFreeNode(
    phGraphNode: *mut hipGraphNode_t,
    hGraph: hipGraph_t,
    dependencies: *const hipGraphNode_t,
    numDependencies: usize,
    dptr: hipDeviceptr_t,
) -> hipError_t {
    unsafe { hipGraphAddMemFreeNode(phGraphNode, hGraph, dependencies, numDependencies, dptr) }
}

/// Writes the address the node frees to `dev_ptr`, which points at a pointer.
pub unsafe fn hipGraphMemFreeNodeGetParams(node: hipGraphNode_t, dev_ptr: *mut c_void) -> hipError_t {
    if dev_ptr.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuGraphMemFreeNodeGetParams)(node.cast(), dev_ptr.cast()));
    hipSuccess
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

pub unsafe fn hipGraphNodeSetParams(node: hipGraphNode_t, nodeParams: *mut hipGraphNodeParams) -> hipError_t {
    let Some(p) = (unsafe { nodeParams.as_mut() }) else { return hipErrorInvalidValue };
    // SAFETY: the type says which member of the union is set.
    unsafe {
        let u = &mut p.__bindgen_anon_1;
        match p.type_ {
            hipGraphNodeTypeKernel => hipGraphKernelNodeSetParams(node, Some(&u.kernel)),
            hipGraphNodeTypeMemcpy => hipGraphMemcpyNodeSetParams(node, Some(&u.memcpy.copyParams)),
            hipGraphNodeTypeMemset => hipGraphMemsetNodeSetParams(node, Some(&u.memset)),
            hipGraphNodeTypeHost => hipGraphHostNodeSetParams(node, &u.host),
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
    if let Some(m) = SAVED.lock().unwrap().as_mut() {
        m.remove(&(node as usize));
    }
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

pub unsafe fn hipGraphInstantiateWithFlags(
    pGraphExec: Option<&mut hipGraphExec_t>,
    graph: hipGraph_t,
    flags: c_ulonglong,
) -> hipError_t {
    let Some(pGraphExec) = pGraphExec else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuGraphInstantiateWithFlags)(std::ptr::from_mut(pGraphExec).cast(), graph.cast(), flags));
    hipSuccess
}

pub unsafe fn hipGraphInstantiateWithParams(
    pGraphExec: *mut hipGraphExec_t,
    graph: hipGraph_t,
    instantiateParams: *mut hipGraphInstantiateParams,
) -> hipError_t {
    let Some(p) = (unsafe { instantiateParams.as_mut() }) else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let mut c = InstantiateParams {
        flags: p.flags,
        upload_stream: p.uploadStream.cast(),
        err_node_out: std::ptr::null_mut(),
        result_out: 0,
    };
    let r = unsafe { (d.cuGraphInstantiateWithParams)(pGraphExec.cast(), graph.cast(), &mut c) };
    p.errNode_out = c.err_node_out.cast();
    p.result_out = c.result_out as hipGraphInstantiateResult;
    ctx::hip(r)
}

pub unsafe fn hipGraphExecGetFlags(graphExec: hipGraphExec_t, flags: *mut c_ulonglong) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExecGetFlags)(graphExec.cast(), flags.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExecUpdate(
    hGraphExec: hipGraphExec_t,
    hGraph: hipGraph_t,
    hErrorNode_out: *mut hipGraphNode_t,
    updateResult_out: *mut hipGraphExecUpdateResult,
) -> hipError_t {
    let d = tri!(ctx::bind());
    let mut info =
        ExecUpdateResultInfo { result: 0, error_node: std::ptr::null_mut(), error_from_node: std::ptr::null_mut() };
    let r = unsafe { (d.cuGraphExecUpdate_v2)(hGraphExec.cast(), hGraph.cast(), &mut info) };
    if !hErrorNode_out.is_null() {
        unsafe { hErrorNode_out.write(info.error_node.cast()) };
    }
    if !updateResult_out.is_null() {
        unsafe { updateResult_out.write(info.result as hipGraphExecUpdateResult) };
    }
    ctx::hip(r)
}

pub unsafe fn hipGraphExecDestroy(graphExec: hipGraphExec_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExecDestroy)(graphExec.cast()));
    hipSuccess
}

pub unsafe fn hipGraphLaunch(graphExec: hipGraphExec_t, stream: hipStream_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphLaunch)(graphExec.cast(), stream.cast()));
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
