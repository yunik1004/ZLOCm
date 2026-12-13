//! rocFFT's and hipFFT's load and store callbacks, device functions of a HIP code object (tests/data/kernels/
//! fft_callbacks.hip) loaded through zlocm-hip, linked in: zlocm-fft runs them through its `hipGetProcAddress`.
//! Against a CPU DFT with the same callbacks applied. Each test fails when there is no CUDA
//! device or no cuFFT.

#![allow(non_upper_case_globals)]

#[path = "common/require.rs"]
mod require;
use std::ffi::{CString, c_void};
use std::ptr::null_mut;
use zlocm_fft::{hipfft::*, rocfft::*};
use zlocm_fft_sys::hipfftResult_t::*;
use zlocm_fft_sys::hipfftType_t::*;
use zlocm_fft_sys::hipfftXtCallbackType_t::*;
use zlocm_fft_sys::rocfft_array_type_e::*;
use zlocm_fft_sys::rocfft_plan;
use zlocm_fft_sys::rocfft_precision_e::*;
use zlocm_fft_sys::rocfft_result_placement_e::*;
use zlocm_fft_sys::rocfft_status_e::*;
use zlocm_fft_sys::rocfft_transform_type_e::*;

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

/// tests/data/kernels/fft_callbacks.hip for the architecture the tests run as (`ZLOCM_ARCH`, as zlocm reads it).
fn code() -> &'static [u8] {
    if std::env::var("ZLOCM_ARCH").is_ok_and(|a| a == "gfx1250") {
        include_bytes!("../data/gfx1250/fft_callbacks.co")
    } else {
        include_bytes!("../data/gfx950/fft_callbacks.co")
    }
}

/// The code object `elf` with 4 MiB more zeroed memory at the end of its last segment: its image is a large
/// allocation, which the CUDA driver places past those before it, where it puts small ones in earlier gaps.
fn large(elf: &[u8]) -> Vec<u8> {
    let mut elf = elf.to_vec();
    let word = |e: &[u8], at: usize, n: usize| e[at..at + n].iter().rev().fold(0u64, |v, &b| v << 8 | u64::from(b));
    let (phoff, size, count) = (word(&elf, 0x20, 8) as usize, word(&elf, 0x36, 2) as usize, word(&elf, 0x38, 2));
    // The PT_LOAD header with the highest address; its p_memsz at 0x28.
    let last = (0..count as usize)
        .map(|i| phoff + i * size)
        .filter(|&h| word(&elf, h, 4) == 1)
        .max_by_key(|&h| word(&elf, h + 0x10, 8))
        .unwrap();
    let memsz = word(&elf, last + 0x28, 8) + (4 << 20);
    elf[last + 0x28..last + 0x30].copy_from_slice(&memsz.to_le_bytes());
    elf
}

/// The callbacks' module, loaded once.
fn module() -> zlocm_hip_sys::hipModule_t {
    static M: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    static L: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let load = |code: &[u8]| {
        let mut m = null_mut();
        assert_eq!(unsafe { amdhip64::hipModuleLoadData(&mut m, code.as_ptr().cast()) }, 0);
        m as usize
    };
    let m = if LARGE.load(std::sync::atomic::Ordering::Relaxed) {
        *L.get_or_init(|| load(&large(code())))
    } else {
        *M.get_or_init(|| load(code()))
    };
    m as zlocm_hip_sys::hipModule_t
}

/// The callbacks come from a second module of the code made large (`large`), from now on.
static LARGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The device function the variable `d_<name>` of the module points at.
fn callback(name: &str) -> *mut c_void {
    let n = CString::new(format!("d_{name}")).unwrap();
    let (mut p, mut bytes) = (null_mut(), 0);
    assert_eq!(unsafe { amdhip64::hipModuleGetGlobal(&mut p, &mut bytes, module(), n.as_ptr()) }, 0);
    assert_eq!(bytes, 8);
    let mut f = 0u64;
    let d = zlocm_cuda::driver().unwrap();
    assert_eq!(unsafe { (d.cuMemcpy)(&raw mut f as u64, p as u64, 8) }, zlocm_cuda::CUDA_SUCCESS);
    f as *mut c_void
}

