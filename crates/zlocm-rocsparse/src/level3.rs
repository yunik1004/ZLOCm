//! Sparse level 3 products with column-major dense matrices: CSR (`csrmmn` and `csrmmt`), BSR (cuSPARSE's bsrmm),
//! general BSR and the dense-times-sparse `gemmi` (`cu/level3.cu`); none allocates, as rocSPARSE's take no buffer.

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::l23::*;
use crate::nv;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csrmm => [rocsparse_scsrmm, rocsparse_dcsrmm, rocsparse_ccsrmm, rocsparse_zcsrmm],
    bsrmm => [rocsparse_sbsrmm, rocsparse_dbsrmm, rocsparse_cbsrmm, rocsparse_zbsrmm],
    gebsrmm => [rocsparse_sgebsrmm, rocsparse_dgebsrmm, rocsparse_cgebsrmm, rocsparse_zgebsrmm],
    gemmi => [rocsparse_sgemmi, rocsparse_dgemmi, rocsparse_cgemmi, rocsparse_zgemmi],
);

/// `INVALID_SIZE` unless `ld` is at least `max(1, rows)`.
fn ld(ld: i64, rows: i64) -> Result {
    ensure!(ld >= rows.max(1), INVALID_SIZE);
    Ok(())
}

/// The quick return of the products with no work: C (`rows` x `n`, `ldc`) scaled by beta.
fn scale_c<T: Scalar>(h: &Handle, rows: i64, n: i64, beta: *const T, c: *mut T, ldc: i64) -> Result {
    if rows * n > 0 {
        ensure!(!c.is_null() && !beta.is_null(), INVALID_POINTER);
    }
    scale2d(h, rows, n, beta, c, ldc)
}

/// `C = alpha * op(A) * op(B) + beta * C`, A an `m` x `k` CSR matrix: zlocm's `csrmmn` and `csrmmt`.
#[allow(clippy::too_many_arguments)]
unsafe fn csrmm<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    m: rocsparse_int,
    n: rocsparse_int,
    k: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    b: *const T,
    ldb: rocsparse_int,
    beta: *const T,
    c: *mut T,
    ldc: rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    op(trans_a)?;
    op(trans_b)?;
    size!(m, n, k, nnz);
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    ensure!(general(d), NOT_IMPLEMENTED);
    ensure!(sorted(d), REQUIRES_SORTED_STORAGE);
    let (m, n, k, nnz, ldb, ldc) = (m as i64, n as i64, k as i64, nnz as i64, ldb as i64, ldc as i64);
    arr(nnz, val)?;
    arr(m, ptr)?;
    arr(nnz, ind)?;
    let (crows, inner) = if trans_a == rocsparse_operation_none { (m, k) } else { (k, m) };
    if m == 0 || n == 0 || k == 0 {
        return scale_c(h, crows, n, beta, c, ldc);
    }
    if identity(h, alpha, beta) {
        return Ok(());
    }
    ptr!(alpha, b);
    size!(ldb);
    ptr!(beta, c);
    size!(ldc);
    ld(ldc, crows)?;
    ld(ldb, if trans_b == rocsparse_operation_none { inner } else { n })?;
    csrmm_kernels(h, (trans_a, trans_b), (m, n, k), alpha, (ptr, ind, val, d.base), (b, ldb), beta, (c, ldc))
}

/// The checks of `bsrmm` and `gebsrmm` before the quick return: operations (A not transposed, B not conjugated),
/// a general matrix, sizes, the arrays.
#[allow(clippy::too_many_arguments)]
fn bsrmm_args<T>(
    dir: u32,
    (trans_a, trans_b): (u32, u32),
    d: &MatDescr,
    (mb, n, kb, nnzb): (i32, i32, i32, i32),
    (val, ptr, ind): (*const T, *const i32, *const i32),
    (rbd, cbd): (i32, i32),
) -> Result {
    direction(dir)?;
    op(trans_a)?;
    ensure!(trans_a == rocsparse_operation_none, NOT_IMPLEMENTED);
    op(trans_b)?;
    ensure!(trans_b != rocsparse_operation_conjugate_transpose, NOT_IMPLEMENTED);
    ensure!(general(d), NOT_IMPLEMENTED);
    ensure!(sorted(d), REQUIRES_SORTED_STORAGE);
    size!(mb, n, kb, nnzb, rbd, cbd);
    ensure!(rbd != 0 && cbd != 0, INVALID_SIZE);
    arr(nnzb as i64, val)?;
    arr(mb as i64, ptr)?;
    arr(nnzb as i64, ind)?;
    Ok(())
}

/// The checks of `bsrmm` and `gebsrmm` after the quick return: scalars, dense matrices and leading dimensions.
#[allow(clippy::too_many_arguments)]
fn dense_args<T>(
    trans_b: u32,
    (m, n, k): (i64, i64, i64),
    alpha: *const T,
    (b, ldb): (*const T, i64),
    beta: *const T,
    (c, ldc): (*mut T, i64),
) -> Result {
    ptr!(alpha, b);
    ensure!(ldb >= 0, INVALID_SIZE);
    ptr!(beta, c);
    ensure!(ldc >= 0, INVALID_SIZE);
    ld(ldc, m)?;
    ld(ldb, if trans_b == rocsparse_operation_none { k } else { n })
}

