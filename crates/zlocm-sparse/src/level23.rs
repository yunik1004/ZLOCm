//! Sparse level 2 and 3 functions cuSPARSE 12 dropped, on its generic API: `csrmv` on SpMV, `csrmm`/`csrmm2` on SpMM,
//! the `csrsv2` and `csrsm2` triangular solves on SpSV and SpSM; `gemmi` and `hybmv` are zlocm's kernels. The
//! buffer-size variants cuSPARSE has only with an `int` size (`bsrsv2`, `csric02`, `csrilu02`) widen it.
//!
//! A triangular solve's info object (`auxiliary::Pivot`) keeps the first zero pivot its analysis found; the solve
//! runs cuSPARSE's analysis and solve together in the caller's buffer, so the matrix may change between calls as
//! hipSPARSE allows.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::auxiliary::{Hyb, Pivot, object};
use crate::nv::{Ctx, Descr, DnMat, DnVec, Scalar, SpMat, Status, check, ensure, kernel, status};
use std::ffi::{c_int, c_void};
use zlocm_kernels::args;
use zlocm_rocsparse_sys::cusparse;
use zlocm_sparse_sys::hipsparseDiagType_t::*;
use zlocm_sparse_sys::hipsparseOperation_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

type Op = hipsparseOperation_t::Type;

unsafe fn csrmv<T: Scalar>(
    handle: hipsparseHandle_t,
    trans: Op,
    m: c_int,
    n: c_int,
    nnz: c_int,
    alpha: *const T,
    descr: hipsparseMatDescr_t,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    let nv = ctx.nv;
    ensure(m >= 0 && n >= 0 && nnz >= 0 && !alpha.is_null() && !beta.is_null())?;
    if m == 0 || n == 0 {
        return Ok(());
    }
    // SAFETY: the caller's matrix and vectors.
    unsafe {
        let d = Descr::of(nv, descr)?;
        d.general()?;
        let a = SpMat::csr(nv, m.into(), n.into(), nnz.into(), rowptr, colind, val.cast(), d.base, T::DATA)?;
        let (xn, yn) = if trans == HIPSPARSE_OPERATION_NON_TRANSPOSE { (n, m) } else { (m, n) };
        let vx = DnVec::new(nv, xn.into(), x.cast(), T::DATA)?;
        let vy = DnVec::new(nv, yn.into(), y.cast(), T::DATA)?;
        let alg = cusparse::cusparseSpMVAlg_t::CUSPARSE_SPMV_ALG_DEFAULT;
        let (al, be) = (alpha.cast(), beta.cast());
        let mut size = 0;
        check(nv.api.cusparseSpMV_bufferSize(ctx.h, trans, al, a.0, vx.0, be, vy.0, T::DATA, alg, &mut size))?;
        let buf = ctx.scratch(size)?;
        check(nv.api.cusparseSpMV(ctx.h, trans, al, a.0, vx.0, be, vy.0, T::DATA, alg, buf.ptr()))
    }
}

