//! HIP's context API, over the one context zlocm uses per device: the CUDA primary context. Retained once and
//! kept, so releasing and resetting change nothing.

use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_uint};
use zlocm_hip_sys::*;

pub unsafe fn hipDevicePrimaryCtxGetState(dev: hipDevice_t, flags: *mut c_uint, active: *mut c_int) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuDevicePrimaryCtxGetState)(dev, flags, active));
    hipSuccess
}

pub unsafe fn hipDevicePrimaryCtxRetain(pctx: Option<&mut hipCtx_t>, dev: hipDevice_t) -> hipError_t {
    let Some(pctx) = pctx else { return hipErrorInvalidValue };
    let d = tri!(ctx::initialized());
    let c = tri!(ctx::primary(d, dev));
    *pctx = c.cast();
    hipSuccess
}

pub fn hipDevicePrimaryCtxRelease(dev: hipDevice_t) -> hipError_t {
    tri!(ctx::check_device(dev));
    hipSuccess
}

pub fn hipDevicePrimaryCtxReset(dev: hipDevice_t) -> hipError_t {
    tri!(ctx::check_device(dev));
    hipSuccess
}

pub fn hipDevicePrimaryCtxSetFlags(dev: hipDevice_t, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuDevicePrimaryCtxSetFlags_v2)(dev, flags));
    hipSuccess
}

pub unsafe fn hipCtxGetCurrent(c: Option<&mut hipCtx_t>) -> hipError_t {
    let Some(c) = c else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    let p = tri!(ctx::primary(d, ctx::current()));
    *c = p.cast();
    hipSuccess
}

pub unsafe fn hipCtxSetCurrent(c: hipCtx_t) -> hipError_t {
    match ctx::device_of(c.cast()) {
        Some(device) => {
            tri!(ctx::set_current(device));
            hipSuccess
        }
        None if c.is_null() => hipSuccess,
        None => hipErrorInvalidContext,
    }
}

pub fn hipCtxGetDevice(device: Option<&mut hipDevice_t>) -> hipError_t {
    let Some(device) = device else { return hipErrorInvalidValue };
    *device = ctx::current();
    hipSuccess
}

pub fn hipCtxSynchronize() -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuCtxSynchronize)());
    hipSuccess
}

thread_local! {
    /// Devices pushed by `hipCtxPushCurrent`, whose primary contexts `hipCtxPopCurrent` makes current again.
    static STACK: std::cell::RefCell<Vec<c_int>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn device_of(c: hipCtx_t) -> Result<c_int, hipError_t> {
    ctx::device_of(c.cast()).ok_or(hipErrorInvalidContext)
}

/// The device's primary context, made current: zlocm has one context per device.
pub unsafe fn hipCtxCreate(c: Option<&mut hipCtx_t>, flags: c_uint, device: hipDevice_t) -> hipError_t {
    let Some(c) = c else { return hipErrorInvalidValue };
    let d = tri!(ctx::initialized());
    let p = tri!(ctx::primary(d, device));
    if flags != 0 {
        // Flags of an active primary context cannot change; CUDA reports it and HIP's callers ignore it.
        unsafe { (d.cuDevicePrimaryCtxSetFlags_v2)(device, flags) };
    }
    tri!(ctx::set_current(device));
    *c = p.cast();
    hipSuccess
}

pub unsafe fn hipCtxDestroy(c: hipCtx_t) -> hipError_t {
    tri!(device_of(c));
    hipSuccess
}

pub unsafe fn hipCtxPushCurrent(c: hipCtx_t) -> hipError_t {
    let device = tri!(device_of(c));
    STACK.with(|s| s.borrow_mut().push(ctx::current()));
    tri!(ctx::set_current(device));
    hipSuccess
}

pub unsafe fn hipCtxPopCurrent(c: *mut hipCtx_t) -> hipError_t {
    let d = tri!(ctx::initialized());
    let Some(previous) = STACK.with(|s| s.borrow_mut().pop()) else { return hipErrorInvalidContext };
    if !c.is_null() {
        let p = tri!(ctx::primary(d, ctx::current()));
        unsafe { c.write(p.cast()) };
    }
    tri!(ctx::set_current(previous));
    hipSuccess
}

pub unsafe fn hipCtxEnablePeerAccess(peerCtx: hipCtx_t, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    tri!(device_of(peerCtx));
    cu!((d.cuCtxEnablePeerAccess)(peerCtx.cast(), flags));
    hipSuccess
}

pub unsafe fn hipCtxDisablePeerAccess(peerCtx: hipCtx_t) -> hipError_t {
    let d = tri!(ctx::bind());
    tri!(device_of(peerCtx));
    cu!((d.cuCtxDisablePeerAccess)(peerCtx.cast()));
    hipSuccess
}

pub unsafe fn hipCtxGetApiVersion(c: hipCtx_t, apiVersion: Option<&mut c_uint>) -> hipError_t {
    let Some(apiVersion) = apiVersion else { return hipErrorInvalidValue };
    tri!(device_of(c));
    // HIP reports its own version; the context API has no separate one.
    *apiVersion = super::HIP_VERSION as c_uint;
    hipSuccess
}

pub fn hipCtxGetCacheConfig(cacheConfig: Option<&mut hipFuncCache_t>) -> hipError_t {
    super::hipDeviceGetCacheConfig(cacheConfig)
}

pub fn hipCtxSetCacheConfig(cacheConfig: hipFuncCache_t) -> hipError_t {
    super::hipDeviceSetCacheConfig(cacheConfig)
}

pub fn hipCtxGetSharedMemConfig(pConfig: Option<&mut hipSharedMemConfig>) -> hipError_t {
    super::hipDeviceGetSharedMemConfig(pConfig)
}

pub fn hipCtxSetSharedMemConfig(config: hipSharedMemConfig) -> hipError_t {
    super::hipDeviceSetSharedMemConfig(config)
}

pub fn hipCtxGetFlags(flags: Option<&mut c_uint>) -> hipError_t {
    super::hipGetDeviceFlags(flags)
}
