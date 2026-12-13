//! Sparse triangular solves as rocSPARSE 7.2.4 runs them: csrsv, csrsm, bsrsv and bsrsm analyse a triangle into
//! the `rocsparse_mat_info` (`trm`: levels, row map, transposed structure, shared between families by the reuse
//! policy as rocSPARSE's `trm_info_t`) and solve with rocSPARSE's sync-free kernels and arithmetic (`cu/trsv.cu`),
//! the zero pivots they meet (missing diagonal entries at analysis, zero ones at solve) kept per family; the
//! generic solves (`sptrsv`) run the same code over 64-bit indices. csritsv's Jacobi iterations run zlocm's
//! kernels.
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::entry::{routine, traced};
use crate::kernels;
use crate::pivot::*;
use crate::trm::{self, Idx, Pattern, Trm};
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csrsv_zero_pivot => [rocsparse_csrsv_zero_pivot]: Traced,
    csrsv_clear => [rocsparse_csrsv_clear]: Plain,
    csrsv_buffer_size => [rocsparse_scsrsv_buffer_size, rocsparse_dcsrsv_buffer_size, rocsparse_ccsrsv_buffer_size,
        rocsparse_zcsrsv_buffer_size],
    csrsv_analysis => [rocsparse_scsrsv_analysis, rocsparse_dcsrsv_analysis, rocsparse_ccsrsv_analysis,
        rocsparse_zcsrsv_analysis],
    csrsv_solve => [rocsparse_scsrsv_solve, rocsparse_dcsrsv_solve, rocsparse_ccsrsv_solve, rocsparse_zcsrsv_solve],
    bsrsv_zero_pivot => [rocsparse_bsrsv_zero_pivot]: Traced,
    bsrsv_clear => [rocsparse_bsrsv_clear]: Traced,
    bsrsv_buffer_size => [rocsparse_sbsrsv_buffer_size, rocsparse_dbsrsv_buffer_size, rocsparse_cbsrsv_buffer_size,
        rocsparse_zbsrsv_buffer_size],
    bsrsv_analysis => [rocsparse_sbsrsv_analysis, rocsparse_dbsrsv_analysis, rocsparse_cbsrsv_analysis,
        rocsparse_zbsrsv_analysis],
    bsrsv_solve => [rocsparse_sbsrsv_solve, rocsparse_dbsrsv_solve, rocsparse_cbsrsv_solve, rocsparse_zbsrsv_solve],
    csrsm_zero_pivot => [rocsparse_csrsm_zero_pivot]: Traced,
    csrsm_clear => [rocsparse_csrsm_clear]: Traced,
    csrsm_buffer_size => [rocsparse_scsrsm_buffer_size, rocsparse_dcsrsm_buffer_size, rocsparse_ccsrsm_buffer_size,
        rocsparse_zcsrsm_buffer_size],
    csrsm_analysis => [rocsparse_scsrsm_analysis, rocsparse_dcsrsm_analysis, rocsparse_ccsrsm_analysis,
        rocsparse_zcsrsm_analysis],
    csrsm_solve => [rocsparse_scsrsm_solve, rocsparse_dcsrsm_solve, rocsparse_ccsrsm_solve, rocsparse_zcsrsm_solve],
    bsrsm_zero_pivot => [rocsparse_bsrsm_zero_pivot]: Traced,
    bsrsm_clear => [rocsparse_bsrsm_clear]: Traced,
    bsrsm_buffer_size => [rocsparse_sbsrsm_buffer_size, rocsparse_dbsrsm_buffer_size, rocsparse_cbsrsm_buffer_size,
        rocsparse_zbsrsm_buffer_size],
    bsrsm_analysis => [rocsparse_sbsrsm_analysis, rocsparse_dbsrsm_analysis, rocsparse_cbsrsm_analysis,
        rocsparse_zbsrsm_analysis],
    bsrsm_solve => [rocsparse_sbsrsm_solve, rocsparse_dbsrsm_solve, rocsparse_cbsrsm_solve, rocsparse_zbsrsm_solve],
    csritsv_zero_pivot => [rocsparse_csritsv_zero_pivot]: Traced,
    csritsv_clear => [rocsparse_csritsv_clear]: Traced,
    csritsv_buffer_size => [rocsparse_scsritsv_buffer_size, rocsparse_dcsritsv_buffer_size,
        rocsparse_ccsritsv_buffer_size, rocsparse_zcsritsv_buffer_size],
    csritsv_analysis => [rocsparse_scsritsv_analysis, rocsparse_dcsritsv_analysis, rocsparse_ccsritsv_analysis,
        rocsparse_zcsritsv_analysis],
    csritsv_solve => [rocsparse_scsritsv_solve, rocsparse_dcsritsv_solve, rocsparse_ccsritsv_solve,
        rocsparse_zcsritsv_solve],
    csritsv_solve_ex => [rocsparse_scsritsv_solve_ex, rocsparse_dcsritsv_solve_ex, rocsparse_ccsritsv_solve_ex,
        rocsparse_zcsritsv_solve_ex],
);

const NONE: rocsparse_operation = rocsparse_operation_::rocsparse_operation_none;
const CONJ: rocsparse_operation = rocsparse_operation_::rocsparse_operation_conjugate_transpose;
const LOWER: rocsparse_fill_mode = rocsparse_fill_mode_::rocsparse_fill_mode_lower;

/// The families whose analyses an analysis of family `fam` with the reuse policy takes, in the order it looks for
/// them under the same operation and fill mode (`rocsparse_csrsv_analysis_impl.cpp`, `csrsm_analysis_impl.cpp`,
/// `rocsparse_bsrsv_analysis.cpp`, `rocsparse_bsrsm_analysis.cpp`); the found one becomes `fam`'s.
fn reuse_order(fam: &str, op: rocsparse_operation, fill: rocsparse_fill_mode) -> Vec<&'static str> {
    let ln = fill == LOWER && op == NONE;
    let mut v = Vec::new();
    match fam {
        "csrsv" | "csrsm" => {
            v.push(if fam == "csrsv" { "csrsv" } else { "csrsm" });
            if ln {
                v.extend(["csrilu0", "csric0"]);
            }
            v.push(if fam == "csrsv" { "csrsm" } else { "csrsv" });
        }
        "bsrsv" => {
            v.push("bsrsv");
            if ln {
                v.extend(["bsric0", "bsrilu0", "bsrsm"]);
            }
        }
        _ => {
            v.extend(["bsrsm", "bsrsv"]);
            if ln {
                v.extend(["bsric0", "bsrilu0"]);
            }
        }
    }
    v
}

/// Analyses the triangle `descr` says of `a` for solves with `op` as rocSPARSE does: with `reuse`, the first
/// analysis `reuse_order(order)` finds becomes `order`'s, else a new one (`trm::analyse` as rocSPARSE's
/// `trm_analysis`, in the caller's buffer `temp`) becomes `store`'s, its zero pivot reset (`store` and `order` differ for csrsm with one right-hand side,
/// which rocSPARSE analyses through csrsv's policy).
pub(crate) fn analyse_tri(
    h: &Handle,
    info: &mut MatInfo,
    store: &str,
    order: &str,
    a: &Pattern,
    descr: &MatDescr,
    op: rocsparse_operation,
    reuse: bool,
    temp: *mut c_void,
) -> Result {
    let fill = descr.fill;
    if reuse {
        let fams: Vec<_> = reuse_order(order, op, fill).into_iter().map(|f| (f, op, fill)).collect();
        if let Some(t) = trm::find(info, &fams) {
            trm::set(info, order, op, fill, t);
            return Ok(());
        }
    }
    let piv = trm::pivot(h, info, store, a.j == Idx::I64)?;
    let t = routine("trm_analysis", || trm::analyse(h, a, op != NONE, descr.upper(), descr.unit(), &piv, temp))?;
    trm::set(info, store, op, fill, Rc::new(t));
    Ok(())
}

/// The analysis of an incomplete factorization `fam` (csrilu0, csric0, bsrilu0, bsric0) as rocSPARSE makes it:
/// with `reuse`, the first analysis of `order` (family, operation, fill mode) becomes `fam`'s (none, lower) and
/// `false` is returned; else a new one of `a` (none, the triangle `descr` says, in the caller's buffer `temp`)
/// becomes it (rocSPARSE's `trm_analysis`), `fam`'s zero pivot reset to its structural one, and `true` is returned.
pub(crate) fn analyse_fact(
    h: &Handle,
    info: &mut MatInfo,
    fam: &str,
    order: &[(&str, rocsparse_operation, rocsparse_fill_mode)],
    a: &Pattern,
    descr: &MatDescr,
    reuse: bool,
    temp: *mut c_void,
) -> Result<bool> {
    if reuse && let Some(t) = trm::find(info, order) {
        trm::set(info, fam, NONE, LOWER, t);
        return Ok(false);
    }
    let piv = trm::pivot(h, info, fam, false)?;
    let t = routine("trm_analysis", || trm::analyse(h, a, false, descr.upper(), descr.unit(), &piv, temp))?;
    trm::set(info, fam, NONE, LOWER, Rc::new(t));
    Ok(true)
}

