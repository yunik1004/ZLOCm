//! Sparse sums and products cuSPARSE 12 dropped: `csrgeam` (C = alpha A + beta B) on zlocm's kernels, which merge the
//! sorted rows; `csrgemm` (C = A B) and `csrgemm2` (C = alpha A B + beta D) on cuSPARSE's SpGEMM, whose product the
//! same kernels then scale and add D to.
//!
//! The legacy two-step protocol computes C's row offsets and size first (`...Nnz`, from the structures alone), then
//! its columns and values: the product's structure is SpGEMM's of the matrices with every value one, which keeps all
//! of it (no sum of ones cancels), and the numeric step computes the product again with the values.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::auxiliary::{Gemm2, object};
use crate::nv::{Ctx, Descr, Scalar, Scratch, SpMat, Status, check, ensure, kernel, status};
use std::ffi::{c_int, c_void};
use zlocm_kernels::args;
use zlocm_rocsparse_sys::cusparse;
use zlocm_sparse_sys::hipsparseOperation_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

/// A CSR matrix's structure (and values, which may be null), in device memory.
#[derive(Clone, Copy)]
struct Csr<T> {
    nnz: c_int,
    rowptr: *const c_int,
    colind: *const c_int,
    val: *const T,
    base: i32,
}

impl<T> Csr<T> {
    /// The caller's matrix: its descriptor's base.
    unsafe fn of(
        ctx: &Ctx,
        descr: hipsparseMatDescr_t,
        nnz: c_int,
        rowptr: *const c_int,
        colind: *const c_int,
        val: *const T,
    ) -> Result<Self, Status> {
        ensure(nnz >= 0)?;
        // SAFETY: the caller's descriptor.
        let d = unsafe { Descr::of(ctx.nv, descr)? };
        d.general()?;
        Ok(Self { nnz, rowptr, colind, val, base: d.base })
    }
}

/// A product zlocm computed, and the zero row offsets of an absent operand, in scratch memory.
struct Owned {
    rowptr: Scratch,
    colind: Scratch,
    val: Scratch,
    nnz: c_int,
}

impl Owned {
    fn csr<T>(&self) -> Csr<T> {
        Csr { nnz: self.nnz, rowptr: self.rowptr.ptr(), colind: self.colind.ptr(), val: self.val.ptr(), base: 0 }
    }

    /// An m-row matrix without entries.
    fn empty(ctx: &Ctx, m: c_int) -> Result<Self, Status> {
        let rowptr = ctx.scratch((m as usize + 1) * 4)?;
        // SAFETY: m + 1 ints.
        unsafe { ctx.fill32(rowptr.ptr(), 0, m as usize + 1)? };
        Ok(Self { rowptr, colind: Scratch::none(), val: Scratch::none(), nnz: 0 })
    }
}

/// `x` (`rows` rows) with zero-based indices: itself, or a copy kept in `keep`.
unsafe fn zero_based<T: Scalar>(ctx: &Ctx, rows: c_int, x: Csr<T>, keep: &mut Option<Owned>) -> Result<Csr<T>, Status> {
    if x.base == 0 {
        return Ok(x);
    }
    let empty = Owned::empty(ctx, rows)?;
    let rowptr = ctx.scratch((rows as usize + 1) * 4)?;
    // SAFETY: x's structure; rows + 1 offsets.
    let nnz = unsafe { union_rows(ctx, rows, x, empty.csr::<T>(), rowptr.ptr(), 0)? };
    let (colind, val) = (ctx.scratch(nnz as usize * 4)?, ctx.scratch(nnz as usize * size_of::<T>())?);
    let (one, zero) = ((std::ptr::null(), T::one()), (std::ptr::null(), T::default()));
    // SAFETY: x, and the copy sized by `union_rows`.
    unsafe { sum(ctx, rows, one, x, zero, empty.csr(), val.ptr(), rowptr.ptr(), colind.ptr(), 0)? };
    Ok(keep.insert(Owned { rowptr, colind, val, nnz }).csr())
}

