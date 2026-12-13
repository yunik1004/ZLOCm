//! Compression of CSR matrices (dropping small entries), matrix checks (`check_matrix_*`, which report the first
//! data fault found as a `rocsparse_data_status`) and BSR padding, all on zlocm's kernels of `cu/util.cu`; and the
//! device helpers the pruning and coloring modules share (row pointer scans, results by pointer mode).

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    nnz_compress => [rocsparse_snnz_compress, rocsparse_dnnz_compress, rocsparse_cnnz_compress,
        rocsparse_znnz_compress],
    csr2csr_compress => [rocsparse_scsr2csr_compress, rocsparse_dcsr2csr_compress, rocsparse_ccsr2csr_compress,
        rocsparse_zcsr2csr_compress],
    check_coo_buffer_size => [rocsparse_scheck_matrix_coo_buffer_size, rocsparse_dcheck_matrix_coo_buffer_size,
        rocsparse_ccheck_matrix_coo_buffer_size, rocsparse_zcheck_matrix_coo_buffer_size],
    check_coo => [rocsparse_scheck_matrix_coo, rocsparse_dcheck_matrix_coo, rocsparse_ccheck_matrix_coo,
        rocsparse_zcheck_matrix_coo],
    check_csr_buffer_size => [rocsparse_scheck_matrix_csr_buffer_size, rocsparse_dcheck_matrix_csr_buffer_size,
        rocsparse_ccheck_matrix_csr_buffer_size, rocsparse_zcheck_matrix_csr_buffer_size],
    check_csr => [rocsparse_scheck_matrix_csr, rocsparse_dcheck_matrix_csr, rocsparse_ccheck_matrix_csr,
        rocsparse_zcheck_matrix_csr],
    check_csc_buffer_size => [rocsparse_scheck_matrix_csc_buffer_size, rocsparse_dcheck_matrix_csc_buffer_size,
        rocsparse_ccheck_matrix_csc_buffer_size, rocsparse_zcheck_matrix_csc_buffer_size],
    check_csc => [rocsparse_scheck_matrix_csc, rocsparse_dcheck_matrix_csc, rocsparse_ccheck_matrix_csc,
        rocsparse_zcheck_matrix_csc],
    check_ell_buffer_size => [rocsparse_scheck_matrix_ell_buffer_size, rocsparse_dcheck_matrix_ell_buffer_size,
        rocsparse_ccheck_matrix_ell_buffer_size, rocsparse_zcheck_matrix_ell_buffer_size],
    check_ell => [rocsparse_scheck_matrix_ell, rocsparse_dcheck_matrix_ell, rocsparse_ccheck_matrix_ell,
        rocsparse_zcheck_matrix_ell],
    check_gebsr_buffer_size => [rocsparse_scheck_matrix_gebsr_buffer_size, rocsparse_dcheck_matrix_gebsr_buffer_size,
        rocsparse_ccheck_matrix_gebsr_buffer_size, rocsparse_zcheck_matrix_gebsr_buffer_size],
    check_gebsr => [rocsparse_scheck_matrix_gebsr, rocsparse_dcheck_matrix_gebsr, rocsparse_ccheck_matrix_gebsr,
        rocsparse_zcheck_matrix_gebsr],
    check_gebsc_buffer_size => [rocsparse_scheck_matrix_gebsc_buffer_size, rocsparse_dcheck_matrix_gebsc_buffer_size,
        rocsparse_ccheck_matrix_gebsc_buffer_size, rocsparse_zcheck_matrix_gebsc_buffer_size],
    check_gebsc => [rocsparse_scheck_matrix_gebsc, rocsparse_dcheck_matrix_gebsc, rocsparse_ccheck_matrix_gebsc,
        rocsparse_zcheck_matrix_gebsc],
    bsrpad_value => [rocsparse_sbsrpad_value, rocsparse_dbsrpad_value, rocsparse_cbsrpad_value,
        rocsparse_zbsrpad_value],
);