/// `C = alpha op(A) op(B) + beta C`: A is the m x k CSR matrix; B and C are column-major.
unsafe fn csrmm<T: Scalar>(
    handle: hipsparseHandle_t,
    trans_a: Op,
    trans_b: Op,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const T,
    descr: hipsparseMatDescr_t,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
    b: *const T,
    ldb: c_int,
    beta: *const T,
    c: *mut T,
    ldc: c_int,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    let nv = ctx.nv;
    ensure(m >= 0 && n >= 0 && k >= 0 && nnz >= 0 && !alpha.is_null() && !beta.is_null())?;
    if m == 0 || n == 0 || k == 0 {
        return Ok(());
    }
    // Rows of op(A) and of op(B).
    let (rows, inner) = if trans_a == HIPSPARSE_OPERATION_NON_TRANSPOSE { (m, k) } else { (k, m) };
    let (b_rows, b_cols) = if trans_b == HIPSPARSE_OPERATION_NON_TRANSPOSE { (inner, n) } else { (n, inner) };
    ensure(ldb >= b_rows.max(1) && ldc >= rows.max(1))?;
    // SAFETY: the caller's matrices.
    unsafe {
        let d = Descr::of(nv, descr)?;
        d.general()?;
        let a = SpMat::csr(nv, m.into(), k.into(), nnz.into(), rowptr, colind, val.cast(), d.base, T::DATA)?;
        let mb = DnMat::new(nv, b_rows.into(), b_cols.into(), ldb.into(), b.cast(), T::DATA, false)?;
        let mc = DnMat::new(nv, rows.into(), n.into(), ldc.into(), c.cast(), T::DATA, false)?;
        let alg = cusparse::cusparseSpMMAlg_t::CUSPARSE_SPMM_ALG_DEFAULT;
        let (al, be) = (alpha.cast(), beta.cast());
        let mut size = 0;
        let api = &nv.api;
        check(api.cusparseSpMM_bufferSize(ctx.h, trans_a, trans_b, al, a.0, mb.0, be, mc.0, T::DATA, alg, &mut size))?;
        let buf = ctx.scratch(size)?;
        check(api.cusparseSpMM(ctx.h, trans_a, trans_b, al, a.0, mb.0, be, mc.0, T::DATA, alg, buf.ptr()))
    }
}

/// A triangular CSR matrix of `m` rows as cuSPARSE's solves take it.
unsafe fn triangular<T: Scalar>(
    ctx: &Ctx,
    m: c_int,
    nnz: c_int,
    descr: hipsparseMatDescr_t,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
) -> Result<(SpMat, Descr), Status> {
    ensure(m >= 0 && nnz >= 0)?;
    // SAFETY: the caller's matrix.
    unsafe {
        let d = Descr::of(ctx.nv, descr)?;
        let a = SpMat::csr(ctx.nv, m.into(), m.into(), nnz.into(), rowptr, colind, val.cast(), d.base, T::DATA)?;
        a.triangular(ctx.nv, d.fill, d.diag)?;
        Ok((a, d))
    }
}

/// The first zero pivot of the matrix, in its index base, into `info` (`i32::MAX` for none, or for a unit diagonal).
unsafe fn find_pivot<T: Scalar>(
    ctx: &Ctx,
    info: &mut Pivot,
    m: c_int,
    d: &Descr,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
) -> Result<(), Status> {
    if info.dev == 0 {
        info.dev = crate::nv::alloc(4)?;
    }
    let p = info.dev as *mut i32;
    let b = d.base;
    // SAFETY: the info's int and the caller's matrix.
    unsafe {
        ctx.fill32(p.cast(), i32::MAX as u32, 1)?;
        if d.diag != HIPSPARSE_DIAG_TYPE_UNIT {
            ctx.launch(&kernel::<T>("zero_pivot"), m as u64, &args![m, rowptr, colind, val, b, p])?;
        }
    }
    Ok(())
}

/// The position of the first zero pivot (-1 for none) to `position` by the pointer mode; `HIPSPARSE_STATUS_ZERO_PIVOT`
/// when there is one.
unsafe fn zero_pivot(handle: hipsparseHandle_t, info: &Pivot, position: *mut c_int) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(!position.is_null())?;
    // SAFETY: the info's int.
    let p = if info.dev == 0 { i32::MAX } else { unsafe { ctx.read(info.dev as *const i32)? } };
    let p = if p == i32::MAX { -1 } else { p };
    // SAFETY: the caller's pointer.
    unsafe { ctx.put(position, p)? };
    if p >= 0 { Err(HIPSPARSE_STATUS_ZERO_PIVOT) } else { Ok(()) }
}