/// The device's primary context current, rocFFT set up and the callbacks' module loaded; false without a device or
/// cuFFT.
fn setup() -> bool {
    rocm::rocfft();
    if !context() {
        return false;
    }
    ok!(rocfft_setup());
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
    if s != rocfft_status_success {
        require::missing(&format!("cuFFT (status {s})"), require::TOOLKIT);
    }
    ok!(rocfft_plan_destroy(plan));
    module();
    true
}

/// One side of a transform: its lengths (fastest first, the batch's count last), strides, distance and offset. The
/// data starts at the offset, and the callbacks see the buffer from there, as rocFFT's kernels see a pointer it
/// moved by an offset (`ptr_offset`, powX.cpp). (ROCm 7.2.4's rocFFT keeps a description's offsets only to print
/// them; zlocm applies them.)
#[derive(Clone)]
struct Side {
    lengths: Vec<usize>,
    strides: Vec<usize>,
    dist: usize,
    offset: usize,
}

impl Side {
    /// The offsets of the logical elements, in the order of a packed buffer (fastest first, then the batch).
    fn offsets(&self, batch: usize) -> Vec<usize> {
        let count: usize = self.lengths.iter().product::<usize>() * batch;
        (0..count)
            .map(|mut i| {
                let mut off = 0;
                for (l, s) in self.lengths.iter().zip(&self.strides) {
                    off += (i % l) * s;
                    i /= l;
                }
                off + i * self.dist
            })
            .collect()
    }

    /// Elements the buffer holds: the data, and as many again as the offset.
    fn size(&self, batch: usize) -> usize {
        self.offset + self.offsets(batch).into_iter().max().unwrap() + 1
    }
}

/// The load callback of fft_callbacks.hip: the element times `f` plus (offset mod 3) on its real part.
fn load(v: C, off: usize, f: f64) -> C {
    [v[0] * f + (off % 3) as f64, v[1] * f]
}

/// The store callback: the element times `g` plus (offset mod 2) on its real part.
fn store(v: C, off: usize, g: f64) -> C {
    [v[0] * g + (off % 2) as f64, v[1] * g]
}

/// A transform's CPU reference: `kind` (rocFFT's) of the logical input `x` (packed, fastest first) of `lengths`.
fn reference(kind: u32, x: &[C], lengths: &[usize], batch: usize) -> Vec<C> {
    let slow: Vec<usize> = lengths.iter().rev().copied().collect();
    match kind {
        rocfft_transform_type_complex_forward => dft(x, &slow, batch, -1.0),
        rocfft_transform_type_complex_inverse => dft(x, &slow, batch, 1.0),
        rocfft_transform_type_real_forward => r2c(&x.iter().map(|c| c[0]).collect::<Vec<_>>(), &slow, batch),
        _ => {
            // The Hermitian extension of each half spectrum, inverted; the real part (a 1D transform).
            let n = lengths[0];
            let h = n / 2 + 1;
            let full: Vec<C> = x
                .chunks(h)
                .flat_map(|half| {
                    (0..n).map(|k| if k < h { half[k] } else { [half[n - k][0], -half[n - k][1]] }).collect::<Vec<_>>()
                })
                .collect();
            dft(&full, &[n], batch, 1.0).iter().map(|c| [c[0], 0.0]).collect()
        }
    }
}

/// A transform with callbacks and its CPU reference.
struct Case {
    kind: u32,
    lengths: Vec<usize>,
    batch: usize,
    input: Side,
    output: Side,
    scale: f64,
    /// The factors of the load and store callbacks (none: no callback).
    load: Option<f64>,
    store: Option<f64>,
}

impl Case {
    fn real_in(&self) -> bool {
        self.kind == rocfft_transform_type_real_forward
    }

    fn real_out(&self) -> bool {
        self.kind == rocfft_transform_type_real_inverse
    }

