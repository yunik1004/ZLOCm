//! zlocm's rocFFT on this machine's cuFFT, against a CPU DFT: every function of librocfft. Each test returns early,
//! passing, when there is no CUDA device or no cuFFT.

use std::ffi::{CStr, c_void};
use std::ptr::null_mut;
use zlocm_fft::rocfft::*;
use zlocm_fft_sys::rocfft_array_type_e::*;
use zlocm_fft_sys::rocfft_comm_type_e::*;
use zlocm_fft_sys::rocfft_precision_e::*;
use zlocm_fft_sys::rocfft_result_placement_e::*;
use zlocm_fft_sys::rocfft_status_e::*;
use zlocm_fft_sys::rocfft_transform_type_e::*;
use zlocm_fft_sys::{rocfft_execution_info, rocfft_plan, rocfft_plan_description};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dft.rs"]
mod dft;

use cuda::*;
use dft::*;

macro_rules! ok {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        let status = unsafe { $e };
        assert_eq!(status, rocfft_status_success, "{}", stringify!($e))
    }};
}

/// The device's primary context current and rocFFT set up, or false without a device or cuFFT.
fn setup() -> bool {
    if !context() {
        return false;
    }
    ok!(rocfft_setup());
    let mut plan = null_mut();
    let n = 8usize;
    let s = unsafe {
        rocfft_plan_create(
            Some(&mut plan),
            rocfft_placement_notinplace,
            rocfft_transform_type_complex_forward,
            rocfft_precision_single,
            1,
            &n,
            1,
            null_mut(),
        )
    };
    if s != rocfft_status_success {
        eprintln!("no cuFFT (status {s}): skipped");
        return false;
    }
    ok!(rocfft_plan_destroy(plan));
    true
}

/// A description of `layout`'s strides, distances, offsets and array types, with `scale`.
struct Layout {
    in_array: u32,
    out_array: u32,
    in_offsets: [usize; 2],
    out_offsets: [usize; 2],
    in_strides: Vec<usize>,
    out_strides: Vec<usize>,
    in_dist: usize,
    out_dist: usize,
    scale: f64,
}

fn description(l: &Layout) -> rocfft_plan_description {
    let mut d = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut d)));
    ok!(rocfft_plan_description_set_data_layout(
        d,
        l.in_array,
        l.out_array,
        l.in_offsets.as_ptr(),
        l.out_offsets.as_ptr(),
        l.in_strides.len(),
        l.in_strides.as_ptr(),
        l.in_dist,
        l.out_strides.len(),
        l.out_strides.as_ptr(),
        l.out_dist,
    ));
    ok!(rocfft_plan_description_set_scale_factor(d, l.scale));
    d
}

fn plan(
    placement: u32,
    kind: u32,
    precision: u32,
    lengths: &[usize],
    batch: usize,
    desc: rocfft_plan_description,
) -> rocfft_plan {
    let mut p = null_mut();
    ok!(rocfft_plan_create(Some(&mut p), placement, kind, precision, lengths.len(), lengths.as_ptr(), batch, desc));
    p
}

/// Runs `p` from the device buffers `input` to `output` with an execution info of its own work buffer.
fn execute(p: rocfft_plan, input: &mut [u64], output: &mut [u64]) {
    let mut info: rocfft_execution_info = null_mut();
    ok!(rocfft_execution_info_create(Some(&mut info)));
    let mut bytes = 0;
    ok!(rocfft_plan_get_work_buffer_size(p, Some(&mut bytes)));
    let work = if bytes > 0 { upload(&vec![0u8; bytes]) } else { 0 };
    if bytes > 0 {
        ok!(rocfft_execution_info_set_work_buffer(info, work as *mut c_void, bytes));
    }
    ok!(rocfft_execution_info_set_stream(info, null_mut()));
    ok!(rocfft_execute(p, input.as_mut_ptr().cast(), output.as_mut_ptr().cast(), info));
    if bytes > 0 {
        let _: Vec<u8> = download(work, 1);
    }
    ok!(rocfft_execution_info_destroy(info));
}

