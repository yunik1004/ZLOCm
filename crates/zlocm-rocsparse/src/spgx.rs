//! The generic API's sparse products and sums: `rocsparse_spgemm` (C = alpha op(A) op(B) + beta D of CSR or BSR
//! matrices, by stages) and `rocsparse_spgeam` with its descriptor (C = alpha A + beta B of CSR matrices), on
//! `product`'s kernels with the matrices' own index types.

use crate::core::*;
use crate::descr::*;
use crate::gemm::{GEMM_KEY, GemmFlags};
use crate::generic::{Sc, valid_dt, valid_op};
use crate::product::{self, Ix, Src, Terms};
use std::ffi::c_void;
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    spgemm => [rocsparse_spgemm],
    create_spgeam_descr => [rocsparse_create_spgeam_descr],
    destroy_spgeam_descr => [rocsparse_destroy_spgeam_descr],
    spgeam_set_input => [rocsparse_spgeam_set_input],
    spgeam_get_output => [rocsparse_spgeam_get_output],
    spgeam_buffer_size => [rocsparse_spgeam_buffer_size],
    spgeam => [rocsparse_spgeam],
);

/// Calls `$f::<T>` for spgeam's compute type `$dt`: `NOT_IMPLEMENTED` for the half, brain float and integer types
/// (rocSPARSE's csrgeam has the four float and complex types only), `INVALID_VALUE` for no type.
macro_rules! by_type {
    ($dt:expr, $f:ident($($a:expr),*)) => {
        match $dt {
            rocsparse_datatype_f32_r => $f::<f32>($($a),*),
            rocsparse_datatype_f64_r => $f::<f64>($($a),*),
            rocsparse_datatype_f32_c => $f::<rocsparse_float_complex>($($a),*),
            rocsparse_datatype_f64_c => $f::<rocsparse_double_complex>($($a),*),
            d if valid_dt(d) => Err(NOT_IMPLEMENTED),
            _ => Err(INVALID_VALUE),
        }
    };
}

/// A matrix as a product's source.
fn src(m: &SpMat) -> Src {
    Src::new(m.row.cast_const(), m.col.cast_const(), m.val.cast_const(), m.base)
}

/// A value of `T` from its (real, imaginary) parts.
fn from_parts<T: Scalar>(v: [f64; 2]) -> T {
    let mut t = T::from_f64(v[0]);
    if T::COMPLEX {
        // SAFETY: the complex types are `repr(C)` pairs of their real type.
        unsafe { t.cast_imag(v[1]) };
    }
    t
}

trait CastImag {
    /// Sets the imaginary part (a complex type's second field).
    ///
    /// # Safety
    /// `Self` is a `repr(C)` pair of `Self::Real` when complex.
    unsafe fn cast_imag(&mut self, im: f64);
}

impl<T: Scalar> CastImag for T {
    unsafe fn cast_imag(&mut self, im: f64) {
        let p = (self as *mut T).cast::<T::Real>();
        // SAFETY: the caller's; the second field follows the first.
        unsafe { p.add(1).write(T::Real::from_f64(im)) };
    }
}

/// A scalar given as data type `dt` for a kernel computing in `T`. A device scalar of another type is converted on
/// the device into the handle's scratch slot `slot` (0 or 1), as rocSPARSE converts into its handle's scalars.
fn scal<T: Scalar>(h: &Handle, p: *const c_void, dt: rocsparse_datatype, slot: usize) -> Result<Scal<T>> {
    if dt == T::DATATYPE {
        return h.scal(p.cast::<T>());
    }
    let sc = Sc::of(h, p, dt)?;
    if h.device_scalars() {
        let dst = h.scratch.as_ptr::<u8>().wrapping_add(SLOTS + 16 * slot);
        sc.cast_to(h, T::DATATYPE, dst.cast())?;
        return h.scal(dst.cast::<T>().cast_const());
    }
    Ok(Scal::value(from_parts(sc.host(h)?)))
}

