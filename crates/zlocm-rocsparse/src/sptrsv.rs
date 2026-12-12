//! The generic triangular solves: spsv, spsm, spitsv, and sptrsv and sptrsm with their descriptors, over the formats
//! and index types rocSPARSE takes: CSR, CSC and COO (and ELL for spsv and sptrsv, without an operation) with 32-
//! or 64-bit indices. Each solve runs the legacy CSR solves (`solve`) on the matrix as a CSR matrix with 32-bit
//! indices ([`csr32`]), their analyses kept in the matrix's info (sptrsv's and sptrsm's in the descriptor's) and
//! their zero pivots found; CSR and COO matrices past 32-bit sizes run cuSPARSE's SpSV and SpSM, analysed at each
//! solve, without pivots. Dense matrices are solved in compact column-major copies (op(B) gathered, the solution
//! scattered to C's order).
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::nv;
use crate::pivot::*;
use crate::solve;
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    spsv => [rocsparse_spsv],
    spsm => [rocsparse_spsm],
    spitsv => [rocsparse_spitsv],
    create_sptrsv_descr => [rocsparse_create_sptrsv_descr],
    destroy_sptrsv_descr => [rocsparse_destroy_sptrsv_descr],
    sptrsv_set_input => [rocsparse_sptrsv_set_input],
    sptrsv_get_output => [rocsparse_sptrsv_get_output],
    sptrsv_buffer_size => [rocsparse_sptrsv_buffer_size],
    sptrsv => [rocsparse_sptrsv],
    create_sptrsm_descr => [rocsparse_create_sptrsm_descr],
    destroy_sptrsm_descr => [rocsparse_destroy_sptrsm_descr],
    sptrsm_set_input => [rocsparse_sptrsm_set_input],
    sptrsm_get_output => [rocsparse_sptrsm_get_output],
    sptrsm_buffer_size => [rocsparse_sptrsm_buffer_size],
    sptrsm => [rocsparse_sptrsm],
);

/// Calls `$f::<T>` with T the value type of `dt` (`NOT_IMPLEMENTED` for others).
macro_rules! by_type {
    ($dt:expr, $f:ident($($a:expr),* $(,)?)) => {{
        use rocsparse_datatype_::*;
        match $dt {
            rocsparse_datatype_f32_r => $f::<f32>($($a),*),
            rocsparse_datatype_f64_r => $f::<f64>($($a),*),
            rocsparse_datatype_f32_c => $f::<rocsparse_float_complex>($($a),*),
            rocsparse_datatype_f64_c => $f::<rocsparse_double_complex>($($a),*),
            _ => Err(NOT_IMPLEMENTED),
        }
    }};
}

const I32: rocsparse_indextype = rocsparse_indextype_::rocsparse_indextype_i32;
const I64: rocsparse_indextype = rocsparse_indextype_::rocsparse_indextype_i64;
const NONE: rocsparse_operation = rocsparse_operation_::rocsparse_operation_none;

/// A dense right-hand side or solution: `rows` x `cols`, element (i, j) at `v + i * rs + j * cs`.
#[derive(Clone, Copy)]
struct Dense {
    v: *mut c_void,
    rows: i64,
    cols: i64,
    rs: i64,
    cs: i64,
}

impl Dense {
    fn of_mat(d: &DnMat, trans: rocsparse_operation) -> Self {
        let (rs, cs) = if d.order == rocsparse_order_::rocsparse_order_column { (1, d.ld) } else { (d.ld, 1) };
        if trans == NONE {
            Self { v: d.values, rows: d.rows, cols: d.cols, rs, cs }
        } else {
            Self { v: d.values, rows: d.cols, cols: d.rows, rs: cs, cs: rs }
        }
    }

    fn of_vec(d: &DnVec) -> Self {
        Self::of_vec_ptr(d.values, d.size)
    }

    fn of_vec_ptr(v: *mut c_void, n: i64) -> Self {
        Self { v, rows: n, cols: 1, rs: 1, cs: n }
    }
}

/// Copies `src` to `dst` (same shape), conjugating for `conj`.
fn dense_copy<T: Scalar>(h: &Handle, src: Dense, dst: Dense, conj: bool) -> Result {
    let (r, c) = (src.rows, src.cols);
    if r == 0 || c == 0 {
        return Ok(());
    }
    let (s, d) = (src.v as *const T, dst.v as *mut T);
    let args = args![r, c, s, src.rs, src.cs, d, dst.rs, dst.cs, conj as i32];
    // SAFETY: both hold the shape at their strides.
    unsafe { h.launch(&kernels::prec, &format!("dense_copy_{}", T::T), (r * c) as u64, &args) }
}

/// The stage of a solve.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Analysis,
    Compute,
}

/// A triangular matrix as the legacy CSR solves take it: its descriptor with the fill mode they see, the operation
/// they make, 32-bit offsets and indices, the values, and the copies these point into.
struct Csr32<T> {
    descr: MatDescr,
    op: rocsparse_operation,
    ptr: *const i32,
    ind: *const i32,
    val: *const T,
    nnz: i32,
    _keep: Vec<DevMem>,
}

