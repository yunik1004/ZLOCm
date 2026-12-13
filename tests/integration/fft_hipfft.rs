//! zlocm's hipFFT on this machine's cuFFT, against a CPU DFT: every function of libhipfft. Each test fails when there is no CUDA device or no cuFFT.

#[path = "common/require.rs"]
mod require;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_fft::hipfft::*;
use zlocm_fft_sys::hipDataType::*;
use zlocm_fft_sys::hipfftHandle;
use zlocm_fft_sys::hipfftLibraryPropertyType_t::*;
use zlocm_fft_sys::hipfftResult_t::*;
use zlocm_fft_sys::hipfftType_t::*;
use zlocm_fft_sys::hipfftXtCallbackType_t::*;
use zlocm_fft_sys::hipfftXtCopyType_t::*;
use zlocm_fft_sys::hipfftXtSubFormat_t::*;

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dft.rs"]
mod dft;
#[path = "common/rocm.rs"]
mod rocm;

use cuda::*;
use dft::*;

macro_rules! ok {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        let r = unsafe { $e };
        assert_eq!(r, HIPFFT_SUCCESS, "{}", stringify!($e))
    }};
}

/// The device's primary context current, or false without a device or cuFFT.
fn setup() -> bool {
    rocm::rocfft();
    if !context() {
        return false;
    }
    let mut h = null_mut();
    match hipfftPlan1d(Some(&mut h), 8, HIPFFT_C2C, 1) {
        HIPFFT_SUCCESS => {
            ok!(hipfftDestroy(h));
            true
        }
        s => {
            require::missing(&format!("cuFFT (status {s})"), require::TOOLKIT);
        }
    }
}

fn sync() {
    let _: Vec<u8> = download(upload(&[0u8]), 1);
}

fn check(got: &[C], want: &[C], tolerance: f64, what: &str) {
    let e = error(got, want);
    assert!(e < tolerance, "{what}: error {e}");
}

