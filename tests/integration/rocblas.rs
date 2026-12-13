//! zlocm's rocBLAS beyond its BLAS functions (those are `rocblas_blas.rs`): handles and their stream, modes and
//! events, the device memory API (size queries, borrowing, user memory), host / device copies, versions and statuses,
//! gemm_ex's solutions, checks and int8 products, the numerics checks and the logging layers, on this machine's cuBLAS
//! against the CPU. Each test fails without a CUDA device or cuBLAS. They run one at a time: some
//! set environment variables handles read.
#![allow(non_upper_case_globals, clippy::too_many_arguments)]

#[path = "common/require.rs"]
mod require;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_rocblas::aux::{rocblas_abort, rocblas_shutdown};
use zlocm_rocblas::*;
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::{rocblas_device_malloc_base, rocblas_float_complex, rocblas_handle, rocblas_status};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/num.rs"]
mod num;
#[path = "common/rocm.rs"]
mod rocm;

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
    fn rocblas_set_batch_alpha_stride(handle: rocblas_handle, stride: i64) -> rocblas_status;
    fn rocblas_get_batch_alpha_stride(handle: rocblas_handle, stride: *mut i64) -> rocblas_status;
    fn rocblas_herk_ex(
        handle: rocblas_handle,
        uplo: u32,
        trans: u32,
        n: i32,
        k: i32,
        alpha: *const c_void,
        a: *const c_void,
        a_type: u32,
        lda: i32,
        beta: *const c_void,
        c: *mut c_void,
        c_type: u32,
        ldc: i32,
        compute: u32,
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
    // ROCm's own rocBLAS, whose solutions zlocm's answers with.
    rocm::blas();
    let mut h = null_mut();
    unsafe { rocblas_device_malloc_set_default_memory_size(1 << 20) };
    match unsafe { rocblas_create_handle(&mut h) } {
        rocblas_status_success => Some((lock, h)),
        s => {
            require::missing(&format!("cuBLAS (status {s})"), require::TOOLKIT);
        }
    }
}