    /// The input buffer's elements and the output buffer the CPU computes from them.
    fn expect(&self) -> (Vec<C>, Vec<C>) {
        let mut buffer = complex(self.input.size(self.batch), 11);
        if self.real_in() {
            buffer.iter_mut().for_each(|c| c[1] = 0.0);
        }
        let x: Vec<C> = self
            .input
            .offsets(self.batch)
            .into_iter()
            .map(|off| {
                let v = buffer[self.input.offset + off];
                self.load.map_or(v, |f| load(v, off, f))
            })
            .collect();
        let x: Vec<C> = if self.real_in() { x.iter().map(|c| [c[0], 0.0]).collect() } else { x };
        let y = reference(self.kind, &x, &self.lengths, self.batch);
        let mut out = vec![[0.0, 0.0]; self.output.size(self.batch)];
        for (v, off) in y.iter().zip(self.output.offsets(self.batch)) {
            let v = [v[0] * self.scale, v[1] * self.scale];
            let v = self.store.map_or(v, |g| store(v, off, g));
            out[self.output.offset + off] = if self.real_out() { [v[0], 0.0] } else { v };
        }
        (buffer, out)
    }

    /// The rocFFT plan of the case in `precision`.
    fn plan(&self, precision: u32) -> rocfft_plan {
        let mut d = null_mut();
        ok!(rocfft_plan_description_create(Some(&mut d)));
        let real = self.real_in() || self.real_out();
        let array = |r: bool| match (r, real) {
            (true, _) => rocfft_array_type_real,
            (false, true) => rocfft_array_type_hermitian_interleaved,
            (false, false) => rocfft_array_type_complex_interleaved,
        };
        let (i, o) = (&self.input, &self.output);
        ok!(rocfft_plan_description_set_data_layout(
            d,
            array(self.real_in()),
            array(self.real_out()),
            [i.offset, 0].as_ptr(),
            [o.offset, 0].as_ptr(),
            i.strides.len(),
            i.strides.as_ptr(),
            i.dist,
            o.strides.len(),
            o.strides.as_ptr(),
            o.dist,
        ));
        ok!(rocfft_plan_description_set_scale_factor(d, self.scale));
        let mut p = null_mut();
        let placement = rocfft_placement_notinplace;
        let n = &self.lengths;
        ok!(rocfft_plan_create(Some(&mut p), placement, self.kind, precision, n.len(), n.as_ptr(), self.batch, d));
        ok!(rocfft_plan_description_destroy(d));
        p
    }

    /// The callbacks' names for elements of `bits` bits, and their factors' data on the device (f32 but for 64 bits).
    fn callbacks(&self, bits: usize) -> [Option<(*mut c_void, u64)>; 2] {
        let data = |f: f64| if bits == 64 { upload(&[f]) } else { upload(&[f as f32]) };
        let kind = |real: bool| if real { "r" } else { "c" };
        [
            self.load.map(|f| (callback(&format!("load_{}{bits}", kind(self.real_in()))), data(f))),
            self.store.map(|g| (callback(&format!("store_{}{bits}", kind(self.real_out()))), data(g))),
        ]
    }

    /// Runs the case through rocFFT in floats of `T` (of `precision`); the largest error against the CPU.
    fn rocfft<T: Real>(&self, precision: u32) -> f64 {
        let (buffer, want) = self.expect();
        let side = |real: bool, data: &[C]| {
            if real { reals::<T>(&data.iter().map(|c| c[0]).collect::<Vec<_>>()) } else { interleave::<T>(data) }
        };
        let input = upload(&side(self.real_in(), &buffer));
        let out_len = want.len() * if self.real_out() { 1 } else { 2 };
        let output = upload(&vec![T::default(); out_len]);
        let p = self.plan(precision);
        let mut info = null_mut();
        ok!(rocfft_execution_info_create(Some(&mut info)));
        let [l, s] = self.callbacks(T::BYTES * 8);
        let mut keep = vec![];
        if let Some((f, d)) = l {
            let (mut f, mut d) = ([f], [d as *mut c_void]);
            ok!(rocfft_execution_info_set_load_callback(info, f.as_mut_ptr(), d.as_mut_ptr(), 0));
            keep.push(d[0] as u64);
        }
        if let Some((f, d)) = s {
            let (mut f, mut d) = ([f], [d as *mut c_void]);
            ok!(rocfft_execution_info_set_store_callback(info, f.as_mut_ptr(), d.as_mut_ptr(), 0));
            keep.push(d[0] as u64);
        }
        let (mut ip, mut op) = ([input as *mut c_void], [output as *mut c_void]);
        ok!(rocfft_execute(p, ip.as_mut_ptr(), op.as_mut_ptr(), info));
        let got = download::<T>(output, out_len);
        let got: Vec<C> =
            if self.real_out() { f64s(&got).into_iter().map(|v| [v, 0.0]).collect() } else { deinterleave(&got) };
        ok!(rocfft_execution_info_destroy(info));
        ok!(rocfft_plan_destroy(p));
        free(input);
        keep.into_iter().for_each(free);
        error(&got, &want)
    }
}

