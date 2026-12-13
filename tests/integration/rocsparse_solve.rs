//! zlocm's rocSPARSE triangular solves: csrsv, bsrsv, csrsm and bsrsm bit for bit against CPU emulations of
//! rocSPARSE 7.2.4's kernels (`common/prec.rs`), csritsv against dense solves on the CPU, with their zero pivots,
//! analyses shared on one info and between families, and argument checks. Each test fails when
//! there is no CUDA device or no cuSPARSE.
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

fn ops<T: V>() -> Vec<u32> {
    if T::COMPLEX { vec![OP_N, OP_T, OP_C] } else { vec![OP_N, OP_T] }
}

/// A user buffer of the size a buffer-size function reported.
fn buffer(size: usize) -> *mut c_void {
    assert!(size > 0);
    dev(&vec![0u8; size]) as *mut c_void
}

/// `csrsv_rocsparse` in the precision of `T`.
fn csrsv_amd<T: V>(a: &Csr<T>, upper: bool, unit: bool, op: u32, alpha: T, x: &[T], inc: usize) -> (Vec<T>, i32) {
    match T::C {
        's' | 'c' => csrsv_rocsparse::<f32, T>(a, upper, unit, op, alpha, x, inc),
        _ => csrsv_rocsparse::<f64, T>(a, upper, unit, op, alpha, x, inc),
    }
}

fn csrsv<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(4);
    let alpha: T = r.value();
    // Rows of a few entries, and rows longer than a wavefront.
    for (n, density) in [(50, 0.1), (150, 0.7)] {
        let a = Csr::<T>::random(n, n, density, true, 3);
        let x: Vec<T> = r.values(n);
        for base in [0u32, 1] {
            let (bp, bi) = a.based(base as i32);
            let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
            let dx = dev(&x);
            for trans in ops::<T>() {
                for unit in [false, true] {
                    // Both triangles analysed on one info, as rocALUTION does, then solved.
                    let (dl, du, info) = (tri_descr(base, false, unit), tri_descr(base, true, unit), info());
                    let (ni, nnz) = (n as i32, a.nnz() as i32);
                    let mut size = 0usize;
                    ok!(typed!(T, csrsv_buffer_size(h, trans, ni, nnz, dl, dv, dp, di, info, &mut size)));
                    let buf = buffer(size);
                    for d in [dl, du] {
                        ok!(typed!(T, csrsv_analysis(h, trans, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf)));
                    }
                    for (upper, d) in [(false, dl), (true, du)] {
                        let dy = dev(&vec![T::zero(); n]);
                        let al = &alpha as *const T;
                        ok!(typed!(T, csrsv_solve(h, trans, ni, nnz, al, d, dv, dp, di, info, dx, dy, AUTO, buf)));
                        let (want, _) = csrsv_amd(&a, upper, unit, trans, alpha, &x, 1);
                        same(
                            &get(dy, n),
                            &want,
                            &format!("csrsv n {n} base {base} trans {trans} upper {upper} unit {unit}"),
                        );
                        let (s, pos) = pivot(h, HOST, |p| unsafe { rocsparse_csrsv_zero_pivot(h, d, info, p) });
                        assert_eq!((s, pos), (rocsparse_status_success, -1));
                    }
                    ok!(rocsparse_csrsv_clear(h, dl, info));
                    get(buf as *mut u8, 0);
                    done(dl, info);
                    unsafe { rocsparse_destroy_mat_descr(du) };
                }
            }
            // Device pointer mode, alpha on the device; a solve with no analysis is refused, as rocSPARSE's.
            pointer_mode(h, DEVICE);
            let (d, info, da) = (tri_descr(base, true, false), info(), dev(&[alpha]));
            let dy = dev(&vec![T::zero(); n]);
            let (ni, nnz) = (n as i32, a.nnz() as i32);
            let mut size = 0usize;
            ok!(typed!(T, csrsv_buffer_size(h, OP_N, ni, nnz, d, dv, dp, di, info, &mut size)));
            let buf = buffer(size);
            let s = typed!(T, csrsv_solve(h, OP_N, ni, nnz, da, d, dv, dp, di, info, dx, dy, AUTO, buf));
            assert_eq!(s, rocsparse_status_invalid_pointer, "solve without analysis");
            ok!(typed!(T, csrsv_analysis(h, OP_N, ni, nnz, d, dv, dp, di, info, FORCE, AUTO, buf)));
            ok!(typed!(T, csrsv_solve(h, OP_N, ni, nnz, da, d, dv, dp, di, info, dx, dy, AUTO, buf)));
            pointer_mode(h, HOST);
            let (want, _) = csrsv_amd(&a, true, false, OP_N, alpha, &x, 1);
            same(&get(dy, n), &want, "csrsv device mode");
            done(d, info);
            for p in [dv as *mut u8, dp as _, di as _, dx as _, da as _, buf as _] {
                get(p, 0);
            }
        }
    }
}

