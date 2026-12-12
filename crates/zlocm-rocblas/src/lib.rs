//! Drop-in `librocblas.so.5` over NVIDIA's cuBLAS, from a static library that `tools/build-math.sh` links,
//! exporting exactly `exports-rocblas.txt`. Every exported C function has its rocBLAS signature
//! (`math_entry_points!`, from the rocBLAS header's declarations) and calls its implementation in `imp`:
//! - `handle`, `memory`, `aux`: handles (stream, pointer, atomics and math modes, events), their device memory
//!   (which rocSOLVER borrows through `rocblas_device_malloc_*`), vectors and matrices to and from the device,
//!   versions and statuses;
//! - `blas` (with the generated `forward.rs`): the BLAS functions cuBLAS has, forwarded, and the batched and `_64`
//!   ones it lacks, a call per batch;
//! - `gemm`: gemm_ex and its batched forms, and their solutions (cuBLAS's algorithms);
//! - `level1`, `own`: the `_ex` level-1 functions, haxpy, hdot and bfdot, gemmt, trtri, cspr, zspr, geam_ex,
//!   syrk_ex and trsm_ex, on cuBLAS and zlocm's kernels (`kernels/rocblas.cu`);
//! - `check`, `log`: rocBLAS's pointer and numerics checks, and its logging layers (`ROCBLAS_LAYER`).

// rocBLAS's names: its enumerators and its parameters (`transA`).
#![allow(non_upper_case_globals, non_snake_case)]

/// The `Ok` value of a `Result<T, status>`, or returns the `Err` status from the enclosing function.
macro_rules! or_return {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(s) => return s,
        }
    };
}

pub mod aux;
pub mod blas;
mod check;
mod convert;
mod cublas;
mod entry;
pub mod gemm;
pub mod handle;
mod kernels;
pub mod level1;
mod log;
pub mod memory;
pub mod own;

/// The implementation of every entry point, by its exported name.
pub mod imp {
    pub use crate::aux::*;
    pub use crate::blas::*;
    pub use crate::gemm::*;
    pub use crate::level1::*;
    pub use crate::memory::*;
    pub use crate::own::*;
}

use zlocm_rocblas_sys::*;

zlocm_hip_macros::math_entry_points!(
    "zlocm-rocblas-sys/src/rocblas.rs",
    "zlocm-rocblas/exports-rocblas.txt",
    ["rocblas_abort", "rocblas_device_malloc_alloc", "rocblas_set_optimal_device_memory_size_impl", "rocblas_shutdown"]
);
