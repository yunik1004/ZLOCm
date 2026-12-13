//! The rocBLAS functions rocSOLVER calls on the rocBLAS handle it is given, resolved from the process: the rocBLAS
//! already loaded (by its soname, `librocblas.so.5`, or by the name torch's bundled copy has, `librocblas.so`), else
//! any definition in the global scope, else `librocblas.so.5` loaded. Only rocBLAS's public C API is used, so either
//! rocBLAS (AMD's or zlocm's) serves.
#![allow(non_snake_case)]

use std::ffi::{c_int, c_void};
use std::sync::OnceLock;
use zlocm_cuda::CUstream;
use zlocm_rocsolver_sys::rocblas_handle;

type Status = u32;

macro_rules! table {
    ($($name:ident: $t:ty;)*) => {
        /// rocBLAS's functions.
        pub struct Rocblas {
            $(pub $name: $t,)*
            pub get_pointer_mode: Option<unsafe extern "C" fn(rocblas_handle, *mut u32) -> Status>,
            _lib: libloading::os::unix::Library,
        }

        impl Rocblas {
            fn from(lib: libloading::os::unix::Library) -> Result<Self, String> {
                // SAFETY: rocBLAS's documented signatures.
                unsafe {
                    Ok(Self {
                        $($name: *lib.get::<$t>(concat!(stringify!($name), "\0").as_bytes())
                            .map_err(|e| format!("{}: {e}", stringify!($name)))?,)*
                        get_pointer_mode: lib.get(b"rocblas_get_pointer_mode\0").ok().map(|symbol| *symbol),
                        _lib: lib,
                    })
                }
            }
        }
    };
}

table! {
    rocblas_create_handle: unsafe extern "C" fn(*mut rocblas_handle) -> Status;
    rocblas_destroy_handle: unsafe extern "C" fn(rocblas_handle) -> Status;
    rocblas_set_stream: unsafe extern "C" fn(rocblas_handle, CUstream) -> Status;
    rocblas_get_stream: unsafe extern "C" fn(rocblas_handle, *mut CUstream) -> Status;
    rocblas_set_vector: unsafe extern "C" fn(c_int, c_int, *const c_void, c_int, *mut c_void, c_int) -> Status;
    rocblas_get_vector: unsafe extern "C" fn(c_int, c_int, *const c_void, c_int, *mut c_void, c_int) -> Status;
    rocblas_set_matrix: unsafe extern "C" fn(c_int, c_int, c_int, *const c_void, c_int, *mut c_void, c_int) -> Status;
    rocblas_get_matrix: unsafe extern "C" fn(c_int, c_int, c_int, *const c_void, c_int, *mut c_void, c_int) -> Status;
    rocblas_is_device_memory_size_query: unsafe extern "C" fn(rocblas_handle) -> bool;
    rocblas_set_optimal_device_memory_size_impl: unsafe extern "C" fn(rocblas_handle, usize, ...) -> Status;
    rocblas_device_malloc_alloc: unsafe extern "C" fn(rocblas_handle, *mut *mut c_void, usize, ...) -> Status;
    rocblas_device_malloc_success: unsafe extern "C" fn(*mut c_void) -> bool;
    rocblas_device_malloc_get: unsafe extern "C" fn(*mut c_void, usize, *mut *mut c_void) -> Status;
    rocblas_device_malloc_free: unsafe extern "C" fn(*mut c_void) -> Status;
}

const RTLD_LAZY: c_int = 1;
const RTLD_NOLOAD: c_int = 4;
const RTLD_GLOBAL: c_int = 0x100;

fn load() -> Result<Rocblas, String> {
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
            Err(format!("rocBLAS not found ({})", errors.join("; ")))
        }
    }
}

/// rocBLAS, resolved once; `Err` says why it could not be.
pub fn rocblas() -> Result<&'static Rocblas, &'static str> {
    static R: OnceLock<Result<Rocblas, String>> = OnceLock::new();
    R.get_or_init(load).as_ref().map_err(|e| {
        zlocm_entry::warn_once(e);
        e.as_str()
    })
}
