//! The device and CUDA context a math library's call works in, as ROCm's libraries have it: HIP's current device
//! (`hipGetDevice` of the libamdhip64 the process has), whose primary context is current for the call, and the
//! thread's context as it was again after the call.
//!
//! zlocm's HIP makes a device's context current lazily (at its next call that needs it), so the context current
//! when a library is called may be another device's, or none. Each entry point runs in [`entry`]: the HIP device's
//! primary context is pushed for the call, and a call on a handle switches to the handle's context ([`bind`]), the
//! one current when the handle was made, as ROCm's handles keep the device they were made on. Every context pushed
//! is popped when the entry point returns.
// Contexts and streams are the driver's handles, passed to it (which checks them), never dereferenced here.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::{Mutex, OnceLock};
use zlocm_cuda::{CUDA_SUCCESS, CUcontext, CUresult, Driver};

/// `CUDA_ERROR_NOT_INITIALIZED`: no driver.
const NOT_INITIALIZED: CUresult = 3;
/// `CUDA_ERROR_INVALID_CONTEXT`.
const INVALID_CONTEXT: CUresult = 201;

fn check(r: CUresult) -> Result<(), CUresult> {
    if r == CUDA_SUCCESS { Ok(()) } else { Err(r) }
}

/// The CUDA driver, initialized.
pub fn driver() -> Result<&'static Driver, CUresult> {
    let d = zlocm_cuda::driver().map_err(|_| NOT_INITIALIZED)?;
    static INIT: OnceLock<CUresult> = OnceLock::new();
    // SAFETY: initializes the driver; repeated calls do nothing.
    check(*INIT.get_or_init(|| unsafe { (d.cuInit)(0) }))?;
    Ok(d)
}

type GetDevice = unsafe extern "C" fn(*mut c_int) -> c_int;

/// `hipGetDevice` of the HIP runtime the process has: in the libamdhip64 it loaded, else among the process's global
/// symbols (a program linking the HIP runtime statically). Looked up again until found.
fn hip_get_device() -> Option<GetDevice> {
    use libloading::os::unix::{Library, RTLD_LAZY};
    const RTLD_NOLOAD: c_int = 4;
    static F: OnceLock<usize> = OnceLock::new();
    if let Some(&f) = F.get() {
        // SAFETY: the address of hipGetDevice, in a library that stays loaded.
        return Some(unsafe { std::mem::transmute::<usize, GetDevice>(f) });
    }
    // SAFETY: opens a library the process has loaded (running no initializer), or the process itself; only an
    // address is taken, and the library is never closed (the handle is leaked).
    let f = unsafe {
        ["libamdhip64.so.7", "libamdhip64.so"]
            .iter()
            .find_map(|name| Library::open(Some(*name), RTLD_LAZY | RTLD_NOLOAD).ok())
            .into_iter()
            .chain([Library::this()])
            .find_map(|lib| {
                let f = lib.get::<*mut c_void>(b"hipGetDevice\0").ok().map(|f| *f as usize).filter(|&f| f != 0);
                std::mem::forget(lib);
                f
            })
    }?;
    let f = *F.get_or_init(|| f);
    // SAFETY: as above.
    Some(unsafe { std::mem::transmute::<usize, GetDevice>(f) })
}

/// The thread's device: HIP's current device when the process has the HIP runtime, else the current context's
/// device, else 0 (HIP's default).
pub fn current() -> c_int {
    if let Some(f) = hip_get_device() {
        let mut device = 0;
        // SAFETY: writes the device.
        if unsafe { f(&mut device) } == 0 {
            return device;
        }
    }
    let Ok(d) = driver() else { return 0 };
    let (mut ctx, mut device) = (std::ptr::null_mut(), 0);
    // SAFETY: writes the current context (null when there is none), then its device.
    unsafe {
        if (d.cuCtxGetCurrent)(&mut ctx) != CUDA_SUCCESS
            || ctx.is_null()
            || (d.cuCtxGetDevice)(&mut device) != CUDA_SUCCESS
        {
            return 0;
        }
    }
    device
}

/// The primary context of `device`, retained on first use and kept for the life of the process.
pub fn primary(device: c_int) -> Result<CUcontext, CUresult> {
    static CONTEXTS: Mutex<Vec<(c_int, usize)>> = Mutex::new(Vec::new());
    let d = driver()?;
    let mut all = CONTEXTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&(_, c)) = all.iter().find(|(dev, _)| *dev == device) {
        return Ok(c as CUcontext);
    }
    let mut ctx = std::ptr::null_mut();
    // SAFETY: writes the context, retained for the process.
    check(unsafe { (d.cuDevicePrimaryCtxRetain)(&mut ctx, device) })?;
    all.push((device, ctx as usize));
    Ok(ctx)
}

