//! Descriptor-based rocSPARSE 7.14 factorizations with a shared sparsity pattern and strided values. The interfaces
//! factor A in place. IC0 and ILU0 accept CSR and BSR, and CSR ILDLT0 writes its real diagonals to a device array.

use crate::core::*;
use crate::descr::{Handle, MatInfo, SpMat};
use crate::entry::Out;
use crate::precond::{self, BOOST, Boost, Fact};
use crate::trm::{self, Idx};
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::*;

type FactorDescr = *mut c_void;
const ANALYSIS: u32 = 0;
const COMPUTE: u32 = 1;
const FORCE: u32 = rocsparse_analysis_policy_::rocsparse_analysis_policy_force;

#[derive(Clone, Copy, PartialEq)]
enum Family {
    Ic,
    Ilu,
    Ldlt,
}

impl Family {
    fn analysis(self) -> Fact {
        match self {
            Self::Ic | Self::Ldlt => Fact::Ic,
            Self::Ilu => Fact::Ilu,
        }
    }
}

/// The matrix's descriptor and index arrays must still match the one analyzed. Values can change.
#[derive(PartialEq)]
struct Pattern {
    descr: rocsparse_const_spmat_descr,
    rows: i64,
    nnz: i64,
    row: *mut c_void,
    col: *mut c_void,
    offsets: Idx,
    indices: Idx,
    base: rocsparse_index_base,
    bsr: bool,
    block_dir: rocsparse_direction,
    block_dim: i64,
    batch_count: usize,
    batch_stride: usize,
}

impl Pattern {
    fn value_batches(&self) -> usize {
        if self.batch_stride == 0 { 1 } else { self.batch_count }
    }
}

struct Descriptor {
    family: Family,
    algorithm: u32,
    policy: Option<rocsparse_analysis_policy>,
    data_type: Option<rocsparse_datatype>,
    pattern: Option<Pattern>,
    infos: Vec<MatInfo>,
    tolerance: *const f64,
    diagonal: *mut c_void,
    boost: bool,
    boost_tolerance: Option<(*const c_void, bool, rocsparse_pointer_mode)>,
    boost_value: Option<(*const c_void, rocsparse_pointer_mode)>,
}

impl Descriptor {
    fn new(family: Family) -> Self {
        Self {
            family,
            algorithm: 0,
            policy: None,
            data_type: None,
            pattern: None,
            infos: Vec::new(),
            tolerance: std::ptr::null(),
            diagonal: std::ptr::null_mut(),
            boost: false,
            boost_tolerance: None,
            boost_value: None,
        }
    }

    /// `ptr` is a descriptor returned from this family and has not been destroyed.
    unsafe fn get<'a>(ptr: FactorDescr, family: Family) -> Result<&'a mut Self> {
        let descriptor = unsafe { ptr.cast::<Self>().as_mut() }.ok_or(INVALID_POINTER)?;
        ensure!(descriptor.family == family, INVALID_VALUE);
        Ok(descriptor)
    }

    fn configure(&mut self, mode: rocsparse_pointer_mode, input: u32, data: *const c_void, bytes: usize) -> Result {
        ptr!(data);
        match input {
            // Algorithm, analysis policy, and compute datatype are fixed by the analysis.
            0..=2 => {
                ensure!(self.pattern.is_none() && bytes == 4, INVALID_VALUE);
                let value = unsafe { data.cast::<u32>().read_unaligned() };
                match input {
                    0 => self.algorithm = value,
                    1 => self.policy = Some(value),
                    _ => self.data_type = Some(value),
                }
            }
            3 => {
                ensure!(bytes == size_of::<i32>(), INVALID_VALUE);
                let enabled = unsafe { data.cast::<i32>().read_unaligned() } != 0;
                ensure!(!enabled || self.family == Family::Ilu, NOT_IMPLEMENTED);
                self.boost = enabled;
            }
            4 => {
                ensure!(matches!(bytes, 4 | 8), INVALID_VALUE);
                ensure!(self.family == Family::Ilu, NOT_IMPLEMENTED);
                self.boost_tolerance = Some((data, bytes == 8, mode));
            }
            5 => {
                ensure!(bytes == size_of::<*const c_void>(), INVALID_VALUE);
                ensure!(self.family == Family::Ilu, NOT_IMPLEMENTED);
                self.boost_value = Some((data, mode));
            }
            6 => {
                ensure!(bytes == size_of::<*const c_void>(), INVALID_VALUE);
                ensure!(mode == rocsparse_pointer_mode_::rocsparse_pointer_mode_host, NOT_IMPLEMENTED);
                self.tolerance = data.cast();
            }
            7 if self.family == Family::Ldlt => {
                ensure!(bytes == size_of::<*mut c_void>(), INVALID_VALUE);
                self.diagonal = unsafe { data.cast::<*mut c_void>().read_unaligned() };
            }
            _ => return Err(INVALID_VALUE),
        }
        Ok(())
    }

