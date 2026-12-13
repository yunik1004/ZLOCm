//! Pruning to CSR: the entries of a CSR or dense (column-major) matrix whose magnitude exceeds a threshold, given or
//! chosen so that a percentage of the entries falls at or under it. Kernels of `cu/util.cu`; the percentage's
//! threshold is the magnitude at that rank, selected on the device by a radix selection (the value rocSPARSE's radix
//! sort puts there) and kept in `temp_buffer[0]` for the compute step as rocSPARSE keeps it.

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::util::{SORTED, arr, copy_kept, count_kept, fill_row_ptr, nnz_of, nnz_result, scan_row_ptr, set_result};
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csr_buffer_size => [rocsparse_sprune_csr2csr_buffer_size, rocsparse_dprune_csr2csr_buffer_size],
    csr_nnz => [rocsparse_sprune_csr2csr_nnz, rocsparse_dprune_csr2csr_nnz],
    csr => [rocsparse_sprune_csr2csr, rocsparse_dprune_csr2csr],
    csr_pct_buffer_size => [rocsparse_sprune_csr2csr_by_percentage_buffer_size,
        rocsparse_dprune_csr2csr_by_percentage_buffer_size],
    csr_pct_nnz => [rocsparse_sprune_csr2csr_nnz_by_percentage, rocsparse_dprune_csr2csr_nnz_by_percentage],
    csr_pct => [rocsparse_sprune_csr2csr_by_percentage, rocsparse_dprune_csr2csr_by_percentage],
    dense_buffer_size => [rocsparse_sprune_dense2csr_buffer_size, rocsparse_dprune_dense2csr_buffer_size],
    dense_nnz => [rocsparse_sprune_dense2csr_nnz, rocsparse_dprune_dense2csr_nnz],
    dense => [rocsparse_sprune_dense2csr, rocsparse_dprune_dense2csr],
    dense_pct_buffer_size => [rocsparse_sprune_dense2csr_by_percentage_buffer_size,
        rocsparse_dprune_dense2csr_by_percentage_buffer_size],
    dense_pct_nnz => [rocsparse_sprune_dense2csr_nnz_by_percentage, rocsparse_dprune_dense2csr_nnz_by_percentage],
    dense_pct => [rocsparse_sprune_dense2csr_by_percentage, rocsparse_dprune_dense2csr_by_percentage],
);

/// The bytes the pruning functions with a given threshold ask for.
const BUFFER: usize = 256;

/// A descriptor that must exist and declare sorted storage.
fn sorted_descr<'a>(d: rocsparse_mat_descr) -> Result<&'a MatDescr> {
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(d) }?;
    ensure!(d.storage == SORTED, REQUIRES_SORTED_STORAGE);
    Ok(d)
}

/// `INVALID_VALUE` unless `0 <= percentage <= 100`.
fn check_percentage<T: Scalar>(percentage: T) -> Result {
    let p = percentage.re();
    ensure!(!(p < 0.0 || p > 100.0), INVALID_VALUE);
    Ok(())
}

/// The rank `ceil(len * (percentage / 100)) - 1` (clamped to the values), rocSPARSE's, computed in `T`.
fn rank<T: Scalar>(len: i64, percentage: T) -> i64 {
    let rank = if size_of::<T>() == 4 {
        (len as f32 * (percentage.re() as f32 / 100.0)).ceil() as i64
    } else {
        (len as f64 * (percentage.re() / 100.0)).ceil() as i64
    };
    (rank - 1).min(len - 1).max(0)
}

