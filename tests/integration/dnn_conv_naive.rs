//! zlocm-dnn (`conv`, MIOpen's direct naive solvers 85-87): bit for bit against a CPU port of `naive_conv.cpp`'s and
//! `fp8_naive_conv.cpp`'s kernels (their loop orders, double or int32 sums, `applyalphaBetaUpdate`, the 8-bit
//! floating conversions of `hip_float8.hpp` with standard or stochastic rounding and `draft_rng`'s random bits of the
//! launch thread), in float, half and bfloat16, FNUZ float8 and bfloat8, tensors with cast types, NCHW, NHWC, NCDHW
//! and NDHWC, grouped, padded, strided and dilated; int8 with int32 sums and int8, int32 or float output; within
//! tolerance of a plain CPU convolution. Where MIOpen 7.2.4 errs (docs/ARCHITECTURE.md) the port is of what its
//! kernels mean to compute: tensors not packed read as their strides say (each element where the packed tensor of the
//! same values has it), the 8-bit floating and cast problems in every layout, a tensor without a cast type read as it
//! is, the two 8-bit kinds converted by value, 3-dimensional int8 output; and the composable-kernel solvers leave cast
//! problems to the naive ones. Fails without a CUDA device.

#[path = "common/conv_ref.rs"]
mod conv_ref;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use conv_ref::*;
use dnn::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;

fn conv_desc(s: &Shape) -> miopenConvolutionDescriptor_t {
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    let i = |v: &[usize]| v.iter().map(|&x| x as i32).collect::<Vec<_>>();
    let (p, st, d) = (i(&s.pad), i(&s.stride), i(&s.dil));
    ok(unsafe { miopenInitConvolutionNdDescriptor(c, p.len() as i32, p.as_ptr(), st.as_ptr(), d.as_ptr(), 0) });
    ok(unsafe { miopenSetConvolutionGroupCount(c, s.g as i32) });
    c
}

/// The seed of the descriptor's FP8 stochastic rounding, read from MIOpen's `ConvolutionDescriptor` at the head of
/// the descriptor (`attribute.fp8rounding_mode.seed`, offset 132), as MIOpen's own programs see it.
fn seed_of(c: miopenConvolutionDescriptor_t) -> u32 {
    // SAFETY: the descriptor starts with MIOpen's 144-byte C++ object.
    unsafe { c.cast::<u8>().add(132).cast::<u32>().read_unaligned() }
}

fn set_rounding(c: miopenConvolutionDescriptor_t, stochastic: bool) {
    let a = miopenConvolutionAttrib_t::MIOPEN_CONVOLUTION_ATTRIB_FP8_ROUNDING_MODE;
    ok(unsafe { miopenSetConvolutionAttribute(c, a, stochastic as i32) });
}

#[allow(clippy::too_many_arguments)]
fn shape(
    n: usize,
    c: usize,
    k: usize,
    g: usize,
    input: &[usize],
    kernel: &[usize],
    pad: usize,
    stride: usize,
) -> Shape {
    let sd = input.len();
    Shape {
        n,
        c,
        k,
        g,
        input: input.to_vec(),
        kernel: kernel.to_vec(),
        pad: vec![pad; sd],
        stride: vec![stride; sd],
        dil: vec![1; sd],
    }
}

/// `miopenConvolution*Immediate` of solver `id` in direction `dir` (0 forward, 1 backward data, 2 backward weights).
#[allow(clippy::too_many_arguments)]
fn immediate(
    h: miopenHandle_t,
    dir: usize,
    id: u64,
    xd: miopenTensorDescriptor_t,
    xp: *mut c_void,
    wd: miopenTensorDescriptor_t,
    wp: *mut c_void,
    yd: miopenTensorDescriptor_t,
    yp: *mut c_void,
    c: miopenConvolutionDescriptor_t,
) -> u32 {
    unsafe {
        match dir {
            0 => miopenConvolutionForwardImmediate(h, wd, wp, xd, xp, c, yd, yp, null_mut(), 0, id),
            1 => miopenConvolutionBackwardDataImmediate(h, yd, yp, wd, wp, c, xd, xp, null_mut(), 0, id),
            _ => miopenConvolutionBackwardWeightsImmediate(h, yd, yp, xd, xp, c, wd, wp, null_mut(), 0, id),
        }
    }
}

/// `miopenConvolution*CompileSolution` of solver `id`.
fn compile(
    h: miopenHandle_t,
    dir: usize,
    id: u64,
    xd: miopenTensorDescriptor_t,
    wd: miopenTensorDescriptor_t,
    yd: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
) -> u32 {
    unsafe {
        match dir {
            0 => miopenConvolutionForwardCompileSolution(h, wd, xd, c, yd, id),
            1 => miopenConvolutionBackwardDataCompileSolution(h, yd, wd, c, xd, id),
            _ => miopenConvolutionBackwardWeightsCompileSolution(h, yd, xd, c, wd, id),
        }
    }
}

/// The solver ids immediate mode lists for the forward problem (`GetSolution`), none when it has none.
fn fwd_solutions(
    h: miopenHandle_t,
    xd: miopenTensorDescriptor_t,
    wd: miopenTensorDescriptor_t,
    yd: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
) -> Vec<u64> {
    let mut count = 0usize;
    if unsafe { miopenConvolutionForwardGetSolutionCount(h, wd, xd, c, yd, &mut count) } != 0 {
        return Vec::new();
    }
    let mut sols = vec![miopenConvSolution_t::default(); count.max(1)];
    let mut got = 0usize;
    ok(unsafe { miopenConvolutionForwardGetSolution(h, wd, xd, c, yd, count, &mut got, sols.as_mut_ptr()) });
    sols[..got].iter().map(|s| s.solution_id).collect()
}

// ----- The CPU port of naive_conv.cpp and fp8_naive_conv.cpp -----

