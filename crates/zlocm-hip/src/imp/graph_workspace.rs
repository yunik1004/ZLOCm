//! Storage for the software barriers of explicit cooperative cluster nodes.

use super::ctx;
use super::graph_resources::{self, GraphClone};
use crate::kernel::{Prepared, Program};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use std::sync::{Arc, Mutex, Weak};
use zlocm_cuda::{CUcontext, CUgraph, CUgraphExec, CUgraphNode, Driver, KernelNodeParams};
use zlocm_hip_sys::*;

const BYTES_PER_CLUSTER: usize = size_of::<u64>();

#[derive(Clone, Copy)]
struct Layout {
    pointer: usize,
    groups: u32,
    device: c_int,
    context: usize,
}

// CUDA preserves a kernel's function handle when cloning a node, including nodes in a child graph.
type LayoutRegistry = HashMap<usize, (Weak<Program>, Layout)>;
static LAYOUTS: Mutex<Option<LayoutRegistry>> = Mutex::new(None);

pub(super) fn remember(d: &Driver, kernel: &Prepared) -> Result<(), hipError_t> {
    let Some((pointer, groups)) = kernel.graph_cluster_layout() else { return Ok(()) };
    let mut context = null_mut();
    // SAFETY: a valid context output. Preparing the kernel already bound its context.
    ctx::check(unsafe { (d.cuCtxGetCurrent)(&mut context) })?;
    let owner = kernel.owner();
    let mut layouts = LAYOUTS.lock().unwrap();
    let layouts = layouts.get_or_insert_with(HashMap::new);
    layouts.retain(|_, (owner, _)| owner.strong_count() != 0);
    layouts.insert(
        kernel.func as usize,
        (Arc::downgrade(&owner), Layout { pointer, groups, device: ctx::current(), context: context as usize }),
    );
    Ok(())
}

struct InContext<'a>(&'a Driver);

impl<'a> InContext<'a> {
    fn push(d: &'a Driver, context: usize) -> Result<Self, hipError_t> {
        // SAFETY: the translation and its context are kept by the graph.
        ctx::check(unsafe { (d.cuCtxPushCurrent_v2)(context as CUcontext) })?;
        Ok(Self(d))
    }
}

impl Drop for InContext<'_> {
    fn drop(&mut self) {
        // SAFETY: this owner pushed a context on this thread.
        unsafe { (self.0.cuCtxPopCurrent_v2)(&mut null_mut()) };
    }
}

pub(super) struct Scratch {
    pub(super) address: u64,
    context: usize,
}

impl Scratch {
    fn new(d: &Driver, layout: Layout, bytes: usize) -> Result<Self, hipError_t> {
        let _context = InContext::push(d, layout.context)?;
        let _mode = ctx::RelaxedCapture::new(ctx::initialized()?);
        let mut address = 0;
        // SAFETY: writable address of a private allocation for an executable that may launch on several streams.
        ctx::check(unsafe { (d.cuMemAlloc_v2)(&mut address, bytes) })?;
        let scratch = Self { address, context: layout.context };
        let mut stream = null_mut();
        // SAFETY: this private nonblocking stream initializes only its own allocation.
        ctx::check(unsafe { (d.cuStreamCreate)(&mut stream, hipStreamNonBlocking) })?;
        let status = unsafe {
            ctx::check((d.cuMemsetD8Async)(address, 0, bytes, stream))
                .and_then(|()| ctx::check((d.cuStreamSynchronize)(stream)))
        };
        // SAFETY: the stream is owned here and CUDA defers destruction until its pending work completes.
        unsafe { (d.cuStreamDestroy_v2)(stream) };
        status.map(|()| scratch)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Ok(d) = zlocm_cuda::driver()
            && let Ok(_context) = InContext::push(d, self.context)
        {
            // SAFETY: the graph user object is cleared after CUDA's last use of this allocation.
            unsafe { (d.cuMemFree_v2)(self.address) };
        }
    }
}

struct Kernel {
    node: CUgraphNode,
    params: KernelNodeParams,
    layout: Layout,
}

