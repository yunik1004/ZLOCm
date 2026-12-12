//! hipSOLVER handles, streams, determinism, the gesvdj / syevj parameter objects, and device scratch memory.
//!
//! A hipSOLVER handle is a cuSOLVER handle with a cuBLAS handle beside it, on one stream. On AMD's hipSOLVER a
//! handle is a rocBLAS handle, and programs rely on it: torch casts its solver handle to a rocBLAS one to call
//! rocSOLVER (`rocsolver_ssyevd_strided_batched`). So when the process has loaded rocBLAS, the handle zlocm returns
//! is a rocBLAS handle (made by that rocBLAS), kept on the same stream; otherwise it is a box of zlocm's. Either way
//! zlocm finds its cuSOLVER and cuBLAS handles by the handle's address.
#![allow(non_snake_case)]

use crate::nv::{self, check, check_blas, cublas, cusolver};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::{Mutex, MutexGuard, OnceLock};
use zlocm_cuda::{CUDA_SUCCESS, CUstream, driver};
use zlocm_solver_sys::hipsolverDeterministicMode_t::*;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::*;

/// What a hipSOLVER handle stands for.
#[derive(Clone, Copy)]
pub struct Dn {
    /// The cuSOLVER handle.
    pub dn: usize,
    /// The cuBLAS handle.
    pub blas: usize,
    /// The stream of both.
    pub stream: usize,
    /// Whether the hipSOLVER handle is rocBLAS's (else a box of zlocm's).
    rocblas: bool,
}

impl Dn {
    pub fn dn(&self) -> nv::Handle {
        self.dn as nv::Handle
    }
    pub fn blas(&self) -> nv::Handle {
        self.blas as nv::Handle
    }
    pub fn stream(&self) -> CUstream {
        self.stream as CUstream
    }
}

static HANDLES: Mutex<Option<HashMap<usize, Dn>>> = Mutex::new(None);

fn handles() -> MutexGuard<'static, Option<HashMap<usize, Dn>>> {
    HANDLES.lock().unwrap_or_else(|e| e.into_inner())
}

/// What `handle` stands for, or `HIPSOLVER_STATUS_NOT_INITIALIZED` (AMD's answer to a null or unknown handle).
pub fn get(handle: hipsolverHandle_t) -> Result<Dn, u32> {
    handles().as_ref().and_then(|h| h.get(&(handle as usize)).copied()).ok_or(HIPSOLVER_STATUS_NOT_INITIALIZED)
}

/// rocBLAS's handle functions, if the process has loaded rocBLAS.
struct Rocblas {
    create: unsafe extern "C" fn(*mut *mut c_void) -> c_int,
    destroy: unsafe extern "C" fn(*mut c_void) -> c_int,
    set_stream: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
    _lib: libloading::os::unix::Library,
}

fn rocblas() -> Option<&'static Rocblas> {
    static ROCBLAS: OnceLock<Option<Rocblas>> = OnceLock::new();
    ROCBLAS
        .get_or_init(|| {
            let flags = libloading::os::unix::RTLD_LAZY | 0x4; // RTLD_NOLOAD: only a rocBLAS already loaded.
            ["librocblas.so.5", "librocblas.so"].iter().find_map(|name| {
                // SAFETY: the library is loaded already; this takes a reference to it.
                let lib = unsafe { libloading::os::unix::Library::open(Some(name), flags) }.ok()?;
                // SAFETY: rocBLAS's documented signatures.
                unsafe {
                    Some(Rocblas {
                        create: *lib.get(b"rocblas_create_handle\0").ok()?,
                        destroy: *lib.get(b"rocblas_destroy_handle\0").ok()?,
                        set_stream: *lib.get(b"rocblas_set_stream\0").ok()?,
                        _lib: lib,
                    })
                }
            })
        })
        .as_ref()
}

fn create() -> Result<(Dn, hipsolverHandle_t), u32> {
    let (s, b) = (cusolver()?, cublas()?);
    let mut dn = std::ptr::null_mut();
    // SAFETY: cuSOLVER writes the new handle.
    check(unsafe { (s.cusolverDnCreate)(&mut dn) })?;
    let mut blas = std::ptr::null_mut();
    // SAFETY: cuBLAS writes the new handle.
    if let Err(e) = check_blas(unsafe { (b.cublasCreate_v2)(&mut blas) }) {
        // SAFETY: the handle just made.
        unsafe { (s.cusolverDnDestroy)(dn) };
        return Err(e);
    }
    let mut own = std::ptr::null_mut();
    // SAFETY: rocBLAS writes the new handle.
    let rocblas = rocblas().is_some_and(|r| unsafe { (r.create)(&mut own) } == 0 && !own.is_null());
    if !rocblas {
        own = Box::into_raw(Box::new(0u64)).cast();
    }
    Ok((Dn { dn: dn as usize, blas: blas as usize, stream: 0, rocblas }, own))
}