/// Element types of the float kernels.
#[derive(Clone, Copy, Debug, PartialEq)]
enum E {
    F32,
    F16,
    BF16,
    FP8,
    BF8,
}

impl E {
    fn miopen(self) -> miopenDataType_t::Type {
        match self {
            E::F32 => miopenDataType_t::miopenFloat,
            E::F16 => miopenDataType_t::miopenHalf,
            E::BF16 => miopenDataType_t::miopenBFloat16,
            E::FP8 => miopenDataType_t::miopenFloat8_fnuz,
            E::BF8 => miopenDataType_t::miopenBFloat8_fnuz,
        }
    }
    fn size(self) -> usize {
        match self {
            E::F32 => 4,
            E::F16 | E::BF16 => 2,
            _ => 1,
        }
    }
    fn f8(self) -> bool {
        matches!(self, E::FP8 | E::BF8)
    }
    fn value(self, b: u32) -> f64 {
        match self {
            E::F32 => f32::from_bits(b) as f64,
            E::F16 => num::from_f16(b as u16) as f64,
            E::BF16 => num::from_bf16(b as u16) as f64,
            E::FP8 => fnuz(b as u8, false),
            E::BF8 => fnuz(b as u8, true),
        }
    }
    /// `v` stored: float as is; half to nearest even from `v` (the 8-bit kernels' `static_cast<half>(double)`) or from
    /// `v` as a float (naive_conv.cpp's); bfloat16 through float to nearest even; 8-bit floats through float,
    /// standard rounding.
    fn store(self, v: f64, direct_half: bool) -> u32 {
        match self {
            E::F32 => (v as f32).to_bits(),
            E::F16 => f16_of(if direct_half { v } else { v as f32 as f64 }) as u32,
            E::BF16 => num::bf16(v as f32) as u32,
            E::FP8 | E::BF8 => cast_to_f8((v as f32).to_bits(), 23, self == E::BF8, false, 0) as u32,
        }
    }
}

/// The f16 nearest to `v` (ties to even), finite `v`.
fn f16_of(v: f64) -> u16 {
    let s: u16 = if v.is_sign_negative() { 0x8000 } else { 0 };
    let a = v.abs();
    let even = |q: f64| {
        let r = q.round();
        if (q - q.floor()) == 0.5 && r % 2.0 == 1.0 { r - 1.0 } else { r }
    };
    if a < 2f64.powi(-14) {
        return s | even(a * 2f64.powi(24)) as u16;
    }
    let mut e = a.log2().floor() as i32;
    if 2f64.powi(e) > a {
        e -= 1;
    } else if 2f64.powi(e + 1) <= a {
        e += 1;
    }
    let mut r = even(a / 2f64.powi(e - 10));
    if r == 2048.0 {
        e += 1;
        r = 1024.0;
    }
    if e + 15 >= 31 {
        return s | 0x7c00;
    }
    s | (((e + 15) as u16) << 10) | (r as u16 - 1024)
}

/// The value of the FNUZ 8-bit float `b` (no infinities, 0x80 NaN): E4M3 of bias 8 or E5M2 of bias 16.
fn fnuz(b: u8, bf8: bool) -> f64 {
    if b == 0x80 {
        return f64::NAN;
    }
    if bf8 { num::minifloat(b as u64, 8, 2, 16) } else { num::minifloat(b as u64, 8, 3, 8) }
}

/// `v` rounded to the nearest FNUZ 8-bit float, ties to even, clipped to the largest one (MIOPEN_FP8_CLIPPING): a
/// search of every value, to check `cast_to_f8`'s standard rounding.
fn to_fnuz(v: f32, bf8: bool) -> u8 {
    let mut best = 0u8;
    for b in 0..=255u8 {
        if b == 0x80 {
            continue;
        }
        let (d, e) = ((fnuz(b, bf8) - v as f64).abs(), (fnuz(best, bf8) - v as f64).abs());
        if d < e || (d == e && b & 1 == 0 && best & 1 == 1) {
            best = b;
        }
    }
    if fnuz(best, bf8) == 0.0 { 0 } else { best }
}

/// hip_f8_impl.hpp `cast_to_f8<wm, we, T, negative_zero_nan = true, clip = true>` of the bits `x` of a float (`mfmt`
/// 23) or half (10).
fn cast_to_f8(x: u32, mfmt: u32, bf8: bool, stoch: bool, rng: u32) -> u8 {
    let (wm, we): (u32, i32) = if bf8 { (2, 5) } else { (3, 4) };
    let (mut mantissa, exponent, sign, bias) = if mfmt == 23 {
        if x & 0x7F800000 == 0x7F800000 {
            return 0x80;
        }
        (x & 0x7FFFFF, ((x >> 23) & 0xFF) as i32, x >> 31, 127)
    } else {
        if x & 0x7C00 == 0x7C00 {
            return 0x80;
        }
        (x & 0x3FF, ((x >> 10) & 0x1F) as i32, (x >> 15) & 1, 15)
    };
    if x == 0 {
        return 0;
    }
    let f8_bias = (1 << (we - 1)) - 1 + 1;
    let den = 1 - f8_bias;
    let (act, diff) = if exponent == 0 {
        let act = exponent - bias + 1;
        (act, den - act)
    } else {
        let act = exponent - bias;
        mantissa += 1 << mfmt;
        (act, if act <= den { den - act } else { 0 })
    };
    let low = |n: i32| if n >= 32 { u32::MAX } else { (1u32 << n).wrapping_sub(1) };
    let shift = mfmt as i32 - wm as i32 + diff;
    let midpoint = diff <= wm as i32 && (mantissa & low(shift)) == (1u32 << (shift - 1));
    if diff > 0 {
        mantissa = mantissa.checked_shr(diff as u32).unwrap_or(0);
    } else if diff == -1 {
        mantissa <<= 1;
    }
    let implicit = mantissa & (1 << mfmt) != 0;
    let mut e8 = act + diff + f8_bias - if implicit { 0 } else { 1 };
    let drop = (1u32 << (mfmt - wm)) - 1;
    let odd = mantissa & (1 << (mfmt - wm)) != 0;
    let add = if stoch {
        rng
    } else if midpoint {
        if odd { mantissa } else { mantissa.wrapping_sub(1) }
    } else {
        mantissa
    };
    mantissa = mantissa.wrapping_add(add & drop);
    if e8 == 0 {
        if mantissa & (1 << mfmt) != 0 {
            e8 = 1;
        }
    } else if mantissa & (1 << (mfmt + 1)) != 0 {
        mantissa >>= 1;
        e8 += 1;
    }
    mantissa >>= mfmt - wm;
    let max_exp = (1 << we) - 1;
    if e8 > max_exp {
        mantissa = (1 << wm) - 1;
        e8 = max_exp;
    }
    if e8 == 0 && mantissa == 0 {
        return 0;
    }
    ((sign << 7) | ((e8 as u32) << wm) | (mantissa & ((1 << wm) - 1))) as u8
}

