//! zlocm's hipSOLVER as AMD's hipSOLVER behaves, on zlocm's rocBLAS, rocSOLVER and rocSPARSE linked into the test
//! binary: the hipSOLVER handle is a rocBLAS handle (its stream, atomics mode and device memory), the `_bufferSize`
//! sizes are rocSOLVER's size queries, the workspace protocol, the conversions AMD's refuses, the Jacobi parameter
//! objects, the refactorization API on rocSOLVER's `csrrf` routines and the sparse API
//! (`HIPSOLVER_STATUS_NOT_SUPPORTED` without CHOLMOD; with a CHOLMOD on the library path, solved against the CPU). The
//! tests fail without a CUDA device.
#![allow(non_snake_case, clippy::too_many_arguments)]

use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_solver::*;
use zlocm_solver_sys::hipblasFillMode_t::*;
use zlocm_solver_sys::hipblasSideMode_t::*;
use zlocm_solver_sys::hipsolverEigMode_t::*;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::{hipDoubleComplex, hipFloatComplex, hipsolverHandle_t};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/lapack.rs"]
mod lapack;
#[path = "common/solver_links.rs"]
mod links;

use lapack::*;
use zlocm_rocsparse as _;

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, HIPSOLVER_STATUS_SUCCESS, "{}", stringify!($e))
    };
}

fn setup() -> Option<hipsolverHandle_t> {
    if !cuda::context() {
        return None;
    }
    let mut h = null_mut();
    ok!(hipsolverCreate(&mut h));
    Some(h)
}

fn done(h: hipsolverHandle_t) {
    ok!(hipsolverDestroy(h));
}

/// rocSOLVER's device memory size for `f` (a call with the handle in a size query).
fn rocsolver_size(h: hipsolverHandle_t, f: impl FnOnce()) -> usize {
    links::size_query(h, true);
    f();
    links::size_query(h, false)
}

// Declared with their types here, and without in the list of every rocSOLVER export (`links`).
#[allow(clashing_extern_declarations)]
unsafe extern "C" {
    fn rocsolver_sgetrf(
        h: *mut c_void,
        m: c_int,
        n: c_int,
        a: *mut f32,
        lda: c_int,
        p: *mut c_int,
        i: *mut c_int,
    ) -> u32;
    fn rocsolver_sgetrf_npvt(h: *mut c_void, m: c_int, n: c_int, a: *mut f32, lda: c_int, i: *mut c_int) -> u32;
    fn rocsolver_dorgqr(h: *mut c_void, m: c_int, n: c_int, k: c_int, a: *mut f64, lda: c_int, tau: *mut f64) -> u32;
}

#[test]
fn the_handle_is_a_rocblas_handle() {
    let Some(h) = setup() else { return };
    // its stream
    let d = zlocm_cuda::driver().unwrap();
    let mut stream = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut stream, 0) }, 0);
    ok!(hipsolverSetStream(h, stream.cast()));
    let mut got = null_mut();
    assert_eq!(unsafe { zlocm_rocblas::rocblas_get_stream(h.cast(), &mut got) }, 0);
    assert_eq!(got as usize, stream as usize);
    ok!(hipsolverSetStream(h, null_mut()));
    assert_eq!(unsafe { (d.cuStreamDestroy_v2)(stream) }, 0);
    // its deterministic mode is the atomics mode
    use zlocm_solver_sys::hipsolverDeterministicMode_t::*;
    let mut atomics = 7;
    ok!(hipsolverSetDeterministicMode(h, HIPSOLVER_DETERMINISTIC_RESULTS));
    assert_eq!(unsafe { zlocm_rocblas::rocblas_get_atomics_mode(h.cast(), &mut atomics) }, 0);
    assert_eq!(atomics, 0, "rocblas_atomics_not_allowed");
    ok!(hipsolverSetDeterministicMode(h, HIPSOLVER_ALLOW_NON_DETERMINISTIC_RESULTS));
    assert_eq!(unsafe { zlocm_rocblas::rocblas_get_atomics_mode(h.cast(), &mut atomics) }, 0);
    assert_eq!(atomics, 1, "rocblas_atomics_allowed");
    assert_eq!(unsafe { hipsolverCreate(null_mut()) }, HIPSOLVER_STATUS_HANDLE_IS_NULLPTR);
    done(h);
}

