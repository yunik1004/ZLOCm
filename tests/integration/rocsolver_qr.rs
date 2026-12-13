//! zlocm's rocSOLVER: the Householder routines (QR, LQ, QL and RQ factorizations, their factors and products, least
//! squares, the bidiagonal and tridiagonal reductions and the generalized eigenproblem's), and the auxiliaries on
//! reflectors and rotations, in every precision and form, against CPU references. The tests fail without
//! a CUDA device.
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

fn mats<T: S>(batch: usize, seed: u64, f: impl Fn(&mut Rng) -> M) -> Vec<M> {
    let mut rng = Rng(seed * 104729 + T::P.as_bytes()[0] as u64);
    (0..batch).map(|_| f(&mut rng)).collect()
}

/// The kind names of the four factorizations, and whether their reflectors are rows.
const KINDS: [(&str, &str); 4] = [("geqrf", "geqr2"), ("gelqf", "gelq2"), ("geqlf", "geql2"), ("gerqf", "gerq2")];

/// Q of factorization `kind` (0 QR, 1 LQ, 2 QL, 3 RQ) from its result f and tau.
fn q_of(kind: usize, f: &M, tau: &[Z]) -> M {
    match kind {
        0 => q_of_qr(f, tau),
        1 => q_of_lq(f, tau),
        2 => q_of_ql(f, tau),
        _ => q_of_rq(f, tau),
    }
}

/// The triangular factor of factorization `kind` in f, as the m x n matrix it multiplies Q with.
fn r_of(kind: usize, f: &M) -> M {
    let (m, n) = (f.r as i64, f.c as i64);
    let mut r = M::zeros(f.r, f.c);
    for j in 0..f.c {
        for i in 0..f.r {
            let (ii, jj) = (i as i64, j as i64);
            let keep = match kind {
                0 => ii <= jj,
                1 => ii >= jj,
                2 => ii - jj >= m - n,
                _ => jj - ii >= n - m,
            };
            if keep {
                r[(i, j)] = f[(i, j)];
            }
        }
    }
    r
}

fn factor_case<T: S, N: I>(h: H, kind: usize, routine: &str, form: Form, m: usize, n: usize) {
    let batch = form.batch();
    let lda = m + 1;
    let k = m.min(n);
    let ms = mats::<T>(batch, (m * 10 + n) as u64, |r| M::random::<T>(m, n, r));
    let a = dev_mats::<T>(&ms, lda);
    let tau = Dev::<T>::zeros(k.max(1), batch);
    let name = form.name::<T, N>(routine);
    let (mi, ni, li, bi) = (N::i(m as i64), N::i(n as i64), N::i(lda as i64), N::i(batch as i64));
    let st = match form {
        Form::Plain => rs!(name, (H, N, N, *mut T, N, *mut T); h, mi, ni, a.ptr(), li, tau.ptr()),
        Form::Batched => rs!(name, (H, N, N, *const *mut T, N, *mut T, i64, N);
            h, mi, ni, a.array(), li, tau.ptr(), tau.stride, bi),
        Form::Strided => rs!(name, (H, N, N, *mut T, N, i64, *mut T, i64, N);
            h, mi, ni, a.ptr(), li, a.stride, tau.ptr(), tau.stride, bi),
    };
    assert_eq!(st, 0, "{name}");
    check_factor::<T>(&a, &tau, &ms, kind, m, n, lda, &name);
}

fn check_factor<T: S>(a: &Dev<T>, tau: &Dev<T>, ms: &[M], kind: usize, m: usize, n: usize, lda: usize, name: &str) {
    let k = m.min(n);
    for (b, m0) in ms.iter().enumerate() {
        let f = get_mat::<T>(a, b, m, n, lda);
        let t = get_vec::<T>(tau, b, k);
        let q = q_of(kind, &f, &t);
        orthonormal::<T>(&q, &format!("{name} Q of {m}x{n}"));
        let r = r_of(kind, &f);
        let prod = if kind == 0 || kind == 2 { q.mul(&r) } else { r.mul(&q) };
        close(&prod, m0, tol::<T>(m.max(n)), &format!("{name} {m}x{n} problem {b}"));
        kept_junk::<T>(a, b, m, n, lda);
    }
}

#[test]
fn the_four_householder_factorizations_reconstruct_a() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for (kind, (blocked, unblocked)) in KINDS.iter().enumerate() {
                for (m, n) in [(6, 4), (4, 6), (5, 5), (1, 3), (40, 36)] {
                    factor_case::<T, i32>(h, kind, blocked, form, m, n);
                    factor_case::<T, i32>(h, kind, unblocked, form, m, n);
                }
            }
            for (m, n) in [(7, 5), (40, 40)] {
                factor_case::<T, i64>(h, 0, "geqrf", form, m, n);
                factor_case::<T, i64>(h, 0, "geqr2", form, m, n);
            }
        }
        // geqrf_ptr_batched: tau as an array of pointers too
        let (m, n, batch) = (6, 4, 3);
        let ms = mats::<T>(batch, 77, |r| M::random::<T>(m, n, r));
        let a = dev_mats::<T>(&ms, m);
        let tau = Dev::<T>::zeros(n, batch);
        let st = rs!(format!("rocsolver_{}geqrf_ptr_batched", T::P), (H, i32, i32, *const *mut T, i32, *const *mut T, i32);
            h, m as i32, n as i32, a.array(), m as i32, tau.array(), batch as i32);
        assert_eq!(st, 0);
        check_factor::<T>(&a, &tau, &ms, 0, m, n, m, "geqrf_ptr_batched");
    }
    each_type!(all, h);
}

/// The plain factorization `kind` of m0 on the device: the result and tau on the host and device.
fn factored<T: S>(h: H, kind: usize, m0: &M, lda: usize) -> (M, Vec<Z>, Dev<T>, Dev<T>) {
    let (m, n) = (m0.r, m0.c);
    let a = dev_mats::<T>(std::slice::from_ref(m0), lda);
    let tau = Dev::<T>::zeros(m.min(n).max(1), 1);
    let st = rs!(format!("rocsolver_{}{}", T::P, KINDS[kind].0), (H, i32, i32, *mut T, i32, *mut T);
        h, m as i32, n as i32, a.ptr(), lda as i32, tau.ptr());
    assert_eq!(st, 0);
    (get_mat::<T>(&a, 0, m, n, lda), get_vec::<T>(&tau, 0, m.min(n)), a, tau)
}

/// The real or complex name of an orthogonal / unitary routine.
fn on<T: S>(real: &str) -> String {
    let r = if T::COMPLEX { real.replacen("or", "un", 1) } else { real.to_string() };
    format!("rocsolver_{}{r}", T::P)
}

