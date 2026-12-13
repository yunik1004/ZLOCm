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

/// `Err(INVALID_POINTER)` when any of the pointers is null (`ROCSPARSE_CHECKARG_POINTER`: "pointer is null.").
macro_rules! ptr {
    ($($p:expr),+ $(,)?) => {
        $(if $p.is_null() {
            $crate::debug::arg_error(
                stringify!($p), $crate::core::INVALID_POINTER, $crate::debug::Wrong::Pointer, file!(), line!());
            return Err($crate::core::INVALID_POINTER);
        })+
    };
}

/// `Err(INVALID_SIZE)` when any of the sizes is negative (`ROCSPARSE_CHECKARG_SIZE`: "size is negative.").
macro_rules! size {
    ($($n:expr),+ $(,)?) => {
        $(if ($n as i64) < 0 {
            $crate::debug::arg_error(
                stringify!($n), $crate::core::INVALID_SIZE, $crate::debug::Wrong::Size, file!(), line!());
            return Err($crate::core::INVALID_SIZE);
        })+
    };
}

/// `Err(status)` when the condition does not hold (`ROCSPARSE_CHECKARG` when it names a parameter).
macro_rules! ensure {
    ($cond:expr, $status:expr) => {
        if !($cond) {
            $crate::debug::arg_error("", $status, $crate::debug::Wrong::Cond(stringify!($cond)), file!(), line!());
            return Err($status);
        }
    };
}

/// rocSPARSE's `ROCSPARSE_CHECKARG(ith, arg, condition, status)` as its source spells it: `Err(status)` when
/// `failed` (the condition) holds, logged as argument `ith` named `arg` failing on `text`.
macro_rules! checkarg {
    ($ith:expr, $arg:expr, $text:literal, $failed:expr, $status:expr) => {
        if $failed {
            let wrong = $crate::debug::Wrong::Failed($text);
            $crate::debug::checkarg_error($ith, stringify!($arg), $status, wrong, file!(), line!());
            return Err($status);
        }
    };
}

/// `ROCSPARSE_CHECKARG_HANDLE(ith, handle)`: `Err(INVALID_HANDLE)` when the handle is null.
macro_rules! checkarg_handle {
    ($ith:expr, $h:expr) => {
        if $h.is_null() {
            let s = $crate::core::INVALID_HANDLE;
            $crate::debug::checkarg_error($ith, stringify!($h), s, $crate::debug::Wrong::Handle, file!(), line!());
            return Err(s);
        }
    };
}

/// `ROCSPARSE_CHECKARG_POINTER(ith, pointer)`: `Err(INVALID_POINTER)` when the pointer is null.
macro_rules! checkarg_pointer {
    ($ith:expr, $p:expr) => {
        if $p.is_null() {
            let s = $crate::core::INVALID_POINTER;
            $crate::debug::checkarg_error($ith, stringify!($p), s, $crate::debug::Wrong::Pointer, file!(), line!());
            return Err(s);
        }
    };
}

/// `ROCSPARSE_CHECKARG_SIZE(ith, size)`: `Err(INVALID_SIZE)` when the size is negative.
macro_rules! checkarg_size {
    ($ith:expr, $n:expr) => {
        if ($n as i64) < 0 {
            let s = $crate::core::INVALID_SIZE;
            $crate::debug::checkarg_error($ith, stringify!($n), s, $crate::debug::Wrong::Size, file!(), line!());
            return Err(s);
        }
    };
}

/// `ROCSPARSE_CHECKARG_ARRAY(ith, size, pointer)`: `Err(INVALID_POINTER)` when the pointer is null and the size
/// positive.
macro_rules! checkarg_array {
    ($ith:expr, $n:expr, $p:expr) => {
        if ($n as i64) > 0 && $p.is_null() {
            let (s, wrong) = ($crate::core::INVALID_POINTER, $crate::debug::Wrong::Array(stringify!($n), $n as i64));
            $crate::debug::checkarg_error($ith, stringify!($p), s, wrong, file!(), line!());
            return Err(s);
        }
    };
}

/// `ROCSPARSE_CHECKARG_ENUM(ith, value)`: `Err(INVALID_VALUE)` when `invalid` (the value is not one of the
/// enumeration's) holds.
macro_rules! checkarg_enum {
    ($ith:expr, $e:expr, $invalid:expr) => {
        if $invalid {
            let s = $crate::core::INVALID_VALUE;
            $crate::debug::checkarg_error($ith, stringify!($e), s, $crate::debug::Wrong::Enum, file!(), line!());
            return Err(s);
        }
    };
}

#[allow(unused_imports)] // each used where a family spells rocSPARSE's checks
pub(crate) use {checkarg, checkarg_array, checkarg_enum, checkarg_handle, checkarg_pointer, checkarg_size};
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

/// Device memory owned by a descriptor or allocated in stream order for temporary work.
pub struct DevMem {
    pub ptr: CUdeviceptr,
    stream: Option<CUstream>,
}

impl DevMem {
    /// `bytes` bytes (at least one) on `stream`.
    pub fn new(stream: CUstream, bytes: usize) -> Result<Self> {
        let mut ptr = 0;
        // SAFETY: writes the new allocation.
        cu(unsafe { (d()?.cuMemAllocAsync)(&mut ptr, bytes.max(1), stream) })?;
        Ok(Self { ptr, stream: Some(stream) })
    }

