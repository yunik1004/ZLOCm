//! zlocm's rocSOLVER: the eigenproblem routines (the tridiagonal and bidiagonal solvers, and the drivers of the
//! Hermitian and generalized Hermitian-definite eigenproblems with their Jacobi, divide-and-conquer and subset forms),
//! in every precision and form, against CPU references. The tests fail without a CUDA device.
// Index loops over a batch's parallel arrays read best; the calls' signatures are rocSOLVER's.
#![allow(clippy::needless_range_loop, clippy::type_complexity, clippy::too_many_arguments)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/rocblas_mock.rs"]
mod rocblas;
#[path = "common/rocsolver.rs"]
mod rocsolver;

use rocsolver::*;

type H = Handle;

/// A random unreduced symmetric tridiagonal matrix: (d, e).
fn tri_de(n: usize, rng: &mut Rng) -> (Vec<f64>, Vec<f64>) {
    let d = (0..n).map(|_| rng.f() * 2.0).collect();
    let e = (0..n.saturating_sub(1)).map(|_| 0.3 + 0.7 * rng.f().abs()).collect();
    (d, e)
}

/// The rocblas_evect values.
const ORIGINAL: u32 = 211;
const TRIDIAGONAL: u32 = 212;
const NONE: u32 = 213;

#[test]
fn sterf_computes_tridiagonal_eigenvalues() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        let mut rng = Rng(40);
        for n in [1, 2, 7, 40, 100] {
            let (d0, e0) = tri_de(n, &mut rng);
            let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
            let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
            let info = dev_info::<i32>(1);
            let st = rs!(format!("rocsolver_{}sterf", T::P), (H, i32, *mut T::R, *mut T::R, *mut i32);
                h, n as i32, d.ptr(), e.ptr(), info.ptr());
            assert_eq!(st, 0);
            assert_eq!(get_ints(&info, 0, 1)[0], 0);
            close_v(&get_reals::<T>(&d, 0, n), &eigvals(&tridiag(&d0, &e0)), tol::<T>(n), &format!("sterf n {n}"));
        }
    }
    each_real!(one, h);
}

#[test]
fn steqr_stedc_and_stedcj_compute_tridiagonal_eigenpairs() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(41);
        for r in ["steqr", "stedc", "stedcj"] {
            // 16 and up: stedc's divide and conquer (100: three levels of merges)
            for n in [1, 6, 16, 40, 100] {
                for evect in [NONE, TRIDIAGONAL, ORIGINAL] {
                    let (d0, e0) = tri_de(n, &mut rng);
                    let t = tridiag(&d0, &e0);
                    let q0 = unitary::<T>(n, &mut rng);
                    let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
                    let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
                    let ldc = n + 1;
                    let c = dev_mats::<T>(std::slice::from_ref(&q0), ldc);
                    let info = dev_info::<i32>(1);
                    let name = format!("rocsolver_{}{r}", T::P);
                    let st = rs!(name, (H, u32, i32, *mut T::R, *mut T::R, *mut T, i32, *mut i32);
                        h, evect, n as i32, d.ptr(), e.ptr(), c.ptr(), ldc as i32, info.ptr());
                    assert_eq!(st, 0, "{name}");
                    assert_eq!(get_ints(&info, 0, 1)[0], 0);
                    let w = get_reals::<T>(&d, 0, n);
                    close_v(&w, &eigvals(&t), tol::<T>(n), &format!("{name} eigenvalues"));
                    let got = get_mat::<T>(&c, 0, n, n, ldc);
                    // without vectors C is not referenced, stedcj's included
                    let original = evect == ORIGINAL;
                    match evect {
                        TRIDIAGONAL => eigpairs::<T>(&t, &got, &w, &format!("{name} vectors of T")),
                        _ if original => {
                            eigpairs::<T>(&q0.mul(&t).mul(&q0.h()), &got, &w, &format!("{name} vectors of A"))
                        }
                        _ => same::<T>(&got, &q0, &format!("{name} keeps C without vectors")),
                    }
                    kept_junk::<T>(&c, 0, n, n, ldc);
                }
            }
        }
    }
    each_type!(all, h);
}

/// sterf and steqr scale a block whose norm is out of range (above ssfmax or below ssfmin) towards that bound and
/// back over the whole block, as LAPACK's do, in rocSOLVER's GPU and hybrid modes: the eigenvalues are the unscaled
/// matrix's times the factor. (rocSOLVER 7.2.4 scales away from the bound, overflowing a single-precision block of
/// norm 1e25, and its steqr un-scales from the last iteration's start only, leaving the rest of the block scaled.)
#[test]
fn sterf_and_steqr_scale_an_out_of_range_block_and_back() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(42);
        // beyond ssfmax and below ssfmin of the precision
        let factors = if T::EPS > 1e-10 { [1e25, 1e-12] } else { [1e200, 1e-200] };
        // rocsolver_function steqr (404), sterf (403); rocsolver_alg_mode gpu (291), hybrid (292)
        for mode in [291u32, 292] {
            for func in [403u32, 404] {
                assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, func, mode), 0);
            }
            for n in [3, 9, 40] {
                for f in factors {
                    for evect in [NONE, TRIDIAGONAL, ORIGINAL] {
                        let (d0, e0) = tri_de(n, &mut rng);
                        let t = tridiag(&d0, &e0);
                        let ds: Vec<f64> = d0.iter().map(|x| x * f).collect();
                        let es: Vec<f64> = e0.iter().map(|x| x * f).collect();
                        let d = dev_reals::<T>(std::slice::from_ref(&ds), n);
                        let e = dev_reals::<T>(std::slice::from_ref(&es), n);
                        let c = dev_mats::<T>(&[M::eye(n)], n);
                        let info = dev_info::<i32>(1);
                        let name = format!("rocsolver_{}steqr", T::P);
                        let st = rs!(name, (H, u32, i32, *mut T::R, *mut T::R, *mut T, i32, *mut i32);
                            h, evect, n as i32, d.ptr(), e.ptr(), c.ptr(), n as i32, info.ptr());
                        assert_eq!(st, 0, "{name}");
                        assert_eq!(get_ints(&info, 0, 1)[0], 0);
                        let w: Vec<f64> = get_reals::<T>(&d, 0, n).iter().map(|x| x / f).collect();
                        let what = format!("{name} n {n} scaled by {f:e} (evect {evect}, mode {mode})");
                        close_v(&w, &eigvals(&t), tol::<T>(n), &what);
                        if evect != NONE {
                            eigpairs::<T>(&t, &get_mat::<T>(&c, 0, n, n, n), &w, &what);
                        }
                    }
                }
            }
        }
        for func in [403u32, 404] {
            assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, func, 291u32), 0);
        }
    }
    each_type!(all, h);
}

#[test]
fn stedcj_solves_split_matrices_and_leaves_a_null_c() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(43);
        // 100: four levels of merges in the first split block; zeros in E split it into independent blocks of
        // 37, 2, 1 and 60 rows
        let n = 100;
        for evect in [NONE, TRIDIAGONAL, ORIGINAL] {
            let (d0, mut e0) = tri_de(n, &mut rng);
            for i in [36, 38, 39] {
                e0[i] = 0.0;
            }
            let t = tridiag(&d0, &e0);
            let q0 = unitary::<T>(n, &mut rng);
            let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
            let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
            let ldc = n + 2;
            let c = dev_mats::<T>(std::slice::from_ref(&q0), ldc);
            let info = dev_info::<i32>(1);
            let name = format!("rocsolver_{}stedcj", T::P);
            let cp = if evect == NONE { std::ptr::null_mut() } else { c.ptr() };
            let st = rs!(name, (H, u32, i32, *mut T::R, *mut T::R, *mut T, i32, *mut i32);
                h, evect, n as i32, d.ptr(), e.ptr(), cp, ldc as i32, info.ptr());
            assert_eq!(st, 0, "{name}");
            assert_eq!(get_ints(&info, 0, 1)[0], 0);
            let w = get_reals::<T>(&d, 0, n);
            close_v(&w, &eigvals(&t), tol::<T>(n), &format!("{name} split eigenvalues (evect {evect})"));
            let got = get_mat::<T>(&c, 0, n, n, ldc);
            match evect {
                TRIDIAGONAL => eigpairs::<T>(&t, &got, &w, &format!("{name} split vectors of T")),
                ORIGINAL => eigpairs::<T>(&q0.mul(&t).mul(&q0.h()), &got, &w, &format!("{name} split vectors of A")),
                _ => same::<T>(&got, &q0, &format!("{name} without C")),
            }
            kept_junk::<T>(&c, 0, n, n, ldc);
        }
    }
    each_type!(all, h);
}

/// The rocblas_erange values and the selection of `w` (ascending) they make.
fn select(w: &[f64], erange: u32, vl: f64, vu: f64, il: usize, iu: usize) -> Vec<f64> {
    match erange {
        231 => w.to_vec(),
        232 => w.iter().copied().filter(|&x| x > vl && x <= vu).collect(),
        _ => w[il - 1..iu].to_vec(),
    }
}

/// The eigenvalues (ascending) of the symmetric tridiagonal (d, e), by bisection on Sturm counts in f64.
fn tri_eigvals(d: &[f64], e: &[f64]) -> Vec<f64> {
    let n = d.len();
    // the eigenvalues below x
    let below = |x: f64| {
        let mut c = 0;
        let mut t = 1.0;
        for i in 0..n {
            let e2 = if i == 0 { 0.0 } else { e[i - 1] * e[i - 1] };
            t = d[i] - x - if i == 0 { 0.0 } else { e2 / t };
            if t == 0.0 {
                t = -1e-300;
            }
            if t < 0.0 {
                c += 1;
            }
        }
        c
    };
    let r = |i: usize| (if i > 0 { e[i - 1].abs() } else { 0.0 }) + (if i + 1 < n { e[i].abs() } else { 0.0 });
    let lo0 = (0..n).map(|i| d[i] - r(i)).fold(f64::INFINITY, f64::min) - 1.0;
    let hi0 = (0..n).map(|i| d[i] + r(i)).fold(f64::NEG_INFINITY, f64::max) + 1.0;
    (0..n)
        .map(|k| {
            let (mut lo, mut hi) = (lo0, hi0);
            for _ in 0..200 {
                let mid = 0.5 * (lo + hi);
                if mid <= lo || mid >= hi {
                    break;
                }
                if below(mid) > k { hi = mid } else { lo = mid }
            }
            0.5 * (lo + hi)
        })
        .collect()
}

/// stedcx's test matrices of order n: random (`kind` 0), split into independent blocks (1: rows 0..n/5, 3 rows, 1
/// row, the rest), Toeplitz (2: equal sub-blocks, whose repeated eigenvalues deflate), and four copies of a random
/// block glued by 0.05 (3: clusters of four close eigenvalues).
fn stedcx_matrix(kind: u32, n: usize, rng: &mut Rng) -> (Vec<f64>, Vec<f64>) {
    let (mut d, mut e) = tri_de(n, rng);
    match kind {
        1 => {
            let s = n / 5;
            for i in [s - 1, s + 2, s + 3] {
                e[i] = 0.0;
            }
        }
        2 => {
            d.fill(2.0);
            e.fill(-1.0);
        }
        3 => {
            let m = n / 4;
            for i in m..n {
                d[i] = d[i % m];
            }
            for i in 0..n - 1 {
                e[i] = if (i + 1) % m == 0 { 0.05 } else { e[i % m] };
            }
        }
        _ => {}
    }
    (d, e)
}

