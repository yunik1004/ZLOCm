//! zlocm's hipFFTW on this machine's cuFFT, against a CPU DFT: every function of libhipfftw, on pageable host
//! memory, page-locked host memory (`fftw_malloc`) and device memory. Each test fails when there
//! is no CUDA device or no cuFFT.

#[path = "common/require.rs"]
mod require;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_fft::hipfftw::*;
use zlocm_fft_sys::{FFTW_ESTIMATE, FFTW_MEASURE, FFTW_PRESERVE_INPUT, FFTW_WISDOM_ONLY};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dft.rs"]
mod dft;
#[path = "common/rocm.rs"]
mod rocm;

use cuda::*;
use dft::*;

/// The device's primary context current, or false without a device or cuFFT.
fn setup() -> bool {
    rocm::rocfft();
    if !context() {
        return false;
    }
    let p = unsafe { fftw_plan_dft_1d(8, null_mut(), null_mut(), -1, FFTW_ESTIMATE) };
    if p.is_null() {
        require::missing("cuFFT", require::TOOLKIT);
    }
    unsafe { fftw_destroy_plan(p) };
    true
}

fn check(got: &[C], want: &[C], tolerance: f64, what: &str) {
    let e = error(got, want);
    assert!(e < tolerance, "{what}: error {e}");
}

#[test]
fn complex_plans_of_each_rank_on_host_memory_match_the_cpu() {
    if !setup() {
        return;
    }
    for dims in [vec![24usize], vec![6, 10], vec![3, 4, 5]] {
        let total: usize = dims.iter().product();
        let x = complex(total, 1);
        let n: Vec<i32> = dims.iter().map(|&d| d as i32).collect();
        for sign in [-1, 1] {
            let want = dft(&x, &dims, 1, sign as f64);
            // Double, out of place, pageable memory; the plan function of the rank and the general one.
            for general in [false, true] {
                let mut input = interleave::<f64>(&x);
                let mut output = vec![0f64; 2 * total];
                let (i, o) = (input.as_mut_ptr().cast(), output.as_mut_ptr().cast());
                let p = unsafe {
                    match (general, dims.len()) {
                        (true, _) => fftw_plan_dft(n.len() as i32, n.as_ptr(), i, o, sign, FFTW_ESTIMATE),
                        (_, 1) => fftw_plan_dft_1d(n[0], i, o, sign, FFTW_ESTIMATE),
                        (_, 2) => fftw_plan_dft_2d(n[0], n[1], i, o, sign, FFTW_MEASURE),
                        _ => fftw_plan_dft_3d(n[0], n[1], n[2], i, o, sign, FFTW_ESTIMATE),
                    }
                };
                assert!(!p.is_null());
                unsafe { fftw_execute(p) };
                check(&deinterleave(&output), &want, 1e-12, "fftw");
                // New arrays of the same placement.
                let mut input2 = interleave::<f64>(&x);
                let mut output2 = vec![0f64; 2 * total];
                unsafe { fftw_execute_dft(p, input2.as_mut_ptr().cast(), output2.as_mut_ptr().cast()) };
                check(&deinterleave(&output2), &want, 1e-12, "fftw_execute_dft");
                unsafe { fftw_destroy_plan(p) };
            }
            // Single, in place, page-locked memory.
            for general in [false, true] {
                let buf = fftwf_alloc_complex(total);
                assert!(!buf.is_null());
                let data = unsafe { std::slice::from_raw_parts_mut(buf.cast::<f32>(), 2 * total) };
                data.copy_from_slice(&interleave::<f32>(&x));
                let p = unsafe {
                    match (general, dims.len()) {
                        (true, _) => fftwf_plan_dft(n.len() as i32, n.as_ptr(), buf, buf, sign, FFTW_ESTIMATE),
                        (_, 1) => fftwf_plan_dft_1d(n[0], buf, buf, sign, FFTW_ESTIMATE),
                        (_, 2) => fftwf_plan_dft_2d(n[0], n[1], buf, buf, sign, FFTW_ESTIMATE),
                        _ => fftwf_plan_dft_3d(n[0], n[1], n[2], buf, buf, sign, FFTW_ESTIMATE),
                    }
                };
                assert!(!p.is_null());
                unsafe { fftwf_execute(p) };
                check(&deinterleave(data), &want, 1e-5, "fftwf in place");
                data.copy_from_slice(&interleave::<f32>(&x));
                unsafe { fftwf_execute_dft(p, buf, buf) };
                check(&deinterleave(data), &want, 1e-5, "fftwf_execute_dft");
                unsafe {
                    fftwf_destroy_plan(p);
                    fftwf_free(buf.cast());
                }
            }
        }
    }
}

