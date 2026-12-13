//! What every hipSPARSE function shares, as ROCm 7.2.4's hipSPARSE has it in
//! `projects/hipsparse/library/src/amd_detail/utility.h`: its enums as rocSPARSE's, rocSPARSE's and HIP's statuses
//! as hipSPARSE's, and the HIP runtime calls it makes (on the CUDA driver, as zlocm's HIP runs them).
//!
//! An enum value hipSPARSE has no case for makes ROCm's conversion throw a C++ exception out of the C function; here
//! it panics, which the entry point reports as `HIPSPARSE_STATUS_INTERNAL_ERROR`.

use crate::rocsparse::*;
use std::ffi::c_void;
use zlocm_cuda::{CUdeviceptr, CUresult, CUstream, driver};
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

/// A hipSPARSE status.
pub type Status = hipsparseStatus_t::Type;

/// `RETURN_IF_ROCSPARSE_ERROR`: evaluates a rocSPARSE call (in an `unsafe` block) and returns its status from the
/// enclosing function unless it succeeded.
macro_rules! roc {
    ($e:expr) => {
        #[allow(unused_unsafe)]
        let status = unsafe { $e };
        match $crate::util::st(status) {
            zlocm_sparse_sys::hipsparseStatus_t::HIPSPARSE_STATUS_SUCCESS => {}
            s => return s,
        }
    };
}

/// `RETURN_IF_HIP_ERROR` / `RETURN_IF_HIPSPARSE_ERROR`: the `Ok` value of a `Result<T, Status>`, or returns the
/// status from the enclosing function.
macro_rules! or_ret {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(s) => return s,
        }
    };
}

/// `RETURN_IF_HIP_ERROR` of a HIP call returning `Result<(), Status>`.
macro_rules! hip {
    ($e:expr) => {
        if let Err(s) = $e {
            return s;
        }
    };
}

/// `RETURN_IF_HIPSPARSE_ERROR` of a hipSPARSE status.
macro_rules! hs {
    ($e:expr) => {
        #[allow(unused_unsafe)]
        let status = unsafe { $e };
        match status {
            zlocm_sparse_sys::hipsparseStatus_t::HIPSPARSE_STATUS_SUCCESS => {}
            s => return s,
        }
    };
}

/// `rocSPARSEStatusToHIPStatus`.
pub fn st(status: rocsparse_status) -> Status {
    use rocsparse_status_::*;
    match status {
        rocsparse_status_success | rocsparse_status_continue => HIPSPARSE_STATUS_SUCCESS,
        rocsparse_status_invalid_handle
        | rocsparse_status_invalid_pointer
        | rocsparse_status_invalid_size
        | rocsparse_status_invalid_value => HIPSPARSE_STATUS_INVALID_VALUE,
        rocsparse_status_not_implemented => HIPSPARSE_STATUS_NOT_SUPPORTED,
        rocsparse_status_memory_error => HIPSPARSE_STATUS_ALLOC_FAILED,
        rocsparse_status_internal_error
        | rocsparse_status_type_mismatch
        | rocsparse_status_requires_sorted_storage
        | rocsparse_status_thrown_exception => HIPSPARSE_STATUS_INTERNAL_ERROR,
        rocsparse_status_arch_mismatch => HIPSPARSE_STATUS_ARCH_MISMATCH,
        rocsparse_status_zero_pivot => HIPSPARSE_STATUS_ZERO_PIVOT,
        rocsparse_status_not_initialized => HIPSPARSE_STATUS_NOT_INITIALIZED,
        _ => panic!("Non existent rocsparse_status"),
    }
}

/// `hipSPARSEStatusToRocSPARSEStatus`.
pub fn roc_status(status: Status) -> rocsparse_status {
    use rocsparse_status_::*;
    match status {
        HIPSPARSE_STATUS_SUCCESS => rocsparse_status_success,
        HIPSPARSE_STATUS_NOT_INITIALIZED => rocsparse_status_not_initialized,
        HIPSPARSE_STATUS_ALLOC_FAILED => rocsparse_status_memory_error,
        HIPSPARSE_STATUS_INVALID_VALUE => rocsparse_status_invalid_value,
        HIPSPARSE_STATUS_ARCH_MISMATCH => rocsparse_status_arch_mismatch,
        HIPSPARSE_STATUS_MAPPING_ERROR
        | HIPSPARSE_STATUS_EXECUTION_FAILED
        | HIPSPARSE_STATUS_INTERNAL_ERROR
        | HIPSPARSE_STATUS_MATRIX_TYPE_NOT_SUPPORTED
        | HIPSPARSE_STATUS_INSUFFICIENT_RESOURCES => rocsparse_status_internal_error,
        HIPSPARSE_STATUS_ZERO_PIVOT => rocsparse_status_zero_pivot,
        HIPSPARSE_STATUS_NOT_SUPPORTED => rocsparse_status_not_implemented,
        _ => panic!("Non existent hipsparseStatus_t"),
    }
}

