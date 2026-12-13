//! The generic API's descriptors: sparse vectors, sparse matrices of every format, dense vectors and matrices, and
//! their getters and setters (rocSPARSE's `auxiliary/rocsparse_auxiliary.cpp`).

use crate::core::*;
use crate::descr::*;
use std::ffi::{c_int, c_void};
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    create_spvec_descr => [rocsparse_create_spvec_descr],
    create_const_spvec_descr => [rocsparse_create_const_spvec_descr],
    destroy_spvec_descr => [rocsparse_destroy_spvec_descr],
    spvec_get => [rocsparse_spvec_get],
    const_spvec_get => [rocsparse_const_spvec_get],
    spvec_get_index_base => [rocsparse_spvec_get_index_base],
    spvec_get_values => [rocsparse_spvec_get_values],
    const_spvec_get_values => [rocsparse_const_spvec_get_values],
    spvec_set_values => [rocsparse_spvec_set_values],
    create_coo_descr => [rocsparse_create_coo_descr],
    create_const_coo_descr => [rocsparse_create_const_coo_descr],
    create_coo_aos_descr => [rocsparse_create_coo_aos_descr],
    create_bsr_descr => [rocsparse_create_bsr_descr],
    create_csr_descr => [rocsparse_create_csr_descr],
    create_const_csr_descr => [rocsparse_create_const_csr_descr],
    create_csc_descr => [rocsparse_create_csc_descr],
    create_const_csc_descr => [rocsparse_create_const_csc_descr],
    create_ell_descr => [rocsparse_create_ell_descr],
    create_bell_descr => [rocsparse_create_bell_descr],
    create_const_bell_descr => [rocsparse_create_const_bell_descr],
    create_sell_descr => [rocsparse_create_sell_descr],
    create_const_sell_descr => [rocsparse_create_const_sell_descr],
    destroy_spmat_descr => [rocsparse_destroy_spmat_descr],
    coo_get => [rocsparse_coo_get],
    const_coo_get => [rocsparse_const_coo_get],
    coo_aos_get => [rocsparse_coo_aos_get],
    const_coo_aos_get => [rocsparse_const_coo_aos_get],
    csr_get => [rocsparse_csr_get],
    const_csr_get => [rocsparse_const_csr_get],
    csc_get => [rocsparse_csc_get],
    const_csc_get => [rocsparse_const_csc_get],
    ell_get => [rocsparse_ell_get],
    const_ell_get => [rocsparse_const_ell_get],
    bell_get => [rocsparse_bell_get],
    const_bell_get => [rocsparse_const_bell_get],
    sell_get => [rocsparse_sell_get],
    const_sell_get => [rocsparse_const_sell_get],
    bsr_get => [rocsparse_bsr_get],
    const_bsr_get => [rocsparse_const_bsr_get],
    coo_set_pointers => [rocsparse_coo_set_pointers],
    coo_aos_set_pointers => [rocsparse_coo_aos_set_pointers],
    csr_set_pointers => [rocsparse_csr_set_pointers],
    csc_set_pointers => [rocsparse_csc_set_pointers],
    ell_set_pointers => [rocsparse_ell_set_pointers],
    bsr_set_pointers => [rocsparse_bsr_set_pointers],
    spmat_get_size => [rocsparse_spmat_get_size],
    spmat_get_format => [rocsparse_spmat_get_format],
    spmat_get_index_base => [rocsparse_spmat_get_index_base],
    spmat_get_values => [rocsparse_spmat_get_values],
    const_spmat_get_values => [rocsparse_const_spmat_get_values],
    spmat_set_values => [rocsparse_spmat_set_values],
    spmat_get_nnz => [rocsparse_spmat_get_nnz],
    spmat_set_nnz => [rocsparse_spmat_set_nnz],
    spmat_get_strided_batch => [rocsparse_spmat_get_strided_batch],
    spmat_set_strided_batch => [rocsparse_spmat_set_strided_batch],
    coo_set_strided_batch => [rocsparse_coo_set_strided_batch],
    csr_set_strided_batch => [rocsparse_csr_set_strided_batch],
    csc_set_strided_batch => [rocsparse_csc_set_strided_batch],
    spmat_get_attribute => [rocsparse_spmat_get_attribute],
    spmat_set_attribute => [rocsparse_spmat_set_attribute],
    create_dnvec_descr => [rocsparse_create_dnvec_descr],
    create_const_dnvec_descr => [rocsparse_create_const_dnvec_descr],
    destroy_dnvec_descr => [rocsparse_destroy_dnvec_descr],
    dnvec_get => [rocsparse_dnvec_get],
    const_dnvec_get => [rocsparse_const_dnvec_get],
    dnvec_get_values => [rocsparse_dnvec_get_values],
    const_dnvec_get_values => [rocsparse_const_dnvec_get_values],
    dnvec_set_values => [rocsparse_dnvec_set_values],
    create_dnmat_descr => [rocsparse_create_dnmat_descr],
    create_const_dnmat_descr => [rocsparse_create_const_dnmat_descr],
    destroy_dnmat_descr => [rocsparse_destroy_dnmat_descr],
    dnmat_get => [rocsparse_dnmat_get],
    const_dnmat_get => [rocsparse_const_dnmat_get],
    dnmat_get_values => [rocsparse_dnmat_get_values],
    const_dnmat_get_values => [rocsparse_const_dnmat_get_values],
    dnmat_set_values => [rocsparse_dnmat_set_values],
    dnmat_get_strided_batch => [rocsparse_dnmat_get_strided_batch],
    dnmat_set_strided_batch => [rocsparse_dnmat_set_strided_batch],
);

/// `INVALID_VALUE` unless `t` is an index type.
fn index_type(t: rocsparse_indextype) -> Result {
    ensure!((1..=3).contains(&t), INVALID_VALUE);
    Ok(())
}

/// `INVALID_VALUE` unless `t` is a data type.
fn data_type(t: rocsparse_datatype) -> Result {
    crate::nv::data_type(t).map(drop)
}

/// `INVALID_VALUE` unless `b` is an index base.
fn base(b: rocsparse_index_base) -> Result {
    ensure!(b <= 1, INVALID_VALUE);
    Ok(())
}

/// `INVALID_POINTER` when `p` is null though it must hold `n` (> 0) values.
fn array(n: i64, p: *const c_void) -> Result {
    ensure!(n <= 0 || !p.is_null(), INVALID_POINTER);
    Ok(())
}