#[test]
fn stedcx_computes_a_subset_of_tridiagonal_eigenpairs() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(42);
        // 16 and up: divide and conquer (2 levels of merges below 33, 4 up to 232)
        let cases = [1usize, 2, 7, 16, 36, 100].map(|n| (0, n)).into_iter().chain([1, 2, 3].map(|k| (k, 36)));
        for (kind, n) in cases.chain([1, 2, 3].map(|k| (k, 100))) {
            let (d0, e0) = stedcx_matrix(kind, n, &mut rng);
            let t = tridiag(&d0, &e0);
            let all_w = tri_eigvals(&d0, &e0);
            let q0 = unitary::<T>(n, &mut rng);
            let a0 = q0.mul(&t).mul(&q0.h());
            let ranges = [
                (231u32, 0.0, 0.0, 0, 0),
                (232, -0.5, 1.0, 0, 0),
                (233, 0.0, 0.0, 1, n.div_ceil(2)),
                (233, 0.0, 0.0, n.div_ceil(3), n),
            ];
            // (an index range splitting a cluster the precision cannot resolve keeps rocSOLVER's Sturm counts at
            // equal eigenvalues: not a CPU reference's selection)
            for (erange, vl, vu, il, iu) in ranges.into_iter().filter(|r| kind != 3 || r.0 != 233) {
                for evect in [TRIDIAGONAL, ORIGINAL, NONE] {
                    let what =
                        format!("{} stedcx (matrix {kind}, n {n}, evect {evect}, range {erange} {il}..{iu})", T::P);
                    let want = select(&all_w, erange, vl, vu, il, iu);
                    let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
                    let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
                    let w = Dev::<T::R>::zeros(n, 1);
                    let ldc = n + 1;
                    let c = dev_mats::<T>(std::slice::from_ref(&q0), ldc);
                    let (nev, info) = (dev_info::<i32>(1), dev_info::<i32>(1));
                    let st = rs!(format!("rocsolver_{}stedcx", T::P),
                        (H, u32, u32, i32, T::R, T::R, i32, i32, *mut T::R, *mut T::R, *mut i32, *mut T::R, *mut T, i32, *mut i32);
                        h, evect, erange, n as i32, <T::R as S>::from(Z::r(vl)), <T::R as S>::from(Z::r(vu)), il as i32, iu as i32,
                        d.ptr(), e.ptr(), nev.ptr(), w.ptr(), c.ptr(), ldc as i32, info.ptr());
                    assert_eq!(st, 0, "{what}");
                    assert_eq!(get_ints(&info, 0, 1)[0], 0, "{what} info");
                    let k = get_ints(&nev, 0, 1)[0] as usize;
                    assert_eq!(k, want.len(), "{what} nev");
                    let got_w = get_reals::<T>(&w, 0, k);
                    close_v(&got_w, &want, tol::<T>(n), &what);
                    // without vectors C is not referenced
                    match evect {
                        TRIDIAGONAL => eigpairs::<T>(&t, &get_mat::<T>(&c, 0, n, k, ldc), &got_w, &what),
                        NONE => same::<T>(&get_mat::<T>(&c, 0, n, n, ldc), &q0, &what),
                        _ => eigpairs::<T>(&a0, &get_mat::<T>(&c, 0, n, k, ldc), &got_w, &what),
                    }
                    kept_junk::<T>(&c, 0, n, n, ldc);
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn stedcx_merges_seven_levels() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(43);
        // 300: 128 sub-blocks; the split matrix's largest block (240 rows) 5 levels
        for kind in [0, 1] {
            let n = 300;
            let (d0, e0) = stedcx_matrix(kind, n, &mut rng);
            let t = tridiag(&d0, &e0);
            let all_w = tri_eigvals(&d0, &e0);
            for (erange, vl, vu, il, iu) in [(231u32, 0.0, 0.0, 0, 0), (232, 0.0, 0.7, 0, 0), (233, 0.0, 0.0, 100, 160)]
            {
                let what = format!("{} stedcx (matrix {kind}, n {n}, range {erange})", T::P);
                let want = select(&all_w, erange, vl, vu, il, iu);
                let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
                let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
                let w = Dev::<T::R>::zeros(n, 1);
                let c = dev_mats::<T>(&[M::zeros(n, n)], n);
                let (nev, info) = (dev_info::<i32>(1), dev_info::<i32>(1));
                let st = rs!(format!("rocsolver_{}stedcx", T::P),
                    (H, u32, u32, i32, T::R, T::R, i32, i32, *mut T::R, *mut T::R, *mut i32, *mut T::R, *mut T, i32, *mut i32);
                    h, TRIDIAGONAL, erange, n as i32, <T::R as S>::from(Z::r(vl)), <T::R as S>::from(Z::r(vu)), il as i32, iu as i32,
                    d.ptr(), e.ptr(), nev.ptr(), w.ptr(), c.ptr(), n as i32, info.ptr());
                assert_eq!(st, 0, "{what}");
                assert_eq!(get_ints(&info, 0, 1)[0], 0, "{what} info");
                let k = get_ints(&nev, 0, 1)[0] as usize;
                assert_eq!(k, want.len(), "{what} nev");
                let got_w = get_reals::<T>(&w, 0, k);
                close_v(&got_w, &want, tol::<T>(n), &what);
                eigpairs::<T>(&t, &get_mat::<T>(&c, 0, n, k, n), &got_w, &what);
            }
        }
    }
    each_type!(all, h);
}

/// stebz on the device: (nev, nsplit, W, iblock, isplit).
#[allow(clippy::too_many_arguments)]
fn stebz<T: S>(
    h: H,
    erange: u32,
    eorder: u32,
    d0: &[f64],
    e0: &[f64],
    vl: f64,
    vu: f64,
    il: usize,
    iu: usize,
) -> (usize, usize, Vec<f64>, Vec<i64>, Vec<i64>, Dev<T::R>, Dev<i32>, Dev<i32>, Dev<i32>) {
    let n = d0.len();
    let d = dev_reals::<T>(&[d0.to_vec()], n);
    let e = dev_reals::<T>(&[e0.to_vec()], n);
    let w = Dev::<T::R>::zeros(n, 1);
    let iblock = dev_ints::<i32>(n, 1, 0);
    let isplit = dev_ints::<i32>(n, 1, 0);
    let (nev, nsplit, info) = (dev_info::<i32>(1), dev_info::<i32>(1), dev_info::<i32>(1));
    let r = |x: f64| <T::R as S>::from(Z::r(x));
    let st = rs!(format!("rocsolver_{}stebz", T::P),
        (H, u32, u32, i32, T::R, T::R, i32, i32, T::R, *mut T::R, *mut T::R, *mut i32, *mut i32, *mut T::R, *mut i32, *mut i32, *mut i32);
        h, erange, eorder, n as i32, r(vl), r(vu), il as i32, iu as i32, r(0.0), d.ptr(), e.ptr(), nev.ptr(), nsplit.ptr(),
        w.ptr(), iblock.ptr(), isplit.ptr(), info.ptr());
    assert_eq!(st, 0);
    assert_eq!(get_ints(&info, 0, 1)[0], 0);
    let k = get_ints(&nev, 0, 1)[0] as usize;
    let ns = get_ints(&nsplit, 0, 1)[0] as usize;
    (k, ns, get_reals::<T>(&w, 0, k), get_ints(&iblock, 0, k), get_ints(&isplit, 0, ns), w, nev, iblock, isplit)
}

#[test]
fn stebz_bisects_and_stein_finds_the_vectors() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(43);
        for n in [1, 6, 30] {
            for split in [false, true] {
                let (d0, mut e0) = tri_de(n, &mut rng);
                if split && n > 3 {
                    e0[n / 2] = 0.0;
                }
                let t = tridiag(&d0, &e0);
                let all_w = eigvals(&t);
                for (erange, vl, vu, il, iu) in
                    [(231u32, 0.0, 0.0, 0, 0), (232, -0.7, 0.9, 0, 0), (233, 0.0, 0.0, 2.min(n), n)]
                {
                    for eorder in [241u32, 242] {
                        let want = select(&all_w, erange, vl, vu, il, iu);
                        let (k, ns, w, iblock, isplit, dw, dnev, dib, dis) =
                            stebz::<T::R>(h, erange, eorder, &d0, &e0, vl, vu, il, iu);
                        assert_eq!(k, want.len(), "stebz nev");
                        let blocks = if split && n > 3 { 2 } else { 1 };
                        assert_eq!(ns, blocks, "stebz nsplit");
                        let ends: Vec<i64> =
                            if blocks == 2 { vec![n as i64 / 2 + 1, n as i64] } else { vec![n as i64] };
                        assert_eq!(isplit, ends, "stebz isplit");
                        let mut sorted = w.clone();
                        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                        if eorder == 242 {
                            assert_eq!(sorted, w, "stebz entire order is ascending");
                        } else {
                            assert!(iblock.windows(2).all(|p| p[0] <= p[1]), "stebz blocks order groups by block");
                        }
                        close_v(&sorted, &want, tol::<T>(n), &format!("stebz range {erange} order {eorder}"));
                        // each W is an eigenvalue of its block
                        for (i, &x) in w.iter().enumerate() {
                            let b = iblock[i] as usize;
                            let lo = if b == 1 { 0 } else { ends[b - 2] as usize };
                            let hi = ends[b - 1] as usize;
                            let bw = eigvals(&tridiag(&d0[lo..hi], &e0[lo..hi - 1]));
                            assert!(
                                bw.iter().any(|&y| (y - x).abs() <= tol::<T>(n) * 4.0),
                                "stebz W[{i}] {x} of block {b}"
                            );
                        }
                        // stein: the vectors of T for those values (stein takes them grouped by block)
                        if k > 0 && eorder == 241 {
                            for_stein::<T>(h, &d0, &e0, &w, &dw, &dnev, &dib, &dis);
                        }
                    }
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn for_stein<T: S>(
        h: H,
        d0: &[f64],
        e0: &[f64],
        w: &[f64],
        dw: &Dev<T::R>,
        nev: &Dev<i32>,
        ib: &Dev<i32>,
        is: &Dev<i32>,
    ) {
        let n = d0.len();
        let k = w.len();
        let d = dev_reals::<T>(&[d0.to_vec()], n);
        let e = dev_reals::<T>(&[e0.to_vec()], n);
        let ldz = n + 1;
        let z = Dev::<T>::zeros(ldz * k, 1);
        let ifail = dev_ints::<i32>(n, 1, -5);
        let info = dev_info::<i32>(1);
        let st = rs!(format!("rocsolver_{}stein", T::P),
            (H, i32, *mut T::R, *mut T::R, *mut i32, *mut T::R, *mut i32, *mut i32, *mut T, i32, *mut i32, *mut i32);
            h, n as i32, d.ptr(), e.ptr(), nev.ptr(), dw.ptr(), ib.ptr(), is.ptr(), z.ptr(), ldz as i32, ifail.ptr(), info.ptr());
        assert_eq!(st, 0);
        assert_eq!(get_ints(&info, 0, 1)[0], 0, "stein info");
        assert!(get_ints(&ifail, 0, k).iter().all(|&x| x == 0), "stein ifail");
        let v = get_mat::<T>(&z, 0, n, k, ldz);
        eigpairs::<T>(&tridiag(d0, e0), &v, w, "stein");
    }
    each_type!(all, h);
}

/// The bidiagonal n x n matrix of (d, e), upper or lower.
fn bidiag(d: &[f64], e: &[f64], upper: bool) -> M {
    let n = d.len();
    let mut b = M::diag(d);
    for (i, &x) in e.iter().enumerate().take(n.saturating_sub(1)) {
        if upper {
            b[(i, i + 1)] = Z::r(x);
        } else {
            b[(i + 1, i)] = Z::r(x);
        }
    }
    b
}

#[test]
fn bdsqr_computes_the_bidiagonal_svd() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(44);
        for n in [1, 5, 30] {
            for upper in [true, false] {
                let (d0, e0) = tri_de(n, &mut rng);
                let b = bidiag(&d0, &e0, upper);
                // V := P^H V, U := U Q, C := Q^H C from identities
                let (nv, nu, nc) = (n, n, n);
                let v = dev_mats::<T>(&[M::eye(n)], n + 1);
                let u = dev_mats::<T>(&[M::eye(nu)], nu + 2);
                let c = dev_mats::<T>(&[M::eye(n)], n);
                let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
                let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
                let info = dev_info::<i32>(1);
                let st = rs!(format!("rocsolver_{}bdsqr", T::P),
                    (H, u32, i32, i32, i32, i32, *mut T::R, *mut T::R, *mut T, i32, *mut T, i32, *mut T, i32, *mut i32);
                    h, if upper { 121 } else { 122 }, n as i32, nv as i32, nu as i32, nc as i32, d.ptr(), e.ptr(),
                    v.ptr(), n as i32 + 1, u.ptr(), nu as i32 + 2, c.ptr(), n as i32, info.ptr());
                assert_eq!(st, 0);
                assert_eq!(get_ints(&info, 0, 1)[0], 0);
                let s = get_reals::<T>(&d, 0, n);
                assert!(s.windows(2).all(|p| p[0] >= p[1]) && s.iter().all(|&x| x >= 0.0), "bdsqr order");
                close_v(&s, &svals(&b), tol::<T>(n) * 4.0, "bdsqr singular values");
                let um = get_mat::<T>(&u, 0, nu, n, nu + 2);
                let vt = get_mat::<T>(&v, 0, n, nv, n + 1);
                let cm = get_mat::<T>(&c, 0, n, nc, n);
                orthonormal::<T>(&um, "bdsqr U");
                orthonormal::<T>(&vt.h(), "bdsqr V");
                close(&um.mul(&M::diag(&s)).mul(&vt), &b, tol::<T>(n) * 4.0, &format!("bdsqr n {n} upper {upper}"));
                close(&cm, &um.h(), tol::<T>(n) * 4.0, "bdsqr C = Q^H");
                kept_junk::<T>(&u, 0, nu, n, nu + 2);
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn bdsqr_makes_singular_values_positive_through_the_rows_of_v() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        // diagonal: no iteration; LAPACK and rocSOLVER negate V^H's row of a negative d and sort descending
        let (d0, e0) = (vec![2.0, -5.0, 1.0, -0.5], vec![0.0; 3]);
        let n = 4;
        let v = dev_mats::<T>(&[M::eye(n)], n);
        let u = dev_mats::<T>(&[M::eye(n)], n);
        let c = dev_mats::<T>(&[M::eye(n)], n);
        let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
        let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
        let info = dev_info::<i32>(1);
        let st = rs!(format!("rocsolver_{}bdsqr", T::P),
            (H, u32, i32, i32, i32, i32, *mut T::R, *mut T::R, *mut T, i32, *mut T, i32, *mut T, i32, *mut i32);
            h, 121, 4, 4, 4, 4, d.ptr(), e.ptr(), v.ptr(), 4, u.ptr(), 4, c.ptr(), 4, info.ptr());
        assert_eq!(st, 0);
        assert_eq!(get_ints(&info, 0, 1)[0], 0);
        assert_eq!(get_reals::<T>(&d, 0, n), vec![5.0, 2.0, 1.0, 0.5]);
        let perm = [1usize, 0, 2, 3];
        let sign = [-1.0, 1.0, 1.0, -1.0];
        let (mut want_u, mut want_vh) = (M::zeros(n, n), M::zeros(n, n));
        for (k, &p) in perm.iter().enumerate() {
            want_u[(p, k)] = Z::r(1.0);
            want_vh[(k, p)] = Z::r(sign[k]);
        }
        same::<T>(&get_mat::<T>(&u, 0, n, n, n), &want_u, "bdsqr U: columns permuted, not negated");
        same::<T>(&get_mat::<T>(&v, 0, n, n, n), &want_vh, "bdsqr V^H: rows permuted and negated");
        same::<T>(&get_mat::<T>(&c, 0, n, n, n), &want_u.h(), "bdsqr C: rows permuted");
    }
    each_type!(all, h);
}

#[test]
fn bdsvdx_computes_a_subset_of_the_bidiagonal_svd() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(45);
        for n in [1usize, 6, 25] {
            for upper in [true, false] {
                for (srange, vl, vu, il, iu) in
                    [(261u32, 0.0, 0.0, 0, 0), (262, 0.5, 1.5, 0, 0), (263, 0.0, 0.0, 1, n.div_ceil(2))]
                {
                    for svect in [192u32, 194] {
                        let (d0, e0) = tri_de(n, &mut rng);
                        let b = bidiag(&d0, &e0, upper);
                        let all_s = svals(&b);
                        let want: Vec<f64> = match srange {
                            261 => all_s.clone(),
                            262 => all_s.iter().copied().filter(|&x| x >= vl && x < vu).collect(),
                            _ => all_s[il - 1..iu].to_vec(),
                        };
                        let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
                        let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
                        let s = Dev::<T::R>::zeros(n, 1);
                        let ldz = 2 * n + 1;
                        let z = Dev::<T>::zeros(ldz * (n + 1), 1);
                        let ifail = dev_ints::<i32>(n, 1, -5);
                        let (nsv, info) = (dev_info::<i32>(1), dev_info::<i32>(1));
                        let r = |x: f64| <T::R as S>::from(Z::r(x));
                        let st = rs!(format!("rocsolver_{}bdsvdx", T::P),
                            (H, u32, u32, u32, i32, *mut T::R, *mut T::R, T::R, T::R, i32, i32, *mut i32, *mut T::R, *mut T, i32, *mut i32, *mut i32);
                            h, if upper { 121 } else { 122 }, svect, srange, n as i32, d.ptr(), e.ptr(), r(vl), r(vu), il as i32, iu as i32,
                            nsv.ptr(), s.ptr(), z.ptr(), ldz as i32, ifail.ptr(), info.ptr());
                        assert_eq!(st, 0);
                        assert_eq!(get_ints(&info, 0, 1)[0], 0);
                        let k = get_ints(&nsv, 0, 1)[0] as usize;
                        // n = 1: the Golub-Kahan matrix [0 d; d 0] has its eigenvalues at its Gershgorin bounds,
                        // where rocSOLVER's stebz (index range) may place its interval's end and lose the value
                        if n == 1 && k == 0 && srange != 262 {
                            continue;
                        }
                        assert_eq!(k, want.len(), "bdsvdx nsv (range {srange})");
                        let sv = get_reals::<T>(&s, 0, k);
                        close_v(&sv, &want, tol::<T>(n) * 4.0, "bdsvdx singular values");
                        if svect == 192 && k > 0 {
                            let zm = get_mat::<T>(&z, 0, 2 * n, k, ldz);
                            let (um, vm) = (zm.rows(0, n), zm.rows(n, 2 * n));
                            orthonormal::<T>(&um, "bdsvdx U");
                            orthonormal::<T>(&vm, "bdsvdx V");
                            close(&b.mul(&vm), &um.mul(&M::diag(&sv)), tol::<T>(n) * 4.0, "bdsvdx B V = U S");
                            assert!(get_ints(&ifail, 0, k).iter().all(|&x| x == 0), "bdsvdx ifail");
                        }
                    }
                }
            }
        }
    }
    each_real!(all, h);
}

// ---------------------------------------------------------------------------------------------------------------
// Hermitian drivers

/// The routine name with sy -> he for complex T.
fn sy<T: S>(real: &str) -> String {
    if T::COMPLEX { real.replacen("sy", "he", 1) } else { real.to_string() }
}

/// The batch's Hermitian matrices.
fn herms<T: S>(batch: usize, n: usize, seed: u64) -> Vec<M> {
    let mut rng = Rng(seed + n as u64 * 13 + T::P.as_bytes()[0] as u64);
    (0..batch).map(|_| M::hermitian::<T>(n, &mut rng)).collect()
}

/// Checks the eigenvalues (ascending) and, with vectors, the vectors overwriting A, of each problem.
#[allow(clippy::too_many_arguments)]
fn check_eigh<T: S>(
    name: &str,
    ms: &[M],
    a: &Dev<T>,
    lda: usize,
    w: &Dev<T::R>,
    info: &Dev<i32>,
    vectors: bool,
    upper: bool,
) {
    let n = ms[0].r;
    for (b, m0) in ms.iter().enumerate() {
        assert_eq!(get_ints(info, b, 1)[0], 0, "{name} info");
        let got = get_reals::<T>(w, b, n);
        close_v(&got, &eigvals(m0), tol::<T>(n) * 4.0, &format!("{name} n {n} eigenvalues"));
        let am = get_mat::<T>(a, b, n, n, lda);
        if vectors {
            eigpairs::<T>(m0, &am, &got, &format!("{name} n {n} vectors"));
        } else {
            // the other triangle is kept
            same::<T>(
                &am.tri(!upper, true).sub(&M::eye(n)),
                &m0.tri(!upper, true).sub(&M::eye(n)),
                &format!("{name} other triangle"),
            );
        }
        kept_junk::<T>(a, b, n, n, lda);
    }
}

#[test]
fn syev_syevd_and_syevdj_and_their_hermitian_forms_solve_the_eigenproblem() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 5, 32, 40] {
                for upper in [true, false] {
                    for evect in [ORIGINAL, NONE] {
                        for r in ["syev", "syevd", "syevdj"] {
                            if n > 5 && form != Form::Plain && !upper {
                                continue;
                            }
                            let r = sy::<T>(r);
                            let batch = form.batch();
                            let lda = n + 1;
                            let ms = herms::<T>(batch, n, 1);
                            let a = dev_mats::<T>(&ms, lda);
                            let d = Dev::<T::R>::zeros(n, batch);
                            let e = Dev::<T::R>::zeros(n, batch);
                            let info = dev_info::<i32>(batch);
                            let name = form.name::<T, i32>(&r);
                            let uplo = if upper { 121u32 } else { 122 };
                            let (ni, la, bi) = (n as i32, lda as i32, batch as i32);
                            type R<T> = *mut <T as S>::R;
                            let st = match (form, r.ends_with('j')) {
                                (Form::Plain, false) => {
                                    rs!(name, (H, u32, u32, i32, *mut T, i32, R<T>, R<T>, *mut i32);
                                    h, evect, uplo, ni, a.ptr(), la, d.ptr(), e.ptr(), info.ptr())
                                }
                                (Form::Batched, false) => {
                                    rs!(name, (H, u32, u32, i32, *const *mut T, i32, R<T>, i64, R<T>, i64, *mut i32, i32);
                                    h, evect, uplo, ni, a.array(), la, d.ptr(), d.stride, e.ptr(), e.stride, info.ptr(), bi)
                                }
                                (Form::Strided, false) => {
                                    rs!(name, (H, u32, u32, i32, *mut T, i32, i64, R<T>, i64, R<T>, i64, *mut i32, i32);
                                    h, evect, uplo, ni, a.ptr(), la, a.stride, d.ptr(), d.stride, e.ptr(), e.stride, info.ptr(), bi)
                                }
                                (Form::Plain, true) => rs!(name, (H, u32, u32, i32, *mut T, i32, R<T>, *mut i32);
                                    h, evect, uplo, ni, a.ptr(), la, d.ptr(), info.ptr()),
                                (Form::Batched, true) => {
                                    rs!(name, (H, u32, u32, i32, *const *mut T, i32, R<T>, i64, *mut i32, i32);
                                    h, evect, uplo, ni, a.array(), la, d.ptr(), d.stride, info.ptr(), bi)
                                }
                                (Form::Strided, true) => {
                                    rs!(name, (H, u32, u32, i32, *mut T, i32, i64, R<T>, i64, *mut i32, i32);
                                    h, evect, uplo, ni, a.ptr(), la, a.stride, d.ptr(), d.stride, info.ptr(), bi)
                                }
                            };
                            assert_eq!(st, 0, "{name}");
                            check_eigh::<T>(&name, &ms, &a, lda, &d, &info, evect == ORIGINAL, upper);
                        }
                    }
                }
            }
        }
        // a contiguous strided batch (cuSOLVER's batched path when it applies), as torch calls it
        let (n, batch) = (24usize, 5usize);
        let ms = herms::<T>(batch, n, 2);
        let mut data = vec![];
        for m in &ms {
            for j in 0..n {
                for i in 0..n {
                    data.push(T::from(m[(i, j)]));
                }
            }
        }
        for r in ["syevd", "syev"] {
            let a = Dev::packed(&data, n * n, batch);
            let d = Dev::<T::R>::packed(&vec![T::R::default(); n * batch], n, batch);
            let e = Dev::<T::R>::packed(&vec![T::R::default(); n * batch], n, batch);
            let info = dev_info::<i32>(batch);
            let name = format!("rocsolver_{}{}_strided_batched", T::P, sy::<T>(r));
            let st = rs!(name, (H, u32, u32, i32, *mut T, i32, i64, *mut T::R, i64, *mut T::R, i64, *mut i32, i32);
                h, ORIGINAL, 122, n as i32, a.ptr(), n as i32, (n * n) as i64, d.ptr(), n as i64, e.ptr(), n as i64, info.ptr(), batch as i32);
            assert_eq!(st, 0);
            for (b, m0) in ms.iter().enumerate() {
                assert_eq!(get_ints(&info, b, 1)[0], 0);
                let w = get_reals::<T>(&d, b, n);
                close_v(&w, &eigvals(m0), tol::<T>(n) * 4.0, "contiguous batch");
                eigpairs::<T>(m0, &get_mat::<T>(&a, b, n, n, n), &w, "contiguous batch vectors");
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn syevj_and_heevj_solve_by_jacobi_and_report_residual_and_sweeps() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 6, 40] {
                for (esort, evect) in [(252u32, ORIGINAL), (252, NONE), (251, ORIGINAL)] {
                    let batch = form.batch();
                    let lda = n + 2;
                    let ms = herms::<T>(batch, n, 3);
                    let a = dev_mats::<T>(&ms, lda);
                    let w = Dev::<T::R>::zeros(n, batch);
                    let resid = Dev::<T::R>::packed(&vec![T::R::default(); batch], 1, batch);
                    let sweeps = dev_info::<i32>(batch);
                    let info = dev_info::<i32>(batch);
                    let name = form.name::<T, i32>(&sy::<T>("syevj"));
                    let abstol = <T::R as S>::from(Z::r(0.0));
                    let (ni, la, bi, ms_) = (n as i32, lda as i32, batch as i32, 100i32);
                    type R<T> = *mut <T as S>::R;
                    let st = match form {
                        Form::Plain => {
                            rs!(name, (H, u32, u32, u32, i32, *mut T, i32, T::R, R<T>, i32, *mut i32, R<T>, *mut i32);
                            h, esort, evect, 121, ni, a.ptr(), la, abstol, resid.ptr(), ms_, sweeps.ptr(), w.ptr(), info.ptr())
                        }
                        Form::Batched => {
                            rs!(name, (H, u32, u32, u32, i32, *const *mut T, i32, T::R, R<T>, i32, *mut i32, R<T>, i64, *mut i32, i32);
                            h, esort, evect, 121, ni, a.array(), la, abstol, resid.ptr(), ms_, sweeps.ptr(), w.ptr(), w.stride, info.ptr(), bi)
                        }
                        Form::Strided => {
                            rs!(name, (H, u32, u32, u32, i32, *mut T, i32, i64, T::R, R<T>, i32, *mut i32, R<T>, i64, *mut i32, i32);
                            h, esort, evect, 121, ni, a.ptr(), la, a.stride, abstol, resid.ptr(), ms_, sweeps.ptr(), w.ptr(), w.stride, info.ptr(), bi)
                        }
                    };
                    assert_eq!(st, 0, "{name}");
                    for (b, m0) in ms.iter().enumerate() {
                        assert_eq!(get_ints(&info, b, 1)[0], 0, "{name} info");
                        let mut got = get_reals::<T>(&w, b, n);
                        let am = get_mat::<T>(&a, b, n, n, lda);
                        if evect == ORIGINAL {
                            eigpairs::<T>(m0, &am, &got, &format!("{name} vectors"));
                        }
                        if esort == 251 {
                            got.sort_by(|x, y| x.partial_cmp(y).unwrap());
                        }
                        close_v(&got, &eigvals(m0), tol::<T>(n) * 4.0, &format!("{name} eigenvalues"));
                        let s = get_ints(&sweeps, b, 1)[0];
                        assert!((0..=100).contains(&s), "{name} sweeps {s}");
                        let res: f64 = get_reals::<T>(&resid, b, 1)[0];
                        assert!(res >= 0.0 && res <= tol::<T>(n) * m0.norm().max(1.0) * 10.0, "{name} residual {res}");
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

/// One subset problem's results: (nev, W, Z or A's columns).
#[allow(clippy::too_many_arguments)]
fn check_subset<T: S>(
    name: &str,
    m0: &M,
    erange: u32,
    vl: f64,
    vu: f64,
    il: usize,
    iu: usize,
    k: usize,
    w: &[f64],
    v: Option<M>,
) {
    let want = select(&eigvals(m0), erange, vl, vu, il, iu);
    assert_eq!(k, want.len(), "{name} nev (range {erange})");
    close_v(w, &want, tol::<T>(m0.r) * 4.0, &format!("{name} eigenvalues"));
    if let Some(v) = v {
        eigpairs::<T>(m0, &v, w, &format!("{name} vectors (range {erange})"));
    }
}

const RANGES: [(u32, f64, f64, usize, usize); 3] =
    [(231, 0.0, 0.0, 0, 0), (232, -0.5, 0.8, 0, 0), (233, 0.0, 0.0, 2, 4)];

#[test]
fn syevx_syevdx_and_their_hermitian_forms_select_eigenpairs() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let r = |x: f64| <T::R as S>::from(Z::r(x));
        for form in FORMS {
            for n in [4, 9, 40] {
                for (erange, vl, vu, il, iu) in RANGES {
                    for evect in [ORIGINAL, NONE] {
                        for x in ["syevx", "syevdx"] {
                            let batch = form.batch();
                            let (lda, ldz) = (n + 1, n + 2);
                            let ms = herms::<T>(batch, n, 4);
                            let a = dev_mats::<T>(&ms, lda);
                            let w = Dev::<T::R>::zeros(n, batch);
                            let z = dev_mats::<T>(&vec![M::zeros(n, n); batch], ldz);
                            let ifail = dev_ints::<i32>(n, batch, -5);
                            let nev = dev_info::<i32>(batch);
                            let info = dev_info::<i32>(batch);
                            let name = form.name::<T, i32>(&sy::<T>(x));
                            let (ni, la, lz, bi) = (n as i32, lda as i32, ldz as i32, batch as i32);
                            let (ili, iui) = (il as i32, iu as i32);
                            type R<T> = *mut <T as S>::R;
                            type P = *mut i32;
                            type A<T> = *const *mut T;
                            let st = match (form, x == "syevx") {
                                (Form::Plain, true) => {
                                    rs!(name, (H, u32, u32, u32, i32, *mut T, i32, T::R, T::R, i32, i32, T::R, P, R<T>, *mut T, i32, P, P);
                                    h, evect, erange, 122, ni, a.ptr(), la, r(vl), r(vu), ili, iui, r(0.0), nev.ptr(), w.ptr(), z.ptr(), lz, ifail.ptr(), info.ptr())
                                }
                                (Form::Batched, true) => {
                                    rs!(name, (H, u32, u32, u32, i32, A<T>, i32, T::R, T::R, i32, i32, T::R, P, R<T>, i64, A<T>, i32, P, i64, P, i32);
                                    h, evect, erange, 122, ni, a.array(), la, r(vl), r(vu), ili, iui, r(0.0), nev.ptr(), w.ptr(), w.stride, z.array(), lz, ifail.ptr(), ifail.stride, info.ptr(), bi)
                                }
                                (Form::Strided, true) => {
                                    rs!(name, (H, u32, u32, u32, i32, *mut T, i32, i64, T::R, T::R, i32, i32, T::R, P, R<T>, i64, *mut T, i32, i64, P, i64, P, i32);
                                    h, evect, erange, 122, ni, a.ptr(), la, a.stride, r(vl), r(vu), ili, iui, r(0.0), nev.ptr(), w.ptr(), w.stride, z.ptr(), lz, z.stride, ifail.ptr(), ifail.stride, info.ptr(), bi)
                                }
                                (Form::Plain, false) => {
                                    rs!(name, (H, u32, u32, u32, i32, *mut T, i32, T::R, T::R, i32, i32, P, R<T>, *mut T, i32, P);
                                    h, evect, erange, 122, ni, a.ptr(), la, r(vl), r(vu), ili, iui, nev.ptr(), w.ptr(), z.ptr(), lz, info.ptr())
                                }
                                (Form::Batched, false) => {
                                    rs!(name, (H, u32, u32, u32, i32, A<T>, i32, T::R, T::R, i32, i32, P, R<T>, i64, A<T>, i32, P, i32);
                                    h, evect, erange, 122, ni, a.array(), la, r(vl), r(vu), ili, iui, nev.ptr(), w.ptr(), w.stride, z.array(), lz, info.ptr(), bi)
                                }
                                (Form::Strided, false) => {
                                    rs!(name, (H, u32, u32, u32, i32, *mut T, i32, i64, T::R, T::R, i32, i32, P, R<T>, i64, *mut T, i32, i64, P, i32);
                                    h, evect, erange, 122, ni, a.ptr(), la, a.stride, r(vl), r(vu), ili, iui, nev.ptr(), w.ptr(), w.stride, z.ptr(), lz, z.stride, info.ptr(), bi)
                                }
                            };
                            assert_eq!(st, 0, "{name}");
                            for (b, m0) in ms.iter().enumerate() {
                                assert_eq!(get_ints(&info, b, 1)[0], 0, "{name} info");
                                let k = get_ints(&nev, b, 1)[0] as usize;
                                let v = (evect == ORIGINAL).then(|| get_mat::<T>(&z, b, n, k, ldz));
                                check_subset::<T>(&name, m0, erange, vl, vu, il, iu, k, &get_reals::<T>(&w, b, k), v);
                                if x == "syevx" && evect == ORIGINAL {
                                    assert!(get_ints(&ifail, b, k).iter().all(|&f| f == 0), "{name} ifail");
                                }
                            }
                        }
                    }
                }
            }
        }
        // syevdx_inplace: nev on the host, the vectors in A
        for n in [5, 40] {
            for (erange, vl, vu, il, iu) in RANGES {
                let ms = herms::<T>(1, n, 5);
                let a = dev_mats::<T>(&ms, n);
                let w = Dev::<T::R>::zeros(n, 1);
                let info = dev_info::<i32>(1);
                let mut hnev: i32 = -1;
                let name = format!("rocsolver_{}{}", T::P, sy::<T>("syevdx_inplace"));
                let call = |a: *mut T, hnev: *mut i32| {
                    rs!(name, (H, u32, u32, u32, i32, *mut T, i32, T::R, T::R, i32, i32, T::R, *mut i32, *mut T::R, *mut i32);
                    h, ORIGINAL, erange, 121, n as i32, a, n as i32, r(vl), r(vu), il as i32, iu as i32, r(0.0), hnev, w.ptr(), info.ptr())
                };
                // the size query hipSOLVER makes (null A and h_nev) asks for what the run takes
                let query = |a: *mut T, hnev: *mut i32| {
                    size_query(h, true);
                    assert!(matches!(call(a, hnev), 9 | 10), "{name} size query");
                    size_query(h, false)
                };
                assert_eq!(query(std::ptr::null_mut(), std::ptr::null_mut()), query(a.ptr(), &mut hnev), "{name} size");
                let st = call(a.ptr(), &mut hnev);
                assert_eq!(st, 0);
                assert_eq!(get_ints(&info, 0, 1)[0], 0);
                let k = hnev as usize;
                check_subset::<T>(
                    &name,
                    &ms[0],
                    erange,
                    vl,
                    vu,
                    il,
                    iu,
                    k,
                    &get_reals::<T>(&w, 0, k),
                    Some(get_mat::<T>(&a, 0, n, k, n)),
                );
            }
        }
    }
    each_type!(all, h);
}

/// The block-diagonal matrix of m's (Hermitian blocks give a split tridiagonal form).
fn block_diag(ms: &[M]) -> M {
    let n = ms.iter().map(|m| m.r).sum();
    let mut out = M::zeros(n, n);
    let mut o = 0;
    for m in ms {
        for j in 0..m.c {
            for i in 0..m.r {
                out[(o + i, o + j)] = m[(i, j)];
            }
        }
        o += m.r;
    }
    out
}

#[test]
fn syevdx_and_sygvdx_divide_and_conquer_split_matrices() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let r = |x: f64| <T::R as S>::from(Z::r(x));
        let mut rng = Rng(77);
        type R<T> = *mut <T as S>::R;
        type P = *mut i32;
        type A<T> = *const *mut T;
        let ranges = [(231u32, 0.0, 0.0, 0usize, 0usize), (232, -0.5, 0.8, 0, 0), (233, 0.0, 0.0, 10, 60)];
        // syevdx_batched on n = 100 (stedcx's four levels): a block-diagonal matrix (split tridiagonal) and a random one
        let n = 100;
        let ms = vec![
            block_diag(&[M::hermitian::<T>(30, &mut rng), M::hermitian::<T>(70, &mut rng)]),
            M::hermitian::<T>(n, &mut rng),
        ];
        let all_w: Vec<Vec<f64>> = ms.iter().map(eigvals).collect();
        for (erange, vl, vu, il, iu) in ranges {
            let (batch, lda, ldz) = (ms.len(), n + 1, n + 2);
            let a = dev_mats::<T>(&ms, lda);
            let w = Dev::<T::R>::zeros(n, batch);
            let z = dev_mats::<T>(&vec![M::zeros(n, n); batch], ldz);
            let (nev, info) = (dev_info::<i32>(batch), dev_info::<i32>(batch));
            let name = Form::Batched.name::<T, i32>(&sy::<T>("syevdx"));
            let (ni, la, lz, bi) = (n as i32, lda as i32, ldz as i32, batch as i32);
            let st = rs!(name, (H, u32, u32, u32, i32, A<T>, i32, T::R, T::R, i32, i32, P, R<T>, i64, A<T>, i32, P, i32);
                h, ORIGINAL, erange, 122, ni, a.array(), la, r(vl), r(vu), il as i32, iu as i32, nev.ptr(), w.ptr(), w.stride, z.array(), lz, info.ptr(), bi);
            assert_eq!(st, 0, "{name}");
            for b in 0..batch {
                assert_eq!(get_ints(&info, b, 1)[0], 0, "{name} info");
                let want = select(&all_w[b], erange, vl, vu, il, iu);
                let k = get_ints(&nev, b, 1)[0] as usize;
                assert_eq!(k, want.len(), "{name} nev (matrix {b}, range {erange})");
                let wv = get_reals::<T>(&w, b, k);
                close_v(&wv, &want, tol::<T>(n) * 4.0, &format!("{name} eigenvalues (matrix {b})"));
                eigpairs::<T>(&ms[b], &get_mat::<T>(&z, b, n, k, ldz), &wv, &format!("{name} vectors (matrix {b})"));
            }
        }
        // sygvdx on n = 60 with block-diagonal A and B
        let n = 60;
        let a0 = block_diag(&[M::hermitian::<T>(25, &mut rng), M::hermitian::<T>(35, &mut rng)]);
        let b0 = block_diag(&[M::hpd::<T>(25, &mut rng), M::hpd::<T>(35, &mut rng)]);
        let gw = geig_vals(&a0, &b0, 221);
        for (erange, vl, vu, il, iu) in ranges {
            let (a, b) = (dev_mats::<T>(std::slice::from_ref(&a0), n), dev_mats::<T>(std::slice::from_ref(&b0), n));
            let w = Dev::<T::R>::zeros(n, 1);
            let ldz = n + 1;
            let z = dev_mats::<T>(&[M::zeros(n, n)], ldz);
            let (nev, info) = (dev_info::<i32>(1), dev_info::<i32>(1));
            let name = Form::Plain.name::<T, i32>(&sy::<T>("sygvdx"));
            let ni = n as i32;
            let st = rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, *mut T, i32, T::R, T::R, i32, i32, P, R<T>, *mut T, i32, P);
                h, 221, ORIGINAL, erange, 121, ni, a.ptr(), ni, b.ptr(), ni, r(vl), r(vu), il as i32, iu as i32, nev.ptr(), w.ptr(), z.ptr(), ldz as i32, info.ptr());
            assert_eq!(st, 0, "{name}");
            assert_eq!(get_ints(&info, 0, 1)[0], 0, "{name} info");
            let want = select(&gw, erange, vl, vu, il, iu);
            let k = get_ints(&nev, 0, 1)[0] as usize;
            assert_eq!(k, want.len(), "{name} nev (range {erange})");
            let wv = get_reals::<T>(&w, 0, k);
            close_v(&wv, &want, tol::<T>(n) * 50.0, &format!("{name} eigenvalues"));
            gen_pairs::<T>(&a0, &b0, &get_mat::<T>(&z, 0, n, k, ldz), &wv, 221, &format!("{name} range {erange}"));
        }
    }
    each_type!(all, h);
}

