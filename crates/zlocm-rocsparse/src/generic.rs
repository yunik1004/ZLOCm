//! The generic API's products and dense conversions: SpMV (and its version 2 with a descriptor), SpMM, SDDMM,
//! sparse to dense and dense to sparse, on `cu/generic.cu`. A sparse matrix of any format is expanded into the
//! coordinates of its stored values ("slots", numbered as its values array; padding has row -1), on which every
//! operation works; values of any data type are computed in double precision complex numbers.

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
    spmv => [rocsparse_spmv],
    create_spmv_descr => [rocsparse_create_spmv_descr],
    destroy_spmv_descr => [rocsparse_destroy_spmv_descr],
    spmv_set_input => [rocsparse_spmv_set_input],
    v2_spmv_buffer_size => [rocsparse_v2_spmv_buffer_size],
    v2_spmv => [rocsparse_v2_spmv],
    spmm => [rocsparse_spmm],
    sddmm_buffer_size => [rocsparse_sddmm_buffer_size],
    sddmm_preprocess => [rocsparse_sddmm_preprocess],
    sddmm => [rocsparse_sddmm],
    sparse_to_dense => [rocsparse_sparse_to_dense],
    dense_to_sparse => [rocsparse_dense_to_sparse],
);

/// The buffer size the generic functions ask for (they allocate their workspaces themselves).
pub const BUFFER: usize = 4;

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

fn is_complex(dt: rocsparse_datatype) -> bool {
    dt == rocsparse_datatype_f32_c || dt == rocsparse_datatype_f64_c
}