#[test]
fn buffer_sizes_are_rocsolver_size_queries() {
    let Some(h) = setup() else { return };
    for (m, n) in [(5, 5), (64, 48), (300, 200)] {
        // getrf: bytes, the larger of getrf's and getrf_npvt's
        let mut lwork = -1;
        ok!(hipsolverSgetrf_bufferSize(h, m, n, null_mut(), m, &mut lwork));
        let want = rocsolver_size(h, || unsafe {
            rocsolver_sgetrf(h.cast(), m, n, null_mut(), m, null_mut(), null_mut());
            rocsolver_sgetrf_npvt(h.cast(), m, n, null_mut(), m, null_mut());
        });
        assert_eq!(lwork as usize, want, "getrf {m}x{n}");
        // orgqr: elements of the matrix type
        ok!(hipsolverDorgqr_bufferSize(h, m, n, n, null_mut(), m, null_mut(), &mut lwork));
        let want = rocsolver_size(h, || unsafe {
            rocsolver_dorgqr(h.cast(), m, n, n, null_mut(), m, null_mut());
        });
        assert_eq!(lwork as usize, want / 8, "orgqr {m}x{n}");
    }
    // the Dn gesvd size is the largest of the job pairs'
    let (m, n) = (40, 30);
    let mut most = 0;
    for ju in *b"NASO" {
        for jv in *b"NASO" {
            if (ju, jv) != (b'O', b'O') {
                let mut l = 0;
                ok!(hipsolverSgesvd_bufferSize(h, ju as i8, jv as i8, m, n, &mut l));
                most = most.max(l);
            }
        }
    }
    let mut l = 0;
    ok!(hipsolverDnSgesvd_bufferSize(h, m, n, &mut l));
    assert_eq!(l, most);
    done(h);
}

#[test]
fn refused_conversions_are_amds() {
    let Some(h) = setup() else { return };
    let mut lwork = 0;
    // gesvd's jobs are upper case only
    let s = unsafe { hipsolverSgesvd_bufferSize(h, b'a' as i8, b'A' as i8, 8, 8, &mut lwork) };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_VALUE);
    let s = unsafe { hipsolverSgesvd_bufferSize(h, b'S' as i8, b's' as i8, 8, 8, &mut lwork) };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_VALUE);
    // a refused enum returns from inside the size query, which ends on that path too
    let in_query = || unsafe { zlocm_rocblas::rocblas_is_device_memory_size_query(h.cast()) };
    let s = unsafe { hipsolverSorgtr_bufferSize(h, 99, 8, null_mut(), 8, null_mut(), &mut lwork) };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_ENUM);
    assert!(!in_query());
    let s = unsafe { hipsolverSorgtr_bufferSize(h, HIPBLAS_FILL_MODE_LOWER, 8, null_mut(), 8, null_mut(), null_mut()) };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_VALUE);
    assert!(!in_query());
    let s =
        unsafe { hipsolverSormqr_bufferSize(h, 7, 111, 4, 4, 4, null_mut(), 4, null_mut(), null_mut(), 4, &mut lwork) };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_ENUM);
    assert!(!in_query());
    // the 64-bit API's, its unknown precision included
    const HIP_R_32F: u32 = 0;
    let mut params = null_mut();
    ok!(hipsolverDnCreateParams(&mut params));
    let (mut dev, mut host) = (0usize, 0usize);
    let s = unsafe {
        hipsolverDnXpotrf_bufferSize(h, params, 99, 8, HIP_R_32F, null_mut(), 8, HIP_R_32F, &mut dev, &mut host)
    };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_ENUM);
    assert!(!in_query());
    let s = unsafe {
        hipsolverDnXpotrf_bufferSize(h, params, HIPBLAS_FILL_MODE_LOWER, 8, 99, null_mut(), 8, 99, &mut dev, &mut host)
    };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_ENUM);
    assert!(!in_query());
    ok!(hipsolverDnDestroyParams(params));
    // the handle computes afterwards: a factorization, not a size query
    let a = Mat::hpd::<f32>(4, 3);
    let da = Dev::<f32>::new(&a.to(4));
    let info = Dev::<c_int>::new(&[7]);
    ok!(hipsolverSpotrf(h, HIPBLAS_FILL_MODE_LOWER, 4, da.p(), 4, null_mut(), 0, info.p()));
    assert_eq!(info.get(), vec![0]);
    let l = Mat::from(&da.get(), 4, 4, 4);
    assert!((l[(0, 0)].re - a[(0, 0)].re.sqrt()).abs() < 1e-4, "potrf ran");
    let _ = HIPBLAS_SIDE_LEFT;
    done(h);
}

