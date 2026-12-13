//! zlocm's rocSOLVER: the singular value decomposition drivers (gesvd, gesdd, gesvdj, gesvdx and the forms with V not
//! transposed) in every precision and form, against CPU references. The tests fail without a CUDA device.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/rocblas_mock.rs"]
mod rocblas;
#[path = "common/rocsolver.rs"]
mod rocsolver;

use rocsolver::*;

type H = Handle;

const ALL: u32 = 191;
const SINGULAR: u32 = 192;
const OVERWRITE: u32 = 193;
const NONE: u32 = 194;

fn mats<T: S>(batch: usize, m: usize, n: usize, seed: u64) -> Vec<M> {
    let mut rng = Rng(seed + (m * 31 + n) as u64 + T::P.as_bytes()[0] as u64);
    (0..batch).map(|_| M::random::<T>(m, n, &mut rng)).collect()
}

/// Checks one problem's SVD: s against the CPU's, and, given, u (m x c, c >= k) with orthonormal columns and vh
/// (r x n, r >= k) with orthonormal rows reconstructing a.
fn check_svd<T: S>(what: &str, a: &M, s: &[f64], u: Option<&M>, vh: Option<&M>) {
    let (m, n) = (a.r, a.c);
    let k = m.min(n);
    let tl = tol::<T>(m.max(n)) * 4.0;
    close_v(s, &svals(a), tl * a.norm().max(1.0), &format!("{what}: singular values"));
    assert!(s.windows(2).all(|p| p[0] >= p[1]), "{what}: descending");
    if let Some(u) = u {
        orthonormal::<T>(u, &format!("{what}: U"));
    }
    if let Some(vh) = vh {
        orthonormal::<T>(&vh.h(), &format!("{what}: V"));
    }
    if let (Some(u), Some(vh)) = (u, vh) {
        let us = u.cols(0, k).mul(&M::diag(&s[..k]));
        close(&us.mul(&vh.rows(0, k)), a, tl, &format!("{what}: U S V^H"));
    }
    if let (Some(u), None) = (u, vh) {
        // the columns of U span A's: U U^H A = A, and |U^H A| rows have the singular values as norms
        let uk = u.cols(0, k);
        close(&uk.mul(&uk.h()).mul(a), a, tl, &format!("{what}: U spans A"));
    }
}

