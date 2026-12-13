//! zlocm's rocBLAS and rocSOLVER (zlocm-rocblas and zlocm-rocsolver, linked into the test binary) as the libraries
//! zlocm's hipSOLVER resolves from the process: every function it calls is kept in the binary (and exported with
//! -rdynamic, see zlocm-solver's build.rs) by referencing it here. Included with
//! `#[path = "common/solver_links.rs"] mod links;`.
#![allow(dead_code)]

use std::ffi::c_void;
use zlocm_rocsolver as _;

/// Function addresses, shareable in a static.
pub struct Keep<const N: usize>(pub [*const (); N]);
// SAFETY: the addresses are only kept, never called through here.
unsafe impl<const N: usize> Sync for Keep<N> {}

unsafe extern "C" {
    // rocBLAS's variadic functions, in zlocm-rocblas's C part.
    fn rocblas_set_optimal_device_memory_size_impl(handle: *mut c_void, count: usize, ...) -> u32;
    fn rocblas_device_malloc_alloc(handle: *mut c_void, res: *mut *mut c_void, count: usize, ...) -> u32;
}

/// The rocBLAS functions hipSOLVER calls.
#[used]
pub static KEEP_ROCBLAS: Keep<15> = Keep([
    zlocm_rocblas::rocblas_create_handle as *const (),
    zlocm_rocblas::rocblas_destroy_handle as *const (),
    zlocm_rocblas::rocblas_get_stream as *const (),
    zlocm_rocblas::rocblas_set_stream as *const (),
    zlocm_rocblas::rocblas_get_atomics_mode as *const (),
    zlocm_rocblas::rocblas_set_atomics_mode as *const (),
    zlocm_rocblas::rocblas_start_device_memory_size_query as *const (),
    zlocm_rocblas::rocblas_stop_device_memory_size_query as *const (),
    zlocm_rocblas::rocblas_set_workspace as *const (),
    zlocm_rocblas::rocblas_is_managing_device_memory as *const (),
    rocblas_set_optimal_device_memory_size_impl as *const (),
    rocblas_device_malloc_alloc as *const (),
    zlocm_rocblas::rocblas_device_malloc_success as *const (),
    zlocm_rocblas::rocblas_device_malloc_get as *const (),
    zlocm_rocblas::rocblas_device_malloc_free as *const (),
]);

include!(concat!(env!("OUT_DIR"), "/keep_rocsolver.rs"));

/// The rocBLAS handle of a hipSOLVER handle, and its size query: (`true`) started or (`false`) stopped, with the size.
pub fn size_query(h: *mut c_void, on: bool) -> usize {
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
