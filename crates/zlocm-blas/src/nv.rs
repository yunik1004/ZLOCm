//! NVIDIA's libraries: the cuBLASLt functions and values zlocm uses, resolved from libcublasLt on first use, and
//! how libcublas and libcublasLt are found (`hipblas` resolves the cuBLAS functions). Types and values follow
//! `cublasLt.h` and `cublas_api.h` of CUDA 13.
#![allow(non_snake_case)]

use std::ffi::{c_int, c_void};
use std::sync::OnceLock;

pub type Status = u32;
pub type Handle = *mut c_void;
pub type MatmulDesc = *mut c_void;
pub type MatrixLayout = *mut c_void;
pub type Preference = *mut c_void;
pub type TransformDesc = *mut c_void;

/// `cublasLtMatmulAlgo_t`.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Algo {
    pub data: [u64; 8],
}

/// `cublasLtMatmulHeuristicResult_t`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HeuristicResult {
    pub algo: Algo,
    pub workspace_size: usize,
    pub state: Status,
    pub waves_count: f32,
    pub reserved: [c_int; 4],
}

/// `cublasStatus_t` values.
pub mod status {
    pub const SUCCESS: u32 = 0;
    pub const NOT_INITIALIZED: u32 = 1;
    pub const ALLOC_FAILED: u32 = 3;
    pub const INVALID_VALUE: u32 = 7;
    pub const ARCH_MISMATCH: u32 = 8;
    pub const MAPPING_ERROR: u32 = 11;
    pub const EXECUTION_FAILED: u32 = 13;
    pub const INTERNAL_ERROR: u32 = 14;
    pub const NOT_SUPPORTED: u32 = 15;
}

/// `cublasOperation_t` values.
pub mod op {
    pub const N: u32 = 0;
    pub const T: u32 = 1;
    pub const C: u32 = 2;
}

/// `cublasFillMode_t`, `cublasDiagType_t` and `cublasSideMode_t` values, and `CUBLAS_GEMM_DEFAULT` (-1).
pub mod blas {
    pub const FILL_LOWER: u32 = 0;
    pub const FILL_UPPER: u32 = 1;
    pub const FILL_FULL: u32 = 2;
    pub const DIAG_NON_UNIT: u32 = 0;
    pub const DIAG_UNIT: u32 = 1;
    pub const SIDE_LEFT: u32 = 0;
    pub const SIDE_RIGHT: u32 = 1;
    pub const GEMM_DEFAULT: u32 = -1i32 as u32;
}

/// `cublasComputeType_t` values.
pub mod compute {
    pub const C16F: u32 = 64;
    pub const C16F_PEDANTIC: u32 = 65;
    pub const C32F: u32 = 68;
    pub const C32F_PEDANTIC: u32 = 69;
    pub const C64F: u32 = 70;
    pub const C64F_PEDANTIC: u32 = 71;
    pub const C32I: u32 = 72;
    pub const C32I_PEDANTIC: u32 = 73;
    pub const C32F_FAST_16F: u32 = 74;
    pub const C32F_FAST_16BF: u32 = 75;
    pub const C32F_FAST_TF32: u32 = 77;
}

/// `cublasLtMatmulDescAttributes_t` values.
pub mod desc {
    pub const POINTER_MODE: u32 = 2;
    pub const TRANSA: u32 = 3;
    pub const TRANSB: u32 = 4;
    pub const EPILOGUE: u32 = 7;
    pub const BIAS_POINTER: u32 = 8;
    pub const EPILOGUE_AUX_POINTER: u32 = 11;
    pub const EPILOGUE_AUX_LD: u32 = 12;
    pub const EPILOGUE_AUX_BATCH_STRIDE: u32 = 13;
    pub const A_SCALE_POINTER: u32 = 17;
    pub const B_SCALE_POINTER: u32 = 18;
    pub const C_SCALE_POINTER: u32 = 19;
    pub const D_SCALE_POINTER: u32 = 20;
    pub const AMAX_D_POINTER: u32 = 21;
    pub const EPILOGUE_AUX_DATA_TYPE: u32 = 22;
    pub const EPILOGUE_AUX_SCALE_POINTER: u32 = 23;
    pub const BIAS_DATA_TYPE: u32 = 26;
    pub const A_SCALE_MODE: u32 = 31;
    pub const B_SCALE_MODE: u32 = 32;
}

/// `cublasLtMatrixLayoutAttribute_t` values.
pub mod layout {
    pub const TYPE: u32 = 0;
    pub const ORDER: u32 = 1;
    pub const ROWS: u32 = 2;
    pub const COLS: u32 = 3;
    pub const LD: u32 = 4;
    pub const BATCH_COUNT: u32 = 5;
    pub const STRIDED_BATCH_OFFSET: u32 = 6;
}