/// cuSPARSE's SpSV buffer for the matrix.
unsafe fn csrsv2_size<T: Scalar>(
    handle: hipsparseHandle_t,
    trans: Op,
    m: c_int,
    nnz: c_int,
    descr: hipsparseMatDescr_t,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
) -> Result<usize, Status> {
    let ctx = Ctx::new(handle)?;
    let nv = ctx.nv;
    // SAFETY: the caller's matrix; the vectors are placeholders cuSPARSE does not read for a size.
    unsafe {
        let (a, _) = triangular(&ctx, m, nnz, descr, val, rowptr, colind)?;
        let x = DnVec::new(nv, m.into(), val.cast(), T::DATA)?;
        let y = DnVec::new(nv, m.into(), val.cast(), T::DATA)?;
        let mut sv = std::ptr::null_mut();
        check(nv.api.cusparseSpSV_createDescr(&mut sv))?;
        let one = T::one();
        let alg = cusparse::cusparseSpSVAlg_t::CUSPARSE_SPSV_ALG_DEFAULT;
        let mut size = 0;
        let r = ctx.host_mode(|| {
            let al = (&raw const one).cast();
            check(nv.api.cusparseSpSV_bufferSize(ctx.h, trans, al, a.0, x.0, y.0, T::DATA, alg, sv, &mut size))
        });
        nv.api.cusparseSpSV_destroyDescr(sv);
        r?;
        Ok(size.max(4))
    }
}

unsafe fn csrsv2_analysis<T: Scalar>(
    handle: hipsparseHandle_t,
    m: c_int,
    nnz: c_int,
    descr: hipsparseMatDescr_t,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
    info: *mut Pivot,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(m >= 0 && nnz >= 0)?;
    // SAFETY: the caller's info and matrix.
    unsafe {
        let info = object::<Pivot, _>(info)?;
        let d = Descr::of(ctx.nv, descr)?;
        find_pivot(&ctx, info, m, &d, val, rowptr, colind)
    }
}

unsafe fn csrsv2_solve<T: Scalar>(
    handle: hipsparseHandle_t,
    trans: Op,
    m: c_int,
    nnz: c_int,
    alpha: *const T,
    descr: hipsparseMatDescr_t,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
    f: *const T,
    x: *mut T,
    buffer: *mut c_void,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    let nv = ctx.nv;
    ensure(!alpha.is_null() && !buffer.is_null())?;
    if m == 0 {
        return Ok(());
    }
    // SAFETY: the caller's matrix, vectors and buffer (of `csrsv2_bufferSize`).
    unsafe {
        let (a, _) = triangular(&ctx, m, nnz, descr, val, rowptr, colind)?;
        let vf = DnVec::new(nv, m.into(), f.cast(), T::DATA)?;
        let vx = DnVec::new(nv, m.into(), x.cast(), T::DATA)?;
        let mut sv = std::ptr::null_mut();
        check(nv.api.cusparseSpSV_createDescr(&mut sv))?;
        let alg = cusparse::cusparseSpSVAlg_t::CUSPARSE_SPSV_ALG_DEFAULT;
        let al = alpha.cast();
        let r = check(nv.api.cusparseSpSV_analysis(ctx.h, trans, al, a.0, vf.0, vx.0, T::DATA, alg, sv, buffer))
            .and_then(|()| check(nv.api.cusparseSpSV_solve(ctx.h, trans, al, a.0, vf.0, vx.0, T::DATA, alg, sv)));
        nv.api.cusparseSpSV_destroyDescr(sv);
        r
    }
}

/// The dense right-hand sides of `csrsm2`: B (and the solution X written over it) as an m x nrhs matrix, column-major
/// for `transB` N, row-major (the stored nrhs x m matrix) for T.
unsafe fn rhs<T: Scalar>(
    ctx: &Ctx,
    trans_b: Op,
    m: c_int,
    nrhs: c_int,
    b: *const T,
    ldb: c_int,
) -> Result<DnMat, Status> {
    let row_major = match trans_b {
        HIPSPARSE_OPERATION_NON_TRANSPOSE => false,
        HIPSPARSE_OPERATION_TRANSPOSE => true,
        _ => return Err(HIPSPARSE_STATUS_NOT_SUPPORTED),
    };
    ensure(ldb >= if row_major { nrhs } else { m }.max(1))?;
    // SAFETY: the caller's matrix.
    unsafe { DnMat::new(ctx.nv, m.into(), nrhs.into(), ldb.into(), b.cast(), T::DATA, row_major) }
}

