//! Format conversions cuSPARSE 12 dropped or numbers otherwise: `csr2csc` on `Csr2cscEx2`; dense to and from CSR and
//! CSC, and the HYB format, on zlocm's kernels; the buffer sizes cuSPARSE gives as an `int` or only as `_bufferSizeExt`;
//! and the double-precision pruning by percentage, whose percentage cuSPARSE takes as a float.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::auxiliary::{Hyb, object};
use crate::nv::{self, Ctx, Descr, Scalar, Status, check, ensure, kernel, status};
use std::ffi::{c_int, c_void};
use zlocm_kernels::args;
use zlocm_rocsparse_sys::cusparse;
use zlocm_sparse_sys::hipsparseHybPartition_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

type Action = hipsparseAction_t::Type;
type Base = hipsparseIndexBase_t::Type;

unsafe fn csr2csc<T: Scalar>(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    nnz: c_int,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
    csc_val: *mut T,
    csc_row: *mut c_int,
    csc_ptr: *mut c_int,
    action: Action,
    base: Base,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    let api = &ctx.nv.api;
    ensure(m >= 0 && n >= 0 && nnz >= 0)?;
    if m == 0 || n == 0 {
        return Ok(());
    }
    let alg = cusparse::cusparseCsr2CscAlg_t::CUSPARSE_CSR2CSC_ALG1;
    let (v, cv) = (val.cast(), csc_val.cast());
    let mut size = 0;
    // SAFETY: the caller's matrices.
    unsafe {
        check(api.cusparseCsr2cscEx2_bufferSize(
            ctx.h,
            m,
            n,
            nnz,
            v,
            rowptr,
            colind,
            cv,
            csc_ptr,
            csc_row,
            T::DATA,
            action,
            base,
            alg,
            &mut size,
        ))?;
        let buf = ctx.scratch(size)?;
        check(api.cusparseCsr2cscEx2(
            ctx.h,
            m,
            n,
            nnz,
            v,
            rowptr,
            colind,
            cv,
            csc_ptr,
            csc_row,
            T::DATA,
            action,
            base,
            alg,
            buf.ptr(),
        ))
    }
}

/// The column-major m x n `A` from the CSR (`csc` false) or CSC matrix.
unsafe fn sparse2dense<T: Scalar>(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    val: *const T,
    ptr: *const c_int,
    ind: *const c_int,
    a: *mut T,
    ld: c_int,
    csc: bool,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(m >= 0 && n >= 0 && ld >= m.max(1))?;
    if m == 0 || n == 0 {
        return Ok(());
    }
    let ld = i64::from(ld);
    let (lines, c) = (if csc { n } else { m }, csc as i32);
    // SAFETY: the caller's matrices.
    unsafe {
        let b = Descr::of(ctx.nv, descr)?.base;
        ctx.launch(&kernel::<T>("zero_dense"), m as u64 * n as u64, &args![m, n, a, ld])?;
        ctx.launch(&kernel::<T>("compressed2dense"), lines as u64, &args![lines, val, ptr, ind, b, a, ld, c])
    }
}

/// The CSR (`csc` false) or CSC matrix of the column-major m x n `A`'s nonzeros, given their count per line.
unsafe fn dense2sparse<T: Scalar>(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    a: *const T,
    ld: c_int,
    per_line: *const c_int,
    val: *mut T,
    ptr: *mut c_int,
    ind: *mut c_int,
    csc: bool,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(m >= 0 && n >= 0 && ld >= m.max(1))?;
    let lines = if csc { n } else { m };
    // SAFETY: the caller's matrices.
    unsafe {
        let b = Descr::of(ctx.nv, descr)?.base;
        ctx.scan(lines, per_line, ptr, b, false)?;
        let (ld, c) = (i64::from(ld), csc as i32);
        ctx.launch(&kernel::<T>("dense2compressed"), lines as u64, &args![m, n, a, ld, ptr, b, val, ind, c])
    }
}