/// The offset in the handle's scratch memory of the two converted scalars.
const SLOTS: usize = 128;

// --- spgemm ---

#[allow(clippy::too_many_arguments)]
unsafe fn spgemm(
    handle: rocsparse_handle,
    trans_a: rocsparse_operation,
    trans_b: rocsparse_operation,
    alpha: *const c_void,
    mat_a: rocsparse_const_spmat_descr,
    mat_b: rocsparse_const_spmat_descr,
    beta: *const c_void,
    mat_d: rocsparse_const_spmat_descr,
    mat_c: rocsparse_spmat_descr,
    compute_type: rocsparse_datatype,
    alg: rocsparse_spgemm_alg,
    stage: rocsparse_spgemm_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_spgemm_stage_::*;
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(valid_op(trans_a) && valid_op(trans_b), INVALID_VALUE);
    // SAFETY: descriptors, the API's contract.
    let (a, b, d, c) = unsafe { (SpMat::get(mat_a)?, SpMat::get(mat_b)?, SpMat::get(mat_d)?, SpMat::get(mat_c)?) };
    ensure!(valid_dt(compute_type), INVALID_VALUE);
    ensure!(alg == 0, INVALID_VALUE);
    ensure!((rocsparse_spgemm_stage_buffer_size..=rocsparse_spgemm_stage_numeric).contains(&stage), INVALID_VALUE);
    if stage == rocsparse_spgemm_stage_buffer_size {
        ptr!(buffer_size);
    }
    for m in [&*a, &*b, &*d, &*c] {
        ensure!(m.batch_count == 1, NOT_IMPLEMENTED);
    }
    for m in [&*b, &*d, &*c] {
        ensure!(m.format == a.format, NOT_IMPLEMENTED);
    }
    for m in [&*a, &*b, &*d, &*c] {
        ensure!(m.data_type == compute_type, NOT_IMPLEMENTED);
    }
    for m in [&*b, &*d, &*c] {
        ensure!(m.row_type == a.row_type, TYPE_MISMATCH);
    }
    for m in [&*b, &*d, &*c] {
        ensure!(m.col_type == a.col_type, TYPE_MISMATCH);
    }
    ensure!(trans_a == rocsparse_operation_none && trans_b == rocsparse_operation_none, NOT_IMPLEMENTED);
    let ix = Ix::of(a.row_type, a.col_type)?;
    let split = matches!(stage, rocsparse_spgemm_stage_symbolic | rocsparse_spgemm_stage_numeric);
    ensure!(a.format == rocsparse_format_csr || (a.format == rocsparse_format_bsr && !split), NOT_IMPLEMENTED);
    let args: GemmArgs = (&*h, stage, alpha, &*a, &*b, beta, &*d, c, ix, buffer_size, temp_buffer);
    // rocSPARSE's spgemm computes in the four float and complex types and in half and brain float, not in the
    // integer types.
    match compute_type {
        rocsparse_datatype_f32_r => spgemm_t::<f32>(args, "s"),
        rocsparse_datatype_f64_r => spgemm_t::<f64>(args, "d"),
        rocsparse_datatype_f32_c => spgemm_t::<rocsparse_float_complex>(args, "c"),
        rocsparse_datatype_f64_c => spgemm_t::<rocsparse_double_complex>(args, "z"),
        rocsparse_datatype_f16_r => spgemm_t::<u16>(args, "h"),
        rocsparse_datatype_bf16_r => spgemm_t::<u16>(args, "b"),
        _ => Err(NOT_IMPLEMENTED),
    }
}

/// spgemm's arguments past the checks.
type GemmArgs<'a> = (
    &'a Handle,
    u32,
    *const c_void,
    &'a SpMat,
    &'a SpMat,
    *const c_void,
    &'a SpMat,
    &'a mut SpMat,
    Ix,
    *mut usize,
    *mut c_void,
);

