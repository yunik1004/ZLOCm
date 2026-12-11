//! The implemented hipBLAS functions, on cuBLAS. Device pointers and streams are CUDA's already (libamdhip64
//! passes them through), and hipBLAS's arguments are cuBLAS's in the same order, so most functions convert their
//! enums and forward.
//!
//! A hipBLAS handle is a real rocBLAS handle when rocBLAS is loaded, as it is in torch: torch casts its hipBLAS
//! handle to a rocBLAS one to give rocBLAS a workspace (`rocblas_set_workspace`). Each handle has its own cuBLAS
//! handle beside it.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::convert::{self, compute_type, data_type, diag_type, fill_mode, gemm_algo, operation, same, side_mode};
use crate::nv;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_longlong, c_void};
use std::sync::{Mutex, OnceLock};
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_blas_sys::*;

type Cu = *mut c_void;

/// Each hipBLAS handle's cuBLAS handle, by address.
static HANDLES: Mutex<Option<HashMap<usize, Handle>>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct Handle {
    cublas: usize,
    /// Whether the hipBLAS handle is rocBLAS's (else a box of zlocm's).
    rocblas: bool,
}

fn handles() -> std::sync::MutexGuard<'static, Option<HashMap<usize, Handle>>> {
    HANDLES.lock().unwrap_or_else(|e| e.into_inner())
}

/// cuBLAS and the cuBLAS handle of `handle`, or the status to return.
fn prepare(handle: hipblasHandle_t) -> Result<(&'static Cublas, Cu), u32> {
    let cu = cublas()?;
    match handles().as_ref().and_then(|h| h.get(&(handle as usize))) {
        Some(h) => Ok((cu, h.cublas as Cu)),
        None => Err(HIPBLAS_STATUS_HANDLE_IS_NULLPTR),
    }
}

/// rocBLAS's handle functions, if the process has loaded rocBLAS.
struct Rocblas {
    create: unsafe extern "C" fn(*mut *mut c_void) -> c_int,
    destroy: unsafe extern "C" fn(*mut c_void) -> c_int,
    _lib: libloading::os::unix::Library,
}

fn rocblas() -> Option<&'static Rocblas> {
    static ROCBLAS: OnceLock<Option<Rocblas>> = OnceLock::new();
    ROCBLAS
        .get_or_init(|| {
            let flags = libloading::os::unix::RTLD_LAZY | 0x4; // RTLD_NOLOAD: only a rocBLAS already loaded.
            ["librocblas.so.5", "librocblas.so"].iter().find_map(|name| {
                // SAFETY: the library is loaded already; this takes a reference to it.
                let lib = unsafe { libloading::os::unix::Library::open(Some(name), flags) }.ok()?;
                // SAFETY: rocBLAS's documented signatures.
                unsafe {
                    Some(Rocblas {
                        create: *lib.get(b"rocblas_create_handle\0").ok()?,
                        destroy: *lib.get(b"rocblas_destroy_handle\0").ok()?,
                        _lib: lib,
                    })
                }
            })
        })
        .as_ref()
}

pub unsafe fn hipblasCreate(handle: *mut hipblasHandle_t) -> hipblasStatus_t::Type {
    if handle.is_null() {
        return HIPBLAS_STATUS_HANDLE_IS_NULLPTR;
    }
    let cu = match cublas() {
        Ok(c) => c,
        Err(s) => return s,
    };
    let mut h = std::ptr::null_mut();
    // SAFETY: cuBLAS writes the new handle.
    let s = convert::status(unsafe { (cu.cublasCreate_v2)(&mut h) });
    if s != HIPBLAS_STATUS_SUCCESS {
        return s;
    }
    let mut own = std::ptr::null_mut();
    // SAFETY: rocBLAS writes the new handle.
    let rocblas = rocblas().is_some_and(|r| unsafe { (r.create)(&mut own) } == 0 && !own.is_null());
    if !rocblas {
        own = Box::into_raw(Box::new(0u64)).cast();
    }
    handles().get_or_insert_with(HashMap::new).insert(own as usize, Handle { cublas: h as usize, rocblas });
    // SAFETY: the caller's pointer to a handle.
    unsafe { *handle = own };
    HIPBLAS_STATUS_SUCCESS
}

