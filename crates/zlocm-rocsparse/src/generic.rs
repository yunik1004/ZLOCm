//! The generic API's dense conversions (sparse to dense and dense to sparse) on `cu/generic.cu`, and what the generic
//! products (`spmv`, `spmm`, `sddmm`) and conversions share: data types, scalars, matrix views and their precision
//! tables. A sparse matrix of any format can be expanded into the coordinates of its stored values ("slots", numbered
//! as its values array; padding has row -1).

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    sparse_to_dense => [rocsparse_sparse_to_dense],
    dense_to_sparse => [rocsparse_dense_to_sparse],
);

/// Bytes of a value of data type `dt`; `INVALID_VALUE` for no data type.
pub fn dsize(dt: rocsparse_datatype) -> Result<usize> {
    Ok(match dt {
        rocsparse_datatype_f16_r | rocsparse_datatype_bf16_r => 2,
        rocsparse_datatype_f32_r | rocsparse_datatype_i32_r | rocsparse_datatype_u32_r => 4,
        rocsparse_datatype_f64_r | rocsparse_datatype_f32_c => 8,
        rocsparse_datatype_f64_c => 16,
        rocsparse_datatype_i8_r | rocsparse_datatype_u8_r => 1,
        _ => return Err(INVALID_VALUE),
    })
}

/// Bytes of an index of type `it`.
pub fn isize_of(it: rocsparse_indextype) -> usize {
    if it == rocsparse_indextype_::rocsparse_indextype_i64 { 8 } else { 4 }
}

/// Whether `dt` is a data type.
pub fn valid_dt(dt: rocsparse_datatype) -> bool {
    dsize(dt).is_ok()
}

/// Whether `op` is an operation.
pub fn valid_op(op: rocsparse_operation) -> bool {
    (rocsparse_operation_none..=rocsparse_operation_conjugate_transpose).contains(&op)
}

/// `p` advanced by `n` elements of `size` bytes.
pub(crate) fn off(p: *mut c_void, n: i64, size: usize) -> *mut c_void {
    p.cast::<u8>().wrapping_add(n as usize * size).cast()
}

/// A half precision number's value.
fn f16_value(h: u16) -> f64 {
    let (s, e, m) = ((h >> 15) as i32, ((h >> 10) & 0x1f) as i32, (h & 0x3ff) as f64);
    let v = match e {
        0 => m * 2f64.powi(-24),
        31 => {
            if m == 0.0 {
                f64::INFINITY
            } else {
                f64::NAN
            }
        }
        _ => (1.0 + m / 1024.0) * 2f64.powi(e - 15),
    };
    if s == 1 { -v } else { v }
}

/// Values of data type `dt` (`n` of them in `bytes`) as (real, imaginary) pairs.
pub fn decode(bytes: &[u8], dt: rocsparse_datatype) -> Vec<[f64; 2]> {
    let size = dsize(dt).unwrap_or(1);
    bytes
        .chunks_exact(size)
        .map(|b| {
            let f = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as f64;
            let d = |i: usize| f64::from_le_bytes(b[i..i + 8].try_into().unwrap());
            match dt {
                rocsparse_datatype_f16_r => [f16_value(u16::from_le_bytes([b[0], b[1]])), 0.0],
                rocsparse_datatype_bf16_r => {
                    [f32::from_bits((u16::from_le_bytes([b[0], b[1]]) as u32) << 16) as f64, 0.0]
                }
                rocsparse_datatype_f32_r => [f(0), 0.0],
                rocsparse_datatype_f64_r => [d(0), 0.0],
                rocsparse_datatype_f32_c => [f(0), f(4)],
                rocsparse_datatype_f64_c => [d(0), d(8)],
                rocsparse_datatype_i8_r => [b[0] as i8 as f64, 0.0],
                rocsparse_datatype_u8_r => [b[0] as f64, 0.0],
                rocsparse_datatype_i32_r => [i32::from_le_bytes(b[..4].try_into().unwrap()) as f64, 0.0],
                rocsparse_datatype_u32_r => [u32::from_le_bytes(b[..4].try_into().unwrap()) as f64, 0.0],
                _ => [0.0, 0.0],
            }
        })
        .collect()
}

