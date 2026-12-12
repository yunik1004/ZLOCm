//! NVIDIA's cuRAND, for its Sobol direction vectors (rocRAND's bit for bit; see `tables`): the functions returning
//! them, resolved from `libcurand.so.10` on first use (`zlocm_entry::open_nvidia`), and their values (`curand.h` of
//! CUDA 13).
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::OnceLock;

pub type Status = u32;

pub const SUCCESS: Status = 0;

/// `CURAND_DIRECTION_VECTORS_32_JOEKUO6` and `CURAND_DIRECTION_VECTORS_64_JOEKUO6`.
pub const DIRECTION_VECTORS_32_JOEKUO6: u32 = 101;
pub const DIRECTION_VECTORS_64_JOEKUO6: u32 = 103;

macro_rules! curand {
    ($($name:ident($($t:ty),* $(,)?);)*) => {
        /// The resolved cuRAND entry points.
        pub struct Curand {
            $(pub $name: unsafe extern "C" fn($($t),*) -> Status,)*
            _lib: libloading::Library,
        }

        impl Curand {
            fn load() -> Result<Self, String> {
                let lib = zlocm_entry::open_nvidia("libcurand.so.10")?;
                Ok(Self {
                    // SAFETY: each symbol is the cuRAND function of that name, whose type `curand.h` gives.
                    $($name: *unsafe { lib.get(concat!(stringify!($name), "\0").as_bytes()) }
                        .map_err(|e| format!("{}: {e}", stringify!($name)))?,)*
                    _lib: lib,
                })
            }
        }
    };
}

curand! {
    curandGetDirectionVectors32(*mut *const c_void, u32);
    curandGetDirectionVectors64(*mut *const c_void, u32);
}

/// cuRAND, loaded once; `Err` says why it could not be.
pub fn curand() -> Result<&'static Curand, &'static str> {
    static CURAND: OnceLock<Result<Curand, String>> = OnceLock::new();
    CURAND.get_or_init(Curand::load).as_ref().map_err(String::as_str)
}
