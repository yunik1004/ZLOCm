//! zlocm's rocBLAS beyond its BLAS functions (those are `rocblas_blas.rs`): handles and their stream, modes and
//! events, the device memory API (size queries, borrowing, user memory), host / device copies, versions and statuses,
//! gemm_ex's solutions, checks and int8 products, the numerics checks and the logging layers, on this machine's cuBLAS
//! against the CPU. Each test returns early, passing, without a CUDA device or cuBLAS. They run one at a time: some
//! set environment variables handles read.
#![allow(non_upper_case_globals, clippy::too_many_arguments)]

use std::ffi::{CStr, c_char, c_void};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_rocblas::aux::{rocblas_abort, rocblas_shutdown};
use zlocm_rocblas::*;
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::{rocblas_device_malloc_base, rocblas_handle, rocblas_status};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/num.rs"]
mod num;

use cuda::*;
use num::*;

const N: u32 = 111;
const T: u32 = 112;

static SERIAL: Mutex<()> = Mutex::new(());

unsafe extern "C" {
    fn rocblas_set_optimal_device_memory_size_impl(handle: rocblas_handle, count: usize, ...) -> rocblas_status;
    fn rocblas_device_malloc_alloc(
        handle: rocblas_handle,
        res: *mut *mut rocblas_device_malloc_base,
        count: usize,
        ...
    ) -> rocblas_status;
}

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, rocblas_status_success, "{}", stringify!($e))
    };
}

/// The lock serializing the tests, and a new handle (with 1 MiB of device memory), or `None` without a device or
/// cuBLAS.
fn setup() -> Option<(std::sync::MutexGuard<'static, ()>, rocblas_handle)> {
    let lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !context() {
        return None;
    }
    let mut h = null_mut();
    unsafe { rocblas_device_malloc_set_default_memory_size(1 << 20) };
    match unsafe { rocblas_create_handle(&mut h) } {
        rocblas_status_success => Some((lock, h)),
        s => {
            eprintln!("no cuBLAS (status {s}): skipped");
            None
        }
    }
}

