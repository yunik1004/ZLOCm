//! The generic API's sparse conversions and checks, as rocSPARSE 7.2.4 runs them on the device:
//! `rocsparse_sparse_to_sparse` (rocsparse_sparse_to_sparse_compute.cpp: its table of conversions, those between
//! other formats through an intermediate CSR matrix in permissive mode), `rocsparse_extract` (a triangle of a CSR or
//! CSC matrix, rocsparse_extract_alg_default.cpp) and `rocsparse_check_spmat` (the `check_matrix_*` checks over the
//! matrix's index types). The kernels are those of `cu/sconv.cu` and `cu/util.cu`.

use crate::core::*;
use crate::descr::*;
use crate::generic::{dsize, isize_of};
use crate::kernels;
use crate::sort::{Sort, bits_of};
use crate::util::{self, Ix};
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_indextype_::*;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    create_sparse_to_sparse_descr => [rocsparse_create_sparse_to_sparse_descr],
    destroy_sparse_to_sparse_descr => [rocsparse_destroy_sparse_to_sparse_descr],
    sparse_to_sparse_permissive => [rocsparse_sparse_to_sparse_permissive],
    sparse_to_sparse_buffer_size => [rocsparse_sparse_to_sparse_buffer_size],
    sparse_to_sparse => [rocsparse_sparse_to_sparse],
    create_extract_descr => [rocsparse_create_extract_descr],
    destroy_extract_descr => [rocsparse_destroy_extract_descr],
    extract_buffer_size => [rocsparse_extract_buffer_size],
    extract_nnz => [rocsparse_extract_nnz],
    extract => [rocsparse_extract],
    check_spmat => [rocsparse_check_spmat],
);

/// A launch of the kernel `name` of `cu/sconv.cu` over `n` threads.
///
/// # Safety
/// As `Handle::launch`.
unsafe fn launch(h: &Handle, name: &str, n: i64, a: &[*const c_void]) -> Result {
    // SAFETY: the caller's.
    unsafe { h.launch(&kernels::sconv, name, n.max(1) as u64, a) }
}

/// The type tag of an index type for the kernels.
fn it(t: rocsparse_indextype) -> i64 {
    t as i64
}

fn wide(t: rocsparse_indextype) -> bool {
    t == rocsparse_indextype_i64
}

/// `p` advanced by `bytes`.
fn at(p: *mut c_void, bytes: usize) -> *mut c_void {
    p.cast::<u8>().wrapping_add(bytes).cast()
}

/// rocSPARSE's `convert_array` of index arrays: `n` indices of type `st` at `src` (every `sinc`-th) to `dst` (every
/// `dinc`-th) as type `dt`, rebased from `sbase` to `dbase`. Equal types, steps and bases copy; otherwise a kernel
/// converts, and the indices the destination type cannot hold are counted, read back (a wait, as rocSPARSE's) and
/// reported as `TYPE_MISMATCH`.
#[allow(clippy::too_many_arguments)]
fn cvt_idx(
    h: &Handle,
    n: i64,
    dst: *mut c_void,
    dt: rocsparse_indextype,
    dinc: i64,
    dbase: i64,
    src: *const c_void,
    st: rocsparse_indextype,
    sinc: i64,
    sbase: i64,
) -> Result {
    if n <= 0 {
        return Ok(());
    }
    if dt == st && dinc == 1 && sinc == 1 && dbase == sbase {
        return copy(h.stream, dst, src, isize_of(st) * n as usize);
    }
    let bad = h.scratch.as_ptr::<u64>();
    memset(h.stream, bad.cast(), 0, 8)?;
    let (dt, st) = (it(dt), it(st));
    // SAFETY: the arrays hold n indices at their steps, the caller's.
    unsafe { launch(h, "cvt_idx", n, &args![n, dst, dt, dinc, dbase, src, st, sinc, sbase, bad]) }?;
    let count = download1(h.stream, bad)?;
    if count > 0 {
        eprintln!("rocsparse_convert_array_compute has detected {count} invalid data.");
        return Err(TYPE_MISMATCH);
    }
    Ok(())
}

/// rocSPARSE's `convert_array` of values: `n` values of data type `sdt` to `ddt`. Equal types copy; otherwise the
/// conversion kernel runs (every pair `value_types` admits, rocSPARSE's empty kernel of most pairs replaced) and its
/// largest rounding error is read back and printed, as rocSPARSE does.
fn cvt_val(
    h: &Handle,
    n: i64,
    dst: *mut c_void,
    ddt: rocsparse_datatype,
    src: *const c_void,
    sdt: rocsparse_datatype,
) -> Result {
    if n <= 0 {
        return Ok(());
    }
    if ddt == sdt {
        return copy(h.stream, dst, src, dsize(sdt)? * n as usize);
    }
    let err = h.scratch.as_ptr::<f64>();
    memset(h.stream, err.cast(), 0, 8)?;
    let (ddt, sdt) = (ddt as i64, sdt as i64);
    // SAFETY: the arrays hold n values of their types, the caller's.
    unsafe { launch(h, "cvt_val", n, &args![n, dst, ddt, src, sdt, err]) }?;
    let e = download1(h.stream, err)?;
    println!("rocsparse_convert_array numerical conversion error {} invalid data.", fmt_g(e));
    Ok(())
}

/// The value types of a conversion that converts values (both matrices have them): `NOT_IMPLEMENTED` for a complex
/// source and a real target, which have no conversion (rocSPARSE 7.2.4 returns success there, writing nothing),
/// checked before anything is written.
fn value_types(s: &SpMat, t: &SpMat) -> Result {
    let complex = |dt| matches!(dt, rocsparse_datatype_f32_c | rocsparse_datatype_f64_c);
    if !s.val.is_null() && !t.val.is_null() {
        ensure!(!complex(s.data_type) || complex(t.data_type), NOT_IMPLEMENTED);
    }
    Ok(())
}

/// Values of `s` copied to `t` (rocSPARSE converts them when both are given).
fn values(h: &Handle, n: i64, s: &SpMat, t: &SpMat) -> Result {
    if s.val.is_null() || t.val.is_null() {
        return Ok(());
    }
    cvt_val(h, n, t.val, t.data_type, s.val, s.data_type)
}