/// A complex transform of `lengths` (fastest first) and `batch`, packed, out of place and in place.
fn complex_packed<T: Real>(precision: u32, lengths: &[usize], batch: usize, tolerance: f64) {
    let total: usize = lengths.iter().product::<usize>() * batch;
    let x = complex(total, 7);
    let slow: Vec<usize> = lengths.iter().rev().copied().collect();
    for (kind, sign) in [(rocfft_transform_type_complex_forward, -1.0), (rocfft_transform_type_complex_inverse, 1.0)] {
        let want = dft(&x, &slow, batch, sign);
        let p = plan(rocfft_placement_notinplace, kind, precision, lengths, batch, null_mut());
        let (i, o) = (upload(&interleave::<T>(&x)), upload(&vec![T::default(); 2 * total]));
        execute(p, &mut [i], &mut [o]);
        let got = deinterleave(&download::<T>(o, 2 * total));
        assert!(error(&got, &want) < tolerance, "{lengths:?} x{batch} kind {kind}: {}", error(&got, &want));
        ok!(rocfft_plan_destroy(p));
        let p = plan(rocfft_placement_inplace, kind, precision, lengths, batch, null_mut());
        execute(p, &mut [i], &mut []);
        let got = deinterleave(&download::<T>(i, 2 * total));
        assert!(error(&got, &want) < tolerance, "in place {lengths:?} x{batch}: {}", error(&got, &want));
        ok!(rocfft_plan_destroy(p));
    }
}

#[test]
fn complex_transforms_in_each_precision_and_rank_match_the_cpu() {
    if !setup() {
        return;
    }
    for lengths in [&[64usize][..], &[12, 10], &[4, 6, 5]] {
        complex_packed::<f64>(rocfft_precision_double, lengths, 3, 1e-12);
        complex_packed::<f32>(rocfft_precision_single, lengths, 3, 1e-5);
    }
    // Half: powers of two run in half precision on cuFFT, others in single precision through the packed buffers.
    complex_packed::<Half>(rocfft_precision_half, &[32], 2, 1e-2);
    complex_packed::<Half>(rocfft_precision_half, &[16, 8], 2, 1e-2);
    complex_packed::<Half>(rocfft_precision_half, &[12], 2, 1e-2);
    ok!(rocfft_cleanup());
}

#[test]
fn real_transforms_out_of_place_and_in_place_match_the_cpu() {
    if !setup() {
        return;
    }
    for lengths in [&[30usize][..], &[16, 6], &[10, 4, 3]] {
        let batch = 2;
        let n = lengths[0];
        let rest: usize = lengths[1..].iter().product();
        let (real, half) = (n * rest * batch, (n / 2 + 1) * rest * batch);
        let slow: Vec<usize> = lengths.iter().rev().copied().collect();
        let x = values(real, 3);
        let spectrum = r2c(&x, &slow, batch);
        // Out of place.
        let p = plan(
            rocfft_placement_notinplace,
            rocfft_transform_type_real_forward,
            rocfft_precision_double,
            lengths,
            batch,
            null_mut(),
        );
        let (i, o) = (upload(&x), upload(&vec![0f64; 2 * half]));
        execute(p, &mut [i], &mut [o]);
        let got = deinterleave(&download::<f64>(o, 2 * half));
        assert!(error(&got, &spectrum) < 1e-12, "r2c {lengths:?}");
        ok!(rocfft_plan_destroy(p));
        let p = plan(
            rocfft_placement_notinplace,
            rocfft_transform_type_real_inverse,
            rocfft_precision_single,
            lengths,
            batch,
            null_mut(),
        );
        let (i2, o2) = (upload(&interleave::<f32>(&spectrum)), upload(&vec![0f32; real]));
        execute(p, &mut [i2], &mut [o2]);
        let got = f64s(&download::<f32>(o2, real));
        let want: Vec<f64> = x.iter().map(|v| v * (n * rest) as f64).collect();
        assert!(error_real(&got, &want) < 1e-5, "c2r {lengths:?}");
        ok!(rocfft_plan_destroy(p));
        free(i);
        free(i2);
        // In place: real rows padded to 2 (n/2 + 1).
        let padded = 2 * (n / 2 + 1);
        let mut buf = vec![0f64; padded * rest * batch];
        for r in 0..rest * batch {
            buf[r * padded..r * padded + n].copy_from_slice(&x[r * n..(r + 1) * n]);
        }
        let b = upload(&buf);
        let p = plan(
            rocfft_placement_inplace,
            rocfft_transform_type_real_forward,
            rocfft_precision_double,
            lengths,
            batch,
            null_mut(),
        );
        execute(p, &mut [b], &mut []);
        ok!(rocfft_plan_destroy(p));
        let p = plan(
            rocfft_placement_inplace,
            rocfft_transform_type_real_inverse,
            rocfft_precision_double,
            lengths,
            batch,
            null_mut(),
        );
        execute(p, &mut [b], &mut []);
        ok!(rocfft_plan_destroy(p));
        let out = download::<f64>(b, buf.len());
        let got: Vec<f64> = (0..rest * batch).flat_map(|r| out[r * padded..r * padded + n].to_vec()).collect();
        assert!(error_real(&got, &want) < 1e-12, "in place round trip {lengths:?}");
    }
}