/// `A B` (m x k by k x n) by cuSPARSE's SpGEMM, zero-based; with every value one (`ones`) for the structure alone.
unsafe fn product<T: Scalar>(
    ctx: &Ctx,
    m: c_int,
    n: c_int,
    k: c_int,
    a: Csr<T>,
    b: Csr<T>,
    ones: bool,
) -> Result<Owned, Status> {
    if m == 0 || n == 0 || k == 0 || a.nnz == 0 || b.nnz == 0 {
        return Owned::empty(ctx, m);
    }
    let nv = ctx.nv;
    let (ones_a, ones_b) = if ones {
        let (sa, sb) = (ctx.scratch(a.nnz as usize * size_of::<T>())?, ctx.scratch(b.nnz as usize * size_of::<T>())?);
        let one = T::one();
        for (s, n) in [(&sa, a.nnz), (&sb, b.nnz)] {
            let (p, n) = (s.ptr::<T>(), n as u64);
            // SAFETY: n values.
            unsafe { ctx.launch(&kernel::<T>("fill"), n, &args![n, p, one])? };
        }
        (Some(sa), Some(sb))
    } else {
        (None, None)
    };
    let va = ones_a.as_ref().map_or(a.val, |s| s.ptr::<T>().cast_const());
    let vb = ones_b.as_ref().map_or(b.val, |s| s.ptr::<T>().cast_const());
    // SpGEMM takes operands of C's base, zero.
    let (mut keep_a, mut keep_b) = (None, None);
    // SAFETY: the matrices' arrays.
    let (a, b) = unsafe {
        (zero_based(ctx, m, Csr { val: va, ..a }, &mut keep_a)?, zero_based(ctx, k, Csr { val: vb, ..b }, &mut keep_b)?)
    };
    let (va, vb) = (a.val, b.val);
    let rowptr = ctx.scratch((m as usize + 1) * 4)?;
    // SAFETY: the matrices' arrays; C's are zlocm's, sized as SpGEMM reports.
    unsafe {
        let ma = SpMat::csr(nv, m.into(), k.into(), a.nnz.into(), a.rowptr, a.colind, va.cast(), a.base, T::DATA)?;
        let mb = SpMat::csr(nv, k.into(), n.into(), b.nnz.into(), b.rowptr, b.colind, vb.cast(), b.base, T::DATA)?;
        let null = std::ptr::null();
        let mc = SpMat::csr(nv, m.into(), n.into(), 0, rowptr.ptr(), null, null.cast(), 0, T::DATA)?;
        let mut desc = std::ptr::null_mut();
        check(nv.api.cusparseSpGEMM_createDescr(&mut desc))?;
        let r = ctx.host_mode(|| {
            let (one, zero) = (T::one(), T::default());
            let (al, be) = ((&raw const one).cast(), (&raw const zero).cast());
            let op = HIPSPARSE_OPERATION_NON_TRANSPOSE;
            let alg = cusparse::cusparseSpGEMMAlg_t::CUSPARSE_SPGEMM_DEFAULT;
            let api = &nv.api;
            let (h, (a, b, c)) = (ctx.h, (ma.0, mb.0, mc.0));
            let (mut s1, mut s2) = (0, 0);
            let null = std::ptr::null_mut();
            check(api.cusparseSpGEMM_workEstimation(h, op, op, al, a, b, be, c, T::DATA, alg, desc, &mut s1, null))?;
            let b1 = ctx.scratch(s1)?;
            check(api.cusparseSpGEMM_workEstimation(
                h,
                op,
                op,
                al,
                a,
                b,
                be,
                c,
                T::DATA,
                alg,
                desc,
                &mut s1,
                b1.ptr(),
            ))?;
            check(api.cusparseSpGEMM_compute(h, op, op, al, a, b, be, c, T::DATA, alg, desc, &mut s2, null))?;
            let b2 = ctx.scratch(s2)?;
            check(api.cusparseSpGEMM_compute(h, op, op, al, a, b, be, c, T::DATA, alg, desc, &mut s2, b2.ptr()))?;
            let (mut rows, mut cols, mut nnz) = (0, 0, 0);
            check(api.cusparseSpMatGetSize(c, &mut rows, &mut cols, &mut nnz))?;
            let colind = ctx.scratch(nnz as usize * 4)?;
            let val = ctx.scratch(nnz as usize * size_of::<T>())?;
            check(api.cusparseCsrSetPointers(c, rowptr.ptr(), colind.ptr(), val.ptr()))?;
            check(api.cusparseSpGEMM_copy(h, op, op, al, a, b, be, c, T::DATA, alg, desc))?;
            Ok((colind, val, nnz as c_int))
        });
        nv.api.cusparseSpGEMM_destroyDescr(desc);
        let (colind, val, nnz) = r?;
        Ok(Owned { rowptr, colind, val, nnz })
    }
}

