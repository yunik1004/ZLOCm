//! SDDMM, `rocsparse_sddmm` and its buffer size and preprocessing, as rocSPARSE 7.2.4 computes it
//! (level3/rocsparse_sddmm*.cpp): C = alpha (op(A) op(B)) sampled at C's entries + beta C, for C in CSR, CSC, COO,
//! COO AOS or ELL (BSR, blocked ELL and SELL not implemented, as rocSPARSE's). The default algorithm takes each
//! entry's dot product on the device (cu/sddmm.cu, operation by operation as rocSPARSE's kernels); the dense
//! algorithm writes C into the caller's buffer as a dense matrix, multiplies it there with a GEMM (rocBLAS's
//! `rocblas_gemm_ex`, of the process's rocBLAS) and takes the entries back.
//! Neither algorithm allocates or waits for the stream. Every batch of C is computed (C_i from A_i and B_i, an
//! operand of one batch shared by all), each batch at its descriptor's batch strides; rocSPARSE 7.2.4 ignores the
//! batch counts and computes the first batch only.

use crate::core::*;
use crate::descr::*;
use crate::generic::{F16, F32, F64, SDDMM_TYPES, Sc, dsize, precision, valid_dt, valid_op};
use crate::kernels;
use crate::rsp;
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_indextype_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_order_::*;
use zlocm_rocsparse_sys::rocsparse_sddmm_alg_::*;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    sddmm_buffer_size => [rocsparse_sddmm_buffer_size],
    sddmm_preprocess => [rocsparse_sddmm_preprocess],
    sddmm => [rocsparse_sddmm],
);

/// The index types (I, J) rocSPARSE's SDDMM dispatch has (`s_sddmm_*_template_dispatch`, rocsparse_sddmm.cpp).
const INDEX_TYPES: [(u32, u32); 3] = [
    (rocsparse_indextype_i32, rocsparse_indextype_i32),
    (rocsparse_indextype_i64, rocsparse_indextype_i32),
    (rocsparse_indextype_i64, rocsparse_indextype_i64),
];

/// The arguments of an SDDMM, checked as rocSPARSE's entry points check them.
struct Call<'a> {
    h: &'a Handle,
    ta: rocsparse_operation,
    tb: rocsparse_operation,
    alpha: *const c_void,
    beta: *const c_void,
    a: &'a DnMat,
    b: &'a DnMat,
    c: &'a SpMat,
    compute: rocsparse_datatype,
    alg: rocsparse_sddmm_alg,
}

/// The `ROCSPARSE_CHECKARG`s the three entry points share (rocsparse_sddmm.cpp): the handle, the operations, alpha,
/// A, B, beta, C, the compute type, the algorithm and `out` (the buffer size's pointer, when given); a conjugate
/// transpose is not implemented.
#[allow(clippy::too_many_arguments)]
unsafe fn checks<'a>(
    handle: rocsparse_handle,
    ta: rocsparse_operation,
    tb: rocsparse_operation,
    alpha: *const c_void,
    mat_a: rocsparse_const_dnmat_descr,
    mat_b: rocsparse_const_dnmat_descr,
    beta: *const c_void,
    mat_c: rocsparse_spmat_descr,
    compute: rocsparse_datatype,
    alg: rocsparse_sddmm_alg,
    out: Option<*mut usize>,
) -> Result<Call<'a>> {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(valid_op(ta) && valid_op(tb), INVALID_VALUE);
    ptr!(alpha);
    // SAFETY: descriptors, the API's contract.
    let a = unsafe { DnMat::get(mat_a) }?;
    // SAFETY: as above.
    let b = unsafe { DnMat::get(mat_b) }?;
    ptr!(beta);
    // SAFETY: as above.
    let c = unsafe { SpMat::get(mat_c) }?;
    ensure!(valid_dt(compute), INVALID_VALUE);
    ensure!(alg == rocsparse_sddmm_alg_default || alg == rocsparse_sddmm_alg_dense, INVALID_VALUE);
    if let Some(out) = out {
        ptr!(out);
    }
    ensure!(ta != rocsparse_operation_conjugate_transpose, NOT_IMPLEMENTED);
    ensure!(tb != rocsparse_operation_conjugate_transpose, NOT_IMPLEMENTED);
    Ok(Call { h, ta, tb, alpha, beta, a, b, c, compute, alg })
}