// ---------------------------------------------------------------------------------------------------------------
// Generalized drivers

/// The generalized eigenvalues (ascending) of (a, b): of B^-1 A for itype 1 (A x = l B x), else of A B (itype 2 and 3
/// share them).
fn geig_vals(a: &M, b: &M, itype: u32) -> Vec<f64> {
    // through the Hermitian L^-1 A L^-H or L^H A L, L the Cholesky factor of B
    let n = a.r;
    let mut l = M::zeros(n, n);
    for j in 0..n {
        let mut s = b[(j, j)].re;
        for k in 0..j {
            s -= l[(j, k)].abs().powi(2);
        }
        l[(j, j)] = Z::r(s.sqrt());
        for i in j + 1..n {
            let mut v = b[(i, j)];
            for k in 0..j {
                v = v - l[(i, k)] * l[(j, k)].conj();
            }
            l[(i, j)] = v / l[(j, j)];
        }
    }
    let c = if itype == 221 {
        let li = inverse(&l);
        li.mul(a).mul(&li.h())
    } else {
        l.h().mul(a).mul(&l)
    };
    eigvals(&herm_part(&c))
}

/// (m + m^H) / 2: the Hermitian part, against rounding.
fn herm_part(m: &M) -> M {
    let mut r = m.add(&m.h());
    for x in r.a.iter_mut() {
        *x = *x * Z::r(0.5);
    }
    r
}