#[test]
fn plan_1d_2d_3d_and_each_exec_match_the_cpu() {
    if !setup() {
        return;
    }
    // C2C and Z2Z, 1D batched, 2D and 3D (nx slowest), out of place and in place.
    for (dims, batch) in [(vec![20usize], 3usize), (vec![6, 10], 1), (vec![3, 4, 5], 1)] {
        let total: usize = dims.iter().product::<usize>() * batch;
        let x = complex(total, 1);
        let make = |t| {
            let mut h = null_mut();
            let r = match dims.len() {
                1 => hipfftPlan1d(Some(&mut h), dims[0] as i32, t, batch as i32),
                2 => hipfftPlan2d(Some(&mut h), dims[0] as i32, dims[1] as i32, t),
                _ => hipfftPlan3d(Some(&mut h), dims[0] as i32, dims[1] as i32, dims[2] as i32, t),
            };
            assert_eq!(r, HIPFFT_SUCCESS);
            h
        };
        for (dir, sign) in [(-1, -1.0), (1, 1.0)] {
            let want = dft(&x, &dims, batch, sign);
            let h = make(HIPFFT_Z2Z);
            let (i, o) = (upload(&interleave::<f64>(&x)), upload(&vec![0f64; 2 * total]));
            ok!(hipfftExecZ2Z(h, i as *mut _, o as *mut _, dir));
            check(&deinterleave(&download::<f64>(o, 2 * total)), &want, 1e-12, "Z2Z");
            ok!(hipfftExecZ2Z(h, i as *mut _, i as *mut _, dir));
            check(&deinterleave(&download::<f64>(i, 2 * total)), &want, 1e-12, "Z2Z in place");
            ok!(hipfftDestroy(h));
            let h = make(HIPFFT_C2C);
            let (i, o) = (upload(&interleave::<f32>(&x)), upload(&vec![0f32; 2 * total]));
            ok!(hipfftExecC2C(h, i as *mut _, o as *mut _, dir));
            check(&deinterleave(&download::<f32>(o, 2 * total)), &want, 1e-5, "C2C");
            assert_eq!(unsafe { hipfftExecC2C(h, i as *mut _, i as *mut _, 0) }, HIPFFT_EXEC_FAILED);
            free(i);
            ok!(hipfftDestroy(h));
        }
        // R2C / C2R and D2Z / Z2D.
        let real = values(total, 2);
        let spectrum = r2c(&real, &dims, batch);
        let half = spectrum.len();
        let scaled: Vec<f64> = real.iter().map(|v| v * (total / batch) as f64).collect();
        let h = make(HIPFFT_D2Z);
        let (i, o) = (upload(&real), upload(&vec![0f64; 2 * half]));
        ok!(hipfftExecD2Z(h, i as *mut _, o as *mut _));
        check(&deinterleave(&download::<f64>(o, 2 * half)), &spectrum, 1e-12, "D2Z");
        ok!(hipfftDestroy(h));
        free(i);
        let h = make(HIPFFT_Z2D);
        let (i, o) = (upload(&interleave::<f64>(&spectrum)), upload(&vec![0f64; total]));
        ok!(hipfftExecZ2D(h, i as *mut _, o as *mut _));
        assert!(error_real(&download::<f64>(o, total), &scaled) < 1e-12, "Z2D");
        ok!(hipfftDestroy(h));
        free(i);
        let h = make(HIPFFT_R2C);
        let (i, o) = (upload(&reals::<f32>(&real)), upload(&vec![0f32; 2 * half]));
        ok!(hipfftExecR2C(h, i as *mut _, o as *mut _));
        check(&deinterleave(&download::<f32>(o, 2 * half)), &spectrum, 1e-5, "R2C");
        ok!(hipfftDestroy(h));
        free(i);
        let h = make(HIPFFT_C2R);
        let (i, o) = (upload(&interleave::<f32>(&spectrum)), upload(&vec![0f32; total]));
        ok!(hipfftExecC2R(h, i as *mut _, o as *mut _));
        assert!(error_real(&f64s(&download::<f32>(o, total)), &scaled) < 1e-5, "C2R");
        ok!(hipfftDestroy(h));
        free(i);
    }
}

