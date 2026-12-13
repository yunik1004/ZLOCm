//! The kernels of tests/data/kernels/convert.hip run through zlocm and checked bit for bit against a CPU model of
//! the conversions: ROCm's amd_hip_ocp_host.hpp (`from_float`, `from_float_sr`: scale exponent subtracted, round to
//! nearest even or add the seed's top bits and truncate), with the per-value seeds of the ISA's pseudocode.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use common::num::*;
use common::*;

const N: usize = 256;

/// The kernels compiled for the architecture the tests run as.
fn convert() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/convert.co") } else { include_bytes!("../data/gfx950/convert.co") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Small {
    Fp8,
    Bf8,
    Fp6,
    Bf6,
    Fp4,
    /// gfx1250's unsigned E5M3 (bias 15, no infinity, NaN 0xFF), sign-free here; see `e5m3`.
    E5m3,
}
use Small::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Src {
    F32,
    F16,
    Bf16,
}

/// Width, mantissa bits, bias, smallest and largest normal exponent, NaN code, out-of-range code.
fn params(f: Small) -> (u32, u32, i32, i32, i32, u32, u32) {
    match f {
        Fp8 => (8, 3, 7, -6, 8, 0x7F, 0x7F),
        Bf8 => (8, 2, 15, -14, 15, 0x7E, 0x7B),
        Fp6 => (6, 3, 1, 0, 2, 0x1F, 0x1F),
        Bf6 => (6, 2, 3, -2, 4, 0x1F, 0x1F),
        Fp4 => (4, 1, 1, 0, 2, 0x7, 0x7),
        E5m3 => (8, 3, 15, -14, 16, 0xFF, 0xFF),
    }
}

/// The small-float code of the `src` value `bits`, its exponent less `field - 127` (an E8M0 scale; 255 is NaN),
/// to nearest even or stochastically with `seed` (amd_hip_ocp_host.hpp's MX path, in the source's precision).
fn encode(bits: u32, src: Src, field: u32, seed: Option<u32>, to: Small) -> u32 {
    let (sman, sexp, sbias) = match src {
        Src::F32 => (23u32, 8u32, 127i32),
        Src::F16 => (10, 5, 15),
        Src::Bf16 => (7, 8, 127),
    };
    let (w, mb, bias, min, max, nan, over) = params(to);
    let sign = (bits >> (sman + sexp) & 1) << (w - 1);
    let (ef, mut man) = (bits >> sman & ((1 << sexp) - 1), bits & ((1 << sman) - 1));
    if (ef == (1 << sexp) - 1 && man != 0) || field == 255 {
        return sign | nan;
    }
    if ef == (1 << sexp) - 1 {
        return sign | over;
    }
    if ef == 0 && man == 0 {
        return sign;
    }
    let mut e = if ef == 0 { 1 - sbias } else { ef as i32 - sbias };
    if ef == 0 {
        while man & (1 << sman) == 0 {
            man <<= 1;
            e -= 1;
        }
        man &= (1 << sman) - 1;
    }
    e -= field as i32 - 127;
    if e > max {
        return sign | over;
    }
    let (sub, mut exp, mut m);
    if let Some(seed) = seed {
        if e >= min {
            (sub, exp, m) = (false, e, man);
        } else {
            let diff = (min - e) as u32;
            (sub, exp, m) = (true, 0, if diff >= 32 { 0 } else { (man | 1 << sman) >> diff });
        }
        m += seed >> ((32 - sman) + mb);
        if m >= 1 << sman {
            exp += 1;
        }
        m = (m >> (sman - mb)) & ((1 << mb) - 1);
    } else {
        let (mut src_m, mut sticky) = (man, 0);
        if e >= min {
            (sub, exp, m) = (false, e, man >> (sman - mb));
        } else {
            let diff = (min - e) as u32;
            if diff >= 32 {
                src_m = 0;
            } else {
                src_m = man | 1 << sman;
                sticky = src_m & ((1 << diff) - 1);
                src_m >>= diff;
            }
            (sub, exp, m) = (true, 0, (src_m >> (sman - mb)) & ((1 << mb) - 1));
        }
        let rbs = sman - mb - 1;
        let round = src_m >> rbs & 1 == 1;
        sticky |= src_m & ((1 << rbs) - 1);
        if round && (sticky != 0 || m & 1 == 1) {
            m += 1;
            if m & (1 << mb) != 0 {
                exp += 1;
            }
            m &= (1 << mb) - 1;
        }
    }
    if exp > max {
        return sign | over;
    }
    let biased = if sub { exp } else { exp + bias } as u32;
    sign | biased << mb | m
}

/// The E5M3 code of the f32 `bits` (CDNA5 ISA 7.12's table; overflow NaN as FP8's with FP16_OVFL 0): a NaN is
/// 0xFF, a negative value 0 (the format has no sign; the ISA does not say, zlocm saturates as to unsigned).
fn e5m3(bits: u32, seed: Option<u32>) -> u32 {
    if bits & 0x7fff_ffff > 0x7f80_0000 {
        0xFF
    } else if bits >> 31 == 1 {
        0
    } else {
        encode(bits, Src::F32, 127, seed, E5m3)
    }
}

