//! cuSPARSE, loaded on first use, and what the functions written by hand share: the handle's stream and pointer
//! mode, stream-ordered scratch memory, zlocm's kernels, and cuSPARSE descriptors that destroy themselves.
//!
//! A hipSPARSE handle is a cuSPARSE handle, and a matrix descriptor or info object that cuSPARSE has is cuSPARSE's:
//! hipSPARSE's enums have cuSPARSE's values (checked by `tools/gen-hipsparse.py`), so they pass as they are.

use std::ffi::c_void;
use std::sync::OnceLock;
use zlocm_cuda::{CUDA_SUCCESS, CUdeviceptr, CUresult, CUstream, driver};
use zlocm_kernels::{Kernels, Shape};
use zlocm_rocsparse_sys::cusparse::{self as cu, Cusparse};
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

pub type Status = hipsparseStatus_t::Type;

/// cuSPARSE: its functions resolved by name (`api`), and the library for those looked up with hipSPARSE's types.
pub struct Nv {
    pub api: Cusparse,
    raw: libloading::Library,
}

/// cuSPARSE, loaded once (`zlocm_entry::open_nvidia`); `HIPSPARSE_STATUS_NOT_INITIALIZED` when it is not found.
pub fn nv() -> Result<&'static Nv, Status> {
    static NV: OnceLock<Result<Nv, String>> = OnceLock::new();
    let load = || -> Result<Nv, String> {
        let raw = zlocm_entry::open_nvidia("libcusparse.so.12")?;
        let lib = zlocm_entry::open_nvidia("libcusparse.so.12")?;
        // SAFETY: cuSPARSE's functions with the declarations of its header.
        let api = unsafe { Cusparse::from_library(lib) }.map_err(|e| e.to_string())?;
        Ok(Nv { api, raw })
    };
    NV.get_or_init(load).as_ref().map_err(|e| {
        zlocm_entry::warn_once(&format!("hipSPARSE: {e}"));
        HIPSPARSE_STATUS_NOT_INITIALIZED
    })
}

/// The cuSPARSE function `name` (NUL-terminated) as the type `F`, looked up once into `cell`.
///
/// # Safety
/// `F` is the function's type, or one of the same ABI.
pub unsafe fn function<F: Copy + Send + Sync>(cell: &OnceLock<Option<F>>, name: &str) -> Result<F, Status> {
    let nv = nv()?;
    // SAFETY: the caller's.
    let f = *cell.get_or_init(|| unsafe { nv.raw.get::<F>(name.as_bytes()).ok().map(|f| *f) });
    f.ok_or_else(|| {
        zlocm_entry::warn_once(&format!("hipSPARSE: libcusparse has no {}", name.trim_end_matches('\0')));
        HIPSPARSE_STATUS_NOT_SUPPORTED
    })
}

/// `Err` unless cuSPARSE's status `s` is success; its values are hipSPARSE's.
pub fn check(s: u32) -> Result<(), Status> {
    if s == HIPSPARSE_STATUS_SUCCESS { Ok(()) } else { Err(s) }
}

/// The hipSPARSE status of a CUDA driver failure: memory for allocations, execution for the rest.
fn driver_status(r: CUresult) -> Status {
    match r {
        2 => HIPSPARSE_STATUS_ALLOC_FAILED,
        _ => HIPSPARSE_STATUS_EXECUTION_FAILED,
    }
}

fn cuda(r: CUresult) -> Result<(), Status> {
    if r == CUDA_SUCCESS { Ok(()) } else { Err(driver_status(r)) }
}

/// The cuSPARSE handle of a hipSPARSE handle.
pub fn cu(h: hipsparseHandle_t) -> cu::cusparseHandle_t {
    h.cast()
}

/// What a function needs of its handle: cuSPARSE, the cuSPARSE handle, its stream, and whether scalars are device
/// pointers. A null handle is `HIPSPARSE_STATUS_NOT_INITIALIZED`, as cuSPARSE answers it.
pub struct Ctx {
    pub nv: &'static Nv,
    pub h: cu::cusparseHandle_t,
    pub stream: CUstream,
    pub device: bool,
}

