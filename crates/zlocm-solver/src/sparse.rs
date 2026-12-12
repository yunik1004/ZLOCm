//! hipSOLVER's sparse API on cuSOLVER's: a hipsolverSp handle is a cuSOLVER sparse handle.
//!
//! A matrix descriptor is hipSPARSE's, whichever hipSPARSE the process loaded (AMD's, or zlocm's on cuSPARSE): its
//! type, index base, fill mode and diagonal are read through that library's getters and set on a cuSPARSE
//! descriptor for the call (hipSPARSE's values of the four are cuSPARSE's).
#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::nv::{self, check, cusolver, cusparse};
use std::ffi::{c_int, c_void};
use std::sync::OnceLock;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::*;

pub unsafe fn hipsolverSpCreate(handle: *mut hipsolverSpHandle_t) -> hipsolverStatus_t::Type {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    // SAFETY: cuSOLVER writes the new handle.
    nv::status(unsafe { (or_return!(cusolver()).cusolverSpCreate)(handle.cast()) })
}

pub unsafe fn hipsolverSpDestroy(handle: hipsolverSpHandle_t) -> hipsolverStatus_t::Type {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    // SAFETY: a handle hipsolverSpCreate made.
    nv::status(unsafe { (or_return!(cusolver()).cusolverSpDestroy)(handle) })
}

pub unsafe fn hipsolverSpSetStream(handle: hipsolverSpHandle_t, streamId: hipStream_t) -> hipsolverStatus_t::Type {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    // SAFETY: as above; HIP streams are CUDA streams.
    nv::status(unsafe { (or_return!(cusolver()).cusolverSpSetStream)(handle, streamId.cast()) })
}

/// hipSPARSE's descriptor getters.
struct Getters {
    get: [unsafe extern "C" fn(*const c_void) -> c_int; 4],
    _lib: Option<libloading::os::unix::Library>,
}

/// The getters of the hipSPARSE the process loaded, if any.
fn getters() -> Option<&'static Getters> {
    static GETTERS: OnceLock<Option<Getters>> = OnceLock::new();
    GETTERS
        .get_or_init(|| {
            let flags = libloading::os::unix::RTLD_LAZY | 0x4; // RTLD_NOLOAD: only a hipSPARSE already loaded.
            let loaded = ["libhipsparse.so.4", "libhipsparse.so.1", "libhipsparse.so"]
                .iter()
                // SAFETY: the library is loaded already; this takes a reference to it.
                .find_map(|name| unsafe { libloading::os::unix::Library::open(Some(name), flags) }.ok());
            let lib = loaded.or_else(|| Some(libloading::os::unix::Library::this()))?;
            let names: [&[u8]; 4] = [
                b"hipsparseGetMatType\0",
                b"hipsparseGetMatIndexBase\0",
                b"hipsparseGetMatFillMode\0",
                b"hipsparseGetMatDiagType\0",
            ];
            let mut get = Vec::new();
            for n in names {
                // SAFETY: hipSPARSE's getters take a descriptor and return an enum.
                get.push(*unsafe { lib.get::<unsafe extern "C" fn(*const c_void) -> c_int>(n) }.ok()?);
            }
            Some(Getters { get: get.try_into().ok()?, _lib: Some(lib) })
        })
        .as_ref()
}

/// A cuSPARSE descriptor like a hipSPARSE one, destroyed on drop.
struct Descr(nv::Handle);

impl Descr {
    fn new(hip: hipsparseMatDescr_t) -> Result<Self, u32> {
        let sp = cusparse()?;
        let mut d = std::ptr::null_mut();
        // SAFETY: cuSPARSE writes the new descriptor (general, 0-based, lower, non-unit).
        if unsafe { (sp.cusparseCreateMatDescr)(&mut d) } != 0 {
            return Err(HIPSOLVER_STATUS_ALLOC_FAILED);
        }
        let descr = Self(d);
        if hip.is_null() {
            return Err(HIPSOLVER_STATUS_INVALID_VALUE);
        }
        match getters() {
            Some(g) => {
                // SAFETY: the caller's hipSPARSE descriptor, read by its library.
                let [t, base, fill, diag] = g.get.map(|f| unsafe { f(hip) } as u32);
                // SAFETY: the descriptor just made; the values are cuSPARSE's.
                unsafe {
                    (sp.cusparseSetMatType)(d, t);
                    (sp.cusparseSetMatIndexBase)(d, base);
                    (sp.cusparseSetMatFillMode)(d, fill);
                    (sp.cusparseSetMatDiagType)(d, diag);
                }
            }
            None => zlocm_entry::warn_once("hipsolverSp: no hipSPARSE loaded; the matrix is taken as general, 0-based"),
        }
        Ok(descr)
    }
}

impl Drop for Descr {
    fn drop(&mut self) {
        if let Ok(sp) = cusparse() {
            // SAFETY: the descriptor `new` made.
            unsafe { (sp.cusparseDestroyMatDescr)(self.0) };
        }
    }
}

/// Calls `f` with cuSOLVER and a cuSPARSE descriptor like `descr`.
fn with(
    handle: hipsolverSpHandle_t,
    descr: hipsparseMatDescr_t,
    f: impl FnOnce(&nv::Cusolver, nv::Handle) -> u32,
) -> hipsolverStatus_t::Type {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    let s = or_return!(cusolver());
    let d = or_return!(Descr::new(descr));
    match check(f(s, d.0)) {
        Ok(()) => HIPSOLVER_STATUS_SUCCESS,
        Err(e) => e,
    }
}

macro_rules! lsv {
    ($($hip:ident => $cu:ident, $t:ty, $tol:ty, $cast:ty;)*) => {$(
        pub unsafe fn $hip(
            handle: hipsolverSpHandle_t,
            n: c_int,
            nnzA: c_int,
            descrA: hipsparseMatDescr_t,
            csrVal: *const $t,
            csrRowPtr: *const c_int,
            csrColInd: *const c_int,
            b: *const $t,
            tolerance: $tol,
            reorder: c_int,
            x: *mut $t,
            singularity: *mut c_int,
        ) -> hipsolverStatus_t::Type {
            // SAFETY: the caller's matrix and vectors.
            with(handle, descrA, |s, d| unsafe {
                let tol = tolerance as $cast;
                (s.$cu)(handle, n, nnzA, d, csrVal, csrRowPtr, csrColInd, b, tol, reorder, x, singularity)
            })
        }
    )*};
}

lsv! {
    hipsolverSpScsrlsvchol => cusolverSpScsrlsvchol, f32, f32, f32;
    hipsolverSpDcsrlsvchol => cusolverSpDcsrlsvchol, f64, f64, f64;
    hipsolverSpScsrlsvcholHost => cusolverSpScsrlsvcholHost, f32, f32, f32;
    hipsolverSpDcsrlsvcholHost => cusolverSpDcsrlsvcholHost, f64, f64, f64;
    hipsolverSpScsrlsvqr => cusolverSpScsrlsvqr, f32, f64, f32;
    hipsolverSpDcsrlsvqr => cusolverSpDcsrlsvqr, f64, f64, f64;
    hipsolverSpCcsrlsvqr => cusolverSpCcsrlsvqr, hipFloatComplex, f64, f32;
    hipsolverSpZcsrlsvqr => cusolverSpZcsrlsvqr, hipDoubleComplex, f64, f64;
}
