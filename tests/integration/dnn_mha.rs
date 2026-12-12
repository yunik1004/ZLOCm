//! zlocm-dnn (`mha`): MIOpen's multi-head attention descriptor, and its forward and backward problems run through
//! the crate's hidden test hooks (`mha_workspace_c`, `mha_run_c`; the find-2.0 API calls the same code), against a
//! CPU reference of MIOpen's kernels: float and fp8, row lengths within one wavefront, one block and past it, bias,
//! causal mask, dropout with MIOpen's random numbers (rocRAND's XORWOW, checked against rocRAND's own draws), the
//! fp8 backward with MIOpen's quantization, and the backward against finite differences of the forward. Returns early, passing, without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::miopenTensorArgumentId_t::*;
use zlocm_dnn::*;

// --- CPU reference ------------------------------------------------------------------------------------------------

/// rocRAND's XORWOW (`rocrand_device::xorwow_engine`).
#[derive(Clone, Copy)]
struct Xorwow {
    d: u32,
    x: [u32; 5],
}

/// One step of XORWOW's xorshift part, linear over GF(2) on the 160-bit vector `v`.
fn xorshift_step(v: [u32; 5]) -> [u32; 5] {
    let t = v[0] ^ (v[0] >> 2);
    [v[1], v[2], v[3], v[4], (v[4] ^ (v[4] << 4)) ^ (t ^ (t << 1))]
}

/// A 160 x 160 matrix over GF(2): row `b` is the image of unit vector `b`.
type Matrix = [[u32; 5]; 160];

fn apply(m: &Matrix, v: [u32; 5]) -> [u32; 5] {
    let mut r = [0u32; 5];
    for (b, row) in m.iter().enumerate() {
        if v[b / 32] >> (b % 32) & 1 != 0 {
            for k in 0..5 {
                r[k] ^= row[k];
            }
        }
    }
    r
}

/// The matrix of `n` xorshift steps, by squaring.
fn jump(mut n: u64) -> Matrix {
    let unit = |b: usize| {
        let mut v = [0u32; 5];
        v[b / 32] = 1 << (b % 32);
        v
    };
    let mut acc: Matrix = std::array::from_fn(unit);
    let mut pw: Matrix = std::array::from_fn(|b| xorshift_step(unit(b)));
    while n != 0 {
        if n & 1 != 0 {
            acc = std::array::from_fn(|b| apply(&pw, acc[b]));
        }
        pw = std::array::from_fn(|b| apply(&pw, pw[b]));
        n >>= 1;
    }
    acc
}

impl Xorwow {
    /// `rocrand_init(seed, 0, offset)`, `m` being `jump(offset)`.
    fn new(seed: u64, offset: u64, m: &Matrix) -> Self {
        let mut r = Xorwow { d: 6615241, x: [123456789, 362436069, 521288629, 88675123, 5783321] };
        let s0 = (seed as u32) ^ 0x2c7f967f;
        let s1 = ((seed >> 32) as u32) ^ 0xa03697cb;
        let t0 = 1228688033u32.wrapping_mul(s0);
        let t1 = 2073658381u32.wrapping_mul(s1);
        r.x[0] = r.x[0].wrapping_add(t0);
        r.x[1] ^= t0;
        r.x[2] = r.x[2].wrapping_add(t1);
        r.x[3] ^= t1;
        r.x[4] = r.x[4].wrapping_add(t0);
        r.d = r.d.wrapping_add(t1).wrapping_add(t0);
        r.x = apply(m, r.x);
        r.d = r.d.wrapping_add((offset as u32).wrapping_mul(362437));
        r
    }

    fn next(&mut self) -> u32 {
        self.x = xorshift_step(self.x);
        self.d = self.d.wrapping_add(362437);
        self.d.wrapping_add(self.x[4])
    }

    fn uniform(&mut self) -> f32 {
        uniform(self.next())
    }
}

/// MIOpen's `prng::uniform_distribution` (rocRAND's): (0, 1].
fn uniform(v: u32) -> f32 {
    2.3283064e-10f32 + (v as f32) * 2.3283064e-10f32
}