/// Checks generalized eigenvectors x (columns) for w: A X = B X W (itype 1), A B X = X W (2), B A X = X W (3), and
/// the normalization X^H B X = I (1, 2) or X^H B^-1 X = I (3).
fn gen_pairs<T: S>(a: &M, b: &M, x: &M, w: &[f64], itype: u32, what: &str) {
    let n = a.r;
    let wd = M::diag(w);
    let (lhs, rhs) = match itype {
        221 => (a.mul(x), b.mul(x).mul(&wd)),
        222 => (a.mul(b).mul(x), x.mul(&wd)),
        _ => (b.mul(a).mul(x), x.mul(&wd)),
    };
    let scale = a.norm() * b.norm() * x.norm() * x.norm();
    close(&lhs, &rhs, tol::<T>(n) * 50.0 * scale.max(1.0), what);
    let k = x.c;
    let g = if itype == 223 { x.h().mul(&inverse(b)).mul(x) } else { x.h().mul(b).mul(x) };
    close(&g, &M::eye(k), tol::<T>(n) * 50.0 * b.norm().max(1.0), &format!("{what}: normalization"));
}

fn pairs_of<T: S>(batch: usize, n: usize, seed: u64) -> (Vec<M>, Vec<M>) {
    let mut rng = Rng(seed + n as u64 * 17 + T::P.as_bytes()[0] as u64);
    let a = (0..batch).map(|_| M::hermitian::<T>(n, &mut rng)).collect();
    let b = (0..batch).map(|_| M::hpd::<T>(n, &mut rng)).collect();
    (a, b)
}

