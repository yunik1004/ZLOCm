//! zlocm's rocSOLVER in rocSOLVER's hybrid algorithm mode (rocsolver_set_alg_mode): sterf, steqr, stedc, the
//! syev / syevd / sygv / sygvd drivers, bdsqr and gesvd in both modes against CPU references, with the host paths
//! each call takes (the library's ZLOCM_ROCSOLVER_TEST_HOST_PATHS record) as rocSOLVER takes them: none in GPU
//! mode. One test: the record is the process's. The tests fail without a CUDA device.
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
type R<T> = *mut <T as S>::R;

const RECORD: &str = "ZLOCM_ROCSOLVER_TEST_HOST_PATHS";

/// rocsolver_function and rocsolver_alg_mode values.
const BDSQR: u32 = 401;
const GESVD: u32 = 402;
const SYEV_HEEV: u32 = 405;
const STERF: u32 = 403;
const STEQR: u32 = 404;
const GPU_MODE: u32 = 291;
const HYBRID: u32 = 292;

/// rocblas_evect values.
const ORIGINAL: u32 = 211;
const TRIDIAGONAL: u32 = 212;
const NONE: u32 = 213;

fn set_mode(h: H, func: u32, mode: u32) {
    assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, func, mode), 0);
}

fn record_lines() -> Vec<String> {
    let path = std::env::var_os(RECORD).expect("the record is set");
    std::fs::read_to_string(path).unwrap_or_default().lines().map(String::from).collect()
}

/// Runs f; the host paths it took.
fn host_paths(f: impl FnOnce()) -> Vec<String> {
    let before = record_lines().len();
    f();
    record_lines()[before..].to_vec()
}

fn want(hybrid: bool, path: Option<&str>) -> Vec<String> {
    if hybrid { path.into_iter().map(String::from).collect() } else { vec![] }
}

/// A random unreduced symmetric tridiagonal matrix: (d, e).
fn tri_de(n: usize, rng: &mut Rng) -> (Vec<f64>, Vec<f64>) {
    let d = (0..n).map(|_| rng.f() * 2.0).collect();
    let e = (0..n.saturating_sub(1)).map(|_| 0.3 + 0.7 * rng.f().abs()).collect();
    (d, e)
}

fn sy<T: S>(real: &str) -> String {
    if T::COMPLEX { real.replacen("sy", "he", 1) } else { real.to_string() }
}