/// spgemm with values stored as `S` (scalars too), the kernels' value type letter `tag`.
fn spgemm_t<S: Copy + Default>(args: GemmArgs, tag: &str) -> Result {
    use rocsparse_spgemm_stage_::*;
    let (h, stage, alpha, a, b, beta, d, c, ix, buffer_size, temp) = args;
    let none = Scal { p: std::ptr::null(), v: S::default() };
    let (m, n, k) = (a.rows, b.cols, a.cols);
    let terms = |f: GemmFlags| Terms {
        a: if f.mul { src(a) } else { Src::NONE },
        b: if f.mul { src(b) } else { Src::NONE },
        d1: if f.add { src(d) } else { Src::NONE },
        d2: Src::NONE,
    };
    if stage == rocsparse_spgemm_stage_buffer_size {
        let f = GemmFlags {
            mul: !alpha.is_null() && k != 0 && a.nnz != 0 && b.nnz != 0,
            add: !beta.is_null() && d.nnz != 0,
        };
        c.info.set(GEMM_KEY, f);
        let size = if f.mul || f.add {
            product::buffer_bytes(m, if f.mul { a.nnz } else { 0 })
        } else {
            ensure!(!(alpha.is_null() && beta.is_null()), INVALID_POINTER);
            0
        };
        // SAFETY: checked by the caller.
        unsafe { buffer_size.write(size) };
        return Ok(());
    }
    let f = c.info.slot::<GemmFlags>(GEMM_KEY).map(|f| *f).ok_or(INVALID_POINTER)?;
    let t = terms(f);
    let empty = (!f.mul && !f.add) || m == 0 || n == 0;
    if stage == rocsparse_spgemm_stage_nnz {
        if empty {
            if m > 0 || !c.row.is_null() {
                ptr!(c.row);
                let zeros = vec![c.base as i64; m.max(0) as usize + 1];
                crate::generic::upload_idx(h, c.row, c.row_type, &zeros)?;
            }
            c.nnz = 0;
        } else {
            c.nnz = product::write_offsets(h, ix, m, &t, temp, c.row, c.base)?;
        }
        return Ok(());
    }
    if empty {
        return Ok(());
    }
    if matches!(stage, rocsparse_spgemm_stage_compute | rocsparse_spgemm_stage_symbolic) {
        product::write_cols(h, ix, m, &t, temp, c.row, c.col, c.base)?;
    }
    if matches!(stage, rocsparse_spgemm_stage_compute | rocsparse_spgemm_stage_numeric) {
        let al = if f.mul { h.scal(alpha.cast::<S>())? } else { none };
        let be = if f.add { h.scal(beta.cast::<S>())? } else { none };
        let (bd, dircol) = if a.format == rocsparse_format_bsr {
            (a.block_dim, a.block_dir == rocsparse_direction_::rocsparse_direction_column)
        } else {
            (1, false)
        };
        product::write_stored(h, ix, m, bd, dircol, &t, [al, be, none], c.row, c.col, c.base, tag, c.val.cast())?;
    }
    Ok(())
}

// --- spgeam ---

/// `rocsparse_spgeam_descr`: the inputs `rocsparse_spgeam_set_input` sets (`u32::MAX` when unset), the last stage,
/// and the analysis's result: C's row offsets from 0 in device memory (kept for C's offsets when C was not given,
/// as rocSPARSE's descriptor keeps them) and number of entries.
pub struct SpgeamDescr {
    stage: u32,
    alg: u32,
    scalar: u32,
    compute: u32,
    op_a: u32,
    op_b: u32,
    alpha: *const c_void,
    beta: *const c_void,
    offs: Option<DevMem>,
    nnz: i64,
}

