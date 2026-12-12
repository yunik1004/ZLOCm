//! The BLAS functions of rocBLAS that cuBLAS has: rocBLAS's arguments are cuBLAS's in the same order (device
//! pointers and streams are CUDA's, libamdhip64 passing them through), so each converts its enumerations and
//! forwards; batched forms cuBLAS lacks call the unbatched function once per batch. The functions themselves are
//! generated (`forward.rs`, `tools/gen-rocblas.py`) from the macros here.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::check;
use crate::convert::*;
use crate::cublas::{self, Cu};
use crate::entry::Value;
use crate::handle::{Handle, cu_ok, driver};
use std::ffi::c_void;
use std::sync::OnceLock;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::*;

/// rocBLAS functions taking a cuBLAS function's arguments: each `rocblas_x => cublasY(arg: type = convert)`
/// converts its arguments and calls `cublasY`, resolved on first use, with the handle's cuBLAS handle.
macro_rules! forward {
    ($($roc:ident => $cu:ident($($arg:ident: $ty:ty = $conv:ident),* $(,)?);)*) => {
        $(
            pub unsafe fn $roc(handle: rocblas_handle, $($arg: $ty),*) -> rocblas_status {
                static F: OnceLock<Option<unsafe extern "C" fn(Cu, $($ty),*) -> cublas::Status>> = OnceLock::new();
                // SAFETY: the caller's handle.
                unsafe {
                    Handle::blas(handle, |h| {
                        $(let Some($arg) = crate::convert::$conv($arg) else { return rocblas_status_invalid_value };)*
                        let args = [$((stringify!($arg), Value::from($arg))),*];
                        or_return!(check::pointers(&args));
                        let Some(f) = cublas::function(&F, concat!(stringify!($cu), "\0").as_bytes()) else {
                            return rocblas_status_not_implemented;
                        };
                        check::numerics(h, stringify!($roc), &args, || {
                            // SAFETY: the caller's arguments, which cuBLAS takes in the same order.
                            cublas::status(f(h.cublas, $($arg),*))
                        })
                    })
                }
            }
        )*
    };
}

/// Batched rocBLAS functions that cuBLAS has only one at a time: `rocblas_x(params) batch_count [arrays; converted] =>
/// cublasY(types) |b| (arguments of batch b)` calls `cublasY` once per batch, in order on the handle's stream. The
/// arrays of pointers are read first; strided operands are offset in the arguments.
macro_rules! batched {
    ($(
        $roc:ident($($arg:ident: $ty:ty),* $(,)?) $bc:ident [$($array:ident),*; $($conv:ident = $f:ident),*]
            => $cu:ident($($cty:ty),* $(,)?) |$b:ident| ($($e:expr),* $(,)?);
    )*) => {
        $(
            #[allow(unused_variables, unused_mut, clippy::unnecessary_cast)]
            pub unsafe fn $roc(handle: rocblas_handle, $($arg: $ty),*) -> rocblas_status {
                static F: OnceLock<Option<unsafe extern "C" fn(Cu, $($cty),*) -> cublas::Status>> = OnceLock::new();
                // SAFETY: the caller's handle.
                unsafe {
                    Handle::blas(handle, |h| {
                        $(let Some($conv) = crate::convert::$f($conv) else { return rocblas_status_invalid_value };)*
                        let args = [$((stringify!($arg), Value::from($arg))),*];
                        if $bc < 0 {
                            return rocblas_status_invalid_size;
                        }
                        or_return!(check::pointers(&args));
                        let Some(f) = cublas::function(&F, concat!(stringify!($cu), "\0").as_bytes()) else {
                            return rocblas_status_not_implemented;
                        };
                        check::numerics(h, stringify!($roc), &args, || {
                            // SAFETY: arrays of `batch_count` pointers, as rocBLAS's batched functions take.
                            $(let $array = or_return!(pointers(h, $array, $bc as usize));)*
                            for $b in 0..$bc as isize {
                                // SAFETY: batch b's operands, which cuBLAS takes as the unbatched function's.
                                let s = cublas::status(f(h.cublas, $($e),*));
                                if s != rocblas_status_success {
                                    return s;
                                }
                            }
                            rocblas_status_success
                        })
                    })
                }
            }
        )*
    };
}

