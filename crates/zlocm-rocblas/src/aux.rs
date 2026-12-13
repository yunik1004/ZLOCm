//! rocBLAS's auxiliary functions (`rocblas_auxiliary.cpp`, `buildinfo.cpp`, `handle.cpp` of rocBLAS 7.2): handles,
//! their stream and modes, host / device copies, status names and the version.
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::cublas::{Cu, cublas};
use crate::handle::{Handle, cu_ok, driver};
use std::ffi::{c_char, c_void};
use zlocm_cuda::pointer_attr::{DEVICE_POINTER, MEMORY_TYPE};
use zlocm_cuda::{CUstream, Memcpy2D};
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::*;

macro_rules! batch_stride {
    ($set:ident, $get:ident, $field:ident) => {
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $set(handle: rocblas_handle, stride: rocblas_stride) -> rocblas_status {
            crate::entry::call(stringify!($set), Vec::new, || {
                let h = or_return!(unsafe { Handle::peek(handle) });
                h.$field = stride;
                rocblas_status_success
            })
        }

        #[unsafe(no_mangle)]
        unsafe extern "C" fn $get(handle: rocblas_handle, stride: *mut rocblas_stride) -> rocblas_status {
            crate::entry::call(stringify!($get), Vec::new, || {
                let h = or_return!(unsafe { Handle::peek(handle) });
                let Some(stride) = (unsafe { stride.as_mut() }) else {
                    return rocblas_status_invalid_pointer;
                };
                *stride = h.$field;
                rocblas_status_success
            })
        }
    };
}

batch_stride!(rocblas_set_batch_alpha_stride, rocblas_get_batch_alpha_stride, batch_alpha_stride);
batch_stride!(rocblas_set_batch_beta_stride, rocblas_get_batch_beta_stride, batch_beta_stride);

/// The version `rocblas_get_version_string` gives: rocBLAS 7.2.4's.
const VERSION: &std::ffi::CStr = c"5.2.0.dabb6df2b9";
/// The Tensile commit `rocblas_get_commit_hash_string` gives: rocBLAS 7.2.4's.
const COMMIT: &std::ffi::CStr = c"d1b03cfb1a42c3f178f0eee75397c37f7a8b7077";

pub unsafe fn rocblas_create_handle(handle: Option<&mut rocblas_handle>) -> rocblas_status {
    let Some(handle) = handle else { return rocblas_status_invalid_handle };
    match Handle::create() {
        Ok(h) => {
            crate::log::trace(&h, "rocblas_create_handle");
            *handle = Box::into_raw(h).cast();
            rocblas_status_success
        }
        Err(s) => s,
    }
}

pub unsafe fn rocblas_destroy_handle(handle: rocblas_handle) -> rocblas_status {
    if handle.is_null() {
        return rocblas_status_invalid_handle;
    }
    // SAFETY: the caller's handle, not null.
    if let Ok(h) = unsafe { Handle::peek(handle) } {
        crate::log::trace(h, "rocblas_destroy_handle");
    }
    unsafe extern "C" {
        /// Forgets what the internal templates keep for the handle (csrc/internal.cpp).
        fn zlocm_rocblas_forget(handle: rocblas_handle);
    }
    // SAFETY: the handle, which the C++ side only keys by.
    unsafe { zlocm_rocblas_forget(handle) };
    // SAFETY: the box rocblas_create_handle made.
    unsafe { *Box::from_raw(handle.cast::<Handle>()) }.destroy()
}

/// `CUDA_ERROR_INVALID_HANDLE`.
const INVALID_HANDLE: i32 = 400;

pub unsafe fn rocblas_set_stream(handle: rocblas_handle, stream: hipStream_t) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            crate::log::trace(h, &format!("rocblas_set_stream,{}", crate::log::pointer(stream.cast_const().cast())));
            let stream = stream as CUstream;
            if stream == h.stream {
                return rocblas_status_success;
            }
            let Ok(d) = driver() else { return rocblas_status_internal_error };
            if !stream.is_null() {
                let mut capturing = 0;
                if (d.cuStreamIsCapturing)(stream, &mut capturing) != 0 {
                    return rocblas_status_invalid_value;
                }
                if capturing == 0 && (d.cuStreamQuery)(stream) == INVALID_HANDLE {
                    return rocblas_status_invalid_value;
                }
            }
            let s = cublas!(cublasSetStream_v2(h.cublas, stream) as fn(Cu, CUstream));
            if s != rocblas_status_success {
                return s;
            }
            h.stream = stream;
            // cublasSetStream gives cuBLAS its default workspace pool back.
            h.lent.set(None);
            h.lend_cublas();
            rocblas_status_success
        })
    }
}

