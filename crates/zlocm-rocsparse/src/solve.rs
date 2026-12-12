//! Sparse triangular solves: csrsv, bsrsv, csrsm and bsrsm forward to cuSPARSE's bsrsv2 and bsrsm2 (CSR as blocks
//! of one value), their analyses kept in the `rocsparse_mat_info` under the fill mode and operations they were made
//! for, so the analyses of both triangles live on one info as rocSPARSE's do; csritsv's Jacobi iterations run
//! zlocm's kernels. Zero pivots are found by zlocm's scans of the diagonal (`pivot`): missing diagonal entries at
//! analysis, zero ones at solve, reported base-adjusted as rocSPARSE reports them.
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::pivot::*;
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csrsv_zero_pivot => [rocsparse_csrsv_zero_pivot],
    csrsv_clear => [rocsparse_csrsv_clear],
    csrsv_buffer_size => [rocsparse_scsrsv_buffer_size, rocsparse_dcsrsv_buffer_size, rocsparse_ccsrsv_buffer_size,
        rocsparse_zcsrsv_buffer_size],
    csrsv_analysis => [rocsparse_scsrsv_analysis, rocsparse_dcsrsv_analysis, rocsparse_ccsrsv_analysis,
        rocsparse_zcsrsv_analysis],
    csrsv_solve => [rocsparse_scsrsv_solve, rocsparse_dcsrsv_solve, rocsparse_ccsrsv_solve, rocsparse_zcsrsv_solve],
    bsrsv_zero_pivot => [rocsparse_bsrsv_zero_pivot],
    bsrsv_clear => [rocsparse_bsrsv_clear],
    bsrsv_buffer_size => [rocsparse_sbsrsv_buffer_size, rocsparse_dbsrsv_buffer_size, rocsparse_cbsrsv_buffer_size,
        rocsparse_zbsrsv_buffer_size],
    bsrsv_analysis => [rocsparse_sbsrsv_analysis, rocsparse_dbsrsv_analysis, rocsparse_cbsrsv_analysis,
        rocsparse_zbsrsv_analysis],
    bsrsv_solve => [rocsparse_sbsrsv_solve, rocsparse_dbsrsv_solve, rocsparse_cbsrsv_solve, rocsparse_zbsrsv_solve],
    csrsm_zero_pivot => [rocsparse_csrsm_zero_pivot],
    csrsm_clear => [rocsparse_csrsm_clear],
    csrsm_buffer_size => [rocsparse_scsrsm_buffer_size, rocsparse_dcsrsm_buffer_size, rocsparse_ccsrsm_buffer_size,
        rocsparse_zcsrsm_buffer_size],
    csrsm_analysis => [rocsparse_scsrsm_analysis, rocsparse_dcsrsm_analysis, rocsparse_ccsrsm_analysis,
        rocsparse_zcsrsm_analysis],
    csrsm_solve => [rocsparse_scsrsm_solve, rocsparse_dcsrsm_solve, rocsparse_ccsrsm_solve, rocsparse_zcsrsm_solve],
    bsrsm_zero_pivot => [rocsparse_bsrsm_zero_pivot],
    bsrsm_clear => [rocsparse_bsrsm_clear],
    bsrsm_buffer_size => [rocsparse_sbsrsm_buffer_size, rocsparse_dbsrsm_buffer_size, rocsparse_cbsrsm_buffer_size,
        rocsparse_zbsrsm_buffer_size],
    bsrsm_analysis => [rocsparse_sbsrsm_analysis, rocsparse_dbsrsm_analysis, rocsparse_cbsrsm_analysis,
        rocsparse_zbsrsm_analysis],
    bsrsm_solve => [rocsparse_sbsrsm_solve, rocsparse_dbsrsm_solve, rocsparse_cbsrsm_solve, rocsparse_zbsrsm_solve],
    csritsv_zero_pivot => [rocsparse_csritsv_zero_pivot],
    csritsv_clear => [rocsparse_csritsv_clear],
    csritsv_buffer_size => [rocsparse_scsritsv_buffer_size, rocsparse_dcsritsv_buffer_size,
        rocsparse_ccsritsv_buffer_size, rocsparse_zcsritsv_buffer_size],
    csritsv_analysis => [rocsparse_scsritsv_analysis, rocsparse_dcsritsv_analysis, rocsparse_ccsritsv_analysis,
        rocsparse_zcsritsv_analysis],
    csritsv_solve => [rocsparse_scsritsv_solve, rocsparse_dcsritsv_solve, rocsparse_ccsritsv_solve,
        rocsparse_zcsritsv_solve],
    csritsv_solve_ex => [rocsparse_scsritsv_solve_ex, rocsparse_dcsritsv_solve_ex, rocsparse_ccsritsv_solve_ex,
        rocsparse_zcsritsv_solve_ex],
);