/// The value of the E5M3 `code`.
fn e5m3_value(code: u32) -> f64 {
    let (e, m) = (code >> 3 & 31, (code & 7) as f64);
    match (code & 0xff, e) {
        (0xFF, _) => f64::NAN,
        (_, 0) => m * 2f64.powi(-17),
        _ => (1.0 + m / 8.0) * 2f64.powi(e as i32 - 15),
    }
}

fn prng(x: u32) -> u32 {
    x << 1 ^ if x >> 31 == 1 { 197 } else { 0 }
}

/// The seed of value `k`: V_PRNG_B32 applied k times (gfx950), or the 16-bit half k % 2 of it applied k / 2 times
/// as a seed's top half (gfx1250's 8- and 16-value forms).
fn seed_of(seed: u32, k: usize, halves: bool) -> u32 {
    let steps = if halves { k / 2 } else { k };
    let r = (0..steps).fold(seed, |r, _| prng(r));
    if halves { (r >> (16 * (k % 2)) & 0xFFFF) << 16 } else { r }
}

/// `codes` of `bits` each packed from bit 0 into `words` words.
fn pack(codes: &[u32], bits: u32) -> Vec<u32> {
    let mut out = vec![0u32; (codes.len() as u32 * bits).div_ceil(32) as usize];
    for (k, &c) in codes.iter().enumerate() {
        let at = k as u32 * bits;
        out[(at / 32) as usize] |= c << (at % 32);
        if at % 32 + bits > 32 {
            out[(at / 32) as usize + 1] |= c >> (32 - at % 32);
        }
    }
    out
}

/// `x` rounded to an f16, to nearest even or toward zero (`rtz`, which keeps overflow at the largest finite).
fn to_f16(x: f64, rtz: bool) -> u16 {
    let s = if x.is_sign_negative() { 0x8000 } else { 0 };
    if x.is_nan() {
        return 0x7e00;
    }
    let a = x.abs();
    let round = |q: f64| {
        if rtz {
            q.floor()
        } else {
            let f = q.floor();
            let d = q - f;
            if d > 0.5 || (d == 0.5 && f % 2.0 == 1.0) { f + 1.0 } else { f }
        }
    };
    if a.is_infinite() {
        return s | 0x7c00;
    }
    let code = if a < 2f64.powi(-14) {
        round(a * 2f64.powi(24)) as u16
    } else {
        let e = a.log2().floor() as i32;
        let e = if 2f64.powi(e) > a {
            e - 1
        } else if 2f64.powi(e + 1) <= a {
            e + 1
        } else {
            e
        };
        let m = round(a / 2f64.powi(e) * 1024.0) as u32;
        let (e, m) = if m == 2048 { (e + 1, 1024) } else { (e, m) };
        if e > 15 {
            return s | if rtz { 0x7bff } else { 0x7c00 };
        }
        ((e + 15) as u32 * 1024 + m - 1024) as u16
    };
    s | code
}

/// The value 2^(field - 127) of an E8M0 scale field (NaN for 255).
fn scale_value(field: u32) -> f64 {
    if field == 255 { f64::NAN } else { 2f64.powi(field as i32 - 127) }
}

/// The f32 (bits) the small-float `code` times the scale `field` is.
fn decode(code: u32, from: Small, field: u32) -> f64 {
    let v = match from {
        Fp8 | Bf8 => from_fp8(code, from == Bf8) as f64,
        Fp6 => minifloat(code as u64, 6, 3, 1),
        Bf6 => minifloat(code as u64, 6, 2, 3),
        Fp4 => minifloat(code as u64, 4, 1, 1),
        E5m3 => e5m3_value(code),
    };
    v * scale_value(field)
}

/// Equal 16-bit floats, any NaN matching any NaN.
fn same16(g: u32, w: u32, exp_mask: u32) -> bool {
    let nan = |x: u32| x & exp_mask == exp_mask && x & 0x7fff & !exp_mask != 0;
    g == w || (nan(g) && nan(w))
}

/// Equal words of two f16s or bf16s.
fn same_halves(g: u32, w: u32, bf: bool) -> bool {
    let m = if bf { 0x7f80 } else { 0x7c00 };
    same16(g & 0xffff, w & 0xffff, m) && same16(g >> 16, w >> 16, m)
}

/// `cur` with `len` bits at `at` replaced by `v`.
fn put(cur: u32, v: u32, at: u32, len: u32) -> u32 {
    let mask = ((1u64 << len) - 1) as u32;
    cur & !(mask << at) | (v & mask) << at
}

