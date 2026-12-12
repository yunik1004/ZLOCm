//! zlocm's rocBLAS (zlocm-rocblas, linked into the test binary) as the rocBLAS of zlocm-rocsolver's tests: the
//! public C functions rocSOLVER uses on its handles are kept in the binary (and exported with -rdynamic) by
//! referencing them here. Included with `#[path = "common/rocblas_zlocm.rs"] mod rocblas;`.
#![allow(dead_code)]

use std::ffi::c_void;
use zlocm_rocblas_sys::{rocblas_device_malloc_base, rocblas_handle, rocblas_status};

pub type Handle = *mut c_void;

unsafe extern "C" {
    // rocBLAS's variadic functions, in zlocm-rocblas's C part.
    fn rocblas_set_optimal_device_memory_size_impl(handle: rocblas_handle, count: usize, ...) -> rocblas_status;
    fn rocblas_device_malloc_alloc(
        handle: rocblas_handle,
        res: *mut *mut rocblas_device_malloc_base,
        count: usize,
        ...
    ) -> rocblas_status;
}

/// Function addresses, shareable in a static.
pub struct Keep(pub [*const (); 14]);
// SAFETY: the addresses are only kept, never called through here.
unsafe impl Sync for Keep {}

/// The functions zlocm-rocsolver resolves from the process.
#[used]
pub static KEEP: Keep = Keep([
    zlocm_rocblas::rocblas_create_handle as *const (),
    zlocm_rocblas::rocblas_destroy_handle as *const (),
    zlocm_rocblas::rocblas_get_stream as *const (),
    zlocm_rocblas::rocblas_set_stream as *const (),
    zlocm_rocblas::rocblas_set_vector as *const (),
    zlocm_rocblas::rocblas_get_vector as *const (),
    zlocm_rocblas::rocblas_set_matrix as *const (),
    zlocm_rocblas::rocblas_get_matrix as *const (),
    zlocm_rocblas::rocblas_is_device_memory_size_query as *const (),
    rocblas_set_optimal_device_memory_size_impl as *const (),
    rocblas_device_malloc_alloc as *const (),
    zlocm_rocblas::rocblas_device_malloc_success as *const (),
    zlocm_rocblas::rocblas_device_malloc_get as *const (),
    zlocm_rocblas::rocblas_device_malloc_free as *const (),
]);

/// Starts (true) or ends the handle's device memory size query (rocBLAS's API); ending returns the size learnt.
pub fn size_query(h: Handle, on: bool) -> usize {
    let mut size = 0usize;
    // SAFETY: a live handle of this binary's rocBLAS.
    let st = unsafe {
        if on {
            zlocm_rocblas::rocblas_start_device_memory_size_query(h.cast())
        } else {
            zlocm_rocblas::rocblas_stop_device_memory_size_query(h.cast(), &mut size)
        }
    };
    assert_eq!(st, 0);
    size
}
