//! rocBLAS handles: each is zlocm's [`Handle`], boxed, with a cuBLAS handle and the state rocBLAS keeps (stream,
//! pointer, atomics and math modes, performance metric, events, device memory). A handle belongs to the device
//! current when it was made (HIP's, asked of libamdhip64 when the process has it, else the CUDA context's device,
//! else device 0); its calls run with that device's primary context current and the thread's restored after, as
//! rocBLAS switches the thread's device for them.

use crate::cublas::{self, Cu, cublas};
use std::ffi::{c_int, c_void};
use std::sync::OnceLock;
use zlocm_cuda::{CUDA_SUCCESS, CUcontext, CUdeviceptr, CUevent, CUstream, Driver};
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::{rocblas_handle, rocblas_status};

/// Who owns a handle's device memory, as rocBLAS's `rocblas_device_memory_ownership`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// rocBLAS's, grown on demand (the default).
    Rocblas,
    /// rocBLAS's, of the size `rocblas_set_device_memory_size` (or `ROCBLAS_DEVICE_MEMORY_SIZE`) gave.
    UserManaged,
    /// The caller's (`rocblas_set_workspace`).
    UserOwned,
}

/// Bytes of the workspace each handle gives cuBLAS, which makes cuBLAS allocate nothing itself (so it works in a
/// stream being captured).
const CUBLAS_WORKSPACE: usize = 32 << 20;

/// A rocBLAS handle.
pub struct Handle {
    pub cublas: Cu,
    pub ctx: CUcontext,
    pub device: c_int,
    pub stream: CUstream,
    pub pointer_mode: u32,
    pub atomics_mode: u32,
    pub math_mode: u32,
    pub metric: u32,
    pub check_numerics: u32,
    pub fitness: *mut f64,
    pub start_event: CUevent,
    pub stop_event: CUevent,
    pub mem: CUdeviceptr,
    pub mem_size: usize,
    pub mem_in_use: usize,
    pub owner: Owner,
    pub query: bool,
    pub query_size: usize,
    /// Device memory comes from the stream's pool per allocation (`ROCBLAS_STREAM_ORDER_ALLOC`).
    pub stream_order: bool,
    workspace: CUdeviceptr,
}

/// The CUDA driver, initialized.
pub fn driver() -> Result<&'static Driver, rocblas_status> {
    static INIT: OnceLock<bool> = OnceLock::new();
    let d = zlocm_cuda::driver().map_err(|_| rocblas_status_internal_error)?;
    // SAFETY: initializing the driver, once.
    if *INIT.get_or_init(|| unsafe { (d.cuInit)(0) } == CUDA_SUCCESS) {
        Ok(d)
    } else {
        Err(rocblas_status_internal_error)
    }
}

/// The rocBLAS status of a failed CUDA driver call: out of memory is a memory error, the rest internal.
pub fn cuda_status(r: c_int) -> rocblas_status {
    match r {
        CUDA_SUCCESS => rocblas_status_success,
        2 => rocblas_status_memory_error,
        _ => rocblas_status_internal_error,
    }
}

/// `Ok` for CUDA's success, else its rocBLAS status.
pub fn cu_ok(r: c_int) -> Result<(), rocblas_status> {
    if r == CUDA_SUCCESS { Ok(()) } else { Err(cuda_status(r)) }
}

/// `Ok` for rocBLAS's success, else the status.
pub fn ok(s: rocblas_status) -> Result<(), rocblas_status> {
    if s == rocblas_status_success { Ok(()) } else { Err(s) }
}

/// The device the thread is on: HIP's current device when libamdhip64 is in the process, else that of the current
/// CUDA context, else 0.
fn current_device(d: &Driver) -> c_int {
    type GetDevice = unsafe extern "C" fn(*mut c_int) -> c_int;
    static HIP: OnceLock<Option<GetDevice>> = OnceLock::new();
    let hip = *HIP.get_or_init(|| {
        let this = libloading::os::unix::Library::this();
        // SAFETY: hipGetDevice's signature, from hip_runtime_api.h.
        unsafe { this.get::<GetDevice>(b"hipGetDevice\0").ok().map(|f| *f) }
    });
    let mut device = 0;
    // SAFETY: writes the device.
    if let Some(f) = hip
        && unsafe { f(&mut device) } == 0
    {
        return device;
    }
    let mut ctx = std::ptr::null_mut();
    // SAFETY: writes the current context, then its device.
    unsafe {
        if (d.cuCtxGetCurrent)(&mut ctx) == CUDA_SUCCESS
            && !ctx.is_null()
            && (d.cuCtxGetDevice)(&mut device) == CUDA_SUCCESS
        {
            return device;
        }
    }
    0
}

