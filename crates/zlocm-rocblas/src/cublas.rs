//! cuBLAS, loaded on first use (`libcublas.so.13`, else `.12`: `zlocm_entry::open_nvidia`), and its functions,
//! each resolved by name on first use. Types and values follow `cublas_api.h` of CUDA 13.

use std::ffi::c_void;
use std::sync::OnceLock;
use zlocm_rocblas_sys::rocblas_status;
use zlocm_rocblas_sys::rocblas_status_::*;

/// `cublasHandle_t`.
pub type Cu = *mut c_void;
/// `cublasStatus_t`.
pub type Status = u32;

/// libcublas, or why it could not be loaded.
pub fn library() -> Result<&'static libloading::Library, &'static str> {
    static LIB: OnceLock<Result<libloading::Library, String>> = OnceLock::new();
    LIB.get_or_init(|| {
        zlocm_entry::open_nvidia("libcublas.so.13")
            .or_else(|e13| zlocm_entry::open_nvidia("libcublas.so.12").map_err(|e12| format!("{e13}; {e12}")))
    })
    .as_ref()
    .map_err(String::as_str)
}

/// The cuBLAS function `name` (NUL-terminated), resolved once into `cell`; `None` without cuBLAS or the function.
pub fn function<F: Copy + Send + Sync>(cell: &OnceLock<Option<F>>, name: &[u8]) -> Option<F> {
    *cell.get_or_init(|| {
        let lib = match library() {
            Ok(lib) => lib,
            Err(e) => {
                zlocm_entry::warn_once(e);
                return None;
            }
        };
        // SAFETY: the caller's F is the function's type, from cublas_api.h.
        let f = unsafe { lib.get::<F>(name).ok().map(|f| *f) };
        if f.is_none() {
            zlocm_entry::warn_once(&format!("cuBLAS lacks {}", String::from_utf8_lossy(&name[..name.len() - 1])));
        }
        f
    })
}

/// Calls the cuBLAS function `$name` of type `fn($t...) -> Status` with `$a...`, returning its rocBLAS status
/// (`rocblas_status_not_implemented` when cuBLAS lacks it).
macro_rules! cublas {
    ($name:ident($($a:expr),* $(,)?) as fn($($t:ty),* $(,)?)) => {{
        static F: ::std::sync::OnceLock<Option<unsafe extern "C" fn($($t),*) -> $crate::cublas::Status>> =
            ::std::sync::OnceLock::new();
        match $crate::cublas::function(&F, concat!(stringify!($name), "\0").as_bytes()) {
            Some(f) => {
                #[allow(unused_unsafe)]
                // SAFETY: the caller's arguments, of the types cublas_api.h gives.
                let s = unsafe { f($($a),*) };
                $crate::cublas::status(s)
            }
            None => ::zlocm_rocblas_sys::rocblas_status_::rocblas_status_not_implemented,
        }
    }};
}
pub(crate) use cublas;

/// `cublasStatus_t` values.
pub mod st {
    pub const SUCCESS: u32 = 0;
    pub const NOT_INITIALIZED: u32 = 1;
    pub const ALLOC_FAILED: u32 = 3;
    pub const INVALID_VALUE: u32 = 7;
    pub const ARCH_MISMATCH: u32 = 8;
    pub const MAPPING_ERROR: u32 = 11;
    pub const NOT_SUPPORTED: u32 = 15;
}

/// The rocBLAS status of cuBLAS's `s`. cuBLAS's invalid values are sizes and leading dimensions, as rocBLAS's
/// `rocblas_status_invalid_size` (enumerations are checked before cuBLAS is called).
pub fn status(s: Status) -> rocblas_status {
    match s {
        st::SUCCESS => rocblas_status_success,
        st::NOT_INITIALIZED => rocblas_status_invalid_handle,
        st::ALLOC_FAILED | st::MAPPING_ERROR => rocblas_status_memory_error,
        st::INVALID_VALUE => rocblas_status_invalid_size,
        st::ARCH_MISMATCH => rocblas_status_arch_mismatch,
        st::NOT_SUPPORTED => rocblas_status_not_implemented,
        _ => rocblas_status_internal_error,
    }
}

/// `cublasComputeType_t` values.
pub mod compute {
    pub const C16F: u32 = 64;
    pub const C32F: u32 = 68;
    pub const C64F: u32 = 70;
    pub const C32I: u32 = 72;
}

/// `cublasGemmAlgo_t` values: the default algorithm and the first numbered one (`CUBLAS_GEMM_ALGO0`, to `ALGO23`).
pub mod algo {
    pub const DEFAULT: i32 = -1;
    pub const ALGO0: i32 = 0;
}
