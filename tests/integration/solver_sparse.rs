//! zlocm's hipSOLVER sparse (hipsolverSp) and refactorization (hipsolverRf) APIs on this machine's cuSOLVER,
//! through the exported C functions, against CPU solves. Each test returns early, passing, when there is no CUDA
//! device or no cuSOLVER.
#![allow(non_snake_case, clippy::too_many_arguments)]

use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_solver::*;
use zlocm_solver_sys::hipsolverRfFactorization_t::*;
use zlocm_solver_sys::hipsolverRfMatrixFormat_t::*;
use zlocm_solver_sys::hipsolverRfNumericBoostReport_t::*;
use zlocm_solver_sys::hipsolverRfResetValuesFastMode_t::*;
use zlocm_solver_sys::hipsolverRfTriangularSolve_t::*;
use zlocm_solver_sys::hipsolverRfUnitDiagonal_t::*;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::{hipDoubleComplex, hipFloatComplex};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/lapack.rs"]
mod lapack;

use lapack::*;

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, HIPSOLVER_STATUS_SUCCESS, "{}", stringify!($e))
    };
}

unsafe extern "C" {
    fn free(p: *mut c_void);
}

/// A matrix in CSR (0-based): row pointers, column indices, values.
struct Csr {
    rows: Vec<c_int>,
    cols: Vec<c_int>,
    vals: Vec<C>,
}

/// The entries of `a` that `keep` keeps, in CSR.
fn csr(a: &Mat, keep: impl Fn(usize, usize) -> bool) -> Csr {
    let (mut rows, mut cols, mut vals) = (vec![0], vec![], vec![]);
    for i in 0..a.m {
        for j in 0..a.n {
            if keep(i, j) {
                cols.push(j as c_int);
                vals.push(a[(i, j)]);
            }
        }
        rows.push(cols.len() as c_int);
    }
    Csr { rows, cols, vals }
}

/// A sparse matrix: a band of width 1 and a corner entry, diagonally dominant; Hermitian positive definite if `hpd`.
fn sparse<T: El>(n: usize, hpd: bool, seed: u32) -> Mat {
    let r = Mat::random::<T>(n, n, seed);
    let mut a = Mat::zeros(n, n);
    for i in 0..n {
        for j in 0..n {
            if i.abs_diff(j) <= 1 || (i == n - 1 && j == 0) || (i == 0 && j == n - 1) {
                a[(i, j)] = r[(i, j)];
            }
        }
    }
    if hpd {
        a = a.add(&a.h()).scale(0.5);
    }
    for i in 0..n {
        a[(i, i)] = c(4.0 + r[(i, i)].re, if hpd { 0.0 } else { a[(i, i)].im });
    }
    a
}

fn pattern(a: &Mat) -> impl Fn(usize, usize) -> bool + '_ {
    |i, j| a[(i, j)] != C::default()
}