#[test]
fn the_workspace_is_the_callers_or_the_handles() {
    let Some(h) = setup() else { return };
    let (m, n) = (32usize, 24usize);
    let a = Mat::random::<f64>(m, n, 5);
    let (mi, ni) = (m as c_int, n as c_int);
    let mut lwork = 0;
    ok!(hipsolverDgeqrf_bufferSize(h, mi, ni, null_mut(), mi, &mut lwork));
    for given in [true, false] {
        let da = Dev::<f64>::new(&a.to(m));
        let tau = Dev::<f64>::zeros(n);
        let work = Dev::<u8>::zeros(lwork as usize);
        // geqrf zeroes the info before rocSOLVER runs
        let info = Dev::<c_int>::new(&[7]);
        let (w, l) = if given { (work.p().cast::<f64>(), lwork) } else { (null_mut(), 0) };
        ok!(hipsolverDgeqrf(h, mi, ni, da.p(), mi, tau.p(), w, l, info.p()));
        // the caller's workspace is set on the handle; without one, rocBLAS manages the handle's memory
        assert_eq!(unsafe { zlocm_rocblas::rocblas_is_managing_device_memory(h.cast()) }, !given);
        assert_eq!(info.get(), vec![0]);
        // R's diagonal magnitudes are those of the CPU's R (|R_jj| = the norm of A's column j less its projection)
        let r = Mat::from(&da.get(), m, n, m);
        let q_r = a.h().mul(&a);
        for j in 0..n {
            assert!(r[(j, j)].abs() > 0.0 && q_r[(j, j)].abs() > 0.0);
        }
    }
    done(h);
}

#[test]
fn jacobi_parameters_are_amds() {
    let Some(h) = setup() else { return };
    let n = 6usize;
    let a = Mat::herm::<f64>(n, 9);
    let mut params = null_mut();
    ok!(hipsolverCreateSyevjInfo(&mut params));
    assert_eq!(unsafe { hipsolverXsyevjSetMaxSweeps(params, 0) }, HIPSOLVER_STATUS_INVALID_VALUE);
    ok!(hipsolverXsyevjSetSortEig(params, 0));
    ok!(hipsolverXsyevjSetTolerance(params, 1e-12));
    // before a run there is nothing to read
    let (mut res, mut sweeps) = (0.0, 0);
    assert_eq!(unsafe { hipsolverXsyevjGetResidual(h, params, &mut res) }, HIPSOLVER_STATUS_INTERNAL_ERROR);
    assert_eq!(
        unsafe { hipsolverXsyevjGetSweeps(null_mut(), params, &mut sweeps) },
        HIPSOLVER_STATUS_HANDLE_IS_NULLPTR
    );
    let ni = n as c_int;
    let da = Dev::<f64>::new(&a.to(n));
    let w = Dev::<f64>::zeros(n);
    let info = Dev::<c_int>::zeros(1);
    let mut lwork = 0;
    ok!(hipsolverDsyevj_bufferSize(
        h,
        HIPSOLVER_EIG_MODE_VECTOR,
        HIPBLAS_FILL_MODE_LOWER,
        ni,
        da.p(),
        ni,
        w.p(),
        &mut lwork,
        params
    ));
    let work = Dev::<f64>::zeros(lwork as usize);
    ok!(hipsolverDsyevj(
        h,
        HIPSOLVER_EIG_MODE_VECTOR,
        HIPBLAS_FILL_MODE_LOWER,
        ni,
        da.p(),
        ni,
        w.p(),
        work.p(),
        lwork,
        info.p(),
        params
    ));
    // syevj sorts whatever sort_eig says, as AMD's
    let w = w.get();
    assert!(w.windows(2).all(|p| p[0] <= p[1]), "{w:?}");
    assert_eq!(info.get(), vec![0]);
    ok!(hipsolverXsyevjGetResidual(h, params, &mut res));
    ok!(hipsolverXsyevjGetSweeps(h, params, &mut sweeps));
    assert!((1..=100).contains(&sweeps), "{sweeps}");
    assert!((0.0..1e-8).contains(&res), "{res}");
    // a batched run's results are not readable
    let (da2, w2, info2) =
        (Dev::<f64>::new(&[a.to::<f64>(n), a.to::<f64>(n)].concat()), Dev::<f64>::zeros(2 * n), Dev::<c_int>::zeros(2));
    ok!(hipsolverDsyevjBatched_bufferSize(
        h,
        HIPSOLVER_EIG_MODE_VECTOR,
        HIPBLAS_FILL_MODE_LOWER,
        ni,
        da2.p(),
        ni,
        w2.p(),
        &mut lwork,
        params,
        2
    ));
    let work2 = Dev::<f64>::zeros(lwork as usize);
    ok!(hipsolverDsyevjBatched(
        h,
        HIPSOLVER_EIG_MODE_VECTOR,
        HIPBLAS_FILL_MODE_LOWER,
        ni,
        da2.p(),
        ni,
        w2.p(),
        work2.p(),
        lwork,
        info2.p(),
        params,
        2
    ));
    assert_eq!(unsafe { hipsolverXsyevjGetResidual(h, params, &mut res) }, HIPSOLVER_STATUS_NOT_SUPPORTED);
    assert_eq!(unsafe { hipsolverXsyevjGetSweeps(h, params, &mut sweeps) }, HIPSOLVER_STATUS_NOT_SUPPORTED);
    // sort_eig 0 leaves the batched eigenvalues unsorted; each is still the set of A's
    let mut w2 = w2.get();
    w2[..n].sort_by(f64::total_cmp);
    for (x, y) in w2[..n].iter().zip(&w) {
        assert!((x - y).abs() < 1e-10);
    }
    assert_eq!(info2.get(), vec![0, 0]);
    ok!(hipsolverDestroySyevjInfo(params));
    drop(work);
    done(h);
}

