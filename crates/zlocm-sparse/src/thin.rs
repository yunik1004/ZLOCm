//! The hipSPARSE functions that are one rocSPARSE call (ROCm 7.2.4's `amd_detail/`, file by file): the arguments
//! converted as hipSPARSE converts them (`util`), its handles and descriptors passed as rocSPARSE's, and the status
//! converted back; where hipSPARSE syncs the stream around the call (level-1 dots, analyses, zero pivots) or narrows
//! a buffer size to `int`, so do these.
#![allow(
    non_snake_case,
    unused_variables,
    clippy::missing_safety_doc,
    clippy::too_many_arguments,
    clippy::unnecessary_cast
)]

use crate::auxiliary::{const_spmat, spmat};
use crate::rocsparse::*;
use crate::util::{self as u, *};
use std::ffi::{c_int, c_void};
use zlocm_rocsparse_sys::rocsparse_analysis_policy_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_solve_policy_::*;
use zlocm_rocsparse_sys::rocsparse_spmm_stage_::*;
use zlocm_rocsparse_sys::rocsparse_spsv_stage_::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::{hipStream_t, *};

// conversion/hipsparse_bsr2csr.cpp
// conversion/hipsparse_bsr2csr.cpp

pub unsafe fn hipsparseSbsr2csr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f32,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f32,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_sbsr2csr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseDbsr2csr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f64,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f64,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_dbsr2csr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseCbsr2csr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut hipComplex,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_cbsr2csr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseZbsr2csr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipDoubleComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut hipDoubleComplex,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_zbsr2csr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

// conversion/hipsparse_coo2csr.cpp

pub unsafe fn hipsparseXcoo2csr(
    handle: hipsparseHandle_t,
    cooRowInd: *const c_int,
    nnz: c_int,
    m: c_int,
    csrRowPtr: *mut c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_coo2csr(handle as _, cooRowInd as _, nnz as _, m as _, csrRowPtr as _, u::base(idxBase as _))
    })
}

// conversion/hipsparse_coosort.cpp

pub unsafe fn hipsparseXcoosort_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    cooRows: *const c_int,
    cooCols: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_coosort_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnz as _,
            cooRows as _,
            cooCols as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseXcoosortByRow(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    cooRows: *mut c_int,
    cooCols: *mut c_int,
    P: *mut c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_coosort_by_row(
            handle as _,
            m as _,
            n as _,
            nnz as _,
            cooRows as _,
            cooCols as _,
            P as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseXcoosortByColumn(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    cooRows: *mut c_int,
    cooCols: *mut c_int,
    P: *mut c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_coosort_by_column(
            handle as _,
            m as _,
            n as _,
            nnz as _,
            cooRows as _,
            cooCols as _,
            P as _,
            pBuffer as _,
        )
    })
}

// conversion/hipsparse_create_identity_permutation.cpp

pub unsafe fn hipsparseCreateIdentityPermutation(handle: hipsparseHandle_t, n: c_int, p: *mut c_int) -> Status {
    st(unsafe { rocsparse_create_identity_permutation(handle as _, n as _, p as _) })
}

// conversion/hipsparse_csc2dense.cpp

pub unsafe fn hipsparseScsc2dense(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    cscVal: *const f32,
    cscRowInd: *const c_int,
    cscColPtr: *const c_int,
    A: *mut f32,
    ld: c_int,
) -> Status {
    st(unsafe {
        rocsparse_scsc2dense(
            handle as _,
            m as _,
            n as _,
            descr as _,
            cscVal as _,
            cscColPtr as _,
            cscRowInd as _,
            A as _,
            ld as _,
        )
    })
}

pub unsafe fn hipsparseDcsc2dense(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    cscVal: *const f64,
    cscRowInd: *const c_int,
    cscColPtr: *const c_int,
    A: *mut f64,
    ld: c_int,
) -> Status {
    st(unsafe {
        rocsparse_dcsc2dense(
            handle as _,
            m as _,
            n as _,
            descr as _,
            cscVal as _,
            cscColPtr as _,
            cscRowInd as _,
            A as _,
            ld as _,
        )
    })
}

pub unsafe fn hipsparseCcsc2dense(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    cscVal: *const hipComplex,
    cscRowInd: *const c_int,
    cscColPtr: *const c_int,
    A: *mut hipComplex,
    ld: c_int,
) -> Status {
    st(unsafe {
        rocsparse_ccsc2dense(
            handle as _,
            m as _,
            n as _,
            descr as _,
            cscVal as _,
            cscColPtr as _,
            cscRowInd as _,
            A as _,
            ld as _,
        )
    })
}

pub unsafe fn hipsparseZcsc2dense(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    cscVal: *const hipDoubleComplex,
    cscRowInd: *const c_int,
    cscColPtr: *const c_int,
    A: *mut hipDoubleComplex,
    ld: c_int,
) -> Status {
    st(unsafe {
        rocsparse_zcsc2dense(
            handle as _,
            m as _,
            n as _,
            descr as _,
            cscVal as _,
            cscColPtr as _,
            cscRowInd as _,
            A as _,
            ld as _,
        )
    })
}

// conversion/hipsparse_cscsort.cpp

pub unsafe fn hipsparseXcscsort_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    cscColPtr: *const c_int,
    cscRowInd: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_cscsort_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnz as _,
            cscColPtr as _,
            cscRowInd as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseXcscsort(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    cscColPtr: *const c_int,
    cscRowInd: *mut c_int,
    P: *mut c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cscsort(
            handle as _,
            m as _,
            n as _,
            nnz as _,
            descrA as _,
            cscColPtr as _,
            cscRowInd as _,
            P as _,
            pBuffer as _,
        )
    })
}

// conversion/hipsparse_csr2bsr.cpp

pub unsafe fn hipsparseXcsr2bsrNnz(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    blockDim: c_int,
    descrC: hipsparseMatDescr_t,
    bsrRowPtrC: *mut c_int,
    bsrNnzb: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_csr2bsr_nnz(
            handle as _,
            u::dir(dirA as _),
            m as _,
            n as _,
            descrA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            blockDim as _,
            descrC as _,
            bsrRowPtrC as _,
            bsrNnzb as _,
        )
    })
}

pub unsafe fn hipsparseScsr2bsr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    blockDim: c_int,
    descrC: hipsparseMatDescr_t,
    bsrValC: *mut f32,
    bsrRowPtrC: *mut c_int,
    bsrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_scsr2bsr(
            handle as _,
            u::dir(dirA as _),
            m as _,
            n as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            blockDim as _,
            descrC as _,
            bsrValC as _,
            bsrRowPtrC as _,
            bsrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseDcsr2bsr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    blockDim: c_int,
    descrC: hipsparseMatDescr_t,
    bsrValC: *mut f64,
    bsrRowPtrC: *mut c_int,
    bsrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_dcsr2bsr(
            handle as _,
            u::dir(dirA as _),
            m as _,
            n as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            blockDim as _,
            descrC as _,
            bsrValC as _,
            bsrRowPtrC as _,
            bsrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseCcsr2bsr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const hipComplex,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    blockDim: c_int,
    descrC: hipsparseMatDescr_t,
    bsrValC: *mut hipComplex,
    bsrRowPtrC: *mut c_int,
    bsrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_ccsr2bsr(
            handle as _,
            u::dir(dirA as _),
            m as _,
            n as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            blockDim as _,
            descrC as _,
            bsrValC as _,
            bsrRowPtrC as _,
            bsrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseZcsr2bsr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const hipDoubleComplex,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    blockDim: c_int,
    descrC: hipsparseMatDescr_t,
    bsrValC: *mut hipDoubleComplex,
    bsrRowPtrC: *mut c_int,
    bsrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_zcsr2bsr(
            handle as _,
            u::dir(dirA as _),
            m as _,
            n as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            blockDim as _,
            descrC as _,
            bsrValC as _,
            bsrRowPtrC as _,
            bsrColIndC as _,
        )
    })
}

// conversion/hipsparse_csr2coo.cpp

pub unsafe fn hipsparseXcsr2coo(
    handle: hipsparseHandle_t,
    csrRowPtr: *const c_int,
    nnz: c_int,
    m: c_int,
    cooRowInd: *mut c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_csr2coo(handle as _, csrRowPtr as _, nnz as _, m as _, cooRowInd as _, u::base(idxBase as _))
    })
}

// conversion/hipsparse_csr2csr_compress.cpp

pub unsafe fn hipsparseScsr2csr_compress(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrColIndA: *const c_int,
    csrRowPtrA: *const c_int,
    nnzA: c_int,
    nnzPerRow: *const c_int,
    csrValC: *mut f32,
    csrColIndC: *mut c_int,
    csrRowPtrC: *mut c_int,
    tol: f32,
) -> Status {
    st(unsafe {
        rocsparse_scsr2csr_compress(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            nnzA as _,
            nnzPerRow as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            tol as _,
        )
    })
}

pub unsafe fn hipsparseDcsr2csr_compress(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrColIndA: *const c_int,
    csrRowPtrA: *const c_int,
    nnzA: c_int,
    nnzPerRow: *const c_int,
    csrValC: *mut f64,
    csrColIndC: *mut c_int,
    csrRowPtrC: *mut c_int,
    tol: f64,
) -> Status {
    st(unsafe {
        rocsparse_dcsr2csr_compress(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            nnzA as _,
            nnzPerRow as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            tol as _,
        )
    })
}

pub unsafe fn hipsparseCcsr2csr_compress(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const hipComplex,
    csrColIndA: *const c_int,
    csrRowPtrA: *const c_int,
    nnzA: c_int,
    nnzPerRow: *const c_int,
    csrValC: *mut hipComplex,
    csrColIndC: *mut c_int,
    csrRowPtrC: *mut c_int,
    tol: hipComplex,
) -> Status {
    st(unsafe {
        rocsparse_ccsr2csr_compress(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            nnzA as _,
            nnzPerRow as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            rocsparse_float_complex { x: tol.x, y: tol.y },
        )
    })
}

pub unsafe fn hipsparseZcsr2csr_compress(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const hipDoubleComplex,
    csrColIndA: *const c_int,
    csrRowPtrA: *const c_int,
    nnzA: c_int,
    nnzPerRow: *const c_int,
    csrValC: *mut hipDoubleComplex,
    csrColIndC: *mut c_int,
    csrRowPtrC: *mut c_int,
    tol: hipDoubleComplex,
) -> Status {
    st(unsafe {
        rocsparse_zcsr2csr_compress(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            nnzA as _,
            nnzPerRow as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            rocsparse_double_complex { x: tol.x, y: tol.y },
        )
    })
}

// conversion/hipsparse_csr2dense.cpp

pub unsafe fn hipsparseScsr2dense(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    csrVal: *const f32,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    A: *mut f32,
    ld: c_int,
) -> Status {
    st(unsafe {
        rocsparse_scsr2dense(
            handle as _,
            m as _,
            n as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            A as _,
            ld as _,
        )
    })
}

pub unsafe fn hipsparseDcsr2dense(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    csrVal: *const f64,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    A: *mut f64,
    ld: c_int,
) -> Status {
    st(unsafe {
        rocsparse_dcsr2dense(
            handle as _,
            m as _,
            n as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            A as _,
            ld as _,
        )
    })
}

pub unsafe fn hipsparseCcsr2dense(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    csrVal: *const hipComplex,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    A: *mut hipComplex,
    ld: c_int,
) -> Status {
    st(unsafe {
        rocsparse_ccsr2dense(
            handle as _,
            m as _,
            n as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            A as _,
            ld as _,
        )
    })
}

pub unsafe fn hipsparseZcsr2dense(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    csrVal: *const hipDoubleComplex,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    A: *mut hipDoubleComplex,
    ld: c_int,
) -> Status {
    st(unsafe {
        rocsparse_zcsr2dense(
            handle as _,
            m as _,
            n as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            A as _,
            ld as _,
        )
    })
}

// conversion/hipsparse_csr2gebsr.cpp

pub unsafe fn hipsparseScsr2gebsr_bufferSize(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    csr_descr: hipsparseMatDescr_t,
    csrVal: *const f32,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_scsr2gebsr_buffer_size(
            handle as _,
            u::dir(dir as _),
            m as _,
            n as _,
            csr_descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDcsr2gebsr_bufferSize(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    csr_descr: hipsparseMatDescr_t,
    csrVal: *const f64,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dcsr2gebsr_buffer_size(
            handle as _,
            u::dir(dir as _),
            m as _,
            n as _,
            csr_descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCcsr2gebsr_bufferSize(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    csr_descr: hipsparseMatDescr_t,
    csrVal: *const hipComplex,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_ccsr2gebsr_buffer_size(
            handle as _,
            u::dir(dir as _),
            m as _,
            n as _,
            csr_descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZcsr2gebsr_bufferSize(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    csr_descr: hipsparseMatDescr_t,
    csrVal: *const hipDoubleComplex,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zcsr2gebsr_buffer_size(
            handle as _,
            u::dir(dir as _),
            m as _,
            n as _,
            csr_descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseXcsr2gebsrNnz(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    csr_descr: hipsparseMatDescr_t,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    bsr_descr: hipsparseMatDescr_t,
    bsrRowPtr: *mut c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    bsrNnzDevhost: *mut c_int,
    pbuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_csr2gebsr_nnz(
            handle as _,
            u::dir(dir as _),
            m as _,
            n as _,
            csr_descr as _,
            csrRowPtr as _,
            csrColInd as _,
            bsr_descr as _,
            bsrRowPtr as _,
            rowBlockDim as _,
            colBlockDim as _,
            bsrNnzDevhost as _,
            pbuffer as _,
        )
    })
}

pub unsafe fn hipsparseScsr2gebsr(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    csr_descr: hipsparseMatDescr_t,
    csrVal: *const f32,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    bsr_descr: hipsparseMatDescr_t,
    bsrVal: *mut f32,
    bsrRowPtr: *mut c_int,
    bsrColInd: *mut c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pbuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_scsr2gebsr(
            handle as _,
            u::dir(dir as _),
            m as _,
            n as _,
            csr_descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            bsr_descr as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pbuffer as _,
        )
    })
}

pub unsafe fn hipsparseDcsr2gebsr(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    csr_descr: hipsparseMatDescr_t,
    csrVal: *const f64,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    bsr_descr: hipsparseMatDescr_t,
    bsrVal: *mut f64,
    bsrRowPtr: *mut c_int,
    bsrColInd: *mut c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pbuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dcsr2gebsr(
            handle as _,
            u::dir(dir as _),
            m as _,
            n as _,
            csr_descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            bsr_descr as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pbuffer as _,
        )
    })
}

pub unsafe fn hipsparseCcsr2gebsr(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    csr_descr: hipsparseMatDescr_t,
    csrVal: *const hipComplex,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    bsr_descr: hipsparseMatDescr_t,
    bsrVal: *mut hipComplex,
    bsrRowPtr: *mut c_int,
    bsrColInd: *mut c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pbuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_ccsr2gebsr(
            handle as _,
            u::dir(dir as _),
            m as _,
            n as _,
            csr_descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            bsr_descr as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pbuffer as _,
        )
    })
}

pub unsafe fn hipsparseZcsr2gebsr(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    csr_descr: hipsparseMatDescr_t,
    csrVal: *const hipDoubleComplex,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    bsr_descr: hipsparseMatDescr_t,
    bsrVal: *mut hipDoubleComplex,
    bsrRowPtr: *mut c_int,
    bsrColInd: *mut c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pbuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zcsr2gebsr(
            handle as _,
            u::dir(dir as _),
            m as _,
            n as _,
            csr_descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            bsr_descr as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pbuffer as _,
        )
    })
}

// conversion/hipsparse_csr2hyb.cpp

pub unsafe fn hipsparseScsr2hyb(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    hybA: hipsparseHybMat_t,
    userEllWidth: c_int,
    partitionType: hipsparseHybPartition_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_scsr2hyb(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            hybA as _,
            userEllWidth as _,
            u::hyb_part(partitionType as _),
        )
    })
}

pub unsafe fn hipsparseDcsr2hyb(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    hybA: hipsparseHybMat_t,
    userEllWidth: c_int,
    partitionType: hipsparseHybPartition_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_dcsr2hyb(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            hybA as _,
            userEllWidth as _,
            u::hyb_part(partitionType as _),
        )
    })
}

pub unsafe fn hipsparseCcsr2hyb(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    hybA: hipsparseHybMat_t,
    userEllWidth: c_int,
    partitionType: hipsparseHybPartition_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_ccsr2hyb(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            hybA as _,
            userEllWidth as _,
            u::hyb_part(partitionType as _),
        )
    })
}

pub unsafe fn hipsparseZcsr2hyb(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    hybA: hipsparseHybMat_t,
    userEllWidth: c_int,
    partitionType: hipsparseHybPartition_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_zcsr2hyb(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            hybA as _,
            userEllWidth as _,
            u::hyb_part(partitionType as _),
        )
    })
}

// conversion/hipsparse_csrsort.cpp

