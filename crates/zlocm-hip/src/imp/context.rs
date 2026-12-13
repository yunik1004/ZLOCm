//! HIP's context API, over the one context zlocm uses per device: the CUDA primary context. Retained once and
//! kept, so releasing and resetting change nothing.

use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uint};
use zlocm_hip_sys::*;

/// As CLR's: a device (`hipErrorInvalidDevice` otherwise); flags are 0, and whether the primary context is active
/// is CUDA's (zlocm makes it active on the device's first use). Either output may be null.
pub unsafe fn hipDevicePrimaryCtxGetState(dev: hipDevice_t, flags: *mut c_uint, active: *mut c_int) -> hipError_t {
    let d = tri!(ctx::initialized());
    tri!(ctx::check_device(dev));
    let (mut f, mut a) = (0, 0);
    cu!((d.cuDevicePrimaryCtxGetState)(dev, &mut f, &mut a));
    if !flags.is_null() {
        // SAFETY: the caller's output.
        unsafe { flags.write(0) };
    }
    if !active.is_null() {
        // SAFETY: the caller's output.
        unsafe { active.write(c_int::from(a != 0)) };
    }
    hipSuccess
}

/// As CLR's: the device is checked (`hipErrorInvalidDevice`) before the output (`hipErrorInvalidValue`).
pub unsafe fn hipDevicePrimaryCtxRetain(pctx: Option<&mut hipCtx_t>, dev: hipDevice_t) -> hipError_t {
    let d = tri!(ctx::initialized());
    tri!(ctx::check_device(dev));
    let Some(pctx) = pctx else { return hipErrorInvalidValue };
    let c = tri!(ctx::primary(d, dev));
    *pctx = c.cast();
    hipSuccess
}

pub fn hipDevicePrimaryCtxRelease(dev: hipDevice_t) -> hipError_t {
    tri!(ctx::check_device(dev));
    hipSuccess
}

/// As CLR's: nothing happens, whatever the device.
pub fn hipDevicePrimaryCtxReset(_dev: hipDevice_t) -> hipError_t {
    hipSuccess
}

/// As CLR's: the primary context is always in use, so its flags cannot change.
pub fn hipDevicePrimaryCtxSetFlags(dev: hipDevice_t, _flags: c_uint) -> hipError_t {
    tri!(ctx::initialized());
    if dev < 0 || dev >= ctx::device_count() { hipErrorInvalidDevice } else { hipErrorContextAlreadyInUse }
}

/// Deliberate deviation: a null output is `hipErrorInvalidValue`, which CLR writes through.
pub unsafe fn hipCtxGetCurrent(c: Option<&mut hipCtx_t>) -> hipError_t {
    let Some(c) = c else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let p = tri!(ctx::primary(d, ctx::current()));
    *c = p.cast();
    hipSuccess
}

