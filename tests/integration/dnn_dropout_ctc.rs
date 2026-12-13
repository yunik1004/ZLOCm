//! zlocm-dnn (`dropout_ctc`): MIOpen's dropout and CTC loss through the library's C functions. Dropout against a CPU
//! model of MIOpen 7.2.4's `InitKernelStateHIP` and `DropoutKernel` (rocRAND's XORWOW states, element by element,
//! the mask bits and the outputs exact); CTC loss bit for bit against a CPU port of the kernel (MIOpen's
//! `CTCLossGPU` with OpenCL's float and half math, `common/ocml.rs`) over the log-probabilities it read: the forward
//! variables, the losses and the half gradient exactly, the float gradient (an atomic log-add-exp per label position)
//! as one of the results of the orders its additions can take; and against an f64 reference of the loss and its
//! gradient, with MIOpen's workspace size and refusals. Where MIOpen 7.2.4's kernel goes wrong the tests hold the
//! correct results: empty label sequences, sequences without input steps (loss 0), a gradient of 0 past each input
//! length, strided gradients in the float path, negative label ids refused. Returns early, passing, without a CUDA device or cuDNN.

#![allow(non_upper_case_globals, clippy::needless_range_loop)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/ocml.rs"]
mod ocml;
#[path = "common/xorwow.rs"]
mod xorwow;

use dnn::*;
use miopenDataType_t::*;
use miopenStatus_t::*;
use std::ffi::{c_int, c_void};
use std::ptr::{null, null_mut};
use xorwow::{rocrand_states, uniform};
use zlocm_dnn::*;

// ---------------------------------------------------------------------------------------------------------------
// Dropout

/// What `DropoutKernel` writes, on the host, over the squashed shape `il` (x strides `is`, y strides `os`): for each
/// mask byte and each output, every value a thread stores there (one element per index, each place stored once;
/// MIOpen 7.2.4 reads two per index where the third length is even, a race zlocm does not reproduce). `mask` given,
/// the kernel reads `rsv` instead of drawing.
#[allow(clippy::too_many_arguments)]
fn dropout_model(
    states: &[([u32; 5], u32)],
    rate: f32,
    il: [usize; 5],
    is: [usize; 4],
    os: [usize; 4],
    x: &[f32],
    ny: usize,
    rsv: &[u8],
    mask: bool,
    half: bool,
) -> (Vec<Vec<u8>>, Vec<Vec<f32>>) {
    let total: usize = il.iter().product();
    let threads = 256 * (16384 / 256).min(il.iter().product::<usize>().div_ceil(256));
    let scale = if rate == 1.0 { 0.0 } else { 1.0 / (1.0 - rate) };
    let scale = if half { round_half(scale) } else { scale };
    let (mut m, mut y) = (vec![vec![]; rsv.len()], vec![vec![]; ny]);
    for sid in 0..threads {
        let mut s = states[sid];
        for gid in (sid..total).step_by(threads) {
            let i0 = gid / (il[1] * il[2] * il[3] * il[4]);
            let i1 = (gid / (il[2] * il[3] * il[4])) % il[1];
            let i2 = (gid / (il[3] * il[4])) % il[2];
            let i3 = (gid / il[4]) % il[3];
            let i4 = gid % il[4];
            let xi = i0 * is[0] + i1 * is[1] + i2 * is[2] + i3 * is[3] + i4;
            let yi = i0 * os[0] + i1 * os[1] + i2 * os[2] + i3 * os[3] + i4;
            let keep = if mask { rsv[gid] } else { u8::from(uniform(&mut s) > rate) };
            if !mask {
                m[gid].push(keep);
            }
            let v = if keep != 0 { x[xi] * scale } else { 0.0 };
            y[yi].push(if half { round_half(v) } else { v });
        }
    }
    (m, y)
}

/// `x` rounded to the nearest half (ties to even), as a float; in half's normal and subnormal range.
fn round_half(x: f32) -> f32 {
    if x == 0.0 {
        return x;
    }
    let q = 2f64.powi((x.abs() as f64).log2().floor().max(-14.0) as i32 - 10);
    ((x as f64 / q).round_ties_even() * q) as f32
}

/// The single value stored at each place (the initial `T::default()` where none is).
fn single<T: Copy + Default + std::fmt::Debug>(c: &[Vec<T>]) -> Vec<T> {
    c.iter()
        .map(|v| {
            assert!(v.len() <= 1, "{v:?}");
            v.first().copied().unwrap_or_default()
        })
        .collect()
}

/// The states buffer holds `InitKernelStateHIP`'s `rocrand_init(seed, i, 0)` states, `model`'s, field by field: the
/// Box-Muller values rocRAND 4.2 sets (`ROCRAND_NAN_DOUBLE` and `ROCRAND_NAN_FLOAT` converted as integers), the Weyl
/// word and the five xorshift words (`rocrand_xorwow.h`'s `xorwow_state`, 40 bytes with its tail padding).
fn states_as_rocrand(states: *mut c_void, model: &[([u32; 5], u32)]) {
    let raw = peek::<u8>(states, model.len() * 40);
    let word = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    for (i, (b, (x, d))) in raw.chunks(40).zip(model).enumerate() {
        assert_eq!(u64::from_le_bytes(b[..8].try_into().unwrap()), (0x7ff8000000000000u64 as f64).to_bits(), "{i}");
        assert_eq!(word(b, 8), (0x7fc00000u32 as f32).to_bits(), "state {i}");
        assert_eq!(word(b, 12), *d, "state {i}");
        assert_eq!([0, 1, 2, 3, 4].map(|k| word(b, 16 + 4 * k)), *x, "state {i}");
    }
}

