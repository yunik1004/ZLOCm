//! zlocm's rocSPARSE incomplete factorizations (csrilu0, csric0, bsrilu0, bsric0, csritilu0) against the CPU,
//! with their pivots, tolerances, numeric boosts and rocALUTION's sequence of analyses and solves on one info.
//! Each test fails when there is no CUDA device or no cuSPARSE.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/prec.rs"]
mod prec;
#[path = "common/sparse.rs"]
mod sparse;

use prec::*;
use sparse::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

const REUSE: u32 = rocsparse_analysis_policy_::rocsparse_analysis_policy_reuse;
const FORCE: u32 = rocsparse_analysis_policy_::rocsparse_analysis_policy_force;
const AUTO: u32 = rocsparse_solve_policy_::rocsparse_solve_policy_auto;

fn buffer(size: usize) -> *mut c_void {
    assert!(size > 0);
    dev(&vec![0u8; size]) as *mut c_void
}

fn free(ps: &[*mut c_void]) {
    for &p in ps {
        get(p as *mut u8, 0);
    }
}

/// rocALUTION's ILU(0) preconditioner: buffer sizes, the factorization's and both triangles' analyses on one info,
/// the factorization, its pivot, then L and U solves; against the CPU's factors and solves.
fn csrilu0<T: V>() {
    let Some(h) = setup() else { return };
    let n = 60;
    let a = Csr::<T>::random(n, n, 0.08, true, 31);
    let want = ilu0_ref(&a);
    let x: Vec<T> = Rng::new(32).values(n);
    for base in [0u32, 1] {
        let (bp, bi) = a.based(base as i32);
        let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
        let (d, dl, du, info) = (descr(base), tri_descr(base, false, true), tri_descr(base, true, false), info());
        let (ni, nnz) = (n as i32, a.nnz() as i32);
        let (mut s0, mut s1, mut s2) = (0usize, 0usize, 0usize);
        ok!(typed!(T, csrilu0_buffer_size(h, ni, nnz, d, dv, dp, di, info, &mut s0)));
        ok!(typed!(T, csrsv_buffer_size(h, OP_N, ni, nnz, dl, dv, dp, di, info, &mut s1)));
        ok!(typed!(T, csrsv_buffer_size(h, OP_N, ni, nnz, du, dv, dp, di, info, &mut s2)));
        let buf = buffer(s0.max(s1).max(s2));
        ok!(typed!(T, csrilu0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf)));
        ok!(typed!(T, csrsv_analysis(h, OP_N, ni, nnz, dl, dv, dp, di, info, REUSE, AUTO, buf)));
        ok!(typed!(T, csrsv_analysis(h, OP_N, ni, nnz, du, dv, dp, di, info, REUSE, AUTO, buf)));
        ok!(typed!(T, csrilu0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, -1));
        let lu = get(dv, a.nnz());
        close(&lu, &want, &format!("csrilu0 base {base}"));
        same(&lu, &ilu0_amd(&a, 0.0, None).0, &format!("csrilu0 base {base} as rocSPARSE"));
        // (LU)^-1 x by the two solves.
        let dv = dev(&lu);
        let (dx, dt, dy) = (dev(&x), dev(&vec![T::zero(); n]), dev(&vec![T::zero(); n]));
        let one = T::one();
        ok!(typed!(T, csrsv_solve(h, OP_N, ni, nnz, &one as *const T, dl, dv, dp, di, info, dx, dt, AUTO, buf)));
        ok!(typed!(T, csrsv_solve(h, OP_N, ni, nnz, &one as *const T, du, dv, dp, di, info, dt, dy, AUTO, buf)));
        let f = Csr { val: want.clone(), ..a.clone() }.dense();
        let t = tri_solve(&op_tri(&f, n, false, true, OP_N), n, &x);
        let y = tri_solve(&op_tri(&f, n, true, false, OP_N), n, &t);
        close(&get(dy, n), &y, "csrilu0 preconditioner solve");
        ok!(rocsparse_csrsv_clear(h, dl, info));
        ok!(rocsparse_csrsv_clear(h, du, info));
        ok!(rocsparse_csrilu0_clear(h, info));
        done(d, info);
        unsafe { (rocsparse_destroy_mat_descr(dl), rocsparse_destroy_mat_descr(du)) };
        free(&[dv.cast(), dp.cast(), di.cast(), dx.cast(), dt.cast(), buf]);
    }
}

#[test]
fn csrilu0_matches_the_cpu_and_rocalution_sequence() {
    each_type!(csrilu0);
}

/// A matrix whose row `zero` has a zero diagonal and no entries left of it (the factor keeps it zero) and whose
/// row `missing` lacks its diagonal.
fn with_pivots<T: V>(n: usize, zero: usize, missing: usize) -> Csr<T> {
    let a = Csr::<T>::random(n, n, 0.1, true, 33);
    let d = a.dense();
    let mut c = csr_of(&d, n, |i, j| d[i * n + j] != T::zero() && !(i == missing && j == i) && !(i == zero && j < i));
    let k = (c.ptr[zero] as usize..c.ptr[zero + 1] as usize).find(|&k| c.ind[k] as usize == zero).unwrap();
    c.val[k] = T::zero();
    c
}

/// The first row whose factored diagonal (`lu`) is at most `t` in absolute value.
fn first_singular<T: V>(a: &Csr<T>, lu: &[T], t: f64) -> i32 {
    (0..a.m)
        .find(|&i| {
            let k = (a.ptr[i] as usize..a.ptr[i + 1] as usize).find(|&k| a.ind[k] as usize == i).unwrap();
            lu[k].abs() <= t
        })
        .unwrap() as i32
}

/// `ilu0_rocsparse` in the precision of `T`.
fn ilu0_amd<T: V>(a: &Csr<T>, tol: f64, boost: Option<(f64, T)>) -> (Vec<T>, i32, i32) {
    match T::C {
        's' | 'c' => ilu0_rocsparse::<f32, T>(a, tol, boost),
        _ => ilu0_rocsparse::<f64, T>(a, tol, boost),
    }
}

/// `ic0_rocsparse` in the precision of `T`.
fn ic0_amd<T: V>(a: &Csr<T>, tol: f64) -> (Vec<T>, i32, i32) {
    match T::C {
        's' | 'c' => ic0_rocsparse::<f32, T>(a, tol),
        _ => ic0_rocsparse::<f64, T>(a, tol),
    }
}

fn csrilu0_pivots<T: V>() {
    let Some(h) = setup() else { return };
    let n = 30;
    for base in [0u32, 1] {
        let b = base as i32;
        let (d, info) = (descr(base), info());
        let buf = buffer(1024);
        // A missing diagonal: a zero pivot found by the analysis.
        let a = with_pivots::<T>(n, 20, 11);
        let (bp, bi) = a.based(b);
        let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
        let (ni, nnz) = (n as i32, a.nnz() as i32);
        ok!(typed!(T, csrilu0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf)));
        for mode in [HOST, DEVICE] {
            let got = pivot(h, mode, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
            assert_eq!(got, (rocsparse_status_zero_pivot, 11 + b));
        }
        free(&[dv.cast(), dp.cast(), di.cast()]);
        // A zero diagonal: found by the factorization.
        let a = with_pivots::<T>(n, 7, n);
        let (bp, bi) = a.based(b);
        let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
        let nnz = a.nnz() as i32;
        // The reuse policy would keep the first matrix's analysis, as rocSPARSE's does.
        ok!(typed!(T, csrilu0_analysis(h, ni, nnz, d, dv, dp, di, info, FORCE, AUTO, buf)));
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, -1));
        ok!(typed!(T, csrilu0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        for mode in [HOST, DEVICE] {
            let got = pivot(h, mode, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
            assert_eq!(got, (rocsparse_status_zero_pivot, 7 + b));
            let got = pivot(h, mode, |p| unsafe { rocsparse_csrilu0_singular_pivot(h, info, p) });
            assert_eq!(got, (rocsparse_status_success, 7 + b));
        }
        free(&[dv.cast()]);
        // A tolerance above row 3's pivot: a singular pivot, no zero pivot.
        let a = Csr::<T>::random(n, n, 0.1, true, 34);
        let lu = ilu0_ref(&a);
        let k3 = (a.ptr[3] as usize..a.ptr[4] as usize).find(|&k| a.ind[k] == 3).unwrap();
        let (bp, bi) = a.based(b);
        let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
        let nnz = a.nnz() as i32;
        ok!(rocsparse_csrilu0_set_tolerance(h, info, lu[k3].abs() * 1.0001));
        let mut t = 0.0;
        ok!(rocsparse_csrilu0_get_tolerance(h, info, &mut t));
        assert_eq!(t, lu[k3].abs() * 1.0001);
        // A new analysis: the factorization keeps the pivots it finds beside the analysis' (rocSPARSE resets them
        // there only).
        ok!(typed!(T, csrilu0_analysis(h, ni, nnz, d, dv, dp, di, info, FORCE, AUTO, buf)));
        ok!(typed!(T, csrilu0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        let (_, zp, sp) = ilu0_amd(&a, t, None);
        assert_eq!((zp, sp), (-1, first_singular(&a, &lu, t)));
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, -1));
        let got = pivot(h, DEVICE, |p| unsafe { rocsparse_csrilu0_singular_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, sp + b));
        assert_eq!(unsafe { rocsparse_csrilu0_set_tolerance(h, info, -1.0) }, rocsparse_status_invalid_value);
        done(d, info);
        free(&[dv.cast(), dp.cast(), di.cast(), buf]);
    }
}

#[test]
fn csrilu0_reports_zero_and_singular_pivots() {
    each_type!(csrilu0_pivots);
}

fn csrilu0_boost<T: V>() {
    let Some(h) = setup() else { return };
    let n = 30;
    let a = with_pivots::<T>(n, 9, n);
    let k9 = (a.ptr[9] as usize..a.ptr[10] as usize).find(|&k| a.ind[k] == 9).unwrap();
    let (dp, di) = (dev(&a.ptr), dev(&a.ind));
    let (d, info) = (descr(0), info());
    let buf = buffer(1024);
    let (ni, nnz) = (n as i32, a.nnz() as i32);
    let dv = dev(&a.val);
    ok!(typed!(T, csrilu0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf)));
    get(dv, 0);
    let boost = T::new(5.0, 0.0);
    let mut want = a.clone();
    want.val[k9] = boost;
    let want = ilu0_ref(&want);
    for (mode, double) in [(HOST, false), (DEVICE, false), (HOST, true)] {
        if double && !matches!(T::C, 's' | 'c') {
            continue;
        }
        let dv = dev(&a.val);
        pointer_mode(h, mode);
        let (tol64, tol32) = (1e-3f64, 1e-3f32);
        let (dt64, dt32, db) = (dev(&[tol64]), dev(&[tol32]), dev(&[boost]));
        let (t64, t32, bv) = if mode == DEVICE {
            (dt64 as *const f64, dt32 as *const f32, db as *const T)
        } else {
            (&tol64 as *const f64, &tol32 as *const f32, &boost as *const T)
        };
        if double {
            let s = match T::C {
                's' => unsafe { rocsparse_dscsrilu0_numeric_boost(h, info, 1, t64, bv.cast()) },
                _ => unsafe { rocsparse_dccsrilu0_numeric_boost(h, info, 1, t64, bv.cast()) },
            };
            assert_eq!(s, rocsparse_status_success);
        } else if matches!(T::C, 's' | 'c') {
            ok!(typed!(T, csrilu0_numeric_boost(h, info, 1, t32, bv)));
        } else {
            ok!(typed!(T, csrilu0_numeric_boost(h, info, 1, t64, bv)));
        }
        // The boost is read at the factorization, in its pointer mode, as rocSPARSE reads it.
        ok!(typed!(T, csrilu0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        pointer_mode(h, HOST);
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, -1), "boosted");
        let what = format!("csrilu0 boost mode {mode} double {double}");
        let got = get(dv, a.nnz());
        close(&got, &want, &what);
        let bt = if double || !matches!(T::C, 's' | 'c') { tol64 } else { tol32 as f64 };
        same(&got, &ilu0_amd(&a, 0.0, Some((bt, boost))).0, &what);
        free(&[dt64.cast(), dt32.cast(), db.cast()]);
    }
    // Disabled: the zero pivot is back.
    ok!(typed!(T, csrilu0_numeric_boost(h, info, 0, null::<f64>(), null::<T>())));
    let dv = dev(&a.val);
    ok!(typed!(T, csrilu0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 9));
    done(d, info);
    free(&[dv.cast(), dp.cast(), di.cast(), buf]);
}

