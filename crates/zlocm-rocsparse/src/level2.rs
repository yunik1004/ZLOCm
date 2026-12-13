//! Sparse level 2 products: a sparse matrix (CSR, COO, ELL, BSR, general BSR) or a dense one with a sparse vector,
//! times a dense vector. General CSR products after an analysis and BSR products forward to cuSPARSE;
//! CSR products without an analysis, symmetric CSR, COO, ELL, general BSR products and `gemvi` run `cu/level2.cu`.

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::l23::*;
use crate::nv;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csrmv_analysis => [rocsparse_scsrmv_analysis, rocsparse_dcsrmv_analysis, rocsparse_ccsrmv_analysis,
        rocsparse_zcsrmv_analysis],
    csrmv_clear => [rocsparse_csrmv_clear],
    csrmv => [rocsparse_scsrmv, rocsparse_dcsrmv, rocsparse_ccsrmv, rocsparse_zcsrmv],
    coomv => [rocsparse_scoomv, rocsparse_dcoomv, rocsparse_ccoomv, rocsparse_zcoomv],
    ellmv => [rocsparse_sellmv, rocsparse_dellmv, rocsparse_cellmv, rocsparse_zellmv],
    bsrmv_analysis => [rocsparse_sbsrmv_analysis, rocsparse_dbsrmv_analysis, rocsparse_cbsrmv_analysis,
        rocsparse_zbsrmv_analysis],
    bsrmv_clear => [rocsparse_bsrmv_clear],
    bsrmv => [rocsparse_sbsrmv, rocsparse_dbsrmv, rocsparse_cbsrmv, rocsparse_zbsrmv],
    bsrxmv => [rocsparse_sbsrxmv, rocsparse_dbsrxmv, rocsparse_cbsrxmv, rocsparse_zbsrxmv],
    gebsrmv => [rocsparse_sgebsrmv, rocsparse_dgebsrmv, rocsparse_cgebsrmv, rocsparse_zgebsrmv],
    sgemvi_buffer_size => [rocsparse_sgemvi_buffer_size],
    dgemvi_buffer_size => [rocsparse_dgemvi_buffer_size],
    cgemvi_buffer_size => [rocsparse_cgemvi_buffer_size],
    zgemvi_buffer_size => [rocsparse_zgemvi_buffer_size],
    gemvi => [rocsparse_sgemvi, rocsparse_dgemvi, rocsparse_cgemvi, rocsparse_zgemvi],
);

use rocsparse_matrix_type_::*;

/// The key of `csrmv_analysis`'s record in a matrix info.
const CSRMV: &str = "csrmv";
/// The key of `bsrmv_analysis`'s record in a matrix info.
const BSRMV: &str = "bsrmv";

/// The checks `csrmv_analysis` and `csrmv` share on the descriptor: the types rocSPARSE's csrmv handles (general,
/// triangular, symmetric; others `NOT_IMPLEMENTED`), square symmetric and triangular matrices, sorted storage.
fn csrmv_descr(d: &MatDescr, m: i64, n: i64) -> Result {
    ensure!(
        matches!(
            d.mtype,
            rocsparse_matrix_type_general | rocsparse_matrix_type_triangular | rocsparse_matrix_type_symmetric
        ),
        NOT_IMPLEMENTED
    );
    ensure!(!(d.mtype != rocsparse_matrix_type_general && m != n), INVALID_SIZE);
    ensure!(sorted(d), REQUIRES_SORTED_STORAGE);
    Ok(())
}

/// What `csrmv_analysis` keeps for the products of a general or triangular matrix: cuSPARSE's SpMV buffer for the
/// operation and sizes it was made for (rocSPARSE's analysis likewise allocates its adaptive product's data in the
/// info), so the products allocate nothing.
struct CsrmvAnalysis {
    key: (rocsparse_operation, i64, i64, i64),
    buf: DevMem,
}

/// Checks the matrix and allocates cuSPARSE's product buffer in the info for general and triangular matrices.
#[allow(clippy::too_many_arguments)]
unsafe fn csrmv_analysis<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(descr, info);
    // SAFETY: the API's contract.
    let (d, info) = unsafe { (MatDescr::get(descr)?, MatInfo::get(info)?) };
    op(trans)?;
    csrmv_descr(d, m as i64, n as i64)?;
    size!(m, n, nnz);
    if m == 0 || n == 0 || nnz == 0 {
        return Ok(());
    }
    arr(m as i64, ptr)?;
    arr(nnz as i64, val)?;
    arr(nnz as i64, ind)?;
    info.clear(CSRMV);
    if d.mtype != rocsparse_matrix_type_symmetric {
        let key = (trans, m as i64, n as i64, nnz as i64);
        let bytes = spmv_csr_size(h, trans, (key.1, key.2, key.3), (ptr, ind, val, d.base))?;
        let buf = DevMem::new(h.stream, bytes)?;
        sync(h.stream)?;
        info.set(CSRMV, CsrmvAnalysis { key, buf });
    }
    Ok(())
}

