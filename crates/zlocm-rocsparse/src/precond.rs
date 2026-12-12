//! Incomplete factorizations: csrilu0, csric0, bsrilu0 and bsric0 forward to cuSPARSE's csrilu02, csric02,
//! bsrilu02 and bsric02 (BSR with blocks of one value as CSR), the analyses kept in the `rocsparse_mat_info` beside
//! the triangular solves' (rocALUTION analyses the factorization and both triangles' solves on one info). Pivots
//! are those cuSPARSE reports and zlocm's scans of the factored diagonal find (`pivot`): zero pivots, and for
//! csrilu0 and csric0 the singular pivots of rocSPARSE's tolerance. Numeric boosts keep the pointers they are given
//! and are read at factorization, as rocSPARSE reads them.
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::pivot::*;
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csrilu0_zero_pivot => [rocsparse_csrilu0_zero_pivot],
    csrilu0_singular_pivot => [rocsparse_csrilu0_singular_pivot],
    csrilu0_set_tolerance => [rocsparse_csrilu0_set_tolerance],
    csrilu0_get_tolerance => [rocsparse_csrilu0_get_tolerance],
    csrilu0_clear => [rocsparse_csrilu0_clear],
    csrilu0_numeric_boost => [rocsparse_scsrilu0_numeric_boost, rocsparse_dcsrilu0_numeric_boost,
        rocsparse_ccsrilu0_numeric_boost, rocsparse_zcsrilu0_numeric_boost],
    csrilu0_numeric_boost_d => [rocsparse_dscsrilu0_numeric_boost, rocsparse_dccsrilu0_numeric_boost],
    csrilu0_buffer_size => [rocsparse_scsrilu0_buffer_size, rocsparse_dcsrilu0_buffer_size,
        rocsparse_ccsrilu0_buffer_size, rocsparse_zcsrilu0_buffer_size],
    csrilu0_analysis => [rocsparse_scsrilu0_analysis, rocsparse_dcsrilu0_analysis, rocsparse_ccsrilu0_analysis,
        rocsparse_zcsrilu0_analysis],
    csrilu0 => [rocsparse_scsrilu0, rocsparse_dcsrilu0, rocsparse_ccsrilu0, rocsparse_zcsrilu0],
    csric0_zero_pivot => [rocsparse_csric0_zero_pivot],
    csric0_singular_pivot => [rocsparse_csric0_singular_pivot],
    csric0_set_tolerance => [rocsparse_csric0_set_tolerance],
    csric0_get_tolerance => [rocsparse_csric0_get_tolerance],
    csric0_clear => [rocsparse_csric0_clear],
    csric0_buffer_size => [rocsparse_scsric0_buffer_size, rocsparse_dcsric0_buffer_size,
        rocsparse_ccsric0_buffer_size, rocsparse_zcsric0_buffer_size],
    csric0_analysis => [rocsparse_scsric0_analysis, rocsparse_dcsric0_analysis, rocsparse_ccsric0_analysis,
        rocsparse_zcsric0_analysis],
    csric0 => [rocsparse_scsric0, rocsparse_dcsric0, rocsparse_ccsric0, rocsparse_zcsric0],
    bsrilu0_zero_pivot => [rocsparse_bsrilu0_zero_pivot],
    bsrilu0_clear => [rocsparse_bsrilu0_clear],
    bsrilu0_numeric_boost => [rocsparse_sbsrilu0_numeric_boost, rocsparse_dbsrilu0_numeric_boost,
        rocsparse_cbsrilu0_numeric_boost, rocsparse_zbsrilu0_numeric_boost],
    bsrilu0_numeric_boost_d => [rocsparse_dsbsrilu0_numeric_boost, rocsparse_dcbsrilu0_numeric_boost],
    bsrilu0_buffer_size => [rocsparse_sbsrilu0_buffer_size, rocsparse_dbsrilu0_buffer_size,
        rocsparse_cbsrilu0_buffer_size, rocsparse_zbsrilu0_buffer_size],
    bsrilu0_analysis => [rocsparse_sbsrilu0_analysis, rocsparse_dbsrilu0_analysis, rocsparse_cbsrilu0_analysis,
        rocsparse_zbsrilu0_analysis],
    bsrilu0 => [rocsparse_sbsrilu0, rocsparse_dbsrilu0, rocsparse_cbsrilu0, rocsparse_zbsrilu0],
    bsric0_zero_pivot => [rocsparse_bsric0_zero_pivot],
    bsric0_clear => [rocsparse_bsric0_clear],
    bsric0_buffer_size => [rocsparse_sbsric0_buffer_size, rocsparse_dbsric0_buffer_size,
        rocsparse_cbsric0_buffer_size, rocsparse_zbsric0_buffer_size],
    bsric0_analysis => [rocsparse_sbsric0_analysis, rocsparse_dbsric0_analysis, rocsparse_cbsric0_analysis,
        rocsparse_zbsric0_analysis],
    bsric0 => [rocsparse_sbsric0, rocsparse_dbsric0, rocsparse_cbsric0, rocsparse_zbsric0],
);

