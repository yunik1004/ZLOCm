//! NVIDIA's cuSOLVER and cuBLAS, loaded on first use, with each thread's handles in each CUDA context. Functions
//! are resolved by name (the four precisions of a routine differ only in a letter) and called through `nv!`.

use crate::Status;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use zlocm_cuda::{CUstream, driver};
use zlocm_rocsolver_sys::rocblas_status_::*;

/// A loaded NVIDIA library and the functions resolved from it.
pub struct Lib {
    lib: libloading::Library,
    name: &'static str,
    cache: Mutex<HashMap<String, usize>>,
}

impl Lib {
    /// The address of the function `name`.
    pub fn addr(&self, name: &str) -> Result<usize, Status> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&a) = cache.get(name) {
            return Ok(a);
        }
        let mut sym = name.as_bytes().to_vec();
        sym.push(0);
        // SAFETY: a lookup; the address is only called through the signature `nv!` gives.
        match unsafe { self.lib.get::<*mut c_void>(&sym) } {
            Ok(s) => {
                let a = *s as usize;
                cache.insert(name.to_string(), a);
                Ok(a)
            }
            Err(e) => {
                zlocm_entry::warn_once(&format!("{}: {name}: {e}", self.name));
                Err(rocblas_status_not_implemented)
            }
        }
    }
}

fn open(soname: &'static str) -> Result<Lib, String> {
    let lib = zlocm_entry::open_nvidia(soname)?;
    Ok(Lib { lib, name: soname, cache: Mutex::new(HashMap::new()) })
}

/// cuSOLVER (libcusolver.so.12), loaded once.
pub fn cusolver() -> Result<&'static Lib, Status> {
    static L: OnceLock<Result<Lib, String>> = OnceLock::new();
    L.get_or_init(|| open("libcusolver.so.12")).as_ref().map_err(|e| {
        zlocm_entry::warn_once(e);
        rocblas_status_not_implemented
    })
}

/// cuBLAS (libcublas.so.13), loaded once.
pub fn cublas() -> Result<&'static Lib, Status> {
    static L: OnceLock<Result<Lib, String>> = OnceLock::new();
    L.get_or_init(|| open("libcublas.so.13")).as_ref().map_err(|e| {
        zlocm_entry::warn_once(e);
        rocblas_status_not_implemented
    })
}

/// The rocBLAS status of a failed cuSOLVER or cuBLAS call (both number their statuses alike), logged.
pub fn failed(name: &str, r: i32) -> Status {
    zlocm_entry::warn_once(&format!("{name} failed: status {r}"));
    match r {
        1 => rocblas_status_invalid_handle,   // NOT_INITIALIZED
        3 => rocblas_status_memory_error,     // ALLOC_FAILED
        7 => rocblas_status_invalid_value,    // INVALID_VALUE
        15 => rocblas_status_not_implemented, // NOT_SUPPORTED
        _ => rocblas_status_internal_error,
    }
}

/// Calls the function NAME of LIB (`cusolver()?` or `cublas()?`) with the arguments `value => type`; a failure
/// returns its status from the enclosing function's `Result`.
#[macro_export]
macro_rules! nv {
    ($lib:expr, $name:expr, $($a:expr => $t:ty),* $(,)?) => {{
        let name: &str = &$name;
        let addr = $lib.addr(name)?;
        // SAFETY: the function's documented signature; the caller's arguments are valid for it.
        let f: unsafe extern "C" fn($($t),*) -> i32 = unsafe { std::mem::transmute(addr) };
        let r = unsafe { f($($a),*) };
        if r != 0 {
            return Err($crate::nv::failed(name, r));
        }
    }};
}

/// One thread's cuSOLVER and cuBLAS handles in one context, destroyed in that context when the thread exits.
pub struct Handles {
    pub dn: *mut c_void,
    pub blas: *mut c_void,
    pub params: *mut c_void,
    ctx: zlocm_cuda::CUcontext,
    /// The thread that made the set (counted in `LIVE`).
    owner: std::thread::ThreadId,
}

/// The live cuSOLVER / cuBLAS handle sets of each thread (one per context it called in).
static LIVE: std::sync::Mutex<Option<HashMap<std::thread::ThreadId, usize>>> = std::sync::Mutex::new(None);

fn count(owner: std::thread::ThreadId, delta: isize) {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    let n = live.get_or_insert_with(HashMap::new).entry(owner).or_default();
    *n = n.saturating_add_signed(delta);
}

/// The number of live handle sets thread `t` made: none once it has exited.
pub fn live_handles(t: std::thread::ThreadId) -> usize {
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|l| l.get(&t).copied()).unwrap_or(0)
}