#[test]
fn sparse_linear_solves() {
    if !cuda::context() {
        return;
    }
    let mut h = null_mut();
    if unsafe { hipsolverSpCreate(&mut h) } != HIPSOLVER_STATUS_SUCCESS {
        eprintln!("no cuSOLVER: skipped");
        return;
    }
    let d = zlocm_cuda::driver().unwrap();
    let mut stream = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut stream, 0) }, 0);
    ok!(hipsolverSpSetStream(h, stream.cast()));
    // No hipSPARSE is loaded: the descriptor is taken as general and 0-based; its address only needs to be valid.
    let mut descr_storage = 0u64;
    let descr = (&raw mut descr_storage).cast();
    let n = 7;

    fn check<T: El>(a: &Mat, b: &Mat, x: &[T], what: &str) {
        assert_close(&Mat::from(x, a.n, 1, a.n), &a.inverse().mul(b), T::TOL * 10.0, what);
    }

    macro_rules! device {
        ($f:ident, $t:ty, $tol:expr, $hpd:expr) => {{
            let a = sparse::<$t>(n, $hpd, 3);
            let m = csr(&a, pattern(&a));
            let b = Mat::random::<$t>(n, 1, 4);
            let vals: Vec<$t> = m.vals.iter().map(|&v| <$t>::of(v)).collect();
            let (dv, dr, dc) = (Dev::new(&vals), Dev::new(&m.rows), Dev::new(&m.cols));
            let (db, dx) = (Dev::<$t>::new(&b.to::<$t>(n)), Dev::<$t>::zeros(n));
            let mut singularity = 7;
            let nnz = m.vals.len() as c_int;
            ok!($f(h, n as c_int, nnz, descr, dv.p(), dr.p(), dc.p(), db.p(), $tol, 0, dx.p(), &mut singularity));
            assert_eq!(singularity, -1, stringify!($f));
            check::<$t>(&a, &b, &dx.get(), stringify!($f));
        }};
    }
    device!(hipsolverSpScsrlsvchol, f32, 1e-6, true);
    device!(hipsolverSpDcsrlsvchol, f64, 1e-12, true);
    device!(hipsolverSpScsrlsvqr, f32, 1e-6, false);
    device!(hipsolverSpDcsrlsvqr, f64, 1e-12, false);
    device!(hipsolverSpCcsrlsvqr, hipFloatComplex, 1e-6, false);
    device!(hipsolverSpZcsrlsvqr, hipDoubleComplex, 1e-12, false);

    macro_rules! host {
        ($f:ident, $t:ty, $tol:expr) => {{
            let a = sparse::<$t>(n, true, 5);
            let m = csr(&a, pattern(&a));
            let b = Mat::random::<$t>(n, 1, 6);
            let vals: Vec<$t> = m.vals.iter().map(|&v| <$t>::of(v)).collect();
            let (bv, mut x) = (b.to::<$t>(n), vec![<$t>::default(); n]);
            let mut singularity = 7;
            let nnz = m.vals.len() as c_int;
            ok!($f(
                h,
                n as c_int,
                nnz,
                descr,
                vals.as_ptr(),
                m.rows.as_ptr(),
                m.cols.as_ptr(),
                bv.as_ptr(),
                $tol,
                0,
                x.as_mut_ptr(),
                &mut singularity
            ));
            assert_eq!(singularity, -1, stringify!($f));
            check::<$t>(&a, &b, &x, stringify!($f));
        }};
    }
    host!(hipsolverSpScsrlsvcholHost, f32, 1e-6);
    host!(hipsolverSpDcsrlsvcholHost, f64, 1e-12);

    // A singular matrix: the first zero pivot's row.
    let mut a = sparse::<f64>(n, true, 9);
    for j in 0..n {
        let (x, y) = (a[(3, j)], a[(j, 3)]);
        a[(3, j)] = if x == C::default() { x } else { c(0.0, 0.0) };
        a[(j, 3)] = if y == C::default() { y } else { c(0.0, 0.0) };
    }
    let m = csr(&a, |i, j| i.abs_diff(j) <= 1);
    let vals: Vec<f64> = m.vals.iter().map(|v| v.re).collect();
    let (dv, dr, dc) = (Dev::new(&vals), Dev::new(&m.rows), Dev::new(&m.cols));
    let (db, dx) = (Dev::<f64>::new(&[1.0; 7]), Dev::<f64>::zeros(n));
    let mut singularity = -7;
    let nnz = vals.len() as c_int;
    ok!(hipsolverSpDcsrlsvqr(
        h,
        n as c_int,
        nnz,
        descr,
        dv.p(),
        dr.p(),
        dc.p(),
        db.p(),
        1e-12,
        0,
        dx.p(),
        &mut singularity
    ));
    assert!(singularity >= 0, "a singular matrix: {singularity}");

    ok!(hipsolverSpDestroy(h));
    assert_eq!(unsafe { hipsolverSpDestroy(null_mut()) }, HIPSOLVER_STATUS_NOT_INITIALIZED);
    assert_eq!(unsafe { (d.cuStreamDestroy_v2)(stream) }, 0);
}

/// The CPU's factors of `a` for hipsolverRf: `P A = L U` with partial pivoting, L (unit diagonal stored) and U as
/// full triangles in CSR, and P (`(P A)[i] = A[P[i]]`).
fn factors(a: &Mat) -> (Csr, Csr, Vec<c_int>) {
    let n = a.n;
    let (f, piv) = lu_cpu(a);
    let mut p: Vec<c_int> = (0..n as c_int).collect();
    for (k, &q) in piv.iter().enumerate() {
        p.swap(k, q as usize - 1);
    }
    let mut l = f.clone();
    for i in 0..n {
        l[(i, i)] = c(1.0, 0.0);
    }
    (csr(&l, |i, j| j <= i), csr(&f, |i, j| j >= i), p)
}

