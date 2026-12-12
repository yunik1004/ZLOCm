//! MIOpen handles: the stream work goes to (a HIP stream is a CUDA stream), a cuDNN handle made on first use,
//! the allocator MIOpen's internal buffers come from, and kernel timing (`miopenEnableProfiling`).

use crate::cudnn::{self, Core, call};
use crate::entry::{R, Status, check, deref, status};
use crate::object::{self, Kind};
use std::ffi::{c_char, c_void};
use zlocm_cuda::{CUDA_SUCCESS, CUstream, driver};
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;

/// A MIOpen handle.
pub struct Handle {
    pub stream: CUstream,
    cudnn: cudnn::Handle,
    allocator: miopenAllocatorFunction,
    deallocator: miopenDeallocatorFunction,
    allocator_context: *mut c_void,
    profiling: bool,
    time: f32,
    /// `miopenTuningPolicy_t`: with `miopenTuningPolicySearch` or `miopenTuningPolicySearchDbUpdate`, Find
    /// benchmarks every time.
    pub tuning_policy: u32,
}

impl Kind for Handle {
    const TAG: u64 = 0x7a6c_6f63_6d68_646c;
}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.cudnn.is_null()
            && let Ok(c) = Core::get()
        {
            // SAFETY: the handle this one made.
            unsafe { (c.cudnnDestroy)(self.cudnn) };
        }
    }
}

/// A driver call's result as MIOpen's: `miopenStatusAllocFailed` for out of memory, else an internal error.
pub fn cu(r: zlocm_cuda::CUresult) -> R {
    match r {
        CUDA_SUCCESS => Ok(()),
        2 => Err(miopenStatusAllocFailed),
        _ => {
            if zlocm_entry::tracing() {
                eprintln!("zlocm: MIOpen: CUDA driver error {r}");
            }
            Err(miopenStatusInternalError)
        }
    }
}

/// The CUDA driver, or `miopenStatusNotInitialized`.
pub fn drv() -> R<&'static zlocm_cuda::Driver> {
    driver().map_err(|_| miopenStatusNotInitialized)
}

/// Device memory MIOpen uses internally, freed in stream order when dropped.
pub struct Scratch {
    pub ptr: u64,
    stream: CUstream,
    user: Option<(miopenDeallocatorFunction, *mut c_void)>,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if self.ptr == 0 {
            return;
        }
        match self.user {
            // SAFETY: memory the program's allocator gave, returned to its deallocator.
            Some((Some(free), ctx)) => unsafe { free(ctx, self.ptr as *mut c_void) },
            Some((None, _)) => {}
            None => {
                if let Ok(d) = driver() {
                    // SAFETY: memory `cuMemAllocAsync` gave on this stream.
                    unsafe { (d.cuMemFreeAsync)(self.ptr, self.stream) };
                }
            }
        }
    }
}

impl Handle {
    fn new(stream: CUstream) -> Self {
        Self {
            stream,
            cudnn: std::ptr::null_mut(),
            allocator: None,
            deallocator: None,
            allocator_context: std::ptr::null_mut(),
            profiling: false,
            time: 0.0,
            tuning_policy: miopenTuningPolicy_t::miopenTuningPolicyNone,
        }
    }

    /// The handle's cuDNN handle, made on first use, set to the handle's stream.
    pub fn cudnn(&mut self) -> R<cudnn::Handle> {
        let c = Core::get()?;
        if self.cudnn.is_null() {
            let mut h = std::ptr::null_mut();
            call!(c.cudnnCreate(&mut h))?;
            self.cudnn = h;
        }
        call!(c.cudnnSetStream(self.cudnn, self.stream))?;
        Ok(self.cudnn)
    }

    /// `bytes` of device memory (at least one byte) on the handle's stream, from the program's allocator when it set
    /// one (`miopenSetAllocator`).
    pub fn scratch(&self, bytes: usize) -> R<Scratch> {
        let bytes = bytes.max(1);
        if let Some(alloc) = self.allocator {
            // SAFETY: the program's allocator, called as MIOpen calls it.
            let p = unsafe { alloc(self.allocator_context, bytes) };
            if p.is_null() {
                return Err(miopenStatusAllocFailed);
            }
            return Ok(Scratch {
                ptr: p as u64,
                stream: self.stream,
                user: Some((self.deallocator, self.allocator_context)),
            });
        }
        let d = drv()?;
        let mut p = 0;
        // SAFETY: allocates on the handle's stream.
        cu(unsafe { (d.cuMemAllocAsync)(&mut p, bytes, self.stream) })?;
        Ok(Scratch { ptr: p, stream: self.stream, user: None })
    }

