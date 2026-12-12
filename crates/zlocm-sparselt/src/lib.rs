//! Drop-in `libhipsparselt.so.0` over NVIDIA's cuSPARSELt. Every C function the real library exports is defined here
//! with its exact signature (from the hipSPARSELt header, `sparse_entry_points!`), calling `hipsparselt`.
//!
//! hipSPARSELt's opaque structures (11024 bytes) hold cuSPARSELt's (512 bytes) at their start, as hipSPARSELt's own
//! NVIDIA backend keeps them, so most functions convert their enums and call cuSPARSELt. hipSPARSELt's matrix
//! descriptors also record their layout after that, and its matmul descriptors and plans the activation: cuSPARSELt
//! has ReLU and GELU, and zlocm applies the others hipSPARSELt has (abs, leaky ReLU, sigmoid, tanh) to D after
//! cuSPARSELt computed it (`kernels/sparselt.cu`).

mod entry;
pub mod hipsparselt;

use zlocm_sparse_sys::*;

zlocm_hip_macros::sparse_entry_points!(
    hipsparselt,
    "zlocm-sparse-sys/src/sparse.rs",
    "zlocm-sparselt/exports-hipsparselt.txt",
    [
        hipsparseLtDenseDescriptorInit,
        hipsparseLtDestroy,
        hipsparseLtGetArchName,
        hipsparseLtGetGitRevision,
        hipsparseLtGetProperty,
        hipsparseLtGetVersion,
        hipsparseLtInit,
        hipsparseLtInitialize,
        hipsparseLtMatDescGetAttribute,
        hipsparseLtMatDescSetAttribute,
        hipsparseLtMatDescriptorDestroy,
        hipsparseLtMatmul,
        hipsparseLtMatmulAlgGetAttribute,
        hipsparseLtMatmulAlgSelectionInit,
        hipsparseLtMatmulAlgSetAttribute,
        hipsparseLtMatmulDescGetAttribute,
        hipsparseLtMatmulDescSetAttribute,
        hipsparseLtMatmulDescriptorInit,
        hipsparseLtMatmulGetWorkspace,
        hipsparseLtMatmulPlanDestroy,
        hipsparseLtMatmulPlanInit,
        hipsparseLtMatmulSearch,
        hipsparseLtSpMMACompress,
        hipsparseLtSpMMACompress2,
        hipsparseLtSpMMACompressedSize,
        hipsparseLtSpMMACompressedSize2,
        hipsparseLtSpMMAPrune,
        hipsparseLtSpMMAPrune2,
        hipsparseLtSpMMAPruneCheck,
        hipsparseLtSpMMAPruneCheck2,
        hipsparseLtStructuredDescriptorInit,
    ],
    ["hipsparselt_abort"]
);

/// `hipsparselt_abort`, which hipSPARSELt's own code calls on an unrecoverable error and exports undeclared: flushes
/// C's output streams and aborts the process.
#[unsafe(no_mangle)]
pub extern "C" fn hipsparselt_abort() {
    unsafe extern "C" {
        fn fflush(stream: *mut std::ffi::c_void) -> std::ffi::c_int;
    }
    // SAFETY: a null stream flushes every output stream.
    unsafe { fflush(std::ptr::null_mut()) };
    std::process::abort();
}