#[test]
fn csrsv_matches_rocsparse() {
    each_type!(csrsv);
}

fn pivot_matrix<T: V>(n: usize, missing: usize, zero: usize) -> Csr<T> {
    let mut a = Csr::<T>::random(n, n, 0.1, true, 9).triangle(false);
    let (mut ptr, mut ind, mut val) = (vec![0], vec![], vec![]);
    for i in 0..n {
        for k in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            let j = a.ind[k] as usize;
            if i == j && i == missing {
                continue;
            }
            ind.push(j as i32);
            val.push(if i == j && i == zero { T::zero() } else { a.val[k] });
        }
        ptr.push(ind.len() as i32);
    }
    (a.ptr, a.ind, a.val) = (ptr, ind, val);
    a
}

fn csrsv_pivots<T: V>() {
    let Some(h) = setup() else { return };
    let n = 20;
    for base in [0u32, 1] {
        for (missing, zero, at_analysis, at_solve) in [(12, 5, 12, 5), (3, 8, 3, 3), (n, 7, -1, 7), (n, n, -1, -1)] {
            let a = pivot_matrix::<T>(n, missing, zero);
            let (bp, bi) = a.based(base as i32);
            let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
            let (d, info) = (tri_descr(base, false, false), info());
            let nnz = a.nnz() as i32;
            let mut size = 0usize;
            ok!(typed!(T, csrsv_buffer_size(h, OP_N, n as i32, nnz, d, dv, dp, di, info, &mut size)));
            let buf = buffer(size);
            ok!(typed!(T, csrsv_analysis(h, OP_N, n as i32, nnz, d, dv, dp, di, info, FORCE, AUTO, buf)));
            let b = |p: i32| if p < 0 { -1 } else { p + base as i32 };
            let status = |p: i32| if p < 0 { rocsparse_status_success } else { rocsparse_status_zero_pivot };
            for mode in [HOST, DEVICE] {
                let got = pivot(h, mode, |p| unsafe { rocsparse_csrsv_zero_pivot(h, d, info, p) });
                assert_eq!(got, (status(at_analysis), b(at_analysis)), "analysis pivot, base {base}");
            }
            let x = vec![T::one(); n];
            let (dx, dy) = (dev(&x), dev(&vec![T::zero(); n]));
            let one = T::one();
            ok!(typed!(
                T,
                csrsv_solve(h, OP_N, n as i32, nnz, &one as *const T, d, dv, dp, di, info, dx, dy, AUTO, buf)
            ));
            for mode in [HOST, DEVICE] {
                let got = pivot(h, mode, |p| unsafe { rocsparse_csrsv_zero_pivot(h, d, info, p) });
                assert_eq!(got, (status(at_solve), b(at_solve)), "solve pivot, base {base}");
            }
            // The solution past the pivots is rocSPARSE's too (zero diagonal values taken as one, missing ones
            // as no division).
            let (want, p) = csrsv_amd(&a, false, false, OP_N, one, &x, 1);
            assert_eq!(p, at_solve);
            same(&get(dy, n), &want, "csrsv with pivots");
            let dy = dev(&vec![T::zero(); n]);
            // A unit diagonal has no pivots.
            let du = tri_descr(base, false, true);
            ok!(typed!(T, csrsv_analysis(h, OP_N, n as i32, nnz, du, dv, dp, di, info, FORCE, AUTO, buf)));
            ok!(typed!(
                T,
                csrsv_solve(h, OP_N, n as i32, nnz, &one as *const T, du, dv, dp, di, info, dx, dy, AUTO, buf)
            ));
            let got = pivot(h, HOST, |p| unsafe { rocsparse_csrsv_zero_pivot(h, du, info, p) });
            assert_eq!(got, (rocsparse_status_success, -1));
            done(du, info);
            unsafe { rocsparse_destroy_mat_descr(d) };
            for p in [dv as *mut u8, dp as _, di as _, dx as _, dy as _, buf as _] {
                get(p, 0);
            }
        }
    }
}

#[test]
fn csrsv_reports_zero_pivots() {
    each_type!(csrsv_pivots);
}