pub unsafe fn hipblasDestroy(handle: hipblasHandle_t) -> hipblasStatus_t::Type {
    let Some(h) = handles().as_mut().and_then(|m| m.remove(&(handle as usize))) else {
        return HIPBLAS_STATUS_HANDLE_IS_NULLPTR;
    };
    match rocblas() {
        // SAFETY: the rocBLAS handle hipblasCreate made.
        Some(r) if h.rocblas => drop(unsafe { (r.destroy)(handle) }),
        // SAFETY: the box hipblasCreate made.
        _ => drop(unsafe { Box::from_raw(handle.cast::<u64>()) }),
    }
    match cublas() {
        // SAFETY: the cuBLAS handle hipblasCreate made.
        Ok(cu) => convert::status(unsafe { (cu.cublasDestroy_v2)(h.cublas as Cu) }),
        Err(s) => s,
    }
}

pub unsafe fn hipblasSetStream(handle: hipblasHandle_t, stream: hipStream_t) -> hipblasStatus_t::Type {
    match prepare(handle) {
        // SAFETY: the handle's cuBLAS handle; the stream is a CUDA stream.
        Ok((cu, h)) => convert::status(unsafe { (cu.cublasSetStream_v2)(h, stream.cast()) }),
        Err(s) => s,
    }
}

pub unsafe fn hipblasGetStream(handle: hipblasHandle_t, stream: *mut hipStream_t) -> hipblasStatus_t::Type {
    match prepare(handle) {
        // SAFETY: the handle's cuBLAS handle; cuBLAS writes the caller's pointer.
        Ok((cu, h)) => convert::status(unsafe { (cu.cublasGetStream_v2)(h, stream.cast()) }),
        Err(s) => s,
    }
}

// Pointer modes (host 0, device 1) and atomics modes (0, 1) have the same values in both.
pub unsafe fn hipblasGetPointerMode(
    handle: hipblasHandle_t,
    mode: *mut hipblasPointerMode_t::Type,
) -> hipblasStatus_t::Type {
    match prepare(handle) {
        // SAFETY: the handle's cuBLAS handle; cuBLAS writes the caller's pointer.
        Ok((cu, h)) => convert::status(unsafe { (cu.cublasGetPointerMode_v2)(h, mode) }),
        Err(s) => s,
    }
}

pub unsafe fn hipblasSetPointerMode(
    handle: hipblasHandle_t,
    mode: hipblasPointerMode_t::Type,
) -> hipblasStatus_t::Type {
    match prepare(handle) {
        // SAFETY: the handle's cuBLAS handle.
        Ok((cu, h)) => convert::status(unsafe { (cu.cublasSetPointerMode_v2)(h, mode) }),
        Err(s) => s,
    }
}

pub unsafe fn hipblasSetAtomicsMode(
    handle: hipblasHandle_t,
    mode: hipblasAtomicsMode_t::Type,
) -> hipblasStatus_t::Type {
    match prepare(handle) {
        // SAFETY: the handle's cuBLAS handle.
        Ok((cu, h)) => convert::status(unsafe { (cu.cublasSetAtomicsMode)(h, mode) }),
        Err(s) => s,
    }
}

pub unsafe fn hipblasStatusToString(status: hipblasStatus_t::Type) -> *const c_char {
    match status {
        HIPBLAS_STATUS_SUCCESS => c"HIPBLAS_STATUS_SUCCESS",
        HIPBLAS_STATUS_NOT_INITIALIZED => c"HIPBLAS_STATUS_NOT_INITIALIZED",
        HIPBLAS_STATUS_ALLOC_FAILED => c"HIPBLAS_STATUS_ALLOC_FAILED",
        HIPBLAS_STATUS_INVALID_VALUE => c"HIPBLAS_STATUS_INVALID_VALUE",
        HIPBLAS_STATUS_MAPPING_ERROR => c"HIPBLAS_STATUS_MAPPING_ERROR",
        HIPBLAS_STATUS_EXECUTION_FAILED => c"HIPBLAS_STATUS_EXECUTION_FAILED",
        HIPBLAS_STATUS_INTERNAL_ERROR => c"HIPBLAS_STATUS_INTERNAL_ERROR",
        HIPBLAS_STATUS_NOT_SUPPORTED => c"HIPBLAS_STATUS_NOT_SUPPORTED",
        HIPBLAS_STATUS_ARCH_MISMATCH => c"HIPBLAS_STATUS_ARCH_MISMATCH",
        HIPBLAS_STATUS_HANDLE_IS_NULLPTR => c"HIPBLAS_STATUS_HANDLE_IS_NULLPTR",
        HIPBLAS_STATUS_INVALID_ENUM => c"HIPBLAS_STATUS_INVALID_ENUM",
        _ => c"HIPBLAS_STATUS_UNKNOWN",
    }
    .as_ptr()
}