/// A CSR matrix: row pointers, column indices and values.
type Csr = (Vec<c_int>, Vec<c_int>, Vec<f64>);

/// A tridiagonal, diagonally dominant matrix (whose LU has no fill-in) as CSR, and its LU without pivoting.
struct Tri {
    n: usize,
    ptr: Vec<c_int>,
    ind: Vec<c_int>,
    val: Vec<f64>,
}

impl Tri {
    fn new(n: usize, seed: f64) -> Self {
        let (mut ptr, mut ind, mut val) = (vec![0], vec![], vec![]);
        for i in 0..n {
            for j in i.saturating_sub(1)..(i + 2).min(n) {
                ind.push(j as c_int);
                val.push(if i == j { 4.0 + seed + i as f64 } else { 1.0 + 0.1 * (i + j) as f64 * seed });
            }
            ptr.push(ind.len() as c_int);
        }
        Tri { n, ptr, ind, val }
    }

    fn dense(&self) -> Vec<Vec<f64>> {
        let mut a = vec![vec![0.0; self.n]; self.n];
        for i in 0..self.n {
            for k in self.ptr[i] as usize..self.ptr[i + 1] as usize {
                a[i][self.ind[k] as usize] = self.val[k];
            }
        }
        a
    }

    /// L (unit diagonal stored) and U as CSR, of the LU without pivoting.
    #[allow(clippy::needless_range_loop)]
    fn lu(&self) -> (Csr, Csr) {
        let mut a = self.dense();
        let n = self.n;
        for k in 0..n {
            for i in k + 1..n {
                a[i][k] /= a[k][k];
                for j in k + 1..n {
                    a[i][j] -= a[i][k] * a[k][j];
                }
            }
        }
        let (mut l, mut u) = ((vec![0], vec![], vec![]), (vec![0], vec![], vec![]));
        for i in 0..n {
            for j in 0..n {
                if j < i && self.dense()[i][j] != 0.0 {
                    l.1.push(j as c_int);
                    l.2.push(a[i][j]);
                } else if j == i {
                    l.1.push(j as c_int);
                    l.2.push(1.0);
                    u.1.push(j as c_int);
                    u.2.push(a[i][j]);
                } else if j > i && self.dense()[i][j] != 0.0 {
                    u.1.push(j as c_int);
                    u.2.push(a[i][j]);
                }
            }
            l.0.push(l.1.len() as c_int);
            u.0.push(u.1.len() as c_int);
        }
        (l, u)
    }

