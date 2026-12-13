//! The generic API functions hipSPARSE writes on rocSPARSE's (`amd_detail/generic/`): SpMV on rocSPARSE's staged
//! `v2_spmv`, SpGEMM (and its reuse variant) through the external buffers it lays out itself, SpSV/SpSM with the
//! buffer their analysis kept, and dense-to-sparse conversion.
#![allow(non_snake_case, unused_variables, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::auxiliary::{SpMat, const_spmat, spmat, spmv_state};
use crate::rocsparse::*;
use crate::util::*;
use std::ffi::c_void;
use zlocm_rocsparse_sys::rocsparse_matrix_type_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_spgemm_stage_::*;
use zlocm_rocsparse_sys::rocsparse_spmv_alg_::*;
use zlocm_rocsparse_sys::rocsparse_spmv_input_::*;
use zlocm_rocsparse_sys::rocsparse_v2_spmv_stage_::*;
use zlocm_sparse_sys::hipDataType::*;
use zlocm_sparse_sys::hipsparseIndexType_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

/// What `hipsparseSpMV*` shares: the matrix's descriptor and its converted arguments.
struct SpMvArgs {
    mat: *const SpMat,
    datatype: rocsparse_datatype,
    operation: rocsparse_operation,
    alg: rocsparse_spmv_alg,
}

