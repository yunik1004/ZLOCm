//! zlocm's rocSOLVER: the factorizations and solves (LU, Cholesky, triangular and symmetric indefinite ones, block
//! tridiagonal ones) in every precision and form, against CPU references. The tests fail without a CUDA
//! device.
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

unsafe extern "C" {
    fn rocsolver_sgetrs_npvt_64(
        handle: H,
        trans: u32,
        n: i64,
        nrhs: i64,
        a: *mut f32,
        lda: i64,
        b: *mut f32,
        ldb: i64,
    ) -> u32;
    fn rocsolver_ssytrs2_strided_batched_64(
        handle: H,
        uplo: u32,
        n: i64,
        nrhs: i64,
        a: *mut f32,
        lda: i64,
        stride_a: i64,
        piv: *mut i64,
        stride_piv: i64,
        b: *mut f32,
        ldb: i64,
        stride_b: i64,
        batch: i64,
    ) -> u32;
}

#[test]
fn new_64_bit_solves_use_the_lu_and_symmetric_factors() {
    let (_guard, h) = setup!();
    let factors = Dev::new(&[3f32, 2., 5., 7.], 4, 1);
    let rhs = Dev::new(&[13f32, 40.], 2, 1);
    // SAFETY: these buffers contain the LU factorization and one right-hand side.
    let status = unsafe { rocsolver_sgetrs_npvt_64(h, 111, 2, 1, factors.ptr(), 2, rhs.ptr(), 2) };
    assert_eq!(status, 0);
    assert_eq!(rhs.get(0), [1., 2.]);

    // Two lower factors with a two-by-two pivot block and an interchange with the third row.
    let factors = [0f32, 4., 0., 0., 0., 0., 0., 0., 1.];
    let matrices = Dev::new(&[factors, factors].concat(), 9, 2);
    let piv = Dev::new(&[-3i64, -3, 3, -3, -3, 3], 3, 2);
    let rhs = Dev::new(&[20f32, 3., 8., 4., 7., 24.], 3, 2);
    // SAFETY: there are two complete factorizations, pivot arrays and right-hand sides at the given strides.
    let status = unsafe {
        rocsolver_ssytrs2_strided_batched_64(
            h,
            122,
            3,
            1,
            matrices.ptr(),
            3,
            matrices.stride,
            piv.ptr(),
            piv.stride,
            rhs.ptr(),
            3,
            rhs.stride,
            2,
        )
    };
    assert_eq!(status, 0);
    assert_eq!(rhs.get(0), [2., 3., 5.]);
    assert_eq!(rhs.get(1), [6., 7., 1.]);
}

/// The `batch` matrices f makes, from a seeded generator.
fn mats<T: S>(batch: usize, r: usize, c: usize, seed: u64, f: impl Fn(&mut Rng) -> M) -> Vec<M> {
    let mut rng = Rng(seed * 7919 + r as u64 * 31 + c as u64 + T::P.len() as u64);
    (0..batch).map(|_| f(&mut rng)).collect()
}

// ---------------------------------------------------------------------------------------------------------------
// LU

fn lu_case<T: S, N: I>(h: H, routine: &str, form: Form, m: usize, n: usize, pivot: bool, singular: bool) {
    let batch = form.batch();
    let lda = m + 2;
    let mut ms = mats::<T>(batch, m, n, 1, |r| M::random::<T>(m, n, r));
    if singular && n > 1 {
        for mm in &mut ms {
            for i in 0..m {
                mm[(i, 1)] = Z::default();
            }
        }
    }
    let k = m.min(n);
    let a = dev_mats::<T>(&ms, lda);
    let ipiv = dev_ints::<N>(k, batch, -9);
    let info = dev_info::<N>(batch);
    let name = form.name::<T, N>(routine);
    let (mi, ni, li, bi) = (N::i(m as i64), N::i(n as i64), N::i(lda as i64), N::i(batch as i64));
    let st = match (form, pivot) {
        (Form::Plain, true) => {
            rs!(name, (H, N, N, *mut T, N, *mut N, *mut N); h, mi, ni, a.ptr(), li, ipiv.ptr(), info.ptr())
        }
        (Form::Batched, true) => rs!(name, (H, N, N, *const *mut T, N, *mut N, i64, *mut N, N);
            h, mi, ni, a.array(), li, ipiv.ptr(), ipiv.stride, info.ptr(), bi),
        (Form::Strided, true) => rs!(name, (H, N, N, *mut T, N, i64, *mut N, i64, *mut N, N);
            h, mi, ni, a.ptr(), li, a.stride, ipiv.ptr(), ipiv.stride, info.ptr(), bi),
        (Form::Plain, false) => rs!(name, (H, N, N, *mut T, N, *mut N); h, mi, ni, a.ptr(), li, info.ptr()),
        (Form::Batched, false) => rs!(name, (H, N, N, *const *mut T, N, *mut N, N);
            h, mi, ni, a.array(), li, info.ptr(), bi),
        (Form::Strided, false) => rs!(name, (H, N, N, *mut T, N, i64, *mut N, N);
            h, mi, ni, a.ptr(), li, a.stride, info.ptr(), bi),
    };
    assert_eq!(st, 0, "{name}");
    for (b, m0) in ms.iter().enumerate() {
        let mut want = m0.clone();
        let (wp, wi) = getf2(&mut want, pivot);
        let got = get_mat::<T>(&a, b, m, n, lda);
        close(&got, &want, tol::<T>(m.max(n)), &format!("{name} {m}x{n} problem {b}"));
        kept_junk::<T>(&a, b, m, n, lda);
        assert_eq!(get_ints(&info, b, 1)[0], wi, "{name} info");
        if pivot {
            assert_eq!(get_ints(&ipiv, b, k), wp, "{name} ipiv");
        }
    }
}

#[test]
fn getrf_getf2_and_their_unpivoted_and_64_bit_forms_factor_as_lapack() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for (m, n) in [(5, 5), (7, 4), (3, 6), (40, 40), (45, 37), (0, 3)] {
                for r in ["getrf", "getf2"] {
                    lu_case::<T, i32>(h, r, form, m, n, true, false);
                    lu_case::<T, i64>(h, r, form, m, n, true, false);
                    let npvt = format!("{r}_npvt");
                    // without pivoting, a matrix with a dominant diagonal
                    lu_case::<T, i32>(h, &npvt, form, m, n, false, false);
                    lu_case::<T, i64>(h, &npvt, form, m, n, false, false);
                }
            }
            lu_case::<T, i32>(h, "getrf", form, 6, 6, true, true);
            lu_case::<T, i32>(h, "getrf", form, 40, 40, true, true);
        }
    }
    each_type!(all, h);
}

#[test]
fn getrf_info32_forms_take_64_bit_sizes_and_32_bit_info() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        for (m, n) in [(6, 6), (40, 33)] {
            let mut rng = Rng(5);
            let m0 = M::random::<T>(m, n, &mut rng);
            for pivot in [true, false] {
                let a = dev_mats::<T>(std::slice::from_ref(&m0), m);
                let ipiv = dev_ints::<i64>(m.min(n), 1, -9);
                let info = dev_info::<i32>(1);
                let st = if pivot {
                    rs!(format!("rocsolver_{}getrf_info32", T::P), (H, i64, i64, *mut T, i64, *mut i64, *mut i32);
                        h, m as i64, n as i64, a.ptr(), m as i64, ipiv.ptr(), info.ptr())
                } else {
                    rs!(format!("rocsolver_{}getrf_npvt_info32", T::P), (H, i64, i64, *mut T, i64, *mut i32);
                        h, m as i64, n as i64, a.ptr(), m as i64, info.ptr())
                };
                assert_eq!(st, 0);
                let mut want = m0.clone();
                let (wp, wi) = getf2(&mut want, pivot);
                close(&get_mat::<T>(&a, 0, m, n, m), &want, tol::<T>(m), "getrf_info32");
                assert_eq!(get_ints(&info, 0, 1)[0], wi);
                if pivot {
                    assert_eq!(get_ints(&ipiv, 0, m.min(n)), wp);
                }
            }
        }
    }
    each_type!(one, h);
}