#[test]
fn real_plans_of_each_rank_match_the_cpu() {
    if !setup() {
        return;
    }
    for dims in [vec![30usize], vec![6, 8], vec![3, 4, 6]] {
        let total: usize = dims.iter().product();
        let last = *dims.last().unwrap();
        let half = total / last * (last / 2 + 1);
        let n: Vec<i32> = dims.iter().map(|&d| d as i32).collect();
        let x = values(total, 2);
        let spectrum = r2c(&x, &dims, 1);
        let scaled: Vec<f64> = x.iter().map(|v| v * total as f64).collect();
        for general in [false, true] {
            // Double, out of place, pageable memory.
            let mut input = x.clone();
            let mut output = vec![0f64; 2 * half];
            let (i, o) = (input.as_mut_ptr(), output.as_mut_ptr().cast());
            let p = unsafe {
                match (general, dims.len()) {
                    (true, _) => fftw_plan_dft_r2c(n.len() as i32, n.as_ptr(), i, o, FFTW_ESTIMATE),
                    (_, 1) => fftw_plan_dft_r2c_1d(n[0], i, o, FFTW_ESTIMATE),
                    (_, 2) => fftw_plan_dft_r2c_2d(n[0], n[1], i, o, FFTW_ESTIMATE),
                    _ => fftw_plan_dft_r2c_3d(n[0], n[1], n[2], i, o, FFTW_ESTIMATE),
                }
            };
            assert!(!p.is_null());
            unsafe { fftw_execute(p) };
            check(&deinterleave(&output), &spectrum, 1e-12, "r2c");
            let mut output2 = vec![0f64; 2 * half];
            unsafe { fftw_execute_dft_r2c(p, input.as_mut_ptr(), output2.as_mut_ptr().cast()) };
            check(&deinterleave(&output2), &spectrum, 1e-12, "fftw_execute_dft_r2c");
            unsafe { fftw_destroy_plan(p) };
            let mut back = vec![0f64; total];
            let (i, o) = (output.as_mut_ptr().cast(), back.as_mut_ptr());
            let p = unsafe {
                match (general, dims.len()) {
                    (true, _) => fftw_plan_dft_c2r(n.len() as i32, n.as_ptr(), i, o, FFTW_ESTIMATE),
                    (_, 1) => fftw_plan_dft_c2r_1d(n[0], i, o, FFTW_ESTIMATE),
                    (_, 2) => fftw_plan_dft_c2r_2d(n[0], n[1], i, o, FFTW_ESTIMATE),
                    _ => fftw_plan_dft_c2r_3d(n[0], n[1], n[2], i, o, FFTW_ESTIMATE),
                }
            };
            assert!(!p.is_null());
            unsafe { fftw_execute(p) };
            assert!(error_real(&back, &scaled) < 1e-12, "c2r");
            let mut back2 = vec![0f64; total];
            unsafe { fftw_execute_dft_c2r(p, output2.as_mut_ptr().cast(), back2.as_mut_ptr()) };
            assert!(error_real(&back2, &scaled) < 1e-12, "fftw_execute_dft_c2r");
            unsafe { fftw_destroy_plan(p) };
            // Single, on device memory.
            let (di, dout) = (upload(&reals::<f32>(&x)), upload(&vec![0f32; 2 * half]));
            let (i, o) = (di as *mut f32, dout as *mut [f32; 2]);
            let p = unsafe {
                match (general, dims.len()) {
                    (true, _) => fftwf_plan_dft_r2c(n.len() as i32, n.as_ptr(), i, o, FFTW_ESTIMATE),
                    (_, 1) => fftwf_plan_dft_r2c_1d(n[0], i, o, FFTW_ESTIMATE),
                    (_, 2) => fftwf_plan_dft_r2c_2d(n[0], n[1], i, o, FFTW_ESTIMATE),
                    _ => fftwf_plan_dft_r2c_3d(n[0], n[1], n[2], i, o, FFTW_ESTIMATE),
                }
            };
            assert!(!p.is_null());
            unsafe { fftwf_execute_dft_r2c(p, i, o) };
            unsafe { fftwf_destroy_plan(p) };
            let dback = upload(&vec![0f32; total]);
            let p = unsafe {
                match (general, dims.len()) {
                    (true, _) => fftwf_plan_dft_c2r(n.len() as i32, n.as_ptr(), o, dback as *mut f32, FFTW_ESTIMATE),
                    (_, 1) => fftwf_plan_dft_c2r_1d(n[0], o, dback as *mut f32, FFTW_ESTIMATE),
                    (_, 2) => fftwf_plan_dft_c2r_2d(n[0], n[1], o, dback as *mut f32, FFTW_ESTIMATE),
                    _ => fftwf_plan_dft_c2r_3d(n[0], n[1], n[2], o, dback as *mut f32, FFTW_ESTIMATE),
                }
            };
            assert!(!p.is_null());
            unsafe { fftwf_execute(p) };
            unsafe { fftwf_destroy_plan(p) };
            let got = f64s(&download::<f32>(dback, total));
            assert!(error_real(&got, &scaled) < 1e-5, "device round trip");
            free(di);
            free(dout);
        }
    }
}