/// Writes to `out` (device memory) the magnitude at rank `pos` of the increasing magnitudes of the `m` x `n` values
/// `a` (column-major, leading dimension `lda`), selected on the device by their bits, the counts in the handle's
/// scratch memory as rocSPARSE's sort works in its handle's buffer.
fn select<T: Scalar>(h: &Handle, m: i64, n: i64, a: *const T, lda: i64, pos: i64, out: *mut T) -> Result {
    let state = h.scratch.as_ptr::<u64>();
    let hist = state.wrapping_add(2);
    upload(h.stream, state, &[0u64, pos as u64])?;
    memset(h.stream, hist.cast(), 0, 16 * 8)?;
    let one = zlocm_kernels::Shape { grid: (1, 1, 1), block: (1, 1, 1), shared: 0 };
    let bits = 8 * size_of::<T>() as i32;
    for shift in (0..bits).step_by(4).rev() {
        // SAFETY: `a` holds the m x n values, the caller's; the scratch the state and 16 counts.
        unsafe {
            h.launch(
                &kernels::util,
                &format!("sel_hist_{}", T::T),
                (m * n) as u64,
                &args![m, n, a, lda, shift, state, hist],
            )?;
            h.launch_shape(&kernels::util, "sel_pick", one, &args![shift, state, hist])?;
        }
    }
    // SAFETY: `out` holds one value, the caller's.
    unsafe { h.launch_shape(&kernels::util, &format!("sel_out_{}", T::T), one, &args![state, out]) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz_a: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    val_a: *const T,
    row_ptr_a: *const rocsparse_int,
    col_a: *const rocsparse_int,
    threshold: *const T,
    descr_c: rocsparse_mat_descr,
    _val_c: *const T,
    row_ptr_c: *const rocsparse_int,
    _col_c: *const rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    size!(m, n, nnz_a);
    sorted_descr(descr_a)?;
    arr!(nnz_a, val_a; m, row_ptr_a; nnz_a, col_a);
    ptr!(threshold);
    sorted_descr(descr_c)?;
    arr!(m, row_ptr_c);
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, BUFFER) }
}

/// C's row offsets (in C's base) and entry count (by pointer mode) for the entries of A above `threshold`.
#[allow(clippy::too_many_arguments)]
fn csr_nnz_with<T: Scalar>(
    h: &Handle,
    m: i64,
    base_a: i32,
    val_a: *const T,
    row_ptr_a: *const i32,
    threshold: Scal<T>,
    base_c: i32,
    row_ptr_c: *mut i32,
    nnz_total: *mut i32,
) -> Result {
    // SAFETY: A's arrays and C's m + 1 offsets, the API's contract; the counts go to row_ptr_c[1..].
    unsafe { count_kept(h, m, base_a, val_a, row_ptr_a, row_ptr_c.add(1), threshold) }?;
    scan_row_ptr(h, m, base_c, row_ptr_c)?;
    nnz_result(h, m, row_ptr_c, nnz_total)
}

/// The quick return of the nnz steps: C empty (its offsets all its base, no entries), when the pointers are given.
fn empty_nnz(h: &Handle, m: i64, base_c: i32, row_ptr_c: *mut i32, nnz_total: *mut i32) -> Result {
    if !nnz_total.is_null() && !row_ptr_c.is_null() {
        fill_row_ptr(h, m, base_c, row_ptr_c)?;
        set_result(h, nnz_total, 0)?;
    }
    Ok(())
}

/// C's row offsets and entry count: the entries of A whose magnitude exceeds `*threshold`.
#[allow(clippy::too_many_arguments)]
unsafe fn csr_nnz<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz_a: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    val_a: *const T,
    row_ptr_a: *const rocsparse_int,
    col_a: *const rocsparse_int,
    threshold: *const T,
    descr_c: rocsparse_mat_descr,
    row_ptr_c: *mut rocsparse_int,
    nnz_total: *mut rocsparse_int,
    _temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n, nnz_a);
    let da = sorted_descr(descr_a)?;
    arr!(nnz_a, val_a; m, row_ptr_a; nnz_a, col_a);
    let dc = sorted_descr(descr_c)?;
    arr!(m, row_ptr_c);
    if m == 0 || n == 0 || nnz_a == 0 {
        return empty_nnz(h, m as i64, dc.base as i32, row_ptr_c, nnz_total);
    }
    let threshold = h.scal(threshold)?;
    ptr!(nnz_total);
    csr_nnz_with(h, m as i64, da.base as i32, val_a, row_ptr_a, threshold, dc.base as i32, row_ptr_c, nnz_total)
}

