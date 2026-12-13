//! zlocm's rocSOLVER on batches past the unblocked sizes: getrf, getrs, potrf, potrs and geqrf of batches (pointer
//! arrays and strided) run rocSOLVER's blocked algorithms over the whole batch, and syevj takes its blocked Jacobi
//! sweeps past order 58, against CPU references; rocSOLVER's sweep count and info when the sweeps run out; the
//! single-kernel Jacobi sizes and the blocked factorizations of a batch captured into a graph. The tests pass,
//! skipped, without a CUDA device.
#![allow(clippy::needless_range_loop, clippy::type_complexity, clippy::too_many_arguments)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/rocblas_mock.rs"]
mod rocblas;
#[path = "common/rocsolver.rs"]
mod rocsolver;

use rocsolver::*;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};

type H = Handle;
type P = *mut i32;

const BATCHES: [Form; 2] = [Form::Batched, Form::Strided];

/// getrf (pivoted, blocked at these orders), then getrs with A and A^H, on each batch form.
#[test]
fn batched_getrf_and_getrs_block_past_the_unblocked_sizes() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in BATCHES {
            for n in [70usize, 150] {
                let (batch, nrhs, lda) = (form.batch(), 3usize, n + 1);
                let mut rng = Rng(n as u64 + 5);
                let ms: Vec<M> = (0..batch).map(|_| M::random::<T>(n, n, &mut rng)).collect();
                let bs: Vec<M> = (0..batch).map(|_| M::random::<T>(n, nrhs, &mut rng)).collect();
                let a = dev_mats::<T>(&ms, lda);
                let ipiv = dev_ints::<i32>(n, batch, 0);
                let info = dev_info::<i32>(batch);
                let (ni, la, bi) = (n as i32, lda as i32, batch as i32);
                let name = form.name::<T, i32>("getrf");
                let st = if form == Form::Batched {
                    rs!(name, (H, i32, i32, *const *mut T, i32, P, i64, P, i32);
                        h, ni, ni, a.array(), la, ipiv.ptr(), ipiv.stride, info.ptr(), bi)
                } else {
                    rs!(name, (H, i32, i32, *mut T, i32, i64, P, i64, P, i32);
                        h, ni, ni, a.ptr(), la, a.stride, ipiv.ptr(), ipiv.stride, info.ptr(), bi)
                };
                assert_eq!(st, 0, "{name}");
                for b in 0..batch {
                    assert_eq!(get_ints(&info, b, 1)[0], 0, "{name} info");
                    // LAPACK's partial pivoting: the same interchanges and factors as the CPU's
                    let mut lu = ms[b].clone();
                    let (piv, _) = getf2(&mut lu, true);
                    let got: Vec<i64> = get_ints(&ipiv, b, n);
                    assert_eq!(got, piv, "{name} n {n} pivots");
                    close(
                        &get_mat::<T>(&a, b, n, n, lda),
                        &lu,
                        tol::<T>(n) * 10.0 * lu.norm(),
                        &format!("{name} n {n}"),
                    );
                }
                for (trans, op) in [(111u32, "N"), (113, "C")] {
                    let x = dev_mats::<T>(&bs, lda);
                    let name = form.name::<T, i32>("getrs");
                    let st = if form == Form::Batched {
                        rs!(name, (H, u32, i32, i32, *const *mut T, i32, *const i32, i64, *const *mut T, i32, i32);
                            h, trans, ni, nrhs as i32, a.array(), la, ipiv.ptr(), ipiv.stride, x.array(), la, bi)
                    } else {
                        rs!(name, (H, u32, i32, i32, *mut T, i32, i64, *const i32, i64, *mut T, i32, i64, i32);
                            h, trans, ni, nrhs as i32, a.ptr(), la, a.stride, ipiv.ptr(), ipiv.stride, x.ptr(), la,
                            x.stride, bi)
                    };
                    assert_eq!(st, 0, "{name}");
                    for b in 0..batch {
                        let op_a = if op == "N" { ms[b].clone() } else { ms[b].h() };
                        let want = solve(&op_a, &bs[b]);
                        let got = get_mat::<T>(&x, b, n, nrhs, lda);
                        close(&got, &want, tol::<T>(n) * 1e3 * want.norm(), &format!("{name} {op} n {n}"));
                    }
                }
            }
        }
    }
    each_type!(all, h);
}

