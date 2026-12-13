//! hipSOLVER's sparse API given descriptors of zlocm's hipSPARSE (zlocm-sparse linked in, so that its getters are
//! found in the process): AMD's hipSPARSE descriptors are rocSPARSE's, zlocm's cuSPARSE's, so zlocm's hipSOLVER reads
//! them with hipSPARSE's getters and gives csr2dense a rocSPARSE descriptor of theirs. Solves an SPD tridiagonal
//! system, 0- and 1-based, against x = ones when a CHOLMOD is on the library path; without one, checks
//! `hipsolverSpCreate`'s `HIPSOLVER_STATUS_NOT_SUPPORTED`. Fails without a CUDA device.

use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_solver::*;
use zlocm_solver_sys::hipsolverStatus_t::*;

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/lapack.rs"]
mod lapack;
#[path = "common/solver_links.rs"]
mod links;

use lapack::Dev;
use zlocm_rocsparse as _;
use zlocm_sparse as _;

unsafe extern "C" {
    fn hipsparseCreateMatDescr(d: *mut *mut c_void) -> u32;
    fn hipsparseDestroyMatDescr(d: *mut c_void) -> u32;
    fn hipsparseSetMatIndexBase(d: *mut c_void, base: u32) -> u32;
    fn hipsparseSetMatType(d: *mut c_void, ty: u32) -> u32;
    fn hipsparseGetMatType();
    fn hipsparseGetMatIndexBase();
    fn rocsparse_create_handle();
    fn rocsparse_destroy_handle();
    fn rocsparse_create_mat_descr();
    fn rocsparse_destroy_mat_descr();
    fn rocsparse_set_mat_index_base();
    fn rocsparse_get_mat_type();
    fn rocsparse_get_mat_index_base();
    fn rocsparse_scsr2dense();
    fn rocsparse_dcsr2dense();
    fn rocsparse_ccsr2dense();
    fn rocsparse_zcsr2dense();
}

/// The hipSPARSE and rocSPARSE functions hipSOLVER takes, kept in the binary.
#[used]
static KEEP_SPARSE: links::Keep<13> = links::Keep([
    hipsparseGetMatType as *const (),
    hipsparseGetMatIndexBase as *const (),
    rocsparse_create_handle as *const (),
    rocsparse_destroy_handle as *const (),
    rocsparse_create_mat_descr as *const (),
    rocsparse_destroy_mat_descr as *const (),
    rocsparse_set_mat_index_base as *const (),
    rocsparse_get_mat_type as *const (),
    rocsparse_get_mat_index_base as *const (),
    rocsparse_scsr2dense as *const (),
    rocsparse_dcsr2dense as *const (),
    rocsparse_ccsr2dense as *const (),
    rocsparse_zcsr2dense as *const (),
]);

#[test]
fn hipsparse_descriptors() {
    if !cuda::context() {
        return;
    }
    let cholmod = ["libcholmod.so.5", "libcholmod.so.4", "libcholmod.so.3", "libcholmod.so"]
        .iter()
        .any(|n| unsafe { libloading::Library::new(n) }.is_ok());
    let mut sp = null_mut();
    let s = unsafe { hipsolverSpCreate(&mut sp) };
    if !cholmod {
        assert_eq!(s, HIPSOLVER_STATUS_NOT_SUPPORTED);
        eprintln!("no CHOLMOD: only its absence checked");
        return;
    }
    assert_eq!(s, HIPSOLVER_STATUS_SUCCESS);
    let n = 5usize;
    for base in [0u32, 1] {
        let (mut val, mut row, mut col) = (vec![], vec![], vec![]);
        for i in 0..n {
            row.push(val.len() as c_int + base as c_int);
            for j in i.saturating_sub(1)..(i + 2).min(n) {
                val.push(if i == j { 4.0 } else { -1.0 });
                col.push(j as c_int + base as c_int);
            }
        }
        row.push(val.len() as c_int + base as c_int);
        let b: Vec<f64> = (0..n).map(|i| if i == 0 || i == n - 1 { 3.0 } else { 2.0 }).collect();
        let mut d = null_mut();
        unsafe {
            assert_eq!(hipsparseCreateMatDescr(&mut d), 0);
            assert_eq!(hipsparseSetMatIndexBase(d, base), 0);
        }
        let (dv, dr, dc, db) = (Dev::new(&val), Dev::new(&row), Dev::new(&col), Dev::new(&b));
        // a positive tolerance: CHOLMOD's copy of A loses its lower triangle (`cholmod_drop` of a symmetric
        // pattern), rocSOLVER takes all of A, 1-based too
        for qr in [false, true] {
            let dx = Dev::<f64>::zeros(n);
            let mut sing = -2;
            let nnz = val.len() as c_int;
            let s = unsafe {
                if qr {
                    hipsolverSpDcsrlsvqr(
                        sp,
                        n as c_int,
                        nnz,
                        d,
                        dv.p(),
                        dr.p(),
                        dc.p(),
                        db.p(),
                        0.0,
                        0,
                        dx.p(),
                        &mut sing,
                    )
                } else {
                    hipsolverSpDcsrlsvchol(
                        sp,
                        n as c_int,
                        nnz,
                        d,
                        dv.p(),
                        dr.p(),
                        dc.p(),
                        db.p(),
                        1e-12,
                        0,
                        dx.p(),
                        &mut sing,
                    )
                }
            };
            assert_eq!((s, sing), (HIPSOLVER_STATUS_SUCCESS, -1), "base {base} qr {qr}");
            let x = dx.get();
            assert!(x.iter().all(|v| (v - 1.0).abs() < 1e-12), "base {base} qr {qr}: {x:?}");
        }
        // a symmetric descriptor is refused
        unsafe {
            assert_eq!(hipsparseSetMatType(d, 1), 0);
            let s = hipsolverSpDcsrlsvqr(sp, n as c_int, 1, d, dv.p(), dr.p(), dc.p(), db.p(), 0.0, 0, dv.p(), &mut 0);
            assert_eq!(s, HIPSOLVER_STATUS_MATRIX_TYPE_NOT_SUPPORTED);
            hipsparseDestroyMatDescr(d);
        }
    }
    assert_eq!(unsafe { hipsolverSpDestroy(sp) }, HIPSOLVER_STATUS_SUCCESS);
}