/// Offsets of `lines` lines at `ptr` (type `pt`) from counts at `ptr[1..]` and `ptr[0]` = base: the inclusive scan.
fn scan(h: &Handle, lines: i64, ptr: *mut c_void, pt: rocsparse_indextype) -> Result {
    let (n, t) = (lines + 1, it(pt));
    let one = Shape { grid: (1, 1, 1), block: (1024, 1, 1), shared: 0 };
    // SAFETY: the offsets hold lines + 1 values, the caller's.
    unsafe { h.launch_shape(&kernels::sconv, "scan_idx", one, &args![n, ptr, t]) }
}

/// `ptr[k] - base`, read to the host (a wait, where rocSPARSE's analyses read their counts).
fn read_at(h: &Handle, ptr: *const c_void, pt: rocsparse_indextype, k: i64, base: i64) -> Result<i64> {
    let out = h.scratch.as_ptr::<i64>();
    let t = it(pt);
    // SAFETY: ptr holds k + 1 offsets, the caller's.
    unsafe { launch(h, "grab", 1, &args![ptr, t, k, base, out]) }?;
    download1(h.stream, out)
}

// --- sparse_to_sparse ---

/// The stages rocSPARSE's conversions run in: the buffer size of the analysis, the analysis, the buffer size of the
/// computation, the computation.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    SizeAnalysis,
    Analysis,
    SizeCompute,
    Compute,
}

/// The intermediate CSR matrix of a conversion through CSR, made by the buffer-size call of the analysis (as
/// rocSPARSE's sparse_to_csr_to_sparse allocates it) and kept to the descriptor's end.
struct Inter {
    mat: SpMat,
    _mem: Vec<DevMem>,
}

/// `rocsparse_sparse_to_sparse_descr`.
pub struct S2S {
    permissive: bool,
    inter: Option<Inter>,
}

unsafe fn create_sparse_to_sparse_descr(
    descr: *mut rocsparse_sparse_to_sparse_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    alg: rocsparse_sparse_to_sparse_alg,
) -> Result {
    ptr!(descr);
    // SAFETY: descriptors, the API's contract.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    unsafe { SpMat::get(target) }?;
    ensure!(alg == 0, INVALID_VALUE);
    if s.batch_count > 1 {
        ensure!(s.offsets_batch_stride <= 0 && s.columns_values_batch_stride <= 0, NOT_IMPLEMENTED);
    }
    // SAFETY: checked above.
    unsafe { descr.write(boxed(S2S { permissive: false, inter: None })) };
    Ok(())
}

unsafe fn destroy_sparse_to_sparse_descr(descr: rocsparse_sparse_to_sparse_descr) -> Result {
    // SAFETY: made by `create_sparse_to_sparse_descr`, the API's contract.
    unsafe { unbox::<S2S, _>(descr) };
    Ok(())
}

unsafe fn sparse_to_sparse_permissive(descr: rocsparse_sparse_to_sparse_descr) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { obj::<S2S, _>(descr, INVALID_POINTER) }?;
    d.permissive = true;
    Ok(())
}

/// rocSPARSE's `rocsparse_mat_descr_are_same` of a conversion's matrices.
fn same_descr(s: &SpMat, t: &SpMat) -> Result {
    let (a, b) = (&s.descr, &t.descr);
    ensure!(a.mtype == b.mtype && a.fill == b.fill && a.diag == b.diag, TYPE_MISMATCH);
    ensure!(s.base == t.base && a.storage == b.storage, TYPE_MISMATCH);
    Ok(())
}

/// How rocSPARSE's table converts one format to another.
#[derive(PartialEq)]
enum Route {
    Direct,
    ThroughCsr,
    NotImplemented,
}

fn route(s: rocsparse_format, t: rocsparse_format) -> Route {
    let blocked = |f| f == rocsparse_format_bell || f > rocsparse_format_bsr;
    if blocked(s) || blocked(t) {
        return Route::NotImplemented;
    }
    let direct = s == t
        || matches!(
            (s, t),
            (rocsparse_format_coo, rocsparse_format_coo_aos | rocsparse_format_csr)
                | (rocsparse_format_coo_aos, rocsparse_format_coo | rocsparse_format_csr)
                | (
                    rocsparse_format_csr,
                    rocsparse_format_coo
                        | rocsparse_format_coo_aos
                        | rocsparse_format_csc
                        | rocsparse_format_ell
                        | rocsparse_format_bsr
                )
                | (rocsparse_format_csc | rocsparse_format_ell | rocsparse_format_bsr, rocsparse_format_csr)
        );
    if direct { Route::Direct } else { Route::ThroughCsr }
}

/// rocSPARSE's `internal_sparse_to_sparse`: the checks, then the table's conversion for the stage.
fn s2s(h: &Handle, d: &mut S2S, s: &SpMat, t: &mut SpMat, st: Stage, size: &mut usize, buf: *mut c_void) -> Result {
    ensure!(s.batch_count <= 1, INVALID_SIZE);
    same_descr(s, t)?;
    match route(s.format, t.format) {
        Route::Direct => direct(h, s, t, st, size, buf),
        Route::ThroughCsr => through_csr(h, d, s, t, st, size, buf),
        Route::NotImplemented => Err(NOT_IMPLEMENTED),
    }
}

/// A conversion's checks and its direct conversion (the second step of one through CSR).
fn checked_direct(h: &Handle, s: &SpMat, t: &mut SpMat, st: Stage, size: &mut usize, buf: *mut c_void) -> Result {
    ensure!(s.batch_count <= 1, INVALID_SIZE);
    same_descr(s, t)?;
    direct(h, s, t, st, size, buf)
}