/// `p` advanced by `n` elements of `size` bytes.
fn off(p: *mut c_void, n: i64, size: usize) -> *mut c_void {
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
        let (mut row, mut col, mut val) = (m.row, m.col, m.val);
        if b > 0 {
            match m.format {
                rocsparse_format_coo | rocsparse_format_coo_aos => {
                    (row, col, val) = (
                        off(row, b * m.batch_stride, rs),
                        off(col, b * m.batch_stride, cs),
                        off(val, b * m.batch_stride, vs),
                    );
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
            ind: m.ind,
            val,
            base: m.base as i64,
            bd: m.block_dim.max(1),
            dircol: (m.block_dir == rocsparse_direction_::rocsparse_direction_column) as i64,
            ell_w: m.ell_width,
            ell_cols: m.ell_cols,
            slice: m.sell_slice_size.max(1),
        }
    }

    /// The number of slots (entries of the values array).
    pub fn slots(&self) -> i64 {
        match self.fmt as u32 {
            rocsparse_format_ell => self.rows * self.ell_w,
            rocsparse_format_bell => self.rows * self.ell_cols,
            rocsparse_format_bsr => self.nnz * self.bd * self.bd,
            _ => self.nnz,
        }
    }

    /// Rows and columns in elements.
    pub fn dims(&self) -> (i64, i64) {
        if self.fmt as u32 == rocsparse_format_bsr {
            (self.rows * self.bd, self.cols * self.bd)
        } else {
            (self.rows, self.cols)
        }
    }
}

/// A matrix's slots on the device: row and column of each (row -1 for padding), and their number.
pub struct Slots {
    pub row: DevMem,
    pub col: DevMem,
    pub n: i64,
}

impl Slots {
    pub fn of(h: &Handle, v: &View, sell_colval: i64) -> Result<Slots> {
        let n = if v.fmt as u32 == rocsparse_format_sell { sell_colval } else { v.slots() };
        let row = DevMem::new(h.stream, 8 * n.max(1) as usize)?;
        let col = DevMem::new(h.stream, 8 * n.max(1) as usize)?;
        memset(h.stream, row.as_ptr(), 0xff, 8 * n.max(1) as usize)?;
        let (rp, cp) = (row.as_ptr::<i64>(), col.as_ptr::<i64>());
        let threads = n.max(v.rows).max(v.cols) as u64;
        if n > 0 {
            // SAFETY: `v` describes arrays of the sizes its descriptor gives, the API's contract; row and col hold n.
            unsafe { h.launch(&kernels::generic, "expand", threads, &args![*v, rp, cp]) }?;
        }
        Ok(Slots { row, col, n })
    }

    /// The slots on the host: (row, column) of each.
    pub fn host(&self, h: &Handle) -> Result<(Vec<i64>, Vec<i64>)> {
        let n = self.n as usize;
        Ok((download(h.stream, self.row.as_ptr::<i64>(), n)?, download(h.stream, self.col.as_ptr::<i64>(), n)?))
    }
}

/// The slots of a whole matrix descriptor (batch `b`).
pub fn slots_of(h: &Handle, m: &SpMat, b: i64) -> Result<(View, Slots)> {
    let v = View::of(m, b);
    let s = Slots::of(h, &v, m.sell_colval_size)?;
    Ok((v, s))
}

/// C = alpha tmp + beta C for an `m` x `n` dense C (`tmp` absent: alpha 0).
#[allow(clippy::too_many_arguments)]
fn axpby_out(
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

const F16: u32 = rocsparse_datatype_f16_r;
const BF16: u32 = rocsparse_datatype_bf16_r;
const F32: u32 = rocsparse_datatype_f32_r;
const F64: u32 = rocsparse_datatype_f64_r;
const C32: u32 = rocsparse_datatype_f32_c;
const C64: u32 = rocsparse_datatype_f64_c;
const I8: u32 = rocsparse_datatype_i8_r;
const I32: u32 = rocsparse_datatype_i32_r;

/// rocSPARSE's SpMV precisions (compute, A, x, y).
const SPMV_TYPES: &[[u32; 4]] = &[
    [C32, C32, C32, C32],
    [C32, F32, C32, C32],
    [F32, BF16, BF16, BF16],
    [F32, BF16, BF16, F32],
    [F32, F16, F16, F16],
    [F32, F16, F16, F32],
    [F32, F32, F32, F32],
    [F32, I8, I8, F32],
    [C64, C32, C64, C64],
    [C64, C64, C64, C64],
    [C64, F64, C64, C64],
    [F64, F32, F64, F64],
    [F64, F64, F64, F64],
    [I32, I8, I8, I32],
];

/// rocSPARSE's SpMM precisions (compute, A, B, C).
const SPMM_TYPES: &[[u32; 4]] = &[
    [C32, C32, C32, C32],
    [F32, BF16, BF16, BF16],
    [F32, BF16, BF16, F32],
    [F32, F16, F16, F16],
    [F32, F16, F16, F32],
    [F32, F32, F32, F32],
    [F32, I8, I8, F32],
    [C64, C64, C64, C64],
    [F64, F64, F64, F64],
    [I32, I8, I8, I32],
];

/// rocSPARSE's SDDMM precisions (compute, A, B, C).
const SDDMM_TYPES: &[[u32; 4]] = &[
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
fn precision(table: &[[u32; 4]], t: [u32; 4]) -> Result {
    ensure!(table.contains(&t), INVALID_VALUE);
    Ok(())
}

// --- SpMV ---

/// Whether `alg` may compute SpMV with a matrix of `format` (`INVALID_VALUE` otherwise).
fn check_spmv_alg(format: rocsparse_format, alg: rocsparse_spmv_alg) -> Result {
    use rocsparse_spmv_alg_::*;
    let ok = match format {
        rocsparse_format_csr | rocsparse_format_csc => matches!(
            alg,
            rocsparse_spmv_alg_default
                | rocsparse_spmv_alg_csr_rowsplit
                | rocsparse_spmv_alg_csr_adaptive
                | rocsparse_spmv_alg_csr_lrb
                | rocsparse_spmv_alg_csr_nnzsplit
        ),
        rocsparse_format_coo | rocsparse_format_coo_aos => {
            matches!(alg, rocsparse_spmv_alg_default | rocsparse_spmv_alg_coo | rocsparse_spmv_alg_coo_atomic)
        }
        rocsparse_format_ell => matches!(alg, rocsparse_spmv_alg_default | rocsparse_spmv_alg_ell),
        rocsparse_format_sell => matches!(alg, rocsparse_spmv_alg_default | rocsparse_spmv_alg_sell),
        rocsparse_format_bsr => matches!(alg, rocsparse_spmv_alg_default | rocsparse_spmv_alg_bsr),
        _ => false,
    };
    ensure!(ok, INVALID_VALUE);
    Ok(())
}

/// y = alpha op(A) x + beta y in `compute` precision.
#[allow(clippy::too_many_arguments)]
fn run_spmv(h: &Handle, trans: u32, alpha: Sc, a: &SpMat, x: &DnVec, beta: Sc, y: &DnVec, compute: u32) -> Result {
    precision(SPMV_TYPES, [compute, a.data_type, x.data_type, y.data_type])?;
    use rocsparse_matrix_type_::*;
    let mtype = a.descr.mtype;
    ensure!(
        matches!(
            mtype,
            rocsparse_matrix_type_general | rocsparse_matrix_type_symmetric | rocsparse_matrix_type_triangular
        ),
        NOT_IMPLEMENTED
    );
    let (v, s) = slots_of(h, a, 0)?;
    let (m, n) = v.dims();
    if mtype != rocsparse_matrix_type_general {
        ensure!(m == n, INVALID_SIZE);
    }
    if matches!(a.format, rocsparse_format_csr | rocsparse_format_csc) {
        ensure!(a.descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    }
    let ylen = if trans == rocsparse_operation_none { m } else { n };
    let tmp = DevMem::zeroed(h.stream, 16 * ylen.max(1) as usize)?;
    let (rp, cp, tp) = (s.row.as_ptr::<i64>(), s.col.as_ptr::<i64>(), tmp.as_ptr::<c_void>());
    let (vt, xt, n_) = (a.data_type as i64, x.data_type as i64, s.n);
    let tr = (trans != rocsparse_operation_none) as i64;
    let cj = (trans == rocsparse_operation_conjugate_transpose && is_complex(a.data_type)) as i64;
    let sym = (mtype == rocsparse_matrix_type_symmetric) as i64;
    if n_ > 0 {
        let (val, xv) = (v.val, x.values);
        // SAFETY: the slots index A's values and x's entries within their sizes; tmp holds ylen.
        unsafe {
            h.launch(&kernels::generic, "spmv_acc", n_ as u64, &args![n_, rp, cp, val, vt, tr, cj, sym, xv, xt, tp])
        }?;
    }
    axpby_out(h, ylen, 1, tp, alpha, y.values, y.data_type, ylen.max(1), false, beta)
}

#[allow(clippy::too_many_arguments)]
unsafe fn spmv(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    alpha: *const c_void,
    mat: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnvec_descr,
    beta: *const c_void,
    y: rocsparse_dnvec_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spmv_alg,
    stage: rocsparse_spmv_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_spmv_stage_::*;
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(valid_op(trans), INVALID_VALUE);
    ptr!(alpha);
    // SAFETY: descriptors, the API's contract.
    let a = unsafe { SpMat::get(mat) }?;
    // SAFETY: as above.
    let x = unsafe { DnVec::get(x) }?;
    ptr!(beta);
    // SAFETY: as above.
    let y = unsafe { DnVec::get(y) }?;
    ensure!(valid_dt(compute_type), INVALID_VALUE);
    ensure!(alg <= rocsparse_spmv_alg_::rocsparse_spmv_alg_sell, INVALID_VALUE);
    ensure!((rocsparse_spmv_stage_buffer_size..=rocsparse_spmv_stage_compute).contains(&stage), INVALID_VALUE);
    ensure!(!(buffer_size.is_null() && temp_buffer.is_null()), INVALID_POINTER);
    check_spmv_alg(a.format, alg)?;
    ensure!(a.format != rocsparse_format_sell, NOT_IMPLEMENTED);
    match stage {
        rocsparse_spmv_stage_buffer_size => {
            ptr!(buffer_size);
            // SAFETY: checked above.
            unsafe { buffer_size.write(BUFFER) };
            Ok(())
        }
        rocsparse_spmv_stage_preprocess => Ok(()),
        _ => {
            let (al, be) = (Sc::of(h, alpha, compute_type)?, Sc::of(h, beta, compute_type)?);
            run_spmv(h, trans, al, a, x, be, y, compute_type)
        }
    }
}

/// `rocsparse_spmv_descr`: the inputs `rocsparse_spmv_set_input` sets (`u32::MAX` when unset) and the last stage.
pub struct SpmvDescr {
    stage: u32,
    alg: u32,
    op: u32,
    scalar: u32,
    compute: u32,
}

unsafe fn create_spmv_descr(descr: *mut rocsparse_spmv_descr) -> Result {
    ptr!(descr);
    let d = SpmvDescr { stage: u32::MAX, alg: u32::MAX, op: u32::MAX, scalar: u32::MAX, compute: u32::MAX };
    // SAFETY: checked above.
    unsafe { descr.write(boxed(d)) };
    Ok(())
}

unsafe fn destroy_spmv_descr(descr: rocsparse_spmv_descr) -> Result {
    // SAFETY: made by `create_spmv_descr`, the API's contract.
    unsafe { unbox::<SpmvDescr, _>(descr) };
    Ok(())
}

unsafe fn spmv_set_input(
    handle: rocsparse_handle,
    descr: rocsparse_spmv_descr,
    input: rocsparse_spmv_input,
    data: *const c_void,
    size: usize,
    _error: *mut rocsparse_error,
) -> Result {
    use rocsparse_spmv_input_::*;
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<SpmvDescr, _>(descr, INVALID_POINTER) }?;
    ensure!(input <= rocsparse_spmv_input_nnz_use_starting_block_ids, INVALID_VALUE);
    ptr!(data);
    let started = d.stage != u32::MAX;
    let word = |want: usize| -> Result<u32> {
        ensure!(size == want, INVALID_SIZE);
        // SAFETY: `size` bytes, checked.
        Ok(unsafe { data.cast::<u32>().read_unaligned() })
    };
    match input {
        rocsparse_spmv_input_alg => {
            ensure!(!started, INTERNAL_ERROR);
            d.alg = word(4)?;
        }
        rocsparse_spmv_input_operation => {
            ensure!(!started, INTERNAL_ERROR);
            d.op = word(4)?;
        }
        rocsparse_spmv_input_scalar_datatype => d.scalar = word(4)?,
        rocsparse_spmv_input_compute_datatype => d.compute = word(4)?,
        _ => ensure!(size == 1, INVALID_SIZE),
    }
    Ok(())
}

/// The checks of a version 2 SpMV descriptor's inputs.
fn v2_inputs(d: &SpmvDescr) -> Result {
    ensure!(d.alg <= rocsparse_spmv_alg_::rocsparse_spmv_alg_sell, INVALID_VALUE);
    ensure!(valid_op(d.op), INVALID_VALUE);
    ensure!(valid_dt(d.compute), INVALID_VALUE);
    ensure!(valid_dt(d.scalar), INVALID_VALUE);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn v2_spmv_buffer_size(
    handle: rocsparse_handle,
    descr: rocsparse_spmv_descr,
    mat: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnvec_descr,
    y: rocsparse_const_dnvec_descr,
    stage: rocsparse_v2_spmv_stage,
    buffer_size: *mut usize,
    _error: *mut rocsparse_error,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<SpmvDescr, _>(descr, INVALID_POINTER) }?;
    // SAFETY: as above.
    let a = unsafe { SpMat::get(mat) }?;
    // SAFETY: as above.
    unsafe { DnVec::get(x) }?;
    // SAFETY: as above.
    unsafe { DnVec::get(y) }?;
    ensure!(stage <= rocsparse_v2_spmv_stage_::rocsparse_v2_spmv_stage_compute, INVALID_VALUE);
    ptr!(buffer_size);
    ensure!(a.batch_count == 1, NOT_IMPLEMENTED);
    v2_inputs(d)?;
    // SAFETY: checked above.
    unsafe { buffer_size.write(BUFFER) };
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn v2_spmv(
    handle: rocsparse_handle,
    descr: rocsparse_spmv_descr,
    alpha: *const c_void,
    mat: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnvec_descr,
    beta: *const c_void,
    y: rocsparse_dnvec_descr,
    stage: rocsparse_v2_spmv_stage,
    buffer_size: usize,
    buffer: *mut c_void,
    _error: *mut rocsparse_error,
) -> Result {
    use rocsparse_v2_spmv_stage_::*;
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<SpmvDescr, _>(descr, INVALID_POINTER) }?;
    ptr!(alpha);
    // SAFETY: as above.
    let a = unsafe { SpMat::get(mat) }?;
    // SAFETY: as above.
    let x = unsafe { DnVec::get(x) }?;
    ptr!(beta);
    // SAFETY: as above.
    let y = unsafe { DnVec::get(y) }?;
    ensure!(stage <= rocsparse_v2_spmv_stage_compute, INVALID_VALUE);
    ensure!(!(buffer_size == 0 && !buffer.is_null()), INVALID_SIZE);
    ensure!(!(buffer.is_null() && buffer_size > 0), INVALID_POINTER);
    ensure!(a.batch_count == 1, NOT_IMPLEMENTED);
    v2_inputs(d)?;
    match stage {
        rocsparse_v2_spmv_stage_analysis => ensure!(d.stage == u32::MAX, INVALID_VALUE),
        _ => ensure!(d.stage != u32::MAX, INVALID_VALUE),
    }
    ensure!(a.format != rocsparse_format_bell, NOT_IMPLEMENTED);
    check_spmv_alg(a.format, d.alg)?;
    if stage == rocsparse_v2_spmv_stage_compute {
        let (al, be) = (Sc::of(h, alpha, d.scalar)?, Sc::of(h, beta, d.scalar)?);
        run_spmv(h, d.op, al, a, x, be, y, d.compute)?;
    }
    d.stage = stage;
    Ok(())
}

// --- SpMM ---

/// Whether `alg` may compute SpMM with a matrix of `format`.
fn check_spmm_alg(format: rocsparse_format, alg: rocsparse_spmm_alg) -> Result {
    use rocsparse_spmm_alg_::*;
    let ok = match format {
        rocsparse_format_csr | rocsparse_format_csc => matches!(
            alg,
            rocsparse_spmm_alg_default
                | rocsparse_spmm_alg_csr
                | rocsparse_spmm_alg_csr_row_split
                | rocsparse_spmm_alg_csr_merge
                | rocsparse_spmm_alg_csr_merge_path
        ),
        rocsparse_format_coo => matches!(
            alg,
            rocsparse_spmm_alg_default
                | rocsparse_spmm_alg_coo_segmented
                | rocsparse_spmm_alg_coo_atomic
                | rocsparse_spmm_alg_coo_segmented_atomic
        ),
        rocsparse_format_bell => matches!(alg, rocsparse_spmm_alg_default | rocsparse_spmm_alg_bell),
        rocsparse_format_bsr => matches!(alg, rocsparse_spmm_alg_default | rocsparse_spmm_alg_bsr),
        rocsparse_format_coo_aos | rocsparse_format_ell | rocsparse_format_sell => return Err(NOT_IMPLEMENTED),
        _ => false,
    };
    ensure!(ok, INVALID_VALUE);
    Ok(())
}

/// Whether the leading dimension `ld` of a dense matrix of `rows` x `cols` in `order` is valid.
fn ld_ok(ld: i64, rows: i64, cols: i64, order: rocsparse_order) -> bool {
    ld >= if order == rocsparse_order_::rocsparse_order_column { rows } else { cols }.max(1)
}

fn row_major(order: rocsparse_order) -> bool {
    order == rocsparse_order_::rocsparse_order_row
}

/// The batch of `count` that goes with batch `b` of the result (one batch broadcast to all).
fn batch(count: i64, b: i64) -> i64 {
    if count > 1 { b } else { 0 }
}

#[allow(clippy::too_many_arguments)]
unsafe fn spmm(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    alpha: *const c_void,
    mat_a: rocsparse_const_spmat_descr,
    mat_b: rocsparse_const_dnmat_descr,
    beta: *const c_void,
    mat_c: rocsparse_dnmat_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spmm_alg,
    stage: rocsparse_spmm_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_spmm_stage_::*;
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(valid_op(trans_a) && valid_op(trans_b), INVALID_VALUE);
    ptr!(alpha);
    // SAFETY: descriptors, the API's contract.
    let a = unsafe { SpMat::get(mat_a) }?;
    // SAFETY: as above.
    let b = unsafe { DnMat::get(mat_b) }?;
    ptr!(beta);
    // SAFETY: as above.
    let c = unsafe { DnMat::get(mat_c) }?;
    ensure!(valid_dt(compute_type), INVALID_VALUE);
    ensure!(alg <= rocsparse_spmm_alg_::rocsparse_spmm_alg_csr_merge_path, INVALID_VALUE);
    ensure!((rocsparse_spmm_stage_buffer_size..=rocsparse_spmm_stage_compute).contains(&stage), INVALID_VALUE);
    ensure!(!(buffer_size.is_null() && temp_buffer.is_null()), INVALID_POINTER);
    if stage == rocsparse_spmm_stage_buffer_size {
        ptr!(buffer_size);
    }
    if a.format == rocsparse_format_bsr {
        ensure!(a.batch_count == 1 && b.batch_count == 1 && c.batch_count == 1, NOT_IMPLEMENTED);
    }
    check_spmm_alg(a.format, alg)?;
    ensure!(a.descr.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
    precision(SPMM_TYPES, [compute_type, a.data_type, b.data_type, c.data_type])?;
    let (ba, bb, bc) = (a.batch_count, b.batch_count, c.batch_count);
    ensure!((ba == 1 && bb == bc) || (bb == 1 && ba == bc) || (ba == bc && ba == bb), INVALID_VALUE);
    let (m, k) = View::of(a, 0).dims();
    let n = c.cols;
    let none_a = trans_a == rocsparse_operation_none;
    let (crows, inner) = if none_a { (m, k) } else { (k, m) };
    ensure!(ld_ok(c.ld, crows, n, c.order), INVALID_SIZE);
    if trans_b == rocsparse_operation_none {
        ensure!(ld_ok(b.ld, inner, n, b.order), INVALID_SIZE);
    } else {
        ensure!(ld_ok(b.ld, n, inner, b.order), INVALID_SIZE);
    }
    match stage {
        rocsparse_spmm_stage_buffer_size => {
            // SAFETY: checked above.
            unsafe { buffer_size.write(BUFFER) };
            return Ok(());
        }
        rocsparse_spmm_stage_preprocess => return Ok(()),
        _ => {}
    }
    let (al, be) = (Sc::of(h, alpha, compute_type)?, Sc::of(h, beta, compute_type)?);
    let (bs, cs) = (dsize(b.data_type)?, dsize(c.data_type)?);
    let tmp = DevMem::new(h.stream, 16 * (crows * n).max(1) as usize)?;
    for bi in 0..bc {
        let (v, s) = slots_of(h, a, batch(ba, bi))?;
        memset(h.stream, tmp.as_ptr(), 0, 16 * (crows * n).max(1) as usize)?;
        let bp = off(b.values, batch(bb, bi) * b.batch_stride, bs);
        let cp = off(c.values, bi * c.batch_stride, cs);
        let (rp, colp, tp, nn) = (s.row.as_ptr::<i64>(), s.col.as_ptr::<i64>(), tmp.as_ptr::<c_void>(), s.n);
        if nn > 0 && n > 0 {
            let (val, vt, bt, ldb) = (v.val, a.data_type as i64, b.data_type as i64, b.ld);
            let (rb, ta) = (row_major(b.order) as i64, (!none_a) as i64);
            let ca = (trans_a == rocsparse_operation_conjugate_transpose && is_complex(a.data_type)) as i64;
            let tb = (trans_b != rocsparse_operation_none) as i64;
            let cb = (trans_b == rocsparse_operation_conjugate_transpose && is_complex(b.data_type)) as i64;
            // SAFETY: the slots index A's values; B and tmp hold the sizes checked above.
            unsafe {
                h.launch(
                    &kernels::generic,
                    "spmm_acc",
                    (nn * n) as u64,
                    &args![nn, n, rp, colp, val, vt, ta, ca, bp, bt, ldb, rb, tb, cb, tp],
                )
            }?;
        }
        axpby_out(h, crows, n, tp, al, cp, c.data_type, c.ld, row_major(c.order), be)?;
    }
    Ok(())
}

// --- SDDMM ---

#[allow(clippy::too_many_arguments)]
unsafe fn sddmm_checks<'a>(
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
) -> Result<(&'a Handle, &'a DnMat, &'a DnMat, &'a SpMat)> {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(valid_op(trans_a) && valid_op(trans_b), INVALID_VALUE);
    ptr!(alpha);
    // SAFETY: descriptors, the API's contract.
    let a = unsafe { DnMat::get(mat_a) }?;
    // SAFETY: as above.
    let b = unsafe { DnMat::get(mat_b) }?;
    ptr!(beta);
    // SAFETY: as above.
    let c = unsafe { SpMat::get(mat_c) }?;
    ensure!(valid_dt(compute_type), INVALID_VALUE);
    ensure!(alg <= rocsparse_sddmm_alg_::rocsparse_sddmm_alg_dense, INVALID_VALUE);
    ensure!(trans_a != rocsparse_operation_conjugate_transpose, NOT_IMPLEMENTED);
    ensure!(trans_b != rocsparse_operation_conjugate_transpose, NOT_IMPLEMENTED);
    let (ba, bb, bc) = (a.batch_count, b.batch_count, c.batch_count);
    let combos = (ba == 1 && bb == 1) || (ba == 1 && bb == bc) || (bb == 1 && ba == bc) || (ba == bc && ba == bb);
    ensure!(combos, INVALID_VALUE);
    let batchable = matches!(
        c.format,
        rocsparse_format_csr
            | rocsparse_format_csc
            | rocsparse_format_coo
            | rocsparse_format_coo_aos
            | rocsparse_format_ell
    );
    ensure!(!(bc > 1 && (!batchable || alg != rocsparse_sddmm_alg_::rocsparse_sddmm_alg_default)), NOT_IMPLEMENTED);
    Ok((h, a, b, c))
}

/// The checks that follow the quick return: format and precision.
fn sddmm_format(a: &DnMat, b: &DnMat, c: &SpMat, compute: u32) -> Result {
    match c.format {
        rocsparse_format_coo
        | rocsparse_format_csr
        | rocsparse_format_coo_aos
        | rocsparse_format_csc
        | rocsparse_format_ell => {}
        rocsparse_format_bell | rocsparse_format_bsr | rocsparse_format_sell => return Err(NOT_IMPLEMENTED),
        _ => return Err(INVALID_VALUE),
    }
    precision(SDDMM_TYPES, [compute, a.data_type, b.data_type, c.data_type])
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
    let (_, a, b, c) =
        unsafe { sddmm_checks(handle, trans_a, trans_b, alpha, mat_a, mat_b, beta, mat_c, compute_type, alg) }?;
    ptr!(buffer_size);
    sddmm_format(a, b, c, compute_type)?;
    // SAFETY: checked above.
    unsafe { buffer_size.write(BUFFER) };
    Ok(())
}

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
    let (_, a, b, c) =
        unsafe { sddmm_checks(handle, trans_a, trans_b, alpha, mat_a, mat_b, beta, mat_c, compute_type, alg) }?;
    if c.nnz == 0 {
        return Ok(());
    }
    sddmm_format(a, b, c, compute_type)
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
    _temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let (h, a, b, c) =
        unsafe { sddmm_checks(handle, trans_a, trans_b, alpha, mat_a, mat_b, beta, mat_c, compute_type, alg) }?;
    if c.nnz == 0 {
        return Ok(());
    }
    sddmm_format(a, b, c, compute_type)?;
    let (al, be) = (Sc::of(h, alpha, compute_type)?, Sc::of(h, beta, compute_type)?);
    let kk = if trans_a == rocsparse_operation_none { a.cols } else { a.rows };
    let (asz, bsz) = (dsize(a.data_type)?, dsize(b.data_type)?);
    for bi in 0..c.batch_count {
        let (v, s) = slots_of(h, c, bi)?;
        if s.n == 0 {
            continue;
        }
        let ap = off(a.values, batch(a.batch_count, bi) * a.batch_stride, asz);
        let bp = off(b.values, batch(b.batch_count, bi) * b.batch_stride, bsz);
        let (rp, cp, n) = (s.row.as_ptr::<i64>(), s.col.as_ptr::<i64>(), s.n);
        let (val, vt, at, lda, ra) = (v.val, c.data_type as i64, a.data_type as i64, a.ld, row_major(a.order) as i64);
        let (bt, ldb, rb) = (b.data_type as i64, b.ld, row_major(b.order) as i64);
        let (ta, tb) = ((trans_a != rocsparse_operation_none) as i64, (trans_b != rocsparse_operation_none) as i64);
        // SAFETY: the slots index C's values; A and B hold the entries their descriptors give.
        unsafe {
            h.launch(
                &kernels::generic,
                "sddmm",
                n as u64,
                &args![n, rp, cp, val, vt, kk, ap, at, lda, ra, ta, bp, bt, ldb, rb, tb, al, be],
            )
        }?;
    }
    Ok(())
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
    ensure!(a.batch_count == 1 && b.batch_count == 1, NOT_IMPLEMENTED);
    let (i, j) = ij(a);
    conversion_types(i, j, a.data_type)?;
    if temp_buffer.is_null() {
        // SAFETY: not null, checked above.
        unsafe { buffer_size.write(BUFFER) };
        return Ok(());
    }
    ensure!(matches!(a.format, rocsparse_format_coo | rocsparse_format_csr | rocsparse_format_csc), NOT_IMPLEMENTED);
    let rm = row_major(b.order);
    zero_dense(h, b.rows, b.cols, b.values, b.data_type, b.ld, rm)?;
    let (v, s) = slots_of(h, a, 0)?;
    if s.n > 0 {
        let (n, rp, cp, val, vt) = (s.n, s.row.as_ptr::<i64>(), s.col.as_ptr::<i64>(), v.val, a.data_type as i64);
        let (dp, dt, ld, rm) = (b.values, b.data_type as i64, b.ld, rm as i64);
        // SAFETY: the slots index A's values and lie in B, the API's contract.
        unsafe { h.launch(&kernels::generic, "scatter", n as u64, &args![n, rp, cp, val, vt, dp, dt, ld, rm]) }?;
    }
    Ok(())
}

/// The nonzeros of each line (rows, or columns when `by_col`) of the dense `a`.
fn dense_counts(h: &Handle, a: &DnMat, by_col: bool) -> Result<Vec<i64>> {
    let lines = if by_col { a.cols } else { a.rows };
    let cnt = DevMem::new(h.stream, 8 * lines.max(1) as usize)?;
    let (m, n, d, dt, ld, rm, bc, cp) = (
        a.rows,
        a.cols,
        a.values,
        a.data_type as i64,
        a.ld,
        row_major(a.order) as i64,
        by_col as i64,
        cnt.as_ptr::<i64>(),
    );
    if lines > 0 {
        // SAFETY: `a` holds its entries, the API's contract; cnt holds `lines`.
        unsafe { h.launch(&kernels::generic, "dense_count", lines as u64, &args![m, n, d, dt, ld, rm, bc, cp]) }?;
    }
    download(h.stream, cp, lines as usize)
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
    ensure!(a.batch_count == 1 && b.batch_count == 1, NOT_IMPLEMENTED);
    let (i, j) = ij(b);
    conversion_types(i, j, b.data_type)?;
    let fmt = b.format;
    ensure!(
        matches!(fmt, rocsparse_format_coo | rocsparse_format_csr | rocsparse_format_csc | rocsparse_format_bell),
        NOT_IMPLEMENTED
    );
    let (bd, rm) = (b.block_dim.max(1), row_major(a.order));
    if temp_buffer.is_null() {
        let size = match fmt {
            rocsparse_format_csc => isize_of(i) * a.cols as usize,
            rocsparse_format_bell => 8 * ((b.rows + bd - 1) / bd) as usize,
            _ => isize_of(i) * a.rows as usize,
        };
        // SAFETY: not null, checked above.
        unsafe { buffer_size.write(size.max(BUFFER)) };
        return Ok(());
    }
    let by_col = fmt == rocsparse_format_csc;
    if fmt == rocsparse_format_bell {
        let mb = (a.rows + bd - 1) / bd;
        let cnt = DevMem::new(h.stream, 8 * mb.max(1) as usize)?;
        let (m, n, d, dt, ld, rmi, cp) =
            (a.rows, a.cols, a.values, a.data_type as i64, a.ld, rm as i64, cnt.as_ptr::<i64>());
        if mb > 0 {
            // SAFETY: `a` holds its entries; cnt holds mb.
            unsafe {
                h.launch(&kernels::generic, "dense_bell_count", mb as u64, &args![m, n, bd, d, dt, ld, rmi, cp])
            }?;
        }
        if buffer_size.is_null() {
            let max = download(h.stream, cp, mb as usize)?.into_iter().max().unwrap_or(0);
            b.ell_cols = max * bd;
            return Ok(());
        }
        let ec = b.ell_cols;
        memset(h.stream, b.val, 0, dsize(b.data_type)? * (b.rows * ec).max(0) as usize)?;
        let (ind, it, val, vt, base) = (b.col, b.col_type as i64, b.val, b.data_type as i64, b.base as i64);
        if mb > 0 {
            // SAFETY: B holds the blocked ELL arrays of its ell_cols, the API's contract.
            unsafe {
                h.launch(
                    &kernels::generic,
                    "dense_bell_fill",
                    mb as u64,
                    &args![m, n, bd, d, dt, ld, rmi, ec, ind, it, val, vt, base],
                )
            }?;
        }
        return Ok(());
    }
    let counts = dense_counts(h, a, by_col)?;
    let nnz: i64 = counts.iter().sum();
    if buffer_size.is_null() {
        b.nnz = nnz;
        return Ok(());
    }
    let base = b.base as i64;
    let mut offs = Vec::with_capacity(counts.len() + 1);
    let mut t = 0;
    offs.push(0);
    for c in &counts {
        t += c;
        offs.push(t);
    }
    let (maj, majt, mnr, mnrt) = match fmt {
        rocsparse_format_csr => {
            upload_idx(h, b.row, b.row_type, &offs.iter().map(|o| o + base).collect::<Vec<_>>())?;
            (std::ptr::null_mut(), 0, b.col, b.col_type)
        }
        rocsparse_format_csc => {
            upload_idx(h, b.col, b.col_type, &offs.iter().map(|o| o + base).collect::<Vec<_>>())?;
            (std::ptr::null_mut(), 0, b.row, b.row_type)
        }
        _ => (b.row, b.row_type, b.col, b.col_type),
    };
    let lines = counts.len() as i64;
    if nnz > 0 {
        let o = DevMem::from_slice(h.stream, &offs)?;
        let (m, n, d, dt, ld, rmi, bc, op) =
            (a.rows, a.cols, a.values, a.data_type as i64, a.ld, rm as i64, by_col as i64, o.as_ptr::<i64>());
        let (majt, mnrt, val, vt) = (majt as i64, mnrt as i64, b.val, b.data_type as i64);
        // SAFETY: B holds nnz entries, the API's contract; o holds the offsets of every line.
        unsafe {
            h.launch(
                &kernels::generic,
                "dense_fill",
                lines as u64,
                &args![m, n, d, dt, ld, rmi, bc, op, maj, majt, mnr, mnrt, val, vt, base],
            )
        }?;
    }
    Ok(())
}
