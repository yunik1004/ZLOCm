//! Drop-in `librocblas.so.5` over NVIDIA's cuBLAS, from a crate that zlocm-so links,
//! exporting exactly `exports-rocblas.txt`. Every exported C function has its rocBLAS signature
//! (`math_entry_points!`, from the rocBLAS header's declarations) and calls its implementation in `imp`:
//! - `handle`, `memory`, `aux`: handles (stream, pointer, atomics and math modes, events), their device memory
//!   (which rocSOLVER borrows through `rocblas_device_malloc_*`), vectors and matrices to and from the device,
//!   versions and statuses;
//! - `blas` (with the generated `forward.rs`): the BLAS functions cuBLAS has, forwarded, and the batched and `_64`
//!   ones it lacks, a call per batch;
//! - `gemm`: gemm_ex and its batched forms, and their solutions (cuBLAS's algorithms);
//! - `level1`, `own`: the `_ex` level-1 functions, haxpy, hdot and bfdot, gemmt, cspr, zspr, geam_ex and syrk_ex,
//!   on cuBLAS and zlocm's kernels (`kernels/rocblas.cu`);
//! - `trsm`: trsm, trsm_ex and trtri, rocBLAS's algorithms over its kernels (`kernels/trsm.cu`);
//! - `check`, `log`: rocBLAS's pointer and numerics checks, and its logging layers (`ROCBLAS_LAYER`);
//! - `internal`, `generic`: rocBLAS's internal C++ templates (`rocblas_internal_*`, which rocSOLVER calls; defined
//!   with rocBLAS's names and signatures in `csrc/internal.cpp`) over operations of strided or pointer-array
//!   operands in one launch (`kernels/blas.cu`), and its log stream `rocblas_internal_ostream`
//!   (`csrc/rocblas_ostream.cpp`).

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

mod argcheck;
pub mod aux;
pub mod blas;
mod check;
mod convert;
mod cublas;
mod entry;
pub mod epilogue;
pub mod gemm;
pub mod generic;
pub mod handle;
pub mod internal;
mod kernels;
pub mod level1;
mod log;
pub mod memory;
pub mod own;
mod query;
pub mod real;
pub mod strided;
pub mod trsm;

/// The implementation of every entry point, by its exported name.
pub mod imp {
    pub use crate::aux::*;
    pub use crate::blas::*;
    pub use crate::gemm::*;
    pub use crate::level1::*;
    pub use crate::memory::*;
    pub use crate::own::*;
    pub use crate::trsm::*;
}

use zlocm_rocblas_sys::*;

zlocm_hip_macros::math_entry_points!(
    "zlocm-rocblas-sys/src/rocblas.rs",
    "zlocm-rocblas/exports-rocblas.txt",
    ["rocblas_abort", "rocblas_device_malloc_alloc", "rocblas_set_optimal_device_memory_size_impl", "rocblas_shutdown"]
);