/// The factorizations.
#[derive(Clone, Copy, PartialEq)]
enum Fact {
    Ilu,
    Ic,
}

impl Fact {
    /// The family name of keys and pivots (`csrilu0`, `bsric0`, ...).
    fn fam(self, bsr: bool) -> &'static str {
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

/// A numeric boost as `*_numeric_boost` defined it: pointers in the pointer mode of the call, the tolerance an
/// `f64` or the real type of the values.
struct Boost {
    tol: *const c_void,
    tol_f64: bool,
    val: *const c_void,
    device: bool,
}

/// The key of a family's boost: outside the family's prefix, so its clear keeps it, as rocSPARSE's does.
fn boost_key(bsr: bool) -> &'static str {
    if bsr { "boost:bsrilu0" } else { "boost:csrilu0" }
}

/// Checks a factorization's arguments and gathers them.
///
/// # Safety
/// `descr` is null or a valid descriptor.
unsafe fn mat<T: Scalar>(
    bsr: bool,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    bs: rocsparse_int,
) -> Result<Mat<T>> {
    if bsr {
        check_dir(dir)?;
    }
    size!(mb, nnzb, bs);
    ensure!(bs > 0, INVALID_SIZE);
    // SAFETY: the caller's.
    let descr = *unsafe { MatDescr::get(descr) }?;
    ensure!(descr.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
    ensure!(descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    arr!(nnzb, val, ind);
    arr!(mb, ptr);
    Ok(Mat { bsr, dir, mb, nnzb, descr, val: val as *mut T, ptr, ind, bs })
}

/// What a factorization's analysis keeps: cuSPARSE's analysis and the sizes it was made for.
struct Factor {
    a: Analysis,
    dims: (i32, i32, i32),
}

/// cuSPARSE's analysis kind for the factorization of `a` (blocks of one value as CSR).
fn kind<T>(f: Fact, a: &Mat<T>) -> Kind {
    match (f, a.bs == 1) {
        (Fact::Ilu, true) => Kind::Csrilu02,
        (Fact::Ic, true) => Kind::Csric02,
        (Fact::Ilu, false) => Kind::Bsrilu02,
        (Fact::Ic, false) => Kind::Bsric02,
    }
}

/// Analyses `a` for the factorization `f`, replacing what `info` held, and records structural zero pivots.
fn analyse<T: Scalar>(h: &Handle, info: &mut MatInfo, f: Fact, a: &Mat<T>) -> Result<Rc<Factor>> {
    let fam = f.fam(a.bsr);
    let nh = h.nv()?;
    let d = crate::nv::MatDescr::general(a.descr.base)?;
    let (mb, nnzb, bs, dir) = (a.mb, a.nnzb, a.bs, crate::nv::dir(a.dir)?);
    let (v, p, c) = (a.val, a.ptr, a.ind);
    let k = kind(f, a);
    let an = Analysis::new(h, k, |i| {
        let mut n = 0i32;
        let n_ = &mut n;
        match k {
            Kind::Csrilu02 => tnv!(T, csrilu02_bufferSize(nh, mb, nnzb, d.0, v, p, c, i, n_)),
            Kind::Csric02 => tnv!(T, csric02_bufferSize(nh, mb, nnzb, d.0, v, p, c, i, n_)),
            Kind::Bsrilu02 => tnv!(T, bsrilu02_bufferSize(nh, dir, mb, nnzb, d.0, v, p, c, bs, i, n_)),
            _ => tnv!(T, bsric02_bufferSize(nh, dir, mb, nnzb, d.0, v, p, c, bs, i, n_)),
        }?;
        Ok(n as usize)
    })?;
    let (i, buf) = (an.info, an.buf());
    match k {
        Kind::Csrilu02 => tnv!(T, csrilu02_analysis(nh, mb, nnzb, d.0, v, p, c, i, USE_LEVEL, buf)),
        Kind::Csric02 => tnv!(T, csric02_analysis(nh, mb, nnzb, d.0, v, p, c, i, USE_LEVEL, buf)),
        Kind::Bsrilu02 => tnv!(T, bsrilu02_analysis(nh, dir, mb, nnzb, d.0, v, p, c, bs, i, USE_LEVEL, buf)),
        _ => tnv!(T, bsric02_analysis(nh, dir, mb, nnzb, d.0, v, p, c, bs, i, USE_LEVEL, buf)),
    }?;
    let key = format!("{fam}:analysis");
    info.set(&key, Factor { a: an, dims: (mb, nnzb, bs) });
    let piv = Pivot::of(h, info, &format!("{fam}:pivot"))?;
    piv.reset(h)?;
    scan(h, &piv, a, STRUCTURAL, 0.0)?;
    Ok(info.slot::<Factor>(&key).expect("just set"))
}

/// Scans the diagonal of `a` (blocks) for the pivots of `mode`.
fn scan<T: Scalar>(h: &Handle, piv: &Pivot, a: &Mat<T>, mode: u32, tol: f64) -> Result {
    let base = a.descr.base as i32;
    let val = if mode == STRUCTURAL { std::ptr::null() } else { a.val as *const T };
    if a.bs == 1 {
        piv.scan_csr(h, a.mb as i64, a.ptr, a.ind, val, base, mode, tol)
    } else {
        piv.scan_bsr(h, a.mb as i64, a.bs, a.ptr, a.ind, val, base, mode, tol)
    }
}

/// Factors `a` in place with the analysis `info` holds (made now when it holds none for these sizes), then finds
/// its pivots.
fn factor<T: Scalar>(h: &Handle, info: &mut MatInfo, f: Fact, a: &Mat<T>) -> Result {
    let fam = f.fam(a.bsr);
    let t = match info.slot::<Factor>(&format!("{fam}:analysis")) {
        Some(t) if t.dims == (a.mb, a.nnzb, a.bs) => t,
        _ => analyse(h, info, f, a)?,
    };
    let nh = h.nv()?;
    let lib = crate::nv::cusparse()?;
    let k = kind(f, a);
    let (i, buf) = (t.a.info, t.a.buf());
    // The boost, read now from where its pointers point.
    if f == Fact::Ilu {
        let (enable, mut tol, mut val) = match info.slot::<Boost>(boost_key(a.bsr)) {
            Some(b) => {
                let read = |p: *const c_void, n: usize| -> Result<Vec<u8>> {
                    if b.device {
                        download(h.stream, p.cast::<u8>(), n)
                    } else {
                        // SAFETY: host values the boost's caller keeps, rocSPARSE's contract.
                        Ok(unsafe { std::slice::from_raw_parts(p.cast::<u8>(), n) }.to_vec())
                    }
                };
                let tol = if b.tol_f64 {
                    f64::from_ne_bytes(read(b.tol, 8)?.try_into().expect("8 bytes"))
                } else if size_of::<T::Real>() == 4 {
                    f32::from_ne_bytes(read(b.tol, 4)?.try_into().expect("4 bytes")) as f64
                } else {
                    f64::from_ne_bytes(read(b.tol, 8)?.try_into().expect("8 bytes"))
                };
                let bytes = read(b.val, size_of::<T>())?;
                // SAFETY: `size_of::<T>()` bytes of a value of `T`.
                let val = unsafe { bytes.as_ptr().cast::<T>().read_unaligned() };
                (1, tol, val)
            }
            None => (0, 0.0, T::zero()),
        };
        crate::nv::nv!(cusparseSetPointerMode(nh, crate::nv::cusparsePointerMode_t::CUSPARSE_POINTER_MODE_HOST))?;
        let (tp, vp) = (&mut tol as *mut f64, &mut val as *mut T);
        let r = if k == Kind::Csrilu02 {
            tnv!(T, csrilu02_numericBoost(nh, i, enable, tp, vp))
        } else {
            tnv!(T, bsrilu02_numericBoost(nh, i, enable, tp, vp))
        };
        h.nv()?;
        r?;
    }
    let d = crate::nv::MatDescr::general(a.descr.base)?;
    let (mb, nnzb, bs, dir) = (a.mb, a.nnzb, a.bs, crate::nv::dir(a.dir)?);
    let (v, p, c) = (a.val, a.ptr, a.ind);
    match k {
        Kind::Csrilu02 => tnv!(T, csrilu02(nh, mb, nnzb, d.0, v, p, c, i, USE_LEVEL, buf)),
        Kind::Csric02 => tnv!(T, csric02(nh, mb, nnzb, d.0, v, p, c, i, USE_LEVEL, buf)),
        Kind::Bsrilu02 => tnv!(T, bsrilu02(nh, dir, mb, nnzb, d.0, v, p, c, bs, i, USE_LEVEL, buf)),
        _ => tnv!(T, bsric02(nh, dir, mb, nnzb, d.0, v, p, c, bs, i, USE_LEVEL, buf)),
    }?;
    // cuSPARSE's zero pivot (in the matrix's base), then zlocm's scan of the factored diagonal.
    let mut pos = -1i32;
    crate::nv::nv!(cusparseSetPointerMode(nh, crate::nv::cusparsePointerMode_t::CUSPARSE_POINTER_MODE_HOST))?;
    // SAFETY: an analysis object and a host position.
    let s = unsafe {
        match k {
            Kind::Csrilu02 => (lib.cusparseXcsrilu02_zeroPivot)(nh, i.cast(), &mut pos),
            Kind::Csric02 => (lib.cusparseXcsric02_zeroPivot)(nh, i.cast(), &mut pos),
            Kind::Bsrilu02 => (lib.cusparseXbsrilu02_zeroPivot)(nh, i.cast(), &mut pos),
            _ => (lib.cusparseXbsric02_zeroPivot)(nh, i.cast(), &mut pos),
        }
    };
    h.nv()?;
    if s != crate::nv::cusparseStatus_t::CUSPARSE_STATUS_ZERO_PIVOT {
        crate::nv::check(s)?;
    }
    let piv = Pivot::of(h, info, &format!("{fam}:pivot"))?;
    piv.reset(h)?;
    if s == crate::nv::cusparseStatus_t::CUSPARSE_STATUS_ZERO_PIVOT && pos >= 0 {
        upload(h.stream, piv.ptr(), &[pos])?;
    }
    let (mode, tol) = match (f, a.bsr) {
        (Fact::Ilu, false) => (STRUCTURAL | ZERO | NEAR, info.ilu0_tol),
        (Fact::Ic, false) => (STRUCTURAL | ZERO | CHOLESKY, info.ic0_tol),
        _ => (STRUCTURAL | ZERO, 0.0),
    };
    scan(h, &piv, a, mode, tol)
}

/// The arguments of the buffer-size, analysis and factorization functions of one family.
macro_rules! family {
    ($fam:literal, $fact:expr, $bsr:expr, $buffer_size:ident, $analysis:ident, $factor:ident, $zero_pivot:ident, $clear:ident) => {
        unsafe fn $buffer_size<T: Scalar>(
            handle: rocsparse_handle,
            dir: rocsparse_direction,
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
            // SAFETY: the API's contract.
            unsafe { mat($bsr, dir, mb, nnzb, descr, val, ptr, ind, bs) }?;
            ptr!(info, buffer_size);
            // SAFETY: a host pointer, the API's contract.
            unsafe { buffer_size.write(SMALL_BUFFER) };
            Ok(())
        }

        unsafe fn $analysis<T: Scalar>(
            handle: rocsparse_handle,
            dir: rocsparse_direction,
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
            // SAFETY: the API's contract.
            let a = unsafe { mat($bsr, dir, mb, nnzb, descr, val, ptr, ind, bs) }?;
            // SAFETY: the API's contract.
            let info = unsafe { MatInfo::get(info) }?;
            check_policy(Some(analysis), solve)?;
            ptr!(temp_buffer);
            if mb == 0 {
                return Ok(());
            }
            analyse(h, info, $fact, &a).map(|_| ())
        }

        unsafe fn $factor<T: Scalar>(
            handle: rocsparse_handle,
            dir: rocsparse_direction,
            mb: rocsparse_int,
            nnzb: rocsparse_int,
            descr: rocsparse_mat_descr,
            val: *mut T,
            ptr: *const rocsparse_int,
            ind: *const rocsparse_int,
            bs: rocsparse_int,
            info: rocsparse_mat_info,
            policy: rocsparse_solve_policy,
            temp_buffer: *mut c_void,
        ) -> Result {
            // SAFETY: the API's contract.
            let h = unsafe { Handle::get(handle) }?;
            // SAFETY: the API's contract.
            let a = unsafe { mat($bsr, dir, mb, nnzb, descr, val, ptr, ind, bs) }?;
            // SAFETY: the API's contract.
            let info = unsafe { MatInfo::get(info) }?;
            check_policy(None, policy)?;
            ptr!(temp_buffer);
            if mb == 0 {
                return Ok(());
            }
            factor(h, info, $fact, &a)
        }

        unsafe fn $zero_pivot(
            handle: rocsparse_handle,
            info: rocsparse_mat_info,
            position: *mut rocsparse_int,
        ) -> Result {
            // SAFETY: the API's contract.
            unsafe { report(handle, info, position, concat!($fam, ":pivot"), false) }
        }

        unsafe fn $clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
            // SAFETY: the API's contract.
            unsafe { Handle::get(handle) }?;
            // SAFETY: the API's contract.
            unsafe { MatInfo::get(info) }?.clear(concat!($fam, ":"));
            Ok(())
        }
    };
}

family!("bsrilu0", Fact::Ilu, true, bsrilu0_buffer_size, bsrilu0_analysis, bsrilu0, bsrilu0_zero_pivot, bsrilu0_clear);
family!("bsric0", Fact::Ic, true, bsric0_buffer_size, bsric0_analysis, bsric0, bsric0_zero_pivot, bsric0_clear);
family!(
    "csrilu0",
    Fact::Ilu,
    false,
    csrilu0_buffer_size_,
    csrilu0_analysis_,
    csrilu0_,
    csrilu0_zero_pivot_,
    csrilu0_clear_
);
family!("csric0", Fact::Ic, false, csric0_buffer_size_, csric0_analysis_, csric0_, csric0_zero_pivot_, csric0_clear_);

const ROW: rocsparse_direction = rocsparse_direction_::rocsparse_direction_row;

unsafe fn csrilu0_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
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
    unsafe { csrilu0_buffer_size_(handle, ROW, m, nnz, descr, val, ptr, ind, 1, info, buffer_size) }
}