unsafe fn csrmv_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    unsafe { MatInfo::get(info) }?.clear(CSRMV);
    Ok(())
}

/// `y = alpha * op(A) * x + beta * y`: general and triangular matrices by cuSPARSE's SpMV in the buffer their
/// analysis left in the info, or without one by `csrmvn` (`csrmvt` transposed); symmetric ones (the stored entries
/// and their transposes off the diagonal) by `csrmvn` and `csrmvt`.
#[allow(clippy::too_many_arguments)]
unsafe fn csrmv<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    info: rocsparse_mat_info,
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    op(trans)?;
    size!(m, n, nnz);
    ptr!(alpha, descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    let (m, n, nnz) = (m as i64, n as i64, nnz as i64);
    csrmv_descr(d, m, n)?;
    arr(nnz, val)?;
    arr(m, ptr)?;
    arr(nnz, ind)?;
    let (xs, ys) = if trans == rocsparse_operation_none { (n, m) } else { (m, n) };
    arr(xs, x)?;
    ptr!(beta);
    arr(ys, y)?;
    if m == 0 || n == 0 || nnz == 0 {
        return scale(h, ys, beta, y);
    }
    if identity(h, alpha, beta) {
        return Ok(());
    }
    if d.mtype != rocsparse_matrix_type_symmetric {
        let csr = (ptr, ind, val, d.base);
        // SAFETY: null or an info, the API's contract.
        let an = unsafe { info.cast::<MatInfo>().as_ref() }.and_then(|i| i.slot::<CsrmvAnalysis>(CSRMV));
        return match an {
            Some(an) if an.key == (trans, m, n, nnz) => {
                spmv_csr(h, trans, m, n, nnz, alpha, csr, x, beta, y, an.buf.as_ptr())
            }
            _ => csrmv_kernels(h, trans, m, n, alpha, csr, x, beta, y),
        };
    }
    let conj = trans == rocsparse_operation_conjugate_transpose;
    let (a, b) = (h.scal(alpha)?, h.scal(beta)?);
    let base = d.base;
    // SAFETY: the arrays hold the matrix and the vectors their sizes, the API's contract.
    unsafe {
        h.launch(
            &kernels::level2,
            &format!("csrmvn_{}", T::T),
            (m * 32) as u64,
            &args![conj, m, a, ptr, ind, val, x, b, y, base],
        )?;
        h.launch(
            &kernels::level2,
            &format!("csrmvt_{}", T::T),
            m as u64,
            &args![true, conj, m, a, ptr, ind, val, x, y, base],
        )
    }
}

/// `y = alpha * op(A) * x + beta * y`, A in COO.
#[allow(clippy::too_many_arguments)]
unsafe fn coomv<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    row_ind: *const rocsparse_int,
    col_ind: *const rocsparse_int,
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    op(trans)?;
    ensure!(general(d), NOT_IMPLEMENTED);
    size!(m, n, nnz);
    let (m, n, nnz) = (m as i64, n as i64, nnz as i64);
    let (xs, ys) = if trans == rocsparse_operation_none { (n, m) } else { (m, n) };
    ptr!(alpha, beta);
    if identity(h, alpha, beta) {
        return Ok(());
    }
    arr(xs, x)?;
    arr(ys, y)?;
    arr(nnz, val)?;
    arr(nnz, row_ind)?;
    arr(nnz, col_ind)?;
    scale(h, ys, beta, y)?;
    if m == 0 || n == 0 || nnz == 0 {
        return Ok(());
    }
    let tr = trans != rocsparse_operation_none;
    let conj = trans == rocsparse_operation_conjugate_transpose;
    let a = h.scal(alpha)?;
    let base = d.base;
    // SAFETY: the arrays hold the matrix and the vectors their sizes, the API's contract.
    unsafe {
        h.launch(
            &kernels::level2,
            &format!("coomv_{}", T::T),
            nnz as u64,
            &args![tr, conj, nnz, a, row_ind, col_ind, val, x, y, base],
        )
    }
}