/// The cuBLAS table and the hipBLAS functions that forward to it: each `hipblasX => cublasY(arg: type = convert)`
/// takes the handle and the arguments, converts each through its function (`same` for those alike), and calls
/// `cublasY` with the handle's cuBLAS handle.
macro_rules! cublas {
    (
        handle { $($hn:ident($($ht:ty),*);)* }
        $($hip:ident => $cu:ident($($arg:ident: $ty:ty = $conv:ident),* $(,)?);)*
    ) => {
        /// The resolved cuBLAS entry points.
        pub struct Cublas {
            $(pub $hn: unsafe extern "C" fn($($ht),*) -> nv::Status,)*
            $(pub $cu: unsafe extern "C" fn(Cu, $($ty),*) -> nv::Status,)*
            lib: libloading::Library,
        }

        impl Cublas {
            /// The cuBLAS function `name`, resolved once into `cell`; `None` if this cuBLAS lacks it.
            pub fn function<F: Copy + Send + Sync>(&self, cell: &OnceLock<Option<F>>, name: &std::ffi::CStr) -> Option<F> {
                // SAFETY: the caller's F is the function's type, from cublas_api.h.
                *cell.get_or_init(|| unsafe { self.lib.get::<F>(name.to_bytes_with_nul()).ok().map(|f| *f) })
            }

            fn load() -> Result<Self, String> {
                let lib = nv::open("ZLOCM_CUBLAS", "libcublas")?;
                // SAFETY: cuBLAS's signatures, from cublas_api.h.
                unsafe {
                    Ok(Self {
                        $($hn: *lib.get(concat!(stringify!($hn), "\0").as_bytes())
                            .map_err(|e| format!("{}: {e}", stringify!($hn)))?,)*
                        $($cu: *lib.get(concat!(stringify!($cu), "\0").as_bytes())
                            .map_err(|e| format!("{}: {e}", stringify!($cu)))?,)*
                        lib,
                    })
                }
            }
        }

        $(
            pub unsafe fn $hip(handle: hipblasHandle_t, $($arg: $ty),*) -> hipblasStatus_t::Type {
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                $(let Some($arg) = $conv($arg) else { return HIPBLAS_STATUS_INVALID_ENUM };)*
                // SAFETY: the caller's arguments, which cuBLAS takes in the same order and checks as hipBLAS would.
                convert::status(unsafe { (cu.$cu)(h, $($arg),*) })
            }
        )*
    };
}

/// cuBLAS, or the status to return without it.
fn cublas() -> Result<&'static Cublas, u32> {
    static CUBLAS: OnceLock<Result<Cublas, String>> = OnceLock::new();
    CUBLAS.get_or_init(Cublas::load).as_ref().map_err(|e| {
        eprintln!("zlocm: {e}");
        HIPBLAS_STATUS_NOT_INITIALIZED
    })
}

type Op = hipblasOperation_t::Type;
type Fill = hipblasFillMode_t::Type;
type Diag = hipblasDiagType_t::Type;
type Side = hipblasSideMode_t::Type;
type Ty = hipDataType::Type;
type C32 = hipComplex;
type C64 = hipDoubleComplex;

