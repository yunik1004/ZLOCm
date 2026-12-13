//! zlocm's rocFFT on this machine's cuFFT, against a CPU DFT: every function of librocfft. Each test fails when there is no CUDA device or no cuFFT.

#[path = "common/require.rs"]
mod require;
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
#[path = "common/rocm.rs"]
mod rocm;

use cuda::*;
use dft::*;

macro_rules! ok {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        let status = unsafe { $e };
        assert_eq!(status, rocfft_status_success, "{}", stringify!($e))
    }};
}

/// Tests that call `rocfft_cleanup` run alone: rocFFT's cleanup frees what the library's other calls use (ROCm's
/// own library's too), so a program calls it when no other thread is in rocFFT.
static CLEANUP: std::sync::RwLock<()> = std::sync::RwLock::new(());

enum Held {
    Shared(#[allow(dead_code)] std::sync::RwLockReadGuard<'static, ()>),
    Alone(#[allow(dead_code)] std::sync::RwLockWriteGuard<'static, ()>),
}

thread_local! {
    /// The test thread's hold on `CLEANUP`, until it ends.
    static HELD: std::cell::RefCell<Option<Held>> = const { std::cell::RefCell::new(None) };
}

/// The rest of the test runs with no other test in rocFFT (before `setup`).
fn alone() {
    HELD.with(|h| {
        h.borrow_mut().take();
        *h.borrow_mut() = Some(Held::Alone(CLEANUP.write().unwrap_or_else(|e| e.into_inner())));
    });
}

/// The device's primary context current and rocFFT set up, or false without a device or cuFFT.
fn setup() -> bool {
    HELD.with(|h| {
        if h.borrow().is_none() {
            *h.borrow_mut() = Some(Held::Shared(CLEANUP.read().unwrap_or_else(|e| e.into_inner())));
        }
    });
    rocm::rocfft();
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
        require::missing(&format!("cuFFT (status {s})"), require::TOOLKIT);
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
    alone();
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
    // An odd 2D 7 x 5 (fastest 7) transform, batch 3: input transposed with gaps, output planar with offsets (one per
    // buffer), which zlocm applies (ROCm 7.2.4's rocFFT keeps them only to print and for rocfft-bench).
    let (n0, n1, batch) = (7usize, 5usize, 3usize);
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
    const KEEP: f64 = -47.25;
    let (re, im) = (upload(&vec![KEEP; ototal]), upload(&vec![KEEP; ototal]));
    execute(p, &mut [i], &mut [re, im]);
    let (re, im) = (download::<f64>(re, ototal), download::<f64>(im, ototal));
    let want = dft(&x, &[n1, n0], batch, -1.0);
    let mut positions = [vec![false; ototal], vec![false; ototal]];
    let got: Vec<C> = (0..batch * n0 * n1)
        .map(|k| {
            let (b, j, i) = (k / (n0 * n1), k / n0 % n1, k % n0);
            let at = b * odist + i * os[0] + j * os[1];
            for (written, offset) in positions.iter_mut().zip(ooff) {
                written[offset + at] = true;
            }
            [re[ooff[0] + at] * 2.0, im[ooff[1] + at] * 2.0]
        })
        .collect();
    for (plane, written) in [&re, &im].into_iter().zip(positions) {
        assert!(plane.iter().zip(written).all(|(&v, written)| written || v == KEEP));
    }
    assert!(error(&got, &want) < 1e-12, "{}", error(&got, &want));
    ok!(rocfft_plan_destroy(p));
    ok!(rocfft_plan_description_destroy(d));
    free(i);
}

/// Offsets on cuFFT's path (interleaved and real data packed), out of place and in place: the data starts at each
/// buffer's offset, in elements of the side's array type.
#[test]
fn offsets_apply_on_every_path() {
    if !setup() {
        return;
    }
    let (n, batch, ioff, ooff) = (64usize, 2usize, 3usize, 5usize);
    let x = complex(n * batch, 13);
    let want = dft(&x, &[n], batch, -1.0);
    let layout = |array_in, array_out, ooff| Layout {
        in_array: array_in,
        out_array: array_out,
        in_offsets: [ioff, 0],
        out_offsets: [ooff, 0],
        in_strides: vec![],
        out_strides: vec![],
        in_dist: 0,
        out_dist: 0,
        scale: 1.0,
    };
    let ci = rocfft_array_type_complex_interleaved;
    // Complex out of place.
    let d = description(&layout(ci, ci, ooff));
    let p = plan(rocfft_placement_notinplace, 0, rocfft_precision_double, &[n], batch, d);
    let mut padded = vec![[9.0, 9.0]; ioff];
    padded.extend_from_slice(&x);
    let i = upload(&interleave::<f64>(&padded));
    let o = upload(&vec![0f64; 2 * (ooff + n * batch)]);
    execute(p, &mut [i], &mut [o]);
    let out = deinterleave(&download::<f64>(o, 2 * (ooff + n * batch)));
    assert!(out[..ooff].iter().all(|v| *v == [0.0, 0.0]));
    assert!(error(&out[ooff..], &want) < 1e-12, "offsets out of place: {}", error(&out[ooff..], &want));
    ok!(rocfft_plan_destroy(p));
    ok!(rocfft_plan_description_destroy(d));
    free(i);
    // Complex in place: read from the input offset, written from the output offset of the same buffer.
    let d = description(&layout(ci, ci, ioff));
    let p = plan(rocfft_placement_inplace, 0, rocfft_precision_double, &[n], batch, d);
    let b = upload(&interleave::<f64>(&padded));
    execute(p, &mut [b], &mut []);
    let out = deinterleave(&download::<f64>(b, 2 * (ioff + n * batch)));
    assert!(out[..ioff].iter().all(|v| *v == [9.0, 9.0]));
    assert!(error(&out[ioff..], &want) < 1e-12, "offsets in place: {}", error(&out[ioff..], &want));
    ok!(rocfft_plan_destroy(p));
    ok!(rocfft_plan_description_destroy(d));
    // Real forward: the offsets count reals on the input side and complex values on the output side.
    let r = values(n * batch, 14);
    let spectrum = r2c(&r, &[n], batch);
    let half = (n / 2 + 1) * batch;
    let d = description(&layout(rocfft_array_type_real, rocfft_array_type_hermitian_interleaved, ooff));
    let p =
        plan(rocfft_placement_notinplace, rocfft_transform_type_real_forward, rocfft_precision_double, &[n], batch, d);
    let mut rp = vec![7.0; ioff];
    rp.extend_from_slice(&r);
    let (i, o) = (upload(&rp), upload(&vec![0f64; 2 * (ooff + half)]));
    execute(p, &mut [i], &mut [o]);
    let out = deinterleave(&download::<f64>(o, 2 * (ooff + half)));
    assert!(error(&out[ooff..], &spectrum) < 1e-12, "real offsets: {}", error(&out[ooff..], &spectrum));
    ok!(rocfft_plan_destroy(p));
    ok!(rocfft_plan_description_destroy(d));
    free(i);
}

/// A length of 0, or no dimensions, is no plan: rocFFT's status for bad dimensions, at once (ROCm 7.2.4's rocFFT
/// checks neither, and does not return from a plan of a length 0, nor reads its lengths right without dimensions).
/// A batch of 0 is ROCm's to answer.
#[test]
fn empty_dimensions_are_refused() {
    if !setup() {
        return;
    }
    let mut p = null_mut();
    for (lengths, batch) in [(&[0usize][..], 1usize), (&[8, 0], 1), (&[4, 4, 0], 2), (&[0], 0), (&[], 1)] {
        for kind in [rocfft_transform_type_complex_forward, rocfft_transform_type_real_inverse] {
            let s = unsafe {
                rocfft_plan_create(
                    Some(&mut p),
                    rocfft_placement_notinplace,
                    kind,
                    rocfft_precision_single,
                    lengths.len(),
                    lengths.as_ptr(),
                    batch,
                    null_mut(),
                )
            };
            assert_eq!(s, rocfft_status_invalid_dimensions, "{lengths:?} batch {batch}");
        }
    }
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
    // Bad plans: more than three dimensions (ROCm's rocFFT checks no length of 0, which it does not return from).
    let mut p = null_mut();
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
    // The refused type stays in the description, as rocFFT's: a plan without fields on both sides then fails.
    let mut d = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut d)));
    assert_eq!(
        unsafe { rocfft_plan_description_set_comm(d, rocfft_comm_mpi, (&raw mut fake).cast()) },
        rocfft_status_failure
    );
    let s = unsafe { rocfft_plan_create(Some(&mut p), rocfft_placement_notinplace, 0, 0, 1, n.as_ptr(), 1, d) };
    assert_eq!(s, rocfft_status_failure);
    ok!(rocfft_plan_description_set_comm(d, rocfft_comm_none, null_mut()));
    ok!(rocfft_plan_create(Some(&mut p), rocfft_placement_notinplace, 0, 0, 1, n.as_ptr(), 1, d));
    ok!(rocfft_plan_destroy(p));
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
    if bytes != 0 {
        let o = upload(&vec![0f32; 2000]);
        op[0] = o;
        let guard = [0xacu8; 256];
        let mut storage = vec![0; bytes];
        storage.extend_from_slice(&guard);
        let workspace = upload(&storage);
        ok!(rocfft_execution_info_set_work_buffer(info, workspace as *mut c_void, bytes));
        ok!(rocfft_execute(p, ip.as_mut_ptr().cast(), op.as_mut_ptr().cast(), info));
        let with_workspace = deinterleave(&download::<f32>(o, 2000));
        assert!(error(&with_workspace, &got) < 1e-7);
        assert_eq!(&download::<u8>(workspace, storage.len())[bytes..], &guard);
    }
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