/// LU factors (as getrf) and pivots of the problems, on the device.
fn factored<T: S, N: I>(ms: &[M], lda: usize) -> (Dev<T>, Dev<N>, Vec<M>, Vec<Vec<i64>>) {
    let n = ms[0].r;
    let mut lus = vec![];
    let mut pivs = vec![];
    for m in ms {
        let mut lu = m.clone();
        let (p, _) = getf2(&mut lu, true);
        lus.push(lu);
        pivs.push(p);
    }
    let a = dev_mats::<T>(&lus, lda);
    let mut flat = vec![];
    for p in &pivs {
        flat.extend(p.iter().map(|&x| N::i(x)));
    }
    let ipiv = Dev::new(&flat, n.max(1), ms.len());
    (a, ipiv, lus, pivs)
}

fn getrs_case<T: S, N: I>(h: H, form: Form, n: usize, nrhs: usize, op: u32) {
    let batch = form.batch();
    let (lda, ldb) = (n + 1, n + 2);
    let ms = mats::<T>(batch, n, n, 2, |r| M::random::<T>(n, n, r));
    let bs = mats::<T>(batch, n, nrhs, 3, |r| M::random::<T>(n, nrhs, r));
    let (a, ipiv, _, _) = factored::<T, N>(&ms, lda);
    let b = dev_mats::<T>(&bs, ldb);
    let name = form.name::<T, N>("getrs");
    let (ni, ri, la, lb, bi) =
        (N::i(n as i64), N::i(nrhs as i64), N::i(lda as i64), N::i(ldb as i64), N::i(batch as i64));
    let st = match form {
        Form::Plain => rs!(name, (H, u32, N, N, *mut T, N, *const N, *mut T, N);
            h, op, ni, ri, a.ptr(), la, ipiv.ptr(), b.ptr(), lb),
        Form::Batched => rs!(name, (H, u32, N, N, *const *mut T, N, *const N, i64, *const *mut T, N, N);
            h, op, ni, ri, a.array(), la, ipiv.ptr(), ipiv.stride, b.array(), lb, bi),
        Form::Strided => rs!(name, (H, u32, N, N, *mut T, N, i64, *const N, i64, *mut T, N, i64, N);
            h, op, ni, ri, a.ptr(), la, a.stride, ipiv.ptr(), ipiv.stride, b.ptr(), lb, b.stride, bi),
    };
    assert_eq!(st, 0, "{name}");
    for bb in 0..batch {
        let opa = match op {
            111 => ms[bb].clone(),
            112 => ms[bb].t(),
            _ => ms[bb].h(),
        };
        let x = get_mat::<T>(&b, bb, n, nrhs, ldb);
        close(&opa.mul(&x), &bs[bb], tol::<T>(n) * 10.0, &format!("{name} op {op} n {n}"));
        kept_junk::<T>(&b, bb, n, nrhs, ldb);
    }
}

#[test]
fn getrs_solves_with_each_operation() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 6, 40] {
                for op in [111, 112, 113] {
                    getrs_case::<T, i32>(h, form, n, 3, op);
                }
                getrs_case::<T, i64>(h, form, n, 2, 111);
            }
        }
    }
    each_type!(all, h);
}

fn gesv_case<T: S>(h: H, form: Form, n: usize, nrhs: usize, singular: bool, out: bool) {
    let batch = form.batch();
    let (lda, ldb) = (n + 1, n + 2);
    let mut ms = mats::<T>(batch, n, n, 4, |r| M::random::<T>(n, n, r));
    if singular {
        for i in 0..n {
            ms[0][(i, 0)] = Z::default();
        }
    }
    let bs = mats::<T>(batch, n, nrhs, 5, |r| M::random::<T>(n, nrhs, r));
    let a = dev_mats::<T>(&ms, lda);
    let b = dev_mats::<T>(&bs, ldb);
    let x = dev_mats::<T>(&bs, ldb);
    let ipiv = dev_ints::<i32>(n, batch, 0);
    let info = dev_info::<i32>(batch);
    let (ni, ri, la, lb, bi) = (n as i32, nrhs as i32, lda as i32, ldb as i32, batch as i32);
    let st = if out {
        rs!(format!("rocsolver_{}gesv_outofplace", T::P), (H, i32, i32, *mut T, i32, *mut i32, *mut T, i32, *mut T, i32, *mut i32);
            h, ni, ri, a.ptr(), la, ipiv.ptr(), b.ptr(), lb, x.ptr(), lb, info.ptr())
    } else {
        let name = form.name::<T, i32>("gesv");
        match form {
            Form::Plain => rs!(name, (H, i32, i32, *mut T, i32, *mut i32, *mut T, i32, *mut i32);
                h, ni, ri, a.ptr(), la, ipiv.ptr(), b.ptr(), lb, info.ptr()),
            Form::Batched => {
                rs!(name, (H, i32, i32, *const *mut T, i32, *mut i32, i64, *const *mut T, i32, *mut i32, i32);
                h, ni, ri, a.array(), la, ipiv.ptr(), ipiv.stride, b.array(), lb, info.ptr(), bi)
            }
            Form::Strided => rs!(name, (H, i32, i32, *mut T, i32, i64, *mut i32, i64, *mut T, i32, i64, *mut i32, i32);
                h, ni, ri, a.ptr(), la, a.stride, ipiv.ptr(), ipiv.stride, b.ptr(), lb, b.stride, info.ptr(), bi),
        }
    };
    assert_eq!(st, 0);
    let sol = if out { &x } else { &b };
    for bb in 0..batch {
        let inf = get_ints(&info, bb, 1)[0];
        let got = get_mat::<T>(sol, bb, n, nrhs, ldb);
        if singular && bb == 0 {
            assert_eq!(inf, 1, "gesv info of a singular matrix");
            if !out {
                same::<T>(&got, &bs[bb], "gesv keeps B of a singular problem");
            }
        } else {
            assert_eq!(inf, 0);
            close(&ms[bb].mul(&got), &bs[bb], tol::<T>(n) * 10.0, "gesv");
        }
        if out {
            same::<T>(&get_mat::<T>(&b, bb, n, nrhs, ldb), &bs[bb], "gesv_outofplace keeps B");
        }
    }
}

#[test]
fn gesv_solves_and_keeps_b_of_singular_problems() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 5, 40] {
                gesv_case::<T>(h, form, n, 3, false, false);
                gesv_case::<T>(h, form, n, 2, true, false);
            }
        }
        gesv_case::<T>(h, Form::Plain, 7, 2, false, true);
        gesv_case::<T>(h, Form::Plain, 7, 2, true, true);
    }
    each_type!(all, h);
}