fn dropout_desc(
    h: miopenHandle_t,
    rate: f32,
    states: *mut c_void,
    size: usize,
    seed: u64,
    mask: bool,
) -> miopenDropoutDescriptor_t {
    let mut d = null_mut();
    ok(unsafe { miopenCreateDropoutDescriptor(&mut d) });
    let rng = miopenRNGType_t::MIOPEN_RNG_PSEUDO_XORWOW;
    ok(unsafe { miopenSetDropoutDescriptor(d, h, rate, states, size, seed, mask, false, rng) });
    d
}

/// Float, packed: 65536 elements, four per generator state; the forward's mask and outputs, the backward with and
/// without the reserve space, a mask given (`use_mask`), and the descriptor's fields.
#[test]
fn dropout_float() {
    let Some(h) = handle() else { return };
    let lens = [64usize, 1024];
    let n = 65536;
    let x: Vec<f32> = data(n, 60).iter().map(|v| v + 2.0).collect();
    let td = f32_tensor(&lens);
    let (mut states_size, mut reserve_size) = (0, 0);
    ok(unsafe { miopenDropoutGetStatesSize(h, &mut states_size) });
    ok(unsafe { miopenDropoutGetReserveSpaceSize(td, &mut reserve_size) });
    assert_eq!((states_size, reserve_size), (16384 * 40, n));
    let states = zeros::<u8>(states_size);
    let d = dropout_desc(h, 0.3, states, states_size, 1234, false);
    let rng = miopenRNGType_t::MIOPEN_RNG_PSEUDO_XORWOW;
    let (mut rate, mut sp, mut seed, mut um, mut se, mut rm) = (0.0, null_mut(), 0, true, true, 9);
    ok(unsafe { miopenGetDropoutDescriptor(d, h, &mut rate, &mut sp, &mut seed, &mut um, &mut se, &mut rm) });
    assert_eq!((rate, seed, um, se, rm), (0.3, 1234, false, false, rng));
    // MIOpen hands out the address of its states pointer.
    assert_eq!(unsafe { *(sp as *const *mut c_void) }, states);

    let model = rocrand_states(1234, 16384);
    states_as_rocrand(states, &model);
    let (il, st) = ([1, 1, 1, 1, n], [n, n, n, n]);
    let (m, yc) = dropout_model(&model, 0.3, il, st, st, &x, n, &vec![0; n], false, false);
    let (want_m, want_y) = (single(&m), single(&yc));
    let (xp, yp, rp) = (dev(&x), zeros::<f32>(n), zeros::<u8>(n));
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, yp, rp, reserve_size) });
    let mask: Vec<u8> = peek(rp, n);
    assert!(mask == want_m, "mask differs from MIOpen's");
    assert_eq!(peek::<f32>(yp, n), want_y);
    let dropped = mask.iter().filter(|&&m| m == 0).count() as f64 / n as f64;
    assert!((dropped - 0.3).abs() < 0.01, "dropped {dropped}");

    // The states never advance: the same mask again, without a reserve space.
    let y2p = zeros::<f32>(n);
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, y2p, null_mut(), 0) });
    assert_eq!(peek::<f32>(y2p, n), want_y);
    let dy = data(n, 61);
    let (dyp, dxp) = (dev(&dy), zeros::<f32>(n));
    let want_dx = single(&dropout_model(&model, 0.3, il, st, st, &dy, n, &want_m, true, false).1);
    ok(unsafe { miopenDropoutBackward(h, d, td, td, dyp, td, dxp, rp, reserve_size) });
    assert_eq!(peek::<f32>(dxp, n), want_dx);
    ok(unsafe { miopenDropoutBackward(h, d, td, td, dyp, td, dxp, null_mut(), 0) });
    assert_eq!(peek::<f32>(dxp, n), want_dx);

    // use_mask: the reserve space's mask (inverted here) drives the forward.
    let inverted: Vec<u8> = mask.iter().map(|&m| 1 - m).collect();
    let rp2 = dev(&inverted);
    ok(unsafe { miopenRestoreDropoutDescriptor(d, h, 0.3, states, states_size, 1234, true, false, rng) });
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, yp, rp2, reserve_size) });
    let want_y = single(&dropout_model(&model, 0.3, il, st, st, &x, n, &inverted, true, false).1);
    assert_eq!(peek::<f32>(yp, n), want_y);
    // With use_mask there must be a reserve space.
    assert_eq!(unsafe { miopenDropoutForward(h, d, td, td, xp, td, y2p, null_mut(), 0) }, miopenStatusUnknownError);

    // Another seed, another mask.
    ok(unsafe { miopenSetDropoutDescriptor(d, h, 0.3, states, states_size, 99, false, false, rng) });
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, y2p, rp, reserve_size) });
    let want_m2 = single(&dropout_model(&rocrand_states(99, 16384), 0.3, il, st, st, &x, n, &mask, false, false).0);
    assert!(peek::<u8>(rp, n) == want_m2);

    // MIOpen's refusals: a rate past 1, a reserve space short of a byte per element, too few states, no input.
    let bad = |rate: f32, size: usize, reserve: usize| {
        ok(unsafe { miopenSetDropoutDescriptor(d, h, rate, states, size, 99, false, false, rng) });
        unsafe { miopenDropoutForward(h, d, td, td, xp, td, y2p, rp, reserve) }
    };
    assert_eq!(bad(1.5, states_size, n), miopenStatusUnknownError);
    assert_eq!(bad(0.5, states_size, n - 1), miopenStatusUnknownError);
    assert_eq!(bad(0.5, 16383 * 40, n), miopenStatusUnknownError);
    assert_eq!(unsafe { miopenDropoutForward(h, d, td, td, null(), td, y2p, rp, n) }, miopenStatusBadParm);
    ok(unsafe { miopenDestroyDropoutDescriptor(d) });
    for p in [xp, yp, y2p, rp, dyp, dxp, rp2, states] {
        free(p);
    }
}