#[test]
fn gesvd_and_gesdd_decompose_with_every_vector_option() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in FORMS {
            for (m, n) in [(6, 4), (4, 6), (5, 5), (40, 33), (33, 40), (1, 3)] {
                for r in ["gesvd", "gesdd"] {
                    let opts: &[u32] =
                        if r == "gesvd" { &[ALL, SINGULAR, OVERWRITE, NONE] } else { &[ALL, SINGULAR, NONE] };
                    for &left in opts {
                        for &right in opts {
                            if left == OVERWRITE && right == OVERWRITE {
                                continue;
                            }
                            if form != Form::Plain
                                && (m, n) != (6, 4)
                                && (m, n) != (33, 40)
                                && !(left == ALL && right == ALL)
                            {
                                continue;
                            }
                            gesvd_case::<T>(h, r, form, m, n, left, right);
                        }
                    }
                }
            }
        }
    }
    fn gesvd_case<T: S>(h: H, r: &str, form: Form, m: usize, n: usize, left: u32, right: u32) {
        let batch = form.batch();
        let k = m.min(n);
        let (lda, ldu, ldv) = (m + 1, m + 2, n + 1);
        let ms = mats::<T>(batch, m, n, 1);
        let a = dev_mats::<T>(&ms, lda);
        let s = Dev::<T::R>::zeros(k, batch);
        let u = Dev::<T>::zeros(ldu * m, batch);
        let v = Dev::<T>::zeros(ldv * n, batch);
        let e = Dev::<T::R>::zeros(k, batch);
        let info = dev_info::<i32>(batch);
        let name = form.name::<T, i32>(r);
        let (mi, ni, la, lu, lv, bi) = (m as i32, n as i32, lda as i32, ldu as i32, ldv as i32, batch as i32);
        type R<T> = *mut <T as S>::R;
        let fast = 201u32;
        let st = match (form, r == "gesvd") {
            (Form::Plain, true) => {
                rs!(name, (H, u32, u32, i32, i32, *mut T, i32, R<T>, *mut T, i32, *mut T, i32, R<T>, u32, *mut i32);
                h, left, right, mi, ni, a.ptr(), la, s.ptr(), u.ptr(), lu, v.ptr(), lv, e.ptr(), fast, info.ptr())
            }
            (Form::Batched, true) => {
                rs!(name, (H, u32, u32, i32, i32, *const *mut T, i32, R<T>, i64, *mut T, i32, i64, *mut T, i32, i64, R<T>, i64, u32, *mut i32, i32);
                h, left, right, mi, ni, a.array(), la, s.ptr(), s.stride, u.ptr(), lu, u.stride, v.ptr(), lv, v.stride, e.ptr(), e.stride, 202, info.ptr(), bi)
            }
            (Form::Strided, true) => {
                rs!(name, (H, u32, u32, i32, i32, *mut T, i32, i64, R<T>, i64, *mut T, i32, i64, *mut T, i32, i64, R<T>, i64, u32, *mut i32, i32);
                h, left, right, mi, ni, a.ptr(), la, a.stride, s.ptr(), s.stride, u.ptr(), lu, u.stride, v.ptr(), lv, v.stride, e.ptr(), e.stride, fast, info.ptr(), bi)
            }
            (Form::Plain, false) => {
                rs!(name, (H, u32, u32, i32, i32, *mut T, i32, R<T>, *mut T, i32, *mut T, i32, *mut i32);
                h, left, right, mi, ni, a.ptr(), la, s.ptr(), u.ptr(), lu, v.ptr(), lv, info.ptr())
            }
            (Form::Batched, false) => {
                rs!(name, (H, u32, u32, i32, i32, *const *mut T, i32, R<T>, i64, *mut T, i32, i64, *mut T, i32, i64, *mut i32, i32);
                h, left, right, mi, ni, a.array(), la, s.ptr(), s.stride, u.ptr(), lu, u.stride, v.ptr(), lv, v.stride, info.ptr(), bi)
            }
            (Form::Strided, false) => {
                rs!(name, (H, u32, u32, i32, i32, *mut T, i32, i64, R<T>, i64, *mut T, i32, i64, *mut T, i32, i64, *mut i32, i32);
                h, left, right, mi, ni, a.ptr(), la, a.stride, s.ptr(), s.stride, u.ptr(), lu, u.stride, v.ptr(), lv, v.stride, info.ptr(), bi)
            }
        };
        assert_eq!(st, 0, "{name}");
        for (b, m0) in ms.iter().enumerate() {
            assert_eq!(get_ints(&info, b, 1)[0], 0, "{name} info");
            let sv = get_reals::<T>(&s, b, k);
            let um = match left {
                ALL => Some(get_mat::<T>(&u, b, m, m, ldu)),
                SINGULAR => Some(get_mat::<T>(&u, b, m, k, ldu)),
                OVERWRITE => Some(get_mat::<T>(&a, b, m, k, lda)),
                _ => None,
            };
            let vm = match right {
                ALL => Some(get_mat::<T>(&v, b, n, n, ldv)),
                SINGULAR => Some(get_mat::<T>(&v, b, k, n, ldv)),
                OVERWRITE => Some(get_mat::<T>(&a, b, k, n, lda)),
                _ => None,
            };
            check_svd::<T>(&format!("{name} {m}x{n} left {left} right {right}"), m0, &sv, um.as_ref(), vm.as_ref());
            kept_junk::<T>(&a, b, m, n, lda);
        }
    }
    each_type!(all, h);
}