/// The structure, values and fill mode a solve with `op` runs on: `a`'s, or with a transposed analysis the
/// transposed structure, its values gathered into a part of `ws` (conjugated for the conjugate transpose), the
/// other triangle (csrsv/csrsm's `gthr_template` then `conjugate`, in one kernel within `gthr_template`'s range).
fn oriented<T: Scalar>(
    h: &Handle,
    t: &Trm,
    a: &Pattern,
    val: *const T,
    op: rocsparse_operation,
    upper: bool,
    ws: &mut Ws,
) -> Result<(Pattern, *const T, bool)> {
    let Some(tr) = &t.transposed else { return Ok((*a, val, upper)) };
    let n = a.nnz;
    let out = ws.take::<T>(n.max(0) as usize);
    if n > 0 {
        let (perm, conj) = (tr.perm.as_ptr::<c_void>(), (op == CONJ) as i32);
        let name = format!("gather_vals_{}_{}", T::T, a.i.name());
        // SAFETY: `val` and `out` hold nnz values, `perm` nnz positions.
        let gather = || unsafe { h.launch(&kernels::trsv, &name, n as u64, &args![n, val, perm, out, conj]) };
        traced(routine("gthr_template", gather))?;
    }
    Ok((t.pattern(a), out.cast_const(), !upper))
}

/// The bytes of csrsv's buffer: what its analysis and its solve take (256, the rows' flags, the transposed values).
pub(crate) fn csrsv_bytes<T: Scalar>(m: i64, nnz: i64, op: rocsparse_operation) -> usize {
    if m == 0 {
        return 0;
    }
    let mut ws = Ws::sizing();
    ws.take::<u8>(256);
    ws.take::<i32>(m as usize);
    if op != NONE {
        ws.take::<T>(nnz.max(0) as usize);
    }
    ws.used().max(trm::analysis_bytes(m))
}

/// y = op(A)^-1 alpha x (x read with stride `x_inc`) by family `fam`'s analysis (`INVALID_POINTER` without), as
/// rocSPARSE's `csrsv_solve_dispatch` (whose ROCTX range and traces it has): its sync-free kernel (`csrsv_amd`)
/// over the analysis' row map, zero pivots into the family's (cleared first for a unit diagonal), in the caller's
/// buffer `temp`.
pub(crate) fn sv_solve<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    fam: &str,
    a: &Pattern,
    val: *const T,
    descr: &MatDescr,
    op: rocsparse_operation,
    alpha: Scal<T>,
    x: *const T,
    x_inc: i64,
    y: *mut T,
    temp: *mut c_void,
) -> Result {
    routine("csrsv_solve_dispatch", || {
        let m = a.m;
        let mut ws = Ws::new(temp);
        ws.take::<u8>(256);
        let done = ws.take::<i32>(m as usize);
        memset(h.stream, done.cast(), 0, 4 * m as usize)?;
        let t = traced(trm::get(info, fam, op, descr.fill).ok_or(INVALID_POINTER))?;
        let piv = trm::pivot(h, info, fam, a.j == Idx::I64)?;
        if descr.unit() {
            piv.clear_zero_async(h)?;
        }
        let (p, v, upper) = oriented(h, &t, a, val, op, descr.upper(), &mut ws)?;
        let (ptr, ind, map, pv) = (p.ptr, p.ind, t.row_map.as_ptr::<c_void>(), piv.ptr());
        let (base, upper, unit) = (p.base, upper as i32, descr.unit() as i32);
        let args = args![m, alpha, ptr, ind, v, x, x_inc, y, done, map, pv, base, upper, unit];
        let name = format!("csrsv_amd_{}_{}", T::T, p.ij());
        // SAFETY: the structure holds what `m` says, the vectors m values at their strides, `done` m flags.
        unsafe { h.launch(&kernels::trsv, &name, 32 * m as u64, &args) }
    })
}

/// csrsm's threads per block for `nrhs` right-hand sides (csrsm_solve_dispatch) and the runs of them.
fn sm_block(nrhs: i64) -> (i64, i64) {
    let mut b = 512;
    while nrhs <= b && b > 32 {
        b >>= 1;
    }
    b <<= 1;
    (b, (nrhs - 1) / b + 1)
}

/// The bytes of csrsm's buffer (and spsm's, `col` for column-major B).
pub(crate) fn csrsm_bytes<T: Scalar>(
    m: i64,
    nrhs: i64,
    nnz: i64,
    op_a: rocsparse_operation,
    op_b: rocsparse_operation,
    col: bool,
) -> usize {
    if m == 0 || nrhs == 0 {
        return 0;
    }
    if nrhs == 1 {
        return csrsv_bytes::<T>(m, nnz, op_a) + bytes_of::<T>(m as usize);
    }
    let mut ws = Ws::sizing();
    ws.take::<u8>(256);
    ws.take::<i32>((m * sm_block(nrhs).1) as usize);
    if op_b == NONE && col {
        ws.take::<T>((m * nrhs) as usize);
    }
    if op_a != NONE {
        ws.take::<T>(nnz.max(0) as usize);
    }
    ws.used().max(trm::analysis_bytes(m))
}

/// op(A) X = alpha op(B), X overwriting B (leading dimension `ldb`, column-major for `col`, row-major otherwise), by
/// family `fam`'s analysis, as the body of rocSPARSE's `csrsm_solve_core` (the ROCTX ranges and traces of what it
/// calls included): one right-hand side by `csrsv_solve_template`'s kernel (y in the buffer, then into B; B
/// conjugated in place first for a conjugate-transposed B, which rocSPARSE 7.2.4 reads unconjugated), several by
/// `csrsm_solve_dispatch`'s (`csrsm_amd`), B transposed into the buffer first when not transposed and column-major.
pub(crate) fn sm_solve<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    fam: &str,
    a: &Pattern,
    val: *const T,
    descr: &MatDescr,
    op_a: rocsparse_operation,
    op_b: rocsparse_operation,
    col: bool,
    nrhs: i64,
    alpha: Scal<T>,
    b: *mut T,
    ldb: i64,
    temp: *mut c_void,
) -> Result {
    let m = a.m;
    let contiguous = op_b == NONE && col;
    if nrhs == 1 {
        let mut ws = Ws::new(temp);
        let y = ws.take::<T>(m as usize);
        let rest = ws.take::<u8>(0).cast();
        let inc = if contiguous { 1 } else { ldb };
        if op_b == rocsparse_operation_::rocsparse_operation_conjugate_transpose && T::COMPLEX {
            let name = format!("conj_b_{}", T::T);
            // SAFETY: B holds m values at stride inc.
            unsafe { h.launch(&kernels::trsv, &name, m as u64, &args![m, b, inc]) }?;
        }
        let template = || traced(sv_solve(h, info, fam, a, val, descr, op_a, alpha, b, inc, y, rest));
        traced(routine("csrsv_solve_template", template))?;
        if contiguous {
            return copy(h.stream, b.cast(), y.cast(), m as usize * size_of::<T>());
        }
        let name = format!("copy_y_to_b_{}", T::T);
        // SAFETY: B holds m values at stride ldb, y m values.
        return unsafe { h.launch(&kernels::trsv, &name, m as u64, &args![m, b, ldb, y]) };
    }
    traced(routine("csrsm_solve_dispatch", || {
        sm_dispatch(h, info, fam, a, val, descr, op_a, op_b, contiguous, nrhs, alpha, b, ldb, temp)
    }))
}

/// `csrsm_solve_dispatch`: several right-hand sides (see `sm_solve`), `contiguous` for B column-major and not
/// transposed.
fn sm_dispatch<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    fam: &str,
    a: &Pattern,
    val: *const T,
    descr: &MatDescr,
    op_a: rocsparse_operation,
    op_b: rocsparse_operation,
    contiguous: bool,
    nrhs: i64,
    alpha: Scal<T>,
    b: *mut T,
    ldb: i64,
    temp: *mut c_void,
) -> Result {
    let m = a.m;
    let (block, runs) = sm_block(nrhs);
    let mut ws = Ws::new(temp);
    ws.take::<u8>(256);
    let done = ws.take::<i32>((m * runs) as usize);
    let bt = if contiguous { ws.take::<T>((m * nrhs) as usize) } else { b };
    memset(h.stream, done.cast(), 0, (4 * m * runs) as usize)?;
    let t = trm::get(info, fam, op_a, descr.fill).ok_or(INVALID_POINTER)?;
    let piv = trm::pivot(h, info, fam, a.j == Idx::I64)?;
    if descr.unit() {
        piv.clear_zero_async(h)?;
    }
    let mut ld = ldb;
    if contiguous {
        ld = nrhs;
        dense_trans(h, m, nrhs, Scal { p: std::ptr::null(), v: T::one() }, b, ldb, bt, ld, false)?;
    }
    let (p, v, upper) = oriented(h, &t, a, val, op_a, descr.upper(), &mut ws)?;
    let (ptr, ind, map, pv) = (p.ptr, p.ind, t.row_map.as_ptr::<c_void>(), piv.ptr());
    let (base, upper, unit, conj) = (p.base, upper as i32, descr.unit() as i32, (op_b == CONJ) as i32);
    let args = args![conj, m, nrhs, alpha, ptr, ind, v, bt, ld, done, map, pv, base, upper, unit];
    let name = format!("csrsm_amd_{}_{}", T::T, p.ij());
    let shape = Shape { grid: ((m * runs) as u32, 1, 1), block: (block as u32, 1, 1), shared: 0 };
    // SAFETY: the structure holds what `m` says, B m x nrhs values at `ld`, `done` m * runs flags.
    unsafe { h.launch_shape(&kernels::trsv, &name, shape, &args) }?;
    if contiguous {
        dense_trans(h, m, nrhs, Scal { p: std::ptr::null(), v: T::one() }, bt, ld, b, ldb, true)?;
    }
    Ok(())
}

