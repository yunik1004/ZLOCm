//! zlocm's rocSOLVER: its untyped functions (handles and streams, host-device copies, the version, logging, algorithm
//! modes, refactorization info), the sparse refactorization routines (csrrf_*), argument checking and the device
//! memory size query, and the export table. The GPU tests pass, skipped, without a CUDA device.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/rocblas_mock.rs"]
mod rocblas;
#[path = "common/rocsolver.rs"]
mod rocsolver;

use rocsolver::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

type H = Handle;

#[test]
fn every_exported_function_has_an_entry_point() {
    let names: Vec<&str> = include_str!("../../crates/zlocm-rocsolver/exports-rocsolver.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .collect();
    assert_eq!(names.len(), 965);
    for n in names {
        assert!(zlocm_rocsolver::entry_point(n).is_some(), "{n}");
    }
    assert!(zlocm_rocsolver::entry_point("rocsolver_not_a_function").is_none());
}

#[test]
fn handles_streams_and_host_device_copies_go_through_rocblas() {
    let (_g, h) = setup!();
    let mut s: *mut c_void = null_mut();
    assert_eq!(rs!("rocsolver_get_stream", (H, *mut *mut c_void); h, &mut s), 0);
    assert!(s.is_null());
    let fake = 0x1234usize as *mut c_void;
    assert_eq!(rs!("rocsolver_set_stream", (H, *mut c_void); h, fake), 0);
    assert_eq!(rs!("rocsolver_get_stream", (H, *mut *mut c_void); h, &mut s), 0);
    assert_eq!(s, fake);
    assert_eq!(rs!("rocsolver_set_stream", (H, *mut c_void); h, null_mut()), 0);
    // vectors and matrices
    let x: Vec<f64> = (0..12).map(|i| i as f64).collect();
    let d = Dev::<f64>::zeros(12, 1);
    assert_eq!(
        rs!("rocsolver_set_vector", (i32, i32, *const c_void, i32, *mut c_void, i32); 6, 8, x.as_ptr().cast(), 2, d.ptr().cast(), 1),
        0
    );
    let mut back = vec![0.0f64; 6];
    assert_eq!(
        rs!("rocsolver_get_vector", (i32, i32, *const c_void, i32, *mut c_void, i32); 6, 8, d.ptr().cast(), 1, back.as_mut_ptr().cast(), 1),
        0
    );
    assert_eq!(back, vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
    assert_eq!(
        rs!("rocsolver_set_matrix", (i32, i32, i32, *const c_void, i32, *mut c_void, i32); 2, 3, 8, x.as_ptr().cast(), 4, d.ptr().cast(), 2),
        0
    );
    let mut m = vec![-1.0f64; 9];
    assert_eq!(
        rs!("rocsolver_get_matrix", (i32, i32, i32, *const c_void, i32, *mut c_void, i32); 2, 3, 8, d.ptr().cast(), 2, m.as_mut_ptr().cast(), 3),
        0
    );
    assert_eq!(m, vec![0.0, 1.0, -1.0, 4.0, 5.0, -1.0, 8.0, 9.0, -1.0]);
    // a second handle, destroyed
    let mut h2: H = null_mut();
    assert_eq!(rs!("rocsolver_create_handle", (*mut H); &mut h2), 0);
    assert!(!h2.is_null());
    assert_eq!(rs!("rocsolver_destroy_handle", (H); h2), 0);
}

#[test]
fn the_version_string_is_rocsolvers() {
    let mut len = 0usize;
    assert_eq!(rs!("rocsolver_get_version_string_size", (*mut usize); &mut len), 0);
    let mut buf = vec![0u8; len];
    assert_eq!(rs!("rocsolver_get_version_string", (*mut u8, usize); buf.as_mut_ptr(), len), 0);
    assert_eq!(buf.last(), Some(&0));
    let v = std::str::from_utf8(&buf[..len - 1]).unwrap();
    assert_eq!(v, "3.32.0.dabb6df2b9");
    assert_eq!(v.split('.').count(), 4);
    assert_eq!(rs!("rocsolver_get_version_string", (*mut u8, usize); buf.as_mut_ptr(), len - 1), 4);
    assert_eq!(rs!("rocsolver_get_version_string", (*mut u8, usize); null_mut(), len), 3);
    assert_eq!(rs!("rocsolver_get_version_string_size", (*mut usize); null_mut()), 3);
}

#[test]
fn algorithm_modes_are_kept_per_handle() {
    let (_g, h) = setup!();
    let get = |f: u32| {
        let mut m = 0u32;
        assert_eq!(rs!("rocsolver_get_alg_mode", (H, u32, *mut u32); h, f, &mut m), 0);
        m
    };
    // bdsqr 401, gesvd 402, sterf 403, steqr 404, syev_heev 405; gpu 291, hybrid 292, mixed 293
    for f in 401..=405 {
        assert_eq!(get(f), 291);
    }
    assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, 402, 292), 0);
    assert_eq!((get(401), get(402)), (292, 292));
    assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, 403, 292), 0);
    assert_eq!(get(405), 293);
    assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, 405, 291), 0);
    assert_eq!((get(403), get(404), get(405)), (291, 291, 291));
    assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, 402, 291), 0);
    assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, 999, 291), 11);
    assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, 401, 293), 11);
    assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); null_mut(), 401, 291), 1);
    assert_eq!(rs!("rocsolver_get_alg_mode", (H, u32, *mut u32); h, 401, null_mut()), 3);
}