    /// `bytes` bytes on `stream`, zeroed in stream order.
    pub fn zeroed(stream: CUstream, bytes: usize) -> Result<Self> {
        let m = Self::new(stream, bytes)?;
        memset(stream, m.ptr as *mut c_void, 0, bytes)?;
        Ok(m)
    }

    /// Descriptor memory without a stream-specific lifetime.
    pub fn persistent(bytes: usize) -> Result<Self> {
        let d = d()?;
        let mut ptr = 0;
        // SAFETY: writes the new allocation.
        cu(unsafe { (d.cuMemAlloc_v2)(&mut ptr, bytes.max(1)) })?;
        Ok(Self { ptr, stream: None })
    }

    /// Zeroed descriptor memory, ready for use on any stream.
    pub fn zeroed_persistent(bytes: usize) -> Result<Self> {
        let m = Self::persistent(bytes)?;
        // SAFETY: the allocation holds `bytes` bytes.
        cu(unsafe { (d()?.cuMemsetD8_v2)(m.ptr, 0, bytes) })?;
        sync(std::ptr::null_mut())?;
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
            // SAFETY: releases the allocation with its original allocator.
            unsafe {
                if let Some(stream) = self.stream {
                    (d.cuMemFreeAsync)(self.ptr, stream);
                } else {
                    (d.cuMemFree_v2)(self.ptr);
                }
            }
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

/// The parts of a caller's temporary buffer, each starting at a multiple of 256 bytes as rocSPARSE lays out its
/// buffers: carved from the buffer, or counted only (`Ws::sizing`), which is what the buffer-size functions report.
/// A function lays out its parts the same way in both, so the compute calls run in the buffer the caller allocated.
pub struct Ws {
    base: *mut u8,
    used: usize,
}

impl Ws {
    /// The parts of the buffer at `base`.
    pub fn new(base: *mut c_void) -> Self {
        Self { base: base.cast(), used: 0 }
    }

    /// A layout that only counts bytes: its parts are null.
    pub fn sizing() -> Self {
        Self { base: std::ptr::null_mut(), used: 0 }
    }

    /// The next part, of `n` values of `T` (null when only counting).
    pub fn take<T>(&mut self, n: usize) -> *mut T {
        let p = if self.base.is_null() { std::ptr::null_mut() } else { self.base.wrapping_add(self.used).cast() };
        self.used += bytes_of::<T>(n);
        p
    }

    /// The bytes the parts take, at least 256 (what the buffer-size functions report).
    pub fn size(&self) -> usize {
        self.used.max(256)
    }

    /// The bytes the parts take (0 for none).
    pub fn used(&self) -> usize {
        self.used
    }
}

/// `offs[0] = 0`, `offs[i + 1] = counts[0] + .. + counts[i]` for the `n` counts on the device (`offs` holds
/// `n + 1`), by `kernels`' `scan_offsets_i64`.
pub fn scan_offsets(
    h: &crate::descr::Handle,
    kernels: &zlocm_kernels::Kernels,
    n: i64,
    counts: *const i64,
    offs: *mut i64,
) -> Result {
    let shape = zlocm_kernels::Shape { grid: (1, 1, 1), block: (1024, 1, 1), shared: 0 };
    // SAFETY: `counts` holds `n` values and `offs` `n + 1`, the caller's.
    unsafe { h.launch_shape(kernels, "scan_offsets_i64", shape, &zlocm_kernels::args![n, counts, offs]) }
}

/// Writes the `n` offsets `offs` plus `base` to `dst`, 64-bit integers when `wide`, else 32-bit ones.
pub fn store_offsets(
    h: &crate::descr::Handle,
    kernels: &zlocm_kernels::Kernels,
    n: i64,
    offs: *const i64,
    base: i64,
    dst: *mut c_void,
    wide: bool,
) -> Result {
    if n == 0 {
        return Ok(());
    }
    let wide = wide as i64;
    // SAFETY: `offs` and `dst` hold `n` values, the caller's.
    unsafe { h.launch(kernels, "store_offsets", n as u64, &zlocm_kernels::args![n, offs, base, dst, wide]) }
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

/// `x` as C++'s `std::ostream` writes a floating value by default (`%g`, six significant digits): the shorter of
/// fixed and exponent notation, trailing zeros dropped, `inf` and `nan` (`-nan` with the sign bit) as glibc spells
/// them.
pub fn fmt_g(x: f64) -> String {
    let sign = if x.is_sign_negative() { "-" } else { "" };
    if x.is_nan() {
        return format!("{sign}nan");
    }
    if x.is_infinite() {
        return format!("{sign}inf");
    }
    if x == 0.0 {
        return format!("{sign}0");
    }
    let trim = |s: &str| -> String {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() }
    };
    // The exponent after rounding to six significant digits decides the notation, as %g's does.
    let e_form = format!("{x:.5e}");
    let (mantissa, exp) = e_form.split_once('e').unwrap_or((&e_form, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..6).contains(&exp) {
        format!("{}e{}{:02}", trim(mantissa), if exp < 0 { '-' } else { '+' }, exp.abs())
    } else {
        trim(&format!("{x:.*}", (5 - exp) as usize))
    }
}