impl Call<'_> {
    /// rocSPARSE's I and J of C (`determine_I_indextype`, `determine_J_indextype`): a CSC matrix's offsets and row
    /// indices, else the row and column types.
    fn index_types(&self) -> (u32, u32) {
        let c = self.c;
        if c.format == rocsparse_format_csc { (c.col_type, c.row_type) } else { (c.row_type, c.col_type) }
    }

    /// The dispatch of rocsparse_sddmm.cpp: the precision configuration (compute type, I, J, A, B, C) found, else
    /// `INVALID_VALUE`; then the format, BSR, blocked ELL and SELL not implemented.
    fn dispatch(&self) -> Result {
        ensure!(INDEX_TYPES.contains(&self.index_types()), INVALID_VALUE);
        precision(SDDMM_TYPES, [self.compute, self.a.data_type, self.b.data_type, self.c.data_type])?;
        match self.c.format {
            rocsparse_format_coo
            | rocsparse_format_csr
            | rocsparse_format_coo_aos
            | rocsparse_format_csc
            | rocsparse_format_ell => Ok(()),
            rocsparse_format_bell | rocsparse_format_bsr | rocsparse_format_sell => Err(NOT_IMPLEMENTED),
            _ => Err(INVALID_VALUE),
        }
    }

    /// k: the columns of op(A).
    fn k(&self) -> i64 {
        if self.ta == rocsparse_operation_none { self.a.cols } else { self.a.rows }
    }

    /// The dense algorithm's buffer: C as a dense m x n matrix, in 256-byte units (none when C is empty); the
    /// default algorithm's none.
    fn buffer_bytes(&self) -> Result<usize> {
        let c = self.c;
        if self.alg != rocsparse_sddmm_alg_dense || c.nnz == 0 {
            return Ok(0);
        }
        let bytes = dsize(c.data_type)? as i64 * c.rows * c.cols;
        Ok((((bytes - 1) / 256 + 1) * 256) as usize)
    }

    /// The batches: C's batch count, A's and B's each 1 or C's (else `INVALID_VALUE`).
    fn batches(&self) -> Result<i64> {
        let n = self.c.batch_count;
        ensure!([1, n].contains(&self.a.batch_count) && [1, n].contains(&self.b.batch_count), INVALID_VALUE);
        Ok(n)
    }

    /// A's and B's values of batch q (an operand of one batch shared by all).
    fn dense_batch(&self, q: i64) -> Result<(*const c_void, *const c_void)> {
        let at = |d: &DnMat| -> Result<*const c_void> {
            let q = if d.batch_count == 1 { 0 } else { q };
            let bytes = d.batch_stride * q * dsize(d.data_type)? as i64;
            Ok(d.values.cast::<u8>().wrapping_offset(bytes as isize).cast_const().cast())
        };
        Ok((at(self.a)?, at(self.b)?))
    }

    /// Alpha and beta for the kernels.
    fn scalars(&self) -> Result<(Sc, Sc)> {
        Ok((Sc::of(self.h, self.alpha, self.compute)?, Sc::of(self.h, self.beta, self.compute)?))
    }

    /// In host pointer mode, whether alpha is 0 and beta 1 in the compute type (the quick return of the default
    /// algorithm: C unchanged).
    fn identity(&self, al: &Sc, be: &Sc) -> Result<bool> {
        if self.h.device_scalars() {
            return Ok(false);
        }
        Ok(al.host(self.h)? == [0.0, 0.0] && be.host(self.h)? == [1.0, 0.0])
    }
}

/// An SDDMM as cu/sddmm.cu's kernels take it (`Sd`).
#[repr(C)]
#[derive(Clone, Copy)]
struct Sd {
    ta: i64,
    tb: i64,
    ca: i64,
    cb: i64,
    m: i64,
    n: i64,
    k: i64,
    nnz: i64,
    a: *const c_void,
    at: i64,
    lda: i64,
    b: *const c_void,
    bt: i64,
    ldb: i64,
    alpha: Sc,
    beta: Sc,
    val: *mut c_void,
    vt: i64,
    ptr: *const c_void,
    ind: *const c_void,
    pt: i64,
    it: i64,
    base: i64,
    nt: i64,
    col: i64,
    fma: i64,
}