cublas! {
    handle {
        cublasCreate_v2(*mut Cu);
        cublasDestroy_v2(Cu);
        cublasSetStream_v2(Cu, *mut c_void);
        cublasGetStream_v2(Cu, *mut *mut c_void);
        cublasGetPointerMode_v2(Cu, *mut u32);
        cublasSetPointerMode_v2(Cu, u32);
        cublasSetAtomicsMode(Cu, u32);
    }
    hipblasSgemm => cublasSgemm_v2(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const f32 = same, a: *const f32 = same, lda: c_int = same, b: *const f32 = same, ldb: c_int = same, beta: *const f32 = same, c: *mut f32 = same, ldc: c_int = same);
    hipblasDgemm => cublasDgemm_v2(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const f64 = same, a: *const f64 = same, lda: c_int = same, b: *const f64 = same, ldb: c_int = same, beta: *const f64 = same, c: *mut f64 = same, ldc: c_int = same);
    hipblasCgemm => cublasCgemm_v2(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const C32 = same, a: *const C32 = same, lda: c_int = same, b: *const C32 = same, ldb: c_int = same, beta: *const C32 = same, c: *mut C32 = same, ldc: c_int = same);
    hipblasZgemm => cublasZgemm_v2(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const C64 = same, a: *const C64 = same, lda: c_int = same, b: *const C64 = same, ldb: c_int = same, beta: *const C64 = same, c: *mut C64 = same, ldc: c_int = same);
    hipblasSgemmStridedBatched => cublasSgemmStridedBatched(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const f32 = same, a: *const f32 = same, lda: c_int = same, sa: c_longlong = same, b: *const f32 = same, ldb: c_int = same, sb: c_longlong = same, beta: *const f32 = same, c: *mut f32 = same, ldc: c_int = same, sc: c_longlong = same, count: c_int = same);
    hipblasDgemmStridedBatched => cublasDgemmStridedBatched(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const f64 = same, a: *const f64 = same, lda: c_int = same, sa: c_longlong = same, b: *const f64 = same, ldb: c_int = same, sb: c_longlong = same, beta: *const f64 = same, c: *mut f64 = same, ldc: c_int = same, sc: c_longlong = same, count: c_int = same);
    hipblasCgemmStridedBatched => cublasCgemmStridedBatched(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const C32 = same, a: *const C32 = same, lda: c_int = same, sa: c_longlong = same, b: *const C32 = same, ldb: c_int = same, sb: c_longlong = same, beta: *const C32 = same, c: *mut C32 = same, ldc: c_int = same, sc: c_longlong = same, count: c_int = same);
    hipblasZgemmStridedBatched => cublasZgemmStridedBatched(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const C64 = same, a: *const C64 = same, lda: c_int = same, sa: c_longlong = same, b: *const C64 = same, ldb: c_int = same, sb: c_longlong = same, beta: *const C64 = same, c: *mut C64 = same, ldc: c_int = same, sc: c_longlong = same, count: c_int = same);
    hipblasSgemv => cublasSgemv_v2(t: Op = operation, m: c_int = same, n: c_int = same, alpha: *const f32 = same, a: *const f32 = same, lda: c_int = same, x: *const f32 = same, incx: c_int = same, beta: *const f32 = same, y: *mut f32 = same, incy: c_int = same);
    hipblasDgemv => cublasDgemv_v2(t: Op = operation, m: c_int = same, n: c_int = same, alpha: *const f64 = same, a: *const f64 = same, lda: c_int = same, x: *const f64 = same, incx: c_int = same, beta: *const f64 = same, y: *mut f64 = same, incy: c_int = same);
    hipblasCgemv => cublasCgemv_v2(t: Op = operation, m: c_int = same, n: c_int = same, alpha: *const C32 = same, a: *const C32 = same, lda: c_int = same, x: *const C32 = same, incx: c_int = same, beta: *const C32 = same, y: *mut C32 = same, incy: c_int = same);
    hipblasZgemv => cublasZgemv_v2(t: Op = operation, m: c_int = same, n: c_int = same, alpha: *const C64 = same, a: *const C64 = same, lda: c_int = same, x: *const C64 = same, incx: c_int = same, beta: *const C64 = same, y: *mut C64 = same, incy: c_int = same);
    hipblasSdot => cublasSdot_v2(n: c_int = same, x: *const f32 = same, incx: c_int = same, y: *const f32 = same, incy: c_int = same, r: *mut f32 = same);
    hipblasDdot => cublasDdot_v2(n: c_int = same, x: *const f64 = same, incx: c_int = same, y: *const f64 = same, incy: c_int = same, r: *mut f64 = same);
    hipblasCdotu => cublasCdotu_v2(n: c_int = same, x: *const C32 = same, incx: c_int = same, y: *const C32 = same, incy: c_int = same, r: *mut C32 = same);
    hipblasCdotc => cublasCdotc_v2(n: c_int = same, x: *const C32 = same, incx: c_int = same, y: *const C32 = same, incy: c_int = same, r: *mut C32 = same);
    hipblasZdotu => cublasZdotu_v2(n: c_int = same, x: *const C64 = same, incx: c_int = same, y: *const C64 = same, incy: c_int = same, r: *mut C64 = same);
    hipblasZdotc => cublasZdotc_v2(n: c_int = same, x: *const C64 = same, incx: c_int = same, y: *const C64 = same, incy: c_int = same, r: *mut C64 = same);
    hipblasStrsm => cublasStrsm_v2(side: Side = side_mode, uplo: Fill = fill_mode, t: Op = operation, diag: Diag = diag_type, m: c_int = same, n: c_int = same, alpha: *const f32 = same, a: *const f32 = same, lda: c_int = same, b: *mut f32 = same, ldb: c_int = same);
    hipblasDtrsm => cublasDtrsm_v2(side: Side = side_mode, uplo: Fill = fill_mode, t: Op = operation, diag: Diag = diag_type, m: c_int = same, n: c_int = same, alpha: *const f64 = same, a: *const f64 = same, lda: c_int = same, b: *mut f64 = same, ldb: c_int = same);
    hipblasCtrsm => cublasCtrsm_v2(side: Side = side_mode, uplo: Fill = fill_mode, t: Op = operation, diag: Diag = diag_type, m: c_int = same, n: c_int = same, alpha: *const C32 = same, a: *const C32 = same, lda: c_int = same, b: *mut C32 = same, ldb: c_int = same);
    hipblasZtrsm => cublasZtrsm_v2(side: Side = side_mode, uplo: Fill = fill_mode, t: Op = operation, diag: Diag = diag_type, m: c_int = same, n: c_int = same, alpha: *const C64 = same, a: *const C64 = same, lda: c_int = same, b: *mut C64 = same, ldb: c_int = same);
    hipblasStrsmBatched => cublasStrsmBatched(side: Side = side_mode, uplo: Fill = fill_mode, t: Op = operation, diag: Diag = diag_type, m: c_int = same, n: c_int = same, alpha: *const f32 = same, a: *const *const f32 = same, lda: c_int = same, b: *const *mut f32 = same, ldb: c_int = same, count: c_int = same);
    hipblasDtrsmBatched => cublasDtrsmBatched(side: Side = side_mode, uplo: Fill = fill_mode, t: Op = operation, diag: Diag = diag_type, m: c_int = same, n: c_int = same, alpha: *const f64 = same, a: *const *const f64 = same, lda: c_int = same, b: *const *mut f64 = same, ldb: c_int = same, count: c_int = same);
    hipblasCtrsmBatched => cublasCtrsmBatched(side: Side = side_mode, uplo: Fill = fill_mode, t: Op = operation, diag: Diag = diag_type, m: c_int = same, n: c_int = same, alpha: *const C32 = same, a: *const *const C32 = same, lda: c_int = same, b: *const *mut C32 = same, ldb: c_int = same, count: c_int = same);
    hipblasZtrsmBatched => cublasZtrsmBatched(side: Side = side_mode, uplo: Fill = fill_mode, t: Op = operation, diag: Diag = diag_type, m: c_int = same, n: c_int = same, alpha: *const C64 = same, a: *const *const C64 = same, lda: c_int = same, b: *const *mut C64 = same, ldb: c_int = same, count: c_int = same);
    hipblasSgetrfBatched => cublasSgetrfBatched(n: c_int = same, a: *const *mut f32 = same, lda: c_int = same, ipiv: *mut c_int = same, info: *mut c_int = same, count: c_int = same);
    hipblasDgetrfBatched => cublasDgetrfBatched(n: c_int = same, a: *const *mut f64 = same, lda: c_int = same, ipiv: *mut c_int = same, info: *mut c_int = same, count: c_int = same);
    hipblasCgetrfBatched => cublasCgetrfBatched(n: c_int = same, a: *const *mut C32 = same, lda: c_int = same, ipiv: *mut c_int = same, info: *mut c_int = same, count: c_int = same);
    hipblasZgetrfBatched => cublasZgetrfBatched(n: c_int = same, a: *const *mut C64 = same, lda: c_int = same, ipiv: *mut c_int = same, info: *mut c_int = same, count: c_int = same);
    hipblasSgetrsBatched => cublasSgetrsBatched(t: Op = operation, n: c_int = same, nrhs: c_int = same, a: *const *mut f32 = same, lda: c_int = same, ipiv: *const c_int = same, b: *const *mut f32 = same, ldb: c_int = same, info: *mut c_int = same, count: c_int = same);
    hipblasDgetrsBatched => cublasDgetrsBatched(t: Op = operation, n: c_int = same, nrhs: c_int = same, a: *const *mut f64 = same, lda: c_int = same, ipiv: *const c_int = same, b: *const *mut f64 = same, ldb: c_int = same, info: *mut c_int = same, count: c_int = same);
    hipblasCgetrsBatched => cublasCgetrsBatched(t: Op = operation, n: c_int = same, nrhs: c_int = same, a: *const *mut C32 = same, lda: c_int = same, ipiv: *const c_int = same, b: *const *mut C32 = same, ldb: c_int = same, info: *mut c_int = same, count: c_int = same);
    hipblasZgetrsBatched => cublasZgetrsBatched(t: Op = operation, n: c_int = same, nrhs: c_int = same, a: *const *mut C64 = same, lda: c_int = same, ipiv: *const c_int = same, b: *const *mut C64 = same, ldb: c_int = same, info: *mut c_int = same, count: c_int = same);
    hipblasSgeqrfBatched => cublasSgeqrfBatched(m: c_int = same, n: c_int = same, a: *const *mut f32 = same, lda: c_int = same, tau: *const *mut f32 = same, info: *mut c_int = same, count: c_int = same);
    hipblasDgeqrfBatched => cublasDgeqrfBatched(m: c_int = same, n: c_int = same, a: *const *mut f64 = same, lda: c_int = same, tau: *const *mut f64 = same, info: *mut c_int = same, count: c_int = same);
    hipblasCgeqrfBatched => cublasCgeqrfBatched(m: c_int = same, n: c_int = same, a: *const *mut C32 = same, lda: c_int = same, tau: *const *mut C32 = same, info: *mut c_int = same, count: c_int = same);
    hipblasZgeqrfBatched => cublasZgeqrfBatched(m: c_int = same, n: c_int = same, a: *const *mut C64 = same, lda: c_int = same, tau: *const *mut C64 = same, info: *mut c_int = same, count: c_int = same);
    hipblasSgelsBatched => cublasSgelsBatched(t: Op = operation, m: c_int = same, n: c_int = same, nrhs: c_int = same, a: *const *mut f32 = same, lda: c_int = same, b: *const *mut f32 = same, ldb: c_int = same, info: *mut c_int = same, dinfo: *mut c_int = same, count: c_int = same);
    hipblasDgelsBatched => cublasDgelsBatched(t: Op = operation, m: c_int = same, n: c_int = same, nrhs: c_int = same, a: *const *mut f64 = same, lda: c_int = same, b: *const *mut f64 = same, ldb: c_int = same, info: *mut c_int = same, dinfo: *mut c_int = same, count: c_int = same);
    hipblasCgelsBatched => cublasCgelsBatched(t: Op = operation, m: c_int = same, n: c_int = same, nrhs: c_int = same, a: *const *mut C32 = same, lda: c_int = same, b: *const *mut C32 = same, ldb: c_int = same, info: *mut c_int = same, dinfo: *mut c_int = same, count: c_int = same);
    hipblasZgelsBatched => cublasZgelsBatched(t: Op = operation, m: c_int = same, n: c_int = same, nrhs: c_int = same, a: *const *mut C64 = same, lda: c_int = same, b: *const *mut C64 = same, ldb: c_int = same, info: *mut c_int = same, dinfo: *mut c_int = same, count: c_int = same);
    hipblasGemmEx => cublasGemmEx(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const c_void = same, a: *const c_void = same, at: Ty = data_type, lda: c_int = same, b: *const c_void = same, bt: Ty = data_type, ldb: c_int = same, beta: *const c_void = same, c: *mut c_void = same, ct: Ty = data_type, ldc: c_int = same, compute: hipblasComputeType_t::Type = compute_type, algo: hipblasGemmAlgo_t::Type = gemm_algo);
    hipblasGemmStridedBatchedEx => cublasGemmStridedBatchedEx(ta: Op = operation, tb: Op = operation, m: c_int = same, n: c_int = same, k: c_int = same, alpha: *const c_void = same, a: *const c_void = same, at: Ty = data_type, lda: c_int = same, sa: hipblasStride = same, b: *const c_void = same, bt: Ty = data_type, ldb: c_int = same, sb: hipblasStride = same, beta: *const c_void = same, c: *mut c_void = same, ct: Ty = data_type, ldc: c_int = same, sc: hipblasStride = same, count: c_int = same, compute: hipblasComputeType_t::Type = compute_type, algo: hipblasGemmAlgo_t::Type = gemm_algo);
    hipblasDotEx => cublasDotEx(n: c_int = same, x: *const c_void = same, xt: Ty = data_type, incx: c_int = same, y: *const c_void = same, yt: Ty = data_type, incy: c_int = same, r: *mut c_void = same, rt: Ty = data_type, exec: Ty = data_type);
}

