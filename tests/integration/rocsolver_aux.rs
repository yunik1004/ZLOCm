//! zlocm's rocSOLVER: its untyped functions (handles and streams, host-device copies, the version, logging, algorithm
//! modes, refactorization info), the sparse refactorization routines (csrrf_*), argument checking and the device
//! memory size query, and the export table. The GPU tests fail without a CUDA device.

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

unsafe extern "C" {
    fn rocsolver_dgecon_64(
        handle: H,
        norm: u32,
        n: i64,
        a: *mut f64,
        lda: i64,
        anorm: *const f64,
        rcond: *mut f64,
    ) -> u32;
    fn rocsolver_zgecon(handle: H, norm: u32, n: i32, a: *mut C64, lda: i32, anorm: *const f64, rcond: *mut f64)
    -> u32;
}

#[test]
fn gecon_scales_triangular_solves_without_losing_the_condition_estimate() {
    let (_guard, h) = setup!();
    let rcond = Dev::<f64>::zeros(1, 1);
    size_query(h, true);
    // SAFETY: rocSOLVER permits null data pointers during a workspace size query.
    let queried = unsafe { rocsolver_dgecon_64(h, 301, 2, null_mut(), 2, null(), null_mut()) };
    assert!(matches!(queried, 9 | 10));
    assert!(size_query(h, false) > 0);

    for scale in [1e-310, 1e-300, 1., 1e300] {
        for (norm, anorm) in [(301, 7. * scale), (303, 6. * scale)] {
            let anorm = Dev::new(&[anorm], 1, 1);
            let real = Dev::new(&[2. * scale, 0., 4. * scale, 3. * scale], 4, 1);
            let complex = Dev::new(
                &[
                    C64 { re: 0., im: 2. * scale },
                    C64::default(),
                    C64 { re: 4. * scale, im: 0. },
                    C64 { re: 0., im: 3. * scale },
                ],
                4,
                1,
            );
            // SAFETY: the matrices hold complete LU factors and the two scalar buffers are on the device.
            assert_eq!(unsafe { rocsolver_dgecon_64(h, norm, 2, real.ptr(), 2, anorm.ptr(), rcond.ptr()) }, 0);
            assert!((rcond.get(0)[0] - 1. / 7.).abs() < 2e-12, "real, scale={scale}, norm={norm}");
            assert_eq!(unsafe { rocsolver_zgecon(h, norm, 2, complex.ptr(), 2, anorm.ptr(), rcond.ptr()) }, 0);
            assert!((rcond.get(0)[0] - 1. / 7.).abs() < 2e-12, "complex, scale={scale}, norm={norm}");

            let singular = Dev::new(&[scale, 0., 4. * scale, 0.], 4, 1);
            assert_eq!(unsafe { rocsolver_dgecon_64(h, norm, 2, singular.ptr(), 2, anorm.ptr(), rcond.ptr()) }, 0);
            assert_eq!(rcond.get(0), [0.]);
        }
    }
    // SAFETY: for an empty matrix only the output pointer is used.
    assert_eq!(unsafe { rocsolver_dgecon_64(h, 301, 0, null_mut(), 0, null(), rcond.ptr()) }, 0);
    assert_eq!(rcond.get(0), [1.]);
}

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
    // as rocSOLVER: before any mode is set, every function (even an invalid one) answers gpu
    assert_eq!(get(999), 291);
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
    let mut m = 0u32;
    assert_eq!(rs!("rocsolver_get_alg_mode", (H, u32, *mut u32); h, 999, &mut m), 11);
}

