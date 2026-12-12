//! librocblas's side of what every entry point shares (`zlocm_entry`): its return values, and the arguments it logs
//! (`ROCBLAS_LAYER`, `log`).

use std::ffi::{c_char, c_void};
use zlocm_rocblas_sys::rocblas_status_::*;

pub use zlocm_entry::FromC;

/// librocblas, the library whose return values `Ret` gives.
pub struct Rocblas;

/// A return type of librocblas's entry points.
pub trait Ret: zlocm_entry::Ret<Rocblas> {}
impl<R: zlocm_entry::Ret<Rocblas>> Ret for R {}

// `rocblas_status` (and `rocblas_pointer_mode`, which only `rocblas_pointer_to_mode` returns) is `c_uint`.
impl zlocm_entry::Ret<Rocblas> for u32 {
    fn unimplemented() -> Self {
        rocblas_status_not_implemented
    }
    fn panicked() -> Self {
        rocblas_status_internal_error
    }
    fn failure(&self) -> Option<i64> {
        (*self != rocblas_status_success).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<Rocblas> for *const c_char {
    fn unimplemented() -> Self {
        c"(zlocm: unimplemented)".as_ptr()
    }
}

impl zlocm_entry::Ret<Rocblas> for () {
    fn unimplemented() -> Self {}
}

impl zlocm_entry::Ret<Rocblas> for bool {
    fn unimplemented() -> Self {
        false
    }
}

/// An argument as the logs show it.
#[derive(Clone, Copy, Debug)]
pub enum Value {
    Int(i64),
    Uint(u64),
    Float(f64),
    Bool(bool),
    /// A pointer, and the type of what it points at when that is a scalar the log may read (`alpha` on the host).
    Ptr(*const c_void, Scalar),
}

/// The type of what a logged pointer points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    Other,
    F32,
    F64,
    C32,
    C64,
    Half,
    Bf16,
    I32,
}

macro_rules! value_from {
    ($($t:ty => $v:ident as $c:ty),* $(,)?) => {
        $(impl From<$t> for Value {
            fn from(x: $t) -> Self {
                Value::$v(x as $c)
            }
        })*
    };
}

value_from!(i32 => Int as i64, i64 => Int as i64, u32 => Uint as u64, u64 => Uint as u64, usize => Uint as u64,
    f32 => Float as f64, f64 => Float as f64);

impl From<bool> for Value {
    fn from(x: bool) -> Self {
        Value::Bool(x)
    }
}

/// The scalar type behind a pointer, for logging host scalars.
pub trait Pointee {
    const SCALAR: Scalar = Scalar::Other;
}

macro_rules! pointee {
    ($($t:ty => $s:ident),* $(,)?) => { $(impl Pointee for $t { const SCALAR: Scalar = Scalar::$s; })* };
    (other $($t:ty),* $(,)?) => { $(impl Pointee for $t {})* };
}

pointee!(f32 => F32, f64 => F64, zlocm_rocblas_sys::rocblas_float_complex => C32,
    zlocm_rocblas_sys::rocblas_double_complex => C64, zlocm_rocblas_sys::rocblas_half => Half,
    zlocm_rocblas_sys::rocblas_bfloat16 => Bf16, i32 => I32);
pointee!(other c_void, i8, u8, i64, u32, u64, usize, bool, zlocm_rocblas_sys::_rocblas_handle,
    zlocm_rocblas_sys::ihipStream_t, zlocm_rocblas_sys::ihipEvent_t, zlocm_rocblas_sys::rocblas_device_malloc_base);

impl<T: Pointee + ?Sized> Pointee for *const T {}
impl<T: Pointee + ?Sized> Pointee for *mut T {}

impl<T: Pointee> From<*const T> for Value {
    fn from(p: *const T) -> Self {
        Value::Ptr(p.cast(), T::SCALAR)
    }
}

impl<T: Pointee> From<*mut T> for Value {
    fn from(p: *mut T) -> Self {
        Value::Ptr(p.cast_const().cast(), T::SCALAR)
    }
}

/// Runs an implemented entry point, logging its call as `ROCBLAS_LAYER` asks (`args` gives the arguments' names and
/// values).
pub fn call<R: Ret>(name: &str, args: impl FnOnce() -> Vec<(&'static str, Value)>, f: impl FnOnce() -> R) -> R {
    if crate::log::enabled() {
        crate::log::call(name, &args());
    }
    zlocm_entry::call::<Rocblas, R>(name, f)
}