/// hipBLAS functions taking a cuBLAS function's arguments (generated in forward.rs): each `hipblasX =>
/// cublasY(arg: type = convert)` converts its arguments and calls `cublasY`, resolved on first use.
macro_rules! forward {
    ($($hip:ident => $cu:ident($($arg:ident: $ty:ty = $conv:ident),* $(,)?);)*) => {
        $(
            pub unsafe fn $hip(handle: hipblasHandle_t, $($arg: $ty),*) -> hipblasStatus_t::Type {
                static F: OnceLock<Option<unsafe extern "C" fn(Cu, $($ty),*) -> nv::Status>> = OnceLock::new();
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                let Some(f) = cu.function(&F, &std::ffi::CString::new(stringify!($cu)).unwrap()) else {
                    return HIPBLAS_STATUS_NOT_SUPPORTED;
                };
                $(let Some($arg) = $conv($arg) else { return HIPBLAS_STATUS_INVALID_ENUM };)*
                // SAFETY: the caller's arguments, which cuBLAS takes in the same order.
                convert::status(unsafe { f(h, $($arg),*) })
            }
        )*
    };
}

/// hipBLAS functions without a handle (copies between host and device), on the cuBLAS function of their name.
macro_rules! plain {
    ($($hip:ident => $cu:ident($($arg:ident: $ty:ty),* $(,)?);)*) => {
        $(
            pub unsafe fn $hip($($arg: $ty),*) -> hipblasStatus_t::Type {
                static F: OnceLock<Option<unsafe extern "C" fn($($ty),*) -> nv::Status>> = OnceLock::new();
                let cu = match cublas() {
                    Ok(c) => c,
                    Err(s) => return s,
                };
                let Some(f) = cu.function(&F, &std::ffi::CString::new(stringify!($cu)).unwrap()) else {
                    return HIPBLAS_STATUS_NOT_SUPPORTED;
                };
                // SAFETY: the caller's arguments, which cuBLAS takes in the same order.
                convert::status(unsafe { f($($arg),*) })
            }
        )*
    };
}