/// `Err(INVALID_POINTER)` when an array of a positive size is null (rocSPARSE's `ROCSPARSE_CHECKARG_ARRAY`).
macro_rules! arr {
    ($($n:expr, $p:expr);+ $(;)?) => {
        $(if ($n as i64) > 0 && $p.is_null() {
            return Err($crate::core::INVALID_POINTER);
        })+
    };
}
pub(crate) use arr;

pub(crate) const SORTED: rocsparse_storage_mode = rocsparse_storage_mode_::rocsparse_storage_mode_sorted;
const GENERAL: rocsparse_matrix_type = rocsparse_matrix_type_::rocsparse_matrix_type_general;
const LOWER: rocsparse_fill_mode = rocsparse_fill_mode_::rocsparse_fill_mode_lower;
const UPPER: rocsparse_fill_mode = rocsparse_fill_mode_::rocsparse_fill_mode_upper;

/// The bytes the matrix checks use of a temporary buffer: the device copy of the data status.
pub(crate) const CHECK_BUFFER: usize = 256;

/// A launch of one block of 1024 threads.
///
/// # Safety
/// As `Handle::launch_shape`.
unsafe fn launch_block(h: &Handle, name: &str, args: &[*const c_void]) -> Result {
    // SAFETY: the caller's.
    unsafe { h.launch_shape(&kernels::util, name, Shape::linear(1024, 1024), args) }
}

/// Writes `v` through `p`, a device pointer in device pointer mode, else a host one.
pub(crate) fn set_result(h: &Handle, p: *mut i32, v: i32) -> Result {
    if h.device_scalars() {
        upload(h.stream, p, &[v])
    } else {
        // SAFETY: a host pointer, the API's contract.
        unsafe { put(p, v) }
    }
}

/// Every one of the `m + 1` row offsets at `row_ptr` set to `base` (an empty matrix).
pub(crate) fn fill_row_ptr(h: &Handle, m: i64, base: i32, row_ptr: *mut i32) -> Result {
    let n = m + 1;
    // SAFETY: `row_ptr` holds m + 1 offsets, the API's contract.
    unsafe { h.launch(&kernels::util, "fill_i32", n as u64, &args![n, base, row_ptr]) }
}

/// Turns the counts at `row_ptr[1..=m]` into row offsets: `row_ptr[0] = base`, then the inclusive scan.
pub(crate) fn scan_row_ptr(h: &Handle, m: i64, base: i32, row_ptr: *mut i32) -> Result {
    upload(h.stream, row_ptr, &[base])?;
    let n = m + 1;
    // SAFETY: `row_ptr` holds m + 1 offsets, the API's contract.
    unsafe { launch_block(h, "scan_i32", &args![n, row_ptr]) }
}

/// `row_ptr[m] - row_ptr[0]` written through `dst` by pointer mode.
pub(crate) fn nnz_result(h: &Handle, m: i64, row_ptr: *const i32, dst: *mut i32) -> Result {
    h.result(dst, |d| {
        // SAFETY: `row_ptr` holds m + 1 offsets, `d` one value.
        unsafe { launch_block(h, "nnz_total", &args![m, row_ptr, d]) }
    })
}

/// The entries of a CSR matrix of `m` rows, `row_ptr[m] - row_ptr[0]`, read to the host.
pub(crate) fn nnz_of(h: &Handle, m: i64, row_ptr: *const i32) -> Result<i64> {
    nnz_of_ix(h, m, row_ptr.cast(), false)
}

/// `nnz_of` for offsets of 64-bit integers (`wide`) or 32-bit ones.
pub(crate) fn nnz_of_ix(h: &Handle, m: i64, row_ptr: *const c_void, wide: bool) -> Result<i64> {
    if wide {
        let p = row_ptr.cast::<i64>();
        let first = download1(h.stream, p)?;
        // SAFETY: within the m + 1 offsets, the API's contract.
        Ok(download1(h.stream, unsafe { p.add(m as usize) })? - first)
    } else {
        let p = row_ptr.cast::<i32>();
        let first = download1(h.stream, p)?;
        // SAFETY: within the m + 1 offsets, the API's contract.
        Ok(download1(h.stream, unsafe { p.add(m as usize) })? as i64 - first as i64)
    }
}