#[test]
fn plan_many_with_embeds_strides_and_distances_matches_the_cpu() {
    if !setup() {
        return;
    }
    // 2D 4 x 6 transforms, batch 2: input embedded in 5 x 8 with stride 2, output packed in 4 x 6 with stride 1.
    let (n, batch) = ([4i32, 6], 2usize);
    let (inembed, istride, idist) = ([5i32, 8], 2usize, 90usize);
    let x = complex(48 * batch, 9);
    let mut input = vec![[0.0, 0.0]; idist * batch];
    for b in 0..batch {
        for r in 0..4 {
            for c in 0..6 {
                input[b * idist + (r * 8 + c) * istride] = x[b * 24 + r * 6 + c];
            }
        }
    }
    let want = dft(&x, &[4, 6], batch, -1.0);
    let (mut n_, mut ie, mut oe) = (n, inembed, [4i32, 6]);
    for many64 in [false, true] {
        let mut h = null_mut();
        let mut size = usize::MAX;
        if many64 {
            ok!(hipfftCreate(Some(&mut h)));
            let (mut n64, mut ie64, mut oe64) = ([4i64, 6], [5i64, 8], [4i64, 6]);
            ok!(hipfftMakePlanMany64(
                h,
                2,
                n64.as_mut_ptr(),
                ie64.as_mut_ptr(),
                2,
                90,
                oe64.as_mut_ptr(),
                1,
                24,
                HIPFFT_Z2Z,
                2,
                Some(&mut size)
            ));
        } else {
            ok!(hipfftPlanMany(
                Some(&mut h),
                2,
                n_.as_mut_ptr(),
                ie.as_mut_ptr(),
                2,
                90,
                oe.as_mut_ptr(),
                1,
                24,
                HIPFFT_Z2Z,
                2
            ));
            ok!(hipfftGetSize(h, Some(&mut size)));
        }
        assert_ne!(size, usize::MAX);
        let (i, o) = (upload(&interleave::<f64>(&input)), upload(&vec![0f64; 48 * batch]));
        ok!(hipfftExecZ2Z(h, i as *mut _, o as *mut _, -1));
        check(&deinterleave(&download::<f64>(o, 48 * batch)), &want, 1e-12, "PlanMany");
        free(i);
        ok!(hipfftDestroy(h));
    }
    // MakePlanMany without embeds: packed.
    let mut h = null_mut();
    ok!(hipfftCreate(Some(&mut h)));
    let mut size = 0;
    ok!(hipfftMakePlanMany(h, 2, n_.as_mut_ptr(), null_mut(), 1, 0, null_mut(), 1, 0, HIPFFT_Z2Z, 2, Some(&mut size)));
    let (i, o) = (upload(&interleave::<f64>(&x)), upload(&vec![0f64; 48 * batch]));
    ok!(hipfftExecZ2Z(h, i as *mut _, o as *mut _, -1));
    check(&deinterleave(&download::<f64>(o, 48 * batch)), &want, 1e-12, "MakePlanMany");
    free(i);
    ok!(hipfftDestroy(h));
    // Bad arguments.
    let mut h = null_mut();
    let s = unsafe {
        hipfftPlanMany(Some(&mut h), 2, n_.as_mut_ptr(), ie.as_mut_ptr(), 1, 0, null_mut(), 1, 0, HIPFFT_C2C, 1)
    };
    assert_eq!(s, HIPFFT_INVALID_VALUE);
    assert_eq!(hipfftPlan1d(Some(&mut h), -1, HIPFFT_C2C, 1), HIPFFT_INVALID_SIZE);
    assert_eq!(hipfftPlan1d(Some(&mut h), 8, 0x99, 1), HIPFFT_NOT_IMPLEMENTED);
}