#[test]
fn allocation_flags_and_the_no_op_functions_answer_as_hipfftw_does() {
    if !setup() {
        return;
    }
    unsafe {
        // Allocations: page-locked host memory, freed by fftw_free.
        for p in [
            fftw_malloc(100),
            fftwf_malloc(100),
            fftw_alloc_real(10).cast::<c_void>(),
            fftwf_alloc_real(10).cast(),
            fftw_alloc_complex(10).cast(),
            fftwf_alloc_complex(10).cast(),
        ] {
            assert!(!p.is_null());
            std::ptr::write_bytes(p.cast::<u8>(), 7, 40);
            fftw_free(p);
        }
        assert!(fftw_malloc(0).is_null());
        fftw_free(null_mut());
        // Bad plans: null.
        let mut a = [0f64; 16];
        let ap = a.as_mut_ptr().cast();
        assert!(fftw_plan_dft_1d(8, ap, ap, 0, FFTW_ESTIMATE).is_null());
        assert!(fftw_plan_dft_1d(0, ap, ap, -1, FFTW_ESTIMATE).is_null());
        assert!(fftw_plan_dft_1d(8, ap, ap, -1, 1 << 30).is_null());
        assert!(fftw_plan_dft_1d(8, ap, ap, -1, FFTW_WISDOM_ONLY).is_null());
        assert!(fftw_plan_dft_1d(8, null_mut(), null_mut(), -1, FFTW_MEASURE).is_null());
        let n = [2, 2, 2, 2];
        assert!(fftw_plan_dft(4, n.as_ptr(), ap, ap, -1, FFTW_ESTIMATE).is_null());
        assert!(fftw_plan_dft_c2r_2d(4, 4, ap, a.as_mut_ptr(), FFTW_PRESERVE_INPUT).is_null());
        // A complex plan refuses the real execute functions, and a plan its placement.
        let mut b = [0f64; 16];
        let p = fftw_plan_dft_1d(8, ap, b.as_mut_ptr().cast(), -1, FFTW_ESTIMATE);
        assert!(!p.is_null());
        // ROCm 7.2.4's hipfftw.cpp rejects WISDOM_ONLY even after planning the same transform.
        assert!(fftw_plan_dft_1d(8, ap, b.as_mut_ptr().cast(), -1, FFTW_WISDOM_ONLY).is_null());
        let before = b;
        fftw_execute_dft_r2c(p, a.as_mut_ptr(), b.as_mut_ptr().cast());
        fftw_execute_dft(p, ap, ap);
        assert_eq!(before, b);
        // The functions that do nothing.
        fftw_print_plan(p);
        fftw_flops(p, null_mut(), null_mut(), null_mut());
        assert_eq!(fftw_cost(p), 0.0);
        fftw_destroy_plan(p);
        let pf = fftwf_plan_dft_1d(8, null_mut(), null_mut(), 1, FFTW_ESTIMATE);
        assert!(!pf.is_null());
        assert!(fftwf_plan_dft_1d(8, null_mut(), null_mut(), 1, FFTW_WISDOM_ONLY).is_null());
        fftwf_print_plan(pf);
        fftwf_flops(pf.cast(), null_mut(), null_mut(), null_mut());
        assert_eq!(fftwf_cost(pf.cast()), 0.0);
        fftwf_destroy_plan(pf);
        fftw_set_timelimit(1.0);
        fftwf_set_timelimit(1.0);
        fftw_cleanup();
        fftwf_cleanup();
    }
}