/// The index types of a matrix the checks take: offsets (`ptr`) and indices (`ind`) of 64-bit integers or 32-bit
/// ones. The kernels of `cu/util.cu` have the pairs rocSPARSE's checks have: both 32-bit, 64-bit offsets with
/// either.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Ix {
    pub ptr: bool,
    pub ind: bool,
}

impl Ix {
    /// rocSPARSE's `rocsparse_int` arrays.
    pub const I32: Ix = Ix { ptr: false, ind: false };

    /// The suffix of a kernel over offsets and indices.
    fn ij(self) -> &'static str {
        match (self.ptr, self.ind) {
            (false, false) => "ii",
            (true, false) => "li",
            _ => "ll",
        }
    }

    /// The suffix of a kernel over one index type (the offsets').
    fn i(self) -> &'static str {
        if self.ptr { "i64" } else { "i32" }
    }
}

/// `counts[i]`: the entries of row `i` of a CSR matrix whose magnitude exceeds the real part of `tol`.
///
/// # Safety
/// The arrays hold an `m`-row matrix's offsets and values, `counts` m values, `tol` a valid scalar.
pub(crate) unsafe fn count_kept<T: Scalar>(
    h: &Handle,
    m: i64,
    base: i32,
    val: *const T,
    row_ptr: *const i32,
    counts: *mut i32,
    tol: Scal<T>,
) -> Result {
    // SAFETY: the caller's.
    unsafe {
        h.launch(
            &kernels::util,
            &format!("nnz_compress_{}", T::T),
            m as u64,
            &args![m, base, val, row_ptr, counts, tol],
        )
    }
}

/// Copies the entries of a CSR matrix whose magnitude exceeds the real part of `tol` into C, whose offsets
/// `row_ptr_c` count them; column indices change from `base_a` to `base_c`.
///
/// # Safety
/// The arrays hold the matrices A and C of `m` rows, `tol` a valid scalar.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn copy_kept<T: Scalar>(
    h: &Handle,
    m: i64,
    base_a: i32,
    val_a: *const T,
    row_ptr_a: *const i32,
    col_a: *const i32,
    base_c: i32,
    val_c: *mut T,
    row_ptr_c: *const i32,
    col_c: *mut i32,
    tol: Scal<T>,
) -> Result {
    let name = format!("compress_{}", T::T);
    let a = args![m, base_a, val_a, row_ptr_a, col_a, base_c, val_c, row_ptr_c, col_c, tol];
    // SAFETY: the caller's.
    unsafe { h.launch(&kernels::util, &name, m as u64, &a) }
}

/// Whether the real part of `tol` is below 0, rocSPARSE's test of a tolerance (NaN passes).
fn negative<T: Scalar>(tol: T) -> bool {
    tol.re() < 0.0
}

/// `nnz_per_row[i]`: the entries of row `i` of A whose magnitude exceeds `real(tol)`, `nnz_c` their total (by
/// pointer mode).
#[allow(clippy::too_many_arguments)]
unsafe fn nnz_compress<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    val: *const T,
    row_ptr: *const rocsparse_int,
    nnz_per_row: *mut rocsparse_int,
    nnz_c: *mut rocsparse_int,
    tol: T,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr_a) }?;
    ensure!(d.storage == SORTED, REQUIRES_SORTED_STORAGE);
    ensure!(!negative(tol), INVALID_VALUE);
    if m == 0 {
        if !nnz_c.is_null() {
            set_result(h, nnz_c, 0)?;
        }
        return Ok(());
    }
    arr!(m, row_ptr);
    ptr!(nnz_per_row, nnz_c);
    let m = m as i64;
    let nnz_a = nnz_of(h, m, row_ptr)?;
    ensure!(nnz_a >= 0, INVALID_SIZE);
    arr!(nnz_a, val);
    // SAFETY: the arrays of an m-row matrix, the API's contract.
    unsafe { count_kept(h, m, d.base as i32, val, row_ptr, nnz_per_row, Scal::value(tol)) }?;
    h.result(nnz_c, |dst| {
        // SAFETY: `nnz_per_row` holds m counts, `dst` one value.
        unsafe { launch_block(h, "sum_i32", &args![m, nnz_per_row, dst]) }
    })
}

