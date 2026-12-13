//! zlocm's hipSOLVER dense API on zlocm's rocSOLVER and rocBLAS, through the exported C functions, against the CPU:
//! every function of the regular API (`hipsolverSgetrf`) and of the hipsolverDn API, for the four element types.
//! Results are checked against CPU references (LU, inverses, least squares) or by what they must satisfy (`Q R = A`,
//! `A V = V diag(W)`, `U S V^H = A`). Each test fails when there is no CUDA device.
#![allow(non_snake_case, clippy::too_many_arguments)]

use std::ffi::{c_int, c_longlong, c_schar, c_void};
use std::ptr::null_mut;
use zlocm_solver::*;
use zlocm_solver_sys::hipblasFillMode_t::*;
use zlocm_solver_sys::hipblasOperation_t::*;
use zlocm_solver_sys::hipblasSideMode_t::*;
use zlocm_solver_sys::hipsolverEigMode_t::*;
use zlocm_solver_sys::hipsolverEigRange_t::*;
use zlocm_solver_sys::hipsolverEigType_t::*;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::{
    hipDoubleComplex, hipFloatComplex, hipsolverGesvdjInfo_t, hipsolverHandle_t, hipsolverSyevjInfo_t,
};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/lapack.rs"]
mod lapack;
#[path = "common/solver_links.rs"]
mod links;
#[path = "common/require.rs"]
mod require;

use lapack::*;

/// `api! { sigs { name: (argument types); ... } impls { type [functions, in the order of sigs]; ... } }`: the
/// trait `Api` of an associated function pointer per name, implemented for each type by its functions.
macro_rules! api {
    (sigs $sigs:tt impls { $($t:ty [$($f:path),* $(,)?];)* }) => {
        api!(@trait $sigs);
        $(api!(@impl $sigs $t [$($f),*]);)*
    };
    (@trait { $($n:ident: ($($a:ty),* $(,)?);)* }) => {
        #[allow(non_upper_case_globals)]
        trait Api: El { $(const $n: unsafe extern "C" fn($($a),*) -> u32;)* }
    };
    (@impl { $($n:ident: ($($a:ty),* $(,)?);)* } $t:ty [$($f:path),*]) => {
        impl Api for $t { $(const $n: unsafe extern "C" fn($($a),*) -> u32 = $f;)* }
    };
}

use zlocm_solver_sys as sys;
include!("common/solver_api.rs");

/// Runs `f` for the four element types.
macro_rules! all_types {
    ($f:ident, $h:expr) => {
        $f::<f32>($h);
        $f::<f64>($h);
        $f::<Cf>($h);
        $f::<Z>($h);
    };
}

fn name<T>() -> &'static str {
    std::any::type_name::<T>().rsplit("::").next().unwrap()
}

type Z = hipDoubleComplex;
type Cf = hipFloatComplex;

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, HIPSOLVER_STATUS_SUCCESS, "{}", stringify!($e))
    };
}

/// A hipSOLVER handle with the device's primary context current (the test fails without a device or without the
/// rocBLAS a handle is).
fn setup() -> Option<hipsolverHandle_t> {
    if !cuda::context() {
        return None;
    }
    let mut h = null_mut();
    match unsafe { hipsolverCreate(&mut h) } {
        HIPSOLVER_STATUS_SUCCESS => Some(h),
        s => require::missing(&format!("a hipSOLVER handle (status {s})"), require::TOOLKIT),
    }
}

fn done(h: hipsolverHandle_t) {
    ok!(hipsolverDestroy(h));
}

/// The infos of a device array, all expected 0.
#[track_caller]
fn assert_infos(info: Dev<c_int>, what: &str) {
    let v = info.get();
    assert!(v.iter().all(|&i| i == 0), "{what}: info {v:?}");
}

fn reals<T: El>(v: Dev<T::Re>) -> Vec<f64> {
    v.get().iter().map(|&x| T::re_to(x)).collect()
}

fn get<T: El>(d: Dev<T>, m: usize, n: usize, ld: usize) -> Mat {
    Mat::from(&d.get(), m, n, ld)
}

/// The hermitian matrix's `uplo` triangle on the device, the other triangle junk.
fn half<T: El>(a: &Mat, upper: bool, ld: usize) -> Dev<T> {
    let mut j = a.clone();
    for c_ in 0..a.n {
        for r in 0..a.n {
            if (upper && r > c_) || (!upper && r < c_) {
                j[(r, c_)] = c(77.0, -5.0);
            }
        }
    }
    Dev::new(&j.to::<T>(ld))
}

const UPLOS: [(u32, bool); 2] = [(HIPBLAS_FILL_MODE_UPPER, true), (HIPBLAS_FILL_MODE_LOWER, false)];

/// Device memory of `n` elements of `T` for a workspace, at least one.
fn work<T: El>(n: c_int) -> Dev<T> {
    Dev::zeros(n.max(1) as usize)
}

/// `op(A)` for hipSOLVER's operation `t`.
fn op(a: &Mat, t: u32) -> Mat {
    match t {
        HIPBLAS_OP_N => a.clone(),
        HIPBLAS_OP_T => a.t(),
        _ => a.h(),
    }
}

#[test]
fn handles_streams_and_parameter_objects() {
    let Some(h) = setup() else { return };
    let d = zlocm_cuda::driver().unwrap();
    let mut stream = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut stream, 0) }, 0);
    let mut got = null_mut();
    ok!(hipsolverGetStream(h, &mut got));
    assert!(got.is_null(), "the default stream");
    ok!(hipsolverSetStream(h, stream.cast()));
    ok!(hipsolverGetStream(h, &mut got));
    assert_eq!(got as usize, stream as usize);
    ok!(hipsolverDnSetStream(h, null_mut()));
    ok!(hipsolverDnGetStream(h, &mut got));
    assert!(got.is_null());
    assert_eq!(unsafe { hipsolverGetStream(null_mut(), &mut got) }, HIPSOLVER_STATUS_NOT_INITIALIZED);
    assert_eq!(unsafe { hipsolverCreate(null_mut()) }, HIPSOLVER_STATUS_HANDLE_IS_NULLPTR);

    use zlocm_solver_sys::hipsolverDeterministicMode_t::*;
    let mut mode = 0;
    ok!(hipsolverSetDeterministicMode(h, HIPSOLVER_ALLOW_NON_DETERMINISTIC_RESULTS));
    ok!(hipsolverGetDeterministicMode(h, &mut mode));
    assert_eq!(mode, HIPSOLVER_ALLOW_NON_DETERMINISTIC_RESULTS);
    ok!(hipsolverDnSetDeterministicMode(h, HIPSOLVER_DETERMINISTIC_RESULTS));
    ok!(hipsolverDnGetDeterministicMode(h, &mut mode));
    assert_eq!(mode, HIPSOLVER_DETERMINISTIC_RESULTS);
    assert_eq!(unsafe { hipsolverSetDeterministicMode(h, 7) }, HIPSOLVER_STATUS_INVALID_ENUM);

    // A Dn handle is a regular one.
    let mut dn = null_mut();
    ok!(hipsolverDnCreate(&mut dn));
    ok!(hipsolverDnSetStream(dn, stream.cast()));
    ok!(hipsolverDnDestroy(dn));

    // The parameter objects: setters and getters (the getters after a run in `gesvdj_and_syevj_report_sweeps`).
    let (mut g, mut s, mut g2, mut s2) = (null_mut(), null_mut(), null_mut(), null_mut());
    ok!(hipsolverCreateGesvdjInfo(&mut g));
    ok!(hipsolverDnCreateGesvdjInfo(&mut g2));
    ok!(hipsolverCreateSyevjInfo(&mut s));
    ok!(hipsolverDnCreateSyevjInfo(&mut s2));
    ok!(hipsolverXgesvdjSetTolerance(g, 1e-6));
    ok!(hipsolverXgesvdjSetMaxSweeps(g, 50));
    ok!(hipsolverXgesvdjSetSortEig(g, 1));
    ok!(hipsolverDnXgesvdjSetTolerance(g2, 1e-6));
    ok!(hipsolverDnXgesvdjSetMaxSweeps(g2, 50));
    ok!(hipsolverDnXgesvdjSetSortEig(g2, 0));
    ok!(hipsolverXsyevjSetTolerance(s, 1e-6));
    ok!(hipsolverXsyevjSetMaxSweeps(s, 50));
    ok!(hipsolverXsyevjSetSortEig(s, 1));
    ok!(hipsolverDnXsyevjSetTolerance(s2, 1e-6));
    ok!(hipsolverDnXsyevjSetMaxSweeps(s2, 50));
    ok!(hipsolverDnXsyevjSetSortEig(s2, 0));
    assert_eq!(unsafe { hipsolverCreateGesvdjInfo(null_mut()) }, HIPSOLVER_STATUS_INVALID_VALUE);
    ok!(hipsolverDestroyGesvdjInfo(g));
    ok!(hipsolverDnDestroyGesvdjInfo(g2));
    ok!(hipsolverDestroySyevjInfo(s));
    ok!(hipsolverDnDestroySyevjInfo(s2));
    ok!(hipsolverSetStream(h, null_mut()));
    assert_eq!(unsafe { (d.cuStreamDestroy_v2)(stream) }, 0);
    done(h);
}

#[test]
fn bad_enums_are_refused() {
    let Some(h) = setup() else { return };
    let mut lwork = 0;
    let s = unsafe { hipsolverSpotrf_bufferSize(h, 99, 4, null_mut(), 4, &mut lwork) };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_ENUM);
    let s =
        unsafe { hipsolverDsyevd_bufferSize(h, 7, HIPBLAS_FILL_MODE_LOWER, 4, null_mut(), 4, null_mut(), &mut lwork) };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_ENUM);
    let s = unsafe { hipsolverSgetrf_bufferSize(null_mut(), 4, 4, null_mut(), 4, &mut lwork) };
    assert_eq!(s, HIPSOLVER_STATUS_NOT_INITIALIZED);
    let s = unsafe { hipsolverSgetrf_bufferSize(h, 4, 4, null_mut(), 4, null_mut()) };
    assert_eq!(s, HIPSOLVER_STATUS_INVALID_VALUE);
    done(h);
}

