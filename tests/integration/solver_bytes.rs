//! `HIPSOLVER_BUFFERSIZE_RETURN_BYTES`, which AMD's hipSOLVER reads at every call: with it set, the `_bufferSize`
//! functions that give elements give bytes, and the functions take `lwork` in bytes. A binary of its own, as the
//! variable is the process's. Fails without a CUDA device.

use std::ffi::c_int;
use std::ptr::null_mut;
use zlocm_solver::*;
use zlocm_solver_sys::hipsolverStatus_t::*;

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/lapack.rs"]
mod lapack;
#[path = "common/solver_links.rs"]
mod links;

use lapack::*;

#[test]
fn sizes_in_bytes_when_asked() {
    if !cuda::context() {
        return;
    }
    let mut h = null_mut();
    assert_eq!(unsafe { hipsolverCreate(&mut h) }, HIPSOLVER_STATUS_SUCCESS);
    let (m, n) = (40usize, 30usize);
    let (mi, ni) = (m as c_int, n as c_int);
    let size = |getrf: bool| {
        let mut l = 0;
        let s = unsafe {
            if getrf {
                hipsolverZgetrf_bufferSize(h, mi, ni, null_mut(), mi, &mut l)
            } else {
                hipsolverZungqr_bufferSize(h, mi, ni, ni, null_mut(), mi, null_mut(), &mut l)
            }
        };
        assert_eq!(s, HIPSOLVER_STATUS_SUCCESS);
        l as usize
    };
    let (getrf_elems, ungqr_elems) = (size(true), size(false));
    // SAFETY: the only test of this binary.
    unsafe { std::env::set_var("HIPSOLVER_BUFFERSIZE_RETURN_BYTES", "1") };
    let (getrf_bytes, ungqr_bytes) = (size(true), size(false));
    assert_eq!(getrf_bytes, getrf_elems, "getrf's size is in bytes either way");
    assert_eq!(ungqr_bytes, ungqr_elems * 16, "ungqr's in elements unless asked");
    // the size taken in bytes: ungqr runs with exactly the bytes given
    let a = Mat::random::<zlocm_solver_sys::hipDoubleComplex>(m, n, 3);
    let da = Dev::<zlocm_solver_sys::hipDoubleComplex>::new(&a.to(m));
    let tau = Dev::<zlocm_solver_sys::hipDoubleComplex>::zeros(n);
    let work = Dev::<u8>::zeros(ungqr_bytes);
    let info = Dev::<c_int>::new(&[5]);
    let mut gl = 0;
    unsafe {
        assert_eq!(hipsolverZgeqrf_bufferSize(h, mi, ni, da.p(), mi, &mut gl), HIPSOLVER_STATUS_SUCCESS);
        let gw = Dev::<u8>::zeros(gl as usize);
        let s = hipsolverZgeqrf(h, mi, ni, da.p(), mi, tau.p(), gw.p().cast(), gl, info.p());
        assert_eq!(s, HIPSOLVER_STATUS_SUCCESS);
        let s = hipsolverZungqr(h, mi, ni, ni, da.p(), mi, tau.p(), work.p().cast(), ungqr_bytes as c_int, info.p());
        assert_eq!(s, HIPSOLVER_STATUS_SUCCESS);
    }
    assert_eq!(info.get(), vec![0]);
    assert_orthonormal(&Mat::from(&da.get(), m, n, m), 1e-10, "Q");
    unsafe { std::env::remove_var("HIPSOLVER_BUFFERSIZE_RETURN_BYTES") };
    assert_eq!(unsafe { hipsolverDestroy(h) }, HIPSOLVER_STATUS_SUCCESS);
}