#[test]
fn reuse_shares_analyses_between_families() {
    // rocSPARSE's reuse policy: csrsv's analysis of the lower triangle takes csrsm's (and so none of its own zero
    // pivot, found at analysis); csrsm's takes csrsv's; force makes the family's own.
    let Some(h) = setup() else { return };
    let n = 20;
    let a = pivot_matrix::<f64>(n, 6, n);
    let (dv, dp, di) = (dev(&a.val), dev(&a.ptr), dev(&a.ind));
    let (d, info) = (tri_descr(0, false, false), info());
    let (ni, nnz) = (n as i32, a.nnz() as i32);
    let b: Vec<f64> = Rng::new(3).values(n * 4);
    let db = dev(&b);
    let mut size = 0usize;
    ok!(rocsparse_dcsrsm_buffer_size(h, OP_N, OP_N, ni, 4, nnz, &1.0, d, dv, dp, di, db, ni, info, AUTO, &mut size));
    let buf = buffer(size.max(4096));
    ok!(rocsparse_dcsrsm_analysis(h, OP_N, OP_N, ni, 4, nnz, &1.0, d, dv, dp, di, db, ni, info, REUSE, AUTO, buf));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_csrsm_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 6));
    // A solve of a family with no analysis is refused.
    let x = vec![1.0f64; n];
    let (dx, dy) = (dev(&x), dev(&vec![0.0f64; n]));
    let s = unsafe { rocsparse_dcsrsv_solve(h, OP_N, ni, nnz, &1.0, d, dv, dp, di, info, dx, dy, AUTO, buf) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    ok!(rocsparse_dcsrsv_analysis(h, OP_N, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_csrsv_zero_pivot(h, d, info, p) });
    assert_eq!(got, (rocsparse_status_success, -1), "csrsv took csrsm's analysis");
    ok!(rocsparse_dcsrsv_solve(h, OP_N, ni, nnz, &1.0, d, dv, dp, di, info, dx, dy, AUTO, buf));
    let (want, _) = csrsv_amd(&a, false, false, OP_N, 1.0, &x, 1);
    same(&get(dy, n), &want, "csrsv on csrsm's analysis");
    let dy = dev(&vec![0.0f64; n]);
    ok!(rocsparse_dcsrsv_analysis(h, OP_N, ni, nnz, d, dv, dp, di, info, FORCE, AUTO, buf));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_csrsv_zero_pivot(h, d, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 6), "csrsv's own analysis");
    // Clearing csrsm leaves csrsv's.
    ok!(rocsparse_csrsm_clear(h, info));
    ok!(rocsparse_dcsrsv_solve(h, OP_N, ni, nnz, &1.0, d, dv, dp, di, info, dx, dy, AUTO, buf));
    done(d, info);
    for p in [dv as *mut u8, dp as _, di as _, db as _, dx as _, dy as _, buf as _] {
        get(p, 0);
    }
}

/// `bsrsv_rocsparse` in the precision of `T`.
fn bsrsv_amd<T: V>(a: &Bsr<T>, column: bool, upper: bool, unit: bool, op: u32, alpha: T, x: &[T]) -> (Vec<T>, i32) {
    match T::C {
        's' | 'c' => bsrsv_rocsparse::<f32, T>(a, column, upper, unit, op, alpha, x),
        _ => bsrsv_rocsparse::<f64, T>(a, column, upper, unit, op, alpha, x),
    }
}

fn bsrsv<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(5);
    let alpha: T = r.value();
    // Blocks of the three shared-memory sizes and of the general kernel.
    for (mb, bs, column) in
        [(12, 1, false), (12, 3, false), (12, 2, true), (6, 11, true), (5, 20, false), (3, 37, false)]
    {
        let n = mb * bs;
        let a = Bsr::<T>::random(mb, bs, 0.3, column, 6);
        let x: Vec<T> = r.values(n);
        let dir = column as u32;
        for base in [0u32, 1] {
            let (bp, bi) = a.based(base as i32);
            let (dv, dp, di, dx) = (dev(&a.val), dev(&bp), dev(&bi), dev(&x));
            for trans in [OP_N, OP_T] {
                for (upper, unit) in [(false, false), (true, false), (false, true), (true, true)] {
                    let (d, info) = (tri_descr(base, upper, unit), info());
                    let (mbi, nnzb, bsi) = (mb as i32, a.nnzb() as i32, bs as i32);
                    let mut size = 0usize;
                    ok!(typed!(T, bsrsv_buffer_size(h, dir, trans, mbi, nnzb, d, dv, dp, di, bsi, info, &mut size)));
                    let buf = buffer(size);
                    ok!(typed!(
                        T,
                        bsrsv_analysis(h, dir, trans, mbi, nnzb, d, dv, dp, di, bsi, info, REUSE, AUTO, buf)
                    ));
                    let dy = dev(&vec![T::zero(); n]);
                    let al = &alpha as *const T;
                    ok!(typed!(
                        T,
                        bsrsv_solve(h, dir, trans, mbi, nnzb, al, d, dv, dp, di, bsi, info, dx, dy, AUTO, buf)
                    ));
                    let (want, _) = bsrsv_amd(&a, column, upper, unit, trans, alpha, &x);
                    let what = format!("bsrsv bs {bs} dir {dir} base {base} trans {trans} upper {upper} unit {unit}");
                    same(&get(dy, n), &want, &what);
                    let got = pivot(h, DEVICE, |p| unsafe { rocsparse_bsrsv_zero_pivot(h, info, p) });
                    assert_eq!(got, (rocsparse_status_success, -1));
                    if T::COMPLEX {
                        let s = typed!(
                            T,
                            bsrsv_solve(h, dir, OP_C, mbi, nnzb, al, d, dv, dp, di, bsi, info, dx, dy, AUTO, buf)
                        );
                        assert_eq!(s, rocsparse_status_not_implemented, "bsrsv conjugate transpose");
                    }
                    ok!(rocsparse_bsrsv_clear(h, info));
                    get(buf as *mut u8, 0);
                    done(d, info);
                }
            }
            for p in [dv as *mut u8, dp as _, di as _, dx as _] {
                get(p, 0);
            }
        }
    }
}