/// C's arrays of one batch: offsets or row indices (`row`), column offsets or indices (`col`), the AOS indices
/// (`ind`) and the values.
#[derive(Clone, Copy)]
struct Arrays {
    row: *const c_void,
    col: *const c_void,
    ind: *const c_void,
    val: *mut c_void,
}

/// C's arrays of batch q at its strides: CSR's and CSC's offsets at the offsets' stride and indices and values at
/// the columns' and values' one; COO's, COO AOS's (two indices to an entry) and ELL's arrays at the batch stride.
fn arrays(c: &SpMat, q: i64) -> Result<Arrays> {
    let at = |x: *const c_void, stride: i64, size: usize| {
        x.cast::<u8>().wrapping_offset((stride * q * size as i64) as isize).cast::<c_void>()
    };
    let (ri, ci) = (crate::generic::isize_of(c.row_type), crate::generic::isize_of(c.col_type));
    let (so, sv, sb) = (c.offsets_batch_stride, c.columns_values_batch_stride, c.batch_stride);
    let (row, col, ind, vstride) = match c.format {
        rocsparse_format_csr => (at(c.row, so, ri), at(c.col, sv, ci), c.ind.cast_const(), sv),
        rocsparse_format_csc => (at(c.row, sv, ri), at(c.col, so, ci), c.ind.cast_const(), sv),
        rocsparse_format_coo_aos => (c.row.cast_const(), c.col.cast_const(), at(c.ind, 2 * sb, ri), sb),
        _ => (at(c.row, sb, ri), at(c.col, sb, ci), c.ind.cast_const(), sb),
    };
    let val = at(c.val, vstride, dsize(c.data_type)?).cast_mut();
    Ok(Arrays { row, col, ind, val })
}

/// The default algorithm: one kernel of `nt` threads per dot product (8 for k above 4, 4 above 2, 2 above 1, else
/// 1: rocsparse_sddmm_{csr,csc,coo,coo_aos,ell}.cpp).
fn default_alg(call: &Call) -> Result {
    let (h, a, b, c) = (call.h, call.a, call.b, call.c);
    let (al, be) = call.scalars()?;
    if call.identity(&al, &be)? {
        return Ok(());
    }
    let k = call.k();
    let nt: i64 = if k > 4 {
        8
    } else if k > 2 {
        4
    } else if k > 1 {
        2
    } else {
        1
    };
    let (pt, it) = call.index_types();
    let mut s = Sd {
        ta: (call.ta != rocsparse_operation_none) as i64,
        tb: (call.tb != rocsparse_operation_none) as i64,
        ca: (a.order == rocsparse_order_column) as i64,
        cb: (b.order == rocsparse_order_column) as i64,
        m: c.rows,
        n: c.cols,
        k,
        nnz: c.nnz,
        a: a.values,
        at: a.data_type as i64,
        lda: a.ld,
        b: b.values,
        bt: b.data_type as i64,
        ldb: b.ld,
        alpha: al,
        beta: be,
        val: c.val,
        vt: c.data_type as i64,
        ptr: c.row,
        ind: c.col,
        pt: pt as i64,
        it: it as i64,
        base: c.base as i64,
        nt,
        col: 0,
        fma: 0,
    };
    let (name, outer) = match c.format {
        rocsparse_format_csr => ("sddmm_csx", Some(c.rows)),
        rocsparse_format_csc => {
            (s.ptr, s.ind, s.col) = (c.col, c.row, 1);
            ("sddmm_csx", Some(c.cols))
        }
        rocsparse_format_coo => ("sddmm_coo", None),
        rocsparse_format_coo_aos => {
            // SAFETY: AOS indices, (row, column) pairs.
            let col = unsafe { c.ind.cast::<u8>().add(crate::generic::isize_of(pt)) };
            (s.ptr, s.ind, s.col) = (c.ind, col.cast(), 1);
            ("sddmm_coo", None)
        }
        _ => {
            // rocsparse_sddmm_ell.cpp's `val = beta * val + alpha * sum`: hipcc contracts it to
            // fma(alpha, sum, beta * val) for double, _Float16 and float into bfloat16 values, and leaves two
            // products and their sum for float into float or half values (its gfx950 code object).
            s.fma = match call.compute {
                F32 => (c.data_type == crate::generic::BF16) as i64,
                F64 | F16 => 1,
                _ => 0,
            };
            ("sddmm_ell", None)
        }
    };
    let shape = match outer {
        // Blocks of 256 threads, a 32-lane wavefront per row (column).
        Some(outer) => Shape { grid: (blocks(outer, 256 / 32)?, 1, 1), block: (256, 1, 1), shared: 0 },
        None => Shape { grid: (blocks(c.nnz, 512 / nt)?, 1, 1), block: (512, 1, 1), shared: 0 },
    };
    let kernel = rsp::kernel(name, call.compute)?;
    for q in 0..call.batches()? {
        let (arr, (pa, pb)) = (arrays(c, q)?, call.dense_batch(q)?);
        (s.a, s.b, s.val) = (pa, pb, arr.val);
        (s.ptr, s.ind) = match c.format {
            rocsparse_format_csc => (arr.col, arr.row),
            // SAFETY: AOS indices, (row, column) pairs.
            rocsparse_format_coo_aos => {
                (arr.ind, unsafe { arr.ind.cast::<u8>().add(crate::generic::isize_of(pt)) }.cast())
            }
            _ => (arr.row, arr.col),
        };
        // SAFETY: C's arrays and A and B as their descriptors give them.
        unsafe { h.launch_shape(&kernels::sddmm, &kernel, shape, &args![s]) }?;
    }
    Ok(())
}

