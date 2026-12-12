//! What every implementation uses: statuses, argument checks, value types, device memory on a handle's stream, and
//! scalars given by host or device pointer.

use std::ffi::c_void;
use zlocm_cuda::{CUDA_SUCCESS, CUdeviceptr, CUresult, CUstream, driver};
use zlocm_rocsparse_sys::*;

pub use zlocm_rocsparse_sys::rocsparse_status_::*;

/// A rocSPARSE status other than success.
pub type Status = rocsparse_status;
/// What implementations return: `Ok` or the failing status.
pub type Result<T = ()> = std::result::Result<T, Status>;

pub const SUCCESS: Status = rocsparse_status_success;
pub const INVALID_HANDLE: Status = rocsparse_status_invalid_handle;
pub const NOT_IMPLEMENTED: Status = rocsparse_status_not_implemented;
pub const INVALID_POINTER: Status = rocsparse_status_invalid_pointer;
pub const INVALID_SIZE: Status = rocsparse_status_invalid_size;
pub const MEMORY_ERROR: Status = rocsparse_status_memory_error;
pub const INTERNAL_ERROR: Status = rocsparse_status_internal_error;
pub const INVALID_VALUE: Status = rocsparse_status_invalid_value;
pub const ARCH_MISMATCH: Status = rocsparse_status_arch_mismatch;
pub const ZERO_PIVOT: Status = rocsparse_status_zero_pivot;
pub const TYPE_MISMATCH: Status = rocsparse_status_type_mismatch;
pub const REQUIRES_SORTED_STORAGE: Status = rocsparse_status_requires_sorted_storage;

/// `Err(INVALID_POINTER)` when any of the pointers is null.
macro_rules! ptr {
    ($($p:expr),+ $(,)?) => {
        $(if $p.is_null() {
            return Err($crate::core::INVALID_POINTER);
        })+
    };
}

/// `Err(INVALID_SIZE)` when any of the sizes is negative.
macro_rules! size {
    ($($n:expr),+ $(,)?) => {
        $(if ($n as i64) < 0 {
            return Err($crate::core::INVALID_SIZE);
        })+
    };
}

/// `Err(status)` when the condition holds.
macro_rules! ensure {
    ($cond:expr, $status:expr) => {
        if !($cond) {
            return Err($status);
        }
    };
}

pub(crate) use {ensure, ptr, size};

/// A CUDA driver result as a status.
pub fn cu(r: CUresult) -> Result {
    match r {
        CUDA_SUCCESS => Ok(()),
        2 => Err(MEMORY_ERROR),
        _ => Err(INTERNAL_ERROR),
    }
}

fn d() -> Result<&'static zlocm_cuda::Driver> {
    driver().map_err(|_| INTERNAL_ERROR)
}

/// Device memory allocated in stream order, freed in the same stream when dropped.
pub struct DevMem {
    pub ptr: CUdeviceptr,
    stream: CUstream,
}

impl DevMem {
    /// `bytes` bytes (at least one) on `stream`.
    pub fn new(stream: CUstream, bytes: usize) -> Result<Self> {
        let mut ptr = 0;
        // SAFETY: writes the new allocation.
        cu(unsafe { (d()?.cuMemAllocAsync)(&mut ptr, bytes.max(1), stream) })?;
        Ok(Self { ptr, stream })
    }

    /// `bytes` bytes on `stream`, zeroed.
    pub fn zeroed(stream: CUstream, bytes: usize) -> Result<Self> {
        let m = Self::new(stream, bytes)?;
        memset(stream, m.ptr as *mut c_void, 0, bytes)?;
        Ok(m)
    }

    /// The memory holding `data`.
    pub fn from_slice<T: Copy>(stream: CUstream, data: &[T]) -> Result<Self> {
        let m = Self::new(stream, size_of_val(data))?;
        upload(stream, m.ptr as *mut T, data)?;
        Ok(m)
    }

    pub fn as_ptr<T>(&self) -> *mut T {
        self.ptr as *mut T
    }
}