/// The triangular matrix of a solve, in BSR form (CSR as blocks of one value).
pub struct Tri<T> {
    pub dir: rocsparse_direction,
    pub mb: i32,
    pub nnzb: i32,
    pub descr: MatDescr,
    pub val: *const T,
    pub ptr: *const i32,
    pub ind: *const i32,
    pub bs: i32,
}

impl<T: Scalar> Tri<T> {
    fn nv_descr(&self) -> Result<crate::nv::MatDescr> {
        crate::nv::MatDescr::new(self.descr.base, self.descr.fill, self.descr.diag, 0)
    }

    /// Scans the diagonal for zero pivots into `piv` (nothing for a unit diagonal).
    fn scan(&self, h: &Handle, piv: &Pivot, mode: u32) -> Result {
        if self.descr.unit() {
            return Ok(());
        }
        let base = self.descr.base as i32;
        let val = if mode & ZERO != 0 { self.val } else { std::ptr::null() };
        if self.bs == 1 {
            piv.scan_csr(h, self.mb as i64, self.ptr, self.ind, val, base, mode, 0.0)
        } else {
            piv.scan_bsr(h, self.mb as i64, self.bs, self.ptr, self.ind, val, base, mode, 0.0)
        }
    }
}

/// What a triangular solve's analysis keeps: cuSPARSE's analysis and the sizes it was made for.
struct Trsv {
    a: Analysis,
    dims: (i32, i32, i32, i32),
}

/// The key of an analysis of family `fam` (`csrsv`, ...): the fill mode first, so clearing one triangle's
/// analyses is clearing a prefix.
fn key(fam: &str, d: &MatDescr, trans: rocsparse_operation, trans_x: rocsparse_operation) -> String {
    format!("{fam}:{}:{trans}:{trans_x}:{}:{}", d.fill, d.diag, d.base)
}

/// cuSPARSE's operation on the right-hand sides of bsrsm2, which knows no conjugate transpose: rocSPARSE's
/// solves with many right-hand sides transpose them without conjugating.
fn op_x(trans_x: rocsparse_operation) -> Result<u32> {
    crate::nv::op(if trans_x == rocsparse_operation_::rocsparse_operation_none {
        trans_x
    } else {
        rocsparse_operation_::rocsparse_operation_transpose
    })
}

/// Analyses `a` for solves with `op(A)` (and `nrhs` right-hand sides with `op_x` when `sm`), replacing what
/// `info` held under the same key, and records the structural zero pivots under `fam:pivot`.
fn analyse<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    fam: &str,
    a: &Tri<T>,
    trans: rocsparse_operation,
    sm: Option<(rocsparse_operation, i32)>,
) -> Result<Rc<Trsv>> {
    let (trans_x, nrhs) = sm.unwrap_or((rocsparse_operation_::rocsparse_operation_none, 1));
    let k = key(fam, &a.descr, trans, trans_x);
    let nh = h.nv()?;
    let d = a.nv_descr()?;
    let (dir, op, opx) = (crate::nv::dir(a.dir)?, crate::nv::op(trans)?, op_x(trans_x)?);
    let (mb, nnzb, bs) = (a.mb, a.nnzb, a.bs);
    let (val, rp, ci) = (a.val, a.ptr, a.ind);
    let analysis = if sm.is_some() {
        let an = Analysis::new(h, Kind::Bsrsm2, |i| {
            let mut n = 0i32;
            tnv!(T, bsrsm2_bufferSize(nh, dir, op, opx, mb, nrhs, nnzb, d.0, val, rp, ci, bs, i, &mut n))?;
            Ok(n as usize)
        })?;
        let (i, buf) = (an.info, an.buf());
        tnv!(T, bsrsm2_analysis(nh, dir, op, opx, mb, nrhs, nnzb, d.0, val, rp, ci, bs, i, USE_LEVEL, buf))?;
        an
    } else {
        let an = Analysis::new(h, Kind::Bsrsv2, |i| {
            let mut n = 0i32;
            tnv!(T, bsrsv2_bufferSize(nh, dir, op, mb, nnzb, d.0, val, rp, ci, bs, i, &mut n))?;
            Ok(n as usize)
        })?;
        let (i, buf) = (an.info, an.buf());
        tnv!(T, bsrsv2_analysis(nh, dir, op, mb, nnzb, d.0, val, rp, ci, bs, i, USE_LEVEL, buf))?;
        an
    };
    info.set(&k, Trsv { a: analysis, dims: (mb, nnzb, bs, nrhs) });
    let piv = Pivot::of(h, info, &format!("{fam}:pivot"))?;
    piv.reset(h)?;
    a.scan(h, &piv, STRUCTURAL)?;
    Ok(info.slot::<Trsv>(&k).expect("just set"))
}