fn reals(v: &[C]) -> Vec<f64> {
    v.iter().map(|x| x.re).collect()
}

/// Solves `a x = b` (nrhs columns) through the handle's refactorization and checks it.
fn rf_solve(h: *mut c_void, a: &Mat, p: &Dev<c_int>, q: &Dev<c_int>, nrhs: usize, what: &str) {
    let n = a.n;
    let b = Mat::random::<f64>(n, nrhs, 11 + nrhs as u32);
    let ld = n + 1;
    let (dx, temp) = (Dev::<f64>::new(&b.to::<f64>(ld)), Dev::<f64>::zeros(n * nrhs));
    ok!(hipsolverRfSolve(h, p.p(), q.p(), nrhs as c_int, temp.p(), n as c_int, dx.p(), ld as c_int));
    let x = Mat::from(&dx.get(), n, nrhs, ld);
    assert_close(&a.mul(&x), &b, 1e-10, what);
}

#[test]
fn refactorization() {
    if !cuda::context() {
        return;
    }
    let mut h = null_mut();
    if unsafe { hipsolverRfCreate(&mut h) } != HIPSOLVER_STATUS_SUCCESS {
        eprintln!("no cuSOLVER: skipped");
        return;
    }
    // Settings, read back.
    ok!(hipsolverRfSetAlgs(h, HIPSOLVERRF_FACTORIZATION_ALG0, HIPSOLVERRF_TRIANGULAR_SOLVE_ALG1));
    let (mut fact, mut solve) = (9, 9);
    ok!(hipsolverRfGet_Algs(h, &mut fact, &mut solve));
    assert_eq!((fact, solve), (HIPSOLVERRF_FACTORIZATION_ALG0, HIPSOLVERRF_TRIANGULAR_SOLVE_ALG1));
    assert_eq!(unsafe { hipsolverRfSetAlgs(h, 7, 1) }, HIPSOLVER_STATUS_INVALID_ENUM);
    ok!(hipsolverRfSetMatrixFormat(h, HIPSOLVERRF_MATRIX_FORMAT_CSR, HIPSOLVERRF_UNIT_DIAGONAL_STORED_L));
    let (mut format, mut diag_) = (9, 9);
    ok!(hipsolverRfGetMatrixFormat(h, &mut format, &mut diag_));
    assert_eq!((format, diag_), (HIPSOLVERRF_MATRIX_FORMAT_CSR, HIPSOLVERRF_UNIT_DIAGONAL_STORED_L));
    assert_eq!(unsafe { hipsolverRfSetMatrixFormat(h, 0, 9) }, HIPSOLVER_STATUS_INVALID_ENUM);
    ok!(hipsolverRfSetNumericProperties(h, 1e-14, 0.0));
    let (mut zero, mut boost) = (1.0, 1.0);
    ok!(hipsolverRfGetNumericProperties(h, &mut zero, &mut boost));
    assert_eq!((zero, boost), (1e-14, 0.0));
    ok!(hipsolverRfSetResetValuesFastMode(h, HIPSOLVERRF_RESET_VALUES_FAST_MODE_ON));
    let mut fast = 9;
    ok!(hipsolverRfGetResetValuesFastMode(h, &mut fast));
    assert_eq!(fast, HIPSOLVERRF_RESET_VALUES_FAST_MODE_ON);
    assert_eq!(unsafe { hipsolverRfSetResetValuesFastMode(h, 5) }, HIPSOLVER_STATUS_INVALID_ENUM);

    let n = 8;
    let a = sparse::<f64>(n, false, 21);
    let (l, u, p) = factors(&a);
    let m = csr(&a, pattern(&a));
    let q: Vec<c_int> = (0..n as c_int).collect();
    let (mut av, mut lv, mut uv) = (reals(&m.vals), reals(&l.vals), reals(&u.vals));
    let (mut ar, mut ac, mut lr, mut lc, mut ur, mut uc) =
        (m.rows.clone(), m.cols.clone(), l.rows.clone(), l.cols.clone(), u.rows.clone(), u.cols.clone());
    let (mut hp, mut hq) = (p.clone(), q.clone());
    let (nnz_a, nnz_l, nnz_u) = (av.len() as c_int, lv.len() as c_int, uv.len() as c_int);
    let ni = n as c_int;
    ok!(hipsolverRfSetupHost(
        ni,
        nnz_a,
        ar.as_mut_ptr(),
        ac.as_mut_ptr(),
        av.as_mut_ptr(),
        nnz_l,
        lr.as_mut_ptr(),
        lc.as_mut_ptr(),
        lv.as_mut_ptr(),
        nnz_u,
        ur.as_mut_ptr(),
        uc.as_mut_ptr(),
        uv.as_mut_ptr(),
        hp.as_mut_ptr(),
        hq.as_mut_ptr(),
        h
    ));
    ok!(hipsolverRfAnalyze(h));
    ok!(hipsolverRfRefactor(h));
    let mut report = 9;
    ok!(hipsolverRfGetNumericBoostReport(h, &mut report));
    assert_eq!(report, HIPSOLVERRF_NUMERIC_BOOST_NOT_USED);
    let (dp, dq) = (Dev::new(&p), Dev::new(&q));
    rf_solve(h, &a, &dp, &dq, 1, "hipsolverRfSolve");
    rf_solve(h, &a, &dp, &dq, 3, "hipsolverRfSolve of 3 right-hand sides");

    // The factors: bundled (L - I + U, on the device and the host) and split (on the host).
    let (mut nnz_m, mut mp, mut mi, mut mx) = (0, null_mut(), null_mut(), null_mut());
    ok!(hipsolverRfAccessBundledFactorsDevice(h, &mut nnz_m, &mut mp, &mut mi, &mut mx));
    assert_eq!(nnz_m, nnz_l + nnz_u - ni);
    assert!(!mp.is_null() && !mi.is_null() && !mx.is_null());
    let (mut nnz_m, mut mp, mut mi, mut mx) = (0, null_mut(), null_mut(), null_mut());
    ok!(hipsolverRfExtractBundledFactorsHost(h, &mut nnz_m, &mut mp, &mut mi, &mut mx));
    assert_eq!(nnz_m, nnz_l + nnz_u - ni);
    // SAFETY: cuSOLVER's host copies (`nnz_m` entries), freed below.
    let bundled = unsafe { std::slice::from_raw_parts(mx, nnz_m as usize) }.to_vec();
    for x in [mp.cast::<c_void>(), mi.cast(), mx.cast()] {
        unsafe { free(x) };
    }
    let (mut nl, mut lp, mut li, mut lx, mut nu, mut up, mut ui, mut ux) =
        (0, null_mut(), null_mut(), null_mut(), 0, null_mut(), null_mut(), null_mut());
    ok!(hipsolverRfExtractSplitFactorsHost(h, &mut nl, &mut lp, &mut li, &mut lx, &mut nu, &mut up, &mut ui, &mut ux));
    assert_eq!((nl, nu), (nnz_l, nnz_u));
    // SAFETY: as above.
    let (lvals, uvals) = unsafe {
        (std::slice::from_raw_parts(lx, nl as usize).to_vec(), std::slice::from_raw_parts(ux, nu as usize).to_vec())
    };
    for x in [lp.cast::<c_void>(), li.cast(), lx.cast(), up.cast(), ui.cast(), ux.cast()] {
        unsafe { free(x) };
    }
    let close = |x: &[f64], y: &[f64]| x.iter().zip(y).all(|(a, b)| (a - b).abs() < 1e-10);
    assert!(close(&uvals, &reals(&u.vals)), "U {uvals:?} != {:?}", reals(&u.vals));
    assert!(close(&lvals, &reals(&l.vals)), "L {lvals:?} != {:?}", reals(&l.vals));
    assert_eq!(bundled.len(), nnz_m as usize);

    // New values, the same pattern and pivoting: reset, refactor, solve.
    let mut a2 = a.clone();
    for v in a2.v.iter_mut().filter(|v| **v != C::default()) {
        *v = *v * c(1.1, 0.0) + c(0.01, 0.0);
    }
    let m2 = csr(&a2, pattern(&a));
    let (dr, dc, dv) = (Dev::new(&m2.rows), Dev::new(&m2.cols), Dev::new(&reals(&m2.vals)));
    ok!(hipsolverRfResetValues(ni, nnz_a, dr.p(), dc.p(), dv.p(), dp.p(), dq.p(), h));
    ok!(hipsolverRfRefactor(h));
    rf_solve(h, &a2, &dp, &dq, 1, "hipsolverRfSolve after hipsolverRfResetValues");
    ok!(hipsolverRfDestroy(h));

    // Set up from device arrays.
    let mut h = null_mut();
    ok!(hipsolverRfCreate(&mut h));
    let dev = |v: &[c_int]| Dev::new(v);
    let (dar, dac, dav) = (dev(&m.rows), dev(&m.cols), Dev::new(&reals(&m.vals)));
    let (dlr, dlc, dlv) = (dev(&l.rows), dev(&l.cols), Dev::new(&reals(&l.vals)));
    let (dur, duc, duv) = (dev(&u.rows), dev(&u.cols), Dev::new(&reals(&u.vals)));
    ok!(hipsolverRfSetupDevice(
        ni,
        nnz_a,
        dar.p(),
        dac.p(),
        dav.p(),
        nnz_l,
        dlr.p(),
        dlc.p(),
        dlv.p(),
        nnz_u,
        dur.p(),
        duc.p(),
        duv.p(),
        dp.p(),
        dq.p(),
        h
    ));
    ok!(hipsolverRfAnalyze(h));
    ok!(hipsolverRfRefactor(h));
    rf_solve(h, &a, &dp, &dq, 2, "hipsolverRfSolve after hipsolverRfSetupDevice");
    ok!(hipsolverRfDestroy(h));
    assert_eq!(unsafe { hipsolverRfDestroy(null_mut()) }, HIPSOLVER_STATUS_INVALID_VALUE);
    assert_eq!(unsafe { hipsolverRfCreate(null_mut()) }, HIPSOLVER_STATUS_INVALID_VALUE);
}