pub unsafe fn hipsparseXcsrsort_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_csrsort_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnz as _,
            csrRowPtr as _,
            csrColInd as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseXcsrsort(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrRowPtr: *const c_int,
    csrColInd: *mut c_int,
    P: *mut c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_csrsort(
            handle as _,
            m as _,
            n as _,
            nnz as _,
            descrA as _,
            csrRowPtr as _,
            csrColInd as _,
            P as _,
            pBuffer as _,
        )
    })
}

// conversion/hipsparse_dense2csc.cpp

pub unsafe fn hipsparseSdense2csc(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    A: *const f32,
    ld: c_int,
    nnzPerColumn: *const c_int,
    cscVal: *mut f32,
    cscRowInd: *mut c_int,
    cscColPtr: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_sdense2csc(
            handle as _,
            m as _,
            n as _,
            descr as _,
            A as _,
            ld as _,
            nnzPerColumn as _,
            cscVal as _,
            cscColPtr as _,
            cscRowInd as _,
        )
    })
}

pub unsafe fn hipsparseDdense2csc(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    A: *const f64,
    ld: c_int,
    nnzPerColumn: *const c_int,
    cscVal: *mut f64,
    cscRowInd: *mut c_int,
    cscColPtr: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_ddense2csc(
            handle as _,
            m as _,
            n as _,
            descr as _,
            A as _,
            ld as _,
            nnzPerColumn as _,
            cscVal as _,
            cscColPtr as _,
            cscRowInd as _,
        )
    })
}

pub unsafe fn hipsparseCdense2csc(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    A: *const hipComplex,
    ld: c_int,
    nnzPerColumn: *const c_int,
    cscVal: *mut hipComplex,
    cscRowInd: *mut c_int,
    cscColPtr: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_cdense2csc(
            handle as _,
            m as _,
            n as _,
            descr as _,
            A as _,
            ld as _,
            nnzPerColumn as _,
            cscVal as _,
            cscColPtr as _,
            cscRowInd as _,
        )
    })
}

pub unsafe fn hipsparseZdense2csc(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    A: *const hipDoubleComplex,
    ld: c_int,
    nnzPerColumn: *const c_int,
    cscVal: *mut hipDoubleComplex,
    cscRowInd: *mut c_int,
    cscColPtr: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_zdense2csc(
            handle as _,
            m as _,
            n as _,
            descr as _,
            A as _,
            ld as _,
            nnzPerColumn as _,
            cscVal as _,
            cscColPtr as _,
            cscRowInd as _,
        )
    })
}

// conversion/hipsparse_dense2csr.cpp

pub unsafe fn hipsparseSdense2csr(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    A: *const f32,
    ld: c_int,
    nnzPerRow: *const c_int,
    csrVal: *mut f32,
    csrRowPtr: *mut c_int,
    csrColInd: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_sdense2csr(
            handle as _,
            m as _,
            n as _,
            descr as _,
            A as _,
            ld as _,
            nnzPerRow as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
        )
    })
}

pub unsafe fn hipsparseDdense2csr(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    A: *const f64,
    ld: c_int,
    nnzPerRow: *const c_int,
    csrVal: *mut f64,
    csrRowPtr: *mut c_int,
    csrColInd: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_ddense2csr(
            handle as _,
            m as _,
            n as _,
            descr as _,
            A as _,
            ld as _,
            nnzPerRow as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
        )
    })
}

pub unsafe fn hipsparseCdense2csr(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    A: *const hipComplex,
    ld: c_int,
    nnzPerRow: *const c_int,
    csrVal: *mut hipComplex,
    csrRowPtr: *mut c_int,
    csrColInd: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_cdense2csr(
            handle as _,
            m as _,
            n as _,
            descr as _,
            A as _,
            ld as _,
            nnzPerRow as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
        )
    })
}

pub unsafe fn hipsparseZdense2csr(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    A: *const hipDoubleComplex,
    ld: c_int,
    nnzPerRow: *const c_int,
    csrVal: *mut hipDoubleComplex,
    csrRowPtr: *mut c_int,
    csrColInd: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_zdense2csr(
            handle as _,
            m as _,
            n as _,
            descr as _,
            A as _,
            ld as _,
            nnzPerRow as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
        )
    })
}

// conversion/hipsparse_gebsr2csr.cpp

pub unsafe fn hipsparseSgebsr2csr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f32,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f32,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_sgebsr2csr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            rowBlockDim as _,
            colBlockDim as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseDgebsr2csr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f64,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f64,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_dgebsr2csr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            rowBlockDim as _,
            colBlockDim as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseCgebsr2csr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut hipComplex,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_cgebsr2csr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            rowBlockDim as _,
            colBlockDim as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseZgebsr2csr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipDoubleComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut hipDoubleComplex,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_zgebsr2csr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            rowBlockDim as _,
            colBlockDim as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

// conversion/hipsparse_gebsr2gebsc.cpp

pub unsafe fn hipsparseSgebsr2gebsc_bufferSize(
    handle: hipsparseHandle_t,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    bsrVal: *const f32,
    bsrRowPtr: *const c_int,
    bsrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sgebsr2gebsc_buffer_size(
            handle as _,
            mb as _,
            nb as _,
            nnzb as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDgebsr2gebsc_bufferSize(
    handle: hipsparseHandle_t,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    bsrVal: *const f64,
    bsrRowPtr: *const c_int,
    bsrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dgebsr2gebsc_buffer_size(
            handle as _,
            mb as _,
            nb as _,
            nnzb as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCgebsr2gebsc_bufferSize(
    handle: hipsparseHandle_t,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    bsrVal: *const hipComplex,
    bsrRowPtr: *const c_int,
    bsrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_cgebsr2gebsc_buffer_size(
            handle as _,
            mb as _,
            nb as _,
            nnzb as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZgebsr2gebsc_bufferSize(
    handle: hipsparseHandle_t,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    bsrVal: *const hipDoubleComplex,
    bsrRowPtr: *const c_int,
    bsrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zgebsr2gebsc_buffer_size(
            handle as _,
            mb as _,
            nb as _,
            nnzb as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSgebsr2gebsc(
    handle: hipsparseHandle_t,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    bsrVal: *const f32,
    bsrRowPtr: *const c_int,
    bsrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    bscVal: *mut f32,
    bscRowInd: *mut c_int,
    bscColPtr: *mut c_int,
    copyValues: hipsparseAction_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    temp_buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sgebsr2gebsc(
            handle as _,
            mb as _,
            nb as _,
            nnzb as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            bscVal as _,
            bscRowInd as _,
            bscColPtr as _,
            u::action(copyValues as _),
            u::base(idxBase as _),
            temp_buffer as _,
        )
    })
}

pub unsafe fn hipsparseDgebsr2gebsc(
    handle: hipsparseHandle_t,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    bsrVal: *const f64,
    bsrRowPtr: *const c_int,
    bsrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    bscVal: *mut f64,
    bscRowInd: *mut c_int,
    bscColPtr: *mut c_int,
    copyValues: hipsparseAction_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    temp_buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dgebsr2gebsc(
            handle as _,
            mb as _,
            nb as _,
            nnzb as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            bscVal as _,
            bscRowInd as _,
            bscColPtr as _,
            u::action(copyValues as _),
            u::base(idxBase as _),
            temp_buffer as _,
        )
    })
}

pub unsafe fn hipsparseCgebsr2gebsc(
    handle: hipsparseHandle_t,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    bsrVal: *const hipComplex,
    bsrRowPtr: *const c_int,
    bsrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    bscVal: *mut hipComplex,
    bscRowInd: *mut c_int,
    bscColPtr: *mut c_int,
    copyValues: hipsparseAction_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    temp_buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cgebsr2gebsc(
            handle as _,
            mb as _,
            nb as _,
            nnzb as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            bscVal as _,
            bscRowInd as _,
            bscColPtr as _,
            u::action(copyValues as _),
            u::base(idxBase as _),
            temp_buffer as _,
        )
    })
}

pub unsafe fn hipsparseZgebsr2gebsc(
    handle: hipsparseHandle_t,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    bsrVal: *const hipDoubleComplex,
    bsrRowPtr: *const c_int,
    bsrColInd: *const c_int,
    rowBlockDim: c_int,
    colBlockDim: c_int,
    bscVal: *mut hipDoubleComplex,
    bscRowInd: *mut c_int,
    bscColPtr: *mut c_int,
    copyValues: hipsparseAction_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    temp_buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zgebsr2gebsc(
            handle as _,
            mb as _,
            nb as _,
            nnzb as _,
            bsrVal as _,
            bsrRowPtr as _,
            bsrColInd as _,
            rowBlockDim as _,
            colBlockDim as _,
            bscVal as _,
            bscRowInd as _,
            bscColPtr as _,
            u::action(copyValues as _),
            u::base(idxBase as _),
            temp_buffer as _,
        )
    })
}

// conversion/hipsparse_gebsr2gebsr.cpp

pub unsafe fn hipsparseXgebsr2gebsrNnz(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    rowBlockDimA: c_int,
    colBlockDimA: c_int,
    descrC: hipsparseMatDescr_t,
    bsrRowPtrC: *mut c_int,
    rowBlockDimC: c_int,
    colBlockDimC: c_int,
    nnzTotalDevHostPtr: *mut c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_gebsr2gebsr_nnz(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            nnzb as _,
            descrA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            rowBlockDimA as _,
            colBlockDimA as _,
            descrC as _,
            bsrRowPtrC as _,
            rowBlockDimC as _,
            colBlockDimC as _,
            nnzTotalDevHostPtr as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseSgebsr2gebsr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f32,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    rowBlockDimA: c_int,
    colBlockDimA: c_int,
    descrC: hipsparseMatDescr_t,
    bsrValC: *mut f32,
    bsrRowPtrC: *mut c_int,
    bsrColIndC: *mut c_int,
    rowBlockDimC: c_int,
    colBlockDimC: c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sgebsr2gebsr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            rowBlockDimA as _,
            colBlockDimA as _,
            descrC as _,
            bsrValC as _,
            bsrRowPtrC as _,
            bsrColIndC as _,
            rowBlockDimC as _,
            colBlockDimC as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseDgebsr2gebsr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f64,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    rowBlockDimA: c_int,
    colBlockDimA: c_int,
    descrC: hipsparseMatDescr_t,
    bsrValC: *mut f64,
    bsrRowPtrC: *mut c_int,
    bsrColIndC: *mut c_int,
    rowBlockDimC: c_int,
    colBlockDimC: c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dgebsr2gebsr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            rowBlockDimA as _,
            colBlockDimA as _,
            descrC as _,
            bsrValC as _,
            bsrRowPtrC as _,
            bsrColIndC as _,
            rowBlockDimC as _,
            colBlockDimC as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseCgebsr2gebsr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    rowBlockDimA: c_int,
    colBlockDimA: c_int,
    descrC: hipsparseMatDescr_t,
    bsrValC: *mut hipComplex,
    bsrRowPtrC: *mut c_int,
    bsrColIndC: *mut c_int,
    rowBlockDimC: c_int,
    colBlockDimC: c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cgebsr2gebsr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            rowBlockDimA as _,
            colBlockDimA as _,
            descrC as _,
            bsrValC as _,
            bsrRowPtrC as _,
            bsrColIndC as _,
            rowBlockDimC as _,
            colBlockDimC as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseZgebsr2gebsr(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipDoubleComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    rowBlockDimA: c_int,
    colBlockDimA: c_int,
    descrC: hipsparseMatDescr_t,
    bsrValC: *mut hipDoubleComplex,
    bsrRowPtrC: *mut c_int,
    bsrColIndC: *mut c_int,
    rowBlockDimC: c_int,
    colBlockDimC: c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zgebsr2gebsr(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            rowBlockDimA as _,
            colBlockDimA as _,
            descrC as _,
            bsrValC as _,
            bsrRowPtrC as _,
            bsrColIndC as _,
            rowBlockDimC as _,
            colBlockDimC as _,
            buffer as _,
        )
    })
}

// conversion/hipsparse_nnz.cpp

pub unsafe fn hipsparseSnnz(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    A: *const f32,
    lda: c_int,
    nnzPerRowColumn: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_snnz(
            handle as _,
            u::dir(dirA as _),
            m as _,
            n as _,
            descrA as _,
            A as _,
            lda as _,
            nnzPerRowColumn as _,
            nnzTotalDevHostPtr as _,
        )
    })
}

pub unsafe fn hipsparseDnnz(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    A: *const f64,
    lda: c_int,
    nnzPerRowColumn: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_dnnz(
            handle as _,
            u::dir(dirA as _),
            m as _,
            n as _,
            descrA as _,
            A as _,
            lda as _,
            nnzPerRowColumn as _,
            nnzTotalDevHostPtr as _,
        )
    })
}

pub unsafe fn hipsparseCnnz(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    A: *const hipComplex,
    lda: c_int,
    nnzPerRowColumn: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_cnnz(
            handle as _,
            u::dir(dirA as _),
            m as _,
            n as _,
            descrA as _,
            A as _,
            lda as _,
            nnzPerRowColumn as _,
            nnzTotalDevHostPtr as _,
        )
    })
}

pub unsafe fn hipsparseZnnz(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    A: *const hipDoubleComplex,
    lda: c_int,
    nnzPerRowColumn: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_znnz(
            handle as _,
            u::dir(dirA as _),
            m as _,
            n as _,
            descrA as _,
            A as _,
            lda as _,
            nnzPerRowColumn as _,
            nnzTotalDevHostPtr as _,
        )
    })
}

// conversion/hipsparse_nnz_compress.cpp

pub unsafe fn hipsparseSnnz_compress(
    handle: hipsparseHandle_t,
    m: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    nnzPerRow: *mut c_int,
    nnzC: *mut c_int,
    tol: f32,
) -> Status {
    st(unsafe {
        rocsparse_snnz_compress(
            handle as _,
            m as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            nnzPerRow as _,
            nnzC as _,
            tol as _,
        )
    })
}

pub unsafe fn hipsparseDnnz_compress(
    handle: hipsparseHandle_t,
    m: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    nnzPerRow: *mut c_int,
    nnzC: *mut c_int,
    tol: f64,
) -> Status {
    st(unsafe {
        rocsparse_dnnz_compress(
            handle as _,
            m as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            nnzPerRow as _,
            nnzC as _,
            tol as _,
        )
    })
}

pub unsafe fn hipsparseCnnz_compress(
    handle: hipsparseHandle_t,
    m: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const hipComplex,
    csrRowPtrA: *const c_int,
    nnzPerRow: *mut c_int,
    nnzC: *mut c_int,
    tol: hipComplex,
) -> Status {
    st(unsafe {
        rocsparse_cnnz_compress(
            handle as _,
            m as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            nnzPerRow as _,
            nnzC as _,
            rocsparse_float_complex { x: tol.x, y: tol.y },
        )
    })
}

pub unsafe fn hipsparseZnnz_compress(
    handle: hipsparseHandle_t,
    m: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const hipDoubleComplex,
    csrRowPtrA: *const c_int,
    nnzPerRow: *mut c_int,
    nnzC: *mut c_int,
    tol: hipDoubleComplex,
) -> Status {
    st(unsafe {
        rocsparse_znnz_compress(
            handle as _,
            m as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            nnzPerRow as _,
            nnzC as _,
            rocsparse_double_complex { x: tol.x, y: tol.y },
        )
    })
}

// conversion/hipsparse_prune_csr2csr.cpp

