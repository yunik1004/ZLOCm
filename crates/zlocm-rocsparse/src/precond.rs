//! Incomplete factorizations as rocSPARSE 7.2.4 computes them: csrilu0, csric0, bsrilu0 and bsric0 run its
//! algorithms (`csrilu0_amd`, `csric0_amd`, `bsrilu0_amd`, `bsric0_amd` of `cu/prec.cu`, with its rounding) over
//! its analyses (`trm`, the lower triangle's level-scheduled row map and diagonal positions, kept in the
//! `rocsparse_mat_info` beside the triangular solves' and shared with them under the reuse policy in rocSPARSE's
//! orders), each analysis resetting the family's zero pivot to its structural one, each factorization adding the
//! pivots it meets in the caller's buffer. The numeric boost (one per info, as rocSPARSE's) keeps the pointers it
//! is given, read at factorization in its pointer mode.
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::entry::{routine, traced};
use crate::kernels;
use crate::pivot::*;
use crate::solve;
use crate::trm;
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csrilu0_zero_pivot => [rocsparse_csrilu0_zero_pivot]: Traced,
    csrilu0_singular_pivot => [rocsparse_csrilu0_singular_pivot]: Traced,
    csrilu0_set_tolerance => [rocsparse_csrilu0_set_tolerance]: Traced,
    csrilu0_get_tolerance => [rocsparse_csrilu0_get_tolerance]: Traced,
    csrilu0_clear => [rocsparse_csrilu0_clear]: Traced,
    csrilu0_numeric_boost => [rocsparse_scsrilu0_numeric_boost, rocsparse_dcsrilu0_numeric_boost,
        rocsparse_ccsrilu0_numeric_boost, rocsparse_zcsrilu0_numeric_boost],
    csrilu0_numeric_boost_d => [rocsparse_dscsrilu0_numeric_boost, rocsparse_dccsrilu0_numeric_boost],
    csrilu0_buffer_size => [rocsparse_scsrilu0_buffer_size, rocsparse_dcsrilu0_buffer_size,
        rocsparse_ccsrilu0_buffer_size, rocsparse_zcsrilu0_buffer_size],
    csrilu0_analysis => [rocsparse_scsrilu0_analysis, rocsparse_dcsrilu0_analysis, rocsparse_ccsrilu0_analysis,
        rocsparse_zcsrilu0_analysis],
    csrilu0 => [rocsparse_scsrilu0, rocsparse_dcsrilu0, rocsparse_ccsrilu0, rocsparse_zcsrilu0],
    csric0_zero_pivot => [rocsparse_csric0_zero_pivot]: Traced,
    csric0_singular_pivot => [rocsparse_csric0_singular_pivot]: Traced,
    csric0_set_tolerance => [rocsparse_csric0_set_tolerance]: Traced,
    csric0_get_tolerance => [rocsparse_csric0_get_tolerance]: Traced,
    csric0_clear => [rocsparse_csric0_clear]: Traced,
    csric0_buffer_size => [rocsparse_scsric0_buffer_size, rocsparse_dcsric0_buffer_size,
        rocsparse_ccsric0_buffer_size, rocsparse_zcsric0_buffer_size],
    csric0_analysis => [rocsparse_scsric0_analysis, rocsparse_dcsric0_analysis, rocsparse_ccsric0_analysis,
        rocsparse_zcsric0_analysis],
    csric0 => [rocsparse_scsric0, rocsparse_dcsric0, rocsparse_ccsric0, rocsparse_zcsric0],
    bsrilu0_zero_pivot => [rocsparse_bsrilu0_zero_pivot]: Traced,
    bsrilu0_clear => [rocsparse_bsrilu0_clear]: Traced,
    bsrilu0_numeric_boost => [rocsparse_sbsrilu0_numeric_boost, rocsparse_dbsrilu0_numeric_boost,
        rocsparse_cbsrilu0_numeric_boost, rocsparse_zbsrilu0_numeric_boost],
    bsrilu0_numeric_boost_d => [rocsparse_dsbsrilu0_numeric_boost, rocsparse_dcbsrilu0_numeric_boost],
    bsrilu0_buffer_size => [rocsparse_sbsrilu0_buffer_size, rocsparse_dbsrilu0_buffer_size,
        rocsparse_cbsrilu0_buffer_size, rocsparse_zbsrilu0_buffer_size],
    bsrilu0_analysis => [rocsparse_sbsrilu0_analysis, rocsparse_dbsrilu0_analysis, rocsparse_cbsrilu0_analysis,
        rocsparse_zbsrilu0_analysis],
    bsrilu0 => [rocsparse_sbsrilu0, rocsparse_dbsrilu0, rocsparse_cbsrilu0, rocsparse_zbsrilu0]: Traced,
    bsric0_zero_pivot => [rocsparse_bsric0_zero_pivot]: Traced,
    bsric0_clear => [rocsparse_bsric0_clear]: Traced,
    bsric0_buffer_size => [rocsparse_sbsric0_buffer_size, rocsparse_dbsric0_buffer_size,
        rocsparse_cbsric0_buffer_size, rocsparse_zbsric0_buffer_size],
    bsric0_analysis => [rocsparse_sbsric0_analysis, rocsparse_dbsric0_analysis, rocsparse_cbsric0_analysis,
        rocsparse_zbsric0_analysis],
    bsric0 => [rocsparse_sbsric0, rocsparse_dbsric0, rocsparse_cbsric0, rocsparse_zbsric0]: Traced,
);