/// The bytes of the stored B: ldb x nrhs (N) or ldb x m (T).
fn rhs_bytes<T>(trans_b: Op, m: c_int, nrhs: c_int, ldb: c_int) -> usize {
    let cols = if trans_b == HIPSPARSE_OPERATION_NON_TRANSPOSE { nrhs } else { m };
    ldb.max(0) as usize * cols.max(0) as usize * size_of::<T>()
}

/// The offset of B's copy in a `csrsm2` buffer, after cuSPARSE's SpSM buffer.
fn align(n: usize) -> usize {
    n.div_ceil(256) * 256
}

/// `csrsm2`'s buffer: cuSPARSE's SpSM buffer, then room for a copy of B.
unsafe fn csrsm2_size<T: Scalar>(
    handle: hipsparseHandle_t,
    trans_a: Op,
    trans_b: Op,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    descr: hipsparseMatDescr_t,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
    b: *const T,
    ldb: c_int,
) -> Result<usize, Status> {
    let ctx = Ctx::new(handle)?;
    let nv = ctx.nv;
    ensure(nrhs >= 0)?;
    // SAFETY: the caller's matrices; cuSPARSE reads none for a size.
    unsafe {
        let (a, _) = triangular(&ctx, m, nnz, descr, val, rowptr, colind)?;
        let mb = rhs(&ctx, trans_b, m, nrhs, b, ldb)?;
        let mc = rhs(&ctx, trans_b, m, nrhs, b, ldb)?;
        let mut sm = std::ptr::null_mut();
        check(nv.api.cusparseSpSM_createDescr(&mut sm))?;
        let one = T::one();
        let (alg, n) = (cusparse::cusparseSpSMAlg_t::CUSPARSE_SPSM_ALG_DEFAULT, HIPSPARSE_OPERATION_NON_TRANSPOSE);
        let mut size = 0;
        let r = ctx.host_mode(|| {
            let al = (&raw const one).cast();
            check(nv.api.cusparseSpSM_bufferSize(ctx.h, trans_a, n, al, a.0, mb.0, mc.0, T::DATA, alg, sm, &mut size))
        });
        nv.api.cusparseSpSM_destroyDescr(sm);
        r?;
        Ok(align(size) + rhs_bytes::<T>(trans_b, m, nrhs, ldb))
    }
}

unsafe fn csrsm2_solve<T: Scalar>(
    handle: hipsparseHandle_t,
    trans_a: Op,
    trans_b: Op,
    m: c_int,
    nrhs: c_int,
    nnz: c_int,
    alpha: *const T,
    descr: hipsparseMatDescr_t,
    val: *const T,
    rowptr: *const c_int,
    colind: *const c_int,
    b: *mut T,
    ldb: c_int,
    buffer: *mut c_void,
) -> Result<(), Status> {
    // SAFETY: the caller's arguments; the buffer has the size `csrsm2_size` gives for them.
    let size = unsafe { csrsm2_size(handle, trans_a, trans_b, m, nrhs, nnz, descr, val, rowptr, colind, b, ldb)? };
    let ctx = Ctx::new(handle)?;
    let nv = ctx.nv;
    ensure(!alpha.is_null() && !buffer.is_null())?;
    if m == 0 || nrhs == 0 {
        return Ok(());
    }
    let bytes = rhs_bytes::<T>(trans_b, m, nrhs, ldb);
    // SAFETY: as above.
    unsafe {
        let copy = buffer.cast::<u8>().add(size - bytes).cast::<T>();
        ctx.copy(copy.cast(), b.cast(), bytes)?;
        let (a, _) = triangular(&ctx, m, nnz, descr, val, rowptr, colind)?;
        let mb = rhs(&ctx, trans_b, m, nrhs, copy, ldb)?;
        let mc = rhs(&ctx, trans_b, m, nrhs, b, ldb)?;
        let mut sm = std::ptr::null_mut();
        check(nv.api.cusparseSpSM_createDescr(&mut sm))?;
        let (alg, n) = (cusparse::cusparseSpSMAlg_t::CUSPARSE_SPSM_ALG_DEFAULT, HIPSPARSE_OPERATION_NON_TRANSPOSE);
        let al = alpha.cast();
        let api = &nv.api;
        let r = check(api.cusparseSpSM_analysis(ctx.h, trans_a, n, al, a.0, mb.0, mc.0, T::DATA, alg, sm, buffer))
            .and_then(|()| check(api.cusparseSpSM_solve(ctx.h, trans_a, n, al, a.0, mb.0, mc.0, T::DATA, alg, sm)));
        api.cusparseSpSM_destroyDescr(sm);
        r
    }
}