#[test]
fn make_plans_sizes_work_areas_scale_and_streams_answer_as_hipfft_does() {
    if !setup() {
        return;
    }
    let n = 1000; // 2^3 5^3: cuFFT asks a work area.
    let mut sizes = [0usize; 12];
    ok!(hipfftEstimate1d(n, HIPFFT_C2C, 2, Some(&mut sizes[0])));
    ok!(hipfftEstimate2d(40, 25, HIPFFT_C2C, Some(&mut sizes[1])));
    ok!(hipfftEstimate3d(10, 10, 10, HIPFFT_Z2Z, Some(&mut sizes[2])));
    let mut nn = [n];
    ok!(hipfftEstimateMany(1, nn.as_mut_ptr(), null_mut(), 1, 0, null_mut(), 1, 0, HIPFFT_C2C, 2, Some(&mut sizes[3])));
    ok!(hipfftGetSize1d(null_mut(), n, HIPFFT_C2C, 2, Some(&mut sizes[4])));
    ok!(hipfftGetSize2d(null_mut(), 40, 25, HIPFFT_C2C, Some(&mut sizes[5])));
    ok!(hipfftGetSize3d(null_mut(), 10, 10, 10, HIPFFT_Z2Z, Some(&mut sizes[6])));
    ok!(hipfftGetSizeMany(
        null_mut(),
        1,
        nn.as_mut_ptr(),
        null_mut(),
        1,
        0,
        null_mut(),
        1,
        0,
        HIPFFT_C2C,
        2,
        Some(&mut sizes[7])
    ));
    let mut nn64 = [n as i64];
    ok!(hipfftGetSizeMany64(
        null_mut(),
        1,
        nn64.as_mut_ptr(),
        null_mut(),
        1,
        0,
        null_mut(),
        1,
        0,
        HIPFFT_C2C,
        2,
        Some(&mut sizes[8])
    ));
    ok!(hipfftXtGetSizeMany(
        null_mut(),
        1,
        nn64.as_mut_ptr(),
        null_mut(),
        1,
        0,
        HIP_C_32F,
        null_mut(),
        1,
        0,
        HIP_C_32F,
        2,
        Some(&mut sizes[9]),
        HIP_C_32F
    ));
    assert_eq!(sizes[0], sizes[3]);
    assert_eq!(sizes[0], sizes[4]);
    assert_eq!(sizes[1], sizes[5]);
    assert_eq!(sizes[2], sizes[6]);
    assert_eq!(sizes[0], sizes[7]);
    assert_eq!(sizes[0], sizes[8]);
    assert_eq!(sizes[0], sizes[9]);
    // A plan without auto-allocation runs on the work area given, scaled.
    let x = complex(2 * n as usize, 4);
    let want: Vec<C> = dft(&x, &[n as usize], 2, -1.0).iter().map(|c| [c[0] * 0.25, c[1] * 0.25]).collect();
    let mut h = null_mut();
    ok!(hipfftCreate(Some(&mut h)));
    ok!(hipfftSetAutoAllocation(h, 0));
    ok!(hipfftExtPlanScaleFactor(h, 0.25));
    let mut size = 0;
    ok!(hipfftMakePlan1d(h, n, HIPFFT_C2C, 2, Some(&mut size)));
    assert_eq!(size, sizes[0]);
    let work = upload(&vec![0u8; size.max(1)]);
    ok!(hipfftSetWorkArea(h, work as *mut c_void));
    let mut stream = null_mut();
    assert_eq!(unsafe { (zlocm_cuda::driver().unwrap().cuStreamCreate)(&mut stream, 1) }, 0);
    ok!(hipfftSetStream(h, stream.cast()));
    let (i, o) = (upload(&interleave::<f32>(&x)), upload(&vec![0f32; 4 * n as usize]));
    ok!(hipfftExecC2C(h, i as *mut _, o as *mut _, -1));
    assert_eq!(unsafe { (zlocm_cuda::driver().unwrap().cuStreamSynchronize)(stream) }, 0);
    check(&deinterleave(&download::<f32>(o, 4 * n as usize)), &want, 1e-5, "work area, scale, stream");
    ok!(hipfftDestroy(h));
    free(i);
    free(work);
    // MakePlan2d / 3d.
    for rank in [2, 3] {
        let mut h = null_mut();
        ok!(hipfftCreate(Some(&mut h)));
        let mut size = 0;
        let dims = if rank == 2 { vec![8usize, 6] } else { vec![4, 3, 5] };
        if rank == 2 {
            ok!(hipfftMakePlan2d(h, 8, 6, HIPFFT_Z2Z, Some(&mut size)));
        } else {
            ok!(hipfftMakePlan3d(h, 4, 3, 5, HIPFFT_Z2Z, Some(&mut size)));
        }
        let total: usize = dims.iter().product();
        let x = complex(total, 6);
        let (i, o) = (upload(&interleave::<f64>(&x)), upload(&vec![0f64; 2 * total]));
        ok!(hipfftExecZ2Z(h, i as *mut _, o as *mut _, 1));
        check(&deinterleave(&download::<f64>(o, 2 * total)), &dft(&x, &dims, 1, 1.0), 1e-12, "MakePlan");
        free(i);
        ok!(hipfftDestroy(h));
    }
    // Version and properties: rocFFT 1.0.36's.
    let mut v = 0;
    ok!(hipfftGetVersion(Some(&mut v)));
    assert_eq!(v, 10036);
    let (mut major, mut minor, mut patch) = (0, 0, 0);
    ok!(hipfftGetProperty(HIPFFT_MAJOR_VERSION, Some(&mut major)));
    ok!(hipfftGetProperty(HIPFFT_MINOR_VERSION, Some(&mut minor)));
    ok!(hipfftGetProperty(HIPFFT_PATCH_LEVEL, Some(&mut patch)));
    assert_eq!((major, minor, patch), (1, 0, 36));
    assert_eq!(unsafe { hipfftExecC2C(null_mut(), null_mut(), null_mut(), -1) }, HIPFFT_INVALID_PLAN);
}

