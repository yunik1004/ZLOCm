//! hipBLAS and hipBLASLt values to cuBLAS's and cuBLASLt's, and back. Data types, epilogues, pointer modes,
//! atomics modes, matrix orders, scale modes and preference attributes share their values; operations, compute
//! types, statuses, fill modes, diagonal types, sides, GEMM algorithms and the descriptor and layout attributes
//! are numbered differently.

use crate::nv as lt;
use zlocm_blas_sys::hipDataType::*;
use zlocm_blas_sys::hipblasComputeType_t::*;
use zlocm_blas_sys::hipblasDiagType_t::*;
use zlocm_blas_sys::hipblasFillMode_t::*;
use zlocm_blas_sys::hipblasGemmAlgo_t::*;
use zlocm_blas_sys::hipblasLtEpilogue_t::*;
use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
use zlocm_blas_sys::hipblasLtMatrixLayoutAttribute_t::*;
use zlocm_blas_sys::hipblasOperation_t::*;
use zlocm_blas_sys::hipblasSideMode_t::*;
use zlocm_blas_sys::hipblasStatus_t::*;

/// The hipBLASLt status of a cuBLASLt one.
pub fn status(s: lt::Status) -> u32 {
    match s {
        lt::status::SUCCESS => HIPBLAS_STATUS_SUCCESS,
        lt::status::NOT_INITIALIZED => HIPBLAS_STATUS_NOT_INITIALIZED,
        lt::status::ALLOC_FAILED => HIPBLAS_STATUS_ALLOC_FAILED,
        lt::status::INVALID_VALUE => HIPBLAS_STATUS_INVALID_VALUE,
        lt::status::ARCH_MISMATCH => HIPBLAS_STATUS_ARCH_MISMATCH,
        lt::status::MAPPING_ERROR => HIPBLAS_STATUS_MAPPING_ERROR,
        lt::status::EXECUTION_FAILED => HIPBLAS_STATUS_EXECUTION_FAILED,
        lt::status::INTERNAL_ERROR => HIPBLAS_STATUS_INTERNAL_ERROR,
        lt::status::NOT_SUPPORTED => HIPBLAS_STATUS_NOT_SUPPORTED,
        _ => HIPBLAS_STATUS_UNKNOWN,
    }
}

/// `Err` of a hipBLAS status other than success, for `?`.
pub fn ok(s: u32) -> Result<(), u32> {
    if s == HIPBLAS_STATUS_SUCCESS { Ok(()) } else { Err(s) }
}

const OPS: [(u32, u32); 3] = [(HIPBLAS_OP_N, lt::op::N), (HIPBLAS_OP_T, lt::op::T), (HIPBLAS_OP_C, lt::op::C)];

const COMPUTE: [(u32, u32); 11] = [
    (HIPBLAS_COMPUTE_16F, lt::compute::C16F),
    (HIPBLAS_COMPUTE_16F_PEDANTIC, lt::compute::C16F_PEDANTIC),
    (HIPBLAS_COMPUTE_32F, lt::compute::C32F),
    (HIPBLAS_COMPUTE_32F_PEDANTIC, lt::compute::C32F_PEDANTIC),
    (HIPBLAS_COMPUTE_32F_FAST_16F, lt::compute::C32F_FAST_16F),
    (HIPBLAS_COMPUTE_32F_FAST_16BF, lt::compute::C32F_FAST_16BF),
    (HIPBLAS_COMPUTE_32F_FAST_TF32, lt::compute::C32F_FAST_TF32),
    (HIPBLAS_COMPUTE_64F, lt::compute::C64F),
    (HIPBLAS_COMPUTE_64F_PEDANTIC, lt::compute::C64F_PEDANTIC),
    (HIPBLAS_COMPUTE_32I, lt::compute::C32I),
    (HIPBLAS_COMPUTE_32I_PEDANTIC, lt::compute::C32I_PEDANTIC),
];

fn to(table: &[(u32, u32)], v: u32) -> Option<u32> {
    table.iter().find(|p| p.0 == v).map(|p| p.1)
}

fn from(table: &[(u32, u32)], v: u32) -> Option<u32> {
    table.iter().find(|p| p.1 == v).map(|p| p.0)
}

pub fn compute_type(c: u32) -> Option<u32> {
    to(&COMPUTE, c)
}

/// Whether `c` is one of hipBLASLt's FNUZ compute types, which cuBLASLt has no counterpart of.
pub fn fnuz_compute(c: u32) -> bool {
    (HIPBLAS_COMPUTE_32F_FAST_8F_FNUZ..=HIPBLAS_COMPUTE_32F_FAST_8BF8F_FNUZ).contains(&c)
}

/// The status of a compute type `compute_type` refuses: hipBLASLt knows the FNUZ ones, which cuBLASLt cannot take.
pub fn refused_compute(c: u32) -> u32 {
    if fnuz_compute(c) { HIPBLAS_STATUS_NOT_SUPPORTED } else { HIPBLAS_STATUS_INVALID_VALUE }
}