/// Values over the small floats' ranges (exponents -30..30), specials, and f16/bf16 halves of interest in the
/// high halves; seeds; scales mostly near 1, some at the range's ends and NaN.
fn inputs() -> (Vec<u32>, Vec<u32>) {
    let r = xorshift(3 * N, 0x2545_F491);
    let mut a: Vec<u32> = [
        0.0f32,
        -0.0,
        1.0,
        -1.5,
        448.0,
        470.0,
        57344.0,
        61440.0,
        6.0,
        7.5,
        28.0,
        0.25,
        0.0625,
        3.0e-7,
        65504.0,
        65520.0,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        -f32::NAN,
        f32::from_bits(1),
    ]
    .iter()
    .map(|v| v.to_bits())
    .collect();
    let first_boundary = a.len();
    for (format, last_finite) in [(Fp4, 7), (Fp6, 31), (Bf6, 31), (Fp8, 126), (Bf8, 123)] {
        let normal = 1 << params(format).1;
        for lower in [0, 1, normal - 1, normal, last_finite - 1] {
            let midpoint = ((decode(lower, format, 127) + decode(lower + 1, format, 127)) / 2.0) as f32;
            let bits = midpoint.to_bits();
            for edge in [bits - 1, bits, bits + 1] {
                a.extend([edge, edge | 0x8000_0000]);
            }
        }
    }
    let end_boundary = a.len();
    a.extend((a.len()..N).map(|k| {
        let x = r[k];
        (x & 0x807f_ffff) | (97 + (x >> 8) % 61) << 23
    }));
    let fields = [0u32, 1, 255, 254, 127, 128, 126];
    let b = (0..N)
        .map(|k| {
            let x = r[N + k];
            let f = if (first_boundary + 1..=end_boundary).contains(&k) {
                // Lane k - 1 reads this field. Keep its rounding boundary at unit scale.
                127
            } else if k % 5 == 0 {
                fields[(x % 7) as usize]
            } else {
                117 + r[2 * N + k] % 21
            };
            (x & 0x807f_ffff) | f << 23
        })
        .collect();
    (a, b)
}

struct Lane<'a> {
    a: &'a [u32],
    seed: u32,
    field: u32,
    i: usize,
}

impl Lane<'_> {
    fn new<'a>(a: &'a [u32], b: &[u32], i: usize) -> Lane<'a> {
        Lane { a, seed: b[i], field: b[(i + 1) % N] >> 23 & 0xff, i }
    }
    fn value(&self, k: usize) -> u32 {
        self.a[(self.i + 37 * k) % N]
    }
    /// Half k of the packed halves: value k's high half.
    fn half(&self, k: usize) -> u32 {
        self.value(k) >> 16
    }
}

#[test]
fn gfx950_stochastic_conversions() {
    if !have_device() || gfx1250() {
        return;
    }
    let (a, b) = inputs();
    let got = run_kernel(convert(), "sr_one", 1, N as u32, &a, &b, 16 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let (x, y, s, f) = (l.value(0), l.value(1), l.seed, l.field);
        let h = l.half(0) | l.half(1) << 16;
        let (hl, hh) = (h & 0xffff, h >> 16);
        let pre = |k: u32| 0x5a5a5a5a + k;
        let sr = |v, src, field, to| encode(v, src, field, Some(s), to);
        let fp4 = |v0, v1, src| sr(v0, src, f, Fp4) | encode(v1, src, f, Some(prng(s)), Fp4) << 4;
        let f16_of = |code, from, field| to_f16(decode(code, from, field), false) as u32;
        let bits = |v: f32| v.to_bits();
        let sr_f16 = {
            let t = if x & 0x7fff_ffff < 0x7f80_0000 { x.wrapping_add(s >> 19) } else { x };
            to_f16(f32::from_bits(t) as f64, true) as u32
        };
        let sr_bf16 = {
            let t = if x & 0x7fff_ffff < 0x7f80_0000 { x.wrapping_add(s >> 16) } else { x };
            t >> 16 | if x & 0x7fff_ffff > 0x7f80_0000 { 0x40 } else { 0 }
        };
        let want: [(u32, &str); 16] = [
            (put(pre(0), sr(x, Src::F32, 127, Fp8), 8, 8), "sr fp8"),
            (put(pre(1), sr(x ^ 0x8000_0000, Src::F32, 127, Bf8), 24, 8), "sr bf8 of -x"),
            (put(pre(2), sr_f16, 16, 16), "sr f16"),
            (put(pre(3), sr_bf16, 0, 16), "sr bf16"),
            (put(pre(4), sr(x, Src::F32, f, Fp8), 16, 8), "scaled sr fp8"),
            (put(pre(5), sr(x, Src::F32, f, Bf8), 0, 8), "scaled sr bf8"),
            (put(pre(6), sr(hh, Src::F16, f, Fp8), 24, 8), "scaled sr fp8 of f16 hi"),
            (put(pre(7), sr(hl, Src::Bf16, f, Bf8), 0, 8), "scaled sr bf8 of bf16"),
            (put(pre(8), sr(hl, Src::F16, f, Bf8), 8, 8), "scaled sr bf8 of f16"),
            (put(pre(9), sr(hh, Src::Bf16, f, Fp8), 0, 8), "scaled sr fp8 of bf16 hi"),
            (put(pre(10), fp4(x, y, Src::F32), 8, 8), "scaled sr fp4 of f32"),
            (put(pre(11), fp4(hl, hh, Src::F16), 24, 8), "scaled sr fp4 of f16"),
            (put(pre(12), fp4(hl, hh, Src::Bf16), 0, 8), "scaled sr fp4 of bf16"),
            (put(pre(13), f16_of(x >> 16 & 0xff, Fp8, f), 16, 16), "scaled fp8 byte 2 to f16 hi"),
            (put(pre(14), f16_of(x >> 24, Bf8, f), 0, 16), "scaled bf8 byte 3 to f16"),
            (put(pre(15), f16_of(x & 0xff, Fp8, f), 0, 16), "scaled fp8 byte 0 to f16"),
        ];
        for (k, (w, what)) in want.iter().enumerate() {
            let g = got[16 * i + k];
            let ok = if k >= 13 || k == 2 { same_halves(g, *w, false) } else { g == *w };
            assert!(
                ok,
                "lane {i} {what}: x {:#x} ({}) h {h:#x} seed {s:#x} scale {f}: {g:#x}, not {w:#x}",
                x,
                bits(f32::from_bits(x))
            );
        }
    }
}