/// The null checks of `hipsparseSpMV*` (`HIPSPARSE_STATUS_INVALID_VALUE` for a null argument) and the conversions.
fn spmv_args(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    vecX: hipsparseConstDnVecDescr_t,
    beta: *const c_void,
    vecY: hipsparseDnVecDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpMVAlg_t::Type,
) -> Result<SpMvArgs, Status> {
    if handle.is_null() || alpha.is_null() || matA.is_null() || vecX.is_null() || beta.is_null() || vecY.is_null() {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    Ok(SpMvArgs { mat: matA.cast(), datatype: dtype(computeType), operation: op(opA), alg: spmv_alg(alg) })
}

/// The algorithm `hipsparseSpMV_bufferSize` and `_preprocess` give rocSPARSE: LRB falls back to row split for a
/// symmetric matrix or a transposed operation, adaptive for a transposed operation.
unsafe fn fallback(a: &SpMvArgs) -> Result<rocsparse_spmv_alg, Status> {
    let mut alg = a.alg;
    if alg == rocsparse_spmv_alg_csr_lrb {
        let mut matrix_type: rocsparse_matrix_type = 0;
        let s = st(unsafe {
            rocsparse_spmat_get_attribute(
                const_spmat(a.mat),
                rocsparse_spmat_attribute_::rocsparse_spmat_matrix_type,
                (&raw mut matrix_type).cast(),
                size_of::<rocsparse_matrix_type>(),
            )
        });
        if s != HIPSPARSE_STATUS_SUCCESS {
            return Err(s);
        }
        if matrix_type == rocsparse_matrix_type_symmetric || a.operation != rocsparse_operation_none {
            alg = rocsparse_spmv_alg_csr_rowsplit;
        }
    } else if alg == rocsparse_spmv_alg_csr_adaptive && a.operation != rocsparse_operation_none {
        alg = rocsparse_spmv_alg_csr_rowsplit;
    }
    Ok(alg)
}

/// Sets the algorithm, operation and both datatypes of a new SpMV descriptor.
unsafe fn set_inputs(
    handle: hipsparseHandle_t,
    d: rocsparse_spmv_descr,
    a: &SpMvArgs,
    alg: rocsparse_spmv_alg,
) -> Status {
    let h = handle.cast();
    let set = |input, p: *const c_void, n| unsafe { rocsparse_spmv_set_input(h, d, input, p, n, nul()) };
    roc!(set(rocsparse_spmv_input_alg, (&raw const alg).cast(), size_of_val(&alg)));
    roc!(set(rocsparse_spmv_input_operation, (&raw const a.operation).cast(), size_of_val(&a.operation)));
    roc!(set(rocsparse_spmv_input_scalar_datatype, (&raw const a.datatype).cast(), size_of_val(&a.datatype)));
    roc!(set(rocsparse_spmv_input_compute_datatype, (&raw const a.datatype).cast(), size_of_val(&a.datatype)));
    HIPSPARSE_STATUS_SUCCESS
}

/// The analysis-stage buffer size, after making the matrix a fresh SpMV descriptor.
pub unsafe fn hipsparseSpMV_bufferSize(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    vecX: hipsparseConstDnVecDescr_t,
    beta: *const c_void,
    vecY: hipsparseDnVecDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpMVAlg_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    let a = or_ret!(spmv_args(handle, opA, alpha, matA, vecX, beta, vecY, computeType, alg));
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let alg = or_ret!(unsafe { fallback(&a) });
    // SAFETY: a descriptor hipSPARSE made, used by this thread.
    let s = unsafe { spmv_state(a.mat) };
    if !s.descr.is_null() {
        roc!(rocsparse_destroy_spmv_descr(s.descr));
        s.descr = std::ptr::null_mut();
    }
    let mut d = std::ptr::null_mut();
    roc!(rocsparse_create_spmv_descr(&mut d));
    s.descr = d;
    hs!(set_inputs(handle, d, &a, alg));
    roc!(rocsparse_v2_spmv_buffer_size(
        handle.cast(),
        d,
        const_spmat(a.mat),
        vecX.cast(),
        vecY.cast(),
        rocsparse_v2_spmv_stage_analysis,
        pBufferSizeInBytes,
        nul(),
    ));
    s.buffer_size_analysis = unsafe { *pBufferSizeInBytes };
    s.buffer_size_called = true;
    HIPSPARSE_STATUS_SUCCESS
}

/// The analysis stage in the caller's buffer.
pub unsafe fn hipsparseSpMV_preprocess(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    vecX: hipsparseConstDnVecDescr_t,
    beta: *const c_void,
    vecY: hipsparseDnVecDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpMVAlg_t::Type,
    externalBuffer: *mut c_void,
) -> Status {
    let a = or_ret!(spmv_args(handle, opA, alpha, matA, vecX, beta, vecY, computeType, alg));
    let alg = or_ret!(unsafe { fallback(&a) });
    // SAFETY: as in hipsparseSpMV_bufferSize.
    let s = unsafe { spmv_state(a.mat) };
    if s.descr.is_null() {
        let mut d = std::ptr::null_mut();
        roc!(rocsparse_create_spmv_descr(&mut d));
        s.descr = d;
        hs!(set_inputs(handle, d, &a, alg));
    }
    roc!(rocsparse_v2_spmv(
        handle.cast(),
        s.descr,
        alpha,
        const_spmat(a.mat),
        vecX.cast(),
        beta,
        vecY.cast(),
        rocsparse_v2_spmv_stage_analysis,
        s.buffer_size_analysis,
        externalBuffer,
        nul(),
    ));
    s.analysis_called = true;
    HIPSPARSE_STATUS_SUCCESS
}

/// The compute stage, in a buffer the matrix's SpMV state allocates on the first call (stream-ordered); the analysis
/// runs first when the caller did not, in the caller's buffer if hipsparseSpMV_bufferSize sized one.
pub unsafe fn hipsparseSpMV(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    vecX: hipsparseConstDnVecDescr_t,
    beta: *const c_void,
    vecY: hipsparseDnVecDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpMVAlg_t::Type,
    externalBuffer: *mut c_void,
) -> Status {
    let a = or_ret!(spmv_args(handle, opA, alpha, matA, vecX, beta, vecY, computeType, alg));
    let h = handle.cast();
    let (m, x, y) = (unsafe { const_spmat(a.mat) }, vecX.cast(), vecY.cast());
    // SAFETY: as in hipsparseSpMV_bufferSize.
    let s = unsafe { spmv_state(a.mat) };
    if s.descr.is_null() {
        let mut d = std::ptr::null_mut();
        roc!(rocsparse_create_spmv_descr(&mut d));
        s.descr = d;
        let mut alg = a.alg;
        if alg == rocsparse_spmv_alg_csr_lrb {
            alg = or_ret!(unsafe { fallback(&a) });
        } else if alg == rocsparse_spmv_alg_csr_adaptive
            && (a.operation != rocsparse_operation_none || !s.analysis_called)
        {
            // Adaptive needs the analysis, which an SpMV without hipsparseSpMV_preprocess has not run.
            alg = rocsparse_spmv_alg_csr_rowsplit;
        }
        hs!(set_inputs(handle, d, &a, alg));
    }
    let d = s.descr;
    if !s.analysis_called && !s.implicit_analysis_called {
        if !s.buffer_size_called {
            let mut size = 0;
            roc!(rocsparse_v2_spmv_buffer_size(h, d, m, x, y, rocsparse_v2_spmv_stage_analysis, &mut size, nul()));
            let stream = or_ret!(get_stream(handle));
            s.buffer = or_ret!(malloc_async(size, stream));
            roc!(rocsparse_v2_spmv(
                h,
                d,
                alpha,
                m,
                x,
                beta,
                y,
                rocsparse_v2_spmv_stage_analysis,
                size,
                s.buffer,
                nul()
            ));
            hip!(free_async(s.buffer, stream));
            s.buffer = std::ptr::null_mut();
        } else {
            roc!(rocsparse_v2_spmv(
                h,
                d,
                alpha,
                m,
                x,
                beta,
                y,
                rocsparse_v2_spmv_stage_analysis,
                s.buffer_size_analysis,
                externalBuffer,
                nul()
            ));
        }
        s.implicit_analysis_called = true;
    }
    if !s.compute_subsequent {
        let mut size = 0;
        roc!(rocsparse_v2_spmv_buffer_size(h, d, m, x, y, rocsparse_v2_spmv_stage_compute, &mut size, nul()));
        s.buffer_size_compute = size;
        let stream = or_ret!(get_stream(handle));
        s.buffer = or_ret!(malloc_async(size, stream));
        s.compute_subsequent = true;
    }
    roc!(rocsparse_v2_spmv(
        h,
        d,
        alpha,
        m,
        x,
        beta,
        y,
        rocsparse_v2_spmv_stage_compute,
        s.buffer_size_compute,
        s.buffer,
        nul()
    ));
    HIPSPARSE_STATUS_SUCCESS
}

/// `hipsparseSpGEMMDescr`: the sizes and the caller's buffers of each SpGEMM stage.
#[derive(Default)]
pub struct SpGemm {
    size: [usize; 5],
    buffer: [usize; 5],
}

impl SpGemm {
    fn buf(&self, i: usize) -> *mut u8 {
        self.buffer[i - 1] as *mut u8
    }
}

pub unsafe fn hipsparseSpGEMM_createDescr(descr: *mut hipsparseSpGEMMDescr_t) -> Status {
    unsafe { *descr = Box::into_raw(Box::<SpGemm>::default()).cast() };
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSpGEMM_destroyDescr(descr: hipsparseSpGEMMDescr_t) -> Status {
    if !descr.is_null() {
        // SAFETY: made by hipsparseSpGEMM_createDescr, not used again.
        drop(unsafe { Box::from_raw(descr.cast::<SpGemm>()) });
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// `getIndexTypeSize`.
fn index_size(t: hipsparseIndexType_t::Type) -> Result<usize, Status> {
    match t {
        HIPSPARSE_INDEX_16U => Ok(2),
        HIPSPARSE_INDEX_32I => Ok(4),
        HIPSPARSE_INDEX_64I => Ok(8),
        _ => Err(HIPSPARSE_STATUS_INVALID_VALUE),
    }
}

/// `getDataTypeSize`.
fn data_size(t: hipDataType::Type) -> Result<usize, Status> {
    match t {
        HIP_R_32F => Ok(4),
        HIP_R_64F => Ok(8),
        HIP_C_32F => Ok(8),
        HIP_C_64F => Ok(16),
        _ => Err(HIPSPARSE_STATUS_INVALID_VALUE),
    }
}

/// What `hipsparseCsrGet` gives of C, with the sizes of its types.
struct CsrC {
    rows: i64,
    nnz: i64,
    row_ptr: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
    col_type: hipsparseIndexType_t::Type,
    val_type: hipDataType::Type,
    row_size: usize,
}

unsafe fn csr_c(matC: hipsparseSpMatDescr_t) -> Result<CsrC, Status> {
    let (mut rows, mut cols, mut nnz) = (0, 0, 0);
    let (mut row_ptr, mut col_ind, mut val) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    let (mut row_type, mut col_type, mut idx_base, mut val_type) = (0, 0, 0, 0);
    let s = unsafe {
        crate::auxiliary::hipsparseCsrGet(
            matC,
            &mut rows,
            &mut cols,
            &mut nnz,
            &mut row_ptr,
            &mut col_ind,
            &mut val,
            &mut row_type,
            &mut col_type,
            &mut idx_base,
            &mut val_type,
        )
    };
    if s != HIPSPARSE_STATUS_SUCCESS {
        return Err(s);
    }
    let row_size = index_size(row_type)?;
    Ok(CsrC { rows, nnz, row_ptr, col_ind, val, col_type, val_type, row_size })
}

impl CsrC {
    /// `((size(rowPtr type) * (rows + 1) - 1) / 256 + 1) * 256`.
    fn row_bytes(&self) -> usize {
        align256(self.row_size.wrapping_mul((self.rows + 1) as usize))
    }
    fn col_bytes(&self) -> Result<usize, Status> {
        Ok(align256(index_size(self.col_type)?.wrapping_mul(self.nnz as usize)))
    }
    fn val_bytes(&self) -> Result<usize, Status> {
        Ok(align256(data_size(self.val_type)?.wrapping_mul(self.nnz as usize)))
    }
}

/// `rocsparse_spgemm` on C's own descriptor, `nullptr` for beta and D.
unsafe fn spgemm(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstSpMatDescr_t,
    matC: hipsparseSpMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpGEMMAlg_t::Type,
    stage: rocsparse_spgemm_stage,
    size: *mut usize,
    buffer: *mut c_void,
) -> Status {
    let c = unsafe { spmat(matC.cast()) };
    st(unsafe {
        rocsparse_spgemm(
            handle.cast(),
            op(opA),
            op(opB),
            alpha,
            const_spmat(matA.cast()),
            const_spmat(matB.cast()),
            nul(),
            c,
            c,
            dtype(computeType),
            spgemm_alg(alg),
            stage,
            size,
            buffer,
        )
    })
}

/// Sizes buffer 1 (C's row pointers, then rocSPARSE's buffer), or computes C's row pointers into it.
pub unsafe fn hipsparseSpGEMM_workEstimation(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstSpMatDescr_t,
    beta: *const c_void,
    matC: hipsparseSpMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpGEMMAlg_t::Type,
    spgemmDescr: hipsparseSpGEMMDescr_t,
    bufferSize1: *mut usize,
    externalBuffer1: *mut c_void,
) -> Status {
    if handle.is_null()
        || alpha.is_null()
        || beta.is_null()
        || matA.is_null()
        || matB.is_null()
        || matC.is_null()
        || bufferSize1.is_null()
        || spgemmDescr.is_null()
    {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: made by hipsparseSpGEMM_createDescr.
    let g = unsafe { &mut *spgemmDescr.cast::<SpGemm>() };
    let c = or_ret!(unsafe { csr_c(matC) });
    let off1 = c.row_bytes();
    if externalBuffer1.is_null() {
        hs!(spgemm(
            handle,
            opA,
            opB,
            alpha,
            matA,
            matB,
            matC,
            computeType,
            alg,
            rocsparse_spgemm_stage_buffer_size,
            bufferSize1,
            nul()
        ));
        unsafe { *bufferSize1 = (*bufferSize1).wrapping_add(off1) };
        g.size[0] = unsafe { *bufferSize1 };
    } else {
        g.buffer[0] = externalBuffer1 as usize;
        hs!(crate::thin::hipsparseCsrSetPointers(matC, g.buf(1).cast(), c.col_ind, c.val));
        let mut size = g.size[0].wrapping_sub(off1);
        hs!(spgemm(
            handle,
            opA,
            opB,
            alpha,
            matA,
            matB,
            matC,
            computeType,
            alg,
            rocsparse_spgemm_stage_nnz,
            &mut size,
            g.buf(1).wrapping_add(off1).cast()
        ));
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// Sizes buffer 2 (C's column indices and values, the Axpby indices and its one), or computes C into buffers 1 and 2.
pub unsafe fn hipsparseSpGEMM_compute(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstSpMatDescr_t,
    beta: *const c_void,
    matC: hipsparseSpMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpGEMMAlg_t::Type,
    spgemmDescr: hipsparseSpGEMMDescr_t,
    bufferSize2: *mut usize,
    externalBuffer2: *mut c_void,
) -> Status {
    if handle.is_null()
        || alpha.is_null()
        || beta.is_null()
        || matA.is_null()
        || matB.is_null()
        || matC.is_null()
        || bufferSize2.is_null()
    {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let c = or_ret!(unsafe { csr_c(matC) });
    let col = or_ret!(c.col_bytes());
    let val = or_ret!(c.val_bytes());
    let compute = or_ret!(data_size(computeType));
    // SAFETY: made by hipsparseSpGEMM_createDescr (ROCm's hipSPARSE does not check it here either).
    let g = unsafe { &mut *spgemmDescr.cast::<SpGemm>() };
    if externalBuffer2.is_null() {
        let size = col.wrapping_add(val).wrapping_add(col).wrapping_add(align256(compute));
        unsafe { *bufferSize2 = size };
        g.size[1] = size;
    } else {
        g.buffer[1] = externalBuffer2 as usize;
        let off1 = c.row_bytes();
        hs!(crate::thin::hipsparseCsrSetPointers(
            matC,
            g.buf(1).cast(),
            g.buf(2).cast(),
            g.buf(2).wrapping_add(col).cast()
        ));
        let mut size = g.size[0].wrapping_sub(off1);
        hs!(spgemm(
            handle,
            opA,
            opB,
            alpha,
            matA,
            matB,
            matC,
            computeType,
            alg,
            rocsparse_spgemm_stage_compute,
            &mut size,
            g.buf(1).wrapping_add(off1).cast()
        ));
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// The value 1 of `computeType` for Axpby: on the host, or copied to `device_one` in device pointer mode.
struct One {
    s: f32,
    d: f64,
    c: [f32; 2],
    z: [f64; 2],
}

static ONE: One = One { s: 1.0, d: 1.0, c: [1.0, 0.0], z: [1.0, 0.0] };

unsafe fn one(
    handle: hipsparseHandle_t,
    computeType: hipDataType::Type,
    device_one: *mut c_void,
) -> Result<*const c_void, Status> {
    let mode = pointer_mode(handle)?;
    let stream = get_stream(handle)?;
    let host: (*const c_void, usize) = match computeType {
        HIP_R_32F => ((&raw const ONE.s).cast(), 4),
        HIP_R_64F => ((&raw const ONE.d).cast(), 8),
        HIP_C_32F => ((&raw const ONE.c).cast(), 8),
        HIP_C_64F => ((&raw const ONE.z).cast(), 16),
        _ => return Ok(std::ptr::null()),
    };
    if mode == rocsparse_pointer_mode_::rocsparse_pointer_mode_host {
        return Ok(host.0);
    }
    // SAFETY: the caller's buffer holds the value.
    unsafe { memcpy_async(device_one, host.0, host.1, stream) }?;
    Ok(device_one)
}

/// Writes the identity permutation of C's `nnz` entries to `indices` (C's column index type).
unsafe fn identity(handle: hipsparseHandle_t, c: &CsrC, indices: *mut c_void) -> Status {
    let itype = match c.col_type {
        HIPSPARSE_INDEX_32I => rocsparse_indextype_::rocsparse_indextype_i32,
        HIPSPARSE_INDEX_64I => rocsparse_indextype_::rocsparse_indextype_i64,
        _ => return HIPSPARSE_STATUS_NOT_SUPPORTED,
    };
    roc!(rocsparse_set_identity_permutation(handle.cast(), c.nnz, indices, itype));
    HIPSPARSE_STATUS_SUCCESS
}

/// C's values = `one` * `from` + beta * C's values (`hipsparseAxpby` of an identity-indexed sparse vector).
unsafe fn axpby(
    handle: hipsparseHandle_t,
    c: &CsrC,
    one: *const c_void,
    beta: *const c_void,
    indices: *mut c_void,
    from: *mut c_void,
) -> Status {
    use crate::thin::*;
    let mut x = std::ptr::null();
    hs!(hipsparseCreateConstSpVec(
        &mut x,
        c.nnz,
        c.nnz,
        indices,
        from,
        c.col_type,
        hipsparseIndexBase_t::HIPSPARSE_INDEX_BASE_ZERO,
        c.val_type
    ));
    let mut y = std::ptr::null_mut();
    hs!(hipsparseCreateDnVec(&mut y, c.nnz, c.val, c.val_type));
    hs!(hipsparseAxpby(handle, one, x, beta, y));
    hs!(hipsparseDestroySpVec(x));
    hs!(hipsparseDestroyDnVec(y));
    HIPSPARSE_STATUS_SUCCESS
}

/// Copies C's row pointers and column indices out of buffers 1 and 2 and adds beta times C's values to the product's.
pub unsafe fn hipsparseSpGEMM_copy(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstSpMatDescr_t,
    beta: *const c_void,
    matC: hipsparseSpMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpGEMMAlg_t::Type,
    spgemmDescr: hipsparseSpGEMMDescr_t,
) -> Status {
    let _ = (opA, opB, alg);
    if handle.is_null()
        || alpha.is_null()
        || beta.is_null()
        || matA.is_null()
        || matB.is_null()
        || matC.is_null()
        || spgemmDescr.is_null()
    {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let c = or_ret!(unsafe { csr_c(matC) });
    let col = or_ret!(c.col_bytes());
    let val = or_ret!(c.val_bytes());
    // SAFETY: made by hipsparseSpGEMM_createDescr.
    let g = unsafe { &*spgemmDescr.cast::<SpGemm>() };
    let values = g.buf(2).wrapping_add(col);
    let indices = values.wrapping_add(val);
    let device_one = indices.wrapping_add(col);
    let one = or_ret!(unsafe { one(handle, computeType, device_one.cast()) });
    let stream = or_ret!(get_stream(handle));
    hs!(identity(handle, &c, indices.cast()));
    let row_bytes = c.row_size.wrapping_mul((c.rows + 1) as usize);
    hip!(unsafe { memcpy_async(c.row_ptr, g.buf(1).cast(), row_bytes, stream) });
    let col_bytes = or_ret!(index_size(c.col_type)).wrapping_mul(c.nnz as usize);
    hip!(unsafe { memcpy_async(c.col_ind, g.buf(2).cast(), col_bytes, stream) });
    hs!(axpby(handle, &c, one, beta, indices.cast(), values.cast()));
    hs!(crate::thin::hipsparseCsrSetPointers(matC, c.row_ptr, c.col_ind, c.val));
    HIPSPARSE_STATUS_SUCCESS
}

/// `hipsparseSpGEMM_workEstimation` with C's value type as the compute type and placeholder scalars.
pub unsafe fn hipsparseSpGEMMreuse_workEstimation(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstSpMatDescr_t,
    matC: hipsparseSpMatDescr_t,
    alg: hipsparseSpGEMMAlg_t::Type,
    spgemmDescr: hipsparseSpGEMMDescr_t,
    bufferSize1: *mut usize,
    externalBuffer1: *mut c_void,
) -> Status {
    let placeholder = DUMMY.cast::<c_void>();
    let c = or_ret!(unsafe { csr_c(matC) });
    unsafe {
        hipsparseSpGEMM_workEstimation(
            handle,
            opA,
            opB,
            placeholder,
            matA,
            matB,
            placeholder,
            matC,
            c.val_type,
            alg,
            spgemmDescr,
            bufferSize1,
            externalBuffer1,
        )
    }
}

/// Sizes buffers 2-4, or moves buffer 1 into buffer 4 and runs the symbolic stage into buffers 3 and 4.
pub unsafe fn hipsparseSpGEMMreuse_nnz(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstSpMatDescr_t,
    matC: hipsparseSpMatDescr_t,
    alg: hipsparseSpGEMMAlg_t::Type,
    spgemmDescr: hipsparseSpGEMMDescr_t,
    bufferSize2: *mut usize,
    externalBuffer2: *mut c_void,
    bufferSize3: *mut usize,
    externalBuffer3: *mut c_void,
    bufferSize4: *mut usize,
    externalBuffer4: *mut c_void,
) -> Status {
    if handle.is_null()
        || matA.is_null()
        || matB.is_null()
        || matC.is_null()
        || spgemmDescr.is_null()
        || bufferSize2.is_null()
        || bufferSize3.is_null()
        || bufferSize4.is_null()
    {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let all_null = externalBuffer2.is_null() && externalBuffer3.is_null() && externalBuffer4.is_null();
    let any_null = externalBuffer2.is_null() || externalBuffer3.is_null() || externalBuffer4.is_null();
    if any_null && !all_null {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let alpha = DUMMY.cast::<c_void>();
    let c = or_ret!(unsafe { csr_c(matC) });
    let col = or_ret!(c.col_bytes());
    let val = or_ret!(c.val_bytes());
    // SAFETY: made by hipsparseSpGEMM_createDescr.
    let g = unsafe { &mut *spgemmDescr.cast::<SpGemm>() };
    if all_null {
        unsafe {
            *bufferSize2 = 4;
            *bufferSize3 = 4usize.wrapping_add(col).wrapping_add(val);
            *bufferSize4 = g.size[0];
            g.size[1] = *bufferSize2;
            g.size[2] = *bufferSize3;
            g.size[3] = *bufferSize4;
        }
    } else {
        let stream = or_ret!(get_stream(handle));
        g.buffer[1] = externalBuffer2 as usize;
        g.buffer[2] = externalBuffer3 as usize;
        g.buffer[3] = externalBuffer4 as usize;
        let off4 = c.row_bytes();
        hip!(unsafe { memcpy_async(g.buf(4).cast(), g.buf(1).cast(), *bufferSize4, stream) });
        hs!(crate::thin::hipsparseCsrSetPointers(
            matC,
            g.buf(4).cast(),
            g.buf(3).cast(),
            g.buf(3).wrapping_add(col).cast()
        ));
        let mut size = g.size[3].wrapping_sub(off4);
        hs!(spgemm(
            handle,
            opA,
            opB,
            alpha,
            matA,
            matB,
            matC,
            c.val_type,
            alg,
            rocsparse_spgemm_stage_symbolic,
            &mut size,
            g.buf(4).wrapping_add(off4).cast()
        ));
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// Sizes buffer 5 (values, Axpby indices, its one), or copies C's structure out of buffers 3 and 4.
pub unsafe fn hipsparseSpGEMMreuse_copy(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstSpMatDescr_t,
    matC: hipsparseSpMatDescr_t,
    alg: hipsparseSpGEMMAlg_t::Type,
    spgemmDescr: hipsparseSpGEMMDescr_t,
    bufferSize5: *mut usize,
    externalBuffer5: *mut c_void,
) -> Status {
    let _ = (opA, opB, alg);
    if handle.is_null()
        || matA.is_null()
        || matB.is_null()
        || matC.is_null()
        || bufferSize5.is_null()
        || spgemmDescr.is_null()
    {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let c = or_ret!(unsafe { csr_c(matC) });
    let col = or_ret!(c.col_bytes());
    let val = or_ret!(c.val_bytes());
    // SAFETY: made by hipsparseSpGEMM_createDescr.
    let g = unsafe { &mut *spgemmDescr.cast::<SpGemm>() };
    if externalBuffer5.is_null() {
        let size = val.wrapping_add(col).wrapping_add(align256(16));
        unsafe { *bufferSize5 = size };
        g.size[4] = size;
    } else {
        g.buffer[4] = externalBuffer5 as usize;
        let stream = or_ret!(get_stream(handle));
        let row_bytes = c.row_size.wrapping_mul((c.rows + 1) as usize);
        hip!(unsafe { memcpy_async(c.row_ptr, g.buf(4).cast(), row_bytes, stream) });
        let col_bytes = or_ret!(index_size(c.col_type)).wrapping_mul(c.nnz as usize);
        hip!(unsafe { memcpy_async(c.col_ind, g.buf(3).cast(), col_bytes, stream) });
        hs!(crate::thin::hipsparseCsrSetPointers(matC, c.row_ptr, c.col_ind, c.val));
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// The numeric stage into buffer 5's values, then C's values = those + beta times C's.
pub unsafe fn hipsparseSpGEMMreuse_compute(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstSpMatDescr_t,
    beta: *const c_void,
    matC: hipsparseSpMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpGEMMAlg_t::Type,
    spgemmDescr: hipsparseSpGEMMDescr_t,
) -> Status {
    if handle.is_null() || alpha.is_null() || beta.is_null() || spgemmDescr.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let c = or_ret!(unsafe { csr_c(matC) });
    let col = or_ret!(c.col_bytes());
    let val = or_ret!(c.val_bytes());
    // SAFETY: made by hipsparseSpGEMM_createDescr.
    let g = unsafe { &*spgemmDescr.cast::<SpGemm>() };
    let off4 = c.row_bytes();
    let values = g.buf(5);
    let indices = values.wrapping_add(val);
    let device_one = indices.wrapping_add(col);
    hs!(crate::thin::hipsparseCsrSetPointers(matC, c.row_ptr, c.col_ind, values.cast()));
    let mut size = g.size[3].wrapping_sub(off4);
    hs!(spgemm(
        handle,
        opA,
        opB,
        alpha,
        matA,
        matB,
        matC,
        computeType,
        alg,
        rocsparse_spgemm_stage_numeric,
        &mut size,
        g.buf(4).wrapping_add(off4).cast()
    ));
    let one = or_ret!(unsafe { one(handle, computeType, device_one.cast()) });
    hs!(identity(handle, &c, indices.cast()));
    hs!(axpby(handle, &c, one, beta, indices.cast(), values.cast()));
    hs!(crate::thin::hipsparseCsrSetPointers(matC, c.row_ptr, c.col_ind, c.val));
    HIPSPARSE_STATUS_SUCCESS
}

/// `hipsparseSpSVDescr` / `hipsparseSpSMDescr`: the buffer the analysis ran in, which the solve uses.
#[derive(Default)]
pub struct SpTrsv {
    buffer: usize,
}

pub unsafe fn hipsparseSpSV_createDescr(descr: *mut hipsparseSpSVDescr_t) -> Status {
    unsafe { *descr = Box::into_raw(Box::<SpTrsv>::default()).cast() };
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSpSV_destroyDescr(descr: hipsparseSpSVDescr_t) -> Status {
    if !descr.is_null() {
        // SAFETY: made by hipsparseSpSV_createDescr, not used again.
        drop(unsafe { Box::from_raw(descr.cast::<SpTrsv>()) });
    }
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSpSV_analysis(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    x: hipsparseConstDnVecDescr_t,
    y: hipsparseDnVecDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpSVAlg_t::Type,
    spsvDescr: hipsparseSpSVDescr_t,
    externalBuffer: *mut c_void,
) -> Status {
    if spsvDescr.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    roc!(rocsparse_spsv(
        handle.cast(),
        op(opA),
        alpha,
        const_spmat(matA.cast()),
        x.cast(),
        y.cast(),
        dtype(computeType),
        spsv_alg(alg),
        rocsparse_spsv_stage_::rocsparse_spsv_stage_preprocess,
        nul(),
        externalBuffer
    ));
    unsafe { (*spsvDescr.cast::<SpTrsv>()).buffer = externalBuffer as usize };
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSpSV_solve(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    x: hipsparseConstDnVecDescr_t,
    y: hipsparseDnVecDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpSVAlg_t::Type,
    spsvDescr: hipsparseSpSVDescr_t,
) -> Status {
    if spsvDescr.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let buffer = unsafe { (*spsvDescr.cast::<SpTrsv>()).buffer } as *mut c_void;
    st(unsafe {
        rocsparse_spsv(
            handle.cast(),
            op(opA),
            alpha,
            const_spmat(matA.cast()),
            x.cast(),
            y.cast(),
            dtype(computeType),
            spsv_alg(alg),
            rocsparse_spsv_stage_::rocsparse_spsv_stage_compute,
            nul(),
            buffer,
        )
    })
}

pub unsafe fn hipsparseSpSM_createDescr(descr: *mut hipsparseSpSMDescr_t) -> Status {
    unsafe { *descr = Box::into_raw(Box::<SpTrsv>::default()).cast() };
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSpSM_destroyDescr(descr: hipsparseSpSMDescr_t) -> Status {
    if !descr.is_null() {
        // SAFETY: made by hipsparseSpSM_createDescr, not used again.
        drop(unsafe { Box::from_raw(descr.cast::<SpTrsv>()) });
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// rocSPARSE's buffer size, at least 4 bytes.
pub unsafe fn hipsparseSpSM_bufferSize(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstDnMatDescr_t,
    matC: hipsparseDnMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpSMAlg_t::Type,
    spsmDescr: hipsparseSpSMDescr_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    if spsmDescr.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    roc!(rocsparse_spsm(
        handle.cast(),
        op(opA),
        op(opB),
        alpha,
        const_spmat(matA.cast()),
        matB.cast(),
        matC.cast(),
        dtype(computeType),
        spsm_alg(alg),
        rocsparse_spsm_stage_::rocsparse_spsm_stage_buffer_size,
        pBufferSizeInBytes,
        nul()
    ));
    unsafe { *pBufferSizeInBytes = (*pBufferSizeInBytes).max(size_of::<i32>()) };
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSpSM_analysis(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstDnMatDescr_t,
    matC: hipsparseDnMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpSMAlg_t::Type,
    spsmDescr: hipsparseSpSMDescr_t,
    externalBuffer: *mut c_void,
) -> Status {
    if spsmDescr.is_null() || externalBuffer.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    roc!(rocsparse_spsm(
        handle.cast(),
        op(opA),
        op(opB),
        alpha,
        const_spmat(matA.cast()),
        matB.cast(),
        matC.cast(),
        dtype(computeType),
        spsm_alg(alg),
        rocsparse_spsm_stage_::rocsparse_spsm_stage_preprocess,
        nul(),
        externalBuffer
    ));
    unsafe { (*spsmDescr.cast::<SpTrsv>()).buffer = externalBuffer as usize };
    HIPSPARSE_STATUS_SUCCESS
}

/// The solve in the buffer the analysis ran in (`externalBuffer` is not used, as in ROCm's hipSPARSE).
pub unsafe fn hipsparseSpSM_solve(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstDnMatDescr_t,
    matC: hipsparseDnMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpSMAlg_t::Type,
    spsmDescr: hipsparseSpSMDescr_t,
    externalBuffer: *mut c_void,
) -> Status {
    let _ = externalBuffer;
    if spsmDescr.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let buffer = unsafe { (*spsmDescr.cast::<SpTrsv>()).buffer } as *mut c_void;
    st(unsafe {
        rocsparse_spsm(
            handle.cast(),
            op(opA),
            op(opB),
            alpha,
            const_spmat(matA.cast()),
            matB.cast(),
            matC.cast(),
            dtype(computeType),
            spsm_alg(alg),
            rocsparse_spsm_stage_::rocsparse_spsm_stage_compute,
            nul(),
            buffer,
        )
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn hipsparseSpSM_solve_ex(
    handle: hipsparseHandle_t,
    op_a: hipsparseOperation_t::Type,
    op_b: hipsparseOperation_t::Type,
    alpha: *const c_void,
    mat_a: hipsparseConstSpMatDescr_t,
    mat_b: hipsparseConstDnMatDescr_t,
    mat_c: hipsparseDnMatDescr_t,
    compute_type: hipDataType::Type,
    alg: hipsparseSpSMAlg_t::Type,
    descr: hipsparseSpSMDescr_t,
) -> Status {
    crate::entry::call_on("hipsparseSpSM_solve_ex", handle.cast(), || unsafe {
        hipsparseSpSM_solve(handle, op_a, op_b, alpha, mat_a, mat_b, mat_c, compute_type, alg, descr, nul())
    })
}

/// The conversion; rocSPARSE's buffer size argument is given only with a buffer.
pub unsafe fn hipsparseDenseToSparse_convert(
    handle: hipsparseHandle_t,
    matA: hipsparseConstDnMatDescr_t,
    matB: hipsparseSpMatDescr_t,
    alg: hipsparseDenseToSparseAlg_t::Type,
    externalBuffer: *mut c_void,
) -> Status {
    let mut size = 4usize;
    let size = if externalBuffer.is_null() { std::ptr::null_mut() } else { &raw mut size };
    st(unsafe {
        rocsparse_dense_to_sparse(handle.cast(), matA.cast(), spmat(matB.cast()), dn2sp_alg(alg), size, externalBuffer)
    })
}