/// MIOpen's MHA generators, from rocRAND itself: `(seed, idx, offset, draws)`, the first draws of
/// `rocrand_init(prng::hash(seed + idx), 0, offset, &state)` followed by `rocrand(&state)`, as MIOpen's
/// MIOpenSoftmaxAttn.cpp seeds thread `idx`. Produced by a host build of rocRAND 7.2.4's own `rocrand_xorwow.h`
/// (and its precomputed skip-ahead tables, `rocrand_xorwow_precomputed.h`), with MIOpen's `prng::hash` from its
/// `miopen_rocrand.hpp`; each also checked against NVIDIA's XORWOW (`curand_kernel.h`'s `skipahead` and `curand`
/// on the same seeded state), which agrees. The idx values are threads the dropout tests below use (row * 256 +
/// lane for rows of 300 scores); the offsets reach the top of 64 bits.
#[rustfmt::skip]
const ROCRAND: &[(u64, u64, u64, [u32; 4])] = &[
    (0xaaffffffff, 0, 0x0, [0x4d0c5e56, 0x1d57b0a7, 0x47804de0, 0x3687fbf2]),
    (0xaaffffffff, 1, 0x0, [0x97c4c744, 0x748b63ad, 0xc15d019b, 0x579d74a4]),
    (0xaaffffffff, 43, 0x0, [0x57eef3f1, 0x14517c0c, 0xda540c85, 0xd6cd9195]),
    (0xaaffffffff, 255, 0x0, [0xa8c9cc8e, 0xb841364d, 0x3ec388d2, 0x006295fe]),
    (0xaaffffffff, 1797, 0x0, [0x15431a01, 0x7d061266, 0xcafa6efe, 0x992dcdbf]),
    (0xaaffffffff, 153387, 0x0, [0x1a4488b3, 0xe2be2988, 0x3ea02999, 0x73834631]),
    (0x3039, 0, 0x10000003039, [0x38ce0522, 0x47cdea21, 0x0733f141, 0x5490d95b]),
    (0x3039, 1, 0x10000003039, [0x958075b3, 0x46402cc9, 0x843daee6, 0x10eda49e]),
    (0x3039, 43, 0x10000003039, [0x4dae9f4f, 0x6c35e9ad, 0x686615b0, 0x6ea7dcc9]),
    (0x3039, 255, 0x10000003039, [0x277559ce, 0x768a89ac, 0xbfb92486, 0x6cf119a9]),
    (0x3039, 1797, 0x10000003039, [0x3e8b522d, 0x690cf3f7, 0xc6c731f9, 0xf78291de]),
    (0x3039, 153387, 0x10000003039, [0xe0dd83ea, 0x3e964b57, 0x8f496099, 0xc0ca995b]),
    (0xffffffffffffffff, 0, 0xffffffffffffffff, [0x83fe0e26, 0xff63dc43, 0x35151aab, 0x7d895bcc]),
    (0xffffffffffffffff, 1, 0xffffffffffffffff, [0x85d89864, 0xf39a36b1, 0xa02e9543, 0x71045c33]),
    (0xffffffffffffffff, 43, 0xffffffffffffffff, [0x6bb4d2ae, 0x1648ea9e, 0x1200c8cb, 0x5489aaf2]),
    (0xffffffffffffffff, 255, 0xffffffffffffffff, [0x43cc3a0a, 0x1f4015dc, 0x57e15529, 0xe06440bd]),
    (0xffffffffffffffff, 1797, 0xffffffffffffffff, [0xf18cb102, 0x095ae876, 0x70d91a87, 0x86ade051]),
    (0xffffffffffffffff, 153387, 0xffffffffffffffff, [0xca0bf70b, 0xe4d7b846, 0xf5da13f6, 0x9a3f1b79]),
    (0x3, 0, 0x8000000000000001, [0xeabc5fff, 0x67eb5a3c, 0x8585f558, 0xf5c1840c]),
    (0x3, 1, 0x8000000000000001, [0xde3a969d, 0x073d8c2a, 0x913b94d2, 0xd4befbc0]),
    (0x3, 43, 0x8000000000000001, [0xf86f02a3, 0x3a434bef, 0xf8d4db39, 0xdaed2fe9]),
    (0x3, 255, 0x8000000000000001, [0x1526864b, 0x730a7910, 0xae14a8b2, 0x7d4d084e]),
    (0x3, 1797, 0x8000000000000001, [0x22996195, 0xe1b8b56e, 0x90593a5a, 0x1166bf35]),
    (0x3, 153387, 0x8000000000000001, [0xbc73092c, 0x6eea95c1, 0xad753210, 0xacaac9bc]),
    (0x123456789abcdef, 0, 0x3e8, [0xc013398d, 0xf23eb36a, 0xf98a2b33, 0xdcd347ba]),
    (0x123456789abcdef, 1, 0x3e8, [0xe4220983, 0x1701e2f8, 0x3c7be65b, 0x15a4c8d2]),
    (0x123456789abcdef, 43, 0x3e8, [0x4798c72e, 0xa1ba2ee0, 0xbd3f3d2b, 0x63d20d31]),
    (0x123456789abcdef, 255, 0x3e8, [0xad7e9ada, 0xfcc91910, 0xdbfe0b3c, 0x7f0d9b87]),
    (0x123456789abcdef, 1797, 0x3e8, [0x1c950e80, 0x265972dc, 0xe4dc4c95, 0xff9fdc17]),
    (0x123456789abcdef, 153387, 0x3e8, [0x31fa0671, 0x2b782d3c, 0x40c62955, 0x9984dc59]),
    (0xaaffffffff, 63, 0x1, [0x7cb53b7e, 0x2daf4816, 0xdf387181, 0xf98d325a]),
    (0x3039, 1000, 0x3e8, [0xc773c886, 0x149a2e07, 0xfd9bb9db, 0x61944ec2]),
    (0xffffffffffffffff, 7, 0x100003, [0xe7cbe2ef, 0x164d3cdd, 0xd8995c70, 0x6aba8364]),
    (0x123456789abcdef, 70000, 0x10000003039, [0x42c4d450, 0x63725633, 0x36bc9c6d, 0x1340bbd8]),
    (0x2a, 5, 0xffffffffffffffff, [0xe387ac2a, 0x12eb3c9a, 0x95e5b2c6, 0xc7b6782a]),
    (0x63, 255, 0x7048860ddf79, [0xade24c6b, 0x5b49a7a1, 0x82f4c9b1, 0xea4cb748]),
];