#[test]
fn org_and_ung_generate_q() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(21);
        // QR: Q's first n columns from k reflectors
        for (m, n, k) in [(7, 5, 5), (7, 5, 3), (6, 6, 6), (40, 35, 30)] {
            let (f, tau, a, dt) = factored::<T>(h, 0, &M::random::<T>(m, n, &mut rng), m + 1);
            for r in ["org2r", "orgqr"] {
                let a2 = dev_mats::<T>(std::slice::from_ref(&f), m + 1);
                let st = rs!(on::<T>(r), (H, i32, i32, i32, *mut T, i32, *mut T); h, m as i32, n as i32, k as i32, a2.ptr(), m as i32 + 1, dt.ptr());
                assert_eq!(st, 0);
                let want = q_of_qr(&f, &tau[..k]).cols(0, n);
                close(&get_mat::<T>(&a2, 0, m, n, m + 1), &want, tol::<T>(m), &on::<T>(r));
            }
            drop(a);
        }
        // LQ: Q's first m rows
        for (m, n, k) in [(5, 7, 5), (5, 7, 2), (30, 40, 30)] {
            let (f, tau, _a, dt) = factored::<T>(h, 1, &M::random::<T>(m, n, &mut rng), m);
            for r in ["orgl2", "orglq"] {
                let a2 = dev_mats::<T>(std::slice::from_ref(&f), m);
                let st = rs!(on::<T>(r), (H, i32, i32, i32, *mut T, i32, *mut T); h, m as i32, n as i32, k as i32, a2.ptr(), m as i32, dt.ptr());
                assert_eq!(st, 0);
                let want = q_of_lq(&f, &tau[..k]).rows(0, m);
                close(&get_mat::<T>(&a2, 0, m, n, m), &want, tol::<T>(n), &on::<T>(r));
            }
        }
        // QL: Q's last n columns from the last k reflectors
        for (m, n, k) in [(7, 5, 5), (7, 5, 3), (36, 30, 30)] {
            let (f, tau, _a, dt) = factored::<T>(h, 2, &M::random::<T>(m, n, &mut rng), m);
            for r in ["org2l", "orgql"] {
                let a2 = dev_mats::<T>(std::slice::from_ref(&f), m);
                let tau_k = Dev::new(&dt.get(0)[n - k..n], k, 1);
                let st = rs!(on::<T>(r), (H, i32, i32, i32, *mut T, i32, *mut T); h, m as i32, n as i32, k as i32, a2.ptr(), m as i32, tau_k.ptr());
                assert_eq!(st, 0);
                let want = q_of_ql(&f, &tau[n - k..]).cols(m - n, m);
                close(&get_mat::<T>(&a2, 0, m, n, m), &want, tol::<T>(m), &on::<T>(r));
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn orm_and_unm_multiply_by_q() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(22);
        let ops: &[u32] = if T::COMPLEX { &[111, 113] } else { &[111, 112] };
        for (kind, rs_) in [(0usize, ["orm2r", "ormqr"]), (1, ["orml2", "ormlq"]), (2, ["orm2l", "ormql"])] {
            for left in [true, false] {
                for &op in ops {
                    let (m, n, k) = (6usize, 5usize, 4usize);
                    let nq = if left { m } else { n };
                    // the reflectors: an nq x k factorization (k x nq for LQ)
                    let src = if kind == 1 || kind == 3 {
                        M::random::<T>(k, nq, &mut rng)
                    } else {
                        M::random::<T>(nq, k, &mut rng)
                    };
                    let lda = src.r;
                    let (f, tau, a, dt) = factored::<T>(h, kind, &src, lda);
                    let q = q_of(kind, &f, &tau);
                    let c0 = M::random::<T>(m, n, &mut rng);
                    let opq = if op == 111 { q.clone() } else { q.h() };
                    let want = if left { opq.mul(&c0) } else { c0.mul(&opq) };
                    for r in rs_ {
                        let c = dev_mats::<T>(std::slice::from_ref(&c0), m + 1);
                        let side = if left { 141u32 } else { 142 };
                        let st = rs!(on::<T>(r), (H, u32, u32, i32, i32, i32, *mut T, i32, *mut T, *mut T, i32);
                            h, side, op, m as i32, n as i32, k as i32, a.ptr(), lda as i32, dt.ptr(), c.ptr(), m as i32 + 1);
                        assert_eq!(st, 0, "{}", on::<T>(r));
                        close(
                            &get_mat::<T>(&c, 0, m, n, m + 1),
                            &want,
                            tol::<T>(m),
                            &format!("{} left {left} op {op}", on::<T>(r)),
                        );
                    }
                }
            }
        }
        // the other transposition is invalid
        let bad = if T::COMPLEX { 112 } else { 113 };
        let st = rs!(on::<T>("ormqr"), (H, u32, u32, i32, i32, i32, *mut T, i32, *mut T, *mut T, i32);
            h, 141, bad, 1, 1, 1, std::ptr::null_mut(), 1, std::ptr::null_mut(), std::ptr::null_mut(), 1);
        assert_eq!(st, 11);
    }
    each_type!(all, h);
}

/// Q and P of gebrd's result f (m x n) with tauq and taup: Q^H A P = B.
fn qp_of_gebrd(f: &M, tauq: &[Z], taup: &[Z]) -> (M, M) {
    let (m, n) = (f.r, f.c);
    let k = m.min(n);
    let mut q = M::eye(m);
    let mut p = M::eye(n);
    for i in 0..k {
        if m >= n {
            let v: Vec<Z> = (i + 1..m).map(|r| f[(r, i)]).collect();
            times_reflector(&mut q, &reflector_v(m, i, &v, false), tauq[i], false);
            if i + 1 < n {
                let w: Vec<Z> = (i + 2..n).map(|c| f[(i, c)].conj()).collect();
                times_reflector(&mut p, &reflector_v(n, i + 1, &w, false), taup[i], false);
            }
        } else {
            let w: Vec<Z> = (i + 1..n).map(|c| f[(i, c)].conj()).collect();
            times_reflector(&mut p, &reflector_v(n, i, &w, false), taup[i], false);
            if i + 1 < m {
                let v: Vec<Z> = (i + 2..m).map(|r| f[(r, i)]).collect();
                times_reflector(&mut q, &reflector_v(m, i + 1, &v, false), tauq[i], false);
            }
        }
    }
    (q, p)
}

/// The bidiagonal m x n matrix of (d, e): upper when m >= n.
fn bidiag(m: usize, n: usize, d: &[f64], e: &[f64]) -> M {
    let mut b = M::zeros(m, n);
    for (i, &x) in d.iter().enumerate() {
        b[(i, i)] = Z::r(x);
    }
    for (i, &x) in e.iter().enumerate() {
        if m >= n {
            b[(i, i + 1)] = Z::r(x);
        } else {
            b[(i + 1, i)] = Z::r(x);
        }
    }
    b
}

struct Gebrd<T: S> {
    a: Dev<T>,
    d: Dev<T::R>,
    e: Dev<T::R>,
    tq: Dev<T>,
    tp: Dev<T>,
}

fn gebrd_run<T: S>(h: H, routine: &str, form: Form, ms: &[M], lda: usize) -> Gebrd<T> {
    let (m, n, batch) = (ms[0].r, ms[0].c, ms.len());
    let k = m.min(n).max(1);
    let g = Gebrd {
        a: dev_mats::<T>(ms, lda),
        d: Dev::<T::R>::zeros(k, batch),
        e: Dev::<T::R>::zeros(k, batch),
        tq: Dev::<T>::zeros(k, batch),
        tp: Dev::<T>::zeros(k, batch),
    };
    let name = form.name::<T, i32>(routine);
    let (mi, ni, li, bi) = (m as i32, n as i32, lda as i32, batch as i32);
    type R<T> = *mut <T as S>::R;
    let st = match form {
        Form::Plain => rs!(name, (H, i32, i32, *mut T, i32, R<T>, R<T>, *mut T, *mut T);
            h, mi, ni, g.a.ptr(), li, g.d.ptr(), g.e.ptr(), g.tq.ptr(), g.tp.ptr()),
        Form::Batched => {
            rs!(name, (H, i32, i32, *const *mut T, i32, R<T>, i64, R<T>, i64, *mut T, i64, *mut T, i64, i32);
            h, mi, ni, g.a.array(), li, g.d.ptr(), g.d.stride, g.e.ptr(), g.e.stride, g.tq.ptr(), g.tq.stride, g.tp.ptr(), g.tp.stride, bi)
        }
        Form::Strided => {
            rs!(name, (H, i32, i32, *mut T, i32, i64, R<T>, i64, R<T>, i64, *mut T, i64, *mut T, i64, i32);
            h, mi, ni, g.a.ptr(), li, g.a.stride, g.d.ptr(), g.d.stride, g.e.ptr(), g.e.stride, g.tq.ptr(), g.tq.stride, g.tp.ptr(), g.tp.stride, bi)
        }
    };
    assert_eq!(st, 0, "{name}");
    g
}

fn gebrd_case<T: S>(h: H, r: &str, form: Form, m: usize, n: usize) {
    let ms = mats::<T>(form.batch(), (m * 3 + n) as u64, |rg| M::random::<T>(m, n, rg));
    let g = gebrd_run::<T>(h, r, form, &ms, m + 1);
    let k = m.min(n);
    for (b, m0) in ms.iter().enumerate() {
        let f = get_mat::<T>(&g.a, b, m, n, m + 1);
        let (q, p) = qp_of_gebrd(&f, &get_vec::<T>(&g.tq, b, k), &get_vec::<T>(&g.tp, b, k));
        let d = get_reals::<T>(&g.d, b, k);
        let e = get_reals::<T>(&g.e, b, k.saturating_sub(1));
        orthonormal::<T>(&q, "gebrd Q");
        orthonormal::<T>(&p, "gebrd P");
        close(&q.h().mul(m0).mul(&p), &bidiag(m, n, &d, &e), tol::<T>(m.max(n)), &format!("{r} {m}x{n}"));
    }
}