#[test]
fn bsrsv_matches_rocsparse() {
    each_type!(bsrsv);
}

#[test]
fn bsrsv_reports_zero_pivots() {
    let Some(h) = setup() else { return };
    // Block row 2's diagonal block has a zero on its diagonal; block row 4 has no diagonal block.
    let mut a = Bsr::<f64>::random(6, 2, 0.3, false, 7);
    let k2 = (a.ptr[2]..a.ptr[3]).find(|&k| a.ind[k as usize] == 2).unwrap() as usize;
    a.val[k2 * 4 + 3] = 0.0;
    let k4 = (a.ptr[4]..a.ptr[5]).find(|&k| a.ind[k as usize] == 4).unwrap() as usize;
    a.ind.remove(k4);
    a.val.drain(k4 * 4..k4 * 4 + 4);
    for p in &mut a.ptr[5..] {
        *p -= 1;
    }
    let (dv, dp, di) = (dev(&a.val), dev(&a.ptr), dev(&a.ind));
    let (d, info) = (tri_descr(0, false, false), info());
    let nnzb = a.nnzb() as i32;
    let mut size = 0usize;
    ok!(rocsparse_dbsrsv_buffer_size(h, 0, OP_N, 6, nnzb, d, dv, dp, di, 2, info, &mut size));
    let buf = buffer(size);
    ok!(rocsparse_dbsrsv_analysis(h, 0, OP_N, 6, nnzb, d, dv, dp, di, 2, info, REUSE, AUTO, buf));
    let got = pivot(h, HOST, |p| unsafe { rocsparse_bsrsv_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 4));
    let x = [1.0f64; 12];
    let (dx, dy) = (dev(&x), dev(&[0.0f64; 12]));
    ok!(rocsparse_dbsrsv_solve(h, 0, OP_N, 6, nnzb, &1.0, d, dv, dp, di, 2, info, dx, dy, AUTO, buf));
    let got = pivot(h, DEVICE, |p| unsafe { rocsparse_bsrsv_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 2));
    let (want, p) = bsrsv_amd(&a, false, false, false, OP_N, 1.0, &x);
    assert_eq!(p, 2);
    same(&get(dy, 12), &want, "bsrsv with pivots");
    done(d, info);
    for p in [dv as *mut u8, dp as _, di as _, dx as _, buf as _] {
        get(p, 0);
    }
}

/// `csrsm_rocsparse` in the precision of `T`.
#[allow(clippy::too_many_arguments)]
fn csrsm_amd<T: V>(
    a: &Csr<T>,
    upper: bool,
    unit: bool,
    ta: u32,
    tb: u32,
    nrhs: usize,
    alpha: T,
    b: &[T],
    ld: usize,
) -> (Vec<T>, i32) {
    match T::C {
        's' | 'c' => csrsm_rocsparse::<f32, T>(a, upper, unit, ta, tb, nrhs, alpha, b, ld),
        _ => csrsm_rocsparse::<f64, T>(a, upper, unit, ta, tb, nrhs, alpha, b, ld),
    }
}