#[test]
fn csrilu0_numeric_boost_replaces_small_pivots() {
    each_type!(csrilu0_boost);
}

fn csric0<T: V>() {
    let Some(h) = setup() else { return };
    let n = 50;
    let dense = hpd::<T>(n, 0.1, 41);
    let a = csr_of(&dense, n, |i, j| dense[i * n + j] != T::zero());
    let want = ic0_ref(&a);
    for base in [0u32, 1] {
        let b = base as i32;
        let (bp, bi) = a.based(b);
        let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
        let (d, info) = (descr(base), info());
        let (ni, nnz) = (n as i32, a.nnz() as i32);
        let mut size = 0;
        ok!(typed!(T, csric0_buffer_size(h, ni, nnz, d, dv, dp, di, info, &mut size)));
        let buf = buffer(size);
        ok!(typed!(T, csric0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf)));
        ok!(typed!(T, csric0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        let got = pivot(h, DEVICE, |p| unsafe { rocsparse_csric0_zero_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, -1));
        let got = get(dv, a.nnz());
        // rocSPARSE sums L_ck conj(L_ik), the conjugate of the textbook's sum: equal for real values.
        if !T::COMPLEX {
            close(&got, &want, &format!("csric0 base {base}"));
        }
        same(&got, &ic0_amd(&a, 0.0).0, &format!("csric0 base {base} as rocSPARSE"));
        // A tolerance above row 0's factor: a singular pivot there (L_00 = sqrt(a_00)).
        let l00 = dense[0].re().sqrt();
        ok!(rocsparse_csric0_set_tolerance(h, info, l00 * 1.0001));
        let mut t = 0.0;
        ok!(rocsparse_csric0_get_tolerance(h, info, &mut t));
        assert_eq!(t, l00 * 1.0001);
        let dv = dev(&a.val);
        ok!(typed!(T, csric0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csric0_singular_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, b));
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csric0_zero_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, -1));
        assert_eq!(unsafe { rocsparse_csric0_set_tolerance(h, info, -0.5) }, rocsparse_status_invalid_value);
        ok!(rocsparse_csric0_clear(h, info));
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csric0_singular_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, -1), "cleared");
        done(d, info);
        free(&[dv.cast(), dp.cast(), di.cast(), buf]);
    }
}

#[test]
fn csric0_matches_the_cpu() {
    each_type!(csric0);
}

#[test]
fn csric0_reports_zero_pivots() {
    let Some(h) = setup() else { return };
    let n = 12;
    let mut dense = hpd::<f64>(n, 0.2, 42);
    for j in 0..n {
        if j != 4 {
            (dense[4 * n + j], dense[j * n + 4]) = (0.0, 0.0);
        }
    }
    dense[4 * n + 4] = 0.0;
    // Row 4 holds only its zero diagonal; row 8 lacks its diagonal.
    let a = csr_of(&dense, n, |i, j| (i == j && i == 4) || (dense[i * n + j] != 0.0 && !(i == 8 && j == 8)));
    let (dv, dp, di) = (dev(&a.val), dev(&a.ptr), dev(&a.ind));
    let (d, info) = (descr(0), info());
    let buf = buffer(1024);
    let (ni, nnz) = (n as i32, a.nnz() as i32);
    ok!(rocsparse_dcsric0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_csric0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 8));
    ok!(rocsparse_dcsric0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf));
    let got = pivot(h, DEVICE, |p| unsafe { rocsparse_csric0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 4));
    done(d, info);
    free(&[dv.cast(), dp.cast(), di.cast(), buf]);
}

/// csric0 and its pivots on `a` (0-based) in both bases and pointer modes, against rocSPARSE's kernels emulated on
/// the CPU, bit for bit, with singular tolerance `tol`.
fn ic0_case<T: V>(h: rocsparse_handle, a: &Csr<T>, tol: f64, what: &str) {
    let (want, zp, sp) = ic0_amd(a, tol);
    for (base, mode) in [(0u32, HOST), (1, DEVICE)] {
        let b = base as i32;
        let (bp, bi) = a.based(b);
        let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
        let (d, info) = (descr(base), info());
        let (ni, nnz) = (a.m as i32, a.nnz() as i32);
        let mut size = 0;
        ok!(typed!(T, csric0_buffer_size(h, ni, nnz, d, dv, dp, di, info, &mut size)));
        let buf = buffer(size);
        ok!(rocsparse_csric0_set_tolerance(h, info, tol));
        ok!(typed!(T, csric0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf)));
        ok!(typed!(T, csric0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        same(&get(dv, a.nnz()), &want, &format!("{what} base {base}"));
        let status = if zp == -1 { rocsparse_status_success } else { rocsparse_status_zero_pivot };
        let at = |p: i32| if p == -1 { -1 } else { p + b };
        let got = pivot(h, mode, |p| unsafe { rocsparse_csric0_zero_pivot(h, info, p) });
        assert_eq!(got, (status, at(zp)), "{what} base {base}: zero pivot");
        let got = pivot(h, mode, |p| unsafe { rocsparse_csric0_singular_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, at(sp)), "{what} base {base}: singular pivot");
        done(d, info);
        free(&[dp.cast(), di.cast(), buf]);
    }
}

/// The lower and upper pattern of a dense row-major n x n matrix (its non-zero entries).
fn nonzeros<T: V>(d: &[T], n: usize) -> Csr<T> {
    csr_of(d, n, |i, j| d[i * n + j] != T::zero())
}

fn csric0_indefinite<T: V>() {
    let Some(h) = setup() else { return };
    // Hermitian, indefinite: negative diagonals give negative pivots, whose absolute value rocSPARSE takes.
    let n = 40;
    let mut dense = hpd::<T>(n, 0.15, 61);
    for i in (0..n).step_by(3) {
        dense[i * n + i] = T::new(-dense[i * n + i].re(), 0.0);
    }
    let a = nonzeros(&dense, n);
    ic0_case(h, &a, 0.0, "indefinite");
    ic0_case(h, &a, 0.5, "indefinite with a tolerance");
    // An exact zero: L_11 = sqrt(1 - (2 / 2)^2) = 0, the zero pivot; row 2, reading L_11, stops there.
    let d5 = [
        [4.0, 2.0, 0.0, 0.0, 1.0],
        [2.0, 2.0, 1.0, 0.0, 0.0],
        [0.0, 1.0, 5.0, 1.0, 0.0],
        [0.0, 0.0, 1.0, 3.0, 1.0],
        [1.0, 0.0, 0.0, 1.0, 6.0],
    ];
    let mut d: Vec<T> = d5.iter().flatten().map(|&v| T::new(v, 0.0)).collect();
    d[5 + 1] = T::new(1.0, 0.0);
    let a = nonzeros(&d, 5);
    ic0_case(h, &a, 0.0, "zero pivot");
    // A row without diagonal (row 3) that row 4 reads: rocSPARSE reads the entry left of row 4's diagonal in its
    // place, and the entries from row 3's start to it.
    dense[4 * n + 3] = T::new(0.5, 0.0);
    dense[3 * n + 4] = T::new(0.5, 0.0);
    let keep = |i: usize, j: usize| {
        dense[i * n + j] != T::zero() && !(i == 3 && j == 3) && !(j == 3 && i > 4) && !(i == 3 && j > 4)
    };
    let a = csr_of(&dense, n, keep);
    ic0_case(h, &a, 0.0, "missing diagonal");
    // Rows 4 and 9 read row 3, which has no diagonal: the entries from row 3's start to the one left of row 9's
    // diagonal span rows 4 to 8, read as they are once factored (rocSPARSE 7.2.4 reads them while they may still be
    // factored).
    dense[9 * n + 3] = T::new(0.25, 0.0);
    dense[3 * n + 9] = T::new(0.25, 0.0);
    let keep = |i: usize, j: usize| {
        let far = |x: usize| x > 4 && x != 9;
        dense[i * n + j] != T::zero() && !(i == 3 && j == 3) && !(j == 3 && far(i)) && !(i == 3 && far(j))
    };
    let a = csr_of(&dense, n, keep);
    ic0_case(h, &a, 0.0, "missing diagonal read by a later row");
}

#[test]
fn csric0_indefinite_matches_rocsparse() {
    each_type!(csric0_indefinite);
}

#[test]
fn csric0_long_rows_match_rocsparse() {
    // Rows of more than 1024 entries: rocSPARSE's binary-search kernel, which also checks the diagonals it reads.
    let Some(h) = setup() else { return };
    let n = 1100;
    let mut dense = vec![0.0f64; n * n];
    let mut r = Rng::new(62);
    for i in 0..n {
        dense[i * n + i] = if i % 5 == 0 { -3.0 } else { 3.0 + r.next() };
    }
    for j in 0..n - 1 {
        let v = r.next() * 0.1;
        (dense[(n - 1) * n + j], dense[j * n + n - 1]) = (v, v);
    }
    for i in 1..n {
        let v = r.next() * 0.5;
        (dense[i * n + i - 1], dense[(i - 1) * n + i]) = (v, v);
    }
    let a = nonzeros(&dense, n);
    ic0_case(h, &a, 0.0, "long rows");
    ic0_case(h, &a, 2.0, "long rows with a tolerance");
}

fn csrilu0_rocsparse<T: V>() {
    let Some(h) = setup() else { return };
    // A zero U_cc ends the rows reading it; rocSPARSE reports nothing for them.
    let n = 30;
    let a = with_pivots::<T>(n, 7, 11);
    for tol in [0.0, 0.3] {
        let (want, zp, sp) = ilu0_amd(&a, tol, None);
        let (dv, dp, di) = (dev(&a.val), dev(&a.ptr), dev(&a.ind));
        let (d, info) = (descr(0), info());
        let (ni, nnz) = (n as i32, a.nnz() as i32);
        let buf = buffer(1024);
        ok!(rocsparse_csrilu0_set_tolerance(h, info, tol));
        ok!(typed!(T, csrilu0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf)));
        ok!(typed!(T, csrilu0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        same(&get(dv, a.nnz()), &want, &format!("csrilu0 tol {tol}"));
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
        assert_eq!(got.1, zp);
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_singular_pivot(h, info, p) });
        assert_eq!(got.1, sp);
        done(d, info);
        free(&[dp.cast(), di.cast(), buf]);
    }
}

