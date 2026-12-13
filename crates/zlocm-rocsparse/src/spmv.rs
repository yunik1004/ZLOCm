//! SpMV: `rocsparse_spmv` and its version 2 with a descriptor (`rocsparse_v2_spmv`), dispatched by format as
//! rocSPARSE 7.2.4's `rocsparse::spmv` (level2/rocsparse_spmv.cpp) and `rocsparse::v2_spmv`
//! (level2/rocsparse_v2_spmv.cpp) do: CSR and CSC to `csrmv`, the other formats to `spmvf`, each running
//! rocSPARSE's algorithms on kernels reproducing its own. Neither asks for a buffer; analyses allocate what they
//! keep, as rocSPARSE's do.

use crate::core::*;
use crate::descr::*;
use crate::entry::Out;
use crate::generic::{Sc, dsize, valid_dt, valid_op};
use std::any::Any;
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_spmv_alg_::*;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    spmv => [rocsparse_spmv],
    create_spmv_descr => [rocsparse_create_spmv_descr],
    destroy_spmv_descr => [rocsparse_destroy_spmv_descr],
    spmv_set_input => [rocsparse_spmv_set_input],
    v2_spmv_buffer_size => [rocsparse_v2_spmv_buffer_size],
    v2_spmv => [rocsparse_v2_spmv],
);

/// An analysis a format keeps between SpMV's stages: in the matrix's info for `rocsparse_spmv`, in the SpMV
/// descriptor for `rocsparse_v2_spmv`.
pub type Kept = Option<Rc<dyn Any>>;

/// One SpMV, as rocSPARSE's format dispatch hands it to a format's analysis and product.
pub struct Mv<'a> {
    pub h: &'a Handle,
    pub op: rocsparse_operation,
    pub alg: rocsparse_spmv_alg,
    pub a: &'a SpMat,
    pub x: &'a DnVec,
    pub y: &'a DnVec,
    /// The compute type, which alpha and beta are converted to.
    pub compute: rocsparse_datatype,
    pub alpha: Sc,
    pub beta: Sc,
    /// rocSPARSE's `fallback_algorithm`: `rocsparse_spmv` replaces an algorithm that cannot run by rowsplit;
    /// `rocsparse_v2_spmv` does not.
    pub fallback: bool,
}

/// rocSPARSE's SpMV precisions (compute, A, x, y) of every format (the `s_*mv_dispatch` tables of csrmv, cscmv,
/// coomv, coomv_aos, ellmv, bsrmv and sellmv, the same for all).
pub const SPMV_TYPES: &[[u32; 4]] = {
    use zlocm_rocsparse_sys::rocsparse_datatype_::*;
    const F16: u32 = rocsparse_datatype_f16_r;
    const BF16: u32 = rocsparse_datatype_bf16_r;
    const F32: u32 = rocsparse_datatype_f32_r;
    const F64: u32 = rocsparse_datatype_f64_r;
    const C32: u32 = rocsparse_datatype_f32_c;
    const C64: u32 = rocsparse_datatype_f64_c;
    const I8: u32 = rocsparse_datatype_i8_r;
    const I32: u32 = rocsparse_datatype_i32_r;
    &[
        [C32, C32, C32, C32],
        [C32, F32, C32, C32],
        [C64, C32, C64, C64],
        [C64, C64, C64, C64],
        [C64, F64, C64, C64],
        [F32, BF16, BF16, F32],
        [F32, F16, F16, F32],
        [F32, F32, F32, F32],
        [F32, I8, I8, F32],
        [F64, F32, F64, F64],
        [F64, F64, F64, F64],
        [I32, I8, I8, I32],
    ]
};

/// `INVALID_VALUE` unless (compute, A, x, y) is a precision rocSPARSE's SpMV has ("invalid precision
/// configuration").
pub fn spmv_precision(mv: &Mv) -> Result {
    ensure!(SPMV_TYPES.contains(&[mv.compute, mv.a.data_type, mv.x.data_type, mv.y.data_type]), INVALID_VALUE);
    Ok(())
}