impl Drop for DevMem {
    fn drop(&mut self) {
        if let Ok(d) = driver() {
            // SAFETY: an allocation of this stream, used only by work enqueued before.
            unsafe { (d.cuMemFreeAsync)(self.ptr, self.stream) };
        }
    }
}

/// Copies `data` to device memory `dst` on `stream` (the host data may be dropped on return).
pub fn upload<T: Copy>(stream: CUstream, dst: *mut T, data: &[T]) -> Result {
    if data.is_empty() {
        return Ok(());
    }
    // SAFETY: `dst` holds `data.len()` values, the caller's.
    cu(unsafe { (d()?.cuMemcpyHtoDAsync_v2)(dst as CUdeviceptr, data.as_ptr().cast(), size_of_val(data), stream) })?;
    sync(stream)
}

/// `n` values of device memory `src`, once `stream`'s work is done.
pub fn download<T: Copy + Default>(stream: CUstream, src: *const T, n: usize) -> Result<Vec<T>> {
    let mut out = vec![T::default(); n];
    if n > 0 {
        // SAFETY: `src` holds `n` values, the caller's; `out` does.
        cu(unsafe {
            (d()?.cuMemcpyDtoHAsync_v2)(
                out.as_mut_ptr().cast(),
                src as CUdeviceptr,
                size_of_val(out.as_slice()),
                stream,
            )
        })?;
    }
    sync(stream)?;
    Ok(out)
}

/// One value of device memory `src`.
pub fn download1<T: Copy + Default>(stream: CUstream, src: *const T) -> Result<T> {
    Ok(download(stream, src, 1)?[0])
}

/// Copies `bytes` bytes from `src` to `dst` (either on the device or the host) on `stream`.
pub fn copy(stream: CUstream, dst: *mut c_void, src: *const c_void, bytes: usize) -> Result {
    if bytes == 0 || std::ptr::eq(dst, src) {
        return Ok(());
    }
    // SAFETY: both hold `bytes` bytes, the caller's; unified addressing tells host from device memory.
    cu(unsafe { (d()?.cuMemcpyAsync)(dst as CUdeviceptr, src as CUdeviceptr, bytes, stream) })
}

/// Sets `bytes` bytes of device memory `dst` to `byte` on `stream`.
pub fn memset(stream: CUstream, dst: *mut c_void, byte: u8, bytes: usize) -> Result {
    if bytes == 0 {
        return Ok(());
    }
    // SAFETY: `dst` holds `bytes` bytes, the caller's.
    cu(unsafe { (d()?.cuMemsetD8Async)(dst as CUdeviceptr, byte, bytes, stream) })
}

/// Waits for `stream`'s work.
pub fn sync(stream: CUstream) -> Result {
    // SAFETY: a stream of the current context.
    cu(unsafe { (d()?.cuStreamSynchronize)(stream) })
}

/// Whether `p` is host memory (not device or managed memory the driver knows).
pub fn is_host(p: *const c_void) -> bool {
    let Ok(d) = driver() else { return true };
    let mut kind: u32 = 0;
    let mut attrs = [zlocm_cuda::pointer_attr::MEMORY_TYPE];
    let mut data = [(&mut kind) as *mut u32 as *mut c_void];
    // SAFETY: one attribute written to `kind`; the driver answers for any pointer.
    let r = unsafe { (d.cuPointerGetAttributes)(1, attrs.as_mut_ptr(), data.as_mut_ptr(), p as CUdeviceptr) };
    // CU_MEMORYTYPE_DEVICE = 2, unified = 4; 0 when the driver does not know the pointer.
    r != CUDA_SUCCESS || !(kind == 2 || kind == 4)
}

/// A rocSPARSE value type of the typed functions (`s`, `d`, `c`, `z`): its kernel suffix, its rocSPARSE and CUDA
/// data types.
pub trait Scalar: Copy + Default + PartialEq + std::fmt::Debug + 'static {
    /// The suffix of the type's kernels.
    const T: &'static str;
    const DATATYPE: rocsparse_datatype;
    /// `cudaDataType`.
    const CUDA: u32;
    /// Whether it is complex.
    const COMPLEX: bool;
    /// The real type of its parts.
    type Real: Scalar;
    fn zero() -> Self {
        Self::default()
    }
    fn one() -> Self;
    /// From a real number.
    fn from_f64(x: f64) -> Self;
    /// The real part, as f64.
    fn re(self) -> f64;
    /// The imaginary part, as f64 (0 for real types).
    fn im(self) -> f64;
}