/// Batched hipBLAS functions that cuBLAS has only one at a time: `hipblasX(params) [count; arrays; converted]
/// => cublasY(types) |b| (arguments of batch b)` calls `cublasY` once per batch, in order on the handle's stream.
/// The arrays of pointers (in device memory) are read first; strided operands are offset in the arguments.
macro_rules! batched {
    ($(
        $hip:ident($($arg:ident: $ty:ty),* $(,)?) [$count:ident; $($array:ident),*; $($conv:ident = $f:ident),*]
            => $cu:ident($($cty:ty),* $(,)?) |$b:ident| ($($e:expr),* $(,)?);
    )*) => {
        $(
            #[allow(unused_variables, unused_mut, clippy::unnecessary_cast)]
            pub unsafe fn $hip(handle: hipblasHandle_t, $($arg: $ty),*) -> hipblasStatus_t::Type {
                static F: OnceLock<Option<unsafe extern "C" fn(Cu, $($cty),*) -> nv::Status>> = OnceLock::new();
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                let Some(f) = cu.function(&F, &std::ffi::CString::new(stringify!($cu)).unwrap()) else {
                    return HIPBLAS_STATUS_NOT_SUPPORTED;
                };
                if $count < 0 {
                    return HIPBLAS_STATUS_INVALID_VALUE;
                }
                $(let Some($conv) = $f($conv) else { return HIPBLAS_STATUS_INVALID_ENUM };)*
                // SAFETY: device arrays of `count` pointers, as hipBLAS's batched functions take.
                $(let $array = match unsafe { pointers(cu, h, $array, $count as usize) } {
                    Ok(v) => v,
                    Err(s) => return s,
                };)*
                for $b in 0..$count as isize {
                    // SAFETY: batch b's operands, which cuBLAS takes as the unbatched function's.
                    let s = convert::status(unsafe { f(h, $($e),*) });
                    if s != HIPBLAS_STATUS_SUCCESS {
                        return s;
                    }
                }
                HIPBLAS_STATUS_SUCCESS
            }
        )*
    };
}

