use super::*;
use zlocm_blas_sys::hipblasLtOrder_t::*;

#[test]
fn statuses_map_by_meaning() {
    assert_eq!(status(lt::status::SUCCESS), HIPBLAS_STATUS_SUCCESS);
    assert_eq!(status(lt::status::ALLOC_FAILED), HIPBLAS_STATUS_ALLOC_FAILED);
    assert_eq!(status(lt::status::INVALID_VALUE), HIPBLAS_STATUS_INVALID_VALUE);
    assert_eq!(status(lt::status::NOT_SUPPORTED), HIPBLAS_STATUS_NOT_SUPPORTED);
    assert_eq!(status(lt::status::EXECUTION_FAILED), HIPBLAS_STATUS_EXECUTION_FAILED);
    assert_eq!(status(16), HIPBLAS_STATUS_UNKNOWN, "a license error has no hipBLAS status");
}

#[test]
fn operations_convert_both_ways() {
    for (hip, cu) in [(HIPBLAS_OP_N, lt::op::N), (HIPBLAS_OP_T, lt::op::T), (HIPBLAS_OP_C, lt::op::C)] {
        assert_eq!(Value::Operation.lt_value(hip), Some(cu));
        assert_eq!(Value::Operation.hip_value(cu), Some(hip));
    }
    assert_eq!(Value::Operation.lt_value(0), None, "0 is cuBLAS's N, not a hipBLAS operation");
}

#[test]
fn compute_types_and_data_types() {
    assert_eq!(compute_type(HIPBLAS_COMPUTE_32F), Some(lt::compute::C32F));
    assert_eq!(compute_type(HIPBLAS_COMPUTE_32F_FAST_TF32), Some(lt::compute::C32F_FAST_TF32));
    assert_eq!(compute_type(HIPBLAS_COMPUTE_32F_FAST_8F_FNUZ), None);
    assert_eq!(data_type(HIP_R_16BF), Some(14));
    assert_eq!(data_type(HIP_R_8F_E4M3), Some(28));
    assert_eq!(data_type(HIP_R_8F_E4M3_FNUZ), None);
}

#[test]
fn attributes_renumber() {
    assert_eq!(desc_attribute(HIPBLASLT_MATMUL_DESC_TRANSA), Some((lt::desc::TRANSA, Value::Operation)));
    assert_eq!(desc_attribute(HIPBLASLT_MATMUL_DESC_EPILOGUE), Some((lt::desc::EPILOGUE, Value::Epilogue)));
    assert_eq!(desc_attribute(HIPBLASLT_MATMUL_DESC_BIAS_DATA_TYPE), Some((lt::desc::BIAS_DATA_TYPE, Value::DataType)));
    assert_eq!(desc_attribute(HIPBLASLT_MATMUL_DESC_COMPUTE_INPUT_TYPE_A_EXT), None);
    assert_eq!(layout_attribute(HIPBLASLT_MATRIX_LAYOUT_BATCH_COUNT), Some((lt::layout::BATCH_COUNT, Value::Same)));
    assert_eq!(layout_attribute(HIPBLASLT_MATRIX_LAYOUT_LD), Some((lt::layout::LD, Value::Same)));
    assert_eq!(Value::Epilogue.lt_value(HIPBLASLT_EPILOGUE_GELU_BIAS), Some(36));
    assert_eq!(Value::Epilogue.lt_value(HIPBLASLT_EPILOGUE_SWISH_EXT), None);
    assert_eq!(Value::Order.lt_value(HIPBLASLT_ORDER_COL16_4R16), None);
}

#[test]
fn blas_enums_convert() {
    assert_eq!(operation(HIPBLAS_OP_C), Some(lt::op::C));
    assert_eq!(fill_mode(HIPBLAS_FILL_MODE_UPPER), Some(lt::blas::FILL_UPPER));
    assert_eq!(fill_mode(HIPBLAS_FILL_MODE_LOWER), Some(lt::blas::FILL_LOWER));
    assert_eq!(diag_type(HIPBLAS_DIAG_UNIT), Some(lt::blas::DIAG_UNIT));
    assert_eq!(side_mode(HIPBLAS_SIDE_RIGHT), Some(lt::blas::SIDE_RIGHT));
    assert_eq!(side_mode(HIPBLAS_SIDE_BOTH), None);
    assert_eq!(gemm_algo(HIPBLAS_GEMM_DEFAULT), Some(-1i32 as u32));
    assert_eq!(gemm_algo(0), None);
}

#[test]
fn refused_values_tell_unsupported_from_unknown() {
    assert_eq!(Value::Epilogue.refused(HIPBLASLT_EPILOGUE_SWISH_EXT), HIPBLAS_STATUS_NOT_SUPPORTED);
    assert_eq!(Value::Epilogue.refused(1 << 30), HIPBLAS_STATUS_INVALID_VALUE);
    assert_eq!(Value::DataType.refused(HIP_R_8F_E5M2_FNUZ), HIPBLAS_STATUS_NOT_SUPPORTED);
    assert_eq!(Value::DataType.refused(999), HIPBLAS_STATUS_INVALID_VALUE);
    assert_eq!(Value::Order.refused(HIPBLASLT_ORDER_COL16_4R8), HIPBLAS_STATUS_NOT_SUPPORTED);
    assert_eq!(Value::Order.refused(7), HIPBLAS_STATUS_INVALID_VALUE);
    assert_eq!(Value::Operation.refused(0), HIPBLAS_STATUS_INVALID_VALUE);
    assert_eq!(refused_data_type(HIP_R_8F_E4M3_FNUZ), HIPBLAS_STATUS_NOT_SUPPORTED);
    assert_eq!(refused_data_type(12345), HIPBLAS_STATUS_INVALID_VALUE);
}