#[test]
fn csrilu0_matches_rocsparse() {
    each_type!(csrilu0_rocsparse);
}

/// rocSPARSE's bsrilu0 or bsric0 on the CPU (`prec`) in T's precision.
fn bsr_amd<T: V>(a: &BsrRef<T>, ic0: bool, boost: Option<(f64, T)>) -> (Vec<T>, i32) {
    match (T::C, ic0) {
        ('s' | 'c', true) => bsric0_rocsparse::<f32, T>(a),
        (_, true) => bsric0_rocsparse::<f64, T>(a),
        ('s' | 'c', false) => bsrilu0_rocsparse::<f32, T>(a, boost),
        _ => bsrilu0_rocsparse::<f64, T>(a, boost),
    }
}

/// bsrilu0 or bsric0 (`ic0`) of the BSR arrays with base `base`, from a fresh analysis with the reported buffer:
/// the factored values and the zero pivot as rocsparse_*_zero_pivot reports it.
fn bsr_factor<T: V>(h: rocsparse_handle, a: &BsrRef<T>, base: u32, ic0: bool) -> (Vec<T>, (u32, i32)) {
    let bp: Vec<i32> = a.ptr.iter().map(|p| p + base as i32).collect();
    let bi: Vec<i32> = a.ind.iter().map(|p| p + base as i32).collect();
    let (dp, di, dv) = (dev(&bp), dev(&bi), dev(a.val));
    let (mbi, nnzb, bsi, dir) = (a.mb as i32, a.ind.len() as i32, a.bs as i32, a.column as u32);
    let (d, info) = (descr(base), info());
    let mut size = 0;
    if ic0 {
        ok!(typed!(T, bsric0_buffer_size(h, dir, mbi, nnzb, d, dv, dp, di, bsi, info, &mut size)));
    } else {
        ok!(typed!(T, bsrilu0_buffer_size(h, dir, mbi, nnzb, d, dv, dp, di, bsi, info, &mut size)));
    }
    let buf = buffer(size);
    if ic0 {
        ok!(typed!(T, bsric0_analysis(h, dir, mbi, nnzb, d, dv, dp, di, bsi, info, REUSE, AUTO, buf)));
        ok!(typed!(T, bsric0(h, dir, mbi, nnzb, d, dv, dp, di, bsi, info, AUTO, buf)));
    } else {
        ok!(typed!(T, bsrilu0_analysis(h, dir, mbi, nnzb, d, dv, dp, di, bsi, info, REUSE, AUTO, buf)));
        ok!(typed!(T, bsrilu0(h, dir, mbi, nnzb, d, dv, dp, di, bsi, info, AUTO, buf)));
    }
    let piv = pivot(h, HOST, |p| unsafe {
        if ic0 { rocsparse_bsric0_zero_pivot(h, info, p) } else { rocsparse_bsrilu0_zero_pivot(h, info, p) }
    });
    if ic0 {
        ok!(rocsparse_bsric0_clear(h, info));
    } else {
        ok!(rocsparse_bsrilu0_clear(h, info));
    }
    done(d, info);
    let out = get(dv, a.val.len());
    free(&[buf, dp.cast(), di.cast()]);
    (out, piv)
}

fn bsr_factors<T: V>() {
    let Some(h) = setup() else { return };
    // Each of the kernels gfx950 runs: blocks of up to 8, of 9 to 32 (sums by block), and larger.
    for (mb, bs, column) in [(10, 1, false), (8, 3, false), (6, 2, true), (5, 12, true), (4, 20, false), (3, 34, true)]
    {
        let n = mb * bs;
        // A block pattern, symmetric, with dense blocks of a Hermitian positive definite matrix.
        let mut r = Rng::new(51);
        let mut on = vec![false; mb * mb];
        for bi in 0..mb {
            on[bi * mb + bi] = true;
            for bj in 0..bi {
                // Dense enough for rows to share several blocks left of the diagonal.
                let v = (r.next() + 1.0) / 2.0 < 0.7;
                (on[bi * mb + bj], on[bj * mb + bi]) = (v, v);
            }
        }
        let mut dense = hpd::<T>(n, 1.0, 52);
        for i in 0..n {
            for j in 0..n {
                if !on[(i / bs) * mb + j / bs] {
                    dense[i * n + j] = T::zero();
                }
            }
        }
        let (ptr, ind, val) = bsr_of(&dense, mb, bs, column, |bi, bj| on[bi * mb + bj]);
        let a = BsrRef { mb, bs, column, ptr: &ptr, ind: &ind, val: &val };
        for base in [0u32, 1] {
            for ic0 in [false, true] {
                let what = format!("{} bs {bs} column {column} base {base}", if ic0 { "bsric0" } else { "bsrilu0" });
                let (got, piv) = bsr_factor(h, &a, base, ic0);
                let (want, p) = bsr_amd(&a, ic0, None);
                assert_eq!(piv, (rocsparse_status_success, -1), "{what}");
                assert_eq!(p, -1, "{what}");
                same(&got, &want, &what);
            }
        }
    }
}

#[test]
fn bsrilu0_and_bsric0_match_the_cpu() {
    each_type!(bsr_factors);
}

#[test]
fn bsrilu0_reports_zero_pivots_and_boosts() {
    let Some(h) = setup() else { return };
    let (mb, bs) = (5, 2);
    let n = mb * bs;
    // Block-diagonal plus a first block column: block row 3's diagonal block has a zero diagonal value.
    let mut dense = hpd::<f64>(n, 0.0, 53);
    for i in 2..n {
        dense[i * n] = 0.5;
    }
    dense[7 * n + 7] = 0.0;
    dense[7 * n] = 0.0;
    dense[7 * n + 6] = 0.0;
    dense[6 * n + 7] = 0.0;
    let keep = |bi: usize, bj: usize| bi == bj || bj == 0;
    let (ptr, ind, val) = bsr_of(&dense, mb, bs, false, keep);
    let (dv, dp, di) = (dev(&val), dev(&ptr), dev(&ind));
    let (d, info) = (descr(0), info());
    let nnzb = ind.len() as i32;
    let mut size = 0;
    ok!(rocsparse_dbsrilu0_buffer_size(h, 0, mb as i32, nnzb, d, dv, dp, di, bs as i32, info, &mut size));
    let buf = buffer(size);
    ok!(rocsparse_dbsrilu0_analysis(h, 0, mb as i32, nnzb, d, dv, dp, di, bs as i32, info, REUSE, AUTO, buf));
    ok!(rocsparse_dbsrilu0(h, 0, mb as i32, nnzb, d, dv, dp, di, bs as i32, info, AUTO, buf));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_bsrilu0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 3));
    let a = BsrRef { mb, bs, column: false, ptr: &ptr, ind: &ind, val: &val };
    let (want, p) = bsrilu0_rocsparse::<f64, f64>(&a, None);
    assert_eq!(p, 3);
    same(&get(dv, val.len()), &want, "bsrilu0 with a zero pivot");
    // Boosted: the zero becomes 2 (the pivot the analysis reset stays until the next analysis).
    let dv = dev(&val);
    ok!(rocsparse_dbsrilu0_numeric_boost(h, info, 1, &1e-6, &2.0));
    ok!(rocsparse_dbsrilu0(h, 0, mb as i32, nnzb, d, dv, dp, di, bs as i32, info, AUTO, buf));
    let got = pivot(h, DEVICE, |p| unsafe { rocsparse_bsrilu0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 3));
    let out = get(dv, val.len());
    let (want, p) = bsrilu0_rocsparse::<f64, f64>(&a, Some((1e-6, 2.0)));
    assert_eq!(p, -1);
    same(&out, &want, "bsrilu0 boosted");
    assert_eq!(bsr_dense(&ptr, &ind, &out, mb, bs, false)[7 * n + 7], 2.0);
    ok!(rocsparse_dbsrilu0_analysis(h, 0, mb as i32, nnzb, d, dv, dp, di, bs as i32, info, FORCE, AUTO, buf));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_bsrilu0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_success, -1), "the analysis resets the pivot");
    // In device pointer mode the boost is read on the device when the factorization runs: a value written after
    // the boost was set is the one used.
    let dv = dev(&val);
    let (tol, bv) = (dev(&[1e-6f64]), dev(&[2.0f64]));
    ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_device));
    ok!(rocsparse_dbsrilu0_numeric_boost(h, info, 1, tol, bv));
    let d3 = zlocm_cuda::driver().unwrap();
    let three = 3.0f64;
    assert_eq!(unsafe { (d3.cuMemcpy)(bv as u64, &three as *const f64 as u64, 8) }, zlocm_cuda::CUDA_SUCCESS);
    ok!(rocsparse_dbsrilu0(h, 0, mb as i32, nnzb, d, dv, dp, di, bs as i32, info, AUTO, buf));
    ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_host));
    let out = bsr_dense(&ptr, &ind, &get(dv, val.len()), mb, bs, false);
    assert_eq!(out[7 * n + 7], 3.0);
    free(&[tol.cast(), bv.cast()]);
    done(d, info);
    free(&[dp.cast(), di.cast(), buf]);
}

const ITL_STOP: i32 = 2;
const ITL_CORR: i32 = 4;
const ITL_RESID: i32 = 8;
const ITL_HIST: i32 = 16;
const ITL_COO: i32 = 32;
const ITL_DEFAULT: u32 = rocsparse_itilu0_alg_::rocsparse_itilu0_alg_default;
const ITL_INPLACE: u32 = rocsparse_itilu0_alg_::rocsparse_itilu0_alg_async_inplace;
const ITL_ASYNC: u32 = rocsparse_itilu0_alg_::rocsparse_itilu0_alg_async_split;
const ITL_SYNC: u32 = rocsparse_itilu0_alg_::rocsparse_itilu0_alg_sync_split;
const ITL_FUSION: u32 = rocsparse_itilu0_alg_::rocsparse_itilu0_alg_sync_split_fusion;