pub unsafe fn hipsparseSpruneCsr2csr_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    threshold: *const f32,
    descrC: hipsparseMatDescr_t,
    csrValC: *const f32,
    csrRowPtrC: *const c_int,
    csrColIndC: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sprune_csr2csr_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            threshold as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDpruneCsr2csr_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    threshold: *const f64,
    descrC: hipsparseMatDescr_t,
    csrValC: *const f64,
    csrRowPtrC: *const c_int,
    csrColIndC: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dprune_csr2csr_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            threshold as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSpruneCsr2csr_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    threshold: *const f32,
    descrC: hipsparseMatDescr_t,
    csrValC: *const f32,
    csrRowPtrC: *const c_int,
    csrColIndC: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sprune_csr2csr_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            threshold as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDpruneCsr2csr_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    threshold: *const f64,
    descrC: hipsparseMatDescr_t,
    csrValC: *const f64,
    csrRowPtrC: *const c_int,
    csrColIndC: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dprune_csr2csr_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            threshold as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSpruneCsr2csrNnz(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    threshold: *const f32,
    descrC: hipsparseMatDescr_t,
    csrRowPtrC: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sprune_csr2csr_nnz(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            threshold as _,
            descrC as _,
            csrRowPtrC as _,
            nnzTotalDevHostPtr as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseDpruneCsr2csrNnz(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    threshold: *const f64,
    descrC: hipsparseMatDescr_t,
    csrRowPtrC: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dprune_csr2csr_nnz(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            threshold as _,
            descrC as _,
            csrRowPtrC as _,
            nnzTotalDevHostPtr as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseSpruneCsr2csr(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    threshold: *const f32,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f32,
    csrRowPtrC: *const c_int,
    csrColIndC: *mut c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sprune_csr2csr(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            threshold as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseDpruneCsr2csr(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    threshold: *const f64,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f64,
    csrRowPtrC: *const c_int,
    csrColIndC: *mut c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dprune_csr2csr(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            threshold as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            buffer as _,
        )
    })
}

// conversion/hipsparse_prune_csr2csr_by_percentage.cpp

pub unsafe fn hipsparseSpruneCsr2csrByPercentage_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    percentage: f32,
    descrC: hipsparseMatDescr_t,
    csrValC: *const f32,
    csrRowPtrC: *const c_int,
    csrColIndC: *const c_int,
    info: pruneInfo_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sprune_csr2csr_by_percentage_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            percentage as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDpruneCsr2csrByPercentage_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    percentage: f64,
    descrC: hipsparseMatDescr_t,
    csrValC: *const f64,
    csrRowPtrC: *const c_int,
    csrColIndC: *const c_int,
    info: pruneInfo_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dprune_csr2csr_by_percentage_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            percentage as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSpruneCsr2csrByPercentage_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    percentage: f32,
    descrC: hipsparseMatDescr_t,
    csrValC: *const f32,
    csrRowPtrC: *const c_int,
    csrColIndC: *const c_int,
    info: pruneInfo_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sprune_csr2csr_by_percentage_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            percentage as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDpruneCsr2csrByPercentage_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    percentage: f64,
    descrC: hipsparseMatDescr_t,
    csrValC: *const f64,
    csrRowPtrC: *const c_int,
    csrColIndC: *const c_int,
    info: pruneInfo_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dprune_csr2csr_by_percentage_buffer_size(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            percentage as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSpruneCsr2csrNnzByPercentage(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    percentage: f32,
    descrC: hipsparseMatDescr_t,
    csrRowPtrC: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    info: pruneInfo_t,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sprune_csr2csr_nnz_by_percentage(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            percentage as _,
            descrC as _,
            csrRowPtrC as _,
            nnzTotalDevHostPtr as _,
            info as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseDpruneCsr2csrNnzByPercentage(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    percentage: f64,
    descrC: hipsparseMatDescr_t,
    csrRowPtrC: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    info: pruneInfo_t,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dprune_csr2csr_nnz_by_percentage(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            percentage as _,
            descrC as _,
            csrRowPtrC as _,
            nnzTotalDevHostPtr as _,
            info as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseSpruneCsr2csrByPercentage(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    percentage: f32,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f32,
    csrRowPtrC: *const c_int,
    csrColIndC: *mut c_int,
    info: pruneInfo_t,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sprune_csr2csr_by_percentage(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            percentage as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseDpruneCsr2csrByPercentage(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnzA: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    percentage: f64,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f64,
    csrRowPtrC: *const c_int,
    csrColIndC: *mut c_int,
    info: pruneInfo_t,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dprune_csr2csr_by_percentage(
            handle as _,
            m as _,
            n as _,
            nnzA as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            percentage as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            buffer as _,
        )
    })
}

// conversion/hipsparse_prune_dense2csr.cpp

pub unsafe fn hipsparseSpruneDense2csr_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f32,
    lda: c_int,
    threshold: *const f32,
    descr: hipsparseMatDescr_t,
    csrVal: *const f32,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sprune_dense2csr_buffer_size(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            threshold as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDpruneDense2csr_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f64,
    lda: c_int,
    threshold: *const f64,
    descr: hipsparseMatDescr_t,
    csrVal: *const f64,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dprune_dense2csr_buffer_size(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            threshold as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSpruneDense2csr_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f32,
    lda: c_int,
    threshold: *const f32,
    descr: hipsparseMatDescr_t,
    csrVal: *const f32,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sprune_dense2csr_buffer_size(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            threshold as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDpruneDense2csr_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f64,
    lda: c_int,
    threshold: *const f64,
    descr: hipsparseMatDescr_t,
    csrVal: *const f64,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dprune_dense2csr_buffer_size(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            threshold as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSpruneDense2csrNnz(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f32,
    lda: c_int,
    threshold: *const f32,
    descr: hipsparseMatDescr_t,
    csrRowPtr: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sprune_dense2csr_nnz(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            threshold as _,
            descr as _,
            csrRowPtr as _,
            nnzTotalDevHostPtr as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseDpruneDense2csrNnz(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f64,
    lda: c_int,
    threshold: *const f64,
    descr: hipsparseMatDescr_t,
    csrRowPtr: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dprune_dense2csr_nnz(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            threshold as _,
            descr as _,
            csrRowPtr as _,
            nnzTotalDevHostPtr as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseSpruneDense2csr(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f32,
    lda: c_int,
    threshold: *const f32,
    descr: hipsparseMatDescr_t,
    csrVal: *mut f32,
    csrRowPtr: *const c_int,
    csrColInd: *mut c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sprune_dense2csr(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            threshold as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseDpruneDense2csr(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f64,
    lda: c_int,
    threshold: *const f64,
    descr: hipsparseMatDescr_t,
    csrVal: *mut f64,
    csrRowPtr: *const c_int,
    csrColInd: *mut c_int,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dprune_dense2csr(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            threshold as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            buffer as _,
        )
    })
}

// conversion/hipsparse_prune_dense2csr_by_percentage.cpp

pub unsafe fn hipsparseSpruneDense2csrByPercentage_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f32,
    lda: c_int,
    percentage: f32,
    descr: hipsparseMatDescr_t,
    csrVal: *const f32,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    info: pruneInfo_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sprune_dense2csr_by_percentage_buffer_size(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            percentage as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDpruneDense2csrByPercentage_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f64,
    lda: c_int,
    percentage: f64,
    descr: hipsparseMatDescr_t,
    csrVal: *const f64,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    info: pruneInfo_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dprune_dense2csr_by_percentage_buffer_size(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            percentage as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSpruneDense2csrByPercentage_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f32,
    lda: c_int,
    percentage: f32,
    descr: hipsparseMatDescr_t,
    csrVal: *const f32,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    info: pruneInfo_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sprune_dense2csr_by_percentage_buffer_size(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            percentage as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDpruneDense2csrByPercentage_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f64,
    lda: c_int,
    percentage: f64,
    descr: hipsparseMatDescr_t,
    csrVal: *const f64,
    csrRowPtr: *const c_int,
    csrColInd: *const c_int,
    info: pruneInfo_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dprune_dense2csr_by_percentage_buffer_size(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            percentage as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSpruneDense2csrNnzByPercentage(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f32,
    lda: c_int,
    percentage: f32,
    descr: hipsparseMatDescr_t,
    csrRowPtr: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    info: pruneInfo_t,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sprune_dense2csr_nnz_by_percentage(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            percentage as _,
            descr as _,
            csrRowPtr as _,
            nnzTotalDevHostPtr as _,
            info as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseDpruneDense2csrNnzByPercentage(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f64,
    lda: c_int,
    percentage: f64,
    descr: hipsparseMatDescr_t,
    csrRowPtr: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    info: pruneInfo_t,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dprune_dense2csr_nnz_by_percentage(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            percentage as _,
            descr as _,
            csrRowPtr as _,
            nnzTotalDevHostPtr as _,
            info as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseSpruneDense2csrByPercentage(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f32,
    lda: c_int,
    percentage: f32,
    descr: hipsparseMatDescr_t,
    csrVal: *mut f32,
    csrRowPtr: *const c_int,
    csrColInd: *mut c_int,
    info: pruneInfo_t,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sprune_dense2csr_by_percentage(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            percentage as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            info as _,
            buffer as _,
        )
    })
}

pub unsafe fn hipsparseDpruneDense2csrByPercentage(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    A: *const f64,
    lda: c_int,
    percentage: f64,
    descr: hipsparseMatDescr_t,
    csrVal: *mut f64,
    csrRowPtr: *const c_int,
    csrColInd: *mut c_int,
    info: pruneInfo_t,
    buffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dprune_dense2csr_by_percentage(
            handle as _,
            m as _,
            n as _,
            A as _,
            lda as _,
            percentage as _,
            descr as _,
            csrVal as _,
            csrRowPtr as _,
            csrColInd as _,
            info as _,
            buffer as _,
        )
    })
}

// extra/hipsparse_csrgeam.cpp

pub unsafe fn hipsparseXcsrgeamNnz(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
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
    st(unsafe {
        rocsparse_csrgeam_nnz(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            nnzA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            descrC as _,
            csrRowPtrC as _,
            nnzTotalDevHostPtr as _,
        )
    })
}

pub unsafe fn hipsparseScsrgeam(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    beta: *const f32,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrValB: *const f32,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f32,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_scsrgeam(
            handle as _,
            m as _,
            n as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            beta as _,
            descrB as _,
            nnzB as _,
            csrValB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseDcsrgeam(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    beta: *const f64,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrValB: *const f64,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f64,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_dcsrgeam(
            handle as _,
            m as _,
            n as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            beta as _,
            descrB as _,
            nnzB as _,
            csrValB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseCcsrgeam(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrValA: *const hipComplex,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    beta: *const hipComplex,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrValB: *const hipComplex,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut hipComplex,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_ccsrgeam(
            handle as _,
            m as _,
            n as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            beta as _,
            descrB as _,
            nnzB as _,
            csrValB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseZcsrgeam(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrValA: *const hipDoubleComplex,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    beta: *const hipDoubleComplex,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrValB: *const hipDoubleComplex,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut hipDoubleComplex,
    csrRowPtrC: *mut c_int,
    csrColIndC: *mut c_int,
) -> Status {
    st(unsafe {
        rocsparse_zcsrgeam(
            handle as _,
            m as _,
            n as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            beta as _,
            descrB as _,
            nnzB as _,
            csrValB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
        )
    })
}

pub unsafe fn hipsparseXcsrgeam2Nnz(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrSortedRowPtrB: *const c_int,
    csrSortedColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrSortedRowPtrC: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    workspace: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_csrgeam_nnz(
            handle as _,
            m as _,
            n as _,
            descrA as _,
            nnzA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            descrB as _,
            nnzB as _,
            csrSortedRowPtrB as _,
            csrSortedColIndB as _,
            descrC as _,
            csrSortedRowPtrC as _,
            nnzTotalDevHostPtr as _,
        )
    })
}

pub unsafe fn hipsparseScsrgeam2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    beta: *const f32,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrSortedValB: *const f32,
    csrSortedRowPtrB: *const c_int,
    csrSortedColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrSortedValC: *mut f32,
    csrSortedRowPtrC: *mut c_int,
    csrSortedColIndC: *mut c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_scsrgeam(
            handle as _,
            m as _,
            n as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            beta as _,
            descrB as _,
            nnzB as _,
            csrSortedValB as _,
            csrSortedRowPtrB as _,
            csrSortedColIndB as _,
            descrC as _,
            csrSortedValC as _,
            csrSortedRowPtrC as _,
            csrSortedColIndC as _,
        )
    })
}

pub unsafe fn hipsparseDcsrgeam2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    beta: *const f64,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrSortedValB: *const f64,
    csrSortedRowPtrB: *const c_int,
    csrSortedColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrSortedValC: *mut f64,
    csrSortedRowPtrC: *mut c_int,
    csrSortedColIndC: *mut c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dcsrgeam(
            handle as _,
            m as _,
            n as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            beta as _,
            descrB as _,
            nnzB as _,
            csrSortedValB as _,
            csrSortedRowPtrB as _,
            csrSortedColIndB as _,
            descrC as _,
            csrSortedValC as _,
            csrSortedRowPtrC as _,
            csrSortedColIndC as _,
        )
    })
}

pub unsafe fn hipsparseCcsrgeam2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    beta: *const hipComplex,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrSortedValB: *const hipComplex,
    csrSortedRowPtrB: *const c_int,
    csrSortedColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrSortedValC: *mut hipComplex,
    csrSortedRowPtrC: *mut c_int,
    csrSortedColIndC: *mut c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_ccsrgeam(
            handle as _,
            m as _,
            n as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            beta as _,
            descrB as _,
            nnzB as _,
            csrSortedValB as _,
            csrSortedRowPtrB as _,
            csrSortedColIndB as _,
            descrC as _,
            csrSortedValC as _,
            csrSortedRowPtrC as _,
            csrSortedColIndC as _,
        )
    })
}

pub unsafe fn hipsparseZcsrgeam2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    beta: *const hipDoubleComplex,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrSortedValB: *const hipDoubleComplex,
    csrSortedRowPtrB: *const c_int,
    csrSortedColIndB: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrSortedValC: *mut hipDoubleComplex,
    csrSortedRowPtrC: *mut c_int,
    csrSortedColIndC: *mut c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zcsrgeam(
            handle as _,
            m as _,
            n as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            beta as _,
            descrB as _,
            nnzB as _,
            csrSortedValB as _,
            csrSortedRowPtrB as _,
            csrSortedColIndB as _,
            descrC as _,
            csrSortedValC as _,
            csrSortedRowPtrC as _,
            csrSortedColIndC as _,
        )
    })
}

// extra/hipsparse_csrgemm.cpp

pub unsafe fn hipsparseScsrgemm2_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    beta: *const f32,
    descrD: hipsparseMatDescr_t,
    nnzD: c_int,
    csrRowPtrD: *const c_int,
    csrColIndD: *const c_int,
    info: csrgemm2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_scsrgemm_buffer_size(
            handle as _,
            rocsparse_operation_none,
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            beta as _,
            descrD as _,
            nnzD as _,
            csrRowPtrD as _,
            csrColIndD as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDcsrgemm2_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    beta: *const f64,
    descrD: hipsparseMatDescr_t,
    nnzD: c_int,
    csrRowPtrD: *const c_int,
    csrColIndD: *const c_int,
    info: csrgemm2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dcsrgemm_buffer_size(
            handle as _,
            rocsparse_operation_none,
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            beta as _,
            descrD as _,
            nnzD as _,
            csrRowPtrD as _,
            csrColIndD as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCcsrgemm2_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    beta: *const hipComplex,
    descrD: hipsparseMatDescr_t,
    nnzD: c_int,
    csrRowPtrD: *const c_int,
    csrColIndD: *const c_int,
    info: csrgemm2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_ccsrgemm_buffer_size(
            handle as _,
            rocsparse_operation_none,
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            beta as _,
            descrD as _,
            nnzD as _,
            csrRowPtrD as _,
            csrColIndD as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZcsrgemm2_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    beta: *const hipDoubleComplex,
    descrD: hipsparseMatDescr_t,
    nnzD: c_int,
    csrRowPtrD: *const c_int,
    csrColIndD: *const c_int,
    info: csrgemm2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zcsrgemm_buffer_size(
            handle as _,
            rocsparse_operation_none,
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            beta as _,
            descrD as _,
            nnzD as _,
            csrRowPtrD as _,
            csrColIndD as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseXcsrgemm2Nnz(
    handle: hipsparseHandle_t,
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
    descrD: hipsparseMatDescr_t,
    nnzD: c_int,
    csrRowPtrD: *const c_int,
    csrColIndD: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrRowPtrC: *mut c_int,
    nnzTotalDevHostPtr: *mut c_int,
    info: csrgemm2Info_t,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_csrgemm_nnz(
            handle as _,
            rocsparse_operation_none,
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            descrA as _,
            nnzA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            descrD as _,
            nnzD as _,
            csrRowPtrD as _,
            csrColIndD as _,
            descrC as _,
            csrRowPtrC as _,
            nnzTotalDevHostPtr as _,
            info as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseScsrgemm2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrValB: *const f32,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    beta: *const f32,
    descrD: hipsparseMatDescr_t,
    nnzD: c_int,
    csrValD: *const f32,
    csrRowPtrD: *const c_int,
    csrColIndD: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f32,
    csrRowPtrC: *const c_int,
    csrColIndC: *mut c_int,
    info: csrgemm2Info_t,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_scsrgemm(
            handle as _,
            rocsparse_operation_none,
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrValB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            beta as _,
            descrD as _,
            nnzD as _,
            csrValD as _,
            csrRowPtrD as _,
            csrColIndD as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDcsrgemm2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrValB: *const f64,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    beta: *const f64,
    descrD: hipsparseMatDescr_t,
    nnzD: c_int,
    csrValD: *const f64,
    csrRowPtrD: *const c_int,
    csrColIndD: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut f64,
    csrRowPtrC: *const c_int,
    csrColIndC: *mut c_int,
    info: csrgemm2Info_t,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dcsrgemm(
            handle as _,
            rocsparse_operation_none,
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrValB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            beta as _,
            descrD as _,
            nnzD as _,
            csrValD as _,
            csrRowPtrD as _,
            csrColIndD as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCcsrgemm2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrValA: *const hipComplex,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrValB: *const hipComplex,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    beta: *const hipComplex,
    descrD: hipsparseMatDescr_t,
    nnzD: c_int,
    csrValD: *const hipComplex,
    csrRowPtrD: *const c_int,
    csrColIndD: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut hipComplex,
    csrRowPtrC: *const c_int,
    csrColIndC: *mut c_int,
    info: csrgemm2Info_t,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_ccsrgemm(
            handle as _,
            rocsparse_operation_none,
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrValB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            beta as _,
            descrD as _,
            nnzD as _,
            csrValD as _,
            csrRowPtrD as _,
            csrColIndD as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZcsrgemm2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    nnzA: c_int,
    csrValA: *const hipDoubleComplex,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    descrB: hipsparseMatDescr_t,
    nnzB: c_int,
    csrValB: *const hipDoubleComplex,
    csrRowPtrB: *const c_int,
    csrColIndB: *const c_int,
    beta: *const hipDoubleComplex,
    descrD: hipsparseMatDescr_t,
    nnzD: c_int,
    csrValD: *const hipDoubleComplex,
    csrRowPtrD: *const c_int,
    csrColIndD: *const c_int,
    descrC: hipsparseMatDescr_t,
    csrValC: *mut hipDoubleComplex,
    csrRowPtrC: *const c_int,
    csrColIndC: *mut c_int,
    info: csrgemm2Info_t,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zcsrgemm(
            handle as _,
            rocsparse_operation_none,
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            alpha as _,
            descrA as _,
            nnzA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            descrB as _,
            nnzB as _,
            csrValB as _,
            csrRowPtrB as _,
            csrColIndB as _,
            beta as _,
            descrD as _,
            nnzD as _,
            csrValD as _,
            csrRowPtrD as _,
            csrColIndD as _,
            descrC as _,
            csrValC as _,
            csrRowPtrC as _,
            csrColIndC as _,
            info as _,
            pBuffer as _,
        )
    })
}

// generic/hipsparse_axpby.cpp

pub unsafe fn hipsparseAxpby(
    handle: hipsparseHandle_t,
    alpha: *const c_void,
    vecX: hipsparseConstSpVecDescr_t,
    beta: *const c_void,
    vecY: hipsparseDnVecDescr_t,
) -> Status {
    st(unsafe { rocsparse_axpby(handle as _, alpha as _, vecX as _, beta as _, vecY as _) })
}

// generic/hipsparse_dense2sparse.cpp

pub unsafe fn hipsparseDenseToSparse_bufferSize(
    handle: hipsparseHandle_t,
    matA: hipsparseConstDnMatDescr_t,
    matB: hipsparseSpMatDescr_t,
    alg: hipsparseDenseToSparseAlg_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dense_to_sparse(
            handle as _,
            matA as _,
            spmat(matB as _),
            u::dn2sp_alg(alg as _),
            pBufferSizeInBytes as _,
            nul(),
        )
    })
}

pub unsafe fn hipsparseDenseToSparse_analysis(
    handle: hipsparseHandle_t,
    matA: hipsparseConstDnMatDescr_t,
    matB: hipsparseSpMatDescr_t,
    alg: hipsparseDenseToSparseAlg_t::Type,
    externalBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dense_to_sparse(
            handle as _,
            matA as _,
            spmat(matB as _),
            u::dn2sp_alg(alg as _),
            nul(),
            externalBuffer as _,
        )
    })
}

// generic/hipsparse_gather.cpp

pub unsafe fn hipsparseGather(
    handle: hipsparseHandle_t,
    vecY: hipsparseConstDnVecDescr_t,
    vecX: hipsparseSpVecDescr_t,
) -> Status {
    st(unsafe { rocsparse_gather(handle as _, vecY as _, vecX as _) })
}

// generic/hipsparse_rot.cpp

pub unsafe fn hipsparseRot(
    handle: hipsparseHandle_t,
    c_coeff: *const c_void,
    s_coeff: *const c_void,
    vecX: hipsparseSpVecDescr_t,
    vecY: hipsparseDnVecDescr_t,
) -> Status {
    st(unsafe { rocsparse_rot(handle as _, c_coeff as _, s_coeff as _, vecX as _, vecY as _) })
}

// generic/hipsparse_scatter.cpp

pub unsafe fn hipsparseScatter(
    handle: hipsparseHandle_t,
    vecX: hipsparseConstSpVecDescr_t,
    vecY: hipsparseDnVecDescr_t,
) -> Status {
    st(unsafe { rocsparse_scatter(handle as _, vecX as _, vecY as _) })
}

// generic/hipsparse_sddmm.cpp

pub unsafe fn hipsparseSDDMM(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    A: hipsparseConstDnMatDescr_t,
    B: hipsparseConstDnMatDescr_t,
    beta: *const c_void,
    C: hipsparseSpMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSDDMMAlg_t::Type,
    tempBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sddmm(
            handle as _,
            u::op(opA as _),
            u::op(opB as _),
            alpha as _,
            A as _,
            B as _,
            beta as _,
            spmat(C as _),
            u::dtype(computeType as _),
            u::sddmm_alg(alg as _),
            tempBuffer as _,
        )
    })
}

pub unsafe fn hipsparseSDDMM_bufferSize(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    A: hipsparseConstDnMatDescr_t,
    B: hipsparseConstDnMatDescr_t,
    beta: *const c_void,
    C: hipsparseSpMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSDDMMAlg_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sddmm_buffer_size(
            handle as _,
            u::op(opA as _),
            u::op(opB as _),
            alpha as _,
            A as _,
            B as _,
            beta as _,
            spmat(C as _),
            u::dtype(computeType as _),
            u::sddmm_alg(alg as _),
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSDDMM_preprocess(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    A: hipsparseConstDnMatDescr_t,
    B: hipsparseConstDnMatDescr_t,
    beta: *const c_void,
    C: hipsparseSpMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSDDMMAlg_t::Type,
    tempBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sddmm_preprocess(
            handle as _,
            u::op(opA as _),
            u::op(opB as _),
            alpha as _,
            A as _,
            B as _,
            beta as _,
            spmat(C as _),
            u::dtype(computeType as _),
            u::sddmm_alg(alg as _),
            tempBuffer as _,
        )
    })
}

// generic/hipsparse_sparse2dense.cpp

pub unsafe fn hipsparseSparseToDense_bufferSize(
    handle: hipsparseHandle_t,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseDnMatDescr_t,
    alg: hipsparseSparseToDenseAlg_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sparse_to_dense(
            handle as _,
            const_spmat(matA as _),
            matB as _,
            u::sp2dn_alg(alg as _),
            pBufferSizeInBytes as _,
            nul(),
        )
    })
}

pub unsafe fn hipsparseSparseToDense(
    handle: hipsparseHandle_t,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseDnMatDescr_t,
    alg: hipsparseSparseToDenseAlg_t::Type,
    externalBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sparse_to_dense(
            handle as _,
            const_spmat(matA as _),
            matB as _,
            u::sp2dn_alg(alg as _),
            nul(),
            externalBuffer as _,
        )
    })
}

// generic/hipsparse_spmm.cpp

pub unsafe fn hipsparseSpMM_bufferSize(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstDnMatDescr_t,
    beta: *const c_void,
    matC: hipsparseDnMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpMMAlg_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_spmm(
            handle as _,
            u::op(opA as _),
            u::op(opB as _),
            alpha as _,
            const_spmat(matA as _),
            matB as _,
            beta as _,
            matC as _,
            u::dtype(computeType as _),
            u::spmm_alg(alg as _),
            rocsparse_spmm_stage_buffer_size,
            pBufferSizeInBytes as _,
            nul(),
        )
    })
}

// generic/hipsparse_spsv.cpp

pub unsafe fn hipsparseSpSV_bufferSize(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    x: hipsparseConstDnVecDescr_t,
    y: hipsparseDnVecDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpSVAlg_t::Type,
    spsvDescr: hipsparseSpSVDescr_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_spsv(
            handle as _,
            u::op(opA as _),
            alpha as _,
            const_spmat(matA as _),
            x as _,
            y as _,
            u::dtype(computeType as _),
            u::spsv_alg(alg as _),
            rocsparse_spsv_stage_buffer_size,
            pBufferSizeInBytes as _,
            nul(),
        )
    })
}

// generic/hipsparse_spvv.cpp

pub unsafe fn hipsparseSpVV_bufferSize(
    handle: hipsparseHandle_t,
    opX: hipsparseOperation_t::Type,
    vecX: hipsparseConstSpVecDescr_t,
    vecY: hipsparseConstDnVecDescr_t,
    result: *mut c_void,
    computeType: hipDataType::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_spvv(
            handle as _,
            u::op(opX as _),
            vecX as _,
            vecY as _,
            result as _,
            u::dtype(computeType as _),
            pBufferSizeInBytes as _,
            nul(),
        )
    })
}

// hipsparse_auxiliary.cpp

pub unsafe fn hipsparseDestroy(handle: hipsparseHandle_t) -> Status {
    st(unsafe { rocsparse_destroy_handle(handle as _) })
}

pub unsafe fn hipsparseSetStream(handle: hipsparseHandle_t, streamId: hipStream_t) -> Status {
    st(unsafe { rocsparse_set_stream(handle as _, streamId as _) })
}

pub unsafe fn hipsparseGetStream(handle: hipsparseHandle_t, streamId: *mut hipStream_t) -> Status {
    st(unsafe { rocsparse_get_stream(handle as _, streamId as _) })
}

pub unsafe fn hipsparseSetPointerMode(handle: hipsparseHandle_t, mode: hipsparsePointerMode_t::Type) -> Status {
    st(unsafe { rocsparse_set_pointer_mode(handle as _, u::ptr_mode(mode as _)) })
}

pub unsafe fn hipsparseCreateMatDescr(descrA: *mut hipsparseMatDescr_t) -> Status {
    st(unsafe { rocsparse_create_mat_descr(descrA as _) })
}

pub unsafe fn hipsparseDestroyMatDescr(descrA: hipsparseMatDescr_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_descr(descrA as _) })
}

pub unsafe fn hipsparseCopyMatDescr(dest: hipsparseMatDescr_t, src: hipsparseMatDescr_t) -> Status {
    st(unsafe { rocsparse_copy_mat_descr(dest as _, src as _) })
}

pub unsafe fn hipsparseSetMatType(descrA: hipsparseMatDescr_t, type_: hipsparseMatrixType_t::Type) -> Status {
    st(unsafe { rocsparse_set_mat_type(descrA as _, u::mat_type(type_ as _)) })
}

pub unsafe fn hipsparseSetMatFillMode(descrA: hipsparseMatDescr_t, fillMode: hipsparseFillMode_t::Type) -> Status {
    st(unsafe { rocsparse_set_mat_fill_mode(descrA as _, u::fill(fillMode as _)) })
}

pub unsafe fn hipsparseSetMatDiagType(descrA: hipsparseMatDescr_t, diagType: hipsparseDiagType_t::Type) -> Status {
    st(unsafe { rocsparse_set_mat_diag_type(descrA as _, u::diag(diagType as _)) })
}

pub unsafe fn hipsparseSetMatIndexBase(descrA: hipsparseMatDescr_t, base: hipsparseIndexBase_t::Type) -> Status {
    st(unsafe { rocsparse_set_mat_index_base(descrA as _, u::base(base as _)) })
}

pub unsafe fn hipsparseCreateHybMat(hybA: *mut hipsparseHybMat_t) -> Status {
    st(unsafe { rocsparse_create_hyb_mat(hybA as _) })
}

pub unsafe fn hipsparseDestroyHybMat(hybA: hipsparseHybMat_t) -> Status {
    st(unsafe { rocsparse_destroy_hyb_mat(hybA as _) })
}

pub unsafe fn hipsparseCreateBsrsv2Info(info: *mut bsrsv2Info_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyBsrsv2Info(info: bsrsv2Info_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreateBsrsm2Info(info: *mut bsrsm2Info_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyBsrsm2Info(info: bsrsm2Info_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreateCsrsv2Info(info: *mut csrsv2Info_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyCsrsv2Info(info: csrsv2Info_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreateColorInfo(info: *mut hipsparseColorInfo_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyColorInfo(info: hipsparseColorInfo_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreateCsrsm2Info(info: *mut csrsm2Info_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyCsrsm2Info(info: csrsm2Info_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreateBsrilu02Info(info: *mut bsrilu02Info_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyBsrilu02Info(info: bsrilu02Info_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreateCsrilu02Info(info: *mut csrilu02Info_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyCsrilu02Info(info: csrilu02Info_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreateBsric02Info(info: *mut bsric02Info_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyBsric02Info(info: bsric02Info_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreateCsric02Info(info: *mut csric02Info_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyCsric02Info(info: csric02Info_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreateCsrgemm2Info(info: *mut csrgemm2Info_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyCsrgemm2Info(info: csrgemm2Info_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

pub unsafe fn hipsparseCreatePruneInfo(info: *mut pruneInfo_t) -> Status {
    st(unsafe { rocsparse_create_mat_info(info as _) })
}

pub unsafe fn hipsparseDestroyPruneInfo(info: pruneInfo_t) -> Status {
    st(unsafe { rocsparse_destroy_mat_info(info as _) })
}

// hipsparse_generic_auxiliary.cpp

pub unsafe fn hipsparseCreateSpVec(
    spVecDescr: *mut hipsparseSpVecDescr_t,
    size: i64,
    nnz: i64,
    indices: *mut c_void,
    values: *mut c_void,
    idxType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    st(unsafe {
        rocsparse_create_spvec_descr(
            spVecDescr as _,
            size as _,
            nnz as _,
            indices as _,
            values as _,
            u::itype(idxType as _),
            u::base(idxBase as _),
            u::dtype(valueType as _),
        )
    })
}

pub unsafe fn hipsparseCreateConstSpVec(
    spVecDescr: *mut hipsparseConstSpVecDescr_t,
    size: i64,
    nnz: i64,
    indices: *const c_void,
    values: *const c_void,
    idxType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    st(unsafe {
        rocsparse_create_const_spvec_descr(
            spVecDescr as _,
            size as _,
            nnz as _,
            indices as _,
            values as _,
            u::itype(idxType as _),
            u::base(idxBase as _),
            u::dtype(valueType as _),
        )
    })
}

pub unsafe fn hipsparseDestroySpVec(spVecDescr: hipsparseConstSpVecDescr_t) -> Status {
    st(unsafe { rocsparse_destroy_spvec_descr(spVecDescr as _) })
}

pub unsafe fn hipsparseSpVecGetValues(spVecDescr: hipsparseSpVecDescr_t, values: *mut *mut c_void) -> Status {
    st(unsafe { rocsparse_spvec_get_values(spVecDescr as _, values as _) })
}

pub unsafe fn hipsparseConstSpVecGetValues(
    spVecDescr: hipsparseConstSpVecDescr_t,
    values: *mut *const c_void,
) -> Status {
    st(unsafe { rocsparse_const_spvec_get_values(spVecDescr as _, values as _) })
}

pub unsafe fn hipsparseSpVecSetValues(spVecDescr: hipsparseSpVecDescr_t, values: *mut c_void) -> Status {
    st(unsafe { rocsparse_spvec_set_values(spVecDescr as _, values as _) })
}

pub unsafe fn hipsparseCsrSetPointers(
    spMatDescr: hipsparseSpMatDescr_t,
    csrRowOffsets: *mut c_void,
    csrColInd: *mut c_void,
    csrValues: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_csr_set_pointers(spmat(spMatDescr as _), csrRowOffsets as _, csrColInd as _, csrValues as _)
    })
}

pub unsafe fn hipsparseCscSetPointers(
    spMatDescr: hipsparseSpMatDescr_t,
    cscColOffsets: *mut c_void,
    cscRowInd: *mut c_void,
    cscValues: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_csc_set_pointers(spmat(spMatDescr as _), cscColOffsets as _, cscRowInd as _, cscValues as _)
    })
}

pub unsafe fn hipsparseCooSetPointers(
    spMatDescr: hipsparseSpMatDescr_t,
    cooRowInd: *mut c_void,
    cooColInd: *mut c_void,
    cooValues: *mut c_void,
) -> Status {
    st(unsafe { rocsparse_coo_set_pointers(spmat(spMatDescr as _), cooRowInd as _, cooColInd as _, cooValues as _) })
}

pub unsafe fn hipsparseSpMatGetSize(
    spMatDescr: hipsparseConstSpMatDescr_t,
    rows: *mut i64,
    cols: *mut i64,
    nnz: *mut i64,
) -> Status {
    st(unsafe { rocsparse_spmat_get_size(const_spmat(spMatDescr as _), rows as _, cols as _, nnz as _) })
}

pub unsafe fn hipsparseSpMatGetValues(spMatDescr: hipsparseSpMatDescr_t, values: *mut *mut c_void) -> Status {
    st(unsafe { rocsparse_spmat_get_values(spmat(spMatDescr as _), values as _) })
}

pub unsafe fn hipsparseConstSpMatGetValues(
    spMatDescr: hipsparseConstSpMatDescr_t,
    values: *mut *const c_void,
) -> Status {
    st(unsafe { rocsparse_const_spmat_get_values(const_spmat(spMatDescr as _), values as _) })
}

pub unsafe fn hipsparseSpMatSetValues(spMatDescr: hipsparseSpMatDescr_t, values: *mut c_void) -> Status {
    st(unsafe { rocsparse_spmat_set_values(spmat(spMatDescr as _), values as _) })
}

pub unsafe fn hipsparseSpMatGetStridedBatch(spMatDescr: hipsparseConstSpMatDescr_t, batchCount: *mut c_int) -> Status {
    st(unsafe { rocsparse_spmat_get_strided_batch(const_spmat(spMatDescr as _), batchCount as _) })
}

pub unsafe fn hipsparseSpMatSetStridedBatch(spMatDescr: hipsparseSpMatDescr_t, batchCount: c_int) -> Status {
    st(unsafe { rocsparse_spmat_set_strided_batch(spmat(spMatDescr as _), batchCount as _) })
}

pub unsafe fn hipsparseCooSetStridedBatch(
    spMatDescr: hipsparseSpMatDescr_t,
    batchCount: c_int,
    batchStride: i64,
) -> Status {
    st(unsafe { rocsparse_coo_set_strided_batch(spmat(spMatDescr as _), batchCount as _, batchStride as _) })
}

pub unsafe fn hipsparseCsrSetStridedBatch(
    spMatDescr: hipsparseSpMatDescr_t,
    batchCount: c_int,
    offsetsBatchStride: i64,
    columnsValuesBatchStride: i64,
) -> Status {
    st(unsafe {
        rocsparse_csr_set_strided_batch(
            spmat(spMatDescr as _),
            batchCount as _,
            offsetsBatchStride as _,
            columnsValuesBatchStride as _,
        )
    })
}

pub unsafe fn hipsparseSpMatGetAttribute(
    spMatDescr: hipsparseConstSpMatDescr_t,
    attribute: hipsparseSpMatAttribute_t::Type,
    data: *mut c_void,
    dataSize: usize,
) -> Status {
    st(unsafe { rocsparse_spmat_get_attribute(const_spmat(spMatDescr as _), attribute as _, data as _, dataSize as _) })
}

pub unsafe fn hipsparseSpMatSetAttribute(
    spMatDescr: hipsparseSpMatDescr_t,
    attribute: hipsparseSpMatAttribute_t::Type,
    data: *const c_void,
    dataSize: usize,
) -> Status {
    st(unsafe { rocsparse_spmat_set_attribute(spmat(spMatDescr as _), attribute as _, data as _, dataSize as _) })
}

pub unsafe fn hipsparseCreateDnVec(
    dnVecDescr: *mut hipsparseDnVecDescr_t,
    size: i64,
    values: *mut c_void,
    valueType: hipDataType::Type,
) -> Status {
    st(unsafe { rocsparse_create_dnvec_descr(dnVecDescr as _, size as _, values as _, u::dtype(valueType as _)) })
}

pub unsafe fn hipsparseCreateConstDnVec(
    dnVecDescr: *mut hipsparseConstDnVecDescr_t,
    size: i64,
    values: *const c_void,
    valueType: hipDataType::Type,
) -> Status {
    st(unsafe { rocsparse_create_const_dnvec_descr(dnVecDescr as _, size as _, values as _, u::dtype(valueType as _)) })
}

pub unsafe fn hipsparseDestroyDnVec(dnVecDescr: hipsparseConstDnVecDescr_t) -> Status {
    st(unsafe { rocsparse_destroy_dnvec_descr(dnVecDescr as _) })
}

pub unsafe fn hipsparseDnVecGetValues(dnVecDescr: hipsparseDnVecDescr_t, values: *mut *mut c_void) -> Status {
    st(unsafe { rocsparse_dnvec_get_values(dnVecDescr as _, values as _) })
}

pub unsafe fn hipsparseConstDnVecGetValues(
    dnVecDescr: hipsparseConstDnVecDescr_t,
    values: *mut *const c_void,
) -> Status {
    st(unsafe { rocsparse_const_dnvec_get_values(dnVecDescr as _, values as _) })
}

pub unsafe fn hipsparseDnVecSetValues(dnVecDescr: hipsparseDnVecDescr_t, values: *mut c_void) -> Status {
    st(unsafe { rocsparse_dnvec_set_values(dnVecDescr as _, values as _) })
}

pub unsafe fn hipsparseCreateDnMat(
    dnMatDescr: *mut hipsparseDnMatDescr_t,
    rows: i64,
    cols: i64,
    ld: i64,
    values: *mut c_void,
    valueType: hipDataType::Type,
    order: hipsparseOrder_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_create_dnmat_descr(
            dnMatDescr as _,
            rows as _,
            cols as _,
            ld as _,
            values as _,
            u::dtype(valueType as _),
            u::order(order as _),
        )
    })
}

pub unsafe fn hipsparseCreateConstDnMat(
    dnMatDescr: *mut hipsparseConstDnMatDescr_t,
    rows: i64,
    cols: i64,
    ld: i64,
    values: *const c_void,
    valueType: hipDataType::Type,
    order: hipsparseOrder_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_create_const_dnmat_descr(
            dnMatDescr as _,
            rows as _,
            cols as _,
            ld as _,
            values as _,
            u::dtype(valueType as _),
            u::order(order as _),
        )
    })
}

pub unsafe fn hipsparseDestroyDnMat(dnMatDescr: hipsparseConstDnMatDescr_t) -> Status {
    st(unsafe { rocsparse_destroy_dnmat_descr(dnMatDescr as _) })
}

pub unsafe fn hipsparseDnMatGetValues(dnMatDescr: hipsparseDnMatDescr_t, values: *mut *mut c_void) -> Status {
    st(unsafe { rocsparse_dnmat_get_values(dnMatDescr as _, values as _) })
}

pub unsafe fn hipsparseConstDnMatGetValues(
    dnMatDescr: hipsparseConstDnMatDescr_t,
    values: *mut *const c_void,
) -> Status {
    st(unsafe { rocsparse_const_dnmat_get_values(dnMatDescr as _, values as _) })
}

pub unsafe fn hipsparseDnMatSetValues(dnMatDescr: hipsparseDnMatDescr_t, values: *mut c_void) -> Status {
    st(unsafe { rocsparse_dnmat_set_values(dnMatDescr as _, values as _) })
}

pub unsafe fn hipsparseDnMatGetStridedBatch(
    dnMatDescr: hipsparseConstDnMatDescr_t,
    batchCount: *mut c_int,
    batchStride: *mut i64,
) -> Status {
    st(unsafe { rocsparse_dnmat_get_strided_batch(dnMatDescr as _, batchCount as _, batchStride as _) })
}

pub unsafe fn hipsparseDnMatSetStridedBatch(
    dnMatDescr: hipsparseDnMatDescr_t,
    batchCount: c_int,
    batchStride: i64,
) -> Status {
    st(unsafe { rocsparse_dnmat_set_strided_batch(dnMatDescr as _, batchCount as _, batchStride as _) })
}

// level1/hipsparse_axpyi.cpp

pub unsafe fn hipsparseSaxpyi(
    handle: hipsparseHandle_t,
    nnz: c_int,
    alpha: *const f32,
    xVal: *const f32,
    xInd: *const c_int,
    y: *mut f32,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_saxpyi(handle as _, nnz as _, alpha as _, xVal as _, xInd as _, y as _, u::base(idxBase as _))
    })
}

pub unsafe fn hipsparseDaxpyi(
    handle: hipsparseHandle_t,
    nnz: c_int,
    alpha: *const f64,
    xVal: *const f64,
    xInd: *const c_int,
    y: *mut f64,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_daxpyi(handle as _, nnz as _, alpha as _, xVal as _, xInd as _, y as _, u::base(idxBase as _))
    })
}

pub unsafe fn hipsparseCaxpyi(
    handle: hipsparseHandle_t,
    nnz: c_int,
    alpha: *const hipComplex,
    xVal: *const hipComplex,
    xInd: *const c_int,
    y: *mut hipComplex,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_caxpyi(handle as _, nnz as _, alpha as _, xVal as _, xInd as _, y as _, u::base(idxBase as _))
    })
}

pub unsafe fn hipsparseZaxpyi(
    handle: hipsparseHandle_t,
    nnz: c_int,
    alpha: *const hipDoubleComplex,
    xVal: *const hipDoubleComplex,
    xInd: *const c_int,
    y: *mut hipDoubleComplex,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_zaxpyi(handle as _, nnz as _, alpha as _, xVal as _, xInd as _, y as _, u::base(idxBase as _))
    })
}

// level1/hipsparse_gthr.cpp

pub unsafe fn hipsparseSgthr(
    handle: hipsparseHandle_t,
    nnz: c_int,
    y: *const f32,
    xVal: *mut f32,
    xInd: *const c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_sgthr(handle as _, nnz as _, y as _, xVal as _, xInd as _, u::base(idxBase as _)) })
}

pub unsafe fn hipsparseDgthr(
    handle: hipsparseHandle_t,
    nnz: c_int,
    y: *const f64,
    xVal: *mut f64,
    xInd: *const c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_dgthr(handle as _, nnz as _, y as _, xVal as _, xInd as _, u::base(idxBase as _)) })
}

pub unsafe fn hipsparseCgthr(
    handle: hipsparseHandle_t,
    nnz: c_int,
    y: *const hipComplex,
    xVal: *mut hipComplex,
    xInd: *const c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_cgthr(handle as _, nnz as _, y as _, xVal as _, xInd as _, u::base(idxBase as _)) })
}