unsafe fn create_spgeam_descr(descr: *mut rocsparse_spgeam_descr) -> Result {
    ptr!(descr);
    let d = SpgeamDescr {
        stage: u32::MAX,
        alg: u32::MAX,
        scalar: u32::MAX,
        compute: u32::MAX,
        op_a: u32::MAX,
        op_b: u32::MAX,
        alpha: std::ptr::null(),
        beta: std::ptr::null(),
        offs: None,
        nnz: 0,
    };
    // SAFETY: checked above.
    unsafe { descr.write(boxed(d)) };
    Ok(())
}

unsafe fn destroy_spgeam_descr(descr: rocsparse_spgeam_descr) -> Result {
    ptr!(descr);
    // SAFETY: made by `create_spgeam_descr`, the API's contract.
    unsafe { unbox::<SpgeamDescr, _>(descr) };
    Ok(())
}

unsafe fn spgeam_set_input(
    handle: rocsparse_handle,
    descr: rocsparse_spgeam_descr,
    input: rocsparse_spgeam_input,
    data: *const c_void,
    size: usize,
    _error: *mut rocsparse_error,
) -> Result {
    use rocsparse_spgeam_input_::*;
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<SpgeamDescr, _>(descr, INVALID_POINTER) }?;
    ensure!(input <= rocsparse_spgeam_input_scalar_beta, INVALID_VALUE);
    ptr!(data);
    if input >= rocsparse_spgeam_input_scalar_alpha {
        ensure!(size == size_of::<*const c_void>(), INVALID_SIZE);
        if input == rocsparse_spgeam_input_scalar_alpha {
            d.alpha = data;
        } else {
            d.beta = data;
        }
        return Ok(());
    }
    ensure!(size == 4, INVALID_SIZE);
    // SAFETY: four bytes, checked.
    let v = unsafe { data.cast::<u32>().read_unaligned() };
    match input {
        rocsparse_spgeam_input_alg => d.alg = v,
        rocsparse_spgeam_input_scalar_datatype => d.scalar = v,
        rocsparse_spgeam_input_compute_datatype => d.compute = v,
        rocsparse_spgeam_input_operation_A => d.op_a = v,
        _ => d.op_b = v,
    }
    Ok(())
}

unsafe fn spgeam_get_output(
    handle: rocsparse_handle,
    descr: rocsparse_spgeam_descr,
    output: rocsparse_spgeam_output,
    data: *mut c_void,
    size: usize,
    _error: *mut rocsparse_error,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<SpgeamDescr, _>(descr, INVALID_POINTER) }?;
    ensure!(output == rocsparse_spgeam_output_::rocsparse_spgeam_output_nnz, INVALID_VALUE);
    ptr!(data);
    ensure!(size == 8, INVALID_SIZE);
    // SAFETY: eight bytes, checked.
    unsafe { data.cast::<i64>().write_unaligned(d.nnz) };
    Ok(())
}