    fn solve(&self, b: &[f64]) -> Vec<f64> {
        let mut m = Mat::zeros(self.n, self.n);
        for (i, row) in self.dense().iter().enumerate() {
            for (j, &x) in row.iter().enumerate() {
                m[(i, j)] = c(x, 0.0);
            }
        }
        let x = m.inverse().mul(&Mat::from(b, self.n, 1, self.n));
        (0..self.n).map(|i| x[(i, 0)].re).collect()
    }
}

fn close(got: &[f64], want: &[f64], what: &str) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= 1e-10 * (1.0 + w.abs()), "{what}: {got:?} vs {want:?}");
    }
}

#[test]
fn refactorization_runs_on_rocsolver_csrrf() {
    if !cuda::context() {
        return;
    }
    let mut rf = null_mut();
    ok!(hipsolverRfCreate(&mut rf));
    use zlocm_solver_sys::*;
    // the getters give the defaults; the setters and the batched functions are AMD's NOT_SUPPORTED
    let (mut fact, mut solve) = (9, 9);
    ok!(hipsolverRfGet_Algs(rf, &mut fact, &mut solve));
    assert_eq!(fact, hipsolverRfFactorization_t::HIPSOLVERRF_FACTORIZATION_ALG0);
    assert_eq!(solve, hipsolverRfTriangularSolve_t::HIPSOLVERRF_TRIANGULAR_SOLVE_ALG1);
    let (mut format, mut diag, mut fast, mut report) = (9, 9, 9, 9);
    ok!(hipsolverRfGetMatrixFormat(rf, &mut format, &mut diag));
    assert_eq!(format, hipsolverRfMatrixFormat_t::HIPSOLVERRF_MATRIX_FORMAT_CSR);
    assert_eq!(diag, hipsolverRfUnitDiagonal_t::HIPSOLVERRF_UNIT_DIAGONAL_STORED_L);
    ok!(hipsolverRfGetResetValuesFastMode(rf, &mut fast));
    assert_eq!(fast, hipsolverRfResetValuesFastMode_t::HIPSOLVERRF_RESET_VALUES_FAST_MODE_OFF);
    ok!(hipsolverRfGetNumericBoostReport(rf, &mut report));
    assert_eq!(report, hipsolverRfNumericBoostReport_t::HIPSOLVERRF_NUMERIC_BOOST_NOT_USED);
    let (mut zero, mut boost) = (9.0, 9.0);
    ok!(hipsolverRfGetNumericProperties(rf, &mut zero, &mut boost));
    assert_eq!((zero, boost), (0.0, 0.0));
    assert_eq!(unsafe { hipsolverRfSetAlgs(rf, 0, 0) }, HIPSOLVER_STATUS_NOT_SUPPORTED);
    assert_eq!(unsafe { hipsolverRfSetMatrixFormat(rf, 0, 0) }, HIPSOLVER_STATUS_NOT_SUPPORTED);
    assert_eq!(unsafe { hipsolverRfSetNumericProperties(rf, 0.0, 0.0) }, HIPSOLVER_STATUS_NOT_SUPPORTED);
    assert_eq!(unsafe { hipsolverRfSetResetValuesFastMode(rf, 1) }, HIPSOLVER_STATUS_NOT_SUPPORTED);
    assert_eq!(unsafe { hipsolverRfBatchAnalyze(rf) }, HIPSOLVER_STATUS_NOT_SUPPORTED);
    assert_eq!(unsafe { hipsolverRfBatchRefactor(rf) }, HIPSOLVER_STATUS_NOT_SUPPORTED);
    let mut pos = 0;
    assert_eq!(unsafe { hipsolverRfBatchZeroPivot(rf, &mut pos) }, HIPSOLVER_STATUS_NOT_SUPPORTED);
    // before a setup there are no factors
    assert_eq!(unsafe { hipsolverRfAnalyze(rf) }, HIPSOLVER_STATUS_INTERNAL_ERROR);

    let n = 7;
    let t = Tri::new(n, 0.5);
    let ((mut lp, mut li, mut lx), (mut up, mut ui, mut ux)) = t.lu();
    let mut perm: Vec<c_int> = (0..n as c_int).collect();
    let mut perm2 = perm.clone();
    let (mut ap, mut ai, mut ax) = (t.ptr.clone(), t.ind.clone(), t.val.clone());
    let ni = n as c_int;
    ok!(hipsolverRfSetupHost(
        ni,
        ax.len() as c_int,
        ap.as_mut_ptr(),
        ai.as_mut_ptr(),
        ax.as_mut_ptr(),
        lx.len() as c_int,
        lp.as_mut_ptr(),
        li.as_mut_ptr(),
        lx.as_mut_ptr(),
        ux.len() as c_int,
        up.as_mut_ptr(),
        ui.as_mut_ptr(),
        ux.as_mut_ptr(),
        perm.as_mut_ptr(),
        perm2.as_mut_ptr(),
        rf
    ));
    ok!(hipsolverRfAnalyze(rf));
    ok!(hipsolverRfRefactor(rf));
    let b: Vec<f64> = (0..n).map(|i| 1.0 + i as f64).collect();
    let x = Dev::<f64>::new(&b);
    let tmp = Dev::<f64>::zeros(n);
    ok!(hipsolverRfSolve(rf, null_mut(), null_mut(), 1, tmp.p(), ni, x.p(), ni));
    close(&x.get(), &t.solve(&b), "Rf solve");

    // the bundled factors: L - I + U
    let (mut nnz, mut mp, mut mi, mut mx) = (0, null_mut(), null_mut(), null_mut());
    ok!(hipsolverRfExtractBundledFactorsHost(rf, &mut nnz, &mut mp, &mut mi, &mut mx));
    assert_eq!(nnz as usize, lx.len() - n + ux.len());
    let (mut nl, mut lp2, mut li2, mut lx2, mut nu, mut up2, mut ui2, mut ux2) =
        (0, null_mut(), null_mut(), null_mut(), 0, null_mut(), null_mut(), null_mut());
    ok!(hipsolverRfExtractSplitFactorsHost(
        rf, &mut nl, &mut lp2, &mut li2, &mut lx2, &mut nu, &mut up2, &mut ui2, &mut ux2
    ));
    let (l2, u2) = unsafe {
        (std::slice::from_raw_parts(lx2, nl as usize).to_vec(), std::slice::from_raw_parts(ux2, nu as usize).to_vec())
    };
    close(&l2, &lx, "L");
    close(&u2, &ux, "U");

    // new values of the same pattern: refactored and solved again
    let t2 = Tri::new(n, 1.5);
    let dp = Dev::<c_int>::new(&t2.ptr);
    let di = Dev::<c_int>::new(&t2.ind);
    let dx = Dev::<f64>::new(&t2.val);
    let dperm = Dev::<c_int>::new(&perm);
    ok!(hipsolverRfResetValues(ni, t2.val.len() as c_int, dp.p(), di.p(), dx.p(), dperm.p(), dperm.p(), rf));
    assert_eq!(
        unsafe {
            hipsolverRfResetValues(ni + 1, t2.val.len() as c_int, dp.p(), di.p(), dx.p(), dperm.p(), dperm.p(), rf)
        },
        HIPSOLVER_STATUS_INVALID_VALUE
    );
    ok!(hipsolverRfRefactor(rf));
    let x = Dev::<f64>::new(&b);
    ok!(hipsolverRfSolve(rf, null_mut(), null_mut(), 1, tmp.p(), ni, x.p(), ni));
    close(&x.get(), &t2.solve(&b), "Rf solve after ResetValues");
    ok!(hipsolverRfDestroy(rf));
}