/// potrf (blocked past POTRF_BLOCKSIZE: 180 single, 127 double) and potrs, both triangles, on each batch form,
/// with the info of a batch member that is not positive definite.
#[test]
fn batched_potrf_and_potrs_block_past_the_unblocked_sizes() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let n = if size_of::<T::R>() == 4 { 200usize } else { 150 };
        for form in BATCHES {
            for (uplo, upper) in [(121u32, true), (122, false)] {
                let (batch, nrhs, lda) = (form.batch(), 2usize, n + 2);
                let mut rng = Rng(n as u64 + uplo as u64);
                let mut ms: Vec<M> = (0..batch).map(|_| M::hpd::<T>(n, &mut rng)).collect();
                // the last member loses definiteness at its 141st leading minor
                let bad = 140;
                ms[batch - 1][(bad, bad)] = Z::r(-1e4);
                let bs: Vec<M> = (0..batch).map(|_| M::random::<T>(n, nrhs, &mut rng)).collect();
                let a = dev_mats::<T>(&ms, lda);
                let x = dev_mats::<T>(&bs, lda);
                let info = dev_info::<i32>(batch);
                let (ni, la, bi) = (n as i32, lda as i32, batch as i32);
                let name = form.name::<T, i32>("potrf");
                let st = if form == Form::Batched {
                    rs!(name, (H, u32, i32, *const *mut T, i32, P, i32); h, uplo, ni, a.array(), la, info.ptr(), bi)
                } else {
                    rs!(name, (H, u32, i32, *mut T, i32, i64, P, i32);
                        h, uplo, ni, a.ptr(), la, a.stride, info.ptr(), bi)
                };
                assert_eq!(st, 0, "{name}");
                assert_eq!(get_ints(&info, batch - 1, 1)[0], bad as i64 + 1, "{name} info of the indefinite member");
                let name_s = form.name::<T, i32>("potrs");
                let st = if form == Form::Batched {
                    rs!(name_s, (H, u32, i32, i32, *const *mut T, i32, *const *mut T, i32, i32);
                        h, uplo, ni, nrhs as i32, a.array(), la, x.array(), la, bi)
                } else {
                    rs!(name_s, (H, u32, i32, i32, *mut T, i32, i64, *mut T, i32, i64, i32);
                        h, uplo, ni, nrhs as i32, a.ptr(), la, a.stride, x.ptr(), la, x.stride, bi)
                };
                assert_eq!(st, 0, "{name_s}");
                for b in 0..batch - 1 {
                    assert_eq!(get_ints(&info, b, 1)[0], 0, "{name} info");
                    let f = get_mat::<T>(&a, b, n, n, lda).tri(upper, false);
                    let ff = if upper { f.h().mul(&f) } else { f.mul(&f.h()) };
                    close(&ff, &ms[b], tol::<T>(n) * 10.0 * ms[b].norm(), &format!("{name} n {n} {uplo}"));
                    let want = solve(&ms[b], &bs[b]);
                    let got = get_mat::<T>(&x, b, n, nrhs, lda);
                    close(&got, &want, tol::<T>(n) * 1e3 * want.norm(), &format!("{name_s} n {n} {uplo}"));
                }
            }
        }
    }
    each_type!(all, h);
}