/// Writes `v` to `p`; `INVALID_POINTER` when null.
fn out<T>(p: Option<&mut T>, v: T) -> Result {
    *p.ok_or(INVALID_POINTER)? = v;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn spvec(
    descr: Option<&mut rocsparse_spvec_descr>,
    size: i64,
    nnz: i64,
    idx: *mut c_void,
    val: *mut c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    let descr = descr.ok_or(INVALID_POINTER)?;
    size!(size, nnz);
    ensure!(nnz <= size, INVALID_SIZE);
    array(nnz, idx)?;
    array(nnz, val)?;
    index_type(idx_type)?;
    base(idx_base)?;
    data_type(dt)?;
    *descr = boxed(SpVec { size, nnz, idx, val, idx_type, data_type: dt, base: idx_base });
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn create_spvec_descr(
    descr: Option<&mut rocsparse_spvec_descr>,
    size: i64,
    nnz: i64,
    indices: *mut c_void,
    values: *mut c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    spvec(descr, size, nnz, indices, values, idx_type, idx_base, dt)
}

#[allow(clippy::too_many_arguments)]
fn create_const_spvec_descr(
    descr: Option<&mut rocsparse_const_spvec_descr>,
    size: i64,
    nnz: i64,
    indices: *const c_void,
    values: *const c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    let descr = descr.map(|d| {
        // SAFETY: the two descriptor types are pointers to the same structure.
        unsafe { &mut *(d as *mut rocsparse_const_spvec_descr as *mut rocsparse_spvec_descr) }
    });
    spvec(descr, size, nnz, indices.cast_mut(), values.cast_mut(), idx_type, idx_base, dt)
}

unsafe fn destroy_spvec_descr(descr: rocsparse_const_spvec_descr) -> Result {
    ptr!(descr);
    // SAFETY: made by `spvec`, the API's contract.
    unsafe { unbox::<SpVec, _>(descr.cast_mut()) };
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn spvec_get(
    descr: rocsparse_spvec_descr,
    size: Option<&mut i64>,
    nnz: Option<&mut i64>,
    indices: Option<&mut *mut c_void>,
    values: Option<&mut *mut c_void>,
    idx_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    let d = *unsafe { SpVec::get(descr) }?;
    ensure!(
        size.is_some()
            && nnz.is_some()
            && indices.is_some()
            && values.is_some()
            && idx_type.is_some()
            && idx_base.is_some()
            && dt.is_some(),
        INVALID_POINTER
    );
    out(size, d.size)?;
    out(nnz, d.nnz)?;
    out(indices, d.idx)?;
    out(values, d.val)?;
    out(idx_type, d.idx_type)?;
    out(idx_base, d.base)?;
    out(dt, d.data_type)
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_spvec_get(
    descr: rocsparse_const_spvec_descr,
    size: *mut i64,
    nnz: *mut i64,
    indices: *mut *const c_void,
    values: *mut *const c_void,
    idx_type: *mut rocsparse_indextype,
    idx_base: *mut rocsparse_index_base,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        spvec_get(
            descr.cast_mut(),
            size.as_mut(),
            nnz.as_mut(),
            indices.cast::<*mut c_void>().as_mut(),
            values.cast::<*mut c_void>().as_mut(),
            idx_type.as_mut(),
            idx_base.as_mut(),
            dt.as_mut(),
        )
    }
}

unsafe fn spvec_get_index_base(descr: rocsparse_const_spvec_descr, idx_base: Option<&mut u32>) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { SpVec::get(descr) }?;
    out(idx_base, d.base)
}

unsafe fn spvec_get_values(descr: rocsparse_spvec_descr, values: Option<&mut *mut c_void>) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { SpVec::get(descr) }?;
    out(values, d.val)
}

unsafe fn const_spvec_get_values(descr: rocsparse_const_spvec_descr, values: Option<&mut *const c_void>) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { SpVec::get(descr) }?;
    out(values, d.val)
}

unsafe fn spvec_set_values(descr: rocsparse_spvec_descr, values: *mut c_void) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { SpVec::get(descr) }?;
    ptr!(values);
    d.val = values;
    Ok(())
}

/// The new sparse matrix descriptor `m` (its attributes carrying its index base), written to `descr`.
fn spmat_out(descr: Option<&mut rocsparse_spmat_descr>, mut m: SpMat) -> Result {
    m.descr.base = m.base;
    *descr.ok_or(INVALID_POINTER)? = boxed(m);
    Ok(())
}

/// The mutable pointer argument of a `const` constructor.
fn as_mut_descr(d: Option<&mut rocsparse_const_spmat_descr>) -> Option<&mut rocsparse_spmat_descr> {
    // SAFETY: the two descriptor types are pointers to the same structure.
    d.map(|d| unsafe { &mut *(d as *mut rocsparse_const_spmat_descr as *mut rocsparse_spmat_descr) })
}