macro_rules! lt {
    ($($name:ident($($t:ty),* $(,)?) $(-> $r:ty)?;)*) => {
        /// The resolved cuBLASLt entry points.
        pub struct Lt {
            $(pub $name: unsafe extern "C" fn($($t),*) -> lt!(@ret $($r)?),)*
            _lib: libloading::Library,
        }

        impl Lt {
            fn load() -> Result<Self, String> {
                let lib = open("ZLOCM_CUBLASLT", "libcublasLt")?;
                Ok(Self {
                    $($name: *unsafe { lib.get(concat!(stringify!($name), "\0").as_bytes()) }
                        .map_err(|e| format!("{}: {e}", stringify!($name)))?,)*
                    _lib: lib,
                })
            }
        }
    };
    (@ret) => { Status };
    (@ret $r:ty) => { $r };
}

lt! {
    cublasLtCreate(*mut Handle);
    cublasLtDestroy(Handle);
    cublasLtMatrixLayoutCreate(*mut MatrixLayout, u32, u64, u64, i64);
    cublasLtMatrixLayoutDestroy(MatrixLayout);
    cublasLtMatrixLayoutSetAttribute(MatrixLayout, u32, *const c_void, usize);
    cublasLtMatrixLayoutGetAttribute(MatrixLayout, u32, *mut c_void, usize, *mut usize);
    cublasLtMatmulDescCreate(*mut MatmulDesc, u32, u32);
    cublasLtMatmulDescDestroy(MatmulDesc);
    cublasLtMatmulDescSetAttribute(MatmulDesc, u32, *const c_void, usize);
    cublasLtMatmulDescGetAttribute(MatmulDesc, u32, *mut c_void, usize, *mut usize);
    cublasLtMatmulPreferenceCreate(*mut Preference);
    cublasLtMatmulPreferenceDestroy(Preference);
    cublasLtMatmulPreferenceSetAttribute(Preference, u32, *const c_void, usize);
    cublasLtMatmulPreferenceGetAttribute(Preference, u32, *mut c_void, usize, *mut usize);
    cublasLtMatmulAlgoGetHeuristic(Handle, MatmulDesc, MatrixLayout, MatrixLayout, MatrixLayout, MatrixLayout,
        Preference, c_int, *mut HeuristicResult, *mut c_int);
    cublasLtMatmul(Handle, MatmulDesc, *const c_void, *const c_void, MatrixLayout, *const c_void, MatrixLayout,
        *const c_void, *const c_void, MatrixLayout, *mut c_void, MatrixLayout, *const Algo, *mut c_void, usize,
        *mut c_void);
    cublasLtMatmulAlgoCheck(Handle, MatmulDesc, MatrixLayout, MatrixLayout, MatrixLayout, MatrixLayout, *const Algo,
        *mut HeuristicResult);
    cublasLtMatrixTransformDescCreate(*mut TransformDesc, u32);
    cublasLtMatrixTransformDescDestroy(TransformDesc);
    cublasLtMatrixTransformDescSetAttribute(TransformDesc, u32, *const c_void, usize);
    cublasLtMatrixTransformDescGetAttribute(TransformDesc, u32, *mut c_void, usize, *mut usize);
    cublasLtMatrixTransform(Handle, TransformDesc, *const c_void, *const c_void, MatrixLayout, *const c_void,
        *const c_void, MatrixLayout, *mut c_void, MatrixLayout, *mut c_void);
}

/// An NVIDIA library (`name` without `.so`): the path in the environment variable `var` (`tools/run.sh` mounts the
/// host's library there), else CUDA 13's then 12's, each by name from the loader's path, then from the CUDA toolkit.
/// libcublas finds its libcublasLt beside itself.
pub fn open(var: &str, name: &str) -> Result<libloading::Library, String> {
    let named = std::env::var(var).ok().filter(|p| !p.is_empty());
    let places =
        ["13", "12"].iter().flat_map(|v| [format!("{name}.so.{v}"), format!("/usr/local/cuda/lib64/{name}.so.{v}")]);
    let mut errors = Vec::new();
    for path in named.into_iter().chain(places) {
        // SAFETY: loading NVIDIA's library runs its initializers, which is what using it means.
        match unsafe { libloading::Library::new(&path) } {
            Ok(lib) => return Ok(lib),
            Err(e) => errors.push(e.to_string()),
        }
    }
    Err(format!("{name} not found ({})", errors.join("; ")))
}

/// cuBLASLt, loaded once; `Err` says why it could not be.
pub fn lt() -> Result<&'static Lt, &'static str> {
    static LT: OnceLock<Result<Lt, String>> = OnceLock::new();
    LT.get_or_init(Lt::load).as_ref().map_err(String::as_str)
}
