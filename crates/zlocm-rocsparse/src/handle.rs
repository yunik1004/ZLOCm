//! The handle: creation (with cuSPARSE's handle it forwards to and rocBLAS's, `blas_handle`), its stream and pointer mode, and the version.

use crate::core::*;
use crate::descr::*;
use std::ffi::{c_char, c_int};
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    create_handle => [rocsparse_create_handle],
    destroy_handle => [rocsparse_destroy_handle],
    set_stream => [rocsparse_set_stream],
    get_stream => [rocsparse_get_stream],
    set_pointer_mode => [rocsparse_set_pointer_mode],
    get_pointer_mode => [rocsparse_get_pointer_mode],
    get_version => [rocsparse_get_version],
    get_git_rev => [rocsparse_get_git_rev],
);

fn create_handle(handle: Option<&mut rocsparse_handle>) -> Result {
    let handle = handle.ok_or(INVALID_POINTER)?;
    let ctx = zlocm_kernels::device::context().map_err(|_| INTERNAL_ERROR)?;
    let mut cusparse = std::ptr::null_mut();
    crate::nv::nv!(cusparseCreate(&mut cusparse))?;
    crate::kernels::ready();
    let scratch = DevMem::zeroed_persistent(SCRATCH)?;
    sync(std::ptr::null_mut())?;
    let blas = crate::rocblas::create().inspect_err(|_| {
        if let Ok(lib) = crate::nv::lib() {
            // SAFETY: the handle made above, not used again.
            unsafe { (lib.cusparseDestroy)(cusparse) };
        }
    })?;
    *handle = boxed(Handle {
        stream: std::ptr::null_mut(),
        pointer_mode: rocsparse_pointer_mode_::rocsparse_pointer_mode_host,
        cusparse,
        ctx,
        scratch,
        blas,
    });
    Ok(())
}

unsafe fn destroy_handle(handle: rocsparse_handle) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    if let Ok(lib) = crate::nv::lib() {
        // SAFETY: the handle this one made.
        unsafe { (lib.cusparseDestroy)(h.cusparse) };
    }
    crate::rocblas::destroy(h.blas);
    // SAFETY: made by `create_handle`, not used again.
    unsafe { unbox::<Handle, _>(handle) };
    Ok(())
}

unsafe fn set_stream(handle: rocsparse_handle, stream: hipStream_t) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    h.stream = stream.cast();
    // The rocBLAS handle follows (`_rocsparse_handle::set_stream`).
    crate::rocblas::set_stream(h.blas, stream.cast())
}

unsafe fn get_stream(handle: rocsparse_handle, stream: Option<&mut hipStream_t>) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    *stream.ok_or(INVALID_POINTER)? = h.stream.cast();
    Ok(())
}

unsafe fn set_pointer_mode(handle: rocsparse_handle, mode: rocsparse_pointer_mode) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(mode <= rocsparse_pointer_mode_::rocsparse_pointer_mode_device, INVALID_VALUE);
    h.pointer_mode = mode;
    // The rocBLAS handle follows (`_rocsparse_handle::set_pointer_mode`).
    crate::rocblas::set_pointer_mode(h.blas, mode)
}

unsafe fn get_pointer_mode(handle: rocsparse_handle, mode: Option<&mut rocsparse_pointer_mode>) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    *mode.ok_or(INVALID_POINTER)? = h.pointer_mode;
    Ok(())
}

unsafe fn get_version(handle: rocsparse_handle, version: Option<&mut c_int>) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    *version.ok_or(INVALID_POINTER)? =
        (ROCSPARSE_VERSION_MAJOR * 100000 + ROCSPARSE_VERSION_MINOR * 100 + ROCSPARSE_VERSION_PATCH) as c_int;
    Ok(())
}

/// The real library's revision (`ROCSPARSE_VERSION_TWEAK` of ROCm 7.2.4's rocSPARSE).
const GIT_REV: &[u8] = b"dabb6df2b9\0";

unsafe fn get_git_rev(handle: rocsparse_handle, rev: *mut c_char) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(rev);
    // SAFETY: the caller's buffer holds the revision (rocSPARSE writes the same bytes).
    unsafe { std::ptr::copy_nonoverlapping(GIT_REV.as_ptr().cast(), rev, GIT_REV.len()) };
    Ok(())
}