/// A field of bricks, each `(lower, upper, stride)` on device 0, added to `desc` as input (`input`) or output.
fn add_field(desc: rocfft_plan_description, bricks: &[([usize; 2], [usize; 2], [usize; 2])], input: bool) {
    let mut field = null_mut();
    ok!(rocfft_field_create(Some(&mut field)));
    for (lower, upper, stride) in bricks {
        let mut brick = null_mut();
        ok!(rocfft_brick_create(Some(&mut brick), lower.as_ptr(), upper.as_ptr(), stride.as_ptr(), 2, 0));
        ok!(rocfft_field_add_brick(field, brick));
        ok!(rocfft_brick_destroy(brick));
    }
    if input {
        ok!(rocfft_plan_description_add_infield(desc, field));
    } else {
        ok!(rocfft_plan_description_add_outfield(desc, field));
    }
    ok!(rocfft_field_destroy(field));
}

/// A field whose first brick list does not cover the transform, a brick outside it, and planar data with fields fail
/// as in rocFFT.
#[test]
fn bad_fields_and_planar_data_with_fields_answer_as_rocm_does() {
    if !setup() {
        return;
    }
    let (n, batch) = (16usize, 4usize);
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    add_field(desc, &[([0, 0], [n, 2], [1, n]), ([0, 2], [n, 4], [1, n])], true);
    add_field(desc, &[([0, 0], [n, batch], [1, n])], false);
    let mut q = null_mut();
    let len = [n];
    ok!(rocfft_plan_create(Some(&mut q), rocfft_placement_notinplace, 0, 1, 1, len.as_ptr(), batch, desc));
    ok!(rocfft_plan_destroy(q));
    ok!(rocfft_plan_description_destroy(desc));
    // A field with a brick outside the transform fails, as does planar data with fields.
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    add_field(desc, &[([0, 0], [n + 1, 1], [1, n])], true);
    let mut q = null_mut();
    let len = [n];
    let s =
        unsafe { rocfft_plan_create(Some(&mut q), rocfft_placement_notinplace, 0, 1, 1, len.as_ptr(), batch, desc) };
    assert_eq!(s, rocfft_status_failure);
    ok!(rocfft_plan_description_destroy(desc));
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    let zero = [0usize; 2];
    let none: *const usize = std::ptr::null();
    ok!(rocfft_plan_description_set_data_layout(
        desc,
        rocfft_array_type_complex_planar,
        rocfft_array_type_complex_interleaved,
        zero.as_ptr(),
        zero.as_ptr(),
        0,
        none,
        0,
        0,
        none,
        0
    ));
    add_field(desc, &[([0, 0], [n, batch], [1, n])], true);
    let s =
        unsafe { rocfft_plan_create(Some(&mut q), rocfft_placement_notinplace, 0, 1, 1, len.as_ptr(), batch, desc) };
    assert_eq!(s, rocfft_status_failure);
    ok!(rocfft_plan_description_destroy(desc));
}