#[test]
fn an_execution_from_page_locked_input_completes_before_returning() {
    if !setup() {
        return;
    }
    // Page-locked input, device output: the input may be refilled as soon as fftwf_execute returns.
    let n = 1usize << 20;
    let x = complex(n, 3);
    let buf = fftwf_alloc_complex(n);
    assert!(!buf.is_null());
    let data = unsafe { std::slice::from_raw_parts_mut(buf.cast::<f32>(), 2 * n) };
    data.copy_from_slice(&interleave::<f32>(&x));
    let out = upload(&vec![0f32; 2 * n]);
    let p = unsafe { fftwf_plan_dft_1d(n as i32, buf, out as *mut _, -1, FFTW_ESTIMATE) };
    assert!(!p.is_null());
    unsafe { fftwf_execute(p) };
    data.fill(0.0);
    let got = deinterleave(&download::<f32>(out, 2 * n));
    // Spot check against the CPU: a few frequencies of the direct sum.
    for k in [0usize, 1, 12345, n - 1] {
        let w: C = x.iter().enumerate().fold([0.0, 0.0], |a, (j, v)| {
            let t = -2.0 * std::f64::consts::PI * ((j * k) % n) as f64 / n as f64;
            [a[0] + v[0] * t.cos() - v[1] * t.sin(), a[1] + v[0] * t.sin() + v[1] * t.cos()]
        });
        let scale = w[0].abs().max(w[1].abs()).max(1.0);
        assert!((got[k][0] - w[0]).abs() / scale < 1e-3 && (got[k][1] - w[1]).abs() / scale < 1e-3, "bin {k}");
    }
    unsafe {
        fftwf_destroy_plan(p);
        fftwf_free(buf.cast());
    }
}

#[test]
fn new_array_executions_of_one_plan_from_several_threads_match_the_cpu() {
    if !setup() {
        return;
    }
    let n = 96usize;
    let mut a = vec![0f64; 2 * n];
    let mut b = vec![0f64; 2 * n];
    let p = unsafe { fftw_plan_dft_1d(n as i32, a.as_mut_ptr().cast(), b.as_mut_ptr().cast(), -1, FFTW_ESTIMATE) };
    assert!(!p.is_null());
    let shared = p as usize;
    let threads: Vec<_> = (0..4u32)
        .map(|t| {
            std::thread::spawn(move || {
                assert!(context());
                for round in 0..8 {
                    let x = complex(n, 100 + 10 * t + round);
                    let mut input = interleave::<f64>(&x);
                    let mut output = vec![0f64; 2 * n];
                    let p = shared as zlocm_fft_sys::fftw_plan;
                    unsafe { fftw_execute_dft(p, input.as_mut_ptr().cast(), output.as_mut_ptr().cast()) };
                    check(&deinterleave(&output), &dft(&x, &[n], 1, -1.0), 1e-12, "thread");
                }
            })
        })
        .collect();
    threads.into_iter().for_each(|t| t.join().unwrap());
    unsafe { fftw_destroy_plan(p) };
}

#[test]
fn preserve_input_keeps_a_device_input_of_a_1d_c2r_plan() {
    if !setup() {
        return;
    }
    let n = 64usize;
    let x = values(n, 5);
    let spectrum = r2c(&x, &[n], 1);
    let input = interleave::<f64>(&spectrum);
    let i = upload(&input);
    let o = upload(&vec![0f64; n]);
    let p = unsafe { fftw_plan_dft_c2r_1d(n as i32, i as *mut _, o as *mut f64, FFTW_ESTIMATE | FFTW_PRESERVE_INPUT) };
    assert!(!p.is_null());
    unsafe { fftw_execute(p) };
    let got = download::<f64>(o, n);
    let want: Vec<f64> = x.iter().map(|v| v * n as f64).collect();
    let e = got.iter().zip(&want).map(|(g, w)| (g - w).abs()).fold(0.0, f64::max);
    assert!(e < 1e-9, "c2r: {e}");
    assert_eq!(download::<f64>(i, 2 * (n / 2 + 1)), input, "the input changed");
    unsafe { fftw_destroy_plan(p) };
}