/// rocSPARSE's `sparse_to_csr_to_sparse`: the buffer size of the analysis makes the intermediate CSR matrix and
/// converts the source to it (with buffers of its own, as rocSPARSE allocates them); the other stages convert the
/// intermediate matrix to the target.
fn through_csr(
    h: &Handle,
    d: &mut S2S,
    s: &SpMat,
    t: &mut SpMat,
    st: Stage,
    size: &mut usize,
    buf: *mut c_void,
) -> Result {
    ensure!(d.permissive, NOT_IMPLEMENTED);
    if st != Stage::SizeAnalysis {
        let inter = d.inter.as_ref().ok_or(INVALID_POINTER)?;
        return checked_direct(h, &inter.mat, t, st, size, buf);
    }
    d.inter = None;
    let (mut rt, mut ct) = (s.row_type, s.col_type);
    let swap = |rt: &mut _, ct: &mut _| match t.format {
        rocsparse_format_csc => (*rt, *ct) = (t.col_type, t.row_type),
        rocsparse_format_bsr => (*rt, *ct) = (t.row_type, t.col_type),
        _ => {}
    };
    let (m, n, nnz) = match s.format {
        rocsparse_format_bsr => (s.rows * s.block_dim, s.cols * s.block_dim, s.nnz * s.block_dim * s.block_dim),
        rocsparse_format_ell => {
            swap(&mut rt, &mut ct);
            (s.rows, s.cols, 0)
        }
        rocsparse_format_coo | rocsparse_format_coo_aos => {
            swap(&mut rt, &mut ct);
            (s.rows, s.cols, s.nnz)
        }
        rocsparse_format_csc => {
            (rt, ct) = (s.col_type, s.row_type);
            (s.rows, s.cols, s.nnz)
        }
        _ => return Err(INTERNAL_ERROR),
    };
    let mut mem = Vec::new();
    let mut alloc = |bytes: usize| -> Result<*mut c_void> {
        let m = DevMem::new(h.stream, bytes)?;
        let p = m.as_ptr();
        mem.push(m);
        Ok(p)
    };
    let mut inter = SpMat::new(rocsparse_format_csr);
    (inter.rows, inter.cols, inter.nnz, inter.row_type, inter.col_type) = (m, n, nnz, rt, ct);
    (inter.base, inter.data_type) = (s.base, s.data_type);
    inter.descr.base = s.base;
    if m > 0 {
        inter.row = alloc(isize_of(rt) * (m + 1) as usize)?;
    }
    ensure!(!(nnz > i32::MAX as i64 && rt == rocsparse_indextype_i32), TYPE_MISMATCH);
    let es = dsize(s.data_type)?;
    if nnz > 0 {
        inter.col = alloc(isize_of(s.col_type) * nnz as usize)?;
        inter.val = alloc(es * nnz as usize)?;
    }
    // The source to the intermediate matrix, under a descriptor of its own (as rocSPARSE's nested calls).
    let mut sz = 0;
    checked_direct(h, s, &mut inter, Stage::SizeAnalysis, &mut sz, std::ptr::null_mut())?;
    let b = DevMem::new(h.stream, sz)?;
    checked_direct(h, s, &mut inter, Stage::Analysis, &mut sz, b.as_ptr())?;
    drop(b);
    if s.format == rocsparse_format_ell {
        inter.col = alloc(isize_of(inter.col_type) * inter.nnz.max(0) as usize)?;
        inter.val = alloc(es * inter.nnz.max(0) as usize)?;
    }
    checked_direct(h, s, &mut inter, Stage::SizeCompute, &mut sz, std::ptr::null_mut())?;
    let b = DevMem::new(h.stream, sz)?;
    checked_direct(h, s, &mut inter, Stage::Compute, &mut sz, b.as_ptr())?;
    drop(b);
    checked_direct(h, &inter, t, Stage::SizeAnalysis, size, buf)?;
    d.inter = Some(Inter { mat: inter, _mem: mem });
    Ok(())
}

/// The value types rocSPARSE's CSR/ELL/BSR kernels are instantiated for.
fn block_types(dt: rocsparse_datatype) -> Result {
    ensure!(
        matches!(
            dt,
            rocsparse_datatype_i32_r
                | rocsparse_datatype_f32_r
                | rocsparse_datatype_f64_r
                | rocsparse_datatype_f32_c
                | rocsparse_datatype_f64_c
        ),
        NOT_IMPLEMENTED
    );
    Ok(())
}