unsafe fn csrilu0_analysis<T: Scalar>(
    handle: rocsparse_handle,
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
    unsafe { csrilu0_analysis_(handle, ROW, m, nnz, descr, val, ptr, ind, 1, info, analysis, solve, temp_buffer) }
}

unsafe fn csrilu0<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *mut T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { csrilu0_(handle, ROW, m, nnz, descr, val, ptr, ind, 1, info, policy, temp_buffer) }
}

unsafe fn csric0_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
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
    unsafe { csric0_buffer_size_(handle, ROW, m, nnz, descr, val, ptr, ind, 1, info, buffer_size) }
}

unsafe fn csric0_analysis<T: Scalar>(
    handle: rocsparse_handle,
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
    unsafe { csric0_analysis_(handle, ROW, m, nnz, descr, val, ptr, ind, 1, info, analysis, solve, temp_buffer) }
}

unsafe fn csric0<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *mut T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    policy: rocsparse_solve_policy,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { csric0_(handle, ROW, m, nnz, descr, val, ptr, ind, 1, info, policy, temp_buffer) }
}

unsafe fn csrilu0_zero_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { csrilu0_zero_pivot_(handle, info, position) }
}

unsafe fn csric0_zero_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { csric0_zero_pivot_(handle, info, position) }
}