/// getrf / getrs, regular and Dn: the factors and pivots of the CPU's partial pivoting (with the size function's
/// workspace and with none), getrf without pivots (rocSOLVER's getrf_npvt), then solves with the three operations.
fn lu<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    for (m, n, ld) in [(7usize, 5usize, 9usize), (5, 7, 5), (6, 6, 6)] {
        let a = Mat::random::<T>(m, n, (m * 10 + n) as u32);
        let (want, want_piv) = lu_cpu(&a);
        for flavor in 0..3 {
            let da = Dev::<T>::new(&a.to(ld));
            let (piv, info) = (Dev::<c_int>::zeros(m.min(n)), Dev::<c_int>::zeros(1));
            let (mi, ni, ldi) = (m as c_int, n as c_int, ld as c_int);
            let mut lwork = 0;
            match flavor {
                0 => {
                    ok!(T::getrf_bufferSize(h, mi, ni, da.p(), ldi, &mut lwork));
                    let w = work::<T>(lwork);
                    ok!(T::getrf(h, mi, ni, da.p(), ldi, w.p(), lwork, piv.p(), info.p()));
                }
                1 => {
                    ok!(T::Dn_getrf_bufferSize(h, mi, ni, da.p(), ldi, &mut lwork));
                    let w = work::<T>(lwork);
                    ok!(T::Dn_getrf(h, mi, ni, da.p(), ldi, w.p(), piv.p(), info.p()));
                }
                _ => ok!(T::getrf(h, mi, ni, da.p(), ldi, null_mut(), 0, piv.p(), info.p())),
            }
            assert_infos(info, "getrf");
            assert_eq!(piv.get(), want_piv, "{t} getrf pivots {m}x{n} flavor {flavor}");
            assert_close(&get(da, m, n, ld), &want, T::TOL, &format!("{t} getrf {m}x{n}"));
        }
    }
    let n = 6;
    let a = Mat::random::<T>(n, n, 3).add(&Mat::eye(n).scale(8.0));
    let da = Dev::<T>::new(&a.to(n));
    let info = Dev::<c_int>::zeros(1);
    ok!(T::getrf(h, n as _, n as _, da.p(), n as _, null_mut(), 0, null_mut(), info.p()));
    assert_infos(info, "getrf_npvt");
    let lu = get(da, n, n, n);
    let mut l = lu.triangle(false);
    for i in 0..n {
        l[(i, i)] = c(1.0, 0.0);
    }
    assert_close(&l.mul(&lu.triangle(true)), &a, T::TOL, &format!("{t} getrf without pivots"));
    // A singular matrix: info is the first zero pivot.
    let mut s = Mat::random::<T>(4, 4, 8);
    for i in 0..4 {
        s[(i, 2)] = C::default();
    }
    let ds = Dev::<T>::new(&s.to(4));
    let (piv, info) = (Dev::<c_int>::zeros(4), Dev::<c_int>::zeros(1));
    ok!(T::getrf(h, 4, 4, ds.p(), 4, null_mut(), 0, piv.p(), info.p()));
    assert_eq!(info.get(), [3], "{t} getrf of a singular matrix");

    let a = Mat::random::<T>(n, n, 4);
    let da = Dev::<T>::new(&a.to(n));
    let (piv, info) = (Dev::<c_int>::zeros(n), Dev::<c_int>::zeros(1));
    ok!(T::getrf(h, n as _, n as _, da.p(), n as _, null_mut(), 0, piv.p(), info.p()));
    for (k, op_) in [HIPBLAS_OP_N, HIPBLAS_OP_T, HIPBLAS_OP_C].into_iter().enumerate() {
        let (nrhs, ldb) = (3usize, 8usize);
        let b = Mat::random::<T>(n, nrhs, 10 + k as u32);
        let db = Dev::<T>::new(&b.to(ldb));
        let info = Dev::<c_int>::zeros(1);
        let (ni, ri, li) = (n as c_int, nrhs as c_int, ldb as c_int);
        if k == 2 {
            ok!(T::Dn_getrs(h, op_, ni, ri, da.p(), ni, piv.p(), db.p(), li, info.p()));
        } else {
            let mut lwork = 0;
            ok!(T::getrs_bufferSize(h, op_, ni, ri, da.p(), ni, piv.p(), db.p(), li, &mut lwork));
            let w = work::<T>(lwork);
            ok!(T::getrs(h, op_, ni, ri, da.p(), ni, piv.p(), db.p(), li, w.p(), lwork, info.p()));
        }
        assert_infos(info, "getrs");
        let x = get(db, n, nrhs, ldb);
        assert_close(&op(&a, op_).mul(&x), &b, T::TOL * 10.0, &format!("{t} getrs op {op_}"));
    }
}

#[test]
fn getrf_getrs() {
    let Some(h) = setup() else { return };
    all_types!(lu, h);
    done(h);
}