#[test]
fn the_logger_traces_and_profiles_calls() {
    let (_g, h) = setup!();
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let (trace, profile) = (dir.join("rocsolver-trace.log"), dir.join("rocsolver-profile.log"));
    // SAFETY: the tests of this binary read no environment variables while this one sets them.
    unsafe {
        std::env::set_var("ROCSOLVER_LAYER", "5");
        std::env::set_var("ROCSOLVER_LOG_TRACE_PATH", &trace);
        std::env::set_var("ROCSOLVER_LOG_PROFILE_PATH", &profile);
    }
    assert_eq!(rs!("rocsolver_log_begin", ();), 0);
    assert_eq!(rs!("rocsolver_log_begin", ();), 6);
    let a = dev_mats::<f64>(&[M::eye(3)], 3);
    let info = dev_info::<i32>(1);
    assert_eq!(rs!("rocsolver_dpotrf", (H, u32, i32, *mut f64, i32, *mut i32); h, 122, 3, a.ptr(), 3, info.ptr()), 0);
    assert_eq!(rs!("rocsolver_log_write_profile", ();), 0);
    assert_eq!(rs!("rocsolver_log_flush_profile", ();), 0);
    assert_eq!(rs!("rocsolver_log_set_max_levels", (i32); 0), 11);
    assert_eq!(rs!("rocsolver_log_set_max_levels", (i32); 2), 0);
    assert_eq!(rs!("rocsolver_log_set_layer_mode", (u32); 1), 0);
    assert_eq!(rs!("rocsolver_log_restore_defaults", ();), 0);
    assert_eq!(rs!("rocsolver_log_end", ();), 0);
    assert_eq!(rs!("rocsolver_log_end", ();), 6);
    assert_eq!(rs!("rocsolver_log_write_profile", ();), 6);
    unsafe {
        std::env::remove_var("ROCSOLVER_LAYER");
        std::env::remove_var("ROCSOLVER_LOG_TRACE_PATH");
        std::env::remove_var("ROCSOLVER_LOG_PROFILE_PATH");
    }
    let t = std::fs::read_to_string(&trace).unwrap();
    assert!(t.lines().any(|l| l == "rocsolver_dpotrf"), "trace: {t}");
    let p = std::fs::read_to_string(&profile).unwrap();
    assert!(p.contains("rocsolver_dpotrf: Calls: 1,"), "profile: {p}");
}

