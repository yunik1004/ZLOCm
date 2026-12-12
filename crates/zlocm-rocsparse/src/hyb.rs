//! HYB matrices: conversion from and to CSR, their product with a dense vector and their check, by `cu/hyb.cu`
//! (cuSPARSE 12 has no HYB format). The row offsets of the parts are planned on the host, as rocSPARSE does.

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::l23::*;
use crate::level2::ell_product;
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csr2hyb => [rocsparse_scsr2hyb, rocsparse_dcsr2hyb, rocsparse_ccsr2hyb, rocsparse_zcsr2hyb],
    hyb2csr_buffer_size => [rocsparse_hyb2csr_buffer_size],
    hyb2csr => [rocsparse_shyb2csr, rocsparse_dhyb2csr, rocsparse_chyb2csr, rocsparse_zhyb2csr],
    hybmv => [rocsparse_shybmv, rocsparse_dhybmv, rocsparse_chybmv, rocsparse_zhybmv],
    check_matrix_hyb_buffer_size => [rocsparse_check_matrix_hyb_buffer_size],
    check_matrix_hyb => [rocsparse_check_matrix_hyb],
);

use rocsparse_hyb_partition_::*;

/// The bytes of the work buffers of `hyb2csr` and `check_matrix_hyb` (neither uses it).
const WORK: usize = 256;

/// The row offsets of an `m`-row CSR matrix with `base`, on the host.
fn host_offsets(h: &Handle, m: i64, ptr: *const i32) -> Result<Vec<i32>> {
    download(h.stream, ptr, m as usize + 1)
}

/// Converts the CSR matrix to `hyb`, the ELL width set by `partition`: `user_width`, the mean row length rounded up
/// (auto) or the longest row (max, leaving no COO part).
#[allow(clippy::too_many_arguments)]
unsafe fn csr2hyb<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    hyb: rocsparse_hyb_mat,
    user_width: rocsparse_int,
    partition: rocsparse_hyb_partition,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n);
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    ensure!(general(d), NOT_IMPLEMENTED);
    ensure!(sorted(d), REQUIRES_SORTED_STORAGE);
    ptr!(hyb);
    // SAFETY: the API's contract.
    let hyb = unsafe { HybMat::get(hyb) }?;
    ensure!(partition <= rocsparse_hyb_partition_max, INVALID_VALUE);
    let clear = |hyb: &mut HybMat| {
        *hyb = HybMat { m, n, partition, data_type: T::DATATYPE, ..HybMat::default() };
    };
    if m == 0 || n == 0 {
        clear(hyb);
        return Ok(());
    }
    ptr!(val, ind);
    arr(m as i64, ptr)?;
    let base = d.base;
    let offsets = host_offsets(h, m as i64, ptr)?;
    let (m64, nnz) = (m as i64, (offsets[m as usize] - base as i32) as i64);
    let max_row = 2 * (nnz - 1) / m64 + 1;
    if partition == rocsparse_hyb_partition_user {
        ensure!(user_width >= 0 && user_width as i64 <= max_row, INVALID_VALUE);
    }
    clear(hyb);
    let width = match partition {
        rocsparse_hyb_partition_user => user_width as i64,
        rocsparse_hyb_partition_auto => (nnz - 1) / m64 + 1,
        _ => offsets.windows(2).map(|w| (w[1] - w[0]) as i64).max().unwrap_or(0),
    };
    ensure!(width <= max_row, INVALID_VALUE);
    let ell_nnz = width * m64;
    // Each row's first COO entry (0-based) and the COO part's size.
    let mut coo_off = Vec::with_capacity(m as usize);
    let mut coo_nnz = 0i64;
    if partition != rocsparse_hyb_partition_max {
        for w in offsets.windows(2) {
            coo_off.push(coo_nnz as i32);
            coo_nnz += ((w[1] - w[0]) as i64 - width).max(0);
        }
    }
    let bytes = size_of::<T>();
    let alloc = |n: i64, size: usize| -> Result<Option<DevMem>> {
        if n > 0 { Ok(Some(DevMem::new(h.stream, n as usize * size)?)) } else { Ok(None) }
    };
    hyb.ell_width = width as i32;
    hyb.ell_nnz = ell_nnz;
    hyb.ell_col_ind = alloc(ell_nnz, 4)?;
    hyb.ell_val = alloc(ell_nnz, bytes)?;
    hyb.coo_nnz = coo_nnz as i32;
    hyb.coo_row_ind = alloc(coo_nnz, 4)?;
    hyb.coo_col_ind = alloc(coo_nnz, 4)?;
    hyb.coo_val = alloc(coo_nnz, bytes)?;
    let off = if coo_nnz > 0 { Some(DevMem::from_slice(h.stream, &coo_off)?) } else { None };
    let (ec, ev) = (HybMat::ptr::<i32>(&hyb.ell_col_ind), HybMat::ptr::<T>(&hyb.ell_val));
    let (cr, cc, cv) =
        (HybMat::ptr::<i32>(&hyb.coo_row_ind), HybMat::ptr::<i32>(&hyb.coo_col_ind), HybMat::ptr::<T>(&hyb.coo_val));
    let off = HybMat::ptr::<i32>(&off);
    // SAFETY: the CSR arrays hold the matrix, the API's contract; the parts are sized above.
    unsafe {
        h.launch(
            &kernels::hyb,
            &format!("csr2hyb_{}", T::T),
            m as u64,
            &args![m64, val, ptr, ind, width, ec, ev, cr, cc, cv, off, base],
        )
    }
}

