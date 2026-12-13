//! What the entry points of librocrand and libhiprand return when a call panics (`zlocm_entry`), one marker type per
//! library: `ROCRAND_STATUS_INTERNAL_ERROR` and `HIPRAND_STATUS_INTERNAL_ERROR`.

use zlocm_rand_sys::*;

pub use zlocm_entry::FromC;

/// librocrand.
pub struct RocRand;
/// libhiprand.
pub struct HipRand;

impl zlocm_entry::Ret<RocRand> for rocrand_status::Type {
    fn unimplemented() -> Self {
        rocrand_status::ROCRAND_STATUS_INTERNAL_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != rocrand_status::ROCRAND_STATUS_SUCCESS).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<HipRand> for hiprandStatus_t {
    fn unimplemented() -> Self {
        hiprandStatus::HIPRAND_STATUS_NOT_IMPLEMENTED
    }
    fn panicked() -> Self {
        hiprandStatus::HIPRAND_STATUS_INTERNAL_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != hiprandStatus::HIPRAND_STATUS_SUCCESS).then_some(i64::from(*self))
    }
}

/// In a library's implementing module: what `library_entry_points!` calls there besides the implementations, which are
/// `call` (an implemented entry point), `unimplemented` (one that is not; none is left) and `FromC`.
macro_rules! library_entry {
    ($lib:ty) => {
        pub use crate::entry::FromC;

        /// Runs an implemented entry point in the HIP device's context (`zlocm_kernels::device::entry`).
        pub fn call<R: zlocm_entry::Ret<$lib>>(name: &str, f: impl FnOnce() -> R) -> R {
            zlocm_entry::call::<$lib, R>(name, || zlocm_kernels::device::entry(f))
        }

        /// An entry point zlocm does not implement: logged once.
        #[allow(dead_code)]
        pub fn unimplemented<R: zlocm_entry::Ret<$lib>>(name: &str) -> R {
            zlocm_entry::unimplemented::<$lib, R>(name)
        }
    };
}