#[test]
fn arguments_are_checked_in_rocsolvers_order() {
    let (_g, h) = setup!();
    let a = dev_mats::<f32>(&[M::eye(4)], 4);
    let info = dev_info::<i32>(1);
    type F = (H, u32, i32, *mut f32, i32, *mut i32);
    let potrf = |h: H, uplo: u32, n: i32, a: *mut f32, lda: i32, info: *mut i32| rs!("rocsolver_spotrf", (H, u32, i32, *mut f32, i32, *mut i32); h, uplo, n, a, lda, info);
    let _: Option<F> = None;
    assert_eq!(potrf(null_mut(), 122, 4, a.ptr(), 4, info.ptr()), 1, "invalid handle");
    assert_eq!(potrf(h, 999, -1, null_mut(), 4, info.ptr()), 11, "invalid value before sizes and pointers");
    assert_eq!(potrf(h, 122, -1, null_mut(), 4, info.ptr()), 4, "invalid size before pointers");
    assert_eq!(potrf(h, 122, 4, a.ptr(), 3, info.ptr()), 4, "lda < n");
    assert_eq!(potrf(h, 122, 4, null_mut(), 4, info.ptr()), 3, "null A");
    assert_eq!(potrf(h, 122, 0, null_mut(), 1, info.ptr()), 0, "empty problem");
    assert_eq!(get_ints(&info, 0, 1)[0], 0);
    // a batch count < 0
    assert_eq!(
        rs!("rocsolver_spotrf_strided_batched", (H, u32, i32, *mut f32, i32, i64, *mut i32, i32);
        h, 122, 4, a.ptr(), 4, 16, info.ptr(), -1),
        4
    );
}

#[test]
fn the_device_memory_size_query_returns_sizes_without_computing() {
    let (_g, h) = setup!();
    let mut rng = Rng(60);
    let m0 = M::random::<f64>(40, 40, &mut rng);
    let a = dev_mats::<f64>(std::slice::from_ref(&m0), 40);
    let ipiv = dev_ints::<i32>(40, 1, 0);
    let info = dev_info::<i32>(1);
    let getrf = || rs!("rocsolver_dgetrf", (H, i32, i32, *mut f64, i32, *mut i32, *mut i32); h, 40, 40, a.ptr(), 40, ipiv.ptr(), info.ptr());
    size_query(h, true);
    let first = getrf();
    let again = getrf();
    let size = size_query(h, false);
    // 9: rocblas_status_size_increased, 10: size_unchanged
    assert_eq!((first, again), (9, 10));
    assert!(size > 0);
    same::<f64>(&get_mat::<f64>(&a, 0, 40, 40, 40), &m0, "the query computes nothing");
    assert_eq!(get_ints(&info, 0, 1)[0], -77);
    assert_eq!(getrf(), 0);
    assert_eq!(get_ints(&info, 0, 1)[0], 0);
}

// ---------------------------------------------------------------------------------------------------------------
// Sparse refactorization

/// A CSR matrix: row pointers, column indices (sorted), values.
struct Csr {
    ptr: Vec<i32>,
    ind: Vec<i32>,
    val: Vec<f64>,
}

impl Csr {
    /// The entries of the n x n `m` on `pattern`.
    fn of(m: &M, pattern: &dyn Fn(usize, usize) -> bool) -> Csr {
        let n = m.r;
        let mut c = Csr { ptr: vec![0], ind: vec![], val: vec![] };
        for i in 0..n {
            for j in 0..n {
                if pattern(i, j) {
                    c.ind.push(j as i32);
                    c.val.push(m[(i, j)].re);
                }
            }
            c.ptr.push(c.ind.len() as i32);
        }
        c
    }
    fn nnz(&self) -> i32 {
        self.ind.len() as i32
    }
    fn dev<T: S>(&self) -> (Dev<i32>, Dev<i32>, Dev<T>) {
        let v: Vec<T> = self.val.iter().map(|&x| T::from(Z::r(x))).collect();
        (
            Dev::packed(&self.ptr, self.ptr.len(), 1),
            Dev::packed(&self.ind, self.ind.len().max(1), 1),
            Dev::packed(&v, v.len().max(1), 1),
        )
    }
}