/// geqrf past its unblocked sizes (both dimensions above 128): R^H R = A^H A, and LAPACK's tau (|tau - 1| = 1 for a
/// real-diagonal reflector, real part in [1, 2]).
#[test]
fn batched_geqrf_blocks_past_the_unblocked_sizes() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        for form in BATCHES {
            for (m, n) in [(150usize, 140usize), (140, 200)] {
                let (batch, lda) = (form.batch(), m + 1);
                let k = m.min(n);
                let mut rng = Rng((m * n) as u64);
                let ms: Vec<M> = (0..batch).map(|_| M::random::<T>(m, n, &mut rng)).collect();
                let a = dev_mats::<T>(&ms, lda);
                let tau = Dev::<T>::zeros(k, batch);
                let (mi, ni, la, bi) = (m as i32, n as i32, lda as i32, batch as i32);
                let name = form.name::<T, i32>("geqrf");
                let st = if form == Form::Batched {
                    rs!(name, (H, i32, i32, *const *mut T, i32, *mut T, i64, i32);
                        h, mi, ni, a.array(), la, tau.ptr(), tau.stride, bi)
                } else {
                    rs!(name, (H, i32, i32, *mut T, i32, i64, *mut T, i64, i32);
                        h, mi, ni, a.ptr(), la, a.stride, tau.ptr(), tau.stride, bi)
                };
                assert_eq!(st, 0, "{name}");
                for b in 0..batch {
                    // R^H R = A^H A (Q unitary) for the leading k columns, and LAPACK's tau of a nonzero column
                    let r = get_mat::<T>(&a, b, m, n, lda).rows(0, k).tri(true, false).cols(0, k);
                    let ak = ms[b].cols(0, k);
                    let ata = ak.h().mul(&ak);
                    close(&r.h().mul(&r), &ata, tol::<T>(m) * 10.0 * ata.norm(), &format!("{name} {m}x{n}"));
                    let t = get_vec::<T>(&tau, b, k);
                    // a reflector of order 1 (the last of a wide matrix) with a real diagonal is the identity: tau 0
                    let last = if m <= n { k - 1 } else { k };
                    assert!(
                        t[..last].iter().all(|t| t.re >= 1.0 && t.re <= 2.0 && (t.re - 1.0).hypot(t.im) <= 1.0 + 1e-3),
                        "{name} {m}x{n} tau"
                    );
                }
            }
        }
    }
    each_type!(all, h);
}

/// syevj on each side of SYEVJ_BLOCKED_SWITCH (58): rocSOLVER's residual (the off-diagonal Frobenius norm),
/// sweeps and info, and with one sweep allowed, n_sweeps = max_sweeps and info 1 from the blocked sweeps, info 0
/// from the single kernel (whose test `sweeps <= max_sweeps` always holds).
#[test]
fn syevj_runs_rocsolvers_small_and_blocked_jacobi() {
    let (_g, h) = setup!();
    fn all<T: S>(h: H) {
        let real = if T::COMPLEX { "heevj" } else { "syevj" };
        for n in [20usize, 100] {
            for (uplo, max_sweeps) in [(121u32, 100i32), (122, 100), (121, 1)] {
                let (form, lda) = (Form::Strided, n + 3);
                let batch = form.batch();
                let mut rng = Rng(n as u64 + 11);
                let ms: Vec<M> = (0..batch).map(|_| M::hermitian::<T>(n, &mut rng)).collect();
                let a = dev_mats::<T>(&ms, lda);
                let w = Dev::<T::R>::zeros(n, batch);
                let resid = Dev::<T::R>::packed(&vec![T::R::default(); batch], 1, batch);
                let (sweeps, info) = (dev_info::<i32>(batch), dev_info::<i32>(batch));
                let name = form.name::<T, i32>(real);
                type R<T> = *mut <T as S>::R;
                let st = rs!(name, (H, u32, u32, u32, i32, *mut T, i32, i64, T::R, R<T>, i32, P, R<T>, i64, P, i32);
                    h, 252, 211, uplo, n as i32, a.ptr(), lda as i32, a.stride, <T::R as S>::from(Z::r(0.0)),
                    resid.ptr(), max_sweeps, sweeps.ptr(), w.ptr(), w.stride, info.ptr(), batch as i32);
                assert_eq!(st, 0, "{name}");
                for b in 0..batch {
                    let (s, inf) = (get_ints(&sweeps, b, 1)[0], get_ints(&info, b, 1)[0]);
                    let res: f64 = get_reals::<T>(&resid, b, 1)[0];
                    if max_sweeps == 1 {
                        // the single kernel's loop stops at max_sweeps and reports success: rocSOLVER's info 0
                        let want = if n <= 58 { (1, 0) } else { (1, 1) };
                        assert_eq!((s, inf), want, "{name} n {n}: sweeps and info when the sweeps run out");
                        assert!(res > T::EPS * ms[b].norm(), "{name} n {n} residual {res}");
                        continue;
                    }
                    assert_eq!(inf, 0, "{name} n {n} info");
                    assert!((1..=15).contains(&s), "{name} n {n} sweeps {s}");
                    assert!(res <= T::EPS * 10.0 * ms[b].norm() * n as f64, "{name} n {n} residual {res}");
                    let got = get_reals::<T>(&w, b, n);
                    close_v(&got, &eigvals(&ms[b]), tol::<T>(n) * 4.0, &format!("{name} n {n} eigenvalues"));
                    eigpairs::<T>(&ms[b], &get_mat::<T>(&a, b, n, n, lda), &got, &format!("{name} n {n} vectors"));
                }
            }
        }
    }
    each_type!(all, h);
}