/// Half, the output padded: the shape squashes to (1, 8, 4, 16, 6), whose even third length makes MIOpen 7.2.4 read
/// two elements per index, threads racing on some elements and leaving others unwritten; every element is drawn and
/// stored once, by the thread of its index.
#[test]
fn dropout_half_strided() {
    let Some(h) = handle() else { return };
    let lens = [8usize, 4, 16, 6];
    let ys = [4 * 16 * 8, 16 * 8, 8, 1];
    let n = 8 * 4 * 16 * 6;
    let ny = 8 * ys[0];
    // Half normals: `num::half` converts those exactly.
    let x: Vec<f32> = data(n, 7).iter().map(|&v| round_half(if v.abs() < 0.01 { 0.5 } else { v })).collect();
    let xh: Vec<u16> = x.iter().map(|&v| num::half(v)).collect();
    let (xd, yd) = (tensor(miopenHalf, &lens), strided(miopenHalf, &lens, &ys));
    let states_size = 16384 * 40;
    let states = zeros::<u8>(states_size);
    let d = dropout_desc(h, 0.25, states, states_size, 5, false);
    let (xp, yp, rp) = (dev(&xh), zeros::<u16>(ny), zeros::<u8>(n));
    ok(unsafe { miopenDropoutForward(h, d, xd, xd, xp, yd, yp, rp, n) });
    let model = rocrand_states(5, 16384);
    let (is, os) = ([n, 384, 96, 6], [ny, ys[0], ys[1], ys[2]]);
    let (m, yc) = dropout_model(&model, 0.25, [1, 8, 4, 16, 6], is, os, &x, ny, &vec![0; n], false, true);
    assert!(peek::<u8>(rp, n) == single(&m), "mask differs");
    let y: Vec<f32> = host::<u16>(yp, ny).iter().map(|&b| num::from_f16(b)).collect();
    assert_eq!(y, single(&yc));
    assert!(m.iter().all(|c| c.len() == 1));
    ok(unsafe { miopenDestroyDropoutDescriptor(d) });
    for p in [xp, rp, states] {
        free(p);
    }
}

/// Half, packed (one element per index, each place stored once): the forward's mask and outputs, the backward with
/// the reserve space's mask and drawing it again without one, bit for bit; states of a 64-bit seed.
#[test]
fn dropout_half() {
    let Some(h) = handle() else { return };
    let (lens, n) = ([3usize, 5, 7, 11], 3 * 5 * 7 * 11);
    let td = tensor(miopenHalf, &lens);
    let x: Vec<f32> = data(n, 70).iter().map(|&v| round_half(if v.abs() < 0.01 { 0.5 } else { v * 3.0 })).collect();
    let dy: Vec<f32> = data(n, 71).iter().map(|&v| round_half(if v.abs() < 0.01 { 0.25 } else { v })).collect();
    let enc = |v: &[f32]| dev(&v.iter().map(|&x| num::half(x)).collect::<Vec<u16>>());
    let got = |p: *mut c_void| -> Vec<f32> { peek::<u16>(p, n).into_iter().map(num::from_f16).collect() };
    let (states_size, seed, rate) = (16384 * 40, 0x1234_5678_9abc_def0u64, 0.4f32);
    let model = rocrand_states(seed, 16384);
    let states = zeros::<u8>(states_size);
    let d = dropout_desc(h, rate, states, states_size, seed, false);
    states_as_rocrand(states, &model);
    let (il, st) = ([1, 1, 1, 1, n], [n, n, n, n]);
    let (m, yc) = dropout_model(&model, rate, il, st, st, &x, n, &vec![0; n], false, true);
    let (want_m, want_y) = (single(&m), single(&yc));
    let (xp, yp, rp) = (enc(&x), zeros::<u16>(n), zeros::<u8>(n));
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, yp, rp, n) });
    assert!(peek::<u8>(rp, n) == want_m, "mask differs from MIOpen's");
    assert_eq!(got(yp), want_y);
    let want_dx = single(&dropout_model(&model, rate, il, st, st, &dy, n, &want_m, true, true).1);
    let (dyp, dxp) = (enc(&dy), zeros::<u16>(n));
    ok(unsafe { miopenDropoutBackward(h, d, td, td, dyp, td, dxp, rp, n) });
    assert_eq!(got(dxp), want_dx);
    let dx2p = zeros::<u16>(n);
    ok(unsafe { miopenDropoutBackward(h, d, td, td, dyp, td, dx2p, null_mut(), 0) });
    assert_eq!(got(dx2p), want_dx);
    ok(unsafe { miopenDestroyDropoutDescriptor(d) });
    for p in [xp, yp, rp, dyp, dxp, dx2p, states] {
        free(p);
    }
}