/// Batched functions on zlocm's own unbatched function: `hipblasX(params) [count; arrays] => hipblasY |b|
/// (arguments of batch b)`.
macro_rules! batched_own {
    ($(
        $hip:ident($($arg:ident: $ty:ty),* $(,)?) [$count:ident; $($array:ident),*] => $base:ident |$b:ident| ($($e:expr),* $(,)?);
    )*) => {
        $(
            #[allow(unused_variables, clippy::unnecessary_cast)]
            pub unsafe fn $hip(handle: hipblasHandle_t, $($arg: $ty),*) -> hipblasStatus_t::Type {
                let (cu, h) = match prepare(handle) {
                    Ok(p) => p,
                    Err(s) => return s,
                };
                if $count < 0 {
                    return HIPBLAS_STATUS_INVALID_VALUE;
                }
                // SAFETY: device arrays of `count` pointers, as hipBLAS's batched functions take.
                $(let $array = match unsafe { pointers(cu, h, $array, $count as usize) } {
                    Ok(v) => v,
                    Err(s) => return s,
                };)*
                for $b in 0..$count as isize {
                    // SAFETY: batch b's operands.
                    let s = unsafe { $base(handle, $($e),*) };
                    if s != HIPBLAS_STATUS_SUCCESS {
                        return s;
                    }
                }
                HIPBLAS_STATUS_SUCCESS
            }
        )*
    };
}