/// The factorizations.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Fact {
    Ilu,
    Ic,
}

impl Fact {
    /// The family name of keys and pivots (`csrilu0`, `bsric0`, ...).
    pub(crate) fn fam(self, bsr: bool) -> &'static str {
        match (self, bsr) {
            (Fact::Ilu, false) => "csrilu0",
            (Fact::Ic, false) => "csric0",
            (Fact::Ilu, true) => "bsrilu0",
            (Fact::Ic, true) => "bsric0",
        }
    }
}

/// The matrix of a factorization, in BSR form (CSR as blocks of one value).
struct Mat<T> {
    bsr: bool,
    dir: rocsparse_direction,
    mb: i32,
    nnzb: i32,
    descr: MatDescr,
    val: *mut T,
    ptr: *const i32,
    ind: *const i32,
    bs: i32,
}

/// A numeric boost as `*_numeric_boost` defined it: pointers read in the pointer mode of the factorization, the
/// tolerance an `f64` or the real type of the values.
#[derive(Clone, Copy)]
pub(crate) struct Boost {
    pub tol: *const c_void,
    pub tol_f64: bool,
    pub val: *const c_void,
}

/// The key of the boost csrilu0 and bsrilu0 share (rocSPARSE's `info->boost_*`): outside the families' prefixes,
/// so their clears keep it, as rocSPARSE's do.
pub(crate) const BOOST: &str = "boost";

/// `ROCSPARSE_CHECKARG_HANDLE(0, handle)`, then the handle.
macro_rules! handle {
    ($h:ident) => {{
        checkarg_handle!(0, $h);
        // SAFETY: the API's contract.
        unsafe { Handle::get($h) }?
    }};
}

/// The checks of the descriptor at argument `ith`, as the families spell them: given, general, sorted.
///
/// # Safety
/// `descr` is null or a valid descriptor.
unsafe fn descr_checks(ith: i32, descr: rocsparse_mat_descr) -> Result<MatDescr> {
    use rocsparse_matrix_type_::rocsparse_matrix_type_general as GENERAL;
    use rocsparse_storage_mode_::rocsparse_storage_mode_sorted as SORTED;
    checkarg_pointer!(ith, descr);
    // SAFETY: the caller's.
    let d = *unsafe { MatDescr::get(descr) }?;
    checkarg!(ith, descr, "(descr->type != rocsparse_matrix_type_general)", d.mtype != GENERAL, NOT_IMPLEMENTED);
    let sorted = d.storage != SORTED;
    checkarg!(ith, descr, "(descr->storage_mode != rocsparse_storage_mode_sorted)", sorted, REQUIRES_SORTED_STORAGE);
    Ok(d)
}

/// csrilu0's and csric0's checks of the matrix after `m`'s (arguments 2 to 6), gathering it.
///
/// # Safety
/// `descr` is null or a valid descriptor.
unsafe fn csr_checks<T>(
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
) -> Result<Mat<T>> {
    checkarg_size!(2, nnz);
    // SAFETY: the caller's.
    let descr = unsafe { descr_checks(3, descr) }?;
    checkarg_array!(4, nnz, csr_val);
    checkarg_array!(5, m, csr_row_ptr);
    checkarg_array!(6, nnz, csr_col_ind);
    let (val, ptr, ind) = (csr_val as *mut T, csr_row_ptr, csr_col_ind);
    Ok(Mat { bsr: false, dir: ROW, mb: m, nnzb: nnz, descr, val, ptr, ind, bs: 1 })
}

/// bsrilu0's and bsric0's checks of the matrix (arguments 1 to 8), gathering it.
///
/// # Safety
/// `descr` is null or a valid descriptor.
unsafe fn bsr_checks<T>(
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
) -> Result<Mat<T>> {
    checkarg_enum!(1, dir, dir > rocsparse_direction_::rocsparse_direction_column);
    checkarg_size!(2, mb);
    checkarg_size!(3, nnzb);
    // SAFETY: the caller's.
    let descr = unsafe { descr_checks(4, descr) }?;
    checkarg_array!(5, nnzb, bsr_val);
    checkarg_array!(6, mb, bsr_row_ptr);
    checkarg_array!(7, nnzb, bsr_col_ind);
    checkarg_size!(8, block_dim);
    checkarg!(8, block_dim, "(block_dim == 0)", block_dim == 0, INVALID_SIZE);
    let (val, ptr, ind, bs) = (bsr_val as *mut T, bsr_row_ptr, bsr_col_ind, block_dim);
    Ok(Mat { bsr: true, dir, mb, nnzb, descr, val, ptr, ind, bs })
}

