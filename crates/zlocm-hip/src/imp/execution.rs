//! HIP 7.14 execution contexts and device resources on CUDA's primary and green contexts.

#![allow(non_snake_case, clippy::missing_safety_doc)]

use super::ctx::{self, tri};
use crate::entry::call;
use std::collections::HashMap;
use std::ffi::{c_int, c_uint, c_void};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use zlocm_cuda::{CUdevResourceDesc, DevResource, GREEN_CTX_DEFAULT_STREAM, STREAM_NON_BLOCKING};
use zlocm_hip_sys::*;

type Handle = *mut c_void;

#[repr(C)]
pub struct SmGroup {
    count: u32,
    coscheduled_count: u32,
    preferred_coscheduled_count: u32,
    flags: u32,
    reserved: [u32; 12],
}

// The HIP and CUDA headers specify resource ABI v1, with the same types, offsets and flags.
const _: () = assert!(size_of::<DevResource>() == 144 && size_of::<SmGroup>() == 64);

struct Context {
    native: usize,
    device: c_int,
    green: bool,
}

impl Context {
    fn native(&self) -> *mut c_void {
        self.native as *mut c_void
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        if self.green
            && let Ok(d) = zlocm_cuda::driver()
            && let Some(destroy) = d.cuGreenCtxDestroy
        {
            // SAFETY: the registry owned this green context, and no API call holds it now.
            unsafe { destroy(self.native()) };
        }
    }
}

static CONTEXTS: LazyLock<Mutex<HashMap<usize, Arc<Context>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT: AtomicUsize = AtomicUsize::new(1);

fn insert(contexts: &mut HashMap<usize, Arc<Context>>, context: Context) -> Handle {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    contexts.insert(id, Arc::new(context));
    id as Handle
}