#[test]
fn gebrd_and_gebd2_reduce_to_bidiagonal_form() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for (m, n) in [(6, 4), (4, 6), (5, 5), (1, 1), (20, 13)] {
                for r in ["gebrd", "gebd2"] {
                    gebrd_case::<T>(h, r, form, m, n);
                }
            }
        }
    }
    each_type!(all, h);
}

fn orgbr_case<T: S>(h: H, m: usize, n: usize, rng: &mut Rng) {
    let m0 = M::random::<T>(m, n, rng);
    let g = gebrd_run::<T>(h, "gebrd", Form::Plain, std::slice::from_ref(&m0), m);
    let k = m.min(n);
    let f = get_mat::<T>(&g.a, 0, m, n, m);
    let (q, p) = qp_of_gebrd(&f, &get_vec::<T>(&g.tq, 0, k), &get_vec::<T>(&g.tp, 0, k));
    // orgbr: Q's first min(m, n) columns (from the m x n result, k = n), P^H's first min(m, n) rows (k = m)
    let qa = dev_mats::<T>(std::slice::from_ref(&f), m);
    let st = rs!(on::<T>("orgbr"), (H, u32, i32, i32, i32, *mut T, i32, *mut T);
        h, 181, m as i32, k as i32, n as i32, qa.ptr(), m as i32, g.tq.ptr());
    assert_eq!(st, 0);
    close(&get_mat::<T>(&qa, 0, m, k, m), &q.cols(0, k), tol::<T>(m), "orgbr Q");
    let pa = dev_mats::<T>(std::slice::from_ref(&f), m);
    let st = rs!(on::<T>("orgbr"), (H, u32, i32, i32, i32, *mut T, i32, *mut T);
        h, 182, k as i32, n as i32, m as i32, pa.ptr(), m as i32, g.tp.ptr());
    assert_eq!(st, 0);
    close(&get_mat::<T>(&pa, 0, k, n, m), &p.h().rows(0, k), tol::<T>(n), "orgbr P^H");
    // ormbr: C := op(Q) C ... and op(P)
    let ops: &[u32] = if T::COMPLEX { &[111, 113] } else { &[111, 112] };
    for (storev, mat) in [(181u32, &q), (182u32, &p)] {
        for left in [true, false] {
            for &op in ops {
                let nq = mat.r;
                let (cm, cn) = if left { (nq, 3) } else { (3, nq) };
                let c0 = M::random::<T>(cm, cn, rng);
                let opm = if op == 111 { mat.clone() } else { mat.h() };
                let want = if left { opm.mul(&c0) } else { c0.mul(&opm) };
                let c = dev_mats::<T>(std::slice::from_ref(&c0), cm);
                // k: the order of the original matrix along the other dimension
                let kk = if storev == 181 { n } else { m };
                let lda = m;
                let tau = if storev == 181 { g.tq.ptr() } else { g.tp.ptr() };
                let fa = dev_mats::<T>(std::slice::from_ref(&f), m);
                let st = rs!(on::<T>("ormbr"), (H, u32, u32, u32, i32, i32, i32, *mut T, i32, *mut T, *mut T, i32);
                    h, storev, if left { 141 } else { 142 }, op, cm as i32, cn as i32, kk as i32, fa.ptr(), lda as i32, tau, c.ptr(), cm as i32);
                assert_eq!(st, 0);
                close(
                    &get_mat::<T>(&c, 0, cm, cn, cm),
                    &want,
                    tol::<T>(nq),
                    &format!("ormbr {storev} {left} {op} {m}x{n}"),
                );
            }
        }
    }
}

#[test]
fn orgbr_and_ormbr_use_gebrd_reflectors() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(23);
        for (m, n) in [(7, 5), (5, 7), (6, 6)] {
            orgbr_case::<T>(h, m, n, &mut rng);
        }
    }
    each_type!(all, h);
}

/// Q of sytrd's result f with tau (upper or lower).
fn q_of_sytrd(f: &M, tau: &[Z], upper: bool) -> M {
    let n = f.r;
    let mut q = M::eye(n);
    for i in 0..n.saturating_sub(1) {
        if upper {
            // H(i): unit at row i, v(0..i) in column i + 1
            let before: Vec<Z> = (0..i).map(|r| f[(r, i + 1)]).collect();
            reflector_times(&mut q, &reflector_v(n, i, &before, true), tau[i], false);
        } else {
            let v: Vec<Z> = (i + 2..n).map(|r| f[(r, i)]).collect();
            times_reflector(&mut q, &reflector_v(n, i + 1, &v, false), tau[i], false);
        }
    }
    q
}

fn sytrd_run<T: S>(
    h: H,
    routine: &str,
    form: Form,
    ms: &[M],
    upper: bool,
    lda: usize,
) -> (Dev<T>, Dev<T::R>, Dev<T::R>, Dev<T>) {
    let (n, batch) = (ms[0].r, ms.len());
    let a = dev_mats::<T>(ms, lda);
    let d = Dev::<T::R>::zeros(n.max(1), batch);
    let e = Dev::<T::R>::zeros(n.max(1), batch);
    let tau = Dev::<T>::zeros(n.max(1), batch);
    let name = form.name::<T, i32>(routine);
    let uplo = if upper { 121u32 } else { 122 };
    let (ni, li, bi) = (n as i32, lda as i32, batch as i32);
    type R<T> = *mut <T as S>::R;
    let st = match form {
        Form::Plain => {
            rs!(name, (H, u32, i32, *mut T, i32, R<T>, R<T>, *mut T); h, uplo, ni, a.ptr(), li, d.ptr(), e.ptr(), tau.ptr())
        }
        Form::Batched => rs!(name, (H, u32, i32, *const *mut T, i32, R<T>, i64, R<T>, i64, *mut T, i64, i32);
            h, uplo, ni, a.array(), li, d.ptr(), d.stride, e.ptr(), e.stride, tau.ptr(), tau.stride, bi),
        Form::Strided => rs!(name, (H, u32, i32, *mut T, i32, i64, R<T>, i64, R<T>, i64, *mut T, i64, i32);
            h, uplo, ni, a.ptr(), li, a.stride, d.ptr(), d.stride, e.ptr(), e.stride, tau.ptr(), tau.stride, bi),
    };
    assert_eq!(st, 0, "{name}");
    (a, d, e, tau)
}

fn sy<T: S>(real: &str) -> String {
    if T::COMPLEX { real.replacen("sy", "he", 1) } else { real.to_string() }
}

fn sytrd_case<T: S>(h: H, r: &str, form: Form, n: usize, upper: bool) {
    let r = sy::<T>(r);
    let ms = mats::<T>(form.batch(), n as u64 + 30, |rg| M::hermitian::<T>(n, rg));
    let (a, d, e, tau) = sytrd_run::<T>(h, &r, form, &ms, upper, n + 1);
    for (b, m0) in ms.iter().enumerate() {
        let f = get_mat::<T>(&a, b, n, n, n + 1);
        let q = q_of_sytrd(&f, &get_vec::<T>(&tau, b, n.saturating_sub(1)), upper);
        let t = tridiag(&get_reals::<T>(&d, b, n), &get_reals::<T>(&e, b, n.saturating_sub(1)));
        orthonormal::<T>(&q, "sytrd Q");
        close(&q.h().mul(m0).mul(&q), &t, tol::<T>(n), &format!("{r} n {n} upper {upper}"));
    }
}

fn orgtr_case<T: S>(h: H, n: usize, upper: bool, rng: &mut Rng) {
    let m0 = M::hermitian::<T>(n, rng);
    let (a, _d, _e, tau) = sytrd_run::<T>(h, &sy::<T>("sytrd"), Form::Plain, std::slice::from_ref(&m0), upper, n);
    let f = get_mat::<T>(&a, 0, n, n, n);
    let q = q_of_sytrd(&f, &get_vec::<T>(&tau, 0, n - 1), upper);
    let uplo = if upper { 121u32 } else { 122 };
    let qa = dev_mats::<T>(std::slice::from_ref(&f), n);
    let st =
        rs!(on::<T>("orgtr"), (H, u32, i32, *mut T, i32, *mut T); h, uplo, n as i32, qa.ptr(), n as i32, tau.ptr());
    assert_eq!(st, 0);
    close(&get_mat::<T>(&qa, 0, n, n, n), &q, tol::<T>(n), "orgtr");
    let ops: &[u32] = if T::COMPLEX { &[111, 113] } else { &[111, 112] };
    for left in [true, false] {
        for &op in ops {
            let (cm, cn) = if left { (n, 4) } else { (4, n) };
            let c0 = M::random::<T>(cm, cn, rng);
            let opq = if op == 111 { q.clone() } else { q.h() };
            let want = if left { opq.mul(&c0) } else { c0.mul(&opq) };
            let c = dev_mats::<T>(std::slice::from_ref(&c0), cm);
            let st = rs!(on::<T>("ormtr"), (H, u32, u32, u32, i32, i32, *mut T, i32, *mut T, *mut T, i32);
                h, if left { 141 } else { 142 }, uplo, op, cm as i32, cn as i32, a.ptr(), n as i32, tau.ptr(), c.ptr(), cm as i32);
            assert_eq!(st, 0);
            close(&get_mat::<T>(&c, 0, cm, cn, cm), &want, tol::<T>(n), "ormtr");
        }
    }
}