    fn prepare_compute(&mut self, h: &Handle, fact: Fact, data_type: rocsparse_datatype) -> Result {
        let tolerance = if self.tolerance.is_null() { 0.0 } else { unsafe { self.tolerance.read_unaligned() } };
        let boost = if self.boost {
            let (tol, tol_f64, tol_mode) = self.boost_tolerance.ok_or(INVALID_POINTER)?;
            let (val, val_mode) = self.boost_value.ok_or(INVALID_POINTER)?;
            ensure!(tol_mode == h.pointer_mode && val_mode == h.pointer_mode, NOT_IMPLEMENTED);
            ensure!(
                tol_f64 || matches!(data_type, rocsparse_datatype_f32_r | rocsparse_datatype_f32_c),
                NOT_IMPLEMENTED
            );
            Some(Boost { tol, tol_f64, val })
        } else {
            None
        };
        for info in &mut self.infos {
            match fact {
                Fact::Ic => info.ic0_tol = tolerance,
                Fact::Ilu => info.ilu0_tol = tolerance,
            }
            if let Some(boost) = boost {
                info.set(BOOST, boost);
            } else {
                info.clear(BOOST);
            }
        }
        Ok(())
    }

    fn output(&mut self, h: &Handle, property: u32, data: *mut c_void, bytes: usize) -> Result {
        ptr!(data);
        let pattern = self.pattern.as_ref().ok_or(INVALID_VALUE)?;
        let by_position = match property {
            0 => false,
            1 => true,
            _ => return Err(INVALID_VALUE),
        };
        // The API takes the size of one element and writes one element per batch.
        ensure!(bytes == if by_position { size_of::<i64>() } else { size_of::<u32>() }, INVALID_VALUE);
        if h.device_scalars() && pattern.rows == 0 {
            return memset(h.stream, data, if by_position { 0xff } else { 0 }, pattern.batch_count * bytes);
        }
        let family = self.family.analysis().fam(pattern.bsr);
        let wide = pattern.indices == Idx::I64;
        for batch in 0..pattern.batch_count {
            let out = data.cast::<u8>().wrapping_add(batch * bytes).cast::<c_void>();
            let pivot = if pattern.rows > 0 {
                let index = if pattern.batch_stride == 0 { 0 } else { batch };
                Some(trm::pivot(h, &mut self.infos[index], family, wide)?.ptr())
            } else {
                None
            };
            if h.device_scalars() {
                let position = i32::from(by_position);
                let kernel = if wide { "sparse_factor_output_i64" } else { "sparse_factor_output_i32" };
                unsafe { h.launch(&crate::kernels::prec, kernel, 1, &args![pivot.unwrap(), position, out])? };
            } else {
                let (kind, index) = if let Some(pivot) = pivot {
                    if wide {
                        let v = download(h.stream, pivot.cast::<i64>(), 3)?;
                        singularity(v[0], v[1], v[2], i64::MAX)
                    } else {
                        let v = download(h.stream, pivot, 3)?;
                        singularity(v[0].into(), v[1].into(), v[2].into(), i32::MAX.into())
                    }
                } else {
                    (0, -1)
                };
                if by_position {
                    unsafe { out.cast::<i64>().write_unaligned(index) };
                } else {
                    unsafe { out.cast::<u32>().write_unaligned(kind) };
                }
            }
        }
        Ok(())
    }
}

fn singularity(exact: i64, near: i64, symbolic: i64, none: i64) -> (u32, i64) {
    if symbolic <= exact && symbolic <= near && symbolic != none {
        (1, symbolic)
    } else if exact <= near && exact != none {
        (2, exact)
    } else if near != none {
        (3, near)
    } else {
        (0, -1)
    }
}