/// rocsparse::check_spmv_alg: whether `alg` may compute SpMV with a matrix of `format` (`INVALID_VALUE`
/// otherwise; no algorithm suits blocked ELL).
fn check_spmv_alg(format: rocsparse_format, alg: rocsparse_spmv_alg) -> Result {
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

/// Whether `alg` is a `rocsparse_spmv_alg` value.
fn valid_alg(alg: rocsparse_spmv_alg) -> bool {
    alg <= rocsparse_spmv_alg_sell
}

/// The key of `rocsparse_spmv`'s analysis in the matrix's info.
const KEY: &str = "spmv";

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
    ensure!(x.batch_count == 1 && y.batch_count == 1, NOT_IMPLEMENTED);
    ensure!(valid_dt(compute_type), INVALID_VALUE);
    ensure!(valid_alg(alg), INVALID_VALUE);
    ensure!((rocsparse_spmv_stage_buffer_size..=rocsparse_spmv_stage_compute).contains(&stage), INVALID_VALUE);
    ensure!(!(buffer_size.is_null() && temp_buffer.is_null()), INVALID_POINTER);
    check_spmv_alg(a.format, alg)?;
    ensure!(!matches!(a.format, rocsparse_format_sell | rocsparse_format_bell), NOT_IMPLEMENTED);
    if stage == rocsparse_spmv_stage_buffer_size {
        ptr!(buffer_size);
        // SAFETY: checked above.
        unsafe { buffer_size.write(0) };
        return Ok(());
    }
    let (al, be) = if stage == rocsparse_spmv_stage_compute {
        (Sc::of(h, alpha, compute_type)?, Sc::of(h, beta, compute_type)?)
    } else {
        (Sc::value(0.0), Sc::value(0.0))
    };
    let csr = matches!(a.format, rocsparse_format_csr | rocsparse_format_csc);
    if stage == rocsparse_spmv_stage_preprocess {
        // COO, BSR, CSR and CSC analyse once until the pointers change; ELL and COO AoS have nothing to analyse.
        if a.analysed || matches!(a.format, rocsparse_format_ell | rocsparse_format_coo_aos) {
            return Ok(());
        }
        let kept = {
            let mv = Mv { h, op: trans, alg, a, x, y, compute: compute_type, alpha: al, beta: be, fallback: true };
            if csr { crate::csrmv::analysis(&mv)? } else { crate::spmvf::analysis(&mv)? }
        };
        match kept {
            Some(k) => a.info.slots.insert(KEY.to_string(), k),
            None => a.info.slots.remove(KEY),
        };
        a.analysed = true;
        return Ok(());
    }
    let kept: Kept = a.info.slots.get(KEY).cloned();
    let mv = Mv { h, op: trans, alg, a, x, y, compute: compute_type, alpha: al, beta: be, fallback: true };
    if csr { crate::csrmv::compute(&mv, &kept) } else { crate::spmvf::compute(&mv, &kept) }
}

/// `rocsparse_spmv_descr`: the inputs `rocsparse_spmv_set_input` sets (`u32::MAX` when unset), the last stage run,
/// and the analysis of its matrix (rocSPARSE's `_rocsparse_spmv_descr`, its csrmv, cscmv and bsrmv infos).
pub struct SpmvDescr {
    stage: u32,
    alg: u32,
    op: u32,
    scalar: u32,
    compute: u32,
    kept: Kept,
    extras: Option<Extra>,
}

struct Extra {
    gamma: DevMem,
    vectors: Vec<*const c_void>,
    size: i64,
    data_type: rocsparse_datatype,
}

unsafe fn create_spmv_descr(descr: *mut rocsparse_spmv_descr) -> Result {
    ptr!(descr);
    let d = SpmvDescr {
        stage: u32::MAX,
        alg: u32::MAX,
        op: u32::MAX,
        scalar: u32::MAX,
        compute: u32::MAX,
        kept: None,
        extras: None,
    };
    // SAFETY: checked above.
    unsafe { descr.write(boxed(d)) };
    Ok(())
}

