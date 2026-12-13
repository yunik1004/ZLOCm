//! MIOpen handles: the stream work goes to (a HIP stream is a CUDA stream), a cuDNN handle made on first use, the
//! rocBLAS and hipBLASLt handles made with it (`rocblas.rs`, `hipblaslt.rs`), MIOpen's pool of extra streams per root
//! stream (`ReserveExtraStreamsInPool`, `SetStreamFromPool`: non-blocking streams, each with its own rocBLAS handle on
//! it and its own hipBLASLt handle), the allocator MIOpen's internal buffers come from, and kernel timing
//! (`miopenEnableProfiling`). A handle belongs to the device current when it was made (as MIOpen's): every call on it
//! runs in that device's primary context.

use crate::cudnn::{self, Core, call};
use crate::entry::{R, Status, check, deref, status};
use crate::object::{self, Kind};
use std::ffi::{c_char, c_void};
use zlocm_cuda::{CUDA_SUCCESS, CUstream, driver};
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;

/// A MIOpen handle.
pub struct Handle {
    /// The current stream: the root stream, or the pool stream `SetStreamFromPool` chose.
    pub stream: CUstream,
    /// The context the handle was made in, current for its calls.
    ctx: zlocm_cuda::CUcontext,
    cudnn: cudnn::Handle,
    /// The current rocBLAS handle (MIOpen's `rhandle()`): the root one, made with the handle on its stream, or the
    /// current pool stream's.
    rocblas: zlocm_rocblas_sys::rocblas_handle,
    /// The current hipBLASLt handle (`HipblasLtHandle()`): the root one or the current pool stream's.
    lt: zlocm_blas_sys::hipblasLtHandle_t,
    /// The root stream and its handles while a pool stream is current.
    root: Blas,
    /// The pool stream current (`meopenHandle_current_stream_id`), 0 for the root stream.
    stream_id: usize,
    /// The extra streams of each root stream (`extra_stream_map`).
    pools: std::collections::HashMap<usize, Vec<Blas>>,
    allocator: miopenAllocatorFunction,
    deallocator: miopenDeallocatorFunction,
    allocator_context: *mut c_void,
    profiling: bool,
    time: f32,
    /// `miopenTuningPolicy_t`, overriding `MIOPEN_FIND_ENFORCE` where MIOpen's `FindSolutionImpl` reads it:
    /// `miopenTuningPolicyDbClean` makes convolution Find remove its solvers' user perf-db entries; with
    /// `miopenTuningPolicySearch` or `miopenTuningPolicySearchDbUpdate` find 2.0 of other primitives benchmarks.
    pub tuning_policy: u32,
    /// The invokers prepared on the handle (MIOpen's `InvokerCache`).
    pub invokers: Invokers,
    /// The CUDA device ordinal of the cuDNN handle (the current device when it was made).
    device: i32,
}

/// MIOpen's invoker cache (`Handle::RegisterInvoker`, `GetInvoker`), by a problem's network configuration
/// (`MakeNetworkConfig`).
#[derive(Default)]
pub struct Invokers {
    /// The solvers prepared, by network configuration and solver name: whether Find may use a find-db record.
    pub solvers: std::collections::HashSet<(String, String)>,
    /// Find's choice for each algorithm class (the invoker registered with an algorithm name): the solver, by
    /// network configuration and class.
    pub found: std::collections::HashMap<(String, u32), u64>,
    /// A fusion plan's compiled solver (the invoker found under the algorithm name "fusion"), by the plan's network
    /// configuration.
    pub fusion: std::collections::HashMap<String, u64>,
}

/// A stream and its BLAS handles (`MultiStreamResourses`' entries).
#[derive(Clone, Copy)]
struct Blas {
    stream: CUstream,
    rocblas: zlocm_rocblas_sys::rocblas_handle,
    lt: zlocm_blas_sys::hipblasLtHandle_t,
}

/// Destroys BLAS handles (not the stream).
fn destroy_blas(rocblas: zlocm_rocblas_sys::rocblas_handle, lt: zlocm_blas_sys::hipblasLtHandle_t) {
    if !rocblas.is_null()
        && let Ok(f) = crate::rocblas::fns()
    {
        // SAFETY: a handle this crate made.
        unsafe { (f.destroy_handle)(rocblas) };
    }
    if !lt.is_null()
        && let Ok(f) = crate::hipblaslt::fns()
    {
        // SAFETY: a handle this crate made.
        unsafe { (f.destroy)(lt) };
    }
}