/// `hipErrorToHIPSPARSEStatus`, for the CUDA results zlocm's HIP passes through as HIP's errors.
pub fn hip_status(e: CUresult) -> Status {
    match e {
        0 => HIPSPARSE_STATUS_SUCCESS,
        // hipErrorMemoryAllocation, hipErrorLaunchOutOfResources.
        2 | 701 => HIPSPARSE_STATUS_ALLOC_FAILED,
        // hipErrorInvalidValue, hipErrorInvalidDevicePointer.
        1 | 17 => HIPSPARSE_STATUS_INVALID_VALUE,
        // hipErrorInvalidDevice, hipErrorInvalidResourceHandle.
        101 | 400 => HIPSPARSE_STATUS_NOT_INITIALIZED,
        _ => HIPSPARSE_STATUS_INTERNAL_ERROR,
    }
}

/// One hipSPARSE-to-rocSPARSE enum conversion (and its inverse where hipSPARSE has one).
macro_rules! conv {
    ($f:ident: $hm:ident => $rm:ident { $($h:ident => $r:ident),* $(,)? } $msg:literal) => {
        #[allow(dead_code)]
        pub fn $f(v: $hm::Type) -> $rm::Type {
            #[allow(unreachable_patterns)]
            match v {
                $($hm::$h => $rm::$r,)*
                _ => panic!($msg),
            }
        }
    };
    ($f:ident, $g:ident: $hm:ident <=> $rm:ident { $($h:ident => $r:ident),* $(,)? } $msg:literal $rmsg:literal) => {
        conv!($f: $hm => $rm { $($h => $r),* } $msg);
        #[allow(dead_code)] // the inverse utility.h has, which not every direction uses
        pub fn $g(v: $rm::Type) -> $hm::Type {
            match v {
                $($rm::$r => $hm::$h,)*
                _ => panic!($rmsg),
            }
        }
    };
}