/// Fields that rocFFT gathers onto one device and scatters back: an input field split by batch with a strided
/// brick, a second input field whose brick replaces part of the first's data, and two output fields (bricks by halves
/// of the transform, and one strided brick of all of it), each receiving the result; complex and real-forward,
/// out of place and in place. The pointers are numbered across the fields in order. (ROCm 7.2.4's plans of these
/// read memory they never wrote, corrupt the heap or crash.)
#[test]
fn split_strided_and_several_fields_match_the_cpu() {
    if !setup() {
        return;
    }
    let (n, batch) = (16usize, 4usize);
    let pad = n + 3;
    // Input: the first field two bricks by batch, the second strided by `pad`; the second field batch 1 alone.
    let x = complex(n * batch, 31);
    let want = dft(&x, &[n], batch, -1.0);
    let junk = complex(n * batch, 32);
    let mut b0 = x[..2 * n].to_vec();
    b0[n..2 * n].copy_from_slice(&junk[..n]);
    let mut b1 = vec![[0.0, 0.0]; pad * 2];
    for b in 0..2 {
        b1[b * pad..b * pad + n].copy_from_slice(&x[(2 + b) * n..(3 + b) * n]);
    }
    let c = x[n..2 * n].to_vec();
    for in_place in [false, true] {
        let mut desc = null_mut();
        ok!(rocfft_plan_description_create(Some(&mut desc)));
        add_field(desc, &[([0, 0], [n, 2], [1, n]), ([0, 2], [n, batch], [1, pad])], true);
        add_field(desc, &[([0, 1], [n, 2], [1, n])], true);
        if in_place {
            // In place the output bricks are the input's: one field of the same bricks.
            add_field(desc, &[([0, 0], [n, 2], [1, n]), ([0, 2], [n, batch], [1, pad])], false);
        } else {
            add_field(desc, &[([0, 0], [n / 2, batch], [1, n / 2]), ([n / 2, 0], [n, batch], [1, n / 2])], false);
            add_field(desc, &[([0, 0], [n, batch], [2, 2 * n])], false);
        }
        let placement = if in_place { rocfft_placement_inplace } else { rocfft_placement_notinplace };
        let p = plan(placement, 0, rocfft_precision_double, &[n], batch, desc);
        ok!(rocfft_plan_description_destroy(desc));
        let mut ins = vec![upload(&interleave::<f64>(&b0)), upload(&interleave::<f64>(&b1))];
        ins.push(upload(&interleave::<f64>(&c)));
        if in_place {
            execute(p, &mut ins, &mut []);
            let o0 = deinterleave(&download::<f64>(ins[0], 4 * n));
            let o1 = deinterleave(&download::<f64>(ins[1], 4 * pad));
            let got: Vec<C> = (0..batch)
                .flat_map(|b| if b < 2 { o0[b * n..(b + 1) * n].to_vec() } else { o1[(b - 2) * pad..][..n].to_vec() })
                .collect();
            assert!(error(&got, &want) < 1e-12, "fields in place: {}", error(&got, &want));
            free(ins[2]);
        } else {
            let mut outs: Vec<u64> = (0..2).map(|_| upload(&vec![0f64; n * batch])).collect();
            outs.push(upload(&vec![0f64; 4 * n * batch]));
            execute(p, &mut ins, &mut outs);
            let halves: Vec<Vec<C>> = outs[..2].iter().map(|&o| deinterleave(&download::<f64>(o, n * batch))).collect();
            let got: Vec<C> =
                (0..n * batch).map(|k| halves[(k % n) / (n / 2)][k / n * (n / 2) + k % (n / 2)]).collect();
            assert!(error(&got, &want) < 1e-12, "first output field: {}", error(&got, &want));
            let all = deinterleave(&download::<f64>(outs[2], 4 * n * batch));
            let got: Vec<C> = (0..n * batch).map(|k| all[(k / n) * 2 * n + (k % n) * 2]).collect();
            assert!(error(&got, &want) < 1e-12, "second output field: {}", error(&got, &want));
            ins.into_iter().for_each(free);
        }
        ok!(rocfft_plan_destroy(p));
    }
    // Real forward: real input bricks by batch (the second strided), the Hermitian output one strided brick.
    let r = values(n * batch, 33);
    let spectrum = r2c(&r, &[n], batch);
    let h = n / 2 + 1;
    let mut rb1 = vec![0.0; pad * 2];
    for b in 0..2 {
        rb1[b * pad..b * pad + n].copy_from_slice(&r[(2 + b) * n..(3 + b) * n]);
    }
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    add_field(desc, &[([0, 0], [n, 2], [1, n]), ([0, 2], [n, batch], [1, pad])], true);
    add_field(desc, &[([0, 0], [h, batch], [1, h + 1])], false);
    let p = plan(
        rocfft_placement_notinplace,
        rocfft_transform_type_real_forward,
        rocfft_precision_double,
        &[n],
        batch,
        desc,
    );
    ok!(rocfft_plan_description_destroy(desc));
    let mut ins = vec![upload(&r[..2 * n]), upload(&rb1)];
    let mut outs = vec![upload(&vec![0f64; 2 * (h + 1) * batch])];
    execute(p, &mut ins, &mut outs);
    let o = deinterleave(&download::<f64>(outs[0], 2 * (h + 1) * batch));
    let got: Vec<C> = (0..batch).flat_map(|b| o[b * (h + 1)..b * (h + 1) + h].to_vec()).collect();
    assert!(error(&got, &spectrum) < 1e-12, "real fields: {}", error(&got, &spectrum));
    ins.into_iter().for_each(free);
    ok!(rocfft_plan_destroy(p));
}