pub unsafe fn rocblas_get_stream(handle: rocblas_handle, stream: Option<&mut hipStream_t>) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    let Some(stream) = stream else { return rocblas_status_invalid_pointer };
    // rocBLAS traces what the pointer held before it writes it.
    crate::log::trace(h, &format!("rocblas_get_stream,{}", crate::log::pointer((*stream).cast_const().cast())));
    *stream = h.stream.cast();
    rocblas_status_success
}

pub unsafe fn rocblas_set_pointer_mode(handle: rocblas_handle, mode: rocblas_pointer_mode) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            crate::log::trace(h, &format!("rocblas_set_pointer_mode,{mode}"));
            // rocBLAS takes any value; cuBLAS knows host (0) and device (1), the same values.
            let s = cublas!(cublasSetPointerMode_v2(h.cublas, u32::from(mode != 0)) as fn(Cu, u32));
            if s == rocblas_status_success {
                h.pointer_mode = mode;
            }
            s
        })
    }
}

pub unsafe fn rocblas_get_pointer_mode(
    handle: rocblas_handle,
    mode: Option<&mut rocblas_pointer_mode>,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    // rocBLAS writes through the pointer unchecked.
    let Some(mode) = mode else { return rocblas_status_invalid_pointer };
    *mode = h.pointer_mode;
    crate::log::trace(h, &format!("rocblas_get_pointer_mode,{mode}"));
    rocblas_status_success
}

pub unsafe fn rocblas_set_atomics_mode(handle: rocblas_handle, mode: rocblas_atomics_mode) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            crate::log::trace(h, &format!("rocblas_set_atomics_mode,{}", crate::log::atomics(mode)));
            h.atomics_mode = mode;
            h.apply_atomics()
        })
    }
}

pub unsafe fn rocblas_get_atomics_mode(
    handle: rocblas_handle,
    mode: Option<&mut rocblas_atomics_mode>,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    let Some(mode) = mode else { return rocblas_status_invalid_pointer };
    *mode = h.atomics_mode;
    crate::log::trace(h, &format!("rocblas_get_atomics_mode,{}", crate::log::atomics(*mode)));
    rocblas_status_success
}

/// rocBLAS takes `rocblas_xf32_xdl_math_op` on gfx942 only: on the architectures zlocm reports (gfx950, gfx1250)
/// the mode stays `rocblas_default_math` and the call succeeds, as rocBLAS does there (ROCm 7.2.4,
/// projects/rocblas/library/src/rocblas_auxiliary.cpp:167-186 with `rocblas_internal_tensile_supports_xdl_math_op`,
/// :910-918, true only when gcnArchName contains "gfx942"); an unknown mode is likewise ignored with success.
pub unsafe fn rocblas_set_math_mode(handle: rocblas_handle, mode: rocblas_math_mode) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    if mode == rocblas_math_mode_::rocblas_default_math {
        crate::log::trace(h, &format!("rocblas_set_math_mode,{mode}"));
        h.math_mode = mode;
    } else {
        crate::log::trace(h, &format!("rocblas_set_math_mode,{mode},is not supported"));
    }
    rocblas_status_success
}

pub unsafe fn rocblas_get_math_mode(handle: rocblas_handle, mode: Option<&mut rocblas_math_mode>) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    let Some(mode) = mode else { return rocblas_status_invalid_pointer };
    *mode = h.math_mode;
    crate::log::trace(h, &format!("rocblas_get_math_mode,{mode}"));
    rocblas_status_success
}

pub unsafe fn rocblas_set_performance_metric(
    handle: rocblas_handle,
    metric: rocblas_performance_metric,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    h.metric = metric;
    rocblas_status_success
}

