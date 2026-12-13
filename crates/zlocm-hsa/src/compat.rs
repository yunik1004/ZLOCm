//! Extensions added in ROCm 7.14.1. ABI types follow the SDK's hsa_ext_amd.h and hsa_ext_image.h.

use crate::entry::call;
use crate::runtime::{Agent, agent, is_open};
use crate::{batch, ext, queue, signal};
use std::collections::BTreeMap;
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_hsa_sys::*;

macro_rules! entry {
    ($name:ident($($arg:ident: $ty:ty),* $(,)?) $body:block) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> hsa_status_t {
            call(stringify!($name), || $body)
        }
    };
}

entry!(hsa_amd_agent_preload(handle: hsa_agent_t, flags: u64) {
    is_open!();
    let a = agent!(handle);
    let Some(device) = a.device() else { return HSA_STATUS_ERROR_INVALID_AGENT };
    // HSA's system clock is already shared with the host. HIP's stream creation preloads the primary
    // context used by the copy backend when the caller requests blit initialization.
    if flags & 2 != 0 {
        return HSA_STATUS_SUCCESS;
    }
    match crate::hip::on_device(device, |h| {
        let mut stream = null_mut();
        // SAFETY: both HIP calls use the stream that is created here.
        let status = unsafe { (h.hipStreamCreateWithFlags)(&mut stream, zlocm_hip_sys::hipStreamNonBlocking) };
        if status == zlocm_hip_sys::hipSuccess {
            unsafe { (h.hipStreamDestroy)(stream) }
        } else {
            status
        }
    }) {
        Ok(zlocm_hip_sys::hipSuccess) => HSA_STATUS_SUCCESS,
        _ => HSA_STATUS_ERROR_OUT_OF_RESOURCES,
    }
});

entry!(hsa_amd_signal_get_event_id(handle: hsa_signal_t, event_id: *mut u32) {
    is_open!();
    if event_id.is_null() || signal::of(handle).is_none() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller supplies one output. ZLOCm signals are software-backed, which ROCr represents as ID 0.
    unsafe { event_id.write(0) };
    HSA_STATUS_SUCCESS
});

type Callback = unsafe extern "C" fn(hsa_status_t, *mut hsa_queue_t, *mut c_void);