fn getri_case<T: S>(h: H, routine: &str, form: Form, n: usize, pivot: bool, out: bool, singular: bool) {
    let batch = form.batch();
    let (lda, ldc) = (n + 1, n + 3);
    let mut ms = mats::<T>(batch, n, n, 6, |r| {
        let mut m = M::random::<T>(n, n, r);
        for i in 0..n {
            m[(i, i)] = m[(i, i)] + Z::r(n as f64);
        }
        m
    });
    if singular {
        for i in 0..n {
            ms[0][(i, n - 1)] = Z::default();
        }
    }
    let mut lus = vec![];
    let mut pivs = vec![];
    for m in &ms {
        let mut lu = m.clone();
        let (p, _) = getf2(&mut lu, pivot);
        lus.push(lu);
        pivs.push(p);
    }
    let a = dev_mats::<T>(&lus, lda);
    let c = dev_mats::<T>(&vec![M::zeros(n, n); batch], ldc);
    let flat: Vec<i32> = pivs.iter().flat_map(|p| p.iter().map(|&x| x as i32)).collect();
    let ipiv = Dev::new(&flat, n, batch);
    let info = dev_info::<i32>(batch);
    let name = form.name::<T, i32>(routine);
    let (ni, la, lc, bi) = (n as i32, lda as i32, ldc as i32, batch as i32);
    type P = *mut i32;
    let st = match (form, pivot, out) {
        (Form::Plain, true, false) => {
            rs!(name, (H, i32, *mut T, i32, P, P); h, ni, a.ptr(), la, ipiv.ptr(), info.ptr())
        }
        (Form::Batched, true, false) => rs!(name, (H, i32, *const *mut T, i32, P, i64, P, i32);
            h, ni, a.array(), la, ipiv.ptr(), ipiv.stride, info.ptr(), bi),
        (Form::Strided, true, false) => rs!(name, (H, i32, *mut T, i32, i64, P, i64, P, i32);
            h, ni, a.ptr(), la, a.stride, ipiv.ptr(), ipiv.stride, info.ptr(), bi),
        (Form::Plain, false, false) => rs!(name, (H, i32, *mut T, i32, P); h, ni, a.ptr(), la, info.ptr()),
        (Form::Batched, false, false) => {
            rs!(name, (H, i32, *const *mut T, i32, P, i32); h, ni, a.array(), la, info.ptr(), bi)
        }
        (Form::Strided, false, false) => rs!(name, (H, i32, *mut T, i32, i64, P, i32);
            h, ni, a.ptr(), la, a.stride, info.ptr(), bi),
        (Form::Plain, true, true) => rs!(name, (H, i32, *mut T, i32, P, *mut T, i32, P);
            h, ni, a.ptr(), la, ipiv.ptr(), c.ptr(), lc, info.ptr()),
        (Form::Batched, true, true) => rs!(name, (H, i32, *const *mut T, i32, P, i64, *const *mut T, i32, P, i32);
            h, ni, a.array(), la, ipiv.ptr(), ipiv.stride, c.array(), lc, info.ptr(), bi),
        (Form::Strided, true, true) => rs!(name, (H, i32, *mut T, i32, i64, P, i64, *mut T, i32, i64, P, i32);
            h, ni, a.ptr(), la, a.stride, ipiv.ptr(), ipiv.stride, c.ptr(), lc, c.stride, info.ptr(), bi),
        (Form::Plain, false, true) => rs!(name, (H, i32, *mut T, i32, *mut T, i32, P);
            h, ni, a.ptr(), la, c.ptr(), lc, info.ptr()),
        (Form::Batched, false, true) => rs!(name, (H, i32, *const *mut T, i32, *const *mut T, i32, P, i32);
            h, ni, a.array(), la, c.array(), lc, info.ptr(), bi),
        (Form::Strided, false, true) => rs!(name, (H, i32, *mut T, i32, i64, *mut T, i32, i64, P, i32);
            h, ni, a.ptr(), la, a.stride, c.ptr(), lc, c.stride, info.ptr(), bi),
    };
    assert_eq!(st, 0, "{name}");
    for b in 0..batch {
        let inf = get_ints(&info, b, 1)[0];
        let got = if out { get_mat::<T>(&c, b, n, n, ldc) } else { get_mat::<T>(&a, b, n, n, lda) };
        if singular && b == 0 {
            assert_eq!(inf, n as i64, "{name} info");
            if !out {
                same::<T>(&got, &lus[0], &format!("{name} keeps a singular A"));
            }
        } else {
            assert_eq!(inf, 0, "{name}");
            close(&got, &inverse(&ms[b]), tol::<T>(n) * 10.0, &name);
        }
        if out {
            same::<T>(&get_mat::<T>(&a, b, n, n, lda), &lus[b], "out of place keeps A");
        }
    }
}

#[test]
fn getri_and_its_unpivoted_and_out_of_place_forms_invert() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 6, 35] {
                for (r, pivot, out) in [
                    ("getri", true, false),
                    ("getri_npvt", false, false),
                    ("getri_outofplace", true, true),
                    ("getri_npvt_outofplace", false, true),
                ] {
                    getri_case::<T>(h, r, form, n, pivot, out, false);
                }
            }
            getri_case::<T>(h, "getri", form, 5, true, false, true);
            getri_case::<T>(h, "getri_outofplace", form, 5, true, true, true);
        }
    }
    each_type!(all, h);
}

#[test]
fn laswp_applies_interchanges_forward_and_backward() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        let (m, n, lda) = (8, 5, 10);
        let mut rng = Rng(9);
        let a0 = M::random::<T>(m, n, &mut rng);
        let piv: Vec<i32> = vec![3, 2, 8, 5, 7, 6];
        for (k1, k2, inc) in [(1, 6, 1), (2, 5, 1), (1, 6, -1), (1, 3, 2)] {
            let a = dev_mats::<T>(std::slice::from_ref(&a0), lda);
            let ip = Dev::new(&piv, piv.len(), 1);
            let st = rs!(format!("rocsolver_{}laswp", T::P), (H, i32, *mut T, i32, i32, i32, *const i32, i32);
                h, n as i32, a.ptr(), lda as i32, k1, k2, ip.ptr(), inc);
            assert_eq!(st, 0);
            let mut want = a0.clone();
            let rows: Vec<i32> = (k1..=k2).collect();
            let order: Vec<i32> = if inc > 0 { rows } else { rows.into_iter().rev().collect() };
            for i in order {
                let p = piv[(k1 - 1 + (i - k1) * inc.abs()) as usize] as usize - 1;
                let i = i as usize - 1;
                for c in 0..n {
                    want.a.swap(i + c * m, p + c * m);
                }
            }
            same::<T>(&get_mat::<T>(&a, 0, m, n, lda), &want, &format!("laswp {k1} {k2} {inc}"));
        }
    }
    each_type!(one, h);
}

