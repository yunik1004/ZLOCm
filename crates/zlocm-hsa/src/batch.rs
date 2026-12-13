//! Execution of HSA copy descriptors after their dependency signals become ready.

use crate::hip::{self, Hip};
use crate::memory;
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use zlocm_hip_sys::*;
use zlocm_hsa_sys::HSA_STATUS_SUCCESS;

pub(crate) struct Transfer {
    pub src: usize,
    pub dst: usize,
    pub size: usize,
    pub swap_size: Option<usize>,
}

pub(crate) struct Wait {
    pub address: usize,
    pub value: u64,
    pub mask: u64,
    pub function: u16,
}

impl Wait {
    fn ready(&self, value: u64) -> bool {
        let value = value & self.mask;
        match self.function {
            1 => value < self.value,
            2 => value <= self.value,
            3 => value == self.value,
            4 => value != self.value,
            5 => value >= self.value,
            6 => value > self.value,
            _ => unreachable!(),
        }
    }
}

pub(crate) struct Notification {
    pub address: usize,
    pub operation: u16,
    pub value: u64,
}

pub(crate) struct Operation {
    pub device: Option<c_int>,
    pub traffic_class: u16,
    pub src_indirect: bool,
    pub dst_indirect: bool,
    pub transfers: Vec<Transfer>,
    pub wait: Option<Wait>,
    pub notification: Option<Notification>,
}

/// The worker uses a nonblocking stream so it can observe work on other streams.
struct CopyQueue {
    hip: &'static Hip,
    stream: hipStream_t,
}

impl Drop for CopyQueue {
    fn drop(&mut self) {
        // SAFETY: this worker owns the stream.
        unsafe { (self.hip.hipStreamDestroy)(self.stream) };
    }
}

fn copy(queue: Option<&CopyQueue>, dst: usize, src: usize, size: usize) -> bool {
    if size == 0 {
        return true;
    }
    let Some(q) = queue else { return memory::copy(dst as _, src as _, size) == HSA_STATUS_SUCCESS };
    // SAFETY: the submitted operation supplies both buffers. Synchronization retains temporary host buffers.
    unsafe {
        (q.hip.hipMemcpyAsync)(dst as _, src as _, size, hipMemcpyDefault, q.stream) == hipSuccess
            && (q.hip.hipStreamSynchronize)(q.stream) == hipSuccess
    }
}

fn read_u64(queue: Option<&CopyQueue>, address: usize) -> Option<u64> {
    let mut value = 0;
    copy(queue, (&raw mut value) as usize, address, size_of::<u64>()).then_some(value)
}

fn attributes(address: usize) -> Option<hipPointerAttribute_t> {
    let hip = hip::hip().ok()?;
    let mut attributes = hipPointerAttribute_t::default();
    // SAFETY: a pointer query and writable attributes.
    let status = unsafe { (hip.hipPointerGetAttributes)(&mut attributes, address as _) };
    (status == hipSuccess).then_some(attributes)
}

fn host_accessible(attributes: hipPointerAttribute_t, address: usize) -> bool {
    attributes.type_ == hipMemoryTypeUnregistered
        || (attributes.type_ == hipMemoryTypeHost && attributes.hostPointer as usize == address)
}

const NOTIFY_PTX: &std::ffi::CStr = c"
.version 7.0
.target sm_70
.address_size 64
.visible .entry notify_word(.param .u64 addr, .param .u64 value, .param .u32 add) {
    .reg .b64 %rd<4>;
    .reg .b32 %r;
    .reg .pred %p;
    ld.param.u64 %rd1, [addr];
    ld.param.u64 %rd2, [value];
    ld.param.u32 %r, [add];
    setp.ne.u32 %p, %r, 0;
    @%p atom.add.sys.u64 %rd3, [%rd1], %rd2;
    @!%p atom.exch.sys.b64 %rd3, [%rd1], %rd2;
    ret;
}
";

fn notify_kernel(driver: &zlocm_cuda::Driver) -> Option<zlocm_cuda::CUfunction> {
    static FUNCTIONS: Mutex<Option<HashMap<u64, usize>>> = Mutex::new(None);
    let mut ctx = null_mut();
    let mut context_id = 0;
    let get_id = driver.cuCtxGetId?;
    // SAFETY: the driver writes the current context handle.
    if unsafe { (driver.cuCtxGetCurrent)(&mut ctx) } != 0
        || ctx.is_null()
        || unsafe { get_id(ctx, &mut context_id) } != 0
    {
        return None;
    }
    let mut functions = FUNCTIONS.lock().unwrap_or_else(|e| e.into_inner());
    let functions = functions.get_or_insert_with(HashMap::new);
    if let Some(&function) = functions.get(&context_id) {
        return Some(function as _);
    }
    let (mut module, mut function) = (null_mut(), null_mut());
    // SAFETY: the PTX and name are NUL-terminated. Each cached function keeps its module in the current context.
    unsafe {
        if (driver.cuModuleLoadDataEx)(&mut module, NOTIFY_PTX.as_ptr().cast(), 0, null_mut(), null_mut()) != 0 {
            return None;
        }
        if (driver.cuModuleGetFunction)(&mut function, module, c"notify_word".as_ptr()) != 0 {
            (driver.cuModuleUnload)(module);
            return None;
        }
    }
    functions.insert(context_id, function as usize);
    Some(function)
}