/// fp8_naive_conv.cpp `draft_rng` of an element's bits (an 8-bit element its own byte) on launch thread `thread`.
fn draft_rng(bits: u32, t: E, thread: u32, seed: u32) -> u32 {
    let mut d = bits & 0xFFFF;
    if t.size() != 2 {
        d ^= bits >> 16;
    }
    d = ((d & 31) << 11) | (d >> 5);
    d = d.wrapping_mul(0x7000149);
    d ^ 0x13371337 ^ thread.wrapping_mul(229791) ^ seed
}

/// A tensor on the device and its host copy: element type, cast type, lengths and strides in MIOpen's order (N, C,
/// spatial; the filter K, C per group, spatial), elements as bits.
#[derive(Clone)]
struct Ten {
    t: E,
    cast: Option<E>,
    lens: Vec<usize>,
    strides: Vec<usize>,
    bits: Vec<u32>,
}

impl Ten {
    fn span(&self) -> usize {
        self.lens.iter().zip(&self.strides).map(|(l, s)| (l - 1) * s).sum::<usize>() + 1
    }
    fn new(t: E, cast: Option<E>, lens: &[usize], strides: &[usize], seed: u32) -> Ten {
        let mut x = Ten { t, cast, lens: lens.to_vec(), strides: strides.to_vec(), bits: Vec::new() };
        let n = x.span() + 7;
        x.bits = if t.f8() {
            // Values of magnitude below 2 or so, no NaN.
            num::xorshift(n, seed).iter().map(|&r| (r & 0xBF).max(1) ^ (r & 0x80)).map(|b| b & 0xff).collect()
        } else {
            data(n, seed).iter().map(|&v| t.store(v as f64 * 1.7, false)).collect()
        };
        x
    }
    fn upload(&self) -> *mut c_void {
        match self.t.size() {
            4 => dev(&self.bits),
            2 => dev(&self.bits.iter().map(|&b| b as u16).collect::<Vec<_>>()),
            _ => dev(&self.bits.iter().map(|&b| b as u8).collect::<Vec<_>>()),
        }
    }
    fn download(&self, p: *mut c_void) -> Vec<u32> {
        match self.t.size() {
            4 => peek::<u32>(p, self.bits.len()),
            2 => peek::<u16>(p, self.bits.len()).into_iter().map(u32::from).collect(),
            _ => peek::<u8>(p, self.bits.len()).into_iter().map(u32::from).collect(),
        }
    }
    fn desc(&self) -> miopenTensorDescriptor_t {
        let d = strided(self.t.miopen(), &self.lens, &self.strides);
        if let Some(c) = self.cast {
            ok(unsafe { miopenSetTensorCastType(d, c.miopen()) });
        }
        d
    }
    /// The offsets of the elements, in the order of their indices.
    fn offsets(&self) -> Vec<usize> {
        let mut v = vec![0usize];
        for (&l, &s) in self.lens.iter().zip(&self.strides) {
            v = v.iter().flat_map(|&o| (0..l).map(move |i| o + i * s)).collect();
        }
        v
    }
    /// The same values in a packed tensor of the same layout.
    fn packed(&self, nhwc: bool) -> Ten {
        let mut p = self.clone();
        p.strides = packed(&self.lens, nhwc);
        p.bits = vec![0; p.span() + 7];
        for (o, q) in self.offsets().into_iter().zip(p.offsets()) {
            p.bits[q] = self.bits[o];
        }
        p
    }
}

/// Packed strides of `lens` (N, C, spatial) stored channels last when `nhwc`.
fn packed(lens: &[usize], nhwc: bool) -> Vec<usize> {
    let nd = lens.len();
    let order: Vec<usize> = if nhwc { [0].into_iter().chain(2..nd).chain([1]).collect() } else { (0..nd).collect() };
    let mut s = vec![0; nd];
    let mut acc = 1;
    for &d in order.iter().rev() {
        s[d] = acc;
        acc *= lens[d];
    }
    s
}

/// The strides of a tensor by role: data (n, g, c, d, h, w), the group's C's times C per group; filter (g, k, c, z, y,
/// x), the group's K's times K per group; a 2-dimensional depth's 0.
fn roles(t: &Ten, per_group: usize, filter: bool) -> [usize; 6] {
    let s = &t.strides;
    let sp = if s.len() == 5 { [s[2], s[3], s[4]] } else { [0, s[2], s[3]] };
    if filter {
        [s[0] * per_group, s[0], s[1], sp[0], sp[1], sp[2]]
    } else {
        [s[0], s[1] * per_group, s[1], sp[0], sp[1], sp[2]]
    }
}

