//! What the level 1, 2 and 3 products share: argument checks as rocSPARSE orders them, scaling of the output by
//! beta, and cuSPARSE's generic SpMV and SpMM on a CSR matrix with 32-bit indices.

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::nv::{self, nv};
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

pub use rocsparse_operation_::*;

/// `INVALID_POINTER` when an array of `n` entries (`n` > 0) is null (rocSPARSE's `CHECKARG_ARRAY`).
pub fn arr<P>(n: i64, p: *const P) -> Result {
    ensure!(n <= 0 || !p.is_null(), INVALID_POINTER);
    Ok(())
}

/// `INVALID_VALUE` unless `trans` is an operation.
pub fn op(trans: rocsparse_operation) -> Result {
    ensure!((rocsparse_operation_none..=rocsparse_operation_conjugate_transpose).contains(&trans), INVALID_VALUE);
    Ok(())
}

/// `INVALID_VALUE` unless `dir` is a direction.
pub fn direction(dir: rocsparse_direction) -> Result {
    ensure!(dir <= rocsparse_direction_::rocsparse_direction_column, INVALID_VALUE);
    Ok(())
}

/// Whether the matrix type of `d` is general.
pub fn general(d: &MatDescr) -> bool {
    d.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general
}

/// Whether the storage of `d` is sorted.
pub fn sorted(d: &MatDescr) -> bool {
    d.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted
}

/// `y = beta * y` over `n` values (`y = 0` when beta is 0); nothing when `n` is 0.
pub fn scale<T: Scalar>(h: &Handle, n: i64, beta: *const T, y: *mut T) -> Result {
    if n <= 0 {
        return Ok(());
    }
    ptr!(beta, y);
    let beta = h.scal(beta)?;
    // SAFETY: `y` holds `n` values, the API's contract.
    unsafe { h.launch(&kernels::level2, &format!("scale_{}", T::T), n as u64, &args![n, beta, y]) }
}

/// `C = beta * C` over an `m` x `n` column-major block of leading dimension `ldc`.
pub fn scale2d<T: Scalar>(h: &Handle, m: i64, n: i64, beta: *const T, c: *mut T, ldc: i64) -> Result {
    if m <= 0 || n <= 0 {
        return Ok(());
    }
    ptr!(beta, c);
    let beta = h.scal(beta)?;
    // SAFETY: `c` holds the block, the API's contract.
    unsafe { h.launch(&kernels::level3, &format!("scale2d_{}", T::T), (m * n) as u64, &args![m, n, beta, c, ldc]) }
}

/// Whether alpha is 0 and beta 1 with host scalars, when the product leaves the output as it is.
pub fn identity<T: Scalar>(h: &Handle, alpha: *const T, beta: *const T) -> bool {
    // SAFETY: host scalars in host pointer mode, the API's contract; null pointers are not read.
    !h.device_scalars() && !alpha.is_null() && !beta.is_null() && unsafe { *alpha == T::zero() && *beta == T::one() }
}

/// cuSPARSE's operation for rocSPARSE's `trans` on values of type `T` (a conjugate transpose of real values is a
/// transpose).
pub fn nv_op<T: Scalar>(trans: rocsparse_operation) -> Result<u32> {
    let trans = if !T::COMPLEX && trans == rocsparse_operation_conjugate_transpose {
        rocsparse_operation_transpose
    } else {
        trans
    };
    nv::op(trans)
}

/// cuSPARSE's descriptor of an `m` x `n` CSR matrix with 32-bit indices.
pub fn nv_csr<T: Scalar>(
    m: i64,
    n: i64,
    nnz: i64,
    ptr: *const i32,
    ind: *const i32,
    val: *const T,
    base: u32,
) -> Result<nv::SpMat> {
    let mut d = std::ptr::null_mut();
    let i32t = nv::cusparseIndexType_t::CUSPARSE_INDEX_32I;
    nv!(cusparseCreateCsr(&mut d, m, n, nnz, ptr as _, ind as _, val as _, i32t, i32t, base, T::CUDA))?;
    Ok(nv::SpMat(d))
}

/// cuSPARSE's descriptor of an `n`-vector.
pub fn nv_vec<T: Scalar>(n: i64, v: *const T) -> Result<nv::DnVec> {
    let mut d = std::ptr::null_mut();
    nv!(cusparseCreateDnVec(&mut d, n, v as *mut c_void, T::CUDA))?;
    Ok(nv::DnVec(d))
}

