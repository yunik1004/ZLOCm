//! rocSPARSE's objects as zlocm keeps them: each opaque handle type of the API points at one of these structures,
//! boxed (`Box::into_raw` when created, `Box::from_raw` when destroyed). Their fields follow rocSPARSE's own
//! (`_rocsparse_*` of its sources), so the accessors answer as rocSPARSE's do.

use crate::core::*;
use std::any::Any;
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::rc::Rc;
use zlocm_cuda::CUstream;
use zlocm_rocsparse_sys::*;

/// `rocsparse_handle`: the stream work goes to, how scalars are passed, the cuSPARSE handle calls forward to, and
/// the context it was made in (the HIP device's then, as rocSPARSE's handle keeps its device), current for its calls.
pub struct Handle {
    pub stream: CUstream,
    pub pointer_mode: rocsparse_pointer_mode,
    pub cusparse: crate::nv::cusparseHandle_t,
    pub ctx: zlocm_cuda::CUcontext,
    /// Device memory of the handle (rocSPARSE's handle allocates its own buffer too), where results returned to
    /// the host are computed.
    pub scratch: DevMem,
    /// The rocBLAS handle (`blas_handle`), on this handle's stream and pointer mode; null without rocBLAS.
    pub blas: crate::rocblas::Blas,
}

impl Handle {
    /// The handle `h` points at; its context is current until the entry point returns.
    ///
    /// # Safety
    /// `h` is null or a handle `rocsparse_create_handle` made and not destroyed.
    pub unsafe fn get<'a>(h: rocsparse_handle) -> Result<&'a mut Handle> {
        if h.is_null() {
            crate::debug::arg_error("handle", INVALID_HANDLE, crate::debug::Wrong::Handle, file!(), line!());
        }
        // SAFETY: the caller's.
        let h: &mut Handle = unsafe { obj(h, INVALID_HANDLE) }?;
        zlocm_kernels::device::bind(h.ctx).map_err(|_| INTERNAL_ERROR)?;
        Ok(h)
    }

    /// Whether scalars are device pointers.
    pub fn device_scalars(&self) -> bool {
        self.pointer_mode == rocsparse_pointer_mode_::rocsparse_pointer_mode_device
    }

    /// The cuSPARSE handle, set to this handle's stream and pointer mode.
    pub fn nv(&self) -> Result<crate::nv::cusparseHandle_t> {
        crate::nv::nv!(cusparseSetStream(self.cusparse, self.stream.cast()))?;
        crate::nv::nv!(cusparseSetPointerMode(self.cusparse, self.pointer_mode))?;
        Ok(self.cusparse)
    }

    /// A scalar argument for a kernel: read on the device in device pointer mode, else taken from the host now.
    /// `INVALID_POINTER` when null.
    pub fn scal<T: Copy + Default>(&self, p: *const T) -> Result<Scal<T>> {
        ptr!(p);
        Ok(if self.device_scalars() {
            Scal { p, v: T::default() }
        } else {
            // SAFETY: a host scalar, the API's contract.
            Scal { p: std::ptr::null(), v: unsafe { *p } }
        })
    }

    /// Writes a result the API returns through `dst`, a device pointer in device pointer mode, else a host one:
    /// `f` writes it to device memory it is given, copied to the host afterwards in host mode.
    pub fn result<T: Copy + Default>(&self, dst: *mut T, f: impl FnOnce(*mut T) -> Result) -> Result {
        ptr!(dst);
        if self.device_scalars() {
            return f(dst);
        }
        debug_assert!(size_of::<T>() <= SCRATCH);
        f(self.scratch.as_ptr())?;
        let v = download1(self.stream, self.scratch.as_ptr::<T>())?;
        // SAFETY: a host pointer, the API's contract.
        unsafe { dst.write(v) };
        Ok(())
    }

    /// A launch of the kernel `name` of `kernels` over `n` threads in blocks of 256 on this handle's stream.
    ///
    /// # Safety
    /// `args` are the kernel's parameters, as `zlocm_kernels::Kernels::launch` requires.
    pub unsafe fn launch(
        &self,
        kernels: &zlocm_kernels::Kernels,
        name: &str,
        n: u64,
        args: &[*const c_void],
    ) -> Result {
        // SAFETY: the caller's.
        unsafe { self.launch_shape(kernels, name, zlocm_kernels::Shape::linear(n.max(1), 256), args) }
    }