/// (depth, height, width) of a 2- or 3-dimensional figure, `fill` for a 2-dimensional depth.
fn dhw(v: &[usize], fill: usize) -> [usize; 3] {
    if v.len() == 3 { [v[0], v[1], v[2]] } else { [fill, v[0], v[1]] }
}

/// The 8-bit floating conversions' rounding: stochastic with the seed, else standard.
#[derive(Clone, Copy)]
struct Rounding {
    stoch: bool,
    seed: u32,
}

/// What the kernel writes for direction `dir` (0 forward, 1 backward data, 2 backward weights) into the written
/// tensor (y, x or w), every element of its span: each element's sum in the kernel's order, then
/// `applyalphaBetaUpdate`. An 8-bit floating or cast problem reads each element of a tensor with a cast type
/// converted to it (`rnd`), the others as they are.
#[allow(clippy::too_many_arguments)]
fn naive_cpu(
    dir: usize,
    s: &Shape,
    nhwc: bool,
    x: &Ten,
    w: &Ten,
    y: &Ten,
    alpha: f64,
    beta: f64,
    rnd: Rounding,
) -> Vec<u32> {
    let f8 = [x, w, y].iter().any(|t| t.t.f8() || t.cast.is_some());
    let three = s.input.len() == 3;
    let (n, g, cg, kg) = (s.n, s.g, s.c / s.g, s.k / s.g);
    let (xs, ws, ys) = (roles(x, cg, false), roles(w, kg, true), roles(y, kg, false));
    let (i, o, f) = (dhw(&s.input, 1), dhw(&s.out(), 1), dhw(&s.kernel, 1));
    let (pad, st, dl) = (dhw(&s.pad, 0), dhw(&s.stride, 1), dhw(&s.dil, 1));
    let load = |t: &Ten, idx: usize, thread: u32| -> f64 {
        let b = t.bits[idx];
        let Some(c) = t.cast.filter(|_| f8) else { return t.t.value(b) };
        if c == t.t {
            return t.t.value(b);
        }
        let rng = if rnd.stoch { draft_rng(b, t.t, thread, rnd.seed) } else { 0 };
        let q = if t.t == E::F16 {
            cast_to_f8(b, 10, c == E::BF8, rnd.stoch, rng)
        } else {
            cast_to_f8((t.t.value(b) as f32).to_bits(), 23, c == E::BF8, rnd.stoch, rng)
        };
        c.value(q as u32)
    };
    let target = [y, x, w][dir];
    let mut out = target.bits.clone();
    let mut update = |idx: usize, v: f64| {
        out[idx] = if alpha == 1.0 && beta == 0.0 {
            target.t.store(v, f8)
        } else {
            target.t.store(alpha.mul_add(v, target.t.value(out[idx]) * beta), f8)
        };
    };
    let thread = |bid: usize, tid: usize| (bid * 256 + tid % 256) as u32;
    let fwd_pos = |o: usize, k: usize, d: usize| (o * st[d] + k * dl[d]) as isize - pad[d] as isize;
    let inside = |p: [isize; 3]| (0..3).all(|d| p[d] >= 0 && (p[d] as usize) < i[d]);
    // The taps (channel, z, y, x) in the kernel's order.
    let taps = |ch: usize| -> Vec<[usize; 4]> {
        let mut v = Vec::new();
        for a in 0..ch * f[0] * f[1] * f[2] {
            v.push(if nhwc {
                [a % ch, a / ch / (f[1] * f[2]), a / ch / f[2] % f[1], a / ch % f[2]]
            } else {
                [a / (f[0] * f[1] * f[2]), a / (f[1] * f[2]) % f[0], a / f[2] % f[1], a % f[2]]
            });
        }
        v
    };
    let at = |r: &[usize; 6], p: [usize; 6]| (0..6).map(|d| r[d] * p[d]).sum::<usize>();
    match dir {
        0 => {
            for (nn, gi, k, od, oh, ow) in itertools(n, g, kg, o) {
                let th = if !nhwc {
                    thread((gi * n + nn) * kg + k, (od * o[1] + oh) * o[2] + ow)
                } else if !three {
                    thread(nn * o[1] + oh, ow * g * kg + gi * kg + k)
                } else {
                    thread((gi * n + nn) * o[0] + od, (oh * o[2] + ow) * kg + k)
                };
                let mut acc = 0f64;
                for [c, z, yy, xx] in taps(cg) {
                    let p = [fwd_pos(od, z, 0), fwd_pos(oh, yy, 1), fwd_pos(ow, xx, 2)];
                    if !inside(p) {
                        continue;
                    }
                    let xi = at(&xs, [nn, gi, c, p[0] as usize, p[1] as usize, p[2] as usize]);
                    let wi = at(&ws, [gi, k, c, z, yy, xx]);
                    acc = load(x, xi, th).mul_add(load(w, wi, th), acc);
                }
                update(at(&ys, [nn, gi, k, od, oh, ow]), acc);
            }
        }
        1 => {
            let bwd_pos = |ii: usize, k: usize, d: usize| {
                let cur = ii as isize + pad[d] as isize - (k * dl[d]) as isize;
                if cur < 0 || cur % st[d] as isize != 0 {
                    return None;
                }
                let q = (cur / st[d] as isize) as usize;
                (q < o[d]).then_some(q)
            };
            for (nn, gi, c, id, ih, iw) in itertools(n, g, cg, i) {
                let th = if !nhwc {
                    thread((gi * n + nn) * cg + c, (id * i[1] + ih) * i[2] + iw)
                } else if !three {
                    thread(nn * i[1] + ih, iw * g * cg + gi * cg + c)
                } else {
                    thread((gi * n + nn) * i[0] + id, (ih * i[2] + iw) * cg + c)
                };
                let mut acc = 0f64;
                for [k, z, yy, xx] in taps(kg) {
                    let (Some(d), Some(hh), Some(ww)) = (bwd_pos(id, z, 0), bwd_pos(ih, yy, 1), bwd_pos(iw, xx, 2))
                    else {
                        continue;
                    };
                    let yi = at(&ys, [nn, gi, k, d, hh, ww]);
                    let wi = at(&ws, [gi, k, c, z, yy, xx]);
                    acc = load(y, yi, th).mul_add(load(w, wi, th), acc);
                }
                update(at(&xs, [nn, gi, c, id, ih, iw]), acc);
            }
        }
        _ => {
            for gi in 0..g {
                for k in 0..kg {
                    for [c, z, yy, xx] in taps_nchw(cg, f) {
                        let tid = if nhwc {
                            ((z * f[1] + yy) * f[2] + xx) * cg + c
                        } else {
                            ((c * f[0] + z) * f[1] + yy) * f[2] + xx
                        };
                        let th = thread(gi * kg + k, tid);
                        let mut acc = 0f64;
                        for (nn, _, _, od, oh, ow) in itertools(n, 1, 1, o) {
                            let p = [fwd_pos(od, z, 0), fwd_pos(oh, yy, 1), fwd_pos(ow, xx, 2)];
                            if !inside(p) {
                                continue;
                            }
                            let xi = at(&xs, [nn, gi, c, p[0] as usize, p[1] as usize, p[2] as usize]);
                            let yi = at(&ys, [nn, gi, k, od, oh, ow]);
                            acc = load(x, xi, th).mul_add(load(y, yi, th), acc);
                        }
                        update(at(&ws, [gi, k, c, z, yy, xx]), acc);
                    }
                }
            }
        }
    }
    out
}