impl Kind for Handle {
    const TAG: u64 = 0x7a6c_6f63_6d68_646c;
}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.cudnn.is_null()
            && zlocm_kernels::device::bind(self.ctx).is_ok()
            && let Ok(c) = Core::get()
        {
            // SAFETY: the handle this one made.
            unsafe { (c.cudnnDestroy)(self.cudnn) };
        }
        self.set_stream_from_pool(0);
        destroy_blas(self.rocblas, self.lt);
        let bound = zlocm_kernels::device::bind(self.ctx).is_ok();
        for p in std::mem::take(&mut self.pools).into_values().flatten() {
            destroy_blas(p.rocblas, p.lt);
            if bound && let Ok(d) = driver() {
                // SAFETY: a stream `reserve_extra_streams` made.
                unsafe { (d.cuStreamDestroy_v2)(p.stream) };
            }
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
    fn new(stream: CUstream) -> R<Self> {
        let ctx = zlocm_kernels::device::context().map_err(|_| miopenStatusNotInitialized)?;
        Ok(Self {
            stream,
            ctx,
            cudnn: std::ptr::null_mut(),
            rocblas: std::ptr::null_mut(),
            lt: std::ptr::null_mut(),
            root: Blas { stream, rocblas: std::ptr::null_mut(), lt: std::ptr::null_mut() },
            stream_id: 0,
            pools: Default::default(),
            allocator: None,
            deallocator: None,
            allocator_context: std::ptr::null_mut(),
            profiling: false,
            time: 0.0,
            tuning_policy: miopenTuningPolicy_t::miopenTuningPolicyNone,
            invokers: Default::default(),
            device: 0,
        })
    }

    /// The handle's cuDNN handle, made on first use, set to the handle's stream.
    pub fn cudnn(&mut self) -> R<cudnn::Handle> {
        let c = Core::get()?;
        if self.cudnn.is_null() {
            let mut h = std::ptr::null_mut();
            call!(c.cudnnCreate(&mut h))?;
            self.cudnn = h;
            let mut dev = 0;
            // SAFETY: writes one device ordinal; cudnnCreate succeeded, so a context is current.
            cu(unsafe { (drv()?.cuCtxGetDevice)(&mut dev) })?;
            self.device = dev;
        }
        call!(c.cudnnSetStream(self.cudnn, self.stream))?;
        Ok(self.cudnn)
    }

    /// The device ordinal `Handle::Print` logs: the cuDNN handle's, 0 before it is made.
    pub fn logged_device(&self) -> i32 {
        self.device
    }

    /// The handle's rocBLAS handle (`Handle::rhandle`); `miopenStatusNotInitialized` when rocBLAS was not found as
    /// the handle was made.
    pub fn rocblas(&self) -> R<zlocm_rocblas_sys::rocblas_handle> {
        if self.rocblas.is_null() { Err(miopenStatusNotInitialized) } else { Ok(self.rocblas) }
    }

    /// The CUDA device ordinal the handle's cuDNN handle works on, making the cuDNN handle first.
    pub fn device(&mut self) -> R<i32> {
        self.cudnn()?;
        Ok(self.device)
    }

    /// The current hipBLASLt handle (null when hipBLASLt was not found).
    pub fn hipblaslt(&self) -> zlocm_blas_sys::hipblasLtHandle_t {
        self.lt
    }

    /// `ReserveExtraStreamsInPool(cnt)`: the current root stream's pool grown to `cnt` streams, each new one a
    /// non-blocking stream with a rocBLAS handle set to it and a hipBLASLt handle.
    pub fn reserve_extra_streams(&mut self, cnt: usize) -> R {
        let d = drv()?;
        let key = self.root_stream() as usize;
        let have = self.pools.get(&key).map_or(0, Vec::len);
        for _ in have..cnt {
            let mut s = std::ptr::null_mut();
            // SAFETY: writes one stream; 1 is CU_STREAM_NON_BLOCKING (`hipStreamNonBlocking`).
            cu(unsafe { (d.cuStreamCreate)(&mut s, 1) })?;
            let rocblas = crate::rocblas::create_handle(s.cast()).unwrap_or(std::ptr::null_mut());
            let lt = match crate::hipblaslt::create_handle() {
                Ok(lt) => lt,
                Err(e) if e == miopenStatusNotInitialized => std::ptr::null_mut(),
                Err(e) => {
                    destroy_blas(rocblas, std::ptr::null_mut());
                    // SAFETY: the stream just made.
                    unsafe { (d.cuStreamDestroy_v2)(s) };
                    return Err(e);
                }
            };
            self.pools.entry(key).or_default().push(Blas { stream: s, rocblas, lt });
        }
        Ok(())
    }

    /// `SetStreamFromPool(id)`: pool stream `id` (from 1) of the current root stream and its handles current, or
    /// with 0 the root stream's.
    pub fn set_stream_from_pool(&mut self, id: usize) {
        if self.stream_id == 0 {
            self.root = Blas { stream: self.stream, rocblas: self.rocblas, lt: self.lt };
        }
        let b = if id == 0 { self.root } else { self.pools[&(self.root.stream as usize)][id - 1] };
        (self.stream, self.rocblas, self.lt, self.stream_id) = (b.stream, b.rocblas, b.lt, id);
    }

    /// `make_hip_fast_event` recorded on the current stream (`recordSyncEvent`).
    pub fn record_event(&self) -> R<zlocm_cuda::CUevent> {
        let d = drv()?;
        let mut e = std::ptr::null_mut();
        // SAFETY: writes one event (2 is CU_EVENT_DISABLE_TIMING, `hipEventDisableTiming`), recorded on the stream.
        unsafe {
            cu((d.cuEventCreate)(&mut e, 2))?;
            if let Err(s) = cu((d.cuEventRecord)(e, self.stream)) {
                (d.cuEventDestroy_v2)(e);
                return Err(s);
            }
        }
        Ok(e)
    }

    /// `waitSyncEvent`: the current stream waits for `e`, which is then destroyed.
    pub fn wait_event(&self, e: zlocm_cuda::CUevent) -> R {
        let d = drv()?;
        // SAFETY: an event `record_event` made; destroying it after the wait is queued is allowed.
        unsafe {
            let r = cu((d.cuStreamWaitEvent)(self.stream, e, 0));
            (d.cuEventDestroy_v2)(e);
            r
        }
    }

    /// The root stream.
    fn root_stream(&self) -> CUstream {
        if self.stream_id == 0 { self.stream } else { self.root.stream }
    }

    /// `bytes` of device memory (at least one byte) on the handle's stream, from the program's allocator when it set
    /// one (`miopenSetAllocator`). For the buffers and workspace Find allocates, as MIOpen's Find does
    /// (`AllocateBuffersAndMakeFusionInvokeParams`, `FindCore`); the calls that run work take MIOpen's workspace
    /// from the caller instead.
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

/// The handle `h`, its context current until the entry point returns.
pub fn handle<'a>(h: miopenHandle_t) -> R<&'a mut Handle> {
    let h = object::get_mut::<Handle, _>(h)?;
    cu(zlocm_kernels::device::bind(h.ctx).err().unwrap_or(CUDA_SUCCESS))?;
    Ok(h)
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

/// A handle on `stream`, with every kernel module loaded and attention's generator tables filled in the context
/// (`kernels::ready`, `mha::prepare`), so later calls neither load modules nor wait on the device.
fn create(handle: Option<&mut miopenHandle_t>, stream: CUstream) -> Status {
    status(Handle::new(stream).and_then(|mut h| {
        // `Handle::Handle`: the rocBLAS handle, on the stream, and the hipBLASLt handle (none when the library is
        // not found, reported once; a failed `hipblasLtCreate` fails the call, as MIOpen's constructor throws).
        h.rocblas = crate::rocblas::create_handle(stream.cast()).unwrap_or(std::ptr::null_mut());
        h.lt = match crate::hipblaslt::create_handle() {
            Ok(lt) => lt,
            Err(e) if e == miopenStatusNotInitialized => std::ptr::null_mut(),
            Err(e) => return Err(e),
        };
        crate::kernels::ready();
        crate::mha::prepare(&h)?;
        object::create(handle, h)
    }))
}

pub fn miopenCreate(handle: Option<&mut miopenHandle_t>) -> Status {
    create(handle, std::ptr::null_mut())
}

pub unsafe fn miopenCreateWithStream(handle: Option<&mut miopenHandle_t>, stream: miopenAcceleratorQueue_t) -> Status {
    create(handle, stream.cast())
}

pub unsafe fn miopenDestroy(handle: miopenHandle_t) -> Status {
    status(object::destroy::<Handle, _>(handle))
}

pub unsafe fn miopenSetStream(h: miopenHandle_t, stream: miopenAcceleratorQueue_t) -> Status {
    status(handle(h).map(|h| {
        h.set_stream_from_pool(0);
        h.stream = stream.cast();
        // `Handle::SetStream`: `rocblas_set_stream` on the rocBLAS handle.
        if !h.rocblas.is_null()
            && let Ok(f) = crate::rocblas::fns()
        {
            // SAFETY: the handle's rocBLAS handle and the program's stream.
            unsafe { (f.set_stream)(h.rocblas, h.stream.cast()) };
        }
    }))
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