fn packed(lengths: &[usize]) -> Side {
    let mut strides = vec![1];
    for l in &lengths[..lengths.len() - 1] {
        strides.push(strides.last().unwrap() * l);
    }
    Side { lengths: lengths.to_vec(), dist: lengths.iter().product(), strides, offset: 0 }
}

#[test]
fn complex_callbacks_with_strides_offsets_and_scale_match_the_cpu() {
    if !setup() {
        return;
    }
    let lengths = vec![8, 4];
    let strided = Side { lengths: lengths.clone(), strides: vec![2, 20], dist: 90, offset: 3 };
    let out = Side { offset: 5, ..packed(&lengths) };
    let case = |kind, load, store, scale| Case {
        kind,
        lengths: lengths.clone(),
        batch: 2,
        input: strided.clone(),
        output: out.clone(),
        scale,
        load,
        store,
    };
    for (load, store) in [(Some(0.5), None), (None, Some(2.0)), (Some(0.5), Some(2.0))] {
        let c = case(rocfft_transform_type_complex_forward, load, store, 0.25);
        let e = c.rocfft::<f32>(rocfft_precision_single);
        assert!(e < 1e-5, "single {load:?} {store:?}: {e}");
        let c = case(rocfft_transform_type_complex_inverse, load, store, 1.0);
        let e = c.rocfft::<f64>(rocfft_precision_double);
        assert!(e < 1e-12, "double {load:?} {store:?}: {e}");
    }
    let c = Case {
        kind: rocfft_transform_type_complex_forward,
        lengths: vec![16],
        batch: 3,
        input: packed(&[16]),
        output: packed(&[16]),
        scale: 0.5,
        load: Some(0.5),
        store: Some(2.0),
    };
    let e = c.rocfft::<Half>(rocfft_precision_half);
    assert!(e < 5e-3, "half: {e}");
}

/// A load callback alone, rocFFT's default store callback on the other side, the callbacks' image copied to the
/// device more than 4 GiB from rocFFT's (5 GiB allocated between the two; in a child, which traces the distance
/// zlocm's libamdhip64 translates the kernel with): the calls reach both functions wherever they lie.
#[test]
fn a_callback_far_from_rocfft_default_one_matches_the_cpu() {
    if std::env::var("ZLOCM_TEST_FAR_CHILD").is_ok() || !context() {
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "far_child", "--nocapture"])
        .env("ZLOCM_TEST_FAR_CHILD", "1")
        .env("ZLOCM_LOG", "trace")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    let far: Vec<i64> = err
        .lines()
        .filter_map(|l| l.strip_prefix("zlocm: calling into a program ")?.split(' ').next()?.parse().ok())
        .collect();
    assert!(far.iter().any(|d| d.unsigned_abs() > 4 << 30), "{far:?}");
}