pub unsafe fn hipsolverCreate(handle: *mut hipsolverHandle_t) -> hipsolverStatus_t::Type {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    let (dn, own) = or_return!(create());
    handles().get_or_insert_with(HashMap::new).insert(own as usize, dn);
    // SAFETY: the caller's pointer to a handle.
    unsafe { *handle = own };
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverDestroy(handle: hipsolverHandle_t) -> hipsolverStatus_t::Type {
    let Some(h) = handles().as_mut().and_then(|m| m.remove(&(handle as usize))) else {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    };
    match rocblas() {
        // SAFETY: the rocBLAS handle hipsolverCreate made.
        Some(r) if h.rocblas => drop(unsafe { (r.destroy)(handle) }),
        // SAFETY: the box hipsolverCreate made.
        _ => drop(unsafe { Box::from_raw(handle.cast::<u64>()) }),
    }
    let (s, b) = (or_return!(cusolver()), or_return!(cublas()));
    // SAFETY: the handles hipsolverCreate made.
    let solver = check(unsafe { (s.cusolverDnDestroy)(h.dn()) });
    // SAFETY: as above.
    let blas = check_blas(unsafe { (b.cublasDestroy_v2)(h.blas()) });
    solver.and(blas).err().unwrap_or(HIPSOLVER_STATUS_SUCCESS)
}

pub unsafe fn hipsolverSetStream(handle: hipsolverHandle_t, streamId: hipStream_t) -> hipsolverStatus_t::Type {
    let h = or_return!(get(handle));
    let (s, b) = (or_return!(cusolver()), or_return!(cublas()));
    // SAFETY: the handle's cuSOLVER and cuBLAS handles; the stream is a CUDA stream.
    or_return!(check(unsafe { (s.cusolverDnSetStream)(h.dn(), streamId.cast()) }));
    // SAFETY: as above.
    or_return!(check_blas(unsafe { (b.cublasSetStream_v2)(h.blas(), streamId.cast()) }));
    if let Some(r) = rocblas().filter(|_| h.rocblas) {
        // SAFETY: the rocBLAS handle hipsolverCreate made; HIP streams are CUDA streams.
        unsafe { (r.set_stream)(handle, streamId.cast()) };
    }
    if let Some(e) = handles().as_mut().and_then(|m| m.get_mut(&(handle as usize))) {
        e.stream = streamId as usize;
    }
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverGetStream(handle: hipsolverHandle_t, streamId: *mut hipStream_t) -> hipsolverStatus_t::Type {
    let h = or_return!(get(handle));
    if streamId.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointer to a stream.
    unsafe { *streamId = h.stream as hipStream_t };
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverSetDeterministicMode(
    handle: hipsolverHandle_t,
    mode: hipsolverDeterministicMode_t::Type,
) -> hipsolverStatus_t::Type {
    let h = or_return!(get(handle));
    let mode = match mode {
        HIPSOLVER_DETERMINISTIC_RESULTS => 1,
        HIPSOLVER_ALLOW_NON_DETERMINISTIC_RESULTS => 2,
        _ => return HIPSOLVER_STATUS_INVALID_ENUM,
    };
    // SAFETY: the handle's cuSOLVER handle.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnSetDeterministicMode)(h.dn(), mode) })
}

pub unsafe fn hipsolverGetDeterministicMode(
    handle: hipsolverHandle_t,
    mode: *mut hipsolverDeterministicMode_t::Type,
) -> hipsolverStatus_t::Type {
    let h = or_return!(get(handle));
    if mode.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    let mut m = 0;
    // SAFETY: the handle's cuSOLVER handle; cuSOLVER writes the mode.
    or_return!(check(unsafe { (or_return!(cusolver()).cusolverDnGetDeterministicMode)(h.dn(), &mut m) }));
    // SAFETY: the caller's pointer.
    unsafe { *mode = if m == 1 { HIPSOLVER_DETERMINISTIC_RESULTS } else { HIPSOLVER_ALLOW_NON_DETERMINISTIC_RESULTS } };
    HIPSOLVER_STATUS_SUCCESS
}

// The gesvdj and syevj parameter objects are cuSOLVER's.

pub unsafe fn hipsolverCreateGesvdjInfo(info: *mut hipsolverGesvdjInfo_t) -> hipsolverStatus_t::Type {
    if info.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: cuSOLVER writes the new object.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnCreateGesvdjInfo)(info.cast()) })
}

pub unsafe fn hipsolverDestroyGesvdjInfo(info: hipsolverGesvdjInfo_t) -> hipsolverStatus_t::Type {
    // SAFETY: an object hipsolverCreateGesvdjInfo made.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnDestroyGesvdjInfo)(info) })
}

pub unsafe fn hipsolverXgesvdjSetMaxSweeps(info: hipsolverGesvdjInfo_t, max_sweeps: c_int) -> hipsolverStatus_t::Type {
    // SAFETY: as above.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXgesvdjSetMaxSweeps)(info, max_sweeps) })
}