pub unsafe fn rocblas_get_performance_metric(
    handle: rocblas_handle,
    metric: Option<&mut rocblas_performance_metric>,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    let Some(metric) = metric else { return rocblas_status_invalid_pointer };
    *metric = h.metric;
    rocblas_status_success
}

/// The fitness of the solution a GEMM picks is written here; cuBLAS picks its own, so it stays the lowest double.
pub unsafe fn rocblas_set_solution_fitness_query(handle: rocblas_handle, fitness: Option<&mut f64>) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    h.fitness = match fitness {
        Some(f) => {
            *f = f64::MIN;
            f
        }
        None => std::ptr::null_mut(),
    };
    rocblas_status_success
}

pub unsafe fn rocblas_set_start_stop_events(
    handle: rocblas_handle,
    start: hipEvent_t,
    stop: hipEvent_t,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    h.start_event = start.cast();
    h.stop_event = stop.cast();
    rocblas_status_success
}

/// Whether CUDA knows the memory at `p` as device, managed or registered host memory.
pub(crate) fn device_memory(p: u64) -> bool {
    let mut kind = 0u32;
    let mut attribute = MEMORY_TYPE;
    let mut data = (&raw mut kind).cast::<c_void>();
    // SAFETY: writes the memory type, which defaults to zero for pageable host memory.
    driver().is_ok_and(|d| unsafe { (d.cuPointerGetAttributes)(1, &mut attribute, &mut data, p) == 0 } && kind != 0)
}

/// Device mode for a pointer CUDA allocated or registered and the device addresses as itself (device, managed and
/// mapped host memory), as rocBLAS compares `hipPointerGetAttributes`'s device pointer with it (which fails for
/// pageable host memory, that CUDA may map too).
pub unsafe fn rocblas_pointer_to_mode(ptr: *mut c_void) -> rocblas_pointer_mode {
    let (mut kind, mut dev) = (0u32, 0u64);
    let mut attributes = [MEMORY_TYPE, DEVICE_POINTER];
    let mut data = [(&raw mut kind).cast::<c_void>(), (&raw mut dev).cast::<c_void>()];
    // SAFETY: writes the memory type and device pointer of `ptr` (0 when CUDA does not know it); unlike
    // cuPointerGetAttribute, no error for host memory.
    let ok = driver().is_ok_and(|d| unsafe {
        (d.cuPointerGetAttributes)(2, attributes.as_mut_ptr(), data.as_mut_ptr(), ptr as u64) == 0
    });
    if ok && kind != 0 && !ptr.is_null() && dev == ptr as u64 {
        rocblas_pointer_mode_::rocblas_pointer_mode_device
    } else {
        rocblas_pointer_mode_::rocblas_pointer_mode_host
    }
}

/// A strided copy of `n` elements of `elem` bytes, `inc_src` / `inc_dst` elements apart, on `stream` (synchronous
/// when `stream` is `None`), as a 2D copy when either is not 1.
unsafe fn copy_strided(
    n: i64,
    elem: i64,
    src: *const c_void,
    inc_src: i64,
    dst: *mut c_void,
    inc_dst: i64,
    stream: Option<CUstream>,
) -> rocblas_status {
    if n == 0 {
        return rocblas_status_success;
    }
    if n < 0 || inc_src <= 0 || inc_dst <= 0 || elem <= 0 {
        return rocblas_status_invalid_size;
    }
    if src.is_null() || dst.is_null() {
        return rocblas_status_invalid_pointer;
    }
    // SAFETY: the caller's.
    unsafe {
        copy_2d(elem as usize, n as usize, src, (elem * inc_src) as usize, dst, (elem * inc_dst) as usize, stream)
    }
}