/// A scalar for a kernel (`Sc` of `cu/generic.cu`): read through `p` (of data type `dt`) on the device, else `v`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Sc {
    p: *const c_void,
    dt: i64,
    v: [f64; 2],
}

impl Sc {
    /// The scalar argument `p` of data type `dt`: kept as a device pointer in device pointer mode, read now in host
    /// mode. `INVALID_POINTER` when null.
    pub fn of(h: &Handle, p: *const c_void, dt: rocsparse_datatype) -> Result<Sc> {
        ptr!(p);
        if h.device_scalars() {
            return Ok(Sc { p, dt: dt as i64, v: [0.0; 2] });
        }
        let size = dsize(dt)?;
        // SAFETY: a host scalar of data type `dt`, the API's contract.
        let bytes = unsafe { std::slice::from_raw_parts(p.cast::<u8>(), size) };
        Ok(Sc { p: std::ptr::null(), dt: dt as i64, v: decode(bytes, dt)[0] })
    }

    pub fn value(re: f64) -> Sc {
        Sc { p: std::ptr::null(), dt: 0, v: [re, 0.0] }
    }

    /// The scalar as data type `dt` at `dst` (device memory of at least 16 bytes), converted on the device.
    pub fn cast_to(&self, h: &Handle, dt: rocsparse_datatype, dst: *mut c_void) -> Result {
        let one = zlocm_kernels::Shape { grid: (1, 1, 1), block: (1, 1, 1), shared: 0 };
        let dt = dt as i32;
        // SAFETY: the scalar is `dt`'s device memory or a value; `dst` holds 16 bytes, the caller's.
        unsafe { h.launch_shape(&crate::kernels::generic, "cast_scalar", one, &zlocm_kernels::args![*self, dt, dst]) }
    }

    /// The value on the host (waiting for the stream in device mode).
    pub fn host(&self, h: &Handle) -> Result<[f64; 2]> {
        if self.p.is_null() {
            return Ok(self.v);
        }
        let dt = self.dt as rocsparse_datatype;
        let bytes = download(h.stream, self.p.cast::<u8>(), dsize(dt)?)?;
        Ok(decode(&bytes, dt)[0])
    }
}

/// A sparse matrix as its descriptor describes it, for the kernels (`View` of `cu/generic.cu`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub fmt: i32,
    pub rtype: i32,
    pub ctype: i32,
    pub vtype: i32,
    pub rows: i64,
    pub cols: i64,
    pub nnz: i64,
    pub row: *const c_void,
    pub col: *const c_void,
    pub ind: *const c_void,
    pub val: *const c_void,
    pub base: i64,
    pub bd: i64,
    pub dircol: i64,
    pub ell_w: i64,
    pub ell_cols: i64,
    pub slice: i64,
}

impl View {
    /// Batch `b` of `m`: its arrays advanced by the batch strides.
    pub fn of(m: &SpMat, b: i64) -> Self {
        let (rs, cs, vs) = (isize_of(m.row_type), isize_of(m.col_type), dsize(m.data_type).unwrap_or(1));
        let (mut row, mut col, mut ind, mut val) = (m.row, m.col, m.ind, m.val);
        if b > 0 {
            match m.format {
                rocsparse_format_coo => {
                    (row, col, val) = (
                        off(row, b * m.batch_stride, rs),
                        off(col, b * m.batch_stride, cs),
                        off(val, b * m.batch_stride, vs),
                    );
                }
                // The interleaved (row, column) pairs advance two indices per value, as rocSPARSE's batched
                // COO-AoS kernels take them.
                rocsparse_format_coo_aos => {
                    (ind, val) = (off(ind, 2 * b * m.batch_stride, rs), off(val, b * m.batch_stride, vs));
                }
                rocsparse_format_csc => {
                    let (o, c) = (m.offsets_batch_stride, m.columns_values_batch_stride);
                    (row, col, val) = (off(row, b * c, rs), off(col, b * o, cs), off(val, b * c, vs));
                }
                _ => {
                    let (o, c) = (m.offsets_batch_stride, m.columns_values_batch_stride);
                    (row, col, val) = (off(row, b * o, rs), off(col, b * c, cs), off(val, b * c, vs));
                }
            }
        }
        View {
            fmt: m.format as i32,
            rtype: m.row_type as i32,
            ctype: m.col_type as i32,
            vtype: m.data_type as i32,
            rows: m.rows,
            cols: m.cols,
            nnz: m.nnz,
            row,
            col,
            ind,
            val,
            base: m.base as i64,
            bd: m.block_dim.max(1),
            dircol: (m.block_dir == rocsparse_direction_::rocsparse_direction_column) as i64,
            ell_w: m.ell_width,
            ell_cols: m.ell_cols,
            slice: m.sell_slice_size.max(1),
        }
    }
}