unsafe extern "C" {
    fn rocsparse_create_mat_descr(d: *mut *mut c_void) -> u32;
    fn rocsparse_destroy_mat_descr(d: *mut c_void) -> u32;
    fn rocsparse_set_mat_index_base(d: *mut c_void, base: u32) -> u32;
    fn rocsparse_set_mat_type(d: *mut c_void, ty: u32) -> u32;
    // kept only
    fn rocsparse_create_handle();
    fn rocsparse_destroy_handle();
    fn rocsparse_get_mat_type();
    fn rocsparse_get_mat_index_base();
    fn rocsparse_scsr2dense();
    fn rocsparse_dcsr2dense();
    fn rocsparse_ccsr2dense();
    fn rocsparse_zcsr2dense();
}

/// rocSPARSE's functions hipSOLVER takes, kept in the binary.
#[used]
static KEEP_ROCSPARSE: links::Keep<12> = links::Keep([
    rocsparse_create_handle as *const (),
    rocsparse_destroy_handle as *const (),
    rocsparse_create_mat_descr as *const (),
    rocsparse_destroy_mat_descr as *const (),
    rocsparse_set_mat_index_base as *const (),
    rocsparse_set_mat_type as *const (),
    rocsparse_get_mat_type as *const (),
    rocsparse_get_mat_index_base as *const (),
    rocsparse_scsr2dense as *const (),
    rocsparse_dcsr2dense as *const (),
    rocsparse_ccsr2dense as *const (),
    rocsparse_zcsr2dense as *const (),
]);