/// The CUDA driver functions zlocm's BLAS libraries use: copies and scratch memory (batched calls read pointer
/// arrays, unbatched LAPACK-like calls write them), events, and loading and launching their own kernels.
pub(crate) struct Driver {
    pub(crate) copy: unsafe extern "C" fn(*mut c_void, u64, usize, *mut c_void) -> c_int,
    pub(crate) upload: unsafe extern "C" fn(u64, *const c_void, usize, *mut c_void) -> c_int,
    pub(crate) memset: unsafe extern "C" fn(u64, usize, u32, usize, usize, *mut c_void) -> c_int,
    pub(crate) alloc: unsafe extern "C" fn(*mut u64, usize) -> c_int,
    pub(crate) free: unsafe extern "C" fn(u64) -> c_int,
    pub(crate) sync: unsafe extern "C" fn(*mut c_void) -> c_int,
    pub(crate) record: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
    pub(crate) context: unsafe extern "C" fn(*mut *mut c_void) -> c_int,
    pub(crate) load: unsafe extern "C" fn(*mut *mut c_void, *const c_void) -> c_int,
    pub(crate) function: unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *const c_char) -> c_int,
    pub(crate) launch: unsafe extern "C" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        u32,
        u32,
        u32,
        *mut c_void,
        *mut *mut c_void,
        *mut *mut c_void,
    ) -> c_int,
    _lib: libloading::Library,
}

pub(crate) fn driver() -> Option<&'static Driver> {
    static DRIVER: OnceLock<Option<Driver>> = OnceLock::new();
    DRIVER
        .get_or_init(|| {
            // SAFETY: the CUDA driver, which the process has loaded already (libamdhip64 runs on it).
            let lib = unsafe { libloading::Library::new("libcuda.so.1") }.ok()?;
            // SAFETY: cuda.h's signatures.
            unsafe {
                Some(Driver {
                    copy: *lib.get(b"cuMemcpyDtoHAsync_v2\0").ok()?,
                    upload: *lib.get(b"cuMemcpyHtoDAsync_v2\0").ok()?,
                    memset: *lib.get(b"cuMemsetD2D32Async\0").ok()?,
                    alloc: *lib.get(b"cuMemAlloc_v2\0").ok()?,
                    free: *lib.get(b"cuMemFree_v2\0").ok()?,
                    sync: *lib.get(b"cuStreamSynchronize\0").ok()?,
                    record: *lib.get(b"cuEventRecord\0").ok()?,
                    context: *lib.get(b"cuCtxGetCurrent\0").ok()?,
                    load: *lib.get(b"cuModuleLoadData\0").ok()?,
                    function: *lib.get(b"cuModuleGetFunction\0").ok()?,
                    launch: *lib.get(b"cuLaunchKernel\0").ok()?,
                    _lib: lib,
                })
            }
        })
        .as_ref()
}

/// The `n` pointers of the device array `array`, read on the handle's stream once the work before is done.
unsafe fn pointers<T: Copy>(cu: &Cublas, h: Cu, array: *const T, n: usize) -> Result<Vec<T>, u32> {
    let mut out = Vec::<T>::with_capacity(n);
    if n == 0 {
        return Ok(out);
    }
    let d = driver().ok_or(HIPBLAS_STATUS_NOT_INITIALIZED)?;
    let mut stream = std::ptr::null_mut();
    // SAFETY: the handle's cuBLAS handle; cuBLAS writes the stream.
    let s = convert::status(unsafe { (cu.cublasGetStream_v2)(h, &mut stream) });
    if s != HIPBLAS_STATUS_SUCCESS {
        return Err(s);
    }
    // SAFETY: n elements of the device array into the vector's room, then waited for.
    unsafe {
        if (d.copy)(out.as_mut_ptr().cast(), array as u64, n * size_of::<T>(), stream) != 0 || (d.sync)(stream) != 0 {
            return Err(HIPBLAS_STATUS_EXECUTION_FAILED);
        }
        out.set_len(n);
    }
    Ok(out)
}

include!("more.rs");
include!("forward.rs");
