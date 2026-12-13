//! The conversions and products hipSPARSE writes on several rocSPARSE calls (`amd_detail/conversion/`, `extra/`,
//! `level3/hipsparse_gemmi.cpp`): csr2csc and its Ex2 form, csr2csru / csru2csr through a kept permutation, hyb2csr,
//! gebsr2gebsr's buffer size, csrgeam2's, csrgemm through csrgemm with alpha 1, and gemmi.
#![allow(non_snake_case, unused_variables, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::auxiliary::Csru2csrInfo;
use crate::rocsparse::*;
use crate::util::*;
use std::ffi::{c_int, c_void};
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::rocsparse_indextype_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_sparse_to_sparse_stage_::*;
use zlocm_sparse_sys::hipDataType::*;
use zlocm_sparse_sys::hipsparseIndexBase_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

macro_rules! csr2csc {
    ($($hip:ident, $t:ty, $roc:ident;)*) => {$(
        /// rocSPARSE's csr2csc in a buffer of its own, then a sync of the stream (cuSPARSE's csr2csc blocks).
        pub unsafe fn $hip(
            handle: hipsparseHandle_t,
            m: c_int,
            n: c_int,
            nnz: c_int,
            csrSortedVal: *const $t,
            csrSortedRowPtr: *const c_int,
            csrSortedColInd: *const c_int,
            cscSortedVal: *mut $t,
            cscSortedRowInd: *mut c_int,
            cscSortedColPtr: *mut c_int,
            copyValues: hipsparseAction_t::Type,
            idxBase: hipsparseIndexBase_t::Type,
        ) -> Status {
            let mut size = 0;
            roc!(rocsparse_csr2csc_buffer_size(
                handle.cast(), m, n, nnz, csrSortedRowPtr, csrSortedColInd, action(copyValues), &mut size
            ));
            let buffer = or_ret!(malloc(size));
            let stream = match get_stream(handle) {
                Ok(s) => s,
                Err(s) => {
                    hip!(free(buffer));
                    return s;
                }
            };
            let status = st(unsafe {
                $roc(
                    handle.cast(),
                    m,
                    n,
                    nnz,
                    csrSortedVal.cast(),
                    csrSortedRowPtr,
                    csrSortedColInd,
                    cscSortedVal.cast(),
                    cscSortedRowInd,
                    cscSortedColPtr,
                    action(copyValues),
                    base(idxBase),
                    buffer,
                )
            });
            hip!(free(buffer));
            hip!(sync(stream));
            status
        }
    )*};
}

csr2csc! {
    hipsparseScsr2csc, f32, rocsparse_scsr2csc;
    hipsparseDcsr2csc, f64, rocsparse_dcsr2csc;
    hipsparseCcsr2csc, hipComplex, rocsparse_ccsr2csc;
    hipsparseZcsr2csc, hipDoubleComplex, rocsparse_zcsr2csc;
}

