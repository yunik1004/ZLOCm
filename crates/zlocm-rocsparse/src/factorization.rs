//! Descriptor-based rocSPARSE 7.14 factorizations for CSR matrices. The 7.14.1 interfaces
//! require A and P to be the same descriptor. ILDLT0 shares the IC0 analysis and writes
//! its real diagonal into a separate device array.

use crate::core::*;
use crate::descr::{Handle, MatInfo, SpMat};
use crate::entry::Out;
use crate::precond::{self, BOOST, Boost, Fact};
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
}

struct Descriptor {
    family: Family,
    algorithm: u32,
    policy: Option<rocsparse_analysis_policy>,
    data_type: Option<rocsparse_datatype>,
    pattern: Option<Pattern>,
    info: MatInfo,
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
            info: MatInfo::default(),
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
        match fact {
            Fact::Ic => self.info.ic0_tol = tolerance,
            Fact::Ilu => self.info.ilu0_tol = tolerance,
        }
        if self.boost {
            let (tol, tol_f64, tol_mode) = self.boost_tolerance.ok_or(INVALID_POINTER)?;
            let (val, val_mode) = self.boost_value.ok_or(INVALID_POINTER)?;
            ensure!(tol_mode == h.pointer_mode && val_mode == h.pointer_mode, NOT_IMPLEMENTED);
            ensure!(
                tol_f64 || matches!(data_type, rocsparse_datatype_f32_r | rocsparse_datatype_f32_c),
                NOT_IMPLEMENTED
            );
            self.info.set(BOOST, Boost { tol, tol_f64, val });
        } else {
            self.info.clear(BOOST);
        }
        Ok(())
    }

    fn pivot(&mut self, h: &Handle, fact: Fact) -> Result<Option<*mut i32>> {
        if self.pattern.as_ref().is_some_and(|p| p.rows == 0) {
            return Ok(None);
        }
        ensure!(self.pattern.is_some(), INVALID_VALUE);
        Ok(Some(crate::trm::pivot(h, &mut self.info, fact.fam(false), false)?.ptr()))
    }

    fn output(&mut self, h: &Handle, property: u32, data: *mut c_void, bytes: usize) -> Result {
        ptr!(data);
        let fact = self.family.analysis();
        let by_position = match property {
            0 => false,
            1 => true,
            _ => return Err(INVALID_VALUE),
        };
        ensure!(bytes == if by_position { size_of::<i64>() } else { size_of::<u32>() }, INVALID_VALUE);
        let pivot = self.pivot(h, fact)?;
        if h.device_scalars() {
            if let Some(pivot) = pivot {
                let position = i32::from(by_position);
                return unsafe {
                    h.launch(&crate::kernels::prec, "sparse_factor_output", 1, &args![pivot, position, data])
                };
            }
            return memset(h.stream, data, if by_position { 0xff } else { 0 }, bytes);
        }
        let (kind, index) = if let Some(pivot) = pivot {
            let values = download(h.stream, pivot, 3)?;
            let [exact, near, symbolic] = [values[0], values[1], values[2]];
            if symbolic <= exact && symbolic <= near && symbolic != i32::MAX {
                (1, i64::from(symbolic))
            } else if exact <= near && exact != i32::MAX {
                (2, i64::from(exact))
            } else if near != i32::MAX {
                (3, i64::from(near))
            } else {
                (0, -1)
            }
        } else {
            (0, -1)
        };
        if by_position {
            unsafe { data.cast::<i64>().write_unaligned(index) };
        } else {
            unsafe { data.cast::<u32>().write_unaligned(kind) };
        }
        Ok(())
    }
}