/// Whether an analysis policy is not one of rocSPARSE's (`ROCSPARSE_CHECKARG_ENUM`).
fn bad_analysis(a: rocsparse_analysis_policy) -> bool {
    a > rocsparse_analysis_policy_::rocsparse_analysis_policy_force
}

/// Whether a solve policy is not one of rocSPARSE's (`ROCSPARSE_CHECKARG_ENUM`): `auto` is its only one.
fn bad_solve(p: rocsparse_solve_policy) -> bool {
    p != rocsparse_solve_policy_::rocsparse_solve_policy_auto
}

const NONE: rocsparse_operation = rocsparse_operation_::rocsparse_operation_none;
const TRANS: rocsparse_operation = rocsparse_operation_::rocsparse_operation_transpose;
const LOWER: rocsparse_fill_mode = rocsparse_fill_mode_::rocsparse_fill_mode_lower;
const UPPER: rocsparse_fill_mode = rocsparse_fill_mode_::rocsparse_fill_mode_upper;

/// The analyses a factorization's analysis takes under the reuse policy, in rocSPARSE's order
/// (rocsparse_csrilu0_analysis.cpp:44-80, rocsparse_csric0.cpp:93-125, rocsparse_bsrilu0.cpp:214-228,
/// rocsparse_bsric0.cpp:168-181).
fn reuse_order(f: Fact, bsr: bool) -> Vec<(&'static str, rocsparse_operation, rocsparse_fill_mode)> {
    let (own, other) = (f.fam(bsr), if f == Fact::Ilu { Fact::Ic } else { Fact::Ilu }.fam(bsr));
    let mut v = vec![(own, NONE, LOWER), (other, NONE, LOWER)];
    if bsr {
        v.push(("bsrsv", NONE, LOWER));
    } else {
        v.extend([("csrsv", NONE, LOWER), ("csrsm", NONE, LOWER), ("csrsv", TRANS, UPPER), ("csrsm", TRANS, UPPER)]);
    }
    v
}

/// The bytes of a factorization's buffer: csrsv's for its (block) structure, as rocSPARSE sizes it.
fn fact_bytes<T: Scalar>(a: &Mat<T>) -> usize {
    solve::csrsv_bytes::<T>(a.mb as i64, a.nnzb as i64, NONE)
}

/// A factorization's analysis (`csrilu0_analysis_core` and its kin): with the reuse policy the first analysis of
/// `reuse_order` becomes the family's; else the lower triangle of `a`'s (block) structure is analysed in the
/// caller's buffer, the family's zero pivot reset to the first (block) row missing its diagonal, which csrilu0 and
/// csric0 copy to their singular pivot.
fn analyse<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    f: Fact,
    a: &Mat<T>,
    policy: rocsparse_analysis_policy,
    temp: *mut c_void,
) -> Result {
    let fam = f.fam(a.bsr);
    let pat = solve::pat32(a.mb, a.nnzb, a.ptr, a.ind, a.descr.base);
    let reuse = policy == rocsparse_analysis_policy_::rocsparse_analysis_policy_reuse;
    let order = reuse_order(f, a.bsr);
    // A new analysis is rocSPARSE's trm_analysis (rocsparse_csrsv_analysis_impl.cpp; its range opened by
    // analyse_fact), thrown out of on failure.
    let made = solve::analyse_fact(h, info, fam, &order, &pat, &a.descr, reuse, temp)?;
    if made && !a.bsr {
        let p = trm::pivot(h, info, fam, false)?.ptr();
        // SAFETY: `p` holds the zero and the singular pivot.
        copy(h.stream, unsafe { p.add(1) }.cast(), p.cast(), 4)?;
    }
    Ok(())
}

/// The boost's parameters as the kernels take them: enabled, the tolerance's pointer (device pointer mode), whether
/// it is a float, its host value, the value's pointer (device pointer mode) and host value.
fn boost_args<T: Scalar>(h: &Handle, info: &MatInfo) -> (i32, *const c_void, i32, f64, *const T, T) {
    let Some(b) = info.slot::<Boost>(BOOST) else { return (0, std::ptr::null(), 0, 0.0, std::ptr::null(), T::zero()) };
    let f32tol = (!b.tol_f64 && size_of::<T::Real>() == 4) as i32;
    if h.device_scalars() {
        return (1, b.tol, f32tol, 0.0, b.val.cast(), T::zero());
    }
    // SAFETY: host values the boost's caller keeps, rocSPARSE's contract.
    let (tol, val) = unsafe {
        let tol = if f32tol != 0 { *b.tol.cast::<f32>() as f64 } else { *b.tol.cast::<f64>() };
        (tol, b.val.cast::<T>().read_unaligned())
    };
    (1, std::ptr::null(), f32tol, tol, std::ptr::null(), val)
}