fn trtri_case<T: S>(h: H, form: Form, n: usize, upper: bool, unit: bool, singular: bool) {
    let batch = form.batch();
    let lda = n + 2;
    let mut ms = mats::<T>(batch, n, n, 8, |r| {
        // off-diagonal parts of 1 / sqrt(n): unit triangles well conditioned at every size
        let mut m = M::random::<T>(n, n, r);
        let s = Z::r(1.0 / (n as f64).sqrt());
        for j in 0..n {
            for i in 0..n {
                m[(i, j)] = if i == j { m[(i, j)] + Z::r(3.0) } else { m[(i, j)] * s };
            }
        }
        m
    });
    if singular {
        ms[0][(n / 2, n / 2)] = Z::default();
    }
    let a = dev_mats::<T>(&ms, lda);
    let info = dev_info::<i32>(batch);
    let name = form.name::<T, i32>("trtri");
    let (uplo, diag) = (if upper { 121u32 } else { 122 }, if unit { 132u32 } else { 131 });
    let (ni, la, bi) = (n as i32, lda as i32, batch as i32);
    let st = match form {
        Form::Plain => rs!(name, (H, u32, u32, i32, *mut T, i32, *mut i32); h, uplo, diag, ni, a.ptr(), la, info.ptr()),
        Form::Batched => rs!(name, (H, u32, u32, i32, *const *mut T, i32, *mut i32, i32);
            h, uplo, diag, ni, a.array(), la, info.ptr(), bi),
        Form::Strided => rs!(name, (H, u32, u32, i32, *mut T, i32, i64, *mut i32, i32);
            h, uplo, diag, ni, a.ptr(), la, a.stride, info.ptr(), bi),
    };
    assert_eq!(st, 0);
    for b in 0..batch {
        let got = get_mat::<T>(&a, b, n, n, lda);
        let inf = get_ints(&info, b, 1)[0];
        if singular && b == 0 && !unit {
            assert_eq!(inf, n as i64 / 2 + 1);
            same::<T>(&got, &ms[0], "trtri keeps a singular A");
            continue;
        }
        assert_eq!(inf, 0);
        let tri = ms[b].tri(upper, unit);
        let inv = got.tri(upper, unit);
        close(
            &tri.mul(&inv),
            &M::eye(n),
            tol::<T>(n) * 10.0,
            &format!("trtri {form:?} {n} upper {upper} unit {unit} {}", T::P),
        );
        // the other triangle is kept
        let other_got = got.tri(!upper, true);
        let other_want = ms[b].tri(!upper, true);
        same::<T>(&other_got, &other_want, "trtri keeps the other triangle");
    }
}

#[test]
fn trtri_inverts_triangles() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 5, 33] {
                for (upper, unit) in [(true, false), (false, false), (true, true), (false, true)] {
                    trtri_case::<T>(h, form, n, upper, unit, false);
                }
            }
            trtri_case::<T>(h, form, 6, true, false, true);
        }
    }
    each_type!(all, h);
}

// ---------------------------------------------------------------------------------------------------------------
// Cholesky

fn chol_case<T: S, N: I>(h: H, routine: &str, form: Form, n: usize, upper: bool, notpd: bool) {
    let batch = form.batch();
    let lda = n + 1;
    let mut ms = mats::<T>(batch, n, n, 10, |r| M::hpd::<T>(n, r));
    if notpd && n > 2 {
        ms[0][(2, 2)] = Z::r(-1000.0);
    }
    let a = dev_mats::<T>(&ms, lda);
    let info = dev_info::<N>(batch);
    let name = form.name::<T, N>(routine);
    let uplo = if upper { 121u32 } else { 122 };
    let (ni, la, bi) = (N::i(n as i64), N::i(lda as i64), N::i(batch as i64));
    let st = match form {
        Form::Plain => rs!(name, (H, u32, N, *mut T, N, *mut N); h, uplo, ni, a.ptr(), la, info.ptr()),
        Form::Batched => {
            rs!(name, (H, u32, N, *const *mut T, N, *mut N, N); h, uplo, ni, a.array(), la, info.ptr(), bi)
        }
        Form::Strided => rs!(name, (H, u32, N, *mut T, N, i64, *mut N, N);
            h, uplo, ni, a.ptr(), la, a.stride, info.ptr(), bi),
    };
    assert_eq!(st, 0, "{name}");
    for b in 0..batch {
        let inf = get_ints(&info, b, 1)[0];
        if notpd && n > 2 && b == 0 {
            assert!((1..=3).contains(&inf), "{name} info {inf}");
            continue;
        }
        assert_eq!(inf, 0, "{name}");
        let got = get_mat::<T>(&a, b, n, n, lda);
        let f = got.tri(upper, false);
        let prod = if upper { f.h().mul(&f) } else { f.mul(&f.h()) };
        close(&prod, &ms[b], tol::<T>(n) * 10.0, &format!("{name} n {n}"));
        same::<T>(
            &got.tri(!upper, true).sub(&M::eye(n)).add(&M::eye(n)),
            &ms[b].tri(!upper, true),
            "other triangle kept",
        );
    }
}

#[test]
fn potrf_potf2_and_their_64_bit_forms_factor() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 6, 40] {
                for upper in [true, false] {
                    for r in ["potrf", "potf2"] {
                        chol_case::<T, i32>(h, r, form, n, upper, false);
                        chol_case::<T, i64>(h, r, form, n, upper, false);
                    }
                }
            }
            chol_case::<T, i32>(h, "potrf", form, 6, false, true);
            chol_case::<T, i32>(h, "potrf", form, 40, true, true);
        }
        for n in [5usize, 40] {
            let mut rng = Rng(11);
            let m0 = M::hpd::<T>(n, &mut rng);
            let a = dev_mats::<T>(std::slice::from_ref(&m0), n);
            let info = dev_info::<i32>(1);
            let st = rs!(format!("rocsolver_{}potrf_info32", T::P), (H, u32, i64, *mut T, i64, *mut i32);
                h, 122, n as i64, a.ptr(), n as i64, info.ptr());
            assert_eq!(st, 0);
            let l = get_mat::<T>(&a, 0, n, n, n).tri(false, false);
            close(&l.mul(&l.h()), &m0, tol::<T>(n) * 10.0, "potrf_info32");
            assert_eq!(get_ints(&info, 0, 1)[0], 0);
        }
    }
    each_type!(all, h);
}

fn potrs_case<T: S, N: I>(h: H, form: Form, n: usize, nrhs: usize, upper: bool, posv: bool) {
    let batch = form.batch();
    let (lda, ldb) = (n + 1, n + 2);
    let ms = mats::<T>(batch, n, n, 12, |r| M::hpd::<T>(n, r));
    let bs = mats::<T>(batch, n, nrhs, 13, |r| M::random::<T>(n, nrhs, r));
    let input: Vec<M> = if posv {
        ms.clone()
    } else {
        ms.iter()
            .map(|m| {
                // the Cholesky factor, by the reference's LU of an HPD matrix scaled: L = chol via simple algorithm
                let mut l = M::zeros(n, n);
                for j in 0..n {
                    let mut s = m[(j, j)].re;
                    for k in 0..j {
                        s -= l[(j, k)].abs().powi(2);
                    }
                    let d = s.sqrt();
                    l[(j, j)] = Z::r(d);
                    for i in j + 1..n {
                        let mut v = m[(i, j)];
                        for k in 0..j {
                            v = v - l[(i, k)] * l[(j, k)].conj();
                        }
                        l[(i, j)] = v / Z::r(d);
                    }
                }
                if upper { l.h() } else { l }
            })
            .collect()
    };
    let a = dev_mats::<T>(&input, lda);
    let b = dev_mats::<T>(&bs, ldb);
    let info = dev_info::<N>(batch);
    let uplo = if upper { 121u32 } else { 122 };
    let (ni, ri, la, lb, bi) =
        (N::i(n as i64), N::i(nrhs as i64), N::i(lda as i64), N::i(ldb as i64), N::i(batch as i64));
    let name = form.name::<T, N>(if posv { "posv" } else { "potrs" });
    let st = match (form, posv) {
        (Form::Plain, false) => {
            rs!(name, (H, u32, N, N, *mut T, N, *mut T, N); h, uplo, ni, ri, a.ptr(), la, b.ptr(), lb)
        }
        (Form::Batched, false) => rs!(name, (H, u32, N, N, *const *mut T, N, *const *mut T, N, N);
            h, uplo, ni, ri, a.array(), la, b.array(), lb, bi),
        (Form::Strided, false) => rs!(name, (H, u32, N, N, *mut T, N, i64, *mut T, N, i64, N);
            h, uplo, ni, ri, a.ptr(), la, a.stride, b.ptr(), lb, b.stride, bi),
        (Form::Plain, true) => rs!(name, (H, u32, N, N, *mut T, N, *mut T, N, *mut N);
            h, uplo, ni, ri, a.ptr(), la, b.ptr(), lb, info.ptr()),
        (Form::Batched, true) => rs!(name, (H, u32, N, N, *const *mut T, N, *const *mut T, N, *mut N, N);
            h, uplo, ni, ri, a.array(), la, b.array(), lb, info.ptr(), bi),
        (Form::Strided, true) => rs!(name, (H, u32, N, N, *mut T, N, i64, *mut T, N, i64, *mut N, N);
            h, uplo, ni, ri, a.ptr(), la, a.stride, b.ptr(), lb, b.stride, info.ptr(), bi),
    };
    assert_eq!(st, 0, "{name}");
    for bb in 0..batch {
        let x = get_mat::<T>(&b, bb, n, nrhs, ldb);
        close(&ms[bb].mul(&x), &bs[bb], tol::<T>(n) * 20.0, &format!("{name} n {n}"));
        kept_junk(&a, bb, n, n, lda);
        kept_junk(&b, bb, n, nrhs, ldb);
        if posv {
            assert_eq!(get_ints(&info, bb, 1)[0], 0);
        }
    }
}

