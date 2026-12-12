//! rocFFT's and hipFFT's load and store callbacks, device functions of a HIP code object (tests/data/kernels/
//! fft_callbacks.hip) loaded through zlocm-hip, linked in: zlocm-fft runs them through its `hipGetProcAddress`.
//! Against a CPU DFT with the same callbacks applied. Each test returns early, passing, when there is no CUDA
//! device or no cuFFT.

#![allow(non_upper_case_globals)]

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

/// The callbacks' module, loaded once.
fn module() -> zlocm_hip_sys::hipModule_t {
    static M: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *M.get_or_init(|| {
        let mut m = null_mut();
        assert_eq!(unsafe { amdhip64::hipModuleLoadData(&mut m, code().as_ptr().cast()) }, 0);
        m as usize
    }) as zlocm_hip_sys::hipModule_t
}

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
        eprintln!("no cuFFT (status {s}): skipped");
        return false;
    }
    ok!(rocfft_plan_destroy(plan));
    module();
    true
}

/// One side of a transform: its lengths (fastest first, the batch's count last), strides, distance and offset.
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
                let mut off = self.offset;
                for (l, s) in self.lengths.iter().zip(&self.strides) {
                    off += (i % l) * s;
                    i /= l;
                }
                off + i * self.dist
            })
            .collect()
    }

    /// Elements the buffer holds.
    fn size(&self, batch: usize) -> usize {
        self.offsets(batch).into_iter().max().unwrap() + 1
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
            .map(|off| self.load.map_or(buffer[off], |f| load(buffer[off], off, f)))
            .collect();
        let x: Vec<C> = if self.real_in() { x.iter().map(|c| [c[0], 0.0]).collect() } else { x };
        let y = reference(self.kind, &x, &self.lengths, self.batch);
        let mut out = vec![[0.0, 0.0]; self.output.size(self.batch)];
        for (v, off) in y.iter().zip(self.output.offsets(self.batch)) {
            let v = [v[0] * self.scale, v[1] * self.scale];
            let v = self.store.map_or(v, |g| store(v, off, g));
            out[off] = if self.real_out() { [v[0], 0.0] } else { v };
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
    let set = |f: *mut c_void, d: u64, t| {
        let (mut f, mut d) = ([f], [d as *mut c_void]);
        assert_eq!(unsafe { hipfftXtSetCallback(h, f.as_mut_ptr(), t, d.as_mut_ptr()) }, HIPFFT_SUCCESS);
    };
    set(l, ld, HIPFFT_CB_LD_COMPLEX);
    set(s, sd, HIPFFT_CB_ST_COMPLEX);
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
