//! One call's resources: the rocBLAS handle's stream, workspace from the handle's device memory (rocBLAS's
//! device memory functions, which also answer a size query), kernel launches, and the device pointers of each
//! problem of a batch for the routines that call NVIDIA's libraries one problem at a time.

use crate::Status;
use crate::arg::{Buf, Elem};
use crate::rocblas::rocblas;
use std::ffi::c_void;
use zlocm_cuda::{CUDA_SUCCESS, CUstream, driver};
use zlocm_kernels::{Kernels, Shape};
use zlocm_rocsolver_sys::rocblas_handle;
use zlocm_rocsolver_sys::rocblas_status_::*;

pub static FACT: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/fact.fatbin")));
pub static GECON: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/gecon.fatbin")));
pub static HOUSE: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/house.fatbin")));
pub static EIG: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/eig.fatbin")));
pub static RF: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/rf.fatbin")));
pub static STEDC: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/stedc.fatbin")));
pub static STEDCJ: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/stedcj.fatbin")));
pub static STEDCX: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/stedcx.fatbin")));
pub static BLK: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/blk.fatbin")));
pub static UTIL: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/util.fatbin")));
pub static BATCH: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/batch.fatbin")));
pub static JACOBI: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/jacobi.fatbin")));

/// Device memory is handed out in pieces aligned to this many bytes.
const ALIGN: usize = 256;

/// `bytes` rounded up to the workspace alignment.
pub fn al(bytes: usize) -> usize {
    bytes.div_ceil(ALIGN) * ALIGN
}

/// The workspace sizes of a call, added in the order [`Run::take`] hands them out.
#[derive(Default)]
pub struct Sizes(pub usize);

impl Sizes {
    /// Workspace of `count` elements of T for each of `batch` problems.
    pub fn work<T>(&mut self, count: i64, batch: i64) -> &mut Self {
        self.add((count.max(0) * batch.max(0)) as usize * size_of::<T>())
    }
    pub fn add(&mut self, bytes: usize) -> &mut Self {
        self.0 += al(bytes);
        self
    }
    /// `count` elements of T.
    pub fn of<T>(&mut self, count: i64) -> &mut Self {
        self.add(count.max(0) as usize * size_of::<T>())
    }
}

/// Whether `stream` is being captured into a graph (where reading device memory on the host, or waiting for the
/// stream, is illegal).
fn stream_capturing(stream: CUstream) -> bool {
    let Ok(d) = driver() else { return false };
    let mut st = 0;
    // SAFETY: the caller's stream; st is written.
    unsafe { (d.cuStreamIsCapturing)(stream, &mut st) == CUDA_SUCCESS && st != 0 }
}

/// Whether `stream` is being captured into a graph.
pub fn capturing_stream(stream: CUstream) -> bool {
    stream_capturing(stream)
}

/// Whether the handle's stream is being captured into a graph.
pub fn capturing(handle: rocblas_handle) -> bool {
    if handle.is_null() {
        return false;
    }
    let Ok(rb) = rocblas() else { return false };
    let mut stream = std::ptr::null_mut();
    // SAFETY: rocBLAS's API on the caller's handle.
    unsafe { (rb.rocblas_get_stream)(handle, &mut stream) == rocblas_status_success && stream_capturing(stream) }
}

/// A call in progress.
pub struct Run {
    pub handle: rocblas_handle,
    pub stream: CUstream,
    /// The stream is being captured: no host reads, writes or waits (they fail with rocSOLVER's status for a failed
    /// HIP call under capture, internal_error, before reaching the driver, so the capture stays valid).
    pub capturing: bool,
    mem: *mut c_void,
    base: u64,
    used: usize,
    cap: usize,
    /// Temporary allocations and the streams that own them.
    extra: Vec<(u64, CUstream)>,
    /// The largest of `extra` handed out by `nvbuf`, and its size.
    nv: (u64, usize),
}