/// The analysis `info` holds for the solve, made now when it holds none for these sizes.
fn analysis_for<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    fam: &str,
    a: &Tri<T>,
    trans: rocsparse_operation,
    sm: Option<(rocsparse_operation, i32)>,
) -> Result<Rc<Trsv>> {
    let (trans_x, nrhs) = sm.unwrap_or((rocsparse_operation_::rocsparse_operation_none, 1));
    match info.slot::<Trsv>(&key(fam, &a.descr, trans, trans_x)) {
        Some(t) if t.dims == (a.mb, a.nnzb, a.bs, nrhs) => Ok(t),
        _ => analyse(h, info, fam, a, trans, sm),
    }
}

/// y = op(A)^-1 alpha x.
fn sv<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    fam: &str,
    a: &Tri<T>,
    trans: rocsparse_operation,
    alpha: *const T,
    x: *const T,
    y: *mut T,
) -> Result {
    let t = analysis_for(h, info, fam, a, trans, None)?;
    let nh = h.nv()?;
    let d = a.nv_descr()?;
    let (dir, op) = (crate::nv::dir(a.dir)?, crate::nv::op(trans)?);
    let (i, buf) = (t.a.info, t.a.buf());
    let (mb, nnzb, bs) = (a.mb, a.nnzb, a.bs);
    tnv!(T, bsrsv2_solve(nh, dir, op, mb, nnzb, alpha, d.0, a.val, a.ptr, a.ind, bs, i, x, y, USE_LEVEL, buf))?;
    let piv = Pivot::of(h, info, &format!("{fam}:pivot"))?;
    a.scan(h, &piv, STRUCTURAL | ZERO)
}

/// op(X) = op(A)^-1 alpha op(B), B and X of leading dimensions ldb and ldx.
fn sm<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    fam: &str,
    a: &Tri<T>,
    trans: rocsparse_operation,
    trans_x: rocsparse_operation,
    nrhs: i32,
    alpha: *const T,
    b: *const T,
    ldb: i32,
    x: *mut T,
    ldx: i32,
) -> Result {
    let t = analysis_for(h, info, fam, a, trans, Some((trans_x, nrhs)))?;
    let nh = h.nv()?;
    let d = a.nv_descr()?;
    let (dir, op, opx) = (crate::nv::dir(a.dir)?, crate::nv::op(trans)?, op_x(trans_x)?);
    let (i, buf) = (t.a.info, t.a.buf());
    let (mb, nnzb, bs) = (a.mb, a.nnzb, a.bs);
    let (v, p, c) = (a.val, a.ptr, a.ind);
    tnv!(
        T,
        bsrsm2_solve(nh, dir, op, opx, mb, nrhs, nnzb, alpha, d.0, v, p, c, bs, i, b, ldb, x, ldx, USE_LEVEL, buf)
    )?;
    let piv = Pivot::of(h, info, &format!("{fam}:pivot"))?;
    a.scan(h, &piv, STRUCTURAL | ZERO)
}