/// Double, int8 and int32 drop as float does (the same mask), each kept element times the scale in its type: double
/// by the float scale widened, the integers by the scale truncated (MIOpen 7.2.4 reads them as floats); bfloat16,
/// which MIOpen's kernel names no type for, fails to build.
#[test]
fn dropout_other_types() {
    let Some(h) = handle() else { return };
    let (lens, n) = ([4usize, 6, 10], 240);
    let (states_size, seed, rate) = (16384 * 40, 77u64, 0.4f32);
    let states = zeros::<u8>(states_size);
    let d = dropout_desc(h, rate, states, states_size, seed, false);
    let (il, st) = ([1, 1, 1, 1, n], [n, n, n, n]);
    let model = rocrand_states(seed, 16384);
    let want_m = single(&dropout_model(&model, rate, il, st, st, &vec![0.0; n], n, &vec![0; n], false, false).0);
    let scale = 1.0 / (1.0 - rate);
    let v = data(n, 80);
    let kept = |i: usize| want_m[i] != 0;
    let rp = zeros::<u8>(n);
    // Double.
    let x: Vec<f64> = v.iter().map(|&f| f64::from(f) / 3.0).collect();
    let (td, xp, yp) = (tensor(miopenDouble, &lens), dev(&x), zeros::<f64>(n));
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, yp, rp, n) });
    assert!(peek::<u8>(rp, n) == want_m, "double mask");
    let want: Vec<f64> = (0..n).map(|i| if kept(i) { x[i] * f64::from(scale) } else { 0.0 }).collect();
    assert_eq!(peek::<f64>(yp, n), want);
    free(xp);
    free(yp);
    // int8 and int32: the scale 1.666... truncated to 1.
    let xi: Vec<i32> = v.iter().map(|&f| (f * 100.0) as i32).collect();
    let want: Vec<i32> = (0..n).map(|i| if kept(i) { xi[i] * scale as i32 } else { 0 }).collect();
    let td = tensor(miopenInt32, &lens);
    let (xp, yp) = (dev(&xi), zeros::<i32>(n));
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, yp, rp, n) });
    assert_eq!(peek::<i32>(yp, n), want);
    free(xp);
    free(yp);
    let x8: Vec<i8> = xi.iter().map(|&v| v as i8).collect();
    let td = tensor(miopenInt8, &lens);
    let (xp, yp) = (dev(&x8), zeros::<i8>(n));
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, yp, rp, n) });
    assert_eq!(peek::<i8>(yp, n), want.iter().map(|&v| v as i8).collect::<Vec<_>>());
    // bfloat16.
    let td = tensor(miopenBFloat16, &lens);
    assert_eq!(unsafe { miopenDropoutForward(h, d, td, td, xp, td, yp, rp, n) }, miopenStatusUnknownError);
    free(xp);
    free(yp);
    ok(unsafe { miopenDestroyDropoutDescriptor(d) });
    free(rp);
    free(states);
}

// ---------------------------------------------------------------------------------------------------------------
// CTC loss

fn lse(v: &[f64]) -> f64 {
    let m = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    if m == f64::NEG_INFINITY { m } else { m + v.iter().map(|x| (x - m).exp()).sum::<f64>().ln() }
}

/// The loss and MIOpen's gradient of one sequence's log-probabilities `lp` (T rows of A): with the softmax applied,
/// exp(log-prob) minus the posterior of each class; without, minus the posterior over the probability.
fn ctc_ref(lp: &[Vec<f64>], labels: &[usize], blank: usize, softmax: bool) -> (f64, Vec<Vec<f64>>) {
    if lp.is_empty() {
        return (0.0, vec![]);
    }
    let (t_len, a) = (lp.len(), lp[0].len());
    let mut ext = vec![blank];
    for &l in labels {
        ext.push(l);
        ext.push(blank);
    }
    let s_len = ext.len();
    let ninf = f64::NEG_INFINITY;
    let mut alpha = vec![vec![ninf; s_len]; t_len];
    let mut beta = vec![vec![ninf; s_len]; t_len];
    alpha[0][0] = lp[0][ext[0]];
    if s_len > 1 {
        alpha[0][1] = lp[0][ext[1]];
    }
    for t in 1..t_len {
        for s in 0..s_len {
            let mut v = vec![alpha[t - 1][s]];
            if s >= 1 {
                v.push(alpha[t - 1][s - 1]);
            }
            if s >= 2 && ext[s] != blank && ext[s] != ext[s - 2] {
                v.push(alpha[t - 1][s - 2]);
            }
            alpha[t][s] = lse(&v) + lp[t][ext[s]];
        }
    }
    let last = t_len - 1;
    beta[last][s_len - 1] = lp[last][ext[s_len - 1]];
    if s_len > 1 {
        beta[last][s_len - 2] = lp[last][ext[s_len - 2]];
    }
    for t in (0..last).rev() {
        for s in 0..s_len {
            let mut v = vec![beta[t + 1][s]];
            if s + 1 < s_len {
                v.push(beta[t + 1][s + 1]);
            }
            if s + 2 < s_len && ext[s] != blank && ext[s] != ext[s + 2] {
                v.push(beta[t + 1][s + 2]);
            }
            beta[t][s] = lse(&v) + lp[t][ext[s]];
        }
    }
    let logp = lse(&alpha[last][s_len.saturating_sub(2)..]);
    let grad = (0..t_len)
        .map(|t| {
            (0..a)
                .map(|c| {
                    let ab: Vec<f64> = (0..s_len).filter(|&s| ext[s] == c).map(|s| alpha[t][s] + beta[t][s]).collect();
                    let l = lse(&ab);
                    if softmax {
                        lp[t][c].exp() - (l - lp[t][c] - logp).exp()
                    } else {
                        -(l - 2.0 * lp[t][c] - logp).exp()
                    }
                })
                .collect()
        })
        .collect();
    (-logp, grad)
}