    /// A launch of the kernel `name` of `kernels` with `shape` on this handle's stream. What a failed launch reports
    /// is returned only when launches are debugged (`ROCSPARSE_DEBUG_KERNEL_LAUNCH`), as rocSPARSE's
    /// `RETURN_IF_HIPLAUNCHKERNELGGL_ERROR` does.
    ///
    /// # Safety
    /// `args` are the kernel's parameters, as `zlocm_kernels::Kernels::launch` requires.
    pub unsafe fn launch_shape(
        &self,
        kernels: &zlocm_kernels::Kernels,
        name: &str,
        shape: zlocm_kernels::Shape,
        args: &[*const c_void],
    ) -> Result {
        let debug = crate::debug::kernel_launch();
        if debug {
            crate::debug::hip_check(crate::debug::hip_last_error(), Some("prior to hipLaunchKernelGGL"))?;
        }
        // SAFETY: the caller's.
        let Err(e) = (unsafe { kernels.launch(name, shape, self.stream, args) }) else { return Ok(()) };
        zlocm_entry::warn_once(&format!("rocsparse kernel {name}: CUDA error {e}"));
        if !debug {
            // rocSPARSE's RETURN_IF_HIPLAUNCHKERNELGGL_ERROR drops what the launch reports.
            return Ok(());
        }
        // HIP's error codes are CUDA's (as zlocm-hip returns them).
        crate::debug::hip_check(e, None)
    }
}

/// The bytes of a handle's device memory: rocSPARSE's handle buffer (rocsparse_handle.cpp: the larger of 1 MiB and
/// what coomv's segmented algorithm needs, 40 KiB on gfx950), whose first 256 bytes also hold results returned to
/// the host.
pub const SCRATCH: usize = 1 << 20;

/// `rocsparse_mat_descr`.
#[derive(Clone, Copy, Debug)]
pub struct MatDescr {
    pub mtype: rocsparse_matrix_type,
    pub fill: rocsparse_fill_mode,
    pub diag: rocsparse_diag_type,
    pub base: rocsparse_index_base,
    pub storage: rocsparse_storage_mode,
}

impl Default for MatDescr {
    fn default() -> Self {
        Self {
            mtype: rocsparse_matrix_type_::rocsparse_matrix_type_general,
            fill: rocsparse_fill_mode_::rocsparse_fill_mode_lower,
            diag: rocsparse_diag_type_::rocsparse_diag_type_non_unit,
            base: rocsparse_index_base_::rocsparse_index_base_zero,
            storage: rocsparse_storage_mode_::rocsparse_storage_mode_sorted,
        }
    }
}

impl MatDescr {
    /// The descriptor `d` points at; `INVALID_POINTER` when null.
    ///
    /// # Safety
    /// `d` is null or a descriptor `rocsparse_create_mat_descr` made and not destroyed.
    pub unsafe fn get<'a>(d: rocsparse_mat_descr) -> Result<&'a MatDescr> {
        // SAFETY: the caller's.
        unsafe { obj_ref(d, INVALID_POINTER) }
    }

    pub fn unit(&self) -> bool {
        self.diag == rocsparse_diag_type_::rocsparse_diag_type_unit
    }

    pub fn upper(&self) -> bool {
        self.fill == rocsparse_fill_mode_::rocsparse_fill_mode_upper
    }
}

/// `rocsparse_mat_info`: what analyses leave for later calls, each under its own key (the module and what tells
/// analyses of the same kind apart, such as the fill mode), and the settings rocSPARSE keeps there. Copies of an
/// info share its analyses, as rocSPARSE's do; what changes after an analysis (a pivot found by a solve) is kept in
/// cells of the value.
#[derive(Default, Clone)]
pub struct MatInfo {
    pub slots: HashMap<String, Rc<dyn Any>>,
    /// `rocsparse_csrilu0_set_tolerance` and `rocsparse_csric0_set_tolerance`.
    pub ilu0_tol: f64,
    pub ic0_tol: f64,
}

impl MatInfo {
    /// The info `i` points at; `INVALID_POINTER` when null.
    ///
    /// # Safety
    /// `i` is null or an info `rocsparse_create_mat_info` made and not destroyed.
    pub unsafe fn get<'a>(i: rocsparse_mat_info) -> Result<&'a mut MatInfo> {
        // SAFETY: the caller's.
        unsafe { obj(i, INVALID_POINTER) }
    }