/// C's row offsets (with C's base) for `x + y`, and its size.
unsafe fn union_rows<T, U>(
    ctx: &Ctx,
    m: c_int,
    x: Csr<T>,
    y: Csr<U>,
    rowptr: *mut c_int,
    base: i32,
) -> Result<c_int, Status> {
    let counts = ctx.scratch(m as usize * 4)?;
    let n = counts.ptr::<i32>();
    let (rx, cx, bx, ry, cy, by) = (x.rowptr, x.colind, x.base, y.rowptr, y.colind, y.base);
    // SAFETY: both matrices' structures; m counts and m + 1 offsets.
    unsafe {
        ctx.launch("geam_count", m as u64, &args![m, rx, cx, bx, ry, cy, by, n])?;
        ctx.scan(m, n, rowptr, base, true)
    }
}

/// `C = alpha x + beta y` on C's row offsets from `union_rows`; scalars by the pointer mode unless `host` is set,
/// for which they are values.
unsafe fn sum<T: Scalar>(
    ctx: &Ctx,
    m: c_int,
    alpha: (*const T, T),
    x: Csr<T>,
    beta: (*const T, T),
    y: Csr<T>,
    val: *mut T,
    rowptr: *const c_int,
    colind: *mut c_int,
    base: i32,
) -> Result<(), Status> {
    let ((ad, ah), (bd, bh)) = (alpha, beta);
    let (vx, rx, cx, bx, vy, ry, cy, by) = (x.val, x.rowptr, x.colind, x.base, y.val, y.rowptr, y.colind, y.base);
    let args = args![m, ad, ah, vx, rx, cx, bx, bd, bh, vy, ry, cy, by, val, rowptr, colind, base];
    // SAFETY: both matrices and C, sized by `union_rows`.
    unsafe { ctx.launch(&kernel::<T>("geam"), m as u64, &args) }
}

unsafe fn csrgeam_nnz(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    da: hipsparseMatDescr_t,
    nnz_a: c_int,
    ra: *const c_int,
    ca: *const c_int,
    db: hipsparseMatDescr_t,
    nnz_b: c_int,
    rb: *const c_int,
    cb: *const c_int,
    dc: hipsparseMatDescr_t,
    rc: *mut c_int,
    total: *mut c_int,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(m >= 0 && n >= 0 && !rc.is_null())?;
    let null = std::ptr::null::<f32>();
    // SAFETY: the caller's matrices and outputs.
    unsafe {
        let a = Csr::of(&ctx, da, nnz_a, ra, ca, null)?;
        let b = Csr::of(&ctx, db, nnz_b, rb, cb, null)?;
        let base = Descr::of(ctx.nv, dc)?.base;
        let nnz = union_rows(&ctx, m, a, b, rc, base)?;
        ctx.put(total, nnz)
    }
}

unsafe fn csrgeam<T: Scalar>(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    alpha: *const T,
    da: hipsparseMatDescr_t,
    nnz_a: c_int,
    va: *const T,
    ra: *const c_int,
    ca: *const c_int,
    beta: *const T,
    db: hipsparseMatDescr_t,
    nnz_b: c_int,
    vb: *const T,
    rb: *const c_int,
    cb: *const c_int,
    dc: hipsparseMatDescr_t,
    vc: *mut T,
    rc: *mut c_int,
    cc: *mut c_int,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(m >= 0 && n >= 0 && !alpha.is_null() && !beta.is_null())?;
    // SAFETY: the caller's matrices and scalars.
    unsafe {
        let a = Csr::of(&ctx, da, nnz_a, ra, ca, va)?;
        let b = Csr::of(&ctx, db, nnz_b, rb, cb, vb)?;
        let base = Descr::of(ctx.nv, dc)?.base;
        sum(&ctx, m, ctx.scalar(alpha), a, ctx.scalar(beta), b, vc, rc, cc, base)
    }
}