    /// Runs `f`, the work of one call, timing it on the stream when profiling is enabled.
    pub fn timed<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        if !self.profiling {
            return f(self);
        }
        let d = drv()?;
        let (mut start, mut stop) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: events made, recorded on the handle's stream and destroyed here.
        unsafe {
            cu((d.cuEventCreate)(&mut start, 0))?;
            cu((d.cuEventCreate)(&mut stop, 0))?;
            (d.cuEventRecord)(start, self.stream);
        }
        let r = f(self);
        // SAFETY: as above.
        unsafe {
            (d.cuEventRecord)(stop, self.stream);
            (d.cuEventSynchronize)(stop);
            let mut ms = 0f32;
            if (d.cuEventElapsedTime)(&mut ms, start, stop) == CUDA_SUCCESS {
                self.time = ms;
            }
            (d.cuEventDestroy_v2)(start);
            (d.cuEventDestroy_v2)(stop);
        }
        r
    }

    /// Milliseconds the stream takes for the work `f` queues, waited for.
    pub fn measure(&mut self, f: impl FnOnce(&mut Self) -> R) -> R<f32> {
        let d = drv()?;
        let (mut start, mut stop) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: events made, recorded on the handle's stream and destroyed here.
        unsafe {
            cu((d.cuEventCreate)(&mut start, 0))?;
            cu((d.cuEventCreate)(&mut stop, 0))?;
            (d.cuEventRecord)(start, self.stream);
        }
        let r = f(self);
        let mut ms = 0f32;
        // SAFETY: as above.
        unsafe {
            (d.cuEventRecord)(stop, self.stream);
            let done = cu((d.cuEventSynchronize)(stop));
            (d.cuEventElapsedTime)(&mut ms, start, stop);
            (d.cuEventDestroy_v2)(start);
            (d.cuEventDestroy_v2)(stop);
            done?;
        }
        r.map(|()| ms)
    }

    /// Copies `bytes` from host memory `src` to the device at `dst` in stream order; the host memory is read before
    /// this returns.
    pub fn upload(&self, dst: u64, src: &[u8]) -> R {
        let d = drv()?;
        // SAFETY: `src` is valid for its length; the copy is synchronized so it may be freed after.
        unsafe {
            cu((d.cuMemcpyHtoDAsync_v2)(dst, src.as_ptr().cast(), src.len(), self.stream))?;
            cu((d.cuStreamSynchronize)(self.stream))
        }
    }

    /// Copies `dst.len()` bytes from the device at `src` to host memory once the stream's work before is done.
    pub fn download(&self, dst: &mut [u8], src: u64) -> R {
        let d = drv()?;
        // SAFETY: `dst` is valid for its length; the copy completes before this returns.
        unsafe {
            cu((d.cuMemcpyDtoHAsync_v2)(dst.as_mut_ptr().cast(), src, dst.len(), self.stream))?;
            cu((d.cuStreamSynchronize)(self.stream))
        }
    }

    /// Copies `bytes` between device buffers in stream order.
    pub fn copy(&self, dst: u64, src: u64, bytes: usize) -> R {
        if bytes == 0 {
            return Ok(());
        }
        let d = drv()?;
        // SAFETY: both ranges are device memory of at least `bytes`, as the caller's arguments say.
        cu(unsafe { (d.cuMemcpyAsync)(dst, src, bytes, self.stream) })
    }

    /// Sets `bytes` of device memory to zero in stream order.
    pub fn zero(&self, dst: u64, bytes: usize) -> R {
        if bytes == 0 {
            return Ok(());
        }
        let d = drv()?;
        // SAFETY: device memory of at least `bytes`, as the caller's arguments say.
        cu(unsafe { (d.cuMemsetD8Async)(dst, 0, bytes, self.stream) })
    }
}

/// The handle `h`.
pub fn handle<'a>(h: miopenHandle_t) -> R<&'a mut Handle> {
    object::get_mut::<Handle, _>(h)
}

/// The current context, made current from device 0's primary one when there is none (MIOpen's handle uses the
/// current HIP device, whose context zlocm's HIP keeps current).
fn ensure_context() -> R {
    let d = drv()?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: reads the current context.
    cu(unsafe { (d.cuCtxGetCurrent)(&mut ctx) })?;
    if ctx.is_null() {
        // SAFETY: initializes the driver and makes device 0's primary context current.
        unsafe {
            cu((d.cuInit)(0))?;
            cu((d.cuDevicePrimaryCtxRetain)(&mut ctx, 0))?;
            cu((d.cuCtxSetCurrent)(ctx))?;
        }
    }
    Ok(())
}