/// rocSPARSE's dense_transpose: `b` (row-major, `rows` x `cols`, leading dimension `ldb`) = alpha a^T for `a`
/// column-major (leading dimension `lda`); with `back`, dense_transpose_back: `b` column-major from `a` row-major.
pub(crate) fn dense_trans<T: Scalar>(
    h: &Handle,
    rows: i64,
    cols: i64,
    alpha: Scal<T>,
    a: *const T,
    lda: i64,
    b: *mut T,
    ldb: i64,
    back: bool,
) -> Result {
    let n = rows * cols;
    if n == 0 {
        return Ok(());
    }
    let args = args![rows, cols, alpha, a, lda, b, ldb, back as i32];
    // SAFETY: both hold the shape at their leading dimensions, the caller's.
    unsafe { h.launch(&kernels::trsv, &format!("dense_trans_{}", T::T), n as u64, &args) }
}

/// The bytes of bsrsv's buffer.
fn bsrsv_bytes<T: Scalar>(mb: i64, nnzb: i64, bs: i64, op: rocsparse_operation) -> usize {
    if mb == 0 {
        return 0;
    }
    let mut ws = Ws::sizing();
    ws.take::<u8>(256);
    ws.take::<i32>(mb as usize);
    if op != NONE {
        ws.take::<T>((nnzb * bs * bs).max(0) as usize);
    }
    ws.used().max(trm::analysis_bytes(mb))
}

/// The transposed blocks a transposed BSR solve runs on, gathered into a part of `ws` (bsr_gather).
fn oriented_bsr<T: Scalar>(
    h: &Handle,
    t: &Trm,
    a: &Bsr<T>,
    upper: bool,
    ws: &mut Ws,
) -> Result<(Pattern, *const T, bool)> {
    let Some(tr) = &t.transposed else { return Ok((a.pat, a.val, upper)) };
    let (nnzb, bs) = (a.pat.nnz, a.bs);
    let n = nnzb * bs as i64 * bs as i64;
    let out = ws.take::<T>(n.max(0) as usize);
    if n > 0 {
        let (dir, perm, val) = (a.dir as i32, tr.perm.as_ptr::<c_void>(), a.val);
        let name = format!("bsr_gather_{}", T::T);
        // SAFETY: the values and `out` hold nnzb blocks, `perm` nnzb positions.
        unsafe { h.launch(&kernels::trsv, &name, n as u64, &args![nnzb, dir, perm, val, out, bs]) }?;
    }
    Ok((t.pattern(&a.pat), out.cast_const(), !upper))
}

/// A BSR triangle: its block structure, values, block size, block storage and descriptor.
struct Bsr<T> {
    pat: Pattern,
    val: *const T,
    bs: i32,
    dir: rocsparse_direction,
    descr: MatDescr,
}

/// y = op(A)^-1 alpha x as bsrsv_solve_dispatch (whose ROCTX range and traces it has) on a 64-lane GPU: the
/// shared-memory kernels for blocks of up to 32, the general one for larger.
fn bsv_solve<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    a: &Bsr<T>,
    op: rocsparse_operation,
    alpha: Scal<T>,
    x: *const T,
    y: *mut T,
    temp: *mut c_void,
) -> Result {
    routine("bsrsv_solve_dispatch", || bsv_dispatch(h, info, a, op, alpha, x, y, temp))
}

/// `bsv_solve`'s work.
fn bsv_dispatch<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    a: &Bsr<T>,
    op: rocsparse_operation,
    alpha: Scal<T>,
    x: *const T,
    y: *mut T,
    temp: *mut c_void,
) -> Result {
    let mb = a.pat.m;
    let mut ws = Ws::new(temp);
    ws.take::<u8>(256);
    let done = ws.take::<i32>(mb as usize);
    memset(h.stream, done.cast(), 0, 4 * mb as usize)?;
    let t = traced(trm::get(info, "bsrsv", op, a.descr.fill).ok_or(INVALID_POINTER))?;
    let piv = trm::pivot(h, info, "bsrsv", false)?;
    if a.descr.unit() {
        piv.clear_zero_async(h)?;
    }
    let (p, v, upper) = oriented_bsr(h, &t, a, a.descr.upper(), &mut ws)?;
    let (ptr, ind, map, pv, bs) = (p.ptr, p.ind, t.row_map.as_ptr::<c_void>(), piv.ptr(), a.bs);
    let (base, unit, dir, upper) = (p.base, a.descr.unit() as i32, a.dir as i32, upper as i32);
    let threads = 32 * mb as u64;
    if bs <= 32 {
        let bsrdim: i32 = if bs <= 8 {
            8
        } else if bs <= 16 {
            16
        } else {
            32
        };
        let args = args![mb, alpha, ptr, ind, v, bs, x, y, done, map, pv, base, unit, dir, upper, bsrdim];
        // SAFETY: the structure holds what `mb` says, the vectors mb * bs values, `done` mb flags.
        unsafe { h.launch(&kernels::trsv, &format!("bsrsv_shared_{}", T::T), threads, &args) }
    } else {
        let args = args![mb, alpha, ptr, ind, v, bs, x, y, done, map, pv, base, unit, dir, upper];
        // SAFETY: as above.
        unsafe { h.launch(&kernels::trsv, &format!("bsrsv_general_{}", T::T), threads, &args) }
    }
}

/// The bytes of bsrsm's buffer.
fn bsrsm_bytes<T: Scalar>(
    mb: i64,
    nrhs: i64,
    nnzb: i64,
    bs: i64,
    op_a: rocsparse_operation,
    op_x: rocsparse_operation,
) -> usize {
    if mb == 0 || nrhs == 0 {
        return 0;
    }
    let mut ws = Ws::sizing();
    ws.take::<u8>(256);
    ws.take::<i32>((mb * ((nrhs - 1) / 16 + 1)) as usize);
    if op_x == NONE {
        ws.take::<T>((mb * bs * nrhs) as usize);
    }
    if op_a != NONE {
        ws.take::<T>((nnzb * bs * bs).max(0) as usize);
    }
    ws.used().max(trm::analysis_bytes(mb))
}

/// op(A) op(X) = alpha op(B) as bsrsm_solve_template_large: X = alpha B (transposed into the buffer when op(X) is
/// X), then rocSPARSE's kernel (`bsrsm_amd`) over runs of 16 right-hand sides, then transposed back.
fn bsm_solve<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    a: &Bsr<T>,
    op_a: rocsparse_operation,
    op_x: rocsparse_operation,
    nrhs: i64,
    alpha: Scal<T>,
    b: *const T,
    ldb: i64,
    x: *mut T,
    ldx: i64,
    temp: *mut c_void,
) -> Result {
    let (mb, bs) = (a.pat.m, a.bs);
    let rows = mb * bs as i64;
    let runs = (nrhs - 1) / 16 + 1;
    let mut ws = Ws::new(temp);
    ws.take::<u8>(256);
    let done = ws.take::<i32>((mb * runs) as usize);
    let xt = if op_x == NONE { ws.take::<T>((rows * nrhs) as usize) } else { x };
    memset(h.stream, done.cast(), 0, (4 * mb * runs) as usize)?;
    let t = traced(trm::get(info, "bsrsm", op_a, a.descr.fill).ok_or(INVALID_POINTER))?;
    let piv = trm::pivot(h, info, "bsrsm", false)?;
    if a.descr.unit() {
        piv.clear_zero_async(h)?;
    }
    let mut ld = ldx;
    if op_x == NONE {
        ld = nrhs;
        dense_trans(h, rows, nrhs, alpha, b, ldb, xt, ld, false)?;
    } else if rows * nrhs > 0 {
        let args = args![rows, nrhs, alpha, b, ldb, x, ldx];
        // SAFETY: B and X hold rows x nrhs values at their leading dimensions.
        unsafe { h.launch(&kernels::trsv, &format!("copy_scale_{}", T::T), (rows * nrhs) as u64, &args) }?;
    }
    // rocSPARSE's solve gathers the transposed matrix for the transpose only: with the conjugate transpose it solves
    // the matrix itself (rocsparse_bsrsm_template_large.cpp:204-218) in the order of the transposed analysis, which
    // runs its rows' dependencies backwards; the order reversed runs them forwards to the same result.
    let (p, v, upper) =
        if op_a == CONJ { (a.pat, a.val, a.descr.upper()) } else { oriented_bsr(h, &t, a, a.descr.upper(), &mut ws)? };
    let (ptr, ind, map, pv) = (p.ptr, p.ind, t.row_map.as_ptr::<c_void>(), piv.ptr());
    let (base, unit, dir, upper, rev) =
        (p.base, a.descr.unit() as i32, a.dir as i32, upper as i32, (op_a == CONJ) as i32);
    let args = args![mb, nrhs, ptr, ind, v, bs, xt, ld, done, map, rev, pv, base, unit, dir, upper];
    let shape = Shape { grid: ((mb * runs) as u32, 1, 1), block: (16, 1, 1), shared: 0 };
    // SAFETY: the structure holds what `mb` says, X rows x nrhs values at `ld`, `done` mb * runs flags.
    unsafe { h.launch_shape(&kernels::trsv, &format!("bsrsm_amd_{}", T::T), shape, &args) }?;
    if op_x == NONE {
        dense_trans(h, rows, nrhs, alpha, xt, ld, x, ldx, true)?;
    }
    Ok(())
}