#[test]
fn potrs_and_posv_solve() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 6, 41] {
                for upper in [true, false] {
                    potrs_case::<T, i32>(h, form, n, 3, upper, false);
                    potrs_case::<T, i32>(h, form, n, 2, upper, true);
                }
                potrs_case::<T, i64>(h, form, n, 2, false, false);
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn posv_keeps_b_when_a_is_not_positive_definite() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        let n = 4;
        let mut rng = Rng(14);
        let mut m0 = M::hpd::<T>(n, &mut rng);
        m0[(1, 1)] = Z::r(-50.0);
        let b0 = M::random::<T>(n, 2, &mut rng);
        let a = dev_mats::<T>(std::slice::from_ref(&m0), n);
        let b = dev_mats::<T>(std::slice::from_ref(&b0), n);
        let info = dev_info::<i32>(1);
        let st = rs!(format!("rocsolver_{}posv", T::P), (H, u32, i32, i32, *mut T, i32, *mut T, i32, *mut i32);
            h, 122, n as i32, 2, a.ptr(), n as i32, b.ptr(), n as i32, info.ptr());
        assert_eq!(st, 0);
        assert_eq!(get_ints(&info, 0, 1)[0], 2);
        same::<T>(&get_mat::<T>(&b, 0, n, 2, n), &b0, "posv keeps B");
    }
    each_type!(one, h);
}

fn potri_case<T: S>(h: H, form: Form, n: usize, upper: bool) {
    let batch = form.batch();
    let lda = n + 1;
    let ms = mats::<T>(batch, n, n, 15, |r| M::hpd::<T>(n, r));
    // the factor, by potrf itself (tested above)
    let a = dev_mats::<T>(&ms, lda);
    let info = dev_info::<i32>(batch);
    let uplo = if upper { 121u32 } else { 122 };
    let (ni, la, bi) = (n as i32, lda as i32, batch as i32);
    let st = rs!(format!("rocsolver_{}potrf_strided_batched", T::P), (H, u32, i32, *mut T, i32, i64, *mut i32, i32);
        h, uplo, ni, a.ptr(), la, a.stride, info.ptr(), bi);
    assert_eq!(st, 0);
    let name = form.name::<T, i32>("potri");
    let st = match form {
        Form::Plain => {
            rs!(name, (H, u32, i32, *mut T, i32, *mut i32); h, uplo, ni, a.ptr(), la, info.ptr())
        }
        Form::Batched => rs!(name, (H, u32, i32, *const *mut T, i32, *mut i32, i32);
            h, uplo, ni, a.array(), la, info.ptr(), bi),
        Form::Strided => rs!(name, (H, u32, i32, *mut T, i32, i64, *mut i32, i32);
            h, uplo, ni, a.ptr(), la, a.stride, info.ptr(), bi),
    };
    assert_eq!(st, 0);
    for b in 0..batch {
        let got = get_mat::<T>(&a, b, n, n, lda).herm_from(upper);
        close(&got, &inverse(&ms[b]), tol::<T>(n) * 20.0, "potri");
        assert_eq!(get_ints(&info, b, 1)[0], 0);
    }
}

fn lauum_case<T: S>(h: H, n: usize, upper: bool) {
    let mut rng = Rng(16);
    let m0 = M::random::<T>(n, n, &mut rng);
    let a = dev_mats::<T>(std::slice::from_ref(&m0), n + 1);
    let st = rs!(format!("rocsolver_{}lauum", T::P), (H, u32, i32, *mut T, i32);
        h, if upper { 121 } else { 122 }, n as i32, a.ptr(), n as i32 + 1);
    assert_eq!(st, 0);
    let t = m0.tri(upper, false);
    let want = if upper { t.mul(&t.h()) } else { t.h().mul(&t) };
    let got = get_mat::<T>(&a, 0, n, n, n + 1);
    close(&got.tri(upper, false), &want.tri(upper, false), tol::<T>(n), "lauum");
    same::<T>(&got.tri(!upper, true), &m0.tri(!upper, true), "lauum keeps the other triangle");
}

#[test]
fn potri_inverts_from_the_cholesky_factor_and_lauum_multiplies_it() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 5, 30] {
                for upper in [true, false] {
                    potri_case::<T>(h, form, n, upper);
                }
            }
        }
        // lauum: U U^H or L^H L of the triangle
        for upper in [true, false] {
            lauum_case::<T>(h, 7, upper);
        }
    }
    each_type!(all, h);
}

// ---------------------------------------------------------------------------------------------------------------
// Symmetric indefinite

/// The matrix of sytrf's factors (LAPACK's representation): U D U^T (upper) or L D L^T.
fn sytrf_product(f: &M, ipiv: &[i64], upper: bool) -> M {
    let n = f.r;
    // D and the product of the P(k) U(k) (L(k)), built by column operations
    let mut d = M::zeros(n, n);
    let mut factor = M::eye(n);
    // factor := factor P (P swaps a and b)
    let swap = |x: &mut M, a: usize, b: usize| {
        for i in 0..n {
            x.a.swap(i + a * n, i + b * n);
        }
    };
    // factor := factor (I + v e_c^T), v from column c of f on rows `rows`
    let axpy = |x: &mut M, c: usize, rows: std::ops::Range<usize>| {
        for i in 0..n {
            let mut s = Z::default();
            for r in rows.clone() {
                s = s + x[(i, r)] * f[(r, c)];
            }
            x[(i, c)] = x[(i, c)] + s;
        }
    };
    if upper {
        let mut k = n as i64 - 1;
        while k >= 0 {
            let ku = k as usize;
            if ipiv[ku] > 0 {
                d[(ku, ku)] = f[(ku, ku)];
                swap(&mut factor, ku, ipiv[ku] as usize - 1);
                axpy(&mut factor, ku, 0..ku);
                k -= 1;
            } else {
                let k1 = ku - 1;
                d[(k1, k1)] = f[(k1, k1)];
                d[(k1, ku)] = f[(k1, ku)];
                d[(ku, k1)] = f[(k1, ku)];
                d[(ku, ku)] = f[(ku, ku)];
                swap(&mut factor, k1, (-ipiv[ku]) as usize - 1);
                axpy(&mut factor, k1, 0..k1);
                axpy(&mut factor, ku, 0..k1);
                k -= 2;
            }
        }
    } else {
        let mut k = 0usize;
        while k < n {
            if ipiv[k] > 0 {
                d[(k, k)] = f[(k, k)];
                swap(&mut factor, k, ipiv[k] as usize - 1);
                axpy(&mut factor, k, k + 1..n);
                k += 1;
            } else {
                d[(k, k)] = f[(k, k)];
                d[(k + 1, k)] = f[(k + 1, k)];
                d[(k, k + 1)] = f[(k + 1, k)];
                d[(k + 1, k + 1)] = f[(k + 1, k + 1)];
                swap(&mut factor, k + 1, (-ipiv[k]) as usize - 1);
                axpy(&mut factor, k, k + 2..n);
                axpy(&mut factor, k + 1, k + 2..n);
                k += 2;
            }
        }
    }
    factor.mul(&d).mul(&factor.t())
}