fn hash(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

/// MIOpen's block size for rows of `x`.
fn threads(x: usize) -> usize {
    x.max(2).next_power_of_two().clamp(64, 256)
}

/// Which scores MIOpen's kernels drop: score j of row r takes draw j / T of thread r * T + j % T.
fn drops(rows: usize, s: usize, p: f32, seed: u64, offset: u64) -> Vec<bool> {
    let mut out = vec![false; rows * s];
    if p <= 0.0 {
        return out;
    }
    let t = threads(s);
    let m = jump(offset);
    for r in 0..rows {
        for lane in 0..t.min(s) {
            let mut g = Xorwow::new(hash(seed.wrapping_add(((r * t + lane) as u32) as u64)), offset, &m);
            for j in (lane..s).step_by(t) {
                out[r * s + j] = g.uniform() < p;
            }
        }
    }
    out
}

/// fp8 (E4M3) or bf8 (E5M2) FNUZ to float.
fn f8(x: u8, bf8: bool) -> f32 {
    let (wm, bias) = if bf8 { (2, 16) } else { (3, 8) };
    if x == 0 {
        return 0.0;
    }
    if x == 0x80 {
        return f32::NAN;
    }
    let sign = if x & 0x80 != 0 { -1.0 } else { 1.0 };
    let e = ((x & 0x7f) >> wm) as i32;
    let m = (x & ((1 << wm) - 1)) as f32 / (1 << wm) as f32;
    sign * if e == 0 { m * 2f32.powi(1 - bias) } else { (1.0 + m) * 2f32.powi(e - bias) }
}

/// MIOpen's float to 8-bit float conversion as its kernels' `static_cast` does it (`hip_f8_impl.hpp`'s
/// `cast_to_f8<wm, we, float, negative_zero_nan = true, clip = true>`, round to nearest even): E4M3 FNUZ (`bf8`
/// false) or E5M2 FNUZ, saturating at the largest finite value, infinities and NaN to 0x80.
fn to_f8(v: f32, bf8: bool) -> u8 {
    let (wm, we): (i32, i32) = if bf8 { (2, 5) } else { (3, 4) };
    let mfmt = 23;
    let x = v.to_bits();
    let mut mantissa = x & 0x7f_ffff;
    let exponent = ((x >> 23) & 0xff) as i32;
    let sign = x >> 31;
    if x & 0x7f80_0000 == 0x7f80_0000 {
        return 0x80;
    }
    if x == 0 {
        return 0;
    }
    let f8_bias = (1 << (we - 1)) - 1 + 1;
    let f8_denormal_act_exponent = 1 - f8_bias;
    let (act_exponent, exponent_diff) = if exponent == 0 {
        let act = exponent - 127 + 1;
        (act, f8_denormal_act_exponent - act)
    } else {
        let act = exponent - 127;
        mantissa += 1 << mfmt;
        (act, if act <= f8_denormal_act_exponent { f8_denormal_act_exponent - act } else { 0 })
    };
    let midpoint = exponent_diff <= wm && {
        let sh = mfmt - wm + exponent_diff;
        mantissa & ((1u32 << sh) - 1) == 1u32 << (sh - 1)
    };
    if exponent_diff > 0 {
        mantissa = if exponent_diff < 32 { mantissa >> exponent_diff } else { 0 };
    } else if exponent_diff == -1 {
        mantissa <<= 1;
    }
    let implicit_one = mantissa & (1 << mfmt) != 0;
    let mut f8_exponent = act_exponent + exponent_diff + f8_bias - if implicit_one { 0 } else { 1 };
    let drop_mask = (1u32 << (mfmt - wm)) - 1;
    let odd = mantissa & (1 << (mfmt - wm)) != 0;
    mantissa = mantissa.wrapping_add(
        (if midpoint { if odd { mantissa } else { mantissa.wrapping_sub(1) } } else { mantissa }) & drop_mask,
    );
    if f8_exponent == 0 {
        if mantissa & (1 << mfmt) != 0 {
            f8_exponent = 1;
        }
    } else if mantissa & (1 << (mfmt + 1)) != 0 {
        mantissa >>= 1;
        f8_exponent += 1;
    }
    mantissa >>= mfmt - wm;
    let max_exp = (1 << we) - 1;
    if f8_exponent > max_exp {
        mantissa = (1 << wm) - 1;
        f8_exponent = max_exp;
    }
    if f8_exponent == 0 && mantissa == 0 {
        return 0;
    }
    mantissa &= (1 << wm) - 1;
    ((sign << 7) | ((f8_exponent as u32) << wm) | mantissa) as u8
}

/// `v` rounded to the 8-bit float as MIOpen's kernels store it.
fn q8(v: f32, bf8: bool) -> f32 {
    f8(to_f8(v, bf8), bf8)
}

/// The forward's inputs: [N, H, S, D] Q, K, V (as float), the bias, the scales.
struct Problem {
    n: usize,
    h: usize,
    s: usize,
    d: usize,
    scale: f32,
    q: Vec<f32>,
    k: Vec<f32>,
    v: Vec<f32>,
    bias: Option<Vec<f32>>,
    causal: bool,
    dropout: f32,
    seed: u64,
    offset: u64,
    /// descale Q, K, V, S, scale S, O.
    sc: [f32; 6],
}

struct Forward {
    o: Vec<f32>,
    m: Vec<f32>,
    z: Vec<f32>,
    amax_s: f32,
    amax_o: f32,
}

impl Problem {
    fn rows(&self) -> usize {
        self.n * self.h * self.s
    }

    /// MIOpen's forward in f64, the softmax output rounded by `round` (the element type's).
    fn forward(&self, round: &dyn Fn(f32) -> f32) -> Forward {
        let (s, d) = (self.s, self.d);
        let drop = drops(self.rows(), s, self.dropout, self.seed, self.offset);
        let [dq, dk, dv, ds, ss, so] = self.sc;
        let mut f = Forward { o: vec![0.0; self.rows() * d], m: vec![], z: vec![], amax_s: 0.0, amax_o: 0.0 };
        for b in 0..self.n * self.h {
            let base = b * s * d;
            for i in 0..s {
                let row = b * s + i;
                let last = if self.causal { i } else { s - 1 };
                let vals: Vec<f64> = (0..=last)
                    .map(|j| {
                        let qk: f64 =
                            (0..d).map(|x| self.q[base + i * d + x] as f64 * self.k[base + j * d + x] as f64).sum();
                        let mut v = qk * self.scale as f64 * dq as f64 * dk as f64;
                        if let Some(bias) = &self.bias {
                            v -= bias[row * s + j] as f64;
                        }
                        v
                    })
                    .collect();
                let mx = vals.iter().cloned().fold(f64::MIN, f64::max);
                let zinv = 1.0 / vals.iter().map(|v| (v - mx).exp()).sum::<f64>();
                f.m.push(mx as f32);
                f.z.push(zinv as f32);
                let mut out = vec![0f64; d];
                for (j, v) in vals.iter().enumerate() {
                    let p = (v - mx).exp() * zinv;
                    f.amax_s = f.amax_s.max(p as f32);
                    if drop[row * s + j] {
                        continue;
                    }
                    let sv = round((p * ss as f64 / (1.0 - self.dropout as f64)) as f32) as f64;
                    for x in 0..d {
                        out[x] += sv * self.v[base + j * d + x] as f64;
                    }
                }
                for x in 0..d {
                    let r = out[x] * ds as f64 * dv as f64;
                    f.amax_o = f.amax_o.max(r.abs() as f32);
                    f.o[row * d + x] = (r * so as f64) as f32;
                }
            }
        }
        f
    }
}

/// MIOpen's backward: dQ, dK, dV unscaled (descale/scale inputs 1), amax dS, from O, dO, M, ZInv.
fn backward(p: &Problem, o: &[f32], d_o: &[f32], m: &[f32], z: &[f32]) -> (Vec<f32>, Vec<f32>, Vec<f32>, f32) {
    let (s, d) = (p.s, p.d);
    let drop = drops(p.rows(), s, p.dropout, p.seed, p.offset);
    let keep = 1.0 - p.dropout as f64;
    let (mut dq, mut dk, mut dv) = (vec![0f64; o.len()], vec![0f64; o.len()], vec![0f64; o.len()]);
    let mut amax = 0f32;
    for b in 0..p.n * p.h {
        let base = b * s * d;
        for i in 0..s {
            let row = b * s + i;
            let dot: f64 = (0..d).map(|x| d_o[row * d + x] as f64 * o[row * d + x] as f64).sum::<f64>() * keep;
            for j in 0..s {
                let qk: f64 = (0..d).map(|x| p.q[base + i * d + x] as f64 * p.k[base + j * d + x] as f64).sum();
                let pr = if drop[row * s + j] || (p.causal && j > i) {
                    0.0
                } else {
                    (qk * p.scale as f64 - m[row] as f64).exp() * z[row] as f64 / keep
                };
                let dov: f64 = (0..d).map(|x| d_o[row * d + x] as f64 * p.v[base + j * d + x] as f64).sum();
                let g = (dov * keep - dot) * p.scale as f64 * pr;
                amax = amax.max(g.abs() as f32);
                for x in 0..d {
                    dq[row * d + x] += g * p.k[base + j * d + x] as f64;
                    dk[base + j * d + x] += g * p.q[base + i * d + x] as f64;
                    dv[base + j * d + x] += pr * d_o[row * d + x] as f64;
                }
            }
        }
    }
    let f = |v: Vec<f64>| v.into_iter().map(|x| x as f32).collect();
    (f(dq), f(dk), f(dv), amax)
}

// --- running it ---------------------------------------------------------------------------------------------------

/// Device buffers and descriptors of one problem's arguments.
struct Run {
    args: Vec<(u32, miopenTensorDescriptor_t, *mut c_void)>,
    bufs: HashMap<u32, *mut c_void>,
}

impl Run {
    fn new() -> Self {
        Run { args: vec![], bufs: HashMap::new() }
    }

    fn add(&mut self, id: u32, t: miopenDataType_t::Type, lens: &[usize], p: *mut c_void) {
        self.args.push((id, tensor(t, lens), p));
        self.bufs.insert(id, p);
    }

    fn f32(&mut self, id: u32, lens: &[usize], v: &[f32]) {
        self.add(id, miopenDataType_t::miopenFloat, lens, dev(v));
    }

    fn scalar(&mut self, id: u32, v: f32) {
        self.f32(id, &[1, 1, 1, 1], &[v]);
    }

    fn get(&self, id: u32, n: usize) -> Vec<f32> {
        peek::<f32>(self.bufs[&id], n)
    }

    fn run(&self, h: miopenHandle_t, desc: miopenMhaDescriptor_t, backward: bool) {
        let ws = mha_workspace_c(backward, &self.args).expect("workspace");
        let p = zeros::<u8>(ws);
        ok(mha_run_c(h, desc, backward, &self.args, p, ws));
        free(p);
    }

    fn free(self) {
        for (_, d, p) in self.args {
            unsafe { miopenDestroyTensorDescriptor(d) };
            if !d.is_null() {
                free(p);
            }
        }
    }
}

/// The element type's tensors' data: float, or fp8 bytes.
fn elems(v: &[f32], fp8: bool) -> (*mut c_void, miopenDataType_t::Type) {
    if fp8 {
        (dev(&v.iter().map(|&x| to_f8(x, false)).collect::<Vec<u8>>()), miopenDataType_t::miopenFloat8_fnuz)
    } else {
        (dev(v), miopenDataType_t::miopenFloat)
    }
}

fn forward_run(p: &Problem, fp8: bool, mask: &u32) -> Run {
    let shape = [p.n, p.h, p.s, p.d];
    let stats = [p.n, p.h, p.s, 1];
    let mut r = Run::new();
    for (id, v) in [(miopenTensorMhaQ, &p.q), (miopenTensorMhaK, &p.k), (miopenTensorMhaV, &p.v)] {
        let (b, t) = elems(v, fp8);
        r.add(id, t, &shape, b);
    }
    let ids = [
        miopenTensorMhaDescaleQ,
        miopenTensorMhaDescaleK,
        miopenTensorMhaDescaleV,
        miopenTensorMhaDescaleS,
        miopenTensorMhaScaleS,
        miopenTensorMhaScaleO,
    ];
    for (id, v) in ids.into_iter().zip(p.sc) {
        r.scalar(id, v);
    }
    r.scalar(miopenTensorMhaDropoutProbability, p.dropout);
    for (id, v) in [(miopenTensorMhaDropoutSeed, p.seed), (miopenTensorMhaDropoutOffset, p.offset)] {
        r.add(id, miopenDataType_t::miopenInt64, &[1, 1, 1, 1], dev(&[v]));
    }
    let (o, t) = elems(&vec![0.0; p.rows() * p.d], fp8);
    r.add(miopenTensorMhaO, t, &shape, o);
    r.scalar(miopenTensorMhaAmaxO, 0.0);
    r.scalar(miopenTensorMhaAmaxS, 0.0);
    r.f32(miopenTensorMhaM, &stats, &vec![0.0; p.rows()]);
    r.f32(miopenTensorMhaZInv, &stats, &vec![0.0; p.rows()]);
    if let Some(b) = &p.bias {
        r.f32(miopenTensorMhaBias, &[p.n, p.h, p.s, p.s], b);
    }
    r.args.push((miopenTensorMhaMask, null_mut(), (mask as *const u32).cast_mut().cast()));
    r
}

fn problem(n: usize, h: usize, s: usize, d: usize, seed: u32) -> Problem {
    let len = n * h * s * d;
    Problem {
        n,
        h,
        s,
        d,
        scale: 1.0 / (d as f32).sqrt(),
        q: data(len, seed),
        k: data(len, seed + 1),
        v: data(len, seed + 2),
        bias: None,
        causal: false,
        dropout: 0.0,
        seed: 0xAAFFFFFFFF,
        offset: 1,
        sc: [1.0; 6],
    }
}

fn mha_desc(scale: f32) -> miopenMhaDescriptor_t {
    let mut d = null_mut();
    ok(unsafe { miopenCreateMhaDescriptor(&mut d) });
    ok(unsafe { miopenSetMhaDescriptor(d, scale) });
    d
}

fn check_forward(h: miopenHandle_t, p: &Problem) -> Forward {
    let mask = if p.causal { miopenMhaMask_t::miopenMhaMaskCausal } else { miopenMhaMask_t::miopenMhaMaskNone };
    let r = forward_run(p, false, &mask);
    r.run(h, mha_desc(p.scale), false);
    let want = p.forward(&|x| x);
    let (rows, d) = (p.rows(), p.d);
    close(&r.get(miopenTensorMhaO, rows * d), &want.o, 1e-4);
    close(&r.get(miopenTensorMhaM, rows), &want.m, 1e-4);
    close(&r.get(miopenTensorMhaZInv, rows), &want.z, 1e-4);
    close(&r.get(miopenTensorMhaAmaxS, 1), &[want.amax_s], 1e-5);
    close(&r.get(miopenTensorMhaAmaxO, 1), &[want.amax_o], 1e-4);
    r.free();
    want
}

#[test]
fn descriptor() {
    let mut d = null_mut();
    ok(unsafe { miopenCreateMhaDescriptor(&mut d) });
    let mut s = 0.0;
    ok(unsafe { miopenGetMhaDescriptor(d, &mut s) });
    assert_eq!(s, 1.0);
    ok(unsafe { miopenSetMhaDescriptor(d, 0.125) });
    ok(unsafe { miopenGetMhaDescriptor(d, &mut s) });
    assert_eq!(s, 0.125);
    assert_eq!(unsafe { miopenGetMhaDescriptor(d, null_mut()) }, 3);
    assert_eq!(unsafe { miopenSetMhaDescriptor(null_mut(), 1.0) }, 3);
    assert_eq!(unsafe { miopenCreateMhaDescriptor(null_mut()) }, 3);
}

/// Rows within a wavefront, one block, and past it (several scores a thread); bias; causal.
#[test]
fn forward_f32() {
    let Some(h) = handle() else { return };
    for (n, hh, s, d) in [(2, 3, 8, 8), (1, 2, 5, 4), (1, 1, 1, 1), (2, 1, 67, 4), (1, 2, 270, 5), (1, 1, 64, 128)] {
        check_forward(h, &problem(n, hh, s, d, (s * d) as u32));
    }
    let mut p = problem(2, 2, 70, 6, 9);
    p.bias = Some(data(2 * 2 * 70 * 70, 10));
    p.sc = [0.5, 2.0, 1.5, 0.75, 1.25, 0.5];
    check_forward(h, &p);
    p.causal = true;
    p.bias = None;
    check_forward(h, &p);
    ok(unsafe { miopenDestroy(h) });
}

/// Dropout drops what MIOpen's generator says, with offsets the skip-ahead matrix covers in several bits.
#[test]
fn forward_dropout() {
    let Some(h) = handle() else { return };
    for (s, p_drop, offset) in [(32, 0.8, 1), (64, 0.5, 5), (128, 0.3, 1000), (300, 0.2, 77), (8, 0.5, (1 << 20) + 3)] {
        let mut p = problem(2, 2, s, 4, s as u32);
        p.dropout = p_drop;
        p.offset = offset;
        if s == 8 {
            (p.n, p.h) = (1, 1);
            p.q.truncate(s * 4);
            p.k.truncate(s * 4);
            p.v.truncate(s * 4);
        }
        check_forward(h, &p);
        let dropped = drops(p.rows(), s, p_drop, p.seed, offset).iter().filter(|&&x| x).count() as f32;
        let frac = dropped / (p.rows() * s) as f32;
        assert!((frac - p_drop).abs() < 0.1, "dropped {frac} of {p_drop}");
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The CPU generator against rocRAND's own draws (`ROCRAND`), and the 8-bit conversion against every code.
#[test]
fn reference_generators() {
    for &(seed, idx, offset, want) in ROCRAND {
        let mut g = Xorwow::new(hash(seed.wrapping_add(idx)), offset, &jump(offset));
        let got: [u32; 4] = std::array::from_fn(|_| g.next());
        assert_eq!(got, want, "seed {seed:#x} idx {idx} offset {offset:#x}");
    }
    for bf8 in [false, true] {
        for b in (0..=255u8).filter(|&b| b != 0x80) {
            assert_eq!(to_f8(f8(b, bf8), bf8), b, "code {b:#x}");
        }
        let max = if bf8 { 57344.0 } else { 240.0 };
        assert_eq!(q8(1e9, bf8), max);
        assert_eq!(q8(-1e9, bf8), -max);
        assert_eq!(to_f8(f32::INFINITY, bf8), 0x80);
    }
    // Ties to even: 1 + 1/16 lies between 1 and 1 + 1/8 in E4M3.
    assert_eq!(q8(1.0625, false), 1.0);
    assert_eq!(q8(1.1875, false), 1.25);
}

/// The GPU's dropout decisions against rocRAND's draws directly: with Q = K = 0 every score's probability is
/// 1 / S, V the identity makes O the dropped softmax, so O is 0 exactly where MIOpen drops. Thread idx of rows of
/// 300 scores (blocks of 256) uses its first draw for score idx % 256 of row idx / 256 and its second for score
/// idx % 256 + 256; at offsets up to 2^64 - 1. Every other score against the CPU generator.
#[test]
fn dropout_rocrand() {
    let Some(h) = handle() else { return };
    let (s, p_drop) = (300, 0.37f32);
    let mut cases: Vec<(u64, u64)> = ROCRAND.iter().map(|c| (c.0, c.2)).collect();
    cases.dedup();
    for (seed, offset) in cases.into_iter().take(5) {
        let mut p = problem(1, 2, s, s, 1);
        p.q = vec![0.0; 2 * s * s];
        p.k = p.q.clone();
        p.v = (0..2 * s * s).map(|i| if i % s == (i / s) % s { 1.0 } else { 0.0 }).collect();
        (p.dropout, p.seed, p.offset) = (p_drop, seed, offset);
        let r = forward_run(&p, false, &0);
        r.run(h, mha_desc(1.0), false);
        let o = r.get(miopenTensorMhaO, p.rows() * s);
        let kept = 1.0 / s as f32 / (1.0 - p_drop);
        let mut direct = 0;
        for &(_, idx, _, draws) in ROCRAND.iter().filter(|c| (c.0, c.2) == (seed, offset)) {
            let (row, lane) = (idx as usize / 256, idx as usize % 256);
            for (k, &v) in draws.iter().enumerate().take_while(|&(k, _)| lane + k * 256 < s) {
                let got = o[row * s + lane + k * 256];
                let want = if uniform(v) < p_drop { 0.0 } else { kept };
                assert!((got - want).abs() <= 1e-6, "seed {seed:#x} offset {offset:#x} idx {idx} draw {k}: {got}");
                direct += 1;
            }
        }
        assert!(direct >= 6);
        let drop = drops(p.rows(), s, p_drop, seed, offset);
        for (i, &d) in drop.iter().enumerate() {
            assert_eq!(o[i] == 0.0, d, "seed {seed:#x} offset {offset:#x} score {i}");
        }
        r.free();
    }
    ok(unsafe { miopenDestroy(h) });
}

/// fp8 tensors: inputs and output in E4M3 FNUZ, the softmax output rounded to it too.
#[test]
fn forward_fp8() {
    let Some(h) = handle() else { return };
    let mut p = problem(2, 2, 40, 8, 3);
    for v in [&mut p.q, &mut p.k, &mut p.v] {
        for x in v.iter_mut() {
            *x = f8(to_f8(*x * 4.0, false), false);
        }
    }
    p.sc = [0.25, 0.25, 0.25, 1.0 / 128.0, 128.0, 16.0];
    let r = forward_run(&p, true, &0);
    r.run(h, mha_desc(p.scale), false);
    let want = p.forward(&|x| f8(to_f8(x, false), false));
    let got: Vec<f32> = peek::<u8>(r.bufs[&miopenTensorMhaO], p.rows() * p.d).iter().map(|&b| f8(b, false)).collect();
    // One fp8 step (1/8 relative) for the output rounding, half one for the inputs' products.
    let want_o: Vec<f32> = want.o.iter().map(|&x| f8(to_f8(x, false), false)).collect();
    close(&got, &want_o, 0.2);
    close(&r.get(miopenTensorMhaM, p.rows()), &want.m, 1e-4);
    close(&r.get(miopenTensorMhaAmaxS, 1), &[want.amax_s], 1e-5);
    close(&r.get(miopenTensorMhaAmaxO, 1), &[want.amax_o], 0.05);
    r.free();
    ok(unsafe { miopenDestroy(h) });
}

fn backward_run(p: &Problem, f: &Forward, d_o: &[f32], causal: &u32) -> Run {
    let shape = [p.n, p.h, p.s, p.d];
    let stats = [p.n, p.h, p.s, 1];
    let mut r = Run::new();
    r.f32(miopenTensorMhaQ, &shape, &p.q);
    r.f32(miopenTensorMhaK, &shape, &p.k);
    r.f32(miopenTensorMhaV, &shape, &p.v);
    r.f32(miopenTensorMhaO, &shape, &f.o);
    r.f32(miopenTensorMhaDO, &shape, d_o);
    r.f32(miopenTensorMhaM, &stats, &f.m);
    r.f32(miopenTensorMhaZInv, &stats, &f.z);
    for id in [
        miopenTensorMhaDescaleK,
        miopenTensorMhaDescaleQ,
        miopenTensorMhaDescaleV,
        miopenTensorMhaDescaleS,
        miopenTensorMhaDescaleO,
        miopenTensorMhaDescaleDO,
        miopenTensorMhaDescaleDS,
        miopenTensorMhaScaleS,
        miopenTensorMhaScaleDS,
        miopenTensorMhaScaleDQ,
        miopenTensorMhaScaleDK,
        miopenTensorMhaScaleDV,
    ] {
        r.scalar(id, 1.0);
    }
    r.scalar(miopenTensorMhaDropoutProbability, p.dropout);
    for (id, v) in [(miopenTensorMhaDropoutSeed, p.seed), (miopenTensorMhaDropoutOffset, p.offset)] {
        r.add(id, miopenDataType_t::miopenInt64, &[1, 1, 1, 1], dev(&[v]));
    }
    for id in [miopenTensorMhaDQ, miopenTensorMhaDK, miopenTensorMhaDV] {
        r.f32(id, &shape, &vec![0.0; p.rows() * p.d]);
    }
    for id in [miopenTensorMhaAmaxDQ, miopenTensorMhaAmaxDK, miopenTensorMhaAmaxDV, miopenTensorMhaAmaxDS] {
        r.scalar(id, 0.0);
    }
    r.args.push((miopenTensorMhaMask, null_mut(), (causal as *const u32).cast_mut().cast()));
    r
}

/// Backward against MIOpen's formulas, and without dropout against finite differences of the forward.
#[test]
fn backward_f32() {
    let Some(h) = handle() else { return };
    for (s, d, dropout, causal) in
        [(6, 3, 0.0, false), (70, 5, 0.0, true), (20, 4, 0.0, false), (64, 8, 0.5, false), (300, 3, 0.2, true)]
    {
        let mut p = problem(1, 2, s, d, (s + d) as u32);
        p.dropout = dropout;
        p.causal = causal;
        let f = p.forward(&|x| x);
        let d_o = data(p.rows() * d, 99);
        let mask = u32::from(causal);
        let r = backward_run(&p, &f, &d_o, &mask);
        r.run(h, mha_desc(p.scale), true);
        let (dq, dk, dv, amax) = backward(&p, &f.o, &d_o, &f.m, &f.z);
        let n = p.rows() * d;
        close(&r.get(miopenTensorMhaDQ, n), &dq, 1e-3);
        close(&r.get(miopenTensorMhaDK, n), &dk, 1e-3);
        close(&r.get(miopenTensorMhaDV, n), &dv, 1e-3);
        close(&r.get(miopenTensorMhaAmaxDS, 1), &[amax], 1e-3);
        let amax_of = |v: &[f32]| v.iter().fold(0f32, |a, x| a.max(x.abs()));
        close(&r.get(miopenTensorMhaAmaxDQ, 1), &[amax_of(&dq)], 1e-3);
        close(&r.get(miopenTensorMhaAmaxDV, 1), &[amax_of(&dv)], 1e-3);
        if dropout == 0.0 && s <= 20 {
            // d(sum dO * O) / dQ, dK, dV by central differences.
            let loss =
                |p: &Problem| p.forward(&|x| x).o.iter().zip(&d_o).map(|(a, b)| *a as f64 * *b as f64).sum::<f64>();
            for (which, got) in [(0, &dq), (1, &dk), (2, &dv)] {
                for i in (0..n).step_by(7) {
                    let mut q = problem(1, 2, s, d, (s + d) as u32);
                    let e = 1e-3;
                    let v = |q: &mut Problem| match which {
                        0 => &mut q.q[i] as *mut f32,
                        1 => &mut q.k[i] as *mut f32,
                        _ => &mut q.v[i] as *mut f32,
                    };
                    let x = unsafe { *v(&mut q) };
                    unsafe { *v(&mut q) = x + e };
                    let up = loss(&q);
                    unsafe { *v(&mut q) = x - e };
                    let down = loss(&q);
                    let num = ((up - down) / (2.0 * e as f64)) as f32;
                    assert!(
                        (num - got[i]).abs() < 2e-2 * num.abs().max(1.0),
                        "gradient {which}[{i}]: {num} vs {}",
                        got[i]
                    );
                }
            }
        }
        r.free();
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The backward's descales and scales: descale K, Q, V, S, O, dO, dS; scale S, dS, dQ, dK, dV.
#[derive(Clone, Copy)]
struct BwdScales {
    k: f32,
    q: f32,
    v: f32,
    s: f32,
    o: f32,
    d_o: f32,
    ds: f32,
    scale_s: f32,
    scale_ds: f32,
    scale_dq: f32,
    scale_dk: f32,
    scale_dv: f32,
}

/// MIOpen's fp8 backward (MhaBackward with K, Q, V, O and the gradients E4M3 FNUZ, dO E5M2 FNUZ or float) in f64
/// over the 8-bit inputs' values, quantizing where its kernels store 8-bit floats: dS = (dO V^T * descale dO *
/// descale V * (1 - p) - rowsum(dO * O) * descale dO * descale O * (1 - p)) * scale * P stored as E4M3 after
/// `* scale dS` (amax dS of the unscaled); dQ = dS8 K and dK = dS8^T Q descaled by descale dS and descale K (Q),
/// stored as E4M3 after their scales; dV = (P * scale S, kept in float)^T dO descaled by descale S and descale dO.
/// Returns dQ, dK, dV before their final rounding, and the amaxes of dS, dQ, dK, dV.
fn backward_fp8(p: &Problem, o: &[f32], d_o: &[f32], m: &[f32], z: &[f32], c: BwdScales) -> [Vec<f64>; 4] {
    let (s, d) = (p.s, p.d);
    let drop = drops(p.rows(), s, p.dropout, p.seed, p.offset);
    let keep = 1.0 - p.dropout as f64;
    let n = p.rows() * d;
    let (mut dsxk, mut dsxq, mut sxdo) = (vec![0f64; n], vec![0f64; n], vec![0f64; n]);
    let mut amax_ds = 0f64;
    for b in 0..p.n * p.h {
        let base = b * s * d;
        for i in 0..s {
            let row = b * s + i;
            let dot = (0..d).map(|x| d_o[row * d + x] as f64 * o[row * d + x] as f64).sum::<f64>()
                * (c.d_o as f64 * c.o as f64 * keep);
            for j in 0..s {
                let qk = (0..d).map(|x| p.q[base + i * d + x] as f64 * p.k[base + j * d + x] as f64).sum::<f64>()
                    * p.scale as f64;
                let pr = if drop[row * s + j] || (p.causal && j > i) {
                    0.0
                } else {
                    (qk * c.q as f64 * c.k as f64 - m[row] as f64).exp() * z[row] as f64 / keep
                };
                let dov: f64 = (0..d).map(|x| d_o[row * d + x] as f64 * p.v[base + j * d + x] as f64).sum();
                let g = (dov * (c.d_o as f64 * c.v as f64 * keep) - dot) * p.scale as f64 * pr;
                amax_ds = amax_ds.max(g.abs());
                let ds8 = q8((g * c.scale_ds as f64) as f32, false) as f64;
                let sf = (pr * c.scale_s as f64) as f32 as f64;
                for x in 0..d {
                    dsxk[row * d + x] += ds8 * p.k[base + j * d + x] as f64;
                    dsxq[base + j * d + x] += ds8 * p.q[base + i * d + x] as f64;
                    sxdo[base + j * d + x] += sf * d_o[row * d + x] as f64;
                }
            }
        }
    }
    let descaled =
        |v: Vec<f64>, a: f32, b: f32| -> Vec<f64> { v.into_iter().map(|x| x * a as f64 * b as f64).collect() };
    let dq = descaled(dsxk, c.ds, c.k);
    let dk = descaled(dsxq, c.ds, c.q);
    let dv = descaled(sxdo, c.s, c.d_o);
    let amax = |v: &[f64]| v.iter().fold(0f64, |a, x| a.max(x.abs()));
    let amaxes = vec![amax_ds, amax(&dq), amax(&dk), amax(&dv)];
    [dq, dk, dv, amaxes]
}

/// 8-bit results against the reference's values before their rounding: each the rounding of the reference, or
/// (the GPU's float sums ordering differently, an 8-bit dS on a rounding boundary flipping) one code from it; most
/// exactly it.
#[track_caller]
fn close_f8(got: &[u8], want: &[f64], scale: f32, what: &str) {
    let mut exact = 0;
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        let w8 = to_f8((w * scale as f64) as f32, false);
        if g == w8 {
            exact += 1;
            continue;
        }
        let near = |a: u8, b: u8| (a & 0x80) == (b & 0x80) && (a & 0x7f).abs_diff(b & 0x7f) <= 1;
        assert!(near(g, w8) || (g & 0x7f == 0 && w8 & 0x7f <= 1), "{what}[{i}]: got {g:#04x}, want {w8:#04x} ({w})");
    }
    assert!(exact * 100 >= got.len() * 90, "{what}: {exact} of {} exact", got.len());
}

/// fp8 backward (E4M3 K, Q, V, O and gradients; dO E5M2 or float) against MIOpen's quantization, with descales
/// and scales of every tensor, saturating dQ, dropout and a causal mask.
#[test]
fn backward_fp8_quantized() {
    let Some(h) = handle() else { return };
    let e4 = miopenDataType_t::miopenFloat8_fnuz;
    for (s, d, dropout, causal, bf8_do) in
        [(20, 8, 0.0, false, true), (70, 16, 0.3, true, true), (300, 4, 0.2, false, false), (8, 32, 0.0, true, true)]
    {
        let mut p = problem(1, 2, s, d, (s * d) as u32 + 5);
        (p.dropout, p.causal) = (dropout, causal);
        for v in [&mut p.q, &mut p.k, &mut p.v] {
            for x in v.iter_mut() {
                *x = q8(*x * 8.0, false);
            }
        }
        let mut c = BwdScales {
            k: 0.125,
            q: 0.125,
            v: 0.25,
            s: 1.0 / 64.0,
            o: 0.5,
            d_o: 0.25,
            ds: 1.0 / 32.0,
            scale_s: 64.0,
            scale_ds: 32.0,
            scale_dq: 8.0,
            scale_dk: 4.0,
            scale_dv: 2.0,
        };
        p.sc = [c.q, c.k, c.v, c.s, c.scale_s, 1.0];
        let f = p.forward(&|x| x);
        let o: Vec<f32> = data(p.rows() * d, 41).iter().map(|&x| q8(x * 4.0, false)).collect();
        let d_o: Vec<f32> =
            data(p.rows() * d, 42).iter().map(|&x| if bf8_do { q8(x * 8.0, true) } else { x * 8.0 }).collect();
        let [dq, dk, dv, amax] = backward_fp8(&p, &o, &d_o, &f.m, &f.z, c);
        if s == 70 {
            // dQ's largest values past E4M3's largest (240): those saturate.
            c.scale_dq = 300.0 / amax[1] as f32;
        }

        let shape = [p.n, p.h, p.s, p.d];
        let stats = [p.n, p.h, p.s, 1];
        let bytes = |v: &[f32], bf8: bool| dev(&v.iter().map(|&x| to_f8(x, bf8)).collect::<Vec<u8>>());
        let mut r = Run::new();
        r.add(miopenTensorMhaQ, e4, &shape, bytes(&p.q, false));
        r.add(miopenTensorMhaK, e4, &shape, bytes(&p.k, false));
        r.add(miopenTensorMhaV, e4, &shape, bytes(&p.v, false));
        r.add(miopenTensorMhaO, e4, &shape, bytes(&o, false));
        if bf8_do {
            r.add(miopenTensorMhaDO, miopenDataType_t::miopenBFloat8_fnuz, &shape, bytes(&d_o, true));
        } else {
            r.f32(miopenTensorMhaDO, &shape, &d_o);
        }
        r.f32(miopenTensorMhaM, &stats, &f.m);
        r.f32(miopenTensorMhaZInv, &stats, &f.z);
        for (id, v) in [
            (miopenTensorMhaDescaleK, c.k),
            (miopenTensorMhaDescaleQ, c.q),
            (miopenTensorMhaDescaleV, c.v),
            (miopenTensorMhaDescaleS, c.s),
            (miopenTensorMhaDescaleO, c.o),
            (miopenTensorMhaDescaleDO, c.d_o),
            (miopenTensorMhaDescaleDS, c.ds),
            (miopenTensorMhaScaleS, c.scale_s),
            (miopenTensorMhaScaleDS, c.scale_ds),
            (miopenTensorMhaScaleDQ, c.scale_dq),
            (miopenTensorMhaScaleDK, c.scale_dk),
            (miopenTensorMhaScaleDV, c.scale_dv),
            (miopenTensorMhaDropoutProbability, p.dropout),
        ] {
            r.scalar(id, v);
        }
        for (id, v) in [(miopenTensorMhaDropoutSeed, p.seed), (miopenTensorMhaDropoutOffset, p.offset)] {
            r.add(id, miopenDataType_t::miopenInt64, &[1, 1, 1, 1], dev(&[v]));
        }
        for id in [miopenTensorMhaDQ, miopenTensorMhaDK, miopenTensorMhaDV] {
            r.add(id, e4, &shape, zeros::<u8>(p.rows() * d));
        }
        for id in [miopenTensorMhaAmaxDQ, miopenTensorMhaAmaxDK, miopenTensorMhaAmaxDV, miopenTensorMhaAmaxDS] {
            r.scalar(id, -1.0);
        }
        let mask = u32::from(causal);
        r.args.push((miopenTensorMhaMask, null_mut(), (&mask as *const u32).cast_mut().cast()));
        r.run(h, mha_desc(p.scale), true);

        let n = p.rows() * d;
        let got = |id| peek::<u8>(r.bufs[&id], n);
        close_f8(&got(miopenTensorMhaDQ), &dq, c.scale_dq, "dQ");
        close_f8(&got(miopenTensorMhaDK), &dk, c.scale_dk, "dK");
        close_f8(&got(miopenTensorMhaDV), &dv, c.scale_dv, "dV");
        let ids = [miopenTensorMhaAmaxDS, miopenTensorMhaAmaxDQ, miopenTensorMhaAmaxDK, miopenTensorMhaAmaxDV];
        for (id, &want) in ids.into_iter().zip(&amax) {
            let got = r.get(id, 1)[0];
            assert!((got as f64 - want).abs() <= 2e-2 * want, "amax {id}: got {got}, want {want}");
        }
        if s == 70 {
            assert!(got(miopenTensorMhaDQ).iter().any(|&b| b & 0x7f == 0x7f), "no dQ saturates");
        }
        r.free();
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Problems the solvers do not take, missing descriptors, short workspaces.
#[test]
fn refusals() {
    let Some(h) = handle() else { return };
    let p = problem(1, 1, 4, 4, 1);
    let r = forward_run(&p, false, &0);
    // Missing the output: miopenStatusInvalidValue.
    let missing: Vec<_> = r.args.iter().copied().filter(|a| a.0 != miopenTensorMhaO).collect();
    assert_eq!(mha_workspace_c(false, &missing), Err(2));
    // A backward problem needs more.
    assert_eq!(mha_workspace_c(true, &r.args), Err(2));
    // Half precision: no solver (miopenStatusUnsupportedOp).
    let mut half = r.args.clone();
    half[0].1 = tensor(miopenDataType_t::miopenHalf, &[1, 1, 4, 4]);
    assert_eq!(mha_workspace_c(false, &half), Err(8));
    // Mismatched lengths: miopenStatusBadParm.
    let mut bad = r.args.clone();
    bad[0].1 = f32_tensor(&[1, 1, 4, 5]);
    assert_eq!(mha_workspace_c(false, &bad), Err(3));
    // A short workspace, an unknown mask.
    let ws = mha_workspace_c(false, &r.args).unwrap();
    let buf = zeros::<u8>(ws);
    assert_eq!(mha_run_c(h, mha_desc(1.0), false, &r.args, buf, ws - 1), 3);
    let odd = 7u32;
    let mut masked = r.args.clone();
    masked.last_mut().unwrap().2 = (&odd as *const u32).cast_mut().cast();
    assert_eq!(mha_run_c(h, mha_desc(1.0), false, &masked, buf, ws), 3);
    free(buf);
    r.free();
    ok(unsafe { miopenDestroy(h) });
}