impl Ctx {
    pub fn new(handle: hipsparseHandle_t) -> Result<Self, Status> {
        let nv = nv()?;
        if handle.is_null() {
            return Err(HIPSPARSE_STATUS_NOT_INITIALIZED);
        }
        let h = cu(handle);
        let (mut stream, mut mode) = (std::ptr::null_mut(), 0);
        // SAFETY: a cuSPARSE handle; the calls write their results.
        unsafe {
            check(nv.api.cusparseGetStream(h, &mut stream))?;
            check(nv.api.cusparseGetPointerMode(h, &mut mode))?;
        }
        Ok(Self {
            nv,
            h,
            stream: stream.cast(),
            device: mode == cu::cusparsePointerMode_t::CUSPARSE_POINTER_MODE_DEVICE,
        })
    }

    /// A scalar argument as a kernel takes it: the device pointer in device pointer mode (null otherwise), and the
    /// value in host mode (the default value otherwise, or for a null pointer).
    ///
    /// # Safety
    /// `p` is null or valid for the pointer mode.
    pub unsafe fn scalar<T: Copy + Default>(&self, p: *const T) -> (*const T, T) {
        if self.device || p.is_null() {
            (if self.device { p } else { std::ptr::null() }, T::default())
        } else {
            // SAFETY: the caller's: a host value.
            (std::ptr::null(), unsafe { *p })
        }
    }

    /// Writes `value` to `p`, a host or a device pointer by the pointer mode (on the stream; a host write once the
    /// stream's work is done). Nothing for a null pointer.
    ///
    /// # Safety
    /// `p` is null or valid for the pointer mode.
    pub unsafe fn put<T: Copy>(&self, p: *mut T, value: T) -> Result<(), Status> {
        if p.is_null() {
            return Ok(());
        }
        if self.device {
            let d = driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
            // SAFETY: a device pointer to a T; the stream is synchronized before `value` goes out of scope.
            unsafe {
                cuda((d.cuMemcpyHtoDAsync_v2)(
                    p as CUdeviceptr,
                    (&raw const value).cast(),
                    size_of::<T>(),
                    self.stream,
                ))?;
            }
            self.sync()
        } else {
            self.sync()?;
            // SAFETY: the caller's: a host pointer.
            unsafe { p.write(value) };
            Ok(())
        }
    }

    /// Waits for the stream's work.
    pub fn sync(&self) -> Result<(), Status> {
        let d = driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
        // SAFETY: the handle's stream.
        cuda(unsafe { (d.cuStreamSynchronize)(self.stream) })
    }

    /// The value at the device pointer `p`, once the stream's work before is done.
    ///
    /// # Safety
    /// `p` is a device pointer to a T.
    pub unsafe fn read<T: Copy + Default>(&self, p: *const T) -> Result<T, Status> {
        let d = driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
        let mut v = T::default();
        // SAFETY: the caller's; `v` outlives the synchronized copy.
        unsafe { cuda((d.cuMemcpyDtoHAsync_v2)((&raw mut v).cast(), p as CUdeviceptr, size_of::<T>(), self.stream))? };
        self.sync()?;
        Ok(v)
    }

    /// Copies `bytes` from `src` to `dst` (device or host pointers) on the stream.
    ///
    /// # Safety
    /// Both are valid for `bytes`.
    pub unsafe fn copy(&self, dst: *mut c_void, src: *const c_void, bytes: usize) -> Result<(), Status> {
        if bytes == 0 {
            return Ok(());
        }
        let d = driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
        // SAFETY: the caller's.
        cuda(unsafe { (d.cuMemcpyAsync)(dst as CUdeviceptr, src as CUdeviceptr, bytes, self.stream) })
    }

    /// `n` 32-bit words of `value` from `p` on the stream.
    ///
    /// # Safety
    /// `p` is device memory of `n` words.
    pub unsafe fn fill32(&self, p: *mut c_void, value: u32, n: usize) -> Result<(), Status> {
        if n == 0 {
            return Ok(());
        }
        let d = driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
        // SAFETY: the caller's.
        cuda(unsafe { (d.cuMemsetD32Async)(p as CUdeviceptr, value, n, self.stream) })
    }