    /// The value under `key`, if there is one of type `T`.
    pub fn slot<T: 'static>(&self, key: &str) -> Option<Rc<T>> {
        self.slots.get(key).and_then(|b| b.clone().downcast().ok())
    }

    /// Sets the value under `key`.
    pub fn set<T: 'static>(&mut self, key: &str, v: T) {
        self.slots.insert(key.to_string(), Rc::new(v));
    }

    /// Removes every value whose key starts with `prefix`.
    pub fn clear(&mut self, prefix: &str) {
        self.slots.retain(|k, _| !k.starts_with(prefix));
    }
}

/// `rocsparse_hyb_mat`: an ELL part and a COO part, in device memory the matrix owns.
pub struct HybMat {
    pub m: rocsparse_int,
    pub n: rocsparse_int,
    pub partition: rocsparse_hyb_partition,
    pub ell_width: rocsparse_int,
    pub ell_nnz: i64,
    pub ell_col_ind: Option<DevMem>,
    pub ell_val: Option<DevMem>,
    pub coo_nnz: rocsparse_int,
    pub coo_row_ind: Option<DevMem>,
    pub coo_col_ind: Option<DevMem>,
    pub coo_val: Option<DevMem>,
    pub data_type: rocsparse_datatype,
}

impl Default for HybMat {
    fn default() -> Self {
        Self {
            m: 0,
            n: 0,
            partition: rocsparse_hyb_partition_::rocsparse_hyb_partition_auto,
            ell_width: 0,
            ell_nnz: 0,
            ell_col_ind: None,
            ell_val: None,
            coo_nnz: 0,
            coo_row_ind: None,
            coo_col_ind: None,
            coo_val: None,
            data_type: rocsparse_datatype_::rocsparse_datatype_f32_r,
        }
    }
}

impl HybMat {
    /// The matrix `h` points at; `INVALID_POINTER` when null.
    ///
    /// # Safety
    /// `h` is null or a matrix `rocsparse_create_hyb_mat` made and not destroyed.
    pub unsafe fn get<'a>(h: rocsparse_hyb_mat) -> Result<&'a mut HybMat> {
        // SAFETY: the caller's.
        unsafe { obj(h, INVALID_POINTER) }
    }

    /// A pointer to an owned part (null when absent).
    pub fn ptr<T>(m: &Option<DevMem>) -> *mut T {
        m.as_ref().map_or(std::ptr::null_mut(), |m| m.as_ptr())
    }
}

/// `rocsparse_color_info`: holds nothing, but each has its own address (a boxed zero-sized value would not).
#[derive(Default, Clone, Copy)]
pub struct ColorInfo {
    _distinct: u8,
}

/// `rocsparse_spvec_descr`.
#[derive(Clone, Copy, Debug)]
pub struct SpVec {
    pub size: i64,
    pub nnz: i64,
    pub idx: *mut c_void,
    pub val: *mut c_void,
    pub idx_type: rocsparse_indextype,
    pub data_type: rocsparse_datatype,
    pub base: rocsparse_index_base,
}

/// `rocsparse_spmat_descr`. The pointers mean, by format: CSR `row` row offsets, `col` column indices; CSC `row`
/// row indices, `col` column offsets; COO `row` and `col` the indices; COO AoS `ind` the interleaved pairs; ELL and
/// blocked ELL `col` the column indices; sliced ELL `row` the slice offsets, `col` the column indices; BSR `row` the
/// block row offsets, `col` the block column indices. `row_type` and `col_type` are their index types.
pub struct SpMat {
    pub format: rocsparse_format,
    pub rows: i64,
    pub cols: i64,
    pub nnz: i64,
    pub row: *mut c_void,
    pub col: *mut c_void,
    pub ind: *mut c_void,
    pub val: *mut c_void,
    pub row_type: rocsparse_indextype,
    pub col_type: rocsparse_indextype,
    pub data_type: rocsparse_datatype,
    pub base: rocsparse_index_base,
    /// The attributes `rocsparse_spmat_set_attribute` sets (the index base too).
    pub descr: MatDescr,
    /// What operations on the matrix analyse, kept between their stages.
    pub info: MatInfo,
    pub block_dir: rocsparse_direction,
    pub block_dim: i64,
    pub ell_cols: i64,
    pub ell_width: i64,
    pub sell_slice_size: i64,
    pub sell_colval_size: i64,
    pub batch_count: i64,
    pub batch_stride: i64,
    pub offsets_batch_stride: i64,
    pub columns_values_batch_stride: i64,
    /// Made by a `const` constructor: its data is read only.
    pub constant: bool,
    /// rocSPARSE's `analysed`: an SpMV analysis of the matrix is kept (in `info`); setting the CSR, CSC or BSR
    /// pointers clears it.
    pub analysed: bool,
    /// rocSPARSE's `descr->max_nnz_per_row` of the matrix: set by the atomic COO SpMV analysis, 0 until then.
    pub max_nnz_per_row: std::cell::Cell<i64>,
}