fn datatype<T: V>() -> rocsparse_datatype {
    match T::C {
        's' => rocsparse_datatype_::rocsparse_datatype_f32_r,
        'd' => rocsparse_datatype_::rocsparse_datatype_f64_r,
        'c' => rocsparse_datatype_::rocsparse_datatype_f32_c,
        _ => rocsparse_datatype_::rocsparse_datatype_f64_c,
    }
}

/// What one csritilu0 run gives: its status, `*nmaxiter` after it, the factors and the histories (correction,
/// residual) of the iterations it recorded.
struct Itl<T> {
    status: rocsparse_status,
    iters: i32,
    lu: Vec<T>,
    corr: Vec<f64>,
    resid: Vec<f64>,
}

/// csritilu0 on the device from the guess `init`: buffer size, preprocess, compute (compute_ex with `nfree`) and,
/// with the history option, the history.
#[allow(clippy::too_many_arguments)]
fn itl_run<T: V>(
    h: rocsparse_handle,
    a: &Csr<T>,
    base: u32,
    alg: u32,
    options: i32,
    maxiter: i32,
    nfree: Option<i32>,
    tol: f64,
    init: &[T],
) -> Itl<T> {
    let (bp, bi) = a.based(base as i32);
    let (dv, dp, di, ilu) = (dev(&a.val), dev(&bp), dev(&bi), dev(init));
    let (ni, nnz, dt) = (a.m as i32, a.nnz() as i32, datatype::<T>());
    let mut size = 0;
    ok!(rocsparse_csritilu0_buffer_size(h, alg, options, maxiter, ni, nnz, dp, di, base, dt, &mut size));
    let buf = buffer(size);
    ok!(rocsparse_csritilu0_preprocess(h, alg, options, maxiter, ni, nnz, dp, di, base, dt, size, buf));
    let mut iters = maxiter;
    let status = match nfree {
        Some(f) => typed!(
            T,
            csritilu0_compute_ex(h, alg, options, &mut iters, f, tol, ni, nnz, dp, di, dv, ilu, base, size, buf)
        ),
        None => {
            typed!(T, csritilu0_compute(h, alg, options, &mut iters, tol, ni, nnz, dp, di, dv, ilu, base, size, buf))
        }
    };
    let (mut corr, mut resid) = (vec![], vec![]);
    if options & ITL_HIST != 0 && status == rocsparse_status_success {
        let (mut niter, n) = (-1, 2 * maxiter as usize);
        let hist: Vec<f64> = if matches!(T::C, 's' | 'c') {
            let mut v = vec![0f32; n];
            ok!(typed!(T, csritilu0_history(h, alg, &mut niter, v.as_mut_ptr(), size, buf)));
            v.iter().map(|x| *x as f64).collect()
        } else {
            let mut v = vec![0f64; n];
            ok!(typed!(T, csritilu0_history(h, alg, &mut niter, v.as_mut_ptr(), size, buf)));
            v
        };
        assert_eq!(niter, iters, "the history's iterations");
        let k = niter as usize;
        (corr, resid) = (hist[..k].to_vec(), hist[k..2 * k].to_vec());
    }
    let lu = get(ilu, a.nnz());
    free(&[dv.cast(), dp.cast(), di.cast(), buf]);
    Itl { status, iters, lu, corr, resid }
}

/// The positions of a matrix's entries, by row and column.
fn positions<T: V>(a: &Csr<T>) -> Vec<Option<usize>> {
    let mut pos = vec![None; a.m * a.n];
    for i in 0..a.m {
        for k in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            pos[i * a.n + a.ind[k] as usize] = Some(k);
        }
    }
    pos
}

/// sum_{c < min(i, j)} l_ic u_cj of the factors `x` on A's pattern.
fn itl_dot<T: V>(a: &Csr<T>, pos: &[Option<usize>], x: &[T], i: usize, j: usize) -> T {
    let mut s = T::zero();
    for k in a.ptr[i] as usize..a.ptr[i + 1] as usize {
        let c = a.ind[k] as usize;
        if c >= i.min(j) {
            continue;
        }
        if let Some(q) = pos[c * a.n + j] {
            s = s.add(x[k].mul(x[q]));
        }
    }
    s
}

/// max |A - LU| over A's pattern, of the factors `x` (L unit lower, U upper), skipping values not finite.
fn itl_resid<T: V>(a: &Csr<T>, pos: &[Option<usize>], x: &[T]) -> f64 {
    let mut r = 0f64;
    for i in 0..a.m {
        for k in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            let j = a.ind[k] as usize;
            let mut s = itl_dot(a, pos, x, i, j);
            let d = x[pos[j * a.n + j].unwrap()];
            s = if i > j { s.add(x[k].mul(d)) } else { s.add(x[k]) };
            let e = a.val[k].sub(s).abs();
            if e.is_finite() {
                r = r.max(e);
            }
        }
    }
    r
}

/// One Jacobi sweep from `x` into `next` (an entry not finite left as it was); `guard`: an L entry over a zero
/// pivot becomes 0. Returns max |next - x| over the entries stored.
fn itl_sweep<T: V>(a: &Csr<T>, pos: &[Option<usize>], x: &[T], next: &mut [T], guard: bool) -> f64 {
    let mut c = 0f64;
    for i in 0..a.m {
        for k in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            let j = a.ind[k] as usize;
            let mut s = a.val[k].sub(itl_dot(a, pos, x, i, j));
            if i > j {
                let d = x[pos[j * a.n + j].unwrap()];
                s = if guard && d.abs() == 0.0 { T::zero() } else { s.div(d) };
            }
            if s.abs().is_finite() {
                next[k] = s;
                c = c.max(x[k].sub(s).abs());
            }
        }
    }
    c
}

/// rocSPARSE's stopping check (csritilu0x_sync.cpp:1002-1043): `Some(false)` a zero pivot, `Some(true)` converged.
fn itl_stop<T: V>(v: f64, prev: f64, tol: f64, iter: i32, from: i32) -> Option<bool> {
    let inc = if T::EPS > 1e-6 { 1e-5 } else { 1e-15 };
    if v.is_nan() || v.is_infinite() {
        return Some(false);
    }
    if (v <= tol && iter >= from) || (iter > 3 && (v - prev).abs() <= inc * v && v <= tol * 10.0) {
        return Some(true);
    }
    None
}

/// sync_split on the CPU (rocsparse_csritilu0x_sync.cpp:688-1051) from A's values: per iteration `nfree` sweeps,
/// the residual of the current values, a sweep and its correction, both relative to max |A|. The factors returned
/// are rocSPARSE's: after an odd number of sweeps, the last but one.
fn sync_ref<T: V>(a: &Csr<T>, options: i32, maxiter: i32, nfree: i32, tol: f64) -> Itl<T> {
    let pos = positions(a);
    let na = a.val.iter().map(|v| v.abs()).fold(0.0, f64::max);
    let (mut x, mut next) = (a.val.clone(), a.val.clone());
    let (mut iters, mut sweeps, mut prev) = (maxiter, 0, 0.0);
    let (mut corr, mut resid, mut before) = (vec![], vec![], a.val.clone());
    for iter in 0..maxiter {
        for _ in 0..nfree {
            itl_sweep(a, &pos, &x, &mut next, false);
            std::mem::swap(&mut x, &mut next);
            sweeps += 1;
        }
        let r = itl_resid(a, &pos, &x) / na;
        before = x.clone();
        let c = itl_sweep(a, &pos, &x, &mut next, false) / na;
        std::mem::swap(&mut x, &mut next);
        sweeps += 1;
        let v = match (options & ITL_CORR != 0, options & ITL_RESID != 0) {
            (true, true) => r.max(c),
            (true, false) => c,
            (false, true) => r,
            _ => 0.0,
        };
        (corr, resid) = ([corr, vec![c]].concat(), [resid, vec![r]].concat());
        if let Some(done) = itl_stop::<T>(v, prev, tol, iter, 0).filter(|_| options & ITL_STOP != 0) {
            assert!(done, "sync_ref: zero pivot");
            iters = iter + 1;
            break;
        }
        prev = v;
    }
    let lu = if sweeps % 2 == 1 { before } else { x };
    Itl { status: 0, iters, lu, corr, resid }
}

/// sync_split_fusion on the CPU for one block of rows (rocsparse_csritilu0x_sync_fusion.cpp:34-350, 790-1177):
/// per iteration up to 32 sweeps, stopping once both norms of a sweep are within `tol`.
fn fused_ref<T: V>(a: &Csr<T>, maxiter: i32, tol: f64) -> Itl<T> {
    let pos = positions(a);
    let na = a.val.iter().map(|v| v.abs()).fold(0.0, f64::max);
    let (mut x, mut next) = (a.val.clone(), a.val.clone());
    let (mut iters, mut prev) = (maxiter, 0.0);
    let (mut corr, mut resid) = (vec![], vec![]);
    for iter in 0..maxiter {
        let (mut c, mut r) = (0.0, 0.0);
        for _ in 0..32 {
            r = itl_resid(a, &pos, &x) / na;
            c = itl_sweep(a, &pos, &x, &mut next, true) / na;
            x.clone_from(&next);
            if c <= tol && r <= tol {
                break;
            }
        }
        (corr, resid) = ([corr, vec![c]].concat(), [resid, vec![r]].concat());
        let v = r.max(c);
        if let Some(done) = itl_stop::<T>(v, prev, tol, iter, 1) {
            assert!(done, "fused_ref: zero pivot");
            iters = iter + 1;
            break;
        }
        prev = v;
    }
    Itl { status: 0, iters, lu: x, corr, resid }
}

/// Asserts that two histories agree to `T`'s precision.
#[track_caller]
fn same_history<T: V>(got: &[f64], want: &[f64], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() <= T::EPS * 10.0 * w.max(1e-3), "{what}[{i}]: got {g:e}, want {w:e}");
    }
}

/// The 5-point Laplacian of a `g` x `g` grid, its values perturbed (complex parts too): an ILU(0) whose
/// fixed-point sweeps converge over many iterations.
fn grid<T: V>(g: usize, seed: u64) -> Csr<T> {
    let (mut r, n) = (Rng::new(seed), g * g);
    let mut d = vec![T::zero(); n * n];
    let mut set = |i: usize, j: usize, v: f64| d[i * n + j] = T::new(v, 0.0).add(r.value::<T>().mul(T::new(0.1, 0.0)));
    for i in 0..n {
        let (x, y) = (i % g, i / g);
        set(i, i, 4.0);
        for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
            let (u, v) = (x as i64 + dx, y as i64 + dy);
            if (0..g as i64).contains(&u) && (0..g as i64).contains(&v) {
                set(i, (v as usize) * g + u as usize, -1.0);
            }
        }
    }
    csr_of(&d, n, |i, j| d[i * n + j] != T::zero())
}

