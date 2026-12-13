//! New 64-bit HIP dense operations that have matching cuSOLVER APIs.

#![allow(non_snake_case, clippy::too_many_arguments)]

use crate::roc::{H, Hs, get_stream, status};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, c_int, c_void};
use std::ptr::null_mut;
use std::sync::OnceLock;
use zlocm_cuda::{CUDA_SUCCESS, CUcontext, CUstream};
use zlocm_solver_sys::hipblasFillMode_t::{HIPBLAS_FILL_MODE_LOWER, HIPBLAS_FILL_MODE_UPPER};
use zlocm_solver_sys::hipsolverDnParams_t;
use zlocm_solver_sys::hipsolverEigMode_t::{HIPSOLVER_EIG_MODE_NOVECTOR, HIPSOLVER_EIG_MODE_VECTOR};
use zlocm_solver_sys::hipsolverStatus_t::*;

type Ptr = *mut c_void;
type Create = unsafe extern "C" fn(*mut Ptr) -> c_int;
type Destroy = unsafe extern "C" fn(Ptr) -> c_int;

fn native_status(s: c_int) -> Hs {
    match s {
        0 => HIPSOLVER_STATUS_SUCCESS,
        1 => HIPSOLVER_STATUS_NOT_INITIALIZED,
        2 => HIPSOLVER_STATUS_ALLOC_FAILED,
        3 => HIPSOLVER_STATUS_INVALID_VALUE,
        4 => HIPSOLVER_STATUS_ARCH_MISMATCH,
        5 => HIPSOLVER_STATUS_MAPPING_ERROR,
        6 => HIPSOLVER_STATUS_EXECUTION_FAILED,
        7 => HIPSOLVER_STATUS_INTERNAL_ERROR,
        8 => HIPSOLVER_STATUS_MATRIX_TYPE_NOT_SUPPORTED,
        9 => HIPSOLVER_STATUS_NOT_SUPPORTED,
        10 => HIPSOLVER_STATUS_ZERO_PIVOT,
        _ => HIPSOLVER_STATUS_UNKNOWN,
    }
}

fn checked(s: c_int) -> Result<(), Hs> {
    let s = native_status(s);
    if s == HIPSOLVER_STATUS_SUCCESS { Ok(()) } else { Err(s) }
}

/// Looks up a native declaration matching the exact signature at the call site.
unsafe fn native<F: Copy>(name: &CStr) -> Result<F, Hs> {
    static LIB: OnceLock<Result<libloading::Library, String>> = OnceLock::new();
    let lib = LIB.get_or_init(|| zlocm_entry::open_nvidia("libcusolver.so.12")).as_ref().map_err(|e| {
        zlocm_entry::warn_once(e);
        HIPSOLVER_STATUS_NOT_SUPPORTED
    })?;
    // SAFETY: the caller declares the matching cuSOLVER signature. LIB keeps the symbol loaded.
    unsafe { lib.get::<F>(name.to_bytes_with_nul()) }.map(|f| *f).map_err(|e| {
        zlocm_entry::warn_once(&format!("{}: {e}", name.to_string_lossy()));
        HIPSOLVER_STATUS_NOT_SUPPORTED
    })
}

struct Native {
    context: CUcontext,
    handle: Ptr,
    params: Ptr,
    destroy_handle: Destroy,
    destroy_params: Destroy,
    set_stream: unsafe extern "C" fn(Ptr, CUstream) -> c_int,
}

impl Native {
    fn new(context: CUcontext) -> Result<Self, Hs> {
        // SAFETY: signatures from cusolverDn.h.
        unsafe {
            let mut v = Self {
                context,
                handle: null_mut(),
                params: null_mut(),
                destroy_handle: native(c"cusolverDnDestroy")?,
                destroy_params: native(c"cusolverDnDestroyParams")?,
                set_stream: native(c"cusolverDnSetStream")?,
            };
            checked(native::<Create>(c"cusolverDnCreate")?(&mut v.handle))?;
            checked(native::<Create>(c"cusolverDnCreateParams")?(&mut v.params))?;
            Ok(v)
        }
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        let Ok(d) = zlocm_cuda::driver() else { return };
        // SAFETY: destroy the resources in their original CUDA context, then restore the previous context.
        unsafe {
            if (d.cuCtxPushCurrent_v2)(self.context) != CUDA_SUCCESS {
                return;
            }
            if !self.params.is_null() {
                (self.destroy_params)(self.params);
            }
            if !self.handle.is_null() {
                (self.destroy_handle)(self.handle);
            }
            (d.cuCtxPopCurrent_v2)(&mut null_mut());
        }
    }
}