fn notify(queue: Option<&CopyQueue>, notification: Notification) -> bool {
    let Notification { address, operation, value } = notification;
    let Some(attributes) = attributes(address) else { return false };
    if !host_accessible(attributes, address) {
        let (Some(q), Ok(driver)) = (queue, zlocm_cuda::driver()) else { return false };
        let Some(function) = notify_kernel(driver) else { return false };
        let mut ptr = if attributes.devicePointer.is_null() { address } else { attributes.devicePointer as usize };
        let mut value = if operation == 3 { value.wrapping_neg() } else { value };
        let mut add = u32::from(operation != 1);
        let mut args = [(&raw mut ptr).cast::<c_void>(), (&raw mut value).cast(), (&raw mut add).cast()];
        // SAFETY: the parameters match NOTIFY_PTX and the caller supplies a valid, aligned signal destination.
        return unsafe {
            (driver.cuLaunchKernel)(function, 1, 1, 1, 1, 1, 1, 0, q.stream.cast(), args.as_mut_ptr(), null_mut()) == 0
                && (q.hip.hipStreamSynchronize)(q.stream) == hipSuccess
        };
    }
    // SAFETY: the caller provides an aligned, writable 64-bit signal word.
    let host = unsafe { AtomicU64::from_ptr(address as *mut u64) };
    match operation {
        1 => host.store(value, Ordering::Release),
        2 => {
            host.fetch_add(value, Ordering::AcqRel);
        }
        3 => {
            host.fetch_sub(value, Ordering::AcqRel);
        }
        _ => unreachable!(),
    }
    true
}

fn transfer(queue: Option<&CopyQueue>, step: Transfer, src_indirect: bool, dst_indirect: bool) -> bool {
    let address = |ptr, indirect| -> Option<usize> {
        let ptr = if indirect { read_u64(queue, ptr)? as usize } else { ptr };
        (ptr != 0).then_some(ptr)
    };
    let (Some(src), Some(dst)) = (address(step.src, src_indirect), address(step.dst, dst_indirect)) else {
        return false;
    };
    if let Some(other_size) = step.swap_size {
        let mut scratch = Vec::new();
        if scratch.try_reserve_exact(step.size).is_err() {
            return false;
        }
        scratch.resize(step.size, 0u8);
        let temp = scratch.as_mut_ptr() as usize;
        copy(queue, temp, src, step.size) && copy(queue, src, dst, other_size) && copy(queue, dst, temp, step.size)
    } else {
        copy(queue, dst, src, step.size)
    }
}

fn execute(op: Operation, queue: Option<&CopyQueue>) -> bool {
    if let Some(wait) = op.wait {
        let Some(attributes) = attributes(wait.address) else { return false };
        let host = host_accessible(attributes, wait.address).then(|| {
            // SAFETY: the validated descriptor names an aligned 64-bit host word.
            unsafe { AtomicU64::from_ptr(wait.address as *mut u64) }
        });
        loop {
            let value = if let Some(host) = host {
                host.load(Ordering::Acquire)
            } else {
                let Some(value) = read_u64(queue, wait.address) else { return false };
                value
            };
            if wait.ready(value) {
                break;
            }
            std::thread::sleep(Duration::from_micros(20));
        }
    }
    op.transfers.into_iter().all(|step| transfer(queue, step, op.src_indirect, op.dst_indirect))
        && op.notification.is_none_or(|signal| notify(queue, signal))
}

pub(crate) fn run(op: Operation) -> bool {
    let Some(device) = op.device else { return execute(op, None) };
    hip::on_device(device, |hip| {
        let mut stream = null_mut();
        let mut priority = 0;
        if op.traffic_class != 0 {
            let (mut least, mut greatest) = (0, 0);
            // SAFETY: both outputs are initialized stack words.
            if unsafe { (hip.hipDeviceGetStreamPriorityRange)(&mut least, &mut greatest) } == hipSuccess {
                priority = greatest.saturating_add(i32::from(op.traffic_class) - 1).min(least);
            }
        }
        // SAFETY: valid stream output with the operation's GPU current.
        if unsafe { (hip.hipStreamCreateWithPriority)(&mut stream, hipStreamNonBlocking, priority) } != hipSuccess {
            return false;
        }
        execute(op, Some(&CopyQueue { hip, stream }))
    })
    .unwrap_or(false)
}