pub unsafe fn hipsparseZgthr(
    handle: hipsparseHandle_t,
    nnz: c_int,
    y: *const hipDoubleComplex,
    xVal: *mut hipDoubleComplex,
    xInd: *const c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_zgthr(handle as _, nnz as _, y as _, xVal as _, xInd as _, u::base(idxBase as _)) })
}

// level1/hipsparse_gthrz.cpp

pub unsafe fn hipsparseSgthrz(
    handle: hipsparseHandle_t,
    nnz: c_int,
    y: *mut f32,
    xVal: *mut f32,
    xInd: *const c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_sgthrz(handle as _, nnz as _, y as _, xVal as _, xInd as _, u::base(idxBase as _)) })
}

pub unsafe fn hipsparseDgthrz(
    handle: hipsparseHandle_t,
    nnz: c_int,
    y: *mut f64,
    xVal: *mut f64,
    xInd: *const c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_dgthrz(handle as _, nnz as _, y as _, xVal as _, xInd as _, u::base(idxBase as _)) })
}

pub unsafe fn hipsparseCgthrz(
    handle: hipsparseHandle_t,
    nnz: c_int,
    y: *mut hipComplex,
    xVal: *mut hipComplex,
    xInd: *const c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_cgthrz(handle as _, nnz as _, y as _, xVal as _, xInd as _, u::base(idxBase as _)) })
}

