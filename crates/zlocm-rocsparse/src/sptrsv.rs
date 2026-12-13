//! The generic triangular solves: spsv, spsm, spitsv, and sptrsv and sptrsm with their descriptors, over the formats
//! and index types rocSPARSE 7.2.4 takes: CSR and COO with 32- or 64-bit indices (spitsv: CSR), other formats
//! refused as `NOT_IMPLEMENTED`. As rocSPARSE's, each runs the CSR solves of `solve` on the matrix's own index types
//! (COO through the row offsets its info keeps), the analyses kept in the matrix's info (sptrsv's and sptrsm's in
//! the descriptor's, shared with the matrix's under the reuse policy), zero pivots of the indices' type; dense
//! matrices are brought row by row into C or the buffer as rocSPARSE's four spsm cases do.
//!
//! Each entry point is spelled as rocSPARSE's C function and the functions it goes through
//! (rocsparse_spsv.cpp, rocsparse_spsm.cpp, rocsparse_spitsv.cpp, rocsparse_sptrsv.cpp, rocsparse_sptrsm.cpp, the
//! csrsv, coosv, csrsm, coosm and csritsv templates): their argument checks in their order with their indices and
//! conditions, a ROCTX range for each with `ROCSPARSE_ROUTINE_TRACE` (`entry::routine`), and failures traced where
//! they return with `RETURN_IF_ROCSPARSE_ERROR` (`entry::traced`) or with a message (`fail`).
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::entry::{Out, routine, traced, untraced};
use crate::generic::{dsize, valid_dt, valid_op};
use crate::kernels;
use crate::pivot::*;
use crate::solve::{self, Itsv};
use crate::trm::{Idx, Pattern};
use std::ffi::{c_int, c_void};
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    spsv => [rocsparse_spsv]: Traced,
    spsm => [rocsparse_spsm]: Traced,
    spitsv => [rocsparse_spitsv]: Traced,
    create_sptrsv_descr => [rocsparse_create_sptrsv_descr]: Traced,
    destroy_sptrsv_descr => [rocsparse_destroy_sptrsv_descr]: Traced,
    sptrsv_set_input => [rocsparse_sptrsv_set_input]: Traced,
    sptrsv_get_output => [rocsparse_sptrsv_get_output]: Traced,
    sptrsv_buffer_size => [rocsparse_sptrsv_buffer_size]: Traced,
    sptrsv => [rocsparse_sptrsv]: Traced,
    create_sptrsm_descr => [rocsparse_create_sptrsm_descr]: Traced,
    destroy_sptrsm_descr => [rocsparse_destroy_sptrsm_descr]: Traced,
    sptrsm_set_input => [rocsparse_sptrsm_set_input]: Traced,
    sptrsm_get_output => [rocsparse_sptrsm_get_output]: Traced,
    sptrsm_buffer_size => [rocsparse_sptrsm_buffer_size]: Traced,
    sptrsm => [rocsparse_sptrsm]: Traced,
);

/// Calls `$f::<T>` with T the value type of `dt` (`NOT_IMPLEMENTED` for others, which the `*_find` before it
/// refuses).
macro_rules! by_type {
    ($dt:expr, $f:ident($($a:expr),* $(,)?)) => {{
        use rocsparse_datatype_::*;
        match $dt {
            rocsparse_datatype_f32_r => $f::<f32>($($a),*),
            rocsparse_datatype_f64_r => $f::<f64>($($a),*),
            rocsparse_datatype_f32_c => $f::<rocsparse_float_complex>($($a),*),
            rocsparse_datatype_f64_c => $f::<rocsparse_double_complex>($($a),*),
            _ => Err(NOT_IMPLEMENTED),
        }
    }};
}

const I32: rocsparse_indextype = rocsparse_indextype_::rocsparse_indextype_i32;
const I64: rocsparse_indextype = rocsparse_indextype_::rocsparse_indextype_i64;
const NONE: rocsparse_operation = rocsparse_operation_::rocsparse_operation_none;

/// `RETURN_WITH_MESSAGE_IF_ROCSPARSE_ERROR(status, msg)` in the running function: `Err(status)`, traced with the
/// message under the function's name at the caller's place.
#[track_caller]
fn fail<T>(status: Status, msg: &str) -> Result<T> {
    if let Some(f) = crate::entry::function() {
        let at = std::panic::Location::caller();
        crate::debug::error_trace(f, status, msg, at.file(), at.line());
    }
    Err(status)
}

/// Whether a matrix of values of type `t` is solved: the four floating types.
fn solved_type(t: rocsparse_datatype) -> bool {
    use rocsparse_datatype_::*;
    matches!(
        t,
        rocsparse_datatype_f32_r | rocsparse_datatype_f64_r | rocsparse_datatype_f32_c | rocsparse_datatype_f64_c
    )
}

/// rocSPARSE's `enum_utils::to_string` of an index type.
fn it_name(t: rocsparse_indextype) -> &'static str {
    match t {
        rocsparse_indextype_::rocsparse_indextype_u16 => "rocsparse_indextype_u16",
        I32 => "rocsparse_indextype_i32",
        I64 => "rocsparse_indextype_i64",
        _ => "invalid",
    }
}

/// rocSPARSE's `enum_utils::to_string` of a data type.
fn dt_name(t: rocsparse_datatype) -> &'static str {
    use rocsparse_datatype_::*;
    match t {
        rocsparse_datatype_f16_r => "rocsparse_datatype_f16_r",
        rocsparse_datatype_f32_r => "rocsparse_datatype_f32_r",
        rocsparse_datatype_f64_r => "rocsparse_datatype_f64_r",
        rocsparse_datatype_f32_c => "rocsparse_datatype_f32_c",
        rocsparse_datatype_f64_c => "rocsparse_datatype_f64_c",
        rocsparse_datatype_i8_r => "rocsparse_datatype_i8_r",
        rocsparse_datatype_u8_r => "rocsparse_datatype_u8_r",
        rocsparse_datatype_i32_r => "rocsparse_datatype_i32_r",
        rocsparse_datatype_u32_r => "rocsparse_datatype_u32_r",
        rocsparse_datatype_bf16_r => "rocsparse_datatype_bf16_r",
        _ => "invalid",
    }
}

/// The types a solve dispatches on: the matrix's row and column index types and value type.
#[derive(Clone, Copy)]
struct Types {
    i: rocsparse_indextype,
    j: rocsparse_indextype,
    t: rocsparse_datatype,
}

impl Types {
    fn of(a: &SpMat) -> Self {
        Self { i: a.row_type, j: a.col_type, t: a.data_type }
    }
}

/// A `*_find` of csrsv, coosv, csrsm or coosm (`name`): the configurations the step dispatches (CSR offsets and
/// indices of 32 and 32, 64 and 32 or 64 and 64 bits; COO indices of 32 or 64 bits; the four floating types), else
/// `INVALID_VALUE` with rocSPARSE's message.
fn find(name: &'static str, coo: bool, ty: Types) -> Result {
    untraced(name, || {
        let idx =
            if coo { matches!(ty.i, I32 | I64) } else { matches!((ty.i, ty.j), (I32, I32) | (I64, I32) | (I64, I64)) };
        if idx && solved_type(ty.t) {
            return Ok(());
        }
        let (i, t) = (it_name(ty.i), dt_name(ty.t));
        let msg = if coo {
            format!("invalid precision configuration: i_type: {i}, t_type: {t}")
        } else {
            format!("invalid precision configuration: i_type: {i}, j_type: {}, t_type: {t}", it_name(ty.j))
        };
        fail(INVALID_VALUE, &msg)
    })
}

/// An untyped step of the CSR and COO solves (`csrsv_buffer_size`, `coosm_solve`, ...: no range of their own): the
/// step's `*_find`, then its typed template `f`, each failure traced under the step.
fn step(name: &'static str, find_name: &'static str, coo: bool, ty: Types, f: impl FnOnce() -> Result) -> Result {
    untraced(name, || {
        traced(find(find_name, coo, ty))?;
        traced(f())
    })
}

/// The CSR row offsets of a COO matrix, as rocSPARSE's `sorted_coo2csr_info_t` keeps them in the matrix's info:
/// 32-bit when the matrix has fewer than 2^31 - 1 entries, else 64-bit.
struct CooPtr {
    ptr: DevMem,
    i: Idx,
}

const COO_PTR: &str = "coo2csr";

/// The CSR form a generic solve runs on: a CSR matrix as it is, a COO one with the row offsets its info keeps
/// (computed once, at the first analysis: `make`, as `sorted_coo2csr_info_t::calculate` through gcoo2csr and
/// coo2csr_template; at a solve without, `INTERNAL_ERROR` with rocSPARSE's message). `NOT_IMPLEMENTED` for other
/// formats and index types.
fn csr_of(h: &Handle, a: &mut SpMat, make: bool) -> Result<Pattern> {
    use rocsparse_format_::*;
    let (m, nnz, base) = (a.rows, a.nnz, a.base as i64);
    let j = Idx::of(a.col_type)?;
    let (ptr, i) = match a.format {
        rocsparse_format_csr => {
            let i = Idx::of(a.row_type)?;
            ensure!(!(i == Idx::I32 && j == Idx::I64), NOT_IMPLEMENTED);
            (a.row.cast_const(), i)
        }
        rocsparse_format_coo => {
            if let Some(c) = a.info.slot::<CooPtr>(COO_PTR) {
                (c.ptr.as_ptr::<c_void>().cast_const(), c.i)
            } else {
                if !make {
                    return fail(
                        INTERNAL_ERROR,
                        "sorted_coo2csr_info is not available, it looks like the analysis phase of this algorithm \
                         was not previously executed.",
                    );
                }
                let i = if nnz < i32::MAX as i64 { Idx::I32 } else { Idx::I64 };
                let mem = DevMem::new(h.stream, i.size() * (m + 1) as usize)?;
                let (row, p) = (a.row.cast_const(), mem.as_ptr::<c_void>());
                let name = format!("coo_ptr_{}_{}", i.name(), j.name());
                traced(untraced("calculate", || {
                    traced(routine("gcoo2csr", || {
                        traced(routine("coo2csr_template", || {
                            // SAFETY: the row indices hold `nnz` entries, the API's contract; `p` m + 1 offsets.
                            unsafe { h.launch(&kernels::trsv, &name, (m + 1) as u64, &args![m, nnz, row, base, p]) }
                        }))
                    }))
                }))?;
                let c = CooPtr { ptr: mem, i };
                let ptr = c.ptr.as_ptr::<c_void>().cast_const();
                a.info.slots.insert(COO_PTR.into(), std::rc::Rc::new(c));
                (ptr, i)
            }
        }
        _ => return Err(NOT_IMPLEMENTED),
    };
    Ok(Pattern { m, nnz, ptr, ind: a.col.cast_const(), i, j, base })
}