/// Starts a call on `handle` needing `bytes` of workspace. `Err` is the status to return: the size query's when the
/// handle is in device memory size query mode (nothing runs), or the failure.
pub fn start(handle: rocblas_handle, bytes: usize) -> Result<Run, Status> {
    if handle.is_null() {
        return Err(rocblas_status_invalid_handle);
    }
    let rb = rocblas().map_err(|_| rocblas_status_internal_error)?;
    // SAFETY: rocBLAS's API on the caller's handle.
    unsafe {
        if (rb.rocblas_is_device_memory_size_query)(handle) {
            return Err((rb.rocblas_set_optimal_device_memory_size_impl)(handle, 1, bytes));
        }
        let mut stream = std::ptr::null_mut();
        let s = (rb.rocblas_get_stream)(handle, &mut stream);
        if s != rocblas_status_success {
            return Err(s);
        }
        let mut run = Run {
            handle,
            stream,
            capturing: stream_capturing(stream),
            mem: std::ptr::null_mut(),
            base: 0,
            used: 0,
            cap: bytes,
            extra: Vec::new(),
            nv: (0, 0),
        };
        if bytes > 0 {
            let s = (rb.rocblas_device_malloc_alloc)(handle, &mut run.mem, 1, bytes);
            if s != rocblas_status_success || run.mem.is_null() || !(rb.rocblas_device_malloc_success)(run.mem) {
                if !run.mem.is_null() {
                    (rb.rocblas_device_malloc_free)(run.mem);
                }
                run.mem = std::ptr::null_mut();
                return Err(rocblas_status_memory_error);
            }
            let mut p = std::ptr::null_mut();
            if (rb.rocblas_device_malloc_get)(run.mem, 0, &mut p) != rocblas_status_success {
                return Err(rocblas_status_memory_error);
            }
            run.base = p as u64;
        }
        // The handle's device, as rocBLAS switches to it for the call: its stream's, else its memory's.
        let ctx = zlocm_kernels::device::of_stream(stream).or_else(|| zlocm_kernels::device::of_pointer(run.base));
        if let Some(ctx) = ctx {
            zlocm_kernels::device::bind(ctx).map_err(|_| rocblas_status_internal_error)?;
        }
        Ok(run)
    }
}

/// `start`, returning its `Err` status from the enclosing function.
#[macro_export]
macro_rules! start {
    ($h:expr, $sizes:expr) => {
        match $crate::run::start($h, $sizes) {
            Ok(r) => r,
            Err(s) => return s,
        }
    };
}

impl Drop for Run {
    fn drop(&mut self) {
        if let Ok(d) = driver() {
            for &(p, stream) in &self.extra {
                // SAFETY: an allocation of `scratch`, freed after the stream's work that uses it.
                unsafe { (d.cuMemFreeAsync)(p, stream) };
            }
        }
        if !self.mem.is_null()
            && let Ok(rb) = rocblas()
        {
            // SAFETY: the allocation of `start`; the work queued on the handle's stream that uses it is ordered
            // before any later use of the handle's memory.
            unsafe { (rb.rocblas_device_malloc_free)(self.mem) };
        }
    }
}

impl Run {
    /// The next `bytes` of workspace (in the order `Sizes` added them).
    pub fn take(&mut self, bytes: usize) -> u64 {
        let p = self.base + self.used as u64;
        self.used += al(bytes);
        debug_assert!(self.used <= self.cap, "workspace overrun");
        p
    }
    /// Workspace of `count` elements of T for each of `batch` problems (taken as `Sizes::work` added it).
    pub fn work<T>(&mut self, count: i64, batch: i64) -> Buf<T> {
        let p = self.take((count.max(0) * batch.max(0)) as usize * size_of::<T>());
        Buf::new(p as *mut c_void, count.max(0))
    }

    /// `bytes` of device memory for the rest of the call, outside the handle's workspace (for NVIDIA's libraries'
    /// workspaces, whose sizes they give only once the call runs).
    pub fn scratch(&mut self, bytes: usize) -> Result<u64, Status> {
        if bytes == 0 {
            return Ok(0);
        }
        let d = driver().map_err(|_| rocblas_status_internal_error)?;
        let mut p = 0;
        // SAFETY: writes the allocation; freed on the stream when the call ends.
        if unsafe { (d.cuMemAllocAsync)(&mut p, bytes, self.stream) } != CUDA_SUCCESS {
            return Err(rocblas_status_memory_error);
        }
        self.extra.push((p, self.stream));
        Ok(p)
    }