pub unsafe fn hipsparseZgthrz(
    handle: hipsparseHandle_t,
    nnz: c_int,
    y: *mut hipDoubleComplex,
    xVal: *mut hipDoubleComplex,
    xInd: *const c_int,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_zgthrz(handle as _, nnz as _, y as _, xVal as _, xInd as _, u::base(idxBase as _)) })
}

// level1/hipsparse_roti.cpp

pub unsafe fn hipsparseSroti(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *mut f32,
    xInd: *const c_int,
    y: *mut f32,
    c: *const f32,
    s: *const f32,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_sroti(handle as _, nnz as _, xVal as _, xInd as _, y as _, c as _, s as _, u::base(idxBase as _))
    })
}

pub unsafe fn hipsparseDroti(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *mut f64,
    xInd: *const c_int,
    y: *mut f64,
    c: *const f64,
    s: *const f64,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe {
        rocsparse_droti(handle as _, nnz as _, xVal as _, xInd as _, y as _, c as _, s as _, u::base(idxBase as _))
    })
}

// level1/hipsparse_sctr.cpp

pub unsafe fn hipsparseSsctr(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const f32,
    xInd: *const c_int,
    y: *mut f32,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_ssctr(handle as _, nnz as _, xVal as _, xInd as _, y as _, u::base(idxBase as _)) })
}

pub unsafe fn hipsparseDsctr(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const f64,
    xInd: *const c_int,
    y: *mut f64,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_dsctr(handle as _, nnz as _, xVal as _, xInd as _, y as _, u::base(idxBase as _)) })
}

pub unsafe fn hipsparseCsctr(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const hipComplex,
    xInd: *const c_int,
    y: *mut hipComplex,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_csctr(handle as _, nnz as _, xVal as _, xInd as _, y as _, u::base(idxBase as _)) })
}

pub unsafe fn hipsparseZsctr(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const hipDoubleComplex,
    xInd: *const c_int,
    y: *mut hipDoubleComplex,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    st(unsafe { rocsparse_zsctr(handle as _, nnz as _, xVal as _, xInd as _, y as _, u::base(idxBase as _)) })
}

// level2/hipsparse_bsrmv.cpp

pub unsafe fn hipsparseSbsrmv(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    x: *const f32,
    beta: *const f32,
    y: *mut f32,
) -> Status {
    st(unsafe {
        rocsparse_sbsrmv(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            nul(),
            x as _,
            beta as _,
            y as _,
        )
    })
}

pub unsafe fn hipsparseDbsrmv(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    x: *const f64,
    beta: *const f64,
    y: *mut f64,
) -> Status {
    st(unsafe {
        rocsparse_dbsrmv(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            nul(),
            x as _,
            beta as _,
            y as _,
        )
    })
}

pub unsafe fn hipsparseCbsrmv(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    x: *const hipComplex,
    beta: *const hipComplex,
    y: *mut hipComplex,
) -> Status {
    st(unsafe {
        rocsparse_cbsrmv(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            nul(),
            x as _,
            beta as _,
            y as _,
        )
    })
}

pub unsafe fn hipsparseZbsrmv(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    x: *const hipDoubleComplex,
    beta: *const hipDoubleComplex,
    y: *mut hipDoubleComplex,
) -> Status {
    st(unsafe {
        rocsparse_zbsrmv(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            nul(),
            x as _,
            beta as _,
            y as _,
        )
    })
}

// level2/hipsparse_bsrsv.cpp

pub unsafe fn hipsparseXbsrsv2_zeroPivot(
    handle: hipsparseHandle_t,
    info: bsrsv2Info_t,
    position: *mut c_int,
) -> Status {
    st(unsafe { rocsparse_bsrsv_zero_pivot(handle as _, info as _, position as _) })
}

