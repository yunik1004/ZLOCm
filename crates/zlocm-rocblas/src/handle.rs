//! rocBLAS handles: each is zlocm's [`Handle`], boxed, with a cuBLAS handle and the state rocBLAS keeps (stream,
//! pointer, atomics and math modes, performance metric, events, device memory). Its cuBLAS handle keeps cuBLAS's own
//! default workspace, which cuBLAS allocates when the handle is made and which works in a stream being captured; its
//! device memory is allocated when first borrowed (see `memory`). A handle belongs to the device
//! current when it was made (HIP's, `zlocm_kernels::device::current`); its calls run with that device's primary
//! context current and the thread's restored after, as rocBLAS switches the thread's device for them.

use crate::cublas::{self, Cu, cublas};
use std::ffi::c_int;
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

/// A rocBLAS handle.
pub struct Handle {
    pub cublas: Cu,
    pub ctx: CUcontext,
    pub device: c_int,
    pub stream: CUstream,
    pub pointer_mode: u32,
    pub batch_alpha_stride: i64,
    pub batch_beta_stride: i64,
    pub atomics_mode: u32,
    pub math_mode: u32,
    pub metric: u32,
    pub check_numerics: u32,
    pub fitness: *mut f64,
    pub start_event: CUevent,
    pub stop_event: CUevent,
    /// The device memory, null until first borrowed when rocBLAS-managed or of the size the environment gave.
    pub mem: CUdeviceptr,
    /// Whether the handle's allocation is stream-ordered.
    pub mem_async: bool,
    /// The device memory's size: what `rocblas_get_device_memory_size` reports, allocated or not.
    pub mem_size: usize,
    pub mem_in_use: usize,
    pub owner: Owner,
    pub query: bool,
    pub query_size: usize,
    /// Device memory comes from the stream's pool per allocation (`ROCBLAS_STREAM_ORDER_ALLOC`).
    pub stream_order: bool,
    /// The numerics checks' four flags on the device, allocated by the first check.
    pub numerics_flags: std::cell::Cell<CUdeviceptr>,
    /// The workspace cuBLAS was last given (address, bytes); `None` while it has its default pool.
    pub lent: std::cell::Cell<Option<(CUdeviceptr, usize)>>,
    /// ROCm's own rocBLAS handle beside this one (`real`), null until first used, and the stream it was last given.
    pub real: std::cell::Cell<*mut std::ffi::c_void>,
    pub real_stream: std::cell::Cell<*mut std::ffi::c_void>,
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

/// The default size of a handle's device memory: the size `rocblas_device_malloc_set_default_memory_size` set on
/// this thread for the next handle, else [`arch_memory_size`].
fn default_memory_size() -> usize {
    match crate::memory::take_default_size() {
        0 => arch_memory_size(),
        next => next,
    }
}

/// rocBLAS's default device memory size for the architecture zlocm reports (128 MiB on gfx950, 32 MiB on others),
/// which it also adds to a size it grows its memory to.
pub fn arch_memory_size() -> usize {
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

/// A context current while alive (`zlocm_kernels::device::Scope`).
pub struct Current(#[allow(dead_code)] zlocm_kernels::device::Scope);

impl Current {
    /// # Safety
    /// `ctx` is a live context.
    pub unsafe fn push(_: &'static Driver, ctx: CUcontext) -> Result<Self, rocblas_status> {
        zlocm_kernels::device::Scope::context(ctx).map(Self).map_err(cuda_status)
    }
}

impl Handle {
    /// A handle on the current device.
    pub fn create() -> Result<Box<Self>, rocblas_status> {
        let d = driver()?;
        let device = zlocm_kernels::device::current();
        let ctx = zlocm_kernels::device::primary(device).map_err(|_| rocblas_status_invalid_handle)?;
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
            batch_alpha_stride: 0,
            batch_beta_stride: 0,
            atomics_mode: 0,
            math_mode: 0,
            metric: 0,
            check_numerics: env_number("ROCBLAS_CHECK_NUMERICS").unwrap_or(0) as u32,
            fitness: std::ptr::null_mut(),
            start_event: std::ptr::null_mut(),
            stop_event: std::ptr::null_mut(),
            mem: 0,
            mem_async: false,
            mem_size: 0,
            mem_in_use: 0,
            owner: Owner::Rocblas,
            query: false,
            query_size: 0,
            stream_order: env_number("ROCBLAS_STREAM_ORDER_ALLOC").is_some_and(|v| v != 0),
            numerics_flags: std::cell::Cell::new(0),
            lent: std::cell::Cell::new(None),
            real: std::cell::Cell::new(std::ptr::null_mut()),
            real_stream: std::cell::Cell::new(std::ptr::null_mut()),
        });
        if let Some(v) = env_number("ROCBLAS_DEFAULT_ATOMICS_MODE") {
            h.atomics_mode = u32::from(v != 0);
        }
        ok(h.apply_atomics())?;
        // Device memory of the size rocBLAS's constructor gives it, allocated when first borrowed: rocBLAS allocates
        // it here, which costs every handle (hipBLAS and hipSOLVER make one per handle, torch one per thread) its
        // default size whether or not it ever borrows.
        let env = env_number("ROCBLAS_DEVICE_MEMORY_SIZE");
        match env {
            Some(size) if size != 0 => {
                h.mem_size = size as usize;
                h.owner = Owner::UserManaged;
            }
            Some(_) => {}
            None => h.mem_size = default_memory_size(),
        }
        Ok(h)
    }

    /// The handle behind `handle`, or `rocblas_status_invalid_handle` for null; its context is current until the
    /// entry point returns.
    ///
    /// # Safety
    /// `handle` is null or a live handle of `rocblas_create_handle`, used by no other thread during the call.
    pub unsafe fn of<'a>(handle: rocblas_handle) -> Result<&'a mut Self, rocblas_status> {
        // SAFETY: the caller's.
        let h = unsafe { Self::peek(handle) }?;
        zlocm_kernels::device::bind(h.ctx).map_err(cuda_status)?;
        Ok(h)
    }

    /// The handle behind `handle`, as [`Handle::of`] but leaving the thread's context alone (for reading its state).
    ///
    /// # Safety
    /// As [`Handle::of`].
    pub unsafe fn peek<'a>(handle: rocblas_handle) -> Result<&'a mut Self, rocblas_status> {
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
        h.lend_cublas();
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

    /// As [`Handle::blas`], but `f` also runs in a device memory size query (untimed), which it answers itself
    /// (`query::report`).
    ///
    /// # Safety
    /// As [`Handle::of`].
    pub unsafe fn blas_answering(
        handle: rocblas_handle,
        f: impl FnOnce(&mut Self) -> rocblas_status,
    ) -> rocblas_status {
        // SAFETY: the caller's.
        unsafe { Self::with(handle, |h| if h.query { f(h) } else { h.timed(f) }) }
    }

    /// Whether a result for the host (host pointer mode) cannot be written: reading it back waits for the stream,
    /// which a capture of it forbids (and which would invalidate the capture). rocBLAS's hipStreamSynchronize is
    /// refused there and it returns `rocblas_status_internal_error`, as the caller then does, the capture going on.
    pub fn host_result_in_capture(&self) -> bool {
        self.pointer_mode == 0 && self.capturing() != Ok(false)
    }

    /// Runs `f` between the handle's start and stop events, when set, the handle's device memory allocated (as
    /// rocBLAS has it from the handle's creation, outside a capture of its stream) and its free part cuBLAS's
    /// workspace.
    pub fn timed(&mut self, f: impl FnOnce(&mut Self) -> rocblas_status) -> rocblas_status {
        self.ensure_memory();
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

    /// Whether the handle's stream is being captured (actively, or invalidated), as rocBLAS's
    /// `is_stream_in_capture_mode`; `Err` when CUDA cannot tell (the legacy stream while another is captured).
    pub fn capturing(&self) -> Result<bool, rocblas_status> {
        if self.stream.is_null() {
            return Ok(false);
        }
        let d = driver()?;
        let mut status = 0;
        // SAFETY: the handle's stream; writes its capture status.
        cu_ok(unsafe { (d.cuStreamIsCapturing)(self.stream, &mut status) })?;
        Ok(status != 0)
    }

    /// Frees what the handle holds.
    pub fn destroy(self) -> rocblas_status {
        crate::real::destroyed(&self);
        let Ok(d) = driver() else { return rocblas_status_internal_error };
        // SAFETY: as above.
        let Ok(_current) = (unsafe { Current::push(d, self.ctx) }) else { return rocblas_status_internal_error };
        let s = cublas!(cublasDestroy_v2(self.cublas) as fn(Cu));
        // SAFETY: memory the handle allocated.
        unsafe {
            if self.numerics_flags.get() != 0 {
                (d.cuMemFree_v2)(self.numerics_flags.get());
            }
        }
        if self.mem != 0 && self.owner != Owner::UserOwned {
            self.release(d, self.mem);
        }
        s
    }
}