/// The structure of a CSR matrix of 32-bit indices.
pub(crate) fn pat32(m: i32, nnz: i32, ptr: *const i32, ind: *const i32, base: rocsparse_index_base) -> Pattern {
    let (m, nnz, base) = (m as i64, nnz as i64, base as i64);
    Pattern { m, nnz, ptr: ptr.cast(), ind: ind.cast(), i: Idx::I32, j: Idx::I32, base }
}

/// The matrix of csritsv (and spitsv): its CSR structure, values and descriptor.
pub(crate) struct Itsv<T> {
    pub pat: Pattern,
    pub descr: MatDescr,
    pub val: *const T,
}

// --- what the families' checks share ---

/// Whether `op` is not a rocSPARSE operation (`ROCSPARSE_CHECKARG_ENUM`).
fn bad_op(op: rocsparse_operation) -> bool {
    use rocsparse_operation_::*;
    !matches!(op, rocsparse_operation_none | rocsparse_operation_transpose | rocsparse_operation_conjugate_transpose)
}

/// Whether `d` is not a rocSPARSE direction.
fn bad_dir(d: rocsparse_direction) -> bool {
    d > rocsparse_direction_::rocsparse_direction_column
}

/// Whether `a` is not a rocSPARSE analysis policy.
fn bad_analysis(a: rocsparse_analysis_policy) -> bool {
    a > rocsparse_analysis_policy_::rocsparse_analysis_policy_force
}

/// Whether `s` is not a rocSPARSE solve policy.
fn bad_solve(s: rocsparse_solve_policy) -> bool {
    s != rocsparse_solve_policy_::rocsparse_solve_policy_auto
}

/// rocSPARSE's checks of a solve's (non-null) descriptor, argument `ith`: its matrix type general (or triangular
/// when `tri`), else `NOT_IMPLEMENTED`, and its storage sorted, else `REQUIRES_SORTED_STORAGE`.
///
/// # Safety
/// `descr` is a valid descriptor.
unsafe fn descr_checks(ith: i32, descr: rocsparse_mat_descr, tri: bool) -> Result<MatDescr> {
    use rocsparse_matrix_type_::*;
    // SAFETY: the caller's.
    let d = *unsafe { MatDescr::get(descr) }?;
    let (general, triangular) = (d.mtype == rocsparse_matrix_type_general, d.mtype == rocsparse_matrix_type_triangular);
    if tri {
        checkarg!(
            ith,
            descr,
            "(descr->type != rocsparse_matrix_type_general && descr->type != rocsparse_matrix_type_triangular)",
            !general && !triangular,
            NOT_IMPLEMENTED
        );
    } else {
        checkarg!(ith, descr, "(descr->type != rocsparse_matrix_type_general)", !general, NOT_IMPLEMENTED);
    }
    let sorted = d.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted;
    checkarg!(ith, descr, "(descr->storage_mode != rocsparse_storage_mode_sorted)", !sorted, REQUIRES_SORTED_STORAGE);
    Ok(d)
}

/// The ROCTX ranges of `n` `radix_sort_pairs_buffer_size` calls, whose sizes a buffer size includes.
fn rocprim_sizes(n: usize) {
    for _ in 0..n {
        routine("radix_sort_pairs_buffer_size", || ());
    }
}

/// Writes `n` to `*buffer_size` (a host pointer checked not null).
fn write_size(buffer_size: *mut usize, n: usize) {
    // SAFETY: a host pointer, the API's contract.
    unsafe { buffer_size.write(n) };
}

/// A zero-pivot function's status as rocSPARSE passes it on: `ZERO_PIVOT` as is, other failures traced
/// (`RETURN_IF_ROCSPARSE_ERROR`).
#[track_caller]
fn pivot_status(r: Result) -> Result {
    if r == Err(ZERO_PIVOT) { r } else { traced(r) }
}

/// A `*_zero_pivot` of rocSPARSE's form: handle, info (argument `ith_info`) and position checked, then the family's
/// zero pivot (under `key`) reported, by `inner` (a function with a ROCTX range) when given.
///
/// # Safety
/// The API's contract.
unsafe fn zero_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
    ith_info: i32,
    key: &str,
    inner: Option<&'static str>,
) -> Result {
    checkarg_handle!(0, handle);
    checkarg_pointer!(ith_info, info);
    checkarg_pointer!(ith_info + 1, position);
    // SAFETY: the caller's.
    let copy = || pivot_status(unsafe { report(handle, info, position, key, false) });
    match inner {
        Some(name) => pivot_status(routine(name, copy)),
        None => copy(),
    }
}

/// A `*_clear` of rocSPARSE's form: handle and info checked (`descr` too, argument 1, when given), then the
/// family's analyses dropped by `clear`.
///
/// # Safety
/// The API's contract.
unsafe fn clear(
    handle: rocsparse_handle,
    descr: Option<rocsparse_mat_descr>,
    info: rocsparse_mat_info,
    clear: impl FnOnce(&mut MatInfo),
) -> Result {
    checkarg_handle!(0, handle);
    let ith_info = if let Some(descr) = descr {
        checkarg_pointer!(1, descr);
        2
    } else {
        1
    };
    checkarg_pointer!(ith_info, info);
    // SAFETY: the caller's.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the caller's.
    clear(unsafe { MatInfo::get(info) }?);
    Ok(())
}

// --- csrsv ---

unsafe fn csrsv_zero_pivot(
    handle: rocsparse_handle,
    descr: rocsparse_mat_descr,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // rocSPARSE does not check `descr` (rocsparse_csrsv.cpp:56-84); hipSPARSE passes null. It numbers info and
    // position 1 and 2.
    let _ = descr;
    // SAFETY: the API's contract.
    unsafe { zero_pivot(handle, info, position, 1, "csrsv:pivot", Some("csrsv_zero_pivot")) }
}

unsafe fn csrsv_clear(handle: rocsparse_handle, descr: rocsparse_mat_descr, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { clear(handle, Some(descr), info, |i| trm::clear(i, "csrsv")) }
}

/// The work of `csrsv_buffer_size_template` after its checks (its quick return for m = 0 included), as csrsm and
/// bsrsv call it: the ranges of its rocPRIM sizes, then csrsv's buffer size.
fn csrsv_size<T: Scalar>(trans: rocsparse_operation, m: i64, nnz: i64) -> usize {
    if m == 0 {
        return 0;
    }
    rocprim_sizes(1 + (trans != NONE) as usize);
    csrsv_bytes::<T>(m, nnz, trans)
}

unsafe fn csrsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    routine("csrsv_buffer_size_template", || {
        checkarg_handle!(0, handle);
        checkarg_pointer!(4, descr);
        checkarg_pointer!(8, info);
        // SAFETY: the API's contract.
        unsafe { Handle::get(handle) }?;
        checkarg_enum!(1, trans, bad_op(trans));
        // SAFETY: the API's contract.
        unsafe { descr_checks(4, descr, true) }?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        checkarg_pointer!(9, buffer_size);
        if m == 0 {
            write_size(buffer_size, 0);
            return Ok(());
        }
        checkarg_array!(5, nnz, csr_val);
        checkarg_array!(6, m, csr_row_ptr);
        checkarg_array!(7, nnz, csr_col_ind);
        write_size(buffer_size, csrsv_size::<T>(trans, m as i64, nnz as i64));
        Ok(())
    })
}

/// `csrsv_analysis_template`'s checks, its quick return (`None`) for m = 0 included: the descriptor.
///
/// # Safety
/// The API's contract.
unsafe fn csrsv_analysis_check<T>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result<Option<MatDescr>> {
    checkarg_handle!(0, handle);
    checkarg_pointer!(4, descr);
    checkarg_pointer!(8, info);
    checkarg_enum!(1, trans, bad_op(trans));
    checkarg_enum!(9, analysis, bad_analysis(analysis));
    checkarg_enum!(10, solve, bad_solve(solve));
    // SAFETY: the caller's.
    let d = unsafe { descr_checks(4, descr, true) }?;
    checkarg_size!(2, m);
    checkarg_size!(3, nnz);
    if m == 0 {
        return Ok(None);
    }
    checkarg_pointer!(11, temp_buffer);
    checkarg_array!(5, nnz, csr_val);
    checkarg_array!(6, m, csr_row_ptr);
    checkarg_array!(7, nnz, csr_col_ind);
    Ok(Some(d))
}

pub(crate) unsafe fn csrsv_analysis<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("csrsv_analysis_template", || {
        // SAFETY: the API's contract.
        let d = unsafe {
            csrsv_analysis_check(
                handle,
                trans,
                m,
                nnz,
                descr,
                csr_val,
                csr_row_ptr,
                csr_col_ind,
                info,
                analysis,
                solve,
                temp_buffer,
            )
        }?;
        let Some(d) = d else { return Ok(()) };
        // SAFETY: the API's contract.
        let (h, info) = unsafe { (Handle::get(handle)?, MatInfo::get(info)?) };
        let a = pat32(m, nnz, csr_row_ptr, csr_col_ind, d.base);
        traced(analyse_tri(h, info, "csrsv", "csrsv", &a, &d, trans, analysis == REUSE, temp_buffer))
    })
}

const REUSE: rocsparse_analysis_policy = rocsparse_analysis_policy_::rocsparse_analysis_policy_reuse;