conv!(ptr_mode, ptr_mode_hip: hipsparsePointerMode_t <=> rocsparse_pointer_mode_ {
    HIPSPARSE_POINTER_MODE_HOST => rocsparse_pointer_mode_host,
    HIPSPARSE_POINTER_MODE_DEVICE => rocsparse_pointer_mode_device,
} "Non existent hipsparsePointerMode_t" "Non existent rocsparse_pointer_mode");
conv!(action: hipsparseAction_t => rocsparse_action_ {
    HIPSPARSE_ACTION_SYMBOLIC => rocsparse_action_symbolic,
    HIPSPARSE_ACTION_NUMERIC => rocsparse_action_numeric,
} "Non existent hipsparseAction_t");
conv!(mat_type, mat_type_hip: hipsparseMatrixType_t <=> rocsparse_matrix_type_ {
    HIPSPARSE_MATRIX_TYPE_GENERAL => rocsparse_matrix_type_general,
    HIPSPARSE_MATRIX_TYPE_SYMMETRIC => rocsparse_matrix_type_symmetric,
    HIPSPARSE_MATRIX_TYPE_HERMITIAN => rocsparse_matrix_type_hermitian,
    HIPSPARSE_MATRIX_TYPE_TRIANGULAR => rocsparse_matrix_type_triangular,
} "Non existent hipsparseMatrixType_t" "Non existent rocsparse_matrix_type");
conv!(fill, fill_hip: hipsparseFillMode_t <=> rocsparse_fill_mode_ {
    HIPSPARSE_FILL_MODE_LOWER => rocsparse_fill_mode_lower,
    HIPSPARSE_FILL_MODE_UPPER => rocsparse_fill_mode_upper,
} "Non existent hipsparseFillMode_t" "Non existent rocsparse_fill_mode");
conv!(diag, diag_hip: hipsparseDiagType_t <=> rocsparse_diag_type_ {
    HIPSPARSE_DIAG_TYPE_UNIT => rocsparse_diag_type_unit,
    HIPSPARSE_DIAG_TYPE_NON_UNIT => rocsparse_diag_type_non_unit,
} "Non existent hipsparseDiagType_t" "Non existent rocsparse_diag_type");
conv!(base, base_hip: hipsparseIndexBase_t <=> rocsparse_index_base_ {
    HIPSPARSE_INDEX_BASE_ZERO => rocsparse_index_base_zero,
    HIPSPARSE_INDEX_BASE_ONE => rocsparse_index_base_one,
} "Non existent hipsparseIndexBase_t" "Non existent rocsparse_index_base");
conv!(op, op_hip: hipsparseOperation_t <=> rocsparse_operation_ {
    HIPSPARSE_OPERATION_NON_TRANSPOSE => rocsparse_operation_none,
    HIPSPARSE_OPERATION_TRANSPOSE => rocsparse_operation_transpose,
    HIPSPARSE_OPERATION_CONJUGATE_TRANSPOSE => rocsparse_operation_conjugate_transpose,
} "Non existent hipsparseOperation_t" "Non existent rocsparse_operation");
conv!(hyb_part, hyb_part_hip: hipsparseHybPartition_t <=> rocsparse_hyb_partition_ {
    HIPSPARSE_HYB_PARTITION_AUTO => rocsparse_hyb_partition_auto,
    HIPSPARSE_HYB_PARTITION_USER => rocsparse_hyb_partition_user,
    HIPSPARSE_HYB_PARTITION_MAX => rocsparse_hyb_partition_max,
} "Non existent hipsparseHybPartition_t" "Non existent rocsparse_hyb_partition");
conv!(dir, dir_hip: hipsparseDirection_t <=> rocsparse_direction_ {
    HIPSPARSE_DIRECTION_ROW => rocsparse_direction_row,
    HIPSPARSE_DIRECTION_COLUMN => rocsparse_direction_column,
} "Non existent hipsparseDirection_t" "Non existent rocsparse_direction");
conv!(order, order_hip: hipsparseOrder_t <=> rocsparse_order_ {
    HIPSPARSE_ORDER_ROW => rocsparse_order_row,
    HIPSPARSE_ORDER_COL => rocsparse_order_column,
} "Non existent hipsparseOrder_t" "Non existent rocsparse_order");
conv!(itype, itype_hip: hipsparseIndexType_t <=> rocsparse_indextype_ {
    HIPSPARSE_INDEX_32I => rocsparse_indextype_i32,
    HIPSPARSE_INDEX_64I => rocsparse_indextype_i64,
} "Non existent hipsparseIndexType_t" "Non existent rocsparse_indextype");
conv!(dtype, dtype_hip: hipDataType <=> rocsparse_datatype_ {
    HIP_R_8I => rocsparse_datatype_i8_r,
    HIP_R_32I => rocsparse_datatype_i32_r,
    HIP_R_16F => rocsparse_datatype_f16_r,
    HIP_R_16BF => rocsparse_datatype_bf16_r,
    HIP_R_32F => rocsparse_datatype_f32_r,
    HIP_R_64F => rocsparse_datatype_f64_r,
    HIP_C_32F => rocsparse_datatype_f32_c,
    HIP_C_64F => rocsparse_datatype_f64_c,
} "Non existent hipDataType" "Non existent rocsparse_datatype");
conv!(spmv_alg: hipsparseSpMVAlg_t => rocsparse_spmv_alg_ {
    HIPSPARSE_SPMV_ALG_DEFAULT => rocsparse_spmv_alg_default,
    HIPSPARSE_SPMV_COO_ALG1 => rocsparse_spmv_alg_coo,
    HIPSPARSE_SPMV_COO_ALG2 => rocsparse_spmv_alg_coo,
    HIPSPARSE_SPMV_CSR_ALG1 => rocsparse_spmv_alg_csr_adaptive,
    // rocsparse_spmv_alg_csr_stream, rocSPARSE's older name of the row-split algorithm.
    HIPSPARSE_SPMV_CSR_ALG2 => rocsparse_spmv_alg_csr_rowsplit,
} "Non existent hipsparseSpMVAlg_t");
conv!(spmm_alg: hipsparseSpMMAlg_t => rocsparse_spmm_alg_ {
    HIPSPARSE_SPMM_ALG_DEFAULT => rocsparse_spmm_alg_default,
    HIPSPARSE_SPMM_COO_ALG1 => rocsparse_spmm_alg_coo_atomic,
    HIPSPARSE_SPMM_COO_ALG2 => rocsparse_spmm_alg_coo_segmented,
    HIPSPARSE_SPMM_COO_ALG3 => rocsparse_spmm_alg_coo_segmented_atomic,
    HIPSPARSE_SPMM_COO_ALG4 => rocsparse_spmm_alg_coo_segmented_atomic,
    HIPSPARSE_SPMM_CSR_ALG1 => rocsparse_spmm_alg_csr_row_split,
    HIPSPARSE_SPMM_CSR_ALG2 => rocsparse_spmm_alg_csr,
    HIPSPARSE_SPMM_CSR_ALG3 => rocsparse_spmm_alg_csr,
    HIPSPARSE_SPMM_BLOCKED_ELL_ALG1 => rocsparse_spmm_alg_bell,
} "Non existent hipsparseSpMMAlg_t");
conv!(sp2dn_alg: hipsparseSparseToDenseAlg_t => rocsparse_sparse_to_dense_alg_ {
    HIPSPARSE_SPARSETODENSE_ALG_DEFAULT => rocsparse_sparse_to_dense_alg_default,
} "Non existent hipsparseSparseToDenseAlg_t");
conv!(dn2sp_alg: hipsparseDenseToSparseAlg_t => rocsparse_dense_to_sparse_alg_ {
    HIPSPARSE_DENSETOSPARSE_ALG_DEFAULT => rocsparse_dense_to_sparse_alg_default,
} "Non existent hipsparseDenseToSparseAlg_t");
conv!(spgemm_alg: hipsparseSpGEMMAlg_t => rocsparse_spgemm_alg_ {
    HIPSPARSE_SPGEMM_DEFAULT => rocsparse_spgemm_alg_default,
    HIPSPARSE_SPGEMM_CSR_ALG_NONDETERMINISTIC => rocsparse_spgemm_alg_default,
    HIPSPARSE_SPGEMM_CSR_ALG_DETERMINISTIC => rocsparse_spgemm_alg_default,
    HIPSPARSE_SPGEMM_ALG1 => rocsparse_spgemm_alg_default,
    HIPSPARSE_SPGEMM_ALG2 => rocsparse_spgemm_alg_default,
    HIPSPARSE_SPGEMM_ALG3 => rocsparse_spgemm_alg_default,
} "Non existent hipSpGEMMAlg_t");
conv!(sddmm_alg: hipsparseSDDMMAlg_t => rocsparse_sddmm_alg_ {
    HIPSPARSE_SDDMM_ALG_DEFAULT => rocsparse_sddmm_alg_default,
} "Non existent hipSDDMMAlg_t");
conv!(spsv_alg: hipsparseSpSVAlg_t => rocsparse_spsv_alg_ {
    HIPSPARSE_SPSV_ALG_DEFAULT => rocsparse_spsv_alg_default,
} "Non existent hipsparseSpSVAlg_t");
conv!(spsm_alg: hipsparseSpSMAlg_t => rocsparse_spsm_alg_ {
    HIPSPARSE_SPSM_ALG_DEFAULT => rocsparse_spsm_alg_default,
} "Non existent hipsparseSpSMAlg_t");
pub fn format_hip(value: rocsparse_format) -> hipsparseFormat_t::Type {
    use hipsparseFormat_t::*;
    use rocsparse_format_::*;
    match value {
        rocsparse_format_csr => HIPSPARSE_FORMAT_CSR,
        rocsparse_format_csc => HIPSPARSE_FORMAT_CSC,
        rocsparse_format_coo => HIPSPARSE_FORMAT_COO,
        rocsparse_format_coo_aos => HIPSPARSE_FORMAT_COO_AOS,
        rocsparse_format_bell => HIPSPARSE_FORMAT_BLOCKED_ELL,
        rocsparse_format_sell => 6, // HIPSPARSE_FORMAT_SLICED_ELL in ROCm 7.14.
        rocsparse_format_bsr => 7,  // HIPSPARSE_FORMAT_BSR in ROCm 7.14.
        _ => panic!("Non existent rocsparse_format"),
    }
}