/// Every (n, g, channel, d, h, w) in that order.
fn itertools(n: usize, g: usize, ch: usize, sp: [usize; 3]) -> Vec<(usize, usize, usize, usize, usize, usize)> {
    let mut v = Vec::new();
    for a in 0..n {
        for b in 0..g {
            for c in 0..ch {
                for d in 0..sp[0] {
                    for e in 0..sp[1] {
                        for f in 0..sp[2] {
                            v.push((a, b, c, d, e, f));
                        }
                    }
                }
            }
        }
    }
    v
}

/// Every (channel, z, y, x) in that order.
fn taps_nchw(ch: usize, f: [usize; 3]) -> Vec<[usize; 4]> {
    itertools(1, 1, ch, f).into_iter().map(|(_, _, c, z, y, x)| [c, z, y, x]).collect()
}

/// A problem's tensors: element types and cast types of x, w and y.
type Types = [(E, Option<E>); 3];

/// Runs naive solver `85 + dir` on tensors of strides `strides(lens, nhwc)` and checks every element of the written
/// tensor (those the convolution writes and the rest) against the CPU port, bit for bit; tensors not packed also
/// against the packed tensors of the same values (each element where those have it); packed NCHW float, half and
/// bfloat16 against the plain CPU convolution within the type's rounding.
fn check(
    h: miopenHandle_t,
    types: Types,
    s: &Shape,
    nhwc: bool,
    strides: &dyn Fn(&[usize], bool) -> Vec<usize>,
    stoch: bool,
) {
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let x = Ten::new(types[0].0, types[0].1, &xl, &strides(&xl, nhwc), 1);
    let w = Ten::new(types[1].0, types[1].1, &wl, &strides(&wl, nhwc), 2);
    let y = Ten::new(types[2].0, types[2].1, &yl, &strides(&yl, nhwc), 3);
    let c = conv_desc(s);
    set_rounding(c, stoch);
    let rnd = Rounding { stoch, seed: seed_of(c) };
    let (xd, wd, yd) = (x.desc(), w.desc(), y.desc());
    for dir in 0..3 {
        let (xp, wp, yp) = (x.upload(), w.upload(), y.upload());
        ok(immediate(h, dir, 85 + dir as u64, xd, xp, wd, wp, yd, yp, c));
        let target = [&y, &x, &w][dir];
        let got = target.download([yp, xp, wp][dir]);
        let want = naive_cpu(dir, s, nhwc, &x, &w, &y, 1.0, 0.0, rnd);
        let what = format!("{types:?} nhwc {nhwc} {}-d direction {dir} strides {:?}", s.input.len(), target.strides);
        assert_eq!(got.len(), want.len());
        for (e, (g, wv)) in got.iter().zip(&want).enumerate() {
            assert_eq!(g, wv, "{what}: element {e}: {} against {}", target.t.value(*g), target.t.value(*wv));
        }
        let packed_all = [&x, &w, &y].iter().all(|t| t.strides == packed(&t.lens, nhwc));
        if !packed_all {
            let (px, pw, py) = (x.packed(nhwc), w.packed(nhwc), y.packed(nhwc));
            let pwant = naive_cpu(dir, s, nhwc, &px, &pw, &py, 1.0, 0.0, rnd);
            let pt = [&py, &px, &pw][dir];
            for (o, q) in target.offsets().into_iter().zip(pt.offsets()) {
                assert_eq!(got[o], pwant[q], "{what}: offset {o} against the packed tensor's {q}");
            }
        }
        let plain_types = types.iter().all(|&(t, c)| t == types[0].0 && !t.f8() && c.is_none());
        if plain_types && !nhwc && packed_all {
            let val = |v: &Ten| v.bits.iter().map(|&b| v.t.value(b) as f32).collect::<Vec<_>>();
            let plain = match dir {
                0 => ref_fwd(s, &val(&x), &val(&w)),
                1 => ref_bwd_data(s, &val(&y), &val(&w)),
                _ => ref_bwd_weights(s, &val(&y), &val(&x)),
            };
            let got: Vec<f32> = got.iter().map(|&b| target.t.value(b) as f32).collect();
            let tol = if types[0].0 == E::F32 { 1e-6 } else { 1e-2 };
            close(&got[..plain.len()], &plain, tol);
        }
        for p in [xp, wp, yp] {
            free(p);
        }
    }
    ok(unsafe { miopenDestroyConvolutionDescriptor(c) });
}