pub unsafe fn hipsolverXgesvdjSetSortEig(info: hipsolverGesvdjInfo_t, sort_eig: c_int) -> hipsolverStatus_t::Type {
    // SAFETY: as above.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXgesvdjSetSortEig)(info, sort_eig) })
}

pub unsafe fn hipsolverXgesvdjSetTolerance(info: hipsolverGesvdjInfo_t, tolerance: f64) -> hipsolverStatus_t::Type {
    // SAFETY: as above.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXgesvdjSetTolerance)(info, tolerance) })
}

pub unsafe fn hipsolverXgesvdjGetResidual(
    handle: hipsolverHandle_t,
    info: hipsolverGesvdjInfo_t,
    residual: *mut f64,
) -> hipsolverStatus_t::Type {
    let h = or_return!(get(handle));
    // SAFETY: as above; cuSOLVER writes the residual.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXgesvdjGetResidual)(h.dn(), info, residual) })
}

pub unsafe fn hipsolverXgesvdjGetSweeps(
    handle: hipsolverHandle_t,
    info: hipsolverGesvdjInfo_t,
    executed_sweeps: *mut c_int,
) -> hipsolverStatus_t::Type {
    let h = or_return!(get(handle));
    // SAFETY: as above; cuSOLVER writes the count.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXgesvdjGetSweeps)(h.dn(), info, executed_sweeps) })
}

pub unsafe fn hipsolverCreateSyevjInfo(info: *mut hipsolverSyevjInfo_t) -> hipsolverStatus_t::Type {
    if info.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: cuSOLVER writes the new object.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnCreateSyevjInfo)(info.cast()) })
}

pub unsafe fn hipsolverDestroySyevjInfo(info: hipsolverSyevjInfo_t) -> hipsolverStatus_t::Type {
    // SAFETY: an object hipsolverCreateSyevjInfo made.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnDestroySyevjInfo)(info) })
}

pub unsafe fn hipsolverXsyevjSetMaxSweeps(info: hipsolverSyevjInfo_t, max_sweeps: c_int) -> hipsolverStatus_t::Type {
    // SAFETY: as above.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXsyevjSetMaxSweeps)(info, max_sweeps) })
}

pub unsafe fn hipsolverXsyevjSetSortEig(info: hipsolverSyevjInfo_t, sort_eig: c_int) -> hipsolverStatus_t::Type {
    // SAFETY: as above.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXsyevjSetSortEig)(info, sort_eig) })
}

pub unsafe fn hipsolverXsyevjSetTolerance(info: hipsolverSyevjInfo_t, tolerance: f64) -> hipsolverStatus_t::Type {
    // SAFETY: as above.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXsyevjSetTolerance)(info, tolerance) })
}

pub unsafe fn hipsolverXsyevjGetResidual(
    handle: hipsolverHandle_t,
    info: hipsolverSyevjInfo_t,
    residual: *mut f64,
) -> hipsolverStatus_t::Type {
    let h = or_return!(get(handle));
    // SAFETY: as above; cuSOLVER writes the residual.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXsyevjGetResidual)(h.dn(), info, residual) })
}

pub unsafe fn hipsolverXsyevjGetSweeps(
    handle: hipsolverHandle_t,
    info: hipsolverSyevjInfo_t,
    executed_sweeps: *mut c_int,
) -> hipsolverStatus_t::Type {
    let h = or_return!(get(handle));
    // SAFETY: as above; cuSOLVER writes the count.
    nv::status(unsafe { (or_return!(cusolver()).cusolverDnXsyevjGetSweeps)(h.dn(), info, executed_sweeps) })
}

/// Device memory of one call, allocated and freed in the order of the handle's stream, so the work queued on the
/// stream before it is freed may use it.
pub struct Scratch {
    ptr: u64,
    stream: CUstream,
}

impl Scratch {
    /// `bytes` bytes on `stream` (none for 0).
    pub fn new(bytes: usize, stream: CUstream) -> Result<Self, u32> {
        let mut ptr = 0;
        if bytes > 0 {
            let d = driver().map_err(|_| HIPSOLVER_STATUS_NOT_INITIALIZED)?;
            // SAFETY: the driver writes the allocation.
            if unsafe { (d.cuMemAllocAsync)(&mut ptr, bytes, stream) } != CUDA_SUCCESS {
                return Err(HIPSOLVER_STATUS_ALLOC_FAILED);
            }
        }
        Ok(Self { ptr, stream })
    }

    /// `n` elements of `T`.
    pub fn of<T>(n: usize, stream: CUstream) -> Result<Self, u32> {
        Self::new(n * size_of::<T>(), stream)
    }

    /// The memory as `T`s.
    pub fn ptr<T>(&self) -> *mut T {
        self.ptr as *mut T
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if self.ptr != 0
            && let Ok(d) = driver()
        {
            // SAFETY: the allocation `new` made, freed after the work queued on its stream.
            unsafe { (d.cuMemFreeAsync)(self.ptr, self.stream) };
        }
    }
}