unsafe fn csr2hyb<T: Scalar>(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    descr: hipsparseMatDescr_t,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
    hyb: hipsparseHybMat_t,
    user_width: c_int,
    partition: hipsparseHybPartition_t::Type,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(m >= 0 && n >= 0)?;
    // SAFETY: the caller's matrices.
    unsafe {
        let d = Descr::of(ctx.nv, descr)?;
        d.general()?;
        let h = object::<Hyb, _>(hyb)?;
        h.clear();
        (h.m, h.n) = (m, n);
        // The ELL width as rocSPARSE chooses it: the mean row length rounded up, the caller's, or the longest row.
        let width = match partition {
            HIPSPARSE_HYB_PARTITION_AUTO if m > 0 => {
                let nnz = ctx.read(rowptr.add(m as usize))? - ctx.read(rowptr)?;
                if nnz > 0 { (nnz - 1) / m + 1 } else { 0 }
            }
            HIPSPARSE_HYB_PARTITION_AUTO => 0,
            HIPSPARSE_HYB_PARTITION_USER => {
                ensure(user_width >= 0)?;
                user_width
            }
            HIPSPARSE_HYB_PARTITION_MAX => {
                let w = ctx.scratch(4)?;
                ctx.fill32(w.ptr(), 0, 1)?;
                let wp = w.ptr::<i32>();
                ctx.launch("max_row", m as u64, &args![m, rowptr, wp])?;
                ctx.read(wp)?
            }
            _ => return Err(HIPSPARSE_STATUS_INVALID_VALUE),
        };
        h.width = width;
        let cells = m as usize * width as usize;
        h.ell_val = nv::alloc(cells * size_of::<T>())?;
        h.ell_col = nv::alloc(cells * 4)?;
        h.coo_ptr = nv::alloc((m as usize + 1) * 4)?;
        let counts = ctx.scratch(m as usize * 4)?;
        let cp = counts.ptr::<i32>();
        ctx.launch("row_excess", m as u64, &args![m, rowptr, width, cp])?;
        h.coo_nnz = ctx.scan(m, cp, h.coo_ptr as *mut i32, 0, true)?;
        let coo = h.coo_nnz as usize;
        h.coo_val = nv::alloc(coo * size_of::<T>())?;
        h.coo_row = nv::alloc(coo * 4)?;
        h.coo_col = nv::alloc(coo * 4)?;
        let (b, ev, ec, ptr, cv, cr, cc) = (d.base, h.ell_val, h.ell_col, h.coo_ptr, h.coo_val, h.coo_row, h.coo_col);
        let args = args![m, width, val, rowptr, colind, b, ev, ec, ptr, cv, cr, cc];
        ctx.launch(&kernel::<T>("csr2hyb"), m as u64, &args)
    }
}

unsafe fn hyb2csr<T: Scalar>(
    handle: hipsparseHandle_t,
    descr: hipsparseMatDescr_t,
    hyb: hipsparseHybMat_t,
    val: *mut T,
    rowptr: *mut c_int,
    colind: *mut c_int,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    // SAFETY: the caller's HYB and CSR matrices.
    unsafe {
        let b = Descr::of(ctx.nv, descr)?.base;
        let h = object::<Hyb, _>(hyb)?;
        let (m, w, ev, ec, cp, cv, cc) = (h.m, h.width, h.ell_val, h.ell_col, h.coo_ptr, h.coo_val, h.coo_col);
        let counts = ctx.scratch(m as usize * 4)?;
        let n = counts.ptr::<i32>();
        ctx.launch("hyb_count", m as u64, &args![m, w, ec, cp, n])?;
        ctx.scan(m, n, rowptr, b, false)?;
        ctx.launch(&kernel::<T>("hyb2csr"), m as u64, &args![m, w, ev, ec, cp, cv, cc, b, rowptr, val, colind])
    }
}