fn tridiagonal<T: S>(h: H) {
    let mut rng = Rng(60);
    for hybrid in [true, false] {
        let mode = if hybrid { HYBRID } else { GPU_MODE };
        set_mode(h, STERF, mode);
        set_mode(h, STEQR, mode);
        for n in [1usize, 2, 7, 40] {
            if !T::COMPLEX {
                let (d0, e0) = tri_de(n, &mut rng);
                let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
                let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
                let info = dev_info::<i32>(1);
                let took = host_paths(|| {
                    let st = rs!(format!("rocsolver_{}sterf", T::P), (H, i32, R<T>, R<T>, *mut i32);
                        h, n as i32, d.ptr(), e.ptr(), info.ptr());
                    assert_eq!(st, 0);
                });
                assert_eq!(took, want(hybrid && n > 1, Some("sterf")), "sterf n {n} hybrid {hybrid}");
                assert_eq!(get_ints(&info, 0, 1)[0], 0);
                let what = format!("sterf n {n} hybrid {hybrid}");
                close_v(&get_reals::<T>(&d, 0, n), &eigvals(&tridiag(&d0, &e0)), tol::<T>(n), &what);
            }
            for r in ["steqr", "stedc", "stedcj"] {
                for evect in [NONE, TRIDIAGONAL, ORIGINAL] {
                    let (d0, e0) = tri_de(n, &mut rng);
                    let t = tridiag(&d0, &e0);
                    let q0 = unitary::<T>(n, &mut rng);
                    let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
                    let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
                    let ldc = n + 1;
                    let c = dev_mats::<T>(std::slice::from_ref(&q0), ldc);
                    let info = dev_info::<i32>(1);
                    let name = format!("rocsolver_{}{r} n {n} evect {evect} hybrid {hybrid}", T::P);
                    let took = host_paths(|| {
                        let st = rs!(format!("rocsolver_{}{r}", T::P), (H, u32, i32, R<T>, R<T>, *mut T, i32, *mut i32);
                            h, evect, n as i32, d.ptr(), e.ptr(), c.ptr(), ldc as i32, info.ptr());
                        assert_eq!(st, 0, "{name}");
                    });
                    // rocSOLVER: steqr's host iteration only with vectors; stedc's sterf without them, its steqr
                    // below 16 with them; stedcj never
                    let path = match (r, evect) {
                        ("steqr", NONE) => None,
                        ("steqr", _) => Some("steqr"),
                        ("stedc", NONE) => Some("sterf"),
                        ("stedc", _) if n < 16 => Some("steqr"),
                        _ => None,
                    };
                    assert_eq!(took, want(hybrid && n > 1, path), "{name}: host paths");
                    assert_eq!(get_ints(&info, 0, 1)[0], 0);
                    let w = get_reals::<T>(&d, 0, n);
                    close_v(&w, &eigvals(&t), tol::<T>(n), &format!("{name} eigenvalues"));
                    let got = get_mat::<T>(&c, 0, n, n, ldc);
                    // without vectors C is not referenced, stedcj's included
                    let original = evect == ORIGINAL;
                    match evect {
                        TRIDIAGONAL => eigpairs::<T>(&t, &got, &w, &format!("{name} vectors of T")),
                        _ if original => eigpairs::<T>(&q0.mul(&t).mul(&q0.h()), &got, &w, &format!("{name} vectors")),
                        _ => same::<T>(&got, &q0, &format!("{name} keeps C")),
                    }
                    kept_junk::<T>(&c, 0, n, n, ldc);
                }
            }
        }
    }
    same_iterations::<T>(h);
    set_mode(h, SYEV_HEEV, GPU_MODE);
}

/// The GPU kernels of sterf and steqr run rocSOLVER's run_sterf and run_steqr, as the hybrid mode's host code does:
/// both modes give the same eigenpairs to within a few rounding errors (the GPU contracts products into fused
/// multiply-adds, the host does not), not merely the same eigenpairs up to the solver's accuracy.
fn same_iterations<T: S>(h: H) {
    let mut rng = Rng(61);
    for n in [2usize, 9, 40, 100] {
        let (d0, e0) = tri_de(n, &mut rng);
        let run = |hybrid: bool, evect: u32| {
            let mode = if hybrid { HYBRID } else { GPU_MODE };
            set_mode(h, STERF, mode);
            set_mode(h, STEQR, mode);
            let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
            let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
            let c = dev_mats::<T>(&[M::eye(n)], n);
            let info = dev_info::<i32>(1);
            let st = rs!(format!("rocsolver_{}steqr", T::P), (H, u32, i32, R<T>, R<T>, *mut T, i32, *mut i32);
                h, evect, n as i32, d.ptr(), e.ptr(), c.ptr(), n as i32, info.ptr());
            assert_eq!(st, 0);
            (get_reals::<T>(&d, 0, n), get_mat::<T>(&c, 0, n, n, n))
        };
        for evect in [NONE, TRIDIAGONAL] {
            let (wh, ch) = run(true, evect);
            let (wg, cg) = run(false, evect);
            let what = format!("{}steqr n {n} evect {evect}: GPU and host iterations", T::P);
            close_v(&wg, &wh, 64.0 * T::EPS, &what);
            if evect != NONE {
                // each column up to its sign: in single precision the sign follows rounding-level differences in
                // the rotations' accumulation, the vector itself does not
                let mut ch = ch;
                for j in 0..n {
                    let dot: f64 = (0..n).map(|i| (cg.a[i + j * n].conj() * ch.a[i + j * n]).re).sum();
                    if dot < 0.0 {
                        for i in 0..n {
                            ch.a[i + j * n] = -ch.a[i + j * n];
                        }
                    }
                }
                close(&cg, &ch, 64.0 * T::EPS * n as f64, &what);
            }
        }
    }
    set_mode(h, STERF, GPU_MODE);
    set_mode(h, STEQR, GPU_MODE);
}