#[test]
fn gfx950_fp4_to_nearest() {
    if !have_device() || gfx1250() {
        return;
    }
    let (a, b) = inputs();
    // NaN, -NaN (lanes 18, 19) and NaN scales (field 255) are among the inputs: all give the sign | 7.
    assert!(encode(a[19], Src::F32, 127, None, Fp4) == 0xF && encode(a[18], Src::F16, 255, None, Fp4) == 0x7);
    let got = run_kernel(convert(), "fp4_rne", 1, N as u32, &a, &b, 3 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let (x, y, f) = (l.value(0), l.value(1), l.field);
        let (hl, hh) = (l.half(0), l.half(1));
        let fp4 = |v0, v1, src| encode(v0, src, f, None, Fp4) | encode(v1, src, f, None, Fp4) << 4;
        let pre = |k: u32| 0x5a5a5a5a + k;
        let want = [
            (put(pre(0), fp4(x, y, Src::F32), 8, 8), "fp4 of f32"),
            (put(pre(1), fp4(hl, hh, Src::F16), 16, 8), "fp4 of f16"),
            (put(pre(2), fp4(hl, hh, Src::Bf16), 24, 8), "fp4 of bf16"),
        ];
        for (k, (w, what)) in want.iter().enumerate() {
            let g = got[3 * i + k];
            assert_eq!(g, *w, "lane {i} {what}: x {x:#x} y {y:#x} scale {f}: {g:#x}, not {w:#x}");
        }
    }
}

#[test]
fn gfx950_dpp() {
    if !have_device() || gfx1250() {
        return;
    }
    let (a, b) = inputs();
    let got = run_kernel(convert(), "dpp", 1, N as u32, &a, &b, 8 * N);
    let f8 = |v: u32, byte: u32, bf8| from_fp8(v >> (8 * byte), bf8).to_bits();
    for i in 0..N {
        // Lane i reads lane `from` of its wave (every lane active, all reads in the wave of 64).
        let x = |from: usize| a[from % N];
        let (row, lane) = (i % 64 / 16, i % 16);
        let pre = |k: u32| 0x5a5a5a5a + k;
        let shr = if lane >= 1 { f8(x(i - 1), 0, true) } else { pre(1) };
        let bcast = x(i - lane + 3);
        let mirror = x(i - i % 4 + 3 - i % 4);
        let masked = |w: u32, k| if row % 2 == 0 { w } else { pre(k) };
        let want: [(u32, &str); 8] = [
            (f8(x(i ^ 1), 0, false), "fp8 quad_perm"),
            (shr, "bf8 row_shr:1"),
            (f8(bcast, 0, false), "pk fp8 row_newbcast:3, low"),
            (f8(bcast, 1, false), "pk fp8 row_newbcast:3, high"),
            (masked(f8(mirror, 0, true), 4), "pk bf8 quad_perm:[3,2,1,0] row_mask:0x5, low"),
            (masked(f8(mirror, 1, true), 5), "pk bf8 quad_perm:[3,2,1,0] row_mask:0x5, high"),
            (0, "-"),
            (0, "-"),
        ];
        for (k, (w, what)) in want.iter().enumerate() {
            let g = got[8 * i + k];
            let ok = g == *w || (f32::from_bits(g).is_nan() && f32::from_bits(*w).is_nan());
            assert!(ok, "lane {i} {what}: {g:#x}, not {w:#x}");
        }
    }
}