/// The conversions of rocSPARSE's table that need no intermediate matrix.
fn direct(h: &Handle, s: &SpMat, t: &mut SpMat, st: Stage, size: &mut usize, buf: *mut c_void) -> Result {
    use Stage::*;
    let (sf, tf) = (s.format, t.format);
    if st == SizeAnalysis {
        *size = 0;
        return Ok(());
    }
    if st == Analysis {
        match (sf, tf) {
            (rocsparse_format_csr, rocsparse_format_ell) => {
                t.ell_width = csr_width(h, s)?;
                t.nnz = t.ell_width * s.rows;
            }
            (rocsparse_format_csr, rocsparse_format_bsr) => t.nnz = csr2bsr_nnz(h, s, t)?,
            (rocsparse_format_ell, rocsparse_format_csr) => t.nnz = ell2csr_nnz(h, s, t)?,
            (rocsparse_format_bsr, rocsparse_format_csr) => t.nnz = s.nnz * s.block_dim * s.block_dim,
            (rocsparse_format_ell, rocsparse_format_ell) => (t.ell_width, t.nnz) = (s.ell_width, s.nnz),
            _ => t.nnz = s.nnz,
        }
        return Ok(());
    }
    let nnz = s.nnz;
    if st == Compute {
        value_types(s, t)?;
    }
    if st == SizeCompute {
        *size = match (sf, tf) {
            (rocsparse_format_coo_aos, rocsparse_format_csr) => {
                (isize_of(t.row_type) * (nnz + 1) as usize).div_ceil(256) * 256
            }
            (rocsparse_format_csr, rocsparse_format_coo_aos) => isize_of(t.row_type) * nnz.max(0) as usize,
            (rocsparse_format_csr, rocsparse_format_csc) | (rocsparse_format_csc, rocsparse_format_csr) => {
                transpose_bytes(nnz)
            }
            _ => 0,
        };
        return Ok(());
    }
    if sf == tf {
        return transfer(h, s, t);
    }
    let isz = isize_of(t.row_type);
    match (sf, tf) {
        (rocsparse_format_coo, rocsparse_format_coo_aos) => {
            cvt_idx(h, nnz, t.ind, t.row_type, 2, 0, s.row, s.row_type, 1, 0)?;
            cvt_idx(h, nnz, at(t.ind, isz), t.row_type, 2, 0, s.col, s.col_type, 1, 0)?;
            values(h, nnz, s, t)
        }
        (rocsparse_format_coo, rocsparse_format_csr) => {
            ensure!(s.row_type != rocsparse_indextype_u16 && t.row_type != rocsparse_indextype_u16, NOT_IMPLEMENTED);
            coo2csr(h, s.rows, nnz, s.row, s.row_type, t.row, t.row_type, s.base as i64)?;
            cvt_idx(h, nnz, t.col, t.col_type, 1, 0, s.col, s.col_type, 1, 0)?;
            values(h, nnz, s, t)
        }
        (rocsparse_format_coo_aos, rocsparse_format_coo) => {
            let ssz = isize_of(s.row_type);
            cvt_idx(h, nnz, t.row, t.row_type, 1, 0, s.ind, s.row_type, 2, 0)?;
            cvt_idx(h, nnz, t.col, t.col_type, 1, 0, at(s.ind, ssz), s.row_type, 2, 0)?;
            values(h, nnz, s, t)
        }
        (rocsparse_format_coo_aos, rocsparse_format_csr) => {
            let ssz = isize_of(s.row_type);
            cvt_idx(h, nnz, t.col, t.col_type, 1, 0, at(s.ind, ssz), s.row_type, 2, 0)?;
            cvt_idx(h, nnz, buf, s.row_type, 1, 0, s.ind, s.row_type, 2, 0)?;
            coo2csr(h, s.rows, nnz, buf, s.row_type, t.row, t.row_type, s.base as i64)?;
            values(h, nnz, s, t)
        }
        (rocsparse_format_csr, rocsparse_format_coo) => {
            csr2coo(h, s.rows, s.row, s.row_type, s.base as i64, t.row, t.row_type)?;
            cvt_idx(h, nnz, t.col, t.col_type, 1, 0, s.col, s.col_type, 1, 0)?;
            values(h, nnz, s, t)
        }
        (rocsparse_format_csr, rocsparse_format_coo_aos) => {
            csr2coo(h, s.rows, s.row, s.row_type, s.base as i64, buf, t.row_type)?;
            cvt_idx(h, nnz, t.ind, t.row_type, 2, 0, buf, t.row_type, 1, 0)?;
            cvt_idx(h, nnz, at(t.ind, isz), t.row_type, 2, 0, s.col, s.col_type, 1, 0)?;
            values(h, nnz, s, t)
        }
        (rocsparse_format_csr, rocsparse_format_csc) => {
            ensure!(s.row_type == t.col_type && s.col_type == t.row_type, NOT_IMPLEMENTED);
            if !t.val.is_null() && !s.val.is_null() {
                ensure!(s.data_type == t.data_type, NOT_IMPLEMENTED);
            }
            let lines = Lines { m: s.rows, n: s.cols, ptr: s.row, ind: s.col, pt: s.row_type, ix: s.col_type };
            transpose(h, &lines, nnz, s.val, s.data_type, t.col, t.row, t.val, s.base as i64, buf)
        }
        (rocsparse_format_csc, rocsparse_format_csr) => {
            let lines = Lines { m: s.cols, n: s.rows, ptr: s.col, ind: s.row, pt: s.col_type, ix: s.row_type };
            transpose(h, &lines, nnz, s.val, s.data_type, t.row, t.col, t.val, s.base as i64, buf)
        }
        (rocsparse_format_csr, rocsparse_format_ell) => csr2ell(h, s, t),
        (rocsparse_format_csr, rocsparse_format_bsr) => csr2bsr(h, s, t),
        (rocsparse_format_ell, rocsparse_format_csr) => ell2csr(h, s, t),
        (rocsparse_format_bsr, rocsparse_format_csr) => bsr2csr(h, s, t),
        _ => Err(INVALID_VALUE),
    }
}

/// rocSPARSE's `internal_spmat_transfer_from`: the arrays of `s` converted to those of `t`, of the same format and
/// sizes.
fn transfer(h: &Handle, s: &SpMat, t: &SpMat) -> Result {
    ensure!(t.format == s.format, INVALID_VALUE);
    ensure!(t.rows == s.rows && t.cols == s.cols && t.nnz == s.nnz, INVALID_SIZE);
    let (rows, cols, nnz) = (s.rows, s.cols, s.nnz);
    let (row, col, ind, val) = match s.format {
        rocsparse_format_csr => (rows + 1, nnz, 0, nnz),
        rocsparse_format_csc => (nnz, cols + 1, 0, nnz),
        rocsparse_format_coo => (nnz, nnz, 0, nnz),
        rocsparse_format_coo_aos => (0, 0, 2 * nnz, nnz),
        rocsparse_format_ell => (0, nnz, 0, nnz),
        rocsparse_format_bsr => (rows + 1, nnz, 0, s.block_dim * s.block_dim * nnz),
        _ => return Err(NOT_IMPLEMENTED),
    };
    if !s.row.is_null() {
        ensure!(!t.row.is_null(), INVALID_POINTER);
        cvt_idx(h, row, t.row, t.row_type, 1, 0, s.row, s.row_type, 1, 0)?;
    }
    if !s.col.is_null() {
        ensure!(!t.col.is_null(), INVALID_POINTER);
        cvt_idx(h, col, t.col, t.col_type, 1, 0, s.col, s.col_type, 1, 0)?;
    }
    if !s.ind.is_null() {
        ensure!(!t.ind.is_null(), INVALID_POINTER);
        cvt_idx(h, ind, t.ind, t.row_type, 1, 0, s.ind, s.row_type, 1, 0)?;
    }
    if !s.val.is_null() {
        ensure!(!t.val.is_null(), INVALID_POINTER);
        cvt_val(h, val, t.val, t.data_type, s.val, s.data_type)?;
    }
    Ok(())
}

/// rocSPARSE's `csr2coo`: the row index (plus `base`) of every entry of an `m`-row CSR matrix.
fn csr2coo(
    h: &Handle,
    m: i64,
    ptr: *const c_void,
    pt: rocsparse_indextype,
    base: i64,
    row: *mut c_void,
    rt: rocsparse_indextype,
) -> Result {
    if m <= 0 {
        return Ok(());
    }
    let (pt, rt) = (it(pt), it(rt));
    // SAFETY: m + 1 offsets and the row indices of their entries, the caller's.
    unsafe { launch(h, "csr2coo", m, &args![m, ptr, pt, base, row, rt]) }
}

/// rocSPARSE's `coo2csr`: the offsets of an `m`-row matrix from its `nnz` sorted row indices.
#[allow(clippy::too_many_arguments)]
fn coo2csr(
    h: &Handle,
    m: i64,
    nnz: i64,
    row: *const c_void,
    rt: rocsparse_indextype,
    ptr: *mut c_void,
    pt: rocsparse_indextype,
    base: i64,
) -> Result {
    if m <= 0 {
        return Ok(());
    }
    let (rt, pt) = (it(rt), it(pt));
    // SAFETY: nnz row indices and m + 1 offsets, the caller's.
    unsafe { launch(h, "coo2csr", m, &args![m, nnz, row, rt, ptr, pt, base]) }
}