#[test]
fn sytrd_and_hetrd_reduce_to_tridiagonal_form_and_orgtr_ormtr_use_them() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 5, 17] {
                for upper in [true, false] {
                    for r in ["sytrd", "sytd2"] {
                        sytrd_case::<T>(h, r, form, n, upper);
                    }
                }
            }
        }
        let mut rng = Rng(24);
        for upper in [true, false] {
            orgtr_case::<T>(h, 6, upper, &mut rng);
        }
    }
    each_type!(all, h);
}

#[test]
fn gels_solves_least_squares_and_minimum_norm_problems() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let ops: &[u32] = if T::COMPLEX { &[111, 113] } else { &[111, 112] };
        for form in FORMS {
            // nrhs beyond max(m, n) as well (the reflectors' products then need a row of nrhs)
            for (m, n, nrhs) in [(7, 4, 2), (4, 7, 2), (5, 5, 2), (4, 2, 10), (2, 4, 9)] {
                for &op in ops {
                    let batch = form.batch();
                    let ldb = m.max(n) + 1;
                    let ms = mats::<T>(batch, (m * 5 + n) as u64, |rg| M::random::<T>(m, n, rg));
                    let rows = if op == 111 { m } else { n };
                    let bs = mats::<T>(batch, 99, |rg| {
                        let mut b = M::random::<T>(ldb - 1, nrhs, rg);
                        for i in rows..ldb - 1 {
                            for j in 0..nrhs {
                                b[(i, j)] = Z::default();
                            }
                        }
                        b
                    });
                    let a = dev_mats::<T>(&ms, m);
                    let b = dev_mats::<T>(&bs, ldb);
                    let info = dev_info::<i32>(batch);
                    let name = form.name::<T, i32>("gels");
                    let (mi, ni, ri, la, lb, bi) =
                        (m as i32, n as i32, nrhs as i32, m as i32, ldb as i32, batch as i32);
                    let st = match form {
                        Form::Plain => rs!(name, (H, u32, i32, i32, i32, *mut T, i32, *mut T, i32, *mut i32);
                            h, op, mi, ni, ri, a.ptr(), la, b.ptr(), lb, info.ptr()),
                        Form::Batched => {
                            rs!(name, (H, u32, i32, i32, i32, *const *mut T, i32, *const *mut T, i32, *mut i32, i32);
                            h, op, mi, ni, ri, a.array(), la, b.array(), lb, info.ptr(), bi)
                        }
                        Form::Strided => {
                            rs!(name, (H, u32, i32, i32, i32, *mut T, i32, i64, *mut T, i32, i64, *mut i32, i32);
                            h, op, mi, ni, ri, a.ptr(), la, a.stride, b.ptr(), lb, b.stride, info.ptr(), bi)
                        }
                    };
                    assert_eq!(st, 0);
                    for bb in 0..batch {
                        assert_eq!(get_ints(&info, bb, 1)[0], 0);
                        let opa = if op == 111 { ms[bb].clone() } else { ms[bb].h() };
                        let rhs = bs[bb].rows(0, opa.r);
                        let x = get_mat::<T>(&b, bb, opa.c, nrhs, ldb);
                        // the solution of the normal equations (overdetermined) or the minimum norm one
                        let want = if opa.r >= opa.c {
                            solve(&opa.h().mul(&opa), &opa.h().mul(&rhs))
                        } else {
                            opa.h().mul(&solve(&opa.mul(&opa.h()), &rhs))
                        };
                        close(&x, &want, tol::<T>(m.max(n)) * 20.0, &format!("{name} {m}x{n} op {op}"));
                    }
                }
            }
        }
        // out of place: B kept, X the solution; a rank-deficient A reports info and keeps X
        let (m, n) = (6, 4);
        let mut rng = Rng(25);
        let m0 = M::random::<T>(m, n, &mut rng);
        let b0 = M::random::<T>(m, 1, &mut rng);
        let a = dev_mats::<T>(std::slice::from_ref(&m0), m);
        let b = dev_mats::<T>(std::slice::from_ref(&b0), m);
        let x = Dev::<T>::zeros(m, 1);
        let info = dev_info::<i32>(1);
        let st = rs!(format!("rocsolver_{}gels_outofplace", T::P), (H, u32, i32, i32, i32, *mut T, i32, *mut T, i32, *mut T, i32, *mut i32);
            h, 111, m as i32, n as i32, 1, a.ptr(), m as i32, b.ptr(), m as i32, x.ptr(), m as i32, info.ptr());
        assert_eq!(st, 0);
        same::<T>(&get_mat::<T>(&b, 0, m, 1, m), &b0, "gels_outofplace keeps B");
        let want = solve(&m0.h().mul(&m0), &m0.h().mul(&b0));
        close(&get_mat::<T>(&x, 0, n, 1, m), &want, tol::<T>(m) * 20.0, "gels_outofplace");
        let mut sing = m0.clone();
        for i in 0..m {
            sing[(i, 2)] = Z::default();
        }
        let a = dev_mats::<T>(std::slice::from_ref(&sing), m);
        let b = dev_mats::<T>(std::slice::from_ref(&b0), m);
        let st = rs!(format!("rocsolver_{}gels", T::P), (H, u32, i32, i32, i32, *mut T, i32, *mut T, i32, *mut i32);
            h, 111, m as i32, n as i32, 1, a.ptr(), m as i32, b.ptr(), m as i32, info.ptr());
        assert_eq!(st, 0);
        assert_eq!(get_ints(&info, 0, 1)[0], 3);
        same::<T>(&get_mat::<T>(&b, 0, m, 1, m), &b0, "gels keeps B of a rank-deficient A");
    }
    each_type!(all, h);
}

fn sygst_case<T: S>(h: H, r: &str, form: Form, n: usize, itype: u32, upper: bool) {
    let r = sy::<T>(r);
    let batch = form.batch();
    let ms = mats::<T>(batch, n as u64, |rg| M::hermitian::<T>(n, rg));
    let bs = mats::<T>(batch, n as u64 + 1, |rg| M::hpd::<T>(n, rg));
    // B's Cholesky factor, on the CPU
    let facs: Vec<M> = bs
        .iter()
        .map(|b| {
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
            if upper { l.h() } else { l }
        })
        .collect();
    let a = dev_mats::<T>(&ms, n + 1);
    let b = dev_mats::<T>(&facs, n + 1);
    let name = form.name::<T, i32>(&r);
    let uplo = if upper { 121u32 } else { 122 };
    let (ni, l, bi) = (n as i32, n as i32 + 1, batch as i32);
    let st = match form {
        Form::Plain => {
            rs!(name, (H, u32, u32, i32, *mut T, i32, *mut T, i32); h, itype, uplo, ni, a.ptr(), l, b.ptr(), l)
        }
        Form::Batched => {
            rs!(name, (H, u32, u32, i32, *const *mut T, i32, *const *mut T, i32, i32);
            h, itype, uplo, ni, a.array(), l, b.array(), l, bi)
        }
        Form::Strided => rs!(name, (H, u32, u32, i32, *mut T, i32, i64, *mut T, i32, i64, i32);
            h, itype, uplo, ni, a.ptr(), l, a.stride, b.ptr(), l, b.stride, bi),
    };
    assert_eq!(st, 0);
    for bb in 0..batch {
        let f = &facs[bb];
        // with U = f (upper) or L = f (lower)
        let want = match (itype, upper) {
            (221, true) => inverse(&f.h()).mul(&ms[bb]).mul(&inverse(f)),
            (221, false) => inverse(f).mul(&ms[bb]).mul(&inverse(&f.h())),
            (_, true) => f.mul(&ms[bb]).mul(&f.h()),
            (_, false) => f.h().mul(&ms[bb]).mul(f),
        };
        let got = get_mat::<T>(&a, bb, n, n, n + 1).herm_from(upper);
        close(&got, &want, tol::<T>(n) * 20.0, &format!("{name} itype {itype} upper {upper}"));
    }
}