/// The `n` indices of type `it` at `p` as 32-bit indices: `p` itself, or a narrowed copy kept in `keep`.
fn idx32(h: &Handle, p: *const c_void, it: rocsparse_indextype, n: i64, keep: &mut Vec<DevMem>) -> Result<*const i32> {
    match it {
        I32 => Ok(p.cast()),
        I64 => {
            let d = DevMem::new(h.stream, n.max(1) as usize * 4)?;
            let dst = d.as_ptr::<i32>();
            let src = p.cast::<i64>();
            // SAFETY: `p` holds `n` indices, the API's contract; `d` holds `n`.
            unsafe { h.launch(&kernels::prec, "narrow_idx", n as u64, &args![n, src, dst]) }?;
            keep.push(d);
            Ok(dst)
        }
        _ => Err(NOT_IMPLEMENTED),
    }
}

/// The name suffix of the kernels over index type `it`.
fn idx_name(it: rocsparse_indextype) -> Result<&'static str> {
    match it {
        I32 => Ok("i32"),
        I64 => Ok("i64"),
        _ => Err(NOT_IMPLEMENTED),
    }
}

/// `a` (CSR, CSC, COO sorted by row, or ELL with `ell`) for op(A) as a [`Csr32`]: CSC as the CSR of its transpose
/// (fill mode flipped, the operation swapped, the values conjugated for the conjugate transpose), COO with the
/// offsets of its rows, ELL as the entries of each row with a column in range. `NOT_IMPLEMENTED` for other formats,
/// for ELL with an operation, and for ELL and CSC past 32-bit sizes; `None` for CSR and COO past them, which
/// cuSPARSE's generic solves take.
fn csr32<T: Scalar>(h: &Handle, a: &SpMat, trans: rocsparse_operation, ell: bool) -> Result<Option<Csr32<T>>> {
    use rocsparse_format_::*;
    use rocsparse_operation_::*;
    let (m, nnz) = (a.rows, a.nnz);
    let fits = m < i32::MAX as i64 && nnz <= i32::MAX as i64;
    let mut keep = Vec::new();
    let base = a.base as i32;
    let (mut descr, mut op, mut val) = (a.descr, trans, a.val as *const T);
    let (ptr, ind, nnz) = match a.format {
        rocsparse_format_csr | rocsparse_format_coo if !fits => return Ok(None),
        rocsparse_format_csr => {
            (idx32(h, a.row, a.row_type, m + 1, &mut keep)?, idx32(h, a.col, a.col_type, nnz, &mut keep)?, nnz)
        }
        rocsparse_format_coo => {
            let d = DevMem::new(h.stream, (m + 1) as usize * 4)?;
            let (ptr, row) = (d.as_ptr::<i32>(), a.row.cast_const());
            let name = format!("coo_offsets_{}", idx_name(a.row_type)?);
            // SAFETY: the row indices hold `nnz` entries, the API's contract; `d` holds `m + 1`.
            unsafe { h.launch(&kernels::prec, &name, (m + 1) as u64, &args![m, nnz, row, base, ptr]) }?;
            keep.push(d);
            (ptr.cast_const(), idx32(h, a.col, a.col_type, nnz, &mut keep)?, nnz)
        }
        rocsparse_format_csc => {
            ensure!(fits, NOT_IMPLEMENTED);
            descr.fill ^= 1;
            op = if trans == rocsparse_operation_none {
                rocsparse_operation_transpose
            } else {
                rocsparse_operation_none
            };
            if trans == rocsparse_operation_conjugate_transpose && T::COMPLEX {
                let d = DevMem::new(h.stream, nnz.max(1) as usize * size_of::<T>())?;
                let (src, dst) = (Dense::of_vec_ptr(a.val, nnz), Dense::of_vec_ptr(d.as_ptr(), nnz));
                dense_copy::<T>(h, src, dst, true)?;
                val = d.as_ptr::<T>();
                keep.push(d);
            }
            (idx32(h, a.col, a.col_type, m + 1, &mut keep)?, idx32(h, a.row, a.row_type, nnz, &mut keep)?, nnz)
        }
        rocsparse_format_ell if ell => {
            ensure!(trans == rocsparse_operation_none, NOT_IMPLEMENTED);
            ensure!(fits, NOT_IMPLEMENTED);
            let (n, w, it) = (a.cols, a.ell_width, idx_name(a.col_type)?);
            let cnt = DevMem::new(h.stream, m.max(1) as usize * 4)?;
            let (eind, cp) = (a.col.cast_const(), cnt.as_ptr::<i32>());
            // SAFETY: the ELL indices hold `m * w` entries, the API's contract; `cnt` holds `m`.
            unsafe {
                h.launch(&kernels::prec, &format!("ell_counts_{it}"), m as u64, &args![m, n, w, eind, base, cp])
            }?;
            let mut offsets = Vec::with_capacity(m as usize + 1);
            let mut k = base;
            offsets.push(k);
            for c in download::<i32>(h.stream, cp, m as usize)? {
                k += c;
                offsets.push(k);
            }
            let total = (k - base) as i64;
            let p = DevMem::new(h.stream, (m + 1) as usize * 4)?;
            let i = DevMem::new(h.stream, total.max(1) as usize * 4)?;
            let v = DevMem::new(h.stream, total.max(1) as usize * size_of::<T>())?;
            let (pp, ip, vp, ev) = (p.as_ptr::<i32>(), i.as_ptr::<i32>(), v.as_ptr::<T>(), a.val.cast_const());
            upload(h.stream, pp, &offsets)?;
            let name = format!("ell_fill_{}_{it}", T::T);
            // SAFETY: the ELL arrays hold `m * w` entries, the API's contract; the CSR ones what `ell_counts` counted.
            unsafe { h.launch(&kernels::prec, &name, m as u64, &args![m, n, w, eind, ev, base, pp, ip, vp]) }?;
            val = vp;
            keep.extend([p, i, v]);
            (pp.cast_const(), ip.cast_const(), total)
        }
        _ => return Err(NOT_IMPLEMENTED),
    };
    Ok(Some(Csr32 { descr, op, ptr, ind, val, nnz: nnz as i32, _keep: keep }))
}