pub(crate) unsafe fn csrsv_solve<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    alpha_device_host: *const T,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    y: *mut T,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("csrsv_solve_template", || {
        checkarg_handle!(0, handle);
        checkarg_pointer!(5, descr);
        checkarg_pointer!(9, info);
        // SAFETY: the API's contract.
        let h = unsafe { Handle::get(handle) }?;
        checkarg_enum!(1, trans, bad_op(trans));
        checkarg_enum!(12, policy, bad_solve(policy));
        // SAFETY: the API's contract.
        let d = unsafe { descr_checks(5, descr, true) }?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        if m == 0 {
            return Ok(());
        }
        checkarg_array!(10, m, x);
        checkarg_array!(11, m, y);
        checkarg_array!(6, nnz, csr_val);
        checkarg_array!(7, m, csr_row_ptr);
        checkarg_array!(8, nnz, csr_col_ind);
        checkarg_pointer!(13, temp_buffer);
        checkarg_pointer!(4, alpha_device_host);
        // SAFETY: the API's contract.
        let info = unsafe { MatInfo::get(info) }?;
        let a = pat32(m, nnz, csr_row_ptr, csr_col_ind, d.base);
        let alpha = h.scal(alpha_device_host)?;
        traced(sv_solve(h, info, "csrsv", &a, csr_val, &d, trans, alpha, x, 1, y, temp_buffer))
    })
}

// --- bsrsv ---

unsafe fn bsrsv_zero_pivot(handle: rocsparse_handle, info: rocsparse_mat_info, position: *mut rocsparse_int) -> Result {
    // SAFETY: the API's contract.
    unsafe { zero_pivot(handle, info, position, 1, "bsrsv:pivot", None) }
}

unsafe fn bsrsv_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { clear(handle, None, info, |i| trm::clear(i, "bsrsv")) }
}

unsafe fn bsrsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    routine("bsrsv_buffer_size_impl", || {
        checkarg_handle!(0, handle);
        // SAFETY: the API's contract.
        unsafe { Handle::get(handle) }?;
        checkarg_enum!(1, dir, bad_dir(dir));
        checkarg_enum!(2, trans, bad_op(trans));
        checkarg_size!(3, mb);
        checkarg_size!(4, nnzb);
        checkarg_pointer!(5, descr);
        // SAFETY: the API's contract.
        unsafe { descr_checks(5, descr, false) }?;
        checkarg_array!(6, nnzb, bsr_val);
        checkarg_array!(7, mb, bsr_row_ptr);
        checkarg_array!(8, nnzb, bsr_col_ind);
        checkarg!(9, block_dim, "(block_dim <= 0)", block_dim <= 0, INVALID_SIZE);
        checkarg_pointer!(10, info);
        checkarg_pointer!(11, buffer_size);
        // csrsv's buffer size of the block structure, the blocks' values in place of its transposed values.
        let (mb, nnzb, bs) = (mb as i64, nnzb as i64, block_dim as i64);
        traced(routine("csrsv_buffer_size_template", || Ok(csrsv_size::<T>(trans, mb, nnzb))))?;
        write_size(buffer_size, bsrsv_bytes::<T>(mb, nnzb, bs, trans));
        Ok(())
    })
}

/// A BSR triangle of block structure `bsr_row_ptr` and `bsr_col_ind` (32-bit), its arguments checked before.
fn bsr<T: Scalar>(
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    d: MatDescr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
) -> Bsr<T> {
    let pat = pat32(mb, nnzb, bsr_row_ptr, bsr_col_ind, d.base);
    Bsr { pat, val: bsr_val, bs: block_dim, dir, descr: d }
}

unsafe fn bsrsv_analysis<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_operation_::*;
    routine("bsrsv_analysis_template", || {
        checkarg_handle!(0, handle);
        checkarg_pointer!(5, descr);
        checkarg_pointer!(10, info);
        // SAFETY: the API's contract.
        let h = unsafe { Handle::get(handle) }?;
        checkarg_enum!(1, dir, bad_dir(dir));
        checkarg_enum!(2, trans, bad_op(trans));
        checkarg_enum!(11, analysis, bad_analysis(analysis));
        checkarg_enum!(12, solve, bad_solve(solve));
        checkarg!(
            2,
            trans,
            "(trans != rocsparse_operation_none && trans != rocsparse_operation_transpose)",
            trans != rocsparse_operation_none && trans != rocsparse_operation_transpose,
            NOT_IMPLEMENTED
        );
        // SAFETY: the API's contract.
        let d = unsafe { descr_checks(5, descr, false) }?;
        checkarg_size!(3, mb);
        checkarg_size!(4, nnzb);
        checkarg_size!(9, block_dim);
        checkarg!(9, block_dim, "(block_dim == 0)", block_dim == 0, INVALID_SIZE);
        if mb == 0 {
            return Ok(());
        }
        checkarg_pointer!(7, bsr_row_ptr);
        checkarg_pointer!(13, temp_buffer);
        checkarg_array!(6, nnzb, bsr_val);
        checkarg_array!(8, nnzb, bsr_col_ind);
        // SAFETY: the API's contract.
        let info = unsafe { MatInfo::get(info) }?;
        let a = bsr(dir, mb, nnzb, d, bsr_val, bsr_row_ptr, bsr_col_ind, block_dim);
        traced(analyse_tri(h, info, "bsrsv", "bsrsv", &a.pat, &a.descr, trans, analysis == REUSE, temp_buffer))
    })
}

unsafe fn bsrsv_solve<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    alpha_device_host: *const T,
    descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    y: *mut T,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_operation_::*;
    routine("bsrsv_solve_template", || {
        checkarg_handle!(0, handle);
        checkarg_pointer!(6, descr);
        checkarg_pointer!(11, info);
        // SAFETY: the API's contract.
        let h = unsafe { Handle::get(handle) }?;
        checkarg_enum!(1, dir, bad_dir(dir));
        checkarg_enum!(2, trans, bad_op(trans));
        checkarg_enum!(14, policy, bad_solve(policy));
        checkarg!(
            2,
            trans,
            "(trans != rocsparse_operation_none && trans != rocsparse_operation_transpose)",
            trans != rocsparse_operation_none && trans != rocsparse_operation_transpose,
            NOT_IMPLEMENTED
        );
        // SAFETY: the API's contract.
        let d = unsafe { descr_checks(6, descr, false) }?;
        checkarg_size!(3, mb);
        checkarg_size!(4, nnzb);
        checkarg_size!(10, block_dim);
        checkarg!(10, block_dim, "(block_dim == 0)", block_dim == 0, INVALID_SIZE);
        checkarg_array!(8, mb, bsr_row_ptr);
        checkarg_array!(12, mb, x);
        checkarg_array!(13, mb, y);
        if mb == 0 {
            return Ok(());
        }
        checkarg_pointer!(5, alpha_device_host);
        checkarg_pointer!(15, temp_buffer);
        checkarg_array!(7, nnzb, bsr_val);
        checkarg_array!(9, nnzb, bsr_col_ind);
        // SAFETY: the API's contract.
        let info = unsafe { MatInfo::get(info) }?;
        let a = bsr(dir, mb, nnzb, d, bsr_val, bsr_row_ptr, bsr_col_ind, block_dim);
        let alpha = h.scal(alpha_device_host)?;
        traced(bsv_solve(h, info, &a, trans, alpha, x, y, temp_buffer))
    })
}

// --- csrsm ---

unsafe fn csrsm_zero_pivot(handle: rocsparse_handle, info: rocsparse_mat_info, position: *mut rocsparse_int) -> Result {
    // SAFETY: the API's contract.
    unsafe { zero_pivot(handle, info, position, 1, "csrsm:pivot", Some("csrsm_zero_pivot")) }
}

unsafe fn csrsm_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { clear(handle, None, info, |i| trm::clear(i, "csrsm")) }
}

/// The checks csrsm's `*_checkarg` functions share, up to the column indices, its quick return (`None`, m or nrhs
/// zero) run as `quickreturn` by `quick`, the matrix otherwise.
///
/// # Safety
/// The API's contract.
#[allow(non_snake_case)] // rocSPARSE's argument names, which its checks print
unsafe fn csrsm_checks<T>(
    quickreturn: &'static str,
    quick: impl FnOnce() -> Result,
    handle: rocsparse_handle,
    trans_A: rocsparse_operation,
    trans_B: rocsparse_operation,
    m: rocsparse_int,
    nrhs: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    ldb: rocsparse_int,
) -> Result<Option<(MatDescr, Pattern)>> {
    use rocsparse_operation_::*;
    checkarg_handle!(0, handle);
    // SAFETY: the caller's.
    unsafe { Handle::get(handle) }?;
    checkarg_enum!(1, trans_A, bad_op(trans_A));
    checkarg_enum!(2, trans_B, bad_op(trans_B));
    checkarg_size!(3, m);
    checkarg_size!(4, nrhs);
    checkarg_size!(5, nnz);
    checkarg!(
        12,
        ldb,
        "(trans_B == rocsparse_operation_none && ldb < m)",
        trans_B == rocsparse_operation_none && ldb < m,
        INVALID_SIZE
    );
    checkarg!(
        12,
        ldb,
        "((trans_B == rocsparse_operation_transpose || trans_B == rocsparse_operation_conjugate_transpose) && ldb < nrhs)",
        (trans_B == rocsparse_operation_transpose || trans_B == rocsparse_operation_conjugate_transpose) && ldb < nrhs,
        INVALID_SIZE
    );
    if m == 0 || nrhs == 0 {
        traced(routine(quickreturn, quick))?;
        return Ok(None);
    }
    routine(quickreturn, || ());
    checkarg_pointer!(7, descr);
    // SAFETY: the caller's.
    let d = unsafe { descr_checks(7, descr, false) }?;
    checkarg_array!(8, nnz, csr_val);
    checkarg_array!(9, m, csr_row_ptr);
    checkarg_array!(10, nnz, csr_col_ind);
    Ok(Some((d, pat32(m, nnz, csr_row_ptr, csr_col_ind, d.base))))
}