/// The checks of A, B and C (when given) against the descriptor.
fn geam_mats(d: &SpgeamDescr, a: &SpMat, b: &SpMat, c: Option<&SpMat>) -> Result {
    ensure!(a.batch_count == 1 && b.batch_count == 1, NOT_IMPLEMENTED);
    ensure!(b.format == a.format, NOT_IMPLEMENTED);
    ensure!(a.data_type == d.compute && b.data_type == d.compute, NOT_IMPLEMENTED);
    ensure!(b.row_type == a.row_type && b.col_type == a.col_type, TYPE_MISMATCH);
    if let Some(c) = c {
        ensure!(c.format == a.format, NOT_IMPLEMENTED);
        ensure!(c.data_type == d.compute, NOT_IMPLEMENTED);
        ensure!(c.row_type == a.row_type && c.col_type == a.col_type, TYPE_MISMATCH);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe fn spgeam_buffer_size(
    handle: rocsparse_handle,
    descr: rocsparse_spgeam_descr,
    mat_a: rocsparse_const_spmat_descr,
    mat_b: rocsparse_const_spmat_descr,
    mat_c: rocsparse_const_spmat_descr,
    stage: rocsparse_spgeam_stage,
    buffer_size: *mut usize,
    _error: *mut rocsparse_error,
) -> Result {
    use rocsparse_spgeam_stage_::*;
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<SpgeamDescr, _>(descr, INVALID_POINTER) }?;
    // SAFETY: descriptors, the API's contract.
    let (a, b) = unsafe { (SpMat::get(mat_a)?, SpMat::get(mat_b)?) };
    ensure!(!(stage == rocsparse_spgeam_stage_compute && mat_c.is_null()), INVALID_POINTER);
    ensure!((rocsparse_spgeam_stage_analysis..=rocsparse_spgeam_stage_numeric_compute).contains(&stage), INVALID_VALUE);
    // SAFETY: as above.
    let c = if mat_c.is_null() { None } else { Some(&*unsafe { SpMat::get(mat_c) }?) };
    geam_mats(d, a, b, c)?;
    let trans = |op| op == rocsparse_operation_transpose || op == rocsparse_operation_conjugate_transpose;
    ensure!(!trans(d.op_a) && !trans(d.op_b), NOT_IMPLEMENTED);
    ptr!(buffer_size);
    ensure!(a.format == rocsparse_format_csr, NOT_IMPLEMENTED);
    // The sum's rows merge: the buffer holds their counts and offsets.
    Ix::of(a.row_type, a.col_type)?;
    let bytes = product::buffer_bytes(a.rows, 0);
    // SAFETY: checked above.
    unsafe { buffer_size.write(bytes) };
    Ok(())
}

/// Whether `stage` may follow `prev` (`u32::MAX`: none yet), as rocSPARSE orders them.
fn geam_order(prev: u32, stage: u32) -> bool {
    use rocsparse_spgeam_stage_::*;
    let none = prev == u32::MAX;
    match stage {
        rocsparse_spgeam_stage_symbolic_analysis | rocsparse_spgeam_stage_analysis => none,
        rocsparse_spgeam_stage_numeric_analysis => {
            none || matches!(prev, rocsparse_spgeam_stage_numeric_compute | rocsparse_spgeam_stage_symbolic_compute)
        }
        rocsparse_spgeam_stage_symbolic_compute => prev == rocsparse_spgeam_stage_symbolic_analysis,
        rocsparse_spgeam_stage_numeric_compute => {
            none || matches!(
                prev,
                rocsparse_spgeam_stage_numeric_analysis
                    | rocsparse_spgeam_stage_numeric_compute
                    | rocsparse_spgeam_stage_symbolic_compute
            )
        }
        _ => matches!(prev, rocsparse_spgeam_stage_analysis | rocsparse_spgeam_stage_compute),
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn spgeam(
    handle: rocsparse_handle,
    descr: rocsparse_spgeam_descr,
    mat_a: rocsparse_const_spmat_descr,
    mat_b: rocsparse_const_spmat_descr,
    mat_c: rocsparse_spmat_descr,
    stage: rocsparse_spgeam_stage,
    buffer_size: usize,
    temp_buffer: *mut c_void,
    _error: *mut rocsparse_error,
) -> Result {
    use rocsparse_spgeam_stage_::*;
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<SpgeamDescr, _>(descr, INVALID_POINTER) }?;
    // SAFETY: descriptors, the API's contract.
    let (a, b) = unsafe { (SpMat::get(mat_a)?, SpMat::get(mat_b)?) };
    let computes = matches!(
        stage,
        rocsparse_spgeam_stage_compute
            | rocsparse_spgeam_stage_symbolic_compute
            | rocsparse_spgeam_stage_numeric_compute
    );
    ensure!(!(computes && mat_c.is_null()), INVALID_POINTER);
    ensure!(!(buffer_size > 0 && temp_buffer.is_null()), INVALID_POINTER);
    ensure!((rocsparse_spgeam_stage_analysis..=rocsparse_spgeam_stage_numeric_compute).contains(&stage), INVALID_VALUE);
    // SAFETY: as above.
    let c = if mat_c.is_null() { None } else { Some(unsafe { SpMat::get(mat_c) }?) };
    geam_mats(d, a, b, c.as_deref())?;
    ensure!(d.alg == 0, INVALID_VALUE);
    ensure!(valid_op(d.op_a) && valid_op(d.op_b), INVALID_VALUE);
    ensure!(valid_dt(d.compute) && valid_dt(d.scalar), INVALID_VALUE);
    ensure!(d.op_a == rocsparse_operation_none && d.op_b == rocsparse_operation_none, NOT_IMPLEMENTED);
    ensure!(geam_order(d.stage, stage), INVALID_VALUE);
    if stage != rocsparse_spgeam_stage_numeric_analysis {
        ensure!(a.format == rocsparse_format_csr, NOT_IMPLEMENTED);
        let ix = Ix::of(a.row_type, a.col_type)?;
        let compute = d.compute;
        by_type!(compute, spgeam_t(h, d, stage, a, b, c, ix, temp_buffer))?;
    }
    d.stage = stage;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn spgeam_t<T: Scalar>(
    h: &Handle,
    d: &mut SpgeamDescr,
    stage: u32,
    a: &SpMat,
    b: &SpMat,
    c: Option<&mut SpMat>,
    ix: Ix,
    temp: *mut c_void,
) -> Result {
    use rocsparse_spgeam_stage_::*;
    let m = a.rows;
    let t = Terms { a: Src::NONE, b: Src::NONE, d1: src(a), d2: src(b) };
    let wide = ix.wide_offsets();
    if matches!(stage, rocsparse_spgeam_stage_analysis | rocsparse_spgeam_stage_symbolic_analysis) {
        let offs = DevMem::new(h.stream, 8 * (m.max(0) as usize + 1))?;
        d.nnz = if m > 0 && a.nnz + b.nnz > 0 {
            product::offsets(h, ix, m, &t, temp, offs.as_ptr())?
        } else {
            memset(h.stream, offs.as_ptr(), 0, 8 * (m.max(0) as usize + 1))?;
            0
        };
        if let Some(c) = c {
            if !c.row.is_null() {
                store_offsets(h, &crate::kernels::extra, m.max(0) + 1, offs.as_ptr(), c.base as i64, c.row, wide)?;
            }
            c.nnz = d.nnz;
        }
        sync(h.stream)?;
        d.offs = Some(offs);
        return Ok(());
    }
    let c = c.ok_or(INVALID_POINTER)?;
    if matches!(stage, rocsparse_spgeam_stage_compute | rocsparse_spgeam_stage_symbolic_compute) {
        if let Some(offs) = &d.offs
            && m > 0
        {
            ptr!(c.row);
            store_offsets(h, &crate::kernels::extra, m + 1, offs.as_ptr(), c.base as i64, c.row, wide)?;
        }
        c.nnz = d.nnz;
        if m > 0 && d.nnz > 0 {
            product::write_cols(h, ix, m, &t, std::ptr::null_mut(), c.row, c.col, c.base)?;
        }
    }
    if matches!(stage, rocsparse_spgeam_stage_compute | rocsparse_spgeam_stage_numeric_compute) {
        ensure!(!d.alpha.is_null() && !d.beta.is_null(), INVALID_POINTER);
        let (al, be) = (scal::<T>(h, d.alpha, d.scalar, 0)?, scal::<T>(h, d.beta, d.scalar, 1)?);
        if m > 0 && c.nnz > 0 {
            product::write_values(
                h,
                ix,
                m,
                1,
                false,
                &t,
                [product::none(), al, be],
                c.row,
                c.col,
                c.base,
                c.val.cast(),
            )?;
        }
    }
    Ok(())
}