/// cuSPARSE's descriptor of a CSR or COO matrix with its fill mode and diagonal type.
fn nv_spmat<T: Scalar>(a: &SpMat) -> Result<nv::SpMat> {
    use rocsparse_format_::*;
    let mut d = std::ptr::null_mut();
    let (rt, ct) = (nv::index_type(a.row_type)?, nv::index_type(a.col_type)?);
    match a.format {
        rocsparse_format_csr => {
            nv::nv!(cusparseCreateCsr(&mut d, a.rows, a.cols, a.nnz, a.row, a.col, a.val, rt, ct, a.base, T::CUDA))?
        }
        rocsparse_format_coo => {
            nv::nv!(cusparseCreateCoo(&mut d, a.rows, a.cols, a.nnz, a.row, a.col, a.val, ct, a.base, T::CUDA))?
        }
        _ => return Err(NOT_IMPLEMENTED),
    }
    let m = nv::SpMat(d);
    let (mut fill, mut diag) = (a.descr.fill, a.descr.diag);
    let attr = |k, p: *mut u32| nv::nv!(cusparseSpMatSetAttribute(d, k, p.cast(), 4));
    attr(nv::cusparseSpMatAttribute_t::CUSPARSE_SPMAT_FILL_MODE, &mut fill)?;
    attr(nv::cusparseSpMatAttribute_t::CUSPARSE_SPMAT_DIAG_TYPE, &mut diag)?;
    Ok(m)
}

/// Solves op(A) X = alpha B, B and X `nrhs` (`None`: vectors) compact column-major columns of A's rows, or with
/// `stage` analysis only analyses. `info` keeps the legacy solves' analyses.
fn tri_solve<T: Scalar>(
    handle: rocsparse_handle,
    h: &Handle,
    a: &SpMat,
    info: &mut MatInfo,
    trans: rocsparse_operation,
    alpha: *const T,
    nrhs: Option<i64>,
    b: *const T,
    x: *mut T,
    stage: Stage,
    temp: *mut c_void,
) -> Result {
    ensure!(a.rows == a.cols, INVALID_SIZE);
    ensure!(a.data_type == T::DATATYPE, NOT_IMPLEMENTED);
    let m = a.rows;
    if m == 0 || nrhs == Some(0) {
        return Ok(());
    }
    if let Some(mut c) = csr32::<T>(h, a, trans, nrhs.is_none())? {
        let (t, ptr, ind, val, nnz) = (c.op, c.ptr, c.ind, c.val, c.nnz);
        let mi = m as i32;
        let dp = &mut c.descr as *mut MatDescr as rocsparse_mat_descr;
        let ip = info as *mut MatInfo as rocsparse_mat_info;
        let (pol, auto) = (rocsparse_analysis_policy_::rocsparse_analysis_policy_force, 0);
        // Analyses take no alpha; the legacy ones check it is there.
        let alpha_a = if alpha.is_null() { std::ptr::NonNull::<T>::dangling().as_ptr().cast_const() } else { alpha };
        // SAFETY: `dp` and `ip` point at a live descriptor and info, as the legacy functions take them.
        return unsafe {
            match (nrhs, stage) {
                (None, Stage::Analysis) => {
                    solve::csrsv_analysis(handle, t, mi, nnz, dp, val, ptr, ind, ip, pol, auto, temp)
                }
                (None, Stage::Compute) => {
                    solve::csrsv_solve(handle, t, mi, nnz, alpha, dp, val, ptr, ind, ip, b, x, auto, temp)
                }
                (Some(n), Stage::Analysis) => solve::csrsm_analysis(
                    handle, t, NONE, mi, n as i32, nnz, alpha_a, dp, val, ptr, ind, b, mi, ip, pol, auto, temp,
                ),
                (Some(n), Stage::Compute) => {
                    if b != x.cast_const() {
                        copy(h.stream, x.cast(), b.cast(), (m * n) as usize * size_of::<T>())?;
                    }
                    solve::csrsm_solve(
                        handle, t, NONE, mi, n as i32, nnz, alpha, dp, val, ptr, ind, x, mi, ip, auto, temp,
                    )
                }
            }
        };
    }
    // cuSPARSE's generic solves, analysed and run at the compute stage.
    if stage == Stage::Analysis {
        nv_spmat::<T>(a)?;
        return Ok(());
    }
    let mat = nv_spmat::<T>(a)?;
    let nh = h.nv()?;
    let op = crate::l23::nv_op::<T>(trans)?;
    let mut size = 0usize;
    match nrhs {
        None => {
            let (bv, xv) = (crate::l23::nv_vec(m, b)?, crate::l23::nv_vec(m, x)?);
            let mut d = std::ptr::null_mut();
            nv::nv!(cusparseSpSV_createDescr(&mut d))?;
            let alg = nv::cusparseSpSVAlg_t::CUSPARSE_SPSV_ALG_DEFAULT;
            let r = (|| {
                let al = alpha.cast::<c_void>();
                nv::nv!(cusparseSpSV_bufferSize(nh, op, al, mat.0, bv.0, xv.0, T::CUDA, alg, d, &mut size))?;
                let buf = DevMem::new(h.stream, size.max(1))?;
                let bp = buf.as_ptr::<c_void>();
                nv::nv!(cusparseSpSV_analysis(nh, op, al, mat.0, bv.0, xv.0, T::CUDA, alg, d, bp))?;
                nv::nv!(cusparseSpSV_solve(nh, op, al, mat.0, bv.0, xv.0, T::CUDA, alg, d))?;
                sync(h.stream)
            })();
            nv::nv!(cusparseSpSV_destroyDescr(d))?;
            r
        }
        Some(n) => {
            let (bm, xm) = (crate::l23::nv_mat(m, n, m, b)?, crate::l23::nv_mat(m, n, m, x)?);
            let mut d = std::ptr::null_mut();
            nv::nv!(cusparseSpSM_createDescr(&mut d))?;
            let alg = nv::cusparseSpSMAlg_t::CUSPARSE_SPSM_ALG_DEFAULT;
            let opn = nv::op(NONE)?;
            let r = (|| {
                let al = alpha.cast::<c_void>();
                nv::nv!(cusparseSpSM_bufferSize(nh, op, opn, al, mat.0, bm.0, xm.0, T::CUDA, alg, d, &mut size))?;
                let buf = DevMem::new(h.stream, size.max(1))?;
                let bp = buf.as_ptr::<c_void>();
                nv::nv!(cusparseSpSM_analysis(nh, op, opn, al, mat.0, bm.0, xm.0, T::CUDA, alg, d, bp))?;
                nv::nv!(cusparseSpSM_solve(nh, op, opn, al, mat.0, bm.0, xm.0, T::CUDA, alg, d))?;
                sync(h.stream)
            })();
            nv::nv!(cusparseSpSM_destroyDescr(d))?;
            r
        }
    }
}