/// `C = alpha A B + beta C` for the dense m x k A and the CSC k x n B (zero-based).
unsafe fn gemmi<T: Scalar>(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    nnz: c_int,
    alpha: *const T,
    a: *const T,
    lda: c_int,
    val: *const T,
    colptr: *const c_int,
    rowind: *const c_int,
    beta: *const T,
    c: *mut T,
    ldc: c_int,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(m >= 0 && n >= 0 && k >= 0 && nnz >= 0 && lda >= m.max(1) && ldc >= m.max(1))?;
    ensure(!alpha.is_null() && !beta.is_null())?;
    let (lda, ldc) = (i64::from(lda), i64::from(ldc));
    // SAFETY: the caller's matrices.
    unsafe {
        let ((ad, ah), (bd, bh)) = (ctx.scalar(alpha), ctx.scalar(beta));
        let args = args![m, n, ad, ah, a, lda, val, colptr, rowind, bd, bh, c, ldc];
        ctx.launch(&kernel::<T>("gemmi"), m as u64 * n as u64, &args)
    }
}

unsafe fn hybmv<T: Scalar>(
    handle: hipsparseHandle_t,
    trans: Op,
    alpha: *const T,
    descr: hipsparseMatDescr_t,
    hyb: hipsparseHybMat_t,
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(!alpha.is_null() && !beta.is_null())?;
    if trans != HIPSPARSE_OPERATION_NON_TRANSPOSE {
        return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
    }
    // SAFETY: the caller's descriptor, HYB matrix and vectors.
    unsafe {
        Descr::of(ctx.nv, descr)?.general()?;
        let h = object::<Hyb, _>(hyb)?;
        let (m, w) = (h.m, h.width);
        let (ev, ec, cp, cv, cc) = (h.ell_val, h.ell_col, h.coo_ptr, h.coo_val, h.coo_col);
        let ((ad, ah), (bd, bh)) = (ctx.scalar(alpha), ctx.scalar(beta));
        ctx.launch(&kernel::<T>("hybmv"), m as u64, &args![m, w, ad, ah, ev, ec, cp, cv, cc, x, bd, bh, y])
    }
}