/// The arithmetic of the kernel's element type, on values held as f32: each result rounded to it (`r`), its `exp`
/// and `log`, and the log-space cutoff (`NEGATIVE_CUTOFF_VAL`, minus infinity in half).
struct Arith {
    half: bool,
    neg: f32,
}

impl Arith {
    fn new(half: bool) -> Self {
        Arith { half, neg: if half { f32::NEG_INFINITY } else { -1e20 } }
    }
    fn r(&self, x: f32) -> f32 {
        if self.half { ocml::h2f(ocml::f2h(x)) } else { x }
    }
    fn exp(&self, x: f32) -> f32 {
        if self.half { ocml::h2f(ocml::hexp(ocml::f2h(x))) } else { ocml::expf(x) }
    }
    fn log(&self, x: f32) -> f32 {
        if self.half { ocml::h2f(ocml::hlog(ocml::f2h(x))) } else { ocml::logf(x) }
    }
    /// `LogAddExp` (and, in float, one step of `AtomicLogAddExp`).
    fn lae(&self, x: f32, y: f32) -> f32 {
        let (a, b) = (x.max(y), x.min(y));
        let c = self.r(b - a);
        if c <= self.neg { a.max(self.neg) } else { self.r(a + self.log(self.r(self.exp(c) + 1.0))).max(self.neg) }
    }
}

/// Every result of folding the atomic log-add-exp of `rest` into `acc`, in every order.
fn orders(m: &Arith, acc: f32, rest: &[f32], out: &mut Vec<f32>) {
    if rest.is_empty() {
        out.push(acc);
        return;
    }
    for i in 0..rest.len() {
        let mut others = rest.to_vec();
        let x = others.remove(i);
        orders(m, m.lae(acc, x), &others, out);
    }
}

/// What the kernel computes for sequence `bid` of the packed [T, N, A] log-probabilities `lp` (values of the element
/// type): its forward variables (rows of 2 * labels + 1), its loss, and for each step below its input length and
/// class the gradients it can store (one, but in float the atomic additions' orders). An empty label sequence starts
/// and ends at its one position; no input steps make loss 0.
#[allow(clippy::too_many_arguments)]
fn ctc_port(
    m: &Arith,
    lp: &[f32],
    (n, a): (usize, usize),
    bid: usize,
    labels: &[usize],
    input_len: usize,
    blank: usize,
    softmax: bool,
) -> (Vec<f32>, f32, Vec<Vec<Vec<f32>>>) {
    let neg = m.neg;
    let p = |t: usize, c: usize| lp[(t * n + bid) * a + c];
    let ll = labels.len();
    let l = 2 * ll + 1;
    let label = |i: usize| if i.is_multiple_of(2) { blank } else { labels[i / 2] };
    let repeat = labels.windows(2).filter(|w| w[0] == w[1]).count();
    let first = if ll + repeat < input_len { 0 } else { 1 };
    let first_last = (l - 1).min(1);
    if input_len == 0 {
        return (vec![], 0.0, vec![]);
    }
    let mut alpha = vec![neg; input_len * l];
    for i in first..=first_last {
        alpha[i] = p(0, label(i));
    }
    for j in 1..input_len {
        for i in 0..l {
            let (cur, pre) = (label(i), if i.is_multiple_of(2) || i < 2 { blank } else { label(i - 2) });
            let t1s = (j - 1) * l + i;
            let mut v = if i == 0 { alpha[t1s] } else { m.lae(alpha[t1s], alpha[t1s - 1]) };
            if i >= 2 && cur != blank && cur != pre {
                v = m.lae(v, alpha[t1s - 2]);
            }
            alpha[j * l + i] = m.r(v + p(j, cur)).max(neg);
        }
    }
    let nn = input_len * l;
    let loss = -m.lae(alpha[nn - 1], if l > 1 { alpha[nn - 2] } else { neg });
    let prob_lx_log = -loss;
    let finish = |j: usize, c: usize, g: f32| -> f32 {
        let pv = p(j, c);
        let g = m.r(if softmax { g - pv } else { (-pv).mul_add(2.0, g) });
        let g = m.r(g - prob_lx_log);
        let g = if g <= neg { 0.0 } else { m.exp(g) };
        if softmax { m.r(m.exp(pv) - g) } else { -g }
    };
    let mut grads = vec![vec![vec![]; a]; input_len];
    let last = input_len - 1;
    let mut acc = vec![neg; a];
    let mut beta = [vec![neg; l], vec![neg; l]];
    for k in first..=first_last {
        let k1 = l - 1 - k;
        let cur = label(k1);
        beta[0][k1] = p(last, cur);
        acc[cur] = m.lae(neg, m.r(alpha[last * l + k1] + p(last, cur)));
    }
    for c in 0..a {
        grads[last][c] = vec![finish(last, c, acc[c])];
    }
    for j in 1..input_len {
        let j1 = input_len - 1 - j;
        let (rd, wr) = if j.is_multiple_of(2) { (1, 0) } else { (0, 1) };
        for k in 0..l {
            let k1 = l - 1 - k;
            let cur = label(k1);
            let pre = if k1.is_multiple_of(2) || k1 + 3 > l { blank } else { label(k1 + 2) };
            let mut b = beta[rd][k1];
            if k1 + 2 <= l {
                b = m.lae(b, beta[rd][k1 + 1]);
            }
            if k1 + 3 <= l && cur != blank && cur != pre {
                b = m.lae(b, beta[rd][k1 + 2]);
            }
            beta[wr][k1] = m.r(b + p(j1, cur)).max(neg);
        }
        // Each position's beta + alpha, by class in position order.
        let mut parts = vec![vec![]; a];
        for k in 0..l {
            parts[label(k)].push(m.r(beta[wr][k] + alpha[j1 * l + k]));
        }
        for c in 0..a {
            let mut outs = vec![];
            if m.half {
                outs.push(parts[c].iter().fold(neg, |g, &b| m.lae(g, b)));
            } else {
                orders(m, neg, &parts[c], &mut outs);
            }
            let mut fin: Vec<f32> = outs.into_iter().map(|g| finish(j1, c, g)).collect();
            fin.sort_by_key(|v| v.to_bits());
            fin.dedup_by_key(|v| v.to_bits());
            grads[j1][c] = fin;
        }
    }
    (alpha, loss, grads)
}