/// Factors `a` in place by rocSPARSE's kernels with the family's analysis (`INVALID_POINTER` without one, which the
/// checks refuse first), the rows' flags in the caller's buffer after its first 256 bytes; the pivots add to the
/// analysis'. The block families launch in `bsrilu0_launcher` and `bsric0_launcher`, whose failures rocSPARSE
/// throws: `thrown` tells them apart.
fn factor<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    f: Fact,
    a: &Mat<T>,
    temp: *mut c_void,
    thrown: &std::cell::Cell<bool>,
) -> Result {
    let fam = f.fam(a.bsr);
    let t = trm::get(info, fam, NONE, LOWER).ok_or(INVALID_POINTER)?;
    let piv = trm::pivot(h, info, fam, false)?;
    let m = a.mb;
    // SAFETY: the buffer holds `fact_bytes`, the API's contract.
    let done = unsafe { temp.cast::<u8>().add(256) }.cast::<i32>();
    memset(h.stream, done.cast(), 0, 4 * m as usize)?;
    let (base, d, p, v) = (a.descr.base as i32, t.diag_ind.as_ptr::<i32>(), piv.ptr(), a.val);
    let (ptr, ind, map) = (a.ptr, a.ind, t.row_map.as_ptr::<i32>());
    let threads = 32 * m as u64;
    match (f, a.bsr) {
        (Fact::Ic, false) => {
            // gfx950's hash kernels take rows of up to 1024 entries, the binary-search one longer rows.
            let (tol, bins) = (info.ic0_tol, (t.max_nnz > 1024) as i32);
            let args = args![m, ptr, ind, v, d, done, p, tol, base, bins];
            // SAFETY: the matrix holds what `m` says; `d` m values, `done` m flags, `p` two pivots.
            unsafe { h.launch(&kernels::prec, &format!("csric0_amd_{}", T::T), threads, &args) }
        }
        (Fact::Ilu, false) => {
            let tol = info.ilu0_tol;
            let (boost, btp, btf32, bth, bvp, bvh) = boost_args::<T>(h, info);
            let args = args![m, ptr, ind, v, d, done, p, tol, base, boost, btp, btf32, bth, bvp, bvh];
            // SAFETY: as above; the boost pointers are null or valid in the mode they are read in.
            unsafe { h.launch(&kernels::prec, &format!("csrilu0_amd_{}", T::T), threads, &args) }
        }
        (Fact::Ilu, true) => {
            let (bs, dir) = (a.bs, a.dir as i32);
            let (boost, btp, btf32, bth, bvp, bvh) = boost_args::<T>(h, info);
            let args = args![m, ptr, ind, v, bs, dir, d, map, done, p, base, boost, btp, btf32, bth, bvp, bvh];
            let shape = Shape { grid: (m as u32, 1, 1), block: (64, 1, 1), shared: 0 };
            let r = crate::entry::routine("bsrilu0_launcher", || {
                crate::debug::throwing(|| {
                    // SAFETY: the matrix holds what `m` and `bs` say; `d` and `map` m values, `done` m flags, `p` a
                    // pivot.
                    unsafe { h.launch_shape(&kernels::prec, &format!("bsrilu0_amd_{}", T::T), shape, &args) }
                })
            });
            thrown.set(r.is_err());
            r
        }
        (Fact::Ic, true) => {
            let (bs, dir) = (a.bs, a.dir as i32);
            // bsric0_launcher on a 64-lane GPU (rocsparse_bsric0.cpp:200-320).
            let mode = if bs > 32 || t.max_nnz > 128 { 2 } else { (bs > 8) as i32 };
            let args = args![m, ptr, ind, v, bs, dir, d, map, done, p, base, mode];
            let shape = Shape { grid: (m as u32, 1, 1), block: (64, 1, 1), shared: 0 };
            let r = crate::entry::routine("bsric0_launcher", || {
                crate::debug::throwing(|| {
                    // SAFETY: as above.
                    unsafe { h.launch_shape(&kernels::prec, &format!("bsric0_amd_{}", T::T), shape, &args) }
                })
            });
            thrown.set(r.is_err());
            r
        }
    }
}

/// Runs a descriptor-based IC0 or ILU0 through the same typed kernels as the legacy interfaces.
///
/// # Safety
/// The descriptor holds the validated CSR or BSR indices, `values` is the batch's device array, and `temp` holds
/// the stage workspace.
pub(crate) unsafe fn factor_matrix<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    fact: Fact,
    matrix: &SpMat,
    values: *mut T,
    analysis: Option<rocsparse_analysis_policy>,
    temp: *mut c_void,
) -> Result {
    let bsr = matrix.format == rocsparse_format_::rocsparse_format_bsr;
    let a = Mat {
        bsr,
        dir: if bsr { matrix.block_dir } else { ROW },
        mb: matrix.rows as i32,
        nnzb: matrix.nnz as i32,
        descr: matrix.descr,
        val: values,
        ptr: matrix.row.cast(),
        ind: matrix.col.cast(),
        bs: if bsr { matrix.block_dim as i32 } else { 1 },
    };
    if let Some(policy) = analysis {
        analyse(h, info, fact, &a, policy, temp)
    } else {
        factor(h, info, fact, &a, temp, &std::cell::Cell::new(false))
    }
}