fn csrsm<T: V>() {
    let Some(h) = setup() else { return };
    let m = 40;
    let a = Csr::<T>::random(m, m, 0.1, true, 11);
    let mut r = Rng::new(12);
    let alpha: T = r.value();
    for base in [0u32, 1] {
        let (bp, bi) = a.based(base as i32);
        let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
        for ta in ops::<T>() {
            for tb in ops::<T>() {
                for (nrhs, upper, unit) in
                    [(5, false, false), (3, true, true), (1, true, false), (1, false, false), (300, true, false)]
                {
                    let ld = if tb == OP_N { m + 3 } else { nrhs + 2 };
                    let cols = if tb == OP_N { nrhs } else { m };
                    let b: Vec<T> = r.values(ld * cols);
                    let db = dev(&b);
                    let (d, info) = (tri_descr(base, upper, unit), info());
                    let (mi, ni, nnz, ldi) = (m as i32, nrhs as i32, a.nnz() as i32, ld as i32);
                    let al = &alpha as *const T;
                    let mut size = 0usize;
                    ok!(typed!(
                        T,
                        csrsm_buffer_size(h, ta, tb, mi, ni, nnz, al, d, dv, dp, di, db, ldi, info, AUTO, &mut size)
                    ));
                    let buf = buffer(size);
                    ok!(typed!(
                        T,
                        csrsm_analysis(h, ta, tb, mi, ni, nnz, al, d, dv, dp, di, db, ldi, info, REUSE, AUTO, buf)
                    ));
                    ok!(typed!(T, csrsm_solve(h, ta, tb, mi, ni, nnz, al, d, dv, dp, di, db, ldi, info, AUTO, buf)));
                    let (want, _) = csrsm_amd(&a, upper, unit, ta, tb, nrhs, alpha, &b, ld);
                    let what = format!("csrsm base {base} ta {ta} tb {tb} nrhs {nrhs} upper {upper} unit {unit}");
                    same(&get(db, ld * cols), &want, &what);
                    let got = pivot(h, HOST, |p| unsafe { rocsparse_csrsm_zero_pivot(h, info, p) });
                    assert_eq!(got, (rocsparse_status_success, -1));
                    ok!(rocsparse_csrsm_clear(h, info));
                    get(buf as *mut u8, 0);
                    done(d, info);
                }
            }
        }
        for p in [dv as *mut u8, dp as _, di as _] {
            get(p, 0);
        }
    }
}

#[test]
fn csrsm_matches_rocsparse() {
    each_type!(csrsm);
}

#[test]
fn csrsm_reads_one_conjugate_transposed_right_hand_side_conjugated() {
    // One right-hand side goes through csrsv's kernel (csrsm_solve_core); a conjugate-transposed B is read
    // conjugated, as with more right-hand sides (rocSPARSE 7.2.4 reads it as it is).
    let Some(h) = setup() else { return };
    type Z = rocsparse_double_complex;
    let m = 10;
    let a = Csr::<Z>::random(m, m, 0.2, true, 13);
    let mut r = Rng::new(14);
    let b: Vec<Z> = r.values(m);
    let (dv, dp, di, db) = (dev(&a.val), dev(&a.ptr), dev(&a.ind), dev(&b));
    let (d, info) = (tri_descr(0, false, false), info());
    let one = Z::one();
    let nnz = a.nnz() as i32;
    let mut size = 0usize;
    ok!(rocsparse_zcsrsm_buffer_size(
        h, OP_N, OP_C, m as i32, 1, nnz, &one, d, dv, dp, di, db, 1, info, AUTO, &mut size
    ));
    let buf = buffer(size);
    ok!(rocsparse_zcsrsm_analysis(h, OP_N, OP_C, m as i32, 1, nnz, &one, d, dv, dp, di, db, 1, info, FORCE, AUTO, buf));
    ok!(rocsparse_zcsrsm_solve(h, OP_N, OP_C, m as i32, 1, nnz, &one, d, dv, dp, di, db, 1, info, AUTO, buf));
    let bc: Vec<Z> = b.iter().map(|v| v.conj()).collect();
    let want = tri_solve(&op_tri(&a.dense(), m, false, false, OP_N), m, &bc);
    close(&get(db, m), &want, "csrsm conjugate transpose, one right-hand side");
    done(d, info);
    for p in [dv as *mut u8, dp as _, di as _, buf as _] {
        get(p, 0);
    }
}

/// `bsrsm_rocsparse` in the precision of `T`.
#[allow(clippy::too_many_arguments)]
fn bsrsm_amd<T: V>(
    a: &Bsr<T>,
    column: bool,
    upper: bool,
    unit: bool,
    op: u32,
    nrhs: usize,
    alpha: T,
    b: &[T],
) -> (Vec<T>, i32) {
    match T::C {
        's' | 'c' => bsrsm_rocsparse::<f32, T>(a, column, upper, unit, op, nrhs, alpha, b),
        _ => bsrsm_rocsparse::<f64, T>(a, column, upper, unit, op, nrhs, alpha, b),
    }
}