/// What csrsv's and csrsm's templates take of the matrix: its CSR form, values and descriptor.
#[derive(Clone, Copy)]
struct Tri {
    p: Pattern,
    val: *const c_void,
    descr: MatDescr,
}

impl Tri {
    /// A matrix in the CSR form `p`.
    fn of(a: &SpMat, p: Pattern) -> Self {
        Self { p, val: a.val.cast_const(), descr: a.descr }
    }

    /// A matrix in its CSR form (`csr_of`, the row offsets of a COO matrix made when `make`).
    fn csr(h: &Handle, a: &mut SpMat, make: bool) -> Result<Self> {
        let p = csr_of(h, a, make)?;
        Ok(Self::of(a, p))
    }

    /// The CSR form coosv's and coosm's buffer sizes pass on before the row offsets exist: rocSPARSE's stand-in
    /// offsets (`0x4`, never read) of 32 bits when the indices are and the entries fewer than 2^31 - 1, else 64.
    fn coo_stand_in(a: &SpMat) -> Self {
        let i = if a.row_type == I32 && a.nnz < i32::MAX as i64 { Idx::I32 } else { Idx::I64 };
        let ptr = std::ptr::without_provenance(4);
        let p = Pattern { m: a.rows, nnz: a.nnz, ptr, ind: a.col.cast_const(), i, j: i, base: a.base as i64 };
        Self::of(a, p)
    }
}

/// rocSPARSE's matrix flag `analysed`, shared with SpMV: the generic solves analyse a matrix once.
fn analysed(a: &SpMat) -> bool {
    a.analysed
}

fn set_analysed(a: &mut SpMat) {
    a.analysed = true;
}

/// A format the generic solves refuse, traced in the running function: `NOT_IMPLEMENTED` for those rocSPARSE's
/// switch lists, `INVALID_VALUE` for SELL when it is not (`sell_listed`).
#[track_caller]
fn refuse(format: rocsparse_format, sell_listed: bool) -> Result {
    if format == rocsparse_format_::rocsparse_format_sell && !sell_listed {
        traced(Err(INVALID_VALUE))
    } else {
        traced(Err(NOT_IMPLEMENTED))
    }
}

/// The case of spsm and sptrsm (`spsm_get_case`): whether op(B) is stored row by row (B transposed) and whether C
/// is.
fn sm_case(trans_b: rocsparse_operation, b: &DnMat, c: &DnMat) -> (bool, bool) {
    let row = |d: &DnMat| d.order == rocsparse_order_::rocsparse_order_row;
    ((trans_b == NONE) == row(b), row(c))
}

/// The name of the function solving a case (`spsm_solve_T_T`, `_T_NT`, `_NT_T`, `_NT_NT` and sptrsm's).
fn case_name(names: &[&'static str; 4], (bt, ct): (bool, bool)) -> &'static str {
    match (bt, ct) {
        (true, true) => names[0],
        (true, false) => names[1],
        (false, true) => names[2],
        (false, false) => names[3],
    }
}

const SPSM_CASES: [&str; 4] = ["spsm_solve_T_T", "spsm_solve_T_NT", "spsm_solve_NT_T", "spsm_solve_NT_NT"];
const SPTRSM_CASES: [&str; 4] = ["sptrsm_solve_T_T", "sptrsm_solve_T_NT", "sptrsm_solve_NT_T", "sptrsm_solve_NT_NT"];

/// The bytes of the copy of B spsm's and sptrsm's buffer starts with when C is column-major (rounded to 256).
fn copy_bytes(b: &DnMat) -> Result<usize> {
    Ok((dsize(b.data_type)? * (b.rows * b.cols).max(0) as usize).div_ceil(256) * 256)
}

/// The part of spsm's buffer csrsm's analysis and solve use: after the copy of B when C is column-major (a null
/// buffer left null).
fn sm_rest(ct: bool, b: &DnMat, temp: *mut c_void) -> Result<*mut c_void> {
    if ct || temp.is_null() {
        return Ok(temp);
    }
    Ok(temp.wrapping_byte_add(copy_bytes(b)?))
}

/// Copies the stored `B` into `dst` (leading dimension `ldd`) as hipMemcpy2DAsync copies its storage.
fn copy_2d<T: Scalar>(h: &Handle, b: &DnMat, dst: *mut T, ldd: i64) -> Result {
    let (lines, len) =
        if b.order == rocsparse_order_::rocsparse_order_column { (b.cols, b.rows) } else { (b.rows, b.cols) };
    strided_copy(h, lines, len, b.values.cast_const().cast::<T>(), b.ld, dst, ldd)
}

/// rocSPARSE's untyped dense_transpose of `B`'s storage (column-major `rows` x `cols` from `src` with `lds`) into
/// `dst` (`ldd`): dense_transpose_template with alpha one.
fn transpose_2d<T: Scalar>(h: &Handle, rows: i64, cols: i64, src: *const T, lds: i64, dst: *mut T, ldd: i64) -> Result {
    let one = Scal { p: std::ptr::null(), v: T::one() };
    solve::dense_trans(h, rows, cols, one, src, lds, dst, ldd, false)
}

/// The compute stage of spsm and sptrsm in one of their cases (`spsm_solve_T_T`, `_T_NT`, `_NT_T`, `_NT_NT`): op(B)
/// brought row by row into C (op(B) stored row by row, C row-major) or the buffer, solved there in row order by
/// `solve` (the rows, their leading dimension and the rest of the buffer), then transposed into a column-major C.
fn sm_compute<T: Scalar>(
    h: &Handle,
    trans_b: rocsparse_operation,
    b: &DnMat,
    c: &DnMat,
    temp: *mut c_void,
    solve: impl FnOnce(*mut T, i64, *mut c_void) -> Result,
) -> Result {
    let (bt, ct) = sm_case(trans_b, b, c);
    let any = b.rows > 0 && b.cols > 0;
    if any && !ct {
        // rocSPARSE copies into the buffer unchecked.
        ptr!(temp);
    }
    let rest = sm_rest(ct, b, temp)?;
    let copy = temp.cast::<T>();
    let colb = b.order == rocsparse_order_::rocsparse_order_column;
    let (bv, cv) = (b.values.cast_const().cast::<T>(), c.values.cast::<T>());
    // op(B) row by row into C or the copy.
    if any {
        match (bt, ct) {
            (true, true) => copy_2d(h, b, cv, c.ld)?,
            (true, false) => copy_2d(h, b, copy, if colb { b.rows } else { b.cols })?,
            (false, true) if colb => transpose_2d(h, b.rows, b.cols, bv, b.ld, cv, c.ld)?,
            (false, true) => transpose_2d(h, b.cols, b.rows, bv, b.ld, cv, c.ld)?,
            (false, false) if colb => transpose_2d(h, b.rows, b.cols, bv, b.ld, copy, b.cols)?,
            (false, false) => transpose_2d(h, b.cols, b.rows, bv, b.ld, copy, b.rows)?,
        }
    }
    let (x, ldx) = if ct { (cv, c.ld) } else { (copy, c.cols) };
    solve(x, ldx, rest)?;
    if any && !ct {
        match (bt, colb) {
            (true, true) => transpose_2d(h, b.rows, b.cols, copy, b.rows, cv, c.ld)?,
            (true, false) => transpose_2d(h, b.cols, b.rows, copy, b.cols, cv, c.ld)?,
            (false, true) => transpose_2d(h, b.cols, b.rows, copy, b.cols, cv, c.ld)?,
            (false, false) => transpose_2d(h, b.rows, b.cols, copy, b.rows, cv, c.ld)?,
        }
    }
    Ok(())
}

// --- csrsv and coosv ---

/// csrsv's and coosv's checks of the matrix descriptor (argument `ith`): general or triangular, sorted.
fn sv_descr(ith: c_int, descr: &MatDescr) -> Result {
    use rocsparse_matrix_type_::*;
    checkarg!(
        ith,
        descr,
        "(descr->type != rocsparse_matrix_type_general && descr->type != rocsparse_matrix_type_triangular)",
        descr.mtype != rocsparse_matrix_type_general && descr.mtype != rocsparse_matrix_type_triangular,
        NOT_IMPLEMENTED
    );
    checkarg!(
        ith,
        descr,
        "(descr->storage_mode != rocsparse_storage_mode_sorted)",
        descr.storage != rocsparse_storage_mode_::rocsparse_storage_mode_sorted,
        REQUIRES_SORTED_STORAGE
    );
    Ok(())
}

/// csrsv_buffer_size_template: its checks, then `bytes` (0 without rows) into `buffer_size`.
fn csrsv_buffer_size_template(
    trans: rocsparse_operation,
    t: &Tri,
    buffer_size: *mut usize,
    bytes: impl FnOnce() -> usize,
) -> Result {
    routine("csrsv_buffer_size_template", || {
        let (m, nnz, descr) = (t.p.m, t.p.nnz, &t.descr);
        let (csr_val, csr_row_ptr, csr_col_ind) = (t.val, t.p.ptr, t.p.ind);
        checkarg_enum!(1, trans, !valid_op(trans));
        sv_descr(4, descr)?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        checkarg_pointer!(9, buffer_size);
        let n = if m == 0 {
            0
        } else {
            checkarg_array!(5, nnz, csr_val);
            checkarg_array!(6, m, csr_row_ptr);
            checkarg_array!(7, nnz, csr_col_ind);
            bytes()
        };
        // SAFETY: a host pointer, the API's contract.
        unsafe { buffer_size.write(n) };
        Ok(())
    })
}

/// csrsv's buffer size for values of type T.
fn sv_size<T: Scalar>(trans: rocsparse_operation, t: &Tri, buffer_size: *mut usize) -> Result {
    csrsv_buffer_size_template(trans, t, buffer_size, || solve::csrsv_bytes::<T>(t.p.m, t.p.nnz, trans))
}

/// csrsv_analysis_template: its checks, then the analysis `run` (trm_analysis).
fn csrsv_analysis_template(
    trans: rocsparse_operation,
    a: &mut SpMat,
    t: &Tri,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri) -> Result,
) -> Result {
    routine("csrsv_analysis_template", || {
        let (m, nnz, descr) = (t.p.m, t.p.nnz, &t.descr);
        let (csr_val, csr_row_ptr, csr_col_ind) = (t.val, t.p.ptr, t.p.ind);
        checkarg_enum!(1, trans, !valid_op(trans));
        sv_descr(4, descr)?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        if m == 0 {
            return Ok(());
        }
        checkarg_pointer!(11, temp_buffer);
        checkarg_array!(5, nnz, csr_val);
        checkarg_array!(6, m, csr_row_ptr);
        checkarg_array!(7, nnz, csr_col_ind);
        traced(run(a, t))
    })
}

/// csrsv_solve_template: its checks, then the solve `run` with alpha (csrsv_solve_dispatch).
fn csrsv_solve_template<T: Scalar>(
    h: &Handle,
    trans: rocsparse_operation,
    a: &mut SpMat,
    t: &Tri,
    alpha_device_host: *const T,
    x: *const T,
    y: *const T,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri, Scal<T>) -> Result,
) -> Result {
    routine("csrsv_solve_template", || {
        let (m, nnz, descr) = (t.p.m, t.p.nnz, &t.descr);
        let (csr_val, csr_row_ptr, csr_col_ind) = (t.val, t.p.ptr, t.p.ind);
        checkarg_enum!(1, trans, !valid_op(trans));
        sv_descr(5, descr)?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        if m == 0 {
            return Ok(());
        }
        checkarg_array!(10, m, x);
        checkarg_array!(11, m, y);
        checkarg_array!(6, nnz, csr_val);
        checkarg_array!(7, m, csr_row_ptr);
        checkarg_array!(8, nnz, csr_col_ind);
        checkarg_pointer!(13, temp_buffer);
        checkarg_pointer!(4, alpha_device_host);
        let alpha = h.scal(alpha_device_host)?;
        traced(run(a, t, alpha))
    })
}