thread_local! {
    /// The thread's context stack (CLR's `hip::tls.ctxt_stack_`): the devices whose primary contexts were pushed.
    /// It is apart from the current device, which only `hipCtxSetCurrent` and `hipCtxPushCurrent` change.
    static STACK: std::cell::RefCell<Vec<c_int>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn device_of(c: hipCtx_t) -> Result<c_int, hipError_t> {
    ctx::device_of(c.cast()).ok_or(hipErrorInvalidContext)
}

/// As CLR's: null pops the thread's context stack; a context becomes current and replaces the stack's top.
/// Deliberate deviation: a handle that is no primary context is `hipErrorInvalidContext`, where CLR takes any
/// pointer for a device.
pub unsafe fn hipCtxSetCurrent(c: hipCtx_t) -> hipError_t {
    tri!(ctx::initialized());
    if c.is_null() {
        STACK.with(|s| s.borrow_mut().pop());
        return hipSuccess;
    }
    let device = tri!(device_of(c));
    tri!(ctx::set_current(device));
    STACK.with(|s| {
        let mut s = s.borrow_mut();
        s.pop();
        s.push(device);
    });
    hipSuccess
}

pub fn hipCtxGetDevice(device: Option<&mut hipDevice_t>) -> hipError_t {
    let Some(device) = device else { return hipErrorInvalidValue };
    *device = ctx::current();
    hipSuccess
}

/// As CLR's: not supported (`hipDeviceSynchronize` is).
pub fn hipCtxSynchronize() -> hipError_t {
    tri!(ctx::initialized());
    hipErrorNotSupported
}

/// As CLR's: a device (`hipErrorInvalidValue` otherwise), whose primary context goes on the thread's context stack
/// and whose flags `hipGetDeviceFlags` reports from then, unchecked; the current device stays. Deliberate
/// deviation: a null output is `hipErrorInvalidValue`, which CLR writes through.
pub unsafe fn hipCtxCreate(c: Option<&mut hipCtx_t>, flags: c_uint, device: hipDevice_t) -> hipError_t {
    let d = tri!(ctx::initialized());
    if !(0..ctx::device_count()).contains(&device) {
        return hipErrorInvalidValue;
    }
    let Some(c) = c else { return hipErrorInvalidValue };
    *c = tri!(ctx::primary(d, device)).cast();
    super::device::set_device_flags(device, flags);
    STACK.with(|s| s.borrow_mut().push(device));
    hipSuccess
}

/// As CLR's: the primary context stays; it is popped from the thread's context stack when on top of it.
pub unsafe fn hipCtxDestroy(c: hipCtx_t) -> hipError_t {
    tri!(ctx::initialized());
    if c.is_null() {
        return hipErrorInvalidValue;
    }
    if let Ok(device) = device_of(c) {
        STACK.with(|s| {
            let mut s = s.borrow_mut();
            if s.last() == Some(&device) {
                s.pop();
            }
        });
    }
    hipSuccess
}

/// As CLR's: the context becomes current and goes on the thread's context stack. Deliberate deviation: a handle
/// that is no primary context is `hipErrorInvalidContext` as null is, where CLR takes any pointer for a device.
pub unsafe fn hipCtxPushCurrent(c: hipCtx_t) -> hipError_t {
    tri!(ctx::initialized());
    let device = tri!(device_of(c));
    tri!(ctx::set_current(device));
    STACK.with(|s| s.borrow_mut().push(device));
    hipSuccess
}

/// As CLR's: the top of the thread's context stack (`hipErrorInvalidContext` when empty), given when asked and
/// popped; the current device stays.
pub unsafe fn hipCtxPopCurrent(c: *mut hipCtx_t) -> hipError_t {
    let d = tri!(ctx::initialized());
    let Some(top) = STACK.with(|s| s.borrow().last().copied()) else { return hipErrorInvalidContext };
    if !c.is_null() {
        let p = tri!(ctx::primary(d, top));
        // SAFETY: the caller's output.
        unsafe { c.write(p.cast()) };
    }
    STACK.with(|s| s.borrow_mut().pop());
    hipSuccess
}

/// As CLR's: nothing happens (`hipDeviceEnablePeerAccess` enables peer access).
pub unsafe fn hipCtxEnablePeerAccess(_peerCtx: hipCtx_t, _flags: c_uint) -> hipError_t {
    tri!(ctx::initialized());
    hipSuccess
}

/// As CLR's: nothing happens (`hipDeviceDisablePeerAccess` disables peer access).
pub unsafe fn hipCtxDisablePeerAccess(_peerCtx: hipCtx_t) -> hipError_t {
    tri!(ctx::initialized());
    hipSuccess
}

/// As CLR's: not supported.
pub unsafe fn hipCtxGetApiVersion(_c: hipCtx_t, _apiVersion: Option<&mut c_uint>) -> hipError_t {
    tri!(ctx::initialized());
    hipErrorNotSupported
}

/// As CLR's: not supported.
pub fn hipCtxGetCacheConfig(_cacheConfig: Option<&mut hipFuncCache_t>) -> hipError_t {
    tri!(ctx::bind());
    hipErrorNotSupported
}

/// As CLR's: one of HIP's four cache configurations, then not supported.
pub fn hipCtxSetCacheConfig(cacheConfig: hipFuncCache_t) -> hipError_t {
    tri!(ctx::bind());
    if cacheConfig > hipFuncCachePreferEqual {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

/// As CLR's: 4-byte banks. Deliberate deviation: a null pointer is `hipErrorInvalidValue`, where CLR writes through
/// it.
pub fn hipCtxGetSharedMemConfig(pConfig: Option<&mut hipSharedMemConfig>) -> hipError_t {
    super::hipDeviceGetSharedMemConfig(pConfig)
}

/// As CLR's: not supported.
pub fn hipCtxSetSharedMemConfig(_config: hipSharedMemConfig) -> hipError_t {
    tri!(ctx::bind());
    hipErrorNotSupported
}

/// As CLR's: not supported (`hipGetDeviceFlags` is).
pub fn hipCtxGetFlags(_flags: Option<&mut c_uint>) -> hipError_t {
    tri!(ctx::initialized());
    hipErrorNotSupported
}