#[test]
fn fftw_free_frees_with_the_allocating_function() {
    if !setup() {
        return;
    }
    let d = zlocm_cuda::driver().unwrap();
    unsafe {
        // Page-locked and pageable blocks of fftw_malloc (the latter past a pinned limit of 0, in a child process
        // so that the environment of the other tests stays as it is).
        let p = fftw_malloc(1000);
        std::ptr::write_bytes(p.cast::<u8>(), 1, 1000);
        fftw_free(p);
        // Memory the program registered is left to it: still registered after fftw_free.
        let mut v = vec![0u8; 1 << 16];
        assert_eq!((d.cuMemHostRegister_v2)(v.as_mut_ptr().cast(), v.len(), 0), zlocm_cuda::CUDA_SUCCESS);
        fftw_free(v.as_mut_ptr().cast());
        assert_eq!((d.cuMemHostUnregister)(v.as_mut_ptr().cast()), zlocm_cuda::CUDA_SUCCESS);
        v[0] = 1;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "pageable_allocations_child", "--nocapture"])
        .env("ZLOCM_TEST_PAGEABLE_CHILD", "1")
        .env("HIPFFTW_BYTE_SIZE_LIMIT_PINNED_HOST_ALLOC", "0")
        .status()
        .unwrap();
    assert!(status.success());
}

/// Run by `fftw_free_frees_with_the_allocating_function` in a child with a pinned limit of 0: pageable blocks, and
/// a size whose rounding to the alignment overflows gives null.
#[test]
fn pageable_allocations_child() {
    if std::env::var("ZLOCM_TEST_PAGEABLE_CHILD").is_err() || !setup() {
        return;
    }
    let p = fftw_malloc(100);
    assert!(!p.is_null());
    unsafe {
        std::ptr::write_bytes(p.cast::<u8>(), 2, 100);
        fftw_free(p);
    }
    assert!(fftw_malloc(usize::MAX - 10).is_null());
}

fn store_layout<T: Copy>(packed: &[T], offsets: &[usize], padding: T) -> Vec<T> {
    let mut buffer = vec![padding; offsets.iter().copied().max().unwrap() + 1];
    for (&value, &offset) in packed.iter().zip(offsets) {
        buffer[offset] = value;
    }
    buffer
}

fn read_layout<T: Copy + PartialEq + std::fmt::Debug>(buffer: &[T], offsets: &[usize], padding: T) -> Vec<T> {
    for (i, &value) in buffer.iter().enumerate() {
        if !offsets.contains(&i) {
            assert_eq!(value, padding, "output padding at {i}");
        }
    }
    offsets.iter().map(|&i| buffer[i]).collect()
}

fn layout_offsets(rows: usize, columns: usize, row_stride: usize, stride: usize, distance: usize) -> Vec<usize> {
    (0..2)
        .flat_map(|batch| {
            (0..rows)
                .flat_map(move |row| (0..columns).map(move |col| batch * distance + row * row_stride + col * stride))
        })
        .collect()
}