/// `y = alpha * op(A) * x + beta * y`, A in ELL (`ell_width` column-major slots per row).
#[allow(clippy::too_many_arguments)]
unsafe fn ellmv<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    n: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    col_ind: *const rocsparse_int,
    width: rocsparse_int,
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    op(trans)?;
    ensure!(general(d), NOT_IMPLEMENTED);
    ensure!(sorted(d), REQUIRES_SORTED_STORAGE);
    size!(m, n, width);
    ensure!(!((m == 0 || n == 0) && width != 0), INVALID_SIZE);
    // SAFETY: the caller's.
    unsafe { ell_product(h, trans, (m as i64, n as i64), alpha, d.base, (val, col_ind, width as i64), x, beta, y) }
}

/// The ELL product after the checks of `ellmv` (shared with `hybmv`).
///
/// # Safety
/// The pointers hold what `ellmv` requires.
#[allow(clippy::too_many_arguments)]
pub unsafe fn ell_product<T: Scalar>(
    h: &Handle,
    trans: rocsparse_operation,
    (m, n): (i64, i64),
    alpha: *const T,
    base: u32,
    (val, col_ind, width): (*const T, *const i32, i64),
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    let ys = if trans == rocsparse_operation_none { m } else { n };
    if m == 0 || n == 0 || width == 0 {
        if ys > 0 && y.is_null() && beta.is_null() {
            return Err(INVALID_POINTER);
        }
        return scale(h, ys, beta, y);
    }
    ptr!(alpha, beta);
    if identity(h, alpha, beta) {
        return Ok(());
    }
    ptr!(val, col_ind, x, y);
    let (a, b) = (h.scal(alpha)?, h.scal(beta)?);
    if trans == rocsparse_operation_none {
        // SAFETY: the arrays hold the matrix and the vectors their sizes, the caller's.
        return unsafe {
            h.launch(
                &kernels::level2,
                &format!("ellmvn_{}", T::T),
                m as u64,
                &args![m, n, width, a, col_ind, val, x, b, y, base],
            )
        };
    }
    scale(h, ys, beta, y)?;
    let conj = trans == rocsparse_operation_conjugate_transpose;
    // SAFETY: the arrays hold the matrix and the vectors their sizes, the caller's.
    unsafe {
        h.launch(
            &kernels::level2,
            &format!("ellmvt_{}", T::T),
            m as u64,
            &args![conj, m, n, width, a, col_ind, val, x, y, base],
        )
    }
}

/// The checks `bsrmv_analysis` and `bsrmv` share: an operation (only none implemented), a general matrix, sizes.
fn bsrmv_args(dir: u32, trans: u32, d: &MatDescr, sizes: &[i32], block_dim: i32) -> Result {
    direction(dir)?;
    op(trans)?;
    ensure!(trans == rocsparse_operation_none, NOT_IMPLEMENTED);
    ensure!(general(d), NOT_IMPLEMENTED);
    for &s in sizes {
        size!(s);
    }
    size!(block_dim);
    ensure!(block_dim != 0, INVALID_SIZE);
    Ok(())
}

/// Checks the matrix; the products need no analysis, so it records that one ran.
#[allow(clippy::too_many_arguments)]
unsafe fn bsrmv_analysis<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    info: rocsparse_mat_info,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(descr, info);
    // SAFETY: the API's contract.
    let (d, info) = unsafe { (MatDescr::get(descr)?, MatInfo::get(info)?) };
    bsrmv_args(dir, trans, d, &[mb, nb, nnzb], block_dim)?;
    if mb == 0 || nb == 0 || nnzb == 0 {
        return Ok(());
    }
    arr(nnzb as i64, val)?;
    arr(mb as i64, ptr)?;
    arr(nnzb as i64, ind)?;
    info.set(BSRMV, dir);
    Ok(())
}

unsafe fn bsrmv_clear(handle: rocsparse_handle, info: rocsparse_mat_info) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    unsafe { MatInfo::get(info) }?.clear(BSRMV);
    Ok(())
}

/// `y = alpha * A * x + beta * y`, A in BSR: cuSPARSE's bsrmv, or `gebsrmv` with 1 x 1 blocks.
#[allow(clippy::too_many_arguments)]
unsafe fn bsrmv<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    _info: rocsparse_mat_info,
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    bsrmv_args(dir, trans, d, &[mb, nb, nnzb], block_dim)?;
    let bd = block_dim as i64;
    if mb == 0 || nb == 0 || nnzb == 0 {
        let ys = bd * mb as i64;
        if ys > 0 && y.is_null() && beta.is_null() {
            return Err(INVALID_POINTER);
        }
        return scale(h, ys, beta, y);
    }
    ptr!(alpha, beta);
    if identity(h, alpha, beta) {
        return Ok(());
    }
    arr(nnzb as i64 * bd * bd, val)?;
    arr(mb as i64, ptr)?;
    arr(nnzb as i64, ind)?;
    ptr!(x, y);
    if block_dim == 1 {
        // SAFETY: the caller's.
        return unsafe { gebsr_product(h, dir, mb as i64, (1, 1), alpha, d.base, (ptr, ind, val), x, beta, y) };
    }
    let nd = nv::MatDescr::general(d.base)?;
    let (cu, cdir, cop) = (h.nv()?, nv::dir(dir)?, nv::op(trans)?);
    nv_t!(
        T,
        cusparseSbsrmv,
        cusparseDbsrmv,
        cusparseCbsrmv,
        cusparseZbsrmv(cu, cdir, cop, mb, nb, nnzb, alpha, nd.0, val, ptr, ind, block_dim, x, beta, y)
    )
}