macro_rules! typed {
    ($($t:ty: $csrmv:ident $csrmm:ident $csrmm2:ident $sv_size:ident $sv_size_ext:ident $sv_analysis:ident
        $sv_solve:ident $sm_size:ident $sm_analysis:ident $sm_solve:ident $gemmi:ident $hybmv:ident;)*) => {$(
        pub unsafe fn $csrmv(h: hipsparseHandle_t, transA: Op, m: c_int, n: c_int, nnz: c_int, alpha: *const $t,
            descrA: hipsparseMatDescr_t, val: *const $t, rowptr: *const c_int, colind: *const c_int, x: *const $t,
            beta: *const $t, y: *mut $t) -> Status {
            status(unsafe { csrmv(h, transA, m, n, nnz, alpha, descrA, val, rowptr, colind, x, beta, y) })
        }
        pub unsafe fn $csrmm(h: hipsparseHandle_t, transA: Op, m: c_int, n: c_int, k: c_int, nnz: c_int,
            alpha: *const $t, descrA: hipsparseMatDescr_t, val: *const $t, rowptr: *const c_int,
            colind: *const c_int, B: *const $t, ldb: c_int, beta: *const $t, C: *mut $t, ldc: c_int) -> Status {
            let n_ = HIPSPARSE_OPERATION_NON_TRANSPOSE;
            status(unsafe {
                csrmm(h, transA, n_, m, n, k, nnz, alpha, descrA, val, rowptr, colind, B, ldb, beta, C, ldc)
            })
        }
        pub unsafe fn $csrmm2(h: hipsparseHandle_t, transA: Op, transB: Op, m: c_int, n: c_int, k: c_int,
            nnz: c_int, alpha: *const $t, descrA: hipsparseMatDescr_t, val: *const $t, rowptr: *const c_int,
            colind: *const c_int, B: *const $t, ldb: c_int, beta: *const $t, C: *mut $t, ldc: c_int) -> Status {
            status(unsafe {
                csrmm(h, transA, transB, m, n, k, nnz, alpha, descrA, val, rowptr, colind, B, ldb, beta, C, ldc)
            })
        }
        pub unsafe fn $sv_size(h: hipsparseHandle_t, transA: Op, m: c_int, nnz: c_int,
            descrA: hipsparseMatDescr_t, val: *mut $t, rowptr: *const c_int, colind: *const c_int,
            _info: csrsv2Info_t, size: *mut c_int) -> Status {
            if size.is_null() {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            let s = or_return!(unsafe { csrsv2_size(h, transA, m, nnz, descrA, val, rowptr, colind) });
            unsafe { *size = s.min(c_int::MAX as usize) as c_int };
            HIPSPARSE_STATUS_SUCCESS
        }
        pub unsafe fn $sv_size_ext(h: hipsparseHandle_t, transA: Op, m: c_int, nnz: c_int,
            descrA: hipsparseMatDescr_t, val: *mut $t, rowptr: *const c_int, colind: *const c_int,
            _info: csrsv2Info_t, size: *mut usize) -> Status {
            if size.is_null() {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            let s = or_return!(unsafe { csrsv2_size(h, transA, m, nnz, descrA, val, rowptr, colind) });
            unsafe { *size = s };
            HIPSPARSE_STATUS_SUCCESS
        }
        pub unsafe fn $sv_analysis(h: hipsparseHandle_t, _transA: Op, m: c_int, nnz: c_int,
            descrA: hipsparseMatDescr_t, val: *const $t, rowptr: *const c_int, colind: *const c_int,
            info: csrsv2Info_t, _policy: hipsparseSolvePolicy_t::Type, _buffer: *mut c_void) -> Status {
            status(unsafe { csrsv2_analysis(h, m, nnz, descrA, val, rowptr, colind, info.cast()) })
        }
        pub unsafe fn $sv_solve(h: hipsparseHandle_t, transA: Op, m: c_int, nnz: c_int, alpha: *const $t,
            descrA: hipsparseMatDescr_t, val: *const $t, rowptr: *const c_int, colind: *const c_int,
            _info: csrsv2Info_t, f: *const $t, x: *mut $t, _policy: hipsparseSolvePolicy_t::Type,
            buffer: *mut c_void) -> Status {
            status(unsafe { csrsv2_solve(h, transA, m, nnz, alpha, descrA, val, rowptr, colind, f, x, buffer) })
        }
        pub unsafe fn $sm_size(h: hipsparseHandle_t, _algo: c_int, transA: Op, transB: Op, m: c_int,
            nrhs: c_int, nnz: c_int, _alpha: *const $t, descrA: hipsparseMatDescr_t, val: *const $t,
            rowptr: *const c_int, colind: *const c_int, B: *const $t, ldb: c_int, _info: csrsm2Info_t,
            _policy: hipsparseSolvePolicy_t::Type, size: *mut usize) -> Status {
            if size.is_null() {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            let s = or_return!(unsafe {
                csrsm2_size(h, transA, transB, m, nrhs, nnz, descrA, val, rowptr, colind, B, ldb)
            });
            unsafe { *size = s };
            HIPSPARSE_STATUS_SUCCESS
        }
        pub unsafe fn $sm_analysis(h: hipsparseHandle_t, _algo: c_int, _transA: Op, _transB: Op, m: c_int,
            _nrhs: c_int, nnz: c_int, _alpha: *const $t, descrA: hipsparseMatDescr_t, val: *const $t,
            rowptr: *const c_int, colind: *const c_int, _B: *const $t, _ldb: c_int, info: csrsm2Info_t,
            _policy: hipsparseSolvePolicy_t::Type, _buffer: *mut c_void) -> Status {
            status(unsafe { csrsv2_analysis(h, m, nnz, descrA, val, rowptr, colind, info.cast()) })
        }
        pub unsafe fn $sm_solve(h: hipsparseHandle_t, _algo: c_int, transA: Op, transB: Op, m: c_int,
            nrhs: c_int, nnz: c_int, alpha: *const $t, descrA: hipsparseMatDescr_t, val: *const $t,
            rowptr: *const c_int, colind: *const c_int, B: *mut $t, ldb: c_int, _info: csrsm2Info_t,
            _policy: hipsparseSolvePolicy_t::Type, buffer: *mut c_void) -> Status {
            status(unsafe {
                csrsm2_solve(h, transA, transB, m, nrhs, nnz, alpha, descrA, val, rowptr, colind, B, ldb, buffer)
            })
        }
        pub unsafe fn $gemmi(h: hipsparseHandle_t, m: c_int, n: c_int, k: c_int, nnz: c_int, alpha: *const $t,
            A: *const $t, lda: c_int, val: *const $t, colptr: *const c_int, rowind: *const c_int,
            beta: *const $t, C: *mut $t, ldc: c_int) -> Status {
            status(unsafe { gemmi(h, m, n, k, nnz, alpha, A, lda, val, colptr, rowind, beta, C, ldc) })
        }
        pub unsafe fn $hybmv(h: hipsparseHandle_t, transA: Op, alpha: *const $t, descrA: hipsparseMatDescr_t,
            hybA: hipsparseHybMat_t, x: *const $t, beta: *const $t, y: *mut $t) -> Status {
            status(unsafe { hybmv(h, transA, alpha, descrA, hybA, x, beta, y) })
        }
    )*};
}

typed! {
    f32: hipsparseScsrmv hipsparseScsrmm hipsparseScsrmm2 hipsparseScsrsv2_bufferSize hipsparseScsrsv2_bufferSizeExt
        hipsparseScsrsv2_analysis hipsparseScsrsv2_solve hipsparseScsrsm2_bufferSizeExt hipsparseScsrsm2_analysis
        hipsparseScsrsm2_solve hipsparseSgemmi hipsparseShybmv;
    f64: hipsparseDcsrmv hipsparseDcsrmm hipsparseDcsrmm2 hipsparseDcsrsv2_bufferSize hipsparseDcsrsv2_bufferSizeExt
        hipsparseDcsrsv2_analysis hipsparseDcsrsv2_solve hipsparseDcsrsm2_bufferSizeExt hipsparseDcsrsm2_analysis
        hipsparseDcsrsm2_solve hipsparseDgemmi hipsparseDhybmv;
    hipComplex: hipsparseCcsrmv hipsparseCcsrmm hipsparseCcsrmm2 hipsparseCcsrsv2_bufferSize
        hipsparseCcsrsv2_bufferSizeExt hipsparseCcsrsv2_analysis hipsparseCcsrsv2_solve hipsparseCcsrsm2_bufferSizeExt
        hipsparseCcsrsm2_analysis hipsparseCcsrsm2_solve hipsparseCgemmi hipsparseChybmv;
    hipDoubleComplex: hipsparseZcsrmv hipsparseZcsrmm hipsparseZcsrmm2 hipsparseZcsrsv2_bufferSize
        hipsparseZcsrsv2_bufferSizeExt hipsparseZcsrsv2_analysis hipsparseZcsrsv2_solve hipsparseZcsrsm2_bufferSizeExt
        hipsparseZcsrsm2_analysis hipsparseZcsrsm2_solve hipsparseZgemmi hipsparseZhybmv;
}

pub unsafe fn hipsparseXcsrsv2_zeroPivot(
    handle: hipsparseHandle_t,
    info: csrsv2Info_t,
    position: *mut c_int,
) -> Status {
    // SAFETY: the caller's info.
    let info = or_return!(unsafe { object::<Pivot, _>(info) });
    status(unsafe { zero_pivot(handle, info, position) })
}

pub unsafe fn hipsparseXcsrsm2_zeroPivot(
    handle: hipsparseHandle_t,
    info: csrsm2Info_t,
    position: *mut c_int,
) -> Status {
    // SAFETY: the caller's info.
    let info = or_return!(unsafe { object::<Pivot, _>(info) });
    status(unsafe { zero_pivot(handle, info, position) })
}

type Dir = hipsparseDirection_t::Type;
type MD = hipsparseMatDescr_t;
type CI = *const c_int;

widened! {
    hipsparseSbsrsv2_bufferSizeExt => "cusparseSbsrsv2_bufferSize"(dir: Dir, trans: Op, mb: c_int, nnzb: c_int,
        descr: MD, val: *mut f32, rowptr: CI, colind: CI, block_dim: c_int, info: bsrsv2Info_t);
    hipsparseDbsrsv2_bufferSizeExt => "cusparseDbsrsv2_bufferSize"(dir: Dir, trans: Op, mb: c_int, nnzb: c_int,
        descr: MD, val: *mut f64, rowptr: CI, colind: CI, block_dim: c_int, info: bsrsv2Info_t);
    hipsparseCbsrsv2_bufferSizeExt => "cusparseCbsrsv2_bufferSize"(dir: Dir, trans: Op, mb: c_int, nnzb: c_int,
        descr: MD, val: *mut hipComplex, rowptr: CI, colind: CI, block_dim: c_int, info: bsrsv2Info_t);
    hipsparseZbsrsv2_bufferSizeExt => "cusparseZbsrsv2_bufferSize"(dir: Dir, trans: Op, mb: c_int, nnzb: c_int,
        descr: MD, val: *mut hipDoubleComplex, rowptr: CI, colind: CI, block_dim: c_int, info: bsrsv2Info_t);
    hipsparseScsric02_bufferSizeExt => "cusparseScsric02_bufferSize"(m: c_int, nnz: c_int, descr: MD,
        val: *mut f32, rowptr: CI, colind: CI, info: csric02Info_t);
    hipsparseDcsric02_bufferSizeExt => "cusparseDcsric02_bufferSize"(m: c_int, nnz: c_int, descr: MD,
        val: *mut f64, rowptr: CI, colind: CI, info: csric02Info_t);
    hipsparseCcsric02_bufferSizeExt => "cusparseCcsric02_bufferSize"(m: c_int, nnz: c_int, descr: MD,
        val: *mut hipComplex, rowptr: CI, colind: CI, info: csric02Info_t);
    hipsparseZcsric02_bufferSizeExt => "cusparseZcsric02_bufferSize"(m: c_int, nnz: c_int, descr: MD,
        val: *mut hipDoubleComplex, rowptr: CI, colind: CI, info: csric02Info_t);
    hipsparseScsrilu02_bufferSizeExt => "cusparseScsrilu02_bufferSize"(m: c_int, nnz: c_int, descr: MD,
        val: *mut f32, rowptr: CI, colind: CI, info: csrilu02Info_t);
    hipsparseDcsrilu02_bufferSizeExt => "cusparseDcsrilu02_bufferSize"(m: c_int, nnz: c_int, descr: MD,
        val: *mut f64, rowptr: CI, colind: CI, info: csrilu02Info_t);
    hipsparseCcsrilu02_bufferSizeExt => "cusparseCcsrilu02_bufferSize"(m: c_int, nnz: c_int, descr: MD,
        val: *mut hipComplex, rowptr: CI, colind: CI, info: csrilu02Info_t);
    hipsparseZcsrilu02_bufferSizeExt => "cusparseZcsrilu02_bufferSize"(m: c_int, nnz: c_int, descr: MD,
        val: *mut hipDoubleComplex, rowptr: CI, colind: CI, info: csrilu02Info_t);
}