#[test]
fn gfx950_source_modifiers() {
    if !have_device() || gfx1250() {
        return;
    }
    let (a, b) = inputs();
    let got = run_kernel(convert(), "mods", 1, N as u32, &a, &b, 15 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let (x, y, s, f) = (l.value(0), l.value(1), l.seed, l.field);
        let (hl, hh) = (l.half(0), l.half(1));
        let pre = |k: u32| 0x5a5a5a5a + k;
        let (nx, ay) = (x ^ 0x8000_0000, y & 0x7fff_ffff);
        let (nl, nh, al, ah) = (hl ^ 0x8000, hh ^ 0x8000, hl & 0x7fff, hh & 0x7fff);
        let rne = |v, src, to| encode(v, src, f, None, to);
        let sr_f16 = {
            let t = if nx & 0x7fff_ffff < 0x7f80_0000 { nx.wrapping_add(s >> 19) } else { nx };
            to_f16(f32::from_bits(t) as f64, true) as u32
        };
        let sr_f16_of = |v: u32| {
            let t = if v & 0x7fff_ffff < 0x7f80_0000 { v.wrapping_add(s >> 19) } else { v };
            to_f16(f32::from_bits(t) as f64, true) as u32
        };
        // The f64 (value 0 low, value 1 high) of lane `j`, read through row_newbcast.
        let f64_of = |j: usize| f64::from_bits(a[j % N] as u64 | (a[(j + 37) % N] as u64) << 32);
        let row = i - i % 16;
        let want: [(u32, &str); 15] = [
            (put(pre(0), encode(nl, Src::F16, f, Some(s), Fp8), 0, 8), "scaled sr fp8 of -f16"),
            (put(pre(1), encode(ah, Src::Bf16, f, Some(s), Bf8), 0, 8), "scaled sr bf8 of |bf16 hi|"),
            (put(pre(2), rne(nl, Src::F16, Fp8) | rne(nh, Src::F16, Fp8) << 8, 0, 16), "scaled fp8 pair of -f16"),
            (put(pre(3), rne(al, Src::Bf16, Fp8) | rne(ah, Src::Bf16, Fp8) << 8, 0, 16), "scaled fp8 pair of |bf16|"),
            (put(pre(4), rne(nl, Src::F16, Fp4) | rne(nh, Src::F16, Fp4) << 4, 0, 8), "scaled fp4 pair of -f16"),
            (put(pre(5), rne(nx, Src::F32, Fp4) | rne(ay, Src::F32, Fp4) << 4, 0, 8), "scaled fp4 of -x, |y|"),
            (
                put(
                    pre(6),
                    encode(nl, Src::F16, f, Some(s), Fp4) | encode(nh, Src::F16, f, Some(prng(s)), Fp4) << 4,
                    0,
                    8,
                ),
                "scaled sr fp4 pair of -f16",
            ),
            (
                put(pre(7), encode(nx, Src::F32, 127, None, Fp8) | encode(ay, Src::F32, 127, None, Fp8) << 8, 0, 16),
                "fp8 pair of -x, |y|",
            ),
            (put(pre(8), sr_f16, 0, 16), "sr f16 of -x"),
            (
                put(pre(9), rne(0xbf80_0000, Src::F32, Fp8) | rne(x, Src::F32, Fp8) << 8, 0, 16),
                "scaled fp8 pair of -1.0, x",
            ),
            (
                put(pre(10), rne(0x3f00_0000, Src::F32, Fp4) | rne(nx, Src::F32, Fp4) << 4, 0, 8),
                "scaled fp4 of 0.5, -x",
            ),
            (put(pre(11), sr_f16_of(0x3e22_f983), 0, 16), "sr f16 of 1/(2 pi)"),
            (put(pre(12), (0x4000_0000 + (s >> 16)) >> 16, 0, 16), "sr bf16 of 2.0"),
            ((f64_of(row + 1) as f32).to_bits(), "f32 of f64 row_newbcast:1"),
            ((-f64_of(row + 2)) as i32 as u32, "i32 of -f64 row_newbcast:2"),
        ];
        for (k, (w, what)) in want.iter().enumerate() {
            let g = got[15 * i + k];
            let ok = match k {
                8 | 11 => same_halves(g, *w, false),
                13 => g == *w || (f32::from_bits(g).is_nan() && f32::from_bits(*w).is_nan()),
                _ => g == *w,
            };
            assert!(
                ok,
                "lane {i} {what}: x {x:#x} y {y:#x} halves {hl:#x} {hh:#x} seed {s:#x} scale {f}: {g:#x}, not {w:#x}"
            );
        }
    }
}

#[test]
fn gfx950_packs_of_32() {
    if !have_device() || gfx1250() {
        return;
    }
    let (a, b) = inputs();
    let got = run_kernel(convert(), "pk32_to", 1, N as u32, &a, &b, 72 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let (s, f) = (l.seed, l.field);
        let enc = |to, src, sr: bool, v: &dyn Fn(usize) -> u32| {
            let codes: Vec<u32> = (0..32).map(|k| encode(v(k), src, f, sr.then(|| seed_of(s, k, false)), to)).collect();
            pack(&codes, 6)
        };
        let val = |k| l.value(k);
        let half = |k| l.half(k);
        let pair = |k: usize| if k.is_multiple_of(2) { l.value(k / 2) } else { l.value(16 + k / 2) };
        let want = [
            (enc(Fp6, Src::F32, true, &val), "sr fp6 of f32"),
            (enc(Bf6, Src::F32, true, &val), "sr bf6 of f32"),
            (enc(Fp6, Src::F32, false, &pair), "2 x 16 fp6"),
            (enc(Bf6, Src::F32, false, &pair), "2 x 16 bf6"),
            (enc(Fp6, Src::F16, false, &half), "fp6 of f16"),
            (enc(Bf6, Src::F16, false, &half), "bf6 of f16"),
            (enc(Fp6, Src::Bf16, false, &half), "fp6 of bf16"),
            (enc(Bf6, Src::Bf16, false, &half), "bf6 of bf16"),
            (enc(Fp6, Src::F16, true, &half), "sr fp6 of f16"),
            (enc(Bf6, Src::F16, true, &half), "sr bf6 of f16"),
            (enc(Fp6, Src::Bf16, true, &half), "sr fp6 of bf16"),
            (enc(Bf6, Src::Bf16, true, &half), "sr bf6 of bf16"),
        ];
        for (k, (w, what)) in want.iter().enumerate() {
            let g = &got[72 * i + 6 * k..72 * i + 6 * k + 6];
            assert_eq!(g, &w[..], "lane {i} {what}: seed {s:#x} scale {f}");
        }
    }
    let got = run_kernel(convert(), "pk32_from", 1, N as u32, &a, &b, 128 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let f = l.field;
        let w: Vec<u32> = (0..6).map(|k| l.value(k)).collect();
        let code = |k: usize| {
            let at = 6 * k;
            let lo = w[at / 32] >> (at % 32);
            let hi = if at % 32 > 26 { w[at / 32 + 1] << (32 - at % 32) } else { 0 };
            (lo | hi) & 0x3f
        };
        let o = &got[128 * i..128 * i + 128];
        for (from, at32, at_f16, at_bf16) in [(Fp6, 0, 64, 80), (Bf6, 32, 96, 112)] {
            for k in 0..32 {
                let v = decode(code(k), from, f);
                let g = f32::from_bits(o[at32 + k]);
                assert!(
                    g.to_bits() == (v as f32).to_bits() || (g.is_nan() && v.is_nan()),
                    "lane {i} {from:?} {k} to f32: {g}, not {v}"
                );
                let (gh, gb) =
                    (o[at_f16 + k / 2] >> (16 * (k % 2)) & 0xffff, o[at_bf16 + k / 2] >> (16 * (k % 2)) & 0xffff);
                assert!(same16(gh, to_f16(v, false) as u32, 0x7c00), "lane {i} {from:?} {k} to f16: {gh:#x}");
                assert!(same16(gb, bf16(v as f32) as u32, 0x7f80), "lane {i} {from:?} {k} to bf16: {gb:#x}");
            }
        }
    }
}