fn context(handle: Handle) -> Result<Arc<Context>, hipError_t> {
    CONTEXTS.lock().unwrap().get(&(handle as usize)).cloned().ok_or(hipErrorInvalidResourceHandle)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipDeviceGetDevResource(
    device: hipDevice_t,
    output: *mut DevResource,
    kind: c_int,
) -> hipError_t {
    call("hipDeviceGetDevResource", || {
        tri!(ctx::check_device(device));
        let Some(g) = zlocm_cuda::green() else { return hipErrorNotSupported };
        ctx::hip(unsafe { (g.cuDeviceGetDevResource)(device, output, kind) })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipDevSmResourceSplitByCount(
    result: *mut DevResource,
    groups: *mut c_uint,
    input: *const DevResource,
    remainder: *mut DevResource,
    flags: c_uint,
    minimum: c_uint,
) -> hipError_t {
    call("hipDevSmResourceSplitByCount", || {
        let Some(g) = zlocm_cuda::green() else { return hipErrorNotSupported };
        ctx::hip(unsafe { (g.cuDevSmResourceSplitByCount)(result, groups, input, remainder, flags, minimum) })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipDevSmResourceSplit(
    result: *mut DevResource,
    groups: c_uint,
    input: *const DevResource,
    remainder: *mut DevResource,
    flags: c_uint,
    parameters: *mut SmGroup,
) -> hipError_t {
    call("hipDevSmResourceSplit", || {
        let d = tri!(ctx::initialized());
        let Some(split) = d.cuDevSmResourceSplit else { return hipErrorNotSupported };
        ctx::hip(unsafe { split(result, groups, input, remainder, flags, parameters.cast()) })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipDevResourceGenerateDesc(
    output: *mut CUdevResourceDesc,
    resources: *mut DevResource,
    count: c_uint,
) -> hipError_t {
    call("hipDevResourceGenerateDesc", || {
        let _ = tri!(ctx::initialized());
        let Some(g) = zlocm_cuda::green() else { return hipErrorNotSupported };
        ctx::hip(unsafe { (g.cuDevResourceGenerateDesc)(output, resources, count) })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipGreenCtxCreate(
    output: *mut Handle,
    desc: CUdevResourceDesc,
    device: c_int,
    flags: c_uint,
) -> hipError_t {
    call("hipGreenCtxCreate", || {
        let Some(output) = (unsafe { output.as_mut() }) else { return hipErrorInvalidValue };
        tri!(ctx::check_device(device));
        let d = tri!(ctx::initialized());
        let Some(g) = zlocm_cuda::green() else { return hipErrorNotSupported };
        if d.cuGreenCtxDestroy.is_none() {
            return hipErrorNotSupported;
        }
        let mut native = null_mut();
        tri!(ctx::check(unsafe { (g.cuGreenCtxCreate)(&mut native, desc, device, flags | GREEN_CTX_DEFAULT_STREAM) }));
        let mut contexts = CONTEXTS.lock().unwrap();
        *output = insert(&mut contexts, Context { native: native as usize, device, green: true });
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipExecutionCtxDestroy(handle: Handle) -> hipError_t {
    call("hipExecutionCtxDestroy", || {
        let mut contexts = CONTEXTS.lock().unwrap();
        let Some(context) = contexts.get(&(handle as usize)) else { return hipErrorInvalidResourceHandle };
        if !context.green {
            return hipErrorInvalidValue;
        }
        let removed = contexts.remove(&(handle as usize));
        drop(contexts);
        drop(removed);
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipDeviceGetExecutionCtx(output: *mut Handle, device: c_int) -> hipError_t {
    call("hipDeviceGetExecutionCtx", || {
        let Some(output) = (unsafe { output.as_mut() }) else { return hipErrorInvalidValue };
        let d = tri!(ctx::initialized());
        let primary = tri!(ctx::primary(d, device));
        let mut contexts = CONTEXTS.lock().unwrap();
        *output = match contexts.iter().find(|(_, c)| c.device == device && !c.green) {
            Some((&id, _)) => id as Handle,
            None => insert(&mut contexts, Context { native: primary as usize, device, green: false }),
        };
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipExecutionCtxGetDevice(output: *mut c_int, handle: Handle) -> hipError_t {
    call("hipExecutionCtxGetDevice", || {
        let Some(output) = (unsafe { output.as_mut() }) else { return hipErrorInvalidValue };
        *output = tri!(context(handle)).device;
        hipSuccess
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipExecutionCtxGetId(handle: Handle, output: *mut u64) -> hipError_t {
    call("hipExecutionCtxGetId", || {
        let c = tri!(context(handle));
        let d = tri!(ctx::initialized());
        let get = if c.green { d.cuGreenCtxGetId } else { d.cuCtxGetId };
        let Some(get) = get else { return hipErrorNotSupported };
        ctx::hip(unsafe { get(c.native(), output) })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipExecutionCtxGetDevResource(
    handle: Handle,
    output: *mut DevResource,
    kind: c_int,
) -> hipError_t {
    call("hipExecutionCtxGetDevResource", || {
        let c = tri!(context(handle));
        let d = tri!(ctx::initialized());
        let get = if c.green { d.cuGreenCtxGetDevResource } else { d.cuCtxGetDevResource };
        let Some(get) = get else { return hipErrorNotSupported };
        ctx::hip(unsafe { get(c.native(), output, kind) })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipStreamGetDevResource(
    stream: hipStream_t,
    output: *mut DevResource,
    kind: c_int,
) -> hipError_t {
    call("hipStreamGetDevResource", || {
        let d = tri!(ctx::bind());
        let Some(get) = d.cuStreamGetDevResource else { return hipErrorNotSupported };
        ctx::hip(unsafe { get(stream.cast(), output, kind) })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipExecutionCtxStreamCreate(
    output: *mut hipStream_t,
    handle: Handle,
    flags: c_uint,
    priority: c_int,
) -> hipError_t {
    call("hipExecutionCtxStreamCreate", || {
        let Some(output) = (unsafe { output.as_mut() }) else { return hipErrorInvalidValue };
        let c = tri!(context(handle));
        if flags & !STREAM_NON_BLOCKING != 0 {
            return hipErrorInvalidValue;
        }
        if c.green {
            let Some(g) = zlocm_cuda::green() else { return hipErrorNotSupported };
            return ctx::hip(unsafe {
                (g.cuGreenCtxStreamCreate)(
                    (output as *mut hipStream_t).cast(),
                    c.native(),
                    STREAM_NON_BLOCKING,
                    priority,
                )
            });
        }
        let mut status = hipErrorInvalidDevice;
        ctx::on_device(c.device, |d| {
            status = ctx::hip(unsafe {
                (d.cuStreamCreateWithPriority)((output as *mut hipStream_t).cast(), flags, priority)
            });
        });
        status
    })
}

macro_rules! context_event {
    ($name:ident, $primary:ident, $green:ident) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(handle: Handle, event: hipEvent_t) -> hipError_t {
            call(stringify!($name), || {
                let c = tri!(context(handle));
                let d = tri!(ctx::initialized());
                let op = if c.green { d.$green } else { d.$primary };
                let Some(op) = op else { return hipErrorNotSupported };
                ctx::hip(unsafe { op(c.native(), event.cast()) })
            })
        }
    };
}

context_event!(hipExecutionCtxRecordEvent, cuCtxRecordEvent, cuGreenCtxRecordEvent);
context_event!(hipExecutionCtxWaitEvent, cuCtxWaitEvent, cuGreenCtxWaitEvent);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hipExecutionCtxSynchronize(handle: Handle) -> hipError_t {
    call("hipExecutionCtxSynchronize", || {
        let c = tri!(context(handle));
        let mut status = hipErrorInvalidDevice;
        ctx::on_device(c.device, |d| {
            status = if c.green {
                let Some(record) = d.cuGreenCtxRecordEvent else {
                    status = hipErrorNotSupported;
                    return;
                };
                let mut event = null_mut();
                // SAFETY: the event is created on the green context's device and destroyed after the wait.
                unsafe {
                    let created = (d.cuEventCreate)(&mut event, 2);
                    if created != 0 {
                        status = ctx::hip(created);
                        return;
                    }
                    let recorded = record(c.native(), event);
                    let result = if recorded == 0 { (d.cuEventSynchronize)(event) } else { recorded };
                    (d.cuEventDestroy_v2)(event);
                    ctx::hip(result)
                }
            } else {
                ctx::hip(unsafe { (d.cuCtxSynchronize)() })
            };
        });
        status
    })
}