/// Solves op(A) C = alpha op(B) for dense B and C through a compact copy (or analyses with `stage` analysis).
fn tri_solve_mat<T: Scalar>(
    handle: rocsparse_handle,
    h: &Handle,
    a: &SpMat,
    info: &mut MatInfo,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    alpha: *const T,
    b: &DnMat,
    c: &DnMat,
    stage: Stage,
    temp: *mut c_void,
) -> Result {
    ensure!(b.data_type == T::DATATYPE && c.data_type == T::DATATYPE, NOT_IMPLEMENTED);
    let src = Dense::of_mat(b, trans_b);
    let dst = Dense::of_mat(c, NONE);
    ensure!(src.rows == a.rows && dst.rows == a.rows && src.cols == dst.cols, INVALID_SIZE);
    let (m, n) = (a.rows, dst.cols);
    let tmp = DevMem::new(h.stream, (m * n).max(1) as usize * size_of::<T>())?;
    let t = Dense { v: tmp.as_ptr(), rows: m, cols: n, rs: 1, cs: m };
    if stage == Stage::Compute {
        dense_copy::<T>(h, src, t, trans_b == rocsparse_operation_::rocsparse_operation_conjugate_transpose)?;
    }
    let p = tmp.as_ptr::<T>();
    tri_solve(handle, h, a, info, trans_a, alpha, Some(n), p, p, stage, temp)?;
    if stage == Stage::Compute {
        dense_copy::<T>(h, t, dst, false)?;
    }
    Ok(())
}

/// `NOT_IMPLEMENTED` unless rocSPARSE solves `a`'s format: CSR, CSC and COO, and ELL for a vector (`vector`)
/// without an operation (`trans` none, or not yet known).
fn check_format(a: &SpMat, trans: Option<rocsparse_operation>, vector: bool) -> Result {
    use rocsparse_format_::*;
    match a.format {
        rocsparse_format_csr | rocsparse_format_csc | rocsparse_format_coo => Ok(()),
        rocsparse_format_ell if vector && trans.is_none_or(|t| t == NONE) => Ok(()),
        _ => Err(NOT_IMPLEMENTED),
    }
}

fn put_size(buffer_size: *mut usize) -> Result {
    ptr!(buffer_size);
    // SAFETY: a host pointer, the API's contract.
    unsafe { buffer_size.write(SMALL_BUFFER) };
    Ok(())
}

// --- spsv, spsm, spitsv ---

