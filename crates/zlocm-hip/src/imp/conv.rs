//! Conversions the entry points share: HIP pointers and CUDA device addresses, HIP memory locations and CUDA's,
//! and the per-thread default stream of the `_spt` functions.

use super::ctx::{self, cu, tri};
use std::ffi::{c_int, c_void};
use zlocm_cuda::{CUdeviceptr, CUstream, MemLocation};
use zlocm_hip_sys::*;

/// The CUDA device address of a HIP pointer (with unified addressing, the same number).
pub(crate) fn dptr<T>(p: *const T) -> CUdeviceptr {
    p as usize as CUdeviceptr
}

/// The HIP pointer of a CUDA device address.
pub(crate) fn hip_ptr(p: CUdeviceptr) -> *mut c_void {
    p as usize as *mut c_void
}

/// The CUDA location of a HIP one: the same type numbers and id.
pub(crate) fn location(l: hipMemLocation) -> MemLocation {
    MemLocation { kind: l.type_ as c_int, id: l.id }
}

/// `CU_STREAM_PER_THREAD`, which the `_spt` functions use for the null stream.
pub(crate) fn per_thread(stream: hipStream_t) -> CUstream {
    if stream.is_null() { 2 as CUstream } else { stream.cast() }
}

/// `f` run on the per-thread stream, which is then waited for: the synchronous `_spt` functions.
pub(crate) fn sync_per_thread(f: impl FnOnce(CUstream) -> hipError_t) -> hipError_t {
    let s = per_thread(std::ptr::null_mut());
    let r = f(s);
    if r != hipSuccess {
        return r;
    }
    let d = tri!(ctx::bind());
    cu!((d.cuStreamSynchronize)(s));
    hipSuccess
}