/// A random sparse n x n matrix (about a third of the entries) with a dominant diagonal, its pattern, and two
/// permutations.
fn sparse(n: usize, rng: &mut Rng, symmetric: bool) -> (M, Vec<Vec<bool>>, Vec<usize>, Vec<usize>) {
    let mut a = M::zeros(n, n);
    let mut pat = vec![vec![false; n]; n];
    for i in 0..n {
        for j in 0..n {
            if (i == j || rng.f() > 0.4) && (!symmetric || j <= i) {
                let v = if i == j { n as f64 + 2.0 } else { rng.f() };
                a[(i, j)] = Z::r(v);
                pat[i][j] = true;
                if symmetric {
                    a[(j, i)] = Z::r(v);
                    pat[j][i] = true;
                }
            }
        }
    }
    let perm = |rng: &mut Rng| {
        let mut p: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = ((rng.f() + 1.0) * 0.5 * (i + 1) as f64) as usize % (i + 1);
            p.swap(i, j);
        }
        p
    };
    let (p, q) = (perm(rng), perm(rng));
    (a, pat, p, q)
}

/// The fill pattern of the elimination of a matrix with pattern `pat` (lower and upper, no pivoting).
fn fill(mut pat: Vec<Vec<bool>>) -> Vec<Vec<bool>> {
    let n = pat.len();
    for k in 0..n {
        for i in k + 1..n {
            if pat[i][k] {
                for j in k + 1..n {
                    if pat[k][j] {
                        pat[i][j] = true;
                    }
                }
            }
        }
    }
    pat
}

/// rocsolver_create_rfinfo on h, in `mode` (271 LU, 272 Cholesky).
fn rfinfo(h: H, mode: u32) -> *mut c_void {
    let mut r: *mut c_void = null_mut();
    assert_eq!(rs!("rocsolver_create_rfinfo", (*mut *mut c_void, H); &mut r, h), 0);
    let mut m = 0u32;
    assert_eq!(rs!("rocsolver_get_rfinfo_mode", (*mut c_void, *mut u32); r, &mut m), 0);
    assert_eq!(m, 271);
    assert_eq!(rs!("rocsolver_set_rfinfo_mode", (*mut c_void, u32); r, mode), 0);
    assert_eq!(rs!("rocsolver_get_rfinfo_mode", (*mut c_void, *mut u32); r, &mut m), 0);
    assert_eq!(m, mode);
    r
}

#[test]
fn rfinfo_objects_hold_their_mode() {
    let (_g, h) = setup!();
    let r = rfinfo(h, 272);
    assert_eq!(rs!("rocsolver_set_rfinfo_mode", (*mut c_void, u32); r, 999), 11);
    assert_eq!(rs!("rocsolver_set_rfinfo_mode", (*mut c_void, u32); null_mut(), 271), 3);
    assert_eq!(rs!("rocsolver_create_rfinfo", (*mut *mut c_void, H); null_mut(), h), 3);
    assert_eq!(rs!("rocsolver_create_rfinfo", (*mut *mut c_void, H); &mut null_mut(), null_mut()), 1);
    assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
    assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); null_mut()), 3);
}