#[test]
fn strides_offsets_planar_data_and_scale_match_the_cpu() {
    if !setup() {
        return;
    }
    // A 2D 6 x 5 (fastest 6) transform, batch 3: input transposed with gaps, output planar with offsets.
    let (n0, n1, batch) = (6usize, 5usize, 3usize);
    let x = complex(n0 * n1 * batch, 11);
    let (is, idist, ioff) = ([n1 + 2, 1], (n1 + 2) * n0 + 3, 4);
    let mut input = vec![[0.0, 0.0]; ioff + idist * batch];
    for b in 0..batch {
        for j in 0..n1 {
            for i in 0..n0 {
                input[ioff + b * idist + i * is[0] + j * is[1]] = x[b * n0 * n1 + j * n0 + i];
            }
        }
    }
    let (os, odist, ooff) = ([2usize, 2 * n0 + 1], (2 * n0 + 1) * n1, [3usize, 5]);
    let ototal = ooff[1] + odist * batch;
    let layout = Layout {
        in_array: rocfft_array_type_complex_interleaved,
        out_array: rocfft_array_type_complex_planar,
        in_offsets: [ioff, 0],
        out_offsets: ooff,
        in_strides: is.to_vec(),
        out_strides: os.to_vec(),
        in_dist: idist,
        out_dist: odist,
        scale: 0.5,
    };
    let d = description(&layout);
    let p = plan(
        rocfft_placement_notinplace,
        rocfft_transform_type_complex_forward,
        rocfft_precision_double,
        &[n0, n1],
        batch,
        d,
    );
    ok!(rocfft_plan_get_print(p));
    let i = upload(&interleave::<f64>(&input));
    let (re, im) = (upload(&vec![0f64; ototal]), upload(&vec![0f64; ototal]));
    execute(p, &mut [i], &mut [re, im]);
    let (re, im) = (download::<f64>(re, ototal), download::<f64>(im, ototal));
    let want = dft(&x, &[n1, n0], batch, -1.0);
    let got: Vec<C> = (0..batch * n0 * n1)
        .map(|k| {
            let (b, j, i) = (k / (n0 * n1), k / n0 % n1, k % n0);
            let at = b * odist + i * os[0] + j * os[1];
            [re[ooff[0] + at] * 2.0, im[ooff[1] + at] * 2.0]
        })
        .collect();
    assert!(error(&got, &want) < 1e-12, "{}", error(&got, &want));
    ok!(rocfft_plan_destroy(p));
    ok!(rocfft_plan_description_destroy(d));
    free(i);
}