/// rocSPARSE's grid of `(n - 1) / per + 1` blocks (one for n = 0, whose threads return).
fn blocks(n: i64, per: i64) -> Result<u32> {
    let g = if n <= 0 { 1 } else { (n - 1) / per + 1 };
    u32::try_from(g).map_err(|_| INVALID_SIZE)
}

/// The dense algorithm's conversion checks (csx2dense_checkarg, coo2dense, coo2dense_aos, ell2dense): `Ok(false)`
/// for their quick return (an empty dense matrix), which leaves C as it is.
fn dense_checks(c: &SpMat) -> Result<bool> {
    let general = c.descr.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general;
    let sorted = c.descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted;
    match c.format {
        rocsparse_format_csr | rocsparse_format_csc => {
            if c.rows == 0 || c.cols == 0 {
                return Ok(false);
            }
            ensure!(sorted, REQUIRES_SORTED_STORAGE);
            ensure!(general, NOT_IMPLEMENTED);
            let (offsets, indices) = if c.format == rocsparse_format_csr { (c.row, c.col) } else { (c.col, c.row) };
            ptr!(offsets);
            ptr!(indices);
            ptr!(c.val);
        }
        rocsparse_format_coo => {
            if c.rows == 0 || c.cols == 0 {
                return Ok(false);
            }
            ptr!(c.val);
            ptr!(c.row);
            ptr!(c.col);
        }
        rocsparse_format_coo_aos => {
            ensure!(general, NOT_IMPLEMENTED);
            if c.rows == 0 || c.cols == 0 {
                return Ok(false);
            }
            ptr!(c.val);
            ptr!(c.ind);
        }
        _ => {
            ensure!(general, NOT_IMPLEMENTED);
            ensure!(sorted, REQUIRES_SORTED_STORAGE);
            if c.rows == 0 || c.cols == 0 || c.nnz / c.rows == 0 {
                return Ok(false);
            }
            ptr!(c.val);
            ptr!(c.col);
        }
    }
    Ok(true)
}