/// `rows`, `cols` and `nnz` valid sizes with `nnz <= rows * cols`.
fn sizes(rows: i64, cols: i64, nnz: i64) -> Result {
    size!(rows, cols, nnz);
    ensure!(nnz as i128 <= rows as i128 * cols as i128, INVALID_SIZE);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn coo(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    row_ind: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
    constant: bool,
) -> Result {
    ensure!(descr.is_some(), INVALID_POINTER);
    sizes(rows, cols, nnz)?;
    array(nnz, row_ind)?;
    array(nnz, col_ind)?;
    array(nnz, val)?;
    index_type(idx_type)?;
    base(idx_base)?;
    data_type(dt)?;
    let mut m = SpMat::new(rocsparse_format_coo);
    (m.rows, m.cols, m.nnz, m.row, m.col, m.val) = (rows, cols, nnz, row_ind, col_ind, val);
    (m.row_type, m.col_type, m.base, m.data_type, m.constant) = (idx_type, idx_type, idx_base, dt, constant);
    spmat_out(descr, m)
}

#[allow(clippy::too_many_arguments)]
fn create_coo_descr(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    row_ind: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    coo(descr, rows, cols, nnz, row_ind, col_ind, val, idx_type, idx_base, dt, false)
}

#[allow(clippy::too_many_arguments)]
fn create_const_coo_descr(
    descr: Option<&mut rocsparse_const_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    row_ind: *const c_void,
    col_ind: *const c_void,
    val: *const c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    let (r, c, v) = (row_ind.cast_mut(), col_ind.cast_mut(), val.cast_mut());
    coo(as_mut_descr(descr), rows, cols, nnz, r, c, v, idx_type, idx_base, dt, true)
}

#[allow(clippy::too_many_arguments)]
fn create_coo_aos_descr(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    ind: *mut c_void,
    val: *mut c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    ensure!(descr.is_some(), INVALID_POINTER);
    sizes(rows, cols, nnz)?;
    array(nnz, ind)?;
    array(nnz, val)?;
    index_type(idx_type)?;
    base(idx_base)?;
    data_type(dt)?;
    let mut m = SpMat::new(rocsparse_format_coo_aos);
    (m.rows, m.cols, m.nnz, m.ind, m.val) = (rows, cols, nnz, ind, val);
    (m.row_type, m.col_type, m.base, m.data_type) = (idx_type, idx_type, idx_base, dt);
    spmat_out(descr, m)
}

#[allow(clippy::too_many_arguments)]
fn create_bsr_descr(
    descr: Option<&mut rocsparse_spmat_descr>,
    mb: i64,
    nb: i64,
    nnzb: i64,
    block_dir: rocsparse_direction,
    block_dim: i64,
    row_ptr: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
    row_ptr_type: rocsparse_indextype,
    col_ind_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    bsr(
        descr,
        mb,
        nb,
        nnzb,
        block_dir,
        block_dim,
        row_ptr,
        col_ind,
        val,
        row_ptr_type,
        col_ind_type,
        idx_base,
        dt,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn bsr(
    descr: Option<&mut rocsparse_spmat_descr>,
    mb: i64,
    nb: i64,
    nnzb: i64,
    block_dir: rocsparse_direction,
    block_dim: i64,
    row_ptr: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
    row_ptr_type: rocsparse_indextype,
    col_ind_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
    constant: bool,
) -> Result {
    ensure!(descr.is_some(), INVALID_POINTER);
    sizes(mb, nb, nnzb)?;
    ensure!(block_dir <= 1, INVALID_VALUE);
    size!(block_dim);
    ensure!(block_dim != 0, INVALID_SIZE);
    array(mb, row_ptr)?;
    array(nnzb, col_ind)?;
    array(nnzb, val)?;
    index_type(row_ptr_type)?;
    index_type(col_ind_type)?;
    base(idx_base)?;
    data_type(dt)?;
    let mut m = SpMat::new(rocsparse_format_bsr);
    (m.rows, m.cols, m.nnz, m.row, m.col, m.val) = (mb, nb, nnzb, row_ptr, col_ind, val);
    (m.row_type, m.col_type, m.base, m.data_type) = (row_ptr_type, col_ind_type, idx_base, dt);
    (m.block_dir, m.block_dim) = (block_dir, block_dim);
    m.constant = constant;
    spmat_out(descr, m)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn rocsparse_create_const_bsr_descr(
    descr: *mut rocsparse_const_spmat_descr,
    mb: i64,
    nb: i64,
    nnzb: i64,
    block_dir: rocsparse_direction,
    block_dim: i64,
    row_ptr: *const c_void,
    col_ind: *const c_void,
    val: *const c_void,
    row_ptr_type: rocsparse_indextype,
    col_ind_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> rocsparse_status {
    use crate::entry::Out;
    crate::entry::call("rocsparse_create_const_bsr_descr", || {
        let descr = as_mut_descr(unsafe { descr.as_mut() });
        bsr(
            descr,
            mb,
            nb,
            nnzb,
            block_dir,
            block_dim,
            row_ptr.cast_mut(),
            col_ind.cast_mut(),
            val.cast_mut(),
            row_ptr_type,
            col_ind_type,
            idx_base,
            dt,
            true,
        )
        .out()
    })
}

/// A CSR (`csc` false) or CSC matrix: `offsets` its row (column) offsets, `indices` its column (row) indices;
/// `offsets` may be null when `offsets_len` (rows or columns, or `nnz` for hipSPARSE's constructor) is 0.
#[allow(clippy::too_many_arguments)]
pub fn compressed(
    descr: Option<&mut rocsparse_spmat_descr>,
    csc: bool,
    offsets_len: i64,
    rows: i64,
    cols: i64,
    nnz: i64,
    offsets: *mut c_void,
    indices: *mut c_void,
    val: *mut c_void,
    offsets_type: rocsparse_indextype,
    indices_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
    constant: bool,
) -> Result {
    ensure!(descr.is_some(), INVALID_POINTER);
    sizes(rows, cols, nnz)?;
    array(offsets_len, offsets)?;
    array(nnz, indices)?;
    array(nnz, val)?;
    index_type(offsets_type)?;
    index_type(indices_type)?;
    base(idx_base)?;
    data_type(dt)?;
    let mut m = SpMat::new(if csc { rocsparse_format_csc } else { rocsparse_format_csr });
    (m.rows, m.cols, m.nnz, m.val, m.base, m.data_type, m.constant) = (rows, cols, nnz, val, idx_base, dt, constant);
    if csc {
        (m.row, m.col, m.row_type, m.col_type) = (indices, offsets, indices_type, offsets_type);
    } else {
        (m.row, m.col, m.row_type, m.col_type) = (offsets, indices, offsets_type, indices_type);
    }
    spmat_out(descr, m)
}

#[allow(clippy::too_many_arguments)]
fn create_csr_descr(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    row_ptr: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
    row_ptr_type: rocsparse_indextype,
    col_ind_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    compressed(
        descr,
        false,
        rows,
        rows,
        cols,
        nnz,
        row_ptr,
        col_ind,
        val,
        row_ptr_type,
        col_ind_type,
        idx_base,
        dt,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn create_const_csr_descr(
    descr: Option<&mut rocsparse_const_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    row_ptr: *const c_void,
    col_ind: *const c_void,
    val: *const c_void,
    row_ptr_type: rocsparse_indextype,
    col_ind_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    let (p, i, v) = (row_ptr.cast_mut(), col_ind.cast_mut(), val.cast_mut());
    compressed(
        as_mut_descr(descr),
        false,
        rows,
        rows,
        cols,
        nnz,
        p,
        i,
        v,
        row_ptr_type,
        col_ind_type,
        idx_base,
        dt,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn create_csc_descr(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    col_ptr: *mut c_void,
    row_ind: *mut c_void,
    val: *mut c_void,
    col_ptr_type: rocsparse_indextype,
    row_ind_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    compressed(
        descr,
        true,
        cols,
        rows,
        cols,
        nnz,
        col_ptr,
        row_ind,
        val,
        col_ptr_type,
        row_ind_type,
        idx_base,
        dt,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn create_const_csc_descr(
    descr: Option<&mut rocsparse_const_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    col_ptr: *const c_void,
    row_ind: *const c_void,
    val: *const c_void,
    col_ptr_type: rocsparse_indextype,
    row_ind_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    let (p, i, v) = (col_ptr.cast_mut(), row_ind.cast_mut(), val.cast_mut());
    compressed(
        as_mut_descr(descr),
        true,
        cols,
        rows,
        cols,
        nnz,
        p,
        i,
        v,
        col_ptr_type,
        row_ind_type,
        idx_base,
        dt,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn create_ell_descr(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    col_ind: *mut c_void,
    val: *mut c_void,
    ell_width: i64,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    ensure!(descr.is_some(), INVALID_POINTER);
    size!(rows, cols, ell_width);
    array(rows * ell_width, col_ind)?;
    array(rows * ell_width, val)?;
    ensure!(ell_width <= cols, INVALID_SIZE);
    index_type(idx_type)?;
    base(idx_base)?;
    data_type(dt)?;
    let mut m = SpMat::new(rocsparse_format_ell);
    // rocSPARSE's ELL nnz is the stored entries, `ell_width * rows`.
    (m.rows, m.cols, m.nnz, m.col, m.val, m.ell_width) = (rows, cols, ell_width * rows, col_ind, val, ell_width);
    (m.row_type, m.col_type, m.base, m.data_type) = (idx_type, idx_type, idx_base, dt);
    spmat_out(descr, m)
}

#[allow(clippy::too_many_arguments)]
fn bell(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    block_dir: rocsparse_direction,
    block_dim: i64,
    ell_cols: i64,
    col_ind: *mut c_void,
    val: *mut c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
    constant: bool,
) -> Result {
    ensure!(descr.is_some(), INVALID_POINTER);
    size!(rows, cols);
    ensure!(block_dir <= 1, INVALID_VALUE);
    size!(block_dim);
    ensure!(block_dim != 0, INVALID_SIZE);
    size!(ell_cols);
    ensure!(ell_cols <= cols, INVALID_SIZE);
    let brows = (rows + block_dim - 1) / block_dim;
    array(brows * ell_cols / block_dim, col_ind)?;
    array(rows * ell_cols, val)?;
    index_type(idx_type)?;
    base(idx_base)?;
    data_type(dt)?;
    let mut m = SpMat::new(rocsparse_format_bell);
    (m.rows, m.cols, m.col, m.val, m.ell_cols, m.block_dir, m.block_dim) =
        (rows, cols, col_ind, val, ell_cols, block_dir, block_dim);
    (m.row_type, m.col_type, m.base, m.data_type, m.constant) = (idx_type, idx_type, idx_base, dt, constant);
    spmat_out(descr, m)
}

#[allow(clippy::too_many_arguments)]
fn create_bell_descr(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    block_dir: rocsparse_direction,
    block_dim: i64,
    ell_cols: i64,
    col_ind: *mut c_void,
    val: *mut c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    bell(descr, rows, cols, block_dir, block_dim, ell_cols, col_ind, val, idx_type, idx_base, dt, false)
}

#[allow(clippy::too_many_arguments)]
fn create_const_bell_descr(
    descr: Option<&mut rocsparse_const_spmat_descr>,
    rows: i64,
    cols: i64,
    block_dir: rocsparse_direction,
    block_dim: i64,
    ell_cols: i64,
    col_ind: *const c_void,
    val: *const c_void,
    idx_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    let (c, v) = (col_ind.cast_mut(), val.cast_mut());
    bell(as_mut_descr(descr), rows, cols, block_dir, block_dim, ell_cols, c, v, idx_type, idx_base, dt, true)
}

#[allow(clippy::too_many_arguments)]
fn sell(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    slice_size: i64,
    colval_size: i64,
    slice_offsets: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
    offsets_type: rocsparse_indextype,
    col_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
    constant: bool,
) -> Result {
    ensure!(descr.is_some(), INVALID_POINTER);
    size!(rows, cols, nnz, slice_size);
    ensure!(slice_size != 0, INVALID_SIZE);
    size!(colval_size);
    ensure!(nnz <= colval_size, INVALID_SIZE);
    ensure!(slice_size <= rows, INVALID_SIZE);
    array(rows, slice_offsets)?;
    array(colval_size, col_ind)?;
    array(colval_size, val)?;
    index_type(offsets_type)?;
    index_type(col_type)?;
    base(idx_base)?;
    data_type(dt)?;
    let mut m = SpMat::new(rocsparse_format_sell);
    (m.rows, m.cols, m.nnz, m.row, m.col, m.val) = (rows, cols, nnz, slice_offsets, col_ind, val);
    (m.sell_slice_size, m.sell_colval_size) = (slice_size, colval_size);
    (m.row_type, m.col_type, m.base, m.data_type, m.constant) = (offsets_type, col_type, idx_base, dt, constant);
    spmat_out(descr, m)
}

#[allow(clippy::too_many_arguments)]
fn create_sell_descr(
    descr: Option<&mut rocsparse_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    slice_size: i64,
    colval_size: i64,
    slice_offsets: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
    offsets_type: rocsparse_indextype,
    col_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    let (o, c, v) = (slice_offsets, col_ind, val);
    sell(descr, rows, cols, nnz, slice_size, colval_size, o, c, v, offsets_type, col_type, idx_base, dt, false)
}

#[allow(clippy::too_many_arguments)]
fn create_const_sell_descr(
    descr: Option<&mut rocsparse_const_spmat_descr>,
    rows: i64,
    cols: i64,
    nnz: i64,
    slice_size: i64,
    colval_size: i64,
    slice_offsets: *const c_void,
    col_ind: *const c_void,
    val: *const c_void,
    offsets_type: rocsparse_indextype,
    col_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    dt: rocsparse_datatype,
) -> Result {
    let (o, c, v) = (slice_offsets.cast_mut(), col_ind.cast_mut(), val.cast_mut());
    let d = as_mut_descr(descr);
    sell(d, rows, cols, nnz, slice_size, colval_size, o, c, v, offsets_type, col_type, idx_base, dt, true)
}

unsafe fn destroy_spmat_descr(descr: rocsparse_const_spmat_descr) -> Result {
    ptr!(descr);
    // SAFETY: made by `spmat_out`, the API's contract.
    unsafe { unbox::<SpMat, _>(descr.cast_mut()) };
    Ok(())
}

/// The matrix `descr` points at, of `format` (`INVALID_VALUE` for another format).
unsafe fn spmat<'a>(descr: rocsparse_const_spmat_descr, formats: &[rocsparse_format]) -> Result<&'a mut SpMat> {
    // SAFETY: the caller's.
    let m = unsafe { SpMat::get(descr) }?;
    ensure!(formats.contains(&m.format), INVALID_VALUE);
    Ok(m)
}

/// Every output of a getter is not null.
macro_rules! outs {
    ($($p:expr),+) => {
        ensure!($($p.is_some())&&+, INVALID_POINTER)
    };
}

#[allow(clippy::too_many_arguments)]
unsafe fn coo_get(
    descr: rocsparse_spmat_descr,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    nnz: Option<&mut i64>,
    row_ind: Option<&mut *mut c_void>,
    col_ind: Option<&mut *mut c_void>,
    val: Option<&mut *mut c_void>,
    idx_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_coo]) }?;
    outs!(rows, cols, nnz, row_ind, col_ind, val, idx_type, idx_base, dt);
    out(rows, m.rows)?;
    out(cols, m.cols)?;
    out(nnz, m.nnz)?;
    out(row_ind, m.row)?;
    out(col_ind, m.col)?;
    out(val, m.val)?;
    out(idx_type, m.row_type)?;
    out(idx_base, m.base)?;
    out(dt, m.data_type)
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_coo_get(
    descr: rocsparse_const_spmat_descr,
    rows: *mut i64,
    cols: *mut i64,
    nnz: *mut i64,
    row_ind: *mut *const c_void,
    col_ind: *mut *const c_void,
    val: *mut *const c_void,
    idx_type: *mut rocsparse_indextype,
    idx_base: *mut rocsparse_index_base,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        coo_get(
            descr.cast_mut(),
            rows.as_mut(),
            cols.as_mut(),
            nnz.as_mut(),
            row_ind.cast::<*mut c_void>().as_mut(),
            col_ind.cast::<*mut c_void>().as_mut(),
            val.cast::<*mut c_void>().as_mut(),
            idx_type.as_mut(),
            idx_base.as_mut(),
            dt.as_mut(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn coo_aos_get(
    descr: rocsparse_spmat_descr,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    nnz: Option<&mut i64>,
    ind: Option<&mut *mut c_void>,
    val: Option<&mut *mut c_void>,
    idx_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_coo_aos]) }?;
    outs!(rows, cols, nnz, ind, val, idx_type, idx_base, dt);
    out(rows, m.rows)?;
    out(cols, m.cols)?;
    out(nnz, m.nnz)?;
    out(ind, m.ind)?;
    out(val, m.val)?;
    out(idx_type, m.row_type)?;
    out(idx_base, m.base)?;
    out(dt, m.data_type)
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_coo_aos_get(
    descr: rocsparse_const_spmat_descr,
    rows: *mut i64,
    cols: *mut i64,
    nnz: *mut i64,
    ind: *mut *const c_void,
    val: *mut *const c_void,
    idx_type: *mut rocsparse_indextype,
    idx_base: *mut rocsparse_index_base,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        coo_aos_get(
            descr.cast_mut(),
            rows.as_mut(),
            cols.as_mut(),
            nnz.as_mut(),
            ind.cast::<*mut c_void>().as_mut(),
            val.cast::<*mut c_void>().as_mut(),
            idx_type.as_mut(),
            idx_base.as_mut(),
            dt.as_mut(),
        )
    }
}

/// A CSR (`csc` false) or CSC matrix's fields: offsets, indices and their types in the API's order.
#[allow(clippy::too_many_arguments)]
unsafe fn compressed_get(
    descr: rocsparse_const_spmat_descr,
    csc: bool,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    nnz: Option<&mut i64>,
    offsets: Option<&mut *mut c_void>,
    indices: Option<&mut *mut c_void>,
    val: Option<&mut *mut c_void>,
    offsets_type: Option<&mut rocsparse_indextype>,
    indices_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    let format = if csc { rocsparse_format_csc } else { rocsparse_format_csr };
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[format]) }?;
    outs!(rows, cols, nnz, offsets, indices, val, offsets_type, indices_type, idx_base, dt);
    out(rows, m.rows)?;
    out(cols, m.cols)?;
    out(nnz, m.nnz)?;
    let (o, i, ot, it) =
        if csc { (m.col, m.row, m.col_type, m.row_type) } else { (m.row, m.col, m.row_type, m.col_type) };
    out(offsets, o)?;
    out(indices, i)?;
    out(val, m.val)?;
    out(offsets_type, ot)?;
    out(indices_type, it)?;
    out(idx_base, m.base)?;
    out(dt, m.data_type)
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr_get(
    descr: rocsparse_spmat_descr,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    nnz: Option<&mut i64>,
    row_ptr: Option<&mut *mut c_void>,
    col_ind: Option<&mut *mut c_void>,
    val: Option<&mut *mut c_void>,
    row_ptr_type: Option<&mut rocsparse_indextype>,
    col_ind_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    unsafe {
        compressed_get(descr, false, rows, cols, nnz, row_ptr, col_ind, val, row_ptr_type, col_ind_type, idx_base, dt)
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_csr_get(
    descr: rocsparse_const_spmat_descr,
    rows: *mut i64,
    cols: *mut i64,
    nnz: *mut i64,
    row_ptr: *mut *const c_void,
    col_ind: *mut *const c_void,
    val: *mut *const c_void,
    row_ptr_type: *mut rocsparse_indextype,
    col_ind_type: *mut rocsparse_indextype,
    idx_base: *mut rocsparse_index_base,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        compressed_get(
            descr,
            false,
            rows.as_mut(),
            cols.as_mut(),
            nnz.as_mut(),
            row_ptr.cast::<*mut c_void>().as_mut(),
            col_ind.cast::<*mut c_void>().as_mut(),
            val.cast::<*mut c_void>().as_mut(),
            row_ptr_type.as_mut(),
            col_ind_type.as_mut(),
            idx_base.as_mut(),
            dt.as_mut(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csc_get(
    descr: rocsparse_spmat_descr,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    nnz: Option<&mut i64>,
    col_ptr: Option<&mut *mut c_void>,
    row_ind: Option<&mut *mut c_void>,
    val: Option<&mut *mut c_void>,
    col_ptr_type: Option<&mut rocsparse_indextype>,
    row_ind_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    unsafe {
        compressed_get(descr, true, rows, cols, nnz, col_ptr, row_ind, val, col_ptr_type, row_ind_type, idx_base, dt)
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_csc_get(
    descr: rocsparse_const_spmat_descr,
    rows: *mut i64,
    cols: *mut i64,
    nnz: *mut i64,
    col_ptr: *mut *const c_void,
    row_ind: *mut *const c_void,
    val: *mut *const c_void,
    col_ptr_type: *mut rocsparse_indextype,
    row_ind_type: *mut rocsparse_indextype,
    idx_base: *mut rocsparse_index_base,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        compressed_get(
            descr,
            true,
            rows.as_mut(),
            cols.as_mut(),
            nnz.as_mut(),
            col_ptr.cast::<*mut c_void>().as_mut(),
            row_ind.cast::<*mut c_void>().as_mut(),
            val.cast::<*mut c_void>().as_mut(),
            col_ptr_type.as_mut(),
            row_ind_type.as_mut(),
            idx_base.as_mut(),
            dt.as_mut(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn ell_get(
    descr: rocsparse_spmat_descr,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    col_ind: Option<&mut *mut c_void>,
    val: Option<&mut *mut c_void>,
    ell_width: Option<&mut i64>,
    idx_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_ell]) }?;
    outs!(rows, cols, col_ind, val, ell_width, idx_type, idx_base, dt);
    out(rows, m.rows)?;
    out(cols, m.cols)?;
    out(col_ind, m.col)?;
    out(val, m.val)?;
    out(ell_width, m.ell_width)?;
    out(idx_type, m.row_type)?;
    out(idx_base, m.base)?;
    out(dt, m.data_type)
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_ell_get(
    descr: rocsparse_const_spmat_descr,
    rows: *mut i64,
    cols: *mut i64,
    col_ind: *mut *const c_void,
    val: *mut *const c_void,
    ell_width: *mut i64,
    idx_type: *mut rocsparse_indextype,
    idx_base: *mut rocsparse_index_base,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        ell_get(
            descr.cast_mut(),
            rows.as_mut(),
            cols.as_mut(),
            col_ind.cast::<*mut c_void>().as_mut(),
            val.cast::<*mut c_void>().as_mut(),
            ell_width.as_mut(),
            idx_type.as_mut(),
            idx_base.as_mut(),
            dt.as_mut(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn bell_get(
    descr: rocsparse_spmat_descr,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    block_dir: Option<&mut rocsparse_direction>,
    block_dim: Option<&mut i64>,
    ell_cols: Option<&mut i64>,
    col_ind: Option<&mut *mut c_void>,
    val: Option<&mut *mut c_void>,
    idx_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_bell]) }?;
    outs!(rows, cols, block_dir, block_dim, ell_cols, col_ind, val, idx_type, idx_base, dt);
    out(rows, m.rows)?;
    out(cols, m.cols)?;
    out(block_dir, m.block_dir)?;
    out(block_dim, m.block_dim)?;
    out(ell_cols, m.ell_cols)?;
    out(col_ind, m.col)?;
    out(val, m.val)?;
    out(idx_type, m.row_type)?;
    out(idx_base, m.base)?;
    out(dt, m.data_type)
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_bell_get(
    descr: rocsparse_const_spmat_descr,
    rows: *mut i64,
    cols: *mut i64,
    block_dir: *mut rocsparse_direction,
    block_dim: *mut i64,
    ell_cols: *mut i64,
    col_ind: *mut *const c_void,
    val: *mut *const c_void,
    idx_type: *mut rocsparse_indextype,
    idx_base: *mut rocsparse_index_base,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        bell_get(
            descr.cast_mut(),
            rows.as_mut(),
            cols.as_mut(),
            block_dir.as_mut(),
            block_dim.as_mut(),
            ell_cols.as_mut(),
            col_ind.cast::<*mut c_void>().as_mut(),
            val.cast::<*mut c_void>().as_mut(),
            idx_type.as_mut(),
            idx_base.as_mut(),
            dt.as_mut(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn sell_get(
    descr: rocsparse_spmat_descr,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    nnz: Option<&mut i64>,
    slice_size: Option<&mut i64>,
    colval_size: Option<&mut i64>,
    slice_offsets: Option<&mut *mut c_void>,
    col_ind: Option<&mut *mut c_void>,
    val: Option<&mut *mut c_void>,
    offsets_type: Option<&mut rocsparse_indextype>,
    col_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_sell]) }?;
    outs!(rows, cols, nnz, slice_size, colval_size, slice_offsets, col_ind, val, offsets_type, col_type, idx_base, dt);
    out(rows, m.rows)?;
    out(cols, m.cols)?;
    out(nnz, m.nnz)?;
    out(slice_size, m.sell_slice_size)?;
    out(colval_size, m.sell_colval_size)?;
    out(slice_offsets, m.row)?;
    out(col_ind, m.col)?;
    out(val, m.val)?;
    out(offsets_type, m.row_type)?;
    out(col_type, m.col_type)?;
    out(idx_base, m.base)?;
    out(dt, m.data_type)
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_sell_get(
    descr: rocsparse_const_spmat_descr,
    rows: *mut i64,
    cols: *mut i64,
    nnz: *mut i64,
    slice_size: *mut i64,
    colval_size: *mut i64,
    slice_offsets: *mut *const c_void,
    col_ind: *mut *const c_void,
    val: *mut *const c_void,
    offsets_type: *mut rocsparse_indextype,
    col_type: *mut rocsparse_indextype,
    idx_base: *mut rocsparse_index_base,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        sell_get(
            descr.cast_mut(),
            rows.as_mut(),
            cols.as_mut(),
            nnz.as_mut(),
            slice_size.as_mut(),
            colval_size.as_mut(),
            slice_offsets.cast::<*mut c_void>().as_mut(),
            col_ind.cast::<*mut c_void>().as_mut(),
            val.cast::<*mut c_void>().as_mut(),
            offsets_type.as_mut(),
            col_type.as_mut(),
            idx_base.as_mut(),
            dt.as_mut(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn bsr_get(
    descr: rocsparse_spmat_descr,
    mb: Option<&mut i64>,
    nb: Option<&mut i64>,
    nnzb: Option<&mut i64>,
    block_dir: Option<&mut rocsparse_direction>,
    block_dim: Option<&mut i64>,
    row_ptr: Option<&mut *mut c_void>,
    col_ind: Option<&mut *mut c_void>,
    val: Option<&mut *mut c_void>,
    row_ptr_type: Option<&mut rocsparse_indextype>,
    col_ind_type: Option<&mut rocsparse_indextype>,
    idx_base: Option<&mut rocsparse_index_base>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_bsr]) }?;
    outs!(mb, nb, nnzb, block_dir, block_dim, row_ptr, col_ind, val, row_ptr_type, col_ind_type, idx_base, dt);
    out(mb, m.rows)?;
    out(nb, m.cols)?;
    out(nnzb, m.nnz)?;
    out(block_dir, m.block_dir)?;
    out(block_dim, m.block_dim)?;
    out(row_ptr, m.row)?;
    out(col_ind, m.col)?;
    out(val, m.val)?;
    out(row_ptr_type, m.row_type)?;
    out(col_ind_type, m.col_type)?;
    out(idx_base, m.base)?;
    out(dt, m.data_type)
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_bsr_get(
    descr: rocsparse_const_spmat_descr,
    mb: *mut i64,
    nb: *mut i64,
    nnzb: *mut i64,
    block_dir: *mut rocsparse_direction,
    block_dim: *mut i64,
    row_ptr: *mut *const c_void,
    col_ind: *mut *const c_void,
    val: *mut *const c_void,
    row_ptr_type: *mut rocsparse_indextype,
    col_ind_type: *mut rocsparse_indextype,
    idx_base: *mut rocsparse_index_base,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        bsr_get(
            descr.cast_mut(),
            mb.as_mut(),
            nb.as_mut(),
            nnzb.as_mut(),
            block_dir.as_mut(),
            block_dim.as_mut(),
            row_ptr.cast::<*mut c_void>().as_mut(),
            col_ind.cast::<*mut c_void>().as_mut(),
            val.cast::<*mut c_void>().as_mut(),
            row_ptr_type.as_mut(),
            col_ind_type.as_mut(),
            idx_base.as_mut(),
            dt.as_mut(),
        )
    }
}

unsafe fn coo_set_pointers(
    descr: rocsparse_spmat_descr,
    row_ind: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_coo]) }?;
    ptr!(row_ind, col_ind, val);
    (m.row, m.col, m.val) = (row_ind, col_ind, val);
    Ok(())
}

unsafe fn coo_aos_set_pointers(descr: rocsparse_spmat_descr, ind: *mut c_void, val: *mut c_void) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_coo_aos]) }?;
    ptr!(ind, val);
    (m.ind, m.val) = (ind, val);
    Ok(())
}

unsafe fn csr_set_pointers(
    descr: rocsparse_spmat_descr,
    row_ptr: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_csr]) }?;
    ptr!(row_ptr);
    ensure!(m.nnz == 0 || !(col_ind.is_null() || val.is_null()), INVALID_POINTER);
    (m.row, m.col, m.val) = (row_ptr, col_ind, val);
    // The sparsity pattern may differ: SpMV analyses again (rocsparse_auxiliary.cpp:3820).
    m.analysed = false;
    Ok(())
}

unsafe fn csc_set_pointers(
    descr: rocsparse_spmat_descr,
    col_ptr: *mut c_void,
    row_ind: *mut c_void,
    val: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_csc]) }?;
    ptr!(col_ptr);
    ensure!(m.nnz == 0 || !(row_ind.is_null() || val.is_null()), INVALID_POINTER);
    (m.col, m.row, m.val) = (col_ptr, row_ind, val);
    m.analysed = false;
    Ok(())
}

unsafe fn ell_set_pointers(descr: rocsparse_spmat_descr, col_ind: *mut c_void, val: *mut c_void) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_ell]) }?;
    ptr!(col_ind, val);
    (m.col, m.val) = (col_ind, val);
    Ok(())
}

unsafe fn bsr_set_pointers(
    descr: rocsparse_spmat_descr,
    row_ptr: *mut c_void,
    col_ind: *mut c_void,
    val: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { spmat(descr, &[rocsparse_format_bsr]) }?;
    ptr!(row_ptr);
    ensure!(m.nnz == 0 || !(col_ind.is_null() || val.is_null()), INVALID_POINTER);
    (m.row, m.col, m.val) = (row_ptr, col_ind, val);
    m.analysed = false;
    Ok(())
}

unsafe fn spmat_get_size(
    descr: rocsparse_const_spmat_descr,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    nnz: Option<&mut i64>,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    outs!(rows, cols, nnz);
    out(rows, m.rows)?;
    out(cols, m.cols)?;
    out(nnz, m.nnz)
}

unsafe fn spmat_get_format(descr: rocsparse_const_spmat_descr, format: Option<&mut rocsparse_format>) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    out(format, m.format)
}

unsafe fn spmat_get_index_base(descr: rocsparse_const_spmat_descr, base: Option<&mut rocsparse_index_base>) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    out(base, m.base)
}

unsafe fn spmat_get_values(descr: rocsparse_spmat_descr, values: Option<&mut *mut c_void>) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    out(values, m.val)
}