/// Computes the distinct numerical LDLT stage using the CSR IC0 analysis's row map and diagonal indices.
///
/// # Safety
/// The matrix, output diagonal and stage workspace must hold the validated device arrays.
pub(crate) unsafe fn ldlt_csr<T: Scalar>(
    h: &Handle,
    info: &mut MatInfo,
    matrix: &SpMat,
    values: *mut T,
    diagonal: *mut c_void,
    tol: f64,
    temp: *mut c_void,
) -> Result {
    let fam = Fact::Ic.fam(false);
    let t = trm::get(info, fam, NONE, LOWER).ok_or(INVALID_POINTER)?;
    let piv = trm::pivot(h, info, fam, false)?.ptr();
    let done = unsafe { temp.cast::<u8>().add(256) }.cast::<i32>();
    let m = matrix.rows as i32;
    memset(h.stream, done.cast(), 0, 4 * m as usize)?;
    let base = matrix.base as i32;
    let (map, positions) = (t.row_map.as_ptr::<i32>(), t.diag_ind.as_ptr::<i32>());
    unsafe {
        h.launch(
            &kernels::prec,
            &format!("csrildlt0_amd_{}", T::T),
            32 * m as u64,
            &args![m, matrix.row, matrix.col, values, diagonal, map, positions, done, piv, tol, base],
        )
    }
}

const ROW: rocsparse_direction = rocsparse_direction_::rocsparse_direction_row;

/// `csrsv_buffer_size_template` for the factorization of `a` (the size of its buffer), with its
/// `radix_sort_pairs_buffer_size` when there are rows.
fn csrsv_buffer_size<T: Scalar>(a: &Mat<T>, buffer_size: *mut usize) -> Result {
    routine("csrsv_buffer_size_template", || {
        if a.mb > 0 {
            routine("radix_sort_pairs_buffer_size", || ());
        }
        // SAFETY: a host pointer, the API's contract.
        unsafe { buffer_size.write(fact_bytes(a)) };
        Ok(())
    })
}

/// A block factorization run as rocSPARSE's C function runs its template: a failure its launcher threw traced as
/// `RETURN_ROCSPARSE_EXCEPTION` traces it, any other as `RETURN_IF_ROCSPARSE_ERROR`.
fn thrown_or_traced(r: Result, thrown: bool) -> Result {
    match r {
        Err(s) if thrown => {
            if let Some(f) = crate::entry::function() {
                crate::debug::error_trace(f, s, "exception detected", file!(), line!());
            }
            Err(s)
        }
        r => traced(r),
    }
}

// --- csrilu0 (rocsparse_csrilu0_buffer_size.cpp, rocsparse_csrilu0_analysis.cpp, rocsparse_csrilu0.cpp) ---

unsafe fn csrilu0_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    routine("csrilu0_buffer_size_impl", || {
        let a = traced(routine("csrilu0_buffer_size_checkarg", || {
            handle!(handle);
            checkarg_size!(1, m);
            routine("csrilu0_buffer_size_quickreturn", || ());
            // SAFETY: the API's contract.
            let a = unsafe { csr_checks(m, nnz, descr, csr_val, csr_row_ptr, csr_col_ind) }?;
            checkarg_pointer!(7, info);
            checkarg_pointer!(8, buffer_size);
            Ok(a)
        }))?;
        traced(routine("csrilu0_buffer_size_core", || traced(csrsv_buffer_size(&a, buffer_size))))
    })
}

unsafe fn csrilu0_analysis<T: Scalar>(
    handle: rocsparse_handle,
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
    routine("csrilu0_analysis_impl", || {
        let checked = traced(routine("csrilu0_analysis_checkarg", || {
            let h = handle!(handle);
            checkarg_size!(1, m);
            // SAFETY: the API's contract.
            let a = unsafe { csr_checks(m, nnz, descr, csr_val, csr_row_ptr, csr_col_ind) }?;
            checkarg_pointer!(7, info);
            checkarg_enum!(8, analysis, bad_analysis(analysis));
            checkarg_enum!(9, solve, bad_solve(solve));
            checkarg_array!(10, m, temp_buffer);
            checkarg!(9, solve, "(solve != rocsparse_solve_policy_auto)", bad_solve(solve), INVALID_VALUE);
            if routine("csrilu0_analysis_quickreturn", || m == 0) {
                return Ok(None);
            }
            Ok(Some((h, a)))
        }))?;
        let Some((h, a)) = checked else { return Ok(()) };
        // SAFETY: the API's contract (checked not null).
        let info = unsafe { MatInfo::get(info) }?;
        traced(routine("csrilu0_analysis_core", || analyse(h, info, Fact::Ilu, &a, analysis, temp_buffer)))
    })
}

