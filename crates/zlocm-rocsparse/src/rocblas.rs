//! rocBLAS as rocSPARSE 7.2.4 calls it (common/rocsparse_blas_rocblas.cpp): the handle each rocSPARSE handle keeps,
//! its stream and pointer mode, and `rocblas_gemm_ex`, with rocBLAS's statuses mapped as `rocblas2rocsparse_status`
//! maps them. rocBLAS is resolved from the process at first use, as AMD's librocsparse.so.1 calls the
//! librocblas.so.5 it needs: the rocBLAS already loaded (by its soname, or by the name torch's bundled copy has),
//! else any definition in the global scope (a test binary's zlocm-rocblas), else `librocblas.so.5` loaded. Only
//! rocBLAS's public C API is used, so either rocBLAS (AMD's or zlocm's) serves. Without one, a handle has no BLAS,
//! as rocSPARSE built without rocBLAS (`blas_impl_none`): the GEMM is `NOT_IMPLEMENTED`, the rest succeeds.

use crate::core::*;
use std::ffi::{c_int, c_void};
use std::sync::OnceLock;

/// `rocblas_handle`.
pub type Blas = *mut c_void;
type Status = u32;

macro_rules! table {
    ($($name:ident: $t:ty;)*) => {
        /// rocBLAS's functions rocSPARSE calls.
        struct Rocblas {
            $($name: $t,)*
            _lib: libloading::os::unix::Library,
        }

        impl Rocblas {
            fn from(lib: libloading::os::unix::Library) -> std::result::Result<Self, String> {
                // SAFETY: rocBLAS's documented signatures (rocblas-functions.h, rocblas-auxiliary.h).
                unsafe {
                    Ok(Self {
                        $($name: *lib.get::<$t>(concat!(stringify!($name), "\0").as_bytes())
                            .map_err(|e| format!("{}: {e}", stringify!($name)))?,)*
                        _lib: lib,
                    })
                }
            }
        }
    };
}

table! {
    rocblas_create_handle: unsafe extern "C" fn(*mut Blas) -> Status;
    rocblas_destroy_handle: unsafe extern "C" fn(Blas) -> Status;
    rocblas_set_stream: unsafe extern "C" fn(Blas, *mut c_void) -> Status;
    rocblas_set_pointer_mode: unsafe extern "C" fn(Blas, u32) -> Status;
    rocblas_gemm_ex: unsafe extern "C" fn(
        Blas, u32, u32, i32, i32, i32, *const c_void, *const c_void, u32, i32, *const c_void, u32, i32,
        *const c_void, *const c_void, u32, i32, *mut c_void, u32, i32, u32, u32, i32, u32,
    ) -> Status;
}

const RTLD_LAZY: c_int = 1;
const RTLD_NOLOAD: c_int = 4;
const RTLD_GLOBAL: c_int = 0x100;

/// rocBLAS, found as the module comment says.
fn load() -> std::result::Result<Rocblas, String> {
    use libloading::os::unix::Library;
    let mut errors = Vec::new();
    for name in ["librocblas.so.5", "librocblas.so"] {
        // SAFETY: the library is loaded already; this takes a reference to it.
        if let Ok(lib) = unsafe { Library::open(Some(name), RTLD_LAZY | RTLD_NOLOAD) } {
            match Rocblas::from(lib) {
                Ok(r) => return Ok(r),
                Err(e) => errors.push(e),
            }
        }
    }
    match Rocblas::from(Library::this()) {
        Ok(r) => return Ok(r),
        Err(e) => errors.push(e),
    }
    // SAFETY: loading rocBLAS runs its initializers, which is what using it means.
    match unsafe { Library::open(Some("librocblas.so.5"), RTLD_LAZY | RTLD_GLOBAL) } {
        Ok(lib) => Rocblas::from(lib),
        Err(e) => {
            errors.push(e.to_string());
            Err(format!("rocSPARSE: rocBLAS not found, the dense SDDMM is not implemented ({})", errors.join("; ")))
        }
    }
}

/// rocBLAS, resolved once: `Err` says why there is none (warned by the GEMM that needs it, rocSPARSE's handles
/// being silent without it).
fn resolved() -> &'static std::result::Result<Rocblas, String> {
    static R: OnceLock<std::result::Result<Rocblas, String>> = OnceLock::new();
    R.get_or_init(load)
}

/// rocBLAS, or `None` without one.
fn rocblas() -> Option<&'static Rocblas> {
    resolved().as_ref().ok()
}