macro_rules! typed {
    ($($t:ty: $csr2csc:ident $csr2dense:ident $csc2dense:ident $dense2csr:ident $dense2csc:ident $csr2hyb:ident
        $hyb2csr:ident;)*) => {$(
        pub unsafe fn $csr2csc(h: hipsparseHandle_t, m: c_int, n: c_int, nnz: c_int, val: *const $t,
            rowptr: *const c_int, colind: *const c_int, cscVal: *mut $t, cscRowInd: *mut c_int,
            cscColPtr: *mut c_int, copyValues: Action, idxBase: Base) -> Status {
            status(unsafe {
                csr2csc(h, m, n, nnz, val, rowptr, colind, cscVal, cscRowInd, cscColPtr, copyValues, idxBase)
            })
        }
        pub unsafe fn $csr2dense(h: hipsparseHandle_t, m: c_int, n: c_int, descr: hipsparseMatDescr_t,
            val: *const $t, rowptr: *const c_int, colind: *const c_int, A: *mut $t, ld: c_int) -> Status {
            status(unsafe { sparse2dense(h, m, n, descr, val, rowptr, colind, A, ld, false) })
        }
        pub unsafe fn $csc2dense(h: hipsparseHandle_t, m: c_int, n: c_int, descr: hipsparseMatDescr_t,
            val: *const $t, rowind: *const c_int, colptr: *const c_int, A: *mut $t, ld: c_int) -> Status {
            status(unsafe { sparse2dense(h, m, n, descr, val, colptr, rowind, A, ld, true) })
        }
        pub unsafe fn $dense2csr(h: hipsparseHandle_t, m: c_int, n: c_int, descr: hipsparseMatDescr_t,
            A: *const $t, ld: c_int, nnzPerRow: *const c_int, val: *mut $t, rowptr: *mut c_int,
            colind: *mut c_int) -> Status {
            status(unsafe { dense2sparse(h, m, n, descr, A, ld, nnzPerRow, val, rowptr, colind, false) })
        }
        pub unsafe fn $dense2csc(h: hipsparseHandle_t, m: c_int, n: c_int, descr: hipsparseMatDescr_t,
            A: *const $t, ld: c_int, nnzPerColumn: *const c_int, val: *mut $t, rowind: *mut c_int,
            colptr: *mut c_int) -> Status {
            status(unsafe { dense2sparse(h, m, n, descr, A, ld, nnzPerColumn, val, colptr, rowind, true) })
        }
        pub unsafe fn $csr2hyb(h: hipsparseHandle_t, m: c_int, n: c_int, descr: hipsparseMatDescr_t,
            val: *const $t, rowptr: *const c_int, colind: *const c_int, hyb: hipsparseHybMat_t, userEllWidth: c_int,
            partitionType: hipsparseHybPartition_t::Type) -> Status {
            status(unsafe { csr2hyb(h, m, n, descr, val, rowptr, colind, hyb, userEllWidth, partitionType) })
        }
        pub unsafe fn $hyb2csr(h: hipsparseHandle_t, descr: hipsparseMatDescr_t, hyb: hipsparseHybMat_t,
            val: *mut $t, rowptr: *mut c_int, colind: *mut c_int) -> Status {
            status(unsafe { hyb2csr(h, descr, hyb, val, rowptr, colind) })
        }
    )*};
}

typed! {
    f32: hipsparseScsr2csc hipsparseScsr2dense hipsparseScsc2dense hipsparseSdense2csr hipsparseSdense2csc
        hipsparseScsr2hyb hipsparseShyb2csr;
    f64: hipsparseDcsr2csc hipsparseDcsr2dense hipsparseDcsc2dense hipsparseDdense2csr hipsparseDdense2csc
        hipsparseDcsr2hyb hipsparseDhyb2csr;
    hipComplex: hipsparseCcsr2csc hipsparseCcsr2dense hipsparseCcsc2dense hipsparseCdense2csr hipsparseCdense2csc
        hipsparseCcsr2hyb hipsparseChyb2csr;
    hipDoubleComplex: hipsparseZcsr2csc hipsparseZcsr2dense hipsparseZcsc2dense hipsparseZdense2csr
        hipsparseZdense2csc hipsparseZcsr2hyb hipsparseZhyb2csr;
}

type MD = hipsparseMatDescr_t;
type CI = *const c_int;