/// C: the entries of A whose magnitude exceeds `real(tol)`, rows counted by `nnz_per_row` (of `nnz_compress`).
#[allow(clippy::too_many_arguments)]
unsafe fn csr2csr_compress<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    val_a: *const T,
    row_ptr_a: *const rocsparse_int,
    col_a: *const rocsparse_int,
    nnz_a: rocsparse_int,
    nnz_per_row: *const rocsparse_int,
    val_c: *mut T,
    row_ptr_c: *mut rocsparse_int,
    col_c: *mut rocsparse_int,
    tol: T,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr_a) }?;
    ensure!(d.storage == SORTED, REQUIRES_SORTED_STORAGE);
    size!(m, n);
    arr!(nnz_a, val_a; m, row_ptr_a; nnz_a, col_a);
    size!(nnz_a);
    arr!(m, nnz_per_row; m, row_ptr_c);
    ensure!(!negative(tol), INVALID_VALUE);
    if m == 0 || n == 0 {
        return Ok(());
    }
    let m = m as i64;
    let base = d.base as i32;
    // SAFETY: within the m + 1 offsets of C, the API's contract.
    copy(h.stream, unsafe { row_ptr_c.add(1) }.cast(), nnz_per_row.cast(), m as usize * 4)?;
    scan_row_ptr(h, m, base, row_ptr_c)?;
    if val_c.is_null() || col_c.is_null() {
        let nnz_c = nnz_of(h, m, row_ptr_c)?;
        arr!(nnz_c, val_c; nnz_c, col_c);
    }
    // SAFETY: the matrices' arrays, the API's contract.
    unsafe { copy_kept(h, m, base, val_a, row_ptr_a, col_a, base, val_c, row_ptr_c, col_c, Scal::value(tol)) }
}

/// The checks of the enum arguments of the matrix checks: `INVALID_VALUE` when out of range.
fn check_enums(
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
) -> Result {
    ensure!(base <= 1, INVALID_VALUE);
    ensure!(mtype <= 3, INVALID_VALUE);
    ensure!(uplo <= 1, INVALID_VALUE);
    ensure!(storage <= 1, INVALID_VALUE);
    Ok(())
}

/// Runs `launch` with a device status zeroed in `temp_buffer` and returns the status it leaves.
fn run_check(h: &Handle, temp_buffer: *mut c_void, launch: impl FnOnce(*mut i32) -> Result) -> Result<i32> {
    let status: *mut i32 = temp_buffer.cast();
    memset(h.stream, status.cast(), 0, 4)?;
    launch(status)?;
    download1(h.stream, status)
}

/// Writes `status` to the host `data_status`.
fn report(data_status: *mut rocsparse_data_status, status: i32) -> Result {
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(data_status, status as rocsparse_data_status) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn check_coo_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    val: *const T,
    row_ind: *const rocsparse_int,
    col_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    arr!(nnz, val; nnz, row_ind; nnz, col_ind);
    check_enums(base, mtype, uplo, storage)?;
    ptr!(buffer_size);
    ensure!(mtype == GENERAL || m == n, INVALID_SIZE);
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, if nnz == 0 { 0 } else { CHECK_BUFFER }) }
}