/// The context current on the thread; `CUDA_ERROR_INVALID_CONTEXT` when there is none.
pub fn context() -> Result<CUcontext, CUresult> {
    let d = driver()?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: writes the current context.
    check(unsafe { (d.cuCtxGetCurrent)(&mut ctx) })?;
    if ctx.is_null() { Err(INVALID_CONTEXT) } else { Ok(ctx) }
}

/// The context `stream` was made in; `None` for the null stream (the current context's) or a failure.
pub fn of_stream(stream: zlocm_cuda::CUstream) -> Option<CUcontext> {
    if stream.is_null() {
        return None;
    }
    let mut ctx = std::ptr::null_mut();
    // SAFETY: a stream the caller passed; writes its context.
    (unsafe { (driver().ok()?.cuStreamGetCtx)(stream, &mut ctx) } == CUDA_SUCCESS && !ctx.is_null()).then_some(ctx)
}

/// The context device memory `p` was allocated in, if the driver knows it.
pub fn of_pointer(p: u64) -> Option<CUcontext> {
    if p == 0 {
        return None;
    }
    let mut ctx: CUcontext = std::ptr::null_mut();
    // SAFETY: writes the attribute, a context, for any address.
    let r =
        unsafe { (driver().ok()?.cuPointerGetAttribute)((&raw mut ctx).cast(), zlocm_cuda::pointer_attr::CONTEXT, p) };
    (r == CUDA_SUCCESS && !ctx.is_null()).then_some(ctx)
}

thread_local! {
    /// Whether an entry point of this library runs on the thread, and how many contexts it pushed.
    static FRAME: Cell<Option<u32>> = const { Cell::new(None) };
}

/// Pops what the outermost [`entry`] pushed, on return or unwinding.
struct Frame;

impl Drop for Frame {
    fn drop(&mut self) {
        let pushed = FRAME.with(|f| f.replace(None)).unwrap_or(0);
        if pushed == 0 {
            return;
        }
        if let Ok(d) = driver() {
            for _ in 0..pushed {
                let mut popped = std::ptr::null_mut();
                // SAFETY: pops a context `bind` pushed.
                unsafe { (d.cuCtxPopCurrent_v2)(&mut popped) };
            }
        }
    }
}

/// Runs an entry point's work `f` with the primary context of HIP's current device ([`current`]) current, and the
/// thread's context stack as it was again after. Within `f`, [`bind`] switches to a handle's context until the
/// outermost `entry` returns. Without a driver or device, `f` runs in whatever context is current (none): calls
/// that need one fail as they would.
pub fn entry<T>(f: impl FnOnce() -> T) -> T {
    if FRAME.with(Cell::get).is_some() {
        return f();
    }
    FRAME.with(|c| c.set(Some(0)));
    let _frame = Frame;
    if let Ok(ctx) = primary(current()) {
        let _ = bind(ctx);
    }
    f()
}

/// Runs `f` with the caller's context current so a library over HIP can bind its own, then restores the
/// caller's context and the contexts pushed by [`entry`].
pub fn outside<T>(f: impl FnOnce() -> T) -> T {
    struct Restore {
        driver: &'static Driver,
        frame: Option<u32>,
        popped: Vec<CUcontext>,
        caller: Option<CUcontext>,
    }

    impl Drop for Restore {
        fn drop(&mut self) {
            if let Some(caller) = self.caller {
                let mut current = std::ptr::null_mut();
                // SAFETY: the caller's context is live, or null to clear a context bound by HIP.
                unsafe {
                    if (self.driver.cuCtxGetCurrent)(&mut current) == CUDA_SUCCESS && current != caller {
                        (self.driver.cuCtxSetCurrent)(caller);
                    }
                }
            }
            for &ctx in self.popped.iter().rev() {
                // SAFETY: a live context popped below, popped again by `entry`.
                unsafe { (self.driver.cuCtxPushCurrent_v2)(ctx) };
            }
            FRAME.with(|frame| frame.set(self.frame));
        }
    }

    let Ok(d) = driver() else { return f() };
    let frame = FRAME.with(|frame| frame.replace(None));
    let pushed = frame.unwrap_or(0);
    let mut restore = Restore { driver: d, frame, popped: Vec::with_capacity(pushed as usize), caller: None };
    for _ in 0..pushed {
        let mut ctx = std::ptr::null_mut();
        // SAFETY: pops a context `bind` pushed.
        if unsafe { (d.cuCtxPopCurrent_v2)(&mut ctx) } != CUDA_SUCCESS {
            break;
        }
        restore.popped.push(ctx);
    }
    let mut caller = std::ptr::null_mut();
    // SAFETY: writes the current context, including null when there is none.
    if unsafe { (d.cuCtxGetCurrent)(&mut caller) } == CUDA_SUCCESS {
        restore.caller = Some(caller);
    }
    f()
}

