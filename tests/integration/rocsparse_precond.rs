//! zlocm's rocSPARSE incomplete factorizations (csrilu0, csric0, bsrilu0, bsric0, csritilu0) against the CPU,
//! with their pivots, tolerances, numeric boosts and rocALUTION's sequence of analyses and solves on one info.
//! Each test returns early, passing, when there is no CUDA device or no cuSPARSE.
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

fn csrilu0_pivots<T: V>() {
    let Some(h) = setup() else { return };
    let n = 30;
    for base in [0u32, 1] {
        let b = base as i32;
        let (d, info) = (descr(base), info());
        let buf = buffer(64);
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
        ok!(typed!(T, csrilu0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf)));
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
        ok!(typed!(T, csrilu0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, -1));
        let got = pivot(h, DEVICE, |p| unsafe { rocsparse_csrilu0_singular_pivot(h, info, p) });
        let first = (0..n)
            .find(|&i| {
                let k = (a.ptr[i] as usize..a.ptr[i + 1] as usize).find(|&k| a.ind[k] as usize == i).unwrap();
                lu[k].abs() <= t
            })
            .unwrap() as i32;
        assert_eq!(got, (rocsparse_status_success, first + b));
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
    let buf = buffer(64);
    let (ni, nnz) = (n as i32, a.nnz() as i32);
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
        pointer_mode(h, HOST);
        ok!(typed!(T, csrilu0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf)));
        let got = pivot(h, HOST, |p| unsafe { rocsparse_csrilu0_zero_pivot(h, info, p) });
        assert_eq!(got, (rocsparse_status_success, -1), "boosted");
        close(&get(dv, a.nnz()), &want, &format!("csrilu0 boost mode {mode} double {double}"));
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
        close(&get(dv, a.nnz()), &want, &format!("csric0 base {base}"));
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
    let buf = buffer(64);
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

