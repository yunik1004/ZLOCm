//! zlocm's hipFFTW on this machine's cuFFT, against a CPU DFT: every function of libhipfftw, on pageable host
//! memory, page-locked host memory (`fftw_malloc`) and device memory. Each test returns early, passing, when there
//! is no CUDA device or no cuFFT.

use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_fft::hipfftw::*;
use zlocm_fft_sys::{FFTW_ESTIMATE, FFTW_MEASURE, FFTW_PRESERVE_INPUT, FFTW_WISDOM_ONLY};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dft.rs"]
mod dft;

use cuda::*;
use dft::*;

/// The device's primary context current, or false without a device or cuFFT.
fn setup() -> bool {
    if !context() {
        return false;
    }
    let p = unsafe { fftw_plan_dft_1d(8, null_mut(), null_mut(), -1, FFTW_ESTIMATE) };
    if p.is_null() {
        eprintln!("no cuFFT: skipped");
        return false;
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