/// Copies `height` rows of `width` bytes, `src_pitch` and `dst_pitch` apart (CUDA tells where each pointer lives).
pub(crate) unsafe fn copy_2d(
    width: usize,
    height: usize,
    src: *const c_void,
    src_pitch: usize,
    dst: *mut c_void,
    dst_pitch: usize,
    stream: Option<CUstream>,
) -> rocblas_status {
    let Ok(d) = driver() else { return rocblas_status_internal_error };
    const UNIFIED: u32 = 4; // CU_MEMORYTYPE_UNIFIED: the address says where.
    let p = Memcpy2D {
        src_x_in_bytes: 0,
        src_y: 0,
        src_memory_type: UNIFIED,
        src_host: std::ptr::null(),
        src_device: src as u64,
        src_array: std::ptr::null_mut(),
        src_pitch,
        dst_x_in_bytes: 0,
        dst_y: 0,
        dst_memory_type: UNIFIED,
        dst_host: std::ptr::null_mut(),
        dst_device: dst as u64,
        dst_array: std::ptr::null_mut(),
        dst_pitch,
        width_in_bytes: width,
        height,
    };
    // SAFETY: the caller's memory, `height` rows of `width` bytes at each pitch.
    let r = unsafe {
        match stream {
            Some(s) => (d.cuMemcpy2DAsync_v2)(&p, s),
            None => (d.cuMemcpy2DUnaligned_v2)(&p),
        }
    };
    match cu_ok(r) {
        Ok(()) => rocblas_status_success,
        Err(s) => s,
    }
}

/// A copy of a `rows` x `cols` matrix of `elem`-byte elements with leading dimensions `lda` / `ldb`.
unsafe fn copy_matrix(
    rows: i64,
    cols: i64,
    elem: i64,
    a: *const c_void,
    lda: i64,
    b: *mut c_void,
    ldb: i64,
    stream: Option<CUstream>,
) -> rocblas_status {
    if rows == 0 || cols == 0 {
        return rocblas_status_success;
    }
    if rows < 0 || cols < 0 || lda <= 0 || ldb <= 0 || rows > lda || rows > ldb || elem <= 0 {
        return rocblas_status_invalid_size;
    }
    if a.is_null() || b.is_null() {
        return rocblas_status_invalid_pointer;
    }
    let (w, h) = ((rows * elem) as usize, cols as usize);
    // SAFETY: the caller's.
    unsafe { copy_2d(w, h, a, (lda * elem) as usize, b, (ldb * elem) as usize, stream) }
}

macro_rules! vectors {
    ($($name:ident($int:ty) $(async $stream:ident)?;)*) => {
        $(
            pub unsafe fn $name(
                n: $int, elem_size: $int, x: *const c_void, incx: $int, y: *mut c_void, incy: $int
                $(, $stream: hipStream_t)?
            ) -> rocblas_status {
                #[allow(unused_mut, unused_assignments)]
                let mut stream = None;
                $(stream = Some($stream as CUstream);)?
                // SAFETY: the caller's vectors.
                unsafe { copy_strided(n as i64, elem_size as i64, x, incx as i64, y, incy as i64, stream) }
            }
        )*
    };
}

vectors! {
    rocblas_set_vector(rocblas_int);
    rocblas_set_vector_64(i64);
    rocblas_get_vector(rocblas_int);
    rocblas_get_vector_64(i64);
    rocblas_set_vector_async(rocblas_int) async stream;
    rocblas_set_vector_async_64(i64) async stream;
    rocblas_get_vector_async(rocblas_int) async stream;
    rocblas_get_vector_async_64(i64) async stream;
}

macro_rules! matrices {
    ($($name:ident($int:ty) $(async $stream:ident)?;)*) => {
        $(
            pub unsafe fn $name(
                rows: $int, cols: $int, elem_size: $int, a: *const c_void, lda: $int, b: *mut c_void, ldb: $int
                $(, $stream: hipStream_t)?
            ) -> rocblas_status {
                #[allow(unused_mut, unused_assignments)]
                let mut stream = None;
                $(stream = Some($stream as CUstream);)?
                // SAFETY: the caller's matrices.
                unsafe {
                    copy_matrix(rows as i64, cols as i64, elem_size as i64, a, lda as i64, b, ldb as i64, stream)
                }
            }
        )*
    };
}