/// A null pointer of whichever pointer type the argument takes (`nullptr`).
pub fn nul<T: Null>() -> T {
    T::null()
}

/// Raw pointer types, for [`nul`].
pub trait Null {
    fn null() -> Self;
}

impl<T> Null for *const T {
    fn null() -> Self {
        std::ptr::null()
    }
}

impl<T> Null for *mut T {
    fn null() -> Self {
        std::ptr::null_mut()
    }
}

/// The non-null placeholder `(void*)0x4` hipSPARSE passes for arrays a rocSPARSE buffer-size query does not read.
pub const DUMMY: *const u8 = std::ptr::without_provenance(4);

/// `hipsparseGetStream`: the handle's stream.
pub fn get_stream(handle: hipsparseHandle_t) -> Result<CUstream, Status> {
    let mut stream = std::ptr::null_mut();
    // SAFETY: rocSPARSE checks the handle and writes the stream.
    match st(unsafe { rocsparse_get_stream(handle.cast(), &mut stream) }) {
        HIPSPARSE_STATUS_SUCCESS => Ok(stream.cast()),
        s => Err(s),
    }
}

/// `hipsparseGetPointerMode` as rocSPARSE's mode.
pub fn pointer_mode(handle: hipsparseHandle_t) -> Result<rocsparse_pointer_mode, Status> {
    let mut mode = 0;
    // SAFETY: rocSPARSE checks the handle and writes the mode.
    match st(unsafe { rocsparse_get_pointer_mode(handle.cast(), &mut mode) }) {
        HIPSPARSE_STATUS_SUCCESS => Ok(mode),
        s => Err(s),
    }
}