/// `C = alpha * A * op(B) + beta * C`, A in BSR (`mb` x `kb` blocks of `block_dim`): cuSPARSE's bsrmm (`csrmmn`
/// for 1 x 1 blocks).
#[allow(clippy::too_many_arguments)]
unsafe fn bsrmm<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    mb: rocsparse_int,
    n: rocsparse_int,
    kb: rocsparse_int,
    nnzb: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    block_dim: rocsparse_int,
    b: *const T,
    ldb: rocsparse_int,
    beta: *const T,
    c: *mut T,
    ldc: rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    bsrmm_args(dir, (trans_a, trans_b), d, (mb, n, kb, nnzb), (val, ptr, ind), (block_dim, block_dim))?;
    let bd = block_dim as i64;
    let (m, k, n64) = (mb as i64 * bd, kb as i64 * bd, n as i64);
    if mb == 0 || n == 0 || kb == 0 {
        return scale_c(h, m, n64, beta, c, ldc as i64);
    }
    if identity(h, alpha, beta) {
        return Ok(());
    }
    dense_args(trans_b, (m, n64, k), alpha, (b, ldb as i64), beta, (c, ldc as i64))?;
    if block_dim == 1 {
        let csr = (ptr, ind, val, d.base);
        return csrmm_kernels(h, (trans_a, trans_b), (m, n64, k), alpha, csr, (b, ldb as i64), beta, (c, ldc as i64));
    }
    let nd = nv::MatDescr::general(d.base)?;
    let (cu, cdir, opa, opb) = (h.nv()?, nv::dir(dir)?, nv::op(trans_a)?, nv::op(trans_b)?);
    nv_t!(
        T,
        cusparseSbsrmm,
        cusparseDbsrmm,
        cusparseCbsrmm,
        cusparseZbsrmm(
            cu, cdir, opa, opb, mb, n, kb, nnzb, alpha, nd.0, val, ptr, ind, block_dim, b, ldb, beta, c, ldc
        )
    )
}

/// `C = alpha * A * op(B) + beta * C`, A in general BSR (`mb` x `kb` blocks of `rbd` x `cbd`).
#[allow(clippy::too_many_arguments)]
unsafe fn gebsrmm<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    mb: rocsparse_int,
    n: rocsparse_int,
    kb: rocsparse_int,
    nnzb: rocsparse_int,
    alpha: *const T,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    rbd: rocsparse_int,
    cbd: rocsparse_int,
    b: *const T,
    ldb: rocsparse_int,
    beta: *const T,
    c: *mut T,
    ldc: rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    bsrmm_args(dir, (trans_a, trans_b), d, (mb, n, kb, nnzb), (val, ptr, ind), (rbd, cbd))?;
    let (mb, n, rbd, cbd) = (mb as i64, n as i64, rbd as i64, cbd as i64);
    let (m, k, ldb, ldc) = (mb * rbd, kb as i64 * cbd, ldb as i64, ldc as i64);
    if mb == 0 || n == 0 || kb == 0 {
        return scale_c(h, m, n, beta, c, ldc);
    }
    if identity(h, alpha, beta) {
        return Ok(());
    }
    dense_args(trans_b, (m, n, k), alpha, (b, ldb), beta, (c, ldc))?;
    let col_major = dir == rocsparse_direction_::rocsparse_direction_column;
    let tb = trans_b != rocsparse_operation_none;
    let (a, bt, base) = (h.scal(alpha)?, h.scal(beta)?, d.base);
    // SAFETY: the arrays hold the matrices their sizes and leading dimensions say, the API's contract.
    unsafe {
        h.launch(
            &kernels::level3,
            &format!("gebsrmm_{}", T::T),
            (m * n) as u64,
            &args![col_major, tb, mb, n, rbd, cbd, a, ptr, ind, val, b, ldb, bt, c, ldc, base],
        )
    }
}

/// `C = alpha * A * op(B) + beta * C`, A dense `m` x `k`, B an `n` x `k` CSR matrix (only `op` transpose).
#[allow(clippy::too_many_arguments)]
unsafe fn gemmi<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    m: rocsparse_int,
    n: rocsparse_int,
    k: rocsparse_int,
    nnz: rocsparse_int,
    alpha: *const T,
    a: *const T,
    lda: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    beta: *const T,
    c: *mut T,
    ldc: rocsparse_int,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    op(trans_a)?;
    op(trans_b)?;
    size!(m, n, k, nnz);
    if m == 0 || n == 0 {
        return Ok(());
    }
    ensure!(trans_a == rocsparse_operation_none, NOT_IMPLEMENTED);
    ensure!(trans_b == rocsparse_operation_transpose, NOT_IMPLEMENTED);
    ptr!(descr);
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    ensure!(general(d), NOT_IMPLEMENTED);
    let (m, n, k, nnz, lda, ldc) = (m as i64, n as i64, k as i64, nnz as i64, lda as i64, ldc as i64);
    arr(k, alpha)?;
    arr(k, a)?;
    ld(lda, m)?;
    arr(nnz, val)?;
    arr(m, ptr)?;
    arr(nnz, ind)?;
    ptr!(beta, c);
    ld(ldc, m)?;
    if alpha.is_null() {
        // k is 0: A * B^T is empty.
        return scale2d(h, m, n, beta, c, ldc);
    }
    let (al, bt, base) = (h.scal(alpha)?, h.scal(beta)?, d.base);
    // SAFETY: the arrays hold the matrices their sizes and leading dimensions say, the API's contract.
    unsafe {
        h.launch(
            &kernels::level3,
            &format!("gemmi_{}", T::T),
            (m * n) as u64,
            &args![m, n, al, a, lda, ptr, ind, val, bt, c, ldc, base],
        )
    }
}