#[test]
fn csrrf_refactorizes_lu_and_solves() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        let mut rng = Rng(61);
        for n in [1usize, 9, 24] {
            let (a, apat, p, _) = sparse(n, &mut rng, false);
            // P A Q': row i is A's row p[i], column j A's column q[j]; Q = P keeps the dominant diagonal on it, which
            // the refactorization (without pivoting) needs
            let q = p.clone();
            let mut paq = M::zeros(n, n);
            let mut pat = vec![vec![false; n]; n];
            for i in 0..n {
                for j in 0..n {
                    paq[(i, j)] = a[(p[i], q[j])];
                    pat[i][j] = apat[p[i]][q[j]];
                }
            }
            let tpat = fill(pat);
            let mut lu = paq.clone();
            getf2(&mut lu, false);
            let am = Csr::of(&a, &|i, j| apat[i][j]);
            let want_t = Csr::of(&lu, &|i, j| tpat[i][j]);
            let (pa, ia, va) = am.dev::<T>();
            // T's values start as junk
            let junk = Csr { val: vec![5.0; want_t.val.len()], ptr: want_t.ptr.clone(), ind: want_t.ind.clone() };
            let (pt, it, vt) = junk.dev::<T>();
            let pp: Vec<i32> = p.iter().map(|&x| x as i32).collect();
            let qq: Vec<i32> = q.iter().map(|&x| x as i32).collect();
            let (dp, dq) = (Dev::packed(&pp, n, 1), Dev::packed(&qq, n, 1));
            let nrhs = 2i32;
            let ldb = n + 1;
            let b0 = M::random::<T>(n, nrhs as usize, &mut rng);
            let b = dev_mats::<T>(std::slice::from_ref(&b0), ldb);
            let r = rfinfo(h, 271);
            let pre = T::P;
            type P = *mut i32;
            // before the analysis, the refactorization fails
            let refact = || {
                rs!(format!("rocsolver_{pre}csrrf_refactlu"), (H, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, P, *mut c_void);
                h, n as i32, am.nnz(), pa.ptr(), ia.ptr(), va.ptr(), want_t.nnz(), pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dq.ptr(), r)
            };
            assert_eq!(refact(), 6, "refactlu before the analysis");
            assert_eq!(
                rs!(format!("rocsolver_{pre}csrrf_analysis"), (H, i32, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, P, *mut T, i32, *mut c_void);
                h, n as i32, nrhs, am.nnz(), pa.ptr(), ia.ptr(), va.ptr(), want_t.nnz(), pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dq.ptr(), b.ptr(), ldb as i32, r),
                0
            );
            assert_eq!(refact(), 0);
            let got: Vec<f64> = vt.get(0)[..want_t.val.len()].iter().map(|x| x.to().re).collect();
            close_v(&got, &want_t.val, tol::<T>(n) * 4.0, &format!("{pre}csrrf_refactlu n {n}"));
            assert_eq!(
                rs!(format!("rocsolver_{pre}csrrf_solve"), (H, i32, i32, i32, P, P, *mut T, P, P, *mut T, i32, *mut c_void);
                h, n as i32, nrhs, want_t.nnz(), pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dq.ptr(), b.ptr(), ldb as i32, r),
                0
            );
            let x = get_mat::<T>(&b, 0, n, nrhs as usize, ldb);
            close(&a.mul(&x), &b0, tol::<T>(n) * 10.0, &format!("{pre}csrrf_solve n {n}"));
            kept_junk::<T>(&b, 0, n, nrhs as usize, ldb);
            // Cholesky-mode refactorization on an LU analysis fails
            assert_eq!(
                rs!(format!("rocsolver_{pre}csrrf_refactchol"), (H, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, *mut c_void);
                h, n as i32, am.nnz(), pa.ptr(), ia.ptr(), va.ptr(), want_t.nnz(), pt.ptr(), it.ptr(), vt.ptr(), dq.ptr(), r),
                6
            );
            assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
        }
    }
    each_real!(one, h);
}