unsafe fn csrilu0<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *mut T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("csrilu0_template", || {
        let checked = traced(routine("csrilu0_checkarg", || {
            let h = handle!(handle);
            checkarg_size!(1, m);
            if routine("csrilu0_quickreturn", || m == 0) {
                return Ok(None);
            }
            // SAFETY: the API's contract.
            let a = unsafe { csr_checks(m, nnz, descr, csr_val, csr_row_ptr, csr_col_ind) }?;
            checkarg_pointer!(7, info);
            checkarg_enum!(8, policy, bad_solve(policy));
            checkarg_array!(9, m, temp_buffer);
            // SAFETY: the API's contract (checked not null).
            let info = unsafe { MatInfo::get(info) }?;
            let trm = trm::get(info, "csrilu0", NONE, LOWER);
            checkarg!(7, info, "(trm == nullptr)", trm.is_none(), INVALID_POINTER);
            Ok(Some((h, a, info)))
        }))?;
        let Some((h, a, info)) = checked else { return Ok(()) };
        let thrown = std::cell::Cell::new(false);
        traced(routine("csrilu0_core", || {
            traced(routine("csrilu0_dispatch", || factor(h, info, Fact::Ilu, &a, temp_buffer, &thrown)))
        }))
    })
}

/// A family's `*_zero_pivot`: its zero pivot, `ZERO_PIVOT` returned as it is and other failures traced.
unsafe fn zero_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
    fam: &str,
) -> Result {
    checkarg_handle!(0, handle);
    checkarg_pointer!(1, info);
    checkarg_pointer!(2, position);
    // SAFETY: the API's contract.
    match unsafe { report(handle, info, position, &format!("{fam}:pivot"), false) } {
        Err(ZERO_PIVOT) => Err(ZERO_PIVOT),
        r => traced(r),
    }
}

/// A family's `*_singular_pivot`: the smallest of its zero and singular pivots, success either way.
unsafe fn singular_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
    fam: &str,
) -> Result {
    checkarg_handle!(0, handle);
    checkarg_pointer!(1, info);
    checkarg_pointer!(2, position);
    // SAFETY: the API's contract.
    traced(unsafe { report(handle, info, position, &format!("{fam}:pivot"), true) })
}

/// A family's `*_clear`.
unsafe fn clear(handle: rocsparse_handle, info: rocsparse_mat_info, fam: &str) -> Result {
    handle!(handle);
    checkarg_pointer!(1, info);
    // SAFETY: the API's contract.
    trm::clear(unsafe { MatInfo::get(info) }?, fam);
    Ok(())
}

unsafe fn csrilu0_zero_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { zero_pivot(handle, info, position, "csrilu0") }
}

unsafe fn csrilu0_singular_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { singular_pivot(handle, info, position, "csrilu0") }
}

unsafe fn csrilu0_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { clear(handle, info, "csrilu0") }
}

unsafe fn csrilu0_set_tolerance(handle: rocsparse_handle, info: rocsparse_mat_info, tol: f64) -> Result {
    handle!(handle);
    checkarg_pointer!(1, info);
    checkarg!(2, tol, "(tol < 0)", tol < 0.0, INVALID_VALUE);
    // SAFETY: the API's contract.
    unsafe { MatInfo::get(info) }?.ilu0_tol = tol;
    Ok(())
}

unsafe fn csrilu0_get_tolerance(handle: rocsparse_handle, info: rocsparse_mat_info, tol: *mut f64) -> Result {
    handle!(handle);
    checkarg_pointer!(1, info);
    checkarg_pointer!(2, tol);
    // SAFETY: the API's contract; a host pointer.
    unsafe { tol.write(MatInfo::get(info)?.ilu0_tol) };
    Ok(())
}

/// `csrilu0_numeric_boost_template` or `bsrilu0_numeric_boost_template` (`name`): defines (or with `enable_boost`
/// 0 removes) the numeric boost of `info`, csrilu0's and bsrilu0's.
unsafe fn boost<T: Scalar>(
    name: &'static str,
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable_boost: i32,
    boost_tol: *const c_void,
    tol_f64: bool,
    boost_val: *const T,
) -> Result {
    routine(name, || {
        handle!(handle);
        checkarg_pointer!(1, info);
        // SAFETY: the API's contract.
        let info = unsafe { MatInfo::get(info) }?;
        info.slots.remove(BOOST);
        if enable_boost != 0 {
            checkarg_pointer!(3, boost_tol);
            checkarg_pointer!(4, boost_val);
            info.set(BOOST, Boost { tol: boost_tol, tol_f64, val: boost_val.cast() });
        }
        Ok(())
    })
}