#[test]
fn fields_of_bricks_match_the_cpu() {
    if !setup() {
        return;
    }
    // A 1D length 16 transform, batch 4, both sides split by batch into two bricks on device 0.
    let (n, batch) = (16usize, 4usize);
    let x = complex(n * batch, 5);
    let want = dft(&x, &[n], batch, -1.0);
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    for side in 0..2 {
        let mut field = null_mut();
        ok!(rocfft_field_create(Some(&mut field)));
        for half in 0..2 {
            let (lower, upper, stride) = ([0usize, 2 * half], [n, 2 * half + 2], [1usize, n]);
            let mut brick = null_mut();
            ok!(rocfft_brick_create(Some(&mut brick), lower.as_ptr(), upper.as_ptr(), stride.as_ptr(), 2, 0));
            ok!(rocfft_field_add_brick(field, brick));
            ok!(rocfft_brick_destroy(brick));
        }
        if side == 0 {
            ok!(rocfft_plan_description_add_infield(desc, field));
        } else {
            ok!(rocfft_plan_description_add_outfield(desc, field));
        }
        ok!(rocfft_field_destroy(field));
    }
    let p = plan(
        rocfft_placement_notinplace,
        rocfft_transform_type_complex_forward,
        rocfft_precision_double,
        &[n],
        batch,
        desc,
    );
    let mut ins: Vec<u64> = (0..2).map(|h| upload(&interleave::<f64>(&x[h * 2 * n..(h + 1) * 2 * n]))).collect();
    let mut outs: Vec<u64> = (0..2).map(|_| upload(&vec![0f64; 4 * n])).collect();
    execute(p, &mut ins, &mut outs);
    let got: Vec<C> = outs.iter().flat_map(|&o| deinterleave(&download::<f64>(o, 4 * n))).collect();
    assert!(error(&got, &want) < 1e-12, "{}", error(&got, &want));
    ins.into_iter().for_each(free);
    ok!(rocfft_plan_destroy(p));
    ok!(rocfft_plan_description_destroy(desc));
}