/// Makes `ctx` (a live context) current on the thread: until the outermost [`entry`] returns when one runs, for
/// good otherwise.
pub fn bind(ctx: CUcontext) -> Result<(), CUresult> {
    let d = driver()?;
    let mut now = std::ptr::null_mut();
    // SAFETY: writes the current context.
    check(unsafe { (d.cuCtxGetCurrent)(&mut now) })?;
    if now == ctx {
        return Ok(());
    }
    match FRAME.with(Cell::get) {
        Some(pushed) => {
            // SAFETY: the caller's live context, popped by `entry`.
            check(unsafe { (d.cuCtxPushCurrent_v2)(ctx) })?;
            FRAME.with(|f| f.set(Some(pushed + 1)));
            Ok(())
        }
        // SAFETY: the caller's live context.
        None => check(unsafe { (d.cuCtxSetCurrent)(ctx) }),
    }
}

/// A context made current until dropped (pushed when it is not current already), the thread's context before current
/// again then.
pub struct Scope(bool);

impl Scope {
    /// Makes `ctx`, a live context, current.
    pub fn context(ctx: CUcontext) -> Result<Self, CUresult> {
        if context().ok() == Some(ctx) {
            return Ok(Self(false));
        }
        // SAFETY: the caller's live context, popped on drop.
        check(unsafe { (driver()?.cuCtxPushCurrent_v2)(ctx) })?;
        Ok(Self(true))
    }

    /// Makes `device`'s primary context current.
    pub fn enter(device: c_int) -> Result<Self, CUresult> {
        Self::context(primary(device)?)
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if self.0
            && let Ok(d) = driver()
        {
            let mut popped = std::ptr::null_mut();
            // SAFETY: pops the context pushed.
            unsafe { (d.cuCtxPopCurrent_v2)(&mut popped) };
        }
    }
}

/// The contexts of objects known by address only (handles a library passes through from NVIDIA's, as hipSPARSE's
/// are cuSPARSE's): each is recorded with the context current when it was made, and [`Owners::bind`] makes that
/// context current for a call on it.
pub struct Owners(Mutex<Option<HashMap<usize, usize>>>);

impl Owners {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// Records `object` as made in the current context.
    pub fn insert(&self, object: *const c_void) {
        if object.is_null() {
            return;
        }
        if let Ok(ctx) = context() {
            let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
            map.get_or_insert_with(HashMap::new).insert(object as usize, ctx as usize);
        }
    }

    /// Forgets `object` (destroyed).
    pub fn remove(&self, object: *const c_void) {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = map.as_mut() {
            m.remove(&(object as usize));
        }
    }

    /// The context `object` was made in, if recorded.
    pub fn get(&self, object: *const c_void) -> Option<CUcontext> {
        let map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        map.as_ref()?.get(&(object as usize)).map(|&c| c as CUcontext)
    }

    /// Makes the context `object` was made in current ([`bind`]); nothing for an unknown object.
    pub fn bind(&self, object: *const c_void) -> Result<(), CUresult> {
        match self.get(object) {
            Some(ctx) => bind(ctx),
            None => Ok(()),
        }
    }
}

impl Default for Owners {
    fn default() -> Self {
        Self::new()
    }
}

/// While it lives, the thread's stream capture mode is relaxed: work that is no stream work (loading a module,
/// allocating) does not invalidate a capture on another stream or fail in one; the mode before is restored on drop.
pub struct RelaxedCapture(&'static Driver, std::ffi::c_uint);

impl RelaxedCapture {
    /// `CU_STREAM_CAPTURE_MODE_RELAXED`.
    const RELAXED: std::ffi::c_uint = 2;

    pub fn new(d: &'static Driver) -> Self {
        let mut mode = Self::RELAXED;
        // SAFETY: exchanges a per-thread setting.
        unsafe { (d.cuThreadExchangeStreamCaptureMode)(&mut mode) };
        Self(d, mode)
    }
}

impl Drop for RelaxedCapture {
    fn drop(&mut self) {
        let mut mode = self.1;
        // SAFETY: as in new.
        unsafe { (self.0.cuThreadExchangeStreamCaptureMode)(&mut mode) };
    }
}