/// The generalized eigenvalues (ascending) of (a, b): of B^-1 A for itype 1, else of A B.
fn geig_vals(a: &M, b: &M, itype: u32) -> Vec<f64> {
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
    let mut c = c.add(&c.h());
    for x in c.a.iter_mut() {
        *x = *x * Z::r(0.5);
    }
    eigvals(&c)
}

/// A X = B X W (itype 1), A B X = X W (2), B A X = X W (3), and X^H B X = I (1, 2) or X^H B^-1 X = I (3).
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
    let g = if itype == 223 { x.h().mul(&inverse(b)).mul(x) } else { x.h().mul(b).mul(x) };
    close(&g, &M::eye(x.c), tol::<T>(n) * 50.0 * b.norm().max(1.0), &format!("{what}: normalization"));
}

fn drivers<T: S>(h: H) {
    for hybrid in [true, false] {
        set_mode(h, SYEV_HEEV, if hybrid { HYBRID } else { GPU_MODE });
        for n in [1usize, 5, 40] {
            for upper in [true, false] {
                for evect in [ORIGINAL, NONE] {
                    let uplo = if upper { 121u32 } else { 122 };
                    let mut rng = Rng(61 + n as u64);
                    // syev, syevd, syevdj: rocSOLVER's syev runs sterf / steqr, syevd sterf without vectors and
                    // with them stedc, whose steqr below order 16 runs on the host
                    for r in ["syev", "syevd", "syevdj"] {
                        let m0 = M::hermitian::<T>(n, &mut rng);
                        let lda = n + 1;
                        let a = dev_mats::<T>(std::slice::from_ref(&m0), lda);
                        let d = Dev::<T::R>::zeros(n, 1);
                        let e = Dev::<T::R>::zeros(n, 1);
                        let info = dev_info::<i32>(1);
                        let name = format!(
                            "rocsolver_{}{} n {n} upper {upper} evect {evect} hybrid {hybrid}",
                            T::P,
                            sy::<T>(r)
                        );
                        let fname = format!("rocsolver_{}{}", T::P, sy::<T>(r));
                        let (ni, la) = (n as i32, lda as i32);
                        let took = host_paths(|| {
                            let st = if r == "syevdj" {
                                rs!(fname, (H, u32, u32, i32, *mut T, i32, R<T>, *mut i32);
                                    h, evect, uplo, ni, a.ptr(), la, d.ptr(), info.ptr())
                            } else {
                                rs!(fname, (H, u32, u32, i32, *mut T, i32, R<T>, R<T>, *mut i32);
                                    h, evect, uplo, ni, a.ptr(), la, d.ptr(), e.ptr(), info.ptr())
                            };
                            assert_eq!(st, 0, "{name}");
                        });
                        let path = match (r, evect) {
                            ("syev" | "syevd", NONE) => Some("sterf"),
                            ("syev", _) => Some("steqr"),
                            ("syevd", _) if n < 16 => Some("steqr"),
                            _ => None,
                        };
                        assert_eq!(took, want(hybrid && n > 1, path), "{name}: host paths");
                        assert_eq!(get_ints(&info, 0, 1)[0], 0, "{name} info");
                        let w = get_reals::<T>(&d, 0, n);
                        close_v(&w, &eigvals(&m0), tol::<T>(n) * 4.0, &format!("{name} eigenvalues"));
                        if evect == ORIGINAL {
                            eigpairs::<T>(&m0, &get_mat::<T>(&a, 0, n, n, lda), &w, &format!("{name} vectors"));
                        }
                    }
                    // sygv and sygvd: their syev and syevd
                    for itype in [221u32, 222, 223] {
                        for r in ["sygv", "sygvd"] {
                            let a0 = M::hermitian::<T>(n, &mut rng);
                            let b0 = M::hpd::<T>(n, &mut rng);
                            let (lda, ldb) = (n + 1, n + 2);
                            let a = dev_mats::<T>(std::slice::from_ref(&a0), lda);
                            let b = dev_mats::<T>(std::slice::from_ref(&b0), ldb);
                            let d = Dev::<T::R>::zeros(n, 1);
                            let e = Dev::<T::R>::zeros(n, 1);
                            let info = dev_info::<i32>(1);
                            let fname = format!("rocsolver_{}{}", T::P, sy::<T>(r));
                            let name =
                                format!("{fname} itype {itype} n {n} upper {upper} evect {evect} hybrid {hybrid}");
                            let took = host_paths(|| {
                                let st = rs!(fname, (H, u32, u32, u32, i32, *mut T, i32, *mut T, i32, R<T>, R<T>, *mut i32);
                                    h, itype, evect, uplo, n as i32, a.ptr(), lda as i32, b.ptr(), ldb as i32, d.ptr(), e.ptr(), info.ptr());
                                assert_eq!(st, 0, "{name}");
                            });
                            let path = match (r, evect) {
                                (_, NONE) => Some("sterf"),
                                ("sygv", _) => Some("steqr"),
                                ("sygvd", _) if n < 16 => Some("steqr"),
                                _ => None,
                            };
                            assert_eq!(took, want(hybrid && n > 1, path), "{name}: host paths");
                            assert_eq!(get_ints(&info, 0, 1)[0], 0, "{name} info");
                            let w = get_reals::<T>(&d, 0, n);
                            let scale = a0.norm() * b0.norm().max(inverse(&b0).norm());
                            close_v(&w, &geig_vals(&a0, &b0, itype), tol::<T>(n) * 50.0 * scale.max(1.0), &name);
                            if evect == ORIGINAL {
                                gen_pairs::<T>(&a0, &b0, &get_mat::<T>(&a, 0, n, n, lda), &w, itype, &name);
                            }
                        }
                    }
                }
            }
        }
        // a strided batch: each problem's host iteration in one call; B not positive definite in problem 1
        let (n, batch) = (6usize, 3usize);
        let mut rng = Rng(62);
        let ms: Vec<M> = (0..batch).map(|_| M::hermitian::<T>(n, &mut rng)).collect();
        let mut bs: Vec<M> = (0..batch).map(|_| M::hpd::<T>(n, &mut rng)).collect();
        bs[1][(2, 2)] = Z::r(-100.0);
        for r in ["syev", "sygv"] {
            let a = dev_mats::<T>(&ms, n);
            let b = dev_mats::<T>(&bs, n);
            let d = Dev::<T::R>::zeros(n, batch);
            let e = Dev::<T::R>::zeros(n, batch);
            let info = dev_info::<i32>(batch);
            let fname = format!("rocsolver_{}{}_strided_batched", T::P, sy::<T>(r));
            let (ni, bi) = (n as i32, batch as i32);
            let took = host_paths(|| {
                let st = if r == "syev" {
                    rs!(fname, (H, u32, u32, i32, *mut T, i32, i64, R<T>, i64, R<T>, i64, *mut i32, i32);
                        h, ORIGINAL, 122, ni, a.ptr(), ni, a.stride, d.ptr(), d.stride, e.ptr(), e.stride, info.ptr(), bi)
                } else {
                    rs!(fname, (H, u32, u32, u32, i32, *mut T, i32, i64, *mut T, i32, i64, R<T>, i64, R<T>, i64, *mut i32, i32);
                        h, 221, ORIGINAL, 122, ni, a.ptr(), ni, a.stride, b.ptr(), ni, b.stride, d.ptr(), d.stride, e.ptr(), e.stride, info.ptr(), bi)
                };
                assert_eq!(st, 0, "{fname}");
            });
            assert_eq!(took, want(hybrid, Some("steqr")), "{fname} hybrid {hybrid}: host paths");
            for j in 0..batch {
                let what = format!("{fname} problem {j} hybrid {hybrid}");
                let w = get_reals::<T>(&d, j, n);
                let x = get_mat::<T>(&a, j, n, n, n);
                if r == "syev" {
                    assert_eq!(get_ints(&info, j, 1)[0], 0, "{what}");
                    close_v(&w, &eigvals(&ms[j]), tol::<T>(n) * 4.0, &what);
                    eigpairs::<T>(&ms[j], &x, &w, &what);
                } else if j == 1 {
                    assert_eq!(get_ints(&info, j, 1)[0], n as i64 + 3, "{what}: B not positive definite");
                } else {
                    assert_eq!(get_ints(&info, j, 1)[0], 0, "{what}");
                    gen_pairs::<T>(&ms[j], &bs[j], &x, &w, 221, &what);
                }
            }
        }
    }
    set_mode(h, SYEV_HEEV, GPU_MODE);
}