#[test]
fn errors_callbacks_work_buffers_and_the_rest_answer_as_rocfft_does() {
    if !setup() {
        return;
    }
    // Version string.
    let mut buf = [0 as std::ffi::c_char; 64];
    ok!(rocfft_get_version_string(buf.as_mut_ptr(), buf.len()));
    assert_eq!(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap(), "1.0.36.dabb6df2b9");
    assert_eq!(unsafe { rocfft_get_version_string(buf.as_mut_ptr(), 4) }, rocfft_status_invalid_arg_value);
    assert_eq!(unsafe { rocfft_get_version_string(null_mut(), 64) }, rocfft_status_failure);
    // Bad plans.
    let mut p = null_mut();
    let zero = [0usize];
    let s = unsafe {
        rocfft_plan_create(Some(&mut p), 0, rocfft_transform_type_complex_forward, 0, 1, zero.as_ptr(), 1, null_mut())
    };
    assert_eq!(s, rocfft_status_invalid_dimensions);
    let four = [2usize; 4];
    let s = unsafe { rocfft_plan_create(Some(&mut p), 0, 0, 0, 4, four.as_ptr(), 1, null_mut()) };
    assert_eq!(s, rocfft_status_invalid_dimensions);
    // A complex in-place plan with different array types.
    let layout = Layout {
        in_array: rocfft_array_type_complex_interleaved,
        out_array: rocfft_array_type_complex_planar,
        in_offsets: [0; 2],
        out_offsets: [0; 2],
        in_strides: vec![],
        out_strides: vec![],
        in_dist: 0,
        out_dist: 0,
        scale: 1.0,
    };
    let d = description(&layout);
    let n = [8usize];
    let s = unsafe { rocfft_plan_create(Some(&mut p), rocfft_placement_inplace, 0, 0, 1, n.as_ptr(), 1, d) };
    assert_eq!(s, rocfft_status_invalid_array_type);
    assert_eq!(unsafe { rocfft_plan_description_set_scale_factor(d, f64::NAN) }, rocfft_status_invalid_arg_value);
    // Communicators: none only.
    ok!(rocfft_plan_description_set_comm(d, rocfft_comm_none, null_mut()));
    assert_eq!(
        unsafe { rocfft_plan_description_set_comm(d, rocfft_comm_mpi, null_mut()) },
        rocfft_status_invalid_arg_value
    );
    let mut fake = 0u64;
    assert_eq!(
        unsafe { rocfft_plan_description_set_comm(d, rocfft_comm_mpi, (&raw mut fake).cast()) },
        rocfft_status_failure
    );
    ok!(rocfft_plan_description_destroy(d));
    // Execution infos: work buffers and callbacks.
    let len = [1000usize]; // 1000 = 2^3 5^3: cuFFT asks a work area.
    let mut p = plan(rocfft_placement_notinplace, 0, rocfft_precision_single, &len, 1, null_mut());
    let mut info = null_mut();
    ok!(rocfft_execution_info_create(Some(&mut info)));
    assert_eq!(
        unsafe { rocfft_execution_info_set_work_buffer(info, null_mut(), 8) },
        rocfft_status_invalid_work_buffer
    );
    let mut bytes = 0;
    ok!(rocfft_plan_get_work_buffer_size(p, Some(&mut bytes)));
    let x = complex(1000, 2);
    let (i, o) = (upload(&interleave::<f32>(&x)), upload(&vec![0f32; 2000]));
    let (mut ip, mut op) = ([i], [o]);
    if bytes > 1 {
        let small = upload(&[0u8; 1]);
        ok!(rocfft_execution_info_set_work_buffer(info, small as *mut c_void, 1));
        let s = unsafe { rocfft_execute(p, ip.as_mut_ptr().cast(), op.as_mut_ptr().cast(), info) };
        assert_eq!(s, rocfft_status_invalid_work_buffer);
        free(small);
    }
    // No work buffer set: the execution allocates one.
    let mut fresh = null_mut();
    ok!(rocfft_execution_info_create(Some(&mut fresh)));
    ok!(rocfft_execute(p, ip.as_mut_ptr().cast(), op.as_mut_ptr().cast(), fresh));
    let got = deinterleave(&download::<f32>(o, 2000));
    assert!(error(&got, &dft(&x, &[1000], 1, -1.0)) < 1e-4);
    let o = upload(&vec![0f32; 2000]);
    op[0] = o;
    // Shared memory for callbacks is refused; an address where no loaded program has a function (here no HIP
    // runtime is even linked) fails the execution. fft_callbacks.rs runs real ones.
    let mut cb = [0x1000usize as *mut c_void];
    assert_eq!(
        unsafe { rocfft_execution_info_set_load_callback(fresh, cb.as_mut_ptr(), null_mut(), 16) },
        rocfft_status_invalid_arg_value
    );
    ok!(rocfft_execution_info_set_load_callback(fresh, cb.as_mut_ptr(), null_mut(), 0));
    assert_eq!(
        unsafe { rocfft_execute(p, ip.as_mut_ptr().cast(), op.as_mut_ptr().cast(), fresh) },
        rocfft_status_failure
    );
    ok!(rocfft_execution_info_set_load_callback(fresh, null_mut(), null_mut(), 0));
    ok!(rocfft_execution_info_set_store_callback(fresh, cb.as_mut_ptr(), null_mut(), 0));
    assert_eq!(
        unsafe { rocfft_execute(p, ip.as_mut_ptr().cast(), op.as_mut_ptr().cast(), fresh) },
        rocfft_status_failure
    );
    assert_eq!(
        unsafe { rocfft_execution_info_set_store_callback(fresh, cb.as_mut_ptr(), null_mut(), 4) },
        rocfft_status_invalid_arg_value
    );
    ok!(rocfft_execution_info_destroy(fresh));
    ok!(rocfft_execution_info_destroy(info));
    ok!(rocfft_plan_destroy(p));
    free(i);
    free(o);
    // The kernel cache: an empty buffer, accepted back.
    let (mut cache, mut cache_len) = (null_mut(), 99usize);
    ok!(rocfft_cache_serialize(Some(&mut cache), Some(&mut cache_len)));
    assert_eq!(cache_len, 0);
    ok!(rocfft_cache_deserialize(cache, cache_len));
    ok!(rocfft_cache_buffer_free(cache));
    // A field whose bricks do not cover it.
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    let mut field = null_mut();
    ok!(rocfft_field_create(Some(&mut field)));
    let mut brick = null_mut();
    let (lo, hi, st) = ([0usize, 0], [4usize, 1], [1usize, 4]);
    ok!(rocfft_brick_create(Some(&mut brick), lo.as_ptr(), hi.as_ptr(), st.as_ptr(), 2, 0));
    ok!(rocfft_field_add_brick(field, brick));
    ok!(rocfft_plan_description_add_infield(desc, field));
    let n = [8usize];
    let s = unsafe { rocfft_plan_create(Some(&mut p), rocfft_placement_notinplace, 0, 0, 1, n.as_ptr(), 1, desc) };
    assert_eq!(s, rocfft_status_failure);
    ok!(rocfft_brick_destroy(brick));
    ok!(rocfft_field_destroy(field));
    ok!(rocfft_plan_description_destroy(desc));
}