struct CtcCase {
    t: usize,
    n: usize,
    a: usize,
    blank: i32,
    softmax: bool,
    half: bool,
    device_labels: bool,
    labels: Vec<Vec<usize>>,
    input_lengths: Vec<i32>,
    /// Elements past each gradient row of A (its strides N (A + pad), A + pad, 1).
    grad_pad: usize,
}

fn ctc_desc(blank: i32, softmax: bool) -> miopenCTCLossDescriptor_t {
    let mut d = null_mut();
    ok(unsafe { miopenCreateCTCLossDescriptor(&mut d) });
    ok(unsafe { miopenSetCTCLossDescriptor(d, miopenFloat, blank, softmax) });
    d
}

fn ctc_run(h: miopenHandle_t, c: &CtcCase) {
    let (t, n, a) = (c.t, c.n, c.a);
    let dt = if c.half { miopenHalf } else { miopenFloat };
    // Activations (softmax applied) or log-probabilities (given as such).
    let raw: Vec<f32> = data(t * n * a, 70).iter().map(|v| v * 3.0).collect();
    let raw: Vec<f32> = if c.half { raw.iter().map(|&v| round_half(v)).collect() } else { raw };
    let row = |ti: usize, ni: usize| -> Vec<f64> {
        let r: Vec<f64> = (0..a).map(|k| raw[(ti * n + ni) * a + k] as f64).collect();
        let m = lse(&r);
        r.iter().map(|v| v - m).collect()
    };
    // Without the softmax the kernel takes its input as log-probabilities: give it real ones.
    let input: Vec<f32> = if c.softmax {
        raw.clone()
    } else {
        let mut v = vec![0f32; t * n * a];
        for ti in 0..t {
            for ni in 0..n {
                for (k, x) in row(ti, ni).iter().enumerate() {
                    v[(ti * n + ni) * a + k] = if c.half { round_half(*x as f32) } else { *x as f32 };
                }
            }
        }
        v
    };
    let pd = tensor(dt, &[t, n, a]);
    let ga = a + c.grad_pad;
    let gd = if c.grad_pad == 0 { pd } else { strided(dt, &[t, n, a], &[n * ga, ga, 1]) };
    let flat: Vec<c_int> = c.labels.iter().flatten().map(|&l| l as c_int).collect();
    let lens: Vec<c_int> = c.labels.iter().map(|l| l.len() as c_int).collect();
    let d = ctc_desc(c.blank, c.softmax);
    let mut ws_size = 0;
    let algo = miopenCTCLossAlgo_t::MIOPEN_CTC_LOSS_ALGO_DETERMINISTIC;
    ok(unsafe {
        miopenGetCTCLossWorkspaceSize(
            h,
            pd,
            gd,
            flat.as_ptr(),
            lens.as_ptr(),
            c.input_lengths.as_ptr(),
            algo,
            d,
            &mut ws_size,
        )
    });
    let max_l = lens.iter().copied().max().unwrap_or(0) as usize;
    let s = 2 * max_l + 1;
    assert_eq!(ws_size, 4 * (4 * n + flat.len() + n * s) + 4 * (t * n * a + t * n * s + 2 * n * s));
    let ws = zeros::<u8>(ws_size);
    let to_dev = |v: &[f32]| if c.half { dev(&v.iter().map(|&x| num::half(x)).collect::<Vec<u16>>()) } else { dev(v) };
    let pp = to_dev(&input);
    // Filled with 0.5, which no gradient the kernel stores is: past each input length the gradient is 0, and the
    // padding past each row stays as it is.
    let gp = to_dev(&vec![0.5; t * n * ga]);
    let lossp = to_dev(&vec![0.0; n]);
    let (lp_, llp, ilp) = if c.device_labels {
        (dev(&flat) as *const c_int, dev(&lens) as *const c_int, dev(&c.input_lengths) as *const c_int)
    } else {
        (flat.as_ptr(), lens.as_ptr(), c.input_lengths.as_ptr())
    };
    ok(unsafe { miopenCTCLoss(h, pd, pp, lp_, llp, ilp, lossp, gd, gp, algo, d, ws, ws_size) });
    let back = |p: *mut c_void, len: usize| -> Vec<f32> {
        if c.half { host::<u16>(p, len).iter().map(|&b| ocml::h2f(b)).collect() } else { host::<f32>(p, len) }
    };
    let (losses, all) = (back(lossp, n), back(gp, t * n * ga));
    assert!(all.chunks(ga).all(|r| r[a..].iter().all(|&x| x == 0.5)), "the gradient's padding written");
    let grads: Vec<f32> = all.chunks(ga).flat_map(|r| r[..a].to_vec()).collect();
    // The log-probabilities the kernel read (the softmax's output in the workspace) and its forward variables.
    let elem = if c.half { 2 } else { 4 };
    let ws_host: Vec<u8> = peek(ws, ws_size);
    let ws_val = |i: usize| -> f32 {
        let b = &ws_host[i * elem..][..elem];
        if c.half { ocml::h2f(u16::from_ne_bytes([b[0], b[1]])) } else { f32::from_ne_bytes([b[0], b[1], b[2], b[3]]) }
    };
    let problog = (4 * n + flat.len() + n * s) * if c.half { 2 } else { 1 };
    let alpha_at = problog + a * n * t;
    let read: Vec<f32> = if c.softmax {
        (0..t * n * a).map(|i| ws_val(problog + i)).collect()
    } else if c.half {
        input.iter().map(|&x| ocml::h2f(num::half(x))).collect()
    } else {
        input.clone()
    };
    let m = Arith::new(c.half);
    let bits = |v: f32| v.to_bits();
    for ni in 0..n {
        let il = c.input_lengths[ni] as usize;
        let (alpha, loss, grad) = ctc_port(&m, &read, (n, a), ni, &c.labels[ni], il, c.blank as usize, c.softmax);
        for (i, &want) in alpha.iter().enumerate() {
            assert_eq!(bits(ws_val(alpha_at + ni * t * s + i)), bits(want), "alpha {ni} [{i}]");
        }
        assert_eq!(bits(losses[ni]), bits(loss), "loss {ni}: {} vs {loss}", losses[ni]);
        for ti in 0..il {
            for k in 0..a {
                let g = grads[(ti * n + ni) * a + k];
                let want = &grad[ti][k];
                assert!(want.iter().any(|&w| bits(w) == bits(g)), "grad t {ti} n {ni} a {k}: {g} not in {want:?}");
            }
        }
    }
    // The f64 reference: half carries the log-space sums (magnitudes past 16, steps of 1/64) in half.
    let tol = if c.half { 8e-2 } else { 2e-4 };
    for ni in 0..n {
        let il = c.input_lengths[ni] as usize;
        let lp: Vec<Vec<f64>> = (0..il).map(|ti| row(ti, ni)).collect();
        let (loss, grad) = ctc_ref(&lp, &c.labels[ni], c.blank as usize, c.softmax);
        let lt = if c.half { tol * 4.0 } else { tol };
        assert!(
            ((losses[ni] as f64 - loss) / loss.abs().max(1.0)).abs() < lt as f64,
            "loss {ni}: {} vs {loss}",
            losses[ni]
        );
        for ti in 0..t {
            for k in 0..a {
                let g = grads[(ti * n + ni) * a + k];
                let want = if ti < il { grad[ti][k] as f32 } else { 0.0 };
                assert!((g - want).abs() <= tol * want.abs().max(1.0), "grad t {ti} n {ni} a {k}: {g} vs {want}");
            }
        }
    }
    if c.device_labels {
        for p in [lp_, llp, ilp] {
            free(p as *mut c_void);
        }
    }
    ok(unsafe { miopenDestroyCTCLossDescriptor(d) });
    for p in [pp, ws] {
        free(p);
    }
}