/// sync_split and sync_split_fusion against rocSPARSE's schemes on the CPU: the same iterations, factors and
/// histories (compute, and compute_ex with free sweeps); without the stopping criterion sync_split returns the
/// values before its last sweep when it made an odd number of them.
fn csritilu0_sync<T: V>() {
    let Some(h) = setup() else { return };
    let a = grid::<T>(8, 61);
    let all = ITL_STOP | ITL_CORR | ITL_RESID | ITL_HIST;
    let (maxiter, tol) = (60, T::EPS);
    for base in [0u32, 1] {
        for nfree in [None, Some(0), Some(2)] {
            let got = itl_run(h, &a, base, ITL_SYNC, all, maxiter, nfree, tol, &a.val);
            let want = sync_ref(&a, all, maxiter, nfree.unwrap_or(0), tol);
            let what = format!("sync_split base {base} nfreeiter {nfree:?}");
            assert_eq!(got.status, rocsparse_status_success, "{what}");
            assert_eq!(got.iters, want.iters, "{what}: iterations");
            assert!(got.iters < maxiter, "{what}: converges");
            close(&got.lu, &want.lu, &what);
            close(&got.lu, &ilu0_ref(&a), &format!("{what} against ILU(0)"));
            same_history::<T>(&got.corr, &want.corr, &format!("{what} corrections"));
            same_history::<T>(&got.resid, &want.resid, &format!("{what} residuals"));
        }
        // Three sweeps without the stopping criterion: the values after the second.
        let got = itl_run(h, &a, base, ITL_SYNC, 0, 3, None, tol, &a.val);
        let want = sync_ref(&a, 0, 3, 0, tol);
        assert_eq!((got.status, got.iters), (rocsparse_status_success, 3));
        close(&got.lu, &want.lu, &format!("sync_split base {base}, 3 sweeps"));
        let got = itl_run(h, &a, base, ITL_FUSION, all, maxiter, None, tol, &a.val);
        let want = fused_ref(&a, maxiter, tol);
        let what = format!("sync_split_fusion base {base}");
        assert_eq!((got.status, got.iters), (rocsparse_status_success, want.iters), "{what}");
        close(&got.lu, &want.lu, &what);
        same_history::<T>(&got.corr, &want.corr, &format!("{what} corrections"));
        same_history::<T>(&got.resid, &want.resid, &format!("{what} residuals"));
    }
}

#[test]
fn csritilu0_sync_algorithms_match_rocsparse() {
    each_type!(csritilu0_sync);
}

/// The asynchronous algorithms (default, async_inplace, its COO form, async_split) converge to ILU(0), compute
/// and compute_ex alike, their residual histories falling to the tolerance; without the residual option the
/// in-place algorithm runs every sweep and records nothing.
fn csritilu0_async<T: V>() {
    let Some(h) = setup() else { return };
    let a = grid::<T>(8, 63);
    let want = ilu0_ref(&a);
    let options = ITL_STOP | ITL_RESID | ITL_HIST;
    let (maxiter, tol) = (200, T::EPS / 10.0);
    for base in [0u32, 1] {
        for (alg, extra) in [(ITL_DEFAULT, 0), (ITL_INPLACE, 0), (ITL_INPLACE, ITL_COO), (ITL_ASYNC, 0)] {
            for nfree in [None, Some(1)] {
                let got = itl_run(h, &a, base, alg, options | extra, maxiter, nfree, tol, &a.val);
                let what = format!("alg {alg} options {} base {base} nfreeiter {nfree:?}", options | extra);
                assert_eq!(got.status, rocsparse_status_success, "{what}");
                assert!(got.iters < maxiter, "{what}: converges in {}", got.iters);
                close(&got.lu, &want, &what);
                let k = got.resid.len();
                assert!(got.resid[k - 1] <= tol && got.resid[0] > tol, "{what}: residuals {:?}", got.resid);
            }
        }
        let got = itl_run(h, &a, base, ITL_INPLACE, 0, 60, Some(1), 0.0, &a.val);
        assert_eq!((got.status, got.iters), (rocsparse_status_success, 60));
        close(&got.lu, &want, &format!("async_inplace without norms base {base}"));
    }
}

#[test]
fn csritilu0_async_algorithms_converge_to_ilu0() {
    each_type!(csritilu0_async);
}