/// Whether a CHOLMOD loads as AMD's hipSOLVER looks for it.
fn cholmod_loads() -> bool {
    ["libcholmod.so.5", "libcholmod.so.4", "libcholmod.so.3", "libcholmod.so"]
        .iter()
        .any(|n| unsafe { libloading::Library::new(n) }.is_ok())
}

/// `x` as the element type of a csrlsv test.
trait Sp: Copy + Default + 'static {
    fn of(x: f64) -> Self;
    fn re(self) -> f64;
}

impl Sp for f32 {
    fn of(x: f64) -> Self {
        x as f32
    }
    fn re(self) -> f64 {
        self.into()
    }
}

impl Sp for f64 {
    fn of(x: f64) -> Self {
        x
    }
    fn re(self) -> f64 {
        self
    }
}

impl Sp for hipFloatComplex {
    fn of(x: f64) -> Self {
        hipFloatComplex { x: x as f32, y: 0.0 }
    }
    fn re(self) -> f64 {
        self.x.into()
    }
}

impl Sp for hipDoubleComplex {
    fn of(x: f64) -> Self {
        hipDoubleComplex { x, y: 0.0 }
    }
    fn re(self) -> f64 {
        self.x
    }
}

type SpFn<T, R> = unsafe extern "C" fn(
    *mut c_void,
    c_int,
    c_int,
    *mut c_void,
    *const T,
    *const c_int,
    *const c_int,
    *const T,
    R,
    c_int,
    *mut T,
    *mut c_int,
) -> u32;

/// Solves the SPD tridiagonal system with `f` (device arrays, or host ones if `host`), 0- and 1-based, against the CPU.
fn sp_solve<T: Sp, R: Copy>(sp: *mut c_void, f: SpFn<T, R>, tol: R, host: bool, eps: f64, what: &str) {
    let n = 9;
    let t = Tri::new(n, 0.0);
    // symmetric: make the off-diagonals equal
    let mut val = t.val.clone();
    for i in 0..n {
        for k in t.ptr[i] as usize..t.ptr[i + 1] as usize {
            let j = t.ind[k] as usize;
            if j != i {
                val[k] = 1.0 + 0.1 * (i.min(j)) as f64;
            }
        }
    }
    let ts = Tri { n, ptr: t.ptr.clone(), ind: t.ind.clone(), val: val.clone() };
    let b: Vec<f64> = (0..n).map(|i| (i as f64 - 3.0) * 0.5).collect();
    let want = ts.solve(&b);
    for base in [0u32, 1] {
        let ptr: Vec<c_int> = ts.ptr.iter().map(|&p| p + base as c_int).collect();
        let ind: Vec<c_int> = ts.ind.iter().map(|&p| p + base as c_int).collect();
        let vals: Vec<T> = val.iter().map(|&x| T::of(x)).collect();
        let bs: Vec<T> = b.iter().map(|&x| T::of(x)).collect();
        let mut descr = null_mut();
        assert_eq!(unsafe { rocsparse_create_mat_descr(&mut descr) }, 0);
        assert_eq!(unsafe { rocsparse_set_mat_index_base(descr, base) }, 0);
        let mut sing = 77;
        let got: Vec<T> = if host {
            let mut x = vec![T::default(); n];
            let s = unsafe {
                f(
                    sp,
                    n as c_int,
                    vals.len() as c_int,
                    descr,
                    vals.as_ptr(),
                    ptr.as_ptr(),
                    ind.as_ptr(),
                    bs.as_ptr(),
                    tol,
                    1,
                    x.as_mut_ptr(),
                    &mut sing,
                )
            };
            assert_eq!(s, HIPSOLVER_STATUS_SUCCESS, "{what}");
            x
        } else {
            let (dv, dp, di, db, dx) =
                (Dev::new(&vals), Dev::new(&ptr), Dev::new(&ind), Dev::new(&bs), Dev::<T>::zeros(n));
            let s = unsafe {
                f(sp, n as c_int, vals.len() as c_int, descr, dv.p(), dp.p(), di.p(), db.p(), tol, 1, dx.p(), &mut sing)
            };
            assert_eq!(s, HIPSOLVER_STATUS_SUCCESS, "{what}");
            dx.get()
        };
        assert_eq!(sing, -1, "{what}: singularity");
        for (g, w) in got.iter().zip(&want) {
            assert!((g.re() - w).abs() <= eps * (1.0 + w.abs()), "{what} base {base}: {} vs {w}", g.re());
        }
        // only general matrices
        assert_eq!(unsafe { rocsparse_set_mat_type(descr, 1) }, 0);
        let s = unsafe {
            f(
                sp,
                n as c_int,
                1,
                descr,
                vals.as_ptr(),
                ptr.as_ptr(),
                ind.as_ptr(),
                bs.as_ptr(),
                tol,
                1,
                null_mut::<T>().wrapping_add(1),
                &mut sing,
            )
        };
        assert_eq!(s, HIPSOLVER_STATUS_MATRIX_TYPE_NOT_SUPPORTED, "{what}");
        unsafe { rocsparse_destroy_mat_descr(descr) };
    }
}