/// A compressed matrix by lines: `m` lines of `n` positions, offsets `ptr` (type `pt`), indices `ind` (type `ix`).
struct Lines {
    m: i64,
    n: i64,
    ptr: *const c_void,
    ind: *const c_void,
    pt: rocsparse_indextype,
    ix: rocsparse_indextype,
}

/// The buffer of a transpose of `nnz` entries: the sort's arrays and the line of every entry.
fn transpose_bytes(nnz: i64) -> usize {
    let mut ws = Ws::sizing();
    Sort::take(nnz, &mut ws);
    ws.take::<i64>(nnz.max(1) as usize);
    ws.size()
}

/// rocSPARSE's `csr2csc_template`: the entries sorted stably by their index (rocPRIM's radix sort), the offsets of
/// the transposed lines from the sorted indices (`coo2csr`), and the old line of each entry (with its value when
/// both value arrays are given) moved to its place. The offsets and indices keep their types.
#[allow(clippy::too_many_arguments)]
fn transpose(
    h: &Handle,
    a: &Lines,
    nnz: i64,
    val: *const c_void,
    dt: rocsparse_datatype,
    tptr: *mut c_void,
    tind: *mut c_void,
    tval: *mut c_void,
    base: i64,
    buf: *mut c_void,
) -> Result {
    ensure!(!matches!(dt, rocsparse_datatype_f16_r | rocsparse_datatype_bf16_r), NOT_IMPLEMENTED);
    let (pt, ix) = (it(a.pt), it(a.ix));
    if nnz <= 0 {
        if a.n > 0 {
            let z: *const c_void = std::ptr::null();
            // SAFETY: n + 1 offsets, the caller's; no keys are read.
            unsafe { launch(h, "keys2ptr", a.n, &args![a.n, 0i64, z, tptr, pt, base]) }?;
        }
        return Ok(());
    }
    ptr!(buf);
    let mut ws = Ws::new(buf);
    let sort = Sort::take(nnz, &mut ws);
    let lines: *mut i64 = ws.take(nnz as usize);
    let (keys, ind) = (sort.keys(), a.ind);
    // SAFETY: nnz indices and as many keys.
    unsafe { launch(h, "idx2keys", nnz, &args![nnz, ind, ix, keys]) }?;
    sort.iota(h, &kernels::sconv)?;
    let (keys, perm) = sort.run(h, &kernels::sconv, bits_of((a.n + base).max(0) as u64))?;
    let (n, m) = (a.n, a.m);
    if n > 0 {
        // SAFETY: nnz sorted keys and n + 1 offsets.
        unsafe { launch(h, "keys2ptr", n, &args![n, nnz, keys, tptr, pt, base]) }?;
    }
    let i64t = it(rocsparse_indextype_i64);
    let src = a.ptr;
    if m > 0 {
        // SAFETY: m + 1 offsets and nnz line indices.
        unsafe { launch(h, "csr2coo", m, &args![m, src, pt, base, lines, i64t]) }?;
    }
    let numeric = !val.is_null() && !tval.is_null();
    let (vs, vd) = if numeric { (val, tval) } else { (std::ptr::null(), std::ptr::null_mut()) };
    let es = dsize(dt)? as i64;
    // SAFETY: nnz entries of each array.
    unsafe { launch(h, "permute", nnz, &args![nnz, perm, lines, i64t, tind, ix, vs, vd, es]) }
}

/// rocSPARSE's `csr2ell_width`: the longest row of `s`, read to the host.
fn csr_width(h: &Handle, s: &SpMat) -> Result<i64> {
    ensure!(s.row_type != rocsparse_indextype_u16, NOT_IMPLEMENTED);
    let m = s.rows;
    if m <= 0 {
        return Ok(0);
    }
    let w = h.scratch.as_ptr::<u64>();
    memset(h.stream, w.cast(), 0, 8)?;
    let (ptr, pt) = (s.row, it(s.row_type));
    // SAFETY: m + 1 offsets.
    unsafe { launch(h, "csr_width", m, &args![m, ptr, pt, w]) }?;
    Ok(download1(h.stream, w)? as i64)
}

/// rocSPARSE's `csr2ell`.
fn csr2ell(h: &Handle, s: &SpMat, t: &SpMat) -> Result {
    ensure!(s.col_type == t.row_type && s.col_type == t.col_type, NOT_IMPLEMENTED);
    if !t.val.is_null() && !s.val.is_null() {
        ensure!(s.data_type == t.data_type, NOT_IMPLEMENTED);
    }
    block_types(s.data_type)?;
    let m = s.rows;
    if m <= 0 || t.ell_width <= 0 {
        return Ok(());
    }
    let (ptr, pt, ind, ix, val, es) = (s.row, it(s.row_type), s.col, it(s.col_type), s.val, dsize(s.data_type)? as i64);
    let (cb, w, eind, et, eval, eb) = (s.base as i64, t.ell_width, t.col, it(t.col_type), t.val, t.base as i64);
    // SAFETY: the CSR arrays of m rows and the ELL arrays of m * width slots, the API's contract.
    unsafe { launch(h, "csr2ell", m, &args![m, ptr, pt, ind, ix, val, es, cb, w, eind, et, eval, eb]) }
}

/// rocSPARSE's `ell2csr_nnz`: the row offsets of `t`, and its number of entries read to the host.
fn ell2csr_nnz(h: &Handle, s: &SpMat, t: &SpMat) -> Result<i64> {
    ensure!(s.col_type != rocsparse_indextype_u16 && t.row_type != rocsparse_indextype_u16, NOT_IMPLEMENTED);
    if s.col_type == rocsparse_indextype_i32 {
        ensure!(s.rows <= i32::MAX as i64 && s.cols <= i32::MAX as i64, INVALID_VALUE);
        ensure!(s.ell_width <= i32::MAX as i64, INVALID_VALUE);
    }
    let (m, n, w) = (s.rows, s.cols, s.ell_width);
    if m <= 0 {
        return Ok(0);
    }
    ptr!(t.row);
    let (eind, et, eb, ptr, pt, base) = (s.col, it(s.col_type), s.base as i64, t.row, it(t.row_type), t.base as i64);
    // SAFETY: the ELL indices of m * width slots and m + 1 offsets.
    unsafe { launch(h, "ell_count", m, &args![m, n, w, eind, et, eb, ptr, pt, base]) }?;
    scan(h, m, t.row, t.row_type)?;
    read_at(h, t.row, t.row_type, m, base)
}