/// A random symmetric (not Hermitian) matrix with small diagonal, to force 2 x 2 pivots.
fn symmetric<T: S>(n: usize, rng: &mut Rng) -> M {
    let x = M::random::<T>(n, n, rng);
    let mut s = x.add(&x.t());
    for i in 0..n {
        s[(i, i)] = Z::r(0.01 * (i as f64 - 1.0));
    }
    s
}

fn sytrf_case<T: S>(h: H, r: &str, form: Form, n: usize, upper: bool) {
    let batch = form.batch();
    let lda = n + 1;
    let ms = mats::<T>(batch, n, n, 17, |rg| symmetric::<T>(n, rg));
    let a = dev_mats::<T>(&ms, lda);
    let ipiv = dev_ints::<i32>(n, batch, 0);
    let info = dev_info::<i32>(batch);
    let name = form.name::<T, i32>(r);
    let uplo = if upper { 121u32 } else { 122 };
    let (ni, la, bi) = (n as i32, lda as i32, batch as i32);
    let st = match form {
        Form::Plain => rs!(name, (H, u32, i32, *mut T, i32, *mut i32, *mut i32);
            h, uplo, ni, a.ptr(), la, ipiv.ptr(), info.ptr()),
        Form::Batched => rs!(name, (H, u32, i32, *const *mut T, i32, *mut i32, i64, *mut i32, i32);
            h, uplo, ni, a.array(), la, ipiv.ptr(), ipiv.stride, info.ptr(), bi),
        Form::Strided => rs!(name, (H, u32, i32, *mut T, i32, i64, *mut i32, i64, *mut i32, i32);
            h, uplo, ni, a.ptr(), la, a.stride, ipiv.ptr(), ipiv.stride, info.ptr(), bi),
    };
    assert_eq!(st, 0);
    for b in 0..batch {
        assert_eq!(get_ints(&info, b, 1)[0], 0);
        let f = get_mat::<T>(&a, b, n, n, lda);
        let p = get_ints(&ipiv, b, n);
        let prod = sytrf_product(&f, &p, upper);
        close(&prod, &ms[b], tol::<T>(n) * 50.0, &format!("{name} n {n} upper {upper}"));
    }
}