fn bsr_factors<T: V>() {
    let Some(h) = setup() else { return };
    for (mb, bs, column) in [(10, 1, false), (8, 3, false), (6, 2, true)] {
        let n = mb * bs;
        // A block pattern, symmetric, with dense blocks of a Hermitian positive definite matrix.
        let mut r = Rng::new(51);
        let mut on = vec![false; mb * mb];
        for bi in 0..mb {
            on[bi * mb + bi] = true;
            for bj in 0..bi {
                let v = (r.next() + 1.0) / 2.0 < 0.3;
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
        let elem = csr_of(&dense, n, |i, j| on[(i / bs) * mb + j / bs]);
        let ilu = Csr { val: ilu0_ref(&elem), ..elem.clone() }.dense();
        let ic = Csr { val: ic0_ref(&elem), ..elem.clone() }.dense();
        let (ptr, ind, val) = bsr_of(&dense, mb, bs, column, |bi, bj| on[bi * mb + bj]);
        let dir = column as u32;
        for base in [0u32, 1] {
            let bp: Vec<i32> = ptr.iter().map(|p| p + base as i32).collect();
            let bi: Vec<i32> = ind.iter().map(|p| p + base as i32).collect();
            let (dp, di) = (dev(&bp), dev(&bi));
            let (mbi, nnzb, bsi) = (mb as i32, ind.len() as i32, bs as i32);
            for ic0 in [false, true] {
                let (d, info) = (descr(base), info());
                let dv = dev(&val);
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
                let got = pivot(h, HOST, |p| unsafe {
                    if ic0 { rocsparse_bsric0_zero_pivot(h, info, p) } else { rocsparse_bsrilu0_zero_pivot(h, info, p) }
                });
                assert_eq!(got, (rocsparse_status_success, -1));
                let mut out = bsr_dense(&ptr, &ind, &get(dv, val.len()), mb, bs, column);
                let mut want = if ic0 { ic.clone() } else { ilu.clone() };
                if ic0 {
                    // Only the lower triangle is the factor's; the rest is what the implementation leaves.
                    for i in 0..n {
                        for j in i + 1..n {
                            (out[i * n + j], want[i * n + j]) = (T::zero(), T::zero());
                        }
                    }
                }
                close(
                    &out,
                    &want,
                    &format!("{} bs {bs} column {column} base {base}", if ic0 { "bsric0" } else { "bsrilu0" }),
                );
                if ic0 {
                    ok!(rocsparse_bsric0_clear(h, info));
                } else {
                    ok!(rocsparse_bsrilu0_clear(h, info));
                }
                done(d, info);
                free(&[buf]);
            }
            free(&[dp.cast(), di.cast()]);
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
    let buf = buffer(64);
    let nnzb = ind.len() as i32;
    ok!(rocsparse_dbsrilu0_analysis(h, 0, mb as i32, nnzb, d, dv, dp, di, bs as i32, info, REUSE, AUTO, buf));
    ok!(rocsparse_dbsrilu0(h, 0, mb as i32, nnzb, d, dv, dp, di, bs as i32, info, AUTO, buf));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_bsrilu0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 3));
    // Boosted: the zero becomes 2.
    let dv = dev(&val);
    ok!(rocsparse_dbsrilu0_numeric_boost(h, info, 1, &1e-6, &2.0));
    ok!(rocsparse_dbsrilu0(h, 0, mb as i32, nnzb, d, dv, dp, di, bs as i32, info, AUTO, buf));
    let got = pivot(h, DEVICE, |p| unsafe { rocsparse_bsrilu0_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_success, -1));
    let out = bsr_dense(&ptr, &ind, &get(dv, val.len()), mb, bs, false);
    assert_eq!(out[7 * n + 7], 2.0);
    done(d, info);
    free(&[dp.cast(), di.cast(), buf]);
}

fn csritilu0<T: V>() {
    let Some(h) = setup() else { return };
    let n = 40;
    let a = Csr::<T>::random(n, n, 0.08, true, 61);
    let want = ilu0_ref(&a);
    for base in [0u32, 1] {
        let (bp, bi) = a.based(base as i32);
        let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
        let (ni, nnz) = (n as i32, a.nnz() as i32);
        let options = 2 | 4 | 8 | 16; // stopping criteria, both norms, history
        let maxiter = 200;
        let mut size = 0;
        let dt = match T::C {
            's' => rocsparse_datatype_::rocsparse_datatype_f32_r,
            'd' => rocsparse_datatype_::rocsparse_datatype_f64_r,
            'c' => rocsparse_datatype_::rocsparse_datatype_f32_c,
            _ => rocsparse_datatype_::rocsparse_datatype_f64_c,
        };
        ok!(rocsparse_csritilu0_buffer_size(h, 0, options, maxiter, ni, nnz, dp, di, base, dt, &mut size));
        let buf = buffer(size);
        ok!(rocsparse_csritilu0_preprocess(h, 0, options, maxiter, ni, nnz, dp, di, base, dt, size, buf));
        let ilu = dev(&a.val);
        let mut iters = maxiter;
        let tol = <T as V>::EPS / 10.0;
        if matches!(T::C, 's' | 'c') {
            ok!(typed!(
                T,
                csritilu0_compute_ex(
                    h, 0, options, &mut iters, 1, tol as f32, ni, nnz, dp, di, dv, ilu, base, size, buf
                )
            ));
        } else {
            ok!(typed!(
                T,
                csritilu0_compute(h, 0, options, &mut iters, tol, ni, nnz, dp, di, dv, ilu, base, size, buf)
            ));
        }
        assert!(iters < maxiter, "csritilu0 converges: {iters}");
        close(&get(ilu, a.nnz()), &want, &format!("csritilu0 base {base}"));
        let mut niter = 0;
        let mut hist = vec![0f64; 2 * maxiter as usize];
        if matches!(T::C, 's' | 'c') {
            let mut h32 = vec![0f32; 2 * maxiter as usize];
            ok!(typed!(T, csritilu0_history(h, 0, &mut niter, h32.as_mut_ptr(), size, buf)));
            hist = h32.iter().map(|v| *v as f64).collect();
        } else {
            ok!(typed!(T, csritilu0_history(h, 0, &mut niter, hist.as_mut_ptr(), size, buf)));
        }
        assert_eq!(niter, iters);
        let k = niter as usize;
        assert!(hist[k + k - 1] <= tol && hist[k] > hist[k + k - 1], "residuals fall: {:?}", &hist[k..2 * k]);
        assert!(hist[0] > 0.0);
        free(&[dv.cast(), dp.cast(), di.cast(), buf]);
    }
}

#[test]
fn csritilu0_converges_to_ilu0() {
    each_type!(csritilu0);
}

#[test]
fn csritilu0_checks() {
    let Some(h) = setup() else { return };
    let a = Csr::<f64>::random(6, 6, 0.3, true, 62);
    let (dp, di) = (dev(&a.ptr), dev(&a.ind));
    let dt = rocsparse_datatype_::rocsparse_datatype_f64_r;
    let mut size = 0;
    let s = unsafe { rocsparse_csritilu0_buffer_size(h, 0, -1, 10, 6, a.nnz() as i32, dp, di, 0, dt, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_value);
    let s = unsafe { rocsparse_csritilu0_buffer_size(h, 0, 0, -1, 6, a.nnz() as i32, dp, di, 0, dt, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_value);
    let s = unsafe { rocsparse_csritilu0_buffer_size(h, 9, 0, 10, 6, a.nnz() as i32, dp, di, 0, dt, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_value);
    let s = unsafe { rocsparse_csritilu0_buffer_size(h, 0, 0, 10, -6, a.nnz() as i32, dp, di, 0, dt, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size);
    ok!(rocsparse_csritilu0_buffer_size(h, 0, 0, 10, 6, a.nnz() as i32, dp, di, 0, dt, &mut size));
    let buf = buffer(size);
    // A missing diagonal: a zero pivot.
    let c = csr_of(&a.dense(), 6, |i, j| a.dense()[i * 6 + j] != 0.0 && !(i == 2 && j == 2));
    let (cp, ci) = (dev(&c.ptr), dev(&c.ind));
    let s = unsafe { rocsparse_csritilu0_preprocess(h, 0, 0, 10, 6, c.nnz() as i32, cp, ci, 0, dt, size, buf) };
    assert_eq!(s, rocsparse_status_zero_pivot);
    // No history option: the history is an internal error.
    ok!(rocsparse_csritilu0_preprocess(h, 0, 0, 10, 6, a.nnz() as i32, dp, di, 0, dt, size, buf));
    let (dv, ilu) = (dev(&a.val), dev(&a.val));
    let mut iters = 10;
    ok!(rocsparse_dcsritilu0_compute(h, 0, 0, &mut iters, 0.0, 6, a.nnz() as i32, dp, di, dv, ilu, 0, size, buf));
    assert_eq!(iters, 10);
    let s = unsafe {
        rocsparse_dcsritilu0_compute(h, 0, 0, &mut iters, -1.0, 6, a.nnz() as i32, dp, di, dv, ilu, 0, size, buf)
    };
    assert_eq!(s, rocsparse_status_invalid_value);
    let (mut niter, mut data) = (0, [0.0f64; 20]);
    let s = unsafe { rocsparse_dcsritilu0_history(h, 0, &mut niter, data.as_mut_ptr(), size, buf) };
    assert_eq!(s, rocsparse_status_internal_error);
    let s = unsafe {
        rocsparse_dcsritilu0_compute(h, 0, 0, null_mut(), 0.0, 6, a.nnz() as i32, dp, di, dv, ilu, 0, size, buf)
    };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    free(&[dp.cast(), di.cast(), cp.cast(), ci.cast(), dv.cast(), ilu.cast(), buf]);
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