widened! {
    hipsparseScsr2gebsr_bufferSize => "cusparseScsr2gebsr_bufferSize"(dir: hipsparseDirection_t::Type, m: c_int,
        n: c_int, descr: MD, val: *const f32, rowptr: CI, colind: CI, row_block: c_int, col_block: c_int);
    hipsparseDcsr2gebsr_bufferSize => "cusparseDcsr2gebsr_bufferSize"(dir: hipsparseDirection_t::Type, m: c_int,
        n: c_int, descr: MD, val: *const f64, rowptr: CI, colind: CI, row_block: c_int, col_block: c_int);
    hipsparseCcsr2gebsr_bufferSize => "cusparseCcsr2gebsr_bufferSize"(dir: hipsparseDirection_t::Type, m: c_int,
        n: c_int, descr: MD, val: *const hipComplex, rowptr: CI, colind: CI, row_block: c_int, col_block: c_int);
    hipsparseZcsr2gebsr_bufferSize => "cusparseZcsr2gebsr_bufferSize"(dir: hipsparseDirection_t::Type, m: c_int,
        n: c_int, descr: MD, val: *const hipDoubleComplex, rowptr: CI, colind: CI, row_block: c_int,
        col_block: c_int);
    hipsparseSgebsr2gebsc_bufferSize => "cusparseSgebsr2gebsc_bufferSize"(mb: c_int, nb: c_int, nnzb: c_int,
        val: *const f32, rowptr: CI, colind: CI, row_block: c_int, col_block: c_int);
    hipsparseDgebsr2gebsc_bufferSize => "cusparseDgebsr2gebsc_bufferSize"(mb: c_int, nb: c_int, nnzb: c_int,
        val: *const f64, rowptr: CI, colind: CI, row_block: c_int, col_block: c_int);
    hipsparseCgebsr2gebsc_bufferSize => "cusparseCgebsr2gebsc_bufferSize"(mb: c_int, nb: c_int, nnzb: c_int,
        val: *const hipComplex, rowptr: CI, colind: CI, row_block: c_int, col_block: c_int);
    hipsparseZgebsr2gebsc_bufferSize => "cusparseZgebsr2gebsc_bufferSize"(mb: c_int, nb: c_int, nnzb: c_int,
        val: *const hipDoubleComplex, rowptr: CI, colind: CI, row_block: c_int, col_block: c_int);
}

/// hipSPARSE functions on a cuSPARSE function of the same arguments but a percentage taken as a float:
/// `hipsparseX(before) [percentage] (after) => "cusparseY"`.
macro_rules! percentage {
    ($($hip:ident($($a:ident: $t:ty),*) [$p:ident: $pt:ty] ($($b:ident: $u:ty),*) => $cu:literal;)*) => {$(
        pub unsafe fn $hip(handle: hipsparseHandle_t, $($a: $t,)* $p: $pt, $($b: $u),*) -> Status {
            let f = cu_fn!($cu: unsafe extern "C" fn(hipsparseHandle_t, $($t,)* f32, $($u),*) -> u32);
            // SAFETY: the caller's arguments.
            unsafe { f(handle, $($a,)* $p as f32, $($b),*) }
        }
    )*};
}

/// hipSPARSE's `_bufferSize` functions that cuSPARSE has as `_bufferSizeExt`.
macro_rules! renamed {
    ($($hip:ident($($a:ident: $t:ty),*) => $cu:literal;)*) => {$(
        pub unsafe fn $hip(handle: hipsparseHandle_t, $($a: $t),*) -> Status {
            let f = cu_fn!($cu: unsafe extern "C" fn(hipsparseHandle_t, $($t),*) -> u32);
            // SAFETY: the caller's arguments.
            unsafe { f(handle, $($a),*) }
        }
    )*};
}

type Info = pruneInfo_t;
type Size = *mut usize;

