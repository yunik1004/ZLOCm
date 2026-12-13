//! Format conversions: CSR, CSC, COO, BSR, general BSR, ELL and dense matrices, sorting, permutations and
//! nonzero counts. cuSPARSE's legacy conversions do the block formats, CSR to CSC and the sorts; the dense and ELL
//! conversions and permutations are kernels of `cu/conversion.cu`.

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::nv::{self, nv};
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    bsr2csr => [rocsparse_sbsr2csr, rocsparse_dbsr2csr, rocsparse_cbsr2csr, rocsparse_zbsr2csr],
    gebsr2csr => [rocsparse_sgebsr2csr, rocsparse_dgebsr2csr, rocsparse_cgebsr2csr, rocsparse_zgebsr2csr],
    coo2csr => [rocsparse_coo2csr],
    csr2coo => [rocsparse_csr2coo],
    coo2dense => [rocsparse_scoo2dense, rocsparse_dcoo2dense, rocsparse_ccoo2dense, rocsparse_zcoo2dense],
    csr2dense => [rocsparse_scsr2dense, rocsparse_dcsr2dense, rocsparse_ccsr2dense, rocsparse_zcsr2dense],
    csc2dense => [rocsparse_scsc2dense, rocsparse_dcsc2dense, rocsparse_ccsc2dense, rocsparse_zcsc2dense],
    dense2csr => [rocsparse_sdense2csr, rocsparse_ddense2csr, rocsparse_cdense2csr, rocsparse_zdense2csr],
    dense2csc => [rocsparse_sdense2csc, rocsparse_ddense2csc, rocsparse_cdense2csc, rocsparse_zdense2csc],
    dense2coo => [rocsparse_sdense2coo, rocsparse_ddense2coo, rocsparse_cdense2coo, rocsparse_zdense2coo],
    nnz => [rocsparse_snnz, rocsparse_dnnz, rocsparse_cnnz, rocsparse_znnz],
    coosort_buffer_size => [rocsparse_coosort_buffer_size],
    coosort_by_row => [rocsparse_coosort_by_row],
    coosort_by_column => [rocsparse_coosort_by_column],
    csrsort_buffer_size => [rocsparse_csrsort_buffer_size],
    csrsort => [rocsparse_csrsort],
    cscsort_buffer_size => [rocsparse_cscsort_buffer_size],
    cscsort => [rocsparse_cscsort],
    csr2csc_buffer_size => [rocsparse_csr2csc_buffer_size],
    csr2csc => [rocsparse_scsr2csc, rocsparse_dcsr2csc, rocsparse_ccsr2csc, rocsparse_zcsr2csc],
    csr2bsr_nnz => [rocsparse_csr2bsr_nnz],
    csr2bsr => [rocsparse_scsr2bsr, rocsparse_dcsr2bsr, rocsparse_ccsr2bsr, rocsparse_zcsr2bsr],
    csr2gebsr_buffer_size => [
        rocsparse_scsr2gebsr_buffer_size,
        rocsparse_dcsr2gebsr_buffer_size,
        rocsparse_ccsr2gebsr_buffer_size,
        rocsparse_zcsr2gebsr_buffer_size
    ],
    csr2gebsr_nnz => [rocsparse_csr2gebsr_nnz],
    csr2gebsr => [rocsparse_scsr2gebsr, rocsparse_dcsr2gebsr, rocsparse_ccsr2gebsr, rocsparse_zcsr2gebsr],
    gebsr2gebsc_buffer_size => [
        rocsparse_sgebsr2gebsc_buffer_size,
        rocsparse_dgebsr2gebsc_buffer_size,
        rocsparse_cgebsr2gebsc_buffer_size,
        rocsparse_zgebsr2gebsc_buffer_size
    ],
    gebsr2gebsc => [rocsparse_sgebsr2gebsc, rocsparse_dgebsr2gebsc, rocsparse_cgebsr2gebsc, rocsparse_zgebsr2gebsc],
    gebsr2gebsr_buffer_size => [
        rocsparse_sgebsr2gebsr_buffer_size,
        rocsparse_dgebsr2gebsr_buffer_size,
        rocsparse_cgebsr2gebsr_buffer_size,
        rocsparse_zgebsr2gebsr_buffer_size
    ],
    gebsr2gebsr_nnz => [rocsparse_gebsr2gebsr_nnz],
    gebsr2gebsr => [rocsparse_sgebsr2gebsr, rocsparse_dgebsr2gebsr, rocsparse_cgebsr2gebsr, rocsparse_zgebsr2gebsr],
    csr2ell_width => [rocsparse_csr2ell_width],
    csr2ell => [rocsparse_scsr2ell, rocsparse_dcsr2ell, rocsparse_ccsr2ell, rocsparse_zcsr2ell],
    ell2csr_nnz => [rocsparse_ell2csr_nnz],
    ell2csr => [rocsparse_sell2csr, rocsparse_dell2csr, rocsparse_cell2csr, rocsparse_zell2csr],
    create_identity_permutation => [rocsparse_create_identity_permutation],
    set_identity_permutation => [rocsparse_set_identity_permutation],
    inverse_permutation => [rocsparse_inverse_permutation],
);

/// `Err(INVALID_POINTER)` when an array of `n` (> 0) entries is null.
macro_rules! arr {
    ($n:expr, $($p:expr),+ $(,)?) => {
        $(if ($n as i64) > 0 && $p.is_null() {
            return Err(INVALID_POINTER);
        })+
    };
}

/// Whether any of `arrays` is null: rocSPARSE reads a matrix's number of entries from its offsets (a wait) to check
/// the arrays of that length only then.
fn any_null(arrays: &[*const c_void]) -> bool {
    arrays.iter().any(|p| p.is_null())
}

/// Calls cuSPARSE's function of value type `T` among the four named (single, double, complex, double complex),
/// the value pointers given as `.cast()` to the single precision function's.
macro_rules! nvt {
    ($T:ty, [$s:ident, $d:ident, $c:ident, $z:ident]($($a:expr),* $(,)?)) => {{
        let lib = nv::cusparse()?;
        // SAFETY: the four functions differ only in the pointee type of their value pointers.
        #[allow(clippy::missing_transmute_annotations)] // the function types are long and the S one is inferred
        let f = match <$T as Scalar>::T {
            "s" => lib.$s,
            "d" => unsafe { std::mem::transmute(lib.$d) },
            "c" => unsafe { std::mem::transmute(lib.$c) },
            _ => unsafe { std::mem::transmute(lib.$z) },
        };
        // SAFETY: the arguments are valid for the call, as the caller checked or rocSPARSE's API requires.
        nv::check(unsafe { f($($a),*) })
    }};
}

/// A direction argument: `INVALID_VALUE` unless row or column.
fn direction(dir: rocsparse_direction) -> Result {
    ensure!(dir <= rocsparse_direction_::rocsparse_direction_column, INVALID_VALUE);
    Ok(())
}