/// `data_status`: the first fault (in rocSPARSE's order per entry) of a COO matrix, or success.
#[allow(clippy::too_many_arguments)]
unsafe fn check_coo<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    val: *const T,
    row_ind: *const rocsparse_int,
    col_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    data_status: *mut rocsparse_data_status,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    arr!(nnz, val; nnz, row_ind; nnz, col_ind);
    check_enums(base, mtype, uplo, storage)?;
    ptr!(data_status);
    if nnz > 0 {
        ptr!(temp_buffer);
    }
    ensure!(mtype == GENERAL || m == n, INVALID_SIZE);
    if nnz == 0 {
        return report(data_status, 0);
    }
    let (m, n, nnz) = (m as i64, n as i64, nnz as i64);
    let (rows, cols) = (row_ind.cast(), col_ind.cast());
    // SAFETY: the API's contract.
    let st = unsafe { coo_core(h, Ix::I32, m, n, nnz, val, rows, cols, base, mtype, uplo, storage, temp_buffer) }?;
    report(data_status, st)
}

/// The COO check after its argument checks (`nnz` > 0): the fault found, entries in order.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn coo_core<T: Scalar>(
    h: &Handle,
    ix: Ix,
    m: i64,
    n: i64,
    nnz: i64,
    val: *const T,
    row_ind: *const c_void,
    col_ind: *const c_void,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    temp_buffer: *mut c_void,
) -> Result<i32> {
    let base = base as i32;
    run_check(h, temp_buffer, |status| {
        let a = args![m, n, nnz, val, row_ind, col_ind, base, mtype, uplo, storage, status];
        // SAFETY: the COO arrays hold nnz entries, the caller's.
        unsafe { h.launch(&kernels::util, &format!("check_coo_{}_{}", T::T, ix.i()), nnz as u64, &a) }
    })
}

/// The argument checks common to the CSR and CSC checks (`m` rows of the compressed dimension `outer`).
#[allow(clippy::too_many_arguments)]
fn compressed_args<T>(
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    outer: rocsparse_int,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
) -> Result {
    size!(m, n, nnz);
    arr!(nnz, val; outer, ptr; nnz, ind);
    check_enums(base, mtype, uplo, storage)
}

#[allow(clippy::too_many_arguments)]
unsafe fn check_csr_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    val: *const T,
    row_ptr: *const rocsparse_int,
    col_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    compressed_args(m, n, nnz, m, val, row_ptr, col_ind, base, mtype, uplo, storage)?;
    ptr!(buffer_size);
    ensure!(mtype == GENERAL || m == n, INVALID_SIZE);
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, CHECK_BUFFER) }
}

/// The CSR check of an `m`×`n` matrix after its argument checks: `INVALID_VALUE` when the offsets do not span `nnz`
/// entries, else the fault found (offsets first, then the entries of each row in order).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn csr_core<T: Scalar>(
    h: &Handle,
    ix: Ix,
    m: i64,
    n: i64,
    nnz: i64,
    val: *const T,
    row_ptr: *const c_void,
    col_ind: *const c_void,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    temp_buffer: *mut c_void,
) -> Result<i32> {
    ensure!(nnz_of_ix(h, m, row_ptr, ix.ptr)? == nnz, INVALID_VALUE);
    let st = run_check(h, temp_buffer, |status| {
        // SAFETY: m + 1 offsets, the API's contract.
        unsafe { h.launch(&kernels::util, &format!("check_row_ptr_{}", ix.i()), m as u64, &args![m, row_ptr, status]) }
    })?;
    if st != 0 {
        return Ok(st);
    }
    let base = base as i32;
    run_check(h, temp_buffer, |status| {
        let a = args![m, n, val, row_ptr, col_ind, base, mtype, uplo, storage, status];
        // SAFETY: the offsets span nnz entries of the arrays, the API's contract.
        unsafe { h.launch(&kernels::util, &format!("check_csr_{}_{}", T::T, ix.ij()), m as u64, &a) }
    })
}