/// rocSPARSE's `ell2csr`.
fn ell2csr(h: &Handle, s: &SpMat, t: &SpMat) -> Result {
    ensure!(s.data_type == t.data_type && t.col_type == s.col_type, NOT_IMPLEMENTED);
    ensure!(
        matches!(
            s.data_type,
            rocsparse_datatype_f32_r | rocsparse_datatype_f64_r | rocsparse_datatype_f32_c | rocsparse_datatype_f64_c
        ),
        NOT_IMPLEMENTED
    );
    let (m, n, w) = (s.rows, s.cols, s.ell_width);
    if m <= 0 {
        return Ok(());
    }
    let (eind, et, eval, es, eb) = (s.col, it(s.col_type), s.val, dsize(s.data_type)? as i64, s.base as i64);
    let (ptr, pt, ind, ix, val, base) = (t.row, it(t.row_type), t.col, it(t.col_type), t.val, t.base as i64);
    // SAFETY: the ELL arrays of m * width slots and the CSR arrays its offsets give.
    unsafe { launch(h, "ell2csr", m, &args![m, n, w, eind, et, eval, es, eb, ptr, pt, ind, ix, val, base]) }
}

/// rocSPARSE's `csr2bsr_nnz`: the block row offsets of `t`, and its number of blocks read to the host.
fn csr2bsr_nnz(h: &Handle, s: &SpMat, t: &SpMat) -> Result<i64> {
    ensure!(t.row_type == s.row_type, NOT_IMPLEMENTED);
    ensure!(s.row_type != rocsparse_indextype_u16 && s.col_type != rocsparse_indextype_u16, NOT_IMPLEMENTED);
    let (m, bd) = (s.rows, t.block_dim);
    ensure!(bd > 0, INVALID_SIZE);
    let mb = (m + bd - 1) / bd;
    if mb <= 0 {
        return Ok(0);
    }
    ptr!(t.row);
    let (ptr, pt, ind, ix, base) = (s.row, it(s.row_type), s.col, it(s.col_type), s.base as i64);
    let (bptr, bpt, bbase) = (t.row, it(t.row_type), t.base as i64);
    // SAFETY: the CSR arrays of m rows and mb + 1 block row offsets.
    unsafe { launch(h, "csr2bsr_count", mb, &args![m, mb, bd, ptr, pt, ind, ix, base, bptr, bpt, bbase]) }?;
    scan(h, mb, t.row, t.row_type)?;
    read_at(h, t.row, t.row_type, mb, bbase)
}

/// rocSPARSE's `csr2bsr`.
fn csr2bsr(h: &Handle, s: &SpMat, t: &SpMat) -> Result {
    ensure!(s.row_type == t.row_type && s.col_type == t.col_type, NOT_IMPLEMENTED);
    if !t.val.is_null() && !s.val.is_null() {
        ensure!(s.data_type == t.data_type, NOT_IMPLEMENTED);
    }
    ensure!(t.data_type == s.data_type, NOT_IMPLEMENTED);
    block_types(s.data_type)?;
    let (m, bd) = (s.rows, t.block_dim);
    ensure!(bd > 0, INVALID_SIZE);
    let mb = (m + bd - 1) / bd;
    if mb <= 0 {
        return Ok(());
    }
    let dircol = (t.block_dir == rocsparse_direction_::rocsparse_direction_column) as i64;
    let (ptr, pt, ind, ix, val, es, base) =
        (s.row, it(s.row_type), s.col, it(s.col_type), s.val, dsize(s.data_type)? as i64, s.base as i64);
    let (bptr, bpt, bind, bit, bval, bbase) = (t.row, it(t.row_type), t.col, it(t.col_type), t.val, t.base as i64);
    let a = args![m, mb, bd, dircol, ptr, pt, ind, ix, val, es, base, bptr, bpt, bind, bit, bval, bbase];
    // SAFETY: the CSR arrays and the BSR arrays its analysis sized.
    unsafe { launch(h, "csr2bsr", mb, &a) }
}

/// rocSPARSE's `bsr2csr`.
fn bsr2csr(h: &Handle, s: &SpMat, t: &SpMat) -> Result {
    ensure!(s.row_type == t.row_type && s.col_type == t.col_type, NOT_IMPLEMENTED);
    if !t.val.is_null() && !s.val.is_null() {
        ensure!(s.data_type == t.data_type, NOT_IMPLEMENTED);
    }
    block_types(t.data_type)?;
    let (mb, bd) = (s.rows, s.block_dim);
    if mb <= 0 || bd <= 0 {
        return Ok(());
    }
    let dircol = (s.block_dir == rocsparse_direction_::rocsparse_direction_column) as i64;
    let (bptr, pt, bind, ix, bval, es, bbase) =
        (s.row, it(s.row_type), s.col, it(s.col_type), s.val, dsize(s.data_type)? as i64, s.base as i64);
    let (ptr, ind, val, base) = (t.row, t.col, t.val, t.base as i64);
    let a = args![mb, bd, dircol, bptr, pt, bind, ix, bval, es, bbase, ptr, ind, val, base];
    // SAFETY: the BSR arrays and the CSR arrays of mb * bd rows.
    unsafe { launch(h, "bsr2csr", mb * bd, &a) }
}

unsafe fn sparse_to_sparse_buffer_size(
    handle: rocsparse_handle,
    descr: rocsparse_sparse_to_sparse_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    stage: rocsparse_sparse_to_sparse_stage,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<S2S, _>(descr, INVALID_POINTER) }?;
    // SAFETY: as above.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(stage <= 1, INVALID_VALUE);
    ptr!(buffer_size);
    let st = if stage == 0 { Stage::SizeAnalysis } else { Stage::SizeCompute };
    let mut size = 0;
    s2s(h, d, s, t, st, &mut size, std::ptr::null_mut())?;
    // SAFETY: checked above.
    unsafe { buffer_size.write(size) };
    Ok(())
}