#[test]
fn the_kernel_cache_keeps_and_serializes_the_plans_of_its_shapes() {
    alone();
    if !setup() {
        return;
    }
    // A plan of a shape no other test makes: its cuFFT plan is in the cache.
    let p = plan(
        rocfft_placement_notinplace,
        rocfft_transform_type_complex_forward,
        rocfft_precision_double,
        &[42],
        3,
        null_mut(),
    );
    ok!(rocfft_plan_destroy(p));
    let (mut buf, mut len) = (null_mut(), 0usize);
    ok!(rocfft_cache_serialize(Some(&mut buf), Some(&mut len)));
    let first = unsafe { std::slice::from_raw_parts(buf.cast::<u8>(), len) }.to_vec();
    assert_eq!(&first[..8], b"ZLOCMFFT");
    // The shape's lengths word (42) is in it.
    assert!(first[8..].chunks(8).any(|w| w == 42u64.to_le_bytes()));
    ok!(rocfft_cache_buffer_free(buf));
    assert_eq!(rocfft_cache_serialize(None, Some(&mut len)), rocfft_status_invalid_arg_value);
    assert_eq!(unsafe { rocfft_cache_deserialize(std::ptr::null(), 4) }, rocfft_status_invalid_arg_value);
    assert_eq!(unsafe { rocfft_cache_deserialize(first.as_ptr().cast(), 0) }, rocfft_status_invalid_arg_value);
    let junk = [7u8; 24];
    assert_eq!(unsafe { rocfft_cache_deserialize(junk.as_ptr().cast(), junk.len()) }, rocfft_status_failure);
    assert_eq!(unsafe { rocfft_cache_deserialize(first.as_ptr().cast(), first.len() - 3) }, rocfft_status_failure);
    // A real rocFFT's cache (an SQLite database) is accepted, with nothing in it for zlocm.
    let sqlite = *b"SQLite format 3\0rest";
    ok!(rocfft_cache_deserialize(sqlite.as_ptr().cast(), sqlite.len()));
    // Closed, the cache answers rocFFT's failure; reopened, it takes the serialized shapes back.
    ok!(rocfft_cleanup());
    assert_eq!(rocfft_cache_serialize(Some(&mut buf), Some(&mut len)), rocfft_status_failure);
    assert_eq!(unsafe { rocfft_cache_buffer_free(null_mut()) }, rocfft_status_failure);
    assert_eq!(unsafe { rocfft_cache_deserialize(first.as_ptr().cast(), first.len()) }, rocfft_status_failure);
    ok!(rocfft_setup());
    ok!(rocfft_cache_deserialize(first.as_ptr().cast(), first.len()));
    ok!(rocfft_cache_serialize(Some(&mut buf), Some(&mut len)));
    let second = unsafe { std::slice::from_raw_parts(buf.cast::<u8>(), len) }.to_vec();
    assert!(second[8..].chunks(8).any(|w| w == 42u64.to_le_bytes()));
    ok!(rocfft_cache_buffer_free(buf));
    // A plan of the shape still transforms right.
    let x = complex(42 * 3, 4);
    let p = plan(
        rocfft_placement_notinplace,
        rocfft_transform_type_complex_forward,
        rocfft_precision_double,
        &[42],
        3,
        null_mut(),
    );
    let (i, o) = (upload(&interleave::<f64>(&x)), upload(&vec![0f64; 2 * 42 * 3]));
    execute(p, &mut [i], &mut [o]);
    let got = deinterleave(&download::<f64>(o, 2 * 42 * 3));
    assert!(error(&got, &dft(&x, &[42], 3, -1.0)) < 1e-12);
    ok!(rocfft_plan_destroy(p));
    free(i);
}