thread_local! {
    static HANDLES: RefCell<HashMap<usize, Native>> = RefCell::new(HashMap::new());
}

/// cuSOLVER handles are thread-local per context. The public HIP handle remains a rocBLAS handle.
fn with_native(h: H, run: impl FnOnce(&Native) -> Result<(), Hs>) -> Result<(), Hs> {
    let mut stream = null_mut();
    let st = status(get_stream(h, &mut stream));
    if st != HIPSOLVER_STATUS_SUCCESS {
        return Err(st);
    }
    if let Some(context) = zlocm_kernels::device::of_stream(stream) {
        zlocm_kernels::device::bind(context).map_err(|_| HIPSOLVER_STATUS_INTERNAL_ERROR)?;
    }
    let d = zlocm_cuda::driver().map_err(|_| HIPSOLVER_STATUS_NOT_INITIALIZED)?;
    let mut context = null_mut();
    // SAFETY: the driver writes the current context into this local.
    if unsafe { (d.cuCtxGetCurrent)(&mut context) } != CUDA_SUCCESS || context.is_null() {
        return Err(HIPSOLVER_STATUS_NOT_INITIALIZED);
    }
    HANDLES.with(|handles| {
        let mut handles = handles.borrow_mut();
        let v = match handles.entry(context as usize) {
            std::collections::hash_map::Entry::Occupied(v) => v.into_mut(),
            std::collections::hash_map::Entry::Vacant(v) => {
                let mut state = 0;
                // SAFETY: the caller's stream, in the current context.
                if unsafe { (d.cuStreamIsCapturing)(stream, &mut state) } != CUDA_SUCCESS || state != 0 {
                    // Handle creation can allocate synchronously. Warm the thread with a call before capture.
                    return Err(HIPSOLVER_STATUS_NOT_SUPPORTED);
                }
                v.insert(Native::new(context)?)
            }
        };
        // SAFETY: the internal handle and caller's stream belong to the current context.
        checked(unsafe { (v.set_stream)(v.handle, stream) })?;
        run(v)
    })
}

macro_rules! validate {
    ($x:ident, Params) => {
        if $x.is_null() {
            return Err(HIPSOLVER_STATUS_INVALID_VALUE);
        }
    };
    ($x:ident, Eig) => {
        let $x = match $x {
            HIPSOLVER_EIG_MODE_NOVECTOR => 0,
            HIPSOLVER_EIG_MODE_VECTOR => 1,
            _ => return Err(HIPSOLVER_STATUS_INVALID_ENUM),
        };
    };
    ($x:ident, Fill) => {
        let $x = match $x {
            HIPBLAS_FILL_MODE_LOWER => 0,
            HIPBLAS_FILL_MODE_UPPER => 1,
            _ => return Err(HIPSOLVER_STATUS_INVALID_ENUM),
        };
    };
}

macro_rules! arg {
    ($handles:ident, $x:ident, Params) => {
        $handles.params
    };
    ($handles:ident, $x:ident $(, $kind:ident)?) => {
        $x
    };
}