/// C's entries: the entries of A above `threshold`, column indices moved to C's base. Checks C's arrays against the
/// count of its offsets when one is null.
#[allow(clippy::too_many_arguments)]
fn csr_with<T: Scalar>(
    h: &Handle,
    m: i64,
    da: &MatDescr,
    val_a: *const T,
    row_ptr_a: *const i32,
    col_a: *const i32,
    threshold: Scal<T>,
    dc: &MatDescr,
    val_c: *mut T,
    row_ptr_c: *const i32,
    col_c: *mut i32,
) -> Result {
    if val_c.is_null() || col_c.is_null() {
        let nnz_c = nnz_of(h, m, row_ptr_c)?;
        arr!(nnz_c, val_c; nnz_c, col_c);
    }
    let (base_a, base_c) = (da.base as i32, dc.base as i32);
    // SAFETY: the matrices' arrays, the API's contract.
    unsafe { copy_kept(h, m, base_a, val_a, row_ptr_a, col_a, base_c, val_c, row_ptr_c, col_c, threshold) }
}

/// C: the entries of A whose magnitude exceeds `*threshold`, C's offsets from `csr_nnz`.
#[allow(clippy::too_many_arguments)]
unsafe fn csr<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz_a: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    val_a: *const T,
    row_ptr_a: *const rocsparse_int,
    col_a: *const rocsparse_int,
    threshold: *const T,
    descr_c: rocsparse_mat_descr,
    val_c: *mut T,
    row_ptr_c: *const rocsparse_int,
    col_c: *mut rocsparse_int,
    _temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n, nnz_a);
    let da = sorted_descr(descr_a)?;
    arr!(nnz_a, val_a; m, row_ptr_a; nnz_a, col_a);
    let dc = sorted_descr(descr_c)?;
    arr!(m, row_ptr_c);
    if m == 0 || n == 0 {
        return Ok(());
    }
    let threshold = h.scal(threshold)?;
    csr_with(h, m as i64, da, val_a, row_ptr_a, col_a, threshold, dc, val_c, row_ptr_c, col_c)
}

/// The argument checks of the CSR percentage functions, through C's offsets.
#[allow(clippy::too_many_arguments)]
fn csr_pct_args<'a, T: Scalar>(
    m: rocsparse_int,
    n: rocsparse_int,
    nnz_a: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    val_a: *const T,
    row_ptr_a: *const rocsparse_int,
    col_a: *const rocsparse_int,
    percentage: T,
    descr_c: rocsparse_mat_descr,
    row_ptr_c: *const rocsparse_int,
) -> Result<(&'a MatDescr, &'a MatDescr)> {
    size!(m, n, nnz_a);
    let da = sorted_descr(descr_a)?;
    arr!(nnz_a, val_a; m, row_ptr_a; nnz_a, col_a);
    check_percentage(percentage)?;
    let dc = sorted_descr(descr_c)?;
    arr!(m, row_ptr_c);
    Ok((da, dc))
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr_pct_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz_a: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    val_a: *const T,
    row_ptr_a: *const rocsparse_int,
    col_a: *const rocsparse_int,
    percentage: T,
    descr_c: rocsparse_mat_descr,
    _val_c: *const T,
    row_ptr_c: *const rocsparse_int,
    _col_c: *const rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    csr_pct_args(m, n, nnz_a, descr_a, val_a, row_ptr_a, col_a, percentage, descr_c, row_ptr_c)?;
    ptr!(info);
    // rocSPARSE's size: its sort's two arrays of magnitudes, at least 512 bytes.
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, (2 * size_of::<T>() * nnz_a.max(0) as usize).max(512)) }
}

/// As `csr_nnz` with the threshold the `percentage` of A's magnitudes do not exceed, kept in `temp_buffer[0]`.
#[allow(clippy::too_many_arguments)]
unsafe fn csr_pct_nnz<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz_a: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    val_a: *const T,
    row_ptr_a: *const rocsparse_int,
    col_a: *const rocsparse_int,
    percentage: T,
    descr_c: rocsparse_mat_descr,
    row_ptr_c: *mut rocsparse_int,
    nnz_total: *mut rocsparse_int,
    info: rocsparse_mat_info,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    let (da, dc) = csr_pct_args(m, n, nnz_a, descr_a, val_a, row_ptr_a, col_a, percentage, descr_c, row_ptr_c)?;
    ptr!(info, temp_buffer);
    if m == 0 || n == 0 || nnz_a == 0 {
        return empty_nnz(h, m as i64, dc.base as i32, row_ptr_c, nnz_total);
    }
    ptr!(nnz_total);
    let m = m as i64;
    let slot: *mut T = temp_buffer.cast();
    let nnz = nnz_a as i64;
    select(h, nnz, 1, val_a, nnz, rank(nnz, percentage), slot)?;
    let base_c = dc.base as i32;
    csr_nnz_with(h, m, da.base as i32, val_a, row_ptr_a, Scal { p: slot, v: T::zero() }, base_c, row_ptr_c, nnz_total)
}