unsafe fn const_spmat_get_values(descr: rocsparse_const_spmat_descr, values: Option<&mut *const c_void>) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    out(values, m.val)
}

unsafe fn spmat_set_values(descr: rocsparse_spmat_descr, values: *mut c_void) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    ptr!(values);
    m.val = values;
    Ok(())
}

unsafe fn spmat_get_nnz(descr: rocsparse_const_spmat_descr, nnz: Option<&mut i64>) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    out(nnz, m.nnz)
}

/// The number of entries of ELL and blocked ELL matrices follows from their width and cannot be set.
unsafe fn spmat_set_nnz(descr: rocsparse_spmat_descr, nnz: i64) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    size!(nnz);
    ensure!(m.format != rocsparse_format_ell && m.format != rocsparse_format_bell, INVALID_VALUE);
    m.nnz = nnz;
    Ok(())
}

unsafe fn spmat_get_strided_batch(descr: rocsparse_const_spmat_descr, batch_count: Option<&mut c_int>) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    out(batch_count, m.batch_count as c_int)
}

unsafe fn spmat_set_strided_batch(descr: rocsparse_spmat_descr, batch_count: c_int) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    ensure!(batch_count > 0, INVALID_VALUE);
    m.batch_count = batch_count.into();
    Ok(())
}