/// coosv_buffer_size_template: its checks, then csrsv's on rocSPARSE's stand-in row offsets.
fn coosv_buffer_size_template<T: Scalar>(trans: rocsparse_operation, a: &SpMat, buffer_size: *mut usize) -> Result {
    routine("coosv_buffer_size_template", || {
        let (m, nnz, descr) = (a.rows, a.nnz, &a.descr);
        let (coo_val, coo_row_ind, coo_col_ind) = (a.val, a.row, a.col);
        checkarg_enum!(1, trans, !valid_op(trans));
        sv_descr(4, descr)?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        checkarg_pointer!(9, buffer_size);
        if m == 0 {
            // SAFETY: a host pointer, the API's contract.
            unsafe { buffer_size.write(0) };
            return Ok(());
        }
        checkarg_array!(5, nnz, coo_val);
        checkarg_array!(6, nnz, coo_row_ind);
        checkarg_array!(7, nnz, coo_col_ind);
        traced(sv_size::<T>(trans, &Tri::coo_stand_in(a), buffer_size))
    })
}

/// coosv_analysis_template: its checks, the row offsets, then csrsv's analysis.
fn coosv_analysis_template(
    h: &Handle,
    trans: rocsparse_operation,
    a: &mut SpMat,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri) -> Result,
) -> Result {
    routine("coosv_analysis_template", || {
        let (m, nnz, descr) = (a.rows, a.nnz, &a.descr);
        let (coo_val, coo_row_ind, coo_col_ind) = (a.val, a.row, a.col);
        checkarg_enum!(1, trans, !valid_op(trans));
        sv_descr(4, descr)?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        if m == 0 {
            return Ok(());
        }
        checkarg_pointer!(11, temp_buffer);
        checkarg_array!(5, nnz, coo_val);
        checkarg_array!(6, nnz, coo_row_ind);
        checkarg_array!(7, nnz, coo_col_ind);
        let t = Tri::csr(h, a, true)?;
        traced(csrsv_analysis_template(trans, a, &t, temp_buffer, run))
    })
}

/// coosv_solve_template: its checks, the row offsets of the analysis, then csrsv's solve.
fn coosv_solve_template<T: Scalar>(
    h: &Handle,
    trans: rocsparse_operation,
    a: &mut SpMat,
    alpha_device_host: *const T,
    x: *const T,
    y: *const T,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri, Scal<T>) -> Result,
) -> Result {
    routine("coosv_solve_template", || {
        let (m, nnz, descr) = (a.rows, a.nnz, &a.descr);
        let (coo_val, coo_row_ind, coo_col_ind) = (a.val, a.row, a.col);
        checkarg_enum!(1, trans, !valid_op(trans));
        sv_descr(5, descr)?;
        checkarg_size!(2, m);
        checkarg_size!(3, nnz);
        if m == 0 {
            return Ok(());
        }
        checkarg_pointer!(4, alpha_device_host);
        checkarg_pointer!(13, temp_buffer);
        checkarg_array!(10, m, x);
        checkarg_array!(11, m, y);
        checkarg_array!(6, nnz, coo_val);
        checkarg_array!(7, nnz, coo_row_ind);
        checkarg_array!(8, nnz, coo_col_ind);
        let t = Tri::csr(h, a, false)?;
        traced(csrsv_solve_template(h, trans, a, &t, alpha_device_host, x, y, temp_buffer, run))
    })
}

/// The buffer size of csrsv or coosv (by `a`'s format, CSR or COO) for `a`.
fn sv_buffer_size(h: &Handle, trans: rocsparse_operation, a: &mut SpMat, buffer_size: *mut usize) -> Result {
    let (ty, dt) = (Types::of(a), a.data_type);
    if a.format == rocsparse_format_::rocsparse_format_coo {
        traced(step("coosv_buffer_size", "coosv_buffer_size_find", true, ty, || {
            by_type!(dt, coosv_buffer_size_template(trans, a, buffer_size))
        }))
    } else {
        traced(step("csrsv_buffer_size", "csrsv_buffer_size_find", false, ty, || {
            let t = Tri::csr(h, a, false)?;
            by_type!(dt, sv_size(trans, &t, buffer_size))
        }))
    }
}

/// The analysis of csrsv or coosv (by `a`'s format) for `a`, `run` analysing.
fn sv_analysis(
    h: &Handle,
    trans: rocsparse_operation,
    a: &mut SpMat,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri) -> Result,
) -> Result {
    let ty = Types::of(a);
    if a.format == rocsparse_format_::rocsparse_format_coo {
        traced(step("coosv_analysis", "coosv_analysis_find", true, ty, || {
            coosv_analysis_template(h, trans, a, temp_buffer, run)
        }))
    } else {
        traced(step("csrsv_analysis", "csrsv_analysis_find", false, ty, || {
            let t = Tri::csr(h, a, false)?;
            csrsv_analysis_template(trans, a, &t, temp_buffer, run)
        }))
    }
}

/// The solve of csrsv or coosv (by `a`'s format) for values of type T: y = alpha op(A)^-1 x by family `fam`'s
/// analysis in `info` (the matrix's when `None`).
fn sv_solve<T: Scalar>(
    h: &Handle,
    trans: rocsparse_operation,
    a: &mut SpMat,
    info: Option<&mut MatInfo>,
    fam: &'static str,
    alpha: *const c_void,
    x: &DnVec,
    y: &DnVec,
    temp_buffer: *mut c_void,
) -> Result {
    let (alpha, xp, yp) = (alpha.cast::<T>(), x.values.cast_const().cast::<T>(), y.values.cast::<T>());
    let run = move |a: &mut SpMat, t: &Tri, alpha: Scal<T>| {
        let info = match info {
            Some(i) => i,
            None => &mut a.info,
        };
        let val = t.val.cast::<T>();
        solve::sv_solve(h, info, fam, &t.p, val, &t.descr, trans, alpha, xp, 1, yp, temp_buffer)
    };
    if a.format == rocsparse_format_::rocsparse_format_coo {
        coosv_solve_template(h, trans, a, alpha, xp, yp, temp_buffer, run)
    } else {
        let t = Tri::csr(h, a, false)?;
        csrsv_solve_template(h, trans, a, &t, alpha, xp, yp, temp_buffer, run)
    }
}

/// `sv_solve` as the untyped step `csrsv_solve` or `coosv_solve` with its find.
fn sv_solve_step(
    h: &Handle,
    trans: rocsparse_operation,
    a: &mut SpMat,
    info: Option<&mut MatInfo>,
    fam: &'static str,
    alpha: *const c_void,
    x: &DnVec,
    y: &DnVec,
    temp_buffer: *mut c_void,
) -> Result {
    let (ty, dt) = (Types::of(a), a.data_type);
    let (name, find_name, coo) = if a.format == rocsparse_format_::rocsparse_format_coo {
        ("coosv_solve", "coosv_solve_find", true)
    } else {
        ("csrsv_solve", "csrsv_solve_find", false)
    };
    traced(step(name, find_name, coo, ty, || by_type!(dt, sv_solve(h, trans, a, info, fam, alpha, x, y, temp_buffer))))
}

// --- csrsm and coosm ---

/// csrsm_buffer_size_template: csrsm_buffer_size_quickreturn (0 without rows or right-hand sides), then
/// csrsm_buffer_size_core (csrsv's checks for one right-hand side), csrsm's bytes into `buffer_size`.
fn csrsm_buffer_size_template<T: Scalar>(
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    t: &Tri,
    nrhs: i64,
    col: bool,
    buffer_size: *mut usize,
) -> Result {
    untraced("csrsm_buffer_size_template", || {
        let (m, nnz) = (t.p.m, t.p.nnz);
        let quick = routine("csrsm_buffer_size_quickreturn", || {
            let quick = m == 0 || nrhs == 0;
            if quick {
                // SAFETY: a host pointer, the API's contract.
                unsafe { buffer_size.write(0) };
            }
            quick
        });
        if quick {
            return Ok(());
        }
        let bytes = || solve::csrsm_bytes::<T>(m, nrhs, nnz, trans_a, trans_b, col);
        traced(routine("csrsm_buffer_size_core", || {
            if nrhs == 1 {
                return traced(csrsv_buffer_size_template(trans_a, t, buffer_size, bytes));
            }
            // SAFETY: a host pointer, the API's contract.
            unsafe { buffer_size.write(bytes()) };
            Ok(())
        }))
    })
}