#[test]
fn csritilu0_checks() {
    let Some(h) = setup() else { return };
    let a = Csr::<f64>::random(6, 6, 0.3, true, 62);
    let (dp, di) = (dev(&a.ptr), dev(&a.ind));
    let dt = rocsparse_datatype_::rocsparse_datatype_f64_r;
    let nnz = a.nnz() as i32;
    let mut size = 0;
    let bs = |alg: u32, options: i32, maxiter: i32, m: i32, nnz: i32, dt: u32, size: &mut usize| unsafe {
        rocsparse_csritilu0_buffer_size(h, alg, options, maxiter, m, nnz, dp, di, 0, dt, size)
    };
    assert_eq!(bs(0, -1, 10, 6, nnz, dt, &mut size), rocsparse_status_invalid_value);
    assert_eq!(bs(0, 0, -1, 6, nnz, dt, &mut size), rocsparse_status_invalid_value);
    assert_eq!(bs(5, 0, 10, 6, nnz, dt, &mut size), rocsparse_status_invalid_value);
    assert_eq!(bs(0, 0, 10, -6, nnz, dt, &mut size), rocsparse_status_invalid_size);
    assert_eq!(bs(0, 0, 10, 6, nnz, 999, &mut size), rocsparse_status_invalid_value);
    let i32_r = rocsparse_datatype_::rocsparse_datatype_i32_r;
    for alg in [ITL_INPLACE, ITL_SYNC] {
        assert_eq!(bs(alg, 0, 10, 6, nnz, i32_r, &mut size), rocsparse_status_not_implemented);
    }
    assert_eq!(bs(0, 0, 10, 6, 0, dt, &mut size), rocsparse_status_zero_pivot);
    size = 1;
    ok!(bs(0, 0, 10, 0, 0, dt, &mut size));
    assert_eq!(size, 0);
    let s = unsafe { rocsparse_csritilu0_buffer_size(h, 0, 0, 10, 6, nnz, dp, di, 0, dt, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    // rocSPARSE's sizes: its layouts' headers (112 and 176 bytes), the parts, then the info (40 bytes in double
    // precision) and 10 norms per history.
    let a8 = |n: usize| n.div_ceil(8) * 8;
    let (m, z) = (6usize, a.nnz());
    let unnz: usize =
        (0..m).map(|i| (a.ptr[i]..a.ptr[i + 1]).filter(|&k| a.ind[k as usize] as usize > i).count()).sum();
    let all = ITL_STOP | ITL_CORR | ITL_RESID | ITL_HIST;
    for (options, logs) in [(0, 0), (all, 160), (ITL_RESID | ITL_HIST | ITL_COO, 80)] {
        let coo = if options & ITL_COO != 0 { a8(4 * z) } else { 0 };
        let inplace = 112 + a8(4 * m) + a8(4 * (m + 1)) + 2 * a8(4 * unnz) + coo + 40 + logs;
        let split = |next: usize| 176 + 8 * z + 8 + 8 * (m + 1) + 8 * z + (4 * (m + 1) + 4 * z).max(40 + logs + next);
        for (alg, want) in [
            (ITL_DEFAULT, inplace),
            (ITL_INPLACE, inplace),
            (ITL_ASYNC, split(0)),
            (ITL_SYNC, split(8 * z)),
            (ITL_FUSION, split(8 * z)),
        ] {
            ok!(bs(alg, options, 10, 6, nnz, dt, &mut size));
            assert_eq!(size, want, "buffer size of alg {alg} options {options}");
        }
    }
    ok!(bs(ITL_SYNC, all, 10, 6, nnz, dt, &mut size));
    let buf = buffer(size);
    // A missing diagonal: a zero pivot.
    let c = csr_of(&a.dense(), 6, |i, j| a.dense()[i * 6 + j] != 0.0 && !(i == 2 && j == 2));
    let (cp, ci) = (dev(&c.ptr), dev(&c.ind));
    for alg in [ITL_DEFAULT, ITL_INPLACE, ITL_ASYNC, ITL_SYNC, ITL_FUSION] {
        let s = unsafe { rocsparse_csritilu0_preprocess(h, alg, 0, 10, 6, c.nnz() as i32, cp, ci, 0, dt, size, buf) };
        assert_eq!(s, rocsparse_status_zero_pivot, "alg {alg}");
    }
    // compute's checks and quick returns.
    let (dv, ilu) = (dev(&a.val), dev(&a.val));
    let mut iters = 10;
    let compute = |alg: u32, options: i32, iters: *mut i32, tol: f64, m: i32, nnz: i32| unsafe {
        rocsparse_dcsritilu0_compute(h, alg, options, iters, tol, m, nnz, dp, di, dv, ilu, 0, size, buf)
    };
    ok!(compute(ITL_SYNC, 0, &mut iters, 0.0, 0, 0));
    assert_eq!(iters, 0);
    iters = 10;
    assert_eq!(compute(ITL_SYNC, 0, &mut iters, 0.0, 6, 0), rocsparse_status_zero_pivot);
    assert_eq!(iters, 0);
    assert_eq!(compute(ITL_SYNC, 0, &mut iters, -1.0, 6, nnz), rocsparse_status_invalid_value);
    assert_eq!(compute(ITL_SYNC, 0, null_mut(), 0.0, 6, nnz), rocsparse_status_invalid_pointer);
    assert_eq!(compute(9, 0, &mut iters, 0.0, 6, nnz), rocsparse_status_invalid_value);
    let s = unsafe {
        rocsparse_dcsritilu0_compute_ex(h, ITL_SYNC, 0, &mut iters, -1, 0.0, 6, nnz, dp, di, dv, ilu, 0, size, buf)
    };
    assert_eq!(s, rocsparse_status_invalid_size);
    // Without the history option the history is an internal error, its iterations reported.
    ok!(rocsparse_csritilu0_preprocess(h, ITL_SYNC, 0, 10, 6, nnz, dp, di, 0, dt, size, buf));
    iters = 7;
    ok!(compute(ITL_SYNC, 0, &mut iters, 0.0, 6, nnz));
    assert_eq!(iters, 7);
    let (mut niter, mut data) = (0, [0.0f64; 20]);
    let s = unsafe { rocsparse_dcsritilu0_history(h, ITL_SYNC, &mut niter, data.as_mut_ptr(), size, buf) };
    assert_eq!((s, niter), (rocsparse_status_internal_error, 7));
    let s = unsafe { rocsparse_dcsritilu0_history(h, ITL_SYNC, &mut niter, null_mut(), size, buf) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    // More iterations than the buffer's histories hold.
    let opts = ITL_RESID | ITL_HIST;
    ok!(bs(ITL_INPLACE, opts, 10, 6, nnz, dt, &mut size));
    let buf2 = buffer(size);
    ok!(rocsparse_csritilu0_preprocess(h, ITL_INPLACE, opts, 10, 6, nnz, dp, di, 0, dt, size, buf2));
    iters = 11;
    let s = unsafe {
        rocsparse_dcsritilu0_compute(h, ITL_INPLACE, opts, &mut iters, 0.0, 6, nnz, dp, di, dv, ilu, 0, size, buf2)
    };
    assert_eq!(s, rocsparse_status_invalid_size);
    free(&[dp.cast(), di.cast(), cp.cast(), ci.cast(), dv.cast(), ilu.cast(), buf, buf2]);
}

/// A norm that overflows is a zero pivot after the first iteration: residuals of 1e300 relative to max |A| = 1e-300
/// (every algorithm but sync_split_fusion, whose later sweeps of the same launch fall back to 0), and the residual
/// 0 / 0 of a zero matrix (sync_split and sync_split_fusion, which take a norm that is not a number as a zero
/// pivot). The split algorithms then leave the factors as they were.
#[test]
fn csritilu0_zero_pivots() {
    let Some(h) = setup() else { return };
    let n = 8;
    let d = csr_of(&vec![1.0f64; n * n], n, |i, j| i == j);
    let tiny = Csr { val: vec![1e-300; n], ..d.clone() };
    let options = ITL_STOP | ITL_RESID;
    for alg in [ITL_DEFAULT, ITL_INPLACE, ITL_ASYNC, ITL_SYNC] {
        let got = itl_run(h, &tiny, 0, alg, options, 10, None, 1e-10, &vec![1e300; n]);
        assert_eq!((got.status, got.iters), (rocsparse_status_zero_pivot, 1), "alg {alg}");
        if alg != ITL_DEFAULT && alg != ITL_INPLACE {
            assert_eq!(got.lu, vec![1e300; n], "alg {alg} leaves the factors");
        }
    }
    let zero = Csr { val: vec![0.0; n], ..d };
    for alg in [ITL_SYNC, ITL_FUSION] {
        let got = itl_run(h, &zero, 0, alg, options, 10, None, 1e-10, &vec![0.0; n]);
        assert_eq!((got.status, got.iters), (rocsparse_status_zero_pivot, 1), "alg {alg}");
    }
}

#[test]
fn factorization_argument_checks() {
    let Some(h) = setup() else { return };
    let (d, info) = (descr(0), info());
    let p = 0x1000 as *const f64;
    let ip = 0x1000 as *const i32;
    let mut size = 0;
    let s = unsafe { rocsparse_dcsrilu0_buffer_size(h, -1, 0, d, p, ip, ip, info, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size);
    let s = unsafe { rocsparse_dcsrilu0_buffer_size(h, 4, 4, d, p, ip, ip, null_mut(), &mut size) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_dbsric0_buffer_size(h, 0, 4, 4, d, p, ip, ip, 0, info, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size);
    let s = unsafe { rocsparse_dcsric0(h, 4, 4, d, p as _, ip, ip, info, AUTO, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    ok!(rocsparse_set_mat_type(d, rocsparse_matrix_type_::rocsparse_matrix_type_triangular));
    let s = unsafe { rocsparse_dcsrilu0_buffer_size(h, 4, 4, d, p, ip, ip, info, &mut size) };
    assert_eq!(s, rocsparse_status_not_implemented);
    let s = unsafe { rocsparse_dcsrilu0_numeric_boost(h, info, 1, null(), &1.0) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_csrilu0_get_tolerance(h, info, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    // Pivots of an info with no factorization.
    let got = pivot(h, HOST, |p| unsafe { rocsparse_bsric0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_success, -1));
    done(d, info);
}

#[test]
fn copied_infos_keep_their_own_pivots() {
    // rocSPARSE duplicates the triangular data on copy: a factorization through the copy reports its zero pivot
    // there only.
    let Some(h) = setup() else { return };
    let n = 6;
    let mut dense = hpd::<f64>(n, 0.4, 43);
    dense[3 * n + 3] = 0.0;
    let a = csr_of(&dense, n, |i, j| i == j || dense[i * n + j] != 0.0);
    let (dv, dp, di) = (dev(&a.val), dev(&a.ptr), dev(&a.ind));
    let (d, info, copy) = (descr(0), info(), info());
    let buf = buffer(1024);
    let (ni, nnz) = (n as i32, a.nnz() as i32);
    ok!(rocsparse_dcsrilu0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf));
    ok!(rocsparse_copy_mat_info(copy, info));
    ok!(rocsparse_dcsrilu0(h, ni, nnz, d, dv, dp, di, copy, AUTO, buf));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, copy, p) });
    assert_eq!(got.0, rocsparse_status_zero_pivot, "the copy's pivot");
    let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_success, -1), "the original's pivot");
    done(d, info);
    ok!(rocsparse_destroy_mat_info(copy));
    free(&[dv.cast(), dp.cast(), di.cast(), buf]);
}

const ITL_VERBOSE: i32 = 1;
/// Set in the child process of `csritilu0_verbose_reports_each_iteration`: the run whose standard output it reads.
const VERBOSE_CHILD: &str = "ZLOCM_TEST_ITILU0_VERBOSE";

/// `x` formatted by the C library's `%g`, as `std::ostream` writes a floating value by default.
fn c_g(x: f64) -> String {
    unsafe extern "C" {
        fn snprintf(buf: *mut std::ffi::c_char, n: usize, fmt: *const std::ffi::c_char, ...) -> i32;
    }
    let mut buf = [0u8; 64];
    // SAFETY: a 64-byte buffer and a format taking one double.
    let n = unsafe { snprintf(buf.as_mut_ptr().cast(), buf.len(), c"%g".as_ptr(), x) };
    String::from_utf8_lossy(&buf[..n as usize]).into_owned()
}

/// The verbose runs, in the child: for each algorithm a marker line, the library's reports, then the histories
/// (as hexadecimal bits of `f64`, after `@@hist`) the parent builds the expected reports from.
fn verbose_child<T: V>(h: rocsparse_handle) {
    let a = grid::<T>(6, 64);
    let options = ITL_VERBOSE | ITL_STOP | ITL_CORR | ITL_RESID | ITL_HIST;
    for alg in [ITL_INPLACE, ITL_ASYNC, ITL_SYNC, ITL_FUSION] {
        println!("@@run {} {alg}", T::C);
        let got = itl_run(h, &a, 0, alg, options, 100, None, T::EPS, &a.val);
        let bits = |v: &[f64]| v.iter().map(|x| format!("{:x}", x.to_bits())).collect::<Vec<_>>().join(",");
        println!("@@hist {} {} {}", got.iters, bits(&got.corr), bits(&got.resid));
    }
}

/// What rocSPARSE writes for one iteration of `alg` (async_inplace.cpp:699-708, async.cpp:766-782,
/// sync.cpp:973-1000, sync_fusion.cpp:1096-1126), the norms of type `R`: the names line, and the values line
/// without the fused algorithm's own sweep count, which the comparison takes from the output.
fn expected_report<R: Copy + Into<f64> + PartialOrd + std::ops::Sub<Output = R> + std::ops::Div<Output = R>>(
    alg: u32,
    iter: usize,
    corr: R,
    resid: R,
    prev: R,
    abs: fn(R) -> R,
) -> (String, String) {
    let w = |s: &str| format!("{s:>16}");
    let rate = |v: R| c_g(std::hint::black_box(abs(v - prev)).div(std::hint::black_box(v)).into());
    if alg == ITL_INPLACE || alg == ITL_ASYNC {
        let names = w("iter") + &w("residual") + &w("rate");
        return (names, w(&iter.to_string()) + &w(&c_g(resid.into())) + &w(&rate(resid)));
    }
    let v = if resid < corr { corr } else { resid };
    let mut names = String::new();
    if alg == ITL_FUSION {
        names += &w("liter");
    }
    names += &(w("iter") + &w("corr") + &w("residual") + &w("val") + &w("rate"));
    let tail =
        w(&iter.to_string()) + &w(&c_g(corr.into())) + &w(&c_g(resid.into())) + &w(&c_g(v.into())) + &w(&rate(v));
    (names, tail)
}

/// With the verbose option each algorithm writes rocSPARSE's report of every iteration to standard output: the
/// column names, then the values, 16 characters each, the norms as `std::ostream` writes them. The runs happen in a
/// child process (this test's binary again) whose output is compared with the reports built from the histories.
#[test]
fn csritilu0_verbose_reports_each_iteration() {
    if std::env::var_os(VERBOSE_CHILD).is_some() {
        let Some(h) = setup() else { return };
        verbose_child::<f64>(h);
        verbose_child::<f32>(h);
        return;
    }
    if setup().is_none() {
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "csritilu0_verbose_reports_each_iteration", "--nocapture", "--test-threads=1"])
        .env(VERBOSE_CHILD, "1")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "the child run: {text}\n{}", String::from_utf8_lossy(&out.stderr));
    let lines: Vec<&str> = text.lines().collect();
    let mut runs = 0;
    let mut k = 0;
    while k < lines.len() {
        // libtest's own line may precede the first marker on its line.
        let Some(run) = lines[k].split_once("@@run ").map(|(_, r)| r) else {
            k += 1;
            continue;
        };
        let (ty, alg) = run.split_once(' ').unwrap();
        let alg: u32 = alg.parse().unwrap();
        let end = (k + 1..lines.len()).find(|&j| lines[j].starts_with("@@hist ")).unwrap();
        let hist: Vec<&str> = lines[end]["@@hist ".len()..].split(' ').collect();
        let iters: usize = hist[0].parse().unwrap();
        let bits = |s: &str| -> Vec<f64> {
            s.split(',')
                .filter(|x| !x.is_empty())
                .map(|x| f64::from_bits(u64::from_str_radix(x, 16).unwrap()))
                .collect()
        };
        let (corr, resid) = (bits(hist.get(1).copied().unwrap_or("")), bits(hist.get(2).copied().unwrap_or("")));
        let got = &lines[k + 1..end];
        let what = format!("type {ty} alg {alg}");
        assert_eq!(got.len(), 2 * iters, "{what}: two lines an iteration: {got:?}");
        for i in 0..iters {
            let (names, values) = if ty == "s" {
                let p = if i == 0 { 0.0 } else { resid_or_val(alg, &corr, &resid, i - 1) as f32 };
                let f = |x: f64| x as f32;
                expected_report::<f32>(alg, i, f(corr[i]), f(resid[i]), p, f32::abs)
            } else {
                let p = if i == 0 { 0.0 } else { resid_or_val(alg, &corr, &resid, i - 1) };
                expected_report::<f64>(alg, i, corr[i], resid[i], p, f64::abs)
            };
            assert_eq!(got[2 * i], names, "{what}: iteration {i}'s names");
            let line = got[2 * i + 1];
            if alg == ITL_FUSION {
                // The fused algorithm's own sweep count first, then the rest.
                let (liter, rest) = line.split_at(16);
                assert!(liter.trim().parse::<i32>().is_ok_and(|l| (1..=32).contains(&l)), "{what}: {line}");
                assert_eq!(rest, values, "{what}: iteration {i}");
            } else {
                assert_eq!(line, values, "{what}: iteration {i}");
            }
        }
        runs += 1;
        k = end + 1;
    }
    assert_eq!(runs, 8, "every algorithm in both precisions: {text}");
}

/// The norm an iteration's rate is taken against: the residual for the asynchronous algorithms, else the larger.
fn resid_or_val(alg: u32, corr: &[f64], resid: &[f64], i: usize) -> f64 {
    if alg == ITL_INPLACE || alg == ITL_ASYNC || resid[i] >= corr[i] { resid[i] } else { corr[i] }
}

type FactorizationDesc = *mut c_void;
type CreateFactor = unsafe extern "C" fn(rocsparse_handle, *mut FactorizationDesc, *mut rocsparse_error) -> u32;
type DestroyFactor = unsafe extern "C" fn(rocsparse_handle, FactorizationDesc, *mut rocsparse_error) -> u32;
type SetFactor =
    unsafe extern "C" fn(rocsparse_handle, FactorizationDesc, u32, *const c_void, usize, *mut rocsparse_error) -> u32;
type GetFactor =
    unsafe extern "C" fn(rocsparse_handle, FactorizationDesc, u32, *mut c_void, usize, *mut rocsparse_error) -> u32;
type SizeFactor = unsafe extern "C" fn(
    rocsparse_handle,
    FactorizationDesc,
    rocsparse_const_spmat_descr,
    rocsparse_const_spmat_descr,
    u32,
    *mut usize,
    *mut rocsparse_error,
) -> u32;
type RunFactor = unsafe extern "C" fn(
    rocsparse_handle,
    FactorizationDesc,
    rocsparse_const_spmat_descr,
    rocsparse_spmat_descr,
    u32,
    usize,
    *mut c_void,
    *mut rocsparse_error,
) -> u32;

struct FactorizationApi {
    create: CreateFactor,
    destroy: DestroyFactor,
    set: SetFactor,
    get: GetFactor,
    size: SizeFactor,
    run: RunFactor,
}

macro_rules! factorization_api {
    ($api:ident, $create:ident, $destroy:ident, $set:ident, $get:ident, $size:ident, $run:ident) => {
        unsafe extern "C" {
            fn $create(h: rocsparse_handle, descr: *mut FactorizationDesc, error: *mut rocsparse_error) -> u32;
            fn $destroy(h: rocsparse_handle, descr: FactorizationDesc, error: *mut rocsparse_error) -> u32;
            fn $set(
                h: rocsparse_handle,
                descr: FactorizationDesc,
                property: u32,
                input: *const c_void,
                bytes: usize,
                error: *mut rocsparse_error,
            ) -> u32;
            fn $get(
                h: rocsparse_handle,
                descr: FactorizationDesc,
                property: u32,
                output: *mut c_void,
                bytes: usize,
                error: *mut rocsparse_error,
            ) -> u32;
            fn $size(
                h: rocsparse_handle,
                descr: FactorizationDesc,
                a: rocsparse_const_spmat_descr,
                p: rocsparse_const_spmat_descr,
                stage: u32,
                bytes: *mut usize,
                error: *mut rocsparse_error,
            ) -> u32;
            fn $run(
                h: rocsparse_handle,
                descr: FactorizationDesc,
                a: rocsparse_const_spmat_descr,
                p: rocsparse_spmat_descr,
                stage: u32,
                bytes: usize,
                buffer: *mut c_void,
                error: *mut rocsparse_error,
            ) -> u32;
        }

        const $api: FactorizationApi =
            FactorizationApi { create: $create, destroy: $destroy, set: $set, get: $get, size: $size, run: $run };
    };
}

factorization_api!(
    SPIC0,
    rocsparse_spic0_descr_create,
    rocsparse_spic0_descr_destroy,
    rocsparse_spic0_set_input,
    rocsparse_spic0_get_output,
    rocsparse_spic0_buffer_size,
    rocsparse_spic0
);
factorization_api!(
    SPILU0,
    rocsparse_spilu0_descr_create,
    rocsparse_spilu0_descr_destroy,
    rocsparse_spilu0_set_input,
    rocsparse_spilu0_get_output,
    rocsparse_spilu0_buffer_size,
    rocsparse_spilu0
);
factorization_api!(
    SPILDLT0,
    rocsparse_spildlt0_descr_create,
    rocsparse_spildlt0_descr_destroy,
    rocsparse_spildlt0_set_input,
    rocsparse_spildlt0_get_output,
    rocsparse_spildlt0_buffer_size,
    rocsparse_spildlt0
);

fn factor_indices(values: &[i32], wide: bool) -> (*mut c_void, rocsparse_indextype) {
    use rocsparse_indextype_::{rocsparse_indextype_i32, rocsparse_indextype_i64};
    if wide {
        let widened: Vec<i64> = values.iter().copied().map(i64::from).collect();
        (dev(&widened).cast(), rocsparse_indextype_i64)
    } else {
        (dev(values).cast(), rocsparse_indextype_i32)
    }
}

fn descriptor_factorization<T: V>() {
    for (wide_offsets, wide_indices) in [(false, false), (true, false), (true, true), (false, true)] {
        descriptor_factorization_indices::<T>(wide_offsets, wide_indices);
    }
}

fn descriptor_factorization_indices<T: V>(wide_offsets: bool, wide_indices: bool) {
    use rocsparse_datatype_::*;
    let Some(h) = setup() else { return };
    let datatype = match T::C {
        's' => rocsparse_datatype_f32_r,
        'd' => rocsparse_datatype_f64_r,
        'c' => rocsparse_datatype_f32_c,
        _ => rocsparse_datatype_f64_c,
    };
    let dense = [4.0, 2.0, 0.0, 2.0, 5.0, 1.0, 0.0, 1.0, 3.0].map(|x| T::new(x, 0.0));
    let a = csr_of(&dense, 3, |i, j| dense[i * 3 + j] != T::zero());
    let (row, col) = a.based(1);
    let (row, row_type) = factor_indices(&row, wide_offsets);
    let (col, col_type) = factor_indices(&col, wide_indices);
    for (api, expected) in [(&SPIC0, ic0_ref(&a)), (&SPILU0, ilu0_ref(&a))] {
        let values = dev(&a.val);
        let mut matrix = null_mut();
        ok!(rocsparse_create_csr_descr(
            &mut matrix,
            3,
            3,
            a.nnz() as i64,
            row.cast(),
            col.cast(),
            values.cast(),
            row_type,
            col_type,
            1,
            datatype
        ));
        let mut descriptor = null_mut();
        ok!((api.create)(h, &mut descriptor, null_mut()));
        for (property, value) in [(0, 0), (1, REUSE), (2, datatype)] {
            ok!((api.set)(h, descriptor, property, (&raw const value).cast(), 4, null_mut()));
        }
        let (mut analysis, mut compute) = (0, 0);
        ok!((api.size)(h, descriptor, matrix, matrix, 0, &mut analysis, null_mut()));
        ok!((api.size)(h, descriptor, matrix, matrix, 1, &mut compute, null_mut()));
        let scratch = buffer(analysis.max(compute));
        let run = |stage, size| unsafe { (api.run)(h, descriptor, matrix, matrix, stage, size, scratch, null_mut()) };
        assert_eq!(run(1, compute), rocsparse_status_invalid_value);
        ok!(run(0, analysis));
        assert_eq!(run(0, analysis), rocsparse_status_invalid_value);
        ok!(run(1, compute));
        let mut kind = u32::MAX;
        ok!((api.get)(h, descriptor, 0, (&raw mut kind).cast(), 4, null_mut()));
        assert_eq!(kind, 0);
        ok!(rocsparse_set_pointer_mode(h, DEVICE));
        let position = dev(&[99i64]);
        ok!((api.get)(h, descriptor, 1, position.cast(), 8, null_mut()));
        assert_eq!(get(position, 1), [-1i64]);
        ok!(rocsparse_set_pointer_mode(h, HOST));
        ok!((api.destroy)(h, descriptor, null_mut()));
        ok!(rocsparse_destroy_spmat_descr(matrix));
        close(&get(values, a.nnz()), &expected, "descriptor factorization");
        free(&[scratch]);
    }
    free(&[row.cast(), col.cast()]);
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn rocm714_descriptor_factorizations_match_cpu_and_enforce_stage_order() {
    each_type!(descriptor_factorization);
}

#[test]
fn rocm714_descriptor_factorization_reports_symbolic_and_numeric_pivots() {
    let Some(h) = setup() else { return };
    let values = dev(&[0.0f64, 4.0]);
    let row = dev(&[0i32, 1, 1, 2]);
    let col = dev(&[0i32, 2]);
    let datatype = rocsparse_datatype_::rocsparse_datatype_f64_r;
    let make_matrix = || {
        let mut matrix = null_mut();
        ok!(rocsparse_create_csr_descr(&mut matrix, 3, 3, 2, row.cast(), col.cast(), values.cast(), 2, 2, 0, datatype));
        matrix
    };
    let (matrix, distinct) = (make_matrix(), make_matrix());
    let mut descriptor = null_mut();
    let api = &SPILU0;
    ok!((api.create)(h, &mut descriptor, null_mut()));
    for (property, value) in [(0, 0), (1, FORCE), (2, datatype)] {
        ok!((api.set)(h, descriptor, property, (&raw const value).cast(), 4, null_mut()));
    }
    let mut bytes = 0;
    assert_eq!(
        unsafe { (api.size)(h, descriptor, matrix, distinct, 0, &mut bytes, null_mut()) },
        rocsparse_status_not_implemented
    );
    ok!((api.size)(h, descriptor, matrix, matrix, 0, &mut bytes, null_mut()));
    let scratch = buffer(bytes);
    ok!((api.run)(h, descriptor, matrix, matrix, 0, bytes, scratch, null_mut()));
    let result = || {
        let (mut kind, mut index) = (0u32, -1i64);
        ok!((api.get)(h, descriptor, 0, (&raw mut kind).cast(), 4, null_mut()));
        ok!((api.get)(h, descriptor, 1, (&raw mut index).cast(), 8, null_mut()));
        (kind, index)
    };
    assert_eq!(result(), (1, 1));
    ok!((api.run)(h, descriptor, matrix, matrix, 1, bytes, scratch, null_mut()));
    assert_eq!(result(), (2, 0));
    let finite = dev(&[2.0f64, 4.0]);
    ok!(rocsparse_spmat_set_values(matrix, finite.cast()));
    ok!((api.run)(h, descriptor, matrix, matrix, 1, bytes, scratch, null_mut()));
    assert_eq!(result(), (1, 1));
    let (tolerance, boost_value, enable) = (3.0f64, 8.0f64, 1i32);
    ok!((api.set)(h, descriptor, 6, (&raw const tolerance).cast(), size_of::<*const c_void>(), null_mut()));
    ok!((api.run)(h, descriptor, matrix, matrix, 1, bytes, scratch, null_mut()));
    assert_eq!(result(), (3, 0));
    ok!((api.set)(h, descriptor, 4, (&raw const tolerance).cast(), 8, null_mut()));
    ok!((api.set)(h, descriptor, 5, (&raw const boost_value).cast(), size_of::<*const c_void>(), null_mut()));
    ok!((api.set)(h, descriptor, 3, (&raw const enable).cast(), 4, null_mut()));
    ok!((api.run)(h, descriptor, matrix, matrix, 1, bytes, scratch, null_mut()));
    assert_eq!(result(), (1, 1));
    assert_eq!(get(finite, 2), [8.0, 4.0]);
    ok!((api.destroy)(h, descriptor, null_mut()));
    ok!(rocsparse_destroy_spmat_descr(matrix));
    ok!(rocsparse_destroy_spmat_descr(distinct));
    free(&[values.cast(), row.cast(), col.cast(), scratch]);
    ok!(rocsparse_destroy_handle(h));
}

fn descriptor_ldlt<T: V>() {
    for wide in [false, true] {
        descriptor_ldlt_indices::<T>(wide);
    }
}

fn descriptor_ldlt_indices<T: V>(wide: bool) {
    use rocsparse_datatype_::*;
    let Some(h) = setup() else { return };
    let datatype = match T::C {
        's' => rocsparse_datatype_f32_r,
        'd' => rocsparse_datatype_f64_r,
        'c' => rocsparse_datatype_f32_c,
        _ => rocsparse_datatype_f64_c,
    };
    let lower = [
        T::one(),
        T::zero(),
        T::zero(),
        T::new(0.5, 0.25),
        T::one(),
        T::zero(),
        T::new(-0.25, 0.5),
        T::new(0.75, -0.25),
        T::one(),
    ];
    let diagonal = [4.0, -2.0, 3.0];
    let a: Vec<_> = (0..3)
        .flat_map(|i| {
            (0..3).map(move |j| {
                (0..3).fold(T::zero(), |v, k| {
                    v.add(lower[i * 3 + k].mul(T::new(diagonal[k], 0.0)).mul(lower[j * 3 + k].conj()))
                })
            })
        })
        .collect();
    let expected: Vec<_> = (0..3)
        .flat_map(|i| (0..3).map(move |j| (i, j)))
        .map(|(i, j)| {
            if i == j {
                T::zero()
            } else if i < j {
                a[i * 3 + j]
            } else {
                lower[i * 3 + j]
            }
        })
        .collect();
    let values = dev(&a);
    let (row, row_type) = factor_indices(&[1, 4, 7, 10], wide);
    let (col, col_type) = factor_indices(&[1, 2, 3, 1, 2, 3, 1, 2, 3], wide);
    let mut matrix = null_mut();
    ok!(rocsparse_create_csr_descr(
        &mut matrix,
        3,
        3,
        9,
        row.cast(),
        col.cast(),
        values.cast(),
        row_type,
        col_type,
        1,
        datatype
    ));
    let mut descriptor = null_mut();
    let api = &SPILDLT0;
    ok!((api.create)(h, &mut descriptor, null_mut()));
    for (property, value) in [(0, 0), (1, FORCE), (2, datatype)] {
        ok!((api.set)(h, descriptor, property, (&raw const value).cast(), 4, null_mut()));
    }
    let (mut analysis, mut compute) = (0usize, 0usize);
    ok!((api.size)(h, descriptor, matrix, matrix, 0, &mut analysis, null_mut()));
    ok!((api.size)(h, descriptor, matrix, matrix, 1, &mut compute, null_mut()));
    let scratch = buffer(analysis.max(compute));
    ok!((api.run)(h, descriptor, matrix, matrix, 0, analysis, scratch, null_mut()));
    assert_eq!(
        unsafe { (api.run)(h, descriptor, matrix, matrix, 1, compute, scratch, null_mut()) },
        rocsparse_status_invalid_pointer
    );
    let double = matches!(T::C, 'd' | 'z');
    let output = if double { dev(&[0.0f64; 3]).cast::<c_void>() } else { dev(&[0.0f32; 3]).cast::<c_void>() };
    ok!((api.set)(h, descriptor, 7, (&raw const output).cast(), size_of::<*mut c_void>(), null_mut()));
    ok!((api.run)(h, descriptor, matrix, matrix, 1, compute, scratch, null_mut()));
    let got = if double {
        get(output.cast::<f64>(), 3)
    } else {
        get(output.cast::<f32>(), 3).into_iter().map(f64::from).collect()
    };
    assert_eq!(got, diagonal);
    let mut kind = u32::MAX;
    ok!((api.get)(h, descriptor, 0, (&raw mut kind).cast(), 4, null_mut()));
    assert_eq!(kind, 0);
    ok!((api.destroy)(h, descriptor, null_mut()));
    ok!(rocsparse_destroy_spmat_descr(matrix));
    close(&get(values, 9), &expected, "descriptor ILDLT0");
    free(&[row.cast(), col.cast(), scratch]);
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn rocm714_descriptor_ildlt0_writes_real_diagonal_and_hermitian_lower_factor() {
    each_type!(descriptor_ldlt);
}

fn run_descriptor_factorization(
    api: &FactorizationApi,
    h: rocsparse_handle,
    matrix: rocsparse_spmat_descr,
    diagonal: Option<*mut c_void>,
) -> FactorizationDesc {
    let mut descriptor = null_mut();
    ok!((api.create)(h, &mut descriptor, null_mut()));
    for (property, value) in [(0, 0), (1, FORCE), (2, rocsparse_datatype_::rocsparse_datatype_f64_r)] {
        ok!((api.set)(h, descriptor, property, (&raw const value).cast(), size_of::<u32>(), null_mut()));
    }
    if let Some(diagonal) = diagonal {
        ok!((api.set)(h, descriptor, 7, (&raw const diagonal).cast(), size_of::<*mut c_void>(), null_mut()));
    }
    for stage in [0, 1] {
        let mut bytes = 0;
        ok!((api.size)(h, descriptor, matrix, matrix, stage, &mut bytes, null_mut()));
        let scratch = buffer(bytes);
        ok!((api.run)(h, descriptor, matrix, matrix, stage, bytes, scratch, null_mut()));
        free(&[scratch]);
    }
    descriptor
}

#[test]
fn rocm714_descriptor_csr_batches_compute_separate_factors_and_pivots() {
    for wide in [false, true] {
        descriptor_csr_batches(wide);
    }
}

fn descriptor_csr_batches(wide: bool) {
    let Some(h) = setup() else { return };
    let input = [4.0, 2.0, 2.0, 5.0, 77.0, 78.0, 9.0, 3.0, 3.0, 5.0, 79.0, 80.0, 1.0, 0.0, 0.0, 0.0];
    let cases = [
        (&SPIC0, false, [2.0, 2.0, 1.0, 2.0], [3.0, 3.0, 1.0, 2.0]),
        (&SPILU0, false, [4.0, 2.0, 0.5, 4.0], [9.0, 3.0, 1.0 / 3.0, 4.0]),
        (&SPILDLT0, true, [0.0, 2.0, 0.5, 0.0], [0.0, 3.0, 1.0 / 3.0, 0.0]),
    ];
    let (row, row_type) = factor_indices(&[0, 2, 4], wide);
    let (col, col_type) = factor_indices(&[0, 1, 0, 1], wide);
    for (api, ldlt, first, second) in cases {
        let values = dev(&input);
        let mut matrix = null_mut();
        ok!(rocsparse_create_csr_descr(
            &mut matrix,
            2,
            2,
            4,
            row.cast(),
            col.cast(),
            values.cast(),
            row_type,
            col_type,
            0,
            rocsparse_datatype_::rocsparse_datatype_f64_r
        ));
        ok!(rocsparse_csr_set_strided_batch(matrix, 3, 0, 6));
        let diagonal = ldlt.then(|| dev(&[99.0f64; 6]));
        let descriptor = run_descriptor_factorization(api, h, matrix, diagonal.map(|d| d.cast()));
        let mut kind = [u32::MAX; 3];
        ok!((api.get)(h, descriptor, 0, kind.as_mut_ptr().cast(), size_of::<u32>(), null_mut()));
        assert_eq!(kind, [0, 0, 2]);

        ok!(rocsparse_set_pointer_mode(h, DEVICE));
        let positions = dev(&[99i64; 3]);
        ok!((api.get)(h, descriptor, 1, positions.cast(), size_of::<i64>(), null_mut()));
        assert_eq!(get(positions, 3), [-1, -1, 1]);
        ok!(rocsparse_set_pointer_mode(h, HOST));
        if let Some(diagonal) = diagonal {
            assert_eq!(get(diagonal, 6)[..4], [4.0, 4.0, 9.0, 4.0]);
        }
        let actual = get(values, input.len());
        close(&actual[..4], &first, "batch zero");
        close(&actual[6..10], &second, "batch one");
        assert_eq!((&actual[4..6], &actual[10..12]), (&input[4..6], &input[10..12]));
        ok!((api.destroy)(h, descriptor, null_mut()));
        ok!(rocsparse_destroy_spmat_descr(matrix));
    }
    free(&[row.cast(), col.cast()]);
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn rocm714_descriptor_bsr_factors_match_cpu_for_both_block_directions() {
    for wide in [false, true] {
        descriptor_bsr_factors(wide);
    }
}

fn descriptor_bsr_factors(wide: bool) {
    let Some(h) = setup() else { return };
    let dense = [4.0, 2.0, 2.0, 0.0, 2.0, 5.0, 1.0, 2.0, 2.0, 1.0, 5.0, 2.0, 0.0, 2.0, 2.0, 9.0];
    let (mb, bs) = (2, 2);
    for (api, ic0) in [(&SPIC0, true), (&SPILU0, false)] {
        for column in [false, true] {
            let (ptr, ind, val) = bsr_of(&dense, mb, bs, column, |i, j| !ic0 || i >= j);
            let expected = bsr_amd(&BsrRef { mb, bs, column, ptr: &ptr, ind: &ind, val: &val }, ic0, None).0;
            let (row, row_type) = factor_indices(&ptr, wide);
            let (col, col_type) = factor_indices(&ind, wide);
            let values = dev(&val);
            let mut matrix = null_mut();
            ok!(rocsparse_create_bsr_descr(
                &mut matrix,
                mb as i64,
                mb as i64,
                ind.len() as i64,
                u32::from(column),
                bs as i64,
                row.cast(),
                col.cast(),
                values.cast(),
                row_type,
                col_type,
                0,
                rocsparse_datatype_::rocsparse_datatype_f64_r,
            ));
            let descriptor = run_descriptor_factorization(api, h, matrix, None);
            let mut position = 99i64;
            ok!((api.get)(h, descriptor, 1, (&raw mut position).cast(), size_of::<i64>(), null_mut()));
            assert_eq!(position, -1);
            close(&get(values, val.len()), &expected, "descriptor BSR factorization");
            free(&[row.cast(), col.cast()]);
            ok!((api.destroy)(h, descriptor, null_mut()));
            ok!(rocsparse_destroy_spmat_descr(matrix));
        }
    }
    ok!(rocsparse_destroy_handle(h));
}
