//! zlocm's hipBLAS with zlocm's rocBLAS in the process (linked in, found in the global scope): hipBLAS handles are
//! rocBLAS handles, and the stream, pointer mode and atomics mode set through hipBLAS are the rocBLAS handle's, as
//! rocSOLVER reads them. The test fails without a CUDA device or cuBLAS.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/require.rs"]
mod require;

use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_blas::hipblas::*;
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_cuda::{CUDA_SUCCESS, driver};

/// Function addresses, shareable in a static.
#[allow(dead_code)]
struct Keep([*const (); 5]);
// SAFETY: the addresses are only kept, never called through here.
unsafe impl Sync for Keep {}

/// The rocBLAS functions zlocm-blas resolves from the process.
#[used]
static KEEP: Keep = Keep([
    zlocm_rocblas::rocblas_create_handle as *const (),
    zlocm_rocblas::rocblas_destroy_handle as *const (),
    zlocm_rocblas::rocblas_set_stream as *const (),
    zlocm_rocblas::rocblas_set_pointer_mode as *const (),
    zlocm_rocblas::rocblas_set_atomics_mode as *const (),
]);

#[test]
fn hipblas_state_is_the_rocblas_handles() {
    if !cuda::context() {
        return;
    }
    let mut h = null_mut();
    if unsafe { hipblasCreate(&mut h) } != HIPBLAS_STATUS_SUCCESS {
        require::missing("cuBLAS", require::TOOLKIT);
    }
    let r: *mut c_void = h.cast();
    let d = driver().unwrap();
    let mut stream = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut stream, 1) }, CUDA_SUCCESS);

    assert_eq!(unsafe { hipblasSetStream(h, stream.cast()) }, HIPBLAS_STATUS_SUCCESS);
    let mut got = null_mut();
    assert_eq!(unsafe { zlocm_rocblas::rocblas_get_stream(r.cast(), &mut got) }, 0);
    assert_eq!(got.cast::<c_void>(), stream.cast::<c_void>(), "rocBLAS handle's stream");
    let mut hs = null_mut();
    assert_eq!(unsafe { hipblasGetStream(h, &mut hs) }, HIPBLAS_STATUS_SUCCESS);
    assert_eq!(hs.cast::<c_void>(), stream.cast::<c_void>());

    let mut mode: c_int = -1;
    assert_eq!(unsafe { hipblasSetPointerMode(h, 1) }, HIPBLAS_STATUS_SUCCESS);
    assert_eq!(unsafe { zlocm_rocblas::rocblas_get_pointer_mode(r.cast(), (&raw mut mode).cast()) }, 0);
    assert_eq!(mode, 1, "rocBLAS handle's pointer mode");
    assert_eq!(unsafe { hipblasSetPointerMode(h, 0) }, HIPBLAS_STATUS_SUCCESS);
    assert_eq!(unsafe { zlocm_rocblas::rocblas_get_pointer_mode(r.cast(), (&raw mut mode).cast()) }, 0);
    assert_eq!(mode, 0);

    assert_eq!(unsafe { hipblasSetAtomicsMode(h, 0) }, HIPBLAS_STATUS_SUCCESS);
    assert_eq!(unsafe { zlocm_rocblas::rocblas_get_atomics_mode(r.cast(), (&raw mut mode).cast()) }, 0);
    assert_eq!(mode, 0, "rocBLAS handle's atomics mode");

    // Back to the default stream on both.
    assert_eq!(unsafe { hipblasSetStream(h, null_mut()) }, HIPBLAS_STATUS_SUCCESS);
    assert_eq!(unsafe { zlocm_rocblas::rocblas_get_stream(r.cast(), &mut got) }, 0);
    assert!(got.is_null());
    assert_eq!(unsafe { hipblasDestroy(h) }, HIPBLAS_STATUS_SUCCESS);
    assert_eq!(unsafe { (d.cuStreamDestroy_v2)(stream) }, CUDA_SUCCESS);
}