/// The upper (or lower) bidiagonal matrix of (d, e).
fn bidiag(d: &[f64], e: &[f64], upper: bool) -> M {
    let n = d.len();
    let mut m = M::diag(d);
    for i in 0..n.saturating_sub(1) {
        if upper {
            m[(i, i + 1)] = Z::r(e[i]);
        } else {
            m[(i + 1, i)] = Z::r(e[i]);
        }
    }
    m
}

fn bdsqr<T: S>(h: H) {
    let mut rng = Rng(63);
    for hybrid in [true, false] {
        set_mode(h, BDSQR, if hybrid { HYBRID } else { GPU_MODE });
        for n in [1usize, 2, 5, 30] {
            for upper in [true, false] {
                let (d0, e0) = tri_de(n, &mut rng);
                let b = bidiag(&d0, &e0, upper);
                let v = dev_mats::<T>(&[M::eye(n)], n + 1);
                let u = dev_mats::<T>(&[M::eye(n)], n + 2);
                let c = dev_mats::<T>(&[M::eye(n)], n);
                let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
                let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
                let info = dev_info::<i32>(1);
                let name = format!("rocsolver_{}bdsqr n {n} upper {upper} hybrid {hybrid}", T::P);
                let took = host_paths(|| {
                    let st = rs!(format!("rocsolver_{}bdsqr", T::P),
                        (H, u32, i32, i32, i32, i32, R<T>, R<T>, *mut T, i32, *mut T, i32, *mut T, i32, *mut i32);
                        h, if upper { 121 } else { 122 }, n as i32, n as i32, n as i32, n as i32, d.ptr(), e.ptr(),
                        v.ptr(), n as i32 + 1, u.ptr(), n as i32 + 2, c.ptr(), n as i32, info.ptr());
                    assert_eq!(st, 0);
                });
                assert_eq!(took, want(hybrid && n > 1, Some("bdsqr")), "{name}: host paths");
                assert_eq!(get_ints(&info, 0, 1)[0], 0, "{name}");
                let s = get_reals::<T>(&d, 0, n);
                assert!(s.windows(2).all(|p| p[0] >= p[1]) && s.iter().all(|&x| x >= 0.0), "{name} order");
                close_v(&s, &svals(&b), tol::<T>(n) * 4.0, &name);
                let um = get_mat::<T>(&u, 0, n, n, n + 2);
                let vt = get_mat::<T>(&v, 0, n, n, n + 1);
                orthonormal::<T>(&um, &name);
                orthonormal::<T>(&vt.h(), &name);
                close(&um.mul(&M::diag(&s)).mul(&vt), &b, tol::<T>(n) * 4.0, &format!("{name}: U S V^H"));
                close(&get_mat::<T>(&c, 0, n, n, n), &um.h(), tol::<T>(n) * 4.0, &format!("{name}: C = Q^H"));
                assert!(get_reals::<T>(&e, 0, n - 1).iter().all(|&x| x == 0.0), "{name}: e converged");
            }
        }
        // negative singular values: V^H's rows negated (rocSOLVER and LAPACK), the values sorted descending
        let (d0, e0) = (vec![2.0, -5.0, 1.0, -0.5], vec![0.0; 3]);
        let n = 4;
        let v = dev_mats::<T>(&[M::eye(n)], n);
        let u = dev_mats::<T>(&[M::eye(n)], n);
        let d = dev_reals::<T>(std::slice::from_ref(&d0), n);
        let e = dev_reals::<T>(std::slice::from_ref(&e0), n);
        let info = dev_info::<i32>(1);
        let st = rs!(format!("rocsolver_{}bdsqr", T::P),
            (H, u32, i32, i32, i32, i32, R<T>, R<T>, *mut T, i32, *mut T, i32, *mut T, i32, *mut i32);
            h, 121, 4, 4, 4, 0, d.ptr(), e.ptr(), v.ptr(), 4, u.ptr(), 4, std::ptr::null_mut(), 1, info.ptr());
        assert_eq!(st, 0);
        assert_eq!(get_reals::<T>(&d, 0, n), vec![5.0, 2.0, 1.0, 0.5]);
        let (mut want_u, mut want_vh) = (M::zeros(n, n), M::zeros(n, n));
        for (k, (p, sg)) in [(1usize, -1.0), (0, 1.0), (2, 1.0), (3, -1.0)].into_iter().enumerate() {
            want_u[(p, k)] = Z::r(1.0);
            want_vh[(k, p)] = Z::r(sg);
        }
        same::<T>(&get_mat::<T>(&u, 0, n, n, n), &want_u, "bdsqr U");
        same::<T>(&get_mat::<T>(&v, 0, n, n, n), &want_vh, "bdsqr V^H");
        // a NaN in the input: every d and e NaN, info n (rocSOLVER's bdsqr_init)
        let d = dev_reals::<T>(&[vec![1.0, f64::NAN, 2.0]], 3);
        let e = dev_reals::<T>(&[vec![0.5, 0.5]], 3);
        let info = dev_info::<i32>(1);
        let st = rs!(format!("rocsolver_{}bdsqr", T::P),
            (H, u32, i32, i32, i32, i32, R<T>, R<T>, *mut T, i32, *mut T, i32, *mut T, i32, *mut i32);
            h, 121, 3, 0, 0, 0, d.ptr(), e.ptr(), std::ptr::null_mut(), 1, std::ptr::null_mut(), 1, std::ptr::null_mut(), 1, info.ptr());
        assert_eq!(st, 0);
        assert_eq!(get_ints(&info, 0, 1)[0], 3, "bdsqr NaN info hybrid {hybrid}");
        assert!(get_reals::<T>(&d, 0, 3).iter().chain(&get_reals::<T>(&e, 0, 2)).all(|x| x.is_nan()));
    }
    set_mode(h, BDSQR, GPU_MODE);
}