#[allow(non_snake_case)] // rocSPARSE's argument names, which its checks print
unsafe fn csrsm_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    trans_A: rocsparse_operation,
    trans_B: rocsparse_operation,
    m: rocsparse_int,
    nrhs: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    B: *const T,
    ldb: rocsparse_int,
    info: rocsparse_mat_info,
    policy: rocsparse_solve_policy,
    buffer_size: *mut usize,
) -> Result {
    routine("csrsm_buffer_size_impl", || {
        let checked = traced(routine("csrsm_buffer_size_checkarg", || {
            // rocSPARSE's quick return writes the size unchecked; a null one is INVALID_POINTER here.
            let quick = || {
                checkarg_pointer!(15, buffer_size);
                write_size(buffer_size, 0);
                Ok(())
            };
            // SAFETY: the API's contract.
            let c = unsafe {
                csrsm_checks(
                    "csrsm_buffer_size_quickreturn",
                    quick,
                    handle,
                    trans_A,
                    trans_B,
                    m,
                    nrhs,
                    nnz,
                    descr,
                    csr_val,
                    csr_row_ptr,
                    csr_col_ind,
                    ldb,
                )
            }?;
            if c.is_none() {
                return Ok(false);
            }
            checkarg_pointer!(13, info);
            checkarg_enum!(14, policy, bad_solve(policy));
            checkarg_pointer!(15, buffer_size);
            checkarg_pointer!(6, alpha);
            checkarg_pointer!(11, B);
            Ok(true)
        }))?;
        if !checked {
            return Ok(());
        }
        let (m, nrhs, nnz) = (m as i64, nrhs as i64, nnz as i64);
        let core = || {
            if nrhs == 1 {
                traced(routine("csrsv_buffer_size_template", || Ok(csrsv_size::<T>(trans_A, m, nnz))))?;
            } else {
                rocprim_sizes(1 + (trans_A != NONE) as usize);
            }
            write_size(buffer_size, csrsm_bytes::<T>(m, nrhs, nnz, trans_A, trans_B, true));
            Ok(())
        };
        traced(routine("csrsm_buffer_size_core", core))
    })
}

#[allow(non_snake_case)] // rocSPARSE's argument names, which its checks print
pub(crate) unsafe fn csrsm_analysis<T: Scalar>(
    handle: rocsparse_handle,
    trans_A: rocsparse_operation,
    trans_B: rocsparse_operation,
    m: rocsparse_int,
    nrhs: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    B: *const T,
    ldb: rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("csrsm_analysis_impl", || {
        let checked = traced(routine("csrsm_analysis_checkarg", || {
            // SAFETY: the API's contract.
            let c = unsafe {
                csrsm_checks(
                    "csrsm_analysis_quickreturn",
                    || Ok(()),
                    handle,
                    trans_A,
                    trans_B,
                    m,
                    nrhs,
                    nnz,
                    descr,
                    csr_val,
                    csr_row_ptr,
                    csr_col_ind,
                    ldb,
                )
            }?;
            let Some(c) = c else { return Ok(None) };
            checkarg_pointer!(13, info);
            checkarg_enum!(14, analysis, bad_analysis(analysis));
            checkarg_enum!(15, solve, bad_solve(solve));
            checkarg_pointer!(6, alpha);
            checkarg_pointer!(11, B);
            checkarg_pointer!(16, temp_buffer);
            Ok(Some(c))
        }))?;
        let Some((d, a)) = checked else { return Ok(()) };
        // SAFETY: the API's contract.
        let (h, info) = unsafe { (Handle::get(handle)?, MatInfo::get(info)?) };
        let reuse = analysis == REUSE;
        let core = || {
            if nrhs == 1 {
                // csrsv's analysis (its checks passed already) with csrsv's reuse order, made for csrsm.
                let csrsv = || traced(analyse_tri(h, info, "csrsm", "csrsv", &a, &d, trans_A, reuse, temp_buffer));
                traced(routine("csrsv_analysis_template", csrsv))
            } else {
                traced(analyse_tri(h, info, "csrsm", "csrsm", &a, &d, trans_A, reuse, temp_buffer))
            }
        };
        traced(routine("csrsm_analysis_core", core))
    })
}

#[allow(non_snake_case)] // rocSPARSE's argument names, which its checks print
pub(crate) unsafe fn csrsm_solve<T: Scalar>(
    handle: rocsparse_handle,
    trans_A: rocsparse_operation,
    trans_B: rocsparse_operation,
    m: rocsparse_int,
    nrhs: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    B: *mut T,
    ldb: rocsparse_int,
    info: rocsparse_mat_info,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("csrsm_solve_impl", || {
        let checked = traced(routine("csrsm_solve_checkarg", || {
            // SAFETY: the API's contract.
            let c = unsafe {
                csrsm_checks(
                    "csrsm_solve_quickreturn",
                    || Ok(()),
                    handle,
                    trans_A,
                    trans_B,
                    m,
                    nrhs,
                    nnz,
                    descr,
                    csr_val,
                    csr_row_ptr,
                    csr_col_ind,
                    ldb,
                )
            }?;
            let Some(c) = c else { return Ok(None) };
            checkarg_pointer!(13, info);
            checkarg_enum!(14, policy, bad_solve(policy));
            checkarg_pointer!(15, temp_buffer);
            checkarg_pointer!(6, alpha);
            checkarg_pointer!(11, B);
            Ok(Some(c))
        }))?;
        let Some((d, a)) = checked else { return Ok(()) };
        // SAFETY: the API's contract.
        let (h, info) = unsafe { (Handle::get(handle)?, MatInfo::get(info)?) };
        let alpha = h.scal(alpha)?;
        let (nrhs, ldb) = (nrhs as i64, ldb as i64);
        let core =
            || sm_solve(h, info, "csrsm", &a, csr_val, &d, trans_A, trans_B, true, nrhs, alpha, B, ldb, temp_buffer);
        traced(routine("csrsm_solve_core", core))
    })
}

// --- bsrsm ---

unsafe fn bsrsm_zero_pivot(handle: rocsparse_handle, info: rocsparse_mat_info, position: *mut rocsparse_int) -> Result {
    // SAFETY: the API's contract.
    unsafe { zero_pivot(handle, info, position, 1, "bsrsm:pivot", None) }
}

unsafe fn bsrsm_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { clear(handle, None, info, |i| trm::clear(i, "bsrsm")) }
}

/// The checks bsrsm's buffer size and analysis `*_checkarg` functions share, up to the info (argument 12), its
/// quick return (`None`, mb or nrhs zero) run as `quickreturn` by `quick`, the matrix otherwise.
///
/// # Safety
/// The API's contract.
#[allow(non_snake_case)] // rocSPARSE's argument names, which its checks print
unsafe fn bsrsm_checks<T: Scalar>(
    quickreturn: &'static str,
    quick: impl FnOnce() -> Result,
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_A: rocsparse_operation,
    trans_X: rocsparse_operation,
    mb: rocsparse_int,
    nrhs: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    info: rocsparse_mat_info,
) -> Result<Option<Bsr<T>>> {
    // SAFETY: the caller's.
    let Some(()) = (unsafe { bsrsm_head(quickreturn, quick, handle, dir, trans_A, trans_X, mb, nrhs) })? else {
        return Ok(None);
    };
    checkarg_size!(6, nnzb);
    checkarg_pointer!(7, descr);
    // SAFETY: the caller's.
    let d = unsafe { descr_checks(7, descr, false) }?;
    checkarg_array!(8, nnzb, bsr_val);
    checkarg_array!(9, mb, bsr_row_ptr);
    checkarg_array!(10, nnzb, bsr_col_ind);
    checkarg_size!(11, block_dim);
    checkarg!(11, block_dim, "(block_dim == 0)", block_dim == 0, INVALID_SIZE);
    checkarg_pointer!(12, info);
    Ok(Some(bsr(dir, mb, nnzb, d, bsr_val, bsr_row_ptr, bsr_col_ind, block_dim)))
}

/// The checks every bsrsm `*_checkarg` function starts with, through its quick return (`None`).
///
/// # Safety
/// The API's contract.
#[allow(non_snake_case)] // rocSPARSE's argument names, which its checks print
unsafe fn bsrsm_head(
    quickreturn: &'static str,
    quick: impl FnOnce() -> Result,
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_A: rocsparse_operation,
    trans_X: rocsparse_operation,
    mb: rocsparse_int,
    nrhs: rocsparse_int,
) -> Result<Option<()>> {
    checkarg_handle!(0, handle);
    // SAFETY: the caller's.
    unsafe { Handle::get(handle) }?;
    checkarg_enum!(1, dir, bad_dir(dir));
    checkarg_enum!(2, trans_A, bad_op(trans_A));
    checkarg_enum!(3, trans_X, bad_op(trans_X));
    checkarg_size!(4, mb);
    checkarg_size!(5, nrhs);
    if mb == 0 || nrhs == 0 {
        traced(routine(quickreturn, quick))?;
        return Ok(None);
    }
    routine(quickreturn, || ());
    Ok(Some(()))
}