/// The descriptor of a solve, checked as rocSPARSE checks it: general (`NOT_IMPLEMENTED` otherwise) and sorted.
///
/// # Safety
/// `descr` is null or a valid descriptor.
unsafe fn general(descr: rocsparse_mat_descr) -> Result<MatDescr> {
    // SAFETY: the caller's.
    let d = *unsafe { MatDescr::get(descr) }?;
    ensure!(d.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
    ensure!(d.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    Ok(d)
}

/// Writes `n` to `*buffer_size`.
fn put_size(buffer_size: *mut usize, n: usize) -> Result {
    ptr!(buffer_size);
    // SAFETY: a host pointer, the API's contract.
    unsafe { buffer_size.write(n) };
    Ok(())
}

// --- csrsv ---

unsafe fn csrsv_zero_pivot(
    handle: rocsparse_handle,
    descr: rocsparse_mat_descr,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    ptr!(descr);
    // SAFETY: the API's contract.
    unsafe { report(handle, info, position, "csrsv:pivot", false) }
}

unsafe fn csrsv_clear(handle: rocsparse_handle, descr: rocsparse_mat_descr, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    info.clear(&format!("csrsv:{}:", d.fill));
    info.clear("csrsv:pivot");
    Ok(())
}

/// A CSR triangle as `Tri`, its arguments checked.
///
/// # Safety
/// `descr` is null or a valid descriptor.
unsafe fn csr<T: Scalar>(
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
) -> Result<Tri<T>> {
    size!(m, nnz);
    // SAFETY: the caller's.
    let descr = unsafe { general(descr) }?;
    arr!(nnz, val, ind);
    arr!(m, ptr);
    let dir = rocsparse_direction_::rocsparse_direction_row;
    Ok(Tri { dir, mb: m, nnzb: nnz, descr, val, ptr, ind, bs: 1 })
}

unsafe fn csrsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    // SAFETY: the API's contract.
    unsafe { csr(m, nnz, descr, val, ptr, ind) }?;
    ptr!(info);
    put_size(buffer_size, SMALL_BUFFER)
}

pub(crate) unsafe fn csrsv_analysis<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    // SAFETY: the API's contract.
    let a = unsafe { csr(m, nnz, descr, val, ptr, ind) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    check_policy(Some(analysis), solve)?;
    ptr!(temp_buffer);
    if m == 0 {
        return Ok(());
    }
    analyse(h, info, "csrsv", &a, trans, None).map(|_| ())
}

pub(crate) unsafe fn csrsv_solve<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    y: *mut T,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    ptr!(alpha);
    // SAFETY: the API's contract.
    let a = unsafe { csr(m, nnz, descr, val, ptr, ind) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    arr!(m, x, y);
    check_policy(None, policy)?;
    ptr!(temp_buffer);
    if m == 0 {
        return Ok(());
    }
    sv(h, info, "csrsv", &a, trans, alpha, x, y)
}

// --- bsrsv ---

unsafe fn bsrsv_zero_pivot(handle: rocsparse_handle, info: rocsparse_mat_info, position: *mut rocsparse_int) -> Result {
    // SAFETY: the API's contract.
    unsafe { report(handle, info, position, "bsrsv:pivot", false) }
}

unsafe fn bsrsv_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    unsafe { MatInfo::get(info) }?.clear("bsrsv:");
    Ok(())
}

/// A BSR triangle as `Tri`, its arguments checked.
///
/// # Safety
/// `descr` is null or a valid descriptor.
unsafe fn bsr<T: Scalar>(
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    bs: rocsparse_int,
) -> Result<Tri<T>> {
    check_dir(dir)?;
    size!(mb, nnzb, bs);
    ensure!(bs > 0, INVALID_SIZE);
    // SAFETY: the caller's.
    let descr = unsafe { general(descr) }?;
    arr!(nnzb, val, ind);
    arr!(mb, ptr);
    Ok(Tri { dir, mb, nnzb, descr, val, ptr, ind, bs })
}

unsafe fn bsrsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    bs: rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    // SAFETY: the API's contract.
    unsafe { bsr(dir, mb, nnzb, descr, val, ptr, ind, bs) }?;
    ptr!(info);
    put_size(buffer_size, SMALL_BUFFER)
}

unsafe fn bsrsv_analysis<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    bs: rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    // SAFETY: the API's contract.
    let a = unsafe { bsr(dir, mb, nnzb, descr, val, ptr, ind, bs) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    check_policy(Some(analysis), solve)?;
    ptr!(temp_buffer);
    if mb == 0 {
        return Ok(());
    }
    analyse(h, info, "bsrsv", &a, trans, None).map(|_| ())
}

