//! zlocm's rocSOLVER: the eigenproblem routines (the tridiagonal and bidiagonal solvers, and the drivers of the
//! Hermitian and generalized Hermitian-definite eigenproblems with their Jacobi, divide-and-conquer and subset forms),
//! in every precision and form, against CPU references. The tests pass, skipped, without a CUDA device.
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
        for n in [1, 2, 7, 40] {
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
            for n in [1, 6, 40] {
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
                    match evect {
                        TRIDIAGONAL => eigpairs::<T>(&t, &got, &w, &format!("{name} vectors of T")),
                        ORIGINAL => eigpairs::<T>(&q0.mul(&t).mul(&q0.h()), &got, &w, &format!("{name} vectors of A")),
                        _ => same::<T>(&got, &q0, &format!("{name} keeps C without vectors")),
                    }
                    kept_junk::<T>(&c, 0, n, n, ldc);
                }
            }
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

#[test]
fn stedcx_computes_a_subset_of_tridiagonal_eigenpairs() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(42);
        for n in [1usize, 7, 36] {
            for (erange, vl, vu, il, iu) in
                [(231u32, 0.0, 0.0, 0, 0), (232, -0.5, 1.0, 0, 0), (233, 0.0, 0.0, 1, n.div_ceil(2))]
            {
                for evect in [TRIDIAGONAL, ORIGINAL] {
                    let (d0, e0) = tri_de(n, &mut rng);
                    let t = tridiag(&d0, &e0);
                    let q0 = unitary::<T>(n, &mut rng);
                    let want = select(&eigvals(&t), erange, vl, vu, il, iu);
                    let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
                    let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
                    let w = Dev::<T::R>::zeros(n, 1);
                    let c = dev_mats::<T>(std::slice::from_ref(&q0), n);
                    let (nev, info) = (dev_info::<i32>(1), dev_info::<i32>(1));
                    let st = rs!(format!("rocsolver_{}stedcx", T::P),
                        (H, u32, u32, i32, T::R, T::R, i32, i32, *mut T::R, *mut T::R, *mut i32, *mut T::R, *mut T, i32, *mut i32);
                        h, evect, erange, n as i32, <T::R as S>::from(Z::r(vl)), <T::R as S>::from(Z::r(vu)), il as i32, iu as i32,
                        d.ptr(), e.ptr(), nev.ptr(), w.ptr(), c.ptr(), n as i32, info.ptr());
                    assert_eq!(st, 0);
                    assert_eq!(get_ints(&info, 0, 1)[0], 0);
                    let k = get_ints(&nev, 0, 1)[0] as usize;
                    assert_eq!(k, want.len(), "stedcx nev (range {erange})");
                    let got_w = get_reals::<T>(&w, 0, k);
                    close_v(&got_w, &want, tol::<T>(n), "stedcx eigenvalues");
                    let v = get_mat::<T>(&c, 0, n, k, n);
                    let a = if evect == TRIDIAGONAL { t.clone() } else { q0.mul(&t).mul(&q0.h()) };
                    eigpairs::<T>(&a, &v, &got_w, &format!("stedcx vectors (evect {evect}, range {erange})"));
                }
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
                        // stein: the vectors of T for those values
                        if k > 0 {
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
                let st = rs!(name, (H, u32, u32, u32, i32, *mut T, i32, T::R, T::R, i32, i32, T::R, *mut i32, *mut T::R, *mut i32);
                    h, ORIGINAL, erange, 121, n as i32, a.ptr(), n as i32, r(vl), r(vu), il as i32, iu as i32, r(0.0), &mut hnev, w.ptr(), info.ptr());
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
                let st = rs!(name, (H, u32, u32, u32, u32, i32, *mut T, i32, *mut T, i32, T::R, T::R, i32, i32, T::R, *mut i32, *mut T::R, *mut i32);
                    h, 221, ORIGINAL, erange, 122, n as i32, a.ptr(), n as i32, b.ptr(), n as i32, r(vl), r(vu), il as i32, iu as i32, r(0.0), &mut hnev, w.ptr(), info.ptr());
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