/// C = alpha tmp + beta C for an `m` x `n` dense C (`tmp` absent: alpha 0).
#[allow(clippy::too_many_arguments)]
pub(crate) fn axpby_out(
    h: &Handle,
    m: i64,
    n: i64,
    tmp: *const c_void,
    alpha: Sc,
    c: *mut c_void,
    ct: rocsparse_datatype,
    ld: i64,
    row_major: bool,
    beta: Sc,
) -> Result {
    if m * n == 0 {
        return Ok(());
    }
    let (ct, rm) = (ct as i64, row_major as i64);
    // SAFETY: C holds m x n values with leading dimension ld, the API's contract; tmp holds m x n when given.
    unsafe { h.launch(&kernels::generic, "axpby_out", (m * n) as u64, &args![m, n, tmp, alpha, c, ct, ld, rm, beta]) }
}

/// Zeroes an `m` x `n` dense matrix.
pub fn zero_dense(
    h: &Handle,
    m: i64,
    n: i64,
    c: *mut c_void,
    ct: rocsparse_datatype,
    ld: i64,
    row_major: bool,
) -> Result {
    axpby_out(h, m, n, std::ptr::null(), Sc::value(0.0), c, ct, ld, row_major, Sc::value(0.0))
}

// --- type tables ---

pub(crate) const F16: u32 = rocsparse_datatype_f16_r;
pub(crate) const BF16: u32 = rocsparse_datatype_bf16_r;
pub(crate) const F32: u32 = rocsparse_datatype_f32_r;
pub(crate) const F64: u32 = rocsparse_datatype_f64_r;
pub(crate) const C32: u32 = rocsparse_datatype_f32_c;
pub(crate) const C64: u32 = rocsparse_datatype_f64_c;
/// rocSPARSE's SDDMM precisions (compute, A, B, C).
pub(crate) const SDDMM_TYPES: &[[u32; 4]] = &[
    [F16, F16, F16, F16],
    [C32, C32, C32, C32],
    [F32, BF16, BF16, BF16],
    [F32, BF16, BF16, F32],
    [F32, F16, F16, F16],
    [F32, F16, F16, F32],
    [F32, F32, F32, F32],
    [C64, C64, C64, C64],
    [F64, F64, F64, F64],
];

/// `INVALID_VALUE` unless `t` is in `table` (rocSPARSE's "invalid precision configuration").
pub(crate) fn precision(table: &[[u32; 4]], t: [u32; 4]) -> Result {
    ensure!(table.contains(&t), INVALID_VALUE);
    Ok(())
}

pub(crate) fn row_major(order: rocsparse_order) -> bool {
    order == rocsparse_order_::rocsparse_order_row
}

// --- dense conversions ---

/// `INVALID_VALUE` unless (offsets, indices, values) types are a precision the conversions support.
fn conversion_types(i: u32, j: u32, t: u32) -> Result {
    use rocsparse_indextype_::*;
    let idx = matches!(
        (i, j),
        (rocsparse_indextype_i32, rocsparse_indextype_i32)
            | (rocsparse_indextype_i64, rocsparse_indextype_i32)
            | (rocsparse_indextype_i64, rocsparse_indextype_i64)
    );
    ensure!(idx && matches!(t, F16 | BF16 | F32 | F64 | C32 | C64), INVALID_VALUE);
    Ok(())
}