fn bsrsm<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(15);
    let alpha: T = r.value();
    for (mb, bs, column) in [(8, 1, false), (8, 3, true), (4, 9, false)] {
        let m = mb * bs;
        let a = Bsr::<T>::random(mb, bs, 0.3, column, 16);
        for base in [0u32, 1] {
            let (bp, bi) = a.based(base as i32);
            let (dv, dp, di) = (dev(&a.val), dev(&bp), dev(&bi));
            // rocSPARSE solves the conjugate transpose of A as A itself (rocsparse_bsrsm_template_large.cpp:204-218).
            for ta in ops::<T>() {
                for tx in ops::<T>() {
                    for (nrhs, upper, unit) in [(4, false, false), (2, true, true), (20, true, false)] {
                        let ld = if tx == OP_N { m + 1 } else { nrhs + 1 };
                        let cols = if tx == OP_N { nrhs } else { m };
                        let b: Vec<T> = r.values(ld * cols);
                        let (db, dx) = (dev(&b), dev(&vec![T::zero(); ld * cols]));
                        let (d, info) = (tri_descr(base, upper, unit), info());
                        let (dir, mbi, ni, nnzb, bsi, ldi) =
                            (column as u32, mb as i32, nrhs as i32, a.nnzb() as i32, bs as i32, ld as i32);
                        let mut size = 0usize;
                        ok!(typed!(
                            T,
                            bsrsm_buffer_size(h, dir, ta, tx, mbi, ni, nnzb, d, dv, dp, di, bsi, info, &mut size)
                        ));
                        let buf = buffer(size);
                        ok!(typed!(
                            T,
                            bsrsm_analysis(h, dir, ta, tx, mbi, ni, nnzb, d, dv, dp, di, bsi, info, REUSE, AUTO, buf)
                        ));
                        let al = &alpha as *const T;
                        ok!(typed!(
                            T,
                            bsrsm_solve(
                                h, dir, ta, tx, mbi, ni, nnzb, al, d, dv, dp, di, bsi, info, db, ldi, dx, ldi, AUTO,
                                buf
                            )
                        ));
                        // B and X: column-major m x nrhs for op(X) = X, else row-major (nrhs x m column-major).
                        let at = |i: usize, j: usize| if tx == OP_N { j * ld + i } else { i * ld + j };
                        let bl: Vec<T> = (0..m * nrhs).map(|k| b[at(k / nrhs, k % nrhs)]).collect();
                        let solved = if ta == OP_C { OP_N } else { ta };
                        let (xl, _) = bsrsm_amd(&a, column, upper, unit, solved, nrhs, alpha, &bl);
                        let got = get(dx, ld * cols);
                        let got: Vec<T> = (0..m * nrhs).map(|k| got[at(k / nrhs, k % nrhs)]).collect();
                        let what = format!("bsrsm bs {bs} base {base} ta {ta} tx {tx} nrhs {nrhs} upper {upper}");
                        same(&got, &xl, &what);
                        let got = pivot(h, DEVICE, |p| unsafe { rocsparse_bsrsm_zero_pivot(h, info, p) });
                        assert_eq!(got, (rocsparse_status_success, -1));
                        ok!(rocsparse_bsrsm_clear(h, info));
                        get(db, 0);
                        get(buf as *mut u8, 0);
                        done(d, info);
                    }
                }
            }
            for p in [dv as *mut u8, dp as _, di as _] {
                get(p, 0);
            }
        }
    }
}

#[test]
fn bsrsm_matches_rocsparse() {
    each_type!(bsrsm);
}