    /// Stream-ordered device memory of `bytes` (at least one), freed on the stream when dropped.
    pub fn scratch(&self, bytes: usize) -> Result<Scratch, Status> {
        Scratch::new(bytes, self.stream)
    }

    /// Launches zlocm's kernel `name` over `n` threads on the stream.
    ///
    /// # Safety
    /// `args` are the kernel's parameters, in order, each of its type, and what they point at is valid for it.
    pub unsafe fn launch(&self, name: &str, n: u64, args: &[*const c_void]) -> Result<(), Status> {
        if n == 0 {
            return Ok(());
        }
        // SAFETY: the caller's.
        unsafe { self.launch_shape(name, Shape::linear(n, 256), args) }
    }

    /// Launches zlocm's kernel `name` with `shape` on the stream.
    ///
    /// # Safety
    /// As `launch`.
    pub unsafe fn launch_shape(&self, name: &str, shape: Shape, args: &[*const c_void]) -> Result<(), Status> {
        // SAFETY: the caller's.
        unsafe { KERNELS.launch(name, shape, self.stream, args) }.map_err(|e| {
            zlocm_entry::warn_once(&format!("hipSPARSE: kernel {name}: CUDA error {e}"));
            driver_status(e)
        })
    }

    /// Runs `f` with the handle in host pointer mode (for scalars zlocm passes itself), restoring the mode after.
    pub fn host_mode<R>(&self, f: impl FnOnce() -> Result<R, Status>) -> Result<R, Status> {
        if !self.device {
            return f();
        }
        let api = &self.nv.api;
        // SAFETY: the handle; the mode is set back whatever `f` returns.
        unsafe { check(api.cusparseSetPointerMode(self.h, cu::cusparsePointerMode_t::CUSPARSE_POINTER_MODE_HOST))? };
        let r = f();
        // SAFETY: as above.
        let back =
            unsafe { api.cusparseSetPointerMode(self.h, cu::cusparsePointerMode_t::CUSPARSE_POINTER_MODE_DEVICE) };
        let r = r?;
        check(back)?;
        Ok(r)
    }

    /// `out[0..=n]` = `base` + the exclusive prefix sums of the `n` ints at `counts`; `out[n]` is the base plus their
    /// total, which is returned when `total` is set (waiting for the stream).
    ///
    /// # Safety
    /// `counts` holds `n` ints and `out` `n + 1`, on the device.
    pub unsafe fn scan(
        &self,
        n: i32,
        counts: *const i32,
        out: *mut i32,
        base: i32,
        total: bool,
    ) -> Result<i32, Status> {
        let t = if total { self.scratch(4)? } else { Scratch::none() };
        let tp = t.ptr::<i32>();
        let shape = Shape { grid: (1, 1, 1), block: (1024, 1, 1), shared: 0 };
        // SAFETY: the caller's.
        unsafe {
            self.launch_shape("exclusive_scan", shape, &zlocm_kernels::args![n, counts, out, base, tp])?;
            if total { self.read(tp) } else { Ok(0) }
        }
    }
}

/// Persistent device memory of `bytes`, for objects that outlive a call (info objects, HYB matrices).
pub fn alloc(bytes: usize) -> Result<CUdeviceptr, Status> {
    let d = driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
    let mut p = 0;
    // SAFETY: writes the new allocation.
    cuda(unsafe { (d.cuMemAlloc_v2)(&mut p, bytes.max(1)) })?;
    Ok(p)
}

/// Frees what `alloc` returned; nothing for 0.
pub fn free(p: CUdeviceptr) {
    if p != 0
        && let Ok(d) = driver()
    {
        // SAFETY: an allocation of `alloc`, no longer used.
        unsafe { (d.cuMemFree_v2)(p) };
    }
}

/// Device memory of one call, allocated and freed in stream order.
pub struct Scratch {
    ptr: CUdeviceptr,
    stream: CUstream,
}

impl Scratch {
    fn new(bytes: usize, stream: CUstream) -> Result<Self, Status> {
        let d = driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
        let mut ptr = 0;
        // SAFETY: writes the new allocation.
        cuda(unsafe { (d.cuMemAllocAsync)(&mut ptr, bytes.max(1), stream) })?;
        Ok(Self { ptr, stream })
    }