unsafe fn coo_set_strided_batch(descr: rocsparse_spmat_descr, batch_count: c_int, batch_stride: i64) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    ensure!(batch_count > 0 && batch_stride >= 0, INVALID_VALUE);
    (m.batch_count, m.batch_stride) = (batch_count.into(), batch_stride);
    Ok(())
}

/// CSR and CSC: the offsets' stride and the indices' and values' stride.
unsafe fn csr_set_strided_batch(
    descr: rocsparse_spmat_descr,
    batch_count: c_int,
    offsets_stride: i64,
    columns_values_stride: i64,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    ensure!(batch_count > 0 && offsets_stride >= 0 && columns_values_stride >= 0, INVALID_VALUE);
    m.batch_count = batch_count.into();
    m.batch_stride = columns_values_stride;
    m.offsets_batch_stride = offsets_stride;
    m.columns_values_batch_stride = columns_values_stride;
    Ok(())
}

unsafe fn csc_set_strided_batch(
    descr: rocsparse_spmat_descr,
    batch_count: c_int,
    offsets_stride: i64,
    rows_values_stride: i64,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { csr_set_strided_batch(descr, batch_count, offsets_stride, rows_values_stride) }
}

unsafe fn spmat_get_attribute(
    descr: rocsparse_const_spmat_descr,
    attribute: rocsparse_spmat_attribute,
    data: *mut c_void,
    size: usize,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    ensure!(attribute <= 3, INVALID_VALUE);
    ptr!(data);
    ensure!(size == size_of::<u32>(), INVALID_SIZE);
    let v = match attribute {
        rocsparse_spmat_attribute_::rocsparse_spmat_fill_mode => m.descr.fill,
        rocsparse_spmat_attribute_::rocsparse_spmat_diag_type => m.descr.diag,
        rocsparse_spmat_attribute_::rocsparse_spmat_matrix_type => m.descr.mtype,
        _ => m.descr.storage,
    };
    // SAFETY: `data` holds the 4 bytes `size` says.
    unsafe { data.cast::<u32>().write_unaligned(v) };
    Ok(())
}