/// Copies C's entries into the dense matrix d (`back` 0), or d's entries back into C (`back` 1, the sample
/// kernels). d is column-major with leading dimension `ld`: m for CSC, COO and ELL, n for CSR (rocSPARSE converts a
/// CSR matrix as the CSC matrix of its transpose, d holding C row by row).
fn dense_copy(h: &Handle, c: &SpMat, arr: Arrays, d: *mut c_void, ld: i64, back: i64) -> Result {
    let size = dsize(c.data_type)? as i64;
    let base = c.base as i64;
    let (val, k) = (arr.val, &kernels::sddmm);
    // SAFETY (each launch): C's arrays as its descriptor gives them; d holds m x n values.
    match c.format {
        rocsparse_format_csr | rocsparse_format_csc => {
            let (outer, ptr, pt, ind, it) = if c.format == rocsparse_format_csr {
                (c.rows, arr.row, c.row_type as i64, arr.col, c.col_type as i64)
            } else {
                (c.cols, arr.col, c.col_type as i64, arr.row, c.row_type as i64)
            };
            let grid = outer.clamp(1, 65535) as u32;
            let shape = Shape { grid: (grid, 1, 1), block: (64, 1, 1), shared: 0 };
            unsafe {
                h.launch_shape(
                    k,
                    "sddmm_csx_dense",
                    shape,
                    &args![outer, ptr, pt, ind, it, base, val, size, d, ld, back],
                )
            }
        }
        rocsparse_format_coo | rocsparse_format_coo_aos => {
            let it = c.row_type as i64;
            let (row, col, stride): (*const c_void, *const c_void, i64) = if c.format == rocsparse_format_coo {
                (arr.row, arr.col, 1)
            } else {
                // SAFETY: AOS indices, (row, column) pairs.
                (arr.ind, unsafe { arr.ind.cast::<u8>().add(crate::generic::isize_of(c.row_type)) }.cast(), 2)
            };
            let nnz = c.nnz;
            unsafe {
                h.launch(
                    k,
                    "sddmm_coo_dense",
                    nnz as u64,
                    &args![nnz, row, col, it, stride, base, val, size, d, ld, back],
                )
            }
        }
        _ => {
            let (m, n, nnz, col, it) = (c.rows, c.cols, c.nnz, arr.col, c.col_type as i64);
            unsafe {
                h.launch(k, "sddmm_ell_dense", nnz as u64, &args![m, n, nnz, col, it, base, val, size, d, ld, back])
            }
        }
    }
}

/// The dense algorithm (rocsparse_sddmm_*.cpp, `rocsparse_sddmm_alg_dense`): C written into the buffer as a dense
/// matrix D (zeros elsewhere), D = alpha op(A) op(B) + beta D by a GEMM of the compute type, and D's entries at C's
/// positions taken back into C. CSR computes D's transpose, (op(A) op(B))^T = op(B)^T op(A)^T, as rocSPARSE does.
/// Each batch in turn, in the same buffer.
fn dense_alg(call: &Call, buffer: *mut c_void) -> Result {
    let c = call.c;
    ptr!(buffer);
    if !dense_checks(c)? {
        return Ok(());
    }
    for q in 0..call.batches()? {
        dense_one(call, buffer, q)?;
    }
    Ok(())
}

/// The dense algorithm on batch q.
fn dense_one(call: &Call, buffer: *mut c_void, q: i64) -> Result {
    let (h, a, b, c) = (call.h, call.a, call.b, call.c);
    let (arr, (pa, pb)) = (arrays(c, q)?, call.dense_batch(q)?);
    let (m, n, k) = (c.rows, c.cols, call.k());
    let csr = c.format == rocsparse_format_csr;
    let ld = if csr { n } else { m };
    memset(h.stream, buffer, 0, dsize(c.data_type)? * (m * n) as usize)?;
    dense_copy(h, c, arr, buffer, ld, 0)?;
    // An operand in row order is the column-major matrix of its transpose: op(A) = A^T of that matrix when A is
    // column-major and transposed or row-major and not (`trans_A_adjusted`), and the reverse for CSR's transposed
    // product.
    let adjusted = |t: rocsparse_operation, order: rocsparse_order| {
        let col_major = order == rocsparse_order_column;
        (col_major != (t == rocsparse_operation_none)) != csr
    };
    let (ta, tb) = (adjusted(call.ta, a.order), adjusted(call.tb, b.order));
    let g = if csr {
        blas::Gemm { ta: tb, tb: ta, m: n, n: m, k, a: (b, pb), b: (a, pa), ldc: n }
    } else {
        blas::Gemm { ta, tb, m, n, k, a: (a, pa), b: (b, pb), ldc: m }
    };
    g.run(h, call, buffer)?;
    dense_copy(h, c, arr, buffer, ld, 1)
}

