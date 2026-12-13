//! What the entry points of libhipfft, libhipfftw and librocfft return when a call panics (`zlocm_entry`), one marker
//! type per library: `HIPFFT_INTERNAL_ERROR`, a null plan or pointer (hipFFTW reports failures so), and
//! `rocfft_status_failure`.

use zlocm_fft_sys::*;

pub use zlocm_entry::FromC;

/// libhipfft.
pub struct HipFft;
/// libhipfftw.
pub struct Fftw;
/// librocfft.
pub struct RocFft;

impl zlocm_entry::Ret<HipFft> for hipfftResult {
    fn unimplemented() -> Self {
        hipfftResult_t::HIPFFT_NOT_IMPLEMENTED
    }
    fn panicked() -> Self {
        hipfftResult_t::HIPFFT_INTERNAL_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != hipfftResult_t::HIPFFT_SUCCESS).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<RocFft> for rocfft_status {
    fn unimplemented() -> Self {
        rocfft_status_e::rocfft_status_failure
    }
    fn failure(&self) -> Option<i64> {
        (*self != rocfft_status_e::rocfft_status_success).then_some(i64::from(*self))
    }
}

impl<T> zlocm_entry::Ret<Fftw> for *mut T {
    fn unimplemented() -> Self {
        std::ptr::null_mut()
    }
    fn failure(&self) -> Option<i64> {
        self.is_null().then_some(0)
    }
}

impl zlocm_entry::Ret<Fftw> for () {
    fn unimplemented() -> Self {}
}

impl zlocm_entry::Ret<Fftw> for f64 {
    fn unimplemented() -> Self {
        0.0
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