/// Bricks splitting a field of `full` (fastest first, the batch last) `grid[d]` ways along each dimension, each
/// packed in its own memory on device 0: `(lower, upper, stride)`.
fn grid_bricks(full: &[usize], grid: &[usize]) -> Vec<(Vec<usize>, Vec<usize>, Vec<usize>)> {
    let mut bricks = vec![(vec![], vec![])];
    for (d, (&l, &g)) in full.iter().zip(grid).enumerate() {
        let _ = d;
        bricks = bricks
            .into_iter()
            .flat_map(|(lo, hi): (Vec<usize>, Vec<usize>)| {
                (0..g).map(move |k| {
                    let (mut lo, mut hi) = (lo.clone(), hi.clone());
                    lo.push(l / g * k);
                    hi.push(if k == g - 1 { l } else { l / g * (k + 1) });
                    (lo, hi)
                })
            })
            .collect();
    }
    bricks
        .into_iter()
        .map(|(lo, hi)| {
            let mut stride = Vec::new();
            let mut d = 1;
            for (l, h) in lo.iter().zip(&hi) {
                stride.push(d);
                d *= h - l;
            }
            (lo, hi, stride)
        })
        .collect()
}

/// The elements of `x` (a field of `full`, packed) inside a brick, in the brick's packed order.
fn brick_elements(x: &[C], full: &[usize], lo: &[usize], hi: &[usize]) -> Vec<usize> {
    let mut idx = vec![0usize];
    let mut d = 1;
    let mut strides = Vec::new();
    for &l in full {
        strides.push(d);
        d *= l;
    }
    for k in 0..full.len() {
        let s = strides[k];
        idx = (lo[k]..hi[k]).flat_map(|i| idx.iter().map(move |&o| o + i * s)).collect();
    }
    let _ = x;
    idx
}