pub fn miopenGetErrorString(error: miopenStatus_t::Type) -> *const c_char {
    let s: &'static std::ffi::CStr = match error {
        miopenStatusSuccess => c"miopenStatusSuccess",
        miopenStatusNotInitialized => c"miopenStatusNotInitialized",
        miopenStatusInvalidValue => c"miopenStatusInvalidValue",
        miopenStatusBadParm => c"miopenStatusBadParm",
        miopenStatusAllocFailed => c"miopenStatusAllocFailed",
        miopenStatusInternalError => c"miopenStatusInternalError",
        miopenStatusNotImplemented => c"miopenStatusNotImplemented",
        miopenStatusUnknownError => c"miopenStatusUnknownError",
        miopenStatusUnsupportedOp => c"miopenStatusUnsupportedOp",
        miopenStatusGpuOperationsSkipped => c"miopenStatusGpuOperationsSkipped",
        miopenStatusVersionMismatch => c"miopenStatusVersionMismatch",
        _ => c"Unknown error status",
    };
    s.as_ptr()
}

/// MIOpen 3.5.1, the version of ROCm 7.2.4's.
pub fn miopenGetVersion(major: Option<&mut usize>, minor: Option<&mut usize>, patch: Option<&mut usize>) -> Status {
    if let Some(m) = major {
        *m = 3;
    }
    if let Some(m) = minor {
        *m = 5;
    }
    if let Some(p) = patch {
        *p = 1;
    }
    miopenStatusSuccess
}

pub fn miopenCreate(handle: Option<&mut miopenHandle_t>) -> Status {
    status(ensure_context().and_then(|()| object::create(handle, Handle::new(std::ptr::null_mut()))))
}

pub unsafe fn miopenCreateWithStream(handle: Option<&mut miopenHandle_t>, stream: miopenAcceleratorQueue_t) -> Status {
    status(ensure_context().and_then(|()| object::create(handle, Handle::new(stream.cast()))))
}

pub unsafe fn miopenDestroy(handle: miopenHandle_t) -> Status {
    status(object::destroy::<Handle, _>(handle))
}

pub unsafe fn miopenSetStream(h: miopenHandle_t, stream: miopenAcceleratorQueue_t) -> Status {
    status(handle(h).map(|h| h.stream = stream.cast()))
}

pub unsafe fn miopenGetStream(h: miopenHandle_t, stream: Option<&mut miopenAcceleratorQueue_t>) -> Status {
    status((|| {
        *deref(stream)? = handle(h)?.stream.cast();
        Ok(())
    })())
}

pub unsafe fn miopenSetAllocator(
    h: miopenHandle_t,
    allocator: miopenAllocatorFunction,
    deallocator: miopenDeallocatorFunction,
    context: *mut c_void,
) -> Status {
    status((|| {
        let h = handle(h)?;
        h.allocator = allocator;
        h.deallocator = deallocator;
        h.allocator_context = context;
        Ok(())
    })())
}

pub unsafe fn miopenGetKernelTime(h: miopenHandle_t, time: Option<&mut f32>) -> Status {
    status((|| {
        *deref(time)? = handle(h)?.time;
        Ok(())
    })())
}

pub unsafe fn miopenEnableProfiling(h: miopenHandle_t, enable: bool) -> Status {
    status(handle(h).map(|h| h.profiling = enable))
}

pub fn miopenSetTuningPolicy(h: miopenHandle_t, value: miopenTuningPolicy_t::Type) -> Status {
    use miopenTuningPolicy_t::*;
    status((|| {
        check((miopenTuningPolicyNone..=miopenTuningPolicyDbClean).contains(&value), "invalid tuning policy")?;
        handle(h)?.tuning_policy = value;
        Ok(())
    })())
}

pub fn miopenGetTuningPolicy(h: miopenHandle_t, value: Option<&mut miopenTuningPolicy_t::Type>) -> Status {
    status((|| {
        let value = deref(value)?;
        *value = handle(h)?.tuning_policy;
        Ok(())
    })())
}

impl Handle {
    /// Whether the tuning policy asks Find to search.
    pub fn searching(&self) -> bool {
        use miopenTuningPolicy_t::*;
        matches!(self.tuning_policy, miopenTuningPolicySearch | miopenTuningPolicySearchDbUpdate)
    }
}