#[test]
fn gfx1250_conversions() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (a, b) = inputs();
    let got = run_kernel(convert(), "small", 1, N as u32, &a, &b, 13 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let (x, y, s) = (l.value(0), l.value(1), l.seed);
        let h = l.half(0) | l.half(1) << 16;
        let (hl, hh) = (h & 0xffff, h >> 16);
        let pre = |k: u32| 0x5a5a5a5a + k;
        let sr = |v, src, to| encode(v, src, 127, Some(s), to);
        let rne = |v, to| encode(v, Src::F16, 127, None, to);
        let sr_half = |v: u32, r: u32, bf: bool| {
            let t = if v & 0x7fff_ffff < 0x7f80_0000 { v.wrapping_add(r) } else { v };
            if bf {
                t >> 16 | if v & 0x7fff_ffff > 0x7f80_0000 { 0x40 } else { 0 }
            } else {
                to_f16(f32::from_bits(t) as f64, true) as u32
            }
        };
        let f16_of = |code: u32, from| to_f16(decode(code & 0xff, from, 127), false) as u32;
        let want: [(u32, &str); 13] = [
            (put(pre(0), sr(x, Src::F32, Fp8), 8, 8), "sr fp8"),
            (put(pre(1), sr(x, Src::F32, Bf8), 24, 8), "sr bf8"),
            (put(pre(2), sr(hh, Src::F16, Fp8), 16, 8), "sr fp8 of f16 hi"),
            (put(pre(3), sr(hl, Src::F16, Bf8), 0, 8), "sr bf8 of f16"),
            (put(pre(4), rne(hl, Fp8) | rne(hh, Fp8) << 8, 16, 16), "fp8 pair of f16"),
            (put(pre(5), rne(hl ^ 0x8000, Bf8) | rne(hh ^ 0x8000, Bf8) << 8, 0, 16), "bf8 pair of -f16"),
            (sr_half(x, s & 0xffff, false) | sr_half(y, s >> 16, false) << 16, "sr f16 pair"),
            (sr_half(x, s & 0xffff, true) | sr_half(y, s >> 16, true) << 16, "sr bf16 pair"),
            (f16_of(x >> 16, Fp8) | f16_of(x >> 24, Fp8) << 16, "fp8 pair of word 1 to f16"),
            ((x & 0xff) << 8 | (x >> 8 & 0xff) << 24, "bf8 pair to f16"),
            (f16_of(x >> 8, Fp8), "fp8 byte 1 to f16"),
            (put(pre(11), f16_of(x >> 16, Bf8), 16, 16), "bf8 byte 2 to f16 hi"),
            (f16_of(x, Fp8), "fp8 byte 0 to f16 (VOP1)"),
        ];
        for (k, (w, what)) in want.iter().enumerate() {
            let g = got[13 * i + k];
            let ok = match k {
                6 | 8..=12 => same_halves(g, *w, false),
                7 => same_halves(g, *w, true),
                _ => g == *w,
            };
            assert!(ok, "lane {i} {what}: x {x:#x} y {y:#x} h {h:#x} seed {s:#x}: {g:#x}, not {w:#x}");
        }
    }
    let got = run_kernel(convert(), "sel", 1, N as u32, &a, &b, 14 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let (x, y, s) = (l.value(0), l.value(1), l.seed);
        let pre = |k: u32| 0x5a5a5a5a + k;
        let f8 = |byte: u32, bf8| from_fp8(x >> (8 * byte), bf8).to_bits();
        let e5 = |byte: u32| (e5m3_value(x >> (8 * byte)) as f32).to_bits();
        let want: [(u32, &str); 14] = [
            (f8(1, false), "fp8 byte_sel 1 to f32"),
            (f8(2, false), "fp8 byte_sel 2 to f32"),
            (f8(3, true), "bf8 byte_sel 3 to f32"),
            (f8(1, true), "bf8 byte_sel 1 to f32"),
            (put(pre(4), e5m3(x, Some(s)), 16, 8), "sr e5m3 into byte 2"),
            (put(pre(5), e5m3(y, Some(s)), 0, 8), "sr e5m3"),
            (put(pre(6), e5m3(x, None) | e5m3(y, None) << 8, 16, 16), "e5m3 pair into word 1"),
            (put(pre(7), e5m3(y, None) | e5m3(x, None) << 8, 0, 16), "e5m3 pair"),
            (e5(2), "e5m3 byte_sel 2 to f32"),
            (e5(0), "e5m3 byte 0 to f32"),
            (f8(2, false), "fp8 pair of word 1 to f32, low"),
            (f8(3, false), "fp8 pair of word 1 to f32, high"),
            (f8(2, true), "bf8 pair of word 1 to f32, low"),
            (f8(3, true), "bf8 pair of word 1 to f32, high"),
        ];
        for (k, (w, what)) in want.iter().enumerate() {
            let g = got[14 * i + k];
            let float = matches!(k, 0..=3 | 8..);
            let ok = g == *w || (float && f32::from_bits(g).is_nan() && f32::from_bits(*w).is_nan());
            assert!(ok, "lane {i} {what}: x {x:#x} y {y:#x} seed {s:#x}: {g:#x}, not {w:#x}");
        }
    }
    let got = run_kernel(convert(), "dpp", 1, N as u32, &a, &b, 10 * N);
    let f8 = |v: u32, byte: u32, bf8| from_fp8(v >> (8 * byte), bf8).to_bits();
    for i in 0..N {
        // Lane i reads lane `from` of its wave of 32, every lane active.
        let l = Lane::new(&a, &b, i);
        let (x, y, s) = (|from: usize| a[from % N], l.value(1), l.seed);
        let lane = i % 16;
        let pre = |k: u32| 0x5a5a5a5a + k;
        let rne = |v, to| encode(v, Src::F32, 127, None, to);
        let sr_half = |v: u32, r: u32, bf: bool| {
            let t = if v & 0x7fff_ffff < 0x7f80_0000 { v.wrapping_add(r) } else { v };
            if bf {
                t >> 16 | if v & 0x7fff_ffff > 0x7f80_0000 { 0x40 } else { 0 }
            } else {
                to_f16(f32::from_bits(t) as f64, true) as u32
            }
        };
        let rev8 = x(i - i % 8 + 7 - i % 8);
        let mirror = x(i - lane + 15 - lane);
        let bank = i % 16 / 4;
        let sr_f16 = sr_half(x(i ^ 2), s & 0xffff, false) | sr_half(y, s >> 16, false) << 16;
        let want: [(u32, &str); 10] = [
            (f8(x(i ^ 1), 0, false), "fp8 quad_perm"),
            (f8(rev8, 0, true), "bf8 dpp8"),
            (if lane >= 2 { f8(x(i - 2), 2, false) } else { pre(2) }, "fp8 byte 2 row_shr:2"),
            (f8(x(i ^ 1), 1, true), "bf8 byte 1 dpp8"),
            (
                if bank % 2 == 0 { put(pre(4), rne(mirror, Fp8) | rne(y, Fp8) << 8, 16, 16) } else { pre(4) },
                "fp8 pair row_mirror bank_mask:0x5",
            ),
            (put(pre(5), rne(x(i ^ 2), Bf8) | rne(y, Bf8) << 8, 0, 16), "bf8 pair dpp8"),
            (if i % 32 < 16 { sr_f16 } else { pre(6) }, "sr f16 pair row_mask:0x1"),
            (sr_half(rev8, s & 0xffff, true) | sr_half(y, s >> 16, true) << 16, "sr bf16 pair dpp8"),
            (if lane < 15 { f8(x(i + 1), 3, false) } else { 0 }, "fp8 byte 3 row_shl:1 bound_ctrl"),
            (put(pre(9), e5m3(x(i ^ 1), None) | e5m3(y, None) << 8, 0, 16), "e5m3 pair quad_perm"),
        ];
        for (k, (w, what)) in want.iter().enumerate() {
            let g = got[10 * i + k];
            let ok = match k {
                6 => same_halves(g, *w, false),
                7 => same_halves(g, *w, true),
                0..=3 | 8 => g == *w || (f32::from_bits(g).is_nan() && f32::from_bits(*w).is_nan()),
                _ => g == *w,
            };
            assert!(ok, "lane {i} {what}: {g:#x}, not {w:#x}");
        }
    }
    let got = run_kernel(convert(), "nulls", 1, N as u32, &a, &b, 21 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let (s, f) = (l.seed, l.field);
        let mut want = pack(&[encode(0, Src::F32, f, None, Fp8); 8], 8);
        want.extend(pack(
            &(0..16).map(|k| encode(0, Src::F16, f, Some(seed_of(s, k, true)), Bf6)).collect::<Vec<_>>(),
            6,
        ));
        assert_eq!(&got[21 * i..21 * i + 5], &want[..], "lane {i} null to fp8 / bf6: scale {f}");
        // The E8M0 scale byte: of the scale word of lane i % 16 of the wave, byte 0 (8-bit) or, for 6-bit floats,
        // byte 1 in lanes 16-31.
        let word = b[(i - i % 32 + i % 16 + 1) % N];
        let nan8 = word & 0xff == 0xff;
        let nan6 = word >> (8 * (i % 32 / 16)) & 0xff == 0xff;
        for k in 0..8 {
            let g = got[21 * i + 5 + k];
            assert!(if nan8 { f32::from_bits(g).is_nan() } else { g == 0 }, "lane {i} null fp8 to f32 {k}: {g:#x}");
            let g = got[21 * i + 13 + k];
            let w = if nan6 { 0x7e007e00 } else { 0 };
            assert!(same_halves(g, w, false), "lane {i} null bf6 to f16 {k}: {g:#x}");
        }
    }
    let got = run_kernel(convert(), "mods", 1, N as u32, &a, &b, 6 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let (x, y, s) = (l.value(0), l.value(1), l.seed);
        let (hl, hh) = (l.half(0), l.half(1));
        let pre = |k: u32| 0x5a5a5a5a + k;
        let rne = |v| encode(v, Src::F16, 127, None, Fp8);
        let sr_f16 = |v: u32, r: u32| {
            let t = if v & 0x7fff_ffff < 0x7f80_0000 { v.wrapping_add(r) } else { v };
            to_f16(f32::from_bits(t) as f64, true) as u32
        };
        let sr_bf16 = |v: u32, r: u32| {
            let t = if v & 0x7fff_ffff < 0x7f80_0000 { v.wrapping_add(r) } else { v };
            t >> 16 | if v & 0x7fff_ffff > 0x7f80_0000 { 0x40 } else { 0 }
        };
        let want: [(u32, &str); 6] = [
            (put(pre(0), encode(hl ^ 0x8000, Src::F16, 127, Some(s), Fp8), 0, 8), "sr fp8 of -f16"),
            (put(pre(1), encode(hh & 0x7fff, Src::F16, 127, Some(s), Bf8), 0, 8), "sr bf8 of |f16 hi|"),
            (put(pre(2), rne(hl & 0x7fff) | rne(hh & 0x7fff) << 8, 0, 16), "fp8 pair of |f16|"),
            (sr_f16(x ^ 0x8000_0000, s & 0xffff) | sr_f16(y & 0x7fff_ffff, s >> 16) << 16, "sr f16 pair of -x, |y|"),
            (sr_f16(0x3f00_0000, s & 0xffff) | sr_f16(0xbf80_0000, s >> 16) << 16, "sr f16 pair of 0.5, -1.0"),
            (
                sr_bf16(0x3e22_f983, s & 0xffff) | sr_bf16(x ^ 0x8000_0000, s >> 16) << 16,
                "sr bf16 pair of 1/(2 pi), -x",
            ),
        ];
        for (k, (w, what)) in want.iter().enumerate() {
            let g = got[6 * i + k];
            let ok = match k {
                3 | 4 => same_halves(g, *w, false),
                5 => same_halves(g, *w, true),
                _ => g == *w,
            };
            assert!(ok, "lane {i} {what}: x {x:#x} y {y:#x} halves {hl:#x} {hh:#x} seed {s:#x}: {g:#x}, not {w:#x}");
        }
    }
    let got = run_kernel(convert(), "pk", 1, N as u32, &a, &b, 66 * N);
    for i in 0..N {
        let l = Lane::new(&a, &b, i);
        let (s, f) = (l.seed, l.field);
        let mut want = Vec::new();
        let mut names = Vec::new();
        for sr in [false, true] {
            for (to, src, n) in [
                (Fp8, Src::F32, 8),
                (Bf8, Src::F32, 8),
                (Fp4, Src::F32, 8),
                (Fp8, Src::F16, 8),
                (Bf8, Src::F16, 8),
                (Fp8, Src::Bf16, 8),
                (Bf8, Src::Bf16, 8),
                (Fp4, Src::F16, 8),
                (Fp4, Src::Bf16, 8),
            ] {
                let codes: Vec<u32> = (0..n)
                    .map(|k| {
                        let v = if src == Src::F32 { l.value(k) } else { l.half(k) };
                        encode(v, src, f, sr.then(|| seed_of(s, k, true)), to)
                    })
                    .collect();
                let bits = params(to).0;
                want.extend(pack(&codes, bits));
                names.extend(std::iter::repeat_n(
                    format!("{}pk8 {to:?} of {src:?}", if sr { "sr " } else { "" }),
                    (n as u32 * bits / 32) as usize,
                ));
            }
        }
        for sr in [false, true] {
            for (to, src) in
                [(Fp6, Src::F32), (Bf6, Src::F32), (Fp6, Src::F16), (Bf6, Src::F16), (Fp6, Src::Bf16), (Bf6, Src::Bf16)]
            {
                let codes: Vec<u32> = (0..16)
                    .map(|k| {
                        let v = if src == Src::F32 { l.value(k) } else { l.half(k) };
                        encode(v, src, f, sr.then(|| seed_of(s, k, true)), to)
                    })
                    .collect();
                want.extend(pack(&codes, 6));
                names.extend(std::iter::repeat_n(format!("{}pk16 {to:?} of {src:?}", if sr { "sr " } else { "" }), 3));
            }
        }
        // The kernel's order: to nearest pk8, stochastic pk8, to nearest pk16, stochastic pk16.
        for (k, w) in want.iter().enumerate() {
            assert_eq!(got[66 * i + k], *w, "lane {i} word {k} ({}): seed {s:#x} scale {f}", names[k]);
        }
    }
}
