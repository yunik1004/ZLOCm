//! Devices and contexts: HIP's current device per thread, run on the CUDA device's primary context, which is made
//! current on the thread before any call that needs one.

use std::cell::Cell;
use std::ffi::c_int;
use std::sync::{Mutex, OnceLock};
use zlocm_cuda::{CUcontext, CUresult, Driver, driver};
use zlocm_hip_sys::*;

/// A CUDA result as a HIP error: the codes are the same.
pub fn hip(r: CUresult) -> hipError_t {
    r as hipError_t
}

/// A CUDA result as `Ok`, or as its HIP error.
pub fn check(r: CUresult) -> Result<(), hipError_t> {
    if r == zlocm_cuda::CUDA_SUCCESS { Ok(()) } else { Err(hip(r)) }
}

/// Evaluates a CUDA call; returns its error from the enclosing function unless it succeeded.
macro_rules! cu {
    ($e:expr) => {{
        let r = unsafe { $e };
        if r != zlocm_cuda::CUDA_SUCCESS {
            return crate::imp::ctx::hip(r);
        }
    }};
}
pub(crate) use cu;

/// Returns the error from the enclosing function, or the value.
macro_rules! tri {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(e) => return e,
        }
    };
}
pub(crate) use tri;

/// The driver, initialized; `hipErrorNoDevice` without one.
pub fn initialized() -> Result<&'static Driver, hipError_t> {
    static INIT: OnceLock<Result<(), hipError_t>> = OnceLock::new();
    let d = driver().map_err(|_| hipErrorNoDevice)?;
    (*INIT.get_or_init(|| check(unsafe { (d.cuInit)(0) })))?;
    Ok(d)
}

pub fn device_count() -> c_int {
    let Ok(d) = initialized() else { return 0 };
    let mut n = 0;
    if unsafe { (d.cuDeviceGetCount)(&mut n) } != 0 { 0 } else { n }
}

/// A CUDA attribute of `device`.
pub fn attribute(device: c_int, a: c_int) -> Result<c_int, hipError_t> {
    let d = initialized()?;
    let mut v = 0;
    // SAFETY: writes one int.
    check(unsafe { (d.cuDeviceGetAttribute)(&mut v, a, device) })?;
    Ok(v)
}

pub fn check_device(device: c_int) -> Result<(), hipError_t> {
    if (0..device_count()).contains(&device) { Ok(()) } else { Err(hipErrorInvalidDevice) }
}

thread_local! {
    static CURRENT: Cell<c_int> = const { Cell::new(0) };
    /// The device whose primary context is current on this thread, if any.
    static BOUND: Cell<Option<c_int>> = const { Cell::new(None) };
}

pub fn current() -> c_int {
    CURRENT.with(Cell::get)
}

pub fn set_current(device: c_int) -> Result<(), hipError_t> {
    check_device(device)?;
    CURRENT.with(|c| c.set(device));
    Ok(())
}

/// Primary contexts retained so far, by device. Retained once and kept for the life of the process.
static CONTEXTS: Mutex<Vec<(c_int, usize)>> = Mutex::new(Vec::new());

/// The device whose primary context `ctx` is.
pub fn device_of(ctx: CUcontext) -> Option<c_int> {
    CONTEXTS.lock().unwrap().iter().find(|(_, c)| *c == ctx as usize).map(|(d, _)| *d)
}

/// The primary context of `device`, retained on first use.
pub fn primary(d: &Driver, device: c_int) -> Result<CUcontext, hipError_t> {
    check_device(device)?;
    let mut all = CONTEXTS.lock().unwrap();
    if let Some(&(_, c)) = all.iter().find(|(dev, _)| *dev == device) {
        return Ok(c as CUcontext);
    }
    let mut ctx = std::ptr::null_mut();
    check(unsafe { (d.cuDevicePrimaryCtxRetain)(&mut ctx, device) })?;
    all.push((device, ctx as usize));
    Ok(ctx)
}

/// The driver, with the current device's primary context current on this thread.
pub fn bind() -> Result<&'static Driver, hipError_t> {
    let d = initialized()?;
    let device = current();
    if BOUND.with(Cell::get) != Some(device) {
        check_device(device)?;
        check(unsafe { (d.cuCtxSetCurrent)(primary(d, device)?) })?;
        BOUND.with(|b| b.set(Some(device)));
    }
    Ok(d)
}

/// Runs `f` with the primary context of `device` current on the thread and the thread's context restored after,
/// in relaxed capture mode (freeing is allowed while another thread captures); nothing runs without a driver.
pub fn on_device(device: c_int, f: impl FnOnce(&'static Driver)) {
    let Ok(d) = initialized() else { return };
    let Ok(c) = primary(d, device) else { return };
    let _relaxed = RelaxedCapture::new(d);
    // SAFETY: a primary context, retained for the life of the process, pushed and popped again.
    if unsafe { (d.cuCtxPushCurrent_v2)(c) } != zlocm_cuda::CUDA_SUCCESS {
        return;
    }
    f(d);
    let mut popped = std::ptr::null_mut();
    // SAFETY: pops the context pushed above.
    unsafe { (d.cuCtxPopCurrent_v2)(&mut popped) };
}

/// While it lives, the thread's stream capture mode is relaxed, so loading a kernel during a capture (which
/// allocates and copies its code object) does not invalidate it; the mode before is restored on drop.
pub struct RelaxedCapture(&'static Driver, std::ffi::c_uint);

impl RelaxedCapture {
    /// `CU_STREAM_CAPTURE_MODE_RELAXED`.
    const RELAXED: std::ffi::c_uint = 2;

    pub fn new(d: &'static Driver) -> RelaxedCapture {
        let mut mode = Self::RELAXED;
        // SAFETY: exchanges a per-thread setting.
        unsafe { (d.cuThreadExchangeStreamCaptureMode)(&mut mode) };
        RelaxedCapture(d, mode)
    }
}

impl Drop for RelaxedCapture {
    fn drop(&mut self) {
        let mut mode = self.1;
        // SAFETY: as in new.
        unsafe { (self.0.cuThreadExchangeStreamCaptureMode)(&mut mode) };
    }
}

/// The architecture the devices pretend to be: `ZLOCM_ARCH` (default gfx950).
pub fn profile() -> &'static zlocm_isa::Profile {
    static P: OnceLock<&'static zlocm_isa::Profile> = OnceLock::new();
    P.get_or_init(|| {
        let name = std::env::var("ZLOCM_ARCH").unwrap_or_else(|_| "gfx950".into());
        zlocm_isa::profile(&name).unwrap_or_else(|| {
            eprintln!("zlocm: unknown ZLOCM_ARCH {name}, using gfx950");
            zlocm_isa::profile("gfx950").unwrap()
        })
    })
}