#[test]
fn sygv_sygvd_sygvdj_and_their_hermitian_forms_solve_the_generalized_problem() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 5, 36] {
                for itype in [221u32, 222, 223] {
                    for upper in [true, false] {
                        for evect in [ORIGINAL, NONE] {
                            for r in ["sygv", "sygvd", "sygvdj"] {
                                if n > 5 && (form != Form::Plain || evect == NONE) && !(itype == 221 && upper) {
                                    continue;
                                }
                                let r = sy::<T>(r);
                                let batch = form.batch();
                                let (lda, ldb) = (n + 1, n + 2);
                                let (as_, bs) = pairs_of::<T>(batch, n, 6);
                                let a = dev_mats::<T>(&as_, lda);
                                let b = dev_mats::<T>(&bs, ldb);
                                let d = Dev::<T::R>::zeros(n, batch);
                                let e = Dev::<T::R>::zeros(n, batch);
                                let info = dev_info::<i32>(batch);
                                let name = form.name::<T, i32>(&r);
                                let uplo = if upper { 121u32 } else { 122 };
                                let (ni, la, lb, bi) = (n as i32, lda as i32, ldb as i32, batch as i32);
                                type R<T> = *mut <T as S>::R;
                                type A<T> = *const *mut T;
                                let st = match (form, r.ends_with('j')) {
                                    (Form::Plain, false) => {
                                        rs!(name, (H, u32, u32, u32, i32, *mut T, i32, *mut T, i32, R<T>, R<T>, *mut i32);
                                        h, itype, evect, uplo, ni, a.ptr(), la, b.ptr(), lb, d.ptr(), e.ptr(), info.ptr())
                                    }
                                    (Form::Batched, false) => {
                                        rs!(name, (H, u32, u32, u32, i32, A<T>, i32, A<T>, i32, R<T>, i64, R<T>, i64, *mut i32, i32);
                                        h, itype, evect, uplo, ni, a.array(), la, b.array(), lb, d.ptr(), d.stride, e.ptr(), e.stride, info.ptr(), bi)
                                    }
                                    (Form::Strided, false) => {
                                        rs!(name, (H, u32, u32, u32, i32, *mut T, i32, i64, *mut T, i32, i64, R<T>, i64, R<T>, i64, *mut i32, i32);
                                        h, itype, evect, uplo, ni, a.ptr(), la, a.stride, b.ptr(), lb, b.stride, d.ptr(), d.stride, e.ptr(), e.stride, info.ptr(), bi)
                                    }
                                    (Form::Plain, true) => {
                                        rs!(name, (H, u32, u32, u32, i32, *mut T, i32, *mut T, i32, R<T>, *mut i32);
                                        h, itype, evect, uplo, ni, a.ptr(), la, b.ptr(), lb, d.ptr(), info.ptr())
                                    }
                                    (Form::Batched, true) => {
                                        rs!(name, (H, u32, u32, u32, i32, A<T>, i32, A<T>, i32, R<T>, i64, *mut i32, i32);
                                        h, itype, evect, uplo, ni, a.array(), la, b.array(), lb, d.ptr(), d.stride, info.ptr(), bi)
                                    }
                                    (Form::Strided, true) => {
                                        rs!(name, (H, u32, u32, u32, i32, *mut T, i32, i64, *mut T, i32, i64, R<T>, i64, *mut i32, i32);
                                        h, itype, evect, uplo, ni, a.ptr(), la, a.stride, b.ptr(), lb, b.stride, d.ptr(), d.stride, info.ptr(), bi)
                                    }
                                };
                                assert_eq!(st, 0, "{name}");
                                for bb in 0..batch {
                                    assert_eq!(get_ints(&info, bb, 1)[0], 0, "{name} info");
                                    let w = get_reals::<T>(&d, bb, n);
                                    let want = geig_vals(&as_[bb], &bs[bb], itype);
                                    close_v(
                                        &w,
                                        &want,
                                        tol::<T>(n) * 50.0,
                                        &format!("{name} itype {itype} eigenvalues"),
                                    );
                                    if evect == ORIGINAL {
                                        let x = get_mat::<T>(&a, bb, n, n, lda);
                                        gen_pairs::<T>(
                                            &as_[bb],
                                            &bs[bb],
                                            &x,
                                            &w,
                                            itype,
                                            &format!("{name} itype {itype} upper {upper}"),
                                        );
                                    }
                                    kept_junk::<T>(&a, bb, n, n, lda);
                                }
                            }
                        }
                    }
                }
            }
        }
        // B not positive definite: info = n + i
        let n = 4;
        let (as_, mut bs) = pairs_of::<T>(1, n, 7);
        bs[0][(2, 2)] = Z::r(-100.0);
        for r in ["sygv", "sygvd"] {
            let a = dev_mats::<T>(&as_, n);
            let b = dev_mats::<T>(&bs, n);
            let d = Dev::<T::R>::zeros(n, 1);
            let e = Dev::<T::R>::zeros(n, 1);
            let info = dev_info::<i32>(1);
            let st = rs!(format!("rocsolver_{}{}", T::P, sy::<T>(r)), (H, u32, u32, u32, i32, *mut T, i32, *mut T, i32, *mut T::R, *mut T::R, *mut i32);
                h, 221, ORIGINAL, 122, n as i32, a.ptr(), n as i32, b.ptr(), n as i32, d.ptr(), e.ptr(), info.ptr());
            assert_eq!(st, 0);
            assert_eq!(get_ints(&info, 0, 1)[0], n as i64 + 3, "{r} info of a B not positive definite");
        }
    }
    each_type!(all, h);
}

#[test]
fn sygvj_and_hegvj_solve_by_jacobi() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 6, 33] {
                for itype in [221u32, 222, 223] {
                    let batch = form.batch();
                    let (as_, bs) = pairs_of::<T>(batch, n, 8);
                    let a = dev_mats::<T>(&as_, n);
                    let b = dev_mats::<T>(&bs, n);
                    let w = Dev::<T::R>::zeros(n, batch);
                    let resid = Dev::<T::R>::packed(&vec![T::R::default(); batch], 1, batch);
                    let sweeps = dev_info::<i32>(batch);
                    let info = dev_info::<i32>(batch);
                    let name = form.name::<T, i32>(&sy::<T>("sygvj"));
                    let abstol = <T::R as S>::from(Z::r(0.0));
                    let (ni, bi) = (n as i32, batch as i32);
                    type R<T> = *mut <T as S>::R;
                    type A<T> = *const *mut T;
                    let st = match form {
                        Form::Plain => {
                            rs!(name, (H, u32, u32, u32, i32, *mut T, i32, *mut T, i32, T::R, R<T>, i32, *mut i32, R<T>, *mut i32);
                            h, itype, ORIGINAL, 121, ni, a.ptr(), ni, b.ptr(), ni, abstol, resid.ptr(), 100, sweeps.ptr(), w.ptr(), info.ptr())
                        }
                        Form::Batched => {
                            rs!(name, (H, u32, u32, u32, i32, A<T>, i32, A<T>, i32, T::R, R<T>, i32, *mut i32, R<T>, i64, *mut i32, i32);
                            h, itype, ORIGINAL, 121, ni, a.array(), ni, b.array(), ni, abstol, resid.ptr(), 100, sweeps.ptr(), w.ptr(), w.stride, info.ptr(), bi)
                        }
                        Form::Strided => {
                            rs!(name, (H, u32, u32, u32, i32, *mut T, i32, i64, *mut T, i32, i64, T::R, R<T>, i32, *mut i32, R<T>, i64, *mut i32, i32);
                            h, itype, ORIGINAL, 121, ni, a.ptr(), ni, a.stride, b.ptr(), ni, b.stride, abstol, resid.ptr(), 100, sweeps.ptr(), w.ptr(), w.stride, info.ptr(), bi)
                        }
                    };
                    assert_eq!(st, 0, "{name}");
                    for bb in 0..batch {
                        assert_eq!(get_ints(&info, bb, 1)[0], 0, "{name} info");
                        let wv = get_reals::<T>(&w, bb, n);
                        close_v(
                            &wv,
                            &geig_vals(&as_[bb], &bs[bb], itype),
                            tol::<T>(n) * 50.0,
                            &format!("{name} eigenvalues"),
                        );
                        gen_pairs::<T>(
                            &as_[bb],
                            &bs[bb],
                            &get_mat::<T>(&a, bb, n, n, n),
                            &wv,
                            itype,
                            &format!("{name} itype {itype}"),
                        );
                        assert!((0..=100).contains(&get_ints(&sweeps, bb, 1)[0]), "{name} sweeps");
                        assert!(get_reals::<T>(&resid, bb, 1)[0] >= 0.0, "{name} residual");
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn sygvx_sygvdx_and_their_hermitian_forms_select_generalized_eigenpairs() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let r = |x: f64| <T::R as S>::from(Z::r(x));
        for form in FORMS {
            for n in [5, 36] {
                for (erange, vl, vu, il, iu) in RANGES {
                    for itype in [221u32, 222] {
                        for x in ["sygvx", "sygvdx"] {
                            let batch = form.batch();
                            let (as_, bs) = pairs_of::<T>(batch, n, 9);
                            let ldz = n + 1;
                            let a = dev_mats::<T>(&as_, n);
                            let b = dev_mats::<T>(&bs, n);
                            let w = Dev::<T::R>::zeros(n, batch);
                            let z = dev_mats::<T>(&vec![M::zeros(n, n); batch], ldz);
                            let ifail = dev_ints::<i32>(n, batch, -5);
                            let nev = dev_info::<i32>(batch);
                            let info = dev_info::<i32>(batch);
                            let name = form.name::<T, i32>(&sy::<T>(x));
                            let (ni, lz, bi, ili, iui) = (n as i32, ldz as i32, batch as i32, il as i32, iu as i32);
                            type R<T> = *mut <T as S>::R;
                            type P = *mut i32;
                            type A<T> = *const *mut T;
                            let ev = ORIGINAL;
                            let st = match (form, x == "sygvx") {
                                (Form::Plain, true) => {
                                    rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, *mut T, i32, T::R, T::R, i32, i32, T::R, P, R<T>, *mut T, i32, P, P);
                                    h, itype, ev, erange, 121, ni, a.ptr(), ni, b.ptr(), ni, r(vl), r(vu), ili, iui, r(0.0), nev.ptr(), w.ptr(), z.ptr(), lz, ifail.ptr(), info.ptr())
                                }
                                (Form::Batched, true) => {
                                    rs!(name, (H, u32, u32, u32, u32, i32, A<T>, i32, A<T>, i32, T::R, T::R, i32, i32, T::R, P, R<T>, i64, A<T>, i32, P, i64, P, i32);
                                    h, itype, ev, erange, 121, ni, a.array(), ni, b.array(), ni, r(vl), r(vu), ili, iui, r(0.0), nev.ptr(), w.ptr(), w.stride, z.array(), lz, ifail.ptr(), ifail.stride, info.ptr(), bi)
                                }
                                (Form::Strided, true) => {
                                    rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, i64, *mut T, i32, i64, T::R, T::R, i32, i32, T::R, P, R<T>, i64, *mut T, i32, i64, P, i64, P, i32);
                                    h, itype, ev, erange, 121, ni, a.ptr(), ni, a.stride, b.ptr(), ni, b.stride, r(vl), r(vu), ili, iui, r(0.0), nev.ptr(), w.ptr(), w.stride, z.ptr(), lz, z.stride, ifail.ptr(), ifail.stride, info.ptr(), bi)
                                }
                                (Form::Plain, false) => {
                                    rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, *mut T, i32, T::R, T::R, i32, i32, P, R<T>, *mut T, i32, P);
                                    h, itype, ev, erange, 121, ni, a.ptr(), ni, b.ptr(), ni, r(vl), r(vu), ili, iui, nev.ptr(), w.ptr(), z.ptr(), lz, info.ptr())
                                }
                                (Form::Batched, false) => {
                                    rs!(name, (H, u32, u32, u32, u32, i32, A<T>, i32, A<T>, i32, T::R, T::R, i32, i32, P, R<T>, i64, A<T>, i32, P, i32);
                                    h, itype, ev, erange, 121, ni, a.array(), ni, b.array(), ni, r(vl), r(vu), ili, iui, nev.ptr(), w.ptr(), w.stride, z.array(), lz, info.ptr(), bi)
                                }
                                (Form::Strided, false) => {
                                    rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, i64, *mut T, i32, i64, T::R, T::R, i32, i32, P, R<T>, i64, *mut T, i32, i64, P, i32);
                                    h, itype, ev, erange, 121, ni, a.ptr(), ni, a.stride, b.ptr(), ni, b.stride, r(vl), r(vu), ili, iui, nev.ptr(), w.ptr(), w.stride, z.ptr(), lz, z.stride, info.ptr(), bi)
                                }
                            };
                            assert_eq!(st, 0, "{name}");
                            for bb in 0..batch {
                                assert_eq!(get_ints(&info, bb, 1)[0], 0, "{name} info");
                                let k = get_ints(&nev, bb, 1)[0] as usize;
                                let want = select(&geig_vals(&as_[bb], &bs[bb], itype), erange, vl, vu, il, iu);
                                assert_eq!(k, want.len(), "{name} nev (range {erange})");
                                let wv = get_reals::<T>(&w, bb, k);
                                close_v(&wv, &want, tol::<T>(n) * 50.0, &format!("{name} eigenvalues"));
                                if k > 0 {
                                    gen_pairs::<T>(
                                        &as_[bb],
                                        &bs[bb],
                                        &get_mat::<T>(&z, bb, n, k, ldz),
                                        &wv,
                                        itype,
                                        &format!("{name} range {erange}"),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        // sygvdx_inplace: nev on the host, the vectors in A
        for n in [5, 36] {
            for (erange, vl, vu, il, iu) in RANGES {
                let (as_, bs) = pairs_of::<T>(1, n, 10);
                let a = dev_mats::<T>(&as_, n);
                let b = dev_mats::<T>(&bs, n);
                let w = Dev::<T::R>::zeros(n, 1);
                let info = dev_info::<i32>(1);
                let mut hnev: i32 = -1;
                let name = format!("rocsolver_{}{}", T::P, sy::<T>("sygvdx_inplace"));
                let call = |a: *mut T, b: *mut T, hnev: *mut i32| {
                    rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, *mut T, i32, T::R, T::R, i32, i32, T::R, *mut i32, *mut T::R, *mut i32);
                    h, 221, ORIGINAL, erange, 122, n as i32, a, n as i32, b, n as i32, r(vl), r(vu), il as i32, iu as i32, r(0.0), hnev, w.ptr(), info.ptr())
                };
                // the size query hipSOLVER makes (null A, B and h_nev) asks for what the run takes
                let query = |a: *mut T, b: *mut T, hnev: *mut i32| {
                    size_query(h, true);
                    assert!(matches!(call(a, b, hnev), 9 | 10), "{name} size query");
                    size_query(h, false)
                };
                let null = std::ptr::null_mut();
                assert_eq!(query(null, null, null.cast()), query(a.ptr(), b.ptr(), &mut hnev), "{name} size");
                let st = call(a.ptr(), b.ptr(), &mut hnev);
                assert_eq!(st, 0);
                assert_eq!(get_ints(&info, 0, 1)[0], 0);
                let k = hnev as usize;
                let want = select(&geig_vals(&as_[0], &bs[0], 221), erange, vl, vu, il, iu);
                assert_eq!(k, want.len(), "{name} nev");
                let wv = get_reals::<T>(&w, 0, k);
                close_v(&wv, &want, tol::<T>(n) * 50.0, &name);
                if k > 0 {
                    gen_pairs::<T>(&as_[0], &bs[0], &get_mat::<T>(&a, 0, n, k, n), &wv, 221, &name);
                }
            }
        }
    }
    each_type!(all, h);
}