unsafe fn bsrsv_solve<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    bs: rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    y: *mut T,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    ptr!(alpha);
    // SAFETY: the API's contract.
    let a = unsafe { bsr(dir, mb, nnzb, descr, val, ptr, ind, bs) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    arr!(mb, x, y);
    check_policy(None, policy)?;
    ptr!(temp_buffer);
    if mb == 0 {
        return Ok(());
    }
    sv(h, info, "bsrsv", &a, trans, alpha, x, y)
}

// --- csrsm ---

unsafe fn csrsm_zero_pivot(handle: rocsparse_handle, info: rocsparse_mat_info, position: *mut rocsparse_int) -> Result {
    // SAFETY: the API's contract.
    unsafe { report(handle, info, position, "csrsm:pivot", false) }
}

unsafe fn csrsm_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    unsafe { MatInfo::get(info) }?.clear("csrsm:");
    Ok(())
}

/// Checks the right-hand sides of an sm: `ld` against the rows of `op(B)`'s storage.
fn check_ld(trans_x: rocsparse_operation, m: i64, nrhs: i64, ld: i32) -> Result {
    let rows = if trans_x == rocsparse_operation_::rocsparse_operation_none { m } else { nrhs };
    ensure!(ld as i64 >= rows.max(1), INVALID_SIZE);
    Ok(())
}

/// The values B of an sm stores: `ld` x (`nrhs` or `m`) column-major, the last column `nrhs` or `m` long.
fn sm_len(trans_x: rocsparse_operation, m: i64, nrhs: i64, ld: i32) -> i64 {
    let (rows, cols) = if trans_x == rocsparse_operation_::rocsparse_operation_none { (m, nrhs) } else { (nrhs, m) };
    if rows == 0 || cols == 0 { 0 } else { ld as i64 * (cols - 1) + rows }
}

unsafe fn csrsm_check<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    m: rocsparse_int,
    nrhs: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    b: *const T,
    ldb: rocsparse_int,
    info: rocsparse_mat_info,
) -> Result<(&'static mut Handle, Tri<T>, &'static mut MatInfo)> {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_op(trans_a)?;
    check_op(trans_b)?;
    size!(m, nrhs, nnz);
    check_ld(trans_b, m as i64, nrhs as i64, ldb)?;
    // SAFETY: the API's contract.
    let a = unsafe { csr(m, nnz, descr, val, ptr, ind) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    if m > 0 && nrhs > 0 {
        ptr!(alpha, b);
    }
    Ok((h, a, info))
}

unsafe fn csrsm_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    m: rocsparse_int,
    nrhs: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    b: *const T,
    ldb: rocsparse_int,
    info: rocsparse_mat_info,
    policy: rocsparse_solve_policy,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { csrsm_check(handle, trans_a, trans_b, m, nrhs, nnz, alpha, descr, val, ptr, ind, b, ldb, info) }?;
    check_policy(None, policy)?;
    put_size(buffer_size, SMALL_BUFFER)
}

pub(crate) unsafe fn csrsm_analysis<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    m: rocsparse_int,
    nrhs: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    b: *const T,
    ldb: rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let (h, a, info) =
        unsafe { csrsm_check(handle, trans_a, trans_b, m, nrhs, nnz, alpha, descr, val, ptr, ind, b, ldb, info) }?;
    check_policy(Some(analysis), solve)?;
    ptr!(temp_buffer);
    if m == 0 || nrhs == 0 {
        return Ok(());
    }
    analyse(h, info, "csrsm", &a, trans_a, Some((trans_b, nrhs))).map(|_| ())
}