    /// Launches kernel `name` (without its precision suffix when `p` is empty) of `k` over `batch` problems, one
    /// block of 256 threads each.
    pub fn launch(&self, k: &Kernels, name: &str, p: &str, batch: i64, args: &[*const c_void]) -> Result<(), Status> {
        if batch <= 0 {
            return Ok(());
        }
        let full = if p.is_empty() { name.to_string() } else { format!("{name}_{p}") };
        let grid = batch.min(1 << 20) as u32;
        let shape = Shape { grid: (grid, 1, 1), block: (256, 1, 1), shared: 0 };
        // SAFETY: the kernels' parameter lists are the callers' `args!`.
        unsafe { k.launch(&full, shape, self.stream, args) }.map_err(|e| {
            zlocm_entry::warn_once(&format!("launching {full} failed: CUDA error {e}"));
            rocblas_status_internal_error
        })
    }

    /// Launches kernel `name` of `k` (precision suffix `p`) on a grid spread over each problem: `tiles` blocks of
    /// 256 threads in x (and `ty` in y) per problem, the batch over z (at most 65535 at once; the kernels walk the
    /// rest).
    #[allow(clippy::too_many_arguments)]
    pub fn launch_grid(
        &self,
        k: &Kernels,
        name: &str,
        p: &str,
        tiles: i64,
        ty: i64,
        batch: i64,
        args: &[*const c_void],
    ) -> Result<(), Status> {
        if batch <= 0 || tiles <= 0 || ty <= 0 {
            return Ok(());
        }
        let shape = Shape {
            grid: (tiles.min(1 << 30) as u32, ty.min(65535) as u32, batch.min(65535) as u32),
            block: (256, 1, 1),
            shared: 0,
        };
        self.launch_shape(k, name, p, shape, args)
    }

    /// Launches kernel `name` (complete with any precision suffix) of `k` on a grid of `grid` blocks of `block`
    /// threads, as rocSOLVER launches the kernel it reproduces.
    pub fn launch_dims(
        &self,
        k: &Kernels,
        name: &str,
        grid: (u32, u32, u32),
        block: (u32, u32, u32),
        args: &[*const c_void],
    ) -> Result<(), Status> {
        self.launch_shape(k, name, "", Shape { grid, block, shared: 0 }, args)
    }

    /// Launches kernel `name` (without its precision suffix when `p` is empty) of `k` with the launch shape `shape`
    /// (the kernels that take rocSOLVER's own grids and blocks).
    pub fn launch_shape(
        &self,
        k: &Kernels,
        name: &str,
        p: &str,
        shape: Shape,
        args: &[*const c_void],
    ) -> Result<(), Status> {
        if shape.grid.0 == 0 || shape.grid.1 == 0 || shape.grid.2 == 0 {
            return Ok(());
        }
        let full = if p.is_empty() { name.to_string() } else { format!("{name}_{p}") };
        // SAFETY: the kernels' parameter lists are the callers' `args!`.
        unsafe { k.launch(&full, shape, self.stream, args) }.map_err(|e| {
            zlocm_entry::warn_once(&format!("launching {full} failed: CUDA error {e}"));
            rocblas_status_internal_error
        })
    }

    /// A workspace of at least `bytes` for an NVIDIA library call, reused by the call's later NVIDIA calls.
    pub fn nvbuf(&mut self, bytes: usize) -> Result<u64, Status> {
        if bytes > self.nv.1 {
            self.nv = (self.scratch(bytes)?, bytes);
        }
        Ok(self.nv.0)
    }

    /// `Err(internal_error)` under stream capture: what rocSOLVER returns when a host round trip fails there.
    pub fn no_capture(&self) -> Result<(), Status> {
        if self.capturing {
            zlocm_entry::warn_once("a rocSOLVER routine that waits for the device ran under stream capture");
            return Err(rocblas_status_internal_error);
        }
        Ok(())
    }

    /// Waits for the stream's work.
    pub fn sync(&self) -> Result<(), Status> {
        self.no_capture()?;
        let d = driver().map_err(|_| rocblas_status_internal_error)?;
        // SAFETY: the caller's stream.
        match unsafe { (d.cuStreamSynchronize)(self.stream) } {
            CUDA_SUCCESS => Ok(()),
            e => {
                zlocm_entry::warn_once(&format!("stream synchronization failed: CUDA error {e}"));
                Err(rocblas_status_internal_error)
            }
        }
    }