/// The int8 CSR and CSC descriptors csr2cscEx2 converts between through rocSPARSE's sparse-to-sparse conversion.
unsafe fn int8_descrs(
    m: c_int,
    n: c_int,
    nnz: c_int,
    csrVal: *const c_void,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    cscVal: *mut c_void,
    cscColPtr: *mut c_int,
    cscRowInd: *mut c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Result<(rocsparse_const_spmat_descr, rocsparse_spmat_descr, rocsparse_sparse_to_sparse_descr), Status> {
    let wrap = |s| match st(s) {
        HIPSPARSE_STATUS_SUCCESS => Ok(()),
        s => Err(s),
    };
    let mut source = std::ptr::null();
    wrap(unsafe {
        rocsparse_create_const_csr_descr(
            &mut source,
            m as i64,
            n as i64,
            nnz as i64,
            csrRowPtr.cast(),
            csrColInd.cast(),
            csrVal,
            rocsparse_indextype_i32,
            rocsparse_indextype_i32,
            base(idxBase),
            rocsparse_datatype_i8_r,
        )
    })?;
    let mut target = std::ptr::null_mut();
    wrap(unsafe {
        rocsparse_create_csc_descr(
            &mut target,
            m as i64,
            n as i64,
            nnz as i64,
            cscColPtr.cast(),
            cscRowInd.cast(),
            cscVal,
            rocsparse_indextype_i32,
            rocsparse_indextype_i32,
            base(idxBase),
            rocsparse_datatype_i8_r,
        )
    })?;
    let mut descr = std::ptr::null_mut();
    wrap(unsafe {
        rocsparse_create_sparse_to_sparse_descr(
            &mut descr,
            source,
            target,
            rocsparse_sparse_to_sparse_alg_::rocsparse_sparse_to_sparse_alg_default,
        )
    })?;
    Ok((source, target, descr))
}

/// rocSPARSE's csr2csc buffer size for the four float types; for int8 the larger of the sparse-to-sparse stages'.
pub unsafe fn hipsparseCsr2cscEx2_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    csrVal: *const c_void,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    cscVal: *mut c_void,
    cscColPtr: *mut c_int,
    cscRowInd: *mut c_int,
    valType: hipDataType::Type,
    copyValues: hipsparseAction_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    alg: hipsparseCsr2CscAlg_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    let _ = alg;
    match valType {
        HIP_R_32F | HIP_R_64F | HIP_C_32F | HIP_C_64F => st(unsafe {
            rocsparse_csr2csc_buffer_size(
                handle.cast(),
                m,
                n,
                nnz,
                csrRowPtr,
                csrColInd,
                action(copyValues),
                pBufferSizeInBytes,
            )
        }),
        HIP_R_8I => {
            let (source, target, descr) = or_ret!(unsafe {
                int8_descrs(m, n, nnz, csrVal, csrRowPtr, csrColInd, cscVal, cscColPtr, cscRowInd, idxBase)
            });
            let (mut analysis, mut compute) = (0, 0);
            let h = handle.cast();
            roc!(rocsparse_sparse_to_sparse_buffer_size(
                h,
                descr,
                source,
                target,
                rocsparse_sparse_to_sparse_stage_analysis,
                &mut analysis
            ));
            roc!(rocsparse_sparse_to_sparse_buffer_size(
                h,
                descr,
                source,
                target,
                rocsparse_sparse_to_sparse_stage_compute,
                &mut compute
            ));
            unsafe { *pBufferSizeInBytes = analysis.max(compute) };
            roc!(rocsparse_destroy_spmat_descr(source));
            roc!(rocsparse_destroy_spmat_descr(target));
            roc!(rocsparse_destroy_sparse_to_sparse_descr(descr));
            HIPSPARSE_STATUS_SUCCESS
        }
        _ => HIPSPARSE_STATUS_NOT_SUPPORTED,
    }
}

/// rocSPARSE's csr2csc of the value type in the caller's buffer, without a sync; int8 through sparse-to-sparse.
pub unsafe fn hipsparseCsr2cscEx2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    csrVal: *const c_void,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    cscVal: *mut c_void,
    cscColPtr: *mut c_int,
    cscRowInd: *mut c_int,
    valType: hipDataType::Type,
    copyValues: hipsparseAction_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    alg: hipsparseCsr2CscAlg_t::Type,
    buffer: *mut c_void,
) -> Status {
    let _ = alg;
    let h = handle.cast();
    let (a, b) = (action(copyValues), base(idxBase));
    macro_rules! typed {
        ($roc:ident) => {
            st(unsafe {
                $roc(
                    h,
                    m,
                    n,
                    nnz,
                    csrVal.cast(),
                    csrRowPtr,
                    csrColInd,
                    cscVal.cast(),
                    cscRowInd,
                    cscColPtr,
                    a,
                    b,
                    buffer,
                )
            })
        };
    }
    match valType {
        HIP_R_32F => typed!(rocsparse_scsr2csc),
        HIP_R_64F => typed!(rocsparse_dcsr2csc),
        HIP_C_32F => typed!(rocsparse_ccsr2csc),
        HIP_C_64F => typed!(rocsparse_zcsr2csc),
        HIP_R_8I => {
            let (source, target, descr) = or_ret!(unsafe {
                int8_descrs(m, n, nnz, csrVal, csrRowPtr, csrColInd, cscVal, cscColPtr, cscRowInd, idxBase)
            });
            for stage in [rocsparse_sparse_to_sparse_stage_analysis, rocsparse_sparse_to_sparse_stage_compute] {
                let mut size = 0;
                roc!(rocsparse_sparse_to_sparse_buffer_size(h, descr, source, target, stage, &mut size));
                roc!(rocsparse_sparse_to_sparse(h, descr, source, target, stage, size, buffer));
            }
            roc!(rocsparse_destroy_spmat_descr(source));
            roc!(rocsparse_destroy_spmat_descr(target));
            roc!(rocsparse_destroy_sparse_to_sparse_descr(descr));
            HIPSPARSE_STATUS_SUCCESS
        }
        _ => HIPSPARSE_STATUS_NOT_SUPPORTED,
    }
}