pub(crate) unsafe fn csrsm_solve<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    m: rocsparse_int,
    nrhs: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    b: *mut T,
    ldb: rocsparse_int,
    info: rocsparse_mat_info,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let (h, a, info) =
        unsafe { csrsm_check(handle, trans_a, trans_b, m, nrhs, nnz, alpha, descr, val, ptr, ind, b, ldb, info) }?;
    check_policy(None, policy)?;
    ptr!(temp_buffer);
    if m == 0 || nrhs == 0 {
        return Ok(());
    }
    // cuSPARSE solves out of place: B is copied first.
    let n = sm_len(trans_b, m as i64, nrhs as i64, ldb);
    let tmp = DevMem::new(h.stream, n as usize * size_of::<T>())?;
    copy(h.stream, tmp.as_ptr(), b.cast(), n as usize * size_of::<T>())?;
    if nrhs == 1 && trans_b == rocsparse_operation_::rocsparse_operation_conjugate_transpose && T::COMPLEX {
        // rocSPARSE's solve with one right-hand side conjugates it (and not the solution).
        let p = tmp.as_ptr::<T>();
        // SAFETY: `tmp` holds `n` values.
        unsafe { h.launch(&kernels::prec, &format!("conj_inplace_{}", T::T), n as u64, &args![n, p]) }?;
    }
    sm(h, info, "csrsm", &a, trans_a, trans_b, nrhs, alpha, tmp.as_ptr(), ldb, b, ldb)
}

// --- bsrsm ---

unsafe fn bsrsm_zero_pivot(handle: rocsparse_handle, info: rocsparse_mat_info, position: *mut rocsparse_int) -> Result {
    // SAFETY: the API's contract.
    unsafe { report(handle, info, position, "bsrsm:pivot", false) }
}

unsafe fn bsrsm_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    unsafe { MatInfo::get(info) }?.clear("bsrsm:");
    Ok(())
}

unsafe fn bsrsm_check<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_a: rocsparse_operation,
    trans_x: rocsparse_operation,
    mb: rocsparse_int,
    nrhs: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    bs: rocsparse_int,
    info: rocsparse_mat_info,
) -> Result<(&'static mut Handle, Tri<T>, &'static mut MatInfo)> {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_op(trans_a)?;
    check_op(trans_x)?;
    size!(nrhs);
    // SAFETY: the API's contract.
    let a = unsafe { bsr(dir, mb, nnzb, descr, val, ptr, ind, bs) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    Ok((h, a, info))
}

unsafe fn bsrsm_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_a: rocsparse_operation,
    trans_x: rocsparse_operation,
    mb: rocsparse_int,
    nrhs: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    bs: rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { bsrsm_check(handle, dir, trans_a, trans_x, mb, nrhs, nnzb, descr, val, ptr, ind, bs, info) }?;
    put_size(buffer_size, SMALL_BUFFER)
}

unsafe fn bsrsm_analysis<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_a: rocsparse_operation,
    trans_x: rocsparse_operation,
    mb: rocsparse_int,
    nrhs: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    bs: rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let (h, a, info) =
        unsafe { bsrsm_check(handle, dir, trans_a, trans_x, mb, nrhs, nnzb, descr, val, ptr, ind, bs, info) }?;
    check_policy(Some(analysis), solve)?;
    ptr!(temp_buffer);
    if mb == 0 || nrhs == 0 {
        return Ok(());
    }
    analyse(h, info, "bsrsm", &a, trans_a, Some((trans_x, nrhs))).map(|_| ())
}

unsafe fn bsrsm_solve<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_a: rocsparse_operation,
    trans_x: rocsparse_operation,
    mb: rocsparse_int,
    nrhs: rocsparse_int,
    nnzb: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    bs: rocsparse_int,
    info: rocsparse_mat_info,
    b: *const T,
    ldb: rocsparse_int,
    x: *mut T,
    ldx: rocsparse_int,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let (h, a, info) =
        unsafe { bsrsm_check(handle, dir, trans_a, trans_x, mb, nrhs, nnzb, descr, val, ptr, ind, bs, info) }?;
    let rows = mb as i64 * bs as i64;
    check_ld(trans_x, rows, nrhs as i64, ldb)?;
    check_ld(trans_x, rows, nrhs as i64, ldx)?;
    check_policy(None, policy)?;
    if mb == 0 || nrhs == 0 {
        return Ok(());
    }
    ptr!(alpha, b, x, temp_buffer);
    sm(h, info, "bsrsm", &a, trans_a, trans_x, nrhs, alpha, b, ldb, x, ldx)
}

// --- csritsv ---

unsafe fn csritsv_zero_pivot(
    handle: rocsparse_handle,
    descr: rocsparse_mat_descr,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    ptr!(descr);
    // SAFETY: the API's contract.
    unsafe { report(handle, info, position, "csritsv:pivot", false) }
}