#[allow(non_snake_case)] // rocSPARSE's argument names, which its checks print
unsafe fn bsrsm_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_A: rocsparse_operation,
    trans_X: rocsparse_operation,
    mb: rocsparse_int,
    nrhs: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    routine("bsrsm_buffer_size_impl", || {
        let checked = traced(routine("bsrsm_buffer_size_checkarg", || {
            // rocSPARSE's quick return writes the size unchecked; a null one is INVALID_POINTER here.
            let quick = || {
                checkarg_pointer!(13, buffer_size);
                write_size(buffer_size, 0);
                Ok(())
            };
            // SAFETY: the API's contract.
            let a = unsafe {
                bsrsm_checks(
                    "bsrsm_buffer_size_quickreturn",
                    quick,
                    handle,
                    dir,
                    trans_A,
                    trans_X,
                    mb,
                    nrhs,
                    nnzb,
                    descr,
                    bsr_val,
                    bsr_row_ptr,
                    bsr_col_ind,
                    block_dim,
                    info,
                )
            }?;
            if a.is_none() {
                return Ok(false);
            }
            checkarg_pointer!(13, buffer_size);
            Ok(true)
        }))?;
        if !checked {
            return Ok(());
        }
        let core = || {
            rocprim_sizes(1 + (trans_A == rocsparse_operation_::rocsparse_operation_transpose) as usize);
            let (mb, nrhs, nnzb, bs) = (mb as i64, nrhs as i64, nnzb as i64, block_dim as i64);
            write_size(buffer_size, bsrsm_bytes::<T>(mb, nrhs, nnzb, bs, trans_A, trans_X));
            Ok(())
        };
        traced(routine("bsrsm_buffer_size_core", core))
    })
}

#[allow(non_snake_case)] // rocSPARSE's argument names, which its checks print
unsafe fn bsrsm_analysis<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_A: rocsparse_operation,
    trans_X: rocsparse_operation,
    mb: rocsparse_int,
    nrhs: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("bsrsm_analysis_impl", || {
        let checked = traced(routine("bsrsm_analysis_checkarg", || {
            // SAFETY: the API's contract.
            let a = unsafe {
                bsrsm_checks(
                    "bsrsm_analysis_quickreturn",
                    || Ok(()),
                    handle,
                    dir,
                    trans_A,
                    trans_X,
                    mb,
                    nrhs,
                    nnzb,
                    descr,
                    bsr_val,
                    bsr_row_ptr,
                    bsr_col_ind,
                    block_dim,
                    info,
                )
            }?;
            let Some(a) = a else { return Ok(None) };
            checkarg_enum!(13, analysis, bad_analysis(analysis));
            checkarg_enum!(14, solve, bad_solve(solve));
            checkarg_pointer!(15, temp_buffer);
            Ok(Some(a))
        }))?;
        let Some(a) = checked else { return Ok(()) };
        // SAFETY: the API's contract.
        let (h, info) = unsafe { (Handle::get(handle)?, MatInfo::get(info)?) };
        let reuse = analysis == REUSE;
        let core = || traced(analyse_tri(h, info, "bsrsm", "bsrsm", &a.pat, &a.descr, trans_A, reuse, temp_buffer));
        traced(routine("bsrsm_analysis_core", core))
    })
}

#[allow(non_snake_case)] // rocSPARSE's argument names, which its checks print
unsafe fn bsrsm_solve<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_A: rocsparse_operation,
    trans_X: rocsparse_operation,
    mb: rocsparse_int,
    nrhs: rocsparse_int,
    nnzb: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    info: rocsparse_mat_info,
    B: *const T,
    ldb: rocsparse_int,
    X: *mut T,
    ldx: rocsparse_int,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_operation_::rocsparse_operation_none;
    routine("bsrsm_solve_impl", || {
        let checked = traced(routine("bsrsm_solve_checkarg", || {
            let q = "bsrsm_solve_quickreturn";
            // SAFETY: the API's contract.
            let Some(()) = (unsafe { bsrsm_head(q, || Ok(()), handle, dir, trans_A, trans_X, mb, nrhs) })? else {
                return Ok(None);
            };
            checkarg_size!(6, nnzb);
            checkarg_pointer!(7, alpha);
            checkarg_pointer!(8, descr);
            // SAFETY: the API's contract.
            let d = unsafe { descr_checks(8, descr, false) }?;
            checkarg_array!(9, nnzb, bsr_val);
            checkarg_array!(10, mb, bsr_row_ptr);
            checkarg_array!(11, nnzb, bsr_col_ind);
            checkarg_size!(12, block_dim);
            checkarg!(12, block_dim, "(block_dim == 0)", block_dim == 0, INVALID_SIZE);
            checkarg_pointer!(13, info);
            checkarg_pointer!(14, B);
            let rows = mb as i64 * block_dim as i64;
            let (ldb, ldx, n) = (ldb as i64, ldx as i64, nrhs as i64);
            checkarg_size!(15, ldb);
            checkarg!(
                15,
                ldb,
                "((trans_X == rocsparse_operation_none) && (ldb < mb * block_dim))",
                trans_X == rocsparse_operation_none && ldb < rows,
                INVALID_SIZE
            );
            checkarg!(
                15,
                ldb,
                "((trans_X != rocsparse_operation_none) && (ldb < nrhs))",
                trans_X != rocsparse_operation_none && ldb < n,
                INVALID_SIZE
            );
            checkarg_pointer!(16, X);
            checkarg_size!(17, ldx);
            checkarg!(
                17,
                ldx,
                "((trans_X == rocsparse_operation_none) && (ldx < mb * block_dim))",
                trans_X == rocsparse_operation_none && ldx < rows,
                INVALID_SIZE
            );
            checkarg!(
                17,
                ldx,
                "((trans_X != rocsparse_operation_none) && (ldx < nrhs))",
                trans_X != rocsparse_operation_none && ldx < n,
                INVALID_SIZE
            );
            checkarg_enum!(18, policy, bad_solve(policy));
            checkarg_pointer!(19, temp_buffer);
            Ok(Some(bsr(dir, mb, nnzb, d, bsr_val, bsr_row_ptr, bsr_col_ind, block_dim)))
        }))?;
        let Some(a) = checked else { return Ok(()) };
        // SAFETY: the API's contract.
        let (h, info) = unsafe { (Handle::get(handle)?, MatInfo::get(info)?) };
        let alpha = h.scal(alpha)?;
        let (nrhs, ldb, ldx) = (nrhs as i64, ldb as i64, ldx as i64);
        let large = || bsm_solve(h, info, &a, trans_A, trans_X, nrhs, alpha, B, ldb, X, ldx, temp_buffer);
        let dispatch = || traced(routine("bsrsm_solve_template_large", large));
        let core = || traced(routine("bsrsm_solve_template_dispatch", dispatch));
        traced(routine("bsrsm_solve_core", core))
    })
}

// --- csritsv ---

unsafe fn csritsv_zero_pivot(
    handle: rocsparse_handle,
    descr: rocsparse_mat_descr,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // rocSPARSE does not check `descr` (rocsparse_csritsv.cpp:40-48) and numbers info and position 2 and 3.
    let _ = descr;
    // SAFETY: the API's contract.
    unsafe { zero_pivot(handle, info, position, 2, "csritsv:pivot", None) }
}

unsafe fn csritsv_clear(handle: rocsparse_handle, descr: rocsparse_mat_descr, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { clear(handle, Some(descr), info, |i| i.clear("csritsv:")) }
}

unsafe fn csritsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    routine("csritsv_buffer_size_impl", || {
        checkarg_handle!(0, handle);
        checkarg_pointer!(4, descr);
        checkarg_pointer!(8, info);
        // SAFETY: the API's contract.
        unsafe { Handle::get(handle) }?;
        checkarg_enum!(1, trans, bad_op(trans));
        // SAFETY: the API's contract.
        unsafe { descr_checks(4, descr, true) }?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        checkarg_pointer!(9, buffer_size);
        checkarg_array!(6, m, csr_row_ptr);
        checkarg_array!(5, nnz, csr_val);
        checkarg_array!(7, nnz, csr_col_ind);
        let template = || {
            write_size(buffer_size, itsv_bytes::<T>(m as i64));
            Ok(())
        };
        traced(routine("csritsv_buffer_size_template", template))
    })
}

/// The parts of a csritsv solve's buffer: the inverse diagonal, the residual and its norm.
fn itsv_parts<T: Scalar>(ws: &mut Ws, m: i64) -> (*mut T, *mut T, *mut f64) {
    (ws.take::<T>(m.max(0) as usize), ws.take::<T>(m.max(0) as usize), ws.take::<f64>(1))
}

pub(crate) fn itsv_bytes<T: Scalar>(m: i64) -> usize {
    let mut ws = Ws::sizing();
    itsv_parts::<T>(&mut ws, m);
    ws.size()
}

/// Finds the zero pivots of a csritsv into `csritsv:pivot`: none for a unit diagonal, the first row when the
/// matrix has no entries, else the rows whose diagonal is missing or zero. The inverse diagonal goes to `inv`
/// when given.
fn itsv_pivots<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    a: &Itsv<T>,
    trans: rocsparse_operation,
    inv: Option<*mut T>,
) -> Result<Rc<Pivot>> {
    let piv = Pivot::of(h, info, "csritsv:pivot")?;
    let p = &a.pat;
    piv.reset_as(h, p.j == Idx::I64)?;
    if a.descr.unit() || p.m == 0 {
        return Ok(piv);
    }
    if p.nnz == 0 {
        if p.j == Idx::I64 {
            upload(h.stream, piv.ptr().cast::<i64>(), &[p.base])?;
        } else {
            upload(h.stream, piv.ptr(), &[p.base as i32])?;
        }
        return Ok(piv);
    }
    let conj = (trans == CONJ && inv.is_some()) as i32;
    let (m, ptr, ind, val, base, pv) = (p.m, p.ptr, p.ind, a.val, p.base, piv.ptr());
    let inv = inv.unwrap_or(std::ptr::null_mut());
    let name = format!("itsv_invdiag_{}_{}", T::T, p.ij());
    // SAFETY: the matrix holds what `m` says; `inv` is null or m values.
    unsafe { h.launch(&kernels::prec, &name, m as u64, &args![m, ptr, ind, val, base, conj, inv, pv]) }?;
    Ok(piv)
}