impl Drop for Handles {
    fn drop(&mut self) {
        count(self.owner, -1);
        let (Ok(d), Ok(solver), Ok(blas)) = (driver(), cusolver(), cublas()) else { return };
        // SAFETY: the context the handles were created in; a context destroyed since refuses the push and the
        // handles went with it.
        if unsafe { (d.cuCtxPushCurrent_v2)(self.ctx) } != zlocm_cuda::CUDA_SUCCESS {
            return;
        }
        let destroy = |lib: &Lib, name: &str, h: *mut c_void| {
            if !h.is_null()
                && let Ok(a) = lib.addr(name)
            {
                // SAFETY: the destructor of the handle `h` of this library, called once.
                let f: unsafe extern "C" fn(*mut c_void) -> i32 = unsafe { std::mem::transmute(a) };
                unsafe { f(h) };
            }
        };
        destroy(solver, "cusolverDnDestroyParams", self.params);
        destroy(solver, "cusolverDnDestroy", self.dn);
        destroy(blas, "cublasDestroy_v2", self.blas);
        let mut prev = std::ptr::null_mut();
        // SAFETY: pops the context pushed above.
        unsafe { (d.cuCtxPopCurrent_v2)(&mut prev) };
    }
}

thread_local! {
    static HANDLES: RefCell<HashMap<usize, Handles>> = RefCell::new(HashMap::new());
}

/// Host workspace of `bytes` for one call of cuSOLVER's 64-bit API, which may read it until the stream reaches the
/// call: a fresh buffer freed by a host function on the stream after that point, or kept for good when the stream
/// is being captured (the graph reads it whenever it runs).
pub fn host_ws(stream: CUstream, bytes: usize) -> Result<*mut c_void, Status> {
    unsafe extern "C" fn free(p: *mut c_void) {
        // SAFETY: the buffer `host_ws` leaked, freed once when the stream passes its call.
        drop(unsafe { Box::from_raw(p as *mut Vec<u8>) });
    }
    if bytes == 0 {
        // cuSOLVER reads none of it: a fixed non-null address
        static NONE: [u64; 2] = [0; 2];
        return Ok(NONE.as_ptr() as *mut c_void);
    }
    let d = driver().map_err(|_| rocblas_status_internal_error)?;
    let v = Box::new(vec![0u8; bytes]);
    let data = v.as_ptr() as *mut c_void;
    let raw = Box::into_raw(v);
    let mut capturing = 0u32;
    // SAFETY: the caller's stream.
    unsafe { (d.cuStreamIsCapturing)(stream, &mut capturing) };
    if capturing == 0 {
        // SAFETY: frees `raw` once the stream's work before it is done.
        if unsafe { (d.cuLaunchHostFunc)(stream, Some(free), raw as *mut c_void) } != zlocm_cuda::CUDA_SUCCESS {
            // the buffer is leaked: freeing it here could race a reader on the stream
            return Err(rocblas_status_internal_error);
        }
    }
    Ok(data)
}

/// Runs f with this thread's handles in the current context, their stream set to `stream` (made on the thread's
/// first call in the context, which must not be under capture of `stream`).
pub fn with<R>(stream: CUstream, f: impl FnOnce(&mut Handles) -> Result<R, Status>) -> Result<R, Status> {
    let d = driver().map_err(|_| rocblas_status_internal_error)?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: writes the current context.
    unsafe { (d.cuCtxGetCurrent)(&mut ctx) };
    let (solver, blas) = (cusolver()?, cublas()?);
    HANDLES.with(|hs| {
        let mut hs = hs.borrow_mut();
        if let std::collections::hash_map::Entry::Vacant(slot) = hs.entry(ctx as usize) {
            // creating the handles allocates device memory synchronously, which would invalidate a capture of the
            // stream: under capture the thread must have made them before (any call outside the capture does)
            let mut capturing = 0u32;
            // SAFETY: the caller's stream.
            unsafe { (d.cuStreamIsCapturing)(stream, &mut capturing) };
            if capturing != 0 {
                zlocm_entry::warn_once("cuSOLVER's handle cannot be made under stream capture: call once before");
                return Err(rocblas_status_internal_error);
            }
            let owner = std::thread::current().id();
            let null = std::ptr::null_mut();
            let mut h = Handles { dn: null, blas: null, params: null, ctx, owner };
            // counted from here: a failed creation drops (and uncounts) the set
            count(h.owner, 1);
            crate::nv!(solver, "cusolverDnCreate", &mut h.dn => *mut *mut c_void);
            crate::nv!(solver, "cusolverDnCreateParams", &mut h.params => *mut *mut c_void);
            crate::nv!(blas, "cublasCreate_v2", &mut h.blas => *mut *mut c_void);
            slot.insert(h);
        }
        let h = hs.get_mut(&(ctx as usize)).expect("inserted");
        crate::nv!(solver, "cusolverDnSetStream", h.dn => *mut c_void, stream => CUstream);
        crate::nv!(blas, "cublasSetStream_v2", h.blas => *mut c_void, stream => CUstream);
        f(h)
    })
}

/// The name of a cuSOLVER or cuBLAS routine of precision T: `pre` + the precision letter + `real` (real types) or
/// `complex` (complex types), as `name::<f64>("cusolverDn", "orgqr", "ungqr")` = `cusolverDnDorgqr`.
pub fn name<T: crate::arg::Elem>(pre: &str, real: &str, complex: &str) -> String {
    format!("{pre}{}{}", T::NV, if T::COMPLEX { complex } else { real })
}