#[test]
fn batched_refactorization() {
    if !cuda::context() {
        return;
    }
    let mut h = null_mut();
    if unsafe { hipsolverRfCreate(&mut h) } != HIPSOLVER_STATUS_SUCCESS {
        eprintln!("no cuSOLVER: skipped");
        return;
    }
    let (n, batch) = (6usize, 3usize);
    let a = sparse::<f64>(n, false, 31);
    let (l, u, p) = factors(&a);
    let m = csr(&a, pattern(&a));
    // The batch: the same pattern, values scaled per matrix (so the same pivoting serves).
    let mats: Vec<Mat> = (0..batch).map(|b| a.scale(1.0 + b as f64)).collect();
    let mut vals: Vec<Vec<f64>> = mats.iter().map(|x| reals(&csr(x, pattern(&a)).vals)).collect();
    let mut val_ptrs: Vec<*mut f64> = vals.iter_mut().map(|v| v.as_mut_ptr()).collect();
    let q: Vec<c_int> = (0..n as c_int).collect();
    let (mut ar, mut ac, mut lr, mut lc, mut ur, mut uc) =
        (m.rows.clone(), m.cols.clone(), l.rows.clone(), l.cols.clone(), u.rows.clone(), u.cols.clone());
    let (mut lv, mut uv, mut hp, mut hq) = (reals(&l.vals), reals(&u.vals), p.clone(), q.clone());
    let (ni, bi, nnz_a) = (n as c_int, batch as c_int, m.vals.len() as c_int);
    ok!(hipsolverRfBatchSetupHost(
        bi,
        ni,
        nnz_a,
        ar.as_mut_ptr(),
        ac.as_mut_ptr(),
        val_ptrs.as_mut_ptr(),
        lv.len() as c_int,
        lr.as_mut_ptr(),
        lc.as_mut_ptr(),
        lv.as_mut_ptr(),
        uv.len() as c_int,
        ur.as_mut_ptr(),
        uc.as_mut_ptr(),
        uv.as_mut_ptr(),
        hp.as_mut_ptr(),
        hq.as_mut_ptr(),
        h
    ));
    ok!(hipsolverRfBatchAnalyze(h));
    ok!(hipsolverRfBatchRefactor(h));
    let mut position = vec![7; batch];
    ok!(hipsolverRfBatchZeroPivot(h, position.as_mut_ptr()));
    assert_eq!(position, vec![-1; batch]);
    let (dp, dq) = (Dev::new(&p), Dev::new(&q));
    let solve = |mats: &[Mat], nrhs: usize, what: &str| {
        let ld = n + 2;
        let bs: Vec<Mat> = (0..batch).map(|b| Mat::random::<f64>(n, nrhs, 40 + b as u32)).collect();
        let xs: Vec<Dev<f64>> = bs.iter().map(|b| Dev::new(&b.to::<f64>(ld))).collect();
        let mut ptrs: Vec<*mut f64> = xs.iter().map(|x| x.p()).collect();
        let temp = Dev::<f64>::zeros(2 * n * batch * nrhs);
        ok!(hipsolverRfBatchSolve(
            h,
            dp.p(),
            dq.p(),
            nrhs as c_int,
            temp.p(),
            n as c_int,
            ptrs.as_mut_ptr(),
            ld as c_int
        ));
        for ((x, b), a) in xs.into_iter().zip(&bs).zip(mats) {
            assert_close(&a.mul(&Mat::from(&x.get(), n, nrhs, ld)), b, 1e-10, what);
        }
    };
    solve(&mats, 1, "hipsolverRfBatchSolve");
    solve(&mats, 2, "hipsolverRfBatchSolve of 2 right-hand sides");
    // New values on the device.
    let mats2: Vec<Mat> = (0..batch).map(|b| a.scale(2.0 + b as f64)).collect();
    let dvals: Vec<Dev<f64>> = mats2.iter().map(|x| Dev::new(&reals(&csr(x, pattern(&a)).vals))).collect();
    let mut dptrs: Vec<*mut f64> = dvals.iter().map(|v| v.p()).collect();
    let (dr, dc) = (Dev::new(&m.rows), Dev::new(&m.cols));
    ok!(hipsolverRfBatchResetValues(bi, ni, nnz_a, dr.p(), dc.p(), dptrs.as_mut_ptr(), dp.p(), dq.p(), h));
    ok!(hipsolverRfBatchRefactor(h));
    solve(&mats2, 1, "hipsolverRfBatchSolve after hipsolverRfBatchResetValues");
    ok!(hipsolverRfDestroy(h));

    // Zero pivots: diagonal matrices (L = I, U = A), the second with a zero at 2.
    let mut h = null_mut();
    ok!(hipsolverRfCreate(&mut h));
    assert_eq!(unsafe { hipsolverRfBatchAnalyze(h) }, HIPSOLVER_STATUS_INTERNAL_ERROR, "not set up");
    let n = 4;
    let mut ids: Vec<c_int> = (0..=n as c_int).collect();
    let mut cols: Vec<c_int> = (0..n as c_int).collect();
    let mut vals = [vec![1.0, 2.0, 3.0, 4.0], vec![1.0, 2.0, 0.0, 4.0]];
    let mut ptrs: Vec<*mut f64> = vals.iter_mut().map(|v| v.as_mut_ptr()).collect();
    let (mut ones, mut u) = (vec![1.0; n], vals[0].clone());
    let (mut p, mut q) = (cols.clone(), cols.clone());
    let ni = n as c_int;
    ok!(hipsolverRfBatchSetupHost(
        2,
        ni,
        ni,
        ids.as_mut_ptr(),
        cols.as_mut_ptr(),
        ptrs.as_mut_ptr(),
        ni,
        ids.as_mut_ptr(),
        cols.as_mut_ptr(),
        ones.as_mut_ptr(),
        ni,
        ids.as_mut_ptr(),
        cols.as_mut_ptr(),
        u.as_mut_ptr(),
        p.as_mut_ptr(),
        q.as_mut_ptr(),
        h
    ));
    ok!(hipsolverRfBatchAnalyze(h));
    ok!(hipsolverRfBatchRefactor(h));
    let mut position = [7; 2];
    assert_eq!(unsafe { hipsolverRfBatchZeroPivot(h, position.as_mut_ptr()) }, HIPSOLVER_STATUS_ZERO_PIVOT);
    assert_eq!(position, [-1, 2]);
    ok!(hipsolverRfDestroy(h));
}