/// potrf, potrs, potri and their batched forms, regular and Dn, for both triangles.
fn cholesky<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    let (n, ld, nrhs, ldb) = (6usize, 8usize, 3usize, 7usize);
    let (ni, li, ri, lbi) = (n as c_int, ld as c_int, nrhs as c_int, ldb as c_int);
    for (k, (uplo, upper)) in UPLOS.into_iter().enumerate() {
        let a = Mat::hpd::<T>(n, 20 + k as u32);
        let l = cholesky_cpu(&a);
        let want = if upper { l.h() } else { l.clone() };
        for dn in [false, true] {
            let what = format!("{t} potrf upper {upper} dn {dn}");
            let da = half::<T>(&a, upper, ld);
            let info = Dev::<c_int>::zeros(1);
            let mut lwork = 0;
            if dn {
                ok!(T::Dn_potrf_bufferSize(h, uplo, ni, da.p(), li, &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::Dn_potrf(h, uplo, ni, da.p(), li, w.p(), lwork, info.p()));
            } else {
                ok!(T::potrf_bufferSize(h, uplo, ni, da.p(), li, &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::potrf(h, uplo, ni, da.p(), li, w.p(), lwork, info.p()));
            }
            assert_infos(info, &what);
            let f = get(da, n, n, ld);
            assert_close(&f.triangle(upper), &want, T::TOL, &what);
            // potrs on the factor.
            let b = Mat::random::<T>(n, nrhs, 30);
            let (df, db, info) = (Dev::<T>::new(&f.to(ld)), Dev::<T>::new(&b.to(ldb)), Dev::<c_int>::zeros(1));
            if dn {
                ok!(T::Dn_potrs(h, uplo, ni, ri, df.p(), li, db.p(), lbi, info.p()));
            } else {
                ok!(T::potrs_bufferSize(h, uplo, ni, ri, df.p(), li, db.p(), lbi, &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::potrs(h, uplo, ni, ri, df.p(), li, db.p(), lbi, w.p(), lwork, info.p()));
            }
            assert_infos(info, "potrs");
            assert_close(&a.mul(&get(db, n, nrhs, ldb)), &b, T::TOL * 10.0, &format!("{what}: potrs"));
            // potri: the inverse's triangle.
            let info = Dev::<c_int>::zeros(1);
            if dn {
                ok!(T::Dn_potri_bufferSize(h, uplo, ni, df.p(), li, &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::Dn_potri(h, uplo, ni, df.p(), li, w.p(), lwork, info.p()));
            } else {
                ok!(T::potri_bufferSize(h, uplo, ni, df.p(), li, &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::potri(h, uplo, ni, df.p(), li, w.p(), lwork, info.p()));
            }
            assert_infos(info, "potri");
            let inv = get(df, n, n, ld).triangle(upper).hermitian_from(upper);
            assert_close(&inv, &a.inverse(), T::TOL * 10.0, &format!("{what}: potri"));
        }
        // Not positive definite: info is the order of the failing minor.
        let mut bad = a.clone();
        bad[(3, 3)] = c(-100.0, 0.0);
        let (db, info) = (Dev::<T>::new(&bad.to(n)), Dev::<c_int>::zeros(1));
        ok!(T::potrf(h, uplo, ni, db.p(), ni, null_mut(), 0, info.p()));
        assert_eq!(info.get(), [4], "{t} potrf of an indefinite matrix");

        // Batched: three matrices through arrays of device pointers, right-hand sides 1 and 3.
        let batch = 3;
        for dn in [false, true] {
            let mats: Vec<Mat> = (0..batch).map(|b| Mat::hpd::<T>(n, 40 + b as u32 + 7 * k as u32)).collect();
            let devs: Vec<Dev<T>> = mats.iter().map(|m| half::<T>(m, upper, ld)).collect();
            let ptrs = Dev::<u64>::new(&devs.iter().map(|d| d.ptr).collect::<Vec<_>>());
            let info = Dev::<c_int>::zeros(batch);
            let bi = batch as c_int;
            let mut lwork = 0;
            if dn {
                ok!(T::Dn_potrfBatched(h, uplo, ni, ptrs.p().cast(), li, info.p(), bi));
            } else {
                ok!(T::potrfBatched_bufferSize(h, uplo, ni, ptrs.p().cast(), li, &mut lwork, bi));
                let w = work::<T>(lwork);
                ok!(T::potrfBatched(h, uplo, ni, ptrs.p().cast(), li, w.p(), lwork, info.p(), bi));
            }
            assert_infos(info, "potrfBatched");
            for nr in [1usize, nrhs] {
                let bs: Vec<Mat> = (0..batch).map(|b| Mat::random::<T>(n, nr, 50 + b as u32)).collect();
                let dbs: Vec<Dev<T>> = bs.iter().map(|b| Dev::new(&b.to::<T>(ldb))).collect();
                let bptrs = Dev::<u64>::new(&dbs.iter().map(|d| d.ptr).collect::<Vec<_>>());
                let info = Dev::<c_int>::new(&vec![9; batch]);
                let nri = nr as c_int;
                if dn {
                    ok!(T::Dn_potrsBatched(h, uplo, ni, nri, ptrs.p().cast(), li, bptrs.p().cast(), lbi, info.p(), bi));
                } else {
                    let (a_, b_) = (ptrs.p().cast(), bptrs.p().cast());
                    ok!(T::potrsBatched_bufferSize(h, uplo, ni, nri, a_, li, b_, lbi, &mut lwork, bi));
                    let w = work::<T>(lwork);
                    ok!(T::potrsBatched(h, uplo, ni, nri, a_, li, b_, lbi, w.p(), lwork, info.p(), bi));
                }
                assert_infos(info, "potrsBatched");
                for (i, (m, db)) in mats.iter().zip(dbs).enumerate() {
                    let x = get(db, n, nr, ldb);
                    let what = format!("{t} potrsBatched upper {upper} dn {dn} nrhs {nr} [{i}]");
                    assert_close(&m.mul(&x), &bs[i], T::TOL * 10.0, &what);
                }
            }
            for (m, d) in mats.iter().zip(devs) {
                let l = cholesky_cpu(m);
                let want = if upper { l.h() } else { l };
                assert_close(&get(d, n, n, ld).triangle(upper), &want, T::TOL, &format!("{t} potrfBatched"));
            }
        }
    }
}

#[test]
fn potrf_potrs_potri() {
    let Some(h) = setup() else { return };
    all_types!(cholesky, h);
    done(h);
}

/// The transposing operation of `T`'s ormqr / ormtr: transpose for real types, conjugate transpose for complex.
fn trans<T: El>() -> u32 {
    if T::COMPLEX { HIPBLAS_OP_C } else { HIPBLAS_OP_T }
}

/// geqrf, orgqr and ormqr, regular and Dn, of tall and wide matrices.
fn qr<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    for (m, n) in [(8usize, 5usize), (4, 7)] {
        let k = m.min(n);
        let ld = m + 1;
        let a = Mat::random::<T>(m, n, (m + n) as u32);
        let (mi, ni, ki, li) = (m as c_int, n as c_int, k as c_int, ld as c_int);
        for dn in [false, true] {
            let what = format!("{t} geqrf {m}x{n} dn {dn}");
            let (da, tau, info) = (Dev::<T>::new(&a.to(ld)), Dev::<T>::zeros(k), Dev::<c_int>::zeros(1));
            let mut lwork = 0;
            if dn {
                ok!(T::Dn_geqrf_bufferSize(h, mi, ni, da.p(), li, &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::Dn_geqrf(h, mi, ni, da.p(), li, tau.p(), w.p(), lwork, info.p()));
            } else {
                ok!(T::geqrf_bufferSize(h, mi, ni, da.p(), li, &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::geqrf(h, mi, ni, da.p(), li, tau.p(), w.p(), lwork, info.p()));
            }
            assert_infos(info, &what);
            let f = get(da, m, n, ld);
            let taus: Vec<C> = tau.get().iter().map(|x| x.to()).collect();
            let r = f.triangle(true).block(0, k, 0, n);
            let q_full = householder_q(&f, &taus, m, 0);
            assert_orthonormal(&q_full, T::TOL, &what);
            assert_close(&q_full.block(0, m, 0, k).mul(&r), &a, T::TOL * 10.0, &what);
            // orgqr: the first k columns of Q.
            let dq = Dev::<T>::new(&f.block(0, m, 0, k).to(ld));
            let dtau = Dev::<T>::new(&taus.iter().map(|&x| T::of(x)).collect::<Vec<_>>());
            let info = Dev::<c_int>::zeros(1);
            if dn {
                ok!(T::Dn_orgqr_bufferSize(h, mi, ki, ki, dq.p(), li, dtau.p(), &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::Dn_orgqr(h, mi, ki, ki, dq.p(), li, dtau.p(), w.p(), lwork, info.p()));
            } else {
                ok!(T::orgqr_bufferSize(h, mi, ki, ki, dq.p(), li, dtau.p(), &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::orgqr(h, mi, ki, ki, dq.p(), li, dtau.p(), w.p(), lwork, info.p()));
            }
            assert_infos(info, "orgqr");
            assert_close(&get(dq, m, k, ld), &q_full.block(0, m, 0, k), T::TOL, &format!("{what}: orgqr"));
            // ormqr: Q^op C and C Q^op.
            let dref = Dev::<T>::new(&f.to(ld));
            for side in [HIPBLAS_SIDE_LEFT, HIPBLAS_SIDE_RIGHT] {
                for op_ in [HIPBLAS_OP_N, trans::<T>()] {
                    let (cm, cn) = if side == HIPBLAS_SIDE_LEFT { (m, 3) } else { (3, m) };
                    let ldc = cm + 2;
                    let cmat = Mat::random::<T>(cm, cn, 60);
                    let (dc, info) = (Dev::<T>::new(&cmat.to(ldc)), Dev::<c_int>::zeros(1));
                    let (cmi, cni, lci) = (cm as c_int, cn as c_int, ldc as c_int);
                    if dn {
                        ok!(T::Dn_ormqr_bufferSize(
                            h,
                            side,
                            op_,
                            cmi,
                            cni,
                            ki,
                            dref.p(),
                            li,
                            dtau.p(),
                            dc.p(),
                            lci,
                            &mut lwork
                        ));
                        let w = work::<T>(lwork);
                        ok!(T::Dn_ormqr(
                            h,
                            side,
                            op_,
                            cmi,
                            cni,
                            ki,
                            dref.p(),
                            li,
                            dtau.p(),
                            dc.p(),
                            lci,
                            w.p(),
                            lwork,
                            info.p()
                        ));
                    } else {
                        ok!(T::ormqr_bufferSize(
                            h,
                            side,
                            op_,
                            cmi,
                            cni,
                            ki,
                            dref.p(),
                            li,
                            dtau.p(),
                            dc.p(),
                            lci,
                            &mut lwork
                        ));
                        let w = work::<T>(lwork);
                        ok!(T::ormqr(
                            h,
                            side,
                            op_,
                            cmi,
                            cni,
                            ki,
                            dref.p(),
                            li,
                            dtau.p(),
                            dc.p(),
                            lci,
                            w.p(),
                            lwork,
                            info.p()
                        ));
                    }
                    assert_infos(info, "ormqr");
                    let qo = op(&q_full, op_);
                    let want = if side == HIPBLAS_SIDE_LEFT { qo.mul(&cmat) } else { cmat.mul(&qo) };
                    let what = format!("{what}: ormqr side {side} op {op_}");
                    assert_close(&get(dc, cm, cn, ldc), &want, T::TOL * 10.0, &what);
                }
            }
        }
    }
}

#[test]
fn geqrf_orgqr_ormqr() {
    let Some(h) = setup() else { return };
    all_types!(qr, h);
    done(h);
}

/// gebrd and orgbr, regular and Dn, of tall and wide matrices: `A = Q B P^H` with `Q` and `P` built on the CPU from
/// the reflectors as LAPACK stores them (P's conjugated), and with `Q` and `P^H` from orgbr.
fn bidiagonal<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    for (m, n) in [(7usize, 5usize), (4, 6), (5, 5)] {
        let k = m.min(n);
        let ld = m + 1;
        let a = Mat::random::<T>(m, n, (3 * m + n) as u32);
        let (mi, ni, li) = (m as c_int, n as c_int, ld as c_int);
        for dn in [false, true] {
            let what = format!("{t} gebrd {m}x{n} dn {dn}");
            let da = Dev::<T>::new(&a.to(ld));
            let (d, e) = (Dev::<T::Re>::zeros(k), Dev::<T::Re>::zeros(k));
            let (mut tauq, mut taup, info) = (Dev::<T>::zeros(k), Dev::<T>::zeros(k), Dev::<c_int>::zeros(1));
            let mut lwork = 0;
            if dn {
                ok!(T::Dn_gebrd_bufferSize(h, mi, ni, &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::Dn_gebrd(h, mi, ni, da.p(), li, d.p(), e.p(), tauq.p(), taup.p(), w.p(), lwork, info.p()));
            } else {
                ok!(T::gebrd_bufferSize(h, mi, ni, &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::gebrd(h, mi, ni, da.p(), li, d.p(), e.p(), tauq.p(), taup.p(), w.p(), lwork, info.p()));
            }
            assert_infos(info, &what);
            let (d, e) = (reals::<T>(d), reals::<T>(e));
            let f = da.get();
            // B: upper bidiagonal (k x k) for m >= n, lower for m < n.
            let mut b = Mat::zeros(k, k);
            for i in 0..k {
                b[(i, i)] = c(d[i], 0.0);
                if i + 1 < k {
                    if m >= n {
                        b[(i, i + 1)] = c(e[i], 0.0);
                    } else {
                        b[(i + 1, i)] = c(e[i], 0.0);
                    }
                }
            }
            // The reflectors as LAPACK stores them (zgebd2): Q's v in the columns, P's u conjugated in the rows,
            // starting below (Q, wide) or right of (P, tall) the diagonal's neighbour.
            {
                let fm = Mat::from(&f, m, n, ld);
                let taus = |t: Vec<T>| t.iter().map(|&x| x.to()).collect::<Vec<C>>();
                let (tq, tp) = (tauq.get(), taup.get());
                (tauq, taup) = (Dev::new(&tq), Dev::new(&tp));
                let (tq, tp) = (taus(tq), taus(tp));
                let (oq, op) = if m >= n { (0, 1) } else { (1, 0) };
                let q = householder_q(&fm, &tq[..k.min(m - oq.min(m))], m, oq).block(0, m, 0, k);
                let p = householder_q(&fm.h(), &tp[..k.min(n - op.min(n))], n, op).block(0, n, 0, k);
                assert_close(&q.mul(&b).mul(&p.h()), &a, T::TOL * 10.0, &format!("{what}: LAPACK's reflectors"));
            }
            // Q: m x k from the tauq vectors; P^H: k x n from the taup ones.
            let (dq, dp) = (Dev::<T>::new(&f), Dev::<T>::new(&f));
            let (ki, info) = (k as c_int, Dev::<c_int>::zeros(1));
            for (side, dv, tau, rows, cols) in
                [(HIPBLAS_SIDE_LEFT, &dq, &tauq, mi, ki), (HIPBLAS_SIDE_RIGHT, &dp, &taup, ki, ni)]
            {
                let kk = if side == HIPBLAS_SIDE_LEFT { ni } else { mi };
                if dn {
                    ok!(T::Dn_orgbr_bufferSize(h, side, rows, cols, kk, dv.p(), li, tau.p(), &mut lwork));
                    let w = work::<T>(lwork);
                    ok!(T::Dn_orgbr(h, side, rows, cols, kk, dv.p(), li, tau.p(), w.p(), lwork, info.p()));
                } else {
                    ok!(T::orgbr_bufferSize(h, side, rows, cols, kk, dv.p(), li, tau.p(), &mut lwork));
                    let w = work::<T>(lwork);
                    ok!(T::orgbr(h, side, rows, cols, kk, dv.p(), li, tau.p(), w.p(), lwork, info.p()));
                }
            }
            assert_infos(info, "orgbr");
            let q = get(dq, m, k, ld);
            let ph = get(dp, k, n, ld);
            assert_orthonormal(&q, T::TOL, &format!("{what}: Q"));
            assert_orthonormal(&ph.h(), T::TOL, &format!("{what}: P^H"));
            assert_close(&q.mul(&b).mul(&ph), &a, T::TOL * 10.0, &format!("{what}: Q B P^H"));
        }
    }
}

#[test]
fn gebrd_orgbr() {
    let Some(h) = setup() else { return };
    all_types!(bidiagonal, h);
    done(h);
}

/// sytrd, orgtr and ormtr, regular and Dn, for both triangles: `A = Q T Q^H`.
fn tridiagonal<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    let (n, ld) = (6usize, 7usize);
    let (ni, li) = (n as c_int, ld as c_int);
    for (k, (uplo, upper)) in UPLOS.into_iter().enumerate() {
        let a = Mat::herm::<T>(n, 70 + k as u32);
        for dn in [false, true] {
            let what = format!("{t} sytrd upper {upper} dn {dn}");
            let da = half::<T>(&a, upper, ld);
            let (d, e, tau, info) =
                (Dev::<T::Re>::zeros(n), Dev::<T::Re>::zeros(n - 1), Dev::<T>::zeros(n - 1), Dev::<c_int>::zeros(1));
            let mut lwork = 0;
            if dn {
                ok!(T::Dn_sytrd_bufferSize(h, uplo, ni, da.p(), li, d.p(), e.p(), tau.p(), &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::Dn_sytrd(h, uplo, ni, da.p(), li, d.p(), e.p(), tau.p(), w.p(), lwork, info.p()));
            } else {
                ok!(T::sytrd_bufferSize(h, uplo, ni, da.p(), li, d.p(), e.p(), tau.p(), &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::sytrd(h, uplo, ni, da.p(), li, d.p(), e.p(), tau.p(), w.p(), lwork, info.p()));
            }
            assert_infos(info, &what);
            let (d, e) = (reals::<T>(d), reals::<T>(e));
            let mut tri = Mat::zeros(n, n);
            for i in 0..n {
                tri[(i, i)] = c(d[i], 0.0);
                if i + 1 < n {
                    tri[(i, i + 1)] = c(e[i], 0.0);
                    tri[(i + 1, i)] = c(e[i], 0.0);
                }
            }
            let f = da.get();
            let dq = Dev::<T>::new(&f);
            let info = Dev::<c_int>::zeros(1);
            if dn {
                ok!(T::Dn_orgtr_bufferSize(h, uplo, ni, dq.p(), li, tau.p(), &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::Dn_orgtr(h, uplo, ni, dq.p(), li, tau.p(), w.p(), lwork, info.p()));
            } else {
                ok!(T::orgtr_bufferSize(h, uplo, ni, dq.p(), li, tau.p(), &mut lwork));
                let w = work::<T>(lwork);
                ok!(T::orgtr(h, uplo, ni, dq.p(), li, tau.p(), w.p(), lwork, info.p()));
            }
            assert_infos(info, "orgtr");
            let q = get(dq, n, n, ld);
            assert_orthonormal(&q, T::TOL, &format!("{what}: Q"));
            assert_close(&q.mul(&tri).mul(&q.h()), &a, T::TOL * 10.0, &format!("{what}: Q T Q^H"));
            // ormtr against that Q.
            let dref = Dev::<T>::new(&f);
            for side in [HIPBLAS_SIDE_LEFT, HIPBLAS_SIDE_RIGHT] {
                for op_ in [HIPBLAS_OP_N, trans::<T>()] {
                    let (cm, cn) = if side == HIPBLAS_SIDE_LEFT { (n, 2) } else { (3, n) };
                    let ldc = cm + 1;
                    let cmat = Mat::random::<T>(cm, cn, 80);
                    let (dc, info) = (Dev::<T>::new(&cmat.to(ldc)), Dev::<c_int>::zeros(1));
                    let (cmi, cni, lci) = (cm as c_int, cn as c_int, ldc as c_int);
                    if dn {
                        ok!(T::Dn_ormtr_bufferSize(
                            h,
                            side,
                            uplo,
                            op_,
                            cmi,
                            cni,
                            dref.p(),
                            li,
                            tau.p(),
                            dc.p(),
                            lci,
                            &mut lwork
                        ));
                        let w = work::<T>(lwork);
                        ok!(T::Dn_ormtr(
                            h,
                            side,
                            uplo,
                            op_,
                            cmi,
                            cni,
                            dref.p(),
                            li,
                            tau.p(),
                            dc.p(),
                            lci,
                            w.p(),
                            lwork,
                            info.p()
                        ));
                    } else {
                        ok!(T::ormtr_bufferSize(
                            h,
                            side,
                            uplo,
                            op_,
                            cmi,
                            cni,
                            dref.p(),
                            li,
                            tau.p(),
                            dc.p(),
                            lci,
                            &mut lwork
                        ));
                        let w = work::<T>(lwork);
                        ok!(T::ormtr(
                            h,
                            side,
                            uplo,
                            op_,
                            cmi,
                            cni,
                            dref.p(),
                            li,
                            tau.p(),
                            dc.p(),
                            lci,
                            w.p(),
                            lwork,
                            info.p()
                        ));
                    }
                    assert_infos(info, "ormtr");
                    let qo = op(&q, op_);
                    let want = if side == HIPBLAS_SIDE_LEFT { qo.mul(&cmat) } else { cmat.mul(&qo) };
                    assert_close(&get(dc, cm, cn, ldc), &want, T::TOL * 10.0, &format!("{what}: ormtr {side} {op_}"));
                }
            }
        }
    }
}

#[test]
fn sytrd_orgtr_ormtr() {
    let Some(h) = setup() else { return };
    all_types!(tridiagonal, h);
    done(h);
}

/// Asserts `U[:, :k] diag(s) VT[:k, :] = A`.
#[track_caller]
fn assert_svd(a: &Mat, u: &Mat, s: &[f64], vt: &Mat, tol: f64, what: &str) {
    let k = s.len();
    let sd = diag(&s.iter().map(|&x| c(x, 0.0)).collect::<Vec<_>>());
    assert_orthonormal(u, tol, &format!("{what}: U"));
    assert_orthonormal(&vt.h(), tol, &format!("{what}: V^H"));
    assert_close(&u.block(0, a.m, 0, k).mul(&sd).mul(&vt.block(0, k, 0, a.n)), a, tol * 10.0, what);
}

/// gesvd, regular and Dn, of tall and wide matrices with each job: all, the first min(m, n) vectors, none, and
/// over A.
fn svd<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    for (m, n) in [(7usize, 4usize), (4, 6), (5, 5)] {
        let k = m.min(n);
        let a = Mat::random::<T>(m, n, (5 * m + n) as u32);
        let want = singular_values(&a);
        let (mi, ni) = (m as c_int, n as c_int);
        let ld = m + 1;
        for (ju, jv) in [(b'A', b'A'), (b'S', b'S'), (b'N', b'N'), (b'O', b'S'), (b'S', b'O'), (b'N', b'A')] {
            for dn in [false, true] {
                let what = format!("{t} gesvd {m}x{n} {}{} dn {dn}", ju as char, jv as char);
                let da = Dev::<T>::new(&a.to(ld));
                let (ucols, vrows) = (if ju == b'A' { m } else { k }, if jv == b'A' { n } else { k });
                let (ldu, ldv) = (m + 2, vrows + 1);
                let (du, dv) = (Dev::<T>::zeros(ldu * m), Dev::<T>::zeros(ldv * n));
                let (s, rwork, info) = (Dev::<T::Re>::zeros(k), Dev::<T::Re>::zeros(k), Dev::<c_int>::zeros(1));
                let (jui, jvi) = (ju as c_schar, jv as c_schar);
                let mut lwork = 0;
                let args = (da.p(), ld as c_int, s.p(), du.p(), ldu as c_int, dv.p(), ldv as c_int);
                if dn {
                    ok!(T::Dn_gesvd_bufferSize(h, mi, ni, &mut lwork));
                    let w = work::<T>(lwork);
                    ok!(T::Dn_gesvd(
                        h,
                        jui,
                        jvi,
                        mi,
                        ni,
                        args.0,
                        args.1,
                        args.2,
                        args.3,
                        args.4,
                        args.5,
                        args.6,
                        w.p(),
                        lwork,
                        rwork.p(),
                        info.p()
                    ));
                } else {
                    ok!(T::gesvd_bufferSize(h, jui, jvi, mi, ni, &mut lwork));
                    let w = work::<T>(lwork);
                    ok!(T::gesvd(
                        h,
                        jui,
                        jvi,
                        mi,
                        ni,
                        args.0,
                        args.1,
                        args.2,
                        args.3,
                        args.4,
                        args.5,
                        args.6,
                        w.p(),
                        lwork,
                        rwork.p(),
                        info.p()
                    ));
                }
                assert_infos(info, &what);
                let s = reals::<T>(s);
                assert_values(&s, &want, T::TOL, &what);
                let fa = get(da, m, n, ld);
                let u = if ju == b'O' { fa.block(0, m, 0, k) } else { get(du, m, ucols, ldu) };
                let vt = if jv == b'O' { fa.block(0, k, 0, n) } else { get(dv, vrows, n, ldv) };
                if ju != b'N' && jv != b'N' {
                    assert_svd(&a, &u, &s, &vt, T::TOL, &what);
                } else if ju != b'N' {
                    assert_orthonormal(&u, T::TOL, &what);
                } else if jv != b'N' {
                    assert_orthonormal(&vt.h(), T::TOL, &what);
                }
            }
        }
    }
}

#[test]
fn gesvd() {
    let Some(h) = setup() else { return };
    all_types!(svd, h);
    done(h);
}

/// gesvdj (economy and full) and gesvdjBatched (small matrices, and larger than 32), regular
/// and Dn, with the parameter object's sweeps and residual.
fn svdj<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    let mut info_obj: hipsolverGesvdjInfo_t = null_mut();
    ok!(hipsolverCreateGesvdjInfo(&mut info_obj));
    ok!(hipsolverXgesvdjSetTolerance(info_obj, if T::TOL > 1e-6 { 1e-7 } else { 1e-14 }));
    ok!(hipsolverXgesvdjSetMaxSweeps(info_obj, 100));
    for (m, n) in [(7usize, 4usize), (4, 6)] {
        let k = m.min(n);
        let a = Mat::random::<T>(m, n, (7 * m + n) as u32);
        let want = singular_values(&a);
        let (mi, ni, ld) = (m as c_int, n as c_int, m + 1);
        for (econ, jobz) in
            [(0, HIPSOLVER_EIG_MODE_VECTOR), (1, HIPSOLVER_EIG_MODE_VECTOR), (0, HIPSOLVER_EIG_MODE_NOVECTOR)]
        {
            for dn in [false, true] {
                let what = format!("{t} gesvdj {m}x{n} econ {econ} jobz {jobz} dn {dn}");
                let (uc, vc) = if econ == 1 { (k, k) } else { (m, n) };
                let (ldu, ldv) = (m + 1, n + 2);
                let da = Dev::<T>::new(&a.to(ld));
                let (du, dv, s, info) = (
                    Dev::<T>::zeros(ldu * uc),
                    Dev::<T>::zeros(ldv * vc),
                    Dev::<T::Re>::zeros(k),
                    Dev::<c_int>::zeros(1),
                );
                let (li, lu, lv) = (ld as c_int, ldu as c_int, ldv as c_int);
                let mut lwork = 0;
                if dn {
                    ok!(T::Dn_gesvdj_bufferSize(
                        h,
                        jobz,
                        econ,
                        mi,
                        ni,
                        da.p(),
                        li,
                        s.p(),
                        du.p(),
                        lu,
                        dv.p(),
                        lv,
                        &mut lwork,
                        info_obj
                    ));
                    let w = work::<T>(lwork);
                    ok!(T::Dn_gesvdj(
                        h,
                        jobz,
                        econ,
                        mi,
                        ni,
                        da.p(),
                        li,
                        s.p(),
                        du.p(),
                        lu,
                        dv.p(),
                        lv,
                        w.p(),
                        lwork,
                        info.p(),
                        info_obj
                    ));
                } else {
                    ok!(T::gesvdj_bufferSize(
                        h,
                        jobz,
                        econ,
                        mi,
                        ni,
                        da.p(),
                        li,
                        s.p(),
                        du.p(),
                        lu,
                        dv.p(),
                        lv,
                        &mut lwork,
                        info_obj
                    ));
                    let w = work::<T>(lwork);
                    ok!(T::gesvdj(
                        h,
                        jobz,
                        econ,
                        mi,
                        ni,
                        da.p(),
                        li,
                        s.p(),
                        du.p(),
                        lu,
                        dv.p(),
                        lv,
                        w.p(),
                        lwork,
                        info.p(),
                        info_obj
                    ));
                }
                assert_infos(info, &what);
                let s = reals::<T>(s);
                assert_values(&s, &want, T::TOL, &what);
                if jobz == HIPSOLVER_EIG_MODE_VECTOR {
                    let (u, v) = (get(du, m, uc, ldu), get(dv, n, vc, ldv));
                    assert_svd(&a, &u, &s, &v.h(), T::TOL, &what);
                }
                let (mut sweeps, mut residual) = (0, -1.0);
                if dn {
                    ok!(hipsolverDnXgesvdjGetSweeps(h, info_obj, &mut sweeps));
                    ok!(hipsolverDnXgesvdjGetResidual(h, info_obj, &mut residual));
                } else {
                    ok!(hipsolverXgesvdjGetSweeps(h, info_obj, &mut sweeps));
                    ok!(hipsolverXgesvdjGetResidual(h, info_obj, &mut residual));
                }
                assert!(sweeps > 0 && (0.0..1e-2).contains(&residual), "{what}: sweeps {sweeps} residual {residual}");
            }
        }
    }
    // Batched, the matrices one after another.
    for (m, n, batch) in [(5usize, 3usize, 3usize), (3, 5, 2), (34, 33, 2)] {
        let k = m.min(n);
        let mats: Vec<Mat> = (0..batch).map(|b| Mat::random::<T>(m, n, 90 + b as u32)).collect();
        let (mi, ni, bi) = (m as c_int, n as c_int, batch as c_int);
        for dn in [false, true] {
            let what = format!("{t} gesvdjBatched {m}x{n} x {batch} dn {dn}");
            let host: Vec<T> = mats.iter().flat_map(|a| a.to::<T>(m)).collect();
            let da = Dev::<T>::new(&host);
            let (du, dv, s, info) = (
                Dev::<T>::zeros(m * m * batch),
                Dev::<T>::zeros(n * n * batch),
                Dev::<T::Re>::zeros(k * batch),
                Dev::<c_int>::zeros(batch),
            );
            let jobz = HIPSOLVER_EIG_MODE_VECTOR;
            let mut lwork = 0;
            if dn {
                ok!(T::Dn_gesvdjBatched_bufferSize(
                    h,
                    jobz,
                    mi,
                    ni,
                    da.p(),
                    mi,
                    s.p(),
                    du.p(),
                    mi,
                    dv.p(),
                    ni,
                    &mut lwork,
                    info_obj,
                    bi
                ));
                let w = work::<T>(lwork);
                ok!(T::Dn_gesvdjBatched(
                    h,
                    jobz,
                    mi,
                    ni,
                    da.p(),
                    mi,
                    s.p(),
                    du.p(),
                    mi,
                    dv.p(),
                    ni,
                    w.p(),
                    lwork,
                    info.p(),
                    info_obj,
                    bi
                ));
            } else {
                ok!(T::gesvdjBatched_bufferSize(
                    h,
                    jobz,
                    mi,
                    ni,
                    da.p(),
                    mi,
                    s.p(),
                    du.p(),
                    mi,
                    dv.p(),
                    ni,
                    &mut lwork,
                    info_obj,
                    bi
                ));
                let w = work::<T>(lwork);
                ok!(T::gesvdjBatched(
                    h,
                    jobz,
                    mi,
                    ni,
                    da.p(),
                    mi,
                    s.p(),
                    du.p(),
                    mi,
                    dv.p(),
                    ni,
                    w.p(),
                    lwork,
                    info.p(),
                    info_obj,
                    bi
                ));
            }
            assert_infos(info, &what);
            let (s, u, v) = (reals::<T>(s), du.get(), dv.get());
            for (b, a) in mats.iter().enumerate() {
                let sb = &s[b * k..(b + 1) * k];
                assert_values(sb, &singular_values(a), T::TOL * 10.0, &what);
                let ub = Mat::from(&u[b * m * m..], m, m, m);
                let vb = Mat::from(&v[b * n * n..], n, n, n);
                assert_svd(a, &ub, sb, &vb.h(), T::TOL * 10.0, &format!("{what} [{b}]"));
            }
        }
    }
    ok!(hipsolverDestroyGesvdjInfo(info_obj));
}

#[test]
fn gesvdj_gesvdjbatched() {
    let Some(h) = setup() else { return };
    all_types!(svdj, h);
    done(h);
}

/// gesvdaStridedBatched (hipsolverDn only) of tall and wide matrices: the leading singular triplets.
fn svda<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    for (m, n, rank) in [(7usize, 4usize, 4usize), (4, 7, 4), (6, 5, 3)] {
        let batch = 2;
        let mats: Vec<Mat> = (0..batch).map(|b| Mat::random::<T>(m, n, 100 + (m + b) as u32)).collect();
        let (lda, ldu, ldv) = (m + 1, m + 2, n + 1);
        let (sa, su, sv, ss) = (lda * n + 3, ldu * rank, ldv * rank + 1, rank + 1);
        let mut host = vec![T::default(); sa * batch];
        for (b, a) in mats.iter().enumerate() {
            host[b * sa..b * sa + lda * n].copy_from_slice(&a.to::<T>(lda));
        }
        let da = Dev::<T>::new(&host);
        let (du, dv, s, info) = (
            Dev::<T>::zeros(su * batch),
            Dev::<T>::zeros(sv * batch),
            Dev::<T::Re>::zeros(ss * batch),
            Dev::<c_int>::zeros(batch),
        );
        let mut norms = vec![-1.0; batch];
        let (mi, ni, ri, bi) = (m as c_int, n as c_int, rank as c_int, batch as c_int);
        let (la, lu, lv) = (lda as c_int, ldu as c_int, ldv as c_int);
        let (sa_, su_, sv_, ss_) = (sa as c_longlong, su as c_longlong, sv as c_longlong, ss as c_longlong);
        let jobz = HIPSOLVER_EIG_MODE_VECTOR;
        let mut lwork = 0;
        ok!(T::Dn_gesvdaStridedBatched_bufferSize(
            h,
            jobz,
            ri,
            mi,
            ni,
            da.p(),
            la,
            sa_,
            s.p(),
            ss_,
            du.p(),
            lu,
            su_,
            dv.p(),
            lv,
            sv_,
            &mut lwork,
            bi
        ));
        let w = work::<T>(lwork);
        ok!(T::Dn_gesvdaStridedBatched(
            h,
            jobz,
            ri,
            mi,
            ni,
            da.p(),
            la,
            sa_,
            s.p(),
            ss_,
            du.p(),
            lu,
            su_,
            dv.p(),
            lv,
            sv_,
            w.p(),
            lwork,
            info.p(),
            norms.as_mut_ptr(),
            bi
        ));
        let what = format!("{t} gesvdaStridedBatched {m}x{n} rank {rank}");
        assert_infos(info, &what);
        let (sv_host, u, v) = (reals::<T>(s), du.get(), dv.get());
        for (b, a) in mats.iter().enumerate() {
            let sb = &sv_host[b * ss..b * ss + rank];
            let want = singular_values(a);
            assert_values(sb, &want[..rank], T::TOL * 10.0, &what);
            let ub = Mat::from(&u[b * su..], m, rank, ldu);
            let vb = Mat::from(&v[b * sv..], n, rank, ldv);
            assert_orthonormal(&ub, T::TOL * 10.0, &what);
            assert_orthonormal(&vb, T::TOL * 10.0, &what);
            let sd = diag(&sb.iter().map(|&x| c(x, 0.0)).collect::<Vec<_>>());
            if rank == m.min(n) {
                assert_close(&ub.mul(&sd).mul(&vb.h()), a, T::TOL * 10.0, &what);
            } else {
                // A V = U S for the leading triplets.
                assert_close(&a.mul(&vb), &ub.mul(&sd), T::TOL * 10.0, &what);
            }
        }
        // Without the norms.
        let (s, du, dv) = (Dev::<T::Re>::zeros(ss * batch), Dev::<T>::zeros(su * batch), Dev::<T>::zeros(sv * batch));
        let info = Dev::<c_int>::zeros(batch);
        ok!(T::Dn_gesvdaStridedBatched(
            h,
            jobz,
            ri,
            mi,
            ni,
            da.p(),
            la,
            sa_,
            s.p(),
            ss_,
            du.p(),
            lu,
            su_,
            dv.p(),
            lv,
            sv_,
            null_mut(),
            0,
            info.p(),
            null_mut(),
            bi
        ));
        assert_infos(info, &what);
    }
}

#[test]
fn gesvda_strided_batched() {
    let Some(h) = setup() else { return };
    all_types!(svda, h);
    done(h);
}

/// Asserts the columns of `v` are orthonormal eigenvectors of `a` for the eigenvalues `w`.
#[track_caller]
fn assert_eigen(a: &Mat, v: &Mat, w: &[f64], tol: f64, what: &str) {
    let wd = diag(&w.iter().map(|&x| c(x, 0.0)).collect::<Vec<_>>());
    assert_orthonormal(v, tol, what);
    assert_close(&a.mul(v), &v.mul(&wd), tol * 10.0, what);
}

/// syevd, syevdx (each range), syevj and syevjBatched (small, and larger than 32), regular and
/// Dn, both triangles.
fn eigen<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    let (n, ld) = (6usize, 8usize);
    let (ni, li) = (n as c_int, ld as c_int);
    let mut params: hipsolverSyevjInfo_t = null_mut();
    ok!(hipsolverCreateSyevjInfo(&mut params));
    ok!(hipsolverXsyevjSetTolerance(params, if T::TOL > 1e-6 { 1e-6 } else { 1e-14 }));
    ok!(hipsolverXsyevjSetMaxSweeps(params, 100));
    for (k, (uplo, upper)) in UPLOS.into_iter().enumerate() {
        let a = Mat::herm::<T>(n, 110 + k as u32);
        let want = eigenvalues(&a);
        for jobz in [HIPSOLVER_EIG_MODE_VECTOR, HIPSOLVER_EIG_MODE_NOVECTOR] {
            for dn in [false, true] {
                let what = format!("{t} syevd upper {upper} jobz {jobz} dn {dn}");
                let (da, w, info) = (half::<T>(&a, upper, ld), Dev::<T::Re>::zeros(n), Dev::<c_int>::zeros(1));
                let mut lwork = 0;
                if dn {
                    ok!(T::Dn_syevd_bufferSize(h, jobz, uplo, ni, da.p(), li, w.p(), &mut lwork));
                    let wk = work::<T>(lwork);
                    ok!(T::Dn_syevd(h, jobz, uplo, ni, da.p(), li, w.p(), wk.p(), lwork, info.p()));
                } else {
                    ok!(T::syevd_bufferSize(h, jobz, uplo, ni, da.p(), li, w.p(), &mut lwork));
                    let wk = work::<T>(lwork);
                    ok!(T::syevd(h, jobz, uplo, ni, da.p(), li, w.p(), wk.p(), lwork, info.p()));
                }
                assert_infos(info, &what);
                let w = reals::<T>(w);
                assert_values(&w, &want, T::TOL, &what);
                if jobz == HIPSOLVER_EIG_MODE_VECTOR {
                    assert_eigen(&a, &get(da, n, n, ld), &w, T::TOL, &what);
                }

                // syevj, with the parameter object's sweeps and residual.
                let what = format!("{t} syevj upper {upper} jobz {jobz} dn {dn}");
                let (da, w, info) = (half::<T>(&a, upper, ld), Dev::<T::Re>::zeros(n), Dev::<c_int>::zeros(1));
                let (mut sweeps, mut residual) = (0, -1.0);
                if dn {
                    ok!(T::Dn_syevj_bufferSize(h, jobz, uplo, ni, da.p(), li, w.p(), &mut lwork, params));
                    let wk = work::<T>(lwork);
                    ok!(T::Dn_syevj(h, jobz, uplo, ni, da.p(), li, w.p(), wk.p(), lwork, info.p(), params));
                    ok!(hipsolverDnXsyevjGetSweeps(h, params, &mut sweeps));
                    ok!(hipsolverDnXsyevjGetResidual(h, params, &mut residual));
                } else {
                    ok!(T::syevj_bufferSize(h, jobz, uplo, ni, da.p(), li, w.p(), &mut lwork, params));
                    let wk = work::<T>(lwork);
                    ok!(T::syevj(h, jobz, uplo, ni, da.p(), li, w.p(), wk.p(), lwork, info.p(), params));
                    ok!(hipsolverXsyevjGetSweeps(h, params, &mut sweeps));
                    ok!(hipsolverXsyevjGetResidual(h, params, &mut residual));
                }
                assert_infos(info, &what);
                assert!(sweeps > 0 && (0.0..1e-2).contains(&residual), "{what}: sweeps {sweeps} residual {residual}");
                let w = reals::<T>(w);
                assert_values(&w, &want, T::TOL, &what);
                if jobz == HIPSOLVER_EIG_MODE_VECTOR {
                    assert_eigen(&a, &get(da, n, n, ld), &w, T::TOL, &what);
                }
            }
        }
        // syevdx: all, a value interval holding the 2nd to 4th eigenvalues, and indices 2 to 4.
        let (vl, vu) = ((want[0] + want[1]) / 2.0, (want[3] + want[4]) / 2.0);
        for (range, first, count) in
            [(HIPSOLVER_EIG_RANGE_ALL, 0, n), (HIPSOLVER_EIG_RANGE_V, 1, 3), (HIPSOLVER_EIG_RANGE_I, 1, 3)]
        {
            for dn in [false, true] {
                let what = format!("{t} syevdx upper {upper} range {range} dn {dn}");
                let (da, w, info) = (half::<T>(&a, upper, ld), Dev::<T::Re>::zeros(n), Dev::<c_int>::zeros(1));
                let jobz = HIPSOLVER_EIG_MODE_VECTOR;
                let (rl, ru) = (T::re(vl), T::re(vu));
                let (mut lwork, mut nev) = (0, -1);
                if dn {
                    ok!(T::Dn_syevdx_bufferSize(
                        h,
                        jobz,
                        range,
                        uplo,
                        ni,
                        da.p(),
                        li,
                        rl,
                        ru,
                        2,
                        4,
                        &mut nev,
                        w.p(),
                        &mut lwork
                    ));
                    let wk = work::<T>(lwork);
                    ok!(T::Dn_syevdx(
                        h,
                        jobz,
                        range,
                        uplo,
                        ni,
                        da.p(),
                        li,
                        rl,
                        ru,
                        2,
                        4,
                        &mut nev,
                        w.p(),
                        wk.p(),
                        lwork,
                        info.p()
                    ));
                } else {
                    ok!(T::syevdx_bufferSize(
                        h,
                        jobz,
                        range,
                        uplo,
                        ni,
                        da.p(),
                        li,
                        rl,
                        ru,
                        2,
                        4,
                        &mut nev,
                        w.p(),
                        &mut lwork
                    ));
                    let wk = work::<T>(lwork);
                    ok!(T::syevdx(
                        h,
                        jobz,
                        range,
                        uplo,
                        ni,
                        da.p(),
                        li,
                        rl,
                        ru,
                        2,
                        4,
                        &mut nev,
                        w.p(),
                        wk.p(),
                        lwork,
                        info.p()
                    ));
                }
                assert_infos(info, &what);
                assert_eq!(nev as usize, count, "{what}: nev");
                let w = reals::<T>(w);
                assert_values(&w[..count], &want[first..first + count], T::TOL, &what);
                assert_eigen(&a, &get(da, n, count, ld), &w[..count], T::TOL, &what);
            }
        }
    }
    // syevjBatched.
    for (n, batch) in [(5usize, 3usize), (34, 2)] {
        for (uplo, upper) in UPLOS {
            let mats: Vec<Mat> = (0..batch).map(|b| Mat::herm::<T>(n, 120 + b as u32)).collect();
            for dn in [false, true] {
                let what = format!("{t} syevjBatched {n} x {batch} upper {upper} dn {dn}");
                let host: Vec<T> = mats.iter().flat_map(|a| half::<T>(a, upper, n).get()).collect();
                let (da, w, info) = (Dev::<T>::new(&host), Dev::<T::Re>::zeros(n * batch), Dev::<c_int>::zeros(batch));
                let (ni, bi, jobz) = (n as c_int, batch as c_int, HIPSOLVER_EIG_MODE_VECTOR);
                let mut lwork = 0;
                if dn {
                    ok!(T::Dn_syevjBatched_bufferSize(h, jobz, uplo, ni, da.p(), ni, w.p(), &mut lwork, params, bi));
                    let wk = work::<T>(lwork);
                    ok!(T::Dn_syevjBatched(h, jobz, uplo, ni, da.p(), ni, w.p(), wk.p(), lwork, info.p(), params, bi));
                } else {
                    ok!(T::syevjBatched_bufferSize(h, jobz, uplo, ni, da.p(), ni, w.p(), &mut lwork, params, bi));
                    let wk = work::<T>(lwork);
                    ok!(T::syevjBatched(h, jobz, uplo, ni, da.p(), ni, w.p(), wk.p(), lwork, info.p(), params, bi));
                }
                assert_infos(info, &what);
                let (w, v) = (reals::<T>(w), da.get());
                for (b, a) in mats.iter().enumerate() {
                    let wb = &w[b * n..(b + 1) * n];
                    assert_values(wb, &eigenvalues(a), T::TOL * 10.0, &what);
                    assert_eigen(a, &Mat::from(&v[b * n * n..], n, n, n), wb, T::TOL * 10.0, &what);
                }
            }
        }
    }
    ok!(hipsolverDestroySyevjInfo(params));
}

#[test]
fn syevd_syevdx_syevj() {
    let Some(h) = setup() else { return };
    all_types!(eigen, h);
    done(h);
}

/// The eigenvalues of the generalized problem of type `itype` (1: A x = l B x, 2: A B x = l x, 3: B A x = l x).
fn generalized_eigenvalues(a: &Mat, b: &Mat, itype: u32) -> Vec<f64> {
    let l = cholesky_cpu(b);
    let li = l.inverse();
    let c_ = if itype == HIPSOLVER_EIG_TYPE_1 { li.mul(a).mul(&li.h()) } else { l.h().mul(a).mul(&l) };
    eigenvalues(&c_.add(&c_.h()).scale(0.5))
}

/// Asserts `x` holds eigenvectors of the generalized problem for `w`.
#[track_caller]
fn assert_generalized(a: &Mat, b: &Mat, x: &Mat, w: &[f64], itype: u32, tol: f64, what: &str) {
    let wd = diag(&w.iter().map(|&v| c(v, 0.0)).collect::<Vec<_>>());
    let (lhs, rhs) = match itype {
        HIPSOLVER_EIG_TYPE_1 => (a.mul(x), b.mul(x).mul(&wd)),
        HIPSOLVER_EIG_TYPE_2 => (a.mul(&b.mul(x)), x.mul(&wd)),
        _ => (b.mul(&a.mul(x)), x.mul(&wd)),
    };
    assert_close(&lhs, &rhs, tol, what);
}

/// sygvd, sygvdx and sygvj, regular and Dn, of the three problem types and both triangles.
fn generalized<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    let (n, ld) = (5usize, 6usize);
    let (ni, li) = (n as c_int, ld as c_int);
    let mut params: hipsolverSyevjInfo_t = null_mut();
    ok!(hipsolverDnCreateSyevjInfo(&mut params));
    ok!(hipsolverDnXsyevjSetTolerance(params, if T::TOL > 1e-6 { 1e-7 } else { 1e-14 }));
    let jobz = HIPSOLVER_EIG_MODE_VECTOR;
    for itype in [HIPSOLVER_EIG_TYPE_1, HIPSOLVER_EIG_TYPE_2, HIPSOLVER_EIG_TYPE_3] {
        for (k, (uplo, upper)) in UPLOS.into_iter().enumerate() {
            let a = Mat::herm::<T>(n, 130 + k as u32);
            let b = Mat::hpd::<T>(n, 140 + k as u32);
            let want = generalized_eigenvalues(&a, &b, itype);
            for dn in [false, true] {
                for jacobi in [false, true] {
                    let what = format!("{t} sygv{} type {itype} upper {upper} dn {dn}", if jacobi { "j" } else { "d" });
                    let (da, db) = (half::<T>(&a, upper, ld), half::<T>(&b, upper, ld));
                    let (w, info) = (Dev::<T::Re>::zeros(n), Dev::<c_int>::zeros(1));
                    let mut lwork = 0;
                    match (jacobi, dn) {
                        (false, false) => {
                            ok!(T::sygvd_bufferSize(
                                h,
                                itype,
                                jobz,
                                uplo,
                                ni,
                                da.p(),
                                li,
                                db.p(),
                                li,
                                w.p(),
                                &mut lwork
                            ));
                            let wk = work::<T>(lwork);
                            ok!(T::sygvd(
                                h,
                                itype,
                                jobz,
                                uplo,
                                ni,
                                da.p(),
                                li,
                                db.p(),
                                li,
                                w.p(),
                                wk.p(),
                                lwork,
                                info.p()
                            ));
                        }
                        (false, true) => {
                            ok!(T::Dn_sygvd_bufferSize(
                                h,
                                itype,
                                jobz,
                                uplo,
                                ni,
                                da.p(),
                                li,
                                db.p(),
                                li,
                                w.p(),
                                &mut lwork
                            ));
                            let wk = work::<T>(lwork);
                            ok!(T::Dn_sygvd(
                                h,
                                itype,
                                jobz,
                                uplo,
                                ni,
                                da.p(),
                                li,
                                db.p(),
                                li,
                                w.p(),
                                wk.p(),
                                lwork,
                                info.p()
                            ));
                        }
                        (true, false) => {
                            ok!(T::sygvj_bufferSize(
                                h,
                                itype,
                                jobz,
                                uplo,
                                ni,
                                da.p(),
                                li,
                                db.p(),
                                li,
                                w.p(),
                                &mut lwork,
                                params
                            ));
                            let wk = work::<T>(lwork);
                            ok!(T::sygvj(
                                h,
                                itype,
                                jobz,
                                uplo,
                                ni,
                                da.p(),
                                li,
                                db.p(),
                                li,
                                w.p(),
                                wk.p(),
                                lwork,
                                info.p(),
                                params
                            ));
                        }
                        (true, true) => {
                            ok!(T::Dn_sygvj_bufferSize(
                                h,
                                itype,
                                jobz,
                                uplo,
                                ni,
                                da.p(),
                                li,
                                db.p(),
                                li,
                                w.p(),
                                &mut lwork,
                                params
                            ));
                            let wk = work::<T>(lwork);
                            ok!(T::Dn_sygvj(
                                h,
                                itype,
                                jobz,
                                uplo,
                                ni,
                                da.p(),
                                li,
                                db.p(),
                                li,
                                w.p(),
                                wk.p(),
                                lwork,
                                info.p(),
                                params
                            ));
                        }
                    }
                    assert_infos(info, &what);
                    let w = reals::<T>(w);
                    assert_values(&w, &want, T::TOL * 10.0, &what);
                    assert_generalized(&a, &b, &get(da, n, n, ld), &w, itype, T::TOL * 100.0, &what);
                }
                // sygvdx: indices 2 to 4, and all.
                for (range, first, count) in
                    [(HIPSOLVER_EIG_RANGE_I, 1, 3), (HIPSOLVER_EIG_RANGE_ALL, 0, n), (HIPSOLVER_EIG_RANGE_V, 1, 3)]
                {
                    let what = format!("{t} sygvdx type {itype} upper {upper} range {range} dn {dn}");
                    let (da, db) = (half::<T>(&a, upper, ld), half::<T>(&b, upper, ld));
                    let (w, info) = (Dev::<T::Re>::zeros(n), Dev::<c_int>::zeros(1));
                    let (vl, vu) = (T::re((want[0] + want[1]) / 2.0), T::re((want[3] + want[4]) / 2.0));
                    let (mut lwork, mut nev) = (0, -1);
                    if dn {
                        ok!(T::Dn_sygvdx_bufferSize(
                            h,
                            itype,
                            jobz,
                            range,
                            uplo,
                            ni,
                            da.p(),
                            li,
                            db.p(),
                            li,
                            vl,
                            vu,
                            2,
                            4,
                            &mut nev,
                            w.p(),
                            &mut lwork
                        ));
                        let wk = work::<T>(lwork);
                        ok!(T::Dn_sygvdx(
                            h,
                            itype,
                            jobz,
                            range,
                            uplo,
                            ni,
                            da.p(),
                            li,
                            db.p(),
                            li,
                            vl,
                            vu,
                            2,
                            4,
                            &mut nev,
                            w.p(),
                            wk.p(),
                            lwork,
                            info.p()
                        ));
                    } else {
                        ok!(T::sygvdx_bufferSize(
                            h,
                            itype,
                            jobz,
                            range,
                            uplo,
                            ni,
                            da.p(),
                            li,
                            db.p(),
                            li,
                            vl,
                            vu,
                            2,
                            4,
                            &mut nev,
                            w.p(),
                            &mut lwork
                        ));
                        let wk = work::<T>(lwork);
                        ok!(T::sygvdx(
                            h,
                            itype,
                            jobz,
                            range,
                            uplo,
                            ni,
                            da.p(),
                            li,
                            db.p(),
                            li,
                            vl,
                            vu,
                            2,
                            4,
                            &mut nev,
                            w.p(),
                            wk.p(),
                            lwork,
                            info.p()
                        ));
                    }
                    assert_infos(info, &what);
                    assert_eq!(nev as usize, count, "{what}: nev");
                    let w = reals::<T>(w);
                    assert_values(&w[..count], &want[first..first + count], T::TOL * 10.0, &what);
                    assert_generalized(&a, &b, &get(da, n, count, ld), &w[..count], itype, T::TOL * 100.0, &what);
                }
            }
        }
    }
    ok!(hipsolverDnDestroySyevjInfo(params));
}

#[test]
fn sygvd_sygvdx_sygvj() {
    let Some(h) = setup() else { return };
    all_types!(generalized, h);
    done(h);
}

/// sytrf, regular and Dn, both triangles: the Bunch-Kaufman factors give back the (complex symmetric) matrix.
fn ldl<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    let (n, ld) = (7usize, 8usize);
    let (ni, li) = (n as c_int, ld as c_int);
    for (k, (uplo, upper)) in UPLOS.into_iter().enumerate() {
        // Symmetric, not Hermitian, with small diagonal entries for 2 x 2 pivots.
        let r = Mat::random::<T>(n, n, 150 + k as u32);
        let mut a = r.add(&r.t()).scale(0.5);
        for i in 0..n {
            a[(i, i)] = a[(i, i)].scale_by(0.01);
        }
        for dn in [false, true] {
            let what = format!("{t} sytrf upper {upper} dn {dn}");
            let (da, ipiv, info) = (Dev::<T>::new(&a.to(ld)), Dev::<c_int>::zeros(n), Dev::<c_int>::zeros(1));
            let mut lwork = 0;
            if dn {
                ok!(T::Dn_sytrf_bufferSize(h, ni, da.p(), li, &mut lwork));
                let wk = work::<T>(lwork);
                ok!(T::Dn_sytrf(h, uplo, ni, da.p(), li, ipiv.p(), wk.p(), lwork, info.p()));
            } else {
                ok!(T::sytrf_bufferSize(h, ni, da.p(), li, &mut lwork));
                let wk = work::<T>(lwork);
                ok!(T::sytrf(h, uplo, ni, da.p(), li, ipiv.p(), wk.p(), lwork, info.p()));
            }
            assert_infos(info, &what);
            let ipiv = ipiv.get();
            assert!(ipiv.iter().any(|&p| p < 0), "{what}: a 2 x 2 pivot expected, {ipiv:?}");
            let f = get(da, n, n, ld);
            assert_close(&sytrf_product(&f, &ipiv, upper), &a, T::TOL * 10.0, &what);
        }
    }
}

#[test]
fn sytrf() {
    let Some(h) = setup() else { return };
    all_types!(ldl, h);
    done(h);
}

/// gels (least squares of tall matrices, minimum norm of wide ones) and gesv, regular and Dn: separate B and X, and
/// X over B; the workspace from the size function, and none.
fn solve<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    let nrhs = 2usize;
    for (m, n) in [(7usize, 4usize), (4, 6), (5, 5)] {
        let a = Mat::random::<T>(m, n, 160 + (m * n) as u32);
        let b = Mat::random::<T>(m, nrhs, 170);
        let want = if m >= n {
            a.h().mul(&a).inverse().mul(&a.h()).mul(&b)
        } else {
            a.h().mul(&a.mul(&a.h()).inverse()).mul(&b)
        };
        // rocSOLVER's gels takes X of max(m, n) rows, as B
        let (lda, ldb, ldx) = (m + 1, m.max(n) + 1, m.max(n) + 2);
        let (mi, ni, ri, la, lb, lx) =
            (m as c_int, n as c_int, nrhs as c_int, lda as c_int, ldb as c_int, ldx as c_int);
        for dn in [false, true] {
            for (in_place, sized) in [(false, true), (true, true), (false, false)] {
                let what = format!("{t} gels {m}x{n} dn {dn} in place {in_place} sized {sized}");
                let da = Dev::<T>::new(&a.to(lda));
                let db = Dev::<T>::new(&b.to(ldb));
                let dx = Dev::<T>::zeros(ldx * nrhs);
                let (xp, xl) = if in_place { (db.p(), lb) } else { (dx.p(), lx) };
                let info = Dev::<c_int>::zeros(1);
                let mut bytes = 0usize;
                if dn {
                    ok!(T::Dn_gels_bufferSize(h, mi, ni, ri, da.p(), la, db.p(), lb, xp, xl, null_mut(), &mut bytes));
                } else {
                    ok!(T::gels_bufferSize(h, mi, ni, ri, da.p(), la, db.p(), lb, xp, xl, &mut bytes));
                }
                let wk = Dev::<u8>::zeros(bytes);
                let (wp, wl) = if sized { (wk.p().cast::<c_void>(), bytes) } else { (null_mut(), 0) };
                let mut niters = 77;
                if dn {
                    ok!(T::Dn_gels(h, mi, ni, ri, da.p(), la, db.p(), lb, xp, xl, wp, wl, &mut niters, info.p()));
                } else {
                    ok!(T::gels(h, mi, ni, ri, da.p(), la, db.p(), lb, xp, xl, wp, wl, &mut niters, info.p()));
                }
                assert_infos(info, &what);
                let x = if in_place { get(db, n, nrhs, ldb) } else { get(dx, n, nrhs, ldx) };
                assert_close(&x, &want, T::TOL * 100.0, &what);
            }
        }
    }
    // gesv.
    let n = 6;
    let a = Mat::random::<T>(n, n, 180);
    let b = Mat::random::<T>(n, nrhs, 190);
    let want = a.inverse().mul(&b);
    let (ni, ri, ld) = (n as c_int, nrhs as c_int, (n + 1) as c_int);
    for dn in [false, true] {
        for (in_place, sized) in [(false, true), (true, true), (false, false)] {
            let what = format!("{t} gesv dn {dn} in place {in_place} sized {sized}");
            let (da, db, dx) =
                (Dev::<T>::new(&a.to(n + 1)), Dev::<T>::new(&b.to(n + 1)), Dev::<T>::zeros((n + 1) * nrhs));
            let xp = if in_place { db.p() } else { dx.p() };
            let (ipiv, info) = (Dev::<c_int>::zeros(n), Dev::<c_int>::zeros(1));
            let mut bytes = 0usize;
            if dn {
                ok!(T::Dn_gesv_bufferSize(h, ni, ri, da.p(), ld, ipiv.p(), db.p(), ld, xp, ld, null_mut(), &mut bytes));
            } else {
                ok!(T::gesv_bufferSize(h, ni, ri, da.p(), ld, ipiv.p(), db.p(), ld, xp, ld, &mut bytes));
            }
            let wk = Dev::<u8>::zeros(bytes);
            let (wp, wl) = if sized { (wk.p().cast::<c_void>(), bytes) } else { (null_mut(), 0) };
            let mut niters = 77;
            if dn {
                ok!(T::Dn_gesv(h, ni, ri, da.p(), ld, ipiv.p(), db.p(), ld, xp, ld, wp, wl, &mut niters, info.p()));
            } else {
                ok!(T::gesv(h, ni, ri, da.p(), ld, ipiv.p(), db.p(), ld, xp, ld, wp, wl, &mut niters, info.p()));
            }
            assert_infos(info, &what);
            assert_eq!(ipiv.get(), lu_cpu(&a).1, "{what}: pivots");
            let x = if in_place { get(db, n, nrhs, n + 1) } else { get(dx, n, nrhs, n + 1) };
            assert_close(&x, &want, T::TOL * 100.0, &what);
        }
    }
}

#[test]
fn gels_gesv() {
    let Some(h) = setup() else { return };
    all_types!(solve, h);
    done(h);
}

/// The hipDataType of `T`.
fn data_type<T: El>() -> u32 {
    match (T::COMPLEX, T::TOL > 1e-6) {
        (false, true) => 0,
        (false, false) => 1,
        (true, true) => 4,
        (true, false) => 5,
    }
}

/// The 64-bit API (hipsolverDnX): getrf / getrs, potrf / potrs and geqrf, with and without the parameters' options.
fn dense64<T: Api>(h: hipsolverHandle_t) {
    let t = name::<T>();
    let dt = data_type::<T>();
    let mut params = null_mut();
    ok!(hipsolverDnCreateParams(&mut params));
    use zlocm_solver_sys::hipsolverAlgMode_t::*;
    use zlocm_solver_sys::hipsolverDnFunction_t::*;
    // AMD's hipSOLVER takes no options
    for alg in [HIPSOLVER_ALG_0, HIPSOLVER_ALG_1, 9] {
        let s = unsafe { hipsolverDnSetAdvOptions(params, HIPSOLVERDN_GETRF, alg) };
        assert_eq!(s, HIPSOLVER_STATUS_NOT_SUPPORTED);
    }
    let (n, ld, nrhs) = (6usize, 7usize, 2usize);
    let (ni, li, ri) = (n as i64, ld as i64, nrhs as i64);
    // getrf / getrs.
    let a = Mat::random::<T>(n, n, 200);
    let (want, want_piv) = lu_cpu(&a);
    let (da, piv, info) = (Dev::<T>::new(&a.to(ld)), Dev::<i64>::zeros(n), Dev::<c_int>::zeros(1));
    let (mut dev_bytes, mut host_bytes) = (0usize, 0usize);
    ok!(hipsolverDnXgetrf_bufferSize(h, params, ni, ni, dt, da.p().cast(), li, dt, &mut dev_bytes, &mut host_bytes));
    let (dw, mut hw) = (Dev::<u8>::zeros(dev_bytes), vec![0u8; host_bytes.max(1)]);
    ok!(hipsolverDnXgetrf(
        h,
        params,
        ni,
        ni,
        dt,
        da.p().cast(),
        li,
        piv.p(),
        dt,
        dw.p().cast(),
        dev_bytes,
        hw.as_mut_ptr().cast(),
        host_bytes,
        info.p()
    ));
    assert_infos(info, &format!("{t} Xgetrf"));
    let piv_ = piv.get();
    assert_eq!(piv_.iter().map(|&p| p as i32).collect::<Vec<_>>(), want_piv, "{t} Xgetrf pivots");
    let f = get(da, n, n, ld);
    assert_close(&f, &want, T::TOL, &format!("{t} Xgetrf"));
    let b = Mat::random::<T>(n, nrhs, 210);
    let (df, dpiv, db, info) =
        (Dev::<T>::new(&f.to(ld)), Dev::<i64>::new(&piv_), Dev::<T>::new(&b.to(ld)), Dev::<c_int>::zeros(1));
    ok!(hipsolverDnXgetrs(
        h,
        params,
        HIPBLAS_OP_N,
        ni,
        ri,
        dt,
        df.p().cast(),
        li,
        dpiv.p(),
        dt,
        db.p().cast(),
        li,
        info.p()
    ));
    assert_infos(info, "Xgetrs");
    assert_close(&a.mul(&get(db, n, nrhs, ld)), &b, T::TOL * 10.0, &format!("{t} Xgetrs"));
    // potrf / potrs.
    for (uplo, upper) in UPLOS {
        let a = Mat::hpd::<T>(n, 220);
        let (da, info) = (half::<T>(&a, upper, ld), Dev::<c_int>::zeros(1));
        ok!(hipsolverDnXpotrf_bufferSize(
            h,
            params,
            uplo,
            ni,
            dt,
            da.p().cast(),
            li,
            dt,
            &mut dev_bytes,
            &mut host_bytes
        ));
        let (dw, mut hw) = (Dev::<u8>::zeros(dev_bytes), vec![0u8; host_bytes.max(1)]);
        ok!(hipsolverDnXpotrf(
            h,
            params,
            uplo,
            ni,
            dt,
            da.p().cast(),
            li,
            dt,
            dw.p().cast(),
            dev_bytes,
            hw.as_mut_ptr().cast(),
            host_bytes,
            info.p()
        ));
        assert_infos(info, "Xpotrf");
        let l = cholesky_cpu(&a);
        let f = get(da, n, n, ld);
        assert_close(&f.triangle(upper), &if upper { l.h() } else { l }, T::TOL, &format!("{t} Xpotrf"));
        let (df, db, info) = (Dev::<T>::new(&f.to(ld)), Dev::<T>::new(&b.to(ld)), Dev::<c_int>::zeros(1));
        ok!(hipsolverDnXpotrs(h, params, uplo, ni, ri, dt, df.p().cast(), li, dt, db.p().cast(), li, info.p()));
        assert_infos(info, "Xpotrs");
        assert_close(&a.mul(&get(db, n, nrhs, ld)), &b, T::TOL * 10.0, &format!("{t} Xpotrs"));
    }
    // geqrf.
    let (m, n) = (8usize, 5usize);
    let a = Mat::random::<T>(m, n, 230);
    let (da, tau, info) = (Dev::<T>::new(&a.to(m)), Dev::<T>::zeros(n), Dev::<c_int>::zeros(1));
    let (mi, ni) = (m as i64, n as i64);
    ok!(hipsolverDnXgeqrf_bufferSize(
        h,
        params,
        mi,
        ni,
        dt,
        da.p().cast(),
        mi,
        dt,
        tau.p().cast(),
        dt,
        &mut dev_bytes,
        &mut host_bytes
    ));
    let (dw, mut hw) = (Dev::<u8>::zeros(dev_bytes), vec![0u8; host_bytes.max(1)]);
    ok!(hipsolverDnXgeqrf(
        h,
        params,
        mi,
        ni,
        dt,
        da.p().cast(),
        mi,
        dt,
        tau.p().cast(),
        dt,
        dw.p().cast(),
        dev_bytes,
        hw.as_mut_ptr().cast(),
        host_bytes,
        info.p()
    ));
    assert_infos(info, "Xgeqrf");
    let f = get(da, m, n, m);
    let taus: Vec<C> = tau.get().iter().map(|x| x.to()).collect();
    let q = householder_q(&f, &taus, m, 0);
    assert_close(
        &q.block(0, m, 0, n).mul(&f.triangle(true).block(0, n, 0, n)),
        &a,
        T::TOL * 10.0,
        &format!("{t} Xgeqrf"),
    );
    ok!(hipsolverDnDestroyParams(params));
}

#[test]
fn dense_64_bit_api() {
    let Some(h) = setup() else { return };
    all_types!(dense64, h);
    assert_eq!(unsafe { hipsolverDnDestroyParams(null_mut()) }, HIPSOLVER_STATUS_INVALID_VALUE);
    done(h);
}