unsafe fn spmat_set_attribute(
    descr: rocsparse_spmat_descr,
    attribute: rocsparse_spmat_attribute,
    data: *const c_void,
    size: usize,
) -> Result {
    // SAFETY: the API's contract.
    let m = unsafe { SpMat::get(descr) }?;
    ensure!(attribute <= 3, INVALID_VALUE);
    ptr!(data);
    ensure!(size == size_of::<u32>(), INVALID_SIZE);
    // SAFETY: `data` holds the 4 bytes `size` says.
    let v = unsafe { data.cast::<u32>().read_unaligned() };
    let (field, max) = match attribute {
        rocsparse_spmat_attribute_::rocsparse_spmat_fill_mode => (&mut m.descr.fill, 1),
        rocsparse_spmat_attribute_::rocsparse_spmat_diag_type => (&mut m.descr.diag, 1),
        rocsparse_spmat_attribute_::rocsparse_spmat_matrix_type => (&mut m.descr.mtype, 3),
        _ => (&mut m.descr.storage, 1),
    };
    ensure!(v <= max, INVALID_VALUE);
    *field = v;
    Ok(())
}

fn dnvec(descr: Option<&mut rocsparse_dnvec_descr>, size: i64, values: *mut c_void, dt: u32) -> Result {
    let descr = descr.ok_or(INVALID_POINTER)?;
    size!(size);
    array(size, values)?;
    data_type(dt)?;
    *descr = boxed(DnVec { size, values, data_type: dt, batch_count: 1, batch_stride: 0 });
    Ok(())
}