pub fn operation(o: u32) -> Option<u32> {
    to(&OPS, o)
}

pub fn fill_mode(f: u32) -> Option<u32> {
    to(
        &[
            (HIPBLAS_FILL_MODE_LOWER, lt::blas::FILL_LOWER),
            (HIPBLAS_FILL_MODE_UPPER, lt::blas::FILL_UPPER),
            (HIPBLAS_FILL_MODE_FULL, lt::blas::FILL_FULL),
        ],
        f,
    )
}

pub fn diag_type(d: u32) -> Option<u32> {
    to(&[(HIPBLAS_DIAG_NON_UNIT, lt::blas::DIAG_NON_UNIT), (HIPBLAS_DIAG_UNIT, lt::blas::DIAG_UNIT)], d)
}

pub fn side_mode(s: u32) -> Option<u32> {
    to(&[(HIPBLAS_SIDE_LEFT, lt::blas::SIDE_LEFT), (HIPBLAS_SIDE_RIGHT, lt::blas::SIDE_RIGHT)], s)
}

/// hipBLAS has one GEMM algorithm, the default.
pub fn gemm_algo(a: u32) -> Option<u32> {
    (a == HIPBLAS_GEMM_DEFAULT).then_some(lt::blas::GEMM_DEFAULT)
}

/// A value both libraries number alike.
pub fn same<T>(v: T) -> Option<T> {
    Some(v)
}

/// A data type cuBLASLt knows: all but AMD's FNUZ 8-bit floats.
pub fn data_type(t: u32) -> Option<u32> {
    (t <= HIP_R_4F_E2M1).then_some(t)
}

/// Whether `t` is one of AMD's FNUZ 8-bit floats, which hipBLASLt knows and cuBLASLt has no counterpart of.
pub fn fnuz_data_type(t: u32) -> bool {
    t == HIP_R_8F_E4M3_FNUZ || t == HIP_R_8F_E5M2_FNUZ
}

/// The status of a data type `data_type` refuses: hipBLASLt knows the FNUZ ones, which cuBLASLt cannot take.
pub fn refused_data_type(t: u32) -> u32 {
    if fnuz_data_type(t) { HIPBLAS_STATUS_NOT_SUPPORTED } else { HIPBLAS_STATUS_INVALID_VALUE }
}

/// An epilogue cuBLASLt has: all but hipBLASLt's `_EXT` ones.
fn epilogue(e: u32) -> Option<u32> {
    (e <= HIPBLASLT_EPILOGUE_BGRADB).then_some(e)
}

/// How a descriptor or layout attribute's value converts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Same,
    Operation,
    Epilogue,
    DataType,
    Order,
}

impl Value {
    /// The cuBLASLt value of a 4-byte hipBLASLt one.
    pub fn lt_value(self, v: u32) -> Option<u32> {
        match self {
            Value::Same => Some(v),
            Value::Operation => to(&OPS, v),
            Value::Epilogue => epilogue(v),
            Value::DataType => data_type(v),
            Value::Order => (v <= 1).then_some(v),
        }
    }
    /// The status of a value `lt_value` refuses: `HIPBLAS_STATUS_NOT_SUPPORTED` for one hipBLASLt has and cuBLASLt
    /// lacks (`_EXT` epilogues, FNUZ types, AMD's orders), `HIPBLAS_STATUS_INVALID_VALUE` for one hipBLASLt lacks too.
    pub fn refused(self, v: u32) -> u32 {
        let known = match self {
            Value::Epilogue => [
                HIPBLASLT_EPILOGUE_SWISH_EXT,
                HIPBLASLT_EPILOGUE_SWISH_BIAS_EXT,
                HIPBLASLT_EPILOGUE_CLAMP_EXT,
                HIPBLASLT_EPILOGUE_CLAMP_BIAS_EXT,
                HIPBLASLT_EPILOGUE_CLAMP_AUX_EXT,
                HIPBLASLT_EPILOGUE_CLAMP_AUX_BIAS_EXT,
                HIPBLASLT_EPILOGUE_SIGMOID_EXT,
                HIPBLASLT_EPILOGUE_SIGMOID_BIAS_EXT,
            ]
            .contains(&v),
            Value::DataType => fnuz_data_type(v),
            Value::Order => {
                use zlocm_blas_sys::hipblasLtOrder_t::*;
                (HIPBLASLT_ORDER_COL16_4R16..=HIPBLASLT_ORDER_COL16_4R2).contains(&v)
            }
            Value::Same | Value::Operation => false,
        };
        if known { HIPBLAS_STATUS_NOT_SUPPORTED } else { HIPBLAS_STATUS_INVALID_VALUE }
    }

