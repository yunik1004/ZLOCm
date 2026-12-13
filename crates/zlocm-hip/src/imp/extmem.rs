//! External memory and semaphores (Vulkan, OpenGL and other APIs' objects shared by handle). HIP's descriptors and
//! parameters are CUDA's, with the same handle types, field for field; they pass through.

use super::ctx::{self, cu, tri};
use std::ffi::{c_uint, c_void};
use zlocm_hip_sys::*;

pub unsafe fn hipImportExternalMemory(
    extMem_out: Option<&mut hipExternalMemory_t>,
    memHandleDesc: *const hipExternalMemoryHandleDesc,
) -> hipError_t {
    let Some(extMem_out) = extMem_out else { return hipErrorInvalidValue };
    if memHandleDesc.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuImportExternalMemory)(std::ptr::from_mut(extMem_out).cast(), memHandleDesc.cast()));
    hipSuccess
}

pub unsafe fn hipExternalMemoryGetMappedBuffer(
    devPtr: Option<&mut *mut c_void>,
    extMem: hipExternalMemory_t,
    bufferDesc: *const hipExternalMemoryBufferDesc,
) -> hipError_t {
    let Some(devPtr) = devPtr else { return hipErrorInvalidValue };
    if bufferDesc.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    let mut p = 0;
    cu!((d.cuExternalMemoryGetMappedBuffer)(&mut p, extMem, bufferDesc.cast()));
    *devPtr = super::conv::hip_ptr(p);
    hipSuccess
}

pub unsafe fn hipDestroyExternalMemory(extMem: hipExternalMemory_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuDestroyExternalMemory)(extMem));
    hipSuccess
}

pub unsafe fn hipImportExternalSemaphore(
    extSem_out: Option<&mut hipExternalSemaphore_t>,
    semHandleDesc: *const hipExternalSemaphoreHandleDesc,
) -> hipError_t {
    let Some(extSem_out) = extSem_out else { return hipErrorInvalidValue };
    if semHandleDesc.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuImportExternalSemaphore)(std::ptr::from_mut(extSem_out).cast(), semHandleDesc.cast()));
    hipSuccess
}

pub unsafe fn hipDestroyExternalSemaphore(extSem: hipExternalSemaphore_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuDestroyExternalSemaphore)(extSem));
    hipSuccess
}

pub unsafe fn hipSignalExternalSemaphoresAsync(
    extSemArray: *const hipExternalSemaphore_t,
    paramsArray: *const hipExternalSemaphoreSignalParams,
    numExtSems: c_uint,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuSignalExternalSemaphoresAsync)(extSemArray.cast(), paramsArray.cast(), numExtSems, stream.cast()));
    hipSuccess
}

pub unsafe fn hipWaitExternalSemaphoresAsync(
    extSemArray: *const hipExternalSemaphore_t,
    paramsArray: *const hipExternalSemaphoreWaitParams,
    numExtSems: c_uint,
    stream: hipStream_t,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuWaitExternalSemaphoresAsync)(extSemArray.cast(), paramsArray.cast(), numExtSems, stream.cast()));
    hipSuccess
}

/// Graph nodes signalling and waiting on external semaphores: the node parameters are CUDA's as well.
pub unsafe fn hipGraphAddExternalSemaphoresSignalNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    nodeParams: *const hipExternalSemaphoreSignalNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddExternalSemaphoresSignalNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        nodeParams.cast()
    ));
    hipSuccess
}

pub unsafe fn hipGraphAddExternalSemaphoresWaitNode(
    pGraphNode: *mut hipGraphNode_t,
    graph: hipGraph_t,
    pDependencies: *const hipGraphNode_t,
    numDependencies: usize,
    nodeParams: *const hipExternalSemaphoreWaitNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphAddExternalSemaphoresWaitNode)(
        pGraphNode.cast(),
        graph.cast(),
        pDependencies.cast(),
        numDependencies,
        nodeParams.cast()
    ));
    hipSuccess
}

pub unsafe fn hipGraphExternalSemaphoresSignalNodeGetParams(
    hNode: hipGraphNode_t,
    params_out: *mut hipExternalSemaphoreSignalNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExternalSemaphoresSignalNodeGetParams)(hNode.cast(), params_out.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExternalSemaphoresSignalNodeSetParams(
    hNode: hipGraphNode_t,
    nodeParams: *const hipExternalSemaphoreSignalNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExternalSemaphoresSignalNodeSetParams)(hNode.cast(), nodeParams.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExternalSemaphoresWaitNodeGetParams(
    hNode: hipGraphNode_t,
    params_out: *mut hipExternalSemaphoreWaitNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExternalSemaphoresWaitNodeGetParams)(hNode.cast(), params_out.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExternalSemaphoresWaitNodeSetParams(
    hNode: hipGraphNode_t,
    nodeParams: *const hipExternalSemaphoreWaitNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExternalSemaphoresWaitNodeSetParams)(hNode.cast(), nodeParams.cast()));
    hipSuccess
}

pub unsafe fn hipGraphExecExternalSemaphoresSignalNodeSetParams(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    nodeParams: *const hipExternalSemaphoreSignalNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExecExternalSemaphoresSignalNodeSetParams)(hGraphExec.cast(), hNode.cast(), nodeParams.cast()));
    super::cumask::exec_changed(d, hGraphExec, hNode, |n| unsafe {
        hipGraphExternalSemaphoresSignalNodeSetParams(n, nodeParams)
    });
    hipSuccess
}

pub unsafe fn hipGraphExecExternalSemaphoresWaitNodeSetParams(
    hGraphExec: hipGraphExec_t,
    hNode: hipGraphNode_t,
    nodeParams: *const hipExternalSemaphoreWaitNodeParams,
) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuGraphExecExternalSemaphoresWaitNodeSetParams)(hGraphExec.cast(), hNode.cast(), nodeParams.cast()));
    super::cumask::exec_changed(d, hGraphExec, hNode, |n| unsafe {
        hipGraphExternalSemaphoresWaitNodeSetParams(n, nodeParams)
    });
    hipSuccess
}