#[test]
fn sygst_and_hegst_reduce_the_generalized_problem() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 5, 12] {
                for itype in [221u32, 222, 223] {
                    for upper in [true, false] {
                        for r in ["sygst", "sygs2"] {
                            sygst_case::<T>(h, r, form, n, itype, upper);
                        }
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn labrd_reduces_a_panel_as_gebrd_does() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(26);
        for (m, n, nb) in [(8, 6, 2), (6, 8, 3), (5, 5, 5)] {
            let m0 = M::random::<T>(m, n, &mut rng);
            let full = gebrd_run::<T>(h, "gebd2", Form::Plain, std::slice::from_ref(&m0), m);
            let a = dev_mats::<T>(std::slice::from_ref(&m0), m);
            let d = Dev::<T::R>::zeros(nb, 1);
            let e = Dev::<T::R>::zeros(nb, 1);
            let tq = Dev::<T>::zeros(nb, 1);
            let tp = Dev::<T>::zeros(nb, 1);
            let x = Dev::<T>::zeros(m * nb, 1);
            let y = Dev::<T>::zeros(n * nb, 1);
            type R<T> = *mut <T as S>::R;
            let st = rs!(format!("rocsolver_{}labrd", T::P), (H, i32, i32, i32, *mut T, i32, R<T>, R<T>, *mut T, *mut T, *mut T, i32, *mut T, i32);
                h, m as i32, n as i32, nb as i32, a.ptr(), m as i32, d.ptr(), e.ptr(), tq.ptr(), tp.ptr(), x.ptr(), m as i32, y.ptr(), n as i32);
            assert_eq!(st, 0);
            let k = m.min(n);
            let dfull = get_reals::<T>(&full.d, 0, k);
            let efull = get_reals::<T>(&full.e, 0, k - 1);
            close_v(&get_reals::<T>(&d, 0, nb), &dfull[..nb], tol::<T>(m), "labrd d");
            let ne = nb.min(k - 1);
            close_v(&get_reals::<T>(&e, 0, nb)[..ne], &efull[..ne], tol::<T>(m), "labrd e");
            let tqs: Vec<Z> = get_vec::<T>(&tq, 0, nb);
            let tqf: Vec<Z> = get_vec::<T>(&full.tq, 0, nb);
            close(&M { r: nb, c: 1, a: tqs }, &M { r: nb, c: 1, a: tqf }, tol::<T>(m), "labrd tauq");
            if nb < k {
                // the trailing block, updated with X and Y, is reduced to the rest of the bidiagonal
                let f = get_mat::<T>(&a, 0, m, n, m);
                let xm = get_mat::<T>(&x, 0, m, nb, m);
                let ym = get_mat::<T>(&y, 0, n, nb, n);
                let v = f.cols(0, nb).rows(nb, m);
                let u = f.rows(0, nb).cols(nb, n);
                let t = f.rows(nb, m).cols(nb, n).sub(&v.mul(&ym.rows(nb, n).h())).sub(&xm.rows(nb, m).mul(&u));
                let rest = gebrd_run::<T>(h, "gebd2", Form::Plain, std::slice::from_ref(&t), m - nb);
                close_v(&get_reals::<T>(&rest.d, 0, k - nb), &dfull[nb..], tol::<T>(m) * 10.0, "labrd trailing d");
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn latrd_reduces_a_panel_as_sytrd_does() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(27);
        for upper in [true, false] {
            for (n, nb) in [(7, 2), (6, 6), (5, 1)] {
                let m0 = M::hermitian::<T>(n, &mut rng);
                let (_fa, fd, fe, ft) =
                    sytrd_run::<T>(h, &sy::<T>("sytd2"), Form::Plain, std::slice::from_ref(&m0), upper, n);
                let a = dev_mats::<T>(std::slice::from_ref(&m0), n);
                let e = Dev::<T::R>::zeros(n, 1);
                let tau = Dev::<T>::zeros(n, 1);
                let w = Dev::<T>::zeros(n * nb, 1);
                let st = rs!(format!("rocsolver_{}latrd", T::P), (H, u32, i32, i32, *mut T, i32, *mut T::R, *mut T, *mut T, i32);
                    h, if upper { 121 } else { 122 }, n as i32, nb as i32, a.ptr(), n as i32, e.ptr(), tau.ptr(), w.ptr(), n as i32);
                assert_eq!(st, 0);
                let ef = get_reals::<T>(&fe, 0, n - 1);
                let tf = get_vec::<T>(&ft, 0, n - 1);
                let eg = get_reals::<T>(&e, 0, n - 1);
                let tg = get_vec::<T>(&tau, 0, n - 1);
                let idx: Vec<usize> =
                    if upper { (n - 1 - nb.min(n - 1)..n - 1).collect() } else { (0..nb.min(n - 1)).collect() };
                for &i in &idx {
                    assert!(
                        (eg[i] - ef[i]).abs() <= tol::<T>(n) * (1.0 + ef[i].abs()),
                        "latrd e[{i}] {} vs {}",
                        eg[i],
                        ef[i]
                    );
                    assert!((tg[i] - tf[i]).abs() <= tol::<T>(n) * 2.0, "latrd tau[{i}]");
                }
                if nb < n {
                    // the unreduced block, updated with W, has sytrd's remaining diagonal
                    let f = get_mat::<T>(&a, 0, n, n, n);
                    let wm = get_mat::<T>(&w, 0, n, nb, n);
                    let rest = n - nb;
                    let (blk, v, ww) = if upper {
                        (f.rows(0, rest).cols(0, rest).herm_from(true), f.rows(0, rest).cols(rest, n), wm.rows(0, rest))
                    } else {
                        (f.rows(nb, n).cols(nb, n).herm_from(false), f.rows(nb, n).cols(0, nb), wm.rows(nb, n))
                    };
                    let t = blk.sub(&v.mul(&ww.h())).sub(&ww.mul(&v.h()));
                    let dfull = get_reals::<T>(&fd, 0, n);
                    let want: Vec<f64> = if upper { dfull[..rest].to_vec() } else { dfull[nb..].to_vec() };
                    let mut got = eigvals(&t);
                    let mut w2 =
                        eigvals(&tridiag(&want, &if upper { ef[..rest - 1].to_vec() } else { ef[nb..].to_vec() }));
                    got.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    w2.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    close_v(&got, &w2, tol::<T>(n) * 10.0, "latrd trailing block");
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn larfg_generates_reflectors_and_larf_applies_them() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(28);
        for (n, incx) in [(5usize, 1usize), (4, 2), (1, 1)] {
            for zero_x in [false, true] {
                let alpha0 = rng.z::<T>();
                let x0: Vec<Z> =
                    (0..(n - 1) * incx).map(|_| if zero_x { Z::default() } else { rng.z::<T>() }).collect();
                let alpha = dev_vecs::<T>(&[vec![alpha0]], 1);
                let x = dev_vecs::<T>(std::slice::from_ref(&x0), x0.len().max(1));
                let tau = Dev::<T>::zeros(1, 1);
                let st = rs!(format!("rocsolver_{}larfg", T::P), (H, i32, *mut T, *mut T, i32, *mut T);
                    h, n as i32, alpha.ptr(), x.ptr(), incx as i32, tau.ptr());
                assert_eq!(st, 0);
                let beta = get_vec::<T>(&alpha, 0, 1)[0];
                let t = get_vec::<T>(&tau, 0, 1)[0];
                let xv = get_vec::<T>(&x, 0, x0.len().max(1));
                let tl = tol::<T>(n);
                if zero_x && alpha0.im == 0.0 {
                    assert_eq!(t, Z::default(), "larfg tau of a zero x and real alpha");
                }
                assert!(beta.im.abs() <= tl, "beta real");
                // H^H (alpha; x) = (beta; 0)
                let mut v = M::zeros(n, 1);
                v[(0, 0)] = Z::r(1.0);
                let mut ax = M::zeros(n, 1);
                ax[(0, 0)] = alpha0;
                for i in 1..n {
                    v[(i, 0)] = xv[(i - 1) * incx];
                    ax[(i, 0)] = x0[(i - 1) * incx];
                }
                let hm = {
                    let mut m = M::eye(n);
                    for i in 0..n {
                        for j in 0..n {
                            m[(i, j)] = m[(i, j)] - t * v[(i, 0)] * v[(j, 0)].conj();
                        }
                    }
                    m
                };
                let mut want = M::zeros(n, 1);
                want[(0, 0)] = beta;
                close(&hm.h().mul(&ax), &want, tl * 4.0, "larfg");
                // larf: C := H C (left) and C H (right), also with a negative increment
                for left in [true, false] {
                    for neg in [false, true] {
                        let (cm, cn) = if left { (n, 3) } else { (3, n) };
                        let c0 = M::random::<T>(cm, cn, &mut rng);
                        let c = dev_mats::<T>(std::slice::from_ref(&c0), cm);
                        let inc: i32 = if neg { -1 } else { 1 };
                        let vv: Vec<Z> = if neg {
                            (0..n).rev().map(|i| v[(i, 0)]).collect()
                        } else {
                            (0..n).map(|i| v[(i, 0)]).collect()
                        };
                        let vd = dev_vecs::<T>(&[vv], n);
                        let st = rs!(format!("rocsolver_{}larf", T::P), (H, u32, i32, i32, *mut T, i32, *const T, *mut T, i32);
                            h, if left { 141 } else { 142 }, cm as i32, cn as i32, vd.ptr(), inc, tau.ptr(), c.ptr(), cm as i32);
                        assert_eq!(st, 0);
                        let want = if left { hm.mul(&c0) } else { c0.mul(&hm) };
                        close(
                            &get_mat::<T>(&c, 0, cm, cn, cm),
                            &want,
                            tl * 4.0,
                            &format!("larf left {left} neg {neg}"),
                        );
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

/// Reflector i of V for larft / larfb (forward or backward, column- or row-wise), with its implicit unit and zeros.
fn vref(v: &M, fwd: bool, colwise: bool, n: usize, k: usize, i: usize) -> Vec<Z> {
    let unit = if fwd { i } else { n - k + i };
    (0..n)
        .map(|l| {
            if l == unit {
                Z::r(1.0)
            } else if (fwd && l < unit) || (!fwd && l > unit) {
                Z::default()
            } else if colwise {
                v[(l, i)]
            } else {
                v[(i, l)].conj()
            }
        })
        .collect()
}

/// The block reflector H of larft's definition.
fn block_reflector(v: &M, tau: &[Z], fwd: bool, colwise: bool, n: usize) -> M {
    let k = tau.len();
    let mut hm = M::eye(n);
    for s in 0..k {
        let vi = vref(v, fwd, colwise, n, k, s);
        let mut hi = M::eye(n);
        for a in 0..n {
            for b in 0..n {
                hi[(a, b)] = hi[(a, b)] - tau[s] * vi[a] * vi[b].conj();
            }
        }
        hm = if fwd { hm.mul(&hi) } else { hi.mul(&hm) };
    }
    hm
}

#[test]
fn larft_and_larfb_form_and_apply_block_reflectors() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(29);
        let (n, k) = (6usize, 3usize);
        for fwd in [true, false] {
            for colwise in [true, false] {
                let v0 = if colwise { M::random::<T>(n, k, &mut rng) } else { M::random::<T>(k, n, &mut rng) };
                let tau0: Vec<Z> = (0..k)
                    .map(|_| {
                        let z = rng.z::<T>();
                        z * Z::r(0.5)
                    })
                    .collect();
                // valid reflectors: tau = 2 / (v^H v) for real; any tau for the T equation (it is algebraic)
                let ldv = v0.r;
                let v = dev_mats::<T>(std::slice::from_ref(&v0), ldv);
                let tau = dev_vecs::<T>(std::slice::from_ref(&tau0), k);
                let t = Dev::<T>::zeros(k * k, 1);
                let (direct, storev) = (if fwd { 171u32 } else { 172 }, if colwise { 181u32 } else { 182 });
                let st = rs!(format!("rocsolver_{}larft", T::P), (H, u32, u32, i32, i32, *mut T, i32, *mut T, *mut T, i32);
                    h, direct, storev, n as i32, k as i32, v.ptr(), ldv as i32, tau.ptr(), t.ptr(), k as i32);
                assert_eq!(st, 0);
                let tm = get_mat::<T>(&t, 0, k, k, k).tri(fwd, false);
                let vm = {
                    let mut m = M::zeros(n, k);
                    for i in 0..k {
                        for (l, x) in vref(&v0, fwd, colwise, n, k, i).into_iter().enumerate() {
                            m[(l, i)] = x;
                        }
                    }
                    m
                };
                let hm = block_reflector(&v0, &tau0, fwd, colwise, n);
                close(
                    &M::eye(n).sub(&vm.mul(&tm).mul(&vm.h())),
                    &hm,
                    tol::<T>(n) * 4.0,
                    &format!("larft fwd {fwd} colwise {colwise}"),
                );
                // larfb with that T
                for left in [true, false] {
                    for op in [111u32, 113] {
                        let (cm, cn) = if left { (n, 4) } else { (4, n) };
                        let c0 = M::random::<T>(cm, cn, &mut rng);
                        let c = dev_mats::<T>(std::slice::from_ref(&c0), cm);
                        let op_ = if !T::COMPLEX && op == 113 { 112 } else { op };
                        let st = rs!(format!("rocsolver_{}larfb", T::P), (H, u32, u32, u32, u32, i32, i32, i32, *mut T, i32, *mut T, i32, *mut T, i32);
                            h, if left { 141 } else { 142 }, op_, direct, storev, cm as i32, cn as i32, k as i32, v.ptr(), ldv as i32, t.ptr(), k as i32, c.ptr(), cm as i32);
                        assert_eq!(st, 0);
                        let oph = if op == 111 { hm.clone() } else { hm.h() };
                        let want = if left { oph.mul(&c0) } else { c0.mul(&oph) };
                        close(
                            &get_mat::<T>(&c, 0, cm, cn, cm),
                            &want,
                            tol::<T>(n) * 4.0,
                            &format!("larfb {fwd} {colwise} {left} {op}"),
                        );
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn lacgv_conjugates_and_its_64_bit_form_too() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        let mut rng = Rng(30);
        for inc in [1i64, 2, -2] {
            let n = 4usize;
            let len = (n - 1) * inc.unsigned_abs() as usize + 1;
            let x0: Vec<Z> = (0..len).map(|_| rng.z::<T>()).collect();
            for wide in [false, true] {
                let x = dev_vecs::<T>(std::slice::from_ref(&x0), len);
                let st = if wide {
                    rs!(format!("rocsolver_{}lacgv_64", T::P), (H, i64, *mut T, i64); h, n as i64, x.ptr(), inc)
                } else {
                    rs!(format!("rocsolver_{}lacgv", T::P), (H, i32, *mut T, i32); h, n as i32, x.ptr(), inc as i32)
                };
                assert_eq!(st, 0);
                let got = get_vec::<T>(&x, 0, len);
                for (i, (g, w)) in got.iter().zip(&x0).enumerate() {
                    let touched = i % inc.unsigned_abs() as usize == 0;
                    let want = if touched { w.conj() } else { *w };
                    assert_eq!(*g, T::from(want).to(), "lacgv element {i}");
                }
            }
        }
    }
    each_complex!(one, h);
}

/// LAPACK's lasr on the CPU.
fn lasr_ref(left: bool, pivot: u32, fwd: bool, a: &mut M, c: &[f64], s: &[f64]) {
    let (m, n) = (a.r, a.c);
    let z = if left { m } else { n };
    let lines = if left { n } else { m };
    for t in 0..lines {
        let idx = |p: usize| if left { p + t * m } else { t + p * m };
        for q in 0..z - 1 {
            let j = if fwd { q } else { z - 2 - q };
            let (ct, st) = (Z::r(c[j]), Z::r(s[j]));
            match pivot {
                281 => {
                    let tmp = a.a[idx(j + 1)];
                    a.a[idx(j + 1)] = ct * tmp - st * a.a[idx(j)];
                    a.a[idx(j)] = st * tmp + ct * a.a[idx(j)];
                }
                282 => {
                    let tmp = a.a[idx(j + 1)];
                    a.a[idx(j + 1)] = ct * tmp - st * a.a[idx(0)];
                    a.a[idx(0)] = st * tmp + ct * a.a[idx(0)];
                }
                _ => {
                    let tmp = a.a[idx(j)];
                    a.a[idx(j)] = st * a.a[idx(z - 1)] + ct * tmp;
                    a.a[idx(z - 1)] = ct * a.a[idx(z - 1)] - st * tmp;
                }
            }
        }
    }
}

#[test]
fn lasr_applies_plane_rotations() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let mut rng = Rng(31);
        let (m, n) = (5usize, 4usize);
        for left in [true, false] {
            for pivot in [281u32, 282, 283] {
                for fwd in [true, false] {
                    let a0 = M::random::<T>(m, n, &mut rng);
                    let z = if left { m } else { n };
                    let ang: Vec<f64> = (0..z - 1).map(|_| rng.f() * 3.0).collect();
                    let (c, s): (Vec<f64>, Vec<f64>) = ang.iter().map(|x| (x.cos(), x.sin())).unzip();
                    let a = dev_mats::<T>(std::slice::from_ref(&a0), m);
                    let dc = dev_reals::<T>(std::slice::from_ref(&c), z - 1);
                    let ds = dev_reals::<T>(std::slice::from_ref(&s), z - 1);
                    let st = rs!(format!("rocsolver_{}lasr", T::P), (H, u32, u32, u32, i32, i32, *mut T::R, *mut T::R, *mut T, i32);
                        h, if left { 141 } else { 142 }, pivot, if fwd { 171 } else { 172 }, m as i32, n as i32, dc.ptr(), ds.ptr(), a.ptr(), m as i32);
                    assert_eq!(st, 0);
                    let mut want = a0.clone();
                    // the rotations as the device sees them (rounded to T's precision)
                    let cr: Vec<f64> = c.iter().map(|&x| <T::R as S>::from(Z::r(x)).into()).collect();
                    let sr: Vec<f64> = s.iter().map(|&x| <T::R as S>::from(Z::r(x)).into()).collect();
                    lasr_ref(left, pivot, fwd, &mut want, &cr, &sr);
                    close(&get_mat::<T>(&a, 0, m, n, m), &want, tol::<T>(m), &format!("lasr {left} {pivot} {fwd}"));
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn larfg_64_and_larf_64_match_the_32_bit_forms() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        let mut rng = Rng(32);
        let n = 5usize;
        let x0: Vec<Z> = (0..n).map(|_| rng.z::<T>()).collect();
        let c0 = M::random::<T>(n, 3, &mut rng);
        let mut results = vec![];
        for wide in [false, true] {
            let alpha = dev_vecs::<T>(&[vec![x0[0]]], 1);
            let x = dev_vecs::<T>(&[x0[1..].to_vec()], n - 1);
            let tau = Dev::<T>::zeros(1, 1);
            let st = if wide {
                rs!(format!("rocsolver_{}larfg_64", T::P), (H, i64, *mut T, *mut T, i64, *mut T); h, n as i64, alpha.ptr(), x.ptr(), 1, tau.ptr())
            } else {
                rs!(format!("rocsolver_{}larfg", T::P), (H, i32, *mut T, *mut T, i32, *mut T); h, n as i32, alpha.ptr(), x.ptr(), 1, tau.ptr())
            };
            assert_eq!(st, 0);
            let mut v = vec![z(1.0, 0.0)];
            v.extend(get_vec::<T>(&x, 0, n - 1));
            let vd = dev_vecs::<T>(&[v], n);
            let c = dev_mats::<T>(std::slice::from_ref(&c0), n);
            let st = if wide {
                rs!(format!("rocsolver_{}larf_64", T::P), (H, u32, i64, i64, *mut T, i64, *const T, *mut T, i64);
                    h, 141, n as i64, 3, vd.ptr(), 1, tau.ptr(), c.ptr(), n as i64)
            } else {
                rs!(format!("rocsolver_{}larf", T::P), (H, u32, i32, i32, *mut T, i32, *const T, *mut T, i32);
                    h, 141, n as i32, 3, vd.ptr(), 1, tau.ptr(), c.ptr(), n as i32)
            };
            assert_eq!(st, 0);
            results.push((get_vec::<T>(&alpha, 0, 1), get_vec::<T>(&tau, 0, 1), get_mat::<T>(&c, 0, n, 3, n)));
        }
        assert_eq!(results[0].0, results[1].0, "larfg_64 beta");
        assert_eq!(results[0].1, results[1].1, "larfg_64 tau");
        same::<T>(&results[1].2, &results[0].2, "larf_64");
    }
    each_type!(one, h);
}

// ---------------------------------------------------------------------------------------------------------------
// rocSOLVER's blocked algorithms: both sides of their switch points (rocSOLVER's include/ideal_sizes.hpp)

#[test]
fn lq_ql_and_rq_factorizations_take_blocks_past_128() {
    let (_g, h) = setup!();
    // GEQxF_GEQx2_SWITCHSIZE 128, blocks of GEQxF_BLOCKSIZE 64
    fn all<T: S>(h: H) {
        for kind in 1..4 {
            for (form, m, n) in
                [(Form::Plain, 128, 140), (Form::Strided, 129, 140), (Form::Batched, 140, 129), (Form::Plain, 200, 230)]
            {
                factor_case::<T, i32>(h, kind, KINDS[kind].0, form, m, n);
            }
            factor_case::<T, i32>(h, kind, KINDS[kind].0, Form::Plain, 230, 200);
        }
    }
    each_type!(all, h);
}

/// org*r (kind 0), org*l (1, LQ) or org*l (2, QL) of an m x n factorization with k reflectors, against Q on the
/// CPU.
fn org_case<T: S>(h: H, kind: usize, m: usize, n: usize, k: usize, rng: &mut Rng) {
    let r = ["orgqr", "orglq", "orgql"][kind];
    let (f, tau, _a, dt) = factored::<T>(h, kind, &M::random::<T>(m, n, rng), m);
    let a2 = dev_mats::<T>(std::slice::from_ref(&f), m);
    let taus = match kind {
        2 => Dev::new(&dt.get(0)[n - k..n], k, 1),
        _ => Dev::new(&dt.get(0)[..k], k, 1),
    };
    let st = rs!(on::<T>(r), (H, i32, i32, i32, *mut T, i32, *mut T);
        h, m as i32, n as i32, k as i32, a2.ptr(), m as i32, taus.ptr());
    assert_eq!(st, 0);
    let want = match kind {
        0 => q_of_qr(&f, &tau[..k]).cols(0, n),
        1 => q_of_lq(&f, &tau[..k]).rows(0, m),
        _ => q_of_ql(&f, &tau[n - k..]).cols(m - n, m),
    };
    close(&get_mat::<T>(&a2, 0, m, n, m), &want, tol::<T>(m.max(n)), &format!("{} {m}x{n} k {k}", on::<T>(r)));
}

#[test]
fn org_and_ung_take_blocks_past_128_reflectors() {
    let (_g, h) = setup!();
    // xxGQx_xxGx2_SWITCHSIZE 128, blocks of 64
    fn all<T: S>(h: H) {
        let mut rng = Rng(31);
        for (m, n, k) in [(150, 140, 128), (150, 140, 129), (220, 200, 200), (220, 200, 150)] {
            org_case::<T>(h, 0, m, n, k, &mut rng);
            org_case::<T>(h, 2, m, n, k, &mut rng);
            org_case::<T>(h, 1, n, m, k, &mut rng);
        }
    }
    each_type!(all, h);
}

/// orm*r (kind 0), orm*q (1, LQ) or orm*l (2, QL) of C (m x n) with k reflectors, against Q on the CPU.
fn orm_case<T: S>(h: H, kind: usize, left: bool, op: u32, m: usize, n: usize, k: usize, rng: &mut Rng) {
    let r = ["ormqr", "ormlq", "ormql"][kind];
    let nq = if left { m } else { n };
    let src = if kind == 1 { M::random::<T>(k, nq, rng) } else { M::random::<T>(nq, k, rng) };
    let lda = src.r;
    let (f, tau, a, dt) = factored::<T>(h, kind, &src, lda);
    let q = q_of(kind, &f, &tau);
    let c0 = M::random::<T>(m, n, rng);
    let opq = if op == 111 { q.clone() } else { q.h() };
    let want = if left { opq.mul(&c0) } else { c0.mul(&opq) };
    let c = dev_mats::<T>(std::slice::from_ref(&c0), m + 1);
    let side = if left { 141u32 } else { 142 };
    let st = rs!(on::<T>(r), (H, u32, u32, i32, i32, i32, *mut T, i32, *mut T, *mut T, i32);
        h, side, op, m as i32, n as i32, k as i32, a.ptr(), lda as i32, dt.ptr(), c.ptr(), m as i32 + 1);
    assert_eq!(st, 0);
    let what = format!("{} left {left} op {op} {m}x{n} k {k}", on::<T>(r));
    close(&get_mat::<T>(&c, 0, m, n, m + 1), &want, tol::<T>(nq), &what);
}

#[test]
fn orm_and_unm_take_blocks_past_64_reflectors() {
    let (_g, h) = setup!();
    // xxMQx_BLOCKSIZE 64: orm2r etc. up to 64 reflectors
    fn all<T: S>(h: H) {
        let mut rng = Rng(32);
        let ops: &[u32] = if T::COMPLEX { &[111, 113] } else { &[111, 112] };
        for kind in 0..3 {
            for left in [true, false] {
                for &op in ops {
                    for k in [64, 65, 140] {
                        orm_case::<T>(h, kind, left, op, 150, 145, k, &mut rng);
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn gebrd_takes_labrd_blocks_past_64_and_orgbr_ormbr_use_them() {
    let (_g, h) = setup!();
    // GEBRD_GEBD2_SWITCHSIZE 64, blocks of GEBRD_BLOCKSIZE 32
    fn all<T: S>(h: H) {
        for (form, m, n) in [
            (Form::Plain, 64, 100),
            (Form::Plain, 65, 65),
            (Form::Strided, 100, 70),
            (Form::Batched, 70, 100),
            (Form::Plain, 160, 130),
        ] {
            gebrd_case::<T>(h, "gebrd", form, m, n);
        }
        let mut rng = Rng(33);
        for (m, n) in [(160, 140), (140, 160)] {
            orgbr_case::<T>(h, m, n, &mut rng);
        }
    }
    each_type!(all, h);
}

#[test]
fn sytrd_takes_latrd_blocks_past_256_and_orgtr_ormtr_use_them() {
    let (_g, h) = setup!();
    // xxTRD_xxTD2_SWITCHSIZE 256, blocks of xxTRD_BLOCKSIZE 64
    fn all<T: S>(h: H) {
        let r = "sytrd";
        for upper in [true, false] {
            sytrd_case::<T>(h, r, Form::Plain, 256, upper);
            sytrd_case::<T>(h, r, Form::Plain, 257, upper);
            sytrd_case::<T>(h, r, Form::Strided, 300, upper);
        }
        sytrd_case::<T>(h, r, Form::Batched, 270, false);
        let mut rng = Rng(34);
        for upper in [true, false] {
            orgtr_case::<T>(h, 257, upper, &mut rng);
        }
    }
    each_type!(all, h);
}

#[test]
fn sygst_takes_blocks_past_64() {
    let (_g, h) = setup!();
    // xxGST_BLOCKSIZE 64
    fn all<T: S>(h: H) {
        for (form, n) in [(Form::Plain, 64), (Form::Plain, 65), (Form::Strided, 150), (Form::Batched, 130)] {
            for itype in [221u32, 222, 223] {
                for upper in [true, false] {
                    sygst_case::<T>(h, "sygst", form, n, itype, upper);
                }
            }
        }
    }
    each_type!(all, h);
}

/// Seconds of `f`'s second call (the first loads the libraries), its work synchronized, and its result.
fn timed<R>(mut f: impl FnMut() -> R) -> (f64, R) {
    f();
    sync();
    let t = std::time::Instant::now();
    let r = f();
    sync();
    (t.elapsed().as_secs_f64(), r)
}

#[test]
fn large_reductions_run_on_the_whole_gpu() {
    let (_g, h) = setup!();
    let n = 2048;
    let ni = n as i32;
    let mut rng = Rng(35);
    let a0 = M::random::<f64>(n, n, &mut rng);
    let s0 = a0.add(&a0.t());
    let fro2 = |m: &M| m.a.iter().map(|x| x.re * x.re).sum::<f64>();
    let report = |name: &str, secs: f64| {
        eprintln!("{name} 2048 (double): {secs:.3} s");
        if std::env::var_os("ZLOCM_TEST_MEMCHECK").is_none() {
            assert!(secs < 2.0, "{name} 2048 took {secs} s");
        }
    };
    // gebrd: the bidiagonal's Frobenius norm is A's
    let (secs, (d, e)) = timed(|| {
        let g = gebrd_run::<f64>(h, "gebrd", Form::Plain, std::slice::from_ref(&a0), n);
        (get_reals::<f64>(&g.d, 0, n), get_reals::<f64>(&g.e, 0, n - 1))
    });
    report("gebrd", secs);
    let b2: f64 = d.iter().chain(e.iter()).map(|x| x * x).sum();
    assert!((b2 - fro2(&a0)).abs() < 1e-9 * fro2(&a0), "gebrd norm {b2} vs {}", fro2(&a0));
    // sytrd: the tridiagonal's trace and Frobenius norm are A's
    for upper in [true, false] {
        let (secs, (d, e)) = timed(|| {
            let (_a, d, e, _t) = sytrd_run::<f64>(h, "sytrd", Form::Plain, std::slice::from_ref(&s0), upper, n);
            (get_reals::<f64>(&d, 0, n), get_reals::<f64>(&e, 0, n - 1))
        });
        report(&format!("sytrd upper {upper}"), secs);
        let tr: f64 = (0..n).map(|i| s0[(i, i)].re).sum();
        assert!((d.iter().sum::<f64>() - tr).abs() < 1e-9 * fro2(&s0).sqrt() * n as f64, "sytrd trace");
        let t2: f64 = d.iter().map(|x| x * x).sum::<f64>() + 2.0 * e.iter().map(|x| x * x).sum::<f64>();
        assert!((t2 - fro2(&s0)).abs() < 1e-9 * fro2(&s0), "sytrd norm");
    }
    // gelqf, orgqr and ormqr after geqrf: Q's columns orthonormal
    let (secs, _) = timed(|| factored::<f64>(h, 1, &a0, n));
    report("gelqf", secs);
    let (_f, _tau, fa, dt) = factored::<f64>(h, 0, &a0, n);
    let (secs, q) = timed(|| {
        let qa = dev_mats::<f64>(std::slice::from_ref(&get_mat::<f64>(&fa, 0, n, n, n)), n);
        let st =
            rs!("rocsolver_dorgqr", (H, i32, i32, i32, *mut f64, i32, *mut f64); h, ni, ni, ni, qa.ptr(), ni, dt.ptr());
        assert_eq!(st, 0);
        get_mat::<f64>(&qa, 0, n, n, n)
    });
    report("orgqr", secs);
    for (c0, c1) in [(0, 3), (n - 3, n)] {
        let qc = q.cols(c0, c1);
        close(&qc.t().mul(&qc), &M::eye(3), 1e-12, "orgqr Q^T Q");
    }
    let (secs, _) = timed(|| {
        let c = dev_mats::<f64>(std::slice::from_ref(&a0), n);
        let st = rs!("rocsolver_dormqr", (H, u32, u32, i32, i32, i32, *mut f64, i32, *mut f64, *mut f64, i32);
            h, 141, 112, ni, ni, ni, fa.ptr(), ni, dt.ptr(), c.ptr(), ni);
        assert_eq!(st, 0);
    });
    report("ormqr", secs);
    // sygst with an upper triangular factor
    let mut u = M::zeros(n, n);
    for j in 0..n {
        for i in 0..=j {
            u[(i, j)] = if i == j { Z::r(2.0) } else { Z::r(a0[(i, j)].re / n as f64) };
        }
    }
    for itype in [221u32, 222] {
        let (secs, _) = timed(|| {
            let a = dev_mats::<f64>(std::slice::from_ref(&s0), n);
            let b = dev_mats::<f64>(std::slice::from_ref(&u), n);
            let st = rs!("rocsolver_dsygst", (H, u32, u32, i32, *mut f64, i32, *mut f64, i32);
                h, itype, 121, ni, a.ptr(), ni, b.ptr(), ni);
            assert_eq!(st, 0);
        });
        report(&format!("sygst itype {itype}"), secs);
    }
}