#[test]
fn the_logger_writes_rocsolvers_bench_trace_and_profile_lines() {
    let (_g, h) = setup!();
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let (trace, bench, profile) =
        (dir.join("rocsolver-trace.log"), dir.join("rocsolver-bench.log"), dir.join("rocsolver-profile.log"));
    // SAFETY: the tests of this binary read no environment variables while this one sets them.
    unsafe {
        std::env::set_var("ROCSOLVER_LAYER", "7");
        std::env::set_var("ROCSOLVER_LOG_TRACE_PATH", &trace);
        std::env::set_var("ROCSOLVER_LOG_BENCH_PATH", &bench);
        std::env::set_var("ROCSOLVER_LOG_PROFILE_PATH", &profile);
    }
    assert_eq!(rs!("rocsolver_log_begin", ();), 0);
    assert_eq!(rs!("rocsolver_log_begin", ();), 6);
    let a = dev_mats::<f64>(&[M::eye(3)], 3);
    let info = dev_info::<i32>(1);
    assert_eq!(rs!("rocsolver_dpotrf", (H, u32, i32, *mut f64, i32, *mut i32); h, 122, 3, a.ptr(), 3, info.ptr()), 0);
    // an invalid size: logged on entry, its template never runs
    assert_eq!(rs!("rocsolver_dpotrf", (H, u32, i32, *mut f64, i32, *mut i32); h, 121, -1, a.ptr(), 3, info.ptr()), 4);
    let w = Dev::<f32>::zeros(3, 2);
    let s = dev_mats::<f32>(&[M::eye(3), M::eye(3)], 3);
    let (res, sw, inf) = (Dev::<f32>::packed(&[0.0, 0.0], 1, 2), dev_info::<i32>(2), dev_info::<i32>(2));
    type F = *mut f32;
    assert_eq!(
        rs!("rocsolver_ssyevj_strided_batched",
            (H, u32, u32, u32, i32, F, i32, i64, f32, F, i32, *mut i32, F, i64, *mut i32, i32);
            h, 252, 211, 121, 3, s.ptr(), 3, s.stride, 1e-10, res.ptr(), 20, sw.ptr(), w.ptr(), w.stride, inf.ptr(), 2),
        0
    );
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
        std::env::remove_var("ROCSOLVER_LOG_BENCH_PATH");
        std::env::remove_var("ROCSOLVER_LOG_PROFILE_PATH");
    }
    let read = |p| {
        let t = std::fs::read_to_string(p).unwrap();
        assert!(t.starts_with("ROCSOLVER LOG FILE\nrocSOLVER Version: "), "{t}");
        t.lines().skip(3).map(String::from).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(
        read(&bench),
        "./rocsolver-bench -f potrf -r d --uplo L -n 3 --lda 3\n\
         ./rocsolver-bench -f potrf -r d --uplo U -n -1 --lda 3\n\
         ./rocsolver-bench -f syevj_strided_batched -r s --esort A --evect V --uplo U -n 3 --lda 3 --strideA 12 \
         --abstol 1e-10 --max_sweeps 20 --strideW 6 --batch_count 2"
    );
    assert_eq!(
        read(&trace),
        "------- ENTER rocsolver_dpotrf trace tree -------\n\
         rocsolver_potrf_template (uplo: L, n: 3, shiftA: 0, lda: 3, bc: 1)\n\
         ------- EXIT rocsolver_dpotrf trace tree -------\n\n\
         ------- ENTER rocsolver_dpotrf trace tree -------\n\
         ------- EXIT rocsolver_dpotrf trace tree -------\n\n\
         ------- ENTER rocsolver_ssyevj_strided_batched trace tree -------\n\
         rocsolver_syevj_heevj_template (esort: A, evect: V, uplo: U, n: 3, shiftA: 0, lda: 3, abstol: 1e-10, \
         max_sweeps: 20, bc: 2)\n\
         ------- EXIT rocsolver_ssyevj_strided_batched trace tree -------\n"
    );
    // written twice (write, then flush), each time the level-1 templates with their calls and time
    let p = read(&profile);
    let lines: Vec<&str> = p.split('\n').collect();
    assert_eq!(lines.len(), 8, "{p}");
    for half in lines.chunks(4) {
        assert_eq!(half[0], "------- PROFILE -------");
        assert!(half[1].starts_with("rocsolver_potrf_template: Calls: 1, Total Time: "), "{p}");
        assert!(half[2].starts_with("rocsolver_syevj_heevj_template: Calls: 1, Total Time: "), "{p}");
        // potrf's potf2 nested (below the maximum level, so not listed); syevj's nested calls are kernels, not logged
        assert!(half[1].contains(" ms (in nested functions: ") && half[1].ends_with(" ms)"), "{p}");
        assert!(half[2].ends_with(" ms") && half[3].is_empty(), "{p}");
    }
}