// ---------------------------------------------------------------------------------------------------------------
// abstol: syevx and sygvx bisect as rocSOLVER does. The CPU references below follow rocSOLVER 7.2's stebz, stein
// and syevx_sort_eigs in the device's precision.

/// The real arithmetic of the CPU references.
trait Fl:
    Copy
    + PartialOrd
    + std::fmt::Debug
    + std::ops::Add<Output = Self>
    + std::ops::Sub<Output = Self>
    + std::ops::Mul<Output = Self>
    + std::ops::Div<Output = Self>
    + std::ops::Neg<Output = Self>
    + Into<f64>
{
    /// rocSOLVER's epsilon (the spacing at 1) and smallest normal number.
    const EPS: Self;
    const SFMIN: Self;
    fn f(x: f64) -> Self;
    fn abs(self) -> Self;
    fn sqrt(self) -> Self;
    fn ln(self) -> Self;
    fn mx(self, o: Self) -> Self {
        if self > o { self } else { o }
    }
    fn mn(self, o: Self) -> Self {
        if self < o { self } else { o }
    }
}
macro_rules! fl {
    ($t:ty) => {
        impl Fl for $t {
            const EPS: Self = <$t>::EPSILON;
            const SFMIN: Self = <$t>::MIN_POSITIVE;
            fn f(x: f64) -> Self {
                x as $t
            }
            fn abs(self) -> Self {
                <$t>::abs(self)
            }
            fn sqrt(self) -> Self {
                <$t>::sqrt(self)
            }
            fn ln(self) -> Self {
                <$t>::ln(self)
            }
        }
    };
}
fl!(f32);
fl!(f64);

fn sturm_count<R: Fl>(d: &[R], e2: &[R], pmin: R, c: R) -> i64 {
    let mut ev = 0;
    let mut t = d[0] - c;
    if t <= pmin {
        ev += 1;
        t = t.mn(-pmin);
    }
    for i in 1..d.len() {
        t = d[i] - c - e2[i - 1] / t;
        if t <= pmin {
            ev += 1;
            t = t.mn(-pmin);
        }
    }
    ev
}

fn increasing_order<R: Fl>(x: &mut [R], mut y: Option<&mut [i64]>) {
    for i in 1..x.len() {
        let (s1, mut s2) = (i - 1, i - 1);
        let mut v = x[s1];
        for j in i..x.len() {
            if x[j] < v {
                s2 = j;
                v = x[j];
            }
        }
        if s2 != s1 {
            x[s2] = x[s1];
            x[s1] = v;
            if let Some(y) = y.as_deref_mut() {
                y.swap(s1, s2);
            }
        }
    }
}

/// rocSOLVER's stebz result.
#[derive(Debug)]
struct Bz<R> {
    w: Vec<R>,
    ib: Vec<i64>,
    is: Vec<i64>,
    info: i64,
}

/// rocSOLVER's stebz (erange 0 all, 1 value, 2 index; entire: ascending, else by block).
fn cpu_stebz<R: Fl>(rk: i32, entire: bool, d: &[R], e: &[R], vlow: R, vup: R, il: i64, iu: i64, abstol: R) -> Bz<R> {
    let n = d.len();
    let (zero, two) = (R::f(0.0), R::f(2.0));
    let (eps, sfm) = (R::EPS, R::SFMIN);
    if n == 1 {
        let keep = !(rk == 1 && (d[0] <= vlow || d[0] > vup));
        return Bz {
            w: if keep { vec![d[0]] } else { vec![] },
            ib: if keep { vec![1] } else { vec![] },
            is: vec![1],
            info: 0,
        };
    }
    let atol = if abstol == zero { two * sfm } else { abstol };
    let (mut es, mut ec) = (vec![zero; n], vec![zero; n]);
    let mut is = vec![];
    let mut mx = zero;
    for j in 0..n - 1 {
        let t2 = e[j] * e[j];
        if (d[j] * d[j + 1]).abs() * eps * eps + sfm > t2 {
            is.push(j as i64 + 1);
        } else {
            es[j] = t2;
            ec[j] = e[j];
        }
        mx = mx.mx(es[j]);
    }
    is.push(n as i64);
    let pmin = (mx * sfm).mx(sfm);
    let (mut vl, mut vu) = (vlow, vup);
    if rk == 2 {
        let mut inter = vec![zero; 2 * n];
        let mut ninter = vec![0i64; 2 * n];
        for i in 0..n {
            let r = if i == 0 {
                ec[0].abs()
            } else if i == n - 1 {
                ec[n - 2].abs()
            } else {
                ec[i].abs() + ec[i - 1].abs()
            };
            let (a, b) = (d[i] - r, d[i] + r);
            inter[2 * i] = a;
            ninter[2 * i] = sturm_count(d, &es, pmin, a);
            inter[2 * i + 1] = b;
            ninter[2 * i + 1] = sturm_count(d, &es, pmin, b);
        }
        increasing_order(&mut inter, Some(&mut ninter));
        let (a, b) = (inter[0], inter[2 * n - 1]);
        let t = a.abs().mx(b.abs());
        inter[0] = a - t * eps * R::f(n as f64) - pmin;
        inter[2 * n - 1] = b + t * eps * R::f(n as f64) + pmin;
        let mut j = 0;
        for i in 1..2 * n {
            if ninter[i] < il {
                j += 1;
            } else {
                break;
            }
        }
        vl = inter[j];
        j = 0;
        for i in 1..2 * n {
            j += 1;
            if ninter[i] >= iu {
                break;
            }
        }
        vu = inter[j];
    }
    let (b0, b1) = if rk == 0 { (zero, zero) } else { (vl, vu) };
    let mut w = vec![zero; n];
    let mut ib = vec![0i64; n];
    let mut tmpnev = vec![0usize; is.len()];
    let mut failed = false;
    for b in 0..is.len() {
        let bin = if b == 0 { 0 } else { is[b - 1] as usize };
        let bdim = is[b] as usize - bin;
        let (db, eb, esb) = (&d[bin..bin + bdim], &e[bin..], &es[bin..bin + bdim]);
        if bdim == 1 {
            let t = db[0];
            if rk == 0 || (b0 < t - pmin && b1 >= t - pmin) {
                w[bin] = t;
                ib[bin] = b as i64 + 1;
                tmpnev[b] = 1;
            }
            continue;
        }
        let (mut t1, mut t) = (eb[0].abs(), db[0]);
        let (mut gl, mut gu) = (t - t1, t + t1);
        for i in 1..bdim - 1 {
            t = db[i];
            let t2 = eb[i].abs();
            gl = gl.mn(t - t1 - t2);
            gu = gu.mx(t + t1 + t2);
            t1 = t2;
        }
        t = db[bdim - 1];
        gl = gl.mn(t - t1);
        gu = gu.mx(t + t1);
        let bnorm = gl.abs().mx(gu.abs());
        let tol = (if atol < zero { eps * bnorm } else { atol }).mx(pmin);
        gl = gl - bnorm * eps * R::f(bdim as f64) - pmin;
        gu = gu + bnorm * eps * R::f(bdim as f64) + pmin;
        if rk != 0 {
            gl = gl.mx(b0);
            gu = gu.mn(b1);
        }
        if gl >= gu {
            continue;
        }
        let maxite = ((((gu - gl + pmin).ln() - pmin.ln()).into()) / 2f64.ln()) as i32 as i64 + 2;
        let nl = sturm_count(db, esb, pmin, gl);
        let nu = sturm_count(db, esb, pmin, gu);
        if nu <= nl {
            continue;
        }
        let cnt = (nu - nl) as usize;
        tmpnev[b] = cnt;
        let (mut lo, mut hi, mut nlo, mut nhi) = (vec![gl; cnt], vec![gu; cnt], vec![nl; cnt], vec![nu; cnt]);
        let mut conv = false;
        let mut ite = 0;
        while !conv && ite < maxite {
            ite += 1;
            let first = |k: usize, lo: &[R], hi: &[R]| k == 0 || lo[k] != lo[k - 1] || hi[k] != hi[k - 1];
            let nofi = (0..cnt).filter(|&k| first(k, &lo, &hi)).count() as i64;
            let i0 = 128 * ((nofi - 1) / 128);
            let (mut r, mut k0) = (-1i64, 0);
            for k in 0..cnt {
                if first(k, &lo, &hi) {
                    r += 1;
                }
                if r == i0 {
                    k0 = k;
                    break;
                }
            }
            for k in 0..cnt {
                let mid = (lo[k] + hi[k]) / two;
                let c = sturm_count(db, esb, pmin, mid).max(nlo[k]).min(nhi[k]);
                if c > nl + k as i64 {
                    hi[k] = mid;
                    nhi[k] = c;
                } else {
                    lo[k] = mid;
                    nlo[k] = c;
                }
            }
            let (a, c) = (lo[k0], hi[k0]);
            conv = c - a < tol.mx(two * eps * a.abs().mx(c.abs()));
        }
        for k in 0..cnt {
            w[bin + k] = (lo[k] + hi[k]) / two;
            ib[bin + k] = if conv { b as i64 + 1 } else { -(b as i64 + 1) };
        }
        failed |= !conv;
    }
    let (mut ow, mut oib) = (vec![], vec![]);
    if rk == 2 {
        let (mut vals, mut ibs) = (vec![], vec![]);
        for b in 0..is.len() {
            let bin = if b == 0 { 0 } else { is[b - 1] as usize };
            for bb in 0..tmpnev[b] {
                vals.push(w[bin + bb]);
                ibs.push(ib[bin + bb]);
            }
        }
        let mut sorted = vals.clone();
        increasing_order(&mut sorted, None);
        let nnt = vals.len();
        for i in 0..nnt {
            let t = vals[i];
            if let Some(j) = sorted.iter().position(|&x| x == t) {
                let mut t2 = if j == nnt - 1 { (b1 - sorted[j]) / two } else { (sorted[j + 1] - sorted[j]) / two };
                t2 = t2 + t;
                let c = sturm_count(d, &es, pmin, t2);
                if c >= il && c <= iu {
                    ow.push(t);
                    oib.push(ibs[i]);
                }
            }
        }
    } else {
        for b in 0..is.len() {
            let bin = if b == 0 { 0 } else { is[b - 1] as usize };
            for bb in 0..tmpnev[b] {
                ow.push(w[bin + bb]);
                oib.push(ib[bin + bb]);
            }
        }
    }
    if entire {
        increasing_order(&mut ow, Some(&mut oib));
    }
    Bz { w: ow, ib: oib, is, info: failed as i64 }
}

/// rocSOLVER's pseudo-random integers (stein's starting vectors).
struct Prng(i32, i32);
impl Prng {
    fn new(y0: i32, z0: i32) -> Self {
        let (m, mz) = (2147483647, 2147483399);
        let y = (y0 % m).max(1);
        Prng(y, if z0 == 0 { y } else { (z0 % mz).max(1) })
    }
    fn next(&mut self) -> i32 {
        let (m, mz) = (2147483647, 2147483399);
        let mut y = 48271 * (self.0 % 44488) - 3399 * (self.0 / 44488);
        if y < 0 {
            y += m;
        }
        let mut z = 40692 * (self.1 % 52774) - 3791 * (self.1 / 52774);
        if z < 0 {
            z += mz;
        }
        (self.0, self.1) = (y, z);
        let x = y - z;
        if x < 0 { x + m } else { x }
    }
}