#[test]
fn xt_plans_in_half_single_and_double_match_the_cpu() {
    if !setup() {
        return;
    }
    let n = 64usize;
    let x = complex(3 * n, 8);
    let want = dft(&x, &[n], 3, -1.0);
    let real = values(3 * n, 9);
    let spectrum = r2c(&real, &[n], 3);
    for (ct, rt, tol) in [(HIP_C_16F, HIP_R_16F, 2e-2), (HIP_C_32F, HIP_R_32F, 1e-5), (HIP_C_64F, HIP_R_64F, 1e-12)] {
        let to_dev = |c: &[C]| match ct {
            HIP_C_16F => upload(&interleave::<Half>(c)),
            HIP_C_32F => upload(&interleave::<f32>(c)),
            _ => upload(&interleave::<f64>(c)),
        };
        let from_dev = |p: u64, k: usize| match ct {
            HIP_C_16F => deinterleave(&download::<Half>(p, 2 * k)),
            HIP_C_32F => deinterleave(&download::<f32>(p, 2 * k)),
            _ => deinterleave(&download::<f64>(p, 2 * k)),
        };
        let mut nn = [n as i64];
        let mut h = null_mut();
        let mut size = 0;
        ok!(hipfftCreate(Some(&mut h)));
        ok!(hipfftXtMakePlanMany(
            h,
            1,
            nn.as_mut_ptr(),
            null_mut(),
            1,
            0,
            ct,
            null_mut(),
            1,
            0,
            ct,
            3,
            Some(&mut size),
            ct
        ));
        let (i, o) = (to_dev(&x), to_dev(&vec![[0.0, 0.0]; 3 * n]));
        ok!(hipfftXtExec(h, i as *mut c_void, o as *mut c_void, -1));
        check(&from_dev(o, 3 * n), &want, tol, "XtExec C2C");
        ok!(hipfftDestroy(h));
        free(i);
        // Real to complex.
        let mut h = null_mut();
        ok!(hipfftCreate(Some(&mut h)));
        ok!(hipfftXtMakePlanMany(
            h,
            1,
            nn.as_mut_ptr(),
            null_mut(),
            1,
            0,
            rt,
            null_mut(),
            1,
            0,
            ct,
            3,
            Some(&mut size),
            ct
        ));
        let i = match rt {
            HIP_R_16F => upload(&reals::<Half>(&real)),
            HIP_R_32F => upload(&reals::<f32>(&real)),
            _ => upload(&real),
        };
        let o = to_dev(&vec![[0.0, 0.0]; spectrum.len()]);
        ok!(hipfftXtExec(h, i as *mut c_void, o as *mut c_void, -1));
        check(&from_dev(o, spectrum.len()), &spectrum, tol * 4.0, "XtExec R2C");
        ok!(hipfftDestroy(h));
        free(i);
    }
    let mut nn = [n as i64];
    let mut h = null_mut();
    ok!(hipfftCreate(Some(&mut h)));
    let s = unsafe {
        hipfftXtMakePlanMany(
            h,
            1,
            nn.as_mut_ptr(),
            null_mut(),
            1,
            0,
            HIP_C_32F,
            null_mut(),
            1,
            0,
            HIP_C_64F,
            1,
            None,
            HIP_C_32F,
        )
    };
    assert_eq!(s, HIPFFT_INVALID_VALUE);
    ok!(hipfftDestroy(h));
}