unsafe fn csrilu0_numeric_boost<T: Scalar>(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable_boost: i32,
    boost_tol: *const T::Real,
    boost_val: *const T,
) -> Result {
    let name = "csrilu0_numeric_boost_template";
    // SAFETY: the API's contract.
    unsafe { boost(name, handle, info, enable_boost, boost_tol.cast(), false, boost_val) }
}

unsafe fn csrilu0_numeric_boost_d<T: Scalar>(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable_boost: i32,
    boost_tol: *const f64,
    boost_val: *const T,
) -> Result {
    let name = "csrilu0_numeric_boost_template";
    // SAFETY: the API's contract.
    unsafe { boost(name, handle, info, enable_boost, boost_tol.cast(), true, boost_val) }
}

// --- csric0 (rocsparse_csric0.cpp) ---

unsafe fn csric0_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    routine("csric0_buffer_size_impl", || {
        handle!(handle);
        checkarg_size!(1, m);
        // SAFETY: the API's contract.
        let a = unsafe { csr_checks(m, nnz, descr, csr_val, csr_row_ptr, csr_col_ind) }?;
        checkarg_pointer!(7, info);
        checkarg_pointer!(8, buffer_size);
        traced(routine("csric0_buffer_size_template", || traced(csrsv_buffer_size(&a, buffer_size))))
    })
}

unsafe fn csric0_analysis<T: Scalar>(
    handle: rocsparse_handle,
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
    routine("csric0_analysis_template", || {
        let h = handle!(handle);
        checkarg_size!(1, m);
        // SAFETY: the API's contract.
        let a = unsafe { csr_checks(m, nnz, descr, csr_val, csr_row_ptr, csr_col_ind) }?;
        checkarg_pointer!(7, info);
        checkarg_enum!(8, analysis, bad_analysis(analysis));
        checkarg_enum!(9, solve, bad_solve(solve));
        checkarg!(9, solve, "(solve != rocsparse_solve_policy_auto)", bad_solve(solve), INVALID_VALUE);
        checkarg_array!(10, m, temp_buffer);
        if m == 0 {
            return Ok(());
        }
        // SAFETY: the API's contract (checked not null).
        let info = unsafe { MatInfo::get(info) }?;
        analyse(h, info, Fact::Ic, &a, analysis, temp_buffer)
    })
}

unsafe fn csric0<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *mut T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    routine("csric0_template", || {
        let h = handle!(handle);
        checkarg_size!(1, m);
        // SAFETY: the API's contract.
        let a = unsafe { csr_checks(m, nnz, descr, csr_val, csr_row_ptr, csr_col_ind) }?;
        checkarg_pointer!(7, info);
        checkarg_enum!(8, policy, bad_solve(policy));
        checkarg_array!(9, m, temp_buffer);
        // SAFETY: the API's contract (checked not null).
        let info = unsafe { MatInfo::get(info) }?;
        let trm_info = trm::get(info, "csric0", NONE, LOWER);
        checkarg!(7, info, "((m > 0) && (trm_info == nullptr))", m > 0 && trm_info.is_none(), INVALID_POINTER);
        if m == 0 {
            return Ok(());
        }
        factor(h, info, Fact::Ic, &a, temp_buffer, &std::cell::Cell::new(false))
    })
}

unsafe fn csric0_zero_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { zero_pivot(handle, info, position, "csric0") }
}

unsafe fn csric0_singular_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { singular_pivot(handle, info, position, "csric0") }
}

unsafe fn csric0_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { clear(handle, info, "csric0") }
}

/// csric0's tolerance functions check without logging (plain `if`s in rocsparse_csric0.cpp).
unsafe fn csric0_set_tolerance(handle: rocsparse_handle, info: rocsparse_mat_info, tol: f64) -> Result {
    if handle.is_null() {
        return Err(INVALID_HANDLE);
    }
    if info.is_null() {
        return Err(INVALID_POINTER);
    }
    if tol < 0.0 {
        return Err(INVALID_VALUE);
    }
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    unsafe { MatInfo::get(info) }?.ic0_tol = tol;
    Ok(())
}

unsafe fn csric0_get_tolerance(handle: rocsparse_handle, info: rocsparse_mat_info, tol: *mut f64) -> Result {
    if handle.is_null() {
        return Err(INVALID_HANDLE);
    }
    if info.is_null() || tol.is_null() {
        return Err(INVALID_POINTER);
    }
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract; a host pointer.
    unsafe { tol.write(MatInfo::get(info)?.ic0_tol) };
    Ok(())
}

// --- bsrilu0 and bsric0 (rocsparse_bsrilu0.cpp, rocsparse_bsric0.cpp) ---