fn string(p: *const c_char) -> String {
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

#[test]
fn rocm714_batch_alpha_stride_updates_each_vector() {
    let Some((_lock, h)) = setup() else { return };
    let mut stride = -1;
    ok!(rocblas_get_batch_alpha_stride(h, &mut stride));
    assert_eq!(stride, 0);
    ok!(rocblas_set_batch_alpha_stride(h, 2));
    ok!(rocblas_get_batch_alpha_stride(h, &mut stride));
    assert_eq!(stride, 2);
    ok!(rocblas_set_pointer_mode(h, 1));
    let alpha = upload(&[2.0f32, f32::NAN, -1.0]);
    let x = upload(&[1.0f32, 2.0, 3.0, 4.0]);
    let y = upload(&[10.0f32, 20.0, 30.0, 40.0]);
    ok!(rocblas_saxpy_strided_batched(h, 2, alpha as _, x as _, 1, 2, y as _, 1, 2, 2));
    assert_eq!(download::<f32>(y, 4), [12.0, 24.0, 27.0, 36.0]);
    let y = upload(&[10.0f32, 20.0, 30.0, 40.0]);
    let ty = rocblas_datatype_f32_r;
    ok!(rocblas_axpy_strided_batched_ex(h, 2, alpha as _, ty, x as _, ty, 1, 2, y as _, ty, 1, 2, 2, ty));
    assert_eq!(download::<f32>(y, 4), [12.0, 24.0, 27.0, 36.0]);
    free(x);
    free(alpha);
    ok!(rocblas_destroy_handle(h));
}

#[test]
fn rocm714_herk_ex_rounds_after_complex_f64_accumulation() {
    let Some((_lock, h)) = setup() else { return };
    let a = upload(&[[1.0f32, 1.0], [2.0, 0.0], [0.0, 3.0], [1.0, -1.0]]);
    let initial = [[2.0, 9.0], [91.0, 92.0], [95.0, 96.0], [4.0, -2.0], [-4.0, 8.0], [97.0, 98.0]];
    let expected = [[23.0, 0.0], [91.0, 92.0], [95.0, 96.0], [0.0, 9.0], [10.0, 0.0], [97.0, 98.0]];
    let (alpha, beta) = (2.0f64, 0.5f64);
    let run = |out: u64, c_type| {
        ok!(rocblas_herk_ex(
            h,
            121,
            N,
            2,
            2,
            (&raw const alpha).cast(),
            a as _,
            rocblas_datatype_f32_c,
            2,
            (&raw const beta).cast(),
            out as _,
            c_type,
            3,
            rocblas_datatype_f64_c,
        ));
    };
    let out = upload(&initial);
    run(out, rocblas_datatype_f64_c);
    assert_eq!(download::<[f64; 2]>(out, initial.len()), expected);
    let out = upload(&initial.map(|p| p.map(|x| x as f32)));
    run(out, rocblas_datatype_f32_c);
    assert_eq!(download::<[f32; 2]>(out, initial.len()), expected.map(|p| p.map(|x| x as f32)));
    free(a);
    ok!(rocblas_destroy_handle(h));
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
    // dot_ex reports rocBLAS's reduction workspace; gemmt (rocBLAS's RETURN_ZERO_DEVICE_MEMORY_SIZE_IF_QUERIED,
    // before its argument checks) and scal none.
    let mut r = 0f64;
    let x = std::ptr::dangling::<f64>().cast::<c_void>();
    let f64r = rocblas_datatype_f64_r;
    let s = unsafe { rocblas_dot_ex(h, n, x, f64r, 1, x, f64r, 1, (&mut r as *mut f64).cast(), f64r, f64r) };
    assert_eq!(s, rocblas_status_size_increased);
    let s = unsafe { rocblas_dgemmt(h, 121, N, N, -1, n, &alpha, null(), n, null(), n, &beta, null_mut(), n) };
    assert_eq!(s, rocblas_status_size_unchanged);
    let s = unsafe { rocblas_dscal(h, n, &alpha, std::ptr::dangling_mut::<f64>(), 1) };
    assert_eq!(s, rocblas_status_size_unchanged);
    // 128 + 256 bytes (64-byte multiples) is more than dot_ex's 64.
    assert_eq!(
        unsafe { rocblas_set_optimal_device_memory_size_impl(h, 2, 100usize, 200usize) },
        rocblas_status_size_increased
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

/// ROCm's own librocblas (`rocm::blas`), opened as zlocm-rocblas opens it (the same library, loaded once), and a
/// handle of its own.
fn real() -> (&'static libloading::os::unix::Library, *mut c_void) {
    static LIB: std::sync::OnceLock<libloading::os::unix::Library> = std::sync::OnceLock::new();
    let lib = LIB.get_or_init(|| {
        let path = std::env::var("ZLOCM_ROCBLAS").expect("rocm::blas sets ZLOCM_ROCBLAS");
        // RTLD_NOW | RTLD_LOCAL | RTLD_DEEPBIND, as zlocm-rocblas opens it.
        unsafe { libloading::os::unix::Library::open(Some(path), 2 | 8) }.expect("ROCm's librocblas")
    });
    let create: libloading::os::unix::Symbol<unsafe extern "C" fn(*mut *mut c_void) -> rocblas_status> =
        unsafe { lib.get(b"rocblas_create_handle\0") }.unwrap();
    let mut h = null_mut();
    assert_eq!(unsafe { create(&mut h) }, rocblas_status_success);
    (lib, h)
}

#[test]
fn destroying_an_unused_handle_leaves_the_vendor_loader_uninitialized() {
    const CHILD: &str = "ZLOCM_ROCBLAS_UNUSED_HANDLE_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let exe = std::env::current_exe().unwrap();
        let status = std::process::Command::new(&exe)
            .args(["--exact", "destroying_an_unused_handle_leaves_the_vendor_loader_uninitialized", "--nocapture"])
            .env(CHILD, "1")
            .env("ZLOCM_ROCBLAS", exe.join("unavailable"))
            .env("ZLOCM_ARCH", "gfx950")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    if !context() {
        return;
    }
    let mut handle = null_mut();
    ok!(rocblas_create_handle(&mut handle));
    ok!(rocblas_destroy_handle(handle));

    let Some((_lock, handle)) = setup() else { return };
    let ty = rocblas_datatype_f32_r;
    let mut count = 0;
    ok!(rocblas_gemm_ex_get_solutions_by_type(handle, ty, ty, ty, 0, null_mut(), &mut count));
    assert!(count > 1);
    ok!(rocblas_destroy_handle(handle));
}

/// The solutions are ROCm's rocBLAS's, on gfx950: the lists of `get_solutions` and `get_solutions_by_type` are its
/// library's, each listed solution gives the product (on cuBLAS), an index it does not have is an invalid value
/// (checked alone or with the product), and the fitness query is answered as rocBLAS answers it, nothing computed.
#[test]
fn gemm_ex_solutions_are_amds() {
    let Some((_l, h)) = setup() else { return };
    let (lib, rh) = real();
    type ByType = unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, *mut i32, *mut i32) -> rocblas_status;
    let real_by_type: libloading::os::unix::Symbol<ByType> =
        unsafe { lib.get(b"rocblas_gemm_ex_get_solutions_by_type\0") }.unwrap();
    for (input, output, compute) in [
        (rocblas_datatype_f32_r, rocblas_datatype_f32_r, rocblas_datatype_f32_r),
        (rocblas_datatype_f16_r, rocblas_datatype_f16_r, rocblas_datatype_f32_r),
        (rocblas_datatype_f16_r, rocblas_datatype_f16_r, rocblas_datatype_f16_r),
        (rocblas_datatype_bf16_r, rocblas_datatype_bf16_r, rocblas_datatype_f32_r),
        (rocblas_datatype_f64_r, rocblas_datatype_f64_r, rocblas_datatype_f64_r),
    ] {
        let (mut count, mut want) = (0, 0);
        ok!(rocblas_gemm_ex_get_solutions_by_type(h, input, output, compute, 0, null_mut(), &mut count));
        assert_eq!(unsafe { real_by_type(rh, input, output, compute, 0, null_mut(), &mut want) }, 0);
        assert_eq!(count, want, "solutions of {input} {output} {compute}");
        assert!(count > 1, "{count} solutions of {input} {output} {compute}");
        let (mut got, mut list) = (vec![0; count as usize], vec![0; count as usize]);
        ok!(rocblas_gemm_ex_get_solutions_by_type(h, input, output, compute, 0, got.as_mut_ptr(), &mut count));
        assert_eq!(unsafe { real_by_type(rh, input, output, compute, 0, list.as_mut_ptr(), &mut want) }, 0);
        assert_eq!(got, list);
    }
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
    // The solutions of a problem; some give the product.
    let (m, n, k) = (33usize, 17usize, 9usize);
    let (a, b, c) = (values(m * k, 1), values(k * n, 2), values(m * n, 3));
    let (alpha, beta) = (1.5f64, -0.5f64);
    let (da, db, dc, dd) = (upload(&a), upload(&b), upload(&c), upload(&vec![0f64; m * n]));
    let f64r = rocblas_datatype_f64_r;
    let (mi, ni, ki) = (m as i32, n as i32, k as i32);
    type GetSolutions = unsafe extern "C" fn(
        *mut c_void,
        u32,
        u32,
        i32,
        i32,
        i32,
        *const c_void,
        *const c_void,
        u32,
        i32,
        *const c_void,
        u32,
        i32,
        *const c_void,
        *const c_void,
        u32,
        i32,
        *mut c_void,
        u32,
        i32,
        u32,
        u32,
        u32,
        *mut i32,
        *mut i32,
    ) -> rocblas_status;
    let list = |handle: *mut c_void, f: GetSolutions| {
        let mut count = 0;
        let call = |out: *mut i32, count: &mut i32| unsafe {
            f(
                handle,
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
                out,
                count,
            )
        };
        assert_eq!(call(null_mut(), &mut count), rocblas_status_success);
        let mut out = vec![0; count as usize];
        assert_eq!(call(out.as_mut_ptr(), &mut count), rocblas_status_success);
        out
    };
    let real_list: libloading::os::unix::Symbol<GetSolutions> =
        unsafe { lib.get(b"rocblas_gemm_ex_get_solutions\0") }.unwrap();
    // zlocm's function under the C signature (a handle is a pointer, the enumerations 32-bit).
    let own: GetSolutions = unsafe { std::mem::transmute(rocblas_gemm_ex_get_solutions as *const ()) };
    let solutions = list(h.cast(), own);
    assert_eq!(solutions, list(rh, *real_list));
    assert!(!solutions.is_empty());
    let gemm = |index: i32, flags: u32| unsafe {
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
    let want = gemm_cpu(false, false, m, n, k, alpha, &a, m, &b, k, beta, &c, m);
    let step = solutions.len() / 4 + 1;
    for &solution in [0].iter().chain(solutions.iter().step_by(step)) {
        let mut got = vec![0f64; m * n];
        let zeros = upload(&got);
        unsafe { (driver().unwrap().cuMemcpy)(dd, zeros, m * n * 8) };
        free(zeros);
        assert_eq!(gemm(solution, 0), rocblas_status_success, "solution {solution}");
        unsafe { (driver().unwrap().cuMemcpy)(got.as_mut_ptr() as u64, dd, m * n * 8) };
        for (g, w) in got.iter().zip(&want) {
            assert!((g - w).abs() < 1e-12, "solution {solution}: {g} not {w}");
        }
        // check_solution_index: checked, nothing computed.
        assert_eq!(gemm(solution, 8), rocblas_status_success, "solution {solution} checked");
    }
    // An index that names no solution, checked alone with check_solution_index, or with the product.
    let none = i32::MIN + 7;
    assert!(!solutions.contains(&none));
    assert_eq!(gemm(none, 0), rocblas_status_invalid_value);
    assert_eq!(gemm(none, 8), rocblas_status_invalid_value);
    // The fitness query: rocBLAS's answer, and D not written.
    let marker = upload(&vec![7f64; m * n]);
    unsafe { (driver().unwrap().cuMemcpy)(dd, marker, m * n * 8) };
    let mut fitness = 1.0;
    ok!(rocblas_set_solution_fitness_query(h, &mut fitness));
    assert_eq!(fitness, f64::MIN);
    assert_eq!(gemm(0, 0), rocblas_status_success);
    assert_ne!(fitness, f64::MIN, "the fitness of the solution rocBLAS picks");
    ok!(rocblas_set_solution_fitness_query(h, null_mut()));
    assert_eq!(read::<f64>(dd, m * n), vec![7f64; m * n], "nothing computed while the fitness is queried");
    for p in [da, db, dc, dd, marker] {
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

/// dot_ex, dotc_ex and nrm2_ex over many blocks (rocBLAS's two-pass reduction): a million elements with negative
/// and positive increments, float into double and half accumulated in float, against the CPU; the size query
/// reports rocBLAS's workspace (a partial result per 512 elements, and one more).
#[test]
fn level1_ex_reductions_over_many_blocks() {
    let Some((_l, h)) = setup() else { return };
    let n = 1_000_000usize;
    let xs: Vec<f32> = (0..2 * n).map(|i| ((i * 7919) % 1000) as f32 / 1000.0 - 0.5).collect();
    let ys: Vec<f32> = (0..n).map(|i| ((i * 104729) % 997) as f32 / 997.0 - 0.5).collect();
    let (x, y) = (upload(&xs), upload(&ys));
    let (f32r, f64r, f16r) = (rocblas_datatype_f32_r, rocblas_datatype_f64_r, rocblas_datatype_f16_r);
    // x with increment -2 (from its last element), y with 1: element i pairs x[2 (n - 1 - i)] with y[i].
    let want: f64 = (0..n).map(|i| xs[2 * (n - 1 - i)] as f64 * ys[i] as f64).sum();
    let mut r = 0f64;
    ok!(rocblas_dot_ex(
        h,
        n as i32,
        x as *const c_void,
        f32r,
        -2,
        y as *const c_void,
        f32r,
        1,
        (&mut r as *mut f64).cast(),
        f64r,
        f64r
    ));
    assert!((r - want).abs() <= 1e-9 * want.abs().max(1.0), "sdd dot {r} {want}");
    let want = xs.iter().step_by(2).map(|v| (*v as f64).powi(2)).sum::<f64>().sqrt();
    let mut r = 0f32;
    ok!(rocblas_nrm2_ex(h, n as i32, x as *const c_void, f32r, 2, (&mut r as *mut f32).cast(), f32r, f32r));
    assert!((r as f64 - want).abs() <= 1e-5 * want, "nrm2 {r} {want}");
    // Complex: x as n / 2 complex floats, conjugated.
    let m = n / 2;
    let mut cr = [0f32; 2];
    ok!(rocblas_dotc_ex(
        h,
        m as i32,
        x as *const c_void,
        rocblas_datatype_f32_c,
        1,
        y as *const c_void,
        rocblas_datatype_f32_c,
        1,
        cr.as_mut_ptr().cast(),
        rocblas_datatype_f32_c,
        rocblas_datatype_f32_c
    ));
    let (mut re, mut im) = (0f64, 0f64);
    for i in 0..m {
        let (a, b) = (xs[2 * i] as f64, -(xs[2 * i + 1] as f64));
        let (c, d) = (ys[2 * i] as f64, ys[2 * i + 1] as f64);
        re += a * c - b * d;
        im += a * d + b * c;
    }
    assert!((cr[0] as f64 - re).abs() <= 1e-3 && (cr[1] as f64 - im).abs() <= 1e-3, "cdotc {cr:?} {re} {im}");
    // Half x and y, accumulated in float: 300000 elements of 0.5 * 0.25.
    let k = 300_000usize;
    let hx = upload(&vec![0x3800u16; k]);
    let hy = upload(&vec![0x3400u16; k]);
    let mut hr = 0u16;
    ok!(rocblas_dot_ex(
        h,
        k as i32,
        hx as *const c_void,
        f16r,
        1,
        hy as *const c_void,
        f16r,
        1,
        (&mut hr as *mut u16).cast(),
        f16r,
        f32r
    ));
    // 37500 rounds to 37504 in half (0x7894).
    assert_eq!(hr, 0x7894, "hhs dot");
    // The size query: rocBLAS's workspace for the execution type.
    let mut q = 0f64;
    ok!(rocblas_start_device_memory_size_query(h));
    let st = unsafe {
        rocblas_dot_ex(
            h,
            n as i32,
            x as *const c_void,
            f32r,
            1,
            y as *const c_void,
            f32r,
            1,
            (&mut q as *mut f64).cast(),
            f64r,
            f64r,
        )
    };
    assert_eq!(st, rocblas_status_size_increased);
    let mut size = 0usize;
    ok!(rocblas_stop_device_memory_size_query(h, &mut size));
    assert_eq!(size, (((n - 1) / 512 + 2) * 8).div_ceil(64) * 64);
    for p in [x, y, hx, hy] {
        free(p);
    }
    ok!(rocblas_destroy_handle(h));
}

/// hgemm and gemm_ex's half compute type sum in half, as the Tensile kernels rocBLAS picks for them on gfx950 (HB,
/// v_pk_fma_f16): 3000 products of ones stop at 2048 (2048 + 1 rounds to 2048), with host and device scalars (alpha
/// 1, beta 0.5 of C 2: 2048 + 1 rounds to 2048 again).
#[test]
fn half_gemms_sum_in_half() {
    let Some((_l, h)) = setup() else { return };
    let k = 3000usize;
    let (one, half_, two) = (0x3c00u16, 0x3800u16, 0x4000u16);
    let a = upload(&vec![one; 2 * k]);
    // 2048 + 0.5 x 2 = 2049, which rounds to 2048 in half (0x6800).
    let want = 0x6800u16;
    for device in [false, true] {
        ok!(rocblas_set_pointer_mode(h, u32::from(device)));
        let (alpha, beta) = if device { (upload(&[one]), upload(&[half_])) } else { (0, 0) };
        let (ap, bp): (*const u16, *const u16) =
            if device { (alpha as _, beta as _) } else { (&one as *const u16, &half_ as *const u16) };
        // Two batches of a 1 x 1 product, strided.
        let c = upload(&[two, two]);
        ok!(rocblas_hgemm_strided_batched(
            h,
            N,
            N,
            1,
            1,
            k as i32,
            ap.cast(),
            a as _,
            1,
            k as i64,
            a as _,
            k as i32,
            k as i64,
            bp.cast(),
            c as _,
            1,
            1,
            2
        ));
        assert_eq!(read::<u16>(c, 2), vec![want; 2], "hgemm_strided_batched device {device}");
        let (c, d) = (upload(&[two]), upload(&[0u16]));
        let f16r = rocblas_datatype_f16_r;
        ok!(rocblas_gemm_ex(
            h,
            N,
            N,
            1,
            1,
            k as i32,
            ap.cast(),
            a as _,
            f16r,
            1,
            a as _,
            f16r,
            k as i32,
            bp.cast(),
            c as _,
            f16r,
            1,
            d as _,
            f16r,
            1,
            f16r,
            0,
            0,
            0
        ));
        assert_eq!(read::<u16>(d, 1), vec![want], "gemm_ex f16 compute device {device}");
        if device {
            free(alpha);
            free(beta);
        }
    }
    ok!(rocblas_set_pointer_mode(h, 0));
    free(a);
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
    drop(lock);
}

/// The numerics checks' lines in the info mode (in a child, its standard error read): the operands rocBLAS checks
/// of each function, in its order, before and after the call, by the function's name, its quick returns checking
/// nothing, and the batches of strided and pointer-array operands.
#[test]
fn check_numerics_reports_operands_as_rocblas() {
    if std::env::var_os("ZLOCM_ROCBLAS_NUMERICS_CHILD").is_some() {
        let Some((_l, h)) = setup() else { return };
        let (one, zero, two) = (1f32, 0f32, 2f32);
        let (x, y) = (upload(&[1f32; 4]), upload(&[2f32; 4]));
        ok!(rocblas_saxpy(h, 4, &one, x as *const f32, 1, y as *mut f32, 1));
        // alpha 0 in host pointer mode: a quick return.
        ok!(rocblas_saxpy(h, 4, &zero, x as *const f32, 1, y as *mut f32, 1));
        let a = upload(&[1f32, 1., 1., 1., f32::NAN, 1., 1., 1.]);
        let (b, c) = (upload(&[1f32; 8]), upload(&[1f32; 8]));
        let (pa, pb, pc) = (a as *const f32, b as *const f32, c as *mut f32);
        ok!(rocblas_sgemm_strided_batched(h, N, N, 2, 2, 2, &one, pa, 2, 4, pb, 2, 4, &zero, pc, 2, 4, 2));
        let (x0, x1) = (upload(&[1f32; 4]), upload(&[1f32, f32::INFINITY, 1., 1.]));
        let xs = upload(&[x0, x1]);
        ok!(rocblas_sscal_batched(h, 4, &two, xs as *const *mut f32, 1, 2));
        let d = upload(&[0.5f32; 4]);
        let (one_v, zero_v) = ((&one as *const f32).cast::<c_void>(), (&zero as *const f32).cast::<c_void>());
        ok!(rocblas_gemm_ex(
            h,
            N,
            N,
            2,
            2,
            2,
            one_v,
            b as *const c_void,
            rocblas_datatype_f32_r,
            2,
            b as *const c_void,
            rocblas_datatype_f32_r,
            2,
            zero_v,
            c as *const c_void,
            rocblas_datatype_f32_r,
            2,
            d as *mut c_void,
            rocblas_datatype_f32_r,
            2,
            rocblas_datatype_f32_r,
            0,
            0,
            0
        ));
        // trsm with alpha 0 in host pointer mode: B is zeroed, nothing checked.
        ok!(rocblas_strsm(h, 141, 121, N, 131, 2, 2, &zero, b as *const f32, 2, c as *mut f32, 2));
        for p in [x, y, a, b, c, x0, x1, xs, d] {
            free(p);
        }
        ok!(rocblas_destroy_handle(h));
        return;
    }
    let _l = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !context() {
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "check_numerics_reports_operands_as_rocblas", "--test-threads=1", "--nocapture"])
        .env("ZLOCM_ROCBLAS_NUMERICS_CHILD", "1")
        .env("ROCBLAS_CHECK_NUMERICS", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    let err = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<&str> = err.lines().filter(|l| l.starts_with("Function name:")).collect();
    let line = |name: &str, input: bool, [nan, zero, inf]: [u8; 3]| {
        let io = if input { "Input" } else { "Output" };
        format!("Function name:\t{name} :- {io} :\t has_NaN {nan} has_zero {zero} has_Inf {inf} has_denorm 0")
    };
    let clean = [0, 0, 0];
    let want = [
        // axpy: x and y before, y after.
        line("rocblas_saxpy", true, clean),
        line("rocblas_saxpy", true, clean),
        line("rocblas_saxpy", false, clean),
        // gemm: A (its second batch's NaN), B and C before, C after.
        line("rocblas_sgemm_strided_batched", true, [1, 0, 0]),
        line("rocblas_sgemm_strided_batched", true, clean),
        line("rocblas_sgemm_strided_batched", true, clean),
        line("rocblas_sgemm_strided_batched", false, [1, 0, 0]),
        // scal: x (an array of pointers, its second batch's Inf) before and after.
        line("rocblas_sscal_batched", true, [0, 0, 1]),
        line("rocblas_sscal_batched", false, [0, 0, 1]),
        // gemm_ex: a, b and c before, d after.
        line("rocblas_gemm_ex", true, clean),
        line("rocblas_gemm_ex", true, clean),
        line("rocblas_gemm_ex", true, clean),
        line("rocblas_gemm_ex", false, clean),
    ];
    assert_eq!(lines, want, "stderr: {err}");
}

/// The logging layers, in a child process (they are read once): the lines of a few calls as rocBLAS writes them,
/// and the internal layer's file opened and left empty.
#[test]
fn logging_layers_write_their_files() {
    if std::env::var_os("ZLOCM_ROCBLAS_LOG_CHILD").is_some() {
        let Some((_l, h)) = setup() else { return };
        let (dx, dy, dc) = (upload(&[1f32; 4]), upload(&[1f32; 4]), upload(&[1f32; 8]));
        let alpha = 2.0f32;
        for _ in 0..2 {
            ok!(rocblas_sscal(h, 4, &alpha, dx as *mut f32, 1));
        }
        let calpha = rocblas_float_complex { x: 1.5, y: -2.0 };
        ok!(rocblas_cscal(h, 4, &calpha, dc as *mut rocblas_float_complex, 1));
        // Device scalars: read back for the trace and the bench, their categories in the profile.
        let scalars = upload(&[0.5f32, 0.0]);
        ok!(rocblas_set_pointer_mode(h, 1));
        let (a, b, c) = (dx as *const f32, dy as *const f32, dc as *mut f32);
        ok!(rocblas_sgemm(h, N, T, 2, 2, 2, scalars as *const f32, a, 2, b, 2, (scalars + 4) as *const f32, c, 2));
        ok!(rocblas_set_pointer_mode(h, 0));
        ok!(rocblas_set_atomics_mode(h, 1));
        ok!(rocblas_saxpy(h, 4, &alpha, dx as *const f32, 1, dy as *mut f32, 1));
        ok!(rocblas_set_math_mode(h, 1));
        for p in [dx, dy, dc, scalars] {
            free(p);
        }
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
    let run = |layer: &str| {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "logging_layers_write_their_files", "--test-threads=1"])
            .env("ZLOCM_ROCBLAS_LOG_CHILD", "1")
            .env("ROCBLAS_LAYER", layer)
            .env("ROCBLAS_LOG_TRACE_PATH", &trace)
            .env("ROCBLAS_LOG_BENCH_PATH", &bench)
            .env("ROCBLAS_LOG_PROFILE_PATH", &profile)
            .env_remove("ROCBLAS_DEFAULT_ATOMICS_MODE")
            .env_remove("ROCBLAS_LOG_PATH")
            .env_remove("ZLOCM_LOG")
            .status()
            .unwrap();
        assert!(status.success());
    };
    // Addresses vary: each is compared as `0x`.
    let read = |p: &std::path::Path| {
        let text = std::fs::read_to_string(p).unwrap_or_default();
        let mut out = String::new();
        let mut rest = text.as_str();
        while let Some(at) = rest.find("0x") {
            out.push_str(&rest[..at + 2]);
            rest = rest[at + 2..].trim_start_matches(|c: char| c.is_ascii_hexdigit());
        }
        out + rest
    };
    // The internal layer opens the trace's file, and writes nothing there: zlocm has no Tensile or hipBLASLt
    // backend, and its own notes are `ZLOCM_LOG`'s.
    std::fs::write(&trace, "stale").unwrap();
    run("8");
    assert_eq!(read(&trace), "");
    assert!(!bench.exists() && !profile.exists());
    run("7");
    let (t, b, p) = (read(&trace), read(&bench), read(&profile));
    std::fs::remove_dir_all(&dir).ok();
    let not = "atomics_not_allowed";
    let expected_trace = [
        format!("rocblas_create_handle,{not}"),
        format!("rocblas_sscal,4,2,0x,1,{not}"),
        format!("rocblas_sscal,4,2,0x,1,{not}"),
        format!("rocblas_cscal,4,(1.5,-2),0x,1,{not}"),
        format!("rocblas_set_pointer_mode,1,{not}"),
        format!("rocblas_sgemm,N,T,2,2,2,0.5,0x,2,0x,2,0,0x,2,{not}"),
        format!("rocblas_set_pointer_mode,0,{not}"),
        format!("rocblas_set_atomics_mode,atomics_allowed,{not}"),
        "rocblas_saxpy,4,2,0x,1,0x,1,atomics_allowed".to_string(),
        "rocblas_set_math_mode,1,is not supported,atomics_allowed".to_string(),
        "rocblas_destroy_handle,atomics_allowed".to_string(),
    ];
    assert_eq!(t, expected_trace.map(|l| l + "\n").concat());
    let expected_bench = [
        "./rocblas-bench -f scal --a_type f32_r --b_type f32_r -n 4 --alpha 2 --incx 1 ",
        "./rocblas-bench -f scal --a_type f32_r --b_type f32_r -n 4 --alpha 2 --incx 1 ",
        "./rocblas-bench -f scal --a_type f32_c --b_type f32_c -n 4 --alpha 1.5 --alphai -2 --incx 1 ",
        "./rocblas-bench -f gemm -r f32_r --transposeA N --transposeB T -m 2 -n 2 -k 2 --alpha 0.5 --lda 2 --ldb 2 \
         --beta 0 --ldc 2 ",
        "./rocblas-bench -f axpy -r f32_r -n 4 --alpha 2 --incx 1 --incy 1 --atomics_allowed",
    ];
    assert_eq!(b, expected_bench.map(|l| l.to_string() + "\n").concat());
    // Each call site's lines when the program exits, the last site first.
    let expected_profile = [
        "- { rocblas_function: \"rocblas_saxpy\", atomics_mode: atomics_allowed, N: 4, incx: 1, incy: 1, call_count: 1 }",
        "- { rocblas_function: \"rocblas_sgemm\", atomics_mode: atomics_not_allowed, transA: 'N', transB: 'T', M: 2, \
         N: 2, K: 2, alpha: 2.0, lda: 2, ldb: 2, beta: 0.0, ldc: 2, call_count: 1 }",
        "- { rocblas_function: \"rocblas_cscal\", atomics_mode: atomics_not_allowed, N: 4, incx: 1, call_count: 1 }",
        "- { rocblas_function: \"rocblas_sscal\", atomics_mode: atomics_not_allowed, N: 4, incx: 1, call_count: 2 }",
    ];
    assert_eq!(p, expected_profile.map(|l| l.to_string() + "\n").concat());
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

/// `n` values of the device memory `p`, once the context's work is done (`p` kept).
fn read<T: Copy + Default>(p: u64, n: usize) -> Vec<T> {
    let d = driver().unwrap();
    let mut out = vec![T::default(); n];
    unsafe {
        assert_eq!((d.cuCtxSynchronize)(), CUDA_SUCCESS);
        assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, p, size_of_val(out.as_slice())), CUDA_SUCCESS);
    }
    out
}

/// A non-blocking stream.
fn stream() -> zlocm_cuda::CUstream {
    let mut s = null_mut();
    assert_eq!(unsafe { (driver().unwrap().cuStreamCreate)(&mut s, 1) }, CUDA_SUCCESS);
    s
}

/// Starts capturing `s`, in thread-local mode: this thread (the library's calls) may make no call a capture
/// forbids, while the other tests' threads go on allocating.
fn begin_capture(s: zlocm_cuda::CUstream) {
    assert_eq!(unsafe { (driver().unwrap().cuStreamBeginCapture_v2)(s, 1) }, CUDA_SUCCESS);
}

/// Ends the capture of `s`, which must still be valid, and instantiates its graph.
fn end_capture(s: zlocm_cuda::CUstream) -> zlocm_cuda::CUgraphExec {
    let d = driver().unwrap();
    let (mut g, mut e) = (null_mut(), null_mut());
    unsafe {
        assert_eq!((d.cuStreamEndCapture)(s, &mut g), CUDA_SUCCESS, "the capture is still valid");
        assert_eq!((d.cuGraphInstantiateWithFlags)(&mut e, g, 0), CUDA_SUCCESS);
        assert_eq!((d.cuGraphDestroy)(g), CUDA_SUCCESS);
    }
    e
}

/// Runs the graph `e` on `s` and waits for it.
fn replay(e: zlocm_cuda::CUgraphExec, s: zlocm_cuda::CUstream) {
    let d = driver().unwrap();
    unsafe {
        assert_eq!((d.cuGraphLaunch)(e, s), CUDA_SUCCESS);
        assert_eq!((d.cuStreamSynchronize)(s), CUDA_SUCCESS);
    }
}

#[test]
fn device_memory_is_allocated_when_first_borrowed() {
    let Some((_l, h0)) = setup() else { return };
    ok!(rocblas_destroy_handle(h0));
    let d = driver().unwrap();
    let used = || {
        let (mut free, mut total) = (0, 0);
        assert_eq!(unsafe { (d.cuMemGetInfo_v2)(&mut free, &mut total) }, CUDA_SUCCESS);
        total - free
    };
    // Eight handles of rocBLAS's default size (128 MiB) hold cuBLAS's own few MiB each, not their device memory
    // (the device is shared: the best of three tries counts).
    let mut handles = Vec::new();
    let mut best = usize::MAX;
    for _ in 0..3 {
        let before = used();
        for _ in 0..8 {
            let mut h = null_mut();
            ok!(rocblas_create_handle(&mut h));
            handles.push(h);
        }
        best = best.min(used().saturating_sub(before));
        for h in handles.drain(..) {
            ok!(rocblas_destroy_handle(h));
        }
    }
    assert!(best < 8 * (32 << 20), "8 handles took {} MiB", best >> 20);
    let mut h = null_mut();
    ok!(rocblas_create_handle(&mut h));
    let mut size = 0;
    ok!(rocblas_get_device_memory_size(h, &mut size));
    assert_eq!(size, 128 << 20, "the size rocBLAS reports, allocated or not");
    assert_eq!(unsafe { zlocm_rocblas::handle::Handle::of(h) }.unwrap().mem, 0);
    // The first borrow allocates it, on the handle's stream.
    let s = stream();
    ok!(rocblas_set_stream(h, s.cast()));
    let mut m: *mut rocblas_device_malloc_base = null_mut();
    ok!(rocblas_device_malloc_alloc(h, &mut m, 1, 1000usize));
    let mut p = null_mut();
    ok!(rocblas_device_malloc_ptr(m, &mut p));
    let mem = unsafe { zlocm_rocblas::handle::Handle::of(h) }.unwrap().mem;
    assert!(mem != 0 && p as u64 == mem);
    assert_eq!(unsafe { (d.cuMemsetD8Async)(p as u64, 9, 1000, s) }, CUDA_SUCCESS);
    assert_eq!(read::<u8>(p as u64, 1000), vec![9u8; 1000]);
    ok!(rocblas_device_malloc_free(m));
    ok!(rocblas_get_device_memory_size(h, &mut size));
    assert_eq!(size, 128 << 20);
    ok!(rocblas_destroy_handle(h));
    unsafe { (d.cuStreamDestroy_v2)(s) };
}

#[test]
fn device_memory_in_a_captured_stream_is_as_rocblas() {
    let Some((_l, h)) = setup() else { return };
    let d = driver().unwrap();
    let s = stream();
    ok!(rocblas_set_stream(h, s.cast()));
    let handle = || unsafe { zlocm_rocblas::handle::Handle::of(h) }.unwrap();
    let mut m: *mut rocblas_device_malloc_base = null_mut();
    let mut p = null_mut();
    // Not allocated yet (1 MiB): a borrow in the capture takes graph memory, usable by the graph.
    let out = upload(&[0u8; 256]);
    begin_capture(s);
    ok!(rocblas_device_malloc_alloc(h, &mut m, 1, 256usize));
    ok!(rocblas_device_malloc_ptr(m, &mut p));
    assert!(!p.is_null());
    assert_eq!(handle().mem, 0, "nothing allocated outside the graph");
    unsafe {
        assert_eq!((d.cuMemsetD8Async)(p as u64, 5, 256, s), CUDA_SUCCESS);
        assert_eq!((d.cuMemcpyAsync)(out, p as u64, 256, s), CUDA_SUCCESS);
    }
    ok!(rocblas_device_malloc_free(m));
    // Growth (4 MiB of 1) is refused, as HIP refuses rocBLAS's hipFree and hipMalloc there: a memory error.
    assert_eq!(unsafe { rocblas_device_malloc_alloc(h, &mut m, 1, 4usize << 20) }, rocblas_status_memory_error);
    let e = end_capture(s);
    let other = stream();
    for stream in [s, other, s] {
        assert_eq!(unsafe { (d.cuMemsetD8Async)(out, 0, 256, stream) }, CUDA_SUCCESS);
        replay(e, stream);
        assert_eq!(read::<u8>(out, 256), vec![5u8; 256]);
    }
    unsafe { (d.cuGraphExecDestroy)(e) };
    // Outside a capture the memory grows (to the size and rocBLAS's default); a capture then borrows it.
    ok!(rocblas_device_malloc_alloc(h, &mut m, 1, 4usize << 20));
    ok!(rocblas_device_malloc_free(m));
    let mut size = 0;
    ok!(rocblas_get_device_memory_size(h, &mut size));
    assert_eq!(size, (4 << 20) + (128 << 20));
    let mem = handle().mem;
    begin_capture(s);
    ok!(rocblas_device_malloc_alloc(h, &mut m, 1, 256usize));
    ok!(rocblas_device_malloc_ptr(m, &mut p));
    assert_eq!(p as u64, mem);
    unsafe {
        assert_eq!((d.cuMemsetD8Async)(p as u64, 7, 256, s), CUDA_SUCCESS);
        assert_eq!((d.cuMemcpyAsync)(out, p as u64, 256, s), CUDA_SUCCESS);
    }
    ok!(rocblas_device_malloc_free(m));
    let e = end_capture(s);
    // The workspace allocation occurred on s. Order accesses on the other stream after that allocation.
    let mut ready = null_mut();
    assert_eq!(unsafe { (d.cuEventCreate)(&mut ready, 2) }, CUDA_SUCCESS);
    assert_eq!(unsafe { (d.cuEventRecord)(ready, s) }, CUDA_SUCCESS);
    assert_eq!(unsafe { (d.cuStreamWaitEvent)(other, ready, 0) }, CUDA_SUCCESS);
    ok!(rocblas_set_stream(h, other.cast()));
    ok!(rocblas_device_malloc_alloc(h, &mut m, 1, 256usize));
    ok!(rocblas_device_malloc_ptr(m, &mut p));
    assert_eq!(p as u64, mem, "changing streams retains the handle's workspace");
    ok!(rocblas_device_malloc_free(m));
    replay(e, other);
    assert_eq!(read::<u8>(out, 256), vec![7u8; 256]);
    assert_eq!(unsafe { (d.cuEventDestroy_v2)(ready) }, CUDA_SUCCESS);
    unsafe { (d.cuGraphExecDestroy)(e) };
    free(out);
    ok!(rocblas_destroy_handle(h));
    for stream in [s, other] {
        assert_eq!(unsafe { (d.cuStreamDestroy_v2)(stream) }, CUDA_SUCCESS);
    }
}

#[test]
fn batched_calls_in_a_captured_stream() {
    let Some((_l, h)) = setup() else { return };
    let d = driver().unwrap();
    let s = stream();
    ok!(rocblas_set_stream(h, s.cast()));
    let (n, batch) = (8usize, 3usize); // n * n == 64
    let mats = |seed: usize| -> Vec<Vec<f64>> {
        (0..batch).map(|b| (0..n * n).map(|i| ((i * 7 + b * 3 + seed) % 11) as f64 - 5.0).collect()).collect()
    };
    let (a, b, c) = (mats(1), mats(2), mats(3));
    let up = |v: &Vec<Vec<f64>>| v.iter().map(|m| upload(m)).collect::<Vec<u64>>();
    let (da, db, dc, dd) = (up(&a), up(&b), up(&c), up(&vec![vec![0f64; n * n]; batch]));
    let (pa, pb, pc, pd) = (upload(&da), upload(&db), upload(&dc), upload(&dd));
    let (alpha, beta) = (2.0f64, 0.5f64);
    let ni = n as i32;
    // cuBLAS's batched GEMM, and gemm_batched_ex with D apart from C (C copied on the device), captured.
    begin_capture(s);
    ok!(rocblas_dgemm_batched(
        h,
        N,
        N,
        ni,
        ni,
        ni,
        &alpha,
        pa as *const *const f64,
        ni,
        pb as *const *const f64,
        ni,
        &beta,
        pc as *const *mut f64,
        ni,
        batch as i32
    ));
    let f64r = rocblas_datatype_f64_r;
    ok!(rocblas_gemm_batched_ex(
        h,
        N,
        N,
        ni,
        ni,
        ni,
        (&alpha as *const f64).cast(),
        pa as *const c_void,
        f64r,
        ni,
        pb as *const c_void,
        f64r,
        ni,
        (&beta as *const f64).cast(),
        pc as *const c_void,
        f64r,
        ni,
        pd as *mut c_void,
        f64r,
        ni,
        batch as i32,
        f64r,
        0,
        0,
        0
    ));
    // A loop of unbatched calls on strided operands is captured too.
    ok!(rocblas_dscal_strided_batched(h, (n * n) as i32, &alpha, da[0] as *mut f64, 1, 0, 1));
    // So is a batched function cuBLAS lacks (a call per batch on operands gathered on the device): C doubled.
    ok!(rocblas_dscal_batched(h, (n * n) as i32, &alpha, pc as *const *mut f64, 1, batch as i32));
    let e = end_capture(s);
    let mut want_c = c.clone();
    let mut a0 = a[0].clone();
    // Replayed twice: C = 2 A B + 0.5 C each time, D = 2 A B + 0.5 C (of C after the GEMM), A[0] doubled, then C
    // doubled.
    for _ in 0..2 {
        replay(e, s);
        let mut a_now = a.clone();
        a_now[0] = a0.clone();
        for k in 0..batch {
            let ab = gemm_cpu(false, false, n, n, n, alpha, &a_now[k], n, &b[k], n, 0.0, &[0.0; 64], n);
            let prev_c = want_c[k].clone();
            for i in 0..n * n {
                want_c[k][i] = ab[i] + beta * prev_c[i];
            }
            // D is computed after C updated in place, from the C of then.
            let got_d: Vec<f64> = read(dd[k], n * n);
            let want_d: Vec<f64> = (0..n * n).map(|i| ab[i] + beta * want_c[k][i]).collect();
            assert_eq!(got_d, want_d, "D batch {k}");
            want_c[k] = want_c[k].iter().map(|x| x * alpha).collect();
            assert_eq!(read::<f64>(dc[k], n * n), want_c[k], "C batch {k}");
        }
        a0 = a0.iter().map(|x| x * alpha).collect();
        assert_eq!(read::<f64>(da[0], n * n), a0, "A[0] scaled");
    }
    unsafe { (d.cuGraphExecDestroy)(e) };
    // And outside a capture.
    ok!(rocblas_dscal_batched(h, (n * n) as i32, &alpha, pc as *const *mut f64, 1, batch as i32));
    for k in 0..batch {
        let want: Vec<f64> = want_c[k].iter().map(|x| x * alpha).collect();
        assert_eq!(read::<f64>(dc[k], n * n), want);
    }
    for p in da.into_iter().chain(db).chain(dc).chain(dd).chain([pa, pb, pc, pd]) {
        free(p);
    }
    ok!(rocblas_destroy_handle(h));
    unsafe { (d.cuStreamDestroy_v2)(s) };
}

#[test]
fn batched_operands_are_gathered_on_the_device() {
    let Some((_l, h)) = setup() else { return };
    let d = driver().unwrap();
    let s = stream();
    ok!(rocblas_set_stream(h, s.cast()));
    // Workspace of the caller's too small for the operands: they go to stream-ordered (graph) memory.
    let ws = upload(&[0u8; 64]);
    ok!(rocblas_set_workspace(h, ws as *mut c_void, 64));
    let (n, batch, alpha) = (4usize, 3usize, 2.0f64);
    // x: each batch's own, increment 2; y: the batches interleaved in one buffer (y_b at element b, increment -3),
    // so each batch writes only its elements.
    let xs: Vec<Vec<f64>> = (0..batch).map(|b| (0..2 * n).map(|i| (i + 10 * b) as f64).collect()).collect();
    let y0: Vec<f64> = (0..3 * n).map(|i| 100.0 + i as f64).collect();
    let dx: Vec<u64> = xs.iter().map(|x| upload(x)).collect();
    let dy = upload(&y0);
    let py: Vec<u64> = (0..batch).map(|b| dy + 8 * b as u64).collect();
    let (pdx, pdy) = (upload(&dx), upload(&py));
    let call = || unsafe {
        rocblas_daxpy_batched(
            h,
            n as i32,
            &alpha,
            pdx as *const *const f64,
            2,
            pdy as *const *mut f64,
            -3,
            batch as i32,
        )
    };
    begin_capture(s);
    assert_eq!(call(), rocblas_status_success);
    let e = end_capture(s);
    assert_eq!(read::<f64>(dy, 3 * n), y0, "nothing ran in the capture");
    let mut want = y0.clone();
    let step = |want: &mut Vec<f64>| {
        for b in 0..batch {
            for i in 0..n {
                // Element i of y_b is its (n - 1 - i)th from its start (negative increment).
                want[b + 3 * (n - 1 - i)] += alpha * xs[b][2 * i];
            }
        }
    };
    for _ in 0..2 {
        replay(e, s);
        step(&mut want);
        assert_eq!(read::<f64>(dy, 3 * n), want);
    }
    unsafe { (d.cuGraphExecDestroy)(e) };
    // Arrays of pointers in the host's memory are read there.
    assert_eq!(
        unsafe {
            rocblas_daxpy_batched(h, n as i32, &alpha, dx.as_ptr().cast(), 2, py.as_ptr() as *const *mut f64, -3, 3)
        },
        rocblas_status_success
    );
    step(&mut want);
    assert_eq!(read::<f64>(dy, 3 * n), want);
    // A leading dimension below the rows is refused as before, nothing touched.
    assert_eq!(
        unsafe {
            rocblas_dger_batched(
                h,
                4,
                2,
                &alpha,
                pdx as *const *const f64,
                1,
                pdx as *const *const f64,
                1,
                pdy as *const *mut f64,
                3,
                3,
            )
        },
        rocblas_status_invalid_size
    );
    assert_eq!(read::<f64>(dy, 3 * n), want);
    for p in dx.into_iter().chain([dy, pdx, pdy]) {
        free(p);
    }
    ok!(rocblas_destroy_handle(h));
    free(ws);
    unsafe { (d.cuStreamDestroy_v2)(s) };
}

#[test]
fn rotm_batched_has_no_host_pointer_mode() {
    let Some((_l, h)) = setup() else { return };
    let x = upload(&[1.0f32; 4]);
    let y = upload(&[2.0f32; 4]);
    let (px, py) = (upload(&[x]), upload(&[y]));
    let flag = |f: f32| [f, 0.5, 0.25, -0.25, 0.5];
    let (rotm, nobody) = (flag(-1.0), flag(-2.0));
    let arr = [rotm.as_ptr()];
    let (xs, ys) = (px as *const *mut f32, py as *const *mut f32);
    // rocBLAS's order: no work, a null param, the strided form's quick return, null vectors, then no host mode.
    let b = |n, param: *const *const f32, bc| unsafe { rocblas_srotm_batched(h, n, xs, 1, ys, 1, param, bc) };
    assert_eq!(b(0, null(), 1), rocblas_status_success);
    assert_eq!(b(4, null(), -1), rocblas_status_success);
    assert_eq!(b(4, null(), 1), rocblas_status_invalid_pointer);
    assert_eq!(b(4, arr.as_ptr(), 1), rocblas_status_not_implemented);
    assert_eq!(
        unsafe { rocblas_srotm_batched(h, 4, null(), 1, ys, 1, arr.as_ptr(), 1) },
        rocblas_status_invalid_pointer
    );
    let sb = |param: &[f32; 5], stride| unsafe {
        rocblas_srotm_strided_batched(h, 4, x as *mut f32, 1, 4, y as *mut f32, 1, 4, param.as_ptr(), stride, 1)
    };
    assert_eq!(sb(&nobody, 0), rocblas_status_success);
    assert_eq!(sb(&nobody, 5), rocblas_status_not_implemented);
    assert_eq!(sb(&rotm, 0), rocblas_status_not_implemented);
    assert_eq!(
        unsafe { rocblas_drotm_batched_64(h, 4, null(), 1, null(), 1, [null()].as_ptr(), 1) },
        rocblas_status_invalid_pointer
    );
    // With numerics checks failing (ROCBLAS_CHECK_NUMERICS=4), the input check comes before the refusal (a NaN in
    // y), as rocBLAS's.
    unsafe { zlocm_rocblas::handle::Handle::of(h) }.unwrap().check_numerics = 4; // fail
    assert_eq!(b(4, arr.as_ptr(), 1), rocblas_status_not_implemented);
    assert_eq!(sb(&rotm, 0), rocblas_status_not_implemented);
    let bad = upload(&[2.0f32, f32::NAN, 2.0, 2.0]);
    let pbad = upload(&[bad]);
    assert_eq!(
        unsafe { rocblas_srotm_batched(h, 4, xs, 1, pbad as *const *mut f32, 1, arr.as_ptr(), 1) },
        rocblas_status_check_numerics_fail
    );
    assert_eq!(
        unsafe { rocblas_srotm_strided_batched(h, 4, x as *mut f32, 1, 4, bad as *mut f32, 1, 4, rotm.as_ptr(), 0, 1) },
        rocblas_status_check_numerics_fail
    );
    unsafe { zlocm_rocblas::handle::Handle::of(h) }.unwrap().check_numerics = 0;
    free(bad);
    free(pbad);
    assert_eq!(read::<f32>(x, 4), vec![1.0; 4]);
    assert_eq!(read::<f32>(y, 4), vec![2.0; 4]);
    for p in [x, y, px, py] {
        free(p);
    }
    ok!(rocblas_destroy_handle(h));
}

/// geam_ex as rocBLAS computes it (geam_ex_source.hpp), f32, column-major, A m x k and B k x n untransposed:
/// beta C is 0 (C unread) for beta 0, the terms alpha a and alpha b, fmin ignoring a NaN operand.
fn geam_ex_cpu(
    min_plus: bool,
    m: usize,
    n: usize,
    k: usize,
    alpha: f32,
    a: &[f32],
    b: &[f32],
    beta: f32,
    c: &[f32],
) -> Vec<f32> {
    let mut d = vec![0f32; m * n];
    for j in 0..n {
        for i in 0..m {
            let dc = if beta == 0.0 { 0.0 } else { beta * c[i + j * m] };
            d[i + j * m] = if k == 0 || (alpha == 0.0 && !min_plus) {
                dc
            } else if alpha == 0.0 {
                if dc > 0.0 { 0.0 } else { dc }
            } else if min_plus {
                let t = (0..k).fold(f32::MAX, |acc, p| (alpha * a[i + p * m] + alpha * b[p + j * k]).min(acc));
                dc.min(t)
            } else {
                dc + (0..k).map(|p| (alpha * a[i + p * m]).min(alpha * b[p + j * k])).sum::<f32>()
            };
        }
    }
    d
}

#[test]
fn geam_ex_reads_no_c_for_beta_zero() {
    let Some((_l, h)) = setup() else { return };
    let (m, n, k) = (4usize, 3usize, 5usize);
    let mut a: Vec<f32> = (0..m * k).map(|i| (i % 7) as f32 - 3.0).collect();
    a[2] = f32::NAN; // a NaN term: fmin keeps the other operand
    let b: Vec<f32> = (0..k * n).map(|i| (i % 5) as f32 - 1.5).collect();
    let nan_c = vec![f32::NAN; m * n];
    let c: Vec<f32> = (0..m * n).map(|i| i as f32 - 6.0).collect();
    let (da, db) = (upload(&a), upload(&b));
    let s32 = rocblas_datatype_f32_r;
    for (op, min_plus) in [(0, true), (1, false)] {
        for (alpha, beta, cv) in [(1.5f32, 0f32, &nan_c), (1.5, 2.0, &c), (0.0, 0.0, &nan_c), (0.0, -1.0, &c)] {
            for kk in [k, 0] {
                let (dc, dd) = (upload(cv), upload(&vec![7f32; m * n]));
                ok!(rocblas_geam_ex(
                    h,
                    N,
                    N,
                    m as i32,
                    n as i32,
                    kk as i32,
                    (&alpha as *const f32).cast(),
                    da as *const c_void,
                    s32,
                    m as i32,
                    db as *const c_void,
                    s32,
                    kk.max(1) as i32,
                    (&beta as *const f32).cast(),
                    dc as *const c_void,
                    s32,
                    m as i32,
                    dd as *mut c_void,
                    s32,
                    m as i32,
                    s32,
                    op
                ));
                let got: Vec<f32> = download(dd, m * n);
                let want = geam_ex_cpu(min_plus, m, n, kk, alpha, &a, &b, beta, cv);
                let same = got.iter().zip(&want).all(|(g, w)| g == w || (g.is_nan() && w.is_nan()));
                assert!(same, "op {op} alpha {alpha} beta {beta} k {kk}: {got:?} != {want:?}");
                assert!(beta != 0.0 || got.iter().all(|v| !v.is_nan()), "NaN C read for beta 0");
                free(dc);
            }
        }
    }
    // C may be null for beta 0, A and B for alpha 0, as rocBLAS allows.
    let (alpha, beta) = (0f32, 0f32);
    let dd = upload(&vec![7f32; m * n]);
    ok!(rocblas_geam_ex(
        h,
        N,
        N,
        m as i32,
        n as i32,
        k as i32,
        (&alpha as *const f32).cast(),
        null(),
        s32,
        m as i32,
        null(),
        s32,
        k as i32,
        (&beta as *const f32).cast(),
        null(),
        s32,
        m as i32,
        dd as *mut c_void,
        s32,
        m as i32,
        s32,
        1
    ));
    assert_eq!(download::<f32>(dd, m * n), vec![0f32; m * n]);
    free(da);
    free(db);
    ok!(rocblas_destroy_handle(h));
}

#[test]
fn host_results_in_a_captured_stream() {
    let Some((_l, h)) = setup() else { return };
    let d = driver().unwrap();
    let s = stream();
    ok!(rocblas_set_stream(h, s.cast()));
    let x: Vec<f64> = (0..100).map(|i| (i % 7) as f64 - 2.0).collect();
    let dx = upload(&x);
    let dres = upload(&[0f64]);
    let f64r = rocblas_datatype_f64_r;
    begin_capture(s);
    // Host pointer mode: a reduction's result cannot reach the host in a capture (rocBLAS's hipStreamSynchronize
    // is refused there): rocBLAS's status, the host result untouched, the capture going on.
    let mut res = -1.0f64;
    let p = dx as *const f64;
    assert_eq!(unsafe { rocblas_dnrm2(h, 100, p, 1, &mut res) }, rocblas_status_internal_error);
    assert_eq!(unsafe { rocblas_ddot(h, 100, p, 1, p, 1, &mut res) }, rocblas_status_internal_error);
    let mut idx = -1;
    assert_eq!(unsafe { rocblas_idamax(h, 100, p, 1, &mut idx) }, rocblas_status_internal_error);
    let mut two = [-1.0f64; 2];
    assert_eq!(
        unsafe { rocblas_ddot_strided_batched(h, 50, p, 1, 50, p, 1, 50, 2, two.as_mut_ptr()) },
        rocblas_status_internal_error
    );
    assert_eq!(
        unsafe {
            rocblas_dot_ex(
                h,
                100,
                dx as *const c_void,
                f64r,
                1,
                dx as *const c_void,
                f64r,
                1,
                (&raw mut res).cast(),
                f64r,
                f64r,
            )
        },
        rocblas_status_internal_error
    );
    assert_eq!((res, idx, two), (-1.0, -1, [-1.0; 2]));
    // Empty reductions are written on the host, and rotg computes there: both run, as in rocBLAS.
    ok!(rocblas_idamax(h, 0, p, 1, &mut idx));
    assert_eq!(idx, 0);
    ok!(rocblas_dnrm2(h, 0, p, 1, &mut res));
    assert_eq!(res, 0.0);
    let (mut a, mut b, mut c, mut sn) = (3.0f64, 4.0f64, 0.0f64, 0.0f64);
    ok!(rocblas_drotg(h, &mut a, &mut b, &mut c, &mut sn));
    assert!((a - 5.0).abs() < 1e-12 && (c - 0.6).abs() < 1e-12 && (sn - 0.8).abs() < 1e-12);
    // Device pointer mode is captured.
    ok!(rocblas_set_pointer_mode(h, 1));
    ok!(rocblas_ddot(h, 100, p, 1, p, 1, dres as *mut f64));
    ok!(rocblas_set_pointer_mode(h, 0));
    let e = end_capture(s);
    replay(e, s);
    assert_eq!(read::<f64>(dres, 1), vec![x.iter().map(|v| v * v).sum::<f64>()]);
    unsafe { (d.cuGraphExecDestroy)(e) };
    // Outside a capture host results work.
    ok!(rocblas_ddot(h, 100, p, 1, p, 1, &mut res));
    assert_eq!(res, x.iter().map(|v| v * v).sum::<f64>());
    free(dx);
    free(dres);
    ok!(rocblas_destroy_handle(h));
    unsafe { (d.cuStreamDestroy_v2)(s) };
}