#[test]
fn callback_types_are_checked_and_an_address_of_no_function_fails() {
    if !setup() {
        return;
    }
    let mut h = null_mut();
    ok!(hipfftPlan1d(Some(&mut h), 16, HIPFFT_C2C, 1));
    let mut cb = [0x1000usize as *mut c_void];
    assert_eq!(unsafe { hipfftXtSetCallback(h, cb.as_mut_ptr(), HIPFFT_CB_LD_REAL, null_mut()) }, HIPFFT_INVALID_VALUE);
    assert_eq!(
        unsafe { hipfftXtSetCallback(h, cb.as_mut_ptr(), HIPFFT_CB_LD_COMPLEX_DOUBLE, null_mut()) },
        HIPFFT_INVALID_VALUE
    );
    ok!(hipfftXtSetCallback(h, cb.as_mut_ptr(), HIPFFT_CB_LD_COMPLEX, null_mut()));
    ok!(hipfftXtSetCallbackSharedSize(h, HIPFFT_CB_LD_COMPLEX, 0));
    assert_eq!(unsafe { hipfftXtSetCallbackSharedSize(h, HIPFFT_CB_LD_COMPLEX, 64) }, HIPFFT_INVALID_VALUE);
    let (i, o) = (upload(&[0f32; 32]), upload(&[0f32; 32]));
    assert_eq!(unsafe { hipfftExecC2C(h, i as *mut _, o as *mut _, -1) }, HIPFFT_EXEC_FAILED);
    ok!(hipfftXtClearCallback(h, HIPFFT_CB_LD_COMPLEX));
    ok!(hipfftExecC2C(h, i as *mut _, o as *mut _, -1));
    sync();
    // hipFFT keeps a shared size and hands it over with every later callback until that side's is set again.
    assert_eq!(unsafe { hipfftXtSetCallbackSharedSize(h, HIPFFT_CB_ST_COMPLEX, 32) }, HIPFFT_INVALID_VALUE);
    assert_eq!(unsafe { hipfftXtClearCallback(h, HIPFFT_CB_LD_COMPLEX) }, HIPFFT_INVALID_VALUE);
    ok!(hipfftXtSetCallbackSharedSize(h, HIPFFT_CB_ST_COMPLEX, 0));
    ok!(hipfftXtClearCallback(h, HIPFFT_CB_LD_COMPLEX));
    ok!(hipfftExecC2C(h, i as *mut _, o as *mut _, -1));
    sync();
    ok!(hipfftDestroy(h));
    free(i);
    free(o);
}