pub unsafe fn hipsparseSbsrsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sbsrsv_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDbsrsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dbsrsv_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCbsrsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_cbsrsv_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZbsrsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zbsrsv_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseSbsrsv2_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sbsrsv_analysis(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDbsrsv2_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dbsrsv_analysis(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCbsrsv2_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cbsrsv_analysis(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZbsrsv2_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zbsrsv_analysis(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseSbsrsv2_solve(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    f: *const f32,
    x: *mut f32,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sbsrsv_solve(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            f as _,
            x as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDbsrsv2_solve(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    f: *const f64,
    x: *mut f64,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dbsrsv_solve(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            f as _,
            x as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCbsrsv2_solve(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    f: *const hipComplex,
    x: *mut hipComplex,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cbsrsv_solve(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            f as _,
            x as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZbsrsv2_solve(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    f: *const hipDoubleComplex,
    x: *mut hipDoubleComplex,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zbsrsv_solve(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            f as _,
            x as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

// level2/hipsparse_bsrxmv.cpp

pub unsafe fn hipsparseSbsrxmv(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    trans: hipsparseOperation_t::Type,
    sizeOfMask: c_int,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    alpha: *const f32,
    descr: hipsparseMatDescr_t,
    bsrVal: *const f32,
    bsrMaskPtr: *const c_int,
    bsrRowPtr: *const c_int,
    bsrEndPtr: *const c_int,
    bsrColInd: *const c_int,
    blockDim: c_int,
    x: *const f32,
    beta: *const f32,
    y: *mut f32,
) -> Status {
    st(unsafe {
        rocsparse_sbsrxmv(
            handle as _,
            u::dir(dir as _),
            u::op(trans as _),
            sizeOfMask as _,
            mb as _,
            nb as _,
            nnzb as _,
            alpha as _,
            descr as _,
            bsrVal as _,
            bsrMaskPtr as _,
            bsrRowPtr as _,
            bsrEndPtr as _,
            bsrColInd as _,
            blockDim as _,
            x as _,
            beta as _,
            y as _,
        )
    })
}

pub unsafe fn hipsparseDbsrxmv(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    trans: hipsparseOperation_t::Type,
    sizeOfMask: c_int,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    alpha: *const f64,
    descr: hipsparseMatDescr_t,
    bsrVal: *const f64,
    bsrMaskPtr: *const c_int,
    bsrRowPtr: *const c_int,
    bsrEndPtr: *const c_int,
    bsrColInd: *const c_int,
    blockDim: c_int,
    x: *const f64,
    beta: *const f64,
    y: *mut f64,
) -> Status {
    st(unsafe {
        rocsparse_dbsrxmv(
            handle as _,
            u::dir(dir as _),
            u::op(trans as _),
            sizeOfMask as _,
            mb as _,
            nb as _,
            nnzb as _,
            alpha as _,
            descr as _,
            bsrVal as _,
            bsrMaskPtr as _,
            bsrRowPtr as _,
            bsrEndPtr as _,
            bsrColInd as _,
            blockDim as _,
            x as _,
            beta as _,
            y as _,
        )
    })
}

pub unsafe fn hipsparseCbsrxmv(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    trans: hipsparseOperation_t::Type,
    sizeOfMask: c_int,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    alpha: *const hipComplex,
    descr: hipsparseMatDescr_t,
    bsrVal: *const hipComplex,
    bsrMaskPtr: *const c_int,
    bsrRowPtr: *const c_int,
    bsrEndPtr: *const c_int,
    bsrColInd: *const c_int,
    blockDim: c_int,
    x: *const hipComplex,
    beta: *const hipComplex,
    y: *mut hipComplex,
) -> Status {
    st(unsafe {
        rocsparse_cbsrxmv(
            handle as _,
            u::dir(dir as _),
            u::op(trans as _),
            sizeOfMask as _,
            mb as _,
            nb as _,
            nnzb as _,
            alpha as _,
            descr as _,
            bsrVal as _,
            bsrMaskPtr as _,
            bsrRowPtr as _,
            bsrEndPtr as _,
            bsrColInd as _,
            blockDim as _,
            x as _,
            beta as _,
            y as _,
        )
    })
}

pub unsafe fn hipsparseZbsrxmv(
    handle: hipsparseHandle_t,
    dir: hipsparseDirection_t::Type,
    trans: hipsparseOperation_t::Type,
    sizeOfMask: c_int,
    mb: c_int,
    nb: c_int,
    nnzb: c_int,
    alpha: *const hipDoubleComplex,
    descr: hipsparseMatDescr_t,
    bsrVal: *const hipDoubleComplex,
    bsrMaskPtr: *const c_int,
    bsrRowPtr: *const c_int,
    bsrEndPtr: *const c_int,
    bsrColInd: *const c_int,
    blockDim: c_int,
    x: *const hipDoubleComplex,
    beta: *const hipDoubleComplex,
    y: *mut hipDoubleComplex,
) -> Status {
    st(unsafe {
        rocsparse_zbsrxmv(
            handle as _,
            u::dir(dir as _),
            u::op(trans as _),
            sizeOfMask as _,
            mb as _,
            nb as _,
            nnzb as _,
            alpha as _,
            descr as _,
            bsrVal as _,
            bsrMaskPtr as _,
            bsrRowPtr as _,
            bsrEndPtr as _,
            bsrColInd as _,
            blockDim as _,
            x as _,
            beta as _,
            y as _,
        )
    })
}

// level2/hipsparse_csrmv.cpp

pub unsafe fn hipsparseScsrmv(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    nnz: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    x: *const f32,
    beta: *const f32,
    y: *mut f32,
) -> Status {
    st(unsafe {
        rocsparse_scsrmv(
            handle as _,
            u::op(transA as _),
            m as _,
            n as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            nul(),
            x as _,
            beta as _,
            y as _,
        )
    })
}

pub unsafe fn hipsparseDcsrmv(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    nnz: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    x: *const f64,
    beta: *const f64,
    y: *mut f64,
) -> Status {
    st(unsafe {
        rocsparse_dcsrmv(
            handle as _,
            u::op(transA as _),
            m as _,
            n as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            nul(),
            x as _,
            beta as _,
            y as _,
        )
    })
}

pub unsafe fn hipsparseCcsrmv(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    nnz: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    x: *const hipComplex,
    beta: *const hipComplex,
    y: *mut hipComplex,
) -> Status {
    st(unsafe {
        rocsparse_ccsrmv(
            handle as _,
            u::op(transA as _),
            m as _,
            n as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            nul(),
            x as _,
            beta as _,
            y as _,
        )
    })
}

pub unsafe fn hipsparseZcsrmv(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    nnz: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    x: *const hipDoubleComplex,
    beta: *const hipDoubleComplex,
    y: *mut hipDoubleComplex,
) -> Status {
    st(unsafe {
        rocsparse_zcsrmv(
            handle as _,
            u::op(transA as _),
            m as _,
            n as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            nul(),
            x as _,
            beta as _,
            y as _,
        )
    })
}

// level2/hipsparse_csrsv.cpp

pub unsafe fn hipsparseScsrsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_scsrsv_buffer_size(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDcsrsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dcsrsv_buffer_size(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCcsrsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_ccsrsv_buffer_size(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZcsrsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zcsrsv_buffer_size(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseScsrsv2_solve(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    f: *const f32,
    x: *mut f32,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_scsrsv_solve(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            f as _,
            x as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDcsrsv2_solve(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    f: *const f64,
    x: *mut f64,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dcsrsv_solve(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            f as _,
            x as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCcsrsv2_solve(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    f: *const hipComplex,
    x: *mut hipComplex,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_ccsrsv_solve(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            f as _,
            x as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZcsrsv2_solve(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    f: *const hipDoubleComplex,
    x: *mut hipDoubleComplex,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zcsrsv_solve(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            f as _,
            x as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

// level2/hipsparse_gemvi.cpp

pub unsafe fn hipsparseSgemvi(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    alpha: *const f32,
    A: *const f32,
    lda: c_int,
    nnz: c_int,
    x: *const f32,
    xInd: *const c_int,
    beta: *const f32,
    y: *mut f32,
    idxBase: hipsparseIndexBase_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sgemvi(
            handle as _,
            u::op(transA as _),
            m as _,
            n as _,
            alpha as _,
            A as _,
            lda as _,
            nnz as _,
            x as _,
            xInd as _,
            beta as _,
            y as _,
            u::base(idxBase as _),
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDgemvi(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    alpha: *const f64,
    A: *const f64,
    lda: c_int,
    nnz: c_int,
    x: *const f64,
    xInd: *const c_int,
    beta: *const f64,
    y: *mut f64,
    idxBase: hipsparseIndexBase_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dgemvi(
            handle as _,
            u::op(transA as _),
            m as _,
            n as _,
            alpha as _,
            A as _,
            lda as _,
            nnz as _,
            x as _,
            xInd as _,
            beta as _,
            y as _,
            u::base(idxBase as _),
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCgemvi(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    alpha: *const hipComplex,
    A: *const hipComplex,
    lda: c_int,
    nnz: c_int,
    x: *const hipComplex,
    xInd: *const c_int,
    beta: *const hipComplex,
    y: *mut hipComplex,
    idxBase: hipsparseIndexBase_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cgemvi(
            handle as _,
            u::op(transA as _),
            m as _,
            n as _,
            alpha as _,
            A as _,
            lda as _,
            nnz as _,
            x as _,
            xInd as _,
            beta as _,
            y as _,
            u::base(idxBase as _),
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZgemvi(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    alpha: *const hipDoubleComplex,
    A: *const hipDoubleComplex,
    lda: c_int,
    nnz: c_int,
    x: *const hipDoubleComplex,
    xInd: *const c_int,
    beta: *const hipDoubleComplex,
    y: *mut hipDoubleComplex,
    idxBase: hipsparseIndexBase_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zgemvi(
            handle as _,
            u::op(transA as _),
            m as _,
            n as _,
            alpha as _,
            A as _,
            lda as _,
            nnz as _,
            x as _,
            xInd as _,
            beta as _,
            y as _,
            u::base(idxBase as _),
            pBuffer as _,
        )
    })
}

// level2/hipsparse_hybmv.cpp

pub unsafe fn hipsparseShybmv(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    hybA: hipsparseHybMat_t,
    x: *const f32,
    beta: *const f32,
    y: *mut f32,
) -> Status {
    st(unsafe {
        rocsparse_shybmv(handle as _, u::op(transA as _), alpha as _, descrA as _, hybA as _, x as _, beta as _, y as _)
    })
}

pub unsafe fn hipsparseDhybmv(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    hybA: hipsparseHybMat_t,
    x: *const f64,
    beta: *const f64,
    y: *mut f64,
) -> Status {
    st(unsafe {
        rocsparse_dhybmv(handle as _, u::op(transA as _), alpha as _, descrA as _, hybA as _, x as _, beta as _, y as _)
    })
}

pub unsafe fn hipsparseChybmv(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    hybA: hipsparseHybMat_t,
    x: *const hipComplex,
    beta: *const hipComplex,
    y: *mut hipComplex,
) -> Status {
    st(unsafe {
        rocsparse_chybmv(handle as _, u::op(transA as _), alpha as _, descrA as _, hybA as _, x as _, beta as _, y as _)
    })
}

pub unsafe fn hipsparseZhybmv(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    hybA: hipsparseHybMat_t,
    x: *const hipDoubleComplex,
    beta: *const hipDoubleComplex,
    y: *mut hipDoubleComplex,
) -> Status {
    st(unsafe {
        rocsparse_zhybmv(handle as _, u::op(transA as _), alpha as _, descrA as _, hybA as _, x as _, beta as _, y as _)
    })
}

// level3/hipsparse_bsrmm.cpp

pub unsafe fn hipsparseSbsrmm(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    mb: c_int,
    n: c_int,
    kb: c_int,
    nnzb: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f32,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    B: *const f32,
    ldb: c_int,
    beta: *const f32,
    C: *mut f32,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_sbsrmm(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transB as _),
            mb as _,
            n as _,
            kb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseDbsrmm(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    mb: c_int,
    n: c_int,
    kb: c_int,
    nnzb: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f64,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    B: *const f64,
    ldb: c_int,
    beta: *const f64,
    C: *mut f64,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_dbsrmm(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transB as _),
            mb as _,
            n as _,
            kb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseCbsrmm(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    mb: c_int,
    n: c_int,
    kb: c_int,
    nnzb: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    B: *const hipComplex,
    ldb: c_int,
    beta: *const hipComplex,
    C: *mut hipComplex,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_cbsrmm(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transB as _),
            mb as _,
            n as _,
            kb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseZbsrmm(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    mb: c_int,
    n: c_int,
    kb: c_int,
    nnzb: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipDoubleComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    B: *const hipDoubleComplex,
    ldb: c_int,
    beta: *const hipDoubleComplex,
    C: *mut hipDoubleComplex,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_zbsrmm(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transB as _),
            mb as _,
            n as _,
            kb as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

// level3/hipsparse_bsrsm.cpp

pub unsafe fn hipsparseSbsrsm2_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sbsrsm_analysis(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDbsrsm2_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dbsrsm_analysis(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCbsrsm2_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cbsrsm_analysis(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZbsrsm2_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zbsrsm_analysis(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseSbsrsm2_solve(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    B: *const f32,
    ldb: c_int,
    X: *mut f32,
    ldx: c_int,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sbsrsm_solve(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            B as _,
            ldb as _,
            X as _,
            ldx as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDbsrsm2_solve(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    B: *const f64,
    ldb: c_int,
    X: *mut f64,
    ldx: c_int,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dbsrsm_solve(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            B as _,
            ldb as _,
            X as _,
            ldx as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCbsrsm2_solve(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    B: *const hipComplex,
    ldb: c_int,
    X: *mut hipComplex,
    ldx: c_int,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cbsrsm_solve(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            B as _,
            ldb as _,
            X as _,
            ldx as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZbsrsm2_solve(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *const hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    B: *const hipDoubleComplex,
    ldb: c_int,
    X: *mut hipDoubleComplex,
    ldx: c_int,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zbsrsm_solve(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            alpha as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            B as _,
            ldb as _,
            X as _,
            ldx as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

// level3/hipsparse_csrmm.cpp

pub unsafe fn hipsparseScsrmm(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const f32,
    ldb: c_int,
    beta: *const f32,
    C: *mut f32,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_scsrmm(
            handle as _,
            u::op(transA as _),
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseDcsrmm(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const f64,
    ldb: c_int,
    beta: *const f64,
    C: *mut f64,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_dcsrmm(
            handle as _,
            u::op(transA as _),
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseCcsrmm(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const hipComplex,
    ldb: c_int,
    beta: *const hipComplex,
    C: *mut hipComplex,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_ccsrmm(
            handle as _,
            u::op(transA as _),
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseZcsrmm(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const hipDoubleComplex,
    ldb: c_int,
    beta: *const hipDoubleComplex,
    C: *mut hipDoubleComplex,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_zcsrmm(
            handle as _,
            u::op(transA as _),
            rocsparse_operation_none,
            m as _,
            n as _,
            k as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseScsrmm2(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const f32,
    ldb: c_int,
    beta: *const f32,
    C: *mut f32,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_scsrmm(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            n as _,
            k as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseDcsrmm2(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const f64,
    ldb: c_int,
    beta: *const f64,
    C: *mut f64,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_dcsrmm(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            n as _,
            k as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseCcsrmm2(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const hipComplex,
    ldb: c_int,
    beta: *const hipComplex,
    C: *mut hipComplex,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_ccsrmm(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            n as _,
            k as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

pub unsafe fn hipsparseZcsrmm2(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const hipDoubleComplex,
    ldb: c_int,
    beta: *const hipDoubleComplex,
    C: *mut hipDoubleComplex,
    ldc: c_int,
) -> Status {
    st(unsafe {
        rocsparse_zcsrmm(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            n as _,
            k as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            beta as _,
            C as _,
            ldc as _,
        )
    })
}

// level3/hipsparse_csrsm.cpp

pub unsafe fn hipsparseScsrsm2_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const f32,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_scsrsm_buffer_size(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDcsrsm2_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const f64,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dcsrsm_buffer_size(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCcsrsm2_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const hipComplex,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_ccsrsm_buffer_size(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZcsrsm2_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const hipDoubleComplex,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zcsrsm_buffer_size(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseScsrsm2_analysis(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const f32,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_scsrsm_analysis(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDcsrsm2_analysis(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const f64,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dcsrsm_analysis(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCcsrsm2_analysis(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const hipComplex,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_ccsrsm_analysis(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZcsrsm2_analysis(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *const hipDoubleComplex,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zcsrsm_analysis(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_analysis_policy_force,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseScsrsm2_solve(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const f32,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *mut f32,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_scsrsm_solve(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDcsrsm2_solve(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const f64,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *mut f64,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dcsrsm_solve(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCcsrsm2_solve(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const hipComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *mut hipComplex,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_ccsrsm_solve(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZcsrsm2_solve(
    handle: hipsparseHandle_t,
    algo: c_int,
    transA: hipsparseOperation_t::Type,
    transB: hipsparseOperation_t::Type,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const hipDoubleComplex,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    B: *mut hipDoubleComplex,
    ldb: c_int,
    info: csrsm2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zcsrsm_solve(
            handle as _,
            u::op(transA as _),
            u::op(transB as _),
            m as _,
            nrhs as _,
            nnz as _,
            alpha as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            B as _,
            ldb as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

// precond/hipsparse_bsric0.cpp

pub unsafe fn hipsparseSbsric02(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *mut f32,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sbsric0(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDbsric02(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *mut f64,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dbsric0(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCbsric02(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *mut hipComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cbsric0(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZbsric02(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *mut hipDoubleComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zbsric0(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

// precond/hipsparse_bsrilu0.cpp

pub unsafe fn hipsparseSbsrilu02_numericBoost(
    handle: hipsparseHandle_t,
    info: bsrilu02Info_t,
    enable_boost: c_int,
    tol: *mut f64,
    boost_val: *mut f32,
) -> Status {
    st(unsafe {
        rocsparse_dsbsrilu0_numeric_boost(handle as _, info as _, enable_boost as _, tol as _, boost_val as _)
    })
}

pub unsafe fn hipsparseDbsrilu02_numericBoost(
    handle: hipsparseHandle_t,
    info: bsrilu02Info_t,
    enable_boost: c_int,
    tol: *mut f64,
    boost_val: *mut f64,
) -> Status {
    st(unsafe { rocsparse_dbsrilu0_numeric_boost(handle as _, info as _, enable_boost as _, tol as _, boost_val as _) })
}

pub unsafe fn hipsparseCbsrilu02_numericBoost(
    handle: hipsparseHandle_t,
    info: bsrilu02Info_t,
    enable_boost: c_int,
    tol: *mut f64,
    boost_val: *mut hipComplex,
) -> Status {
    st(unsafe {
        rocsparse_dcbsrilu0_numeric_boost(handle as _, info as _, enable_boost as _, tol as _, boost_val as _)
    })
}

pub unsafe fn hipsparseZbsrilu02_numericBoost(
    handle: hipsparseHandle_t,
    info: bsrilu02Info_t,
    enable_boost: c_int,
    tol: *mut f64,
    boost_val: *mut hipDoubleComplex,
) -> Status {
    st(unsafe { rocsparse_zbsrilu0_numeric_boost(handle as _, info as _, enable_boost as _, tol as _, boost_val as _) })
}

pub unsafe fn hipsparseSbsrilu02(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA_valM: *mut f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sbsrilu0(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA_valM as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDbsrilu02(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA_valM: *mut f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dbsrilu0(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA_valM as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCbsrilu02(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA_valM: *mut hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cbsrilu0(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA_valM as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZbsrilu02(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA_valM: *mut hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zbsrilu0(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA_valM as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

// precond/hipsparse_csric0.cpp

pub unsafe fn hipsparseScsric02_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_scsric0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDcsric02_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dcsric0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCcsric02_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_ccsric0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZcsric02_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zcsric0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseScsric02(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA_valM: *mut f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_scsric0(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA_valM as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDcsric02(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA_valM: *mut f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dcsric0(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA_valM as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCcsric02(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA_valM: *mut hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_ccsric0(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA_valM as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZcsric02(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA_valM: *mut hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zcsric0(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA_valM as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

// precond/hipsparse_csrilu0.cpp

pub unsafe fn hipsparseScsrilu02_numericBoost(
    handle: hipsparseHandle_t,
    info: csrilu02Info_t,
    enable_boost: c_int,
    tol: *mut f64,
    boost_val: *mut f32,
) -> Status {
    st(unsafe {
        rocsparse_dscsrilu0_numeric_boost(handle as _, info as _, enable_boost as _, tol as _, boost_val as _)
    })
}

pub unsafe fn hipsparseDcsrilu02_numericBoost(
    handle: hipsparseHandle_t,
    info: csrilu02Info_t,
    enable_boost: c_int,
    tol: *mut f64,
    boost_val: *mut f64,
) -> Status {
    st(unsafe { rocsparse_dcsrilu0_numeric_boost(handle as _, info as _, enable_boost as _, tol as _, boost_val as _) })
}

pub unsafe fn hipsparseCcsrilu02_numericBoost(
    handle: hipsparseHandle_t,
    info: csrilu02Info_t,
    enable_boost: c_int,
    tol: *mut f64,
    boost_val: *mut hipComplex,
) -> Status {
    st(unsafe {
        rocsparse_dccsrilu0_numeric_boost(handle as _, info as _, enable_boost as _, tol as _, boost_val as _)
    })
}

pub unsafe fn hipsparseZcsrilu02_numericBoost(
    handle: hipsparseHandle_t,
    info: csrilu02Info_t,
    enable_boost: c_int,
    tol: *mut f64,
    boost_val: *mut hipDoubleComplex,
) -> Status {
    st(unsafe { rocsparse_zcsrilu0_numeric_boost(handle as _, info as _, enable_boost as _, tol as _, boost_val as _) })
}

pub unsafe fn hipsparseScsrilu02_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_scsrilu0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDcsrilu02_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dcsrilu0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCcsrilu02_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_ccsrilu0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZcsrilu02_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zcsrilu0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseScsrilu02(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA_valM: *mut f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_scsrilu0(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA_valM as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDcsrilu02(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA_valM: *mut f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dcsrilu0(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA_valM as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCcsrilu02(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA_valM: *mut hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_ccsrilu0(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA_valM as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZcsrilu02(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA_valM: *mut hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zcsrilu0(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA_valM as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            rocsparse_solve_policy_auto,
            pBuffer as _,
        )
    })
}

// precond/hipsparse_gpsv_interleaved_batch.cpp

pub unsafe fn hipsparseSgpsvInterleavedBatch(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    ds: *mut f32,
    dl: *mut f32,
    d: *mut f32,
    du: *mut f32,
    dw: *mut f32,
    x: *mut f32,
    batchCount: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sgpsv_interleaved_batch(
            handle as _,
            algo as _,
            m as _,
            ds as _,
            dl as _,
            d as _,
            du as _,
            dw as _,
            x as _,
            batchCount as _,
            batchCount as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDgpsvInterleavedBatch(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    ds: *mut f64,
    dl: *mut f64,
    d: *mut f64,
    du: *mut f64,
    dw: *mut f64,
    x: *mut f64,
    batchCount: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dgpsv_interleaved_batch(
            handle as _,
            algo as _,
            m as _,
            ds as _,
            dl as _,
            d as _,
            du as _,
            dw as _,
            x as _,
            batchCount as _,
            batchCount as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCgpsvInterleavedBatch(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    ds: *mut hipComplex,
    dl: *mut hipComplex,
    d: *mut hipComplex,
    du: *mut hipComplex,
    dw: *mut hipComplex,
    x: *mut hipComplex,
    batchCount: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cgpsv_interleaved_batch(
            handle as _,
            algo as _,
            m as _,
            ds as _,
            dl as _,
            d as _,
            du as _,
            dw as _,
            x as _,
            batchCount as _,
            batchCount as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZgpsvInterleavedBatch(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    ds: *mut hipDoubleComplex,
    dl: *mut hipDoubleComplex,
    d: *mut hipDoubleComplex,
    du: *mut hipDoubleComplex,
    dw: *mut hipDoubleComplex,
    x: *mut hipDoubleComplex,
    batchCount: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zgpsv_interleaved_batch(
            handle as _,
            algo as _,
            m as _,
            ds as _,
            dl as _,
            d as _,
            du as _,
            dw as _,
            x as _,
            batchCount as _,
            batchCount as _,
            pBuffer as _,
        )
    })
}

// precond/hipsparse_gtsv.cpp

pub unsafe fn hipsparseSgtsv2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const f32,
    d: *const f32,
    du: *const f32,
    B: *mut f32,
    ldb: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sgtsv(handle as _, m as _, n as _, dl as _, d as _, du as _, B as _, ldb as _, pBuffer as _)
    })
}

pub unsafe fn hipsparseDgtsv2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const f64,
    d: *const f64,
    du: *const f64,
    B: *mut f64,
    ldb: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dgtsv(handle as _, m as _, n as _, dl as _, d as _, du as _, B as _, ldb as _, pBuffer as _)
    })
}

pub unsafe fn hipsparseCgtsv2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const hipComplex,
    d: *const hipComplex,
    du: *const hipComplex,
    B: *mut hipComplex,
    ldb: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cgtsv(handle as _, m as _, n as _, dl as _, d as _, du as _, B as _, ldb as _, pBuffer as _)
    })
}

pub unsafe fn hipsparseZgtsv2(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const hipDoubleComplex,
    d: *const hipDoubleComplex,
    du: *const hipDoubleComplex,
    B: *mut hipDoubleComplex,
    ldb: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zgtsv(handle as _, m as _, n as _, dl as _, d as _, du as _, B as _, ldb as _, pBuffer as _)
    })
}

// precond/hipsparse_gtsv_interleaved_batch.cpp

pub unsafe fn hipsparseSgtsvInterleavedBatch(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    dl: *mut f32,
    d: *mut f32,
    du: *mut f32,
    x: *mut f32,
    batchCount: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sgtsv_interleaved_batch(
            handle as _,
            algo as _,
            m as _,
            dl as _,
            d as _,
            du as _,
            x as _,
            batchCount as _,
            batchCount as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDgtsvInterleavedBatch(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    dl: *mut f64,
    d: *mut f64,
    du: *mut f64,
    x: *mut f64,
    batchCount: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dgtsv_interleaved_batch(
            handle as _,
            algo as _,
            m as _,
            dl as _,
            d as _,
            du as _,
            x as _,
            batchCount as _,
            batchCount as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCgtsvInterleavedBatch(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    dl: *mut hipComplex,
    d: *mut hipComplex,
    du: *mut hipComplex,
    x: *mut hipComplex,
    batchCount: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cgtsv_interleaved_batch(
            handle as _,
            algo as _,
            m as _,
            dl as _,
            d as _,
            du as _,
            x as _,
            batchCount as _,
            batchCount as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZgtsvInterleavedBatch(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    dl: *mut hipDoubleComplex,
    d: *mut hipDoubleComplex,
    du: *mut hipDoubleComplex,
    x: *mut hipDoubleComplex,
    batchCount: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zgtsv_interleaved_batch(
            handle as _,
            algo as _,
            m as _,
            dl as _,
            d as _,
            du as _,
            x as _,
            batchCount as _,
            batchCount as _,
            pBuffer as _,
        )
    })
}

// precond/hipsparse_gtsv_nopivot.cpp

pub unsafe fn hipsparseSgtsv2_nopivot(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const f32,
    d: *const f32,
    du: *const f32,
    B: *mut f32,
    ldb: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sgtsv_no_pivot(handle as _, m as _, n as _, dl as _, d as _, du as _, B as _, ldb as _, pBuffer as _)
    })
}

pub unsafe fn hipsparseDgtsv2_nopivot(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const f64,
    d: *const f64,
    du: *const f64,
    B: *mut f64,
    ldb: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dgtsv_no_pivot(handle as _, m as _, n as _, dl as _, d as _, du as _, B as _, ldb as _, pBuffer as _)
    })
}

pub unsafe fn hipsparseCgtsv2_nopivot(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const hipComplex,
    d: *const hipComplex,
    du: *const hipComplex,
    B: *mut hipComplex,
    ldb: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cgtsv_no_pivot(handle as _, m as _, n as _, dl as _, d as _, du as _, B as _, ldb as _, pBuffer as _)
    })
}

pub unsafe fn hipsparseZgtsv2_nopivot(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const hipDoubleComplex,
    d: *const hipDoubleComplex,
    du: *const hipDoubleComplex,
    B: *mut hipDoubleComplex,
    ldb: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zgtsv_no_pivot(handle as _, m as _, n as _, dl as _, d as _, du as _, B as _, ldb as _, pBuffer as _)
    })
}

// precond/hipsparse_gtsv_strided_batch.cpp

pub unsafe fn hipsparseSgtsv2StridedBatch(
    handle: hipsparseHandle_t,
    m: c_int,
    dl: *const f32,
    d: *const f32,
    du: *const f32,
    x: *mut f32,
    batchCount: c_int,
    batchStride: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_sgtsv_no_pivot_strided_batch(
            handle as _,
            m as _,
            dl as _,
            d as _,
            du as _,
            x as _,
            batchCount as _,
            batchStride as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseDgtsv2StridedBatch(
    handle: hipsparseHandle_t,
    m: c_int,
    dl: *const f64,
    d: *const f64,
    du: *const f64,
    x: *mut f64,
    batchCount: c_int,
    batchStride: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_dgtsv_no_pivot_strided_batch(
            handle as _,
            m as _,
            dl as _,
            d as _,
            du as _,
            x as _,
            batchCount as _,
            batchStride as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseCgtsv2StridedBatch(
    handle: hipsparseHandle_t,
    m: c_int,
    dl: *const hipComplex,
    d: *const hipComplex,
    du: *const hipComplex,
    x: *mut hipComplex,
    batchCount: c_int,
    batchStride: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_cgtsv_no_pivot_strided_batch(
            handle as _,
            m as _,
            dl as _,
            d as _,
            du as _,
            x as _,
            batchCount as _,
            batchStride as _,
            pBuffer as _,
        )
    })
}

pub unsafe fn hipsparseZgtsv2StridedBatch(
    handle: hipsparseHandle_t,
    m: c_int,
    dl: *const hipDoubleComplex,
    d: *const hipDoubleComplex,
    du: *const hipDoubleComplex,
    x: *mut hipDoubleComplex,
    batchCount: c_int,
    batchStride: c_int,
    pBuffer: *mut c_void,
) -> Status {
    st(unsafe {
        rocsparse_zgtsv_no_pivot_strided_batch(
            handle as _,
            m as _,
            dl as _,
            d as _,
            du as _,
            x as _,
            batchCount as _,
            batchStride as _,
            pBuffer as _,
        )
    })
}

// reorder/hipsparse_csrcolor.cpp

pub unsafe fn hipsparseScsrcolor(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f32,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    fractionToColor: *const f32,
    ncolors: *mut c_int,
    coloring: *mut c_int,
    reordering: *mut c_int,
    info: hipsparseColorInfo_t,
) -> Status {
    st(unsafe {
        rocsparse_scsrcolor(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            fractionToColor as _,
            ncolors as _,
            coloring as _,
            reordering as _,
            info as _,
        )
    })
}

pub unsafe fn hipsparseDcsrcolor(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const f64,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    fractionToColor: *const f64,
    ncolors: *mut c_int,
    coloring: *mut c_int,
    reordering: *mut c_int,
    info: hipsparseColorInfo_t,
) -> Status {
    st(unsafe {
        rocsparse_dcsrcolor(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            fractionToColor as _,
            ncolors as _,
            coloring as _,
            reordering as _,
            info as _,
        )
    })
}

pub unsafe fn hipsparseCcsrcolor(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const hipComplex,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    fractionToColor: *const f32,
    ncolors: *mut c_int,
    coloring: *mut c_int,
    reordering: *mut c_int,
    info: hipsparseColorInfo_t,
) -> Status {
    st(unsafe {
        rocsparse_ccsrcolor(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            fractionToColor as _,
            ncolors as _,
            coloring as _,
            reordering as _,
            info as _,
        )
    })
}

pub unsafe fn hipsparseZcsrcolor(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrValA: *const hipDoubleComplex,
    csrRowPtrA: *const c_int,
    csrColIndA: *const c_int,
    fractionToColor: *const f64,
    ncolors: *mut c_int,
    coloring: *mut c_int,
    reordering: *mut c_int,
    info: hipsparseColorInfo_t,
) -> Status {
    st(unsafe {
        rocsparse_zcsrcolor(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrValA as _,
            csrRowPtrA as _,
            csrColIndA as _,
            fractionToColor as _,
            ncolors as _,
            coloring as _,
            reordering as _,
            info as _,
        )
    })
}

// generic/hipsparse_spmm.cpp

pub unsafe fn hipsparseSpMM_preprocess(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstDnMatDescr_t,
    beta: *const c_void,
    matC: hipsparseDnMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpMMAlg_t::Type,
    externalBuffer: *mut c_void,
) -> Status {
    let mut bufferSize = 0usize;
    st(unsafe {
        rocsparse_spmm(
            handle as _,
            u::op(opA as _),
            u::op(opB as _),
            alpha as _,
            const_spmat(matA as _),
            matB as _,
            beta as _,
            matC as _,
            u::dtype(computeType as _),
            u::spmm_alg(alg as _),
            rocsparse_spmm_stage_preprocess,
            &raw mut bufferSize,
            externalBuffer as _,
        )
    })
}

pub unsafe fn hipsparseSpMM(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstDnMatDescr_t,
    beta: *const c_void,
    matC: hipsparseDnMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpMMAlg_t::Type,
    externalBuffer: *mut c_void,
) -> Status {
    let mut bufferSize = 0usize;
    st(unsafe {
        rocsparse_spmm(
            handle as _,
            u::op(opA as _),
            u::op(opB as _),
            alpha as _,
            const_spmat(matA as _),
            matB as _,
            beta as _,
            matC as _,
            u::dtype(computeType as _),
            u::spmm_alg(alg as _),
            rocsparse_spmm_stage_compute,
            &raw mut bufferSize,
            externalBuffer as _,
        )
    })
}

// generic/hipsparse_spvv.cpp

pub unsafe fn hipsparseSpVV(
    handle: hipsparseHandle_t,
    opX: hipsparseOperation_t::Type,
    vecX: hipsparseConstSpVecDescr_t,
    vecY: hipsparseConstDnVecDescr_t,
    result: *mut c_void,
    computeType: hipDataType::Type,
    externalBuffer: *mut c_void,
) -> Status {
    let mut bufferSize = 0usize;
    if externalBuffer.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    st(unsafe {
        rocsparse_spvv(
            handle as _,
            u::op(opX as _),
            vecX as _,
            vecY as _,
            result as _,
            u::dtype(computeType as _),
            &raw mut bufferSize,
            externalBuffer as _,
        )
    })
}

// level1/hipsparse_dotci.cpp

pub unsafe fn hipsparseCdotci(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const hipComplex,
    xInd: *const c_int,
    y: *const hipComplex,
    result: *mut hipComplex,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_cdotci(handle as _, nnz as _, xVal as _, xInd as _, y as _, result as _, u::base(idxBase as _)));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseZdotci(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const hipDoubleComplex,
    xInd: *const c_int,
    y: *const hipDoubleComplex,
    result: *mut hipDoubleComplex,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_zdotci(handle as _, nnz as _, xVal as _, xInd as _, y as _, result as _, u::base(idxBase as _)));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

// level1/hipsparse_doti.cpp

pub unsafe fn hipsparseSdoti(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const f32,
    xInd: *const c_int,
    y: *const f32,
    result: *mut f32,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_sdoti(handle as _, nnz as _, xVal as _, xInd as _, y as _, result as _, u::base(idxBase as _)));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseDdoti(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const f64,
    xInd: *const c_int,
    y: *const f64,
    result: *mut f64,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_ddoti(handle as _, nnz as _, xVal as _, xInd as _, y as _, result as _, u::base(idxBase as _)));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseCdoti(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const hipComplex,
    xInd: *const c_int,
    y: *const hipComplex,
    result: *mut hipComplex,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_cdoti(handle as _, nnz as _, xVal as _, xInd as _, y as _, result as _, u::base(idxBase as _)));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseZdoti(
    handle: hipsparseHandle_t,
    nnz: c_int,
    xVal: *const hipDoubleComplex,
    xInd: *const c_int,
    y: *const hipDoubleComplex,
    result: *mut hipDoubleComplex,
    idxBase: hipsparseIndexBase_t::Type,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_zdoti(handle as _, nnz as _, xVal as _, xInd as _, y as _, result as _, u::base(idxBase as _)));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

// level2/hipsparse_bsrsv.cpp

pub unsafe fn hipsparseSbsrsv2_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_sbsrsv_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseDbsrsv2_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_dbsrsv_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseCbsrsv2_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_cbsrsv_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseZbsrsv2_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsv2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_zbsrsv_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

// level2/hipsparse_csrsv.cpp

pub unsafe fn hipsparseXcsrsv2_zeroPivot(
    handle: hipsparseHandle_t,
    info: csrsv2Info_t,
    position: *mut c_int,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_csrsv_zero_pivot(handle as _, nul(), info as _, position as _));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseScsrsv2_bufferSize(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_scsrsv_buffer_size(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseDcsrsv2_bufferSize(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_dcsrsv_buffer_size(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseCcsrsv2_bufferSize(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_ccsrsv_buffer_size(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseZcsrsv2_bufferSize(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_zcsrsv_buffer_size(
            handle as _,
            u::op(transA as _),
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseScsrsv2_analysis(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_scsrsv_analysis(
        handle as _,
        u::op(transA as _),
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseDcsrsv2_analysis(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_dcsrsv_analysis(
        handle as _,
        u::op(transA as _),
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseCcsrsv2_analysis(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_ccsrsv_analysis(
        handle as _,
        u::op(transA as _),
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseZcsrsv2_analysis(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrsv2Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_zcsrsv_analysis(
        handle as _,
        u::op(transA as _),
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

// level2/hipsparse_gemvi.cpp

pub unsafe fn hipsparseSgemvi_bufferSize(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    nnz: c_int,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = st(unsafe {
        rocsparse_sgemvi_buffer_size(handle as _, u::op(transA as _), m as _, n as _, nnz as _, &raw mut buffer_size)
    });
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    status
}

pub unsafe fn hipsparseDgemvi_bufferSize(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    nnz: c_int,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = st(unsafe {
        rocsparse_dgemvi_buffer_size(handle as _, u::op(transA as _), m as _, n as _, nnz as _, &raw mut buffer_size)
    });
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    status
}

pub unsafe fn hipsparseCgemvi_bufferSize(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    nnz: c_int,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = st(unsafe {
        rocsparse_cgemvi_buffer_size(handle as _, u::op(transA as _), m as _, n as _, nnz as _, &raw mut buffer_size)
    });
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    status
}

pub unsafe fn hipsparseZgemvi_bufferSize(
    handle: hipsparseHandle_t,
    transA: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    nnz: c_int,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = st(unsafe {
        rocsparse_zgemvi_buffer_size(handle as _, u::op(transA as _), m as _, n as _, nnz as _, &raw mut buffer_size)
    });
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    status
}

// level3/hipsparse_bsrsm.cpp

pub unsafe fn hipsparseXbsrsm2_zeroPivot(
    handle: hipsparseHandle_t,
    info: bsrsm2Info_t,
    position: *mut c_int,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_bsrsm_zero_pivot(handle as _, info as _, position as _));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSbsrsm2_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut size = 0usize;
    let status = st(unsafe {
        rocsparse_sbsrsm_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut size,
        )
    });
    unsafe { *pBufferSizeInBytes = size as c_int };
    status
}

pub unsafe fn hipsparseDbsrsm2_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut size = 0usize;
    let status = st(unsafe {
        rocsparse_dbsrsm_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut size,
        )
    });
    unsafe { *pBufferSizeInBytes = size as c_int };
    status
}

pub unsafe fn hipsparseCbsrsm2_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut size = 0usize;
    let status = st(unsafe {
        rocsparse_cbsrsm_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut size,
        )
    });
    unsafe { *pBufferSizeInBytes = size as c_int };
    status
}

pub unsafe fn hipsparseZbsrsm2_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    transA: hipsparseOperation_t::Type,
    transX: hipsparseOperation_t::Type,
    mb: c_int,
    nrhs: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrsm2Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut size = 0usize;
    let status = st(unsafe {
        rocsparse_zbsrsm_buffer_size(
            handle as _,
            u::dir(dirA as _),
            u::op(transA as _),
            u::op(transX as _),
            mb as _,
            nrhs as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut size,
        )
    });
    unsafe { *pBufferSizeInBytes = size as c_int };
    status
}

// level3/hipsparse_csrsm.cpp

pub unsafe fn hipsparseXcsrsm2_zeroPivot(
    handle: hipsparseHandle_t,
    info: csrsm2Info_t,
    position: *mut c_int,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_csrsm_zero_pivot(handle as _, info as _, position as _));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

// precond/hipsparse_bsric0.cpp

pub unsafe fn hipsparseXbsric02_zeroPivot(
    handle: hipsparseHandle_t,
    info: bsric02Info_t,
    position: *mut c_int,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_bsric0_zero_pivot(handle as _, info as _, position as _));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSbsric02_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *mut f32,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_sbsric0_buffer_size(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseDbsric02_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *mut f64,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_dbsric0_buffer_size(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseCbsric02_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *mut hipComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_cbsric0_buffer_size(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseZbsric02_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *mut hipDoubleComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_zbsric0_buffer_size(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrValA as _,
            bsrRowPtrA as _,
            bsrColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseSbsric02_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f32,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_sbsric0_analysis(
        handle as _,
        u::dir(dirA as _),
        mb as _,
        nnzb as _,
        descrA as _,
        bsrValA as _,
        bsrRowPtrA as _,
        bsrColIndA as _,
        blockDim as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseDbsric02_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const f64,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_dbsric0_analysis(
        handle as _,
        u::dir(dirA as _),
        mb as _,
        nnzb as _,
        descrA as _,
        bsrValA as _,
        bsrRowPtrA as _,
        bsrColIndA as _,
        blockDim as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseCbsric02_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_cbsric0_analysis(
        handle as _,
        u::dir(dirA as _),
        mb as _,
        nnzb as _,
        descrA as _,
        bsrValA as _,
        bsrRowPtrA as _,
        bsrColIndA as _,
        blockDim as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseZbsric02_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrValA: *const hipDoubleComplex,
    bsrRowPtrA: *const c_int,
    bsrColIndA: *const c_int,
    blockDim: c_int,
    info: bsric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_zbsric0_analysis(
        handle as _,
        u::dir(dirA as _),
        mb as _,
        nnzb as _,
        descrA as _,
        bsrValA as _,
        bsrRowPtrA as _,
        bsrColIndA as _,
        blockDim as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

// precond/hipsparse_bsrilu0.cpp

pub unsafe fn hipsparseXbsrilu02_zeroPivot(
    handle: hipsparseHandle_t,
    info: bsrilu02Info_t,
    position: *mut c_int,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_bsrilu0_zero_pivot(handle as _, info as _, position as _));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSbsrilu02_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_sbsrilu0_buffer_size(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseDbsrilu02_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_dbsrilu0_buffer_size(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseCbsrilu02_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_cbsrilu0_buffer_size(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseZbsrilu02_bufferSize(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_zbsrilu0_buffer_size(
            handle as _,
            u::dir(dirA as _),
            mb as _,
            nnzb as _,
            descrA as _,
            bsrSortedValA as _,
            bsrSortedRowPtrA as _,
            bsrSortedColIndA as _,
            blockDim as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseSbsrilu02_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f32,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_sbsrilu0_analysis(
        handle as _,
        u::dir(dirA as _),
        mb as _,
        nnzb as _,
        descrA as _,
        bsrSortedValA as _,
        bsrSortedRowPtrA as _,
        bsrSortedColIndA as _,
        blockDim as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseDbsrilu02_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut f64,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_dbsrilu0_analysis(
        handle as _,
        u::dir(dirA as _),
        mb as _,
        nnzb as _,
        descrA as _,
        bsrSortedValA as _,
        bsrSortedRowPtrA as _,
        bsrSortedColIndA as _,
        blockDim as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseCbsrilu02_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_cbsrilu0_analysis(
        handle as _,
        u::dir(dirA as _),
        mb as _,
        nnzb as _,
        descrA as _,
        bsrSortedValA as _,
        bsrSortedRowPtrA as _,
        bsrSortedColIndA as _,
        blockDim as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseZbsrilu02_analysis(
    handle: hipsparseHandle_t,
    dirA: hipsparseDirection_t::Type,
    mb: c_int,
    nnzb: c_int,
    descrA: hipsparseMatDescr_t,
    bsrSortedValA: *mut hipDoubleComplex,
    bsrSortedRowPtrA: *const c_int,
    bsrSortedColIndA: *const c_int,
    blockDim: c_int,
    info: bsrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_zbsrilu0_analysis(
        handle as _,
        u::dir(dirA as _),
        mb as _,
        nnzb as _,
        descrA as _,
        bsrSortedValA as _,
        bsrSortedRowPtrA as _,
        bsrSortedColIndA as _,
        blockDim as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

// precond/hipsparse_csric0.cpp

pub unsafe fn hipsparseXcsric02_zeroPivot(
    handle: hipsparseHandle_t,
    info: csric02Info_t,
    position: *mut c_int,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_csric0_zero_pivot(handle as _, info as _, position as _));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseScsric02_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_scsric0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseDcsric02_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_dcsric0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseCcsric02_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_ccsric0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseZcsric02_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_zcsric0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseScsric02_analysis(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_scsric0_analysis(
        handle as _,
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseDcsric02_analysis(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_dcsric0_analysis(
        handle as _,
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseCcsric02_analysis(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_ccsric0_analysis(
        handle as _,
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseZcsric02_analysis(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csric02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_zcsric0_analysis(
        handle as _,
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

// precond/hipsparse_csrilu0.cpp

pub unsafe fn hipsparseXcsrilu02_zeroPivot(
    handle: hipsparseHandle_t,
    info: csrilu02Info_t,
    position: *mut c_int,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_csrilu0_zero_pivot(handle as _, info as _, position as _));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseScsrilu02_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_scsrilu0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseDcsrilu02_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_dcsrilu0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseCcsrilu02_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_ccsrilu0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseZcsrilu02_bufferSize(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *mut hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    pBufferSizeInBytes: *mut c_int,
) -> Status {
    if pBufferSizeInBytes.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut buffer_size = 0usize;
    let status = unsafe {
        rocsparse_zcsrilu0_buffer_size(
            handle as _,
            m as _,
            nnz as _,
            descrA as _,
            csrSortedValA as _,
            csrSortedRowPtrA as _,
            csrSortedColIndA as _,
            info as _,
            &raw mut buffer_size,
        )
    };
    unsafe { *pBufferSizeInBytes = buffer_size as c_int };
    st(status)
}

pub unsafe fn hipsparseScsrilu02_analysis(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f32,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_scsrilu0_analysis(
        handle as _,
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseDcsrilu02_analysis(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const f64,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_dcsrilu0_analysis(
        handle as _,
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseCcsrilu02_analysis(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_ccsrilu0_analysis(
        handle as _,
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseZcsrilu02_analysis(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descrA: hipsparseMatDescr_t,
    csrSortedValA: *const hipDoubleComplex,
    csrSortedRowPtrA: *const c_int,
    csrSortedColIndA: *const c_int,
    info: csrilu02Info_t,
    policy: hipsparseSolvePolicy_t::Type,
    pBuffer: *mut c_void,
) -> Status {
    let stream = or_ret!(get_stream(handle));
    roc!(rocsparse_zcsrilu0_analysis(
        handle as _,
        m as _,
        nnz as _,
        descrA as _,
        csrSortedValA as _,
        csrSortedRowPtrA as _,
        csrSortedColIndA as _,
        info as _,
        rocsparse_analysis_policy_force,
        rocsparse_solve_policy_auto,
        pBuffer as _
    ));
    hip!(sync(stream));
    HIPSPARSE_STATUS_SUCCESS
}

// precond/hipsparse_gpsv_interleaved_batch.cpp

pub unsafe fn hipsparseSgpsvInterleavedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    ds: *const f32,
    dl: *const f32,
    d: *const f32,
    du: *const f32,
    dw: *const f32,
    x: *const f32,
    batchCount: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sgpsv_interleaved_batch_buffer_size(
            handle as _,
            algo as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchCount as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDgpsvInterleavedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    ds: *const f64,
    dl: *const f64,
    d: *const f64,
    du: *const f64,
    dw: *const f64,
    x: *const f64,
    batchCount: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dgpsv_interleaved_batch_buffer_size(
            handle as _,
            algo as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchCount as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCgpsvInterleavedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    ds: *const hipComplex,
    dl: *const hipComplex,
    d: *const hipComplex,
    du: *const hipComplex,
    dw: *const hipComplex,
    x: *const hipComplex,
    batchCount: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_cgpsv_interleaved_batch_buffer_size(
            handle as _,
            algo as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchCount as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZgpsvInterleavedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    ds: *const hipDoubleComplex,
    dl: *const hipDoubleComplex,
    d: *const hipDoubleComplex,
    du: *const hipDoubleComplex,
    dw: *const hipDoubleComplex,
    x: *const hipDoubleComplex,
    batchCount: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zgpsv_interleaved_batch_buffer_size(
            handle as _,
            algo as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchCount as _,
            pBufferSizeInBytes as _,
        )
    })
}

// precond/hipsparse_gtsv.cpp

pub unsafe fn hipsparseSgtsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const f32,
    d: *const f32,
    du: *const f32,
    B: *const f32,
    ldb: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sgtsv_buffer_size(
            handle as _,
            m as _,
            n as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            ldb as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDgtsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const f64,
    d: *const f64,
    du: *const f64,
    B: *const f64,
    ldb: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dgtsv_buffer_size(
            handle as _,
            m as _,
            n as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            ldb as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCgtsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const hipComplex,
    d: *const hipComplex,
    du: *const hipComplex,
    B: *const hipComplex,
    ldb: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_cgtsv_buffer_size(
            handle as _,
            m as _,
            n as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            ldb as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZgtsv2_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const hipDoubleComplex,
    d: *const hipDoubleComplex,
    du: *const hipDoubleComplex,
    B: *const hipDoubleComplex,
    ldb: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zgtsv_buffer_size(
            handle as _,
            m as _,
            n as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            ldb as _,
            pBufferSizeInBytes as _,
        )
    })
}

// precond/hipsparse_gtsv_interleaved_batch.cpp

pub unsafe fn hipsparseSgtsvInterleavedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    dl: *const f32,
    d: *const f32,
    du: *const f32,
    x: *const f32,
    batchCount: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sgtsv_interleaved_batch_buffer_size(
            handle as _,
            algo as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchCount as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDgtsvInterleavedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    dl: *const f64,
    d: *const f64,
    du: *const f64,
    x: *const f64,
    batchCount: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dgtsv_interleaved_batch_buffer_size(
            handle as _,
            algo as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchCount as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCgtsvInterleavedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    dl: *const hipComplex,
    d: *const hipComplex,
    du: *const hipComplex,
    x: *const hipComplex,
    batchCount: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_cgtsv_interleaved_batch_buffer_size(
            handle as _,
            algo as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchCount as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZgtsvInterleavedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    algo: c_int,
    m: c_int,
    dl: *const hipDoubleComplex,
    d: *const hipDoubleComplex,
    du: *const hipDoubleComplex,
    x: *const hipDoubleComplex,
    batchCount: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zgtsv_interleaved_batch_buffer_size(
            handle as _,
            algo as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchCount as _,
            pBufferSizeInBytes as _,
        )
    })
}

// precond/hipsparse_gtsv_nopivot.cpp

pub unsafe fn hipsparseSgtsv2_nopivot_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const f32,
    d: *const f32,
    du: *const f32,
    B: *const f32,
    ldb: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sgtsv_no_pivot_buffer_size(
            handle as _,
            m as _,
            n as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            ldb as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDgtsv2_nopivot_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const f64,
    d: *const f64,
    du: *const f64,
    B: *const f64,
    ldb: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dgtsv_no_pivot_buffer_size(
            handle as _,
            m as _,
            n as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            ldb as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCgtsv2_nopivot_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const hipComplex,
    d: *const hipComplex,
    du: *const hipComplex,
    B: *const hipComplex,
    ldb: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_cgtsv_no_pivot_buffer_size(
            handle as _,
            m as _,
            n as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            ldb as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZgtsv2_nopivot_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    dl: *const hipDoubleComplex,
    d: *const hipDoubleComplex,
    du: *const hipDoubleComplex,
    B: *const hipDoubleComplex,
    ldb: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zgtsv_no_pivot_buffer_size(
            handle as _,
            m as _,
            n as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            ldb as _,
            pBufferSizeInBytes as _,
        )
    })
}

// precond/hipsparse_gtsv_strided_batch.cpp

pub unsafe fn hipsparseSgtsv2StridedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    dl: *const f32,
    d: *const f32,
    du: *const f32,
    x: *const f32,
    batchCount: c_int,
    batchStride: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_sgtsv_no_pivot_strided_batch_buffer_size(
            handle as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchStride as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseDgtsv2StridedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    dl: *const f64,
    d: *const f64,
    du: *const f64,
    x: *const f64,
    batchCount: c_int,
    batchStride: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_dgtsv_no_pivot_strided_batch_buffer_size(
            handle as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchStride as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseCgtsv2StridedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    dl: *const hipComplex,
    d: *const hipComplex,
    du: *const hipComplex,
    x: *const hipComplex,
    batchCount: c_int,
    batchStride: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_cgtsv_no_pivot_strided_batch_buffer_size(
            handle as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchStride as _,
            pBufferSizeInBytes as _,
        )
    })
}

pub unsafe fn hipsparseZgtsv2StridedBatch_bufferSizeExt(
    handle: hipsparseHandle_t,
    m: c_int,
    dl: *const hipDoubleComplex,
    d: *const hipDoubleComplex,
    du: *const hipDoubleComplex,
    x: *const hipDoubleComplex,
    batchCount: c_int,
    batchStride: c_int,
    pBufferSizeInBytes: *mut usize,
) -> Status {
    st(unsafe {
        rocsparse_zgtsv_no_pivot_strided_batch_buffer_size(
            handle as _,
            m as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            DUMMY as _,
            batchCount as _,
            batchStride as _,
            pBufferSizeInBytes as _,
        )
    })
}