/// As `csr` with the threshold `csr_pct_nnz` left in `temp_buffer[0]`.
#[allow(clippy::too_many_arguments)]
unsafe fn csr_pct<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz_a: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    val_a: *const T,
    row_ptr_a: *const rocsparse_int,
    col_a: *const rocsparse_int,
    percentage: T,
    descr_c: rocsparse_mat_descr,
    val_c: *mut T,
    row_ptr_c: *const rocsparse_int,
    col_c: *mut rocsparse_int,
    info: rocsparse_mat_info,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    let (da, dc) = csr_pct_args(m, n, nnz_a, descr_a, val_a, row_ptr_a, col_a, percentage, descr_c, row_ptr_c)?;
    ptr!(info, temp_buffer);
    if m == 0 || n == 0 {
        return Ok(());
    }
    let threshold = Scal { p: temp_buffer.cast::<T>().cast_const(), v: T::zero() };
    csr_with(h, m as i64, da, val_a, row_ptr_a, col_a, threshold, dc, val_c, row_ptr_c, col_c)
}

/// The argument checks of the dense functions up to the descriptor (A's own check when `check_a`).
fn dense_args(m: rocsparse_int, n: rocsparse_int, a: *const c_void, lda: rocsparse_int, check_a: bool) -> Result<()> {
    size!(m, n);
    if check_a {
        arr!(m as i64 * n as i64, a);
    }
    ensure!(lda >= m, INVALID_SIZE);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn dense_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    a: *const T,
    lda: rocsparse_int,
    threshold: *const T,
    descr: rocsparse_mat_descr,
    _val: *const T,
    row_ptr: *const rocsparse_int,
    _col: *const rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    dense_args(m, n, a.cast(), lda, true)?;
    ptr!(threshold);
    sorted_descr(descr)?;
    arr!(m, row_ptr);
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, BUFFER) }
}

/// The CSR row offsets (in the descriptor's base) and entry count of the entries of the column-major A above
/// `threshold`.
#[allow(clippy::too_many_arguments)]
fn dense_nnz_with<T: Scalar>(
    h: &Handle,
    m: i64,
    n: i64,
    a: *const T,
    lda: i64,
    threshold: Scal<T>,
    base: i32,
    row_ptr: *mut i32,
    nnz_total: *mut i32,
) -> Result {
    // SAFETY: A's m×n values and m + 1 offsets, the API's contract; the counts go to row_ptr[1..].
    let counts = unsafe { row_ptr.add(1) };
    let name = format!("prune_dense_nnz_{}", T::T);
    // SAFETY: as above.
    unsafe { h.launch(&kernels::util, &name, m as u64, &args![m, n, a, lda, threshold, counts]) }?;
    scan_row_ptr(h, m, base, row_ptr)?;
    nnz_result(h, m, row_ptr, nnz_total)
}

/// CSR row offsets and entry count: the entries of the column-major A whose magnitude exceeds `*threshold`.
#[allow(clippy::too_many_arguments)]
unsafe fn dense_nnz<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    a: *const T,
    lda: rocsparse_int,
    threshold: *const T,
    descr: rocsparse_mat_descr,
    row_ptr: *mut rocsparse_int,
    nnz_total: *mut rocsparse_int,
    _temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    dense_args(m, n, a.cast(), lda, true)?;
    ptr!(threshold);
    let d = sorted_descr(descr)?;
    arr!(m, row_ptr);
    if m == 0 || n == 0 {
        return empty_nnz(h, m as i64, d.base as i32, row_ptr, nnz_total);
    }
    ptr!(nnz_total);
    let threshold = h.scal(threshold)?;
    dense_nnz_with(h, m as i64, n as i64, a, lda as i64, threshold, d.base as i32, row_ptr, nnz_total)
}