/// Runs a plan split over two bricks on device 0 through hipfftXt descriptors.
fn descriptors(t: u32, n: usize, batch: usize) {
    let mut h: hipfftHandle = null_mut();
    ok!(hipfftCreate(Some(&mut h)));
    let mut gpus = [0, 0];
    ok!(hipfftXtSetGPUs(h, 2, gpus.as_mut_ptr()));
    let mut size = 0;
    ok!(hipfftMakePlan1d(h, n as i32, t, batch as i32, Some(&mut size)));
    let (mut din, mut dout) = (null_mut(), null_mut());
    let (in_format, out_format) = (HIPFFT_XT_FORMAT_INPUT, HIPFFT_XT_FORMAT_OUTPUT);
    ok!(hipfftXtMalloc(h, Some(&mut din), in_format));
    ok!(hipfftXtMalloc(h, Some(&mut dout), out_format));
    match t {
        HIPFFT_Z2Z => {
            let x = complex(n * batch, 3);
            let mut host = interleave::<f64>(&x);
            ok!(hipfftXtMemcpy(h, din.cast(), host.as_mut_ptr().cast(), HIPFFT_COPY_HOST_TO_DEVICE));
            ok!(hipfftXtExecDescriptorZ2Z(h, din, dout, 1));
            let mut out = vec![0f64; 2 * n * batch];
            ok!(hipfftXtMemcpy(h, out.as_mut_ptr().cast(), dout.cast(), HIPFFT_COPY_DEVICE_TO_HOST));
            check(&deinterleave(&out), &dft(&x, &[n], batch, 1.0), 1e-12, "descriptor Z2Z");
            ok!(hipfftXtExecDescriptor(h, din, dout, -1));
            ok!(hipfftXtMemcpy(h, out.as_mut_ptr().cast(), dout.cast(), HIPFFT_COPY_DEVICE_TO_HOST));
            check(&deinterleave(&out), &dft(&x, &[n], batch, -1.0), 1e-12, "descriptor");
            // Device to device: the input copied into a third descriptor and transformed from there.
            let mut dcopy = null_mut();
            ok!(hipfftXtMalloc(h, Some(&mut dcopy), in_format));
            ok!(hipfftXtMemcpy(h, dcopy.cast(), din.cast(), HIPFFT_COPY_DEVICE_TO_DEVICE));
            ok!(hipfftXtExecDescriptorZ2Z(h, dcopy, dout, -1));
            ok!(hipfftXtMemcpy(h, out.as_mut_ptr().cast(), dout.cast(), HIPFFT_COPY_DEVICE_TO_HOST));
            check(&deinterleave(&out), &dft(&x, &[n], batch, -1.0), 1e-12, "device to device");
            ok!(hipfftXtFree(dcopy));
        }
        HIPFFT_C2C => {
            let x = complex(n * batch, 4);
            let mut host = interleave::<f32>(&x);
            ok!(hipfftXtMemcpy(h, din.cast(), host.as_mut_ptr().cast(), HIPFFT_COPY_HOST_TO_DEVICE));
            ok!(hipfftXtExecDescriptorC2C(h, din, dout, -1));
            let mut out = vec![0f32; 2 * n * batch];
            ok!(hipfftXtMemcpy(h, out.as_mut_ptr().cast(), dout.cast(), HIPFFT_COPY_DEVICE_TO_HOST));
            check(&deinterleave(&out), &dft(&x, &[n], batch, -1.0), 1e-5, "descriptor C2C");
        }
        HIPFFT_R2C | HIPFFT_D2Z => {
            let x = values(n * batch, 5);
            let want = r2c(&x, &[n], batch);
            let h2 = (n / 2 + 1) * batch;
            if t == HIPFFT_R2C {
                let mut host = reals::<f32>(&x);
                ok!(hipfftXtMemcpy(h, din.cast(), host.as_mut_ptr().cast(), HIPFFT_COPY_HOST_TO_DEVICE));
                ok!(hipfftXtExecDescriptorR2C(h, din, dout));
                let mut out = vec![0f32; 2 * h2];
                ok!(hipfftXtMemcpy(h, out.as_mut_ptr().cast(), dout.cast(), HIPFFT_COPY_DEVICE_TO_HOST));
                check(&deinterleave(&out), &want, 1e-5, "descriptor R2C");
            } else {
                let mut host = x.clone();
                ok!(hipfftXtMemcpy(h, din.cast(), host.as_mut_ptr().cast(), HIPFFT_COPY_HOST_TO_DEVICE));
                ok!(hipfftXtExecDescriptorD2Z(h, din, dout));
                let mut out = vec![0f64; 2 * h2];
                ok!(hipfftXtMemcpy(h, out.as_mut_ptr().cast(), dout.cast(), HIPFFT_COPY_DEVICE_TO_HOST));
                check(&deinterleave(&out), &want, 1e-12, "descriptor D2Z");
            }
        }
        _ => {
            let x = values(n * batch, 6);
            let spectrum = r2c(&x, &[n], batch);
            let want: Vec<f64> = x.iter().map(|v| v * n as f64).collect();
            if t == HIPFFT_C2R {
                let mut host = interleave::<f32>(&spectrum);
                ok!(hipfftXtMemcpy(h, din.cast(), host.as_mut_ptr().cast(), HIPFFT_COPY_HOST_TO_DEVICE));
                ok!(hipfftXtExecDescriptorC2R(h, din, dout));
                let mut out = vec![0f32; n * batch];
                ok!(hipfftXtMemcpy(h, out.as_mut_ptr().cast(), dout.cast(), HIPFFT_COPY_DEVICE_TO_HOST));
                assert!(error_real(&f64s(&out), &want) < 1e-5, "descriptor C2R");
            } else {
                let mut host = interleave::<f64>(&spectrum);
                ok!(hipfftXtMemcpy(h, din.cast(), host.as_mut_ptr().cast(), HIPFFT_COPY_HOST_TO_DEVICE));
                ok!(hipfftXtExecDescriptorZ2D(h, din, dout));
                let mut out = vec![0f64; n * batch];
                ok!(hipfftXtMemcpy(h, out.as_mut_ptr().cast(), dout.cast(), HIPFFT_COPY_DEVICE_TO_HOST));
                assert!(error_real(&out, &want) < 1e-12, "descriptor Z2D");
            }
        }
    }
    ok!(hipfftXtFree(din));
    ok!(hipfftXtFree(dout));
    ok!(hipfftDestroy(h));
}