/// rocSPARSE's status of a rocBLAS status (`rocblas2rocsparse_status`): an invalid pointer is an invalid handle,
/// and the statuses rocSPARSE does not expect are internal errors.
fn status(s: Status) -> Result {
    match s {
        0 => Ok(()),
        1 | 3 => Err(INVALID_HANDLE),
        2 => Err(NOT_IMPLEMENTED),
        4 => Err(INVALID_SIZE),
        5 => Err(MEMORY_ERROR),
        11 => Err(INVALID_VALUE),
        15 => Err(ARCH_MISMATCH),
        _ => Err(INTERNAL_ERROR),
    }
}

/// A rocBLAS handle for a new rocSPARSE handle (`rocsparse::blas_create_handle` with the null stream and host
/// pointer mode, as `_rocsparse_handle`'s constructor sets them); null without rocBLAS.
pub fn create() -> Result<Blas> {
    let Some(r) = rocblas() else { return Ok(std::ptr::null_mut()) };
    let mut b: Blas = std::ptr::null_mut();
    // SAFETY: rocBLAS's signature; b receives the handle.
    status(unsafe { (r.rocblas_create_handle)(&mut b) })?;
    let set = set_stream(b, std::ptr::null_mut()).and_then(|()| set_pointer_mode(b, 0));
    if set.is_err() {
        destroy(b);
    }
    set.map(|()| b)
}

/// Destroys `b` (rocSPARSE reports a failure only as a message).
pub fn destroy(b: Blas) {
    if let Some(r) = rocblas().filter(|_| !b.is_null()) {
        // SAFETY: a handle `create` made, not used again.
        unsafe { (r.rocblas_destroy_handle)(b) };
    }
}

/// `rocsparse::blas_set_stream`.
pub fn set_stream(b: Blas, stream: *mut c_void) -> Result {
    match rocblas().filter(|_| !b.is_null()) {
        // SAFETY: a handle `create` made.
        Some(r) => status(unsafe { (r.rocblas_set_stream)(b, stream) }),
        None => Ok(()),
    }
}

/// `rocsparse::blas_set_pointer_mode`: rocSPARSE's host and device modes are rocBLAS's.
pub fn set_pointer_mode(b: Blas, mode: u32) -> Result {
    match rocblas().filter(|_| !b.is_null()) {
        // SAFETY: a handle `create` made.
        Some(r) => status(unsafe { (r.rocblas_set_pointer_mode)(b, mode) }),
        None => Ok(()),
    }
}

/// rocBLAS's datatype of a rocSPARSE data type (`rocsparse2rocblas_datatype`).
fn datatype(t: u32) -> u32 {
    use zlocm_rocsparse_sys::rocsparse_datatype_::*;
    match t {
        rocsparse_datatype_f16_r => 150,
        rocsparse_datatype_f32_r => 151,
        rocsparse_datatype_f64_r => 152,
        rocsparse_datatype_f32_c => 154,
        rocsparse_datatype_f64_c => 155,
        rocsparse_datatype_i8_r => 160,
        rocsparse_datatype_u8_r => 161,
        rocsparse_datatype_i32_r => 162,
        rocsparse_datatype_u32_r => 163,
        rocsparse_datatype_bf16_r => 168,
        _ => 255, // rocblas_datatype_invalid
    }
}

/// An operand of `gemm_ex`: values, rocSPARSE data type, leading dimension.
pub type Operand = (*const c_void, u32, i32);

/// `rocsparse::blas_gemm_ex` with the standard algorithm, solution 0 and no flags, as the SDDMM calls it: D = alpha
/// op(A) op(B) + beta C of m x n (rocSPARSE's `rocsparse_int` sizes), transposes as booleans, on `b`'s stream and
/// pointer mode. Without rocBLAS `NOT_IMPLEMENTED` ("no blas implementation is selected").
#[allow(clippy::too_many_arguments)]
pub fn gemm_ex(
    b: Blas,
    (ta, tb): (bool, bool),
    (m, n, k): (i32, i32, i32),
    alpha: *const c_void,
    a: Operand,
    bm: Operand,
    beta: *const c_void,
    c: Operand,
    d: (*mut c_void, u32, i32),
    compute: u32,
) -> Result {
    let r = match resolved() {
        Ok(r) if !b.is_null() => r,
        Ok(_) => return Err(NOT_IMPLEMENTED),
        Err(e) => {
            zlocm_entry::warn_once(e);
            return Err(NOT_IMPLEMENTED);
        }
    };
    let op = |t: bool| if t { 112 } else { 111 };
    // SAFETY: rocBLAS's signature; the operands are the caller's.
    status(unsafe {
        (r.rocblas_gemm_ex)(
            b,
            op(ta),
            op(tb),
            m,
            n,
            k,
            alpha,
            a.0,
            datatype(a.1),
            a.2,
            bm.0,
            datatype(bm.1),
            bm.2,
            beta,
            c.0,
            datatype(c.1),
            c.2,
            d.0,
            datatype(d.1),
            d.2,
            datatype(compute),
            0,
            0,
            0,
        )
    })
}