fn labels(n: usize, a: usize, blank: usize, seed: u32) -> Vec<Vec<usize>> {
    let r = num::xorshift(n * 8, seed);
    (0..n)
        .map(|i| {
            let len = 1 + r[i * 8] as usize % 4;
            (0..len)
                .map(|j| {
                    let v = r[i * 8 + 1 + j] as usize % (a - 1);
                    if v >= blank { v + 1 } else { v }
                })
                .collect()
        })
        .collect()
}

/// Float and half, with and without the softmax, blank 0 and another, host and device label arrays, repeated
/// labels, input lengths short of the time steps.
#[test]
fn ctc_loss() {
    let Some(h) = handle() else { return };
    let mut l = labels(4, 6, 0, 3);
    l[1] = vec![2, 2, 3];
    for (blank, softmax, half, device_labels) in [
        (0, true, false, false),
        (3, false, false, false),
        (0, true, true, false),
        (5, false, true, true),
        (2, true, false, true),
    ] {
        let mut l = if blank == 0 { l.clone() } else { labels(4, 6, blank as usize, 9) };
        if blank == 0 {
            l[2] = vec![1, 1];
        }
        let c = CtcCase {
            t: 12,
            n: 4,
            a: 6,
            blank,
            softmax,
            half,
            device_labels,
            labels: l,
            input_lengths: vec![12, 9, 7, 12],
            grad_pad: 0,
        };
        ctc_run(h, &c);
    }
}