#[test]
fn xt_descriptors_split_over_bricks_match_the_cpu() {
    if !setup() {
        return;
    }
    for t in [HIPFFT_Z2Z, HIPFFT_C2C, HIPFFT_R2C, HIPFFT_D2Z, HIPFFT_C2R, HIPFFT_Z2D] {
        descriptors(t, 32, 4);
    }
}

/// hipFFT's calls into rocFFT on rocFFT's trace layer, as AMD's hipFFT makes them through rocFFT's API: rocFFT set
/// up at the first plan, four descriptions, a plan per placement and direction, their work sizes, the descriptions
/// destroyed; the execution; the plans and the execution info destroyed (run in a child, which sets the variables).
#[test]
fn hipfft_calls_into_rocfft_are_traced() {
    if std::env::var("ZLOCM_TEST_TRACE_CHILD").is_ok() || !context() {
        return;
    }
    let path = std::env::temp_dir().join(format!("zlocm-hipfft-trace-{}", std::process::id()));
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "trace_child", "--nocapture"])
        .env("ZLOCM_TEST_TRACE_CHILD", "1")
        .env("ROCFFT_LAYER", "1")
        .env("ROCFFT_LOG_TRACE_PATH", &path)
        .status()
        .unwrap();
    assert!(status.success());
    let trace = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let names: Vec<&str> = trace.lines().map(|l| l.split(',').next().unwrap()).collect();
    let mut want = vec!["rocfft_setup"];
    want.extend(["rocfft_plan_description_create"; 4]);
    want.extend(["rocfft_plan_create"; 4]);
    want.extend(["rocfft_plan_get_work_buffer_size"; 4]);
    if names.contains(&"rocfft_execution_info_set_work_buffer") {
        want.push("rocfft_execution_info_set_work_buffer");
    }
    want.extend(["rocfft_plan_description_destroy"; 4]);
    want.extend(["rocfft_execution_info_set_stream", "rocfft_execute"]);
    want.extend(["rocfft_plan_destroy"; 4]);
    want.push("rocfft_execution_info_destroy");
    assert_eq!(names, want, "{trace}");
    assert!(trace.contains("rocfft_plan_create,plan,0x") && trace.contains(",lengths,[16],number_of_transforms,2,"));
}

#[test]
fn trace_child() {
    // No plan before this one: rocFFT is set up, and its trace opened, at hipFFT's first.
    if std::env::var("ZLOCM_TEST_TRACE_CHILD").is_err() || !context() {
        return;
    }
    rocm::rocfft();
    let mut plan: hipfftHandle = null_mut();
    assert_eq!(hipfftPlan1d(Some(&mut plan), 16, HIPFFT_C2C, 2), HIPFFT_SUCCESS);
    let x = complex(32, 1);
    let (i, o) = (upload(&interleave::<f32>(&x)), upload(&vec![0f32; 64]));
    unsafe {
        assert_eq!(hipfftSetStream(plan, null_mut()), HIPFFT_SUCCESS);
        assert_eq!(hipfftExecC2C(plan, i as _, o as _, -1), HIPFFT_SUCCESS);
        assert_eq!(hipfftDestroy(plan), HIPFFT_SUCCESS);
    }
}