/// rocSOLVER's stein convergence: the (1-based, input order) indices of the vectors that did not converge.
fn cpu_stein_fails<R: Fl>(d: &[R], e: &[R], w: &[R], ib: &[i64], is: &[i64]) -> Vec<i64> {
    let n = d.len();
    let nev = w.len();
    let (zero, one) = (R::f(0.0), R::f(1.0));
    let (eps, ssfmin) = (R::EPS, R::SFMIN);
    let mut fails = vec![];
    if nev == 0 {
        return fails;
    }
    let mut z = vec![zero; n * nev];
    let (mut j1, mut gpind) = (0usize, 0usize);
    let (mut onenrm, mut ortol, mut stpcrt, mut xjm) = (zero, zero, zero, zero);
    for nblk in 0..ib[nev - 1].max(0) as usize {
        let b1 = if nblk == 0 { 0 } else { is[nblk - 1] as usize };
        let bn = is[nblk] as usize - 1;
        let bs = bn - b1 + 1;
        if bs > 1 {
            gpind = j1;
            onenrm = (d[b1].abs() + e[b1].abs()).mx(d[bn].abs() + e[bn - 1].abs());
            for j in b1 + 1..bn {
                onenrm = onenrm.mx(d[j].abs() + e[j - 1].abs() + e[j].abs());
            }
            ortol = R::f(0.001) * onenrm;
            stpcrt = (R::f(0.1) / R::f(bs as f64)).sqrt();
        }
        let mut jblk = 0;
        let mut j = j1;
        while j < nev {
            if ib[j] - 1 != nblk as i64 {
                j1 = j;
                break;
            }
            jblk += 1;
            let mut xj = w[j];
            let mut x = vec![zero; bs];
            if bs > 1 {
                if jblk > 1 {
                    let pertol = R::f(10.0) * (eps * xj).abs();
                    if xj - xjm < pertol {
                        xj = xjm + pertol;
                    }
                }
                for tid in 0..bs.min(256) {
                    let seed = (tid + (j + nblk * nev) * 256 + 1) as i32;
                    let mut p = Prng::new(seed, 2147483647 - seed);
                    for i in (tid..bs).step_by(256) {
                        x[i] = R::f(p.next() as f64 / 2147483646.0);
                    }
                }
                let mut a: Vec<R> = d[b1..=bn].to_vec();
                let mut bsup = e[b1..bn].to_vec();
                let mut c = e[b1..bn].to_vec();
                let mut dd = vec![zero; bs];
                let mut inn = vec![0i64; bs];
                lagtf(&mut a, xj, &mut bsup, &mut c, &mut dd, &mut inn, eps);
                let (mut iters, mut nrmchk) = (0, 0);
                let amax = |x: &[R]| x.iter().fold(zero, |m, &v| m.mx(v.abs()));
                while iters < 5 && nrmchk < 2 {
                    let scl = R::f(bs as f64) * onenrm * eps.mx(a[bs - 1].abs()) / amax(&x);
                    for v in x.iter_mut() {
                        *v = *v * scl;
                    }
                    lagts(&a, &bsup, &c, &dd, &inn, &mut x, eps, ssfmin);
                    if jblk > 1 {
                        if (xj - xjm).abs() > ortol {
                            gpind = j;
                        }
                        if gpind != j {
                            for i in gpind..j {
                                let mut ztr = zero;
                                for jr in 0..bs {
                                    ztr = ztr + x[jr] * z[b1 + jr + i * n];
                                }
                                for jr in 0..bs {
                                    x[jr] = x[jr] - ztr * z[b1 + jr + i * n];
                                }
                            }
                        }
                    }
                    if amax(&x) >= stpcrt {
                        nrmchk += 1;
                    }
                    iters += 1;
                }
                if nrmchk < 2 {
                    fails.push(j as i64 + 1);
                }
                let at = (0..bs).fold(0, |k, i| if x[i].abs() > x[k].abs() { i } else { k });
                let nrm = x.iter().fold(zero, |s, &v| s + v * v).sqrt();
                let scl = if x[at] >= zero { one / nrm } else { -one / nrm };
                for v in x.iter_mut() {
                    *v = *v * scl;
                }
            } else {
                x[0] = one;
            }
            for i in 0..n {
                z[i + j * n] = if i >= b1 && i <= bn { x[i - b1] } else { zero };
            }
            xjm = xj;
            j += 1;
        }
    }
    fails
}

fn lagtf<R: Fl>(a: &mut [R], lambda: R, b: &mut [R], c: &mut [R], d: &mut [R], inn: &mut [i64], eps: R) {
    let n = a.len();
    let zero = R::f(0.0);
    a[0] = a[0] - lambda;
    inn[n - 1] = 0;
    if n == 1 {
        if a[0] == zero {
            inn[0] = 1;
        }
        return;
    }
    let tol = zero.mx(eps);
    let mut scale1 = a[0].abs() + b[0].abs();
    for k in 0..n - 1 {
        let temp = a[k + 1] - lambda;
        a[k + 1] = temp;
        let mut scale2 = c[k].abs() + temp.abs();
        if k < n - 2 {
            scale2 = scale2 + b[k + 1].abs();
        }
        let piv1 = if a[k] == zero { zero } else { a[k].abs() / scale1 };
        let piv2;
        if c[k] == zero {
            inn[k] = 0;
            piv2 = zero;
            scale1 = scale2;
            if k < n - 2 {
                d[k] = zero;
            }
        } else {
            piv2 = c[k].abs() / scale2;
            if piv2 <= piv1 {
                inn[k] = 0;
                scale1 = scale2;
                let mult = c[k] / a[k];
                c[k] = mult;
                a[k + 1] = a[k + 1] - mult * b[k];
                if k < n - 2 {
                    d[k] = zero;
                }
            } else {
                inn[k] = 1;
                let mult = a[k] / c[k];
                a[k] = c[k];
                a[k + 1] = b[k] - mult * temp;
                if k < n - 2 {
                    d[k] = b[k + 1];
                    b[k + 1] = -mult * b[k + 1];
                }
                b[k] = temp;
                c[k] = mult;
            }
        }
        if piv1.mx(piv2) <= tol && inn[n - 1] == 0 {
            inn[n - 1] = k as i64 + 1;
        }
    }
    if a[n - 1].abs() <= scale1 * tol && inn[n - 1] == 0 {
        inn[n - 1] = n as i64;
    }
}

fn lagts<R: Fl>(a: &[R], b: &[R], c: &[R], d: &[R], inn: &[i64], y: &mut [R], eps: R, ssfmin: R) {
    let n = a.len();
    let (zero, one) = (R::f(0.0), R::f(1.0));
    let bignum = one / ssfmin;
    let mut tol = a[0].abs();
    if n > 1 {
        tol = tol.mx(a[1].abs().mx(b[0].abs()));
    }
    for k in 2..n {
        tol = tol.mx(a[k].abs()).mx(b[k - 1].abs().mx(d[k - 2].abs()));
    }
    tol = tol * eps;
    if tol == zero {
        tol = eps;
    }
    for k in 1..n {
        if inn[k - 1] == 0 {
            y[k] = y[k] - c[k - 1] * y[k - 1];
        } else {
            let temp = y[k - 1];
            y[k - 1] = y[k];
            y[k] = temp - c[k - 1] * y[k];
        }
    }
    for k in (0..n).rev() {
        let mut temp = y[k];
        if k + 1 < n {
            temp = temp - b[k] * y[k + 1];
        }
        if k + 2 < n {
            temp = temp - d[k] * y[k + 2];
        }
        let mut ak = a[k];
        let mut pert = if ak >= zero { tol.abs() } else { -tol.abs() };
        loop {
            let absak = ak.abs();
            if absak >= one {
                break;
            }
            if absak < ssfmin {
                if absak == zero || temp.abs() * ssfmin > absak {
                    ak = ak + pert;
                    pert = R::f(2.0) * pert;
                } else {
                    temp = temp * bignum;
                    ak = ak * bignum;
                    break;
                }
            } else if temp.abs() > absak * bignum {
                ak = ak + pert;
                pert = R::f(2.0) * pert;
            } else {
                break;
            }
        }
        y[k] = temp / ak;
    }
}

/// syevx's result on the CPU from the tridiagonal (d, e): (eigenvalues ascending, ifail renumbered, info).
fn cpu_syevx<R: Fl>(
    vectors: bool,
    rk: i32,
    d: &[R],
    e: &[R],
    vl: R,
    vu: R,
    il: i64,
    iu: i64,
    abstol: R,
) -> (Vec<R>, Vec<i64>, i64) {
    let bz = cpu_stebz(rk, !vectors, d, e, vl, vu, il, iu, abstol);
    if !vectors {
        return (bz.w, vec![], bz.info);
    }
    let fails = cpu_stein_fails(d, e, &bz.w, &bz.ib, &bz.is);
    // syevx_sort_eigs: shell sort; a vector's new place renumbers ifail
    let mut w = bz.w.clone();
    let mut map: Vec<usize> = (0..w.len()).collect();
    for gap in [701usize, 301, 132, 57, 23, 10, 4, 1] {
        for i in gap..w.len() {
            let (t, it) = (w[i], map[i]);
            let mut j = i;
            while j >= gap && w[j - gap] > t {
                w[j] = w[j - gap];
                map[j] = map[j - gap];
                j -= gap;
            }
            w[j] = t;
            map[j] = it;
        }
    }
    let pos = |old: usize| map.iter().position(|&m| m == old).unwrap();
    let ifail = fails.iter().map(|&f| pos(f as usize - 1) as i64 + 1).collect::<Vec<_>>();
    let info = ifail.len() as i64;
    (w, ifail, info)
}

/// A Hermitian matrix with eigenvalue clusters (pairs 1e-3 apart) for abstol to merge.
fn clustered<T: S>(n: usize, seed: u64) -> M {
    let mut rng = Rng(seed);
    let vals: Vec<f64> = (0..n).map(|i| (i / 2) as f64 * 0.37 - 1.0 + (i % 2) as f64 * 1e-3).collect();
    let q = unitary::<T>(n, &mut rng);
    q.mul(&M::diag(&vals)).mul(&q.h())
}

/// A tridiagonal matrix on which stein, given rocSOLVER's eigenvalues for abstol 1, does not converge for some
/// vectors (found by a search with the CPU reference).
fn stein_trap() -> M {
    let mut rng = Rng(339);
    let n = 9;
    let _ = unitary::<f64>(n, &mut rng);
    let (d, e) = tri_de(n, &mut rng);
    tridiag(&d, &e)
}

/// The tridiagonal form the device's sytrd gives of the lower triangle of `a`.
fn dev_tridiag<T: S>(h: H, a: &M) -> (Vec<T::R>, Vec<T::R>) {
    let n = a.r;
    let da = dev_mats::<T>(std::slice::from_ref(a), n);
    tridiag_of::<T>(h, &da, n)
}

fn tridiag_of<T: S>(h: H, da: &Dev<T>, n: usize) -> (Vec<T::R>, Vec<T::R>) {
    let d = Dev::<T::R>::zeros(n, 1);
    let e = Dev::<T::R>::zeros(n, 1);
    let tau = Dev::<T>::zeros(n, 1);
    let st = rs!(format!("rocsolver_{}{}", T::P, sy::<T>("sytrd")), (H, u32, i32, *mut T, i32, *mut T::R, *mut T::R, *mut T);
        h, 122, n as i32, da.ptr(), n as i32, d.ptr(), e.ptr(), tau.ptr());
    assert_eq!(st, 0);
    let r = |v: Vec<f64>| v.into_iter().map(|x| <T::R as S>::from(Z::r(x))).collect::<Vec<_>>();
    (r(get_reals::<T>(&d, 0, n)), r(get_reals::<T>(&e, 0, n)))
}

/// The device's eigenvalues match the CPU bisection's to rounding (the kernels may contract to fused multiply-adds).
fn same_bisection(got: &[f64], want: &[f64], eps: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: nev");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= 64.0 * eps * w.abs().max(1.0), "{what}: {got:?} vs {want:?}");
    }
}

/// abstol values: rocSOLVER's default (0, and the eps |T| of a negative one) and coarse ones that stop the
/// bisection early (1.0 makes stein fail on `stein_trap`'s matrix).
const ABSTOLS: [f64; 5] = [0.0, -1.0, 0.05, 0.3, 1.0];