/// The CSR entries of the column-major A above `threshold`, row by row in column order.
#[allow(clippy::too_many_arguments)]
fn dense_with<T: Scalar>(
    h: &Handle,
    m: i64,
    n: i64,
    a: *const T,
    lda: i64,
    threshold: Scal<T>,
    base: i32,
    val: *mut T,
    row_ptr: *const i32,
    col: *mut i32,
) -> Result {
    if val.is_null() || col.is_null() {
        let nnz = nnz_of(h, m, row_ptr)?;
        arr!(nnz, val; nnz, col);
    }
    let name = format!("prune_dense_{}", T::T);
    // SAFETY: A's values and the CSR arrays its offsets count, the API's contract.
    unsafe { h.launch(&kernels::util, &name, m as u64, &args![base, m, n, a, lda, threshold, val, row_ptr, col]) }
}

/// The CSR matrix of the entries of the column-major A whose magnitude exceeds `*threshold`, offsets from
/// `dense_nnz`.
#[allow(clippy::too_many_arguments)]
unsafe fn dense<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    a: *const T,
    lda: rocsparse_int,
    threshold: *const T,
    descr: rocsparse_mat_descr,
    val: *mut T,
    row_ptr: *const rocsparse_int,
    col: *mut rocsparse_int,
    _temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    dense_args(m, n, a.cast(), lda, false)?;
    let d = sorted_descr(descr)?;
    arr!(m, row_ptr);
    if m == 0 || n == 0 {
        return Ok(());
    }
    ptr!(a);
    let threshold = h.scal(threshold)?;
    dense_with(h, m as i64, n as i64, a, lda as i64, threshold, d.base as i32, val, row_ptr, col)
}

#[allow(clippy::too_many_arguments)]
unsafe fn dense_pct_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    a: *const T,
    lda: rocsparse_int,
    percentage: T,
    descr: rocsparse_mat_descr,
    _val: *const T,
    row_ptr: *const rocsparse_int,
    _col: *const rocsparse_int,
    info: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    dense_args(m, n, a.cast(), lda, true)?;
    check_percentage(percentage)?;
    sorted_descr(descr)?;
    arr!(m, row_ptr);
    ptr!(info);
    // rocSPARSE's size: its sort's two arrays of magnitudes.
    // SAFETY: a host pointer, the API's contract.
    unsafe { put(buffer_size, 2 * size_of::<T>() * m as usize * n as usize) }
}

/// As `dense_nnz` with the threshold the `percentage` of A's m×n magnitudes do not exceed, kept in
/// `temp_buffer[0]`.
#[allow(clippy::too_many_arguments)]
unsafe fn dense_pct_nnz<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    a: *const T,
    lda: rocsparse_int,
    percentage: T,
    descr: rocsparse_mat_descr,
    row_ptr: *mut rocsparse_int,
    nnz_total: *mut rocsparse_int,
    info: rocsparse_mat_info,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    dense_args(m, n, a.cast(), lda, true)?;
    check_percentage(percentage)?;
    let d = sorted_descr(descr)?;
    arr!(m, row_ptr);
    ptr!(info);
    if m == 0 || n == 0 {
        return empty_nnz(h, m as i64, d.base as i32, row_ptr, nnz_total);
    }
    ptr!(nnz_total, temp_buffer);
    let slot: *mut T = temp_buffer.cast();
    let (m, n) = (m as i64, n as i64);
    select(h, m, n, a, lda as i64, rank(m * n, percentage), slot)?;
    let threshold = Scal { p: slot.cast_const(), v: T::zero() };
    dense_nnz_with(h, m, n, a, lda as i64, threshold, d.base as i32, row_ptr, nnz_total)
}

/// As `dense` with the threshold `dense_pct_nnz` left in `temp_buffer[0]`.
#[allow(clippy::too_many_arguments)]
unsafe fn dense_pct<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    a: *const T,
    lda: rocsparse_int,
    percentage: T,
    descr: rocsparse_mat_descr,
    val: *mut T,
    row_ptr: *const rocsparse_int,
    col: *mut rocsparse_int,
    info: rocsparse_mat_info,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    dense_args(m, n, a.cast(), lda, false)?;
    check_percentage(percentage)?;
    let d = sorted_descr(descr)?;
    arr!(m, row_ptr);
    if m == 0 || n == 0 {
        return Ok(());
    }
    ptr!(a, info, temp_buffer);
    let threshold = Scal { p: temp_buffer.cast::<T>().cast_const(), v: T::zero() };
    dense_with(h, m as i64, n as i64, a, lda as i64, threshold, d.base as i32, val, row_ptr, col)
}