unsafe fn sparse_to_sparse(
    handle: rocsparse_handle,
    descr: rocsparse_sparse_to_sparse_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    stage: rocsparse_sparse_to_sparse_stage,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<S2S, _>(descr, INVALID_POINTER) }?;
    // SAFETY: as above.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(stage <= 1, INVALID_VALUE);
    ensure!(!(buffer_size > 0 && buffer.is_null()), INVALID_POINTER);
    let st = if stage == 0 { Stage::Analysis } else { Stage::Compute };
    let mut size = buffer_size;
    s2s(h, d, s, t, st, &mut size, buffer)
}

// --- extract ---

/// `rocsparse_extract_descr`: the direction of the matrices (CSC by columns) and the device count of the analysis
/// (`m_device_nnz`, allocated with the descriptor).
pub struct Extract {
    by_col: bool,
    nnz: DevMem,
}

unsafe fn create_extract_descr(
    descr: *mut rocsparse_extract_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    alg: rocsparse_extract_alg,
) -> Result {
    ptr!(descr);
    // SAFETY: descriptors, the API's contract.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(alg == 0, INVALID_VALUE);
    ensure!(s.format == t.format, INTERNAL_ERROR);
    ensure!(matches!(s.format, rocsparse_format_csr | rocsparse_format_csc), NOT_IMPLEMENTED);
    ensure!(s.descr.storage == t.descr.storage, INTERNAL_ERROR);
    let nnz = DevMem::zeroed_persistent(8)?;
    // SAFETY: checked above.
    unsafe { descr.write(boxed(Extract { by_col: s.format == rocsparse_format_csc, nnz })) };
    Ok(())
}

unsafe fn destroy_extract_descr(descr: rocsparse_extract_descr) -> Result {
    // SAFETY: made by `create_extract_descr`, the API's contract.
    unsafe { unbox::<Extract, _>(descr) };
    Ok(())
}

/// The index types of an extraction (the target's offsets and indices, which rocSPARSE reads the source's arrays
/// as), checked as rocSPARSE's analysis checks them.
fn extract_types(d: &Extract, t: &SpMat) -> Result<(rocsparse_indextype, rocsparse_indextype)> {
    let (pt, ix) = if d.by_col { (t.col_type, t.row_type) } else { (t.row_type, t.col_type) };
    ensure!(pt != rocsparse_indextype_u16 && ix != rocsparse_indextype_u16, NOT_IMPLEMENTED);
    Ok((pt, ix))
}

unsafe fn extract_buffer_size(
    handle: rocsparse_handle,
    descr: rocsparse_extract_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    stage: rocsparse_extract_stage,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<Extract, _>(descr, INVALID_POINTER) }?;
    // SAFETY: as above.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(stage <= 1, INVALID_VALUE);
    ptr!(buffer_size);
    if stage == rocsparse_extract_stage_::rocsparse_extract_stage_analysis {
        let (pt, _) = extract_types(d, t)?;
        let max = if wide(pt) { i64::MAX } else { i32::MAX as i64 };
        ensure!(s.rows <= max && s.cols <= max, INTERNAL_ERROR);
    }
    // The scan of the analysis runs in place: neither stage needs a buffer.
    // SAFETY: checked above.
    unsafe { buffer_size.write(0) };
    Ok(())
}

unsafe fn extract_nnz(handle: rocsparse_handle, descr: rocsparse_extract_descr, nnz: *mut i64) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<Extract, _>(descr, INVALID_POINTER) }?;
    ptr!(nnz);
    // rocSPARSE copies the count in stream order, without waiting.
    copy(h.stream, nnz.cast(), d.nnz.as_ptr(), 8)
}

unsafe fn extract(
    handle: rocsparse_handle,
    descr: rocsparse_extract_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    stage: rocsparse_extract_stage,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<Extract, _>(descr, INVALID_POINTER) }?;
    // SAFETY: as above.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(stage <= 1, INVALID_VALUE);
    ensure!(!(buffer_size > 0 && buffer.is_null()), INVALID_POINTER);
    ensure!(matches!(s.format, rocsparse_format_csr | rocsparse_format_csc), NOT_IMPLEMENTED);
    let (pt, ix) = extract_types(d, t)?;
    let jmax = if wide(ix) { i64::MAX } else { i32::MAX as i64 };
    let imax = if wide(pt) { i64::MAX } else { i32::MAX as i64 };
    ensure!(s.rows <= jmax && s.cols <= jmax && s.nnz <= imax, INTERNAL_ERROR);
    let (sp, si, lines) = if d.by_col { (s.col, s.row, s.cols) } else { (s.row, s.col, s.rows) };
    let (tp, ti) = if d.by_col { (t.col, t.row) } else { (t.row, t.col) };
    let lower = t.descr.fill == rocsparse_fill_mode_::rocsparse_fill_mode_lower;
    let before = (lower != d.by_col) as i64;
    let unit = (t.descr.diag == rocsparse_diag_type_::rocsparse_diag_type_unit) as i64;
    let (sb, tb, ptt, ixt) = (s.base as i64, t.base as i64, it(pt), it(ix));
    if stage == rocsparse_extract_stage_::rocsparse_extract_stage_analysis {
        let a = args![lines, sp, ptt, si, ixt, sb, before, unit, tp, tb];
        // SAFETY: the source's arrays of `lines` lines and the target's offsets, the API's contract.
        unsafe { launch(h, "extract_count", lines, &a) }?;
        scan(h, lines, tp, pt)?;
        let out = d.nnz.as_ptr::<i64>();
        // SAFETY: lines + 1 offsets and the descriptor's count.
        return unsafe { launch(h, "grab", 1, &args![tp, ptt, lines, tb, out]) };
    }
    let (sv, tv, es) = (s.val, t.val, dsize(s.data_type)? as i64);
    let a = args![lines, sp, ptt, si, ixt, sv, es, sb, before, unit, tp, ti, tv, tb];
    // SAFETY: the source's arrays and the target's, sized by the analysis, the API's contract.
    unsafe { launch(h, "extract_fill", lines, &a) }
}

// --- check_spmat ---

/// The value types rocSPARSE's matrix checks are instantiated for.
fn check_type(dt: rocsparse_datatype) -> Result {
    ensure!(
        matches!(
            dt,
            rocsparse_datatype_f32_r | rocsparse_datatype_f64_r | rocsparse_datatype_f32_c | rocsparse_datatype_f64_c
        ),
        NOT_IMPLEMENTED
    );
    Ok(())
}