/// A complex transform of `lengths` and `batch` from bricks split by `in_grid` to bricks split by `out_grid`
/// (rocFFT's multi-device plan, every brick on device 0), against the CPU.
fn bricks_to_bricks(lengths: &[usize], batch: usize, in_grid: &[usize], out_grid: &[usize], kind: u32, scale: f64) {
    let full: Vec<usize> = lengths.iter().copied().chain([batch]).collect();
    let total: usize = full.iter().product();
    let x = complex(total, 11);
    let slow: Vec<usize> = lengths.iter().rev().copied().collect();
    let sign = if kind == rocfft_transform_type_complex_forward { -1.0 } else { 1.0 };
    let want: Vec<C> = dft(&x, &slow, batch, sign).into_iter().map(|c| [c[0] * scale, c[1] * scale]).collect();
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    ok!(rocfft_plan_description_set_scale_factor(desc, scale));
    let (inb, outb) = (grid_bricks(&full, in_grid), grid_bricks(&full, out_grid));
    for (bricks, input) in [(&inb, true), (&outb, false)] {
        let mut field = null_mut();
        ok!(rocfft_field_create(Some(&mut field)));
        for (lo, hi, st) in bricks {
            let mut brick = null_mut();
            ok!(rocfft_brick_create(Some(&mut brick), lo.as_ptr(), hi.as_ptr(), st.as_ptr(), full.len(), 0));
            ok!(rocfft_field_add_brick(field, brick));
            ok!(rocfft_brick_destroy(brick));
        }
        if input {
            ok!(rocfft_plan_description_add_infield(desc, field));
        } else {
            ok!(rocfft_plan_description_add_outfield(desc, field));
        }
        ok!(rocfft_field_destroy(field));
    }
    let p = plan(rocfft_placement_notinplace, kind, rocfft_precision_double, lengths, batch, desc);
    let mut bytes = 1;
    ok!(rocfft_plan_get_work_buffer_size(p, Some(&mut bytes)));
    assert_eq!(bytes, 0, "the multi-device plan keeps its own buffers");
    let mut ins: Vec<u64> = inb
        .iter()
        .map(|(lo, hi, _)| {
            let part: Vec<C> = brick_elements(&x, &full, lo, hi).into_iter().map(|i| x[i]).collect();
            upload(&interleave::<f64>(&part))
        })
        .collect();
    let mut outs: Vec<u64> = outb
        .iter()
        .map(|(lo, hi, _)| upload(&vec![0f64; 2 * lo.iter().zip(hi).map(|(l, h)| h - l).product::<usize>()]))
        .collect();
    execute(p, &mut ins, &mut outs);
    let mut got: Vec<C> = vec![[0.0, 0.0]; total];
    for ((lo, hi, _), &o) in outb.iter().zip(&outs) {
        let idx = brick_elements(&x, &full, lo, hi);
        let part = deinterleave(&download::<f64>(o, 2 * idx.len()));
        for (i, v) in idx.into_iter().zip(part) {
            got[i] = v;
        }
    }
    let e = error(&got, &want);
    assert!(e < 1e-12, "{lengths:?} x{batch} {in_grid:?} -> {out_grid:?}: {e}");
    ins.into_iter().for_each(free);
    ok!(rocfft_plan_destroy(p));
    ok!(rocfft_plan_description_destroy(desc));
}