fn string(p: *const c_char) -> String {
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

#[test]
fn handles_hold_their_modes_streams_and_events() {
    let Some((_l, h)) = setup() else { return };
    assert_eq!(unsafe { rocblas_destroy_handle(null_mut()) }, rocblas_status_invalid_handle);
    assert_eq!(unsafe { rocblas_create_handle(null_mut()) }, rocblas_status_invalid_handle);
    // Pointer mode.
    let mut mode = 9;
    ok!(rocblas_get_pointer_mode(h, &mut mode));
    assert_eq!(mode, 0);
    ok!(rocblas_set_pointer_mode(h, 1));
    ok!(rocblas_get_pointer_mode(h, &mut mode));
    assert_eq!(mode, 1);
    ok!(rocblas_set_pointer_mode(h, 0));
    // Atomics: not allowed by default (rocBLAS 7's default).
    let mut atomics = 9;
    ok!(rocblas_get_atomics_mode(h, &mut atomics));
    assert_eq!(atomics, 0);
    ok!(rocblas_set_atomics_mode(h, 1));
    ok!(rocblas_get_atomics_mode(h, &mut atomics));
    assert_eq!(atomics, 1);
    // Math mode: xf32 is gfx942's alone, so it stays the default (and the call succeeds).
    let mut math = 9;
    ok!(rocblas_set_math_mode(h, 1));
    ok!(rocblas_get_math_mode(h, &mut math));
    assert_eq!(math, 0);
    // Performance metric.
    let mut metric = 9;
    ok!(rocblas_get_performance_metric(h, &mut metric));
    assert_eq!(metric, 0);
    ok!(rocblas_set_performance_metric(h, 2));
    ok!(rocblas_get_performance_metric(h, &mut metric));
    assert_eq!(metric, 2);
    // Solution fitness: the lowest double, as rocBLAS sets it.
    let mut fitness = 1.0;
    ok!(rocblas_set_solution_fitness_query(h, &mut fitness));
    assert_eq!(fitness, f64::MIN);
    ok!(rocblas_set_solution_fitness_query(h, null_mut()));
    // A stream of the caller's, and events around a call on it.
    let d = driver().unwrap();
    let (mut stream, mut start, mut stop) = (null_mut(), null_mut(), null_mut());
    unsafe {
        assert_eq!((d.cuStreamCreate)(&mut stream, 1), CUDA_SUCCESS);
        assert_eq!((d.cuEventCreate)(&mut start, 0), CUDA_SUCCESS);
        assert_eq!((d.cuEventCreate)(&mut stop, 0), CUDA_SUCCESS);
    }
    ok!(rocblas_set_stream(h, stream.cast()));
    let mut got = null_mut();
    ok!(rocblas_get_stream(h, &mut got));
    assert_eq!(got, stream.cast());
    ok!(rocblas_set_start_stop_events(h, start.cast(), stop.cast()));
    let x = values_f32(64, 1);
    let dx = upload(&x);
    let alpha = 2.0f32;
    ok!(rocblas_sscal(h, 64, &alpha, dx as *mut f32, 1));
    let mut ms = -1.0f32;
    unsafe {
        assert_eq!((d.cuStreamSynchronize)(stream), CUDA_SUCCESS);
        assert_eq!((d.cuEventElapsedTime)(&mut ms, start, stop), CUDA_SUCCESS);
    }
    assert!(ms >= 0.0);
    let got: Vec<f32> = download(dx, 64);
    assert!(got.iter().zip(&x).all(|(g, v)| *g == 2.0 * v));
    ok!(rocblas_set_start_stop_events(h, null_mut(), null_mut()));
    ok!(rocblas_set_stream(h, null_mut()));
    // Pointer modes of pointers.
    let dp = upload(&[1u8; 16]);
    assert_eq!(unsafe { rocblas_pointer_to_mode(dp as *mut c_void) }, 1);
    let host = [0u8; 4];
    assert_eq!(unsafe { rocblas_pointer_to_mode(host.as_ptr() as *mut c_void) }, 0);
    free(dp);
    ok!(rocblas_destroy_handle(h));
    unsafe {
        (d.cuEventDestroy_v2)(start);
        (d.cuEventDestroy_v2)(stop);
        (d.cuStreamDestroy_v2)(stream);
    }
}

#[test]
fn versions_statuses_and_initialization() {
    let Some((_l, h)) = setup() else { return };
    let mut len = 0;
    ok!(rocblas_get_version_string_size(&mut len));
    let mut buf = vec![0 as c_char; len];
    ok!(rocblas_get_version_string(buf.as_mut_ptr(), len));
    assert_eq!(string(buf.as_ptr()), "5.2.0.dabb6df2b9");
    assert_eq!(len, "5.2.0.dabb6df2b9".len() + 1);
    assert_eq!(unsafe { rocblas_get_version_string(buf.as_mut_ptr(), len - 1) }, rocblas_status_invalid_size);
    ok!(rocblas_get_commit_hash_string_size(&mut len));
    let mut buf = vec![0 as c_char; len];
    ok!(rocblas_get_commit_hash_string(buf.as_mut_ptr(), len));
    assert_eq!(string(buf.as_ptr()).len(), 40);
    assert_eq!(string(unsafe { rocblas_status_to_string(rocblas_status_success) }), "rocblas_status_success");
    assert_eq!(string(unsafe { rocblas_status_to_string(rocblas_status_invalid_size) }), "rocblas_status_invalid_size");
    assert_eq!(string(unsafe { rocblas_status_to_string(999) }), "<undefined rocblas_status value>");
    unsafe {
        rocblas_initialize();
        rocblas_shutdown();
    }
    ok!(rocblas_destroy_handle(h));
}

#[test]
fn vectors_and_matrices_go_to_the_device_and_back() {
    let Some((_l, h)) = setup() else { return };
    let x: Vec<f64> = values(12, 3);
    // Every other element of x into a dense device vector, and back to every third of y.
    let dv = upload(&[0f64; 6]);
    ok!(rocblas_set_vector(6, 8, x.as_ptr().cast(), 2, dv as *mut c_void, 1));
    let mut y = vec![0f64; 18];
    ok!(rocblas_get_vector_64(6, 8, dv as *const c_void, 1, y.as_mut_ptr().cast(), 3));
    for i in 0..6 {
        assert_eq!(y[3 * i], x[2 * i]);
    }
    // A 3 x 4 matrix of leading dimension 4 into one of 5, and back, asynchronously.
    let a: Vec<f32> = values_f32(16, 4);
    let dm = upload(&[0f32; 20]);
    ok!(rocblas_set_matrix_async(3, 4, 4, a.as_ptr().cast(), 4, dm as *mut c_void, 5, null_mut()));
    let mut b = vec![0f32; 12];
    ok!(rocblas_get_matrix_async_64(3, 4, 4, dm as *const c_void, 5, b.as_mut_ptr().cast(), 3, null_mut()));
    ok!(rocblas_set_matrix_64(3, 4, 4, a.as_ptr().cast(), 4, dm as *mut c_void, 5));
    let mut c = vec![0f32; 12];
    ok!(rocblas_get_matrix(3, 4, 4, dm as *const c_void, 5, c.as_mut_ptr().cast(), 3));
    unsafe { (driver().unwrap().cuCtxSynchronize)() };
    for j in 0..4 {
        for i in 0..3 {
            assert_eq!(b[i + 3 * j], a[i + 4 * j]);
            assert_eq!(c[i + 3 * j], a[i + 4 * j]);
        }
    }
    let mut z = vec![0f64; 6];
    ok!(rocblas_set_vector_async(6, 8, x.as_ptr().cast(), 1, dv as *mut c_void, 1, null_mut()));
    ok!(rocblas_get_vector_async(6, 8, dv as *const c_void, 1, z.as_mut_ptr().cast(), 1, null_mut()));
    ok!(rocblas_set_vector_64(6, 8, x.as_ptr().cast(), 1, dv as *mut c_void, 1));
    ok!(rocblas_set_vector_async_64(6, 8, x.as_ptr().cast(), 1, dv as *mut c_void, 1, null_mut()));
    ok!(rocblas_set_matrix_async_64(3, 4, 4, a.as_ptr().cast(), 4, dm as *mut c_void, 5, null_mut()));
    ok!(rocblas_get_matrix_64(3, 4, 4, dm as *const c_void, 5, c.as_mut_ptr().cast(), 3));
    ok!(rocblas_get_vector(6, 8, dv as *const c_void, 1, z.as_mut_ptr().cast(), 1));
    assert_eq!(&z[..], &x[..6]);
    // Bad sizes.
    assert_eq!(
        unsafe { rocblas_set_vector(6, 8, x.as_ptr().cast(), 0, dv as *mut c_void, 1) },
        rocblas_status_invalid_size
    );
    free(dv);
    free(dm);
    ok!(rocblas_destroy_handle(h));
}

#[test]
fn device_memory_is_queried_borrowed_and_replaced() {
    let Some((_l, h)) = setup() else { return };
    let mut size = 0;
    ok!(rocblas_get_device_memory_size(h, &mut size));
    assert_eq!(size, 1 << 20);
    assert!(unsafe { rocblas_is_managing_device_memory(h) });
    assert!(!unsafe { rocblas_is_user_managing_device_memory(h) });
    // A size query: an operation needing memory reports it, others report no change.
    assert_eq!(unsafe { rocblas_stop_device_memory_size_query(h, &mut size) }, rocblas_status_size_query_mismatch);
    ok!(rocblas_start_device_memory_size_query(h));
    assert!(unsafe { rocblas_is_device_memory_size_query(h) });
    let n = 40;
    let (alpha, beta) = (1.0f64, 0.0f64);
    let s = unsafe {
        rocblas_dgemmt(
            h,
            121,
            N,
            N,
            n,
            n,
            &alpha,
            std::ptr::dangling::<f64>(),
            n,
            std::ptr::dangling::<f64>(),
            n,
            &beta,
            std::ptr::dangling_mut::<f64>(),
            n,
        )
    };
    assert_eq!(s, rocblas_status_size_increased);
    let s = unsafe { rocblas_dscal(h, n, &alpha, std::ptr::dangling_mut::<f64>(), 1) };
    assert_eq!(s, rocblas_status_size_unchanged);
    assert_eq!(
        unsafe { rocblas_set_optimal_device_memory_size_impl(h, 2, 100usize, 200usize) },
        rocblas_status_size_unchanged
    );
    assert_eq!(
        unsafe { rocblas_set_optimal_device_memory_size_impl(h, 1, 1usize << 22) },
        rocblas_status_size_increased
    );
    ok!(rocblas_stop_device_memory_size_query(h, &mut size));
    assert_eq!(size, 1 << 22);
    assert_eq!(
        unsafe { rocblas_set_optimal_device_memory_size_impl(h, 1, 64usize) },
        rocblas_status_size_query_mismatch
    );
    // Borrowing, last in first out, the managed memory growing on demand.
    let mut m: *mut rocblas_device_malloc_base = null_mut();
    ok!(rocblas_device_malloc_alloc(h, &mut m, 3, 100usize, 0usize, 3usize << 20));
    assert!(unsafe { rocblas_device_malloc_success(m) });
    let (mut p0, mut p1, mut p2) = (null_mut(), null_mut(), null_mut());
    ok!(rocblas_device_malloc_get(m, 0, &mut p0));
    ok!(rocblas_device_malloc_get(m, 1, &mut p1));
    ok!(rocblas_device_malloc_get(m, 2, &mut p2));
    assert!(!p0.is_null() && p1.is_null() && p2 as usize == p0 as usize + 128);
    assert_eq!(unsafe { rocblas_device_malloc_ptr(m, &mut p1) }, rocblas_status_invalid_pointer);
    assert_eq!(unsafe { rocblas_device_malloc_get(m, 3, &mut p1) }, rocblas_status_invalid_pointer);
    // The memory is usable.
    let d = driver().unwrap();
    assert_eq!(unsafe { (d.cuMemsetD8_v2)(p2 as u64, 7, 3 << 20) }, CUDA_SUCCESS);
    let mut inner: *mut rocblas_device_malloc_base = null_mut();
    ok!(rocblas_device_malloc_alloc(h, &mut inner, 1, 64usize));
    let mut q = null_mut();
    ok!(rocblas_device_malloc_ptr(inner, &mut q));
    assert!(q as usize >= p2 as usize + (3 << 20));
    ok!(rocblas_device_malloc_free(inner));
    ok!(rocblas_device_malloc_free(m));
    assert_eq!(unsafe { rocblas_device_malloc_alloc(h, &mut m, 0) }, rocblas_status_invalid_size);
    // Memory of a set size: the user manages it, and borrowing more fails.
    ok!(rocblas_set_device_memory_size(h, 4096));
    assert!(unsafe { rocblas_is_user_managing_device_memory(h) });
    ok!(rocblas_get_device_memory_size(h, &mut size));
    assert_eq!(size, 4096);
    assert_eq!(unsafe { rocblas_device_malloc_alloc(h, &mut m, 1, 8192usize) }, rocblas_status_memory_error);
    // The caller's workspace: rocBLAS no longer manages memory; then back to managed.
    let ws = upload(&[0u8; 8192]);
    ok!(rocblas_set_workspace(h, ws as *mut c_void, 8192));
    assert!(!unsafe { rocblas_is_managing_device_memory(h) });
    ok!(rocblas_device_malloc_alloc(h, &mut m, 1, 1000usize));
    ok!(rocblas_device_malloc_ptr(m, &mut q));
    assert_eq!(q as u64, ws);
    ok!(rocblas_device_malloc_free(m));
    ok!(rocblas_set_workspace(h, null_mut(), 0));
    assert!(unsafe { rocblas_is_managing_device_memory(h) });
    free(ws);
    ok!(rocblas_destroy_handle(h));
}

/// C = alpha op(A) op(B) + beta C on the CPU, column-major, f64.
fn gemm_cpu(
    ta: bool,
    tb: bool,
    m: usize,
    n: usize,
    k: usize,
    alpha: f64,
    a: &[f64],
    lda: usize,
    b: &[f64],
    ldb: usize,
    beta: f64,
    c: &[f64],
    ldc: usize,
) -> Vec<f64> {
    let mut out = vec![0.0; m * n];
    for j in 0..n {
        for i in 0..m {
            let s: f64 = (0..k)
                .map(|p| {
                    let x = if ta { a[p + i * lda] } else { a[i + p * lda] };
                    let y = if tb { b[j + p * ldb] } else { b[p + j * ldb] };
                    x * y
                })
                .sum();
            out[i + j * m] = alpha * s + beta * c[i + j * ldc];
        }
    }
    out
}

#[test]
fn gemm_ex_solutions_are_cublas_algorithms() {
    let Some((_l, h)) = setup() else { return };
    let mut count = 0;
    ok!(rocblas_gemm_ex_get_solutions_by_type(
        h,
        rocblas_datatype_f32_r,
        rocblas_datatype_f32_r,
        rocblas_datatype_f32_r,
        0,
        null_mut(),
        &mut count
    ));
    assert_eq!(count, 24);
    let mut list = vec![-1; 30];
    let mut size = 30;
    ok!(rocblas_gemm_batched_ex_get_solutions_by_type(
        h,
        rocblas_datatype_f16_r,
        rocblas_datatype_f16_r,
        rocblas_datatype_f32_r,
        0,
        list.as_mut_ptr(),
        &mut size
    ));
    assert_eq!(list[..24], (1..=24).collect::<Vec<_>>()[..]);
    assert!(list[24..].iter().all(|&s| s == 0));
    assert_eq!(
        unsafe {
            rocblas_gemm_ex_get_solutions_by_type(
                h,
                rocblas_datatype_f32_r,
                rocblas_datatype_f32_r,
                rocblas_datatype_f32_r,
                0,
                null_mut(),
                null_mut(),
            )
        },
        rocblas_status_invalid_pointer
    );
    // A type combination rocBLAS lacks.
    assert_eq!(
        unsafe {
            rocblas_gemm_ex_get_solutions_by_type(
                h,
                rocblas_datatype_f32_r,
                rocblas_datatype_f16_r,
                rocblas_datatype_f64_r,
                0,
                null_mut(),
                &mut count,
            )
        },
        rocblas_status_not_implemented
    );
    // The solutions of a problem; each gives the product.
    let (m, n, k) = (33usize, 17usize, 9usize);
    let (a, b, c) = (values(m * k, 1), values(k * n, 2), values(m * n, 3));
    let (alpha, beta) = (1.5f64, -0.5f64);
    let (da, db, dc, dd) = (upload(&a), upload(&b), upload(&c), upload(&vec![0f64; m * n]));
    let f64r = rocblas_datatype_f64_r;
    let (mi, ni, ki) = (m as i32, n as i32, k as i32);
    let mut count = 0;
    ok!(rocblas_gemm_ex_get_solutions(
        h,
        N,
        N,
        mi,
        ni,
        ki,
        (&alpha as *const f64).cast(),
        da as *const c_void,
        f64r,
        mi,
        db as *const c_void,
        f64r,
        ki,
        (&beta as *const f64).cast(),
        dc as *const c_void,
        f64r,
        mi,
        dd as *mut c_void,
        f64r,
        mi,
        f64r,
        1,
        0,
        null_mut(),
        &mut count
    ));
    assert_eq!(count, 24);
    let mut count = 0;
    ok!(rocblas_gemm_strided_batched_ex_get_solutions(
        h,
        N,
        N,
        mi,
        ni,
        ki,
        (&alpha as *const f64).cast(),
        da as *const c_void,
        f64r,
        mi,
        0,
        db as *const c_void,
        f64r,
        ki,
        0,
        (&beta as *const f64).cast(),
        dc as *const c_void,
        f64r,
        mi,
        0,
        dd as *mut c_void,
        f64r,
        mi,
        0,
        1,
        f64r,
        1,
        0,
        null_mut(),
        &mut count
    ));
    assert_eq!(count, 24);
    let arrays = upload(&[da, db, dc, dd]);
    let mut count = 0;
    ok!(rocblas_gemm_batched_ex_get_solutions(
        h,
        N,
        N,
        mi,
        ni,
        ki,
        (&alpha as *const f64).cast(),
        arrays as *const c_void,
        f64r,
        mi,
        (arrays + 8) as *const c_void,
        f64r,
        ki,
        (&beta as *const f64).cast(),
        (arrays + 16) as *const c_void,
        f64r,
        mi,
        (arrays + 24) as *mut c_void,
        f64r,
        mi,
        1,
        f64r,
        1,
        0,
        null_mut(),
        &mut count
    ));
    assert_eq!(count, 24);
    free(arrays);
    let want = gemm_cpu(false, false, m, n, k, alpha, &a, m, &b, k, beta, &c, m);
    for solution in [0, 1, 7, 24] {
        ok!(rocblas_gemm_ex(
            h,
            N,
            N,
            mi,
            ni,
            ki,
            (&alpha as *const f64).cast(),
            da as *const c_void,
            f64r,
            mi,
            db as *const c_void,
            f64r,
            ki,
            (&beta as *const f64).cast(),
            dc as *const c_void,
            f64r,
            mi,
            dd as *mut c_void,
            f64r,
            mi,
            f64r,
            1,
            solution,
            0
        ));
        let mut got = vec![0f64; m * n];
        unsafe { (driver().unwrap().cuMemcpy)(got.as_mut_ptr() as u64, dd, m * n * 8) };
        for (g, w) in got.iter().zip(&want) {
            assert!((g - w).abs() < 1e-12, "solution {solution}: {g} not {w}");
        }
    }
    // An index that names no solution, checked alone with check_solution_index, or with the product.
    let bad = |index, flags| unsafe {
        rocblas_gemm_ex(
            h,
            N,
            N,
            mi,
            ni,
            ki,
            (&alpha as *const f64).cast(),
            da as *const c_void,
            f64r,
            mi,
            db as *const c_void,
            f64r,
            ki,
            (&beta as *const f64).cast(),
            dc as *const c_void,
            f64r,
            mi,
            dd as *mut c_void,
            f64r,
            mi,
            f64r,
            1,
            index,
            flags,
        )
    };
    assert_eq!(bad(25, 0), rocblas_status_invalid_value);
    assert_eq!(bad(25, 8), rocblas_status_invalid_value);
    assert_eq!(bad(3, 8), rocblas_status_success);
    for p in [da, db, dc, dd] {
        free(p);
    }
    ok!(rocblas_destroy_handle(h));
}

#[test]
fn gemm_ex_checks_its_arguments() {
    let Some((_l, h)) = setup() else { return };
    let f32r = rocblas_datatype_f32_r;
    let (alpha, beta, zero) = (1.0f32, 1.0f32, 0.0f32);
    let p = 64 as *mut c_void;
    let call = |ta, m: i32, ldc: i32, ldd: i32, c: *const c_void, d: *mut c_void, beta: &f32, ct, compute| unsafe {
        rocblas_gemm_ex(
            h,
            ta,
            N,
            m,
            4,
            4,
            (&alpha as *const f32).cast(),
            p,
            f32r,
            8,
            p,
            f32r,
            4,
            (beta as *const f32).cast(),
            c,
            ct,
            ldc,
            d,
            f32r,
            ldd,
            compute,
            0,
            0,
            0,
        )
    };
    // Nothing to do: no pointer is read.
    assert_eq!(call(N, 0, 8, 8, p, p, &beta, f32r, f32r), rocblas_status_success);
    assert_eq!(call(99, 4, 8, 8, p, p, &beta, f32r, f32r), rocblas_status_invalid_value);
    assert_eq!(call(N, -1, 8, 8, p, p, &beta, f32r, f32r), rocblas_status_invalid_size);
    assert_eq!(call(N, 4, 2, 8, p, p, &beta, f32r, f32r), rocblas_status_invalid_size);
    // C and D the same need the same leading dimension and type.
    assert_eq!(call(N, 4, 8, 9, p, p, &beta, f32r, f32r), rocblas_status_invalid_size);
    assert_eq!(call(N, 4, 8, 8, p, p, &beta, rocblas_datatype_f16_r, f32r), rocblas_status_invalid_value);
    // No C with beta 1, no D.
    assert_eq!(call(N, 4, 8, 8, null(), p, &beta, f32r, f32r), rocblas_status_invalid_pointer);
    assert_eq!(call(N, 4, 8, 8, p, null_mut(), &zero, f32r, f32r), rocblas_status_invalid_pointer);
    // Types rocBLAS lacks.
    assert_eq!(call(N, 4, 8, 8, p, p, &beta, f32r, rocblas_datatype_f64_r), rocblas_status_not_implemented);
    assert_eq!(
        unsafe {
            rocblas_gemm_ex(
                null_mut(),
                N,
                N,
                4,
                4,
                4,
                null(),
                null(),
                f32r,
                4,
                null(),
                f32r,
                4,
                null(),
                null(),
                f32r,
                4,
                null_mut(),
                f32r,
                4,
                f32r,
                0,
                0,
                0,
            )
        },
        rocblas_status_invalid_handle
    );
    ok!(rocblas_destroy_handle(h));
}

#[test]
fn gemm_ex_int8_and_separate_d() {
    let Some((_l, h)) = setup() else { return };
    // int8 products cuBLAS refuses (A not transposed, odd sizes) run on zlocm's kernel; D apart from C.
    let (m, n, k) = (5usize, 3usize, 7usize);
    let a: Vec<i8> = (0..m * k).map(|i| (i as i32 * 7 % 11 - 5) as i8).collect();
    let b: Vec<i8> = (0..k * n).map(|i| (i as i32 * 5 % 13 - 6) as i8).collect();
    let c: Vec<i32> = (0..m * n).map(|i| i as i32 - 4).collect();
    let (alpha, beta) = (3i32, 2i32);
    let (da, db, dc, dd) = (upload(&a), upload(&b), upload(&c), upload(&vec![0i32; (m + 1) * n]));
    let (i8r, i32r) = (rocblas_datatype_i8_r, rocblas_datatype_i32_r);
    ok!(rocblas_gemm_ex(
        h,
        N,
        N,
        m as i32,
        n as i32,
        k as i32,
        (&alpha as *const i32).cast(),
        da as *const c_void,
        i8r,
        m as i32,
        db as *const c_void,
        i8r,
        k as i32,
        (&beta as *const i32).cast(),
        dc as *const c_void,
        i32r,
        m as i32,
        dd as *mut c_void,
        i32r,
        m as i32 + 1,
        i32r,
        0,
        0,
        0
    ));
    let got: Vec<i32> = download(dd, (m + 1) * n);
    for j in 0..n {
        for i in 0..m {
            let s: i32 = (0..k).map(|p| a[i + p * m] as i32 * b[p + j * k] as i32).sum();
            assert_eq!(got[i + j * (m + 1)], alpha * s + beta * c[i + j * m], "D[{i},{j}]");
        }
        assert_eq!(got[m + j * (m + 1)], 0, "padding");
    }
    let c_after: Vec<i32> = download(dc, m * n);
    assert_eq!(c_after, c);
    // Strided batched int8, two batches, the second transposed nothing either.
    let batch = 2;
    let a2: Vec<i8> = a.iter().chain(a.iter().rev()).copied().collect();
    let (da, dc) = (upload(&a2), upload(&vec![0i32; m * n * batch]));
    let db2 = upload(&[b.clone(), b.clone()].concat());
    let zero = 0i32;
    ok!(rocblas_gemm_strided_batched_ex(
        h,
        N,
        N,
        m as i32,
        n as i32,
        k as i32,
        (&alpha as *const i32).cast(),
        da as *const c_void,
        i8r,
        m as i32,
        (m * k) as i64,
        db2 as *const c_void,
        i8r,
        k as i32,
        (k * n) as i64,
        (&zero as *const i32).cast(),
        dc as *const c_void,
        i32r,
        m as i32,
        (m * n) as i64,
        dc as *mut c_void,
        i32r,
        m as i32,
        (m * n) as i64,
        batch as i32,
        i32r,
        0,
        0,
        0
    ));
    let got: Vec<i32> = download(dc, m * n * batch);
    for (bi, ab) in a2.chunks(m * k).enumerate() {
        for j in 0..n {
            for i in 0..m {
                let s: i32 = (0..k).map(|p| ab[i + p * m] as i32 * b[p + j * k] as i32).sum();
                assert_eq!(got[bi * m * n + i + j * m], alpha * s);
            }
        }
    }
    for p in [da, db, db2] {
        free(p);
    }
    // Half precision with float compute, scalars on the device.
    let (m, n, k) = (8usize, 6usize, 16usize);
    let (af, bf) = (values(m * k, 5), values(k * n, 6));
    let round = |x: f64| (x * 64.0).round() / 64.0;
    let (ha, hb): (Vec<u16>, Vec<u16>) =
        (af.iter().map(|&x| half(round(x) as f32)).collect(), bf.iter().map(|&x| half(round(x) as f32)).collect());
    let (da, db, dd) = (upload(&ha), upload(&hb), upload(&vec![0u16; m * n]));
    let dalpha = upload(&[1.0f32]);
    let dbeta = upload(&[0.0f32]);
    ok!(rocblas_set_pointer_mode(h, 1));
    let f16r = rocblas_datatype_f16_r;
    ok!(rocblas_gemm_ex(
        h,
        T,
        N,
        m as i32,
        n as i32,
        k as i32,
        dalpha as *const c_void,
        da as *const c_void,
        f16r,
        k as i32,
        db as *const c_void,
        f16r,
        k as i32,
        dbeta as *const c_void,
        dd as *const c_void,
        f16r,
        m as i32,
        dd as *mut c_void,
        f16r,
        m as i32,
        rocblas_datatype_f32_r,
        0,
        0,
        0
    ));
    ok!(rocblas_set_pointer_mode(h, 0));
    let got: Vec<u16> = download(dd, m * n);
    for j in 0..n {
        for i in 0..m {
            let s: f64 = (0..k).map(|p| round(af[p + i * k]) * round(bf[p + j * k])).sum();
            assert!((from_f16(got[i + j * m]) as f64 - s).abs() < 1e-2 * (1.0 + s.abs()), "D[{i},{j}]");
        }
    }
    for p in [da, db, dalpha, dbeta] {
        free(p);
    }
    ok!(rocblas_destroy_handle(h));
}

#[test]
fn level1_ex_refuses_type_combinations_rocblas_lacks() {
    let Some((_l, h)) = setup() else { return };
    let (x, y, alpha) = (upload(&[1f64; 4]), upload(&[1f32; 4]), 1.0f64);
    let (f64r, f32r) = (rocblas_datatype_f64_r, rocblas_datatype_f32_r);
    assert_eq!(
        unsafe {
            rocblas_axpy_ex(
                h,
                4,
                (&alpha as *const f64).cast(),
                f64r,
                x as *const c_void,
                f64r,
                1,
                y as *mut c_void,
                f32r,
                1,
                f64r,
            )
        },
        rocblas_status_not_implemented
    );
    // Empty reductions give 0.
    let mut r = 5.0f64;
    ok!(rocblas_dot_ex(
        h,
        0,
        x as *const c_void,
        f64r,
        1,
        x as *const c_void,
        f64r,
        1,
        (&mut r as *mut f64).cast(),
        f64r,
        f64r
    ));
    assert_eq!(r, 0.0);
    let mut r = 5.0f64;
    ok!(rocblas_nrm2_ex(h, 4, x as *const c_void, f64r, -1, (&mut r as *mut f64).cast(), f64r, f64r));
    assert_eq!(r, 0.0);
    assert_eq!(
        unsafe {
            rocblas_dot_ex(h, 4, null(), f64r, 1, x as *const c_void, f64r, 1, (&mut r as *mut f64).cast(), f64r, f64r)
        },
        rocblas_status_invalid_pointer
    );
    free(x);
    free(y);
    ok!(rocblas_destroy_handle(h));
}

/// Sets `var` for handles made while the test holds the lock.
fn with_env(var: &str, value: &str, f: impl FnOnce()) {
    unsafe { std::env::set_var(var, value) };
    f();
    unsafe { std::env::remove_var(var) };
}

#[test]
fn check_numerics_fails_on_nan() {
    let lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !context() {
        return;
    }
    let mut h = null_mut();
    // Fail and warn.
    with_env("ROCBLAS_CHECK_NUMERICS", "6", || {
        assert_eq!(unsafe { rocblas_create_handle(&mut h) }, rocblas_status_success);
    });
    drop(lock);
    let mut x = vec![1f32; 8];
    let dy = upload(&[2f32; 8]);
    let alpha = 1.0f32;
    let dx = upload(&x);
    ok!(rocblas_saxpy(h, 8, &alpha, dx as *const f32, 1, dy as *mut f32, 1));
    x[3] = f32::NAN;
    let dn = upload(&x);
    assert_eq!(
        unsafe { rocblas_saxpy(h, 8, &alpha, dn as *const f32, 1, dy as *mut f32, 1) },
        rocblas_status_check_numerics_fail
    );
    for p in [dx, dy, dn] {
        free(p);
    }
    ok!(rocblas_destroy_handle(h));
}

/// The logging layers, in a child process (they are read once): trace, bench and profile lines of a few calls.
#[test]
fn logging_layers_write_their_files() {
    if std::env::var_os("ZLOCM_ROCBLAS_LOG_CHILD").is_some() {
        let Some((_l, h)) = setup() else { return };
        let (dx, alpha) = (upload(&[1f32; 4]), 2.0f32);
        for _ in 0..2 {
            ok!(rocblas_sscal(h, 4, &alpha, dx as *mut f32, 1));
        }
        free(dx);
        ok!(rocblas_destroy_handle(h));
        rocblas_shutdown();
        return;
    }
    let _l = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !context() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("zlocm-rocblas-log-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (trace, bench, profile) = (dir.join("trace"), dir.join("bench"), dir.join("profile"));
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "logging_layers_write_their_files", "--test-threads=1"])
        .env("ZLOCM_ROCBLAS_LOG_CHILD", "1")
        .env("ROCBLAS_LAYER", "7")
        .env("ROCBLAS_LOG_TRACE_PATH", &trace)
        .env("ROCBLAS_LOG_BENCH_PATH", &bench)
        .env("ROCBLAS_LOG_PROFILE_PATH", &profile)
        .status()
        .unwrap();
    assert!(status.success());
    let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap_or_default();
    let (t, b, p) = (read(&trace), read(&bench), read(&profile));
    std::fs::remove_dir_all(&dir).ok();
    assert!(t.lines().any(|l| l.starts_with("rocblas_sscal,4,2,0x")), "trace: {t}");
    assert!(b.lines().any(|l| l.starts_with("./rocblas-bench -f sscal --n 4 --alpha 2")), "bench: {b}");
    assert!(p.contains("rocblas_function: \"rocblas_sscal\"") && p.contains("call_count: 2"), "profile: {p}");
}

/// rocblas_abort ends the process abnormally (in a child).
#[test]
fn abort_aborts() {
    if std::env::var_os("ZLOCM_ROCBLAS_ABORT_CHILD").is_some() {
        rocblas_abort();
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "abort_aborts", "--test-threads=1"])
        .env("ZLOCM_ROCBLAS_ABORT_CHILD", "1")
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(!status.success());
}