#[test]
fn far_child() {
    if std::env::var("ZLOCM_TEST_FAR_CHILD").is_err() || !setup() {
        return;
    }
    let c = Case {
        kind: rocfft_transform_type_complex_forward,
        lengths: vec![16],
        batch: 2,
        input: packed(&[16]),
        output: packed(&[16]),
        scale: 1.0,
        load: Some(0.5),
        store: None,
    };
    // A first execution copies rocFFT's image (with its default callbacks) to the device.
    assert!(c.rocfft::<f32>(rocfft_precision_single) < 1e-5);
    // 5 GiB later, the callbacks' second module, large, is copied past the allocations.
    let d = zlocm_cuda::driver().unwrap();
    let gap: Vec<u64> = (0..(5usize << 30) / (2 << 20))
        .map(|_| {
            let mut p = 0;
            assert_eq!(unsafe { (d.cuMemAlloc_v2)(&mut p, 2 << 20) }, zlocm_cuda::CUDA_SUCCESS);
            p
        })
        .collect();
    LARGE.store(true, std::sync::atomic::Ordering::Relaxed);
    let e = c.rocfft::<f32>(rocfft_precision_single);
    assert!(e < 1e-5, "{e}");
    gap.into_iter().for_each(free);
}

#[test]
fn real_callbacks_match_the_cpu() {
    if !setup() {
        return;
    }
    let n = 12;
    let half = Side { lengths: vec![n / 2 + 1], strides: vec![1], dist: n / 2 + 1, offset: 0 };
    let real = Side { lengths: vec![n], strides: vec![1], dist: n + 2, offset: 1 };
    let forward = Case {
        kind: rocfft_transform_type_real_forward,
        lengths: vec![n],
        batch: 3,
        input: real.clone(),
        output: half.clone(),
        scale: 1.0,
        load: Some(0.5),
        store: Some(2.0),
    };
    let e = forward.rocfft::<f32>(rocfft_precision_single);
    assert!(e < 1e-5, "r2c single: {e}");
    let e = forward.rocfft::<f64>(rocfft_precision_double);
    assert!(e < 1e-12, "r2c double: {e}");
    let inverse = Case { kind: rocfft_transform_type_real_inverse, input: half, output: real, scale: 0.5, ..forward };
    let e = inverse.rocfft::<f64>(rocfft_precision_double);
    assert!(e < 1e-12, "c2r double: {e}");
    let e = inverse.rocfft::<f32>(rocfft_precision_single);
    assert!(e < 1e-5, "c2r single: {e}");
}

#[test]
fn hipfft_callbacks_match_the_cpu() {
    if !setup() {
        return;
    }
    let (n, batch) = (16usize, 2usize);
    let case = Case {
        kind: rocfft_transform_type_complex_forward,
        lengths: vec![n],
        batch,
        input: packed(&[n]),
        output: packed(&[n]),
        scale: 1.0,
        load: Some(0.5),
        store: Some(2.0),
    };
    let (buffer, want) = case.expect();
    let (i, o) = (upload(&interleave::<f32>(&buffer)), upload(&vec![0f32; 2 * want.len()]));
    let mut h = null_mut();
    assert_eq!(hipfftPlan1d(Some(&mut h), n as i32, HIPFFT_C2C, batch as i32), HIPFFT_SUCCESS);
    let [Some((l, ld)), Some((s, sd))] = case.callbacks(32) else { unreachable!() };
    // hipFFT keeps the arrays, and rocFFT reads them at execution: they outlive it.
    let (mut lf, mut lp, mut sf, mut sp) = ([l], [ld as *mut c_void], [s], [sd as *mut c_void]);
    let set = |f: &mut [*mut c_void; 1], d: &mut [*mut c_void; 1], t| {
        assert_eq!(unsafe { hipfftXtSetCallback(h, f.as_mut_ptr(), t, d.as_mut_ptr()) }, HIPFFT_SUCCESS);
    };
    set(&mut lf, &mut lp, HIPFFT_CB_LD_COMPLEX);
    set(&mut sf, &mut sp, HIPFFT_CB_ST_COMPLEX);
    assert_eq!(unsafe { hipfftExecC2C(h, i as *mut _, o as *mut _, -1) }, HIPFFT_SUCCESS);
    let got = deinterleave(&download::<f32>(o, 2 * want.len()));
    assert!(error(&got, &want) < 1e-5, "{}", error(&got, &want));
    // Cleared, the transform is cuFFT's alone.
    assert_eq!(unsafe { hipfftXtClearCallback(h, HIPFFT_CB_LD_COMPLEX) }, HIPFFT_SUCCESS);
    assert_eq!(unsafe { hipfftXtClearCallback(h, HIPFFT_CB_ST_COMPLEX) }, HIPFFT_SUCCESS);
    let o = upload(&vec![0f32; 2 * want.len()]);
    assert_eq!(unsafe { hipfftExecC2C(h, i as *mut _, o as *mut _, -1) }, HIPFFT_SUCCESS);
    let got = deinterleave(&download::<f32>(o, 2 * want.len()));
    let plain = dft(&buffer, &[n], batch, -1.0);
    assert!(error(&got, &plain) < 1e-5);
    assert_eq!(unsafe { hipfftDestroy(h) }, HIPFFT_SUCCESS);
    [i, ld, sd].into_iter().for_each(free);
}