#[test]
fn multi_device_plans_transform_each_brick_where_it_lies() {
    if !setup() {
        return;
    }
    // Rows split on input, columns on output: each brick's whole dimension, one transpose, the other dimension.
    bricks_to_bricks(&[8, 6], 2, &[1, 2, 1], &[2, 1, 1], rocfft_transform_type_complex_forward, 1.0);
    bricks_to_bricks(&[8, 6], 2, &[1, 3, 2], &[4, 1, 1], rocfft_transform_type_complex_inverse, 0.25);
    // A dimension split on both sides (the last): transposed whole, transformed, then transposed to the output.
    bricks_to_bricks(&[4, 6, 8], 1, &[1, 2, 2, 1], &[2, 1, 2, 1], rocfft_transform_type_complex_forward, 1.0);
    bricks_to_bricks(&[5, 6, 7], 2, &[1, 3, 1, 2], &[1, 1, 2, 1], rocfft_transform_type_complex_forward, 2.0);
}

#[test]
fn the_scale_multiplies_in_the_transform_precision() {
    if !setup() {
        return;
    }
    // rocFFT's StoreOps multiply each result by the scale in the transform's real type: in single precision,
    // `float(scale) * float(result)`, rounded once.
    let (n, batch) = (12usize, 3usize);
    let x = complex(n * batch, 3);
    let run = |scale: f64| {
        let desc = description(&Layout {
            in_array: rocfft_array_type_complex_interleaved,
            out_array: rocfft_array_type_complex_interleaved,
            in_offsets: [0; 2],
            out_offsets: [0; 2],
            in_strides: vec![1],
            out_strides: vec![1],
            in_dist: n,
            out_dist: n,
            scale,
        });
        let p = plan(
            rocfft_placement_notinplace,
            rocfft_transform_type_complex_forward,
            rocfft_precision_single,
            &[n],
            batch,
            desc,
        );
        let (i, o) = (upload(&interleave::<f32>(&x)), upload(&vec![0f32; 2 * n * batch]));
        execute(p, &mut [i], &mut [o]);
        ok!(rocfft_plan_destroy(p));
        ok!(rocfft_plan_description_destroy(desc));
        free(i);
        download::<f32>(o, 2 * n * batch)
    };
    let (plain, scaled) = (run(1.0), run(1.0 / 3.0));
    let want: Vec<f32> = plain.iter().map(|v| v * (1.0f64 / 3.0) as f32).collect();
    assert_eq!(scaled, want);
}