/// csrsm_analysis_template: csrsm_analysis_quickreturn, then csrsm_analysis_core: csrsv's analysis for one
/// right-hand side, else the analysis `run` (trm_analysis) unchecked.
fn csrsm_analysis_template(
    trans_a: rocsparse_operation,
    a: &mut SpMat,
    t: &Tri,
    nrhs: i64,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri) -> Result,
) -> Result {
    untraced("csrsm_analysis_template", || {
        if routine("csrsm_analysis_quickreturn", || t.p.m == 0 || nrhs == 0) {
            return Ok(());
        }
        traced(routine("csrsm_analysis_core", || {
            if nrhs == 1 {
                return traced(csrsv_analysis_template(trans_a, a, t, temp_buffer, run));
            }
            // rocSPARSE analyses into the buffer unchecked.
            ptr!(temp_buffer);
            traced(run(a, t))
        }))
    })
}

/// csrsm_solve_template: csrsm_solve_quickreturn, then csrsm_solve_core: for one right-hand side csrsv's solve of
/// B into the y at the buffer's start (its own buffer after it), else csrsm_solve_dispatch; `run` solving.
fn csrsm_solve_template<T: Scalar>(
    h: &Handle,
    trans_a: rocsparse_operation,
    a: &mut SpMat,
    t: &Tri,
    nrhs: i64,
    alpha: *const T,
    b: *const T,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri, Scal<T>) -> Result,
) -> Result {
    untraced("csrsm_solve_template", || {
        if routine("csrsm_solve_quickreturn", || t.p.m == 0 || nrhs == 0) {
            return Ok(());
        }
        traced(routine("csrsm_solve_core", || {
            if nrhs == 1 {
                let y = temp_buffer.cast_const().cast::<T>();
                let rest = if temp_buffer.is_null() {
                    temp_buffer
                } else {
                    temp_buffer.wrapping_byte_add(bytes_of::<T>(t.p.m as usize))
                };
                return traced(csrsv_solve_template(h, trans_a, a, t, alpha, b, y, rest, run));
            }
            traced(routine("csrsm_solve_dispatch", || {
                // rocSPARSE solves in the buffer unchecked.
                ptr!(temp_buffer);
                run(a, t, h.scal(alpha)?)
            }))
        }))
    })
}

/// coosm_buffer_size_template: coosm_buffer_size_quickreturn, then coosm_buffer_size_core: csrsm's on rocSPARSE's
/// stand-in row offsets.
fn coosm_buffer_size_template<T: Scalar>(
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    a: &SpMat,
    nrhs: i64,
    col: bool,
    buffer_size: *mut usize,
) -> Result {
    untraced("coosm_buffer_size_template", || {
        let quick = routine("coosm_buffer_size_quickreturn", || {
            let quick = a.rows == 0 || nrhs == 0;
            if quick {
                // SAFETY: a host pointer, the API's contract.
                unsafe { buffer_size.write(0) };
            }
            quick
        });
        if quick {
            return Ok(());
        }
        traced(routine("coosm_buffer_size_core", || {
            let t = Tri::coo_stand_in(a);
            traced(csrsm_buffer_size_template::<T>(trans_a, trans_b, &t, nrhs, col, buffer_size))
        }))
    })
}

/// coosm_analysis_template: coosm_analysis_quickreturn, then coosm_analysis_core: the row offsets, csrsm's
/// analysis.
fn coosm_analysis_template(
    h: &Handle,
    trans_a: rocsparse_operation,
    a: &mut SpMat,
    nrhs: i64,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri) -> Result,
) -> Result {
    untraced("coosm_analysis_template", || {
        if routine("coosm_analysis_quickreturn", || a.rows == 0 || nrhs == 0) {
            return Ok(());
        }
        traced(routine("coosm_analysis_core", || {
            let t = Tri::csr(h, a, true)?;
            traced(csrsm_analysis_template(trans_a, a, &t, nrhs, temp_buffer, run))
        }))
    })
}

/// coosm_solve_template: coosm_solve_quickreturn, then coosm_solve_core: the row offsets of the analysis, csrsm's
/// solve.
fn coosm_solve_template<T: Scalar>(
    h: &Handle,
    trans_a: rocsparse_operation,
    a: &mut SpMat,
    nrhs: i64,
    alpha: *const T,
    b: *const T,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri, Scal<T>) -> Result,
) -> Result {
    untraced("coosm_solve_template", || {
        if routine("coosm_solve_quickreturn", || a.rows == 0 || nrhs == 0) {
            return Ok(());
        }
        traced(routine("coosm_solve_core", || {
            let t = Tri::csr(h, a, false)?;
            traced(csrsm_solve_template(h, trans_a, a, &t, nrhs, alpha, b, temp_buffer, run))
        }))
    })
}

/// The buffer size of csrsm or coosm (by `a`'s format) for `nrhs` right-hand sides of C's order (`col`).
fn sm_buffer_size(
    h: &Handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    a: &mut SpMat,
    nrhs: i64,
    col: bool,
    buffer_size: *mut usize,
) -> Result {
    let (ty, dt) = (Types::of(a), a.data_type);
    if a.format == rocsparse_format_::rocsparse_format_coo {
        traced(step("coosm_buffer_size", "coosm_buffer_size_find", true, ty, || {
            by_type!(dt, coosm_buffer_size_template(trans_a, trans_b, a, nrhs, col, buffer_size))
        }))
    } else {
        traced(step("csrsm_buffer_size", "csrsm_buffer_size_find", false, ty, || {
            let t = Tri::csr(h, a, false)?;
            by_type!(dt, csrsm_buffer_size_template(trans_a, trans_b, &t, nrhs, col, buffer_size))
        }))
    }
}

/// The analysis of csrsm or coosm (by `a`'s format) for `nrhs` right-hand sides, `run` analysing.
fn sm_analysis(
    h: &Handle,
    trans_a: rocsparse_operation,
    a: &mut SpMat,
    nrhs: i64,
    temp_buffer: *mut c_void,
    run: impl FnOnce(&mut SpMat, &Tri) -> Result,
) -> Result {
    let ty = Types::of(a);
    if a.format == rocsparse_format_::rocsparse_format_coo {
        traced(step("coosm_analysis", "coosm_analysis_find", true, ty, || {
            coosm_analysis_template(h, trans_a, a, nrhs, temp_buffer, run)
        }))
    } else {
        traced(step("csrsm_analysis", "csrsm_analysis_find", false, ty, || {
            let t = Tri::csr(h, a, false)?;
            csrsm_analysis_template(trans_a, a, &t, nrhs, temp_buffer, run)
        }))
    }
}