fn csritsv<T: V>() {
    let Some(h) = setup() else { return };
    let n = 30;
    // Mostly a general matrix whose triangle is used; once a triangular one.
    let full = Csr::<T>::random(n, n, 0.1, true, 21);
    let mut r = Rng::new(22);
    let x: Vec<T> = r.values(n);
    let alpha: T = r.value();
    for base in [0u32, 1] {
        for trans in ops::<T>() {
            for (upper, unit, triangular) in
                [(false, false, false), (true, false, false), (false, true, false), (true, true, true)]
            {
                let a = if triangular { full.triangle(upper) } else { full.clone() };
                let (bp, bi) = a.based(base as i32);
                let (dv, dp, di, dx) = (dev(&a.val), dev(&bp), dev(&bi), dev(&x));
                let (d, info) = (tri_descr(base, upper, unit), info());
                if triangular {
                    ok!(rocsparse_set_mat_type(d, rocsparse_matrix_type_::rocsparse_matrix_type_triangular));
                }
                let (ni, nnz) = (n as i32, a.nnz() as i32);
                let mut size = 0usize;
                ok!(typed!(T, csritsv_buffer_size(h, trans, ni, nnz, d, dv, dp, di, info, &mut size)));
                let buf = buffer(size);
                ok!(typed!(T, csritsv_analysis(h, trans, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf)));
                let dy = dev(&vec![T::zero(); n]);
                let tol = <T as V>::EPS / 100.0;
                let mut iters = 2 * n as i32;
                let mut history = vec![0f64; iters as usize];
                let al = &alpha as *const T;
                // The tolerance and history are of the real type of T.
                if matches!(T::C, 's' | 'c') {
                    let (tol32, mut h32) = (tol as f32, vec![0f32; iters as usize]);
                    ok!(typed!(
                        T,
                        csritsv_solve(
                            h,
                            &mut iters,
                            &tol32 as *const f32,
                            h32.as_mut_ptr(),
                            trans,
                            ni,
                            nnz,
                            al,
                            d,
                            dv,
                            dp,
                            di,
                            info,
                            dx,
                            dy,
                            AUTO,
                            buf
                        )
                    ));
                    history = h32.iter().map(|v| *v as f64).collect();
                } else {
                    ok!(typed!(
                        T,
                        csritsv_solve(
                            h,
                            &mut iters,
                            &tol as *const f64,
                            history.as_mut_ptr(),
                            trans,
                            ni,
                            nnz,
                            al,
                            d,
                            dv,
                            dp,
                            di,
                            info,
                            dx,
                            dy,
                            AUTO,
                            buf
                        )
                    ));
                }
                assert!(iters < 2 * n as i32, "csritsv converges: {iters}");
                assert!(history[0] > 0.0);
                let want = tri_solve(&op_tri(&full.dense(), n, upper, unit, trans), n, &scale(alpha, &x));
                let what = format!("csritsv base {base} trans {trans} upper {upper} unit {unit} tri {triangular}");
                close(&get(dy, n), &want, &what);
                let got = pivot(h, HOST, |p| unsafe { rocsparse_csritsv_zero_pivot(h, d, info, p) });
                assert_eq!(got, (rocsparse_status_success, -1));
                ok!(rocsparse_csritsv_clear(h, d, info));
                done(d, info);
                for p in [dv as *mut u8, dp as _, di as _, dx as _, buf as _] {
                    get(p, 0);
                }
            }
        }
    }
}

#[test]
fn csritsv_matches_the_cpu() {
    each_type!(csritsv);
}

#[test]
fn csritsv_solve_ex_free_iterations_and_pivots() {
    let Some(h) = setup() else { return };
    let n = 20;
    let a = Csr::<f64>::random(n, n, 0.15, true, 23);
    let x = Rng::new(24).values::<f64>(n);
    let (dv, dp, di, dx) = (dev(&a.val), dev(&a.ptr), dev(&a.ind), dev(&x));
    let (d, info) = (tri_descr(0, false, false), info());
    let buf = buffer(1 << 16);
    let nnz = a.nnz() as i32;
    let dy = dev(&vec![0.0f64; n]);
    let mut iters = n as i32;
    // As rocSPARSE, no solve before an analysis.
    let s = unsafe {
        rocsparse_dcsritsv_solve_ex(
            h,
            &mut iters,
            2,
            null(),
            null_mut(),
            OP_N,
            n as i32,
            nnz,
            &1.0,
            d,
            dv,
            dp,
            di,
            info,
            dx,
            dy,
            AUTO,
            buf,
        )
    };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    ok!(rocsparse_dcsritsv_analysis(h, OP_N, n as i32, nnz, d, dv, dp, di, info, REUSE, AUTO, buf));
    // No tolerance: every iteration is made; device pointer mode for alpha.
    pointer_mode(h, DEVICE);
    let da = dev(&[1.0f64]);
    ok!(rocsparse_dcsritsv_solve_ex(
        h,
        &mut iters,
        2,
        null(),
        null_mut(),
        OP_N,
        n as i32,
        nnz,
        da,
        d,
        dv,
        dp,
        di,
        info,
        dx,
        dy,
        AUTO,
        buf
    ));
    pointer_mode(h, HOST);
    assert_eq!(iters, n as i32);
    let want = tri_solve(&op_tri(&a.dense(), n, false, false, OP_N), n, &x);
    close(&get(dy, n), &want, "csritsv_solve_ex");
    // A zero diagonal: a zero pivot, no iterations.
    let mut z = a.clone();
    let k = (z.ptr[6]..z.ptr[7]).find(|&k| z.ind[k as usize] == 6).unwrap() as usize;
    z.val[k] = 0.0;
    let dz = dev(&z.val);
    let dy = dev(&vec![0.0f64; n]);
    let mut iters = 5;
    ok!(rocsparse_dcsritsv_solve(
        h,
        &mut iters,
        null(),
        null_mut(),
        OP_N,
        n as i32,
        nnz,
        &1.0,
        d,
        dz,
        dp,
        di,
        info,
        dx,
        dy,
        AUTO,
        buf
    ));
    let got = pivot(h, DEVICE, |p| unsafe { rocsparse_csritsv_zero_pivot(h, d, info, p) });
    assert_eq!(got, (rocsparse_status_zero_pivot, 6));
    assert_eq!(get(dy, n), vec![0.0; n]);
    done(d, info);
    for p in [dv as *mut u8, dp as _, di as _, dx as _, da as _, dz as _, buf as _] {
        get(p, 0);
    }
}