percentage! {
    hipsparseDpruneCsr2csrByPercentage(m: c_int, n: c_int, nnz: c_int, da: MD, va: *const f64, ra: CI, ca: CI)
        [percentage: f64] (dc: MD, vc: *mut f64, rc: CI, cc: *mut c_int, info: Info, buffer: *mut c_void)
        => "cusparseDpruneCsr2csrByPercentage";
    hipsparseDpruneCsr2csrByPercentage_bufferSizeExt(m: c_int, n: c_int, nnz: c_int, da: MD, va: *const f64, ra: CI,
        ca: CI) [percentage: f64] (dc: MD, vc: *const f64, rc: CI, cc: CI, info: Info, size: Size)
        => "cusparseDpruneCsr2csrByPercentage_bufferSizeExt";
    hipsparseDpruneCsr2csrByPercentage_bufferSize(m: c_int, n: c_int, nnz: c_int, da: MD, va: *const f64, ra: CI,
        ca: CI) [percentage: f64] (dc: MD, vc: *const f64, rc: CI, cc: CI, info: Info, size: Size)
        => "cusparseDpruneCsr2csrByPercentage_bufferSizeExt";
    hipsparseDpruneCsr2csrNnzByPercentage(m: c_int, n: c_int, nnz: c_int, da: MD, va: *const f64, ra: CI, ca: CI)
        [percentage: f64] (dc: MD, rc: *mut c_int, total: *mut c_int, info: Info, buffer: *mut c_void)
        => "cusparseDpruneCsr2csrNnzByPercentage";
    hipsparseDpruneDense2csrByPercentage(m: c_int, n: c_int, a: *const f64, lda: c_int) [percentage: f64]
        (d: MD, v: *mut f64, r: CI, c: *mut c_int, info: Info, buffer: *mut c_void)
        => "cusparseDpruneDense2csrByPercentage";
    hipsparseDpruneDense2csrByPercentage_bufferSizeExt(m: c_int, n: c_int, a: *const f64, lda: c_int)
        [percentage: f64] (d: MD, v: *const f64, r: CI, c: CI, info: Info, size: Size)
        => "cusparseDpruneDense2csrByPercentage_bufferSizeExt";
    hipsparseDpruneDense2csrByPercentage_bufferSize(m: c_int, n: c_int, a: *const f64, lda: c_int)
        [percentage: f64] (d: MD, v: *const f64, r: CI, c: CI, info: Info, size: Size)
        => "cusparseDpruneDense2csrByPercentage_bufferSizeExt";
    hipsparseDpruneDense2csrNnzByPercentage(m: c_int, n: c_int, a: *const f64, lda: c_int) [percentage: f64]
        (d: MD, r: *mut c_int, total: *mut c_int, info: Info, buffer: *mut c_void)
        => "cusparseDpruneDense2csrNnzByPercentage";
    hipsparseSpruneCsr2csrByPercentage_bufferSize(m: c_int, n: c_int, nnz: c_int, da: MD, va: *const f32, ra: CI,
        ca: CI) [percentage: f32] (dc: MD, vc: *const f32, rc: CI, cc: CI, info: Info, size: Size)
        => "cusparseSpruneCsr2csrByPercentage_bufferSizeExt";
    hipsparseSpruneDense2csrByPercentage_bufferSize(m: c_int, n: c_int, a: *const f32, lda: c_int)
        [percentage: f32] (d: MD, v: *const f32, r: CI, c: CI, info: Info, size: Size)
        => "cusparseSpruneDense2csrByPercentage_bufferSizeExt";
}

renamed! {
    hipsparseSpruneCsr2csr_bufferSize(m: c_int, n: c_int, nnz: c_int, da: MD, va: *const f32, ra: CI, ca: CI,
        threshold: *const f32, dc: MD, vc: *const f32, rc: CI, cc: CI, size: Size)
        => "cusparseSpruneCsr2csr_bufferSizeExt";
    hipsparseDpruneCsr2csr_bufferSize(m: c_int, n: c_int, nnz: c_int, da: MD, va: *const f64, ra: CI, ca: CI,
        threshold: *const f64, dc: MD, vc: *const f64, rc: CI, cc: CI, size: Size)
        => "cusparseDpruneCsr2csr_bufferSizeExt";
    hipsparseSpruneDense2csr_bufferSize(m: c_int, n: c_int, a: *const f32, lda: c_int, threshold: *const f32, d: MD,
        v: *const f32, r: CI, c: CI, size: Size) => "cusparseSpruneDense2csr_bufferSizeExt";
    hipsparseDpruneDense2csr_bufferSize(m: c_int, n: c_int, a: *const f64, lda: c_int, threshold: *const f64, d: MD,
        v: *const f64, r: CI, c: CI, size: Size) => "cusparseDpruneDense2csr_bufferSizeExt";
}