/// The compute stage of spsm or sptrsm for values of type T, as their case's function (`names`): B brought into
/// row order, solved by csrsm or coosm (by `a`'s format; others refused) with family `fam`'s analysis in `info`
/// (the matrix's when `None`), C written.
fn sm_solve_case<T: Scalar>(
    h: &Handle,
    names: &[&'static str; 4],
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    a: &mut SpMat,
    info: Option<&mut MatInfo>,
    fam: &'static str,
    alpha: *const c_void,
    b: &DnMat,
    c: &DnMat,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_format_::*;
    let (ty, nrhs, alpha) = (Types::of(a), c.cols, alpha.cast::<T>());
    routine(case_name(names, sm_case(trans_b, b, c)), || {
        sm_compute::<T>(h, trans_b, b, c, temp_buffer, |x, ldx, rest| {
            let run = move |a: &mut SpMat, t: &Tri, alpha: Scal<T>| {
                let info = match info {
                    Some(i) => i,
                    None => &mut a.info,
                };
                let val = t.val.cast::<T>();
                solve::sm_solve(h, info, fam, &t.p, val, &t.descr, trans_a, trans_b, false, nrhs, alpha, x, ldx, rest)
            };
            let x = x.cast_const();
            match a.format {
                rocsparse_format_csr => traced(step("csrsm_solve", "csrsm_solve_find", false, ty, || {
                    let t = Tri::csr(h, a, false)?;
                    csrsm_solve_template(h, trans_a, a, &t, nrhs, alpha, x, rest, run)
                })),
                rocsparse_format_coo => traced(step("coosm_solve", "coosm_solve_find", true, ty, || {
                    coosm_solve_template(h, trans_a, a, nrhs, alpha, x, rest, run)
                })),
                _ => traced(Err(NOT_IMPLEMENTED)),
            }
        })
    })
}

/// The compute stage of spsm or sptrsm for a value type no template takes: its case's function refusing the
/// format, or the step's find the types.
fn sm_refuse(names: &[&'static str; 4], trans_b: rocsparse_operation, a: &SpMat, b: &DnMat, c: &DnMat) -> Result {
    use rocsparse_format_::*;
    let ty = Types::of(a);
    routine(case_name(names, sm_case(trans_b, b, c)), || match a.format {
        rocsparse_format_csr => traced(step("csrsm_solve", "csrsm_solve_find", false, ty, || Err(NOT_IMPLEMENTED))),
        rocsparse_format_coo => traced(step("coosm_solve", "coosm_solve_find", true, ty, || Err(NOT_IMPLEMENTED))),
        _ => traced(Err(NOT_IMPLEMENTED)),
    })
}

// --- spsv, spsm, spitsv ---

/// rocsparse_spsv's checks (rocsparse_spsv.cpp), then rocsparse::spsv.
unsafe fn spsv(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    alpha: *const c_void,
    mat: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnvec_descr,
    y: rocsparse_dnvec_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spsv_alg,
    stage: rocsparse_spsv_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_spsv_stage_::*;
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_enum!(1, trans, !valid_op(trans));
    checkarg_pointer!(2, alpha);
    checkarg_pointer!(3, mat);
    checkarg_pointer!(4, x);
    checkarg_pointer!(5, y);
    checkarg_enum!(6, compute_type, !valid_dt(compute_type));
    checkarg_enum!(7, alg, alg != rocsparse_spsv_alg_::rocsparse_spsv_alg_default);
    checkarg_enum!(8, stage, !(rocsparse_spsv_stage_buffer_size..=rocsparse_spsv_stage_compute).contains(&stage));
    if temp_buffer.is_null() {
        checkarg_pointer!(9, buffer_size);
    }
    // SAFETY: the API's contract.
    let (a, xv, yv) = unsafe { (SpMat::get(mat)?, *DnVec::get(x)?, *DnVec::get(y)?) };
    checkarg!(3, mat, "(mat->data_type != compute_type)", a.data_type != compute_type, NOT_IMPLEMENTED);
    checkarg!(4, x, "(x->data_type != compute_type)", xv.data_type != compute_type, NOT_IMPLEMENTED);
    checkarg!(5, y, "(y->data_type != compute_type)", yv.data_type != compute_type, NOT_IMPLEMENTED);
    traced(routine("spsv", || spsv_stage(h, trans, alpha, a, &xv, &yv, stage, buffer_size, temp_buffer)))
}

/// rocsparse::spsv: csrsv or coosv (by the matrix's format, others refused) at the stage, the buffer at least 4
/// bytes, the analysis once per matrix.
fn spsv_stage(
    h: &Handle,
    trans: rocsparse_operation,
    alpha: *const c_void,
    a: &mut SpMat,
    x: &DnVec,
    y: &DnVec,
    stage: rocsparse_spsv_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_format_::*;
    use rocsparse_spsv_stage_::*;
    if !matches!(a.format, rocsparse_format_csr | rocsparse_format_coo) {
        return refuse(a.format, false);
    }
    match stage {
        rocsparse_spsv_stage_buffer_size => {
            sv_buffer_size(h, trans, a, buffer_size)?;
            // SAFETY: a host pointer the buffer size was written to.
            unsafe { buffer_size.write(buffer_size.read().max(4)) };
            Ok(())
        }
        rocsparse_spsv_stage_preprocess => {
            if !analysed(a) {
                let run = |a: &mut SpMat, t: &Tri| {
                    solve::analyse_tri(h, &mut a.info, "csrsv", "csrsv", &t.p, &t.descr, trans, false, temp_buffer)
                };
                sv_analysis(h, trans, a, temp_buffer, run)?;
                set_analysed(a);
            }
            Ok(())
        }
        _ => sv_solve_step(h, trans, a, None, "csrsv", alpha, x, y, temp_buffer),
    }
}

/// rocsparse_spsm's checks (rocsparse_spsm.cpp), then rocsparse::spsm.
#[allow(non_snake_case)] // rocSPARSE's parameter names, which its checks log
unsafe fn spsm(
    handle: rocsparse_handle,
    trans_A: rocsparse_operation,
    trans_B: rocsparse_operation,
    alpha: *const c_void,
    matA: rocsparse_const_spmat_descr,
    matB: rocsparse_const_dnmat_descr,
    matC: rocsparse_dnmat_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spsm_alg,
    stage: rocsparse_spsm_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_spsm_stage_::*;
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_enum!(1, trans_A, !valid_op(trans_A));
    checkarg_enum!(2, trans_B, !valid_op(trans_B));
    checkarg_pointer!(3, alpha);
    checkarg_pointer!(4, matA);
    checkarg_pointer!(5, matB);
    checkarg_pointer!(6, matC);
    checkarg_enum!(7, compute_type, !valid_dt(compute_type));
    // SAFETY: the API's contract.
    let (a, b, c) = unsafe { (SpMat::get(matA)?, *DnMat::get(matB)?, *DnMat::get(matC)?) };
    checkarg!(
        7,
        compute_type,
        "(compute_type != matA->data_type || compute_type != matB->data_type || compute_type != matC->data_type)",
        compute_type != a.data_type || compute_type != b.data_type || compute_type != c.data_type,
        NOT_IMPLEMENTED
    );
    checkarg_enum!(8, alg, alg != rocsparse_spsm_alg_::rocsparse_spsm_alg_default);
    checkarg_enum!(9, stage, !(rocsparse_spsm_stage_buffer_size..=rocsparse_spsm_stage_compute).contains(&stage));
    if stage == rocsparse_spsm_stage_buffer_size {
        checkarg_pointer!(10, buffer_size);
    }
    traced(routine("spsm", || spsm_stage(h, trans_A, trans_B, alpha, a, &b, &c, stage, buffer_size, temp_buffer)))
}

/// rocsparse::spsm: csrsm or coosm (by the matrix's format, others refused) at the stage, after the copy of B the
/// buffer starts with when C is column-major; the analysis once per matrix; the compute stage in its case.
fn spsm_stage(
    h: &Handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    alpha: *const c_void,
    a: &mut SpMat,
    b: &DnMat,
    c: &DnMat,
    stage: rocsparse_spsm_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_format_::*;
    use rocsparse_spsm_stage_::*;
    let (_, ct) = sm_case(trans_b, b, c);
    let tri = matches!(a.format, rocsparse_format_csr | rocsparse_format_coo);
    let nrhs = c.cols;
    match stage {
        rocsparse_spsm_stage_buffer_size => {
            if !tri {
                return refuse(a.format, true);
            }
            let col = c.order == rocsparse_order_::rocsparse_order_column;
            sm_buffer_size(h, trans_a, trans_b, a, nrhs, col, buffer_size)?;
            if !ct {
                // SAFETY: a host pointer the buffer size was written to.
                unsafe { buffer_size.write(buffer_size.read() + copy_bytes(b)?) };
            }
            Ok(())
        }
        rocsparse_spsm_stage_preprocess => {
            let rest = sm_rest(ct, b, temp_buffer)?;
            if !tri {
                return refuse(a.format, true);
            }
            if !analysed(a) {
                let order = if nrhs == 1 { "csrsv" } else { "csrsm" };
                let run = |a: &mut SpMat, t: &Tri| {
                    solve::analyse_tri(h, &mut a.info, "csrsm", order, &t.p, &t.descr, trans_a, false, rest)
                };
                sm_analysis(h, trans_a, a, nrhs, rest, run)?;
                set_analysed(a);
            }
            Ok(())
        }
        _ => {
            let dt = a.data_type;
            if !solved_type(dt) {
                return traced(sm_refuse(&SPSM_CASES, trans_b, a, b, c));
            }
            let cases = &SPSM_CASES;
            traced(by_type!(dt, sm_solve_case(h, cases, trans_a, trans_b, a, None, "csrsm", alpha, b, c, temp_buffer)))
        }
    }
}

/// rocsparse_spitsv's checks (rocsparse_spitsv.cpp), then spitsv_dynamic_dispatch: csritsv on a CSR matrix with
/// 32-bit indices, or 64-bit offsets and 32- or 64-bit indices, of a floating type (`NOT_IMPLEMENTED` for others),
/// on the kernels over its own index types: host_tol and host_history of the real type of the values.
unsafe fn spitsv(
    handle: rocsparse_handle,
    host_nmaxiter: *mut rocsparse_int,
    host_tol: *const c_void,
    host_history: *mut c_void,
    trans: rocsparse_operation,
    alpha: *const c_void,
    mat: rocsparse_spmat_descr,
    x: rocsparse_dnvec_descr,
    y: rocsparse_dnvec_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spitsv_alg,
    stage: rocsparse_spitsv_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_spitsv_stage_::*;
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_pointer!(6, mat);
    checkarg_pointer!(7, x);
    checkarg_pointer!(8, y);
    checkarg_pointer!(5, alpha);
    checkarg_pointer!(1, host_nmaxiter);
    checkarg_enum!(4, trans, !valid_op(trans));
    checkarg_enum!(9, compute_type, !valid_dt(compute_type));
    checkarg_enum!(10, alg, alg != rocsparse_spitsv_alg_::rocsparse_spitsv_alg_default);
    checkarg_enum!(11, stage, !(rocsparse_spitsv_stage_buffer_size..=rocsparse_spitsv_stage_compute).contains(&stage));
    if stage == rocsparse_spitsv_stage_buffer_size {
        checkarg_pointer!(12, buffer_size);
    }
    // SAFETY: the API's contract.
    let (a, xv, yv) = unsafe { (SpMat::get(mat)?, *DnVec::get(x)?, *DnVec::get(y)?) };
    if compute_type != a.data_type || compute_type != xv.data_type || compute_type != yv.data_type {
        return traced(Err(NOT_IMPLEMENTED));
    }
    let it = ItsvCall { nmaxiter: host_nmaxiter, tol: host_tol, history: host_history, trans, alpha, stage };
    traced(routine("spitsv_dynamic_dispatch", || {
        if !solved_type(compute_type) || !matches!((a.row_type, a.col_type), (I32, I32) | (I64, I32) | (I64, I64)) {
            return traced(Err(NOT_IMPLEMENTED));
        }
        traced(routine("spitsv_template", || {
            by_type!(compute_type, spitsv_t(h, it, a, xv, yv, buffer_size, temp_buffer))
        }))
    }))
}

/// What spitsv passes on.
struct ItsvCall {
    nmaxiter: *mut rocsparse_int,
    tol: *const c_void,
    history: *mut c_void,
    trans: rocsparse_operation,
    alpha: *const c_void,
    stage: rocsparse_spitsv_stage,
}

/// spitsv_template: a CSR matrix (others refused), csritsv's template of the stage.
fn spitsv_t<T: Scalar>(
    h: &Handle,
    it: ItsvCall,
    a: &mut SpMat,
    x: DnVec,
    y: DnVec,
    buffer_size: *mut usize,
    temp: *mut c_void,
) -> Result {
    use rocsparse_matrix_type_::*;
    use rocsparse_spitsv_stage_::*;
    if a.format != rocsparse_format_::rocsparse_format_csr {
        return traced(Err(NOT_IMPLEMENTED));
    }
    let d = a.descr;
    let pat = Pattern {
        m: a.rows,
        nnz: a.nnz,
        ptr: a.row.cast_const(),
        ind: a.col.cast_const(),
        i: Idx::of(a.row_type)?,
        j: Idx::of(a.col_type)?,
        base: a.base as i64,
    };
    let m = Itsv { pat, descr: d, val: a.val.cast_const().cast::<T>() };
    match it.stage {
        rocsparse_spitsv_stage_buffer_size => traced(routine("csritsv_buffer_size_template", || {
            // SAFETY: a host pointer, the API's contract.
            unsafe { buffer_size.write(solve::itsv_bytes::<T>(a.rows)) };
            Ok(())
        })),
        rocsparse_spitsv_stage_preprocess => traced(routine("csritsv_analysis_template", || {
            if a.rows == 0 {
                return Ok(());
            }
            traced(routine("csritsv_info_analysis", || {
                let no_entries = a.nnz == 0 && d.diag == rocsparse_diag_type_::rocsparse_diag_type_non_unit;
                if !no_entries
                    && d.mtype != rocsparse_matrix_type_general
                    && d.mtype != rocsparse_matrix_type_triangular
                {
                    return traced(Err(NOT_IMPLEMENTED));
                }
                solve::itsv_analysis(h, &mut a.info, &m, it.trans)
            }))
        })),
        _ => traced(routine("csritsv_solve_ex_template", || {
            if a.rows == 0 {
                return Ok(());
            }
            // rocSPARSE iterates in the buffer unchecked.
            ptr!(temp);
            let alpha = h.scal(it.alpha.cast::<T>())?;
            let tol = (!it.tol.is_null()).then(|| {
                // SAFETY: a host value of the real type, the API's contract.
                unsafe { it.tol.cast::<T::Real>().read() }.re()
            });
            let (hist, xp, yp) =
                (it.history.cast::<T::Real>(), x.values.cast_const().cast::<T>(), y.values.cast::<T>());
            solve::itsv_solve(h, &mut a.info, &m, it.nmaxiter, 0, tol, hist, it.trans, alpha, xp, yp, temp)
        })),
    }
}

// --- sptrsv and sptrsm descriptors ---

/// `rocsparse_sptrsv_descr` and `rocsparse_sptrsm_descr`: the inputs as given (-1 until set; enumerations as their
/// 32-bit values), the stage last run, and the analyses (the matrix's info's when made with the reuse policy, as
/// rocSPARSE shares them).
struct TrDescr {
    stage: i64,
    alg: i64,
    op_a: i64,
    op_x: i64,
    scalar_type: i64,
    compute_type: i64,
    alpha: *const c_void,
    /// The host alpha converted to the compute type, as rocSPARSE's descriptor keeps it.
    local_alpha: [u8; 16],
    policy: i64,
    info: MatInfo,
}

impl TrDescr {
    fn new() -> Self {
        Self {
            stage: -1,
            alg: -1,
            op_a: -1,
            op_x: -1,
            scalar_type: -1,
            compute_type: -1,
            alpha: std::ptr::null(),
            local_alpha: [0; 16],
            policy: -1,
            info: MatInfo::default(),
        }
    }

    /// # Safety
    /// `d` is null or a descriptor `create_sptr*_descr` made and not destroyed.
    unsafe fn get<'a, P>(d: *mut P) -> Result<&'a mut TrDescr> {
        // SAFETY: the caller's.
        unsafe { obj(d, INVALID_POINTER) }
    }
}

/// An enumeration input as rocSPARSE reads it: `-1` for `(enum)-1`.
fn input(v: i64) -> u32 {
    v as u32
}

unsafe fn create_sptrsv_descr(descr: *mut rocsparse_sptrsv_descr) -> Result {
    checkarg_pointer!(0, descr);
    // SAFETY: a host pointer, the API's contract.
    unsafe { descr.write(boxed(TrDescr::new())) };
    Ok(())
}

unsafe fn destroy_sptrsv_descr(descr: rocsparse_sptrsv_descr) -> Result {
    // SAFETY: null or a descriptor `create_sptrsv_descr` made.
    unsafe { unbox::<TrDescr, _>(descr) };
    Ok(())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn rocsparse_sptrsv_descr_create(
    handle: rocsparse_handle,
    descr: *mut rocsparse_sptrsv_descr,
    _error: *mut rocsparse_error,
) -> rocsparse_status {
    crate::entry::call("rocsparse_sptrsv_descr_create", || {
        if handle.is_null() { INVALID_HANDLE } else { unsafe { create_sptrsv_descr(descr) }.out() }
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn rocsparse_sptrsv_descr_destroy(
    handle: rocsparse_handle,
    descr: rocsparse_sptrsv_descr,
    _error: *mut rocsparse_error,
) -> rocsparse_status {
    crate::entry::call("rocsparse_sptrsv_descr_destroy", || {
        if handle.is_null() { INVALID_HANDLE } else { unsafe { destroy_sptrsv_descr(descr) }.out() }
    })
}

unsafe fn create_sptrsm_descr(descr: *mut rocsparse_sptrsm_descr) -> Result {
    checkarg_pointer!(0, descr);
    // SAFETY: a host pointer, the API's contract.
    unsafe { descr.write(boxed(TrDescr::new())) };
    Ok(())
}

unsafe fn destroy_sptrsm_descr(descr: rocsparse_sptrsm_descr) -> Result {
    // SAFETY: null or a descriptor `create_sptrsm_descr` made.
    unsafe { unbox::<TrDescr, _>(descr) };
    Ok(())
}

/// The inputs of both descriptors.
#[derive(Clone, Copy, PartialEq)]
enum Input {
    Alg,
    OpA,
    OpX,
    ScalarType,
    ComputeType,
    Alpha,
    Policy,
}

/// Sets an input as rocsparse_sptrsv_set_input and rocsparse_sptrsm_set_input do (`sm`), values unchecked:
/// `INVALID_VALUE` with their message for an input a stage already run fixed, `INVALID_SIZE` when the data is not of
/// the input's size.
///
/// # Safety
/// `data` holds `data_size_in_bytes` bytes, the API's contract.
unsafe fn set_input(d: &mut TrDescr, input: Input, data: *const c_void, data_size_in_bytes: usize, sm: bool) -> Result {
    let fixed = matches!(input, Input::Alg | Input::OpA | Input::OpX | Input::ComputeType | Input::Policy);
    if fixed && d.stage != -1 {
        let msg = if sm {
            "rocsparse_sptrsm_set_input cannot modify the descriptor after any of the stages rocsparse_sptrsm_stage \
             was executed"
        } else {
            "rocsparse_sptrsv_set_input cannot modify the descriptor after any of the stages rocsparse_sptrsv_stage \
             was executed"
        };
        return fail(INVALID_VALUE, msg);
    }
    match input {
        Input::Alg if sm => checkarg!(
            4,
            data_size_in_bytes,
            "data_size_in_bytes != sizeof(rocsparse_sptrsm_alg)",
            data_size_in_bytes != size_of::<rocsparse_sptrsm_alg>(),
            INVALID_SIZE
        ),
        Input::Alg => checkarg!(
            4,
            data_size_in_bytes,
            "data_size_in_bytes != sizeof(rocsparse_sptrsv_alg)",
            data_size_in_bytes != size_of::<rocsparse_sptrsv_alg>(),
            INVALID_SIZE
        ),
        Input::Alpha => checkarg!(
            4,
            data_size_in_bytes,
            "data_size_in_bytes != sizeof(const void*)",
            data_size_in_bytes != size_of::<*const c_void>(),
            INVALID_SIZE
        ),
        Input::ScalarType | Input::ComputeType => checkarg!(
            4,
            data_size_in_bytes,
            "data_size_in_bytes != sizeof(rocsparse_datatype)",
            data_size_in_bytes != size_of::<rocsparse_datatype>(),
            INVALID_SIZE
        ),
        Input::Policy => checkarg!(
            4,
            data_size_in_bytes,
            "data_size_in_bytes != sizeof(rocsparse_analysis_policy)",
            data_size_in_bytes != size_of::<rocsparse_analysis_policy>(),
            INVALID_SIZE
        ),
        Input::OpA | Input::OpX => checkarg!(
            4,
            data_size_in_bytes,
            "data_size_in_bytes != sizeof(rocsparse_operation)",
            data_size_in_bytes != size_of::<rocsparse_operation>(),
            INVALID_SIZE
        ),
    }
    let slot = match input {
        Input::Alpha => {
            d.alpha = data;
            return Ok(());
        }
        Input::Alg => &mut d.alg,
        Input::OpA => &mut d.op_a,
        Input::OpX => &mut d.op_x,
        Input::ScalarType => &mut d.scalar_type,
        Input::ComputeType => &mut d.compute_type,
        Input::Policy => &mut d.policy,
    };
    // SAFETY: a host value of 4 bytes, the API's contract (its size checked above).
    *slot = unsafe { data.cast::<i32>().read_unaligned() } as i64;
    Ok(())
}

unsafe fn sptrsv_set_input(
    handle: rocsparse_handle,
    sptrsv_descr: rocsparse_sptrsv_descr,
    input: rocsparse_sptrsv_input,
    data: *const c_void,
    data_size_in_bytes: usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    use rocsparse_sptrsv_input_::*;
    checkarg_handle!(0, handle);
    checkarg_pointer!(1, sptrsv_descr);
    let which = match input {
        rocsparse_sptrsv_input_alg => Some(Input::Alg),
        rocsparse_sptrsv_input_operation => Some(Input::OpA),
        rocsparse_sptrsv_input_scalar_datatype => Some(Input::ScalarType),
        rocsparse_sptrsv_input_compute_datatype => Some(Input::ComputeType),
        rocsparse_sptrsv_input_scalar_alpha => Some(Input::Alpha),
        rocsparse_sptrsv_input_analysis_policy => Some(Input::Policy),
        _ => None,
    };
    checkarg_enum!(2, input, which.is_none());
    checkarg_pointer!(3, data);
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(sptrsv_descr) }?;
    // SAFETY: the API's contract.
    unsafe { set_input(d, which.unwrap_or(Input::Alg), data, data_size_in_bytes, false) }
}

unsafe fn sptrsm_set_input(
    handle: rocsparse_handle,
    sptrsm_descr: rocsparse_sptrsm_descr,
    input: rocsparse_sptrsm_input,
    data: *const c_void,
    data_size_in_bytes: usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    use rocsparse_sptrsm_input_::*;
    checkarg_handle!(0, handle);
    checkarg_pointer!(1, sptrsm_descr);
    let which = match input {
        rocsparse_sptrsm_input_alg => Some(Input::Alg),
        rocsparse_sptrsm_input_operation_A => Some(Input::OpA),
        rocsparse_sptrsm_input_operation_X => Some(Input::OpX),
        rocsparse_sptrsm_input_compute_datatype => Some(Input::ComputeType),
        rocsparse_sptrsm_input_scalar_datatype => Some(Input::ScalarType),
        rocsparse_sptrsm_input_scalar_alpha => Some(Input::Alpha),
        rocsparse_sptrsm_input_analysis_policy => Some(Input::Policy),
        _ => None,
    };
    checkarg_enum!(2, input, which.is_none());
    checkarg_pointer!(3, data);
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(sptrsm_descr) }?;
    // SAFETY: the API's contract.
    unsafe { set_input(d, which.unwrap_or(Input::Alg), data, data_size_in_bytes, true) }
}

/// The zero pivot (an `i64`, -1 for none) through `data` (host or device by the pointer mode), as csrsv_zero_pivot
/// and csrsm_zero_pivot give it; `ZERO_PIVOT` when there is one.
fn zero_pivot(h: &Handle, d: &TrDescr, fam: &str, data: *mut c_void) -> Result {
    let pos = match d.info.slot::<Pivot>(&format!("{fam}:pivot")) {
        Some(p) => p.read(h)?.0,
        None => -1,
    };
    if h.device_scalars() {
        upload(h.stream, data.cast::<i64>(), &[pos])?;
    } else {
        // SAFETY: a host value of 8 bytes, the API's contract.
        unsafe { data.cast::<i64>().write_unaligned(pos) };
    }
    if pos != -1 { Err(ZERO_PIVOT) } else { Ok(()) }
}

/// rocsparse_sptrsv_get_output and rocsparse_sptrsm_get_output after their checks: the zero pivot by `function`, a
/// zero pivot returned as it is, other failures traced.
fn get_output(h: &Handle, d: &TrDescr, function: &'static str, fam: &str, data: *mut c_void) -> Result {
    let r = routine(function, || zero_pivot(h, d, fam, data));
    if r == Err(ZERO_PIVOT) {
        return r;
    }
    traced(r)
}

unsafe fn sptrsv_get_output(
    handle: rocsparse_handle,
    sptrsv_descr: rocsparse_sptrsv_descr,
    output: rocsparse_sptrsv_output,
    data: *mut c_void,
    data_size_in_bytes: usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_pointer!(1, sptrsv_descr);
    checkarg_enum!(2, output, output != rocsparse_sptrsv_output_::rocsparse_sptrsv_output_zero_pivot_position);
    checkarg_pointer!(3, data);
    checkarg!(4, data_size_in_bytes, "data_size_in_bytes == 0", data_size_in_bytes == 0, INVALID_SIZE);
    checkarg!(
        4,
        data_size_in_bytes,
        "data_size_in_bytes != sizeof(int64_t)",
        data_size_in_bytes != size_of::<i64>(),
        INVALID_SIZE
    );
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(sptrsv_descr) }?;
    get_output(h, d, "csrsv_zero_pivot", "csrsv", data)
}

unsafe fn sptrsm_get_output(
    handle: rocsparse_handle,
    sptrsm_descr: rocsparse_sptrsm_descr,
    output: rocsparse_sptrsm_output,
    data: *mut c_void,
    data_size_in_bytes: usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_pointer!(1, sptrsm_descr);
    checkarg_enum!(2, output, output != rocsparse_sptrsm_output_::rocsparse_sptrsm_output_zero_pivot_position);
    checkarg_pointer!(3, data);
    checkarg!(4, data_size_in_bytes, "data_size_in_bytes == 0", data_size_in_bytes == 0, INVALID_SIZE);
    checkarg!(
        4,
        data_size_in_bytes,
        "data_size_in_bytes != sizeof(int64_t)",
        data_size_in_bytes != size_of::<i64>(),
        INVALID_SIZE
    );
    // SAFETY: the API's contract.
    let d = unsafe { TrDescr::get(sptrsm_descr) }?;
    get_output(h, d, "csrsm_zero_pivot", "csrsm", data)
}

/// The alpha sptrsv and sptrsm solve with, as their `convert_scalars` gives it (rocsparse_sptrsv.cpp,
/// rocsparse_sptrsm.cpp and rocsparse_convert_scalar.hpp of ROCm 7.2.4): sptrsv's (`check`) first refuses invalid
/// scalar and compute types with its messages; then the given alpha when the two types are equal; else a host
/// alpha converted on the host (here from f32 or f64 to a floating type: `INVALID_VALUE` with
/// convert_host_scalars' message otherwise), and in device pointer mode the handle's own device alpha (which
/// sptrsv never fills from the descriptor's; sptrsm's rocSPARSE converts the alpha into it on the device, which
/// this does not).
fn convert_scalars(h: &Handle, d: &mut TrDescr, check: bool) -> Result<*const c_void> {
    use rocsparse_datatype_::*;
    let (scalar_datatype, compute_datatype) = (input(d.scalar_type), input(d.compute_type));
    if check {
        if !valid_dt(scalar_datatype) {
            return fail(INVALID_VALUE, "invalid scalar datatype");
        }
        if !valid_dt(compute_datatype) {
            return fail(INVALID_VALUE, "invalid compute datatype");
        }
    }
    if scalar_datatype == compute_datatype {
        return Ok(d.alpha);
    }
    if h.device_scalars() {
        return Ok(h.scratch.as_ptr::<u8>().wrapping_add(SCRATCH - 16).cast());
    }
    let unconverted = || {
        let (s, t) = (dt_name(scalar_datatype), dt_name(compute_datatype));
        let msg = format!("invalid precision configuration: source_datatype: {s}target_datatype: {t}");
        traced(untraced("convert_host_scalars", || fail(INVALID_VALUE, &msg)))
    };
    // SAFETY: a host value of the scalar type, the API's contract.
    let v: f64 = unsafe {
        match scalar_datatype {
            rocsparse_datatype_f32_r => d.alpha.cast::<f32>().read_unaligned() as f64,
            rocsparse_datatype_f64_r => d.alpha.cast::<f64>().read_unaligned(),
            _ => return unconverted(),
        }
    };
    let out = &mut d.local_alpha;
    *out = [0; 16];
    match compute_datatype {
        rocsparse_datatype_f32_r | rocsparse_datatype_f32_c => out[..4].copy_from_slice(&(v as f32).to_ne_bytes()),
        rocsparse_datatype_f64_r | rocsparse_datatype_f64_c => out[..8].copy_from_slice(&v.to_ne_bytes()),
        _ => return unconverted(),
    }
    Ok(out.as_ptr().cast())
}

/// The analysis a descriptor's stage runs (rocsparse_sptrsv.cpp, rocsparse_sptrsm.cpp): under the reuse policy the
/// matrix's family `fam` analyses (reusing what it has) and the descriptor shares the family's analyses and pivot;
/// under force, the descriptor's own analysis.
fn tr_analyse(
    h: &Handle,
    d: &mut TrDescr,
    a: &mut SpMat,
    t: &Tri,
    fam: &str,
    order: &str,
    op: rocsparse_operation,
    temp: *mut c_void,
) -> Result {
    if d.policy == rocsparse_analysis_policy_::rocsparse_analysis_policy_reuse as i64 {
        solve::analyse_tri(h, &mut a.info, fam, order, &t.p, &t.descr, op, true, temp)?;
        let prefix = format!("{fam}:");
        d.info = MatInfo::default();
        for (k, v) in a.info.slots.iter().filter(|(k, _)| k.starts_with(&prefix)) {
            d.info.slots.insert(k.clone(), v.clone());
        }
        Ok(())
    } else {
        d.info = MatInfo::default();
        solve::analyse_tri(h, &mut d.info, fam, order, &t.p, &t.descr, op, false, temp)
    }
}

/// Whether a descriptor's analysis policy is one (`enum_utils::is_invalid` of `rocsparse_analysis_policy`).
fn valid_policy(policy: i64) -> bool {
    use rocsparse_analysis_policy_::*;
    matches!(input(policy), rocsparse_analysis_policy_reuse | rocsparse_analysis_policy_force)
}

#[allow(non_snake_case)] // rocSPARSE's parameter names, which its checks log
unsafe fn sptrsv_buffer_size(
    handle: rocsparse_handle,
    sptrsv_descr: rocsparse_sptrsv_descr,
    A: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnvec_descr,
    y: rocsparse_const_dnvec_descr,
    sptrsv_stage: rocsparse_sptrsv_stage,
    buffer_size_in_bytes: *mut usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    use rocsparse_format_::*;
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_pointer!(1, sptrsv_descr);
    checkarg_pointer!(2, A);
    checkarg_pointer!(3, x);
    checkarg_pointer!(4, y);
    checkarg_enum!(5, sptrsv_stage, sptrsv_stage > rocsparse_sptrsv_stage_::rocsparse_sptrsv_stage_compute);
    checkarg_pointer!(6, buffer_size_in_bytes);
    // SAFETY: the API's contract.
    let (d, a) = unsafe { (TrDescr::get(sptrsv_descr)?, SpMat::get(A)?) };
    traced(routine("sptrsv_buffer_size", || {
        if !matches!(a.format, rocsparse_format_csr | rocsparse_format_coo) {
            return refuse(a.format, false);
        }
        sv_buffer_size(h, input(d.op_a), a, buffer_size_in_bytes)
    }))
}

#[allow(non_snake_case)] // rocSPARSE's parameter names, which its checks log
unsafe fn sptrsm_buffer_size(
    handle: rocsparse_handle,
    sptrsm_descr: rocsparse_sptrsm_descr,
    A: rocsparse_const_spmat_descr,
    X: rocsparse_const_dnmat_descr,
    Y: rocsparse_const_dnmat_descr,
    sptrsm_stage: rocsparse_sptrsm_stage,
    buffer_size_in_bytes: *mut usize,
    _p_error: *mut rocsparse_error,
) -> Result {
    use rocsparse_format_::*;
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_pointer!(1, sptrsm_descr);
    checkarg_pointer!(2, A);
    checkarg_pointer!(3, X);
    checkarg_pointer!(4, Y);
    checkarg_enum!(5, sptrsm_stage, sptrsm_stage > rocsparse_sptrsm_stage_::rocsparse_sptrsm_stage_compute);
    checkarg_pointer!(6, buffer_size_in_bytes);
    // SAFETY: the API's contract.
    let (d, a, xm, ym) = unsafe { (TrDescr::get(sptrsm_descr)?, SpMat::get(A)?, *DnMat::get(X)?, *DnMat::get(Y)?) };
    traced(routine("sptrsm_buffer_size", || {
        if !matches!(a.format, rocsparse_format_csr | rocsparse_format_coo) {
            return refuse(a.format, false);
        }
        let (op_a, op_x) = (input(d.op_a), input(d.op_x));
        let col = ym.order == rocsparse_order_::rocsparse_order_column;
        sm_buffer_size(h, op_a, op_x, a, ym.cols, col, buffer_size_in_bytes)?;
        if !sm_case(op_x, &xm, &ym).1 {
            // SAFETY: a host pointer the buffer size was written to.
            unsafe { buffer_size_in_bytes.write(buffer_size_in_bytes.read() + copy_bytes(&xm)?) };
        }
        Ok(())
    }))
}

#[allow(non_snake_case)] // rocSPARSE's parameter names, which its checks log
unsafe fn sptrsv(
    handle: rocsparse_handle,
    sptrsv_descr: rocsparse_sptrsv_descr,
    A: rocsparse_const_spmat_descr,
    x: rocsparse_const_dnvec_descr,
    y: rocsparse_dnvec_descr,
    sptrsv_stage: rocsparse_sptrsv_stage,
    buffer_size_in_bytes: usize,
    buffer: *mut c_void,
    _p_error: *mut rocsparse_error,
) -> Result {
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_pointer!(1, sptrsv_descr);
    checkarg_pointer!(2, A);
    checkarg_pointer!(3, x);
    checkarg_pointer!(4, y);
    checkarg_enum!(5, sptrsv_stage, sptrsv_stage > rocsparse_sptrsv_stage_::rocsparse_sptrsv_stage_compute);
    checkarg!(
        6,
        buffer_size_in_bytes,
        "(buffer_size_in_bytes == 0) && (buffer != nullptr)",
        buffer_size_in_bytes == 0 && !buffer.is_null(),
        INVALID_SIZE
    );
    checkarg!(
        7,
        buffer,
        "(buffer == nullptr) && (buffer_size_in_bytes != 0)",
        buffer.is_null() && buffer_size_in_bytes != 0,
        INVALID_POINTER
    );
    // SAFETY: the API's contract.
    let (d, a, xv, yv) = unsafe { (TrDescr::get(sptrsv_descr)?, SpMat::get(A)?, *DnVec::get(x)?, *DnVec::get(y)?) };
    let ct = d.compute_type;
    checkarg!(
        2,
        A,
        "(A->data_type != sptrsv_descr->get_compute_datatype())",
        a.data_type as i64 != ct,
        NOT_IMPLEMENTED
    );
    checkarg!(
        3,
        x,
        "(x->data_type != sptrsv_descr->get_compute_datatype())",
        xv.data_type as i64 != ct,
        NOT_IMPLEMENTED
    );
    checkarg!(
        4,
        y,
        "(y->data_type != sptrsv_descr->get_compute_datatype())",
        yv.data_type as i64 != ct,
        NOT_IMPLEMENTED
    );
    traced(routine("sptrsv", || sptrsv_stage_run(h, d, a, &xv, &yv, sptrsv_stage, buffer)))
}

/// rocsparse::sptrsv: the descriptor's algorithm checked, then its stage: the analysis once, before the
/// computations; csrsv or coosv by the matrix's format (others refused); the stage recorded when it succeeds.
fn sptrsv_stage_run(
    h: &Handle,
    sptrsv_descr: &mut TrDescr,
    a: &mut SpMat,
    x: &DnVec,
    y: &DnVec,
    stage: rocsparse_sptrsv_stage,
    buffer: *mut c_void,
) -> Result {
    use rocsparse_format_::*;
    let d = sptrsv_descr;
    let alg = d.alg;
    checkarg!(1, sptrsv_descr, "rocsparse::enum_utils::is_invalid(alg)", alg != 0, INVALID_VALUE);
    let operation = input(d.op_a);
    let tri = matches!(a.format, rocsparse_format_csr | rocsparse_format_coo);
    if stage == rocsparse_sptrsv_stage_::rocsparse_sptrsv_stage_analysis {
        match d.stage {
            0 => {
                return fail(
                    INVALID_VALUE,
                    "invalid stage, the stage rocsparse_sptrsv_stage_analysis has already been executed",
                );
            }
            1 => {
                return fail(
                    INVALID_VALUE,
                    "invalid stage, the stage rocsparse_sptrsv_stage_analysis cannot be called after the stage \
                     rocsparse_sptrsv_stage_compute",
                );
            }
            _ => {}
        }
        if !valid_policy(d.policy) {
            return fail(INVALID_VALUE, "invalid analysis_policy");
        }
        if !tri {
            return refuse(a.format, false);
        }
        let run = |a: &mut SpMat, t: &Tri| tr_analyse(h, d, a, t, "csrsv", "csrsv", operation, buffer);
        sv_analysis(h, operation, a, buffer, run)?;
        d.stage = 0;
        return Ok(());
    }
    if d.stage == -1 {
        return fail(
            INVALID_VALUE,
            "invalid stage, the stage rocsparse_sptrsv_stage_analysis must be executed before the stage \
             rocsparse_sptrsv_stage_compute",
        );
    }
    if d.alpha.is_null() {
        return fail(INVALID_POINTER, "rocsparse_sptrsv_input_scalar_alpha must be set up.");
    }
    let alpha = traced(routine("convert_scalars", || convert_scalars(h, d, true)))?;
    if !tri {
        return refuse(a.format, false);
    }
    sv_solve_step(h, operation, a, Some(&mut d.info), "csrsv", alpha, x, y, buffer)?;
    d.stage = 1;
    Ok(())
}

#[allow(non_snake_case)] // rocSPARSE's parameter names, which its checks log
unsafe fn sptrsm(
    handle: rocsparse_handle,
    sptrsm_descr: rocsparse_sptrsm_descr,
    A: rocsparse_const_spmat_descr,
    X: rocsparse_const_dnmat_descr,
    Y: rocsparse_dnmat_descr,
    sptrsm_stage: rocsparse_sptrsm_stage,
    buffer_size_in_bytes: usize,
    buffer: *mut c_void,
    _p_error: *mut rocsparse_error,
) -> Result {
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_pointer!(1, sptrsm_descr);
    checkarg_pointer!(2, A);
    checkarg_pointer!(3, X);
    checkarg_pointer!(4, Y);
    checkarg_enum!(5, sptrsm_stage, sptrsm_stage > rocsparse_sptrsm_stage_::rocsparse_sptrsm_stage_compute);
    checkarg!(
        6,
        buffer_size_in_bytes,
        "(buffer_size_in_bytes == 0) && (buffer != nullptr)",
        buffer_size_in_bytes == 0 && !buffer.is_null(),
        INVALID_SIZE
    );
    checkarg!(
        7,
        buffer,
        "(buffer == nullptr) && (buffer_size_in_bytes != 0)",
        buffer.is_null() && buffer_size_in_bytes != 0,
        INVALID_POINTER
    );
    // SAFETY: the API's contract.
    let (d, a, xm, ym) = unsafe { (TrDescr::get(sptrsm_descr)?, SpMat::get(A)?, *DnMat::get(X)?, *DnMat::get(Y)?) };
    let compute_type = d.compute_type;
    checkarg!(2, A, "(A->data_type != compute_type)", a.data_type as i64 != compute_type, NOT_IMPLEMENTED);
    checkarg!(3, X, "(X->data_type != compute_type)", xm.data_type as i64 != compute_type, NOT_IMPLEMENTED);
    checkarg!(4, Y, "(Y->data_type != compute_type)", ym.data_type as i64 != compute_type, NOT_IMPLEMENTED);
    traced(routine("sptrsm", || sptrsm_stage_run(h, d, a, &xm, &ym, sptrsm_stage, buffer)))
}

/// rocsparse::sptrsm: the descriptor's stage: the analysis once, before the computations, after the copy of X
/// the buffer starts with when Y is column-major; csrsm or coosm by the matrix's format (others refused); the
/// compute stage in its case; the stage recorded when it succeeds.
fn sptrsm_stage_run(
    h: &Handle,
    d: &mut TrDescr,
    a: &mut SpMat,
    x: &DnMat,
    y: &DnMat,
    stage: rocsparse_sptrsm_stage,
    buffer: *mut c_void,
) -> Result {
    use rocsparse_format_::*;
    let (operation, x_operation) = (input(d.op_a), input(d.op_x));
    let (_, ct) = sm_case(x_operation, x, y);
    let nrhs = y.cols;
    if stage == rocsparse_sptrsm_stage_::rocsparse_sptrsm_stage_analysis {
        match d.stage {
            0 => {
                return fail(
                    INVALID_VALUE,
                    "invalid stage, the stage rocsparse_sptrsm_stage_analysis has already been executed",
                );
            }
            1 => {
                return fail(
                    INVALID_VALUE,
                    "invalid stage, the stage rocsparse_sptrsm_stage_analysis cannot be called after the stage \
                     rocsparse_sptrsm_stage_compute",
                );
            }
            _ => {}
        }
        let rest = sm_rest(ct, x, buffer)?;
        if !valid_policy(d.policy) {
            return fail(INVALID_VALUE, "invalid analysis_policy");
        }
        if !matches!(a.format, rocsparse_format_csr | rocsparse_format_coo) {
            return refuse(a.format, false);
        }
        let order = if nrhs == 1 { "csrsv" } else { "csrsm" };
        let run = |a: &mut SpMat, t: &Tri| tr_analyse(h, d, a, t, "csrsm", order, operation, rest);
        sm_analysis(h, operation, a, nrhs, rest, run)?;
        d.stage = 0;
        return Ok(());
    }
    if d.stage == -1 {
        return fail(
            INVALID_VALUE,
            "invalid stage, the stage rocsparse_sptrsm_stage_analysis must be executed before the stage \
             rocsparse_sptrsm_stage_compute",
        );
    }
    if d.alpha.is_null() {
        return fail(INVALID_POINTER, "rocsparse_sptrsm_input_scalar_alpha must be set up.");
    }
    let alpha = traced(routine("convert_scalars", || convert_scalars(h, d, false)))?;
    let dt = a.data_type;
    if !solved_type(dt) {
        return traced(sm_refuse(&SPTRSM_CASES, x_operation, a, x, y));
    }
    let (cases, info) = (&SPTRSM_CASES, Some(&mut d.info));
    traced(by_type!(dt, sm_solve_case(h, cases, operation, x_operation, a, info, "csrsm", alpha, x, y, buffer)))?;
    d.stage = 1;
    Ok(())
}