/// rocFFT's logging layers: with `ROCFFT_LAYER=3` and both paths set, the trace file holds a line per call and the
/// bench file the plan's `rocfft-bench` command, as rocFFT writes them (run in a child, which sets the variables).
#[test]
fn the_trace_and_bench_layers_log_as_rocfft_does() {
    if std::env::var("ZLOCM_TEST_LOG_CHILD").is_ok() || !context() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("zlocm-fft-log-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (trace, bench) = (dir.join("trace"), dir.join("bench"));
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "logging_child", "--nocapture"])
        .env("ZLOCM_TEST_LOG_CHILD", "1")
        .env("ROCFFT_LAYER", "0x3")
        .env("ROCFFT_LOG_TRACE_PATH", &trace)
        .env("ROCFFT_LOG_BENCH_PATH", &bench)
        .status()
        .unwrap();
    assert!(status.success());
    let (trace, bench) = (std::fs::read_to_string(&trace).unwrap(), std::fs::read_to_string(&bench).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
    let lines: Vec<&str> = trace.lines().collect();
    assert_eq!(lines[0], "rocfft_setup");
    assert!(lines[1].starts_with("rocfft_plan_description_create,description,0x"), "{}", lines[1]);
    assert!(lines[2].ends_with(",scale,0.3333"), "{}", lines[2]);
    assert!(
        lines[3].starts_with("rocfft_plan_create,plan,")
            && lines[3].contains(",placement,notinplace,transform_type,complex_forward,precision,single,dimensions,2,")
            && lines[3].contains(",lengths,[8,4],number_of_transforms,3,description,0x"),
        "{}",
        lines[3]
    );
    assert!(lines[4].starts_with("rocfft_plan_get_work_buffer_size,plan,0x") && lines[4].contains(",val,"));
    assert!(lines[5].starts_with("rocfft_plan_destroy,plan,0x"), "{}", lines[5]);
    assert_eq!(
        bench,
        "rocfft-bench --token complex_forward_len_4_8_single_op_batch_3_istride_8_1_CI_ostride_8_1_CI_idist_32_odist_32\
         _ioffset_0_0_ooffset_0_0_scale\n"
    );
}

#[test]
fn logging_child() {
    if std::env::var("ZLOCM_TEST_LOG_CHILD").is_err() || !setup() {
        return;
    }
    // `setup` made and destroyed a plan before: start the logs over.
    ok!(rocfft_cleanup());
    ok!(rocfft_setup());
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    ok!(rocfft_plan_description_set_scale_factor(desc, 1.0 / 3.0));
    let p = plan(
        rocfft_placement_notinplace,
        rocfft_transform_type_complex_forward,
        rocfft_precision_single,
        &[8, 4],
        3,
        desc,
    );
    let mut bytes = 0;
    ok!(rocfft_plan_get_work_buffer_size(p, Some(&mut bytes)));
    ok!(rocfft_plan_destroy(p));
    ok!(rocfft_cleanup());
    // Off once cleaned up.
    ok!(rocfft_plan_description_destroy(desc));
}

/// Without ROCm's librocfft (ZLOCM_ROCFFT naming no file) zlocm-fft makes no plan: `rocfft_setup` and plan creation
/// fail, and hipFFT, which ignores its setup's status, answers its plan functions as it does when no rocFFT plan was
/// made (`HIPFFT_PARSE_ERROR`, hipfft.cpp:819-820). Run in a child, whose environment names no library.
#[test]
fn without_rocms_librocfft_setup_and_plans_fail() {
    if std::env::var("ZLOCM_TEST_ABSENT_CHILD").is_ok() || !context() {
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "absent_child", "--nocapture", "--test-threads=1"])
        .env("ZLOCM_TEST_ABSENT_CHILD", "1")
        .env("ZLOCM_ROCFFT", "/nonexistent/librocfft.so.0")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.contains("ROCm 7.2.4's librocfft is missing") && stderr.contains("ZLOCM_ROCFFT"), "{stderr}");
}

#[test]
fn absent_child() {
    use zlocm_fft::hipfft::*;
    use zlocm_fft_sys::hipfftResult_t::*;
    use zlocm_fft_sys::hipfftType_t::*;
    if std::env::var("ZLOCM_TEST_ABSENT_CHILD").is_err() || !context() {
        return;
    }
    assert_eq!(rocfft_setup(), rocfft_status_failure);
    let (mut plan, n) = (null_mut(), 8usize);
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
    assert_eq!(s, rocfft_status_failure);
    let mut h = null_mut();
    assert_eq!(hipfftPlan1d(Some(&mut h), 8, HIPFFT_C2C, 1), HIPFFT_PARSE_ERROR);
    ok!(rocfft_cleanup());
}