unsafe fn spsv(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    alpha: *const c_void,
    mat: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnvec_descr,
    y: rocsparse_dnvec_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spsv_alg,
    stage: rocsparse_spsv_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_spsv_stage_::*;
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    ptr!(alpha);
    // SAFETY: the API's contract.
    let a = unsafe { SpMat::get(mat) }?;
    // SAFETY: the API's contract.
    let (xv, yv) = unsafe { (*DnVec::get(x)?, *DnVec::get(y)?) };
    ensure!(alg == rocsparse_spsv_alg_::rocsparse_spsv_alg_default, INVALID_VALUE);
    ensure!(xv.data_type == compute_type && yv.data_type == compute_type, NOT_IMPLEMENTED);
    ensure!(a.data_type == compute_type, NOT_IMPLEMENTED);
    check_format(a, Some(trans), true)?;
    let stage = match stage {
        rocsparse_spsv_stage_buffer_size => return put_size(buffer_size),
        rocsparse_spsv_stage_preprocess => Stage::Analysis,
        rocsparse_spsv_stage_compute => Stage::Compute,
        _ => return Err(INVALID_VALUE),
    };
    ptr!(temp_buffer);
    ensure!(xv.size == a.rows && yv.size == a.rows, INVALID_SIZE);
    let mut info = std::mem::take(&mut a.info);
    let r = by_type!(compute_type, spsv_t(handle, h, a, &mut info, trans, alpha, xv, yv, stage, temp_buffer));
    a.info = info;
    r
}

fn spsv_t<T: Scalar>(
    handle: rocsparse_handle,
    h: &Handle,
    a: &SpMat,
    info: &mut MatInfo,
    trans: rocsparse_operation,
    alpha: *const c_void,
    x: DnVec,
    y: DnVec,
    stage: Stage,
    temp: *mut c_void,
) -> Result {
    let (b, out) = (Dense::of_vec(&x).v as *const T, Dense::of_vec(&y).v as *mut T);
    tri_solve(handle, h, a, info, trans, alpha.cast(), None, b, out, stage, temp)
}

unsafe fn spsm(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    alpha: *const c_void,
    mat_a: rocsparse_const_spmat_descr,
    mat_b: rocsparse_const_dnmat_descr,
    mat_c: rocsparse_dnmat_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spsm_alg,
    stage: rocsparse_spsm_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_spsm_stage_::*;
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_op(trans_a)?;
    check_op(trans_b)?;
    ptr!(alpha);
    // SAFETY: the API's contract.
    let a = unsafe { SpMat::get(mat_a) }?;
    // SAFETY: the API's contract.
    let (b, c) = unsafe { (*DnMat::get(mat_b)?, *DnMat::get(mat_c)?) };
    ensure!(alg == rocsparse_spsm_alg_::rocsparse_spsm_alg_default, INVALID_VALUE);
    ensure!(a.data_type == compute_type && b.data_type == compute_type && c.data_type == compute_type, NOT_IMPLEMENTED);
    check_format(a, Some(trans_a), false)?;
    let stage = match stage {
        rocsparse_spsm_stage_buffer_size => return put_size(buffer_size),
        rocsparse_spsm_stage_preprocess => Stage::Analysis,
        rocsparse_spsm_stage_compute => Stage::Compute,
        _ => return Err(INVALID_VALUE),
    };
    ptr!(temp_buffer);
    let mut info = std::mem::take(&mut a.info);
    let r = by_type!(
        compute_type,
        tri_solve_mat(handle, h, a, &mut info, trans_a, trans_b, alpha.cast(), &b, &c, stage, temp_buffer)
    );
    a.info = info;
    r
}

/// csritsv on a CSR matrix with 32-bit indices, or 64-bit offsets and 32- or 64-bit indices (`NOT_IMPLEMENTED` for
/// others, as in rocSPARSE), the 64-bit ones as 32-bit copies: host_tol and host_history of the real type of the
/// values.
unsafe fn spitsv(
    handle: rocsparse_handle,
    host_nmaxiter: *mut rocsparse_int,
    host_tol: *const c_void,
    host_history: *mut c_void,
    trans: rocsparse_operation,
    alpha: *const c_void,
    mat: rocsparse_spmat_descr,
    x: rocsparse_dnvec_descr,
    y: rocsparse_dnvec_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spitsv_alg,
    stage: rocsparse_spitsv_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_spitsv_stage_::*;
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    check_op(trans)?;
    // SAFETY: the API's contract.
    let a = unsafe { SpMat::get(mat) }?;
    // SAFETY: the API's contract.
    let (xv, yv) = unsafe { (*DnVec::get(x)?, *DnVec::get(y)?) };
    ensure!(alg == rocsparse_spitsv_alg_::rocsparse_spitsv_alg_default, INVALID_VALUE);
    let types = matches!((a.row_type, a.col_type), (I32, I32) | (I64, I32) | (I64, I64));
    ensure!(a.format == rocsparse_format_::rocsparse_format_csr && types, NOT_IMPLEMENTED);
    ensure!(
        a.data_type == compute_type && xv.data_type == compute_type && yv.data_type == compute_type,
        NOT_IMPLEMENTED
    );
    ensure!(a.rows == a.cols && xv.size == a.rows && yv.size == a.rows, INVALID_SIZE);
    if stage == rocsparse_spitsv_stage_buffer_size {
        return put_size(buffer_size);
    }
    ensure!(stage == rocsparse_spitsv_stage_preprocess || stage == rocsparse_spitsv_stage_compute, INVALID_VALUE);
    let compute = stage == rocsparse_spitsv_stage_compute;
    ensure!(a.rows < i32::MAX as i64 && a.nnz <= i32::MAX as i64, NOT_IMPLEMENTED);
    let it = Itsv { handle, nmaxiter: host_nmaxiter, tol: host_tol, history: host_history, trans, alpha, compute };
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    by_type!(compute_type, spitsv_t(h, it, a, xv, yv, temp_buffer))
}