unsafe fn csritsv_clear(handle: rocsparse_handle, descr: rocsparse_mat_descr, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(descr);
    // SAFETY: the API's contract.
    unsafe { MatInfo::get(info) }?.clear("csritsv:");
    Ok(())
}

/// The matrix of a csritsv: general (its triangle used) or triangular, sorted.
///
/// # Safety
/// `descr` is null or a valid descriptor.
unsafe fn itsv_matrix<T: Scalar>(
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
) -> Result<Tri<T>> {
    use rocsparse_matrix_type_::*;
    // SAFETY: the caller's.
    let descr = *unsafe { MatDescr::get(descr) }?;
    ensure!(
        descr.mtype == rocsparse_matrix_type_general || descr.mtype == rocsparse_matrix_type_triangular,
        NOT_IMPLEMENTED
    );
    ensure!(descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    size!(m, nnz);
    arr!(nnz, val, ind);
    arr!(m, ptr);
    let dir = rocsparse_direction_::rocsparse_direction_row;
    Ok(Tri { dir, mb: m, nnzb: nnz, descr, val, ptr, ind, bs: 1 })
}

unsafe fn csritsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    // SAFETY: the API's contract.
    unsafe { itsv_matrix(m, nnz, descr, val, ptr, ind) }?;
    ptr!(info);
    put_size(buffer_size, SMALL_BUFFER)
}

/// Finds the zero pivots of a csritsv into `csritsv:pivot`: none for a unit diagonal, the first row when the
/// matrix has no entries, else the rows whose diagonal is missing or zero. The inverse diagonal goes to `inv`
/// when given.
fn itsv_pivots<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    a: &Tri<T>,
    trans: rocsparse_operation,
    inv: Option<*mut T>,
) -> Result<Rc<Pivot>> {
    let piv = Pivot::of(h, info, "csritsv:pivot")?;
    piv.reset(h)?;
    if a.descr.unit() || a.mb == 0 {
        return Ok(piv);
    }
    let base = a.descr.base as i32;
    if a.nnzb == 0 {
        upload(h.stream, piv.ptr(), &[base])?;
        return Ok(piv);
    }
    match inv {
        None => piv.scan_csr(h, a.mb as i64, a.ptr, a.ind, a.val, base, STRUCTURAL | ZERO, 0.0)?,
        Some(inv) => {
            let conj = (trans == rocsparse_operation_::rocsparse_operation_conjugate_transpose) as i32;
            let (m, p) = (a.mb as i64, piv.ptr());
            let name = format!("itsv_invdiag_{}", T::T);
            // SAFETY: the matrix holds what `m` says; `inv` m values.
            unsafe { h.launch(&kernels::prec, &name, m as u64, &args![m, a.ptr, a.ind, a.val, base, conj, inv, p]) }?;
        }
    }
    Ok(piv)
}

pub(crate) unsafe fn csritsv_analysis<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    // SAFETY: the API's contract.
    let a = unsafe { itsv_matrix(m, nnz, descr, val, ptr, ind) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    check_policy(Some(analysis), solve)?;
    if m > 0 && nnz > 0 {
        ptr!(temp_buffer);
    }
    itsv_pivots(h, info, &a, trans, None).map(|_| ())
}

unsafe fn csritsv_solve<T: Scalar>(
    handle: rocsparse_handle,
    host_nmaxiter: *mut rocsparse_int,
    host_tol: *const T::Real,
    host_history: *mut T::Real,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    y: *mut T,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe {
        csritsv_solve_ex(
            handle,
            host_nmaxiter,
            0,
            host_tol,
            host_history,
            trans,
            m,
            nnz,
            alpha,
            descr,
            val,
            ptr,
            ind,
            info,
            x,
            y,
            policy,
            temp_buffer,
        )
    }
}