/// The (offsets, indices) types of `m` as the conversions name them.
fn ij(m: &SpMat) -> (u32, u32) {
    if m.format == rocsparse_format_csc { (m.col_type, m.row_type) } else { (m.row_type, m.col_type) }
}

unsafe fn sparse_to_dense(
    handle: rocsparse_handle,
    mat_a: rocsparse_const_spmat_descr,
    mat_b: rocsparse_dnmat_descr,
    alg: rocsparse_sparse_to_dense_alg,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: descriptors, the API's contract.
    let a = unsafe { SpMat::get(mat_a) }?;
    // SAFETY: as above.
    let b = unsafe { DnMat::get(mat_b) }?;
    ensure!(alg == 0, INVALID_VALUE);
    ensure!(!(buffer_size.is_null() && temp_buffer.is_null()), INVALID_POINTER);
    // rocSPARSE converts the first matrix of a batch (rocsparse_sparse_to_dense.cpp of ROCm 7.2.4 reads no batch).
    let (i, j) = ij(a);
    conversion_types(i, j, a.data_type)?;
    if temp_buffer.is_null() {
        // "We do not need a buffer" (rocsparse_sparse_to_dense.cpp:75-81 of ROCm 7.2.4): 4 bytes, left unused.
        // SAFETY: not null, checked above.
        unsafe { buffer_size.write(4) };
        return Ok(());
    }
    let fmt = a.format;
    ensure!(matches!(fmt, rocsparse_format_coo | rocsparse_format_csr | rocsparse_format_csc), NOT_IMPLEMENTED);
    let rm = row_major(b.order);
    zero_dense(h, b.rows, b.cols, b.values, b.data_type, b.ld, rm)?;
    let v = View::of(a, 0);
    let threads = match fmt {
        rocsparse_format_coo => a.nnz,
        rocsparse_format_csr => a.rows,
        _ => a.cols,
    };
    if threads > 0 {
        let (dp, dt, ld, rm) = (b.values, b.data_type as i64, b.ld, rm as i64);
        // SAFETY: A's arrays hold its entries, which lie in B, the API's contract.
        unsafe { h.launch(&kernels::generic, "to_dense", threads as u64, &args![v, dp, dt, ld, rm]) }?;
    }
    Ok(())
}

/// The nonzeros of each line (rows, or columns when `by_col`) of the dense `a`, to `cnt` (index type `ct`) on the
/// device.
fn dense_counts(h: &Handle, a: &DnMat, by_col: bool, cnt: *mut c_void, ct: rocsparse_indextype) -> Result {
    let lines = if by_col { a.cols } else { a.rows };
    let (m, n, d, dt, ld, rm, bc, ct) =
        (a.rows, a.cols, a.values, a.data_type as i64, a.ld, row_major(a.order) as i64, by_col as i64, ct as i64);
    if lines > 0 {
        // SAFETY: `a` holds its entries, the API's contract; cnt holds `lines`.
        unsafe { h.launch(&kernels::generic, "dense_count", lines as u64, &args![m, n, d, dt, ld, rm, bc, cnt, ct]) }?;
    }
    Ok(())
}

/// Writes integers `v` as index type `it` at `dst`.
pub fn upload_idx(h: &Handle, dst: *mut c_void, it: rocsparse_indextype, v: &[i64]) -> Result {
    if v.is_empty() {
        return Ok(());
    }
    ptr!(dst);
    if it == rocsparse_indextype_::rocsparse_indextype_i64 {
        upload(h.stream, dst.cast::<i64>(), v)
    } else {
        ensure!(v.iter().all(|&x| x >= i32::MIN as i64 && x <= i32::MAX as i64), INVALID_SIZE);
        upload(h.stream, dst.cast::<i32>(), &v.iter().map(|&x| x as i32).collect::<Vec<_>>())
    }
}