/// Batched functions on zlocm's own unbatched function: `rocblas_x(params) batch_count [arrays] => rocblas_y |b| (arguments
/// of batch b)`.
macro_rules! batched_own {
    ($(
        $roc:ident($($arg:ident: $ty:ty),* $(,)?) $bc:ident [$($array:ident),*] => $base:ident |$b:ident| ($($e:expr),* $(,)?);
    )*) => {
        $(
            #[allow(unused_variables, clippy::unnecessary_cast)]
            pub unsafe fn $roc(handle: rocblas_handle, $($arg: $ty),*) -> rocblas_status {
                // SAFETY: the caller's handle.
                unsafe {
                    Handle::blas(handle, |h| {
                        if $bc < 0 {
                            return rocblas_status_invalid_size;
                        }
                        // SAFETY: arrays of `batch_count` pointers, as rocBLAS's batched functions take.
                        $(let $array = or_return!(pointers(h, $array, $bc as usize));)*
                        for $b in 0..$bc as isize {
                            // SAFETY: batch b's operands.
                            let s = $base(handle, $($e),*);
                            if s != rocblas_status_success {
                                return s;
                            }
                        }
                        rocblas_status_success
                    })
                }
            }
        )*
    };
}

/// `_64` functions on their 32-bit function: `rocblas_x_64(params) [64-bit integers] => rocblas_x(arguments)`.
macro_rules! narrow {
    ($($roc:ident($($arg:ident: $ty:ty),* $(,)?) [$($n:ident),*] => $twin:ident($($a:ident),* $(,)?);)*) => {
        $(
            pub unsafe fn $roc(handle: rocblas_handle, $($arg: $ty),*) -> rocblas_status {
                $(let Ok($n) = i32::try_from($n) else { return rocblas_status_invalid_size };)*
                // SAFETY: the caller's arguments.
                unsafe { $twin(handle, $($a),*) }
            }
        )*
    };
}

/// An array of pointers as rocBLAS's batched functions take it: typed, or untyped (`_batched_ex`).
pub trait Array: Copy {
    type Elem: Copy;
    fn first(self) -> *const Self::Elem;
}
impl<T> Array for *const *const T {
    type Elem = *const T;
    fn first(self) -> *const *const T {
        self
    }
}
impl<T> Array for *const *mut T {
    type Elem = *mut T;
    fn first(self) -> *const *mut T {
        self
    }
}
impl Array for *const c_void {
    type Elem = *const c_void;
    fn first(self) -> *const *const c_void {
        self.cast()
    }
}
impl Array for *mut c_void {
    type Elem = *mut c_void;
    fn first(self) -> *const *mut c_void {
        self.cast_const().cast()
    }
}

/// The `n` pointers of the array `array` (in device or host memory: CUDA tells), read on the handle's stream once
/// the work before is done.
///
/// # Safety
/// `array` holds `n` pointers.
pub unsafe fn pointers<A: Array>(h: &Handle, array: A, n: usize) -> Result<Vec<A::Elem>, rocblas_status> {
    let mut out = Vec::<A::Elem>::with_capacity(n);
    let array = array.first();
    if n == 0 {
        return Ok(out);
    }
    if array.is_null() {
        return Err(rocblas_status_invalid_pointer);
    }
    let d = driver()?;
    // SAFETY: n elements of the array into the vector's room, then waited for.
    unsafe {
        cu_ok((d.cuMemcpyAsync)(out.as_mut_ptr() as u64, array as u64, n * size_of::<A::Elem>(), h.stream))?;
        cu_ok((d.cuStreamSynchronize)(h.stream))?;
        out.set_len(n);
    }
    Ok(out)
}

include!("forward.rs");