unsafe fn csrgemm_nnz(
    handle: hipsparseHandle_t,
    trans_a: hipsparseOperation_t::Type,
    trans_b: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    da: hipsparseMatDescr_t,
    nnz_a: c_int,
    ra: *const c_int,
    ca: *const c_int,
    db: hipsparseMatDescr_t,
    nnz_b: c_int,
    rb: *const c_int,
    cb: *const c_int,
    dc: hipsparseMatDescr_t,
    rc: *mut c_int,
    total: *mut c_int,
) -> Result<(), Status> {
    let n_ = HIPSPARSE_OPERATION_NON_TRANSPOSE;
    if trans_a != n_ || trans_b != n_ {
        return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
    }
    let null = std::ptr::null();
    let gemm = Gemm2 { mul: true, add: false };
    // SAFETY: the caller's matrices and outputs.
    unsafe {
        let none = std::ptr::null_mut();
        gemm2_nnz::<f32>(
            handle, m, n, k, da, nnz_a, ra, ca, db, nnz_b, rb, cb, none, 0, null, null, dc, rc, total, &gemm,
        )
    }
}

unsafe fn csrgemm<T: Scalar>(
    handle: hipsparseHandle_t,
    trans_a: hipsparseOperation_t::Type,
    trans_b: hipsparseOperation_t::Type,
    m: c_int,
    n: c_int,
    k: c_int,
    da: hipsparseMatDescr_t,
    nnz_a: c_int,
    va: *const T,
    ra: *const c_int,
    ca: *const c_int,
    db: hipsparseMatDescr_t,
    nnz_b: c_int,
    vb: *const T,
    rb: *const c_int,
    cb: *const c_int,
    dc: hipsparseMatDescr_t,
    vc: *mut T,
    rc: *const c_int,
    cc: *mut c_int,
) -> Result<(), Status> {
    let n_ = HIPSPARSE_OPERATION_NON_TRANSPOSE;
    if trans_a != n_ || trans_b != n_ {
        return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
    }
    let ctx = Ctx::new(handle)?;
    let gemm = Gemm2 { mul: true, add: false };
    let (none, null, nul) = (std::ptr::null_mut(), std::ptr::null(), std::ptr::null());
    let alpha = Some((std::ptr::null(), T::one()));
    // SAFETY: the caller's matrices; alpha is a host value.
    unsafe {
        gemm2(
            &ctx, m, n, k, alpha, da, nnz_a, va, ra, ca, db, nnz_b, vb, rb, cb, None, none, 0, nul, null, null, dc, vc,
            rc, cc, &gemm,
        )
    }
}

/// `C = alpha A B + beta D`, the product and the sum as `info` says (either may be left out).
unsafe fn gemm2<T: Scalar>(
    ctx: &Ctx,
    m: c_int,
    n: c_int,
    k: c_int,
    alpha: Option<(*const T, T)>,
    da: hipsparseMatDescr_t,
    nnz_a: c_int,
    va: *const T,
    ra: *const c_int,
    ca: *const c_int,
    db: hipsparseMatDescr_t,
    nnz_b: c_int,
    vb: *const T,
    rb: *const c_int,
    cb: *const c_int,
    beta: Option<(*const T, T)>,
    dd: hipsparseMatDescr_t,
    nnz_d: c_int,
    vd: *const T,
    rd: *const c_int,
    cd: *const c_int,
    dc: hipsparseMatDescr_t,
    vc: *mut T,
    rc: *const c_int,
    cc: *mut c_int,
    info: &Gemm2,
) -> Result<(), Status> {
    ensure(m >= 0 && n >= 0 && k >= 0)?;
    // SAFETY: the caller's matrices.
    unsafe {
        let base = Descr::of(ctx.nv, dc)?.base;
        let empty = Owned::empty(ctx, m)?;
        let product = if info.mul {
            let a = Csr::of(ctx, da, nnz_a, ra, ca, va)?;
            let b = Csr::of(ctx, db, nnz_b, rb, cb, vb)?;
            Some(product(ctx, m, n, k, a, b, false)?)
        } else {
            None
        };
        let x = product.as_ref().unwrap_or(&empty).csr::<T>();
        let y = if info.add { Csr::of(ctx, dd, nnz_d, rd, cd, vd)? } else { empty.csr::<T>() };
        let zero = (std::ptr::null(), T::default());
        sum(ctx, m, alpha.unwrap_or(zero), x, beta.unwrap_or(zero), y, vc, rc, cc, base)
    }
}