/// The functions of a block family.
macro_rules! bsr_family {
    ($fam:literal, $fact:expr, $buffer_size:ident, $analysis:ident, $factor:ident, $zero_pivot:ident, $clear:ident,
     $bs_impl:literal, $bs_template:literal, $analysis_template:literal, $template:literal) => {
        unsafe fn $buffer_size<T: Scalar>(
            handle: rocsparse_handle,
            dir: rocsparse_direction,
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
            routine($bs_impl, || {
                handle!(handle);
                // SAFETY: the API's contract.
                let a = unsafe { bsr_checks(dir, mb, nnzb, descr, bsr_val, bsr_row_ptr, bsr_col_ind, block_dim) }?;
                checkarg_pointer!(9, info);
                checkarg_pointer!(10, buffer_size);
                traced(routine($bs_template, || traced(csrsv_buffer_size(&a, buffer_size))))
            })
        }

        unsafe fn $analysis<T: Scalar>(
            handle: rocsparse_handle,
            dir: rocsparse_direction,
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
            routine($analysis_template, || {
                let h = handle!(handle);
                // SAFETY: the API's contract.
                let a = unsafe { bsr_checks(dir, mb, nnzb, descr, bsr_val, bsr_row_ptr, bsr_col_ind, block_dim) }?;
                checkarg_pointer!(9, info);
                checkarg_enum!(10, analysis, bad_analysis(analysis));
                checkarg_enum!(11, solve, bad_solve(solve));
                checkarg_array!(12, mb, temp_buffer);
                if mb == 0 {
                    return Ok(());
                }
                // SAFETY: the API's contract (checked not null).
                let info = unsafe { MatInfo::get(info) }?;
                analyse(h, info, $fact, &a, analysis, temp_buffer)
            })
        }

        unsafe fn $factor<T: Scalar>(
            handle: rocsparse_handle,
            dir: rocsparse_direction,
            mb: rocsparse_int,
            nnzb: rocsparse_int,
            descr: rocsparse_mat_descr,
            bsr_val: *mut T,
            bsr_row_ptr: *const rocsparse_int,
            bsr_col_ind: *const rocsparse_int,
            block_dim: rocsparse_int,
            info: rocsparse_mat_info,
            policy: rocsparse_solve_policy,
            temp_buffer: *mut c_void,
        ) -> Result {
            let thrown = std::cell::Cell::new(false);
            let r = routine($template, || {
                let h = handle!(handle);
                // SAFETY: the API's contract.
                let a = unsafe { bsr_checks(dir, mb, nnzb, descr, bsr_val, bsr_row_ptr, bsr_col_ind, block_dim) }?;
                checkarg_pointer!(9, info);
                checkarg_enum!(10, policy, bad_solve(policy));
                checkarg_array!(11, mb, temp_buffer);
                // SAFETY: the API's contract (checked not null).
                let info = unsafe { MatInfo::get(info) }?;
                let trm_info = trm::get(info, $fam, NONE, LOWER);
                let missing = mb > 0 && trm_info.is_none();
                checkarg!(9, info, "((mb > 0) && (trm_info == nullptr))", missing, INVALID_POINTER);
                if mb == 0 {
                    return Ok(());
                }
                factor(h, info, $fact, &a, temp_buffer, &thrown)
            });
            thrown_or_traced(r, thrown.get())
        }

        unsafe fn $zero_pivot(
            handle: rocsparse_handle,
            info: rocsparse_mat_info,
            position: *mut rocsparse_int,
        ) -> Result {
            // SAFETY: the API's contract.
            unsafe { zero_pivot(handle, info, position, $fam) }
        }

        unsafe fn $clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
            // SAFETY: the API's contract.
            unsafe { clear(handle, info, $fam) }
        }
    };
}

bsr_family!(
    "bsrilu0",
    Fact::Ilu,
    bsrilu0_buffer_size,
    bsrilu0_analysis,
    bsrilu0,
    bsrilu0_zero_pivot,
    bsrilu0_clear,
    "bsrilu0_buffer_size_impl",
    "bsrilu0_buffer_size_template",
    "bsrilu0_analysis_template",
    "bsrilu0_template"
);
bsr_family!(
    "bsric0",
    Fact::Ic,
    bsric0_buffer_size,
    bsric0_analysis,
    bsric0,
    bsric0_zero_pivot,
    bsric0_clear,
    "bsric0_buffer_size_impl",
    "bsric0_buffer_size_template",
    "bsric0_analysis_template",
    "bsric0_template"
);

unsafe fn bsrilu0_numeric_boost<T: Scalar>(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable_boost: i32,
    boost_tol: *const T::Real,
    boost_val: *const T,
) -> Result {
    let name = "bsrilu0_numeric_boost_template";
    // SAFETY: the API's contract.
    unsafe { boost(name, handle, info, enable_boost, boost_tol.cast(), false, boost_val) }
}

unsafe fn bsrilu0_numeric_boost_d<T: Scalar>(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable_boost: i32,
    boost_tol: *const f64,
    boost_val: *const T,
) -> Result {
    let name = "bsrilu0_numeric_boost_template";
    // SAFETY: the API's contract.
    unsafe { boost(name, handle, info, enable_boost, boost_tol.cast(), true, boost_val) }
}