matrices! {
    rocblas_set_matrix(rocblas_int);
    rocblas_set_matrix_64(i64);
    rocblas_get_matrix(rocblas_int);
    rocblas_get_matrix_64(i64);
    rocblas_set_matrix_async(rocblas_int) async stream;
    rocblas_set_matrix_async_64(i64) async stream;
    rocblas_get_matrix_async(rocblas_int) async stream;
    rocblas_get_matrix_async_64(i64) async stream;
}

pub fn rocblas_status_to_string(status: rocblas_status) -> *const c_char {
    match status {
        rocblas_status_success => c"rocblas_status_success",
        rocblas_status_invalid_handle => c"rocblas_status_invalid_handle",
        rocblas_status_not_implemented => c"rocblas_status_not_implemented",
        rocblas_status_invalid_pointer => c"rocblas_status_invalid_pointer",
        rocblas_status_invalid_size => c"rocblas_status_invalid_size",
        rocblas_status_memory_error => c"rocblas_status_memory_error",
        rocblas_status_internal_error => c"rocblas_status_internal_error",
        rocblas_status_perf_degraded => c"rocblas_status_perf_degraded",
        rocblas_status_size_query_mismatch => c"rocblas_status_size_query_mismatch",
        rocblas_status_size_increased => c"rocblas_status_size_increased",
        rocblas_status_size_unchanged => c"rocblas_status_size_unchanged",
        rocblas_status_invalid_value => c"rocblas_status_invalid_value",
        rocblas_status_continue => c"rocblas_status_continue",
        rocblas_status_check_numerics_fail => c"rocblas_status_check_numerics_fail",
        rocblas_status_excluded_from_build => c"rocblas_status_excluded_from_build",
        rocblas_status_arch_mismatch => c"rocblas_status_arch_mismatch",
        _ => c"<undefined rocblas_status value>",
    }
    .as_ptr()
}

/// Copies `s` with its NUL into `buf` of `len` bytes.
unsafe fn write_string(s: &std::ffi::CStr, buf: *mut c_char, len: usize) -> rocblas_status {
    if buf.is_null() {
        return rocblas_status_invalid_pointer;
    }
    let bytes = s.to_bytes_with_nul();
    if len < bytes.len() {
        return rocblas_status_invalid_size;
    }
    // SAFETY: the caller's buffer of `len` bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), buf, bytes.len()) };
    rocblas_status_success
}

pub unsafe fn rocblas_get_version_string(buf: *mut c_char, len: usize) -> rocblas_status {
    // SAFETY: the caller's buffer.
    unsafe { write_string(VERSION, buf, len) }
}

pub unsafe fn rocblas_get_version_string_size(len: Option<&mut usize>) -> rocblas_status {
    let Some(len) = len else { return rocblas_status_invalid_pointer };
    *len = VERSION.to_bytes_with_nul().len();
    rocblas_status_success
}

pub unsafe fn rocblas_get_commit_hash_string(buf: *mut c_char, len: usize) -> rocblas_status {
    // SAFETY: the caller's buffer.
    unsafe { write_string(COMMIT, buf, len) }
}

pub unsafe fn rocblas_get_commit_hash_string_size(len: Option<&mut usize>) -> rocblas_status {
    let Some(len) = len else { return rocblas_status_invalid_pointer };
    *len = COMMIT.to_bytes_with_nul().len();
    rocblas_status_success
}

/// Loads cuBLAS, which rocBLAS's Tensile library loading stands for.
pub fn rocblas_initialize() {
    if let Err(e) = crate::cublas::library() {
        zlocm_entry::warn_once(e);
    }
}

/// Flushes the logs (rocBLAS stops its log writers).
#[unsafe(no_mangle)]
pub extern "C" fn rocblas_shutdown() {
    crate::entry::call("rocblas_shutdown", Vec::new, crate::log::flush)
}

#[unsafe(no_mangle)]
pub extern "C" fn rocblas_abort() -> ! {
    unsafe extern "C" {
        /// rocBLAS's `rocblas_internal_pre_abort` (csrc/rocblas_ostream.cpp): its log workers flushed.
        fn zlocm_rocblas_pre_abort();
    }
    crate::log::flush();
    // SAFETY: a C++ function of no arguments.
    unsafe { zlocm_rocblas_pre_abort() };
    std::process::abort();
}