pub(crate) unsafe fn csritsv_analysis<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    analysis: rocsparse_analysis_policy,
    solve: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("csritsv_analysis_impl", || {
        checkarg_handle!(0, handle);
        checkarg_pointer!(4, descr);
        checkarg_pointer!(8, info);
        // SAFETY: the API's contract.
        let h = unsafe { Handle::get(handle) }?;
        checkarg_enum!(1, trans, bad_op(trans));
        checkarg_enum!(9, analysis, bad_analysis(analysis));
        checkarg_enum!(10, solve, bad_solve(solve));
        // SAFETY: the API's contract.
        let d = unsafe { descr_checks(4, descr, true) }?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        checkarg_array!(6, m, csr_row_ptr);
        checkarg_array!(5, nnz, csr_val);
        checkarg_array!(7, nnz, csr_col_ind);
        checkarg!(
            11,
            temp_buffer,
            "(m > 0 && nnz > 0 && temp_buffer == nullptr)",
            m > 0 && nnz > 0 && temp_buffer.is_null(),
            INVALID_POINTER
        );
        // SAFETY: the API's contract.
        let info = unsafe { MatInfo::get(info) }?;
        let a = Itsv { pat: pat32(m, nnz, csr_row_ptr, csr_col_ind, d.base), descr: d, val: csr_val };
        let template = || if m == 0 { Ok(()) } else { traced(itsv_analysis(h, info, &a, trans)) };
        traced(routine("csritsv_analysis_template", template))
    })
}

/// csritsv's analysis of `a` (rocSPARSE's `csritsv_info_analysis`).
pub(crate) fn itsv_analysis<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    a: &Itsv<T>,
    trans: rocsparse_operation,
) -> Result {
    routine("csritsv_info_analysis", || itsv_pivots(h, info, a, trans, None).map(|_| ()))
}

unsafe fn csritsv_solve<T: Scalar>(
    handle: rocsparse_handle,
    host_nmaxiter: *mut rocsparse_int,
    host_tol: *const T::Real,
    host_history: *mut T::Real,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    alpha_device_host: *const T,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    y: *mut T,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("csritsv_solve_impl", || {
        // SAFETY: the API's contract.
        unsafe {
            itsv_solve_checked(
                0,
                handle,
                host_nmaxiter,
                None,
                host_tol,
                host_history,
                trans,
                m,
                nnz,
                alpha_device_host,
                descr,
                csr_val,
                csr_row_ptr,
                csr_col_ind,
                info,
                x,
                y,
                policy,
                temp_buffer,
            )
        }
    })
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
    alpha_device_host: *const T,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    y: *mut T,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("csritsv_solve_ex_impl", || {
        // SAFETY: the API's contract.
        unsafe {
            itsv_solve_checked(
                1,
                handle,
                host_nmaxiter,
                Some(host_nfreeiter),
                host_tol,
                host_history,
                trans,
                m,
                nnz,
                alpha_device_host,
                descr,
                csr_val,
                csr_row_ptr,
                csr_col_ind,
                info,
                x,
                y,
                policy,
                temp_buffer,
            )
        }
    })
}

/// csritsv_solve's (`o` = 0) and csritsv_solve_ex's (`o` = 1, `host_nfreeiter` given) checks, the arguments after
/// `host_nmaxiter` numbered `o` further, then `csritsv_solve_ex_template` (`host_nfreeiter` 0 for csritsv_solve).
///
/// # Safety
/// The API's contract.
unsafe fn itsv_solve_checked<T: Scalar>(
    o: i32,
    handle: rocsparse_handle,
    host_nmaxiter: *mut rocsparse_int,
    host_nfreeiter: Option<rocsparse_int>,
    host_tol: *const T::Real,
    host_history: *mut T::Real,
    trans: rocsparse_operation,
    m: rocsparse_int,
    nnz: rocsparse_int,
    alpha_device_host: *const T,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    y: *mut T,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    checkarg_handle!(0, handle);
    checkarg_pointer!(8 + o, descr);
    checkarg_pointer!(12 + o, info);
    // SAFETY: the caller's.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_enum!(4 + o, trans, bad_op(trans));
    checkarg_enum!(15 + o, policy, bad_solve(policy));
    // SAFETY: the caller's.
    let d = unsafe { descr_checks(8 + o, descr, true) }?;
    checkarg_size!(5 + o, m);
    checkarg_size!(6 + o, nnz);
    checkarg_array!(9 + o, nnz, csr_val);
    checkarg_array!(10 + o, m, csr_row_ptr);
    checkarg_array!(11 + o, nnz, csr_col_ind);
    checkarg!(
        16 + o,
        temp_buffer,
        "(m > 0 && nnz > 0 && temp_buffer == nullptr)",
        m > 0 && nnz > 0 && temp_buffer.is_null(),
        INVALID_POINTER
    );
    checkarg_pointer!(1, host_nmaxiter);
    let host_nfreeiter = host_nfreeiter.unwrap_or(0);
    if o == 1 {
        checkarg_size!(2, host_nfreeiter);
    }
    checkarg_pointer!(7 + o, alpha_device_host);
    checkarg_array!(13 + o, m, x);
    checkarg_array!(14 + o, m, y);
    // SAFETY: the caller's.
    let info = unsafe { MatInfo::get(info) }?;
    let analysed = info.slot::<Pivot>("csritsv:pivot").is_some();
    checkarg!(12 + o, info, "(m > 0 && info->csritsv_info == nullptr)", m > 0 && !analysed, INVALID_POINTER);
    let template = || {
        if m == 0 {
            return Ok(());
        }
        // zlocm's iterations keep their parts in the buffer whatever nnz.
        ptr!(temp_buffer);
        let alpha = h.scal(alpha_device_host)?;
        let tol = (!host_tol.is_null()).then(|| {
            // SAFETY: a host pointer, the API's contract.
            unsafe { host_tol.read() }.re()
        });
        let a = Itsv { pat: pat32(m, nnz, csr_row_ptr, csr_col_ind, d.base), descr: d, val: csr_val };
        itsv_solve(h, info, &a, host_nmaxiter, host_nfreeiter, tol, host_history, trans, alpha, x, y, temp_buffer)
    };
    traced(routine("csritsv_solve_ex_template", template))
}

/// csritsv's iterations (see `csritsv_solve_ex`) on `a`, of either index types, in the caller's buffer `temp`.
pub(crate) fn itsv_solve<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    a: &Itsv<T>,
    host_nmaxiter: *mut rocsparse_int,
    host_nfreeiter: rocsparse_int,
    tol: Option<f64>,
    host_history: *mut T::Real,
    trans: rocsparse_operation,
    alpha: Scal<T>,
    x: *const T,
    y: *mut T,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: a host pointer, the API's contract.
    let nmaxiter = unsafe { *host_nmaxiter };
    let m = a.pat.m;
    let unit = a.descr.unit();
    let (ip, rp, nrm) = itsv_parts::<T>(&mut Ws::new(temp_buffer), m);
    // The inverse diagonal (and zero pivots) as rocSPARSE's `calculate`, which runs for a non-unit diagonal and
    // entries.
    let piv = if !unit && a.pat.nnz > 0 {
        traced(routine("calculate", || itsv_pivots(h, info, a, trans, Some(ip))))?
    } else {
        itsv_pivots(h, info, a, trans, (!unit).then_some(ip))?
    };
    if !unit && piv.read(h)?.0 != -1 {
        return Ok(());
    }
    let compute = tol.is_some() || !host_history.is_null();
    let n = m;
    let (base, ij, ptr, ind) = (a.pat.base, a.pat.ij(), a.pat.ptr, a.pat.ind);
    let (upper, diag) = (a.descr.upper() as i32, (!unit) as i32);
    let none = trans == rocsparse_operation_::rocsparse_operation_none;
    let conj = (trans == rocsparse_operation_::rocsparse_operation_conjugate_transpose) as i32;
    let invp = if unit { std::ptr::null_mut() } else { ip };
    // r = alpha x - op(T) y.
    let resid = || -> Result {
        if none {
            let args = args![n, ptr, ind, a.val, base, upper, diag, alpha, x, y, rp];
            // SAFETY: the matrix holds what `n` says; the vectors `n` values.
            unsafe { h.launch(&kernels::prec, &format!("itsv_resid_{}_{ij}", T::T), n as u64, &args) }
        } else {
            scale_copy(h, n, alpha, x, rp)?;
            let args = args![n, ptr, ind, a.val, base, upper, diag, conj, y, rp];
            // SAFETY: as above.
            unsafe { h.launch(&kernels::prec, &format!("itsv_resid_t_{}_{ij}", T::T), n as u64, &args) }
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
            memset(h.stream, nrm.cast(), 0, 8)?;
            // Unit: the update is made with the norm (y = r); otherwise after the check.
            update(nrm, unit as i32)?;
            let v = download1(h.stream, nrm)?;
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