    /// The hipBLASLt value of a 4-byte cuBLASLt one.
    pub fn hip_value(self, v: u32) -> Option<u32> {
        match self {
            Value::Operation => from(&OPS, v),
            _ => self.lt_value(v),
        }
    }
}

/// The cuBLASLt matmul descriptor attribute of a hipBLASLt one, and how its value converts.
pub fn desc_attribute(a: u32) -> Option<(u32, Value)> {
    Some(match a {
        HIPBLASLT_MATMUL_DESC_TRANSA => (lt::desc::TRANSA, Value::Operation),
        HIPBLASLT_MATMUL_DESC_TRANSB => (lt::desc::TRANSB, Value::Operation),
        HIPBLASLT_MATMUL_DESC_EPILOGUE => (lt::desc::EPILOGUE, Value::Epilogue),
        HIPBLASLT_MATMUL_DESC_BIAS_POINTER => (lt::desc::BIAS_POINTER, Value::Same),
        HIPBLASLT_MATMUL_DESC_BIAS_DATA_TYPE => (lt::desc::BIAS_DATA_TYPE, Value::DataType),
        HIPBLASLT_MATMUL_DESC_A_SCALE_POINTER => (lt::desc::A_SCALE_POINTER, Value::Same),
        HIPBLASLT_MATMUL_DESC_B_SCALE_POINTER => (lt::desc::B_SCALE_POINTER, Value::Same),
        HIPBLASLT_MATMUL_DESC_C_SCALE_POINTER => (lt::desc::C_SCALE_POINTER, Value::Same),
        HIPBLASLT_MATMUL_DESC_D_SCALE_POINTER => (lt::desc::D_SCALE_POINTER, Value::Same),
        HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_SCALE_POINTER => (lt::desc::EPILOGUE_AUX_SCALE_POINTER, Value::Same),
        HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_POINTER => (lt::desc::EPILOGUE_AUX_POINTER, Value::Same),
        HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_LD => (lt::desc::EPILOGUE_AUX_LD, Value::Same),
        HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_BATCH_STRIDE => (lt::desc::EPILOGUE_AUX_BATCH_STRIDE, Value::Same),
        HIPBLASLT_MATMUL_DESC_POINTER_MODE => (lt::desc::POINTER_MODE, Value::Same),
        HIPBLASLT_MATMUL_DESC_AMAX_D_POINTER => (lt::desc::AMAX_D_POINTER, Value::Same),
        HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_DATA_TYPE => (lt::desc::EPILOGUE_AUX_DATA_TYPE, Value::DataType),
        HIPBLASLT_MATMUL_DESC_A_SCALE_MODE => (lt::desc::A_SCALE_MODE, Value::Same),
        HIPBLASLT_MATMUL_DESC_B_SCALE_MODE => (lt::desc::B_SCALE_MODE, Value::Same),
        _ => return None,
    })
}

/// The cuBLASLt matrix layout attribute of a hipBLASLt one, and how its value converts.
pub fn layout_attribute(a: u32) -> Option<(u32, Value)> {
    Some(match a {
        HIPBLASLT_MATRIX_LAYOUT_BATCH_COUNT => (lt::layout::BATCH_COUNT, Value::Same),
        HIPBLASLT_MATRIX_LAYOUT_STRIDED_BATCH_OFFSET => (lt::layout::STRIDED_BATCH_OFFSET, Value::Same),
        HIPBLASLT_MATRIX_LAYOUT_TYPE => (lt::layout::TYPE, Value::DataType),
        HIPBLASLT_MATRIX_LAYOUT_ORDER => (lt::layout::ORDER, Value::Order),
        HIPBLASLT_MATRIX_LAYOUT_ROWS => (lt::layout::ROWS, Value::Same),
        HIPBLASLT_MATRIX_LAYOUT_COLS => (lt::layout::COLS, Value::Same),
        HIPBLASLT_MATRIX_LAYOUT_LD => (lt::layout::LD, Value::Same),
        _ => return None,
    })
}

/// The cuBLASLt matrix transform descriptor attribute of a hipBLASLt one (both scale type, pointer mode, transa,
/// transb, in that order), and how its value converts.
pub fn transform_attribute(a: u32) -> Option<(u32, Value)> {
    use zlocm_blas_sys::hipblasLtMatrixTransformDescAttributes_t::*;
    Some(match a {
        HIPBLASLT_MATRIX_TRANSFORM_DESC_SCALE_TYPE => (a, Value::DataType),
        HIPBLASLT_MATRIX_TRANSFORM_DESC_POINTER_MODE => (a, Value::Same),
        HIPBLASLT_MATRIX_TRANSFORM_DESC_TRANSA | HIPBLASLT_MATRIX_TRANSFORM_DESC_TRANSB => (a, Value::Operation),
        _ => return None,
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-blas/convert.rs"]
mod tests;