/// rocblas_svect values.
const ALL: u32 = 191;
const SINGULAR: u32 = 192;
const OVERWRITE: u32 = 193;
const SVNONE: u32 = 194;

fn gesvd<T: S>(h: H) {
    for hybrid in [true, false] {
        // gesvd's mode is bdsqr's
        set_mode(h, GESVD, if hybrid { HYBRID } else { GPU_MODE });
        for (m, n) in [(7usize, 4usize), (4, 7), (5, 5), (1, 3), (3, 1)] {
            let k = m.min(n);
            let mut rng = Rng(64 + (m * 10 + n) as u64);
            for left in [ALL, SINGULAR, OVERWRITE, SVNONE] {
                for right in [ALL, SINGULAR, OVERWRITE, SVNONE] {
                    if left == OVERWRITE && right == OVERWRITE {
                        continue;
                    }
                    let a0 = M::random::<T>(m, n, &mut rng);
                    let lda = m + 1;
                    let a = dev_mats::<T>(std::slice::from_ref(&a0), lda);
                    let ucols = if left == ALL { m } else { k };
                    let vrows = if right == ALL { n } else { k };
                    let (ldu, ldv) = (m + 1, vrows + 1);
                    let u = Dev::<T>::zeros(ldu * ucols, 1);
                    let v = Dev::<T>::zeros(ldv * n, 1);
                    let s = Dev::<T::R>::zeros(k, 1);
                    let e = dev_reals::<T>(&[vec![7.0; k]], k);
                    let info = dev_info::<i32>(1);
                    let name = format!("rocsolver_{}gesvd {m}x{n} jobs {left} {right} hybrid {hybrid}", T::P);
                    let took = host_paths(|| {
                        let st = rs!(format!("rocsolver_{}gesvd", T::P),
                            (H, u32, u32, i32, i32, *mut T, i32, R<T>, *mut T, i32, *mut T, i32, R<T>, u32, *mut i32);
                            h, left, right, m as i32, n as i32, a.ptr(), lda as i32, s.ptr(), u.ptr(), ldu as i32,
                            v.ptr(), ldv as i32, e.ptr(), 0, info.ptr());
                        assert_eq!(st, 0, "{name}");
                    });
                    assert_eq!(took, want(hybrid && k > 1, Some("bdsqr")), "{name}: host paths");
                    assert_eq!(get_ints(&info, 0, 1)[0], 0, "{name}");
                    let sv = get_reals::<T>(&s, 0, k);
                    let tl = tol::<T>(m.max(n)) * 4.0 * a0.norm().max(1.0);
                    close_v(&sv, &svals(&a0), tl, &name);
                    assert!(sv.windows(2).all(|p| p[0] >= p[1]), "{name}: descending");
                    let um = match left {
                        ALL | SINGULAR => Some(get_mat::<T>(&u, 0, m, ucols, ldu)),
                        OVERWRITE => Some(get_mat::<T>(&a, 0, m, k, lda)),
                        _ => None,
                    };
                    let vm = match right {
                        ALL | SINGULAR => Some(get_mat::<T>(&v, 0, vrows, n, ldv)),
                        OVERWRITE => Some(get_mat::<T>(&a, 0, k, n, lda)),
                        _ => None,
                    };
                    if let Some(u) = &um {
                        orthonormal::<T>(u, &format!("{name}: U"));
                    }
                    if let Some(vh) = &vm {
                        orthonormal::<T>(&vh.h(), &format!("{name}: V"));
                    }
                    if let (Some(u), Some(vh)) = (&um, &vm) {
                        let us = u.cols(0, k).mul(&M::diag(&sv));
                        close(&us.mul(&vh.rows(0, k)), &a0, tl, &format!("{name}: U S V^H"));
                    }
                    if hybrid {
                        // rocSOLVER's gesvd leaves bdsqr's off-diagonal in e: zero when it converged
                        let ev = get_reals::<T>(&e, 0, k);
                        assert!(ev[..k - 1].iter().all(|&x| x == 0.0), "{name}: e");
                    }
                }
            }
        }
    }
    set_mode(h, GESVD, GPU_MODE);
}

#[test]
fn hybrid_mode_runs_rocsolvers_host_iterations() {
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("host_paths_{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    // SAFETY: this binary's only test sets it before any call reads it.
    unsafe { std::env::set_var(RECORD, &path) };
    let (_g, h) = setup!();
    each_type!(tridiagonal, h);
    each_type!(drivers, h);
    each_type!(bdsqr, h);
    each_type!(gesvd, h);
    let _ = std::fs::remove_file(&path);
}