/// The argument checks csr2csru and csru2csr share: `Some(status)` to return.
fn csru_checks(handle: hipsparseHandle_t, m: c_int, n: c_int, nnz: c_int) -> Option<Status> {
    if handle.is_null() || m < 0 || n < 0 || nnz < 0 {
        return Some(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    if m == 0 || n == 0 || nnz == 0 {
        return Some(if nnz != 0 { HIPSPARSE_STATUS_INVALID_VALUE } else { HIPSPARSE_STATUS_SUCCESS });
    }
    None
}

macro_rules! csru {
    ($($csr2csru:ident, $bsize:ident, $csru2csr:ident, $t:ty, $sctr:path, $gthr:path;)*) => {$(
        /// Unsorts the columns and values by the permutation csru2csr kept: `buffer[P] = x`, copied back.
        pub unsafe fn $csr2csru(
            handle: hipsparseHandle_t,
            m: c_int,
            n: c_int,
            nnz: c_int,
            descrA: hipsparseMatDescr_t,
            csrVal: *mut $t,
            csrRowPtr: *const c_int,
            csrColInd: *mut c_int,
            info: csru2csrInfo_t,
            pBuffer: *mut c_void,
        ) -> Status {
            if let Some(s) = csru_checks(handle, m, n, nnz) {
                return s;
            }
            if descrA.is_null() || csrVal.is_null() || csrRowPtr.is_null() || csrColInd.is_null() || info.is_null()
                || pBuffer.is_null()
            {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            // SAFETY: made by hipsparseCreateCsru2csrInfo.
            let info = unsafe { &*info.cast::<Csru2csrInfo>() };
            if info.p.is_null() || info.size != nnz {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            let stream = or_ret!(get_stream(handle));
            roc!(rocsparse_isctr(
                handle.cast(), nnz, csrColInd, info.p, pBuffer.cast(),
                rocsparse_index_base_::rocsparse_index_base_zero
            ));
            hip!(unsafe { memcpy_async(csrColInd.cast(), pBuffer, size_of::<c_int>() * nnz as usize, stream) });
            hs!($sctr(handle, nnz, csrVal, info.p, pBuffer.cast(), HIPSPARSE_INDEX_BASE_ZERO));
            hip!(unsafe { memcpy_async(csrVal.cast(), pBuffer, size_of::<$t>() * nnz as usize, stream) });
            HIPSPARSE_STATUS_SUCCESS
        }

        /// csrsort's buffer size, at least the `nnz` values (4 bytes for an empty matrix).
        pub unsafe fn $bsize(
            handle: hipsparseHandle_t,
            m: c_int,
            n: c_int,
            nnz: c_int,
            csrVal: *mut $t,
            csrRowPtr: *const c_int,
            csrColInd: *mut c_int,
            info: csru2csrInfo_t,
            pBufferSizeInBytes: *mut usize,
        ) -> Status {
            if handle.is_null() || m < 0 || n < 0 || nnz < 0 {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            if m == 0 || n == 0 || nnz == 0 {
                if nnz != 0 || pBufferSizeInBytes.is_null() {
                    return HIPSPARSE_STATUS_INVALID_VALUE;
                }
                unsafe { *pBufferSizeInBytes = 4 };
                return HIPSPARSE_STATUS_SUCCESS;
            }
            if csrVal.is_null() || csrRowPtr.is_null() || csrColInd.is_null() || info.is_null()
                || pBufferSizeInBytes.is_null()
            {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            hs!(crate::thin::hipsparseXcsrsort_bufferSizeExt(
                handle, m, n, nnz, csrRowPtr, csrColInd, pBufferSizeInBytes
            ));
            let min = nnz as usize * size_of::<$t>();
            unsafe { *pBufferSizeInBytes = (*pBufferSizeInBytes).max(min) };
            HIPSPARSE_STATUS_SUCCESS
        }

        /// Sorts the columns of each row by an identity permutation (kept in `info`), then the values by it.
        pub unsafe fn $csru2csr(
            handle: hipsparseHandle_t,
            m: c_int,
            n: c_int,
            nnz: c_int,
            descrA: hipsparseMatDescr_t,
            csrVal: *mut $t,
            csrRowPtr: *const c_int,
            csrColInd: *mut c_int,
            info: csru2csrInfo_t,
            pBuffer: *mut c_void,
        ) -> Status {
            if let Some(s) = csru_checks(handle, m, n, nnz) {
                return s;
            }
            if descrA.is_null() || csrVal.is_null() || csrRowPtr.is_null() || csrColInd.is_null() || info.is_null()
                || pBuffer.is_null()
            {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            // SAFETY: made by hipsparseCreateCsru2csrInfo.
            let info = unsafe { &mut *info.cast::<Csru2csrInfo>() };
            if !info.p.is_null() && info.size != nnz {
                hip!(free(info.p.cast()));
                info.p = std::ptr::null_mut();
                info.size = 0;
            }
            if info.p.is_null() {
                info.p = or_ret!(malloc(size_of::<c_int>() * nnz as usize)).cast();
                info.size = nnz;
            }
            use crate::thin::*;
            hs!(hipsparseCreateIdentityPermutation(handle, nnz, info.p));
            hs!(hipsparseXcsrsort(handle, m, n, nnz, descrA, csrRowPtr, csrColInd, info.p, pBuffer));
            hs!($gthr(handle, nnz, csrVal, pBuffer.cast(), info.p, HIPSPARSE_INDEX_BASE_ZERO));
            let stream = or_ret!(get_stream(handle));
            hip!(unsafe { memcpy_async(csrVal.cast(), pBuffer, size_of::<$t>() * nnz as usize, stream) });
            HIPSPARSE_STATUS_SUCCESS
        }
    )*};
}

csru! {
    hipsparseScsr2csru, hipsparseScsru2csr_bufferSizeExt, hipsparseScsru2csr, f32,
        crate::thin::hipsparseSsctr, crate::thin::hipsparseSgthr;
    hipsparseDcsr2csru, hipsparseDcsru2csr_bufferSizeExt, hipsparseDcsru2csr, f64,
        crate::thin::hipsparseDsctr, crate::thin::hipsparseDgthr;
    hipsparseCcsr2csru, hipsparseCcsru2csr_bufferSizeExt, hipsparseCcsru2csr, hipComplex,
        crate::thin::hipsparseCsctr, crate::thin::hipsparseCgthr;
    hipsparseZcsr2csru, hipsparseZcsru2csr_bufferSizeExt, hipsparseZcsru2csr, hipDoubleComplex,
        crate::thin::hipsparseZsctr, crate::thin::hipsparseZgthr;
}

macro_rules! hyb2csr {
    ($($hip:ident, $t:ty, $roc:ident;)*) => {$(
        /// rocSPARSE's hyb2csr in a buffer of its own.
        pub unsafe fn $hip(
            handle: hipsparseHandle_t,
            descrA: hipsparseMatDescr_t,
            hybA: hipsparseHybMat_t,
            csrSortedValA: *mut $t,
            csrSortedRowPtrA: *mut c_int,
            csrSortedColIndA: *mut c_int,
        ) -> Status {
            let mut size = 0;
            roc!(rocsparse_hyb2csr_buffer_size(
                handle.cast(), descrA.cast(), hybA.cast(), csrSortedRowPtrA, &mut size
            ));
            let buffer = or_ret!(malloc(size));
            let status = st(unsafe {
                $roc(
                    handle.cast(),
                    descrA.cast(),
                    hybA.cast(),
                    csrSortedValA.cast(),
                    csrSortedRowPtrA,
                    csrSortedColIndA,
                    buffer,
                )
            });
            hip!(free(buffer));
            status
        }
    )*};
}

hyb2csr! {
    hipsparseShyb2csr, f32, rocsparse_shyb2csr;
    hipsparseDhyb2csr, f64, rocsparse_dhyb2csr;
    hipsparseChyb2csr, hipComplex, rocsparse_chyb2csr;
    hipsparseZhyb2csr, hipDoubleComplex, rocsparse_zhyb2csr;
}

macro_rules! gebsr2gebsr_size {
    ($($hip:ident, $t:ty, $roc:ident;)*) => {$(
        /// rocSPARSE's buffer size, narrowed to `int`.
        pub unsafe fn $hip(
            handle: hipsparseHandle_t,
            dirA: hipsparseDirection_t::Type,
            mb: c_int,
            nb: c_int,
            nnzb: c_int,
            descrA: hipsparseMatDescr_t,
            bsrValA: *const $t,
            bsrRowPtrA: *const c_int,
            bsrColIndA: *const c_int,
            rowBlockDimA: c_int,
            colBlockDimA: c_int,
            rowBlockDimC: c_int,
            colBlockDimC: c_int,
            pBufferSizeInBytes: *mut c_int,
        ) -> Status {
            let mut size = 0usize;
            let p = if pBufferSizeInBytes.is_null() { std::ptr::null_mut() } else { &raw mut size };
            roc!($roc(
                handle.cast(),
                dir(dirA),
                mb,
                nb,
                nnzb,
                descrA.cast(),
                bsrValA.cast(),
                bsrRowPtrA,
                bsrColIndA,
                rowBlockDimA,
                colBlockDimA,
                rowBlockDimC,
                colBlockDimC,
                p
            ));
            if !pBufferSizeInBytes.is_null() {
                unsafe { *pBufferSizeInBytes = size as c_int };
            }
            HIPSPARSE_STATUS_SUCCESS
        }
    )*};
}

gebsr2gebsr_size! {
    hipsparseSgebsr2gebsr_bufferSize, f32, rocsparse_sgebsr2gebsr_buffer_size;
    hipsparseDgebsr2gebsr_bufferSize, f64, rocsparse_dgebsr2gebsr_buffer_size;
    hipsparseCgebsr2gebsr_bufferSize, hipComplex, rocsparse_cgebsr2gebsr_buffer_size;
    hipsparseZgebsr2gebsr_bufferSize, hipDoubleComplex, rocsparse_zgebsr2gebsr_buffer_size;
}

macro_rules! csrgeam2_size {
    ($($hip:ident, $t:ty;)*) => {$(
        /// 4 bytes: rocSPARSE's csrgeam needs no buffer (and nothing is checked).
        pub unsafe fn $hip(
            handle: hipsparseHandle_t,
            m: c_int,
            n: c_int,
            alpha: *const $t,
            descrA: hipsparseMatDescr_t,
            nnzA: c_int,
            csrSortedValA: *const $t,
            csrSortedRowPtrA: *const c_int,
            csrSortedColIndA: *const c_int,
            beta: *const $t,
            descrB: hipsparseMatDescr_t,
            nnzB: c_int,
            csrSortedValB: *const $t,
            csrSortedRowPtrB: *const c_int,
            csrSortedColIndB: *const c_int,
            descrC: hipsparseMatDescr_t,
            csrSortedValC: *const $t,
            csrSortedRowPtrC: *const c_int,
            csrSortedColIndC: *const c_int,
            pBufferSizeInBytes: *mut usize,
        ) -> Status {
            unsafe { *pBufferSizeInBytes = 4 };
            HIPSPARSE_STATUS_SUCCESS
        }
    )*};
}

csrgeam2_size! {
    hipsparseScsrgeam2_bufferSizeExt, f32;
    hipsparseDcsrgeam2_bufferSizeExt, f64;
    hipsparseCcsrgeam2_bufferSizeExt, hipComplex;
    hipsparseZcsrgeam2_bufferSizeExt, hipDoubleComplex;
}

/// An alpha of 1 for csrgemm in the handle's pointer mode: on the host, or in device memory of its own
/// (`hipMalloc` + `hipMemcpy`, as ROCm's hipSPARSE).
struct Alpha<T: Copy> {
    host: Box<T>,
    device: *mut c_void,
}

impl<T: Copy> Alpha<T> {
    fn new(handle: hipsparseHandle_t, one: T) -> Result<(Self, rocsparse_pointer_mode), Status> {
        let mode = pointer_mode(handle)?;
        let mut a = Alpha { host: Box::new(one), device: std::ptr::null_mut() };
        if mode != rocsparse_pointer_mode_::rocsparse_pointer_mode_host {
            a.device = malloc(size_of::<T>())?;
            // SAFETY: the allocation holds one `T`.
            unsafe { memcpy(a.device, (&raw const *a.host).cast(), size_of::<T>()) }?;
        }
        Ok((a, mode))
    }

    fn ptr(&self) -> *const c_void {
        if self.device.is_null() { (&raw const *self.host).cast() } else { self.device }
    }

    /// `free(alpha)` or `hipFree(alpha)`.
    fn release(self) -> Result<(), Status> {
        free(self.device)
    }
}

/// `rocsparse_mat_info` destroyed on every way out of csrgemm (ROCm's hipSPARSE destroys it on each).
struct Info(rocsparse_mat_info);

impl Drop for Info {
    fn drop(&mut self) {
        // SAFETY: made by rocsparse_create_mat_info.
        unsafe { rocsparse_destroy_mat_info(self.0) };
    }
}

/// C's row pointers and nnz of `op(A) * op(B)`: rocSPARSE's csrgemm with alpha 1 (double complex, as ROCm's
/// hipSPARSE takes it for the buffer size) and no D.
pub unsafe fn hipsparseXcsrgemmNnz(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrRowPtrC: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
) -> Status {
    let mut info = std::ptr::null_mut();
    roc!(rocsparse_create_mat_info(&mut info));
    let info = Info(info);
    let (alpha, _) = or_ret!(Alpha::new(handle, [1.0f64, 0.0]));
    let mut size = 0;
    let status = st(unsafe {
        rocsparse_zcsrgemm_buffer_size(
            handle.cast(),
            op(transA),
            op(transB),
            m,
            n,
            k,
            alpha.ptr().cast(),
            descrA.cast(),
            nnzA,
            csrRowPtrA,
            csrColIndA,
            descrB.cast(),
            nnzB,
            csrRowPtrB,
            csrColIndB,
            nul(),
            nul(),
            0,
            nul(),
            nul(),
            info.0,
            &mut size,
        )
    });
    if status != HIPSPARSE_STATUS_SUCCESS {
        hip!(alpha.release());
        return status;
    }
    let buffer = or_ret!(malloc(size));
    let status = st(unsafe {
        rocsparse_csrgemm_nnz(
            handle.cast(),
            op(transA),
            op(transB),
            m,
            n,
            k,
            descrA.cast(),
            nnzA,
            csrRowPtrA,
            csrColIndA,
            descrB.cast(),
            nnzB,
            csrRowPtrB,
            csrColIndB,
            nul(),
            0,
            nul(),
            nul(),
            descrC.cast(),
            csrRowPtrC,
            nnzTotalDevHostPtr,
            info.0,
            buffer,
        )
    });
    hip!(alpha.release());
    hip!(free(buffer));
    status
}

macro_rules! csrgemm {
    ($($hip:ident, $t:ty, $one:expr, $size:ident, $roc:ident;)*) => {$(
        /// rocSPARSE's csrgemm with alpha 1 (in the handle's pointer mode) and no D, in a buffer of its own.
        pub unsafe fn $hip(
            handle: hipsparseHandle_t,
            transA: hipsparseOperation_t::Type,
            transB: hipsparseOperation_t::Type,
            m: c_int,
            n: c_int,
            k: c_int,
            descrA: hipsparseMatDescr_t,
            nnzA: c_int,
            csrValA: *const $t,
            csrRowPtrA: *const c_int,
            csrColIndA: *const c_int,
            descrB: hipsparseMatDescr_t,
            nnzB: c_int,
            csrValB: *const $t,
            csrRowPtrB: *const c_int,
            csrColIndB: *const c_int,
            descrC: hipsparseMatDescr_t,
            csrValC: *mut $t,
            csrRowPtrC: *const c_int,
            csrColIndC: *mut c_int,
        ) -> Status {
            let mut info = std::ptr::null_mut();
            roc!(rocsparse_create_mat_info(&mut info));
            let info = Info(info);
            let (alpha, _) = or_ret!(Alpha::new(handle, $one));
            let mut size = 0;
            let status = st(unsafe {
                $size(
                    handle.cast(), op(transA), op(transB), m, n, k, alpha.ptr().cast(), descrA.cast(), nnzA,
                    csrRowPtrA, csrColIndA, descrB.cast(), nnzB, csrRowPtrB, csrColIndB, nul(), nul(), 0, nul(),
                    nul(), info.0, &mut size,
                )
            });
            if status != HIPSPARSE_STATUS_SUCCESS {
                hip!(alpha.release());
                return status;
            }
            let buffer = or_ret!(malloc(size));
            let status = st(unsafe {
                $roc(
                    handle.cast(), op(transA), op(transB), m, n, k, alpha.ptr().cast(), descrA.cast(), nnzA,
                    csrValA.cast(), csrRowPtrA, csrColIndA, descrB.cast(), nnzB, csrValB.cast(), csrRowPtrB,
                    csrColIndB, nul(), nul(), 0, nul(), nul(), nul(), descrC.cast(), csrValC.cast(), csrRowPtrC,
                    csrColIndC, info.0, buffer,
                )
            });
            hip!(alpha.release());
            hip!(free(buffer));
            status
        }
    )*};
}

csrgemm! {
    hipsparseScsrgemm, f32, 1.0f32, rocsparse_scsrgemm_buffer_size, rocsparse_scsrgemm;
    hipsparseDcsrgemm, f64, 1.0f64, rocsparse_dcsrgemm_buffer_size, rocsparse_dcsrgemm;
    hipsparseCcsrgemm, hipComplex, [1.0f32, 0.0], rocsparse_ccsrgemm_buffer_size, rocsparse_ccsrgemm;
    hipsparseZcsrgemm, hipDoubleComplex, [1.0f64, 0.0], rocsparse_zcsrgemm_buffer_size, rocsparse_zcsrgemm;
}

macro_rules! gemmi {
    ($($hip:ident, $t:ty, $roc:ident;)*) => {$(
        /// rocSPARSE's gemmi of `A * B` with B transposed from CSC (as CSR), under a default matrix descriptor.
        pub unsafe fn $hip(
            handle: hipsparseHandle_t,
            m: c_int,
            n: c_int,
            k: c_int,
            nnz: c_int,
            alpha: *const $t,
            A: *const $t,
            lda: c_int,
            cscValB: *const $t,
            cscColPtrB: *const c_int,
            cscRowIndB: *const c_int,
            beta: *const $t,
            C: *mut $t,
            ldc: c_int,
        ) -> Status {
            let mut descr = std::ptr::null_mut();
            roc!(rocsparse_create_mat_descr(&mut descr));
            let status = st(unsafe {
                $roc(
                    handle.cast(), rocsparse_operation_none, rocsparse_operation_transpose, m, n, k, nnz,
                    alpha.cast(), A.cast(), lda, descr, cscValB.cast(), cscColPtrB, cscRowIndB, beta.cast(),
                    C.cast(), ldc,
                )
            });
            if status != HIPSPARSE_STATUS_SUCCESS {
                unsafe { rocsparse_destroy_mat_descr(descr) };
                return status;
            }
            roc!(rocsparse_destroy_mat_descr(descr));
            HIPSPARSE_STATUS_SUCCESS
        }
    )*};
}

gemmi! {
    hipsparseSgemmi, f32, rocsparse_sgemmi;
    hipsparseDgemmi, f64, rocsparse_dgemmi;
    hipsparseCgemmi, hipComplex, rocsparse_cgemmi;
    hipsparseZgemmi, hipDoubleComplex, rocsparse_zgemmi;
}
