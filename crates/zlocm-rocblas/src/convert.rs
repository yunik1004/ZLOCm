//! rocBLAS's enumerations as cuBLAS's: each function gives the cuBLAS value of a rocBLAS one, `None` for a value
//! rocBLAS does not define (the entry point returns `rocblas_status_invalid_value`) or cuBLAS lacks.

use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::*;

/// An argument both libraries take alike.
pub fn same<T>(x: T) -> Option<T> {
    Some(x)
}

/// `cublasOperation_t`.
pub fn operation(op: rocblas_operation) -> Option<u32> {
    match op {
        rocblas_operation_::rocblas_operation_none => Some(0),
        rocblas_operation_::rocblas_operation_transpose => Some(1),
        rocblas_operation_::rocblas_operation_conjugate_transpose => Some(2),
        _ => None,
    }
}

/// `cublasFillMode_t`.
pub fn fill(uplo: rocblas_fill) -> Option<u32> {
    match uplo {
        rocblas_fill_::rocblas_fill_lower => Some(0),
        rocblas_fill_::rocblas_fill_upper => Some(1),
        rocblas_fill_::rocblas_fill_full => Some(2),
        _ => None,
    }
}

/// `cublasDiagType_t`.
pub fn diagonal(diag: rocblas_diagonal) -> Option<u32> {
    match diag {
        rocblas_diagonal_::rocblas_diagonal_non_unit => Some(0),
        rocblas_diagonal_::rocblas_diagonal_unit => Some(1),
        _ => None,
    }
}

/// `cublasSideMode_t` (cuBLAS has no `rocblas_side_both`).
pub fn side(side: rocblas_side) -> Option<u32> {
    match side {
        rocblas_side_::rocblas_side_left => Some(0),
        rocblas_side_::rocblas_side_right => Some(1),
        _ => None,
    }
}

/// `cudaDataType`.
pub fn datatype(t: rocblas_datatype) -> Option<u32> {
    Some(match t {
        rocblas_datatype_f32_r => 0,
        rocblas_datatype_f64_r => 1,
        rocblas_datatype_f16_r => 2,
        rocblas_datatype_i8_r => 3,
        rocblas_datatype_f32_c => 4,
        rocblas_datatype_f64_c => 5,
        rocblas_datatype_f16_c => 6,
        rocblas_datatype_i8_c => 7,
        rocblas_datatype_u8_r => 8,
        rocblas_datatype_u8_c => 9,
        rocblas_datatype_i32_r => 10,
        rocblas_datatype_i32_c => 11,
        rocblas_datatype_u32_r => 12,
        rocblas_datatype_u32_c => 13,
        rocblas_datatype_bf16_r => 14,
        rocblas_datatype_bf16_c => 15,
        _ => return None,
    })
}

/// Bytes of an element of `t` (0 for an undefined type).
pub fn elem_size(t: rocblas_datatype) -> isize {
    match t {
        rocblas_datatype_i8_r | rocblas_datatype_u8_r => 1,
        rocblas_datatype_f16_r | rocblas_datatype_bf16_r | rocblas_datatype_i8_c | rocblas_datatype_u8_c => 2,
        rocblas_datatype_f32_r | rocblas_datatype_i32_r | rocblas_datatype_u32_r => 4,
        rocblas_datatype_f16_c | rocblas_datatype_bf16_c => 4,
        rocblas_datatype_f64_r | rocblas_datatype_f32_c | rocblas_datatype_i32_c | rocblas_datatype_u32_c => 8,
        rocblas_datatype_f64_c => 16,
        _ => 0,
    }
}