unsafe fn gemm2_nnz<T: Scalar>(
    handle: hipsparseHandle_t,
    m: c_int,
    n: c_int,
    k: c_int,
    da: hipsparseMatDescr_t,
    nnz_a: c_int,
    ra: *const c_int,
    ca: *const c_int,
    db: hipsparseMatDescr_t,
    nnz_b: c_int,
    rb: *const c_int,
    cb: *const c_int,
    dd: hipsparseMatDescr_t,
    nnz_d: c_int,
    rd: *const c_int,
    cd: *const c_int,
    dc: hipsparseMatDescr_t,
    rc: *mut c_int,
    total: *mut c_int,
    info: &Gemm2,
) -> Result<(), Status> {
    let ctx = Ctx::new(handle)?;
    ensure(m >= 0 && n >= 0 && k >= 0 && !rc.is_null())?;
    let null = std::ptr::null::<f32>();
    // SAFETY: the caller's matrices and outputs.
    unsafe {
        let base = Descr::of(ctx.nv, dc)?.base;
        let empty = Owned::empty(&ctx, m)?;
        let product = if info.mul {
            let a = Csr::of(&ctx, da, nnz_a, ra, ca, null)?;
            let b = Csr::of(&ctx, db, nnz_b, rb, cb, null)?;
            Some(product(&ctx, m, n, k, a, b, true)?)
        } else {
            None
        };
        let x = product.as_ref().unwrap_or(&empty).csr::<f32>();
        let y = if info.add { Csr::of(&ctx, dd, nnz_d, rd, cd, null)? } else { empty.csr::<f32>() };
        let nnz = union_rows(&ctx, m, x, y, rc, base)?;
        ctx.put(total, nnz)
    }
}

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
    status(unsafe {
        csrgeam_nnz(
            handle,
            m,
            n,
            descrA,
            nnzA,
            csrRowPtrA,
            csrColIndA,
            descrB,
            nnzB,
            csrRowPtrB,
            csrColIndB,
            descrC,
            csrRowPtrC,
            nnzTotalDevHostPtr,
        )
    })
}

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
    status(unsafe {
        csrgemm_nnz(
            handle,
            transA,
            transB,
            m,
            n,
            k,
            descrA,
            nnzA,
            csrRowPtrA,
            csrColIndA,
            descrB,
            nnzB,
            csrRowPtrB,
            csrColIndB,
            descrC,
            csrRowPtrC,
            nnzTotalDevHostPtr,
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
    _pBuffer: *mut c_void,
) -> Status {
    // SAFETY: the caller's info.
    let info = or_return!(unsafe { object::<Gemm2, _>(info) });
    status(unsafe {
        gemm2_nnz::<f32>(
            handle,
            m,
            n,
            k,
            descrA,
            nnzA,
            csrRowPtrA,
            csrColIndA,
            descrB,
            nnzB,
            csrRowPtrB,
            csrColIndB,
            descrD,
            nnzD,
            csrRowPtrD,
            csrColIndD,
            descrC,
            csrRowPtrC,
            nnzTotalDevHostPtr,
            info,
        )
    })
}

macro_rules! typed {
    ($($t:ty: $geam:ident $gemm:ident $gemm2:ident $size:ident;)*) => {$(
        pub unsafe fn $geam(h: hipsparseHandle_t, m: c_int, n: c_int, alpha: *const $t, descrA: hipsparseMatDescr_t,
            nnzA: c_int, valA: *const $t, rowA: *const c_int, colA: *const c_int, beta: *const $t,
            descrB: hipsparseMatDescr_t, nnzB: c_int, valB: *const $t, rowB: *const c_int, colB: *const c_int,
            descrC: hipsparseMatDescr_t, valC: *mut $t, rowC: *mut c_int, colC: *mut c_int) -> Status {
            status(unsafe {
                csrgeam(h, m, n, alpha, descrA, nnzA, valA, rowA, colA, beta, descrB, nnzB, valB, rowB, colB,
                    descrC, valC, rowC, colC)
            })
        }
        pub unsafe fn $gemm(h: hipsparseHandle_t, transA: hipsparseOperation_t::Type,
            transB: hipsparseOperation_t::Type, m: c_int, n: c_int, k: c_int, descrA: hipsparseMatDescr_t,
            nnzA: c_int, valA: *const $t, rowA: *const c_int, colA: *const c_int, descrB: hipsparseMatDescr_t,
            nnzB: c_int, valB: *const $t, rowB: *const c_int, colB: *const c_int, descrC: hipsparseMatDescr_t,
            valC: *mut $t, rowC: *const c_int, colC: *mut c_int) -> Status {
            status(unsafe {
                csrgemm(h, transA, transB, m, n, k, descrA, nnzA, valA, rowA, colA, descrB, nnzB, valB, rowB, colB,
                    descrC, valC, rowC, colC)
            })
        }
        pub unsafe fn $gemm2(h: hipsparseHandle_t, m: c_int, n: c_int, k: c_int, alpha: *const $t,
            descrA: hipsparseMatDescr_t, nnzA: c_int, valA: *const $t, rowA: *const c_int, colA: *const c_int,
            descrB: hipsparseMatDescr_t, nnzB: c_int, valB: *const $t, rowB: *const c_int, colB: *const c_int,
            beta: *const $t, descrD: hipsparseMatDescr_t, nnzD: c_int, valD: *const $t, rowD: *const c_int,
            colD: *const c_int, descrC: hipsparseMatDescr_t, valC: *mut $t, rowC: *const c_int, colC: *mut c_int,
            info: csrgemm2Info_t, _pBuffer: *mut c_void) -> Status {
            let ctx = or_return!(Ctx::new(h));
            // SAFETY: the caller's info, matrices and scalars.
            unsafe {
                let info = or_return!(object::<Gemm2, _>(info));
                let a = (!alpha.is_null()).then(|| ctx.scalar(alpha));
                let b = (!beta.is_null()).then(|| ctx.scalar(beta));
                status(gemm2(&ctx, m, n, k, a, descrA, nnzA, valA, rowA, colA, descrB, nnzB, valB, rowB, colB, b,
                    descrD, nnzD, valD, rowD, colD, descrC, valC, rowC, colC, info))
            }
        }
        /// Records in `info` whether the product (alpha given) and the sum (beta given) are computed; zlocm's
        /// own memory holds the intermediate product, so the caller's buffer only needs to be non-empty.
        pub unsafe fn $size(h: hipsparseHandle_t, m: c_int, n: c_int, k: c_int, alpha: *const $t,
            _descrA: hipsparseMatDescr_t, _nnzA: c_int, _rowA: *const c_int, _colA: *const c_int,
            _descrB: hipsparseMatDescr_t, _nnzB: c_int, _rowB: *const c_int, _colB: *const c_int, beta: *const $t,
            _descrD: hipsparseMatDescr_t, _nnzD: c_int, _rowD: *const c_int, _colD: *const c_int,
            info: csrgemm2Info_t, size: *mut usize) -> Status {
            or_return!(Ctx::new(h));
            if m < 0 || n < 0 || k < 0 || size.is_null() {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            // SAFETY: the caller's info and size.
            unsafe {
                let info = or_return!(object::<Gemm2, _>(info));
                (info.mul, info.add) = (!alpha.is_null(), !beta.is_null());
                *size = 4;
            }
            HIPSPARSE_STATUS_SUCCESS
        }
    )*};
}

typed! {
    f32: hipsparseScsrgeam hipsparseScsrgemm hipsparseScsrgemm2 hipsparseScsrgemm2_bufferSizeExt;
    f64: hipsparseDcsrgeam hipsparseDcsrgemm hipsparseDcsrgemm2 hipsparseDcsrgemm2_bufferSizeExt;
    hipComplex: hipsparseCcsrgeam hipsparseCcsrgemm hipsparseCcsrgemm2 hipsparseCcsrgemm2_bufferSizeExt;
    hipDoubleComplex: hipsparseZcsrgeam hipsparseZcsrgemm hipsparseZcsrgemm2 hipsparseZcsrgemm2_bufferSizeExt;
}