impl Scalar for f32 {
    const T: &'static str = "s";
    const DATATYPE: rocsparse_datatype = rocsparse_datatype_::rocsparse_datatype_f32_r;
    const CUDA: u32 = 0;
    const COMPLEX: bool = false;
    type Real = f32;
    fn one() -> Self {
        1.0
    }
    fn from_f64(x: f64) -> Self {
        x as f32
    }
    fn re(self) -> f64 {
        self as f64
    }
    fn im(self) -> f64 {
        0.0
    }
}

impl Scalar for f64 {
    const T: &'static str = "d";
    const DATATYPE: rocsparse_datatype = rocsparse_datatype_::rocsparse_datatype_f64_r;
    const CUDA: u32 = 1;
    const COMPLEX: bool = false;
    type Real = f64;
    fn one() -> Self {
        1.0
    }
    fn from_f64(x: f64) -> Self {
        x
    }
    fn re(self) -> f64 {
        self
    }
    fn im(self) -> f64 {
        0.0
    }
}

impl Scalar for rocsparse_float_complex {
    const T: &'static str = "c";
    const DATATYPE: rocsparse_datatype = rocsparse_datatype_::rocsparse_datatype_f32_c;
    const CUDA: u32 = 4;
    const COMPLEX: bool = true;
    type Real = f32;
    fn one() -> Self {
        Self { x: 1.0, y: 0.0 }
    }
    fn from_f64(x: f64) -> Self {
        Self { x: x as f32, y: 0.0 }
    }
    fn re(self) -> f64 {
        self.x as f64
    }
    fn im(self) -> f64 {
        self.y as f64
    }
}

impl Scalar for rocsparse_double_complex {
    const T: &'static str = "z";
    const DATATYPE: rocsparse_datatype = rocsparse_datatype_::rocsparse_datatype_f64_c;
    const CUDA: u32 = 5;
    const COMPLEX: bool = true;
    type Real = f64;
    fn one() -> Self {
        Self { x: 1.0, y: 0.0 }
    }
    fn from_f64(x: f64) -> Self {
        Self { x, y: 0.0 }
    }
    fn re(self) -> f64 {
        self.x
    }
    fn im(self) -> f64 {
        self.y
    }
}

/// A scalar argument of a kernel (`Scal<T>` of `cu/common.cuh`): read through `p` on the device when it is not
/// null, else `v`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Scal<T> {
    pub p: *const T,
    pub v: T,
}

impl<T: Scalar> Scal<T> {
    pub fn value(v: T) -> Self {
        Self { p: std::ptr::null(), v }
    }
}

/// The bytes of `n` values of `T`, rounded up to 256 (as rocSPARSE sizes the parts of its buffers).
pub fn bytes_of<T>(n: usize) -> usize {
    (n * size_of::<T>()).div_ceil(256) * 256
}

/// `p` as a reference to a rocSPARSE object, `status` when null.
///
/// # Safety
/// `p` is null or a valid object of type `T`, not used elsewhere while the reference lives.
pub unsafe fn obj<'a, T, P>(p: *mut P, status: Status) -> Result<&'a mut T> {
    // SAFETY: the caller's.
    unsafe { (p as *mut T).as_mut() }.ok_or(status)
}

/// `p` as a shared reference to a rocSPARSE object, `status` when null.
///
/// # Safety
/// `p` is null or a valid object of type `T`.
pub unsafe fn obj_ref<'a, T, P>(p: *const P, status: Status) -> Result<&'a T> {
    // SAFETY: the caller's.
    unsafe { (p as *const T).as_ref() }.ok_or(status)
}

/// Writes `v` through `p` when it is not null.
///
/// # Safety
/// `p` is null or valid for a write.
pub unsafe fn put<T>(p: *mut T, v: T) -> Result {
    ptr!(p);
    // SAFETY: the caller's.
    unsafe { p.write(v) };
    Ok(())
}