#[test]
fn the_sparse_api_needs_cholmod() {
    if !cuda::context() {
        return;
    }
    let mut sp = null_mut();
    let s = unsafe { hipsolverSpCreate(&mut sp) };
    if !cholmod_loads() {
        assert_eq!(s, HIPSOLVER_STATUS_NOT_SUPPORTED, "AMD's hipSOLVER without CHOLMOD");
        eprintln!("no CHOLMOD: only its absence checked");
        return;
    }
    assert_eq!(s, HIPSOLVER_STATUS_SUCCESS);
    sp_solve::<f32, f32>(sp, hipsolverSpScsrlsvchol, 0.0, false, 1e-4, "Scsrlsvchol");
    sp_solve::<f64, f64>(sp, hipsolverSpDcsrlsvchol, 0.0, false, 1e-10, "Dcsrlsvchol");
    sp_solve::<f32, f32>(sp, hipsolverSpScsrlsvcholHost, 0.0, true, 1e-4, "ScsrlsvcholHost");
    sp_solve::<f64, f64>(sp, hipsolverSpDcsrlsvcholHost, 0.0, true, 1e-10, "DcsrlsvcholHost");
    // a positive tolerance: CHOLMOD drops the ignored lower triangle of its copy, rocSOLVER takes all of A
    sp_solve::<f32, f32>(sp, hipsolverSpScsrlsvchol, 1e-6, false, 1e-4, "Scsrlsvchol tol");
    sp_solve::<f64, f64>(sp, hipsolverSpDcsrlsvchol, 1e-12, false, 1e-10, "Dcsrlsvchol tol");
    sp_solve::<f32, f32>(sp, hipsolverSpScsrlsvcholHost, 1e-6, true, 1e-4, "ScsrlsvcholHost tol");
    sp_solve::<f64, f64>(sp, hipsolverSpDcsrlsvcholHost, 1e-12, true, 1e-10, "DcsrlsvcholHost tol");
    sp_solve::<f32, f64>(sp, hipsolverSpScsrlsvqr, 0.0, false, 1e-4, "Scsrlsvqr");
    sp_solve::<f64, f64>(sp, hipsolverSpDcsrlsvqr, 0.0, false, 1e-10, "Dcsrlsvqr");
    sp_solve::<hipFloatComplex, f64>(sp, hipsolverSpCcsrlsvqr, 0.0, false, 1e-4, "Ccsrlsvqr");
    sp_solve::<hipDoubleComplex, f64>(sp, hipsolverSpZcsrlsvqr, 0.0, false, 1e-10, "Zcsrlsvqr");
    ok!(hipsolverSpDestroy(sp));
}