/// What spitsv passes on.
struct Itsv {
    handle: rocsparse_handle,
    nmaxiter: *mut rocsparse_int,
    tol: *const c_void,
    history: *mut c_void,
    trans: rocsparse_operation,
    alpha: *const c_void,
    compute: bool,
}

fn spitsv_t<T: Scalar>(h: &Handle, it: Itsv, a: &mut SpMat, x: DnVec, y: DnVec, temp: *mut c_void) -> Result {
    let (m, nnz) = (a.rows as i32, a.nnz as i32);
    let mut keep = Vec::new();
    let ptr = idx32(h, a.row, a.row_type, a.rows + 1, &mut keep)?;
    let ind = idx32(h, a.col, a.col_type, a.nnz, &mut keep)?;
    let val = a.val as *const T;
    let dp = &mut a.descr as *mut MatDescr as rocsparse_mat_descr;
    let ip = &mut a.info as *mut MatInfo as rocsparse_mat_info;
    let pol = rocsparse_analysis_policy_::rocsparse_analysis_policy_force;
    // SAFETY: `dp` and `ip` point at the matrix's descriptor and info; the rest is the API's contract.
    unsafe {
        if it.compute {
            let (tol, hist) = (it.tol.cast::<T::Real>(), it.history.cast::<T::Real>());
            let (xp, yp) = (x.values as *const T, y.values as *mut T);
            let al = it.alpha.cast::<T>();
            solve::csritsv_solve_ex(
                it.handle,
                it.nmaxiter,
                0,
                tol,
                hist,
                it.trans,
                m,
                nnz,
                al,
                dp,
                val,
                ptr,
                ind,
                ip,
                xp,
                yp,
                0,
                temp,
            )
        } else {
            solve::csritsv_analysis(it.handle, it.trans, m, nnz, dp, val, ptr, ind, ip, pol, 0, temp)
        }
    }
}

// --- sptrsv and sptrsm descriptors ---

/// `rocsparse_sptrsv_descr` and `rocsparse_sptrsm_descr`: the inputs (-1 until set), the stage last run, and the
/// analyses (the matrix's info's when made with the reuse policy, as rocSPARSE shares them).
struct TrDescr {
    stage: i64,
    alg: i64,
    op_a: i64,
    op_x: i64,
    scalar_type: i64,
    compute_type: i64,
    alpha: *const c_void,
    policy: i64,
    info: MatInfo,
}

impl TrDescr {
    fn new() -> Self {
        Self {
            stage: -1,
            alg: -1,
            op_a: -1,
            op_x: -1,
            scalar_type: -1,
            compute_type: -1,
            alpha: std::ptr::null(),
            policy: -1,
            info: MatInfo::default(),
        }
    }

    /// # Safety
    /// `d` is null or a descriptor `create_sptr*_descr` made and not destroyed.
    unsafe fn get<'a, P>(d: *mut P) -> Result<&'a mut TrDescr> {
        // SAFETY: the caller's.
        unsafe { obj(d, INVALID_POINTER) }
    }
}

unsafe fn create_sptrsv_descr(descr: *mut rocsparse_sptrsv_descr) -> Result {
    ptr!(descr);
    // SAFETY: a host pointer, the API's contract.
    unsafe { descr.write(boxed(TrDescr::new())) };
    Ok(())
}

unsafe fn destroy_sptrsv_descr(descr: rocsparse_sptrsv_descr) -> Result {
    if !descr.is_null() {
        // SAFETY: a descriptor `create_sptrsv_descr` made.
        unsafe { unbox::<TrDescr, _>(descr) };
    }
    Ok(())
}

unsafe fn create_sptrsm_descr(descr: *mut rocsparse_sptrsm_descr) -> Result {
    ptr!(descr);
    // SAFETY: a host pointer, the API's contract.
    unsafe { descr.write(boxed(TrDescr::new())) };
    Ok(())
}

unsafe fn destroy_sptrsm_descr(descr: rocsparse_sptrsm_descr) -> Result {
    if !descr.is_null() {
        // SAFETY: a descriptor `create_sptrsm_descr` made.
        unsafe { unbox::<TrDescr, _>(descr) };
    }
    Ok(())
}

/// The inputs of both descriptors, by sptrsv's input numbers.
#[derive(Clone, Copy, PartialEq)]
enum Input {
    Alg,
    OpA,
    OpX,
    ScalarType,
    ComputeType,
    Alpha,
    Policy,
}