#[test]
fn the_logger_nests_internal_calls_where_rocsolver_logs_them() {
    let (_g, h) = setup!();
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let (trace, bench, profile) =
        (dir.join("rocsolver-trace-2.log"), dir.join("rocsolver-bench-2.log"), dir.join("rocsolver-profile-2.log"));
    // SAFETY: the tests of this binary read no environment variables while this one sets them.
    unsafe {
        // trace, bench, profile and kernel logging; two levels
        std::env::set_var("ROCSOLVER_LAYER", "23");
        std::env::set_var("ROCSOLVER_LEVELS", "2");
        std::env::set_var("ROCSOLVER_LOG_TRACE_PATH", &trace);
        std::env::set_var("ROCSOLVER_LOG_BENCH_PATH", &bench);
        std::env::set_var("ROCSOLVER_LOG_PROFILE_PATH", &profile);
    }
    assert_eq!(rs!("rocsolver_log_begin", ();), 0);
    let n = 150;
    let a = dev_mats::<f64>(&[M::eye(n), M::eye(n)], n);
    let info = dev_info::<i32>(2);
    let st = a.stride;
    assert_eq!(
        rs!("rocsolver_dpotrf_strided_batched", (H, u32, i32, *mut f64, i32, i64, *mut i32, i32);
            h, 122, n as i32, a.ptr(), n as i32, st, info.ptr(), 2),
        0
    );
    let mut rng = Rng(61);
    let g = dev_mats::<f64>(&[M::random::<f64>(200, 200, &mut rng), M::random::<f64>(200, 200, &mut rng)], 200);
    let ipiv = dev_ints::<i32>(200, 2, 0);
    assert_eq!(
        rs!("rocsolver_dgetrf_strided_batched", (H, i32, i32, *mut f64, i32, i64, *mut i32, i64, *mut i32, i32);
            h, 200, 200, g.ptr(), 200, g.stride, ipiv.ptr(), 200, info.ptr(), 2),
        0
    );
    assert_eq!(rs!("rocsolver_log_end", ();), 0);
    unsafe {
        std::env::remove_var("ROCSOLVER_LAYER");
        std::env::remove_var("ROCSOLVER_LEVELS");
        std::env::remove_var("ROCSOLVER_LOG_TRACE_PATH");
        std::env::remove_var("ROCSOLVER_LOG_BENCH_PATH");
        std::env::remove_var("ROCSOLVER_LOG_PROFILE_PATH");
    }
    let read = |p| {
        let t = std::fs::read_to_string(p).unwrap();
        t.lines().skip(3).map(String::from).collect::<Vec<_>>().join("\n")
    };
    // rocSOLVER's potrf_template: reset_info, each block's potf2 (its info reset before, but for the last, and
    // checked after), trsm and syrk, on two levels
    let t = read(&trace);
    let potrf = "------- ENTER rocsolver_dpotrf_strided_batched trace tree -------\n\
         rocsolver_potrf_template (uplo: L, n: 150, shiftA: 0, lda: 150, bc: 2)\n    \
         reset_info\n    \
         reset_info\n    \
         rocsolver_potf2_template (uplo: L, n: 127, shiftA: 0, lda: 150, bc: 2)\n    \
         (chk_positive<I, INFO, U>)\n    \
         rocsolver_trsm_lower_template (side: R, trans: C, diag: N, m: 23, n: 127, shiftA: 0, lda: 150, shiftB: 127, \
         ldb: 150, bc: 2)\n    \
         rocblas_syrk_template (uplo: L, trans: N, n: 23, k: 127, shiftA: 127, lda: 150, shiftC: 19177, ldc: 150, \
         bc: 2)\n    \
         rocsolver_potf2_template (uplo: L, n: 23, shiftA: 19177, lda: 150, bc: 2)\n    \
         (chk_positive<I, INFO, U>)\n\
         ------- EXIT rocsolver_dpotrf_strided_batched trace tree -------\n";
    assert!(t.starts_with(potrf), "{t}");
    // getrf_template's blocks: the panel's getf2 and interchanges, trsm_lower and gemm (its rocBLAS gemm a level
    // deeper, not traced)
    let getrf = "rocsolver_getrf_template (m: 200, n: 200, shiftA: 0, inca: 1, lda: 200, shiftP: 0, bc: 2)\n    \
         rocsolver_getf2_template (m: 200, n: 32, shiftA: 0, inca: 1, lda: 200, shiftP: 0, bc: 2)\n    \
         getrf_row_permutate<T>\n    \
         rocsolver_trsm_lower_template (side: L, trans: N, diag: U, m: 32, n: 168, shiftA: 0, lda: 200, \
         shiftB: 6400, ldb: 200, bc: 2)\n    \
         rocsolver_gemm_template (transA: N, transB: N, m: 168, n: 168, k: 32, shiftA: 32, inca: 1, lda: 200, \
         shiftB: 6400, incb: 1, ldb: 200, shiftC: 6432, incc: 1, ldc: 200, bc: 2)\n    \
         rocsolver_getf2_template (m: 168, n: 32, shiftA: 6432, inca: 1, lda: 200, shiftP: 32, bc: 2)\n";
    assert!(t.contains(getrf), "{t}");
    assert!(
        t.ends_with(
            "    rocsolver_getf2_template (m: 8, n: 8, shiftA: 38592, inca: 1, lda: 200, shiftP: 192, bc: 2)\n    \
         getrf_row_permutate<T>\n\
         ------- EXIT rocsolver_dgetrf_strided_batched trace tree -------\n"
        ),
        "{t}"
    );
    // the profile: the level-1 templates with their nested calls' time, those listed down to level 2 (gemm's own
    // nested rocBLAS gemm counted, not listed)
    let p = read(&profile);
    let lines: Vec<&str> = p.split('\n').collect();
    let names: Vec<&str> = lines.iter().map(|l| l.split(": Calls: ").next().unwrap()).collect();
    assert_eq!(
        names,
        [
            "------- PROFILE -------",
            "rocsolver_potrf_template",
            "    reset_info",
            "    rocsolver_potf2_template",
            "    (chk_positive<I, INFO, U>)",
            "    rocsolver_trsm_lower_template",
            "    rocblas_syrk_template",
            "rocsolver_getrf_template",
            "    rocsolver_getf2_template",
            "    getrf_row_permutate<T>",
            "    rocsolver_trsm_lower_template",
            "    rocsolver_gemm_template",
            "",
        ],
        "{p}"
    );
    let calls = |i: usize| lines[i].split(": Calls: ").nth(1).unwrap().split(',').next().unwrap();
    assert_eq!([2, 3, 4, 5, 6, 8, 9, 10, 11].map(calls), ["2", "2", "2", "1", "1", "7", "7", "6", "6"], "{p}");
    for i in [1, 7, 11] {
        assert!(lines[i].contains(" ms (in nested functions: ") && lines[i].ends_with(" ms)"), "{p}");
    }
    for i in [2, 3, 4, 5, 6, 8, 9, 10] {
        assert!(lines[i].ends_with(" ms"), "{p}");
    }
}