macro_rules! forward {
    ($($hip:ident => $cuda:literal ($($arg:ident: $ty:ty $(as $kind:ident)?),*);)*) => {$ (
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $hip(handle: H, $($arg: $ty),*) -> Hs {
            crate::entry::call_on(stringify!($hip), handle.cast(), || {
                let call = || {
                    if handle.is_null() {
                        return Err(HIPSOLVER_STATUS_NOT_INITIALIZED);
                    }
                    $($(validate!($arg, $kind);)?)*
                    type Function = unsafe extern "C" fn(Ptr, $($ty),*) -> c_int;
                    // SAFETY: the HIP and CUDA headers have the same ABI after the conversions above.
                    let f: Function = unsafe { native($cuda)? };
                    with_native(handle, |v| checked(unsafe { f(v.handle, $(arg!(v, $arg $(, $kind)?)),*) }))
                };
                call().err().unwrap_or(HIPSOLVER_STATUS_SUCCESS)
            })
        }
    )*};
}

forward! {
    hipsolverDnXgeev_bufferSize => c"cusolverDnXgeev_bufferSize"(
        params: hipsolverDnParams_t as Params, jobvl: u32 as Eig, jobvr: u32 as Eig, n: i64,
        dataTypeA: u32, A: *const c_void, lda: i64, dataTypeW: u32, W: *const c_void,
        dataTypeVL: u32, VL: *const c_void, ldvl: i64, dataTypeVR: u32, VR: *const c_void, ldvr: i64,
        computeType: u32, device: *mut usize, host: *mut usize);
    hipsolverDnXgeev => c"cusolverDnXgeev"(
        params: hipsolverDnParams_t as Params, jobvl: u32 as Eig, jobvr: u32 as Eig, n: i64,
        dataTypeA: u32, A: Ptr, lda: i64, dataTypeW: u32, W: Ptr,
        dataTypeVL: u32, VL: Ptr, ldvl: i64, dataTypeVR: u32, VR: Ptr, ldvr: i64,
        computeType: u32, work_device: Ptr, device: usize, work_host: Ptr, host: usize, info: *mut c_int);
    hipsolverDnXsyevd_bufferSize => c"cusolverDnXsyevd_bufferSize"(
        params: hipsolverDnParams_t as Params, jobz: u32 as Eig, uplo: u32 as Fill, n: i64,
        dataTypeA: u32, A: *const c_void, lda: i64, dataTypeW: u32, W: *const c_void,
        computeType: u32, device: *mut usize, host: *mut usize);
    hipsolverDnXsyevd => c"cusolverDnXsyevd"(
        params: hipsolverDnParams_t as Params, jobz: u32 as Eig, uplo: u32 as Fill, n: i64,
        dataTypeA: u32, A: Ptr, lda: i64, dataTypeW: u32, W: Ptr,
        computeType: u32, work_device: Ptr, device: usize, work_host: Ptr, host: usize, info: *mut c_int);
    hipsolverDnXsyevBatched_bufferSize => c"cusolverDnXsyevBatched_bufferSize"(
        params: hipsolverDnParams_t as Params, jobz: u32 as Eig, uplo: u32 as Fill, n: i64,
        dataTypeA: u32, A: *const c_void, lda: i64, dataTypeW: u32, W: *const c_void,
        computeType: u32, device: *mut usize, host: *mut usize, batch: i64);
    hipsolverDnXsyevBatched => c"cusolverDnXsyevBatched"(
        params: hipsolverDnParams_t as Params, jobz: u32 as Eig, uplo: u32 as Fill, n: i64,
        dataTypeA: u32, A: Ptr, lda: i64, dataTypeW: u32, W: Ptr,
        computeType: u32, work_device: Ptr, device: usize, work_host: Ptr, host: usize,
        info: *mut c_int, batch: i64);
    hipsolverDnXsytrs_bufferSize => c"cusolverDnXsytrs_bufferSize"(
        uplo: u32 as Fill, n: i64, nrhs: i64, dataTypeA: u32, A: *const c_void, lda: i64, piv: *const i64,
        dataTypeB: u32, B: Ptr, ldb: i64, device: *mut usize, host: *mut usize);
    hipsolverDnXsytrs => c"cusolverDnXsytrs"(
        uplo: u32 as Fill, n: i64, nrhs: i64, dataTypeA: u32, A: *const c_void, lda: i64, piv: *const i64,
        dataTypeB: u32, B: Ptr, ldb: i64, work_device: Ptr, device: usize, work_host: Ptr, host: usize, info: *mut c_int);
}