/// `data_status`: the first fault of a CSR matrix, or success.
#[allow(clippy::too_many_arguments)]
unsafe fn check_csr<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    val: *const T,
    row_ptr: *const rocsparse_int,
    col_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    data_status: *mut rocsparse_data_status,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    compressed_args(m, n, nnz, m, val, row_ptr, col_ind, base, mtype, uplo, storage)?;
    ptr!(data_status, temp_buffer);
    ensure!(mtype == GENERAL || m == n, INVALID_SIZE);
    if m == 0 {
        ensure!(nnz == 0, INVALID_VALUE);
        return report(data_status, 0);
    }
    // SAFETY: the API's contract.
    let st = unsafe {
        let (p, i) = (row_ptr.cast(), col_ind.cast());
        csr_core(h, Ix::I32, m as i64, n as i64, nnz as i64, val, p, i, base, mtype, uplo, storage, temp_buffer)
    }?;
    report(data_status, st)
}

/// The other triangle: a CSC (BSC) matrix is the CSR (BSR) matrix of its transpose.
fn transposed_fill(uplo: rocsparse_fill_mode) -> rocsparse_fill_mode {
    if uplo == LOWER { UPPER } else { LOWER }
}

#[allow(clippy::too_many_arguments)]
unsafe fn check_csc_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    val: *const T,
    col_ptr: *const rocsparse_int,
    row_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    compressed_args(m, n, nnz, n, val, col_ptr, row_ind, base, mtype, uplo, storage)?;
    ptr!(buffer_size);
    ensure!(mtype == GENERAL || m == n, INVALID_SIZE);
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, CHECK_BUFFER) }
}

/// `data_status`: the first fault of a CSC matrix (checked as the CSR matrix of its transpose), or success.
#[allow(clippy::too_many_arguments)]
unsafe fn check_csc<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    val: *const T,
    col_ptr: *const rocsparse_int,
    row_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    data_status: *mut rocsparse_data_status,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    compressed_args(m, n, nnz, n, val, col_ptr, row_ind, base, mtype, uplo, storage)?;
    ptr!(data_status, temp_buffer);
    ensure!(mtype == GENERAL || m == n, INVALID_SIZE);
    if n == 0 {
        ensure!(nnz == 0, INVALID_VALUE);
        return report(data_status, 0);
    }
    let uplo = transposed_fill(uplo);
    // SAFETY: the API's contract.
    let st = unsafe {
        let (p, i) = (col_ptr.cast(), row_ind.cast());
        csr_core(h, Ix::I32, n as i64, m as i64, nnz as i64, val, p, i, base, mtype, uplo, storage, temp_buffer)
    }?;
    report(data_status, st)
}

/// The argument checks of the ELL checks.
#[allow(clippy::too_many_arguments)]
fn ell_args<T>(
    m: rocsparse_int,
    n: rocsparse_int,
    width: rocsparse_int,
    val: *const T,
    col_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
) -> Result {
    size!(m, n, width);
    let total = m as i64 * width as i64;
    arr!(total, val; total, col_ind);
    ensure!(base <= 1, INVALID_VALUE);
    ensure!(mtype <= 3, INVALID_VALUE);
    ensure!(mtype == GENERAL, INVALID_VALUE);
    ensure!(uplo <= 1, INVALID_VALUE);
    ensure!(storage <= 1, INVALID_VALUE);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn check_ell_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    width: rocsparse_int,
    val: *const T,
    col_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ell_args(m, n, width, val, col_ind, base, mtype, uplo, storage)?;
    ptr!(buffer_size);
    let empty = m as i64 * width as i64 == 0;
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, if empty { 0 } else { CHECK_BUFFER }) }
}

/// `data_status`: the first fault of an ELL matrix (a row ends at its first column index -1), or success.
#[allow(clippy::too_many_arguments)]
unsafe fn check_ell<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    width: rocsparse_int,
    val: *const T,
    col_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    data_status: *mut rocsparse_data_status,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ell_args(m, n, width, val, col_ind, base, mtype, uplo, storage)?;
    ptr!(data_status, temp_buffer);
    if m as i64 * width as i64 == 0 {
        return report(data_status, 0);
    }
    let (m, n, width) = (m as i64, n as i64, width as i64);
    // SAFETY: the API's contract.
    let st = unsafe { ell_core(h, Ix::I32, m, n, width, val, col_ind.cast(), base, storage, temp_buffer) }?;
    report(data_status, st)
}