fn same(t: E) -> Types {
    [(t, None); 3]
}

#[test]
fn float_types_and_layouts_bit_exact() {
    let Some(h) = handle() else { return };
    let mut s2 = shape(2, 4, 6, 2, &[6, 7], &[3, 2], 1, 2);
    s2.dil = vec![1, 2];
    let s3 = shape(2, 4, 4, 2, &[3, 4, 5], &[2, 3, 2], 1, 1);
    for t in [E::F32, E::F16, E::BF16] {
        for nhwc in [false, true] {
            for s in [&s2, &s3] {
                check(h, same(t), s, nhwc, &packed, false);
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Tensors not packed, grouped: each element read and written where its strides put it (MIOpen 7.2.4 takes the
/// group's stride as the stride left of C divided by the group count, N's for NCHW and W's for NHWC, and sorts the
/// strides, so with padding there it reads other elements).
#[test]
fn non_packed_tensors_read_as_their_strides_say() {
    let Some(h) = handle() else { return };
    let s = shape(2, 4, 6, 2, &[5, 4], &[3, 3], 1, 1);
    let s3 = shape(1, 4, 4, 2, &[3, 4, 3], &[2, 2, 2], 1, 1);
    // NCHW / NCDHW with 6 elements of padding after each image.
    let n_padded = |l: &[usize], nhwc: bool| {
        let mut v = packed(l, nhwc);
        v[0] += 6;
        v
    };
    // Channels last with 2 elements of padding after each pixel's channels, the rows and images spread accordingly.
    let c_padded = |l: &[usize], nhwc: bool| {
        if !nhwc {
            return packed(l, false);
        }
        let mut v = vec![0; l.len()];
        v[1] = 1;
        let mut acc = l[1] + 2;
        for d in (2..l.len()).rev() {
            v[d] = acc;
            acc *= l[d];
        }
        v[0] = acc + 4;
        v
    };
    for t in [E::F32, E::F16] {
        for s in [&s, &s3] {
            check(h, same(t), s, false, &n_padded, false);
            check(h, same(t), s, true, &c_padded, false);
        }
    }
    let cast = [(E::F32, Some(E::FP8)), (E::F32, Some(E::BF8)), (E::F32, Some(E::FP8))];
    check(h, cast, &s, false, &n_padded, true);
    check(h, cast, &s3, true, &c_padded, true);
    ok(unsafe { miopenDestroy(h) });
}

/// In 3 dimensions alpha and beta reach the naive invoker: `alpha * sum + old * beta` in double, the first product
/// fused (`applyalphaBetaUpdate` as AMD's compiler contracts it), then converted; through Find and
/// `miopenConvolutionForward`'s direct algorithm, float, bfloat16 and float cast to 8-bit floats.
#[test]
fn alpha_beta_in_three_dimensions() {
    let Some(h) = handle() else { return };
    let s = shape(1, 3, 4, 1, &[3, 4, 4], &[2, 2, 2], 0, 1);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let cast = [(E::F32, Some(E::FP8)), (E::F32, Some(E::BF8)), (E::F32, None)];
    for types in [same(E::F32), same(E::BF16), cast] {
        let x = Ten::new(types[0].0, types[0].1, &xl, &packed(&xl, false), 4);
        let w = Ten::new(types[1].0, types[1].1, &wl, &packed(&wl, false), 5);
        let y = Ten::new(types[2].0, types[2].1, &yl, &packed(&yl, false), 6);
        let c = conv_desc(&s);
        set_rounding(c, false);
        let (xd, wd, yd) = (x.desc(), w.desc(), y.desc());
        let (xp, wp) = (x.upload(), w.upload());
        let scratch = y.upload();
        find_fwd(h, xd, xp, wd, wp, c, yd, scratch, null_mut(), 0);
        let yp = y.upload();
        let (al, be) = (0.3f32, -1.7f32);
        let (a, b) = ab(&al, &be);
        let direct = miopenConvFwdAlgorithm_t::miopenConvolutionFwdAlgoDirect;
        ok(unsafe { miopenConvolutionForward(h, a, xd, xp, wd, wp, c, direct, b, yd, yp, null_mut(), 0) });
        let want = naive_cpu(0, &s, false, &x, &w, &y, al as f64, be as f64, Rounding { stoch: false, seed: 0 });
        assert_eq!(y.download(yp), want, "{types:?}");
        for p in [xp, wp, yp, scratch] {
            free(p);
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn int8_output_types() {
    let Some(h) = handle() else { return };
    let s = shape(2, 8, 4, 1, &[5, 5], &[3, 3], 1, 1);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let xi: Vec<i8> = (0..numel(&xl)).map(|i| ((i * 37) % 255) as i32 as u8 as i8).collect();
    let wi: Vec<i8> = (0..numel(&wl)).map(|i| ((i * 91 + 7) % 255) as i32 as u8 as i8).collect();
    let f = |v: &[i8]| v.iter().map(|&v| v as f32).collect::<Vec<_>>();
    let sums: Vec<i64> = ref_fwd(&s, &f(&xi), &f(&wi)).iter().map(|&v| v as i64).collect();
    let (xd, wd) = (tensor(miopenDataType_t::miopenInt8, &xl), tensor(miopenDataType_t::miopenInt8, &wl));
    let c = conv_desc(&s);
    let (xp, wp) = (dev(&xi), dev(&wi));
    let (one, zero) = (1f32, 0f32);
    let (a, b) = ab(&one, &zero);
    // int8 output: the low byte of the int32 sum.
    let yd8 = tensor(miopenDataType_t::miopenInt8, &yl);
    let yp8 = zeros::<i8>(numel(&yl));
    let algo = find_fwd(h, xd, xp, wd, wp, c, yd8, yp8, null_mut(), 0);
    ok(unsafe { miopenConvolutionForward(h, a, xd, xp, wd, wp, c, algo, b, yd8, yp8, null_mut(), 0) });
    let want: Vec<i8> = sums.iter().map(|&v| v as u8 as i8).collect();
    assert!(sums.iter().any(|&v| !(-128..128).contains(&v)), "the sums must leave int8's range");
    assert_eq!(peek::<i8>(yp8, numel(&yl)), want);
    // int32 output; alpha and beta other than 1 and 0 are refused in 2 dimensions (`ValidateAlphaBeta`).
    let yd32 = tensor(miopenDataType_t::miopenInt32, &yl);
    let yp32 = zeros::<i32>(numel(&yl));
    let (al, be) = (2.5f32, 1.5f32);
    let (a2, b2) = ab(&al, &be);
    let algo = find_fwd(h, xd, xp, wd, wp, c, yd32, yp32, null_mut(), 0);
    let r = unsafe { miopenConvolutionForward(h, a2, xd, xp, wd, wp, c, algo, b2, yd32, yp32, null_mut(), 0) };
    assert_eq!(r, miopenStatus_t::miopenStatusNotImplemented);
    ok(unsafe { miopenConvolutionForward(h, a, xd, xp, wd, wp, c, algo, b, yd32, yp32, null_mut(), 0) });
    assert_eq!(peek::<i32>(yp32, numel(&yl)), sums.iter().map(|&v| v as i32).collect::<Vec<_>>());
    // In 3 dimensions, alpha 2.5 and beta 1.5 are truncated to int32 (2 and 1) and the old output added.
    let s3 = shape(1, 4, 3, 1, &[3, 4, 3], &[2, 2, 2], 0, 1);
    let (x3l, w3l, y3l) = (s3.xl(), s3.wl(), s3.yl());
    let x3: Vec<i8> = (0..numel(&x3l)).map(|i| ((i * 37) % 255) as u8 as i8).collect();
    let w3: Vec<i8> = (0..numel(&w3l)).map(|i| ((i * 91 + 7) % 255) as u8 as i8).collect();
    let sums3 = ref_fwd(&s3, &f(&x3), &f(&w3));
    let (x3d, w3d) = (tensor(miopenDataType_t::miopenInt8, &x3l), tensor(miopenDataType_t::miopenInt8, &w3l));
    let y3d = tensor(miopenDataType_t::miopenInt32, &y3l);
    let c3 = conv_desc(&s3);
    let (x3p, w3p) = (dev(&x3), dev(&w3));
    let algo = find_fwd(h, x3d, x3p, w3d, w3p, c3, y3d, zeros::<i32>(numel(&y3l)), null_mut(), 0);
    let old: Vec<i32> = (0..numel(&y3l)).map(|i| i as i32 - 20).collect();
    let y3p = dev(&old);
    ok(unsafe { miopenConvolutionForward(h, a2, x3d, x3p, w3d, w3p, c3, algo, b2, y3d, y3p, null_mut(), 0) });
    let want: Vec<i32> = sums3.iter().zip(&old).map(|(&v, &o)| 2 * v as i32 + o).collect();
    assert_eq!(peek::<i32>(y3p, numel(&y3l)), want);
    // And int8 output in 3 dimensions (MIOpen 7.2.4 has no such kernel and fails): the low byte.
    let y3d8 = tensor(miopenDataType_t::miopenInt8, &y3l);
    let y3p8 = zeros::<i8>(numel(&y3l));
    ok(immediate(h, 0, 85, x3d, x3p, w3d, w3p, y3d8, y3p8, c3));
    let want: Vec<i8> = sums3.iter().map(|&v| v as i32 as u8 as i8).collect();
    assert_eq!(peek::<i8>(y3p8, numel(&y3l)), want);
    for p in [x3p, w3p, y3p, y3p8] {
        free(p);
    }
    // float output.
    let ydf = f32_tensor(&yl);
    let ypf = zeros::<f32>(numel(&yl));
    let algo = find_fwd(h, xd, xp, wd, wp, c, ydf, ypf, null_mut(), 0);
    ok(unsafe { miopenConvolutionForward(h, a, xd, xp, wd, wp, c, algo, b, ydf, ypf, null_mut(), 0) });
    assert_eq!(peek::<f32>(ypf, numel(&yl)), sums.iter().map(|&v| v as f32).collect::<Vec<_>>());
    // MIOpen has no int8 backward convolution.
    let r = unsafe { miopenConvolutionBackwardData(h, a, yd8, yp8, wd, wp, c, 0, b, xd, xp, null_mut(), 0) };
    assert_ne!(r, 0);
    for p in [xp, wp, yp8, yp32, ypf] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// FNUZ float8 and bfloat8 tensors, and tensors with cast types read through them, in every direction, layout and
/// dimension count (MIOpen 7.2.4 has no kernel the solver can load for any of them); the 8-bit floats' standard
/// rounding checked against a search of their values first.
#[test]
fn eight_bit_floats_and_casts() {
    for (i, r) in num::xorshift(4000, 9).into_iter().enumerate() {
        let v = f32::from_bits(r) % 300.0;
        let v = if v.is_finite() { v } else { i as f32 / 64.0 };
        for bf8 in [false, true] {
            assert_eq!(cast_to_f8(v.to_bits(), 23, bf8, false, 0), to_fnuz(v, bf8), "{v} bf8 {bf8}");
        }
    }
    let Some(h) = handle() else { return };
    let s2 = shape(2, 4, 6, 2, &[5, 6], &[3, 2], 1, 1);
    let s3 = shape(1, 4, 4, 2, &[3, 4, 3], &[2, 2, 2], 1, 1);
    let f = |t: E, c: Option<E>| (t, c);
    let cases: Vec<(Types, bool)> = vec![
        (same(E::FP8), false),
        (same(E::BF8), false),
        // Float, half and bfloat16 cast to both kinds, rounded either way.
        ([f(E::F32, Some(E::FP8)), f(E::F32, Some(E::BF8)), f(E::F32, Some(E::FP8))], false),
        ([f(E::F32, Some(E::FP8)), f(E::F32, Some(E::BF8)), f(E::F32, Some(E::BF8))], true),
        ([f(E::F16, Some(E::BF8)), f(E::F16, Some(E::FP8)), f(E::F16, Some(E::FP8))], true),
        ([f(E::BF16, Some(E::FP8)), f(E::BF16, Some(E::FP8)), f(E::BF16, Some(E::BF8))], true),
        // bfloat8 tensors read as float8 (by value), and float data and output with only the filter cast (x and y
        // read as is). x and y of different types are refused before any solver (`ValidateTensors`, dnn_conv.rs).
        ([f(E::BF8, Some(E::FP8)), f(E::BF8, Some(E::FP8)), f(E::BF8, Some(E::FP8))], true),
        ([f(E::F32, None), f(E::F32, Some(E::FP8)), f(E::F32, None)], false),
    ];
    for (types, stoch) in cases {
        for nhwc in [false, true] {
            for s in [&s2, &s3] {
                check(h, types, s, nhwc, &packed, stoch);
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The naive solvers are found, compiled and run for 8-bit floating problems as for any (MIOpen 7.2.4's fail to load
/// and so fail Find, immediate mode and CompileSolution).
#[test]
fn eight_bit_floats_through_find_and_compile() {
    let Some(h) = handle() else { return };
    let s = shape(1, 4, 4, 1, &[5, 5], &[3, 3], 1, 1);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let c = conv_desc(&s);
    set_rounding(c, false);
    let x = Ten::new(E::FP8, None, &xl, &packed(&xl, false), 1);
    let w = Ten::new(E::FP8, None, &wl, &packed(&wl, false), 2);
    let y = Ten::new(E::FP8, None, &yl, &packed(&yl, false), 3);
    let (xd, wd, yd) = (x.desc(), w.desc(), y.desc());
    assert!(fwd_solutions(h, xd, wd, yd, c).contains(&85));
    for dir in 0..3 {
        ok(compile(h, dir, 85 + dir as u64, xd, wd, yd, c));
    }
    let (xp, wp, yp) = (x.upload(), w.upload(), y.upload());
    let algo = find_fwd(h, xd, xp, wd, wp, c, yd, yp, null_mut(), 0);
    assert_eq!(algo, miopenConvFwdAlgorithm_t::miopenConvolutionFwdAlgoDirect);
    let (one, zero) = (1f32, 0f32);
    let (a, b) = ab(&one, &zero);
    ok(unsafe { miopenConvolutionForward(h, a, xd, xp, wd, wp, c, algo, b, yd, yp, null_mut(), 0) });
    let want = naive_cpu(0, &s, false, &x, &w, &y, 1.0, 0.0, Rounding { stoch: false, seed: 0 });
    assert_eq!(y.download(yp), want);
    for p in [xp, wp, yp] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// `IsApplicable`'s types: float, half or bfloat16 throughout, int8 data and filter with int8, int32 or float
/// output, or an 8-bit floating tensor; not a float problem with a half filter, nor int8 with half output, nor
/// double.
#[test]
fn naive_types() {
    let Some(h) = handle() else { return };
    let s = shape(1, 4, 4, 1, &[5, 5], &[3, 3], 1, 1);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let c = conv_desc(&s);
    use miopenDataType_t::*;
    for (tx, tw, ty, applies) in [
        (miopenFloat, miopenFloat, miopenFloat, true),
        (miopenBFloat16, miopenBFloat16, miopenBFloat16, true),
        (miopenInt8, miopenInt8, miopenInt32, true),
        (miopenFloat8_fnuz, miopenFloat, miopenHalf, true),
        (miopenFloat, miopenHalf, miopenFloat, false),
        (miopenInt8, miopenInt8, miopenHalf, false),
        (miopenDouble, miopenDouble, miopenDouble, false),
    ] {
        let ids = fwd_solutions(h, tensor(tx, &xl), tensor(tw, &wl), tensor(ty, &yl), c);
        assert_eq!(ids.contains(&85), applies, "{tx} {tw} {ty}: {ids:?}");
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The composable-kernel solvers take no cast tensors (MIOpen's 138, 140 and 156 take them and ignore the cast
/// types): a 3-dimensional float problem has ConvHipImplicitGemm3DGroupFwdXdlops, the same with FNUZ cast types the
/// naive solver only.
#[test]
fn ck_leaves_cast_problems_to_the_naive_solvers() {
    let Some(h) = handle() else { return };
    let s = shape(2, 8, 8, 1, &[3, 4, 4], &[3, 3, 3], 1, 1);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let c = conv_desc(&s);
    let nd = |l: &[usize]| strided(miopenDataType_t::miopenFloat, l, &packed(l, true));
    let (xd, wd, yd) = (nd(&xl), nd(&wl), nd(&yl));
    assert!(fwd_solutions(h, xd, wd, yd, c).contains(&138));
    for d in [xd, wd, yd] {
        ok(unsafe { miopenSetTensorCastType(d, miopenDataType_t::miopenFloat8_fnuz) });
    }
    let ids = fwd_solutions(h, xd, wd, yd, c);
    assert!(!ids.contains(&138) && ids.contains(&85), "{ids:?}");
    ok(unsafe { miopenDestroy(h) });
}