/// Empty label sequences (one input step and several), a sequence of no input steps, beside non-empty ones; float
/// and half, with and without the softmax; and a strided gradient (rows of A + 3) with the float path's atomic
/// accumulation. MIOpen 7.2.4's kernel reads and writes far outside its buffers for an empty label sequence (the
/// position before the first, as an unsigned index), takes the previous step's variable into an empty sequence's
/// loss, leaves no-input losses and the gradient past each input length unwritten, and accumulates a strided
/// gradient at the probabilities' (packed) strides.
#[test]
fn ctc_loss_edges() {
    let Some(h) = handle() else { return };
    // Labels other than every blank used (0, 1, 5).
    let l: Vec<Vec<usize>> = vec![vec![], vec![2, 3], vec![], vec![], vec![4]];
    for (blank, softmax, half, grad_pad) in
        [(0, true, false, 0), (1, false, false, 0), (0, true, true, 0), (5, false, true, 0), (0, true, false, 3)]
    {
        let c = CtcCase {
            t: 10,
            n: 5,
            a: 6,
            blank,
            softmax,
            half,
            device_labels: false,
            labels: l.clone(),
            input_lengths: vec![1, 7, 10, 0, 5],
            grad_pad,
        };
        ctc_run(h, &c);
    }
    // All sequences empty: the workspace's label rows are one position each.
    let c = CtcCase {
        t: 4,
        n: 2,
        a: 3,
        blank: 0,
        softmax: true,
        half: false,
        device_labels: false,
        labels: vec![vec![], vec![]],
        input_lengths: vec![4, 2],
        grad_pad: 0,
    };
    ctc_run(h, &c);
    // Strided gradient with the earlier problems' labels.
    let c = CtcCase {
        t: 12,
        n: 4,
        a: 6,
        blank: 2,
        softmax: false,
        half: false,
        device_labels: false,
        labels: labels(4, 6, 2, 9),
        input_lengths: vec![12, 9, 7, 12],
        grad_pad: 5,
    };
    ctc_run(h, &c);
}

/// 300 sequences: 64 threads per sequence, 256 blocks each taking several.
#[test]
fn ctc_loss_large_batch() {
    let Some(h) = handle() else { return };
    let n = 300;
    let input_lengths = (0..n).map(|i| 8 + (i % 5) as i32).collect();
    let c = CtcCase {
        t: 12,
        n,
        a: 7,
        blank: 0,
        softmax: true,
        half: false,
        device_labels: false,
        labels: labels(n, 7, 0, 4),
        input_lengths,
        grad_pad: 0,
    };
    ctc_run(h, &c);
}

/// MIOpen's refusals: BadParm when sizing the workspace, UnknownError in the loss (its `MIOPEN_THROW` without a
/// status), NotImplemented for bfloat16.
#[test]
fn ctc_refusals() {
    let Some(h) = handle() else { return };
    let pd = tensor(miopenFloat, &[5, 2, 4]);
    let d = ctc_desc(0, true);
    let algo = miopenCTCLossAlgo_t::MIOPEN_CTC_LOSS_ALGO_DETERMINISTIC;
    let ws = zeros::<u8>(4096);
    let (pp, gp, lossp) = (zeros::<f32>(40), zeros::<f32>(40), zeros::<f32>(2));
    let cases: [(&[c_int], &[c_int], &[c_int]); 4] = [
        (&[1, 4], &[1, 1], &[5, 5]),    // a label past the classes
        (&[1, -1], &[1, 1], &[5, 5]),   // a negative label (MIOpen takes it)
        (&[1, 1, 2], &[2, 1], &[2, 5]), // a label sequence with its repeat longer than its input
        (&[1, 2], &[1, 1], &[6, 5]),    // an input past the time steps
    ];
    for (lab, ll, il) in cases {
        let mut size = 0;
        let s = unsafe {
            miopenGetCTCLossWorkspaceSize(h, pd, pd, lab.as_ptr(), ll.as_ptr(), il.as_ptr(), algo, d, &mut size)
        };
        assert_eq!(s, miopenStatusBadParm);
        let s = unsafe {
            miopenCTCLoss(h, pd, pp, lab.as_ptr(), ll.as_ptr(), il.as_ptr(), lossp, pd, gp, algo, d, ws, 4096)
        };
        assert_eq!(s, miopenStatusUnknownError);
    }
    let bd = tensor(miopenBFloat16, &[5, 2, 4]);
    let (lab, ll, il) = ([1 as c_int, 2], [1 as c_int, 1], [5 as c_int, 5]);
    let s =
        unsafe { miopenCTCLoss(h, bd, pp, lab.as_ptr(), ll.as_ptr(), il.as_ptr(), lossp, bd, gp, algo, d, ws, 4096) };
    assert_eq!(s, miopenStatusNotImplemented);
    ok(unsafe { miopenDestroyCTCLossDescriptor(d) });
    for p in [ws, pp, gp, lossp] {
        free(p);
    }
}