#[test]
fn rocm714_advanced_planners_execute_all_precisions_and_transform_kinds() {
    if !setup() {
        return;
    }
    macro_rules! check_planners {
        (
            $ty:ty, $tolerance:expr, $execute:ident, $destroy:ident,
            $mc:ident, $mr:ident, $mi:ident, $gc:ident, $gr:ident, $gi:ident, $wc:ident, $wr:ident, $wi:ident
        ) => {{
            let sentinel: $ty = 41.25;
            let directions = [FftwDim { n: 2, is: 12, os: 15 }, FftwDim { n: 5, is: 2, os: 3 }];
            let directions64 =
                directions.map(|dim| FftwDim { n: dim.n as isize, is: dim.is as isize, os: dim.os as isize });
            let batch = FftwDim { n: 2, is: 31, os: 37 };
            let batch64 = FftwDim { n: 2isize, is: 31, os: 37 };
            let lengths = [2, 5];
            let input_offsets = layout_offsets(2, 5, 12, 2, 31);
            let output_offsets = layout_offsets(2, 5, 15, 3, 37);
            let input = complex(20, 715);
            let expected = dft(&input, &[2, 5], 2, -1.0);
            let input: Vec<[$ty; 2]> = input.iter().map(|v| v.map(<$ty as Real>::from_f64)).collect();
            for planner in 0..3 {
                let mut input = store_layout(&input, &input_offsets, [sentinel; 2]);
                let mut output = vec![[sentinel; 2]; output_offsets.last().unwrap() + 1];
                let ptrs = (input.as_mut_ptr(), output.as_mut_ptr());
                let p = unsafe {
                    match planner {
                        0 => $mc(
                            2,
                            lengths.as_ptr(),
                            2,
                            ptrs.0,
                            [2, 6].as_ptr(),
                            2,
                            31,
                            ptrs.1,
                            std::ptr::null(),
                            3,
                            37,
                            -1,
                            FFTW_ESTIMATE,
                        ),
                        1 => $gc(2, directions.as_ptr(), 1, &batch, ptrs.0, ptrs.1, -1, FFTW_ESTIMATE),
                        _ => $wc(2, directions64.as_ptr(), 1, &batch64, ptrs.0, ptrs.1, -1, FFTW_ESTIMATE),
                    }
                };
                assert!(!p.is_null(), "complex planner {planner}");
                unsafe {
                    $execute(p);
                    $destroy(p)
                };
                let got: Vec<C> =
                    read_layout(&output, &output_offsets, [sentinel; 2]).iter().map(|c| c.map(Real::to_f64)).collect();
                check(&got, &expected, $tolerance, "batched complex FFT");
            }

            let n = 5;
            let real_offsets = layout_offsets(1, 5, 0, 2, 13);
            let complex_offsets = layout_offsets(1, 3, 0, 3, 11);
            let input = values(10, 714);
            let expected = r2c(&input, &[5], 2);
            let input: Vec<$ty> = input.iter().map(|&v| <$ty as Real>::from_f64(v)).collect();
            let dim = FftwDim { n, is: 2, os: 3 };
            let dim64 = FftwDim { n: n as isize, is: 2, os: 3 };
            let batch = FftwDim { n: 2, is: 13, os: 11 };
            let batch64 = FftwDim { n: 2isize, is: 13, os: 11 };
            let inv_dim = FftwDim { n, is: 3, os: 2 };
            let inv_dim64 = FftwDim { n: n as isize, is: 3, os: 2 };
            let inv_batch = FftwDim { n: 2, is: 11, os: 13 };
            let inv_batch64 = FftwDim { n: 2isize, is: 11, os: 13 };
            for planner in 0..3 {
                let mut real = store_layout(&input, &real_offsets, sentinel);
                let mut frequency = vec![[sentinel; 2]; complex_offsets.last().unwrap() + 1];
                let ptrs = (real.as_mut_ptr(), frequency.as_mut_ptr());
                let p = unsafe {
                    match planner {
                        0 => $mr(
                            1,
                            &n,
                            2,
                            ptrs.0,
                            std::ptr::null(),
                            2,
                            13,
                            ptrs.1,
                            std::ptr::null(),
                            3,
                            11,
                            FFTW_ESTIMATE,
                        ),
                        1 => $gr(1, &dim, 1, &batch, ptrs.0, ptrs.1, FFTW_ESTIMATE),
                        _ => $wr(1, &dim64, 1, &batch64, ptrs.0, ptrs.1, FFTW_ESTIMATE),
                    }
                };
                assert!(!p.is_null(), "real forward planner {planner}");
                unsafe {
                    $execute(p);
                    $destroy(p)
                };
                let got: Vec<C> = read_layout(&frequency, &complex_offsets, [sentinel; 2])
                    .iter()
                    .map(|c| c.map(Real::to_f64))
                    .collect();
                check(&got, &expected, $tolerance, "batched real forward FFT");

                let mut real = vec![sentinel; real_offsets.last().unwrap() + 1];
                let ptrs = (frequency.as_mut_ptr(), real.as_mut_ptr());
                let flags = FFTW_ESTIMATE | FFTW_PRESERVE_INPUT;
                let p = unsafe {
                    match planner {
                        0 => $mi(1, &n, 2, ptrs.0, std::ptr::null(), 3, 11, ptrs.1, std::ptr::null(), 2, 13, flags),
                        1 => $gi(1, &inv_dim, 1, &inv_batch, ptrs.0, ptrs.1, flags),
                        _ => $wi(1, &inv_dim64, 1, &inv_batch64, ptrs.0, ptrs.1, flags),
                    }
                };
                assert!(!p.is_null(), "real inverse planner {planner}");
                unsafe {
                    $execute(p);
                    $destroy(p)
                };
                let restored = read_layout(&real, &real_offsets, sentinel);
                let got: Vec<f64> = restored.iter().map(|&v| v.to_f64() / 5.0).collect();
                assert!(error_real(&got, &f64s(&input)) < $tolerance, "batched real inverse FFT");
            }
        }};
    }

    check_planners!(
        f64,
        1e-12,
        fftw_execute,
        fftw_destroy_plan,
        fftw_plan_many_dft,
        fftw_plan_many_dft_r2c,
        fftw_plan_many_dft_c2r,
        fftw_plan_guru_dft,
        fftw_plan_guru_dft_r2c,
        fftw_plan_guru_dft_c2r,
        fftw_plan_guru64_dft,
        fftw_plan_guru64_dft_r2c,
        fftw_plan_guru64_dft_c2r
    );
    check_planners!(
        f32,
        1e-5,
        fftwf_execute,
        fftwf_destroy_plan,
        fftwf_plan_many_dft,
        fftwf_plan_many_dft_r2c,
        fftwf_plan_many_dft_c2r,
        fftwf_plan_guru_dft,
        fftwf_plan_guru_dft_r2c,
        fftwf_plan_guru_dft_c2r,
        fftwf_plan_guru64_dft,
        fftwf_plan_guru64_dft_r2c,
        fftwf_plan_guru64_dft_c2r
    );
}