/// The checks `hyb2csr_buffer_size` and `hyb2csr` share; whether the matrix is empty.
fn hyb2csr_args(d: &MatDescr, hyb: &HybMat) -> Result<bool> {
    ensure!(general(d), NOT_IMPLEMENTED);
    ensure!(sorted(d), REQUIRES_SORTED_STORAGE);
    ensure!(hyb.m >= 0 && hyb.n >= 0, INVALID_SIZE);
    Ok(hyb.m == 0 || hyb.n == 0 || (hyb.ell_nnz == 0 && hyb.coo_nnz == 0))
}

unsafe fn hyb2csr_buffer_size(
    handle: rocsparse_handle,
    descr: rocsparse_mat_descr,
    hyb: rocsparse_hyb_mat,
    ptr: *const rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(descr, hyb);
    // SAFETY: the API's contract.
    let (d, hyb) = unsafe { (MatDescr::get(descr)?, HybMat::get(hyb)?) };
    let empty = hyb2csr_args(d, hyb)?;
    ptr!(buffer_size);
    if !empty {
        ptr!(ptr);
    }
    // SAFETY: checked above, the API's contract.
    unsafe { put(buffer_size, if empty { 0 } else { WORK }) }
}

/// Converts `hyb` to CSR: each row's ELL entries, then its COO entries.
unsafe fn hyb2csr<T: Scalar>(
    handle: rocsparse_handle,
    descr: rocsparse_mat_descr,
    hyb: rocsparse_hyb_mat,
    val: *mut T,
    ptr: *mut rocsparse_int,
    ind: *mut rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(descr, hyb);
    // SAFETY: the API's contract.
    let (d, hyb) = unsafe { (MatDescr::get(descr)?, HybMat::get(hyb)?) };
    let base = d.base;
    if hyb2csr_args(d, hyb)? {
        if !ptr.is_null() {
            upload(h.stream, ptr, &vec![base as i32; hyb.m as usize + 1])?;
        }
        return Ok(());
    }
    ptr!(val, ptr, ind, temp_buffer);
    let (m, n, width) = (hyb.m as i64, hyb.n as i64, if hyb.ell_nnz > 0 { hyb.ell_width as i64 } else { 0 });
    let (ec, ev) = (HybMat::ptr::<i32>(&hyb.ell_col_ind), HybMat::ptr::<T>(&hyb.ell_val));
    let (cr, cc, cv) =
        (HybMat::ptr::<i32>(&hyb.coo_row_ind), HybMat::ptr::<i32>(&hyb.coo_col_ind), HybMat::ptr::<T>(&hyb.coo_val));
    let coo_nnz = hyb.coo_nnz as i64;
    let (ell_counts, coo_counts) =
        (DevMem::zeroed(h.stream, 4 * m as usize)?, DevMem::zeroed(h.stream, 4 * m as usize)?);
    let (ecnt, ccnt) = (ell_counts.as_ptr::<i32>(), coo_counts.as_ptr::<i32>());
    // SAFETY: the parts hold what `hyb` says; the counts `m` values.
    unsafe {
        if width > 0 {
            h.launch(&kernels::hyb, "hyb_ell_count", m as u64, &args![m, n, width, ec, ecnt, base])?;
        }
        if coo_nnz > 0 {
            h.launch(&kernels::hyb, "hyb_coo_count", coo_nnz as u64, &args![coo_nnz, cr, ccnt, base])?;
        }
    }
    let (ell, coo) = (download(h.stream, ecnt, m as usize)?, download(h.stream, ccnt, m as usize)?);
    let (mut csr_ptr, mut coo_ptr) = (vec![base as i32], vec![0i32]);
    for (e, c) in ell.iter().zip(&coo) {
        csr_ptr.push(csr_ptr.last().unwrap() + e + c);
        coo_ptr.push(coo_ptr.last().unwrap() + c);
    }
    upload(h.stream, ptr, &csr_ptr)?;
    let coo_ptr = if coo_nnz > 0 { Some(DevMem::from_slice(h.stream, &coo_ptr)?) } else { None };
    let cp = HybMat::ptr::<i32>(&coo_ptr);
    // SAFETY: the CSR arrays hold the matrix's entries, the API's contract; the parts what `hyb` says.
    unsafe {
        h.launch(
            &kernels::hyb,
            &format!("hyb2csr_{}", T::T),
            m as u64,
            &args![m, n, width, ec, ev, cp, cc, cv, ptr, ind, val, base],
        )
    }
}