/// The smallest zero or singular pivot; success either way.
unsafe fn csrilu0_singular_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { report(handle, info, position, "csrilu0:pivot", true) }
}

unsafe fn csric0_singular_pivot(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    position: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { report(handle, info, position, "csric0:pivot", true) }
}

unsafe fn csrilu0_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { csrilu0_clear_(handle, info) }
}

unsafe fn csric0_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { csric0_clear_(handle, info) }
}

/// Sets a tolerance of `info` (`INVALID_VALUE` when negative).
unsafe fn set_tol(handle: rocsparse_handle, info: rocsparse_mat_info, tol: f64, ic: bool) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    if tol < 0.0 {
        return Err(INVALID_VALUE);
    }
    *(if ic { &mut info.ic0_tol } else { &mut info.ilu0_tol }) = tol;
    Ok(())
}

/// Reads a tolerance of `info` to the host.
unsafe fn get_tol(handle: rocsparse_handle, info: rocsparse_mat_info, tol: *mut f64, ic: bool) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    ptr!(tol);
    // SAFETY: a host pointer, the API's contract.
    unsafe { tol.write(if ic { info.ic0_tol } else { info.ilu0_tol }) };
    Ok(())
}

unsafe fn csrilu0_set_tolerance(handle: rocsparse_handle, info: rocsparse_mat_info, tol: f64) -> Result {
    // SAFETY: the API's contract.
    unsafe { set_tol(handle, info, tol, false) }
}