#[test]
fn gesvdj_and_gesvdj_notransv_decompose_by_jacobi() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for (r, forms) in [("gesvdj", &FORMS[..]), ("gesvdj_notransv", &[Form::Plain, Form::Strided][..])] {
            for &form in forms {
                for (m, n) in [(6, 4), (4, 6), (40, 33), (1, 1)] {
                    for (left, right) in [(SINGULAR, SINGULAR), (ALL, ALL), (NONE, NONE), (SINGULAR, NONE), (NONE, ALL)]
                    {
                        let notransv = r.ends_with("notransv");
                        let batch = form.batch();
                        let k = m.min(n);
                        let (lda, ldu, ldv) = (m + 1, m + 1, n + 2);
                        let ms = mats::<T>(batch, m, n, 2);
                        let a = dev_mats::<T>(&ms, lda);
                        let s = Dev::<T::R>::zeros(k, batch);
                        let u = Dev::<T>::zeros(ldu * m, batch);
                        let v = Dev::<T>::zeros(ldv * n, batch);
                        let resid = Dev::<T::R>::packed(&vec![T::R::default(); batch], 1, batch);
                        let sweeps = dev_info::<i32>(batch);
                        let info = dev_info::<i32>(batch);
                        let name = form.name::<T, i32>(r);
                        let abstol = <T::R as S>::from(Z::r(0.0));
                        let (mi, ni, la, lu, lv, bi) =
                            (m as i32, n as i32, lda as i32, ldu as i32, ldv as i32, batch as i32);
                        type R<T> = *mut <T as S>::R;
                        type P = *mut i32;
                        let st = match form {
                            Form::Plain => {
                                rs!(name, (H, u32, u32, i32, i32, *mut T, i32, T::R, R<T>, i32, P, R<T>, *mut T, i32, *mut T, i32, P);
                                h, left, right, mi, ni, a.ptr(), la, abstol, resid.ptr(), 100, sweeps.ptr(), s.ptr(), u.ptr(), lu, v.ptr(), lv, info.ptr())
                            }
                            Form::Batched => {
                                rs!(name, (H, u32, u32, i32, i32, *const *mut T, i32, T::R, R<T>, i32, P, R<T>, i64, *mut T, i32, i64, *mut T, i32, i64, P, i32);
                                h, left, right, mi, ni, a.array(), la, abstol, resid.ptr(), 100, sweeps.ptr(), s.ptr(), s.stride, u.ptr(), lu, u.stride, v.ptr(), lv, v.stride, info.ptr(), bi)
                            }
                            Form::Strided => {
                                rs!(name, (H, u32, u32, i32, i32, *mut T, i32, i64, T::R, R<T>, i32, P, R<T>, i64, *mut T, i32, i64, *mut T, i32, i64, P, i32);
                                h, left, right, mi, ni, a.ptr(), la, a.stride, abstol, resid.ptr(), 100, sweeps.ptr(), s.ptr(), s.stride, u.ptr(), lu, u.stride, v.ptr(), lv, v.stride, info.ptr(), bi)
                            }
                        };
                        assert_eq!(st, 0, "{name}");
                        for (b, m0) in ms.iter().enumerate() {
                            assert_eq!(get_ints(&info, b, 1)[0], 0, "{name} info");
                            let sv = get_reals::<T>(&s, b, k);
                            let ucols = if left == ALL { m } else { k };
                            let vn = if right == ALL { n } else { k };
                            let um = (left != NONE).then(|| get_mat::<T>(&u, b, m, ucols, ldu));
                            let vh = (right != NONE).then(|| {
                                if notransv {
                                    get_mat::<T>(&v, b, n, vn, ldv).h()
                                } else {
                                    get_mat::<T>(&v, b, vn, n, ldv)
                                }
                            });
                            check_svd::<T>(
                                &format!("{name} {m}x{n} {left} {right}"),
                                m0,
                                &sv,
                                um.as_ref(),
                                vh.as_ref(),
                            );
                            assert!((0..=100).contains(&get_ints(&sweeps, b, 1)[0]), "{name} sweeps");
                            let res = get_reals::<T>(&resid, b, 1)[0];
                            assert!(
                                res >= 0.0 && res <= tol::<T>(m.max(n)) * 10.0 * m0.norm().max(1.0),
                                "{name} residual {res}"
                            );
                        }
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

#[test]
fn gesvdx_and_gesvdx_notransv_select_singular_triplets() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let r = |x: f64| <T::R as S>::from(Z::r(x));
        for (name_, forms) in [("gesvdx", &FORMS[..]), ("gesvdx_notransv", &[Form::Strided][..])] {
            for &form in forms {
                for (m, n) in [(7, 5), (5, 7), (36, 34), (20, 6), (6, 20)] {
                    let k: usize = m.min(n);
                    for (srange, vl, vu, il, iu) in
                        [(261u32, 0.0, 0.0, 0, 0), (262, 0.8, 2.0, 0, 0), (263, 0.0, 0.0, 2, k.div_ceil(2))]
                    {
                        for (left, right) in [(SINGULAR, SINGULAR), (NONE, NONE), (SINGULAR, NONE), (NONE, SINGULAR)] {
                            let notransv = name_.ends_with("notransv");
                            let batch = form.batch();
                            let (lda, ldu, ldv) = (m + 1, m + 1, n + 1);
                            let ms = mats::<T>(batch, m, n, 3);
                            let a = dev_mats::<T>(&ms, lda);
                            let s = Dev::<T::R>::zeros(k, batch);
                            let u = Dev::<T>::zeros(ldu * k, batch);
                            let v = Dev::<T>::zeros(ldv * n, batch);
                            let ifail = dev_ints::<i32>(k, batch, -5);
                            let nsv = dev_info::<i32>(batch);
                            let info = dev_info::<i32>(batch);
                            let name = form.name::<T, i32>(name_);
                            let (mi, ni, la, lu, lv, bi, ili, iui) = (
                                m as i32,
                                n as i32,
                                lda as i32,
                                ldu as i32,
                                ldv as i32,
                                batch as i32,
                                il as i32,
                                iu as i32,
                            );
                            type R<T> = *mut <T as S>::R;
                            type P = *mut i32;
                            let st = match form {
                                Form::Plain => {
                                    rs!(name, (H, u32, u32, u32, i32, i32, *mut T, i32, T::R, T::R, i32, i32, P, R<T>, *mut T, i32, *mut T, i32, P, P);
                                    h, left, right, srange, mi, ni, a.ptr(), la, r(vl), r(vu), ili, iui, nsv.ptr(), s.ptr(), u.ptr(), lu, v.ptr(), lv, ifail.ptr(), info.ptr())
                                }
                                Form::Batched => {
                                    rs!(name, (H, u32, u32, u32, i32, i32, *const *mut T, i32, T::R, T::R, i32, i32, P, R<T>, i64, *mut T, i32, i64, *mut T, i32, i64, P, i64, P, i32);
                                    h, left, right, srange, mi, ni, a.array(), la, r(vl), r(vu), ili, iui, nsv.ptr(), s.ptr(), s.stride, u.ptr(), lu, u.stride, v.ptr(), lv, v.stride, ifail.ptr(), ifail.stride, info.ptr(), bi)
                                }
                                Form::Strided => {
                                    rs!(name, (H, u32, u32, u32, i32, i32, *mut T, i32, i64, T::R, T::R, i32, i32, P, R<T>, i64, *mut T, i32, i64, *mut T, i32, i64, P, i64, P, i32);
                                    h, left, right, srange, mi, ni, a.ptr(), la, a.stride, r(vl), r(vu), ili, iui, nsv.ptr(), s.ptr(), s.stride, u.ptr(), lu, u.stride, v.ptr(), lv, v.stride, ifail.ptr(), ifail.stride, info.ptr(), bi)
                                }
                            };
                            assert_eq!(st, 0, "{name}");
                            for (b, m0) in ms.iter().enumerate() {
                                assert_eq!(get_ints(&info, b, 1)[0], 0, "{name} info");
                                let all_s = svals(m0);
                                let want: Vec<f64> = match srange {
                                    261 => all_s.clone(),
                                    262 => all_s.iter().copied().filter(|&x| x >= vl && x < vu).collect(),
                                    _ => all_s[il - 1..iu].to_vec(),
                                };
                                let ns = get_ints(&nsv, b, 1)[0] as usize;
                                assert_eq!(ns, want.len(), "{name} nsv (range {srange})");
                                let sv = get_reals::<T>(&s, b, ns);
                                let what = format!("{name} {m}x{n} range {srange} {left} {right}");
                                close_v(&sv, &want, tol::<T>(m.max(n)) * 4.0 * m0.norm().max(1.0), &what);
                                let um = (left == SINGULAR).then(|| get_mat::<T>(&u, b, m, ns, ldu));
                                let vm = (right == SINGULAR).then(|| {
                                    if notransv {
                                        get_mat::<T>(&v, b, n, ns, ldv)
                                    } else {
                                        get_mat::<T>(&v, b, ns, n, ldv).h()
                                    }
                                });
                                let tl = tol::<T>(m.max(n)) * 4.0 * m0.norm().max(1.0);
                                if let Some(um) = &um {
                                    orthonormal::<T>(um, &what);
                                    // A^H u_i = s_i v_i: |A^H u_i| = s_i
                                    let au = m0.h().mul(um);
                                    for (i, &x) in sv.iter().enumerate() {
                                        let nrm = (0..n).map(|j| au[(j, i)].abs().powi(2)).sum::<f64>().sqrt();
                                        assert!((nrm - x).abs() <= tl, "{what}: |A^H u| {nrm} vs {x}");
                                    }
                                }
                                if let Some(vm) = &vm {
                                    orthonormal::<T>(vm, &what);
                                }
                                if let (Some(um), Some(vm)) = (&um, &vm) {
                                    close(&m0.mul(vm), &um.mul(&M::diag(&sv)), tl, &format!("{what}: A V = U S"));
                                }
                                if ns > 0 && left == SINGULAR {
                                    assert!(get_ints(&ifail, b, ns).iter().all(|&f| f == 0), "{what}: ifail");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

/// gesvd's workspace for `jobs` on an m x n problem, by the size query.
fn gesvd_size(h: H, m: usize, n: usize, left: u32, right: u32) -> usize {
    let k = m.min(n);
    let p = std::ptr::null_mut::<f64>();
    let mut e = 0i32;
    size_query(h, true);
    let st = rs!("rocsolver_dgesvd", (H, u32, u32, i32, i32, *mut f64, i32, *mut f64, *mut f64, i32, *mut f64, i32, *mut f64, u32, *mut i32);
        h, left, right, m as i32, n as i32, p, m as i32, p, p, m as i32, p, if right == ALL { n as i32 } else { k as i32 }, p, 0, &mut e);
    assert!(st == 9 || st == 10, "size query status {st}");
    size_query(h, false)
}

#[test]
fn gesvd_workspace_holds_only_the_vectors_the_jobs_ask_for() {
    let (_g, h) = setup!();
    // 100000 x 10 and its transpose: no max(m, n)^2 buffer for jobs S or N
    for (m, n) in [(100_000, 10), (10, 100_000)] {
        for (l, r) in [(SINGULAR, SINGULAR), (NONE, NONE), (SINGULAR, NONE), (NONE, SINGULAR), (OVERWRITE, NONE)] {
            let size = gesvd_size(h, m, n, l, r);
            assert!(size < 64 << 20, "{m}x{n} jobs {l} {r}: {size} bytes");
        }
    }
    // and the tall-skinny problem computes
    let (m, n) = (20_000, 10);
    let a0 = mats::<f64>(1, m, n, 3).remove(0);
    for (l, r) in [(SINGULAR, SINGULAR), (NONE, SINGULAR), (SINGULAR, NONE)] {
        for (mm, nn, a0) in [(m, n, a0.clone()), (n, m, a0.h())] {
            let k = mm.min(nn);
            let a = dev_mats::<f64>(std::slice::from_ref(&a0), mm);
            let s = Dev::<f64>::zeros(k, 1);
            let u = Dev::<f64>::zeros(mm * k, 1);
            let v = Dev::<f64>::zeros(k * nn, 1);
            let e = dev_reals::<f64>(&[vec![7.0; k]], k);
            let info = dev_info::<i32>(1);
            let st = rs!("rocsolver_dgesvd", (H, u32, u32, i32, i32, *mut f64, i32, *mut f64, *mut f64, i32, *mut f64, i32, *mut f64, u32, *mut i32);
                h, l, r, mm as i32, nn as i32, a.ptr(), mm as i32, s.ptr(), u.ptr(), mm as i32, v.ptr(), k as i32, e.ptr(), 0, info.ptr());
            assert_eq!(st, 0);
            assert_eq!(get_ints(&info, 0, 1)[0], 0);
            // rocSOLVER's E: bdsqr's off-diagonal, converged to zero
            assert!(get_reals::<f64>(&e, 0, k - 1).iter().all(|&x| x == 0.0), "E");
            let sv = get_reals::<f64>(&s, 0, k);
            let um = (l == SINGULAR).then(|| get_mat::<f64>(&u, 0, mm, k, mm));
            let vm = (r == SINGULAR).then(|| get_mat::<f64>(&v, 0, k, nn, k));
            let what = format!("dgesvd {mm}x{nn} jobs {l} {r}");
            close_v(&sv, &svals(&a0), 1e-9 * a0.norm(), &what);
            if let (Some(u), Some(vh)) = (&um, &vm) {
                close(&u.mul(&M::diag(&sv)).mul(vh), &a0, 1e-9 * a0.norm(), &what);
            }
            if let Some(u) = &um {
                orthonormal::<f64>(u, &what);
            }
            if let Some(vh) = &vm {
                orthonormal::<f64>(&vh.h(), &what);
            }
        }
    }
}