    /// No memory: a null pointer.
    pub fn none() -> Self {
        Self { ptr: 0, stream: std::ptr::null_mut() }
    }

    pub fn ptr<T>(&self) -> *mut T {
        self.ptr as *mut T
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if self.ptr != 0
            && let Ok(d) = driver()
        {
            // SAFETY: freed after the stream's work that uses it.
            unsafe { (d.cuMemFreeAsync)(self.ptr, self.stream) };
        }
    }
}

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/sparse.fatbin")));

/// A value type of the typed functions (`S`, `D`, `C`, `Z`).
pub trait Scalar: Copy + Default + Send + Sync + 'static {
    /// The kernels' suffix.
    const SUFFIX: &'static str;
    /// Its `hipDataType` (`cudaDataType`).
    const DATA: hipDataType::Type;
    fn one() -> Self;
}

impl Scalar for f32 {
    const SUFFIX: &'static str = "s";
    const DATA: hipDataType::Type = hipDataType::HIP_R_32F;
    fn one() -> Self {
        1.0
    }
}

impl Scalar for f64 {
    const SUFFIX: &'static str = "d";
    const DATA: hipDataType::Type = hipDataType::HIP_R_64F;
    fn one() -> Self {
        1.0
    }
}

impl Scalar for hipComplex {
    const SUFFIX: &'static str = "c";
    const DATA: hipDataType::Type = hipDataType::HIP_C_32F;
    fn one() -> Self {
        hipComplex { x: 1.0, y: 0.0 }
    }
}

impl Scalar for hipDoubleComplex {
    const SUFFIX: &'static str = "z";
    const DATA: hipDataType::Type = hipDataType::HIP_C_64F;
    fn one() -> Self {
        hipDoubleComplex { x: 1.0, y: 0.0 }
    }
}

/// The name of the typed kernel `base` for `T` (`axpyi_s`).
pub fn kernel<T: Scalar>(base: &str) -> String {
    format!("{base}_{}", T::SUFFIX)
}

/// A matrix descriptor's index base (0 or 1), fill mode, diagonal type and matrix type.
pub struct Descr {
    pub base: i32,
    pub fill: u32,
    pub diag: u32,
    pub kind: u32,
}

impl Descr {
    /// # Safety
    /// `d` is a matrix descriptor.
    pub unsafe fn of(nv: &Nv, d: hipsparseMatDescr_t) -> Result<Self, Status> {
        if d.is_null() {
            return Err(HIPSPARSE_STATUS_INVALID_VALUE);
        }
        let d = d.cast();
        // SAFETY: the caller's.
        unsafe {
            Ok(Self {
                base: nv.api.cusparseGetMatIndexBase(d) as i32,
                fill: nv.api.cusparseGetMatFillMode(d),
                diag: nv.api.cusparseGetMatDiagType(d),
                kind: nv.api.cusparseGetMatType(d),
            })
        }
    }

    /// `HIPSPARSE_STATUS_NOT_SUPPORTED` unless the matrix type is general.
    pub fn general(&self) -> Result<(), Status> {
        if self.kind == hipsparseMatrixType_t::HIPSPARSE_MATRIX_TYPE_GENERAL {
            Ok(())
        } else {
            Err(HIPSPARSE_STATUS_NOT_SUPPORTED)
        }
    }
}

/// A cuSPARSE sparse-matrix descriptor zlocm made, destroyed when dropped.
pub struct SpMat(pub cu::cusparseSpMatDescr_t);

impl SpMat {
    /// A 32-bit CSR matrix.
    ///
    /// # Safety
    /// The arrays are device memory of the matrix (or null where cuSPARSE allows it).
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn csr(
        nv: &Nv,
        rows: i64,
        cols: i64,
        nnz: i64,
        rowptr: *const i32,
        colind: *const i32,
        val: *const c_void,
        base: i32,
        data: hipDataType::Type,
    ) -> Result<Self, Status> {
        let mut d = std::ptr::null_mut();
        let i32_ = cu::cusparseIndexType_t::CUSPARSE_INDEX_32I;
        // SAFETY: the caller's; writes the new descriptor.
        check(unsafe {
            nv.api.cusparseCreateCsr(
                &mut d,
                rows,
                cols,
                nnz,
                rowptr as *mut c_void,
                colind as *mut c_void,
                val as *mut c_void,
                i32_,
                i32_,
                base as u32,
                data,
            )
        })?;
        Ok(Self(d))
    }