unsafe fn csric0_set_tolerance(handle: rocsparse_handle, info: rocsparse_mat_info, tol: f64) -> Result {
    // SAFETY: the API's contract.
    unsafe { set_tol(handle, info, tol, true) }
}

unsafe fn csrilu0_get_tolerance(handle: rocsparse_handle, info: rocsparse_mat_info, tol: *mut f64) -> Result {
    // SAFETY: the API's contract.
    unsafe { get_tol(handle, info, tol, false) }
}

unsafe fn csric0_get_tolerance(handle: rocsparse_handle, info: rocsparse_mat_info, tol: *mut f64) -> Result {
    // SAFETY: the API's contract.
    unsafe { get_tol(handle, info, tol, true) }
}

/// Defines (or with `enable` 0 removes) the numeric boost of a family.
unsafe fn boost<T: Scalar>(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable: i32,
    tol: *const c_void,
    tol_f64: bool,
    val: *const T,
    bsr: bool,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    info.slots.remove(boost_key(bsr));
    if enable != 0 {
        ptr!(tol, val);
        let b = Boost { tol, tol_f64, val: val.cast(), device: h.device_scalars() };
        info.set(boost_key(bsr), b);
    }
    Ok(())
}

unsafe fn csrilu0_numeric_boost<T: Scalar>(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable: i32,
    tol: *const T::Real,
    val: *const T,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { boost(handle, info, enable, tol.cast(), false, val, false) }
}

unsafe fn csrilu0_numeric_boost_d<T: Scalar>(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable: i32,
    tol: *const f64,
    val: *const T,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { boost(handle, info, enable, tol.cast(), true, val, false) }
}

unsafe fn bsrilu0_numeric_boost<T: Scalar>(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable: i32,
    tol: *const T::Real,
    val: *const T,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { boost(handle, info, enable, tol.cast(), false, val, true) }
}

unsafe fn bsrilu0_numeric_boost_d<T: Scalar>(
    handle: rocsparse_handle,
    info: rocsparse_mat_info,
    enable: i32,
    tol: *const f64,
    val: *const T,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { boost(handle, info, enable, tol.cast(), true, val, true) }
}