fn cu(
    r: Result<&'static zlocm_cuda::Driver, &'static str>,
    f: impl FnOnce(&zlocm_cuda::Driver) -> CUresult,
) -> Result<(), Status> {
    let d = r.map_err(|_| HIPSPARSE_STATUS_INTERNAL_ERROR)?;
    match f(d) {
        0 => Ok(()),
        e => Err(hip_status(e)),
    }
}

/// `hipStreamSynchronize`.
pub fn sync(stream: CUstream) -> Result<(), Status> {
    // SAFETY: the handle's stream.
    cu(driver(), |d| unsafe { (d.cuStreamSynchronize)(stream) })
}

/// `hipMalloc`: `bytes` of device memory (null for none, as HIP gives).
pub fn malloc(bytes: usize) -> Result<*mut c_void, Status> {
    if bytes == 0 {
        return Ok(std::ptr::null_mut());
    }
    let mut p: CUdeviceptr = 0;
    // SAFETY: writes the allocation.
    cu(driver(), |d| unsafe { (d.cuMemAlloc_v2)(&mut p, bytes) })?;
    Ok(p as *mut c_void)
}

/// `hipFree` (nothing for null).
pub fn free(p: *mut c_void) -> Result<(), Status> {
    if p.is_null() {
        return Ok(());
    }
    // SAFETY: an allocation of `malloc` or the caller's, as hipFree takes it.
    cu(driver(), |d| unsafe { (d.cuMemFree_v2)(p as CUdeviceptr) })
}

/// `hipMallocAsync` on `stream` (null for none).
pub fn malloc_async(bytes: usize, stream: CUstream) -> Result<*mut c_void, Status> {
    if bytes == 0 {
        return Ok(std::ptr::null_mut());
    }
    let mut p: CUdeviceptr = 0;
    // SAFETY: writes the allocation.
    cu(driver(), |d| unsafe { (d.cuMemAllocAsync)(&mut p, bytes, stream) })?;
    Ok(p as *mut c_void)
}

/// `hipFreeAsync` on `stream` (nothing for null).
pub fn free_async(p: *mut c_void, stream: CUstream) -> Result<(), Status> {
    if p.is_null() {
        return Ok(());
    }
    // SAFETY: an allocation of `malloc_async`.
    cu(driver(), |d| unsafe { (d.cuMemFreeAsync)(p as CUdeviceptr, stream) })
}

/// `hipMemcpyAsync` of `bytes` between any two addresses (unified addressing tells the directions).
///
/// # Safety
/// `dst` and `src` hold `bytes`.
pub unsafe fn memcpy_async(dst: *mut c_void, src: *const c_void, bytes: usize, stream: CUstream) -> Result<(), Status> {
    if bytes == 0 {
        return Ok(());
    }
    // SAFETY: the caller's contract.
    cu(driver(), |d| unsafe { (d.cuMemcpyAsync)(dst as CUdeviceptr, src as CUdeviceptr, bytes, stream) })
}

/// `hipMemcpy` of `bytes`, synchronous.
///
/// # Safety
/// `dst` and `src` hold `bytes`.
pub unsafe fn memcpy(dst: *mut c_void, src: *const c_void, bytes: usize) -> Result<(), Status> {
    if bytes == 0 {
        return Ok(());
    }
    // SAFETY: the caller's contract.
    cu(driver(), |d| unsafe { (d.cuMemcpy)(dst as CUdeviceptr, src as CUdeviceptr, bytes) })
}

/// `((bytes - 1) / 256 + 1) * 256` in `size_t` arithmetic, as hipSPARSE rounds its buffer parts (0 for 0 bytes).
pub fn align256(bytes: usize) -> usize {
    (bytes.wrapping_sub(1) / 256 + 1).wrapping_mul(256)
}