#[test]
fn an_address_that_is_no_function_fails_the_execution() {
    if !setup() {
        return;
    }
    let case = Case {
        kind: rocfft_transform_type_complex_forward,
        lengths: vec![8],
        batch: 1,
        input: packed(&[8]),
        output: packed(&[8]),
        scale: 1.0,
        load: None,
        store: None,
    };
    let p = case.plan(rocfft_precision_single);
    let mut info = null_mut();
    ok!(rocfft_execution_info_create(Some(&mut info)));
    // An address in the module's image that no function starts at.
    let mut f = [(callback("load_c32") as u64 + 2) as *mut c_void];
    ok!(rocfft_execution_info_set_load_callback(info, f.as_mut_ptr(), null_mut(), 0));
    let (i, o) = (upload(&[0f32; 16]), upload(&[0f32; 16]));
    let (mut ip, mut op) = ([i as *mut c_void], [o as *mut c_void]);
    assert_eq!(unsafe { rocfft_execute(p, ip.as_mut_ptr(), op.as_mut_ptr(), info) }, rocfft_status_failure);
    ok!(rocfft_execution_info_destroy(info));
    ok!(rocfft_plan_destroy(p));
    [i, o].into_iter().for_each(free);
}

/// A field of bricks on device 0, each `(lower, upper, stride)`, added to `desc` as input (`input`) or output.
fn add_field(
    desc: zlocm_fft_sys::rocfft_plan_description,
    bricks: &[([usize; 2], [usize; 2], [usize; 2])],
    input: bool,
) {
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

#[test]
fn callbacks_with_fields_of_bricks_match_the_cpu() {
    if !setup() {
        return;
    }
    // Length 8, batch 4; the input two bricks by batch, the second strided, the output two bricks by halves of the
    // transform. The callbacks see the field in the description's (packed) layout, one entry per brick in rocFFT's
    // arrays, one function for the device. (ROCm 7.2.4's plan for this input packs the second brick past its
    // temporary buffer and never moves the first into the buffer the transform reads, so its answer is whatever
    // that memory held.)
    let (n, batch) = (8usize, 4usize);
    let (scale, f, g) = (0.5, 0.25, 3.0);
    let x = complex(n * batch, 21);
    let loaded: Vec<C> = x.iter().enumerate().map(|(k, v)| load(*v, k, f)).collect();
    let y = dft(&loaded, &[n], batch, -1.0);
    let want: Vec<C> = y.iter().enumerate().map(|(k, v)| store([v[0] * scale, v[1] * scale], k, g)).collect();
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    ok!(rocfft_plan_description_set_scale_factor(desc, scale));
    let pad = n + 3;
    add_field(desc, &[([0, 0], [n, 2], [1, n]), ([0, 2], [n, batch], [1, pad])], true);
    add_field(desc, &[([0, 0], [n / 2, batch], [1, n / 2]), ([n / 2, 0], [n, batch], [1, n / 2])], false);
    let mut p = null_mut();
    let len = [n];
    ok!(rocfft_plan_create(
        Some(&mut p),
        rocfft_placement_notinplace,
        rocfft_transform_type_complex_forward,
        rocfft_precision_single,
        1,
        len.as_ptr(),
        batch,
        desc
    ));
    ok!(rocfft_plan_description_destroy(desc));
    let mut strided = vec![[0.0, 0.0]; 2 * pad];
    for b in 0..2 {
        strided[b * pad..b * pad + n].copy_from_slice(&x[(2 + b) * n..(3 + b) * n]);
    }
    let inputs = [upload(&interleave::<f32>(&x[..2 * n])), upload(&interleave::<f32>(&strided))];
    let outs = [upload(&vec![0f32; n * batch]), upload(&vec![0f32; n * batch])];
    let (fd, gd) = (upload(&[f as f32]), upload(&[g as f32]));
    let run = |lf: [*mut c_void; 2], sf: [*mut c_void; 2]| {
        let mut info = null_mut();
        ok!(rocfft_execution_info_create(Some(&mut info)));
        let (mut lf, mut sf) = (lf, sf);
        let mut ld = [fd as *mut c_void, null_mut()];
        let mut sd = [null_mut(), gd as *mut c_void];
        ok!(rocfft_execution_info_set_load_callback(info, lf.as_mut_ptr(), ld.as_mut_ptr(), 0));
        ok!(rocfft_execution_info_set_store_callback(info, sf.as_mut_ptr(), sd.as_mut_ptr(), 0));
        let (mut ip, mut op) = (inputs.map(|b| b as *mut c_void), outs.map(|b| b as *mut c_void));
        let s = unsafe { rocfft_execute(p, ip.as_mut_ptr(), op.as_mut_ptr(), info) };
        ok!(rocfft_execution_info_destroy(info));
        s
    };
    let (l, s) = (callback("load_c32"), callback("store_c32"));
    // The store function given for the second brick (its data too), none for the first.
    assert_eq!(run([l, null_mut()], [null_mut(), s]), rocfft_status_success);
    let halves: Vec<Vec<C>> = outs.iter().map(|&o| deinterleave(&download::<f32>(o, n * batch))).collect();
    let got: Vec<C> = (0..n * batch).map(|k| halves[(k % n) / (n / 2)][k / n * (n / 2) + k % (n / 2)]).collect();
    assert!(error(&got, &want) < 1e-4, "{}", error(&got, &want));
    // Two functions for one device: rocFFT's "Conflicting store callbacks" fails the execution.
    assert_eq!(run([l, null_mut()], [s, s]), rocfft_status_failure);
    ok!(rocfft_plan_destroy(p));
    inputs.into_iter().chain([fd, gd]).for_each(free);
}

#[test]
fn callbacks_with_planar_data_fail_as_in_rocfft() {
    if !setup() {
        return;
    }
    let n = 8usize;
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
    let mut p = null_mut();
    let len = [n];
    ok!(rocfft_plan_create(
        Some(&mut p),
        rocfft_placement_notinplace,
        0,
        rocfft_precision_single,
        1,
        len.as_ptr(),
        1,
        desc
    ));
    ok!(rocfft_plan_description_destroy(desc));
    let (re, im, o) = (upload(&[1f32; 8]), upload(&[0f32; 8]), upload(&[0f32; 16]));
    let mut info = null_mut();
    ok!(rocfft_execution_info_create(Some(&mut info)));
    let mut f = [callback("load_c32")];
    ok!(rocfft_execution_info_set_load_callback(info, f.as_mut_ptr(), null_mut(), 0));
    let (mut ip, mut op) = ([re as *mut c_void, im as *mut c_void], [o as *mut c_void]);
    assert_eq!(unsafe { rocfft_execute(p, ip.as_mut_ptr(), op.as_mut_ptr(), info) }, rocfft_status_failure);
    ok!(rocfft_execution_info_destroy(info));
    ok!(rocfft_plan_destroy(p));
    [re, im, o].into_iter().for_each(free);
}

/// Callbacks on rocFFT's multi-device plan (a 2-D transform, the input split along the second dimension, the output
/// along the first, all on device 0): the transform runs gathered, as rocFFT's single-device fallback runs it, and the
/// callbacks see the fields in the description's (packed) layout. (ROCm 7.2.4's multi-device plan fails the
/// execution.)
#[test]
fn callbacks_on_a_multi_device_plan_match_the_cpu() {
    if !setup() {
        return;
    }
    let (n0, n1) = (8usize, 4usize);
    let (f, g) = (0.25, 3.0);
    let x = complex(n0 * n1, 23);
    let loaded: Vec<C> = x.iter().enumerate().map(|(k, v)| load(*v, k, f)).collect();
    let y = dft(&loaded, &[n1, n0], 1, -1.0);
    let want: Vec<C> = y.iter().enumerate().map(|(k, v)| store(*v, k, g)).collect();
    let mut desc = null_mut();
    ok!(rocfft_plan_description_create(Some(&mut desc)));
    let bricks = |b: [([usize; 3], [usize; 3], [usize; 3]); 2], input: bool| {
        let mut field = null_mut();
        ok!(rocfft_field_create(Some(&mut field)));
        for (lower, upper, stride) in b {
            let mut brick = null_mut();
            ok!(rocfft_brick_create(Some(&mut brick), lower.as_ptr(), upper.as_ptr(), stride.as_ptr(), 3, 0));
            ok!(rocfft_field_add_brick(field, brick));
            ok!(rocfft_brick_destroy(brick));
        }
        if input {
            ok!(rocfft_plan_description_add_infield(desc, field));
        } else {
            ok!(rocfft_plan_description_add_outfield(desc, field));
        }
        ok!(rocfft_field_destroy(field));
    };
    let h = n1 / 2;
    bricks([([0, 0, 0], [n0, h, 1], [1, n0, n0 * h]), ([0, h, 0], [n0, n1, 1], [1, n0, n0 * h])], true);
    let w = n0 / 2;
    bricks([([0, 0, 0], [w, n1, 1], [1, w, w * n1]), ([w, 0, 0], [n0, n1, 1], [1, w, w * n1])], false);
    let mut p = null_mut();
    let len = [n0, n1];
    ok!(rocfft_plan_create(
        Some(&mut p),
        rocfft_placement_notinplace,
        rocfft_transform_type_complex_forward,
        rocfft_precision_single,
        2,
        len.as_ptr(),
        1,
        desc
    ));
    ok!(rocfft_plan_description_destroy(desc));
    let ins = [upload(&interleave::<f32>(&x[..n0 * h])), upload(&interleave::<f32>(&x[n0 * h..]))];
    let outs = [upload(&vec![0f32; 2 * w * n1]), upload(&vec![0f32; 2 * w * n1])];
    let (fd, gd) = (upload(&[f as f32]), upload(&[g as f32]));
    let mut info = null_mut();
    ok!(rocfft_execution_info_create(Some(&mut info)));
    let (mut lf, mut ld) = ([callback("load_c32"), null_mut()], [fd as *mut c_void, null_mut()]);
    let (mut sf, mut sd) = ([callback("store_c32"), null_mut()], [gd as *mut c_void, null_mut()]);
    ok!(rocfft_execution_info_set_load_callback(info, lf.as_mut_ptr(), ld.as_mut_ptr(), 0));
    ok!(rocfft_execution_info_set_store_callback(info, sf.as_mut_ptr(), sd.as_mut_ptr(), 0));
    let (mut ip, mut op) = (ins.map(|b| b as *mut c_void), outs.map(|b| b as *mut c_void));
    ok!(rocfft_execute(p, ip.as_mut_ptr(), op.as_mut_ptr(), info));
    ok!(rocfft_execution_info_destroy(info));
    let parts: Vec<Vec<C>> = outs.iter().map(|&o| deinterleave(&download::<f32>(o, 2 * w * n1))).collect();
    let got: Vec<C> = (0..n0 * n1).map(|k| parts[(k % n0) / w][k / n0 * w + k % w]).collect();
    assert!(error(&got, &want) < 1e-4, "{}", error(&got, &want));
    ok!(rocfft_plan_destroy(p));
    ins.into_iter().chain([fd, gd]).for_each(free);
}