fn supported(family: Family, matrix: &SpMat) -> Result {
    use rocsparse_format_::{rocsparse_format_bsr, rocsparse_format_csr};
    ensure!(
        matrix.format == rocsparse_format_csr || (matrix.format == rocsparse_format_bsr && family != Family::Ldlt),
        NOT_IMPLEMENTED
    );
    let offsets = Idx::of(matrix.row_type)?;
    Idx::of(matrix.col_type)?;
    let element_size = match matrix.data_type {
        rocsparse_datatype_f32_r => 4,
        rocsparse_datatype_f64_r | rocsparse_datatype_f32_c => 8,
        rocsparse_datatype_f64_c => 16,
        _ => return Err(NOT_IMPLEMENTED),
    };
    ensure!(matrix.rows == matrix.cols, INVALID_SIZE);
    ensure!(matrix.rows < i32::MAX.into(), NOT_IMPLEMENTED);
    if offsets == Idx::I32 {
        ensure!(matrix.nnz <= i64::from(i32::MAX) - i64::from(matrix.base), INVALID_SIZE);
    }
    let dim = if matrix.format == rocsparse_format_bsr { matrix.block_dim } else { 1 };
    ensure!((1..=i32::MAX.into()).contains(&dim), INVALID_SIZE);
    let values = matrix.nnz.checked_mul(dim).and_then(|n| n.checked_mul(dim)).ok_or(INVALID_SIZE)?;
    values.checked_mul(element_size).ok_or(INVALID_SIZE)?;
    if family == Family::Ldlt {
        let real_size =
            if matches!(matrix.data_type, rocsparse_datatype_f64_r | rocsparse_datatype_f64_c) { 8 } else { 4 };
        matrix.rows.checked_mul(matrix.batch_count).and_then(|n| n.checked_mul(real_size)).ok_or(INVALID_SIZE)?;
    }
    if matrix.batch_count > 1 {
        ensure!(matrix.offsets_batch_stride == 0, NOT_IMPLEMENTED);
        let stride = matrix.batch_stride;
        ensure!(stride == 0 || stride >= values, INVALID_SIZE);
        (matrix.batch_count - 1)
            .checked_mul(stride)
            .and_then(|offset| offset.checked_add(values))
            .and_then(|values| values.checked_mul(element_size))
            .ok_or(INVALID_SIZE)?;
    }
    ensure!(matrix.descr.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
    ensure!(matrix.descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    Ok(())
}

fn workspace(family: Family, matrix: &SpMat, stage: u32) -> Result<usize> {
    supported(family, matrix)?;
    ensure!(stage <= COMPUTE, INVALID_VALUE);
    let rows = matrix.rows as usize;
    if rows == 0 {
        return Ok(0);
    }
    if stage == ANALYSIS {
        Ok(crate::trm::analysis_bytes(matrix.rows))
    } else {
        // The numerical kernels are enqueued in batch order on the same stream and reuse the row flags.
        Ok(256 + (rows * 4).next_multiple_of(256))
    }
}

unsafe fn execute<T: Scalar>(
    h: &Handle,
    descriptor: &mut Descriptor,
    matrix: &SpMat,
    pattern: &Pattern,
    stage: u32,
    temp: *mut c_void,
) -> Result {
    let fact = descriptor.family.analysis();
    let family = fact.fam(pattern.bsr);
    let pat = trm::Pattern {
        m: pattern.rows,
        nnz: pattern.nnz,
        ptr: pattern.row,
        ind: pattern.col,
        i: pattern.offsets,
        j: pattern.indices,
        base: pattern.base.into(),
    };
    let wide = pat.j == Idx::I64;
    let width = pat.j.size();
    if stage == ANALYSIS {
        let mut first = MatInfo::default();
        unsafe { precond::factor_matrix(h, &mut first, fact, matrix, pat, matrix.val.cast::<T>(), Some(FORCE), temp) }?;
        let original = trm::pivot(h, &mut first, family, wide)?.mem.as_ptr::<u8>();
        // The legacy kernels retain two minima. The third slot keeps the symbolic minimum for subsequent runs.
        unsafe { copy(h.stream, original.add(2 * width).cast(), original.cast(), width) }?;
        let mut infos = Vec::new();
        infos.try_reserve_exact(pattern.value_batches()).map_err(|_| MEMORY_ERROR)?;
        infos.push(first);
        for _ in 1..pattern.value_batches() {
            let mut next = infos[0].clone();
            next.clear(&crate::trm::pivot_key(family));
            let pivot = trm::pivot(h, &mut next, family, wide)?.ptr();
            copy(h.stream, pivot.cast(), original.cast(), 3 * width)?;
            infos.push(next);
        }
        // rocSPARSE's analysis stage has completed when it returns to the caller.
        sync(h.stream)?;
        descriptor.infos = infos;
        return Ok(());
    }

    let diagonal_bytes = matrix.rows as usize * size_of::<T::Real>();
    let diagonal = descriptor.diagonal.cast::<u8>();
    for (batch, info) in descriptor.infos.iter_mut().enumerate() {
        let pivot = trm::pivot(h, info, family, wide)?.mem.as_ptr::<u8>();
        unsafe {
            copy(h.stream, pivot.cast(), pivot.add(2 * width).cast(), width)?;
            copy(h.stream, pivot.add(width).cast(), pivot.add(2 * width).cast(), width)?;
        }
        let values = matrix.val.cast::<T>().wrapping_add(batch * pattern.batch_stride);
        if descriptor.family == Family::Ldlt {
            let dst = diagonal.wrapping_add(batch * diagonal_bytes).cast();
            unsafe { precond::ldlt_csr(h, info, &pat, values, dst, info.ic0_tol, temp) }?;
        } else {
            unsafe { precond::factor_matrix(h, info, fact, matrix, pat, values, None, temp) }?;
        }
    }
    if descriptor.family == Family::Ldlt && pattern.batch_stride == 0 {
        // A zero stride reuses the value array. Factor it once and copy its real diagonal to each batch's output.
        for batch in 1..pattern.batch_count {
            let dst = diagonal.wrapping_add(batch * diagonal_bytes).cast();
            copy(h.stream, dst, diagonal.cast(), diagonal_bytes)?;
        }
    }
    Ok(())
}

unsafe fn run(
    h: &Handle,
    descriptor: &mut Descriptor,
    a: rocsparse_const_spmat_descr,
    p: rocsparse_spmat_descr,
    stage: u32,
    bytes: usize,
    temp: *mut c_void,
) -> Result {
    ptr!(a, p);
    ensure!(std::ptr::eq(a, p.cast_const()), NOT_IMPLEMENTED);
    let matrix = unsafe { SpMat::get(a) }?;
    let required = workspace(descriptor.family, matrix, stage)?;
    ensure!(bytes >= required && (bytes > 0 || temp.is_null()), INVALID_SIZE);
    ensure!(bytes == 0 || !temp.is_null(), INVALID_POINTER);
    ensure!(descriptor.data_type == Some(matrix.data_type), NOT_IMPLEMENTED);
    ensure!(descriptor.algorithm == 0, INVALID_VALUE);
    ensure!(!matrix.constant || stage == ANALYSIS, INVALID_POINTER);
    ensure!(matrix.rows == 0 || !matrix.row.is_null(), INVALID_POINTER);
    ensure!(matrix.nnz == 0 || (!matrix.col.is_null() && !matrix.val.is_null()), INVALID_POINTER);
    let pattern = Pattern {
        descr: a,
        rows: matrix.rows,
        nnz: matrix.nnz,
        row: matrix.row,
        col: matrix.col,
        offsets: Idx::of(matrix.row_type)?,
        indices: Idx::of(matrix.col_type)?,
        base: matrix.base,
        bsr: matrix.format == rocsparse_format_::rocsparse_format_bsr,
        block_dim: matrix.block_dim,
        block_dir: matrix.block_dir,
        batch_count: matrix.batch_count as usize,
        batch_stride: matrix.batch_stride as usize,
    };
    if stage == ANALYSIS {
        ensure!(descriptor.pattern.is_none() && descriptor.policy.is_some_and(|p| p <= FORCE), INVALID_VALUE);
    } else {
        ensure!(descriptor.pattern.as_ref() == Some(&pattern), INVALID_VALUE);
        descriptor.prepare_compute(h, descriptor.family.analysis(), matrix.data_type)?;
        if descriptor.family == Family::Ldlt {
            ptr!(descriptor.diagonal);
            if matrix.rows > 0 {
                ensure!(!is_host(descriptor.diagonal), INVALID_POINTER);
            }
        }
    }
    if matrix.rows > 0 {
        unsafe {
            match matrix.data_type {
                rocsparse_datatype_f32_r => execute::<f32>(h, descriptor, matrix, &pattern, stage, temp),
                rocsparse_datatype_f64_r => execute::<f64>(h, descriptor, matrix, &pattern, stage, temp),
                rocsparse_datatype_f32_c => {
                    execute::<rocsparse_float_complex>(h, descriptor, matrix, &pattern, stage, temp)
                }
                _ => execute::<rocsparse_double_complex>(h, descriptor, matrix, &pattern, stage, temp),
            }
        }?;
    }
    if stage == ANALYSIS {
        descriptor.pattern = Some(pattern);
    }
    Ok(())
}

macro_rules! factorization {
    ($family:expr, $factor:ident, $size:ident, $create:ident, $destroy:ident, $get:ident, $set:ident) => {
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $create(
            _handle: rocsparse_handle,
            descr: *mut FactorDescr,
            _error: *mut rocsparse_error,
        ) -> rocsparse_status {
            crate::entry::call(stringify!($create), || {
                let Some(descr) = (unsafe { descr.as_mut() }) else { return INVALID_POINTER };
                *descr = Box::into_raw(Box::new(Descriptor::new($family))).cast();
                SUCCESS
            })
        }

        #[unsafe(no_mangle)]
        unsafe extern "C" fn $destroy(
            _handle: rocsparse_handle,
            descr: FactorDescr,
            _error: *mut rocsparse_error,
        ) -> rocsparse_status {
            crate::entry::call(stringify!($destroy), || {
                if descr.is_null() {
                    return SUCCESS;
                }
                let destroy = || -> Result {
                    unsafe { Descriptor::get(descr, $family) }?;
                    drop(unsafe { Box::from_raw(descr.cast::<Descriptor>()) });
                    Ok(())
                };
                destroy().out()
            })
        }

        #[unsafe(no_mangle)]
        unsafe extern "C" fn $get(
            handle: rocsparse_handle,
            descr: FactorDescr,
            property: u32,
            output: *mut c_void,
            size: usize,
            _error: *mut rocsparse_error,
        ) -> rocsparse_status {
            crate::entry::call(stringify!($get), || {
                let get = || -> Result {
                    let h = unsafe { Handle::get(handle) }?;
                    unsafe { Descriptor::get(descr, $family) }?.output(h, property, output, size)
                };
                get().out()
            })
        }

        #[unsafe(no_mangle)]
        unsafe extern "C" fn $set(
            handle: rocsparse_handle,
            descr: FactorDescr,
            property: u32,
            input: *const c_void,
            size: usize,
            _error: *mut rocsparse_error,
        ) -> rocsparse_status {
            crate::entry::call(stringify!($set), || {
                let set = || -> Result {
                    let h = unsafe { Handle::get(handle) }?;
                    unsafe { Descriptor::get(descr, $family) }?.configure(h.pointer_mode, property, input, size)
                };
                set().out()
            })
        }

        #[unsafe(no_mangle)]
        unsafe extern "C" fn $size(
            handle: rocsparse_handle,
            descr: FactorDescr,
            a: rocsparse_const_spmat_descr,
            p: rocsparse_const_spmat_descr,
            stage: u32,
            bytes: *mut usize,
            _error: *mut rocsparse_error,
        ) -> rocsparse_status {
            crate::entry::call(stringify!($size), || {
                let size = || -> Result {
                    checkarg_handle!(0, handle);
                    let descr = unsafe { Descriptor::get(descr, $family) }?;
                    ptr!(a, p);
                    ensure!(std::ptr::eq(a, p), NOT_IMPLEMENTED);
                    let bytes = unsafe { bytes.as_mut() }.ok_or(INVALID_POINTER)?;
                    *bytes = workspace(descr.family, unsafe { SpMat::get(a) }?, stage)?;
                    Ok(())
                };
                size().out()
            })
        }

        #[unsafe(no_mangle)]
        unsafe extern "C" fn $factor(
            handle: rocsparse_handle,
            descr: FactorDescr,
            a: rocsparse_const_spmat_descr,
            p: rocsparse_spmat_descr,
            stage: u32,
            bytes: usize,
            buffer: *mut c_void,
            _error: *mut rocsparse_error,
        ) -> rocsparse_status {
            crate::entry::call(stringify!($factor), || {
                let compute = || -> Result {
                    let h = unsafe { Handle::get(handle) }?;
                    let descr = unsafe { Descriptor::get(descr, $family) }?;
                    unsafe { run(h, descr, a, p, stage, bytes, buffer) }
                };
                compute().out()
            })
        }
    };
}

factorization!(
    Family::Ic,
    rocsparse_spic0,
    rocsparse_spic0_buffer_size,
    rocsparse_spic0_descr_create,
    rocsparse_spic0_descr_destroy,
    rocsparse_spic0_get_output,
    rocsparse_spic0_set_input
);
factorization!(
    Family::Ilu,
    rocsparse_spilu0,
    rocsparse_spilu0_buffer_size,
    rocsparse_spilu0_descr_create,
    rocsparse_spilu0_descr_destroy,
    rocsparse_spilu0_get_output,
    rocsparse_spilu0_set_input
);
factorization!(
    Family::Ldlt,
    rocsparse_spildlt0,
    rocsparse_spildlt0_buffer_size,
    rocsparse_spildlt0_descr_create,
    rocsparse_spildlt0_descr_destroy,
    rocsparse_spildlt0_get_output,
    rocsparse_spildlt0_set_input
);