fn create_dnvec_descr(
    descr: Option<&mut rocsparse_dnvec_descr>,
    size: i64,
    values: *mut c_void,
    dt: rocsparse_datatype,
) -> Result {
    dnvec(descr, size, values, dt)
}

fn create_const_dnvec_descr(
    descr: Option<&mut rocsparse_const_dnvec_descr>,
    size: i64,
    values: *const c_void,
    dt: rocsparse_datatype,
) -> Result {
    // SAFETY: the two descriptor types are pointers to the same structure.
    let descr = descr.map(|d| unsafe { &mut *(d as *mut rocsparse_const_dnvec_descr as *mut rocsparse_dnvec_descr) });
    dnvec(descr, size, values.cast_mut(), dt)
}

unsafe fn destroy_dnvec_descr(descr: rocsparse_const_dnvec_descr) -> Result {
    ptr!(descr);
    // SAFETY: made by `dnvec`, the API's contract.
    unsafe { unbox::<DnVec, _>(descr.cast_mut()) };
    Ok(())
}

unsafe fn dnvec_get(
    descr: rocsparse_dnvec_descr,
    size: Option<&mut i64>,
    values: Option<&mut *mut c_void>,
    dt: Option<&mut rocsparse_datatype>,
) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnVec::get(descr) }?;
    outs!(size, values, dt);
    out(size, d.size)?;
    out(values, d.values)?;
    out(dt, d.data_type)
}