/// Sets an input: `INVALID_VALUE` for an input fixed by a stage already run or an invalid value, `INVALID_SIZE`
/// when the data is not of the input's size.
unsafe fn set_input(
    handle: rocsparse_handle,
    d: &mut TrDescr,
    input: Input,
    data: *const c_void,
    size: usize,
) -> Result {
    use rocsparse_datatype_::*;
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(data);
    let fixed = matches!(input, Input::Alg | Input::OpA | Input::OpX | Input::ComputeType | Input::Policy);
    ensure!(!(fixed && d.stage != -1), INVALID_VALUE);
    if input == Input::Alpha {
        ensure!(size == size_of::<*const c_void>(), INVALID_SIZE);
        d.alpha = data;
        return Ok(());
    }
    ensure!(size == size_of::<u32>(), INVALID_SIZE);
    // SAFETY: a host value of 4 bytes, the API's contract.
    let v = unsafe { data.cast::<u32>().read_unaligned() };
    match input {
        Input::Alg => {
            ensure!(v == 0, INVALID_VALUE);
            d.alg = v as i64;
        }
        Input::OpA | Input::OpX => {
            check_op(v)?;
            *(if input == Input::OpA { &mut d.op_a } else { &mut d.op_x }) = v as i64;
        }
        Input::ScalarType | Input::ComputeType => {
            let ok = matches!(
                v,
                rocsparse_datatype_f32_r
                    | rocsparse_datatype_f64_r
                    | rocsparse_datatype_f32_c
                    | rocsparse_datatype_f64_c
            );
            ensure!(ok, INVALID_VALUE);
            *(if input == Input::ScalarType { &mut d.scalar_type } else { &mut d.compute_type }) = v as i64;
        }
        Input::Policy => {
            ensure!(v <= rocsparse_analysis_policy_::rocsparse_analysis_policy_force, INVALID_VALUE);
            d.policy = v as i64;
        }
        Input::Alpha => unreachable!(),
    }
    Ok(())
}

unsafe fn sptrsv_set_input(
    handle: rocsparse_handle,
    descr: rocsparse_sptrsv_descr,
    input: rocsparse_sptrsv_input,
    data: *const c_void,
    size: usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    use rocsparse_sptrsv_input_::*;
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(descr) }?;
    let input = match input {
        rocsparse_sptrsv_input_alg => Input::Alg,
        rocsparse_sptrsv_input_operation => Input::OpA,
        rocsparse_sptrsv_input_scalar_datatype => Input::ScalarType,
        rocsparse_sptrsv_input_compute_datatype => Input::ComputeType,
        rocsparse_sptrsv_input_scalar_alpha => Input::Alpha,
        rocsparse_sptrsv_input_analysis_policy => Input::Policy,
        _ => return Err(INVALID_VALUE),
    };
    // SAFETY: the API's contract.
    unsafe { set_input(handle, d, input, data, size) }
}

unsafe fn sptrsm_set_input(
    handle: rocsparse_handle,
    descr: rocsparse_sptrsm_descr,
    input: rocsparse_sptrsm_input,
    data: *const c_void,
    size: usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    use rocsparse_sptrsm_input_::*;
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(descr) }?;
    let input = match input {
        rocsparse_sptrsm_input_alg => Input::Alg,
        rocsparse_sptrsm_input_operation_A => Input::OpA,
        rocsparse_sptrsm_input_operation_X => Input::OpX,
        rocsparse_sptrsm_input_compute_datatype => Input::ComputeType,
        rocsparse_sptrsm_input_scalar_datatype => Input::ScalarType,
        rocsparse_sptrsm_input_scalar_alpha => Input::Alpha,
        rocsparse_sptrsm_input_analysis_policy => Input::Policy,
        _ => return Err(INVALID_VALUE),
    };
    // SAFETY: the API's contract.
    unsafe { set_input(handle, d, input, data, size) }
}

/// The zero pivot (an `i64`, -1 for none) through `data` (host or device by the pointer mode); `ZERO_PIVOT` when
/// there is one.
unsafe fn get_output(handle: rocsparse_handle, d: &TrDescr, fam: &str, data: *mut c_void, size: usize) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(data);
    ensure!(size == size_of::<i64>(), INVALID_SIZE);
    let pos = match d.info.slot::<Pivot>(&format!("{fam}:pivot")) {
        Some(p) => p.read(h)?.0 as i64,
        None => -1,
    };
    if h.device_scalars() {
        upload(h.stream, data.cast::<i64>(), &[pos])?;
    } else {
        // SAFETY: a host value of 8 bytes, the API's contract.
        unsafe { data.cast::<i64>().write_unaligned(pos) };
    }
    if pos != -1 { Err(ZERO_PIVOT) } else { Ok(()) }
}

unsafe fn sptrsv_get_output(
    handle: rocsparse_handle,
    descr: rocsparse_sptrsv_descr,
    output: rocsparse_sptrsv_output,
    data: *mut c_void,
    size: usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(descr) }?;
    ensure!(output == rocsparse_sptrsv_output_::rocsparse_sptrsv_output_zero_pivot_position, INVALID_VALUE);
    // SAFETY: the API's contract.
    unsafe { get_output(handle, d, "csrsv", data, size) }
}

unsafe fn sptrsm_get_output(
    handle: rocsparse_handle,
    descr: rocsparse_sptrsm_descr,
    output: rocsparse_sptrsm_output,
    data: *mut c_void,
    size: usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(descr) }?;
    ensure!(output == rocsparse_sptrsm_output_::rocsparse_sptrsm_output_zero_pivot_position, INVALID_VALUE);
    // SAFETY: the API's contract.
    unsafe { get_output(handle, d, "csrsm", data, size) }
}

/// The stage of a sptrsv or sptrsm call (0 analysis, 1 compute).
fn tr_stage(stage: u32) -> Result<Stage> {
    match stage {
        0 => Ok(Stage::Analysis),
        1 => Ok(Stage::Compute),
        _ => Err(INVALID_VALUE),
    }
}