/// `y = alpha * A * x + beta * y` over the block rows the mask lists, A's block rows running from `row_ptr` to
/// `end_ptr`: cuSPARSE's bsrxmv.
#[allow(clippy::too_many_arguments)]
unsafe fn bsrxmv<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    size_of_mask: rocsparse_int,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    mask_ptr: *const rocsparse_int,
    row_ptr: *const rocsparse_int,
    end_ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    op(trans)?;
    ensure!(trans == rocsparse_operation_none, NOT_IMPLEMENTED);
    ensure!(block_dim != 1, NOT_IMPLEMENTED);
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    ensure!(general(d), NOT_IMPLEMENTED);
    ensure!(sorted(d), REQUIRES_SORTED_STORAGE);
    size!(size_of_mask, mb, nb, nnzb, block_dim);
    ensure!(block_dim != 0, INVALID_SIZE);
    let bd = block_dim as i64;
    if mb == 0 || nb == 0 {
        let rows = if mask_ptr.is_null() { mb } else { size_of_mask } as i64;
        if bd * rows > 0 {
            ptr!(y, beta);
            let b = h.scal(beta)?;
            let base = d.base;
            // SAFETY: `y` holds the masked block rows, the API's contract.
            return unsafe {
                h.launch(
                    &kernels::level2,
                    &format!("bsrx_scale_{}", T::T),
                    (rows * bd) as u64,
                    &args![rows, bd, mask_ptr, b, y, base],
                )
            };
        }
        return Ok(());
    }
    ensure!(size_of_mask <= mb, INVALID_SIZE);
    ptr!(alpha, beta);
    if identity(h, alpha, beta) {
        return Ok(());
    }
    arr(nnzb as i64, val)?;
    arr(size_of_mask as i64, mask_ptr)?;
    arr(mb as i64, row_ptr)?;
    arr(mb as i64, end_ptr)?;
    arr(nnzb as i64, ind)?;
    ptr!(x, y);
    let nd = nv::MatDescr::general(d.base)?;
    let (cu, cdir, cop) = (h.nv()?, nv::dir(dir)?, nv::op(trans)?);
    nv_t!(
        T,
        cusparseSbsrxmv,
        cusparseDbsrxmv,
        cusparseCbsrxmv,
        cusparseZbsrxmv(
            cu,
            cdir,
            cop,
            size_of_mask,
            mb,
            nb,
            nnzb,
            alpha,
            nd.0,
            val,
            mask_ptr,
            row_ptr,
            end_ptr,
            ind,
            block_dim,
            x,
            beta,
            y
        )
    )
}

/// `y = alpha * A * x + beta * y`, A in general BSR (`rbd` x `cbd` blocks).
#[allow(clippy::too_many_arguments)]
unsafe fn gebsrmv<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans: rocsparse_operation,
    mb: rocsparse_int,
    nb: rocsparse_int,
    nnzb: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    rbd: rocsparse_int,
    cbd: rocsparse_int,
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    direction(dir)?;
    op(trans)?;
    ensure!(trans == rocsparse_operation_none, NOT_IMPLEMENTED);
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    ensure!(general(d), NOT_IMPLEMENTED);
    ensure!(sorted(d), REQUIRES_SORTED_STORAGE);
    size!(mb, nb, nnzb, rbd);
    ensure!(rbd != 0, INVALID_SIZE);
    size!(cbd);
    ensure!(cbd != 0, INVALID_SIZE);
    if mb == 0 || nb == 0 {
        let ys = rbd as i64 * mb as i64;
        if ys > 0 && y.is_null() && beta.is_null() {
            return Err(INVALID_POINTER);
        }
        return scale(h, ys, beta, y);
    }
    ptr!(alpha);
    arr(nnzb as i64, val)?;
    arr(mb as i64, ptr)?;
    arr(nnzb as i64, ind)?;
    arr(nb as i64, x)?;
    ptr!(beta);
    arr(mb as i64, y)?;
    if identity(h, alpha, beta) {
        return Ok(());
    }
    // SAFETY: the caller's.
    unsafe { gebsr_product(h, dir, mb as i64, (rbd as i64, cbd as i64), alpha, d.base, (ptr, ind, val), x, beta, y) }
}