fn supported(matrix: &SpMat) -> Result {
    use rocsparse_indextype_::rocsparse_indextype_i32;
    ensure!(matrix.format == rocsparse_format_::rocsparse_format_csr && matrix.batch_count == 1, NOT_IMPLEMENTED);
    ensure!(matrix.row_type == rocsparse_indextype_i32 && matrix.col_type == rocsparse_indextype_i32, NOT_IMPLEMENTED);
    ensure!(
        matches!(
            matrix.data_type,
            rocsparse_datatype_f32_r | rocsparse_datatype_f64_r | rocsparse_datatype_f32_c | rocsparse_datatype_f64_c
        ),
        NOT_IMPLEMENTED
    );
    ensure!(matrix.rows == matrix.cols, INVALID_SIZE);
    ensure!(matrix.rows < i32::MAX.into() && matrix.nnz <= i32::MAX.into(), NOT_IMPLEMENTED);
    ensure!(matrix.descr.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
    ensure!(matrix.descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    Ok(())
}

fn workspace(matrix: &SpMat, stage: u32) -> Result<usize> {
    supported(matrix)?;
    ensure!(stage <= COMPUTE, INVALID_VALUE);
    let rows = matrix.rows as usize;
    if rows == 0 {
        return Ok(0);
    }
    if stage == ANALYSIS {
        Ok(crate::trm::analysis_bytes(matrix.rows))
    } else {
        Ok(256 + (rows * 4).next_multiple_of(256))
    }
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
    let fact = descriptor.family.analysis();
    let matrix = unsafe { SpMat::get(a) }?;
    let required = workspace(matrix, stage)?;
    ensure!(bytes >= required && (bytes > 0 || temp.is_null()), INVALID_SIZE);
    ensure!(bytes == 0 || !temp.is_null(), INVALID_POINTER);
    ensure!(descriptor.data_type == Some(matrix.data_type), NOT_IMPLEMENTED);
    ensure!(descriptor.algorithm == 0, INVALID_VALUE);
    ensure!(!matrix.constant || stage == ANALYSIS, INVALID_POINTER);
    ensure!(matrix.rows == 0 || !matrix.row.is_null(), INVALID_POINTER);
    ensure!(matrix.nnz == 0 || (!matrix.col.is_null() && !matrix.val.is_null()), INVALID_POINTER);
    let pattern = Pattern { descr: a, rows: matrix.rows, nnz: matrix.nnz, row: matrix.row, col: matrix.col };
    if stage == ANALYSIS {
        ensure!(descriptor.pattern.is_none() && descriptor.policy.is_some_and(|p| p <= FORCE), INVALID_VALUE);
    } else {
        ensure!(descriptor.pattern.as_ref() == Some(&pattern), INVALID_VALUE);
        descriptor.prepare_compute(h, fact, matrix.data_type)?;
        if descriptor.family == Family::Ldlt {
            ptr!(descriptor.diagonal);
            if matrix.rows > 0 {
                ensure!(!is_host(descriptor.diagonal), INVALID_POINTER);
            }
        }
    }
    if matrix.rows > 0 {
        let factor = |info: &mut MatInfo| unsafe {
            // Keep the analysis and pivots private to this descriptor; a new descriptor starts with its own analysis.
            let analysis = (stage == ANALYSIS).then_some(FORCE);
            if descriptor.family == Family::Ldlt && stage == COMPUTE {
                let (diagonal, tol) = (descriptor.diagonal, info.ic0_tol);
                return match matrix.data_type {
                    rocsparse_datatype_f32_r => precond::ldlt_csr::<f32>(h, info, matrix, diagonal, tol, temp),
                    rocsparse_datatype_f64_r => precond::ldlt_csr::<f64>(h, info, matrix, diagonal, tol, temp),
                    rocsparse_datatype_f32_c => {
                        precond::ldlt_csr::<rocsparse_float_complex>(h, info, matrix, diagonal, tol, temp)
                    }
                    _ => precond::ldlt_csr::<rocsparse_double_complex>(h, info, matrix, diagonal, tol, temp),
                };
            }
            match matrix.data_type {
                rocsparse_datatype_f32_r => precond::factor_csr::<f32>(h, info, fact, matrix, analysis, temp),
                rocsparse_datatype_f64_r => precond::factor_csr::<f64>(h, info, fact, matrix, analysis, temp),
                rocsparse_datatype_f32_c => {
                    precond::factor_csr::<rocsparse_float_complex>(h, info, fact, matrix, analysis, temp)
                }
                _ => precond::factor_csr::<rocsparse_double_complex>(h, info, fact, matrix, analysis, temp),
            }
        };
        let mut next = MatInfo::default();
        let info = if stage == ANALYSIS { &mut next } else { &mut descriptor.info };
        if stage == COMPUTE {
            let pivot = crate::trm::pivot(h, info, fact.fam(false), false)?.ptr();
            // The legacy kernel keeps two minima. The third slot saves the symbolic minimum from analysis.
            unsafe {
                copy(h.stream, pivot.cast(), pivot.add(2).cast(), 4)?;
                copy(h.stream, pivot.add(1).cast(), pivot.add(2).cast(), 4)?;
            }
        }
        factor(info)?;
        if stage == ANALYSIS {
            let pivot = crate::trm::pivot(h, info, fact.fam(false), false)?.ptr();
            unsafe { copy(h.stream, pivot.add(2).cast(), pivot.cast(), 4) }?;
            descriptor.info = next;
        }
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
                    unsafe { Descriptor::get(descr, $family) }?;
                    ptr!(a, p);
                    ensure!(std::ptr::eq(a, p), NOT_IMPLEMENTED);
                    let bytes = unsafe { bytes.as_mut() }.ok_or(INVALID_POINTER)?;
                    *bytes = workspace(unsafe { SpMat::get(a) }?, stage)?;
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