    /// Copies `bytes` from device `src` to host `dst` on the stream and waits.
    #[allow(clippy::not_unsafe_ptr_arg_deref)] // crate-internal: callers pass buffers of `bytes`
    pub fn read(&self, dst: *mut c_void, src: u64, bytes: usize) -> Result<(), Status> {
        self.no_capture()?;
        let d = driver().map_err(|_| rocblas_status_internal_error)?;
        // SAFETY: the caller's buffers of `bytes`.
        if unsafe { (d.cuMemcpyDtoHAsync_v2)(dst, src, bytes, self.stream) } != CUDA_SUCCESS {
            return Err(rocblas_status_internal_error);
        }
        self.sync()
    }

    /// Copies `bytes` from host `src` to device `dst` on the stream (src stays valid until the stream's work is
    /// done: callers wait or pass memory that outlives the call).
    #[allow(clippy::not_unsafe_ptr_arg_deref)] // crate-internal: callers pass buffers of `bytes`
    pub fn write(&self, dst: u64, src: *const c_void, bytes: usize) -> Result<(), Status> {
        self.no_capture()?;
        let d = driver().map_err(|_| rocblas_status_internal_error)?;
        // SAFETY: the caller's buffers of `bytes`.
        if unsafe { (d.cuMemcpyHtoDAsync_v2)(dst, src, bytes, self.stream) } != CUDA_SUCCESS {
            return Err(rocblas_status_internal_error);
        }
        self.sync()
    }

    /// Copies `bytes` between device buffers on the stream.
    pub fn copy(&self, dst: u64, src: u64, bytes: usize) -> Result<(), Status> {
        if bytes == 0 {
            return Ok(());
        }
        let d = driver().map_err(|_| rocblas_status_internal_error)?;
        // SAFETY: the caller's buffers of `bytes`.
        match unsafe { (d.cuMemcpyAsync)(dst, src, bytes, self.stream) } {
            CUDA_SUCCESS => Ok(()),
            _ => Err(rocblas_status_internal_error),
        }
    }

    /// Sets `bytes` of device memory to zero on the stream.
    pub fn zero(&self, dst: u64, bytes: usize) -> Result<(), Status> {
        if bytes == 0 {
            return Ok(());
        }
        let d = driver().map_err(|_| rocblas_status_internal_error)?;
        // SAFETY: the caller's buffer of `bytes`.
        match unsafe { (d.cuMemsetD8Async)(dst, 0, bytes, self.stream) } {
            CUDA_SUCCESS => Ok(()),
            _ => Err(rocblas_status_internal_error),
        }
    }

    /// The device address of each problem's array of `b` (elements of `elem` bytes), reading an array of pointers
    /// from the device (after the stream's work) when `b` is one; zeros for a null `b`.
    pub fn addrs<T>(&self, b: &Buf<T>, batch: i64, elem: usize) -> Result<Vec<u64>, Status> {
        let n = batch.max(0) as usize;
        if b.p.is_null() {
            return Ok(vec![0; n]);
        }
        if b.arr == 0 {
            return Ok((0..batch).map(|j| b.addr(j, elem)).collect());
        }
        let mut v = vec![0u64; n];
        self.read(v.as_mut_ptr().cast(), b.p as u64, n * 8)?;
        Ok(v.into_iter().map(|p| if p == 0 { 0 } else { p + (b.off * elem as i64) as u64 }).collect())
    }

    /// [`Run::addrs`] of an element array.
    pub fn ptrs<T: Elem>(&self, b: &Buf<T>, batch: i64) -> Result<Vec<u64>, Status> {
        self.addrs(b, batch, size_of::<T>())
    }

    /// [`Run::addrs`] of a real array of precision T.
    pub fn rptrs<T: Elem>(&self, b: &Buf<T::Real>, batch: i64) -> Result<Vec<u64>, Status> {
        self.addrs(b, batch, size_of::<T::Real>())
    }

    /// [`Run::addrs`] of an integer array.
    pub fn iptrs(&self, b: &crate::arg::Ints, batch: i64) -> Result<Vec<u64>, Status> {
        self.addrs(b, batch, b.elem())
    }
}