unsafe fn const_dnvec_get(
    descr: rocsparse_const_dnvec_descr,
    size: *mut i64,
    values: *mut *const c_void,
    dt: *mut rocsparse_datatype,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe { dnvec_get(descr.cast_mut(), size.as_mut(), values.cast::<*mut c_void>().as_mut(), dt.as_mut()) }
}

unsafe fn dnvec_get_values(descr: rocsparse_dnvec_descr, values: Option<&mut *mut c_void>) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnVec::get(descr) }?;
    out(values, d.values)
}

unsafe fn const_dnvec_get_values(descr: rocsparse_const_dnvec_descr, values: Option<&mut *const c_void>) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnVec::get(descr) }?;
    out(values, d.values)
}

unsafe fn dnvec_set_values(descr: rocsparse_dnvec_descr, values: *mut c_void) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnVec::get(descr) }?;
    ptr!(values);
    d.values = values;
    Ok(())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn rocsparse_dnvec_get_strided_batch(
    descr: rocsparse_const_dnvec_descr,
    batch_count: *mut c_int,
    batch_stride: *mut i64,
) -> rocsparse_status {
    use crate::entry::Out;
    crate::entry::call("rocsparse_dnvec_get_strided_batch", || {
        let get = || -> Result {
            let d = unsafe { DnVec::get(descr) }?;
            let (batch_count, batch_stride) = unsafe { (batch_count.as_mut(), batch_stride.as_mut()) };
            outs!(batch_count, batch_stride);
            out(batch_count, d.batch_count)?;
            out(batch_stride, d.batch_stride)
        };
        get().out()
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn rocsparse_dnvec_set_strided_batch(
    descr: rocsparse_dnvec_descr,
    batch_count: c_int,
    batch_stride: i64,
) -> rocsparse_status {
    use crate::entry::Out;
    crate::entry::call("rocsparse_dnvec_set_strided_batch", || {
        let set = || -> Result {
            let d = unsafe { DnVec::get(descr) }?;
            ensure!(batch_count > 0, INVALID_VALUE);
            (d.batch_count, d.batch_stride) = (batch_count, batch_stride);
            Ok(())
        };
        set().out()
    })
}

#[allow(clippy::too_many_arguments)]
fn dnmat(
    descr: Option<&mut rocsparse_dnmat_descr>,
    rows: i64,
    cols: i64,
    ld: i64,
    values: *mut c_void,
    dt: rocsparse_datatype,
    order: rocsparse_order,
) -> Result {
    let descr = descr.ok_or(INVALID_POINTER)?;
    size!(rows, cols);
    data_type(dt)?;
    ensure!(order <= 1, INVALID_VALUE);
    let lead = if order == rocsparse_order_::rocsparse_order_row { cols } else { rows };
    ensure!(ld >= lead.max(1), INVALID_SIZE);
    array(rows * cols, values)?;
    *descr = boxed(DnMat { rows, cols, ld, values, data_type: dt, order, batch_count: 1, batch_stride: 0 });
    Ok(())
}

fn create_dnmat_descr(
    descr: Option<&mut rocsparse_dnmat_descr>,
    rows: i64,
    cols: i64,
    ld: i64,
    values: *mut c_void,
    dt: rocsparse_datatype,
    order: rocsparse_order,
) -> Result {
    dnmat(descr, rows, cols, ld, values, dt, order)
}

fn create_const_dnmat_descr(
    descr: Option<&mut rocsparse_const_dnmat_descr>,
    rows: i64,
    cols: i64,
    ld: i64,
    values: *const c_void,
    dt: rocsparse_datatype,
    order: rocsparse_order,
) -> Result {
    // SAFETY: the two descriptor types are pointers to the same structure.
    let descr = descr.map(|d| unsafe { &mut *(d as *mut rocsparse_const_dnmat_descr as *mut rocsparse_dnmat_descr) });
    dnmat(descr, rows, cols, ld, values.cast_mut(), dt, order)
}

unsafe fn destroy_dnmat_descr(descr: rocsparse_const_dnmat_descr) -> Result {
    ptr!(descr);
    // SAFETY: made by `dnmat`, the API's contract.
    unsafe { unbox::<DnMat, _>(descr.cast_mut()) };
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn dnmat_get(
    descr: rocsparse_dnmat_descr,
    rows: Option<&mut i64>,
    cols: Option<&mut i64>,
    ld: Option<&mut i64>,
    values: Option<&mut *mut c_void>,
    dt: Option<&mut rocsparse_datatype>,
    order: Option<&mut rocsparse_order>,
) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnMat::get(descr) }?;
    outs!(rows, cols, ld, values, dt, order);
    out(rows, d.rows)?;
    out(cols, d.cols)?;
    out(ld, d.ld)?;
    out(values, d.values)?;
    out(dt, d.data_type)?;
    out(order, d.order)
}

#[allow(clippy::too_many_arguments)]
unsafe fn const_dnmat_get(
    descr: rocsparse_const_dnmat_descr,
    rows: *mut i64,
    cols: *mut i64,
    ld: *mut i64,
    values: *mut *const c_void,
    dt: *mut rocsparse_datatype,
    order: *mut rocsparse_order,
) -> Result {
    // SAFETY: the API's contract; the outputs have the layout of the mutable getter's.
    unsafe {
        dnmat_get(
            descr.cast_mut(),
            rows.as_mut(),
            cols.as_mut(),
            ld.as_mut(),
            values.cast::<*mut c_void>().as_mut(),
            dt.as_mut(),
            order.as_mut(),
        )
    }
}

unsafe fn dnmat_get_values(descr: rocsparse_dnmat_descr, values: Option<&mut *mut c_void>) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnMat::get(descr) }?;
    out(values, d.values)
}

unsafe fn const_dnmat_get_values(descr: rocsparse_const_dnmat_descr, values: Option<&mut *const c_void>) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnMat::get(descr) }?;
    out(values, d.values)
}

unsafe fn dnmat_set_values(descr: rocsparse_dnmat_descr, values: *mut c_void) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnMat::get(descr) }?;
    ptr!(values);
    d.values = values;
    Ok(())
}

unsafe fn dnmat_get_strided_batch(
    descr: rocsparse_const_dnmat_descr,
    batch_count: Option<&mut c_int>,
    batch_stride: Option<&mut i64>,
) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnMat::get(descr) }?;
    outs!(batch_count, batch_stride);
    out(batch_count, d.batch_count as c_int)?;
    out(batch_stride, d.batch_stride)
}

unsafe fn dnmat_set_strided_batch(descr: rocsparse_dnmat_descr, batch_count: c_int, batch_stride: i64) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { DnMat::get(descr) }?;
    ensure!(batch_count > 0 && batch_stride >= 0, INVALID_VALUE);
    (d.batch_count, d.batch_stride) = (batch_count.into(), batch_stride);
    Ok(())
}