impl Kernel {
    fn from_node(d: &Driver, node: CUgraphNode) -> Result<Option<Self>, hipError_t> {
        // SAFETY: it is the caller's kernel node, and CUDA fills these parameters.
        let mut params: KernelNodeParams = unsafe { std::mem::zeroed() };
        ctx::check(unsafe { (d.cuGraphKernelNodeGetParams)(node, &mut params) })?;
        let layout = LAYOUTS.lock().unwrap().as_ref().and_then(|all| {
            let (owner, layout) = all.get(&(params.func as usize))?;
            (owner.strong_count() != 0).then_some(*layout)
        });
        let Some(layout) = layout else { return Ok(None) };
        if params.kernel_params.is_null() {
            return Ok(None);
        }
        // SAFETY: this is a registered translation. CUDA owns the original kernel's argument copies.
        let pointer = unsafe { (*params.kernel_params.add(layout.pointer)).cast::<u64>().read_unaligned() };
        // Stream capture already supplies a pointer bracketed by its own allocation and free nodes.
        Ok((pointer == 0).then_some(Self { node, params, layout }))
    }

    fn bytes(&self, d: &Driver, reserve_for_edit: bool) -> Result<usize, hipError_t> {
        let grid = [self.params.grid_dim_x, self.params.grid_dim_y, self.params.grid_dim_z];
        let clusters = grid.into_iter().map(u64::from).product::<u64>() / u64::from(self.layout.groups);
        let mut bytes = clusters as usize * BYTES_PER_CLUSTER;
        if reserve_for_edit {
            let _context = InContext::push(d, self.layout.context)?;
            let sms = ctx::attribute(self.layout.device, zlocm_cuda::attr::MULTIPROCESSOR_COUNT)?;
            let blocks = ctx::attribute(self.layout.device, zlocm_cuda::attr::MAX_BLOCKS_PER_MULTIPROCESSOR)?;
            // Even a later edit selecting a different wide shape cannot use more clusters than resident blocks.
            bytes = bytes.max(sms as usize * blocks as usize * BYTES_PER_CLUSTER);
        }
        Ok(bytes)
    }

    fn patch(&self, scratch: &Scratch, apply: impl FnOnce(&KernelNodeParams) -> i32) -> Result<(), hipError_t> {
        let mut params = self.params;
        let mut arguments = [null_mut(); 5];
        // SAFETY: this registered translation's descriptor contains `pointer + 1` entries; the target copies
        // these values before returning and the original graph node it reads from is not edited.
        arguments[..self.layout.pointer]
            .copy_from_slice(unsafe { std::slice::from_raw_parts(params.kernel_params, self.layout.pointer) });
        arguments[self.layout.pointer] = (&raw const scratch.address).cast_mut().cast::<c_void>();
        params.kernel_params = arguments.as_mut_ptr();
        ctx::check(apply(&params))
    }
}

pub(super) type Buffers = HashMap<usize, Scratch>;

/// The wide nodes reachable from a graph, while their original CUDA parameters remain valid.
pub(super) struct Plan {
    graph: CUgraph,
    kernels: Vec<Kernel>,
    children: Vec<(CUgraphNode, Plan)>,
}

impl Plan {
    pub(super) fn find(d: &Driver, graph: CUgraph) -> Result<Self, hipError_t> {
        let mut plan = Self { graph, kernels: Vec::new(), children: Vec::new() };
        if ctx::profile().family != zlocm_isa::Family::Gfx12 || LAYOUTS.lock().unwrap().is_none() {
            return Ok(plan);
        }
        for node in super::graph_nodes(d, graph.cast())? {
            let mut kind = 0;
            // SAFETY: the node belongs to this graph.
            ctx::check(unsafe { (d.cuGraphNodeGetType)(node, &mut kind) })?;
            match kind as hipGraphNodeType {
                hipGraphNodeTypeKernel => plan.kernels.extend(Kernel::from_node(d, node)?),
                hipGraphNodeTypeGraph => {
                    let child = Self::find(d, child_of(d, node)?)?;
                    if !child.is_empty() {
                        plan.children.push((node, child));
                    }
                }
                _ => {}
            }
        }
        Ok(plan)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.kernels.is_empty() && self.children.is_empty()
    }

    fn check_capacity(&self, d: &Driver, sms: u32) -> Result<(), hipError_t> {
        for kernel in &self.kernels {
            let p = &kernel.params;
            crate::kernel::check_cooperative_occupancy(
                d,
                p.func,
                crate::kernel::dim(p.grid_dim_x, p.grid_dim_y, p.grid_dim_z),
                p.block_dim_x,
                p.shared_mem_bytes,
                Some(sms),
            )?;
        }
        for (_, child) in &self.children {
            child.check_capacity(d, sms)?;
        }
        Ok(())
    }