/// `y = alpha * op(A) * x + beta * y`, A in HYB: the ELL part as `ellmv`, then the COO part added.
#[allow(clippy::too_many_arguments)]
unsafe fn hybmv<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    hyb: rocsparse_hyb_mat,
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(descr, hyb);
    // SAFETY: the API's contract.
    let (d, hyb) = unsafe { (MatDescr::get(descr)?, HybMat::get(hyb)?) };
    op(trans)?;
    ensure!(general(d), NOT_IMPLEMENTED);
    ensure!(sorted(d), REQUIRES_SORTED_STORAGE);
    let (ell_nnz, coo_nnz) = (hyb.ell_nnz, hyb.coo_nnz as i64);
    ensure!(hyb.m >= 0 && hyb.n >= 0 && ell_nnz + coo_nnz >= 0, INVALID_SIZE);
    ensure!(!(ell_nnz > 0 && hyb.ell_width < 0), INVALID_SIZE);
    ensure!(!(ell_nnz > 0 && (hyb.ell_col_ind.is_none() || hyb.ell_val.is_none())), INVALID_POINTER);
    let coo_missing = hyb.coo_row_ind.is_none() || hyb.coo_col_ind.is_none() || hyb.coo_val.is_none();
    ensure!(!(coo_nnz > 0 && coo_missing), INVALID_POINTER);
    let (m, n) = (hyb.m as i64, hyb.n as i64);
    let ys = if trans == rocsparse_operation_none { m } else { n };
    if m == 0 || n == 0 || ell_nnz + coo_nnz == 0 {
        if ys > 0 && y.is_null() && beta.is_null() {
            return Err(INVALID_POINTER);
        }
        return scale(h, ys, beta, y);
    }
    ptr!(alpha, beta);
    if identity(h, alpha, beta) {
        return Ok(());
    }
    ptr!(x, y);
    let base = d.base;
    if ell_nnz > 0 {
        let ell = (HybMat::ptr::<T>(&hyb.ell_val) as *const T, HybMat::ptr::<i32>(&hyb.ell_col_ind) as *const i32);
        // SAFETY: the ELL part holds `m` rows of `ell_width` slots; x and y their sizes, the API's contract.
        unsafe { ell_product(h, trans, (m, n), alpha, base, (ell.0, ell.1, hyb.ell_width as i64), x, beta, y) }?;
    } else {
        scale(h, ys, beta, y)?;
    }
    if coo_nnz == 0 {
        return Ok(());
    }
    let tr = trans != rocsparse_operation_none;
    let conj = trans == rocsparse_operation_conjugate_transpose;
    let a = h.scal(alpha)?;
    let (cr, cc, cv) =
        (HybMat::ptr::<i32>(&hyb.coo_row_ind), HybMat::ptr::<i32>(&hyb.coo_col_ind), HybMat::ptr::<T>(&hyb.coo_val));
    // SAFETY: the COO part holds `coo_nnz` entries; x and y their sizes, the API's contract.
    unsafe {
        h.launch(
            &kernels::level2,
            &format!("coomv_{}", T::T),
            coo_nnz as u64,
            &args![tr, conj, coo_nnz, a, cr, cc, cv, x, y, base],
        )
    }
}