#[test]
fn sytrf_and_sytf2_factor_symmetric_indefinite_matrices() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [1, 6, 20] {
                for upper in [true, false] {
                    for r in ["sytrf", "sytf2"] {
                        sytrf_case::<T>(h, r, form, n, upper);
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn lasyf_factors_a_panel() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        for upper in [true, false] {
            for (n, nb) in [(8, 3), (6, 6), (9, 4)] {
                let mut rng = Rng(18);
                let m0 = symmetric::<T>(n, &mut rng);
                let a = dev_mats::<T>(std::slice::from_ref(&m0), n);
                let ipiv = dev_ints::<i32>(n, 1, 0);
                let kb = dev_info::<i32>(1);
                let info = dev_info::<i32>(1);
                let st = rs!(format!("rocsolver_{}lasyf", T::P), (H, u32, i32, i32, *mut i32, *mut T, i32, *mut i32, *mut i32);
                    h, if upper { 121 } else { 122 }, n as i32, nb as i32, kb.ptr(), a.ptr(), n as i32, ipiv.ptr(), info.ptr());
                assert_eq!(st, 0);
                let k = get_ints(&kb, 0, 1)[0] as usize;
                assert!(k == nb || k == nb - 1 || (nb >= n && k == n), "kb {k}");
                assert_eq!(get_ints(&info, 0, 1)[0], 0);
                // the panel's columns hold the factor's columns; finishing the factorization of the rest with
                // sytf2 (tested above) on the device must reproduce A
                let p = get_ints(&ipiv, 0, n);
                let f = get_mat::<T>(&a, 0, n, n, n);
                if k == n {
                    close(&sytrf_product(&f, &p, upper), &m0, tol::<T>(n) * 50.0, "lasyf full");
                } else {
                    // the trailing (leading, upper) block is updated: factor it and assemble
                    let rest = n - k;
                    let ipiv2 = dev_ints::<i32>(rest, 1, 0);
                    let info2 = dev_info::<i32>(1);
                    let sub = if upper { f.rows(0, rest).cols(0, rest) } else { f.rows(k, n).cols(k, n) };
                    let d2 = dev_mats::<T>(std::slice::from_ref(&sub), rest);
                    let st = rs!(format!("rocsolver_{}sytf2", T::P), (H, u32, i32, *mut T, i32, *mut i32, *mut i32);
                        h, if upper { 121 } else { 122 }, rest as i32, d2.ptr(), rest as i32, ipiv2.ptr(), info2.ptr());
                    assert_eq!(st, 0);
                    let sf = get_mat::<T>(&d2, 0, rest, rest, rest);
                    let sp = get_ints(&ipiv2, 0, rest);
                    let mut full = f.clone();
                    let mut fp = p.clone();
                    for j in 0..rest {
                        for i in 0..rest {
                            let (fi, fj) = if upper { (i, j) } else { (i + k, j + k) };
                            full[(fi, fj)] = sf[(i, j)];
                        }
                        let off = if upper { 0 } else { k as i64 };
                        let v = sp[j];
                        fp[if upper { j } else { j + k }] = if v > 0 { v + off } else { v - off };
                    }
                    // LAPACK's sytrf applies the trailing pivots to the panel too (laswp of the panel's L rows):
                    // compare A against the product built from the trailing interchanges applied to the panel
                    let prod = sytrf_product(&full, &fp, upper);
                    close(&prod, &m0, tol::<T>(n) * 100.0, &format!("lasyf n {n} nb {nb} upper {upper}"));
                }
            }
        }
    }
    each_type!(one, h);
}

// ---------------------------------------------------------------------------------------------------------------
// Block tridiagonal

/// The dense matrix of the block tridiagonal (A: lower blocks, B: diagonal, C: upper; nblocks blocks of nb).
fn block_tridiag(a: &[M], b: &[M], c: &[M]) -> M {
    let (nb, k) = (b[0].r, b.len());
    let mut m = M::zeros(nb * k, nb * k);
    for blk in 0..k {
        for i in 0..nb {
            for j in 0..nb {
                m[(blk * nb + i, blk * nb + j)] = b[blk][(i, j)];
                if blk + 1 < k {
                    m[((blk + 1) * nb + i, blk * nb + j)] = a[blk][(i, j)];
                    m[(blk * nb + i, (blk + 1) * nb + j)] = c[blk][(i, j)];
                }
            }
        }
    }
    m
}

/// Lays out blocks side by side: block k at k nb ld (each nb rows x nb cols, or nb x nrhs for X).
fn side_by_side(blocks: &[M]) -> M {
    let (r, c) = (blocks[0].r, blocks[0].c);
    let mut m = M::zeros(r, c * blocks.len());
    for (k, b) in blocks.iter().enumerate() {
        for j in 0..c {
            for i in 0..r {
                m[(i, k * c + j)] = b[(i, j)];
            }
        }
    }
    m
}

fn blt_case<T: S>(h: H, form: Form, nb: usize, nblocks: usize, nrhs: usize) {
    let batch = form.batch();
    let ld = nb + 1;
    let mut rng = Rng(19);
    let mut probs = vec![];
    for _ in 0..batch {
        let a: Vec<M> = (0..nblocks).map(|_| M::random::<T>(nb, nb, &mut rng)).collect();
        let b: Vec<M> = (0..nblocks)
            .map(|_| {
                let mut m = M::random::<T>(nb, nb, &mut rng);
                for i in 0..nb {
                    m[(i, i)] = m[(i, i)] + Z::r(4.0 * nb as f64);
                }
                m
            })
            .collect();
        let c: Vec<M> = (0..nblocks).map(|_| M::random::<T>(nb, nb, &mut rng)).collect();
        let x: Vec<M> = (0..nblocks).map(|_| M::random::<T>(nb, nrhs, &mut rng)).collect();
        probs.push((a, b, c, x));
    }
    let da = dev_mats::<T>(&probs.iter().map(|p| side_by_side(&p.0)).collect::<Vec<_>>(), ld);
    let db = dev_mats::<T>(&probs.iter().map(|p| side_by_side(&p.1)).collect::<Vec<_>>(), ld);
    let dc = dev_mats::<T>(&probs.iter().map(|p| side_by_side(&p.2)).collect::<Vec<_>>(), ld);
    let dx = dev_mats::<T>(&probs.iter().map(|p| side_by_side(&p.3)).collect::<Vec<_>>(), ld);
    let info = dev_info::<i32>(batch);
    let (nbi, nk, l, bi, ri) = (nb as i32, nblocks as i32, ld as i32, batch as i32, nrhs as i32);
    let f = form.name::<T, i32>("geblttrf_npvt");
    type P<T> = *mut T;
    type A<T> = *const *mut T;
    let st = match form {
        Form::Plain => rs!(f, (H, i32, i32, P<T>, i32, P<T>, i32, P<T>, i32, *mut i32);
            h, nbi, nk, da.ptr(), l, db.ptr(), l, dc.ptr(), l, info.ptr()),
        Form::Batched => rs!(f, (H, i32, i32, A<T>, i32, A<T>, i32, A<T>, i32, *mut i32, i32);
            h, nbi, nk, da.array(), l, db.array(), l, dc.array(), l, info.ptr(), bi),
        Form::Strided => rs!(f, (H, i32, i32, P<T>, i32, i64, P<T>, i32, i64, P<T>, i32, i64, *mut i32, i32);
            h, nbi, nk, da.ptr(), l, da.stride, db.ptr(), l, db.stride, dc.ptr(), l, dc.stride, info.ptr(), bi),
    };
    assert_eq!(st, 0, "{f}");
    let s = form.name::<T, i32>("geblttrs_npvt");
    let st = match form {
        Form::Plain => rs!(s, (H, i32, i32, i32, P<T>, i32, P<T>, i32, P<T>, i32, P<T>, i32);
            h, nbi, nk, ri, da.ptr(), l, db.ptr(), l, dc.ptr(), l, dx.ptr(), l),
        Form::Batched => rs!(s, (H, i32, i32, i32, A<T>, i32, A<T>, i32, A<T>, i32, A<T>, i32, i32);
            h, nbi, nk, ri, da.array(), l, db.array(), l, dc.array(), l, dx.array(), l, bi),
        Form::Strided => {
            rs!(s, (H, i32, i32, i32, P<T>, i32, i64, P<T>, i32, i64, P<T>, i32, i64, P<T>, i32, i64, i32);
            h, nbi, nk, ri, da.ptr(), l, da.stride, db.ptr(), l, db.stride, dc.ptr(), l, dc.stride, dx.ptr(), l, dx.stride, bi)
        }
    };
    assert_eq!(st, 0, "{s}");
    for (bb, p) in probs.iter().enumerate() {
        assert_eq!(get_ints(&info, bb, 1)[0], 0);
        let full = block_tridiag(&p.0, &p.1, &p.2);
        let xs = get_mat::<T>(&dx, bb, nb, nrhs * nblocks, ld);
        // X's blocks stacked are the solution of the dense system with the right-hand sides stacked
        let mut x = M::zeros(nb * nblocks, nrhs);
        let mut rhs = M::zeros(nb * nblocks, nrhs);
        for k in 0..nblocks {
            for j in 0..nrhs {
                for i in 0..nb {
                    x[(k * nb + i, j)] = xs[(i, k * nrhs + j)];
                    rhs[(k * nb + i, j)] = p.3[k][(i, j)];
                }
            }
        }
        close(&full.mul(&x), &rhs, tol::<T>(nb * nblocks) * 10.0, &format!("{s} nb {nb} blocks {nblocks}"));
    }
}

#[test]
fn geblttrf_and_geblttrs_solve_block_tridiagonal_systems() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for (nb, k, r) in [(1, 4, 2), (3, 5, 2), (4, 1, 3)] {
                blt_case::<T>(h, form, nb, k, r);
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn interleaved_block_tridiagonal_routines_use_strided_elements() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        // batch of 2 interleaved: element (i, j) of block k of problem b at b + i inc + j ld + k nb ld, inc = batch
        let (nb, nblocks, nrhs, batch) = (2usize, 3usize, 2usize, 2usize);
        let inc = batch;
        let ld = inc * nb;
        let mut rng = Rng(20);
        let mut probs = vec![];
        for _ in 0..batch {
            let a: Vec<M> = (0..nblocks).map(|_| M::random::<T>(nb, nb, &mut rng)).collect();
            let b: Vec<M> = (0..nblocks)
                .map(|_| {
                    let mut m = M::random::<T>(nb, nb, &mut rng);
                    for i in 0..nb {
                        m[(i, i)] = m[(i, i)] + Z::r(8.0);
                    }
                    m
                })
                .collect();
            let c: Vec<M> = (0..nblocks).map(|_| M::random::<T>(nb, nb, &mut rng)).collect();
            let x: Vec<M> = (0..nblocks).map(|_| M::random::<T>(nb, nrhs, &mut rng)).collect();
            probs.push((a, b, c, x));
        }
        let lay = |blocks: Vec<&Vec<M>>, cols: usize| -> Dev<T> {
            let len = ld * cols * nblocks;
            let mut v = vec![T::default(); len];
            for b in 0..batch {
                for (k, blk) in blocks[b].iter().enumerate() {
                    for j in 0..cols {
                        for i in 0..nb {
                            v[b + i * inc + j * ld + k * cols * ld] = T::from(blk[(i, j)]);
                        }
                    }
                }
            }
            Dev::packed(&v, len, 1)
        };
        let da = lay(probs.iter().map(|p| &p.0).collect(), nb);
        let db = lay(probs.iter().map(|p| &p.1).collect(), nb);
        let dc = lay(probs.iter().map(|p| &p.2).collect(), nb);
        let dx = lay(probs.iter().map(|p| &p.3).collect(), nrhs);
        let info = dev_info::<i32>(batch);
        let (nbi, nk, l, inci, bi) = (nb as i32, nblocks as i32, ld as i32, inc as i32, batch as i32);
        type P<T> = *mut T;
        let st = rs!(format!("rocsolver_{}geblttrf_npvt_interleaved_batched", T::P),
            (H, i32, i32, P<T>, i32, i32, i64, P<T>, i32, i32, i64, P<T>, i32, i32, i64, *mut i32, i32);
            h, nbi, nk, da.ptr(), inci, l, 1, db.ptr(), inci, l, 1, dc.ptr(), inci, l, 1, info.ptr(), bi);
        assert_eq!(st, 0);
        let st = rs!(format!("rocsolver_{}geblttrs_npvt_interleaved_batched", T::P),
            (H, i32, i32, i32, P<T>, i32, i32, i64, P<T>, i32, i32, i64, P<T>, i32, i32, i64, P<T>, i32, i32, i64, i32);
            h, nbi, nk, nrhs as i32, da.ptr(), inci, l, 1, db.ptr(), inci, l, 1, dc.ptr(), inci, l, 1, dx.ptr(), inci, l, 1, bi);
        assert_eq!(st, 0);
        let xv = dx.get(0);
        for (b, p) in probs.iter().enumerate() {
            assert_eq!(get_ints(&info, b, 1)[0], 0);
            let full = block_tridiag(&p.0, &p.1, &p.2);
            let mut x = M::zeros(nb * nblocks, nrhs);
            let mut rhs = M::zeros(nb * nblocks, nrhs);
            for k in 0..nblocks {
                for j in 0..nrhs {
                    for i in 0..nb {
                        x[(k * nb + i, j)] = xv[b + i * inc + j * ld + k * nrhs * ld].to();
                        rhs[(k * nb + i, j)] = p.3[k][(i, j)];
                    }
                }
            }
            close(&full.mul(&x), &rhs, tol::<T>(nb * nblocks) * 10.0, "interleaved");
        }
    }
    each_type!(one, h);
}