/// The ELL check after its argument checks (`m * width` > 0): the fault found.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn ell_core<T: Scalar>(
    h: &Handle,
    ix: Ix,
    m: i64,
    n: i64,
    width: i64,
    val: *const T,
    col_ind: *const c_void,
    base: rocsparse_index_base,
    storage: rocsparse_storage_mode,
    temp_buffer: *mut c_void,
) -> Result<i32> {
    let base = base as i32;
    run_check(h, temp_buffer, |status| {
        let a = args![m, n, width, val, col_ind, base, storage, status];
        // SAFETY: the ELL arrays hold m * width entries, the caller's.
        unsafe { h.launch(&kernels::util, &format!("check_ell_{}_{}", T::T, ix.i()), m as u64, &a) }
    })
}

/// The argument checks of the GEBSR and GEBSC checks (`outer` block rows or columns).
#[allow(clippy::too_many_arguments)]
fn block_args<T>(
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    rbd: rocsparse_int,
    cbd: rocsparse_int,
    outer: rocsparse_int,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
) -> Result {
    ensure!(dir <= 1, INVALID_VALUE);
    size!(mb, nb, nnzb, rbd);
    ensure!(rbd != 0, INVALID_SIZE);
    size!(cbd);
    ensure!(cbd != 0, INVALID_SIZE);
    arr!(nnzb, val; outer, ptr; nnzb, ind);
    check_enums(base, mtype, uplo, storage)
}

/// The GEBSR check after its argument checks, as `csr_core` over block rows, every value of a block checked.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn gebsr_core<T: Scalar>(
    h: &Handle,
    ix: Ix,
    dir: rocsparse_direction,
    mb: i64,
    nb: i64,
    nnzb: i64,
    rbd: i64,
    cbd: i64,
    val: *const T,
    row_ptr: *const c_void,
    col_ind: *const c_void,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    temp_buffer: *mut c_void,
) -> Result<i32> {
    if mb == 0 {
        ensure!(nnzb == 0, INVALID_VALUE);
        return Ok(0);
    }
    ensure!(nnz_of_ix(h, mb, row_ptr, ix.ptr)? == nnzb, INVALID_VALUE);
    let st = run_check(h, temp_buffer, |status| {
        let name = format!("check_row_ptr_{}", ix.i());
        // SAFETY: mb + 1 offsets, the API's contract.
        unsafe { h.launch(&kernels::util, &name, mb as u64, &args![mb, row_ptr, status]) }
    })?;
    if st != 0 {
        return Ok(st);
    }
    let base = base as i32;
    run_check(h, temp_buffer, |status| {
        let a = args![dir, mb, nb, rbd, cbd, val, row_ptr, col_ind, base, mtype, uplo, storage, status];
        // SAFETY: the offsets span nnzb blocks of the arrays, the API's contract.
        unsafe { h.launch(&kernels::util, &format!("check_gebsr_{}_{}", T::T, ix.ij()), mb as u64, &a) }
    })
}

#[allow(clippy::too_many_arguments)]
unsafe fn check_gebsr_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    rbd: rocsparse_int,
    cbd: rocsparse_int,
    val: *const T,
    row_ptr: *const rocsparse_int,
    col_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    block_args(dir, mb, nb, nnzb, rbd, cbd, mb, val, row_ptr, col_ind, base, mtype, uplo, storage)?;
    ptr!(buffer_size);
    ensure!(mtype == GENERAL || (rbd == cbd && mb == nb), INVALID_SIZE);
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, CHECK_BUFFER) }
}