/// `INVALID_VALUE` unless the check's enumerations are values of their types.
fn check_enums(base: u32, mtype: u32, fill: u32, storage: u32) -> Result {
    ensure!(base <= 1 && mtype <= 3 && fill <= 1 && storage <= 1, INVALID_VALUE);
    Ok(())
}

unsafe fn check_matrix_hyb_buffer_size(
    handle: rocsparse_handle,
    hyb: rocsparse_hyb_mat,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    fill: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(hyb);
    check_enums(base, mtype, fill, storage)?;
    ptr!(buffer_size);
    // SAFETY: the API's contract.
    let hyb = unsafe { HybMat::get(hyb) }?;
    size!(hyb.m, hyb.n, hyb.ell_width, hyb.coo_nnz);
    ensure!(mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, INVALID_VALUE);
    // SAFETY: checked above, the API's contract.
    unsafe { put(buffer_size, WORK) }
}

/// Checks the ELL part, then (when it holds) the COO part, writing the first failure found to `data_status`.
#[allow(clippy::too_many_arguments)]
unsafe fn check_matrix_hyb(
    handle: rocsparse_handle,
    hyb: rocsparse_hyb_mat,
    base: rocsparse_index_base,
    mtype: rocsparse_matrix_type,
    fill: rocsparse_fill_mode,
    storage: rocsparse_storage_mode,
    data_status: *mut rocsparse_data_status,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(hyb);
    check_enums(base, mtype, fill, storage)?;
    ptr!(data_status, temp_buffer);
    // SAFETY: the API's contract.
    let hyb = unsafe { HybMat::get(hyb) }?;
    let t = match hyb.data_type {
        rocsparse_datatype_::rocsparse_datatype_f32_r => "s",
        rocsparse_datatype_::rocsparse_datatype_f64_r => "d",
        rocsparse_datatype_::rocsparse_datatype_f32_c => "c",
        rocsparse_datatype_::rocsparse_datatype_f64_c => "z",
        _ => return Err(NOT_IMPLEMENTED),
    };
    let (m, n, width, nnz) = (hyb.m as i64, hyb.n as i64, hyb.ell_width as i64, hyb.coo_nnz as i64);
    size!(m, n, width);
    let (ev, ec) = (HybMat::ptr::<c_void>(&hyb.ell_val), HybMat::ptr::<i32>(&hyb.ell_col_ind));
    arr(m * width, ev)?;
    arr(m * width, ec)?;
    ensure!(mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, INVALID_VALUE);
    let sorted = storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted;
    let status = DevMem::zeroed(h.stream, 4)?;
    let sp = status.as_ptr::<u32>();
    if m * width > 0 {
        // SAFETY: the ELL part holds `m * width` slots; `sp` one value.
        unsafe {
            h.launch(&kernels::hyb, &format!("check_ell_{t}"), m as u64, &args![m, n, width, ev, ec, base, sorted, sp])
        }?;
    }
    let mut s = download1(h.stream, sp)?;
    if s == 0 && nnz > 0 {
        let (cv, cr, cc) = (
            HybMat::ptr::<c_void>(&hyb.coo_val),
            HybMat::ptr::<i32>(&hyb.coo_row_ind),
            HybMat::ptr::<i32>(&hyb.coo_col_ind),
        );
        arr(nnz, cv)?;
        arr(nnz, cr)?;
        arr(nnz, cc)?;
        // The matrix is general here, so no fill is checked.
        let fill = 2u32;
        // SAFETY: the COO part holds `nnz` entries; `sp` one value.
        unsafe {
            h.launch(
                &kernels::hyb,
                &format!("check_coo_{t}"),
                nnz as u64,
                &args![m, n, nnz, cv, cr, cc, base, fill, sorted, sp],
            )
        }?;
        s = download1(h.stream, sp)?;
    }
    // SAFETY: checked above, the API's contract.
    unsafe { put(data_status, s) }
}