/// The descriptor `d`, which must be general and sorted (`NOT_IMPLEMENTED`, `REQUIRES_SORTED_STORAGE`).
///
/// # Safety
/// `d` is null or a matrix descriptor.
unsafe fn general<'a>(d: rocsparse_mat_descr) -> Result<&'a MatDescr> {
    // SAFETY: the caller's.
    let d = unsafe { MatDescr::get(d) }?;
    ensure!(d.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    ensure!(d.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
    Ok(d)
}

/// The descriptor `d`, which must be sorted (`REQUIRES_SORTED_STORAGE`).
///
/// # Safety
/// `d` is null or a matrix descriptor.
unsafe fn sorted<'a>(d: rocsparse_mat_descr) -> Result<&'a MatDescr> {
    // SAFETY: the caller's.
    let d = unsafe { MatDescr::get(d) }?;
    ensure!(d.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    Ok(d)
}

/// Sets `n` integers of device memory `p` to `v`.
fn fill(h: &Handle, p: *mut i32, n: i64, v: i32) -> Result {
    if n <= 0 {
        return Ok(());
    }
    // SAFETY: `p` holds `n` integers, the caller's.
    unsafe { h.launch(&kernels::conversion, "fill_i32", n as u64, &args![n, p, v]) }
}

/// Turns `ptr[0..=lines]` (`ptr[0]` the base, `ptr[i + 1]` the count of line `i`) into offsets.
fn scan(h: &Handle, ptr: *mut i32, lines: i64) -> Result {
    let n = lines + 1;
    let shape = Shape { grid: (1, 1, 1), block: (1024, 1, 1), shared: 0 };
    // SAFETY: `ptr` holds `lines + 1` integers, the caller's.
    unsafe { h.launch_shape(&kernels::conversion, "inclusive_scan_i32", shape, &args![n, ptr]) }
}

/// Writes `v` through `p`, a device pointer in device pointer mode, else a host one.
fn put_int(h: &Handle, p: *mut i32, v: i32) -> Result {
    ptr!(p);
    if h.device_scalars() {
        upload(h.stream, p, &[v])
    } else {
        // SAFETY: a host pointer, the API's contract.
        unsafe { p.write(v) };
        Ok(())
    }
}

/// The value of `p[i]` on the device.
fn at(h: &Handle, p: *const i32, i: i64) -> Result<i32> {
    // SAFETY: `p` holds more than `i` integers, the caller's.
    download1(h.stream, unsafe { p.add(i as usize) })
}

/// The cuSPARSE descriptor of a general matrix with `d`'s index base.
fn cu_descr(d: &MatDescr) -> Result<nv::MatDescr> {
    nv::MatDescr::general(d.base)
}

#[allow(clippy::too_many_arguments)]
unsafe fn bsr2csr<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    bsr_descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_val: *mut T,
    csr_row_ptr: *mut rocsparse_int,
    csr_col_ind: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(mb, nb);
    let bd = unsafe { general(bsr_descr) }?;
    size!(block_dim);
    ensure!(block_dim != 0, INVALID_SIZE);
    let cd = unsafe { general(csr_descr) }?;
    if mb == 0 || nb == 0 {
        if !csr_row_ptr.is_null() {
            fill(h, csr_row_ptr, mb as i64 * block_dim as i64 + 1, cd.base as i32)?;
        }
        return Ok(());
    }
    arr!(mb, bsr_row_ptr, csr_row_ptr);
    // rocsparse_bsr2csr.cpp:291-308 of ROCm 7.2.4.
    if any_null(&[csr_val.cast(), csr_col_ind.cast()]) {
        let nnzb = (at(h, bsr_row_ptr, mb as i64)? - at(h, bsr_row_ptr, 0)?) as i64;
        arr!(nnzb, csr_val, csr_col_ind);
    }
    ptr!(bsr_val, bsr_col_ind);
    ensure!(block_dim <= 256, NOT_IMPLEMENTED);
    let (bdc, cdc) = (cu_descr(bd)?, cu_descr(cd)?);
    let nvh = h.nv()?;
    nvt!(
        T,
        [cusparseSbsr2csr, cusparseDbsr2csr, cusparseCbsr2csr, cusparseZbsr2csr](
            nvh,
            nv::dir(dir)?,
            mb,
            nb,
            bdc.0,
            bsr_val.cast(),
            bsr_row_ptr,
            bsr_col_ind,
            block_dim,
            cdc.0,
            csr_val.cast(),
            csr_row_ptr,
            csr_col_ind
        )
    )
}

#[allow(clippy::too_many_arguments)]
unsafe fn gebsr2csr<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    bsr_descr: rocsparse_mat_descr,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    row_block_dim: rocsparse_int,
    col_block_dim: rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_val: *mut T,
    csr_row_ptr: *mut rocsparse_int,
    csr_col_ind: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(mb, nb);
    let bd = unsafe { general(bsr_descr) }?;
    size!(row_block_dim, col_block_dim);
    ensure!(row_block_dim != 0 && col_block_dim != 0, INVALID_SIZE);
    let cd = unsafe { general(csr_descr) }?;
    if mb == 0 || nb == 0 {
        if !csr_row_ptr.is_null() {
            fill(h, csr_row_ptr, mb as i64 * row_block_dim as i64 + 1, cd.base as i32)?;
        }
        return Ok(());
    }
    arr!(mb, bsr_row_ptr, csr_row_ptr);
    // rocsparse_gebsr2csr.cpp:461-470 of ROCm 7.2.4.
    if any_null(&[bsr_val.cast(), bsr_col_ind.cast(), csr_val.cast(), csr_col_ind.cast()]) {
        let nnzb = (at(h, bsr_row_ptr, mb as i64)? - at(h, bsr_row_ptr, 0)?) as i64;
        arr!(nnzb, bsr_val, bsr_col_ind, csr_val, csr_col_ind);
    }
    let (bdc, cdc) = (cu_descr(bd)?, cu_descr(cd)?);
    let nvh = h.nv()?;
    nvt!(
        T,
        [cusparseSgebsr2csr, cusparseDgebsr2csr, cusparseCgebsr2csr, cusparseZgebsr2csr](
            nvh,
            nv::dir(dir)?,
            mb,
            nb,
            bdc.0,
            bsr_val.cast(),
            bsr_row_ptr,
            bsr_col_ind,
            row_block_dim,
            col_block_dim,
            cdc.0,
            csr_val.cast(),
            csr_row_ptr,
            csr_col_ind
        )
    )
}

unsafe fn coo2csr(
    handle: rocsparse_handle,
    coo_row_ind: *const rocsparse_int,
    nnz: rocsparse_int,
    m: rocsparse_int,
    csr_row_ptr: *mut rocsparse_int,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(nnz, m);
    arr!(nnz, coo_row_ind);
    arr!(m, csr_row_ptr);
    ensure!(base <= 1, INVALID_VALUE);
    if m == 0 {
        return Ok(());
    }
    if nnz == 0 {
        return fill(h, csr_row_ptr, m as i64 + 1, base as i32);
    }
    nv!(cusparseXcoo2csr(h.nv()?, coo_row_ind, nnz, m, csr_row_ptr, base))
}

unsafe fn csr2coo(
    handle: rocsparse_handle,
    csr_row_ptr: *const rocsparse_int,
    nnz: rocsparse_int,
    m: rocsparse_int,
    coo_row_ind: *mut rocsparse_int,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(nnz, m);
    arr!(m, csr_row_ptr);
    arr!(nnz, coo_row_ind);
    ensure!(base <= 1, INVALID_VALUE);
    if m == 0 || nnz == 0 {
        return Ok(());
    }
    nv!(cusparseXcsr2coo(h.nv()?, csr_row_ptr, nnz, m, coo_row_ind, base))
}

/// Zeroes the `m` x `n` column-major matrix `a`.
fn zero_dense<T: Scalar>(h: &Handle, m: i64, n: i64, a: *mut T, ld: i64) -> Result {
    // SAFETY: `a` holds the matrix, the caller's.
    unsafe { h.launch(&kernels::conversion, &format!("zero_dense_{}", T::T), (m * n) as u64, &args![m, n, a, ld]) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn coo2dense<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    coo_val: *const T,
    coo_row_ind: *const rocsparse_int,
    coo_col_ind: *const rocsparse_int,
    a: *mut T,
    ld: rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n);
    ensure!(ld >= m, INVALID_SIZE);
    size!(nnz);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    arr!(nnz, coo_val, coo_row_ind, coo_col_ind);
    arr!(m as i64 * n as i64, a);
    if m == 0 || n == 0 {
        return Ok(());
    }
    let (m, n, nnz, ld, base) = (m as i64, n as i64, nnz as i64, ld as i64, d.base as i32);
    zero_dense(h, m, n, a, ld)?;
    if nnz == 0 {
        return Ok(());
    }
    let name = format!("coo2dense_{}", T::T);
    // SAFETY: the arrays hold `nnz` entries within the matrix, the API's contract.
    unsafe {
        h.launch(&kernels::conversion, &name, nnz as u64, &args![nnz, coo_val, coo_row_ind, coo_col_ind, base, a, ld])
    }
}

/// CSR (`by_row`) or CSC to dense.
#[allow(clippy::too_many_arguments)]
unsafe fn csx2dense<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    a: *mut T,
    ld: rocsparse_int,
    by_row: bool,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    size!(m, n);
    ensure!(ld >= m, INVALID_SIZE);
    if m == 0 || n == 0 {
        return Ok(());
    }
    ensure!(d.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    ensure!(d.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
    let lines = if by_row { m as i64 } else { n as i64 };
    arr!(lines, ptr);
    if val.is_null() || ind.is_null() {
        let nnz = at(h, ptr, lines)? - at(h, ptr, 0)?;
        arr!(nnz, val, ind);
    }
    ptr!(a);
    let (m, n, ld, base) = (m as i64, n as i64, ld as i64, d.base as i32);
    zero_dense(h, m, n, a, ld)?;
    let name = format!("csx2dense_{}", T::T);
    // SAFETY: the arrays hold the matrix, the API's contract.
    unsafe { h.launch(&kernels::conversion, &name, lines as u64, &args![lines, val, ptr, ind, base, by_row, a, ld]) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr2dense<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    a: *mut T,
    ld: rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { csx2dense(handle, m, n, descr, csr_val, csr_row_ptr, csr_col_ind, a, ld, true) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csc2dense<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    descr: rocsparse_mat_descr,
    csc_val: *const T,
    csc_col_ptr: *const rocsparse_int,
    csc_row_ind: *const rocsparse_int,
    a: *mut T,
    ld: rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { csx2dense(handle, m, n, descr, csc_val, csc_col_ptr, csc_row_ind, a, ld, false) }
}

/// Dense to CSR (`by_row`, and COO when `other` receives the row indices) or CSC, given the nonzeros per line.
#[allow(clippy::too_many_arguments)]
unsafe fn dense2csx<T: Scalar>(
    h: &Handle,
    m: rocsparse_int,
    n: rocsparse_int,
    d: &MatDescr,
    a: *const T,
    ld: rocsparse_int,
    counts: *const rocsparse_int,
    val: *mut T,
    ptr: *mut rocsparse_int,
    ind: *mut rocsparse_int,
    other: *mut rocsparse_int,
    by_row: bool,
) -> Result {
    let lines = if by_row { m as i64 } else { n as i64 };
    let base = d.base as i32;
    // SAFETY: `counts` holds `lines` integers and `ptr` one more, the API's contract.
    unsafe { h.launch(&kernels::conversion, "counts_to_ptr", lines as u64, &args![lines, counts, ptr, base]) }?;
    scan(h, ptr, lines)?;
    let (m, n, ld) = (m as i64, n as i64, ld as i64);
    let name = format!("dense2csx_{}", T::T);
    // SAFETY: the outputs hold the nonzeros `counts` gives, the API's contract.
    unsafe {
        h.launch(&kernels::conversion, &name, lines as u64, &args![m, n, a, ld, by_row, ptr, val, ind, other, base])
    }
}

/// The checks dense2csr and dense2csc share; `Ok(false)` after a quick return.
#[allow(clippy::too_many_arguments)]
unsafe fn dense2csx_check<T: Scalar>(
    h: &Handle,
    m: rocsparse_int,
    n: rocsparse_int,
    descr: rocsparse_mat_descr,
    a: *const T,
    ld: rocsparse_int,
    ptr: *mut rocsparse_int,
    by_row: bool,
) -> Result<bool> {
    size!(m, n);
    ensure!(ld >= m, INVALID_SIZE);
    if m == 0 || n == 0 {
        if !ptr.is_null() {
            // SAFETY: the API's contract.
            let base = unsafe { MatDescr::get(descr) }.map_or(0, |d| d.base as i32);
            fill(h, ptr, if by_row { m as i64 } else { n as i64 } + 1, base)?;
        }
        return Ok(false);
    }
    // SAFETY: the API's contract.
    unsafe { general(descr) }?;
    ptr!(a);
    Ok(true)
}

#[allow(clippy::too_many_arguments)]
unsafe fn dense2csr<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    descr: rocsparse_mat_descr,
    a: *const T,
    ld: rocsparse_int,
    nnz_per_rows: *const rocsparse_int,
    csr_val: *mut T,
    csr_row_ptr: *mut rocsparse_int,
    csr_col_ind: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every call below.
    let h = unsafe { Handle::get(handle) }?;
    if !unsafe { dense2csx_check(h, m, n, descr, a, ld, csr_row_ptr, true) }? {
        return Ok(());
    }
    ptr!(nnz_per_rows, csr_row_ptr);
    let d = unsafe { MatDescr::get(descr) }?;
    let none = std::ptr::null_mut();
    unsafe { dense2csx(h, m, n, d, a, ld, nnz_per_rows, csr_val, csr_row_ptr, csr_col_ind, none, true) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn dense2csc<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    descr: rocsparse_mat_descr,
    a: *const T,
    ld: rocsparse_int,
    nnz_per_columns: *const rocsparse_int,
    csc_val: *mut T,
    csc_col_ptr: *mut rocsparse_int,
    csc_row_ind: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every call below.
    let h = unsafe { Handle::get(handle) }?;
    if !unsafe { dense2csx_check(h, m, n, descr, a, ld, csc_col_ptr, false) }? {
        return Ok(());
    }
    ptr!(nnz_per_columns, csc_col_ptr);
    let d = unsafe { MatDescr::get(descr) }?;
    let none = std::ptr::null_mut();
    unsafe { dense2csx(h, m, n, d, a, ld, nnz_per_columns, csc_val, csc_col_ptr, csc_row_ind, none, false) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn dense2coo<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    descr: rocsparse_mat_descr,
    a: *const T,
    ld: rocsparse_int,
    nnz_per_rows: *const rocsparse_int,
    coo_val: *mut T,
    coo_row_ind: *mut rocsparse_int,
    coo_col_ind: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every call below.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n);
    let d = unsafe { sorted(descr) }?;
    ensure!(ld >= m, INVALID_SIZE);
    if m == 0 || n == 0 {
        return Ok(());
    }
    ptr!(a);
    arr!(m, nnz_per_rows);
    ptr!(coo_val, coo_row_ind, coo_col_ind);
    let ptr = DevMem::new(h.stream, 4 * (m as usize + 1))?;
    unsafe { dense2csx(h, m, n, d, a, ld, nnz_per_rows, coo_val, ptr.as_ptr(), coo_col_ind, coo_row_ind, true) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn nnz<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    m: rocsparse_int,
    n: rocsparse_int,
    descr: rocsparse_mat_descr,
    a: *const T,
    ld: rocsparse_int,
    nnz_per_row_columns: *mut rocsparse_int,
    nnz_total: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(m, n);
    ensure!(ld >= m, INVALID_SIZE);
    if m == 0 || n == 0 {
        if !nnz_total.is_null() {
            put_int(h, nnz_total, 0)?;
        }
        return Ok(());
    }
    // SAFETY: the API's contract.
    let d = unsafe { general(descr) }?;
    ptr!(a, nnz_per_row_columns, nnz_total);
    let dc = cu_descr(d)?;
    let nvh = h.nv()?;
    nvt!(
        T,
        [cusparseSnnz, cusparseDnnz, cusparseCnnz, cusparseZnnz](
            nvh,
            nv::dir(dir)?,
            m,
            n,
            dc.0,
            a.cast(),
            ld,
            nnz_per_row_columns,
            nnz_total
        )
    )
}

/// The parts of a sort's buffer: cuSPARSE's sort buffer of `bytes`, then an identity permutation of `nnz` entries
/// for a sort given no permutation (made when `run` gives the handle).
fn sort_parts(
    run: Option<&Handle>,
    temp: *mut c_void,
    bytes: usize,
    perm: *mut i32,
    nnz: i32,
) -> Result<(*mut c_void, *mut i32)> {
    let mut ws = if run.is_some() { Ws::new(temp) } else { Ws::sizing() };
    let buf = ws.take::<u8>(bytes).cast::<c_void>();
    let own = ws.take::<i32>(nnz as usize);
    if perm.is_null() {
        if let Some(h) = run {
            nv!(cusparseCreateIdentityPermutation(h.nv()?, nnz, own))?;
        }
        return Ok((buf, own));
    }
    Ok((buf, perm))
}

/// A sort's buffer size: cuSPARSE's (`bytes`) and an identity permutation.
fn sort_bytes(bytes: usize, nnz: i32) -> usize {
    let mut ws = Ws::sizing();
    ws.take::<u8>(bytes);
    ws.take::<i32>(nnz as usize);
    ws.size()
}

unsafe fn coosort_buffer_size(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    coo_row_ind: *const rocsparse_int,
    coo_col_ind: *const rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    arr!(nnz, coo_row_ind, coo_col_ind);
    let mut bytes = 0;
    if m > 0 && n > 0 && nnz > 0 {
        nv!(cusparseXcoosort_bufferSizeExt(h.nv()?, m, n, nnz, coo_row_ind, coo_col_ind, &mut bytes))?;
        bytes = sort_bytes(bytes, nnz);
    }
    // SAFETY: the API's contract.
    unsafe { put(buffer_size, bytes) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn coosort(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    coo_row_ind: *mut rocsparse_int,
    coo_col_ind: *mut rocsparse_int,
    perm: *mut rocsparse_int,
    temp_buffer: *mut c_void,
    by_row: bool,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    arr!(nnz, coo_row_ind, coo_col_ind);
    if m == 0 || n == 0 || nnz == 0 {
        return Ok(());
    }
    ptr!(temp_buffer);
    let nvh = h.nv()?;
    let mut bytes = 0;
    nv!(cusparseXcoosort_bufferSizeExt(nvh, m, n, nnz, coo_row_ind, coo_col_ind, &mut bytes))?;
    let (buf, p) = sort_parts(Some(h), temp_buffer, bytes, perm, nnz)?;
    if by_row {
        nv!(cusparseXcoosortByRow(nvh, m, n, nnz, coo_row_ind, coo_col_ind, p, buf))
    } else {
        nv!(cusparseXcoosortByColumn(nvh, m, n, nnz, coo_row_ind, coo_col_ind, p, buf))
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn coosort_by_row(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    coo_row_ind: *mut rocsparse_int,
    coo_col_ind: *mut rocsparse_int,
    perm: *mut rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { coosort(handle, m, n, nnz, coo_row_ind, coo_col_ind, perm, temp_buffer, true) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn coosort_by_column(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    coo_row_ind: *mut rocsparse_int,
    coo_col_ind: *mut rocsparse_int,
    perm: *mut rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { coosort(handle, m, n, nnz, coo_row_ind, coo_col_ind, perm, temp_buffer, false) }
}

unsafe fn csrsort_buffer_size(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    arr!(m, csr_row_ptr);
    arr!(nnz, csr_col_ind);
    let mut bytes = 0;
    if m > 0 && n > 0 && nnz > 0 {
        // SAFETY: the API's contract.
        let h = unsafe { Handle::get(handle) }?;
        nv!(cusparseXcsrsort_bufferSizeExt(h.nv()?, m, n, nnz, csr_row_ptr, csr_col_ind, &mut bytes))?;
        bytes = sort_bytes(bytes, nnz);
    }
    // SAFETY: the API's contract.
    unsafe { put(buffer_size, bytes) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csrsort(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *mut rocsparse_int,
    perm: *mut rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    arr!(m, csr_row_ptr);
    arr!(nnz, csr_col_ind);
    if m == 0 || n == 0 || nnz == 0 {
        return Ok(());
    }
    ptr!(temp_buffer);
    let nvh = h.nv()?;
    let mut bytes = 0;
    nv!(cusparseXcsrsort_bufferSizeExt(nvh, m, n, nnz, csr_row_ptr, csr_col_ind, &mut bytes))?;
    let (buf, p) = sort_parts(Some(h), temp_buffer, bytes, perm, nnz)?;
    let dc = cu_descr(d)?;
    nv!(cusparseXcsrsort(nvh, m, n, nnz, dc.0, csr_row_ptr, csr_col_ind, p, buf))
}

unsafe fn cscsort_buffer_size(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    csc_col_ptr: *const rocsparse_int,
    csc_row_ind: *const rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    arr!(n, csc_col_ptr);
    arr!(nnz, csc_row_ind);
    let mut bytes = 0;
    if m > 0 && n > 0 && nnz > 0 {
        // SAFETY: the API's contract.
        let h = unsafe { Handle::get(handle) }?;
        nv!(cusparseXcscsort_bufferSizeExt(h.nv()?, m, n, nnz, csc_col_ptr, csc_row_ind, &mut bytes))?;
        bytes = sort_bytes(bytes, nnz);
    }
    // SAFETY: the API's contract.
    unsafe { put(buffer_size, bytes) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn cscsort(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    csc_col_ptr: *const rocsparse_int,
    csc_row_ind: *mut rocsparse_int,
    perm: *mut rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    arr!(n, csc_col_ptr);
    arr!(nnz, csc_row_ind);
    if m == 0 || n == 0 || nnz == 0 {
        return Ok(());
    }
    ptr!(temp_buffer);
    let nvh = h.nv()?;
    let mut bytes = 0;
    nv!(cusparseXcscsort_bufferSizeExt(nvh, m, n, nnz, csc_col_ptr, csc_row_ind, &mut bytes))?;
    let (buf, p) = sort_parts(Some(h), temp_buffer, bytes, perm, nnz)?;
    let dc = cu_descr(d)?;
    nv!(cusparseXcscsort(nvh, m, n, nnz, dc.0, csc_col_ptr, csc_row_ind, p, buf))
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr2csc_buffer_size(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    copy_values: rocsparse_action,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    arr!(m, csr_row_ptr);
    arr!(nnz, csr_col_ind);
    ensure!(copy_values <= rocsparse_action_::rocsparse_action_numeric, INVALID_VALUE);
    let bytes = if m == 0 || n == 0 || nnz == 0 {
        0
    } else {
        // SAFETY: the API's contract.
        let h = unsafe { Handle::get(handle) }?;
        // cuSPARSE's buffer for the largest value type, as the size takes none.
        let c64 = nv::cudaDataType_t::CUDA_C_64F;
        csr2csc_nv_bytes(h, m, n, nnz, csr_row_ptr, csr_col_ind, c64)?.max(256)
    };
    // SAFETY: the API's contract.
    unsafe { put(buffer_size, bytes) }
}

/// cuSPARSE's buffer size of a CSR to CSC of `nnz` values of CUDA type `cuda` (the arrays only give addresses).
fn csr2csc_nv_bytes(
    h: &Handle,
    m: i32,
    n: i32,
    nnz: i32,
    ptr: *const i32,
    ind: *const i32,
    cuda: u32,
) -> Result<usize> {
    let alg = nv::cusparseCsr2CscAlg_t::CUSPARSE_CSR2CSC_ALG1;
    let numeric = rocsparse_action_::rocsparse_action_numeric;
    let (v, w) = (ind.cast::<c_void>(), ind.cast_mut().cast::<c_void>());
    let (p, i) = (ptr.cast_mut(), ind.cast_mut());
    let mut bytes = 0;
    nv!(cusparseCsr2cscEx2_bufferSize(h.nv()?, m, n, nnz, v, ptr, ind, w, p, i, cuda, numeric, 0, alg, &mut bytes))?;
    Ok(bytes)
}

/// cuSPARSE's CSR to CSC (or BSR to BSC on the block structure) of `nnz` values of CUDA type `cuda`, in the
/// buffer `temp` (of `csr2csc_nv_bytes`).
#[allow(clippy::too_many_arguments)]
fn csr2csc_nv(
    h: &Handle,
    m: i32,
    n: i32,
    nnz: i32,
    val: *const c_void,
    ptr: *const i32,
    ind: *const i32,
    out_val: *mut c_void,
    out_ind: *mut i32,
    out_ptr: *mut i32,
    cuda: u32,
    action: u32,
    base: u32,
    temp: *mut c_void,
) -> Result {
    let nvh = h.nv()?;
    let alg = nv::cusparseCsr2CscAlg_t::CUSPARSE_CSR2CSC_ALG1;
    nv!(cusparseCsr2cscEx2(nvh, m, n, nnz, val, ptr, ind, out_val, out_ptr, out_ind, cuda, action, base, alg, temp))
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr2csc<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    csc_val: *mut T,
    csc_row_ind: *mut rocsparse_int,
    csc_col_ptr: *mut rocsparse_int,
    copy_values: rocsparse_action,
    base: rocsparse_index_base,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n, nnz);
    arr!(m, csr_row_ptr);
    arr!(nnz, csr_col_ind, csc_row_ind);
    arr!(n, csc_col_ptr);
    ensure!(copy_values <= rocsparse_action_::rocsparse_action_numeric, INVALID_VALUE);
    ensure!(base <= 1, INVALID_VALUE);
    let numeric = copy_values == rocsparse_action_::rocsparse_action_numeric;
    if numeric {
        arr!(nnz, csr_val, csc_val);
    }
    if m == 0 || n == 0 || nnz == 0 {
        if nnz == 0 && !csc_col_ptr.is_null() {
            fill(h, csc_col_ptr, n as i64 + 1, base as i32)?;
        }
        return Ok(());
    }
    ptr!(temp_buffer);
    csr2csc_nv(
        h,
        m,
        n,
        nnz,
        csr_val.cast(),
        csr_row_ptr,
        csr_col_ind,
        csc_val.cast(),
        csc_row_ind,
        csc_col_ptr,
        T::CUDA,
        copy_values,
        base,
        temp_buffer,
    )
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr2bsr_nnz(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    m: rocsparse_int,
    n: rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    bsr_descr: rocsparse_mat_descr,
    bsr_row_ptr: *mut rocsparse_int,
    bsr_nnz: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(m, n, block_dim);
    ensure!(block_dim != 0, INVALID_SIZE);
    let mb = (m + block_dim - 1) / block_dim;
    if m == 0 || n == 0 {
        if !bsr_nnz.is_null() {
            put_int(h, bsr_nnz, 0)?;
        }
        if !bsr_row_ptr.is_null() {
            let base = unsafe { MatDescr::get(bsr_descr) }.map_or(0, |d| d.base as i32);
            fill(h, bsr_row_ptr, mb as i64 + 1, base)?;
        }
        return Ok(());
    }
    let cd = unsafe { sorted(csr_descr) }?;
    let bd = unsafe { sorted(bsr_descr) }?;
    arr!(m, csr_row_ptr);
    arr!(mb, bsr_row_ptr);
    ptr!(bsr_nnz);
    if csr_col_ind.is_null() {
        let nnz = at(h, csr_row_ptr, m as i64)? - at(h, csr_row_ptr, 0)?;
        arr!(nnz, csr_col_ind);
    }
    let (cdc, bdc) = (cu_descr(cd)?, cu_descr(bd)?);
    nv!(cusparseXcsr2bsrNnz(
        h.nv()?,
        nv::dir(dir)?,
        m,
        n,
        cdc.0,
        csr_row_ptr,
        csr_col_ind,
        block_dim,
        bdc.0,
        bsr_row_ptr,
        bsr_nnz
    ))
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr2bsr<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    m: rocsparse_int,
    n: rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    bsr_descr: rocsparse_mat_descr,
    bsr_val: *mut T,
    bsr_row_ptr: *mut rocsparse_int,
    bsr_col_ind: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(m, n, block_dim);
    ensure!(block_dim != 0, INVALID_SIZE);
    let cd = unsafe { sorted(csr_descr) }?;
    let bd = unsafe { sorted(bsr_descr) }?;
    let mb = (m + block_dim - 1) / block_dim;
    if m == 0 || n == 0 {
        if !bsr_row_ptr.is_null() {
            fill(h, bsr_row_ptr, mb as i64 + 1, bd.base as i32)?;
        }
        return Ok(());
    }
    arr!(m, csr_row_ptr);
    arr!(mb, bsr_row_ptr);
    // rocsparse_csr2bsr.cpp:405-417 of ROCm 7.2.4.
    ptr!(bsr_val, bsr_col_ind);
    if any_null(&[csr_val.cast(), csr_col_ind.cast()]) {
        let nnz = at(h, csr_row_ptr, m as i64)? - at(h, csr_row_ptr, 0)?;
        arr!(nnz, csr_val, csr_col_ind);
    }
    let (cdc, bdc) = (cu_descr(cd)?, cu_descr(bd)?);
    let nvh = h.nv()?;
    nvt!(
        T,
        [cusparseScsr2bsr, cusparseDcsr2bsr, cusparseCcsr2bsr, cusparseZcsr2bsr](
            nvh,
            nv::dir(dir)?,
            m,
            n,
            cdc.0,
            csr_val.cast(),
            csr_row_ptr,
            csr_col_ind,
            block_dim,
            bdc.0,
            bsr_val.cast(),
            bsr_row_ptr,
            bsr_col_ind
        )
    )
}

/// The block dimensions of a general BSR conversion: `INVALID_SIZE` when negative or zero.
fn block_dims(dims: &[i32]) -> Result {
    for &d in dims {
        ensure!(d > 0, INVALID_SIZE);
    }
    Ok(())
}

/// cuSPARSE's buffer for csr2gebsr, at least one byte.
#[allow(clippy::too_many_arguments)]
fn csr2gebsr_bytes<T: Scalar>(
    h: &Handle,
    dir: u32,
    m: i32,
    n: i32,
    cd: &MatDescr,
    csr_val: *const T,
    csr_row_ptr: *const i32,
    csr_col_ind: *const i32,
    rbd: i32,
    cbd: i32,
) -> Result<usize> {
    let cdc = cu_descr(cd)?;
    let nvh = h.nv()?;
    let mut bytes: i32 = 0;
    nvt!(
        T,
        [
            cusparseScsr2gebsr_bufferSize,
            cusparseDcsr2gebsr_bufferSize,
            cusparseCcsr2gebsr_bufferSize,
            cusparseZcsr2gebsr_bufferSize
        ](nvh, nv::dir(dir)?, m, n, cdc.0, csr_val.cast(), csr_row_ptr, csr_col_ind, rbd, cbd, &mut bytes)
    )?;
    Ok((bytes as usize).max(4))
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr2gebsr_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    m: rocsparse_int,
    n: rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    row_block_dim: rocsparse_int,
    col_block_dim: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(m, n);
    let cd = unsafe { sorted(csr_descr) }?;
    block_dims(&[row_block_dim, col_block_dim])?;
    ptr!(buffer_size);
    if m == 0 || n == 0 {
        return unsafe { put(buffer_size, 0) };
    }
    arr!(m, csr_row_ptr);
    let nnz = at(h, csr_row_ptr, m as i64)? - at(h, csr_row_ptr, 0)?;
    arr!(nnz, csr_val, csr_col_ind);
    let bytes = csr2gebsr_bytes(h, dir, m, n, cd, csr_val, csr_row_ptr, csr_col_ind, row_block_dim, col_block_dim)?;
    unsafe { put(buffer_size, bytes) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr2gebsr_nnz(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    m: rocsparse_int,
    n: rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    bsr_descr: rocsparse_mat_descr,
    bsr_row_ptr: *mut rocsparse_int,
    row_block_dim: rocsparse_int,
    col_block_dim: rocsparse_int,
    bsr_nnz: *mut rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(m, n);
    let cd = unsafe { sorted(csr_descr) }?;
    let bd = unsafe { sorted(bsr_descr) }?;
    block_dims(&[row_block_dim, col_block_dim])?;
    let mb = (m + row_block_dim - 1) / row_block_dim;
    if m == 0 || n == 0 {
        if !bsr_nnz.is_null() {
            put_int(h, bsr_nnz, 0)?;
        }
        if !bsr_row_ptr.is_null() {
            fill(h, bsr_row_ptr, mb as i64 + 1, bd.base as i32)?;
        }
        return Ok(());
    }
    arr!(m, csr_row_ptr);
    arr!(mb, bsr_row_ptr);
    ptr!(bsr_nnz, temp_buffer);
    let nnz = at(h, csr_row_ptr, m as i64)? - at(h, csr_row_ptr, 0)?;
    arr!(nnz, csr_col_ind);
    let (cdc, bdc) = (cu_descr(cd)?, cu_descr(bd)?);
    nv!(cusparseXcsr2gebsrNnz(
        h.nv()?,
        nv::dir(dir)?,
        m,
        n,
        cdc.0,
        csr_row_ptr,
        csr_col_ind,
        bdc.0,
        bsr_row_ptr,
        row_block_dim,
        col_block_dim,
        bsr_nnz,
        temp_buffer
    ))
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr2gebsr<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    m: rocsparse_int,
    n: rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    bsr_descr: rocsparse_mat_descr,
    bsr_val: *mut T,
    bsr_row_ptr: *mut rocsparse_int,
    bsr_col_ind: *mut rocsparse_int,
    row_block_dim: rocsparse_int,
    col_block_dim: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(m, n);
    let cd = unsafe { sorted(csr_descr) }?;
    let bd = unsafe { sorted(bsr_descr) }?;
    block_dims(&[row_block_dim, col_block_dim])?;
    if m == 0 || n == 0 {
        return Ok(());
    }
    let mb = (m + row_block_dim - 1) / row_block_dim;
    arr!(m, csr_row_ptr);
    arr!(mb, bsr_row_ptr);
    ptr!(temp_buffer);
    // rocsparse_csr2gebsr.cpp:280-336 of ROCm 7.2.4: the CSR arrays checked as they are null, the blocks always.
    if any_null(&[csr_val.cast(), csr_col_ind.cast()]) {
        let nnz = at(h, csr_row_ptr, m as i64)? - at(h, csr_row_ptr, 0)?;
        arr!(nnz, csr_val, csr_col_ind);
    }
    let nnzb = at(h, bsr_row_ptr, mb as i64)? - at(h, bsr_row_ptr, 0)?;
    arr!(nnzb, bsr_val, bsr_col_ind);
    let (cdc, bdc) = (cu_descr(cd)?, cu_descr(bd)?);
    let nvh = h.nv()?;
    nvt!(
        T,
        [cusparseScsr2gebsr, cusparseDcsr2gebsr, cusparseCcsr2gebsr, cusparseZcsr2gebsr](
            nvh,
            nv::dir(dir)?,
            m,
            n,
            cdc.0,
            csr_val.cast(),
            csr_row_ptr,
            csr_col_ind,
            bdc.0,
            bsr_val.cast(),
            bsr_row_ptr,
            bsr_col_ind,
            row_block_dim,
            col_block_dim,
            temp_buffer
        )
    )
}

#[allow(clippy::too_many_arguments)]
unsafe fn gebsr2gebsc_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    row_block_dim: rocsparse_int,
    col_block_dim: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    size!(mb, nb, nnzb);
    arr!(mb, bsr_row_ptr);
    arr!(nnzb, bsr_col_ind, bsr_val);
    block_dims(&[row_block_dim, col_block_dim])?;
    let bytes = if mb == 0 || nb == 0 || nnzb == 0 {
        0
    } else {
        // SAFETY: the API's contract.
        let h = unsafe { Handle::get(handle) }?;
        let mut ws = Ws::sizing();
        bsc_parts(h, &mut ws, mb, nb, nnzb, bsr_row_ptr, bsr_col_ind)?;
        ws.size()
    };
    // SAFETY: the API's contract.
    unsafe { put(buffer_size, bytes) }
}

/// The parts of gebsr2gebsc's buffer: the block positions, where they move, and cuSPARSE's buffer.
fn bsc_parts(
    h: &Handle,
    ws: &mut Ws,
    mb: i32,
    nb: i32,
    nnzb: i32,
    ptr: *const i32,
    ind: *const i32,
) -> Result<(*mut i32, *mut i32, *mut c_void)> {
    let (ids, map) = (ws.take::<i32>(nnzb as usize), ws.take::<i32>(nnzb as usize));
    let r32 = nv::cudaDataType_t::CUDA_R_32F;
    let buf = ws.take::<u8>(csr2csc_nv_bytes(h, mb, nb, nnzb, ptr, ind, r32)?).cast();
    Ok((ids, map, buf))
}

/// BSR to BSC: the block structure transposed by cuSPARSE with each block's position as its value, then the blocks
/// moved, each kept as it is (rocSPARSE's gebsr2gebsc permutes whole blocks).
#[allow(clippy::too_many_arguments)]
unsafe fn gebsr2gebsc<T: Scalar>(
    handle: rocsparse_handle,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    bsr_val: *const T,
    bsr_row_ptr: *const rocsparse_int,
    bsr_col_ind: *const rocsparse_int,
    row_block_dim: rocsparse_int,
    col_block_dim: rocsparse_int,
    bsc_val: *mut T,
    bsc_row_ind: *mut rocsparse_int,
    bsc_col_ptr: *mut rocsparse_int,
    copy_values: rocsparse_action,
    base: rocsparse_index_base,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(mb, nb, nnzb);
    arr!(mb, bsr_row_ptr);
    arr!(nnzb, bsr_col_ind, bsc_row_ind);
    arr!(nb, bsc_col_ptr);
    block_dims(&[row_block_dim, col_block_dim])?;
    ensure!(copy_values <= rocsparse_action_::rocsparse_action_numeric, INVALID_VALUE);
    ensure!(base <= 1, INVALID_VALUE);
    let numeric = copy_values == rocsparse_action_::rocsparse_action_numeric;
    if numeric {
        arr!(nnzb, bsr_val, bsc_val);
    }
    if mb == 0 || nb == 0 || nnzb == 0 {
        if nnzb == 0 && !bsc_col_ptr.is_null() {
            fill(h, bsc_col_ptr, nb as i64 + 1, base as i32)?;
        }
        return Ok(());
    }
    ptr!(temp_buffer);
    if !numeric {
        let none = std::ptr::null_mut();
        let symbolic = rocsparse_action_::rocsparse_action_symbolic;
        let (ptr, ind) = (bsr_row_ptr, bsr_col_ind);
        let (_, _, buf) = bsc_parts(h, &mut Ws::new(temp_buffer), mb, nb, nnzb, ptr, ind)?;
        return csr2csc_nv(h, mb, nb, nnzb, none, ptr, ind, none, bsc_row_ind, bsc_col_ptr, 0, symbolic, base, buf);
    }
    // Block positions 0.. as 32-bit values, moved bit for bit as floats.
    let (ids, map, buf) = bsc_parts(h, &mut Ws::new(temp_buffer), mb, nb, nnzb, bsr_row_ptr, bsr_col_ind)?;
    nv!(cusparseCreateIdentityPermutation(h.nv()?, nnzb, ids))?;
    let numeric_action = rocsparse_action_::rocsparse_action_numeric;
    csr2csc_nv(
        h,
        mb,
        nb,
        nnzb,
        ids.cast(),
        bsr_row_ptr,
        bsr_col_ind,
        map.cast(),
        bsc_row_ind,
        bsc_col_ptr,
        0,
        numeric_action,
        base,
        buf,
    )?;
    let (n, block) = (nnzb as i64, row_block_dim as i64 * col_block_dim as i64);
    let name = format!("permute_blocks_{}", T::T);
    // SAFETY: `map` holds `nnzb` block positions of `bsr_val`, and `bsc_val` as many blocks.
    unsafe { h.launch(&kernels::conversion, &name, (n * block) as u64, &args![n, block, map, bsr_val, bsc_val]) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn gebsr2gebsr_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    bsr_val_a: *const T,
    bsr_row_ptr_a: *const rocsparse_int,
    bsr_col_ind_a: *const rocsparse_int,
    row_block_dim_a: rocsparse_int,
    col_block_dim_a: rocsparse_int,
    row_block_dim_c: rocsparse_int,
    col_block_dim_c: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(mb, nb, nnzb);
    block_dims(&[row_block_dim_a, col_block_dim_a, row_block_dim_c, col_block_dim_c])?;
    let da = unsafe { general(descr_a) }?;
    arr!(nnzb, bsr_val_a, bsr_col_ind_a);
    arr!(mb, bsr_row_ptr_a);
    ptr!(buffer_size);
    if mb == 0 || nb == 0 {
        return unsafe { put(buffer_size, 0) };
    }
    let dac = cu_descr(da)?;
    let nvh = h.nv()?;
    let mut bytes: i32 = 0;
    nvt!(
        T,
        [
            cusparseSgebsr2gebsr_bufferSize,
            cusparseDgebsr2gebsr_bufferSize,
            cusparseCgebsr2gebsr_bufferSize,
            cusparseZgebsr2gebsr_bufferSize
        ](
            nvh,
            nv::dir(dir)?,
            mb,
            nb,
            nnzb,
            dac.0,
            bsr_val_a.cast(),
            bsr_row_ptr_a,
            bsr_col_ind_a,
            row_block_dim_a,
            col_block_dim_a,
            row_block_dim_c,
            col_block_dim_c,
            &mut bytes
        )
    )?;
    unsafe { put(buffer_size, (bytes as usize).max(4)) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn gebsr2gebsr_nnz(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    bsr_row_ptr_a: *const rocsparse_int,
    bsr_col_ind_a: *const rocsparse_int,
    row_block_dim_a: rocsparse_int,
    col_block_dim_a: rocsparse_int,
    descr_c: rocsparse_mat_descr,
    bsr_row_ptr_c: *mut rocsparse_int,
    row_block_dim_c: rocsparse_int,
    col_block_dim_c: rocsparse_int,
    nnz_total: *mut rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(mb, nb, nnzb);
    block_dims(&[row_block_dim_a, col_block_dim_a, row_block_dim_c, col_block_dim_c])?;
    let da = unsafe { general(descr_a) }?;
    let dc = unsafe { general(descr_c) }?;
    let mb_c = (mb as u64 * row_block_dim_a as u64).div_ceil(row_block_dim_c as u64) as i32;
    if mb == 0 || nb == 0 {
        if !nnz_total.is_null() {
            put_int(h, nnz_total, 0)?;
        }
        if !bsr_row_ptr_c.is_null() {
            fill(h, bsr_row_ptr_c, mb_c as i64 + 1, dc.base as i32)?;
        }
        return Ok(());
    }
    arr!(mb, bsr_row_ptr_a);
    arr!(nnzb, bsr_col_ind_a);
    arr!(mb_c, bsr_row_ptr_c);
    ptr!(nnz_total, temp_buffer);
    let (dac, dcc) = (cu_descr(da)?, cu_descr(dc)?);
    nv!(cusparseXgebsr2gebsrNnz(
        h.nv()?,
        nv::dir(dir)?,
        mb,
        nb,
        nnzb,
        dac.0,
        bsr_row_ptr_a,
        bsr_col_ind_a,
        row_block_dim_a,
        col_block_dim_a,
        dcc.0,
        bsr_row_ptr_c,
        row_block_dim_c,
        col_block_dim_c,
        nnz_total,
        temp_buffer
    ))
}

#[allow(clippy::too_many_arguments)]
unsafe fn gebsr2gebsr<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    descr_a: rocsparse_mat_descr,
    bsr_val_a: *const T,
    bsr_row_ptr_a: *const rocsparse_int,
    bsr_col_ind_a: *const rocsparse_int,
    row_block_dim_a: rocsparse_int,
    col_block_dim_a: rocsparse_int,
    descr_c: rocsparse_mat_descr,
    bsr_val_c: *mut T,
    bsr_row_ptr_c: *mut rocsparse_int,
    bsr_col_ind_c: *mut rocsparse_int,
    row_block_dim_c: rocsparse_int,
    col_block_dim_c: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    size!(mb, nb, nnzb);
    block_dims(&[row_block_dim_a, col_block_dim_a, row_block_dim_c, col_block_dim_c])?;
    let da = unsafe { general(descr_a) }?;
    let dc = unsafe { general(descr_c) }?;
    if mb == 0 || nb == 0 {
        return Ok(());
    }
    let mb_c = (mb as u64 * row_block_dim_a as u64).div_ceil(row_block_dim_c as u64) as i32;
    arr!(mb, bsr_row_ptr_a);
    arr!(nnzb, bsr_val_a, bsr_col_ind_a);
    arr!(mb_c, bsr_row_ptr_c);
    ptr!(temp_buffer);
    let nnzb_c = at(h, bsr_row_ptr_c, mb_c as i64)? - at(h, bsr_row_ptr_c, 0)?;
    arr!(nnzb_c, bsr_val_c, bsr_col_ind_c);
    let (dac, dcc) = (cu_descr(da)?, cu_descr(dc)?);
    let nvh = h.nv()?;
    nvt!(
        T,
        [cusparseSgebsr2gebsr, cusparseDgebsr2gebsr, cusparseCgebsr2gebsr, cusparseZgebsr2gebsr](
            nvh,
            nv::dir(dir)?,
            mb,
            nb,
            nnzb,
            dac.0,
            bsr_val_a.cast(),
            bsr_row_ptr_a,
            bsr_col_ind_a,
            row_block_dim_a,
            col_block_dim_a,
            dcc.0,
            bsr_val_c.cast(),
            bsr_row_ptr_c,
            bsr_col_ind_c,
            row_block_dim_c,
            col_block_dim_c,
            temp_buffer
        )
    )
}

unsafe fn csr2ell_width(
    handle: rocsparse_handle,
    m: rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_row_ptr: *const rocsparse_int,
    ell_descr: rocsparse_mat_descr,
    ell_width: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    size!(m);
    unsafe { general(csr_descr) }?;
    unsafe { general(ell_descr) }?;
    if m == 0 {
        if !ell_width.is_null() {
            put_int(h, ell_width, 0)?;
        }
        return Ok(());
    }
    arr!(m, csr_row_ptr);
    ptr!(ell_width);
    let m = m as i64;
    h.result(ell_width, |w| {
        memset(h.stream, w.cast(), 0, 4)?;
        // SAFETY: `csr_row_ptr` holds `m + 1` offsets, `w` one integer.
        unsafe { h.launch(&kernels::conversion, "csr_max_row", m as u64, &args![m, csr_row_ptr, w]) }
    })
}

#[allow(clippy::too_many_arguments)]
unsafe fn csr2ell<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_val: *const T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *const rocsparse_int,
    ell_descr: rocsparse_mat_descr,
    ell_width: rocsparse_int,
    ell_val: *mut T,
    ell_col_ind: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    size!(m);
    let cd = unsafe { general(csr_descr) }?;
    let ed = unsafe { general(ell_descr) }?;
    size!(ell_width);
    if m == 0 || ell_width == 0 {
        return Ok(());
    }
    // rocsparse_csr2ell.cpp:109-113 of ROCm 7.2.4: every array checked against the ELL width.
    arr!(m, csr_row_ptr);
    ptr!(csr_val, csr_col_ind, ell_val, ell_col_ind);
    let (m, width, cb, eb) = (m as i64, ell_width as i64, cd.base as i32, ed.base as i32);
    let name = format!("csr2ell_{}", T::T);
    // SAFETY: the ELL arrays hold `m * ell_width` entries, the API's contract.
    unsafe {
        h.launch(
            &kernels::conversion,
            &name,
            m as u64,
            &args![m, csr_val, csr_row_ptr, csr_col_ind, cb, width, ell_val, ell_col_ind, eb],
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn ell2csr_nnz(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    ell_descr: rocsparse_mat_descr,
    ell_width: rocsparse_int,
    ell_col_ind: *const rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_row_ptr: *mut rocsparse_int,
    csr_nnz: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n);
    let ed = unsafe { general(ell_descr) }?;
    size!(ell_width);
    let cd = unsafe { general(csr_descr) }?;
    arr!(ell_width as i64 * m as i64, ell_col_ind);
    arr!(m, csr_row_ptr);
    if m == 0 || n == 0 || ell_width == 0 {
        if !csr_nnz.is_null() {
            put_int(h, csr_nnz, 0)?;
        }
        if !csr_row_ptr.is_null() {
            fill(h, csr_row_ptr, m as i64 + 1, cd.base as i32)?;
        }
        return Ok(());
    }
    ptr!(csr_nnz);
    let (m, n, width, eb, cb) = (m as i64, n as i64, ell_width as i64, ed.base as i32, cd.base as i32);
    // SAFETY: `ell_col_ind` holds `m * ell_width` entries, `csr_row_ptr` `m + 1`, the API's contract.
    unsafe {
        h.launch(
            &kernels::conversion,
            "ell_row_counts",
            m as u64,
            &args![m, n, width, ell_col_ind, eb, csr_row_ptr, cb],
        )
    }?;
    scan(h, csr_row_ptr, m)?;
    let total = at(h, csr_row_ptr, m)? - cb;
    put_int(h, csr_nnz, total)
}

#[allow(clippy::too_many_arguments)]
unsafe fn ell2csr<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    ell_descr: rocsparse_mat_descr,
    ell_width: rocsparse_int,
    ell_val: *const T,
    ell_col_ind: *const rocsparse_int,
    csr_descr: rocsparse_mat_descr,
    csr_val: *mut T,
    csr_row_ptr: *const rocsparse_int,
    csr_col_ind: *mut rocsparse_int,
) -> Result {
    // SAFETY: the API's contract, as for every pointer below.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n);
    let ed = unsafe { general(ell_descr) }?;
    size!(ell_width);
    let cd = unsafe { general(csr_descr) }?;
    arr!(ell_width as i64 * m as i64, ell_val, ell_col_ind);
    arr!(m, csr_row_ptr);
    if m == 0 || n == 0 || ell_width == 0 {
        return Ok(());
    }
    // rocsparse_ell2csr.cpp:109-117 of ROCm 7.2.4: the CSR arrays are checked without their length.
    ptr!(csr_val, csr_col_ind);
    let (m, n, width, eb, cb) = (m as i64, n as i64, ell_width as i64, ed.base as i32, cd.base as i32);
    let name = format!("ell2csr_{}", T::T);
    // SAFETY: the arrays hold the matrices, the API's contract.
    unsafe {
        h.launch(
            &kernels::conversion,
            &name,
            m as u64,
            &args![m, n, width, ell_val, ell_col_ind, eb, csr_row_ptr, csr_val, csr_col_ind, cb],
        )
    }
}

unsafe fn create_identity_permutation(handle: rocsparse_handle, n: rocsparse_int, p: *mut rocsparse_int) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(n);
    arr!(n, p);
    if n == 0 {
        return Ok(());
    }
    let n = n as i64;
    // SAFETY: `p` holds `n` integers, the API's contract.
    unsafe { h.launch(&kernels::conversion, "identity_i32", n as u64, &args![n, p]) }
}

unsafe fn set_identity_permutation(
    handle: rocsparse_handle,
    n: i64,
    p: *mut c_void,
    indextype: rocsparse_indextype,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(n);
    arr!(n, p);
    let name = match indextype {
        rocsparse_indextype_::rocsparse_indextype_i32 => "identity_i32",
        rocsparse_indextype_::rocsparse_indextype_i64 => "identity_i64",
        rocsparse_indextype_::rocsparse_indextype_u16 => return Err(NOT_IMPLEMENTED),
        _ => return Err(INVALID_VALUE),
    };
    if n == 0 {
        return Ok(());
    }
    // SAFETY: `p` holds `n` indices of the type, the API's contract.
    unsafe { h.launch(&kernels::conversion, name, n as u64, &args![n, p]) }
}

unsafe fn inverse_permutation(
    handle: rocsparse_handle,
    n: rocsparse_int,
    p: *const rocsparse_int,
    q: *mut rocsparse_int,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(n);
    arr!(n, p, q);
    ensure!(base <= 1, INVALID_VALUE);
    if n == 0 {
        return Ok(());
    }
    let (n, base) = (n as i64, base as i32);
    // SAFETY: `p` is a permutation of `n` entries and `q` holds `n`, the API's contract.
    unsafe { h.launch(&kernels::conversion, "inverse_permutation", n as u64, &args![n, p, q, base]) }
}