unsafe fn dense_to_sparse(
    handle: rocsparse_handle,
    mat_a: rocsparse_const_dnmat_descr,
    mat_b: rocsparse_spmat_descr,
    alg: rocsparse_dense_to_sparse_alg,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: descriptors, the API's contract.
    let a = unsafe { DnMat::get(mat_a) }?;
    // SAFETY: as above.
    let b = unsafe { SpMat::get(mat_b) }?;
    ensure!(alg == 0, INVALID_VALUE);
    ensure!(!(buffer_size.is_null() && temp_buffer.is_null()), INVALID_POINTER);
    let (i, j) = ij(b);
    conversion_types(i, j, b.data_type)?;
    // rocSPARSE converts to COO, CSR and CSC, the first matrix of a batch; for any other format the size stage
    // writes nothing and the others are not implemented (rocsparse_dense_to_sparse.cpp:74-195 of ROCm 7.2.4).
    let fmt = b.format;
    let known = matches!(fmt, rocsparse_format_coo | rocsparse_format_csr | rocsparse_format_csc);
    let by_col = fmt == rocsparse_format_csc;
    let lines = if by_col { a.cols } else { a.rows };
    // The buffer: each line's nonzeros, of the offsets' type I.
    let isz = isize_of(i);
    if temp_buffer.is_null() {
        if known {
            // SAFETY: not null, checked above.
            unsafe { buffer_size.write(isz * lines as usize) };
        }
        return Ok(());
    }
    ensure!(known, NOT_IMPLEMENTED);
    if buffer_size.is_null() {
        // The analysis (nnz_impl): the counts into the buffer and their sum into the descriptor, through an `I*`
        // (32-bit offsets write its low half), read to the host as rocSPARSE's does.
        dense_counts(h, a, by_col, temp_buffer, i)?;
        let nnz: i64 = if lines == 0 {
            0
        } else if i == rocsparse_indextype_::rocsparse_indextype_i64 {
            download(h.stream, temp_buffer.cast::<i64>(), lines as usize)?.into_iter().sum()
        } else {
            download(h.stream, temp_buffer.cast::<i32>(), lines as usize)?.into_iter().map(i64::from).sum()
        };
        b.nnz = if isz == 8 { nnz } else { (b.nnz & !0xffff_ffff) | (nnz as u32 as i64) };
        return Ok(());
    }
    // The compute (dense2csx_impl): the offsets from the buffer's counts, into B's offsets for CSR and CSC, and for
    // COO into device memory allocated for the call, as rocSPARSE's dense2coo_template allocates them.
    let base = b.base as i64;
    let tmp;
    let (off, ot, obase, maj, majt, mnr, mnrt) = match fmt {
        rocsparse_format_csr => (b.row, b.row_type, base, std::ptr::null_mut(), 0, b.col, b.col_type),
        rocsparse_format_csc => (b.col, b.col_type, base, std::ptr::null_mut(), 0, b.row, b.row_type),
        _ => {
            tmp = DevMem::new(h.stream, isz * (lines as usize + 1))?;
            (tmp.as_ptr::<c_void>(), i, 0, b.row, b.row_type, b.col, b.col_type)
        }
    };
    ptr!(off);
    let (cnt, ct, otl) = (temp_buffer.cast_const(), i as i64, ot as i64);
    let one = zlocm_kernels::Shape { grid: (1, 1, 1), block: (1024, 1, 1), shared: 0 };
    // SAFETY: the buffer holds the counts of every line and `off` one more offset, the API's contract.
    unsafe { h.launch_shape(&kernels::generic, "dense_offsets", one, &args![lines, cnt, ct, off, otl, obase]) }?;
    if lines > 0 {
        let rm = row_major(a.order);
        let (m, n, d, dt, ld, rmi, bc) = (a.rows, a.cols, a.values, a.data_type as i64, a.ld, rm as i64, by_col as i64);
        let (offc, majt, mnrt, val, vt) = (off.cast_const(), majt as i64, mnrt as i64, b.val, b.data_type as i64);
        // SAFETY: B holds the nonzeros the counts give, the API's contract; off holds the offsets of every line.
        unsafe {
            h.launch(
                &kernels::generic,
                "dense_fill",
                lines as u64,
                &args![m, n, d, dt, ld, rmi, bc, offc, otl, obase, maj, majt, mnr, mnrt, val, vt, base],
            )
        }?;
    }
    Ok(())
}