unsafe fn destroy_spmv_descr(descr: rocsparse_spmv_descr) -> Result {
    // SAFETY: made by `create_spmv_descr`, the API's contract.
    unsafe { unbox::<SpmvDescr, _>(descr) };
    Ok(())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn rocsparse_spmv_set_extra(
    handle: rocsparse_handle,
    descr: rocsparse_spmv_descr,
    count: i64,
    gamma: rocsparse_const_dnvec_descr,
    vectors: *const rocsparse_const_dnvec_descr,
    _error: *mut rocsparse_error,
) -> rocsparse_status {
    crate::entry::call("rocsparse_spmv_set_extra", || {
        let set = || -> Result {
            use rocsparse_datatype_::*;
            let h = unsafe { Handle::get(handle) }?;
            let d = unsafe { obj::<SpmvDescr, _>(descr, INVALID_POINTER) }?;
            ensure!(count > 0, INVALID_VALUE);
            let gamma = unsafe { DnVec::get(gamma) }?;
            ptr!(vectors);
            ensure!(valid_dt(d.scalar) && valid_dt(d.compute) && gamma.data_type == d.scalar, INVALID_VALUE);
            ensure!(gamma.size == count, INVALID_SIZE);
            ensure!(gamma.batch_count == 1, NOT_IMPLEMENTED);
            let count = usize::try_from(count).map_err(|_| INVALID_SIZE)?;
            ensure!(count <= isize::MAX as usize / size_of::<rocsparse_const_dnvec_descr>(), INVALID_SIZE);
            let vectors = unsafe { std::slice::from_raw_parts(vectors, count) };
            let size = unsafe { DnVec::get(vectors[0]) }?.size;
            let mut values = Vec::new();
            values.try_reserve_exact(count).map_err(|_| MEMORY_ERROR)?;
            for &vector in vectors {
                let vector = unsafe { DnVec::get(vector) }?;
                ensure!(vector.data_type == d.compute, INVALID_VALUE);
                ensure!(vector.size == size, INVALID_SIZE);
                ensure!(vector.batch_count == 1, NOT_IMPLEMENTED);
                values.push(vector.values.cast_const());
            }
            ensure!(d.scalar == d.compute, NOT_IMPLEMENTED);
            ensure!(
                matches!(
                    d.compute,
                    rocsparse_datatype_f32_r
                        | rocsparse_datatype_f64_r
                        | rocsparse_datatype_f32_c
                        | rocsparse_datatype_f64_c
                        | rocsparse_datatype_i32_r
                ),
                NOT_IMPLEMENTED
            );
            let bytes = count.checked_mul(dsize(d.compute)?).ok_or(INVALID_SIZE)?;
            let scalar_copy = DevMem::persistent(bytes)?;
            copy(h.stream, scalar_copy.as_ptr(), gamma.values, bytes)?;
            sync(h.stream)?;
            d.extras = Some(Extra { gamma: scalar_copy, vectors: values, size, data_type: d.compute });
            Ok(())
        };
        set().out()
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn rocsparse_spmv_clear_extra(
    handle: rocsparse_handle,
    descr: rocsparse_spmv_descr,
    _error: *mut rocsparse_error,
) -> rocsparse_status {
    crate::entry::call("rocsparse_spmv_clear_extra", || {
        let clear = || -> Result {
            unsafe { Handle::get(handle) }?;
            let d = unsafe { obj::<SpmvDescr, _>(descr, INVALID_POINTER) }?;
            d.extras = None;
            Ok(())
        };
        clear().out()
    })
}

/// `rocsparse_spmv_set_input`. `rocsparse_spmv_input_nnz_use_starting_block_ids` is checked and dropped: rocSPARSE
/// 7.2.4 keeps it in the descriptor but never hands it to the nnzsplit algorithm (rocsparse_v2_spmv.cpp), whose
/// info's flag stays false.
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
    ensure!(valid_alg(d.alg), INVALID_VALUE);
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
    unsafe { SpMat::get(mat) }?;
    // SAFETY: as above.
    let x = unsafe { DnVec::get(x) }?;
    // SAFETY: as above.
    let y = unsafe { DnVec::get(y) }?;
    ensure!(x.batch_count == 1 && y.batch_count == 1, NOT_IMPLEMENTED);
    ensure!(stage <= rocsparse_v2_spmv_stage_::rocsparse_v2_spmv_stage_compute, INVALID_VALUE);
    ptr!(buffer_size);
    v2_inputs(d)?;
    // Every format and stage needs no buffer.
    // SAFETY: checked above.
    unsafe { buffer_size.write(0) };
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
    ensure!(x.batch_count == 1 && y.batch_count == 1, NOT_IMPLEMENTED);
    ensure!(stage <= rocsparse_v2_spmv_stage_compute, INVALID_VALUE);
    ensure!(!(buffer_size == 0 && !buffer.is_null()), INVALID_SIZE);
    ensure!(!(buffer.is_null() && buffer_size > 0), INVALID_POINTER);
    // rocSPARSE multiplies by the first matrix of a batch (rocsparse_v2_spmv.cpp of ROCm 7.2.4 reads no batch).
    v2_inputs(d)?;
    match stage {
        rocsparse_v2_spmv_stage_analysis => ensure!(d.stage == u32::MAX, INVALID_VALUE),
        _ => ensure!(d.stage != u32::MAX, INVALID_VALUE),
    }
    check_spmv_alg(a.format, d.alg)?;
    if let Some(extra) = &d.extras
        && stage == rocsparse_v2_spmv_stage_compute
    {
        ensure!(a.format == rocsparse_format_csr, NOT_IMPLEMENTED);
        ensure!(extra.data_type == d.compute && extra.data_type == y.data_type, INVALID_VALUE);
        ensure!(extra.size == y.size, INVALID_SIZE);
        let bytes = (extra.size as usize).checked_mul(dsize(d.compute)?).ok_or(INVALID_SIZE)?;
        // The extra terms run after SpMV. Preserve the input vector's values by refusing overlap with y.
        ensure!(extra.vectors.iter().all(|z| z.addr().abs_diff(y.values.addr()) >= bytes), NOT_IMPLEMENTED);
    }
    let (al, be) = if stage == rocsparse_v2_spmv_stage_compute {
        // Scalars of the scalar data type, converted to the compute type (convert_host_scalars and
        // convert_device_scalars): `Sc` reads them in their own type and the kernels convert.
        (Sc::of(h, alpha, d.scalar)?, Sc::of(h, beta, d.scalar)?)
    } else {
        (Sc::value(0.0), Sc::value(0.0))
    };
    let mv = Mv { h, op: d.op, alg: d.alg, a, x, y, compute: d.compute, alpha: al, beta: be, fallback: false };
    let csr = matches!(a.format, rocsparse_format_csr | rocsparse_format_csc);
    ensure!(a.format != rocsparse_format_bell, NOT_IMPLEMENTED);
    if stage == rocsparse_v2_spmv_stage_analysis {
        match a.format {
            rocsparse_format_ell | rocsparse_format_sell | rocsparse_format_coo_aos => {}
            // COO's analysis is the matrix's (`analysed`), the others' the descriptor's.
            rocsparse_format_coo => {
                if !a.analysed {
                    crate::spmvf::analysis(&mv)?;
                    a.analysed = true;
                }
            }
            _ => {
                if d.kept.is_none() {
                    d.kept = if csr { crate::csrmv::analysis(&mv)? } else { crate::spmvf::analysis(&mv)? };
                }
            }
        }
    } else if csr {
        crate::csrmv::compute(&mv, &d.kept)?;
        if let Some(extra) = &d.extras
            && extra.size > 0
        {
            let kernel = crate::rsp::kernel("spmv_add_extra", d.compute)?;
            let bytes = dsize(d.compute)?;
            for (index, vector) in extra.vectors.iter().copied().enumerate() {
                let gamma = extra.gamma.as_ptr::<c_void>().wrapping_byte_add(index * bytes);
                unsafe {
                    h.launch(
                        &crate::kernels::spmv,
                        &kernel,
                        extra.size as u64,
                        &args![extra.size, gamma, vector, y.values],
                    )
                }?;
            }
        }
    } else {
        crate::spmvf::compute(&mv, &d.kept)?;
    }
    d.stage = stage;
    Ok(())
}