#[test]
fn rocm714_advanced_planners_reject_invalid_or_aliased_layouts() {
    let mut input = [[0.0; 2]; 8];
    let mut output = [[0.0; 2]; 8];
    let (input, output) = (input.as_mut_ptr(), output.as_mut_ptr());
    let n = [2, 4];
    let dims = [FftwDim { n: 2isize, is: 4, os: 4 }, FftwDim { n: 4, is: 1, os: 1 }];
    let batch = FftwDim { n: 2isize, is: 8, os: 4 };
    let overlapping_3d =
        [FftwDim { n: 2isize, is: 12, os: 5 }, FftwDim { n: 2, is: 4, os: 3 }, FftwDim { n: 2, is: 1, os: 2 }];
    let singleton_batch = FftwDim { n: 1isize, is: 0, os: 0 };
    let enormous = FftwDim { n: 3isize, is: 1, os: isize::MAX };
    unsafe {
        assert!(
            fftw_plan_many_dft(2, n.as_ptr(), 2, input, n.as_ptr(), 1, 8, output, n.as_ptr(), 1, 4, -1, FFTW_ESTIMATE)
                .is_null()
        );
        assert!(
            fftw_plan_many_dft(
                2,
                n.as_ptr(),
                1,
                input,
                [2, 3].as_ptr(),
                1,
                0,
                output,
                n.as_ptr(),
                1,
                0,
                -1,
                FFTW_ESTIMATE
            )
            .is_null()
        );
        assert!(fftw_plan_guru64_dft(2, dims.as_ptr(), 0, &batch, input, output, -1, FFTW_ESTIMATE).is_null());
        assert!(fftw_plan_guru64_dft(2, dims.as_ptr(), 1, &batch, input, output, -1, FFTW_ESTIMATE).is_null());
        assert!(
            fftw_plan_guru64_dft(3, overlapping_3d.as_ptr(), 1, &singleton_batch, input, output, -1, FFTW_ESTIMATE)
                .is_null()
        );
        assert!(fftw_plan_guru64_dft(1, &enormous, 1, &singleton_batch, input, output, -1, FFTW_ESTIMATE).is_null());
    }
}