/// rocSPARSE's GEMM of the dense algorithm, `rocsparse::blas_gemm_ex` on the handle's rocBLAS handle (crate::rocblas).
mod blas {
    use super::Call;
    use crate::core::*;
    use crate::descr::{DnMat, Handle};
    use std::ffi::c_void;

    /// A column-major GEMM D (ldc) = alpha op(A) op(B) + beta D of m x n, inner dimension k; ta and tb transposed;
    /// A and B each a descriptor and the values of the batch it takes.
    pub struct Gemm<'a> {
        pub ta: bool,
        pub tb: bool,
        pub m: i64,
        pub n: i64,
        pub k: i64,
        pub a: (&'a DnMat, *const c_void),
        pub b: (&'a DnMat, *const c_void),
        pub ldc: i64,
    }

    impl Gemm<'_> {
        /// Runs it on `d` (C's data type, in and out) with the compute type: sizes and leading dimensions as
        /// rocSPARSE's `rocsparse_int` arguments take them, rocBLAS's checks and statuses its own.
        pub fn run(&self, h: &Handle, call: &Call, d: *mut c_void) -> Result {
            let ((a, pa), (b, pb), ct) = (self.a, self.b, call.c.data_type);
            crate::rocblas::gemm_ex(
                h.blas,
                (self.ta, self.tb),
                (self.m as i32, self.n as i32, self.k as i32),
                call.alpha,
                (pa, a.data_type, a.ld as i32),
                (pb, b.data_type, b.ld as i32),
                call.beta,
                (d.cast_const(), ct, self.ldc as i32),
                (d, ct, self.ldc as i32),
                call.compute,
            )
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn sddmm_buffer_size(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    alpha: *const c_void,
    mat_a: rocsparse_const_dnmat_descr,
    mat_b: rocsparse_const_dnmat_descr,
    beta: *const c_void,
    mat_c: rocsparse_spmat_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_sddmm_alg,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    let call = unsafe {
        checks(handle, trans_a, trans_b, alpha, mat_a, mat_b, beta, mat_c, compute_type, alg, Some(buffer_size))
    }?;
    call.dispatch()?;
    let bytes = call.buffer_bytes()?;
    // SAFETY: checked above.
    unsafe { buffer_size.write(bytes) };
    Ok(())
}

/// Nothing to prepare for either algorithm (rocsparse_sddmm_*.cpp's `preprocess`), after the checks.
#[allow(clippy::too_many_arguments)]
unsafe fn sddmm_preprocess(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    alpha: *const c_void,
    mat_a: rocsparse_const_dnmat_descr,
    mat_b: rocsparse_const_dnmat_descr,
    beta: *const c_void,
    mat_c: rocsparse_spmat_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_sddmm_alg,
    _temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let call = unsafe { checks(handle, trans_a, trans_b, alpha, mat_a, mat_b, beta, mat_c, compute_type, alg, None) }?;
    if call.c.nnz == 0 {
        return Ok(());
    }
    call.dispatch()
}

#[allow(clippy::too_many_arguments)]
unsafe fn sddmm(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    alpha: *const c_void,
    mat_a: rocsparse_const_dnmat_descr,
    mat_b: rocsparse_const_dnmat_descr,
    beta: *const c_void,
    mat_c: rocsparse_spmat_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_sddmm_alg,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let call = unsafe { checks(handle, trans_a, trans_b, alpha, mat_a, mat_b, beta, mat_c, compute_type, alg, None) }?;
    if call.c.nnz == 0 {
        return Ok(());
    }
    call.dispatch()?;
    if alg == rocsparse_sddmm_alg_dense { dense_alg(&call, temp_buffer) } else { default_alg(&call) }
}