// ---------------------------------------------------------------------------------------------------------------
// rocSOLVER's blocked algorithms: both sides of their switch points (rocSOLVER's include/ideal_sizes.hpp)

#[test]
fn getri_switches_to_trtri_and_blocked_updates_past_the_small_sizes() {
    let (_g, h) = setup!();
    // the small kernel up to GETRI_TINY_SIZE 43 (batches: 35) and, after trtri, 64; then blocks
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [35, 36, 43, 44, 64, 65, 150] {
                for (r, pivot, out) in [
                    ("getri", true, false),
                    ("getri_npvt", false, false),
                    ("getri_outofplace", true, true),
                    ("getri_npvt_outofplace", false, true),
                ] {
                    getri_case::<T>(h, r, form, n, pivot, out, false);
                }
            }
            getri_case::<T>(h, "getri", form, 100, true, false, true);
            getri_case::<T>(h, "getri_npvt", form, 100, false, false, true);
            getri_case::<T>(h, "getri_outofplace", form, 100, true, true, true);
        }
    }
    each_type!(all, h);
}

#[test]
fn trtri_takes_rocsolvers_block_sizes() {
    let (_g, h) = setup!();
    // batches: rocBLAS's trtri up to 32, blocks of 16 to 245, of 32 to 1009; one problem: rocBLAS's trtri
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [32, 33, 100] {
                for (upper, unit) in [(true, false), (false, false), (true, true), (false, true)] {
                    trtri_case::<T>(h, form, n, upper, unit, false);
                }
            }
            trtri_case::<T>(h, form, 100, true, false, true);
            trtri_case::<T>(h, form, 100, false, false, true);
        }
        for form in [Form::Batched, Form::Strided] {
            trtri_case::<T>(h, form, 246, true, false, false);
            trtri_case::<T>(h, form, 246, false, true, false);
        }
    }
    each_type!(all, h);
}

#[test]
fn potri_and_lauum_multiply_by_level_3_calls_at_any_size() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [33, 100] {
                for upper in [true, false] {
                    potri_case::<T>(h, form, n, upper);
                }
            }
        }
        for upper in [true, false] {
            lauum_case::<T>(h, 100, upper);
        }
    }
    each_type!(all, h);
}

#[test]
fn sytrf_takes_lasyf_panels_while_128_columns_remain() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for n in [127, 128, 129, 200] {
                for upper in [true, false] {
                    sytrf_case::<T>(h, "sytrf", form, n, upper);
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn geblttr_solves_with_large_blocks() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        // the blocks' getrf: unblocked (40 columns), then panels of 32 / 16 (200: rocSOLVER's batched block sizes)
        for form in FORMS {
            blt_case::<T>(h, form, 40, 3, 5);
            blt_case::<T>(h, form, 200, 2, 3);
        }
    }
    each_type!(all, h);
}

/// A matrix of LU factors (unit L below the diagonal, U on and above it, diagonally dominant) and the product
/// L U applied to the columns `cols` of x (x n x n).
fn lu_apply(f: &M, x: &M, cols: &[usize]) -> M {
    let n = f.r;
    let mut out = M::zeros(n, cols.len());
    for (k, &c) in cols.iter().enumerate() {
        let mut u = vec![Z::default(); n];
        for i in 0..n {
            for j in i..n {
                u[i] = u[i] + f[(i, j)] * x[(j, c)];
            }
        }
        for i in 0..n {
            let mut s = u[i];
            for j in 0..i {
                s = s + f[(i, j)] * u[j];
            }
            out[(i, k)] = s;
        }
    }
    out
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
fn large_inverses_run_on_the_whole_gpu() {
    let (_g, h) = setup!();
    let n = 2048;
    let mut rng = Rng(21);
    let mut f = M::random::<f64>(n, n, &mut rng);
    // well conditioned factors: small off-diagonal parts
    for j in 0..n {
        for i in 0..n {
            f[(i, j)] = if i == j { Z::r(f[(i, j)].re + 4.0) } else { Z::r(f[(i, j)].re / (n as f64).sqrt()) };
        }
    }
    let info = dev_info::<i32>(1);
    let ni = n as i32;
    // each call on a fresh copy (they work in place); the copy is in the time
    let (secs, work) = timed(|| {
        let w = dev_mats::<f64>(std::slice::from_ref(&f), n);
        let st = rs!("rocsolver_dgetri_npvt", (H, i32, *mut f64, i32, *mut i32); h, ni, w.ptr(), ni, info.ptr());
        assert_eq!(st, 0);
        w
    });
    let inv = get_mat::<f64>(&work, 0, n, n, n);
    let cols = [0, 1, 777, n - 1];
    let mut e = M::zeros(n, cols.len());
    for (k, &c) in cols.iter().enumerate() {
        e[(c, k)] = Z::r(1.0);
    }
    close(&lu_apply(&f, &inv, &cols), &e, 1e-9, "getri_npvt 2048");
    eprintln!("getri_npvt 2048 (double): {secs:.3} s");
    if std::env::var_os("ZLOCM_TEST_MEMCHECK").is_none() {
        assert!(secs < 1.0, "getri_npvt 2048 took {secs} s");
    }
    for (name, upper) in [("trtri", true), ("potri", true), ("potri", false)] {
        let (secs, _w) = timed(|| {
            let w = dev_mats::<f64>(std::slice::from_ref(&f), n);
            let uplo = if upper { 121u32 } else { 122 };
            let st = if name == "trtri" {
                rs!("rocsolver_dtrtri", (H, u32, u32, i32, *mut f64, i32, *mut i32); h, uplo, 131, ni, w.ptr(), ni, info.ptr())
            } else {
                rs!("rocsolver_dpotri", (H, u32, i32, *mut f64, i32, *mut i32); h, uplo, ni, w.ptr(), ni, info.ptr())
            };
            assert_eq!(st, 0);
            w
        });
        eprintln!("{name} 2048 (double, upper {upper}): {secs:.3} s");
        if std::env::var_os("ZLOCM_TEST_MEMCHECK").is_none() {
            assert!(secs < 1.0, "{name} 2048 took {secs} s");
        }
    }
}