#[test]
fn csrrf_refactorizes_cholesky_and_solves() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        let mut rng = Rng(62);
        for n in [1usize, 8, 20] {
            let (a, apat, _, q) = sparse(n, &mut rng, true);
            // Q' A Q: row i is A's row q[i]
            let mut c = M::zeros(n, n);
            let mut pat = vec![vec![false; n]; n];
            for i in 0..n {
                for j in 0..n {
                    c[(i, j)] = a[(q[i], q[j])];
                    pat[i][j] = apat[q[i]][q[j]];
                }
            }
            let fpat = fill(pat);
            // dense Cholesky of C
            let mut l = M::zeros(n, n);
            for j in 0..n {
                let mut s = c[(j, j)].re;
                for k in 0..j {
                    s -= l[(j, k)].re * l[(j, k)].re;
                }
                l[(j, j)] = Z::r(s.sqrt());
                for i in j + 1..n {
                    let mut v = c[(i, j)].re;
                    for k in 0..j {
                        v -= l[(i, k)].re * l[(j, k)].re;
                    }
                    l[(i, j)] = Z::r(v / l[(j, j)].re);
                }
            }
            let am = Csr::of(&a, &|i, j| apat[i][j]);
            let want_t = Csr::of(&l, &|i, j| j <= i && fpat[i][j]);
            let (pa, ia, va) = am.dev::<T>();
            let junk = Csr { val: vec![5.0; want_t.val.len()], ptr: want_t.ptr.clone(), ind: want_t.ind.clone() };
            let (pt, it, vt) = junk.dev::<T>();
            let qq: Vec<i32> = q.iter().map(|&x| x as i32).collect();
            let dq = Dev::packed(&qq, n, 1);
            let nrhs = 3i32;
            let b0 = M::random::<T>(n, nrhs as usize, &mut rng);
            let b = dev_mats::<T>(std::slice::from_ref(&b0), n);
            let r = rfinfo(h, 272);
            let pre = T::P;
            type P = *mut i32;
            assert_eq!(
                rs!(format!("rocsolver_{pre}csrrf_analysis"), (H, i32, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, P, *mut T, i32, *mut c_void);
                h, n as i32, nrhs, am.nnz(), pa.ptr(), ia.ptr(), va.ptr(), want_t.nnz(), pt.ptr(), it.ptr(), vt.ptr(), null_mut(), dq.ptr(), b.ptr(), n as i32, r),
                0
            );
            assert_eq!(
                rs!(format!("rocsolver_{pre}csrrf_refactchol"), (H, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, *mut c_void);
                h, n as i32, am.nnz(), pa.ptr(), ia.ptr(), va.ptr(), want_t.nnz(), pt.ptr(), it.ptr(), vt.ptr(), dq.ptr(), r),
                0
            );
            let got: Vec<f64> = vt.get(0)[..want_t.val.len()].iter().map(|x| x.to().re).collect();
            close_v(&got, &want_t.val, tol::<T>(n) * 4.0, &format!("{pre}csrrf_refactchol n {n}"));
            assert_eq!(
                rs!(format!("rocsolver_{pre}csrrf_solve"), (H, i32, i32, i32, P, P, *mut T, P, P, *mut T, i32, *mut c_void);
                h, n as i32, nrhs, want_t.nnz(), pt.ptr(), it.ptr(), vt.ptr(), null_mut(), dq.ptr(), b.ptr(), n as i32, r),
                0
            );
            close(
                &a.mul(&get_mat::<T>(&b, 0, n, nrhs as usize, n)),
                &b0,
                tol::<T>(n) * 10.0,
                &format!("{pre}csrrf_solve (Cholesky) n {n}"),
            );
            assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
        }
    }
    each_real!(one, h);
}