/// The trace (from its tree's head) of the calls `run` makes, logged with `layer` down to `levels`.
fn traced(name: &str, layer: &str, levels: &str, run: impl FnOnce()) -> String {
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("rocsolver-trace-{name}.log"));
    // SAFETY: the tests of this binary read no environment variables while the GPU lock is held by this one.
    unsafe {
        std::env::set_var("ROCSOLVER_LAYER", layer);
        std::env::set_var("ROCSOLVER_LEVELS", levels);
        std::env::set_var("ROCSOLVER_LOG_TRACE_PATH", &path);
    }
    assert_eq!(rs!("rocsolver_log_begin", ();), 0);
    run();
    assert_eq!(rs!("rocsolver_log_end", ();), 0);
    unsafe {
        std::env::remove_var("ROCSOLVER_LAYER");
        std::env::remove_var("ROCSOLVER_LEVELS");
        std::env::remove_var("ROCSOLVER_LOG_TRACE_PATH");
    }
    let t = std::fs::read_to_string(&path).unwrap();
    let t: String = t.lines().skip(3).map(|l| format!("{l}\n")).collect();
    format!("{}\n", t.trim_end())
}

#[test]
fn blocked_routines_log_rocsolvers_internal_calls() {
    let (_g, h) = setup!();
    let mut rng = Rng(67);
    // getri: trtri (rocBLAS's for one problem), then one block of getri_kernel_large1 and trsm (no gemm, no
    // interchanges without pivots)
    let n = 100;
    let a = dev_mats::<f64>(&[M::random::<f64>(n, n, &mut rng)], n);
    let info = dev_info::<i32>(2);
    let t = traced("getri", "17", "3", || {
        let st =
            rs!("rocsolver_dgetri_npvt", (H, i32, *mut f64, i32, *mut i32); h, n as i32, a.ptr(), n as i32, info.ptr());
        assert_eq!(st, 0);
    });
    let getri = "------- ENTER rocsolver_dgetri_npvt trace tree -------\n\
         rocsolver_getri_template (n: 100, shiftA: 0, lda: 100, shiftP: 0, bc: 1)\n    \
         rocsolver_trtri_template (uplo: U, diag: N, n: 100, shiftA: 0, lda: 100, bc: 1)\n        \
         reset_info\n        \
         check_singularity<T>\n        \
         rocblas_trtri_template (uplo: U, diag: N, n: 100, shiftA: 0, lda: 100, shiftC: 0, ldc: 100, bc: 1)\n        \
         (copy_mat<T>)\n    \
         getri_kernel_large1<T>\n    \
         rocblas_trsm_template (side: R, uplo: L, trans: N, diag: U, m: 100, n: 100, shiftA: 0, lda: 100, shiftB: 0, \
         ldb: 100, bc: 1)\n\
         ------- EXIT rocsolver_dgetri_npvt trace tree -------\n";
    assert_eq!(t, getri);
    // batched, 50 columns: trtri in blocks of 16 (trmm, trsm, trti2), then the small kernel for the rest
    let n = 50;
    let a = dev_mats::<f64>(&[M::random::<f64>(n, n, &mut rng), M::random::<f64>(n, n, &mut rng)], n);
    let t = traced("getri-small", "17", "3", || {
        let st = rs!("rocsolver_dgetri_npvt_strided_batched", (H, i32, *mut f64, i32, i64, *mut i32, i32);
            h, n as i32, a.ptr(), n as i32, a.stride, info.ptr(), 2);
        assert_eq!(st, 0);
    });
    let mut want = String::from(
        "------- ENTER rocsolver_dgetri_npvt_strided_batched trace tree -------\n\
         rocsolver_getri_template (n: 50, shiftA: 0, lda: 50, shiftP: 0, bc: 2)\n    \
         rocsolver_trtri_template (uplo: U, diag: N, n: 50, shiftA: 0, lda: 50, bc: 2)\n        \
         reset_info\n        \
         check_singularity<T>\n        \
         (copy_mat<T>)\n",
    );
    for j in [0, 16, 32, 48] {
        let jb = (50 - j).min(16);
        want += &format!(
            "        rocblas_trmm_template (side: L, uplo: U, trans: N, diag: N, m: {j}, n: {jb}, shiftA: 0, lda: 50, \
             shiftB: {}, ldb: 50, bc: 2)\n        \
             rocblas_trsm_template (side: R, uplo: U, trans: N, diag: N, m: {j}, n: {jb}, shiftA: {}, lda: 50, \
             shiftB: {}, ldb: 50, bc: 2)\n        \
             (trti2_kernel_small<DIM, T>)\n",
            j * 50,
            j + j * 50,
            j * 50
        );
    }
    want += "        (copy_mat<T>)\n    \
             (getri_kernel_small<DIM, T>)\n\
             ------- EXIT rocsolver_dgetri_npvt_strided_batched trace tree -------\n";
    assert_eq!(t, want);
    // sytrd: latrd on the first 64 columns (its level-2 steps rocSOLVER's kernels, only larfg logged), the two
    // gemms on the trailing matrix (rocsolver_gemm, rocBLAS's gemm nested), sytd2 on the rest
    let n = 300;
    let s = dev_mats::<f64>(&[M::random::<f64>(n, n, &mut rng)], n);
    let (d, e, tau) = (
        dev_mats::<f64>(&[M::zeros(n, 1)], n),
        dev_mats::<f64>(&[M::zeros(n, 1)], n),
        dev_mats::<f64>(&[M::zeros(n, 1)], n),
    );
    let t = traced("sytrd", "1", "3", || {
        let st = rs!("rocsolver_dsytrd", (H, u32, i32, *mut f64, i32, *mut f64, *mut f64, *mut f64);
            h, 122, n as i32, s.ptr(), n as i32, d.ptr(), e.ptr(), tau.ptr());
        assert_eq!(st, 0);
    });
    let mut want = String::from(
        "------- ENTER rocsolver_dsytrd trace tree -------\n\
         rocsolver_sytrd_hetrd_template (uplo: L, n: 300, shiftA: 0, lda: 300, bc: 1)\n    \
         rocsolver_latrd_template (uplo: L, n: 300, k: 64, shiftA: 0, lda: 300, shiftW: 0, ldw: 300, bc: 1)\n",
    );
    for j in 0..64 {
        want += &format!(
            "        rocsolver_larfg_template (n: {}, shiftA: {}, shiftX: {}, incx: 1, bc: 1)\n",
            299 - j,
            j + 1 + j * 300,
            j + 2 + j * 300
        );
    }
    for _ in 0..2 {
        want += "    rocsolver_gemm_template (transA: N, transB: C, m: 236, n: 236, k: 64, shiftA: 64, inca: 1, lda: 300, \
                 shiftB: 64, incb: 1, ldb: 300, shiftC: 19264, incc: 1, ldc: 300, bc: 1)\n        \
                 rocblas_gemm_template (transA: N, transB: C, m: 236, n: 236, k: 64, shiftA: 64, lda: 300, shiftB: 64, \
                 ldb: 300, shiftC: 19264, ldc: 300, bc: 1)\n";
    }
    want += "    rocsolver_sytd2_hetd2_template (uplo: L, n: 236, shiftA: 19264, lda: 300, bc: 1)\n";
    assert!(t.starts_with(&want), "{t}");
}