unsafe fn sptrsv_buffer_size(
    handle: rocsparse_handle,
    descr: rocsparse_sptrsv_descr,
    a: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnvec_descr,
    y: rocsparse_const_dnvec_descr,
    stage: rocsparse_sptrsv_stage,
    buffer_size: *mut usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(descr, a, x, y);
    tr_stage(stage)?;
    // SAFETY: the API's contract.
    let (d, a) = unsafe { (TrDescr::get(descr)?, SpMat::get(a)?) };
    check_format(a, (d.op_a != -1).then_some(d.op_a as u32), true)?;
    put_size(buffer_size)
}

unsafe fn sptrsm_buffer_size(
    handle: rocsparse_handle,
    descr: rocsparse_sptrsm_descr,
    a: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnmat_descr,
    y: rocsparse_const_dnmat_descr,
    stage: rocsparse_sptrsm_stage,
    buffer_size: *mut usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(descr, a, x, y);
    tr_stage(stage)?;
    // SAFETY: the API's contract.
    check_format(unsafe { SpMat::get(a) }?, None, false)?;
    put_size(buffer_size)
}

/// Checks a sptrsv or sptrsm call against its descriptor's inputs and stage, and moves the stage on.
fn advance(d: &mut TrDescr, a: &SpMat, stage: Stage, sm: bool) -> Result {
    ensure!(d.alg == 0, INVALID_VALUE);
    ensure!(d.op_a != -1 && (!sm || d.op_x != -1), INVALID_VALUE);
    match stage {
        Stage::Analysis => {
            ensure!(d.stage == -1, INVALID_VALUE);
            ensure!(d.policy != -1, INVALID_VALUE);
            // Reuse: the matrix's analyses are shared; force: the descriptor's own.
            d.info = if d.policy == rocsparse_analysis_policy_::rocsparse_analysis_policy_reuse as i64 {
                a.info.clone()
            } else {
                MatInfo::default()
            };
            d.stage = 0;
        }
        Stage::Compute => {
            ensure!(d.stage != -1, INVALID_VALUE);
            ensure!(d.scalar_type != -1 && d.compute_type != -1, INVALID_VALUE);
            ensure!(d.scalar_type == d.compute_type, NOT_IMPLEMENTED);
            ptr!(d.alpha);
            d.stage = 1;
        }
    }
    Ok(())
}

/// The data type a sptrsv or sptrsm solves in: the compute type once given, else the matrix's.
fn solve_type(d: &TrDescr, a: &SpMat) -> rocsparse_datatype {
    if d.compute_type == -1 { a.data_type } else { d.compute_type as u32 }
}

unsafe fn sptrsv(
    handle: rocsparse_handle,
    descr: rocsparse_sptrsv_descr,
    a: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnvec_descr,
    y: rocsparse_dnvec_descr,
    stage: rocsparse_sptrsv_stage,
    buffer_size: usize,
    buffer: *mut c_void,
    _p_error: *mut rocsparse_error,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(descr) }?;
    // SAFETY: the API's contract.
    let a = unsafe { SpMat::get(a) }?;
    // SAFETY: the API's contract.
    let (xv, yv) = unsafe { (*DnVec::get(x)?, *DnVec::get(y)?) };
    ensure!((buffer_size == 0) == buffer.is_null(), INVALID_POINTER);
    let stage = tr_stage(stage)?;
    check_format(a, (d.op_a != -1).then_some(d.op_a as u32), true)?;
    advance(d, a, stage, false)?;
    ensure!(xv.size == a.rows && yv.size == a.rows, INVALID_SIZE);
    let (op, alpha) = (d.op_a as u32, d.alpha);
    let temp = if buffer.is_null() { std::ptr::NonNull::<u64>::dangling().as_ptr().cast() } else { buffer };
    let dt = solve_type(d, a);
    by_type!(dt, spsv_t(handle, h, a, &mut d.info, op, alpha, xv, yv, stage, temp))
}

unsafe fn sptrsm(
    handle: rocsparse_handle,
    descr: rocsparse_sptrsm_descr,
    a: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnmat_descr,
    y: rocsparse_dnmat_descr,
    stage: rocsparse_sptrsm_stage,
    buffer_size: usize,
    buffer: *mut c_void,
    _p_error: *mut rocsparse_error,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(descr) }?;
    // SAFETY: the API's contract.
    let a = unsafe { SpMat::get(a) }?;
    // SAFETY: the API's contract.
    let (xm, ym) = unsafe { (*DnMat::get(x)?, *DnMat::get(y)?) };
    ensure!((buffer_size == 0) == buffer.is_null(), INVALID_POINTER);
    let stage = tr_stage(stage)?;
    check_format(a, None, false)?;
    advance(d, a, stage, true)?;
    let (op_a, op_x, alpha) = (d.op_a as u32, d.op_x as u32, d.alpha);
    let temp = if buffer.is_null() { std::ptr::NonNull::<u64>::dangling().as_ptr().cast() } else { buffer };
    let dt = solve_type(d, a);
    by_type!(dt, tri_solve_mat(handle, h, a, &mut d.info, op_a, op_x, alpha.cast(), &xm, &ym, stage, temp))
}