#[test]
fn csrrf_sumlu_and_splitlu_bundle_and_split_the_factors() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        let mut rng = Rng(63);
        for n in [1usize, 7, 15] {
            let (a, apat, _, _) = sparse(n, &mut rng, false);
            let tpat = fill(apat);
            let mut t = a.clone();
            for i in 0..n {
                for j in 0..n {
                    if tpat[i][j] && t[(i, j)].re == 0.0 {
                        t[(i, j)] = Z::r(0.5);
                    }
                }
            }
            // L: the strictly lower part of T plus the unit diagonal; U: the upper part with the diagonal
            let mut lm = t.clone();
            for i in 0..n {
                lm[(i, i)] = Z::r(1.0);
            }
            let l = Csr::of(&lm, &|i, j| j < i && tpat[i][j] || i == j);
            let u = Csr::of(&t, &|i, j| j >= i && tpat[i][j]);
            let tt = Csr::of(&t, &|i, j| tpat[i][j]);
            let pre = T::P;
            type P = *mut i32;
            let (pl, il, vl) = l.dev::<T>();
            let (pu, iu, vu) = u.dev::<T>();
            let pt = Dev::<i32>::packed(&vec![0; n + 1], n + 1, 1);
            let it = Dev::<i32>::packed(&vec![0; tt.ind.len()], tt.ind.len(), 1);
            let vt = Dev::<T>::packed(&vec![T::default(); tt.ind.len()], tt.ind.len(), 1);
            assert_eq!(
                rs!(format!("rocsolver_{pre}csrrf_sumlu"), (H, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, P, *mut T);
                h, n as i32, l.nnz(), pl.ptr(), il.ptr(), vl.ptr(), u.nnz(), pu.ptr(), iu.ptr(), vu.ptr(), pt.ptr(), it.ptr(), vt.ptr()),
                0
            );
            assert_eq!(get_ints(&pt, 0, n + 1), tt.ptr.iter().map(|&x| x as i64).collect::<Vec<_>>(), "sumlu ptrT");
            assert_eq!(
                get_ints(&it, 0, tt.ind.len()),
                tt.ind.iter().map(|&x| x as i64).collect::<Vec<_>>(),
                "sumlu indT"
            );
            let got: Vec<f64> = vt.get(0).iter().map(|x| x.to().re).collect();
            close_v(&got, &tt.val.iter().map(|&x| T::from(Z::r(x)).to().re).collect::<Vec<_>>(), 0.0, "sumlu valT");
            // and back
            let pl2 = Dev::<i32>::packed(&vec![0; n + 1], n + 1, 1);
            let il2 = Dev::<i32>::packed(&vec![0; l.ind.len()], l.ind.len(), 1);
            let vl2 = Dev::<T>::packed(&vec![T::default(); l.ind.len()], l.ind.len(), 1);
            let pu2 = Dev::<i32>::packed(&vec![0; n + 1], n + 1, 1);
            let iu2 = Dev::<i32>::packed(&vec![0; u.ind.len()], u.ind.len(), 1);
            let vu2 = Dev::<T>::packed(&vec![T::default(); u.ind.len()], u.ind.len(), 1);
            assert_eq!(
                rs!(format!("rocsolver_{pre}csrrf_splitlu"), (H, i32, i32, P, P, *mut T, P, P, *mut T, P, P, *mut T);
                h, n as i32, tt.nnz(), pt.ptr(), it.ptr(), vt.ptr(), pl2.ptr(), il2.ptr(), vl2.ptr(), pu2.ptr(), iu2.ptr(), vu2.ptr()),
                0
            );
            let ints = |v: &[i32]| v.iter().map(|&x| x as i64).collect::<Vec<_>>();
            assert_eq!(get_ints(&pl2, 0, n + 1), ints(&l.ptr), "splitlu ptrL");
            assert_eq!(get_ints(&il2, 0, l.ind.len()), ints(&l.ind), "splitlu indL");
            assert_eq!(get_ints(&pu2, 0, n + 1), ints(&u.ptr), "splitlu ptrU");
            assert_eq!(get_ints(&iu2, 0, u.ind.len()), ints(&u.ind), "splitlu indU");
            let r = |v: &Dev<T>| v.get(0).iter().map(|x| x.to().re).collect::<Vec<_>>();
            let round = |v: &[f64]| v.iter().map(|&x| T::from(Z::r(x)).to().re).collect::<Vec<_>>();
            close_v(&r(&vl2), &round(&l.val), 0.0, "splitlu valL");
            close_v(&r(&vu2), &round(&u.val), 0.0, "splitlu valU");
        }
        let _ = null::<u8>();
    }
    each_real!(one, h);
}