entry!(hsa_amd_counted_queue_acquire(
    handle: hsa_agent_t, kind: hsa_queue_type_t, priority: hsa_amd_queue_priority_t,
    _callback: Option<Callback>, _data: *mut c_void, _flags: u64, queue: *mut *mut hsa_queue_t
) {
    is_open!();
    if queue.is_null() || priority > HSA_AMD_QUEUE_PRIORITY_HIGH {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if kind != HSA_QUEUE_TYPE_MULTI {
        return HSA_STATUS_ERROR_INVALID_QUEUE_CREATION;
    }
    if agent!(handle).device().is_none() {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    // Counted queues share an AMD hardware ring and require distinct, trackable references to it.
    HSA_STATUS_ERROR_INVALID_QUEUE_CREATION
});

entry!(hsa_amd_counted_queue_release(_queue: *mut hsa_queue_t) {
    is_open!();
    // No counted hardware queue can be acquired on this backend.
    HSA_STATUS_ERROR_INVALID_ARGUMENT
});

#[repr(C)]
struct ComputeQueue {
    cu_mask: *const u32,
    queue_type: hsa_queue_type32_t,
    private_segment_size: u32,
    cu_mask_count: u32,
    reserved: [u32; 3],
}

#[repr(C)]
pub struct QueueDescriptor {
    version: u16,
    flags: u16,
    engine_type: u8,
    reserved_header: [u8; 3],
    queue_size_bytes: u32,
    priority: hsa_amd_queue_priority_t,
    callback: Option<Callback>,
    callback_data: *mut c_void,
    queue: *mut hsa_queue_t,
    // The SDK union's other variants have the same size and no greater alignment than this arm.
    compute: ComputeQueue,
    traffic_class: u32,
    reserved: [u8; 20],
}

fn create_queue(handle: hsa_agent_t, desc: &mut QueueDescriptor) -> hsa_status_t {
    desc.queue = null_mut();
    if desc.version != 1
        || desc.reserved_header != [0; 3]
        || desc.priority > HSA_AMD_QUEUE_PRIORITY_HIGH
        || !desc.queue_size_bytes.is_power_of_two()
        || desc.traffic_class != 0
        || desc.reserved != [0; 20]
        || desc.engine_type > 2
    {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if desc.engine_type != 0 || desc.flags != 0 {
        return HSA_STATUS_ERROR_INVALID_QUEUE_CREATION;
    }
    let compute = &desc.compute;
    if compute.reserved != [0; 3]
        || compute.queue_type > HSA_QUEUE_TYPE_COOPERATIVE
        || !desc.queue_size_bytes.is_multiple_of(64)
        || !compute.cu_mask_count.is_multiple_of(32)
        || (compute.cu_mask_count == 0) != compute.cu_mask.is_null()
    {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // The current AQL backend creates a stream with default priority and SM selection.
    if desc.priority != HSA_AMD_QUEUE_PRIORITY_NORMAL || compute.cu_mask_count != 0 {
        return HSA_STATUS_ERROR_INVALID_QUEUE_CREATION;
    }
    // SAFETY: the output is this descriptor's queue field and callback arguments are supplied by the caller.
    unsafe {
        queue::hsa_queue_create(
            handle,
            desc.queue_size_bytes / 64,
            compute.queue_type,
            desc.callback,
            desc.callback_data,
            compute.private_segment_size,
            u32::MAX,
            &mut desc.queue,
        )
    }
}

entry!(hsa_amd_queue_create(handle: hsa_agent_t, descs: *mut QueueDescriptor, count: u32) {
    is_open!();
    if descs.is_null() || count == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let _ = agent!(handle);
    let mut first = HSA_STATUS_SUCCESS;
    // SAFETY: the caller provides the descriptor array.
    for desc in unsafe { std::slice::from_raw_parts_mut(descs, count as usize) } {
        let status = create_queue(handle, desc);
        if first == HSA_STATUS_SUCCESS {
            first = status;
        }
    }
    first
});

#[repr(C)]
pub struct ExternalSemaphore {
    handle: u64,
}

#[repr(C)]
union SemaphoreHandle {
    win32: *mut c_void,
    fd: c_int,
}

#[repr(C)]
pub struct ExternalSemaphoreDescriptor {
    kind: u32,
    handle: SemaphoreHandle,
}

entry!(hsa_amd_external_semaphore_handle_open(
    agent_handle: hsa_agent_t, desc: *const ExternalSemaphoreDescriptor, out: *mut ExternalSemaphore
) {
    is_open!();
    if desc.is_null() || out.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if agent!(agent_handle).device().is_none() {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    // ROCr's HSA semaphore imports are tied to its Win32 driver path. Linux fd imports are rejected.
    HSA_STATUS_ERROR_INVALID_ARGUMENT
});

entry!(hsa_amd_external_semaphore_handle_close(_sem: ExternalSemaphore) {
    is_open!();
    HSA_STATUS_ERROR_INVALID_AGENT
});

#[repr(C)]
pub struct FabricHandle {
    handle: [u8; 16],
}

entry!(hsa_amd_vmem_export_fabric_handle(
    output: *mut FabricHandle, handle: hsa_amd_vmem_alloc_handle_t, flags: u64
) {
    is_open!();
    if output.is_null() || flags != 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    match crate::memory::export_fabric(handle) {
        Ok(handle) => {
            // SAFETY: checked output is nonnull.
            unsafe { output.write(FabricHandle { handle }) };
            HSA_STATUS_SUCCESS
        }
        Err(status) => status,
    }
});

entry!(hsa_amd_vmem_import_fabric_handle(fabric: FabricHandle, output: *mut hsa_amd_vmem_alloc_handle_t) {
    is_open!();
    if output.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    use std::os::fd::AsRawFd;
    let Ok(fd) = crate::fabric::import(fabric.handle) else { return HSA_STATUS_ERROR_INVALID_ALLOCATION };
    // SAFETY: the received descriptor stays open through import and the output was checked.
    unsafe { crate::memory::hsa_amd_vmem_import_shareable_handle(fd.as_raw_fd(), output) }
});

entry!(hsa_amd_svm_discard_batch_async(
    ptrs: *mut *mut c_void, sizes: *mut usize, count: u32, num_deps: u32,
    deps: *const hsa_signal_t, completion: hsa_signal_t
) {
    is_open!();
    // SAFETY: the caller supplies the HSA pointer, size and dependency arrays.
    unsafe { crate::memory::svm_discard(ptrs, sizes, count, num_deps, deps, completion) }
});

#[repr(C)]
pub struct ImageDescriptorV2 {
    geometry: hsa_ext_image_geometry_t,
    width: usize,
    height: usize,
    depth: usize,
    array_size: usize,
    format: hsa_ext_image_format_t,
    mipmap_levels: usize,
}

entry!(hsa_ext_image_data_get_info_v2(
    handle: hsa_agent_t, desc: *const ImageDescriptorV2, permission: hsa_access_permission_t,
    info: *mut hsa_ext_image_data_info_t
) {
    is_open!();
    ext::hsa_ext_image_data_get_info(handle, desc.cast(), permission, info)
});

entry!(hsa_ext_image_create_v2(
    handle: hsa_agent_t, desc: *const ImageDescriptorV2, data: *const c_void,
    permission: hsa_access_permission_t, image: *mut hsa_ext_image_t
) {
    is_open!();
    ext::hsa_ext_image_create(handle, desc.cast(), data, permission, image)
});

entry!(hsa_ext_image_destroy_v2(handle: hsa_agent_t, image: hsa_ext_image_t) {
    is_open!();
    ext::hsa_ext_image_destroy(handle, image)
});

entry!(hsa_ext_image_mipmap_array_get_level(
    handle: hsa_agent_t, _array: *const hsa_ext_image_t, _level: u32,
    _desc: *const ImageDescriptorV2, _out: *mut hsa_ext_image_t
) {
    is_open!();
    // No image can be created by the image extension, so the parent array handle cannot be valid.
    ext::hsa_ext_image_destroy(handle, hsa_ext_image_t { handle: 0 })
});

#[repr(C)]
union CopyDestinationAgent {
    agent: hsa_agent_t,
    list: *const hsa_agent_t,
}

#[repr(C)]
union CopySize {
    bytes: usize,
    list: *const usize,
}

#[repr(C)]
struct CopyWait {
    function: u16,
    scope: u16,
    reserved: u32,
    address: *mut c_void,
    value: u64,
    mask: u64,
}

#[repr(C)]
struct CopySignal {
    operation: u16,
    scope: u16,
    reserved: u32,
    address: *mut c_void,
    data: u64,
}

#[repr(C)]
pub struct CopyOperation {
    version: u16,
    kind: u16,
    entries: u16,
    traffic_class: u16,
    completion: hsa_signal_t,
    src: *mut c_void,
    src_agent: hsa_agent_t,
    dst_agent: CopyDestinationAgent,
    dst: *mut c_void,
    size: CopySize,
    reserved_size: usize,
    wait: CopyWait,
    signal: CopySignal,
    reserved: u64,
}

/// Copies the descriptor lists. Slots holding indirect addresses stay live until execution.
unsafe fn copy_operation(op: &CopyOperation) -> Result<batch::Operation, hsa_status_t> {
    if op.version != 1 || op.kind > 5 || op.reserved != 0 || op.wait.reserved != 0 || op.signal.reserved != 0 {
        return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
    }
    let src_indirect = matches!(op.kind, 3 | 5);
    let dst_indirect = matches!(op.kind, 4 | 5);
    let swap = op.kind == 2;
    let aligned = |p: *mut c_void| (p as usize).is_multiple_of(size_of::<u64>());
    if op.wait.function > 6
        || op.wait.scope > HSA_FENCE_SCOPE_SYSTEM as u16
        || (op.wait.function == 0) != op.wait.address.is_null()
        || (op.wait.function == 0
            && (op.wait.value != 0 || op.wait.mask != 0 || !src_indirect && !dst_indirect && op.wait.scope != 0))
        || !aligned(op.wait.address)
        || op.signal.operation > 3
        || op.signal.scope > HSA_FENCE_SCOPE_SYSTEM as u16
        || (op.signal.operation == 0) != op.signal.address.is_null()
        || (op.signal.operation == 0 && (op.signal.data != 0 || op.signal.scope != 0))
        || !aligned(op.signal.address)
    {
        return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
    }
    let src_agent = Agent::of(op.src_agent).ok_or(HSA_STATUS_ERROR_INVALID_AGENT)?;
    if op.kind == 1 && src_agent.device().is_none() {
        return Err(HSA_STATUS_ERROR_INVALID_AGENT);
    }
    let mut device = src_agent.device();
    if op.src.is_null()
        || op.dst.is_null()
        || (!swap || op.entries != 0) && op.reserved_size != 0
        || ((src_indirect || dst_indirect) && op.entries > 1024)
        || (op.kind == 1 && op.entries == 0)
    {
        return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
    }
    let mut transfers = Vec::with_capacity(usize::from(op.entries).max(1));
    let mut push = |src: *mut c_void, dst: *mut c_void, agent, size, swap_size| {
        let dst_agent = Agent::of(agent).ok_or(HSA_STATUS_ERROR_INVALID_AGENT)?;
        device = device.or(dst_agent.device());
        if src.is_null()
            || dst.is_null()
            || src_indirect && !aligned(src)
            || dst_indirect && !aligned(dst)
            || (swap || src_indirect || dst_indirect || (op.kind == 0 && op.entries != 0)) && size == 0
            || swap_size == Some(0)
        {
            return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
        }
        transfers.push(batch::Transfer { src: src as usize, dst: dst as usize, size, swap_size });
        Ok(())
    };
    if op.entries == 0 {
        // SAFETY: scalar operations use the scalar union members.
        let (dst_agent, size) = unsafe { (op.dst_agent.agent, op.size.bytes) };
        push(op.src, op.dst, dst_agent, size, swap.then_some(op.reserved_size))?;
    } else {
        // SAFETY: all vector forms use an agent list.
        let agents = unsafe { op.dst_agent.list };
        if agents.is_null() {
            return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
        }
        for i in 0..usize::from(op.entries) {
            // SAFETY: vector operations supply op.entries destination pointers and agents.
            let (dst, agent) = unsafe { (*op.dst.cast::<*mut c_void>().add(i), *agents.add(i)) };
            let (src, size) = if op.kind == 1 {
                // SAFETY: broadcast has one common source and size.
                (op.src, unsafe { op.size.bytes })
            } else {
                // SAFETY: non-broadcast operations supply op.entries source pointers and sizes.
                let sizes = unsafe { op.size.list };
                if sizes.is_null() {
                    return Err(HSA_STATUS_ERROR_INVALID_ARGUMENT);
                }
                unsafe { (*op.src.cast::<*mut c_void>().add(i), *sizes.add(i)) }
            };
            push(src, dst, agent, size, swap.then_some(size))?;
        }
    }
    Ok(batch::Operation {
        device,
        traffic_class: op.traffic_class,
        src_indirect,
        dst_indirect,
        transfers,
        wait: (!op.wait.address.is_null()).then_some(batch::Wait {
            address: op.wait.address as usize,
            value: op.wait.value,
            mask: op.wait.mask,
            function: op.wait.function,
        }),
        notification: (!op.signal.address.is_null()).then_some(batch::Notification {
            address: op.signal.address as usize,
            operation: op.signal.operation,
            value: op.signal.data,
        }),
    })
}

entry!(hsa_amd_memory_async_batch_copy(
    ops: *const CopyOperation, count: u32, num_deps: u32, deps: *const hsa_signal_t
) {
    is_open!();
    if ops.is_null() || count == 0 || (num_deps == 0) != deps.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller supplies count operations.
    let ops = unsafe { std::slice::from_raw_parts(ops, count as usize) };
    let completion = ops[0].completion;
    if signal::of(completion).is_none() || ops.iter().any(|op| op.completion.handle != completion.handle) {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let mut batches: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for op in ops {
        // SAFETY: operation pointer arrays follow the form specified by the caller.
        match unsafe { copy_operation(op) } {
            Ok(copy) => batches.entry(copy.device).or_default().push(copy),
            Err(status) => return status,
        }
    }
    // SAFETY: dependencies are the caller's num_deps signals.
    unsafe { crate::memory::async_batch(batches.into_values(), num_deps, deps, completion, batch::run) }
});

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-hsa/compat.rs"]
mod tests;