/// rocSPARSE's Jacobi iterations: with D the diagonal and T the triangle, `nfreeiter` updates
/// y += D^-1 (alpha x - op(T) y) between checks of the norm of the residual (unit diagonal: y = alpha x - op(N) y,
/// N the strict triangle, the norm being that of the update), until it is at most `*host_tol` (when given; the
/// iterations done then go to `*host_nmaxiter`) or `*host_nmaxiter` checks were made. The norms go to
/// `host_history` when given.
pub(crate) unsafe fn csritsv_solve_ex<T: Scalar>(
    handle: rocsparse_handle,
    host_nmaxiter: *mut rocsparse_int,
    host_nfreeiter: rocsparse_int,
    host_tol: *const T::Real,
    host_history: *mut T::Real,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    y: *mut T,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(descr, info);
    check_op(trans)?;
    check_policy(None, policy)?;
    // SAFETY: the API's contract.
    let a = unsafe { itsv_matrix(m, nnz, descr, val, ptr, ind) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    if m > 0 && nnz > 0 {
        ptr!(temp_buffer);
    }
    ptr!(host_nmaxiter, alpha);
    size!(host_nfreeiter);
    arr!(m, x, y);
    // SAFETY: a host pointer, the API's contract.
    let nmaxiter = unsafe { *host_nmaxiter };
    size!(nmaxiter);
    if m == 0 {
        return Ok(());
    }
    let mm = m as usize;
    let unit = a.descr.unit();
    let inv = DevMem::new(h.stream, bytes_of::<T>(mm))?;
    let piv = itsv_pivots(h, info, &a, trans, (!unit).then(|| inv.as_ptr()))?;
    if !unit && piv.read(h)?.0 != -1 {
        return Ok(());
    }
    let alpha = h.scal(alpha)?;
    let r = DevMem::new(h.stream, bytes_of::<T>(mm))?;
    let nrm = DevMem::new(h.stream, 8)?;
    let tol = (!host_tol.is_null()).then(|| {
        // SAFETY: a host pointer, the API's contract.
        unsafe { host_tol.read() }.re()
    });
    let compute = tol.is_some() || !host_history.is_null();
    let n = m as i64;
    let base = a.descr.base as i32;
    let (upper, diag) = (a.descr.upper() as i32, (!unit) as i32);
    let none = trans == rocsparse_operation_::rocsparse_operation_none;
    let conj = (trans == rocsparse_operation_::rocsparse_operation_conjugate_transpose) as i32;
    let (rp, ip) = (r.as_ptr::<T>(), inv.as_ptr::<T>());
    let invp = if unit { std::ptr::null_mut() } else { ip };
    // r = alpha x - op(T) y.
    let resid = || -> Result {
        if none {
            let args = args![n, a.ptr, a.ind, a.val, base, upper, diag, alpha, x, y, rp];
            // SAFETY: the matrix holds what `n` says; the vectors `n` values.
            unsafe { h.launch(&kernels::prec, &format!("itsv_resid_{}", T::T), n as u64, &args) }
        } else {
            scale_copy(h, n, alpha, x, rp)?;
            let args = args![n, a.ptr, a.ind, a.val, base, upper, diag, conj, y, rp];
            // SAFETY: as above.
            unsafe { h.launch(&kernels::prec, &format!("itsv_resid_t_{}", T::T), n as u64, &args) }
        }
    };
    // nrm = the norm of the residual or update (when `p` is not null), then y updated when `update`.
    let update = |p: *mut f64, upd: i32| -> Result {
        let args = args![n, rp, y, invp, unit as i32, upd, p];
        // SAFETY: the vectors hold `n` values; `p` is null or one value.
        unsafe { h.launch(&kernels::prec, &format!("itsv_update_{}", T::T), n as u64, &args) }
    };
    for iter in 0..nmaxiter {
        for _ in 0..host_nfreeiter {
            resid()?;
            update(std::ptr::null_mut(), 1)?;
        }
        resid()?;
        if compute {
            upload(h.stream, nrm.as_ptr::<f64>(), &[0.0])?;
            // Unit: the update is made with the norm (y = r); otherwise after the check.
            update(nrm.as_ptr(), unit as i32)?;
            let v = download1(h.stream, nrm.as_ptr::<f64>())?;
            if !host_history.is_null() {
                // SAFETY: a host array of `nmaxiter` values, the API's contract.
                unsafe { host_history.add(iter as usize).write(<T::Real as Scalar>::from_f64(v)) };
            }
            if tol.is_some_and(|t| v <= t) {
                // SAFETY: a host pointer, the API's contract.
                unsafe { host_nmaxiter.write(iter) };
                return sync(h.stream);
            }
            if !unit {
                update(std::ptr::null_mut(), 1)?;
            }
        } else {
            update(std::ptr::null_mut(), 1)?;
        }
    }
    sync(h.stream)
}