    pub(super) fn buffers(&self, d: &Driver, reserve_for_edit: bool) -> Result<Buffers, hipError_t> {
        let mut buffers = HashMap::new();
        self.allocate_into(d, &mut buffers, reserve_for_edit)?;
        Ok(buffers)
    }

    fn allocate_into(&self, d: &Driver, buffers: &mut Buffers, reserve_for_edit: bool) -> Result<(), hipError_t> {
        for kernel in &self.kernels {
            let bytes = kernel.bytes(d, reserve_for_edit)?;
            buffers.insert(kernel.node as usize, Scratch::new(d, kernel.layout, bytes)?);
        }
        for (_, child) in &self.children {
            child.allocate_into(d, buffers, false)?;
        }
        Ok(())
    }

    pub(super) fn patch_exec(&self, d: &Driver, exec: CUgraphExec, buffers: &Buffers) -> Result<(), hipError_t> {
        for kernel in &self.kernels {
            kernel.patch(&buffers[&(kernel.node as usize)], |params| {
                // SAFETY: it is a node of the graph used to instantiate the executable.
                unsafe { (d.cuGraphExecKernelNodeSetParams)(exec, kernel.node, params) }
            })?;
        }
        for (node, child) in &self.children {
            let copy = child.patched_clone(d, buffers)?;
            // SAFETY: CUDA copies the child parameters before its temporary graph is destroyed.
            ctx::check(unsafe { (d.cuGraphExecChildGraphNodeSetParams)(exec, *node, copy.graph as CUgraph) })?;
        }
        Ok(())
    }

    pub(super) fn patched_clone(&self, d: &Driver, buffers: &Buffers) -> Result<GraphClone, hipError_t> {
        let mut copy = null_mut();
        // SAFETY: the caller owns the live source graph and the output is writable.
        ctx::check(unsafe { (d.cuGraphClone)(&mut copy, self.graph) })?;
        let owned = GraphClone { device: ctx::current(), graph: copy as usize };
        self.patch_clone(d, copy, buffers)?;
        Ok(owned)
    }

    fn patch_clone(&self, d: &Driver, copy: CUgraph, buffers: &Buffers) -> Result<(), hipError_t> {
        for kernel in &self.kernels {
            let node = in_clone(d, copy, kernel.node)?;
            kernel.patch(&buffers[&(kernel.node as usize)], |params| {
                // SAFETY: this is the clone's counterpart to the source kernel.
                unsafe { (d.cuGraphKernelNodeSetParams)(node, params) }
            })?;
        }
        for (node, child) in &self.children {
            child.patch_clone(d, child_of(d, in_clone(d, copy, *node)?)?, buffers)?;
        }
        Ok(())
    }
}

fn child_of(d: &Driver, node: CUgraphNode) -> Result<CUgraph, hipError_t> {
    let mut child = null_mut();
    // SAFETY: the node is a child graph node and the output lives through the call.
    ctx::check(unsafe { (d.cuGraphChildGraphNodeGetGraph)(node, &mut child) })?;
    Ok(child)
}

fn in_clone(d: &Driver, copy: CUgraph, node: CUgraphNode) -> Result<CUgraphNode, hipError_t> {
    let mut mapped = null_mut();
    // SAFETY: CUDA resolves a node of the original to its copy.
    ctx::check(unsafe { (d.cuGraphNodeFindInClone)(&mut mapped, node, copy) })?;
    Ok(mapped)
}

pub(super) fn original_node(d: &Driver, graph: CUgraph, copy: CUgraph, error: CUgraphNode) -> Option<CUgraphNode> {
    if error.is_null() {
        return None;
    }
    for original in super::graph_nodes(d, graph.cast()).ok()? {
        let cloned = in_clone(d, copy, original).ok()?;
        if cloned == error {
            return Some(original);
        }
        if let (Some(a), Some(b)) = (super::embedded_graph(d, original), super::embedded_graph(d, cloned))
            && let Some(original) = original_node(d, a, b, error)
        {
            return Some(original);
        }
    }
    None
}

/// Patches a privately owned copy of a graph and attaches fresh allocations to it for the new executable.
pub(super) fn attach(d: &Driver, original: CUgraph, copy: CUgraph, sms: Option<u32>) -> Result<(), hipError_t> {
    let plan = Plan::find(d, original)?;
    if !plan.is_empty() {
        if let Some(sms) = sms {
            plan.check_capacity(d, sms)?;
        }
        let buffers = plan.buffers(d, false)?;
        plan.patch_clone(d, copy, &buffers)?;
        graph_resources::retain(d, copy, buffers)?.commit();
    }
    Ok(())
}