/// cuSPARSE's descriptor of a column-major `rows` x `cols` matrix.
pub fn nv_mat<T: Scalar>(rows: i64, cols: i64, ld: i64, v: *const T) -> Result<nv::DnMat> {
    let mut d = std::ptr::null_mut();
    nv!(cusparseCreateDnMat(
        &mut d,
        rows,
        cols,
        ld,
        v as *mut c_void,
        T::CUDA,
        nv::cusparseOrder_t::CUSPARSE_ORDER_COL
    ))?;
    Ok(nv::DnMat(d))
}

/// `y = alpha * op(A) * x + beta * y` by cuSPARSE's SpMV, A an `m` x `n` CSR matrix.
#[allow(clippy::too_many_arguments)]
pub fn spmv_csr<T: Scalar>(
    h: &Handle,
    trans: rocsparse_operation,
    m: i64,
    n: i64,
    nnz: i64,
    alpha: *const T,
    (ptr, ind, val, base): (*const i32, *const i32, *const T, u32),
    x: *const T,
    beta: *const T,
    y: *mut T,
) -> Result {
    let (xs, ys) = if trans == rocsparse_operation_none { (n, m) } else { (m, n) };
    let a = nv_csr(m, n, nnz, ptr, ind, val, base)?;
    let (xv, yv) = (nv_vec(xs, x)?, nv_vec(ys, y)?);
    let (handle, op) = (h.nv()?, nv_op::<T>(trans)?);
    let alg = nv::cusparseSpMVAlg_t::CUSPARSE_SPMV_ALG_DEFAULT;
    let mut size = 0usize;
    nv!(cusparseSpMV_bufferSize(handle, op, alpha.cast(), a.0, xv.0, beta.cast(), yv.0, T::CUDA, alg, &mut size))?;
    let buf = DevMem::new(h.stream, size)?;
    nv!(cusparseSpMV(handle, op, alpha.cast(), a.0, xv.0, beta.cast(), yv.0, T::CUDA, alg, buf.as_ptr()))
}

/// `C = alpha * op(A) * op(B) + beta * C` by cuSPARSE's SpMM, A an `m` x `k` CSR matrix, B and C column-major,
/// C with `n` columns.
#[allow(clippy::too_many_arguments)]
pub fn spmm_csr<T: Scalar>(
    h: &Handle,
    (trans_a, trans_b): (rocsparse_operation, rocsparse_operation),
    (m, n, k, nnz): (i64, i64, i64, i64),
    alpha: *const T,
    (ptr, ind, val, base): (*const i32, *const i32, *const T, u32),
    (b, ldb): (*const T, i64),
    beta: *const T,
    (c, ldc): (*mut T, i64),
) -> Result {
    let (crows, inner) = if trans_a == rocsparse_operation_none { (m, k) } else { (k, m) };
    let (brows, bcols) = if trans_b == rocsparse_operation_none { (inner, n) } else { (n, inner) };
    let a = nv_csr(m, k, nnz, ptr, ind, val, base)?;
    let (bm, cm) = (nv_mat(brows, bcols, ldb, b)?, nv_mat(crows, n, ldc, c)?);
    let (handle, opa, opb) = (h.nv()?, nv_op::<T>(trans_a)?, nv_op::<T>(trans_b)?);
    let alg = nv::cusparseSpMMAlg_t::CUSPARSE_SPMM_ALG_DEFAULT;
    let mut size = 0usize;
    nv!(cusparseSpMM_bufferSize(
        handle,
        opa,
        opb,
        alpha.cast(),
        a.0,
        bm.0,
        beta.cast(),
        cm.0,
        T::CUDA,
        alg,
        &mut size
    ))?;
    let buf = DevMem::new(h.stream, size)?;
    nv!(cusparseSpMM(handle, opa, opb, alpha.cast(), a.0, bm.0, beta.cast(), cm.0, T::CUDA, alg, buf.as_ptr()))
}

/// Calls the cuSPARSE function of `T` among four typed ones (`S`, `D`, `C`, `Z`), each argument cast with `as _`.
macro_rules! nv_t {
    ($T:ty, $s:ident, $d:ident, $c:ident, $z:ident ($($a:expr),* $(,)?)) => {
        match <$T as $crate::core::Scalar>::T {
            "s" => $crate::nv::nv!($s($($a as _),*)),
            "d" => $crate::nv::nv!($d($($a as _),*)),
            "c" => $crate::nv::nv!($c($($a as _),*)),
            _ => $crate::nv::nv!($z($($a as _),*)),
        }
    };
}
pub(crate) use nv_t;