/// The general BSR product after the checks.
///
/// # Safety
/// The arrays hold the matrix and the vectors their sizes.
#[allow(clippy::too_many_arguments)]
unsafe fn gebsr_product<T: Scalar>(
    h: &Handle,
    dir: rocsparse_direction,
    mb: i64,
    (rbd, cbd): (i64, i64),
    alpha: *const T,
    base: u32,
    (ptr, ind, val): (*const i32, *const i32, *const T),
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    let col_major = dir == rocsparse_direction_::rocsparse_direction_column;
    let (a, b) = (h.scal(alpha)?, h.scal(beta)?);
    // SAFETY: the caller's.
    unsafe {
        h.launch(
            &kernels::level2,
            &format!("gebsrmv_{}", T::T),
            (mb * rbd) as u64,
            &args![col_major, mb, rbd, cbd, a, ptr, ind, val, x, b, y, base],
        )
    }
}

unsafe fn gemvi_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    n: rocsparse_int,
    nnz: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    op(trans)?;
    ensure!(trans == rocsparse_operation_none, NOT_IMPLEMENTED);
    size!(m, n, nnz);
    ensure!(nnz <= n, INVALID_SIZE);
    ptr!(buffer_size);
    // The product needs no workspace; 4 bytes keep callers' allocations valid.
    // SAFETY: checked above, the API's contract.
    unsafe { put(buffer_size, 4) }
}

/// `gemvi_buffer_size` of each type (no argument tells the types apart).
macro_rules! gemvi_buffer_sizes {
    ($($f:ident: $t:ty),*) => {$(
        unsafe fn $f(h: rocsparse_handle, trans: u32, m: i32, n: i32, nnz: i32, size: *mut usize) -> Result {
            // SAFETY: the caller's.
            unsafe { gemvi_buffer_size::<$t>(h, trans, m, n, nnz, size) }
        }
    )*};
}
gemvi_buffer_sizes!(sgemvi_buffer_size: f32, dgemvi_buffer_size: f64, cgemvi_buffer_size: rocsparse_float_complex,
    zgemvi_buffer_size: rocsparse_double_complex);

/// `y = alpha * A * x + beta * y`, A dense (column-major, `lda`), x sparse: `gemvi` of `cu/level2.cu`.
#[allow(clippy::too_many_arguments)]
unsafe fn gemvi<T: Scalar>(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    m: rocsparse_int,
    n: rocsparse_int,
    alpha: *const T,
    a: *const T,
    lda: rocsparse_int,
    nnz: rocsparse_int,
    x_val: *const T,
    x_ind: *const rocsparse_int,
    beta: *const T,
    y: *mut T,
    base: rocsparse_index_base,
    temp_buffer: *mut std::ffi::c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    op(trans)?;
    ensure!(base <= 1, INVALID_VALUE);
    size!(m, n, nnz);
    ensure!(nnz <= n, INVALID_SIZE);
    ensure!(!(lda < m && trans == rocsparse_operation_none), INVALID_SIZE);
    ensure!(!(lda < n && trans != rocsparse_operation_none), INVALID_SIZE);
    if m == 0 {
        return Ok(());
    }
    if n > 0 && nnz > 0 {
        ptr!(a, x_val, x_ind);
    }
    ptr!(beta, y);
    if !h.device_scalars() {
        // SAFETY: host scalars, the API's contract.
        let beta_one = unsafe { *beta == T::one() };
        // SAFETY: as above.
        if beta_one && (alpha.is_null() || unsafe { *alpha == T::zero() }) {
            return Ok(());
        }
    }
    ensure!(trans == rocsparse_operation_none, NOT_IMPLEMENTED);
    ptr!(alpha);
    if n == 0 || nnz == 0 {
        return scale(h, m as i64, beta, y);
    }
    ptr!(temp_buffer);
    let (al, b) = (h.scal(alpha)?, h.scal(beta)?);
    let (m, lda, nnz) = (m as i64, lda as i64, nnz as i64);
    // SAFETY: A holds `n` columns of `lda` values, x `nnz` entries, y `m` values, the API's contract.
    unsafe {
        h.launch(
            &kernels::level2,
            &format!("gemvi_{}", T::T),
            m as u64,
            &args![m, al, a, lda, nnz, x_val, x_ind, b, y, base],
        )
    }
}