#[test]
fn argument_checks() {
    let Some(h) = setup() else { return };
    let (d, info) = (tri_descr(0, false, false), info());
    let mut size = 0usize;
    let p = 0x1000 as *const f64;
    let (ip, buf) = (0x1000 as *const i32, 0x1000 as *mut c_void);
    let s = unsafe { rocsparse_dcsrsv_buffer_size(null_mut(), OP_N, 4, 4, d, p, ip, ip, info, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_handle);
    let s = unsafe { rocsparse_dcsrsv_buffer_size(h, OP_N, -1, 4, d, p, ip, ip, info, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size);
    let s = unsafe { rocsparse_dcsrsv_buffer_size(h, 7, 4, 4, d, p, ip, ip, info, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_value);
    let s = unsafe { rocsparse_dcsrsv_buffer_size(h, OP_N, 4, 4, d, null(), ip, ip, info, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_dcsrsv_buffer_size(h, OP_N, 4, 4, d, p, ip, ip, info, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_dcsrsv_analysis(h, OP_N, 4, 4, d, p, ip, ip, info, REUSE, AUTO, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_dcsrsv_solve(h, OP_N, 4, 4, null(), d, p, ip, ip, info, p, p as _, AUTO, buf) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    // Quick returns: nothing is read.
    ok!(rocsparse_dcsrsv_solve(h, OP_N, 0, 0, &1.0, d, null(), null(), null(), info, null(), null_mut(), AUTO, buf));
    ok!(rocsparse_dbsrsm_solve(
        h,
        0,
        OP_N,
        OP_N,
        0,
        3,
        0,
        &1.0,
        d,
        null(),
        null(),
        null(),
        2,
        info,
        null(),
        1,
        null_mut(),
        1,
        AUTO,
        buf
    ));
    let s = unsafe { rocsparse_dbsrsv_buffer_size(h, 0, OP_N, 2, 2, d, p, ip, ip, 0, info, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size);
    let s = unsafe { rocsparse_dbsrsv_buffer_size(h, 2, OP_N, 2, 2, d, p, ip, ip, 2, info, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_value);
    let s = unsafe { rocsparse_dcsrsm_solve(h, OP_N, OP_N, 4, 2, 4, &1.0, d, p, ip, ip, p as _, 3, info, AUTO, buf) };
    assert_eq!(s, rocsparse_status_invalid_size, "ldb < m");
    // Matrix types and storage.
    ok!(rocsparse_set_mat_type(d, rocsparse_matrix_type_::rocsparse_matrix_type_symmetric));
    let s = unsafe { rocsparse_dcsrsv_buffer_size(h, OP_N, 4, 4, d, p, ip, ip, info, &mut size) };
    assert_eq!(s, rocsparse_status_not_implemented);
    let s = unsafe { rocsparse_dcsritsv_buffer_size(h, OP_N, 4, 4, d, p, ip, ip, info, &mut size) };
    assert_eq!(s, rocsparse_status_not_implemented);
    ok!(rocsparse_set_mat_type(d, rocsparse_matrix_type_::rocsparse_matrix_type_general));
    ok!(rocsparse_set_mat_storage_mode(d, rocsparse_storage_mode_::rocsparse_storage_mode_unsorted));
    let s = unsafe { rocsparse_dcsrsv_buffer_size(h, OP_N, 4, 4, d, p, ip, ip, info, &mut size) };
    assert_eq!(s, rocsparse_status_requires_sorted_storage);
    // Pivots of an info with no analysis.
    let got = pivot(h, HOST, |p| unsafe { rocsparse_csrsm_zero_pivot(h, info, p) });
    assert_eq!(got, (rocsparse_status_success, -1));
    let s = unsafe { rocsparse_csrsv_zero_pivot(h, d, info, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_bsrsv_zero_pivot(h, null_mut(), &mut 0) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    done(d, info);
}