/// `data_status`: the first fault of a GEBSR matrix, or success.
#[allow(clippy::too_many_arguments)]
unsafe fn check_gebsr<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    rbd: rocsparse_int,
    cbd: rocsparse_int,
    val: *const T,
    row_ptr: *const rocsparse_int,
    col_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    data_status: *mut rocsparse_data_status,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    block_args(dir, mb, nb, nnzb, rbd, cbd, mb, val, row_ptr, col_ind, base, mtype, uplo, storage)?;
    ptr!(data_status, temp_buffer);
    ensure!(mtype == GENERAL || (rbd == cbd && mb == nb), INVALID_SIZE);
    let (mb, nb, nnzb, rbd, cbd) = (mb as i64, nb as i64, nnzb as i64, rbd as i64, cbd as i64);
    // SAFETY: the API's contract.
    let st = unsafe {
        let (p, i) = (row_ptr.cast(), col_ind.cast());
        gebsr_core(h, Ix::I32, dir, mb, nb, nnzb, rbd, cbd, val, p, i, base, mtype, uplo, storage, temp_buffer)
    }?;
    report(data_status, st)
}

#[allow(clippy::too_many_arguments)]
unsafe fn check_gebsc_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    rbd: rocsparse_int,
    cbd: rocsparse_int,
    val: *const T,
    col_ptr: *const rocsparse_int,
    row_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    block_args(dir, mb, nb, nnzb, rbd, cbd, nb, val, col_ptr, row_ind, base, mtype, uplo, storage)?;
    ptr!(buffer_size);
    ensure!(mtype == GENERAL || (rbd == cbd && mb == nb), INVALID_SIZE);
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, CHECK_BUFFER) }
}

/// `data_status`: the first fault of a GEBSC matrix (checked as the GEBSR matrix of its transpose), or success.
#[allow(clippy::too_many_arguments)]
unsafe fn check_gebsc<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    rbd: rocsparse_int,
    cbd: rocsparse_int,
    val: *const T,
    col_ptr: *const rocsparse_int,
    row_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    uplo: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    data_status: *mut rocsparse_data_status,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    block_args(dir, mb, nb, nnzb, rbd, cbd, nb, val, col_ptr, row_ind, base, mtype, uplo, storage)?;
    ptr!(data_status, temp_buffer);
    ensure!(mtype == GENERAL || (rbd == cbd && mb == nb), INVALID_SIZE);
    let (mb, nb, nnzb, rbd, cbd) = (mb as i64, nb as i64, nnzb as i64, rbd as i64, cbd as i64);
    let uplo = transposed_fill(uplo);
    // SAFETY: the API's contract.
    let st = unsafe {
        let (p, i) = (col_ptr.cast(), row_ind.cast());
        gebsr_core(h, Ix::I32, dir, nb, mb, nnzb, rbd, cbd, val, p, i, base, mtype, uplo, storage, temp_buffer)
    }?;
    report(data_status, st)
}

/// Sets the diagonal of the padding rows (`m .. mb * block_dim`) of the last block row's diagonal block to
/// `value`, when that block is stored.
#[allow(clippy::too_many_arguments)]
unsafe fn bsrpad_value<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    mb: rocsparse_int,
    nnzb: rocsparse_int,
    block_dim: rocsparse_int,
    value: T,
    descr: rocsparse_mat_descr,
    val: *mut T,
    row_ptr: *const rocsparse_int,
    col_ind: *const rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, mb, nnzb, block_dim);
    ensure!(block_dim != 0, INVALID_SIZE);
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    arr!(nnzb, val; mb, row_ptr; nnzb, col_ind);
    let blocks = m / block_dim + (m % block_dim != 0) as i32;
    ensure!(mb == blocks, INVALID_SIZE);
    if mb == 0 || nnzb == 0 || m % block_dim == 0 {
        return Ok(());
    }
    let (base, sorted) = (d.base as i32, (d.storage == SORTED) as u32);
    let a = args![m, mb, block_dim, Scal::value(value), base, val, row_ptr, col_ind, sorted];
    // SAFETY: the BSR arrays of mb block rows, the API's contract.
    unsafe { h.launch(&kernels::util, &format!("bsrpad_{}", T::T), block_dim as u64, &a) }
}