/// The default size of a handle's device memory: rocBLAS's for the architecture zlocm reports (128 MiB on gfx950,
/// 32 MiB on others), or the size `rocblas_device_malloc_set_default_memory_size` set on this thread for the next
/// handle.
fn default_memory_size() -> usize {
    let next = crate::memory::take_default_size();
    if next != 0 {
        return next;
    }
    match std::env::var("ZLOCM_ARCH").as_deref() {
        Ok("gfx1250") => 32 << 20,
        _ => 128 << 20,
    }
}

/// An environment variable as a number, as `strtoul(s, 0, 0)` reads it (decimal, `0x` hex or `0` octal).
pub fn env_number(name: &str) -> Option<u64> {
    let s = std::env::var(name).ok()?;
    let s = s.trim();
    let (digits, radix) = if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        (h, 16)
    } else if s.len() > 1 && s.starts_with('0') {
        (&s[1..], 8)
    } else {
        (s, 10)
    };
    let end = digits.find(|c: char| !c.is_digit(radix)).unwrap_or(digits.len());
    Some(u64::from_str_radix(&digits[..end], radix).unwrap_or(0))
}

/// Pushes `ctx` on the thread while alive, when it is not current already.
pub struct Current(Option<&'static Driver>);

impl Current {
    /// # Safety
    /// `ctx` is a live context.
    pub unsafe fn push(d: &'static Driver, ctx: CUcontext) -> Result<Self, rocblas_status> {
        let mut now = std::ptr::null_mut();
        // SAFETY: writes the current context.
        cu_ok(unsafe { (d.cuCtxGetCurrent)(&mut now) })?;
        if now == ctx {
            return Ok(Self(None));
        }
        // SAFETY: the caller's live context.
        cu_ok(unsafe { (d.cuCtxPushCurrent_v2)(ctx) })?;
        Ok(Self(Some(d)))
    }
}

impl Drop for Current {
    fn drop(&mut self) {
        if let Some(d) = self.0 {
            let mut popped = std::ptr::null_mut();
            // SAFETY: pops the context pushed.
            unsafe { (d.cuCtxPopCurrent_v2)(&mut popped) };
        }
    }
}

impl Handle {
    /// A handle on the current device.
    pub fn create() -> Result<Box<Self>, rocblas_status> {
        let d = driver()?;
        let device = current_device(d);
        let mut ctx = std::ptr::null_mut();
        // SAFETY: writes the device's primary context, retained for the life of the process.
        cu_ok(unsafe { (d.cuDevicePrimaryCtxRetain)(&mut ctx, device) }).map_err(|_| rocblas_status_invalid_handle)?;
        // SAFETY: the primary context, retained.
        let _current = unsafe { Current::push(d, ctx) }?;
        let mut cu = std::ptr::null_mut();
        cublas::library().map_err(|e| {
            zlocm_entry::warn_once(e);
            rocblas_status_internal_error
        })?;
        ok(cublas!(cublasCreate_v2(&mut cu) as fn(*mut Cu)))?;
        let mut h = Box::new(Self {
            cublas: cu,
            ctx,
            device,
            stream: std::ptr::null_mut(),
            pointer_mode: 0,
            atomics_mode: 0,
            math_mode: 0,
            metric: 0,
            check_numerics: env_number("ROCBLAS_CHECK_NUMERICS").unwrap_or(0) as u32,
            fitness: std::ptr::null_mut(),
            start_event: std::ptr::null_mut(),
            stop_event: std::ptr::null_mut(),
            mem: 0,
            mem_size: 0,
            mem_in_use: 0,
            owner: Owner::Rocblas,
            query: false,
            query_size: 0,
            stream_order: env_number("ROCBLAS_STREAM_ORDER_ALLOC").is_some_and(|v| v != 0),
            workspace: 0,
        });
        if let Some(v) = env_number("ROCBLAS_DEFAULT_ATOMICS_MODE") {
            h.atomics_mode = u32::from(v != 0);
        }
        ok(h.apply_atomics())?;
        // SAFETY: device memory for cuBLAS's workspace, freed with the handle.
        if unsafe { (d.cuMemAlloc_v2)(&mut h.workspace, CUBLAS_WORKSPACE) } != CUDA_SUCCESS {
            h.workspace = 0;
        }
        ok(h.apply_workspace())?;
        // Device memory as rocBLAS's constructor has it.
        let env = env_number("ROCBLAS_DEVICE_MEMORY_SIZE");
        match env {
            Some(size) if size != 0 => {
                h.mem_size = size as usize;
                h.owner = Owner::UserManaged;
            }
            Some(_) => {}
            None => h.mem_size = default_memory_size(),
        }
        if !h.stream_order && h.mem_size != 0 {
            // SAFETY: the handle's device memory, freed with it.
            cu_ok(unsafe { (d.cuMemAlloc_v2)(&mut h.mem, h.mem_size) })?;
        }
        Ok(h)
    }

    /// The handle behind `handle`, or `rocblas_status_invalid_handle` for null.
    ///
    /// # Safety
    /// `handle` is null or a live handle of `rocblas_create_handle`, used by no other thread during the call.
    pub unsafe fn of<'a>(handle: rocblas_handle) -> Result<&'a mut Self, rocblas_status> {
        // SAFETY: the caller's.
        unsafe { handle.cast::<Self>().as_mut() }.ok_or(rocblas_status_invalid_handle)
    }

    /// Runs `f` on the handle with its device's context current.
    ///
    /// # Safety
    /// As [`Handle::of`].
    pub unsafe fn with(handle: rocblas_handle, f: impl FnOnce(&mut Self) -> rocblas_status) -> rocblas_status {
        // SAFETY: the caller's.
        let h = match unsafe { Self::of(handle) } {
            Ok(h) => h,
            Err(s) => return s,
        };
        let d = match driver() {
            Ok(d) => d,
            Err(s) => return s,
        };
        // SAFETY: the handle's primary context, retained.
        let _current = match unsafe { Current::push(d, h.ctx) } {
            Ok(c) => c,
            Err(s) => return s,
        };
        f(h)
    }

    /// Runs the BLAS operation `f` on the handle: nothing but `rocblas_status_size_unchanged` when the handle is in
    /// a device memory size query (`f` needs no device memory of the handle's), else `f` between the handle's start
    /// and stop events, if set.
    ///
    /// # Safety
    /// As [`Handle::of`].
    pub unsafe fn blas(handle: rocblas_handle, f: impl FnOnce(&mut Self) -> rocblas_status) -> rocblas_status {
        // SAFETY: the caller's.
        unsafe {
            Self::with(handle, |h| {
                if h.query {
                    return rocblas_status_size_unchanged;
                }
                h.timed(f)
            })
        }
    }

    /// Runs `f` between the handle's start and stop events, when set.
    pub fn timed(&mut self, f: impl FnOnce(&mut Self) -> rocblas_status) -> rocblas_status {
        let d = driver().ok();
        if let Some(d) = d
            && !self.start_event.is_null()
        {
            // SAFETY: the caller's event, on the handle's stream.
            unsafe { (d.cuEventRecord)(self.start_event, self.stream) };
        }
        let s = f(self);
        if let Some(d) = d
            && !self.stop_event.is_null()
        {
            // SAFETY: as above.
            unsafe { (d.cuEventRecord)(self.stop_event, self.stream) };
        }
        s
    }

    /// Sets cuBLAS's atomics mode to the handle's (any value but `rocblas_atomics_not_allowed` allows them).
    pub fn apply_atomics(&self) -> rocblas_status {
        cublas!(cublasSetAtomicsMode(self.cublas, u32::from(self.atomics_mode != 0)) as fn(Cu, u32))
    }

    /// Gives cuBLAS the handle's workspace (cuBLAS forgets it when its stream changes).
    pub fn apply_workspace(&self) -> rocblas_status {
        if self.workspace == 0 {
            return rocblas_status_success;
        }
        let ws = self.workspace as *mut c_void;
        cublas!(cublasSetWorkspace_v2(self.cublas, ws, CUBLAS_WORKSPACE) as fn(Cu, *mut c_void, usize))
    }

    /// Frees what the handle holds.
    pub fn destroy(self) -> rocblas_status {
        let Ok(d) = driver() else { return rocblas_status_internal_error };
        // SAFETY: as above.
        let Ok(_current) = (unsafe { Current::push(d, self.ctx) }) else { return rocblas_status_internal_error };
        let s = cublas!(cublasDestroy_v2(self.cublas) as fn(Cu));
        // SAFETY: memory the handle allocated.
        unsafe {
            if self.workspace != 0 {
                (d.cuMemFree_v2)(self.workspace);
            }
            if self.mem != 0 && self.owner != Owner::UserOwned {
                if self.stream_order {
                    (d.cuMemFreeAsync)(self.mem, self.stream);
                } else {
                    (d.cuMemFree_v2)(self.mem);
                }
            }
        }
        s
    }
}