/// Batches of blocked getrf / potrf / geqrf and the single-kernel syevj / gesvdj sizes capture into a graph whose
/// replay computes them.
#[test]
fn blocked_batches_and_small_jacobi_capture_into_a_graph() {
    let (_g, h) = setup!();
    let d = driver().unwrap();
    let mut s = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut s, 1) }, CUDA_SUCCESS);
    assert_eq!(unsafe { rocblas::rocblas_set_stream(h, s) }, 0);
    type R = *mut f64;
    let (n, batch, nj) = (150usize, 2usize, 40usize);
    let (ni, bi, nji) = (n as i32, batch as i32, nj as i32);
    let mut rng = Rng(9);
    let gm: Vec<M> = (0..batch).map(|_| M::random::<f64>(n, n, &mut rng)).collect();
    let pm: Vec<M> = (0..batch).map(|_| M::hpd::<f64>(n, &mut rng)).collect();
    let jm: Vec<M> = (0..batch).map(|_| M::hermitian::<f64>(nj, &mut rng)).collect();
    let sm: Vec<M> = (0..batch).map(|_| M::random::<f64>(nj + 5, nj, &mut rng)).collect();
    let (ga, pa, qa) = (dev_mats::<f64>(&gm, n), dev_mats::<f64>(&pm, n), dev_mats::<f64>(&gm, n));
    let ipiv = dev_ints::<i32>(n, batch, 0);
    let (g_info, p_info) = (dev_info::<i32>(batch), dev_info::<i32>(batch));
    let tau = Dev::<f64>::zeros(n, batch);
    let ja = dev_mats::<f64>(&jm, nj);
    let jw = Dev::<f64>::zeros(nj, batch);
    let (jres, jsw, jinfo) =
        (Dev::<f64>::packed(&vec![0.0; batch], 1, batch), dev_info::<i32>(batch), dev_info::<i32>(batch));
    let sa = dev_mats::<f64>(&sm, nj + 5);
    let (ss, su, sv) =
        (Dev::<f64>::zeros(nj, batch), Dev::<f64>::zeros((nj + 5) * nj, batch), Dev::<f64>::zeros(nj * nj, batch));
    let (sres, ssw, sinfo) =
        (Dev::<f64>::packed(&vec![0.0; batch], 1, batch), dev_info::<i32>(batch), dev_info::<i32>(batch));
    // this thread's cuBLAS handle, made outside the capture (making it would invalidate one)
    let warm = dev_mats::<f64>(&pm, n);
    let warm_info = dev_info::<i32>(batch);
    assert_eq!(
        rs!("rocsolver_dpotrf_strided_batched", (H, u32, i32, R, i32, i64, P, i32);
            h, 122, ni, warm.ptr(), ni, warm.stride, warm_info.ptr(), bi),
        0
    );
    sync();

    assert_eq!(unsafe { (d.cuStreamBeginCapture_v2)(s, 1) }, CUDA_SUCCESS);
    let statuses = [
        rs!("rocsolver_dgetrf_batched", (H, i32, i32, *const R, i32, P, i64, P, i32);
            h, ni, ni, ga.array(), ni, ipiv.ptr(), ipiv.stride, g_info.ptr(), bi),
        rs!("rocsolver_dpotrf_strided_batched", (H, u32, i32, R, i32, i64, P, i32);
            h, 122, ni, pa.ptr(), ni, pa.stride, p_info.ptr(), bi),
        rs!("rocsolver_dgeqrf_batched", (H, i32, i32, *const R, i32, R, i64, i32);
            h, ni, ni, qa.array(), ni, tau.ptr(), tau.stride, bi),
        rs!("rocsolver_dsyevj_strided_batched",
            (H, u32, u32, u32, i32, R, i32, i64, f64, R, i32, P, R, i64, P, i32);
            h, 252, 211, 121, nji, ja.ptr(), nji, ja.stride, 0.0, jres.ptr(), 100, jsw.ptr(), jw.ptr(), jw.stride,
            jinfo.ptr(), bi),
        rs!("rocsolver_dgesvdj_strided_batched",
            (H, u32, u32, i32, i32, R, i32, i64, f64, R, i32, P, R, i64, R, i32, i64, R, i32, i64, P, i32);
            h, 192, 192, nji + 5, nji, sa.ptr(), nji + 5, sa.stride, 0.0, sres.ptr(), 100, ssw.ptr(), ss.ptr(),
            ss.stride, su.ptr(), nji + 5, su.stride, sv.ptr(), nji, sv.stride, sinfo.ptr(), bi),
    ];
    let mut graph = null_mut();
    assert_eq!(unsafe { (d.cuStreamEndCapture)(s, &mut graph) }, CUDA_SUCCESS, "the capture stays valid");
    assert_eq!(statuses, [0; 5], "getrf, potrf, geqrf, syevj, gesvdj");
    let mut exec = null_mut();
    unsafe {
        assert_eq!((d.cuGraphInstantiateWithFlags)(&mut exec, graph, 0), CUDA_SUCCESS);
        assert_eq!((d.cuGraphLaunch)(exec, s), CUDA_SUCCESS);
        assert_eq!((d.cuStreamSynchronize)(s), CUDA_SUCCESS);
    }
    let tl = tol::<f64>(n) * 10.0;
    for b in 0..batch {
        assert_eq!((get_ints(&g_info, b, 1)[0], get_ints(&p_info, b, 1)[0]), (0, 0));
        let mut lu = gm[b].clone();
        getf2(&mut lu, true);
        close(&get_mat::<f64>(&ga, b, n, n, n), &lu, tl * lu.norm(), "getrf");
        let l = get_mat::<f64>(&pa, b, n, n, n).tri(false, false);
        close(&l.mul(&l.h()), &pm[b], tl * pm[b].norm(), "potrf");
        let r = get_mat::<f64>(&qa, b, n, n, n).tri(true, false);
        let ata = gm[b].h().mul(&gm[b]);
        close(&r.h().mul(&r), &ata, tl * ata.norm(), "geqrf: R^T R = A^T A");
        assert_eq!(get_ints(&jinfo, b, 1)[0], 0);
        let w = get_reals::<f64>(&jw, b, nj);
        close_v(&w, &eigvals(&jm[b]), tl, "syevj");
        eigpairs::<f64>(&jm[b], &get_mat::<f64>(&ja, b, nj, nj, nj), &w, "syevj vectors");
        assert_eq!(get_ints(&sinfo, b, 1)[0], 0);
        let sv_ = get_reals::<f64>(&ss, b, nj);
        close_v(&sv_, &svals(&sm[b]), tl * sm[b].norm(), "gesvdj");
        let (u, vh) = (get_mat::<f64>(&su, b, nj + 5, nj, nj + 5), get_mat::<f64>(&sv, b, nj, nj, nj));
        close(&u.mul(&M::diag(&sv_)).mul(&vh), &sm[b], tl * sm[b].norm(), "gesvdj: U S V^T");
    }
    unsafe {
        assert_eq!((d.cuGraphExecDestroy)(exec), CUDA_SUCCESS);
        assert_eq!((d.cuGraphDestroy)(graph), CUDA_SUCCESS);
        assert_eq!(rocblas::rocblas_set_stream(h, null_mut()), 0);
        assert_eq!((d.cuStreamDestroy_v2)(s), CUDA_SUCCESS);
    }
}