#[test]
fn syevx_bisects_to_abstol_as_rocsolver() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H)
    where
        T::R: Fl,
    {
        let r = |x: f64| <T::R as S>::from(Z::r(x));
        let mut saw_fail = false;
        for m0 in [clustered::<T>(12, 71), stein_trap()] {
            let n = m0.r;
            let (d, e) = dev_tridiag::<T>(h, &m0);
            for (erange, vl, vu, il, iu) in
                [(231u32, 0.0, 0.0, 1usize, 1usize), (232, -0.9, 0.8, 1, 1), (233, 0.0, 0.0, 3, 9)]
            {
                let rk = erange as i32 - 231;
                for evect in [ORIGINAL, NONE] {
                    let vectors = evect == ORIGINAL;
                    let mut by_tol = vec![];
                    for abstol in ABSTOLS {
                        for form in FORMS {
                            let batch = form.batch();
                            let ms = vec![m0.clone(); batch];
                            let ldz = n + 2;
                            let a = dev_mats::<T>(&ms, n);
                            let w = Dev::<T::R>::zeros(n, batch);
                            let z = dev_mats::<T>(&vec![M::zeros(n, n); batch], ldz);
                            let ifail = dev_ints::<i32>(n, batch, -5);
                            let nev = dev_info::<i32>(batch);
                            let info = dev_info::<i32>(batch);
                            let name = form.name::<T, i32>(&sy::<T>("syevx"));
                            let (ni, lz, bi, ili, iui) = (n as i32, ldz as i32, batch as i32, il as i32, iu as i32);
                            type Rp<T> = *mut <T as S>::R;
                            type P = *mut i32;
                            type A<T> = *const *mut T;
                            let st = match form {
                                Form::Plain => {
                                    rs!(name, (H, u32, u32, u32, i32, *mut T, i32, T::R, T::R, i32, i32, T::R, P, Rp<T>, *mut T, i32, P, P);
                                h, evect, erange, 122, ni, a.ptr(), ni, r(vl), r(vu), ili, iui, r(abstol), nev.ptr(), w.ptr(), z.ptr(), lz, ifail.ptr(), info.ptr())
                                }
                                Form::Batched => {
                                    rs!(name, (H, u32, u32, u32, i32, A<T>, i32, T::R, T::R, i32, i32, T::R, P, Rp<T>, i64, A<T>, i32, P, i64, P, i32);
                                h, evect, erange, 122, ni, a.array(), ni, r(vl), r(vu), ili, iui, r(abstol), nev.ptr(), w.ptr(), w.stride, z.array(), lz, ifail.ptr(), ifail.stride, info.ptr(), bi)
                                }
                                Form::Strided => {
                                    rs!(name, (H, u32, u32, u32, i32, *mut T, i32, i64, T::R, T::R, i32, i32, T::R, P, Rp<T>, i64, *mut T, i32, i64, P, i64, P, i32);
                                h, evect, erange, 122, ni, a.ptr(), ni, a.stride, r(vl), r(vu), ili, iui, r(abstol), nev.ptr(), w.ptr(), w.stride, z.ptr(), lz, z.stride, ifail.ptr(), ifail.stride, info.ptr(), bi)
                                }
                            };
                            assert_eq!(st, 0, "{name}");
                            let (rw, rf, rinfo) =
                                cpu_syevx(vectors, rk, &d, &e, r(vl), r(vu), il as i64, iu as i64, r(abstol));
                            let want: Vec<f64> = rw.iter().map(|&x| x.into()).collect();
                            let what = format!("{name} evect {evect} range {erange} abstol {abstol}");
                            for b in 0..batch {
                                let k = get_ints(&nev, b, 1)[0] as usize;
                                let got = get_reals::<T>(&w, b, k);
                                same_bisection(&got, &want, T::EPS, &what);
                                assert_eq!(get_ints(&info, b, 1)[0], rinfo, "{what}: info");
                                if vectors {
                                    assert_eq!(get_ints(&ifail, b, rinfo as usize), rf, "{what}: ifail");
                                    // ifail beyond info is rocSOLVER's zero, beyond nev untouched
                                    assert!(get_ints(&ifail, b, k)[rinfo as usize..].iter().all(|&f| f == 0), "{what}");
                                    saw_fail |= rinfo > 0;
                                    if abstol <= 0.0 && k > 0 {
                                        eigpairs::<T>(&m0, &get_mat::<T>(&z, b, n, k, ldz), &got, &what);
                                    }
                                }
                            }
                            if form == Form::Plain {
                                by_tol.push(want);
                            }
                        }
                    }
                    // a coarse abstol moves the eigenvalues off the default's
                    let off = by_tol[0].iter().zip(&by_tol[3]).fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
                    assert!(by_tol[0].len() != by_tol[3].len() || off > 1e-3, "abstol 0.3 changes range {erange}");
                }
            }
        }
        // in double precision abstol 1 makes inverse iteration fail on stein_trap (ifail, info > 0)
        assert!(saw_fail || T::EPS > 1e-10, "{} no stein failure", T::P);
    }
    each_type!(all, h);
}

/// The tridiagonal form of the generalized problem (a, b) the device reaches: potrf of B, sygst, sytrd (lower).
fn dev_gen_tridiag<T: S>(h: H, a: &M, b: &M, itype: u32) -> (Vec<T::R>, Vec<T::R>) {
    let n = a.r;
    let (da, db) = (dev_mats::<T>(std::slice::from_ref(a), n), dev_mats::<T>(std::slice::from_ref(b), n));
    let info = dev_info::<i32>(1);
    let st = rs!(format!("rocsolver_{}potrf", T::P), (H, u32, i32, *mut T, i32, *mut i32);
        h, 122, n as i32, db.ptr(), n as i32, info.ptr());
    assert_eq!(st, 0);
    let st = rs!(format!("rocsolver_{}{}", T::P, sy::<T>("sygst")), (H, u32, u32, i32, *mut T, i32, *mut T, i32);
        h, itype, 122, n as i32, da.ptr(), n as i32, db.ptr(), n as i32);
    assert_eq!(st, 0);
    tridiag_of::<T>(h, &da, n)
}

#[test]
fn sygvx_bisects_to_abstol_and_reports_b_not_positive_definite() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H)
    where
        T::R: Fl,
    {
        let r = |x: f64| <T::R as S>::from(Z::r(x));
        let n = 10;
        for itype in [221u32, 222, 223] {
            let (as_, bs) = pairs_of::<T>(1, n, 31);
            let (d, e) = dev_gen_tridiag::<T>(h, &as_[0], &bs[0], itype);
            for (erange, vl, vu, il, iu) in
                [(231u32, 0.0, 0.0, 1usize, 1usize), (232, -0.5, 0.6, 1, 1), (233, 0.0, 0.0, 2, 7)]
            {
                let rk = erange as i32 - 231;
                let mut by_tol = vec![];
                for abstol in ABSTOLS {
                    for form in FORMS {
                        let batch = form.batch();
                        let a = dev_mats::<T>(&vec![as_[0].clone(); batch], n);
                        let b = dev_mats::<T>(&vec![bs[0].clone(); batch], n);
                        let ldz = n + 1;
                        let w = Dev::<T::R>::zeros(n, batch);
                        let z = dev_mats::<T>(&vec![M::zeros(n, n); batch], ldz);
                        let ifail = dev_ints::<i32>(n, batch, -5);
                        let nev = dev_info::<i32>(batch);
                        let info = dev_info::<i32>(batch);
                        let name = form.name::<T, i32>(&sy::<T>("sygvx"));
                        let (ni, lz, bi, ili, iui) = (n as i32, ldz as i32, batch as i32, il as i32, iu as i32);
                        type Rp<T> = *mut <T as S>::R;
                        type P = *mut i32;
                        type A<T> = *const *mut T;
                        let ev = ORIGINAL;
                        let st = match form {
                            Form::Plain => {
                                rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, *mut T, i32, T::R, T::R, i32, i32, T::R, P, Rp<T>, *mut T, i32, P, P);
                                h, itype, ev, erange, 122, ni, a.ptr(), ni, b.ptr(), ni, r(vl), r(vu), ili, iui, r(abstol), nev.ptr(), w.ptr(), z.ptr(), lz, ifail.ptr(), info.ptr())
                            }
                            Form::Batched => {
                                rs!(name, (H, u32, u32, u32, u32, i32, A<T>, i32, A<T>, i32, T::R, T::R, i32, i32, T::R, P, Rp<T>, i64, A<T>, i32, P, i64, P, i32);
                                h, itype, ev, erange, 122, ni, a.array(), ni, b.array(), ni, r(vl), r(vu), ili, iui, r(abstol), nev.ptr(), w.ptr(), w.stride, z.array(), lz, ifail.ptr(), ifail.stride, info.ptr(), bi)
                            }
                            Form::Strided => {
                                rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, i64, *mut T, i32, i64, T::R, T::R, i32, i32, T::R, P, Rp<T>, i64, *mut T, i32, i64, P, i64, P, i32);
                                h, itype, ev, erange, 122, ni, a.ptr(), ni, a.stride, b.ptr(), ni, b.stride, r(vl), r(vu), ili, iui, r(abstol), nev.ptr(), w.ptr(), w.stride, z.ptr(), lz, z.stride, ifail.ptr(), ifail.stride, info.ptr(), bi)
                            }
                        };
                        assert_eq!(st, 0, "{name}");
                        let (rw, rf, rinfo) =
                            cpu_syevx(true, rk, &d, &e, r(vl), r(vu), il as i64, iu as i64, r(abstol));
                        let want: Vec<f64> = rw.iter().map(|&x| x.into()).collect();
                        let what = format!("{name} itype {itype} range {erange} abstol {abstol}");
                        for bb in 0..batch {
                            let k = get_ints(&nev, bb, 1)[0] as usize;
                            let got = get_reals::<T>(&w, bb, k);
                            same_bisection(&got, &want, T::EPS, &what);
                            assert_eq!(get_ints(&info, bb, 1)[0], rinfo, "{what}: info");
                            assert_eq!(get_ints(&ifail, bb, rinfo as usize), rf, "{what}: ifail");
                            if abstol <= 0.0 && k > 0 {
                                let x = get_mat::<T>(&z, bb, n, k, ldz);
                                gen_pairs::<T>(&as_[0], &bs[0], &x, &got, itype, &what);
                            }
                        }
                        if form == Form::Plain {
                            by_tol.push(want);
                        }
                    }
                }
                let off = by_tol[0].iter().zip(&by_tol[3]).fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
                assert!(erange != 231 || off > 1e-3, "abstol 0.3 changes the eigenvalues");
            }
        }
        // B not positive definite: info n + potrf's, nev 0
        let (as_, mut bs) = pairs_of::<T>(1, n, 32);
        let k0 = 4;
        let mut neg = M::eye(n);
        neg.a[k0 * n + k0] = Z::r(-1.0);
        bs[0] = bs[0].mul(&neg).mul(&bs[0]);
        let (a, b) = (dev_mats::<T>(&as_, n), dev_mats::<T>(&bs, n));
        let w = Dev::<T::R>::zeros(n, 1);
        let z = dev_mats::<T>(&[M::zeros(n, n)], n);
        let ifail = dev_ints::<i32>(n, 1, -5);
        let (nev, info) = (dev_info::<i32>(1), dev_info::<i32>(1));
        let name = format!("rocsolver_{}{}", T::P, sy::<T>("sygvx"));
        let st = rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, *mut T, i32, T::R, T::R, i32, i32, T::R, *mut i32, *mut T::R, *mut T, i32, *mut i32, *mut i32);
            h, 221, ORIGINAL, 231, 122, n as i32, a.ptr(), n as i32, b.ptr(), n as i32, r(0.0), r(0.0), 1, 1, r(0.0), nev.ptr(), w.ptr(), z.ptr(), n as i32, ifail.ptr(), info.ptr());
        assert_eq!(st, 0);
        let got = get_ints(&info, 0, 1)[0];
        assert!(got > n as i64 && got <= 2 * n as i64, "{name}: info {got}");
        assert_eq!(get_ints(&nev, 0, 1)[0], 0, "{name}: nev");
    }
    each_type!(all, h);
}

#[test]
fn syev_and_sygv_leave_e_converged() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        // E is the tridiagonal's off-diagonal: syev's steqr converges all of it to zero; syevd's stedc (n 40: two
        // levels, four sub-blocks of 10) converges the sub-blocks' and keeps the three it divides at
        let n = 40usize;
        for r in ["syev", "syevd", "sygv", "sygvd"] {
            let (as_, bs) = pairs_of::<T>(1, n, 9);
            let a = dev_mats::<T>(&as_, n);
            let b = dev_mats::<T>(&bs, n);
            let d = Dev::<T::R>::zeros(n, 1);
            let e = dev_reals::<T>(&[vec![7.0; n]], n);
            let info = dev_info::<i32>(1);
            let name = format!("rocsolver_{}{}", T::P, sy::<T>(r));
            let st = if r.starts_with("syev") {
                rs!(name, (H, u32, u32, i32, *mut T, i32, *mut T::R, *mut T::R, *mut i32);
                    h, ORIGINAL, 121, n as i32, a.ptr(), n as i32, d.ptr(), e.ptr(), info.ptr())
            } else {
                rs!(name, (H, u32, u32, u32, i32, *mut T, i32, *mut T, i32, *mut T::R, *mut T::R, *mut i32);
                    h, 221, ORIGINAL, 121, n as i32, a.ptr(), n as i32, b.ptr(), n as i32, d.ptr(), e.ptr(), info.ptr())
            };
            assert_eq!(st, 0);
            assert_eq!(get_ints(&info, 0, 1)[0], 0);
            let got = get_reals::<T>(&e, 0, n - 1);
            if r.ends_with('d') {
                let kept: Vec<usize> = (0..n - 1).filter(|&i| got[i] != 0.0).collect();
                assert_eq!(kept, [9, 19, 29], "{name}: E {got:?}");
            } else {
                assert!(got.iter().all(|&x| x == 0.0), "{name}: E");
            }
        }
    }
    each_type!(all, h);
}

/// zheevdx over more problems than a grid's y dimension holds (65535): stedcx's C := C V (local_gemm, a complex C
/// part by part) copies in pieces of the batch, each problem's vectors its own.
#[test]
fn heevdx_multiplies_the_vectors_of_a_batch_past_the_grid_limit() {
    let (_g, h) = setup!();
    type T = C64;
    let (n, batch) = (16usize, 65536 + 300);
    let ms = herms::<T>(batch, n, 9);
    let a = dev_mats::<T>(&ms, n);
    let w = Dev::<f64>::zeros(n, batch);
    let z = Dev::<T>::zeros(n * n, batch);
    let (nev, info) = (dev_info::<i32>(batch), dev_info::<i32>(batch));
    type P = *mut i32;
    let st = rs!("rocsolver_zheevdx_strided_batched",
        (H, u32, u32, u32, i32, *mut T, i32, i64, f64, f64, i32, i32, P, *mut f64, i64, *mut T, i32, i64, P, i32);
        h, ORIGINAL, 231, 122, n as i32, a.ptr(), n as i32, a.stride, 0.0, 0.0, 0, 0, nev.ptr(), w.ptr(), w.stride,
        z.ptr(), n as i32, z.stride, info.ptr(), batch as i32);
    assert_eq!(st, 0);
    let all = |d: &Dev<i32>| -> Vec<i32> {
        let mut v = vec![0i32; batch];
        let dr = zlocm_cuda::driver().unwrap();
        unsafe {
            assert_eq!((dr.cuCtxSynchronize)(), zlocm_cuda::CUDA_SUCCESS);
            assert_eq!((dr.cuMemcpy)(v.as_mut_ptr() as u64, d.p, batch * 4), zlocm_cuda::CUDA_SUCCESS);
        }
        v
    };
    assert!(all(&info).iter().all(|&x| x == 0), "info");
    assert!(all(&nev).iter().all(|&x| x == n as i32), "nev");
    for b in [0, 1, 65534, 65535, 65536, 65600, batch - 1] {
        let got = get_reals::<T>(&w, b, n);
        close_v(&got, &eigvals(&ms[b]), tol::<T>(n) * 4.0, &format!("problem {b} eigenvalues"));
        eigpairs::<T>(&ms[b], &get_mat::<T>(&z, b, n, n, n), &got, &format!("problem {b} vectors"));
    }
}