impl SpMat {
    /// A descriptor of `format` with nothing set but its defaults (one batch).
    pub fn new(format: rocsparse_format) -> Self {
        Self {
            format,
            rows: 0,
            cols: 0,
            nnz: 0,
            row: std::ptr::null_mut(),
            col: std::ptr::null_mut(),
            ind: std::ptr::null_mut(),
            val: std::ptr::null_mut(),
            row_type: rocsparse_indextype_::rocsparse_indextype_i32,
            col_type: rocsparse_indextype_::rocsparse_indextype_i32,
            data_type: rocsparse_datatype_::rocsparse_datatype_f32_r,
            base: rocsparse_index_base_::rocsparse_index_base_zero,
            descr: MatDescr::default(),
            info: MatInfo::default(),
            block_dir: rocsparse_direction_::rocsparse_direction_row,
            block_dim: 0,
            ell_cols: 0,
            ell_width: 0,
            sell_slice_size: 0,
            sell_colval_size: 0,
            batch_count: 1,
            batch_stride: 0,
            offsets_batch_stride: 0,
            columns_values_batch_stride: 0,
            constant: false,
            analysed: false,
            max_nnz_per_row: std::cell::Cell::new(0),
        }
    }

    /// The descriptor `d` points at; `INVALID_POINTER` when null.
    ///
    /// # Safety
    /// `d` is null or a descriptor a `rocsparse_create_*_descr` function made and not destroyed.
    pub unsafe fn get<'a>(d: rocsparse_const_spmat_descr) -> Result<&'a mut SpMat> {
        // SAFETY: the caller's.
        unsafe { obj(d as rocsparse_spmat_descr, INVALID_POINTER) }
    }
}

/// `rocsparse_dnvec_descr`.
#[derive(Clone, Copy, Debug)]
pub struct DnVec {
    pub size: i64,
    pub values: *mut c_void,
    pub data_type: rocsparse_datatype,
    pub batch_count: c_int,
    pub batch_stride: i64,
}

impl DnVec {
    /// # Safety
    /// `d` is null or a descriptor `rocsparse_create_dnvec_descr` made and not destroyed.
    pub unsafe fn get<'a>(d: rocsparse_const_dnvec_descr) -> Result<&'a mut DnVec> {
        // SAFETY: the caller's.
        unsafe { obj(d as rocsparse_dnvec_descr, INVALID_POINTER) }
    }
}

/// `rocsparse_dnmat_descr`.
#[derive(Clone, Copy, Debug)]
pub struct DnMat {
    pub rows: i64,
    pub cols: i64,
    pub ld: i64,
    pub values: *mut c_void,
    pub data_type: rocsparse_datatype,
    pub order: rocsparse_order,
    pub batch_count: i64,
    pub batch_stride: i64,
}

impl DnMat {
    /// # Safety
    /// `d` is null or a descriptor `rocsparse_create_dnmat_descr` made and not destroyed.
    pub unsafe fn get<'a>(d: rocsparse_const_dnmat_descr) -> Result<&'a mut DnMat> {
        // SAFETY: the caller's.
        unsafe { obj(d as rocsparse_dnmat_descr, INVALID_POINTER) }
    }
}

impl SpVec {
    /// # Safety
    /// `d` is null or a descriptor `rocsparse_create_spvec_descr` made and not destroyed.
    pub unsafe fn get<'a>(d: rocsparse_const_spvec_descr) -> Result<&'a mut SpVec> {
        // SAFETY: the caller's.
        unsafe { obj(d as rocsparse_spvec_descr, INVALID_POINTER) }
    }
}

/// Puts `v` in a box and returns it as the API's opaque pointer type `P`.
pub fn boxed<T, P>(v: T) -> *mut P {
    Box::into_raw(Box::new(v)) as *mut P
}

/// Drops the boxed object `p` points at (nothing when null).
///
/// # Safety
/// `p` is null or came from `boxed::<T, _>` and is not used again.
pub unsafe fn unbox<T, P>(p: *mut P) {
    if !p.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(p as *mut T) });
    }
}