/// The argument checks of the `check_matrix_*` function `m` goes to.
fn check_args(m: &SpMat) -> Result {
    let d = &m.descr;
    ensure!(m.base <= 1 && d.mtype <= 3 && d.fill <= 1 && d.storage <= 1, INVALID_VALUE);
    let general = d.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general;
    match m.format {
        rocsparse_format_ell => ensure!(general, INVALID_VALUE),
        rocsparse_format_bsr => ensure!(m.block_dim > 0, INVALID_SIZE),
        _ => {}
    }
    ensure!(general || m.rows == m.cols, INVALID_SIZE);
    Ok(())
}

/// rocSPARSE's `check_spmat_template` for the value type `T`: the buffer size, or the first fault in the data.
unsafe fn check_typed<T: Scalar>(
    h: &Handle,
    m: &SpMat,
    ix: Ix,
    compute: bool,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result<i32> {
    use util::CHECK_BUFFER;
    check_args(m)?;
    let d = &m.descr;
    let val = m.val as *const T;
    let lower = d.fill == rocsparse_fill_mode_::rocsparse_fill_mode_lower;
    if !compute {
        let bytes = match m.format {
            rocsparse_format_coo if m.nnz == 0 => 0,
            rocsparse_format_ell if m.rows * m.ell_width == 0 => 0,
            _ => CHECK_BUFFER,
        };
        ptr!(buffer_size);
        // SAFETY: a host pointer, the API's contract.
        unsafe { buffer_size.write(bytes) };
        return Ok(0);
    }
    let (base, mt, storage) = (m.base, d.mtype, d.storage);
    // SAFETY (each core): the matrix's arrays, the API's contract.
    match m.format {
        rocsparse_format_coo => {
            if m.nnz == 0 {
                return Ok(0);
            }
            ptr!(temp_buffer);
            let (r, c, fill) = (m.row, m.col, d.fill);
            unsafe { util::coo_core(h, ix, m.rows, m.cols, m.nnz, val, r, c, base, mt, fill, storage, temp_buffer) }
        }
        rocsparse_format_csr | rocsparse_format_csc => {
            ptr!(temp_buffer);
            let csc = m.format == rocsparse_format_csc;
            let (lines, minor, p, i) =
                if csc { (m.cols, m.rows, m.col, m.row) } else { (m.rows, m.cols, m.row, m.col) };
            if lines == 0 {
                ensure!(m.nnz == 0, INVALID_VALUE);
                return Ok(0);
            }
            // A CSC matrix is the CSR matrix of its transpose: the other triangle.
            let fill = match (csc, lower) {
                (true, true) => rocsparse_fill_mode_::rocsparse_fill_mode_upper,
                (true, false) => rocsparse_fill_mode_::rocsparse_fill_mode_lower,
                _ => d.fill,
            };
            unsafe { util::csr_core(h, ix, lines, minor, m.nnz, val, p, i, base, mt, fill, storage, temp_buffer) }
        }
        rocsparse_format_ell => {
            if m.rows * m.ell_width == 0 {
                return Ok(0);
            }
            ptr!(temp_buffer);
            unsafe { util::ell_core(h, ix, m.rows, m.cols, m.ell_width, val, m.col, base, storage, temp_buffer) }
        }
        _ => {
            ptr!(temp_buffer);
            let (bd, dir) = (m.block_dim, m.block_dir);
            let (r, c, fill) = (m.row, m.col, d.fill);
            unsafe {
                util::gebsr_core(
                    h,
                    ix,
                    dir,
                    m.rows,
                    m.cols,
                    m.nnz,
                    bd,
                    bd,
                    val,
                    r,
                    c,
                    base,
                    mt,
                    fill,
                    storage,
                    temp_buffer,
                )
            }
        }
    }
}

unsafe fn check_spmat(
    handle: rocsparse_handle,
    mat: rocsparse_const_spmat_descr,
    data_status_out: *mut rocsparse_data_status,
    stage: rocsparse_check_spmat_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let m = unsafe { SpMat::get(mat) }?;
    ptr!(data_status_out);
    ensure!(stage <= 1, INVALID_VALUE);
    ensure!(!(buffer_size.is_null() && temp_buffer.is_null()), INVALID_POINTER);
    // rocSPARSE checks the first matrix of a batch (rocsparse_check_spmat.cpp of ROCm 7.2.4 reads no batch), with
    // its index types I (offsets) and J: 32-bit pairs and 64-bit offsets with either.
    let (i, j) = if m.format == rocsparse_format_csc { (m.col_type, m.row_type) } else { (m.row_type, m.col_type) };
    ensure!(i != rocsparse_indextype_u16 && j != rocsparse_indextype_u16, NOT_IMPLEMENTED);
    ensure!(!(i == rocsparse_indextype_i32 && j == rocsparse_indextype_i64), NOT_IMPLEMENTED);
    check_type(m.data_type)?;
    ensure!(
        matches!(
            m.format,
            rocsparse_format_coo
                | rocsparse_format_csr
                | rocsparse_format_csc
                | rocsparse_format_ell
                | rocsparse_format_bsr
        ),
        NOT_IMPLEMENTED
    );
    // COO and ELL index both arrays with I.
    let ix = match m.format {
        rocsparse_format_coo | rocsparse_format_ell => Ix { ptr: wide(i), ind: wide(i) },
        _ => Ix { ptr: wide(i), ind: wide(j) },
    };
    let compute = stage == rocsparse_check_spmat_stage_::rocsparse_check_spmat_stage_compute;
    // SAFETY: the API's contract.
    let st = unsafe {
        match m.data_type {
            rocsparse_datatype_f32_r => check_typed::<f32>(h, m, ix, compute, buffer_size, temp_buffer),
            rocsparse_datatype_f64_r => check_typed::<f64>(h, m, ix, compute, buffer_size, temp_buffer),
            rocsparse_datatype_f32_c => {
                check_typed::<rocsparse_float_complex>(h, m, ix, compute, buffer_size, temp_buffer)
            }
            _ => check_typed::<rocsparse_double_complex>(h, m, ix, compute, buffer_size, temp_buffer),
        }
    }?;
    if !compute {
        return Ok(());
    }
    let st = st as rocsparse_data_status;
    if is_host(data_status_out.cast()) {
        // SAFETY: a host pointer.
        unsafe { data_status_out.write(st) };
        Ok(())
    } else {
        upload(h.stream, data_status_out, &[st])
    }
}