    /// Sets the fill mode and diagonal type of a triangular matrix.
    pub fn triangular(&self, nv: &Nv, fill: u32, diag: u32) -> Result<(), Status> {
        use cu::cusparseSpMatAttribute_t::*;
        // SAFETY: the descriptor; the values are read during the calls.
        unsafe {
            check(nv.api.cusparseSpMatSetAttribute(
                self.0,
                CUSPARSE_SPMAT_FILL_MODE,
                (&raw const fill).cast_mut().cast(),
                4,
            ))?;
            check(nv.api.cusparseSpMatSetAttribute(
                self.0,
                CUSPARSE_SPMAT_DIAG_TYPE,
                (&raw const diag).cast_mut().cast(),
                4,
            ))
        }
    }
}

impl Drop for SpMat {
    fn drop(&mut self) {
        if let Ok(nv) = nv() {
            // SAFETY: a descriptor zlocm made.
            unsafe { nv.api.cusparseDestroySpMat(self.0) };
        }
    }
}

/// A cuSPARSE dense-vector descriptor zlocm made, destroyed when dropped.
pub struct DnVec(pub cu::cusparseDnVecDescr_t);

impl DnVec {
    /// # Safety
    /// `values` is device memory of `n` values (or a placeholder for buffer sizes).
    pub unsafe fn new(nv: &Nv, n: i64, values: *const c_void, data: hipDataType::Type) -> Result<Self, Status> {
        let mut d = std::ptr::null_mut();
        // SAFETY: the caller's; writes the new descriptor.
        check(unsafe { nv.api.cusparseCreateDnVec(&mut d, n, values as *mut c_void, data) })?;
        Ok(Self(d))
    }
}

impl Drop for DnVec {
    fn drop(&mut self) {
        if let Ok(nv) = nv() {
            // SAFETY: a descriptor zlocm made.
            unsafe { nv.api.cusparseDestroyDnVec(self.0) };
        }
    }
}

/// A cuSPARSE dense-matrix descriptor zlocm made, destroyed when dropped.
pub struct DnMat(pub cu::cusparseDnMatDescr_t);

impl DnMat {
    /// A matrix of `rows` x `cols`, column-major unless `row_major`, with leading dimension `ld`.
    ///
    /// # Safety
    /// `values` is device memory of the matrix (or a placeholder for buffer sizes).
    pub unsafe fn new(
        nv: &Nv,
        rows: i64,
        cols: i64,
        ld: i64,
        values: *const c_void,
        data: hipDataType::Type,
        row_major: bool,
    ) -> Result<Self, Status> {
        use cu::cusparseOrder_t::*;
        let mut d = std::ptr::null_mut();
        let order = if row_major { CUSPARSE_ORDER_ROW } else { CUSPARSE_ORDER_COL };
        // SAFETY: the caller's; writes the new descriptor.
        check(unsafe { nv.api.cusparseCreateDnMat(&mut d, rows, cols, ld, values as *mut c_void, data, order) })?;
        Ok(Self(d))
    }
}

impl Drop for DnMat {
    fn drop(&mut self) {
        if let Ok(nv) = nv() {
            // SAFETY: a descriptor zlocm made.
            unsafe { nv.api.cusparseDestroyDnMat(self.0) };
        }
    }
}

/// `HIPSPARSE_STATUS_INVALID_VALUE` unless `ok`.
pub fn ensure(ok: bool) -> Result<(), Status> {
    if ok { Ok(()) } else { Err(HIPSPARSE_STATUS_INVALID_VALUE) }
}

/// The status of a result.
pub fn status(r: Result<(), Status>) -> Status {
    r.err().unwrap_or(HIPSPARSE_STATUS_SUCCESS)
}