#[test]
fn fused_unblocked_routines_log_rocsolvers_steps() {
    let (_g, h) = setup!();
    let mut rng = Rng(71);
    // gebd2 (one kernel here): rocSOLVER's larfg / larf per column and row, at its shifts
    let (m, n) = (4, 3);
    let a = dev_mats::<f64>(&[M::random::<f64>(m, n, &mut rng)], m);
    let v = |k: usize| dev_mats::<f64>(&[M::zeros(k, 1)], k);
    let (d, e, tq, tp) = (v(n), v(n), v(n), v(n));
    let t = traced("gebd2", "1", "2", || {
        let st = rs!("rocsolver_dgebd2", (H, i32, i32, *mut f64, i32, *mut f64, *mut f64, *mut f64, *mut f64);
            h, m as i32, n as i32, a.ptr(), m as i32, d.ptr(), e.ptr(), tq.ptr(), tp.ptr());
        assert_eq!(st, 0);
    });
    let larfg = |n: i32, sa: i32, sx: i32, incx: i32| {
        format!("    rocsolver_larfg_template (n: {n}, shiftA: {sa}, shiftX: {sx}, incx: {incx}, bc: 1)\n")
    };
    let larf = |s: char, m: i32, n: i32, sx: i32, incx: i32, sa: i32| {
        format!(
            "    rocsolver_larf_template (side: {s}, m: {m}, n: {n}, shiftX: {sx}, incx: {incx}, shiftA: {sa}, \
             lda: 4, bc: 1)\n"
        )
    };
    let want = [
        "------- ENTER rocsolver_dgebd2 trace tree -------\n".to_string(),
        "rocsolver_gebd2_template (m: 4, n: 3, shiftA: 0, lda: 4, bc: 1)\n".into(),
        larfg(4, 0, 1, 1),
        larf('L', 4, 2, 0, 1, 4),
        larfg(2, 4, 8, 4),
        larf('R', 3, 2, 4, 4, 5),
        larfg(3, 5, 6, 1),
        larf('L', 3, 1, 5, 1, 9),
        larfg(1, 9, 9, 4),
        larf('R', 2, 1, 9, 4, 10),
        larfg(2, 10, 11, 1),
        "------- EXIT rocsolver_dgebd2 trace tree -------\n".into(),
    ]
    .concat();
    assert_eq!(t, want);
    // sygs2, itype 1, upper: scal, axpy, syr2, axpy, trsv per column but the last
    let n = 3;
    let mut b = M::random::<f64>(n, n, &mut rng);
    for i in 0..n {
        b[(i, i)] = b[(i, i)] + Z::r(4.0);
    }
    let (a, b) = (dev_mats::<f64>(&[M::random::<f64>(n, n, &mut rng)], n), dev_mats::<f64>(&[b], n));
    let t = traced("sygs2", "1", "2", || {
        let st = rs!("rocsolver_dsygs2", (H, u32, u32, i32, *mut f64, i32, *mut f64, i32);
            h, 221, 121, n as i32, a.ptr(), n as i32, b.ptr(), n as i32);
        assert_eq!(st, 0);
    });
    let step = |r: i32, s: i32, sd: i32| {
        let axpy = format!("    rocblas_axpy_template (n: {r}, shiftX: {s}, incx: 3, shiftY: {s}, incy: 3, bc: 1)\n");
        format!(
            "    rocblas_scal_template (n: {r}, shiftX: {s}, incx: 3, bc: 1)\n{axpy}    \
             rocblas_syr2_template (uplo: U, n: {r}, shiftX: {s}, incx: 3, shiftY: {s}, incy: 3, shiftA: {sd}, \
             lda: 3, bc: 1)\n{axpy}    \
             rocblas_trsv_template (uplo: U, trans: C, diag: N, m: {r}, shiftA: {sd}, lda: 3, shiftx: {s}, incx: 3, \
             bc: 1)\n"
        )
    };
    let want = [
        "------- ENTER rocsolver_dsygs2 trace tree -------\n".to_string(),
        "rocsolver_sygs2_hegs2_template (itype: 1, uplo: U, n: 3, shiftA: 0, lda: 3, shiftB: 0, ldb: 3, bc: 1)\n"
            .into(),
        step(2, 3, 4),
        step(1, 7, 8),
        "------- EXIT rocsolver_dsygs2 trace tree -------\n".into(),
    ]
    .concat();
    assert_eq!(t, want);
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

/// One thread's cuSOLVER work: a Cholesky factorization above the kernels' size (cuSOLVER's potrf) on a new handle.
fn potrf_on_this_thread() {
    let h = handle().expect("a device");
    let n = 64;
    let mut rng = Rng(5);
    let a0 = M::hpd::<f64>(n, &mut rng);
    let a = dev_mats::<f64>(std::slice::from_ref(&a0), n);
    let info = dev_info::<i32>(1);
    let st = rs!("rocsolver_dpotrf", (H, u32, i32, *mut f64, i32, *mut i32); h, 122, n as i32, a.ptr(), n as i32, info.ptr());
    assert_eq!(st, 0);
    assert_eq!(get_ints(&info, 0, 1)[0], 0);
    let destroy = call::<unsafe extern "C" fn(H) -> u32>("rocsolver_destroy_handle");
    assert_eq!(unsafe { destroy(h) }, 0);
}

#[test]
fn exiting_threads_destroy_their_cusolver_handles() {
    let (_g, _h) = setup!();
    for _ in 0..12 {
        let t = std::thread::spawn(|| {
            potrf_on_this_thread();
            // the thread's set, made by its first cuSOLVER call
            assert_eq!(zlocm_rocsolver::live_handles(std::thread::current().id()), 1);
        });
        let id = t.thread().id();
        t.join().unwrap();
        assert_eq!(zlocm_rocsolver::live_handles(id), 0, "an exited thread kept its cuSOLVER / cuBLAS handles");
    }
}
