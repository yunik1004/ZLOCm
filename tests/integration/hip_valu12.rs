//! The kernels of tests/data/kernels/valu12.hip, one vector instruction each, run through zlocm and checked against
//! the CPU. Lane i of a kernel reads the 8 dwords a[8i..8i+8] and writes out[8i..]. The instructions both
//! architectures have run on both; the rest only as gfx1250 (`ZLOCM_ARCH=gfx1250`).

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use common::num::*;
use common::*;

const LANES: usize = 512;
const BLOCK: u32 = 256;

fn valu12() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/valu12.co") } else { include_bytes!("../data/gfx950/valu12.co") }
}

/// Runs `kernel` on the lanes' inputs `a` (M0 from `b[0]` where a kernel takes it) and returns each lane's 8 dwords.
fn run(kernel: &str, a: &[[u32; 8]], b: u32) -> Vec<[u32; 8]> {
    let flat: Vec<u32> = a.iter().flatten().copied().collect();
    let got = run_kernel(valu12(), kernel, (a.len() as u32).div_ceil(BLOCK), BLOCK, &flat, &[b], flat.len());
    got.chunks(8).map(|c| c.try_into().unwrap()).collect()
}

/// Whether to run: a GPU is there, and the instruction exists on the architecture the tests run as.
fn here(gfx1250_only: bool) -> bool {
    have_device() && (!gfx1250_only || gfx1250())
}

// Float formats, on bits.

#[derive(Clone, Copy, PartialEq)]
enum Fmt {
    F16,
    Bf16,
    F32,
    F64,
}

impl Fmt {
    /// (mantissa bits, exponent bits)
    fn layout(self) -> (u32, u32) {
        match self {
            Fmt::F16 => (10, 5),
            Fmt::Bf16 => (7, 8),
            Fmt::F32 => (23, 8),
            Fmt::F64 => (52, 11),
        }
    }
    fn width(self) -> u32 {
        let (m, e) = self.layout();
        m + e + 1
    }
    fn value(self, x: u64) -> f64 {
        match self {
            Fmt::F16 => from_f16(x as u16) as f64,
            Fmt::Bf16 => from_bf16(x as u16) as f64,
            Fmt::F32 => f32::from_bits(x as u32) as f64,
            Fmt::F64 => f64::from_bits(x),
        }
    }
    fn quiet(self) -> u64 {
        1 << (self.layout().0 - 1)
    }
    fn sign(self) -> u64 {
        1 << (self.width() - 1)
    }
    /// `x` rounded to this format, to nearest even.
    fn round(self, x: f64) -> u64 {
        let (m, e) = self.layout();
        let s = if x.is_sign_negative() { self.sign() } else { 0 };
        if x.is_nan() {
            return s | ((1 << e) - 1) << m | self.quiet();
        }
        let bias = (1 << (e - 1)) - 1;
        let a = x.abs();
        if a.is_infinite() || a >= 2f64.powi(bias + 1) {
            return s | ((1 << e) - 1) << m;
        }
        let exp = if a == 0.0 { 1 - bias } else { (a.log2().floor() as i32).max(1 - bias) };
        // `a` in units of the ulp at its exponent.
        let mut ex = exp;
        if a >= 2f64.powi(ex + 1) {
            ex += 1;
        }
        if a < 2f64.powi(ex) && ex > 1 - bias {
            ex -= 1;
        }
        let q = a / 2f64.powi(ex - m as i32);
        let r = q.round_ties_even() as u64;
        let bits = if ex == 1 - bias && r < 1 << m { r } else { (((ex + bias) as u64) << m) + r - (1 << m) };
        if bits >= ((1 << e) - 1) << m { s | ((1 << e) - 1) << m } else { s | bits }
    }
    /// A value of the format from the random `r`: a special one (zeros, infinities, quiet and signaling NaNs,
    /// subnormals, the largest) a third of the time, else a moderate one.
    fn sample(self, r: u32) -> u64 {
        let (m, e) = self.layout();
        let (q, inf, s) = (self.quiet(), ((1u64 << e) - 1) << m, self.sign());
        let special = [0, s, inf, s | inf, inf | q | 1, inf | 1, s | inf | q | 2, 1, s | 3, inf - 1, self.round(1.0)];
        if r.is_multiple_of(3) {
            return special[(r / 3) as usize % special.len()];
        }
        let bias = (1u64 << (e - 1)) - 1;
        let ex = bias - 6 + (r >> 8) as u64 % 12;
        let mant = (((r as u64) << 20) ^ ((r as u64) * 0x9E37_79B9)) & ((1 << m) - 1);
        (if r & 2 != 0 { s } else { 0 }) | ex << m | mant
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Sel {
    Minimum,
    Maximum,
    MinNum,
    MaxNum,
}

/// The selection of the ISA's minimum / maximum (NaN-propagating, quieted, signaling first) and minimumNumber /
/// maximumNumber (a NaN gives the other; both NaN, src0 quieted); -0 below +0.
fn pick(a: u64, b: u64, f: Fmt, sel: Sel) -> u64 {
    let (va, vb) = (f.value(a), f.value(b));
    let (na, nb) = (va.is_nan(), vb.is_nan());
    let max = matches!(sel, Sel::Maximum | Sel::MaxNum);
    let less = |x: f64, y: f64, xb: u64| x < y || (x == y && x == 0.0 && xb & f.sign() != 0);
    let first = if max { less(vb, va, b) } else { less(va, vb, a) };
    let r = if first { a } else { b };
    match sel {
        Sel::MinNum | Sel::MaxNum => match (na, nb) {
            (true, true) => a | f.quiet(),
            (true, false) => b,
            (false, true) => a,
            _ => r,
        },
        _ => {
            let (sa, sb) = (na && a & f.quiet() == 0, nb && b & f.quiet() == 0);
            if nb && (!na || (sb && !sa)) {
                b | f.quiet()
            } else if na {
                a | f.quiet()
            } else {
                r
            }
        }
    }
}

fn lanes_of(seed: u32, f: impl Fn(&[u32]) -> [u32; 8]) -> Vec<[u32; 8]> {
    let r = xorshift(8 * LANES, seed.wrapping_mul(2654435761) | 1);
    r.chunks(8).map(f).collect()
}

/// Checks `kernel`: `want` gives each lane's expected first `words` dwords from its inputs.
fn check(kernel: &str, a: &[[u32; 8]], b: u32, words: usize, want: impl Fn(usize, &[u32; 8]) -> Vec<u32>) {
    let got = run(kernel, a, b);
    for (l, (x, g)) in a.iter().zip(&got).enumerate() {
        let w = want(l, x);
        assert_eq!(&g[..words], &w[..], "{kernel} lane {l}: inputs {x:08x?}");
    }
}

/// `check` of an f32 result computed by arithmetic, whose NaN bits are the GPU's: any NaN matches a NaN.
fn check_f32(kernel: &str, a: &[[u32; 8]], want: impl Fn(&[u32; 8]) -> f32) {
    let got = run(kernel, a, 0);
    for (x, g) in a.iter().zip(&got) {
        let (g, w) = (f32::from_bits(g[0]), want(x));
        assert!(g.to_bits() == w.to_bits() || g.is_nan() && w.is_nan(), "{kernel}{x:08x?}: {g:e}, want {w:e}");
    }
}

/// 16-bit float inputs (both halves) for a three-source selection, a quarter of them equal or zeros of either sign.
fn halves(f: Fmt) -> Vec<[u32; 8]> {
    lanes_of(7, |r| {
        let mut w = [0u32; 8];
        for k in 0..3 {
            let lo = f.sample(r[k]) as u32;
            let hi = f.sample(r[k + 3].rotate_left(7)) as u32;
            w[k] = lo | hi << 16;
        }
        if r[6] % 4 == 0 {
            w[1] = w[0] ^ if r[6] & 16 != 0 { 0x8000_8000 & (w[0] | 0x7FFF_7FFF) } else { 0 };
        }
        w[3] = r[7];
        w
    })
}

fn sel_of(op: &str) -> (Sel, Sel) {
    use Sel::*;
    match op {
        "minimum" | "minimum3" => (Minimum, Minimum),
        "maximum" | "maximum3" => (Maximum, Maximum),
        "minimummaximum" => (Minimum, Maximum),
        "maximumminimum" => (Maximum, Minimum),
        "minmax_num" => (MinNum, MaxNum),
        "maxmin_num" => (MaxNum, MinNum),
        "min3_num" | "min_num" => (MinNum, MinNum),
        _ => (MaxNum, MaxNum),
    }
}

/// op of `s` in format `f`: two sources when `two`, else three.
fn select(op: &str, s: [u64; 3], f: Fmt, two: bool) -> u64 {
    let (x, y) = sel_of(op);
    let r = pick(s[0], s[1], f, x);
    if two { r } else { pick(r, s[2], f, y) }
}

#[test]
fn minimum_and_maximum_of_f32() {
    for (kernel, two, only) in [
        ("minimum3_f32", false, false),
        ("maximum3_f32", false, false),
        ("minimum_f32", true, true),
        ("maximum_f32", true, true),
        ("minimummaximum_f32", false, true),
        ("maximumminimum_f32", false, true),
        ("minmax_num_f32", false, true),
        ("maxmin_num_f32", false, true),
    ] {
        if !here(only) {
            continue;
        }
        let op = kernel.strip_suffix("_f32").unwrap();
        let a = lanes_of(1, |r| {
            let mut w = [0u32; 8];
            for k in 0..3 {
                w[k] = Fmt::F32.sample(r[k]) as u32;
            }
            if r[5] % 4 == 0 {
                w[1] = w[0] ^ (r[5] & 0x8000_0000);
            }
            w
        });
        check(kernel, &a, 0, 1, |_, x| vec![select(op, [x[0] as u64, x[1] as u64, x[2] as u64], Fmt::F32, two) as u32]);
    }
}

#[test]
fn maximum3_with_modifiers() {
    if !here(false) {
        return;
    }
    let a = lanes_of(2, |r| [r[0] % 3000 * 0x0004_0000, r[1], r[2] % 0x3F80_0000, 0, 0, 0, 0, 0]);
    check("maximum3_f32_mods", &a, 0, 1, |_, x| {
        let s = [(x[0] ^ 0x8000_0000) as u64, (x[1] & 0x7FFF_FFFF) as u64, x[2] as u64];
        let r = f32::from_bits(select("maximum3", s, Fmt::F32, false) as u32);
        // Clamp to [0, 1]; a NaN becomes 0.
        vec![if r.is_nan() { 0 } else { r.clamp(0.0, 1.0).to_bits() }]
    });
}

#[test]
fn minimum_and_maximum_of_f16() {
    for (kernel, two) in [
        ("minimum_f16", true),
        ("maximum_f16", true),
        ("minimum3_f16", false),
        ("maximum3_f16", false),
        ("minimummaximum_f16", false),
        ("maximumminimum_f16", false),
        ("minmax_num_f16", false),
        ("maxmin_num_f16", false),
    ] {
        if !here(true) {
            return;
        }
        let op = kernel.strip_suffix("_f16").unwrap();
        check(kernel, &halves(Fmt::F16), 0, 1, |_, x| {
            let s = [0, 1, 2].map(|k| (x[k] & 0xFFFF) as u64);
            // The high half of the destination is kept.
            vec![x[3] & 0xFFFF_0000 | select(op, s, Fmt::F16, two) as u32]
        });
    }
}

#[test]
fn op_sel_picks_halves() {
    if !here(true) {
        return;
    }
    // v_minimum_f16 d.h = minimum(src0.l, -src1.h).
    check("minimum_f16_sel", &halves(Fmt::F16), 0, 1, |_, x| {
        let s = [(x[0] & 0xFFFF) as u64, ((x[1] >> 16) ^ 0x8000) as u64, 0];
        vec![x[3] & 0xFFFF | (select("minimum", s, Fmt::F16, true) as u32) << 16]
    });
}

#[test]
fn packed_selections() {
    for (kernel, fmt, two, only) in [
        ("pk_minimum3_f16", Fmt::F16, false, false),
        ("pk_maximum3_f16", Fmt::F16, false, false),
        ("pk_minimum_f16", Fmt::F16, true, true),
        ("pk_maximum_f16", Fmt::F16, true, true),
        ("pk_min3_num_f16", Fmt::F16, false, true),
        ("pk_max3_num_f16", Fmt::F16, false, true),
        ("pk_min_num_bf16", Fmt::Bf16, true, true),
        ("pk_max_num_bf16", Fmt::Bf16, true, true),
    ] {
        if !here(only) {
            continue;
        }
        let op = kernel[3..].rsplit_once('_').unwrap().0;
        check(kernel, &halves(fmt), 0, 1, |_, x| {
            let half = |h: u32| select(op, [0, 1, 2].map(|k| (x[k] >> h & 0xFFFF) as u64), fmt, two) as u32;
            vec![half(0) | half(16) << 16]
        });
    }
}

#[test]
fn packed_op_sel_and_neg() {
    if !here(false) {
        return;
    }
    // op_sel:[1,0,0] op_sel_hi:[0,1,0] neg_lo:[0,1,0]: low = max3(a.h, -b.l, c.l), high = max3(a.l, b.h, c.l).
    check("pk_maximum3_f16_sel", &halves(Fmt::F16), 0, 1, |_, x| {
        let lo = select(
            "maximum3",
            [(x[0] >> 16) as u64, (x[1] & 0xFFFF ^ 0x8000) as u64, (x[2] & 0xFFFF) as u64],
            Fmt::F16,
            false,
        );
        let hi =
            select("maximum3", [(x[0] & 0xFFFF) as u64, (x[1] >> 16) as u64, (x[2] & 0xFFFF) as u64], Fmt::F16, false);
        vec![lo as u32 | (hi as u32) << 16]
    });
}

#[test]
fn minimum_and_maximum_of_f64() {
    for kernel in ["minimum_f64", "maximum_f64"] {
        if !here(true) {
            return;
        }
        let a = lanes_of(3, |r| {
            let x = Fmt::F64.sample(r[0]);
            let y = if r[4] % 4 == 0 { x ^ (r[4] as u64 & 1) << 63 } else { Fmt::F64.sample(r[1]) };
            [x as u32, (x >> 32) as u32, y as u32, (y >> 32) as u32, 0, 0, 0, 0]
        });
        check(kernel, &a, 0, 2, |_, w| {
            let (x, y) = (w[0] as u64 | (w[1] as u64) << 32, w[2] as u64 | (w[3] as u64) << 32);
            let r = select(&kernel[..7], [x, y, 0], Fmt::F64, true);
            vec![r as u32, (r >> 32) as u32]
        });
    }
}

/// bf16 or f16 inputs of moderate magnitude in both halves of three dwords.
fn arithmetic(f: Fmt, seed: u32) -> Vec<[u32; 8]> {
    lanes_of(seed, |r| {
        let v = |x: u32| f.round(((x % 2001) as f64 - 1000.0) / 64.0) as u32;
        [v(r[0]) | v(r[0] >> 11) << 16, v(r[1]) | v(r[1] >> 11) << 16, v(r[2]) | v(r[2] >> 11) << 16, r[3], 0, 0, 0, 0]
    })
}

#[test]
fn packed_bf16_arithmetic() {
    if !here(true) {
        return;
    }
    let f = Fmt::Bf16;
    let v = |x: u32, h: u32| f.value((x >> h & 0xFFFF) as u64);
    for (kernel, op) in [
        ("pk_fma_bf16", (|a, b, c| a * b + c) as fn(f64, f64, f64) -> f64),
        ("pk_add_bf16", |a, b, _| a + b),
        ("pk_mul_bf16", |a, b, _| a * b),
    ] {
        check(kernel, &arithmetic(f, 4), 0, 1, |_, x| {
            let half = |h| f.round(op(v(x[0], h), v(x[1], h), v(x[2], h))) as u32;
            vec![half(0) | half(16) << 16]
        });
    }
    // op_sel:[1,0,0] neg_lo:[1,0,0] neg_hi:[0,0,1] clamp.
    check("pk_fma_bf16_mods", &arithmetic(f, 5), 0, 1, |_, x| {
        let lo = (-v(x[0], 16) * v(x[1], 0) + v(x[2], 0)).clamp(0.0, 1.0);
        let hi = (v(x[0], 16) * v(x[1], 16) - v(x[2], 16)).clamp(0.0, 1.0);
        vec![f.round(lo) as u32 | (f.round(hi) as u32) << 16]
    });
}

#[test]
fn packed_fmac_f16() {
    if !here(false) {
        return;
    }
    let f = Fmt::F16;
    let a: Vec<[u32; 8]> = arithmetic(f, 6)
        .into_iter()
        .map(|mut w| {
            w[3] = w[2];
            w
        })
        .collect();
    check("pk_fmac_f16", &a, 0, 1, |_, x| {
        let half = |h: u32| {
            let v = |w: u32| f.value((w >> h & 0xFFFF) as u64);
            f.round(v(x[0]) * v(x[1]) + v(x[3])) as u32
        };
        vec![half(0) | half(16) << 16]
    });
}

/// Ulps between two bit patterns of one sign.
fn ulps(a: u64, b: u64) -> u64 {
    a.abs_diff(b)
}

/// tanh as CDNA5's pseudocode bounds it: |x| below 1/1024, 1 from 8 on, negated if x < 0 (so -0 gives +0).
fn tanh(x: f64) -> f64 {
    let a = x.abs();
    let t = if a < 1.0 / 1024.0 {
        a
    } else if a >= 8.0 {
        1.0
    } else {
        a.tanh()
    };
    if x < 0.0 { -t } else { t }
}

#[test]
fn transcendentals() {
    if !here(true) {
        return;
    }
    use std::f64::consts::PI;
    for (kernel, fmt, op, lo, hi, tol) in [
        ("tanh_f32", Fmt::F32, tanh as fn(f64) -> f64, -12.0, 12.0, 3),
        ("tanh_f16", Fmt::F16, tanh, -6.0, 6.0, 1),
        ("tanh_bf16", Fmt::Bf16, tanh, -6.0, 6.0, 1),
        ("rcp_bf16", Fmt::Bf16, |x| 1.0 / x, -100.0, 100.0, 1),
        ("sqrt_bf16", Fmt::Bf16, |x| x.sqrt(), 0.0, 1000.0, 1),
        ("rsq_bf16", Fmt::Bf16, |x| 1.0 / x.sqrt(), 0.001, 1000.0, 1),
        ("log_bf16", Fmt::Bf16, |x| x.log2(), 0.001, 1000.0, 1),
        ("exp_bf16", Fmt::Bf16, |x| x.exp2(), -20.0, 20.0, 1),
        ("sin_bf16", Fmt::Bf16, |x| (2.0 * PI * x).sin(), -0.5, 0.5, 1),
        ("cos_bf16", Fmt::Bf16, |x| (2.0 * PI * x).cos(), -0.5, 0.5, 1),
    ] {
        let is_tanh = kernel.starts_with("tanh");
        let a = lanes_of(8, |r| {
            let u = r[0] as f64 / u32::MAX as f64;
            let sign = if r[2] & 1 == 1 { -1.0 } else { 1.0 };
            // tanh also at its bounds: zeros, below 1/1024, from 8 on.
            let x = match r[1] % 5 {
                1 if is_tanh => sign * u / 1024.0,
                2 if is_tanh => sign * 0.0,
                3 if is_tanh => sign * (8.0 + 8.0 * u),
                _ => lo + (hi - lo) * u,
            };
            [fmt.round(x) as u32, 0, 0, r[3], 0, 0, 0, 0]
        });
        let got = run(kernel, &a, 0);
        for (x, g) in a.iter().zip(&got) {
            let v = fmt.value(x[0] as u64);
            let want = fmt.round(op(v));
            let (g, keep) = if fmt == Fmt::F32 { (g[0] as u64, 0) } else { ((g[0] & 0xFFFF) as u64, g[0] >> 16) };
            // Results near zero (sin, cos, tanh, log at 1) are compared in absolute terms.
            let near_zero =
                want & (fmt.sign() - 1) < fmt.round(1.0 / 512.0) && g & (fmt.sign() - 1) < fmt.round(1.0 / 512.0);
            let exact = is_tanh && (v.abs() < 1.0 / 1024.0 || v.abs() >= 8.0);
            assert!(
                if exact { g == want } else { near_zero || (g ^ want) & fmt.sign() == 0 && ulps(g, want) <= tol },
                "{kernel}({v}): {g:#x}, want {want:#x}"
            );
            if fmt != Fmt::F32 {
                assert_eq!(keep, x[3] >> 16, "{kernel}: the high half is kept");
            }
        }
    }
}

#[test]
fn legacy_multiplies() {
    if !here(true) {
        return;
    }
    let s = |r: u32| match r % 6 {
        0 => 0,
        1 => 0x8000_0000,
        2 => 0xFF80_0000,
        3 => 0xFF7F_FFFF,
        _ => Fmt::F32.sample(r / 6) as u32,
    };
    let a = lanes_of(9, |r| [s(r[0]), s(r[1]), s(r[2]), 0, 0, 0, 0, 0]);
    let f = |w: u32| f32::from_bits(w);
    check_f32("fma_dx9_zero_f32", &a, |x| {
        let (p, q, c) = (f(x[0]), f(x[1]), f(x[2]));
        if p == 0.0 || q == 0.0 { c + 0.0 } else { p.mul_add(q, c) }
    });
    check_f32("mullit_f32", &a, |x| {
        let (p, q, c) = (f(x[0]), f(x[1]), f(x[2]));
        if q == -f32::MAX || q == f32::NEG_INFINITY || q.is_nan() || c <= 0.0 || c.is_nan() {
            -f32::MAX
        } else if p == 0.0 || q == 0.0 {
            0.0
        } else {
            p * q
        }
    });
}

#[test]
fn integer_ops() {
    if !here(true) {
        return;
    }
    let edge = |r: u32| match r % 5 {
        0 => 0x7FFF_FFF0u32.wrapping_add(r % 32),
        1 => 0x8000_0000 + r % 32,
        2 => 0xFFFF_FFF0u32.wrapping_add(r % 32),
        _ => r,
    };
    let a = lanes_of(10, |r| [edge(r[0]), edge(r[1]), edge(r[2]), r[3], r[4], 0, 0, 0]);
    type Op = fn(u32, u32, u32) -> u32;
    let ops: [(&str, Op); 12] = [
        ("xor3_b32", |x, y, z| x ^ y ^ z),
        // Clamp: the ReLU of the result.
        ("add_max_i32_clamp", |x, y, z| (x as i32).saturating_add(y as i32).max(z as i32).max(0) as u32),
        ("add_min_i32_clamp", |x, y, z| (x as i32).saturating_add(y as i32).min(z as i32).max(0) as u32),
        ("add_min_u32_clamp", |x, y, z| x.saturating_add(y).min(z)),
        ("add_max_i32", |x, y, z| (x as i32).saturating_add(y as i32).max(z as i32) as u32),
        ("add_max_u32", |x, y, z| x.saturating_add(y).max(z)),
        ("add_min_i32", |x, y, z| (x as i32).saturating_add(y as i32).min(z as i32) as u32),
        ("add_min_u32", |x, y, z| x.saturating_add(y).min(z)),
        ("maxmin_u32", |x, y, z| x.max(y).min(z)),
        ("minmax_u32", |x, y, z| x.min(y).max(z)),
        ("maxmin_i32", |x, y, z| (x as i32).max(y as i32).min(z as i32) as u32),
        ("minmax_i32", |x, y, z| (x as i32).min(y as i32).max(z as i32) as u32),
    ];
    for (kernel, op) in ops {
        check(kernel, &a, 0, 1, |_, x| vec![op(x[0], x[1], x[2])]);
    }
    // 16-bit: the high half of the destination is kept.
    let keep = |d: u32, v: u32| d & 0xFFFF_0000 | v & 0xFFFF;
    check("not_b16", &a, 0, 1, |_, x| vec![keep(x[3], !x[0])]);
    check("and_b16", &a, 0, 1, |_, x| vec![keep(x[3], x[0] & x[1])]);
    check("or_b16", &a, 0, 1, |_, x| vec![keep(x[3], x[0] | x[1])]);
    check("xor_b16", &a, 0, 1, |_, x| vec![keep(x[3], x[0] ^ x[1])]);
    check("cvt_i32_i16", &a, 0, 1, |_, x| vec![x[0] as i16 as i32 as u32]);
    check("cvt_u32_u16", &a, 0, 1, |_, x| vec![x[0] & 0xFFFF]);
    check("cvt_i32_i16_hi", &a, 0, 1, |_, x| vec![(x[0] >> 16) as i16 as i32 as u32]);
    // v_not_b16_e32 v2.h, v3.h with v2 = p[3], v3 = p[0].
    check("not_b16_true16", &a, 0, 1, |_, x| vec![x[3] & 0xFFFF | !x[0] & 0xFFFF_0000]);
    let pk4 = |x: u32, signed: bool| {
        (0..4).fold(0, |acc, k| {
            let b = x >> (8 * k) & 0xFF;
            let v = if signed { (b as u8 as i8).clamp(-8, 7) as u32 & 15 } else { b.min(15) };
            acc | v << (4 * k)
        })
    };
    check("sat_pk4_i4_i8", &a, 0, 1, |_, x| vec![keep(x[3], pk4(x[0], true))]);
    check("sat_pk4_u4_u8", &a, 0, 1, |_, x| vec![keep(x[3], pk4(x[0], false))]);
    // In a wave of 32 each lane takes its own source.
    check("permlane64", &a, 0, 1, |_, x| vec![x[0]]);
    // 64-bit.
    let q = |x: &[u32; 8], k: usize| x[k] as u64 | (x[k + 1] as u64) << 32;
    for (kernel, op) in [
        ("min_u64", (|x: u64, y: u64| x.min(y)) as fn(u64, u64) -> u64),
        ("max_u64", |x, y| x.max(y)),
        ("min_i64", |x, y| (x as i64).min(y as i64) as u64),
        ("max_i64", |x, y| (x as i64).max(y as i64) as u64),
    ] {
        check(kernel, &a, 0, 2, |_, x| {
            let r = op(q(x, 0), q(x, 2));
            vec![r as u32, (r >> 32) as u32]
        });
    }
}

/// VOP3P float clamp: the result into [0, 1], -0 to +0 (CDNA5 7.7); finite inputs, some -0 and above 1.
#[test]
fn packed_float_clamp() {
    if !here(true) {
        return;
    }
    let a = lanes_of(28, |r| {
        let v = |x: u32| match x % 4 {
            0 => 0x8000,
            1 => Fmt::F16.round(-3.0 + 6.0 * ((x >> 2) as f64 / (u32::MAX >> 2) as f64)) as u32,
            2 => Fmt::F16.round(-((x >> 2) as f64) / (u32::MAX >> 2) as f64) as u32,
            _ => Fmt::F16.round((x >> 2) as f64 / (u32::MAX >> 2) as f64) as u32,
        };
        let w = |x: u32| v(x) | v(x.rotate_left(11)) << 16;
        [w(r[0]), w(r[1]), w(r[2]), r[3], 0, 0, 0, 0]
    });
    check("pk_maximum3_f16_clamp", &a, 0, 1, |_, x| {
        let half = |h: u32| {
            let m = [0, 1, 2].map(|k| Fmt::F16.value((x[k] >> h & 0xFFFF) as u64)).into_iter().fold(f64::MIN, f64::max);
            Fmt::F16.round(m.clamp(0.0, 1.0) + 0.0) as u32
        };
        vec![half(0) | half(16) << 16]
    });
}

#[test]
fn packed_integer_ops() {
    if !here(true) {
        return;
    }
    let a = lanes_of(11, |r| [r[0], r[1] ^ (r[1] & 0x0101_0101) << 15, r[2], r[3], 0, 0, 0, 0]);
    type Op = fn(i32, i32, i32) -> i32;
    let ops: [(&str, bool, Op); 14] = [
        ("pk_max3_i16_clamp", true, |x, y, z| x.max(y).max(z).max(0)),
        ("pk_min3_i16_clamp", true, |x, y, z| x.min(y).min(z).max(0)),
        ("pk_min3_u16_clamp", false, |x, y, z| x.min(y).min(z)),
        ("pk_add_max_i16", true, |x, y, z| (x + y).clamp(-32768, 32767).max(z)),
        ("pk_add_max_i16_clamp", true, |x, y, z| (x + y).clamp(-32768, 32767).max(z).max(0)),
        ("pk_add_min_i16_clamp", true, |x, y, z| (x + y).clamp(-32768, 32767).min(z).max(0)),
        ("pk_add_min_u16_clamp", false, |x, y, z| (x + y).min(65535).min(z)),
        ("pk_add_max_u16", false, |x, y, z| (x + y).min(65535).max(z)),
        ("pk_add_min_i16", true, |x, y, z| (x + y).clamp(-32768, 32767).min(z)),
        ("pk_add_min_u16", false, |x, y, z| (x + y).min(65535).min(z)),
        ("pk_max3_i16", true, |x, y, z| x.max(y).max(z)),
        ("pk_max3_u16", false, |x, y, z| x.max(y).max(z)),
        ("pk_min3_i16", true, |x, y, z| x.min(y).min(z)),
        ("pk_min3_u16", false, |x, y, z| x.min(y).min(z)),
    ];
    for (kernel, signed, op) in ops {
        check(kernel, &a, 0, 1, |_, x| {
            let el = |w: u32, h: u32| if signed { (w >> h) as u16 as i16 as i32 } else { (w >> h & 0xFFFF) as i32 };
            let half = |h| op(el(x[0], h), el(x[1], h), el(x[2], h)) as u32 & 0xFFFF;
            vec![half(0) | half(16) << 16]
        });
    }
}

#[test]
fn table_lookups() {
    if !here(true) {
        return;
    }
    let a = lanes_of(12, |r| r.try_into().unwrap());
    for (kernel, w) in [("perm_pk16_b4_u4", 4u32), ("perm_pk16_b6_u4", 6), ("perm_pk16_b8_u4", 8)] {
        check(kernel, &a, 0, w as usize / 2, |_, x| {
            // {src0, src1} with src0 high: words of src1 first. Then the index dwords.
            let (table, idx): (u128, u64) = match w {
                4 => ((x[0] as u128) << 32 | x[1] as u128, x[2] as u64 | (x[3] as u64) << 32),
                6 => ((x[0] as u128) << 64 | (x[2] as u128) << 32 | x[1] as u128, x[3] as u64 | (x[4] as u64) << 32),
                _ => (
                    (x[1] as u128) << 96 | (x[0] as u128) << 64 | (x[3] as u128) << 32 | x[2] as u128,
                    x[4] as u64 | (x[5] as u64) << 32,
                ),
            };
            let out = (0..16).fold(0u128, |acc, k| {
                let j = (idx >> (4 * k) & 15) as u32;
                acc | (table >> (w * j) & ((1 << w) - 1)) << (w * k)
            });
            (0..w / 2).map(|k| (out >> (32 * k)) as u32).collect()
        });
    }
}

#[test]
fn lane_permutations() {
    if !here(true) {
        return;
    }
    for (kernel, cross, fi, bc) in [
        ("permlane16_var", false, false, false),
        ("permlanex16_var", true, false, false),
        ("permlane16_var_fi", false, true, false),
        ("permlanex16_var_bc", true, false, true),
    ] {
        let a = lanes_of(13, |r| [r[0], r[1], 0, r[3], r[4] | (r[5] % 5 == 0) as u32, 0, 0, 0]);
        let active = |l: usize| a[l][4] & 1 == 1;
        check(kernel, &a, 0, 1, |l, x| {
            if !active(l) {
                return vec![x[3]];
            }
            let wave = l / 32 * 32;
            let row = (l % 32) & 16 ^ if cross { 16 } else { 0 };
            let from = wave + row + (x[1] & 15) as usize;
            vec![if fi || active(from) {
                a[from][0]
            } else if bc {
                0
            } else {
                x[3]
            }]
        });
    }
}

#[test]
fn relative_moves() {
    if !here(true) {
        return;
    }
    let a = lanes_of(14, |r| r.try_into().unwrap());
    // M0: destination offset 2 (bits 25:16), source offset 1 (bits 9:0).
    let m0 = 2 << 16 | 1;
    // v_movrelsd_2_b32 v40, v44: v42 = v45.
    check("movrelsd_2", &a, m0, 8, |_, x| {
        let mut w = x.to_vec();
        w[2] = x[5];
        w
    });
    // v_swaprel_b32 v40, v44: v42 and v45 swap.
    check("swaprel", &a, m0, 8, |_, x| {
        let mut w = x.to_vec();
        w.swap(2, 5);
        w
    });
}

/// Whether the result `g` is within `tol` ulps of `want` (of one sign), or both are NaNs.
fn near(fmt: Fmt, g: u64, want: u64, tol: u64) -> bool {
    let (gv, wv) = (fmt.value(g), fmt.value(want));
    (gv.is_nan() && wv.is_nan()) || g == want || (g ^ want) & fmt.sign() == 0 && ulps(g, want) <= tol
}

#[test]
fn pseudo_scalar_transcendentals() {
    if !here(true) {
        return;
    }
    for (op, f, lo, hi) in [
        ("exp", (|x: f64| x.exp2()) as fn(f64) -> f64, -10.0, 10.0),
        ("log", |x| x.log2(), 0.001, 1000.0),
        ("rcp", |x| 1.0 / x, -100.0, 100.0),
        ("rsq", |x| 1.0 / x.sqrt(), 0.001, 1000.0),
        ("sqrt", |x| x.sqrt(), 0.0, 1000.0),
    ] {
        for (fmt, tol) in [(Fmt::F32, 3), (Fmt::F16, 1)] {
            let kernel = format!("s_{op}_{}", if fmt == Fmt::F32 { "f32" } else { "f16" });
            // An f16 in the low half of the SGPR, garbage above it.
            let a = lanes_of(15, |r| {
                let x = fmt.round(lo + (hi - lo) * (r[0] as f64 / u32::MAX as f64)) as u32;
                [if fmt == Fmt::F16 { x | r[1] << 16 } else { x }, 0, 0, 0, 0, 0, 0, 0]
            });
            let got = run(&kernel, &a, 0);
            for (l, g) in got.iter().enumerate() {
                // The wave's first lane's input, the instruction running with exec 0.
                let x = a[l / 32 * 32][0] as u64 & if fmt == Fmt::F16 { 0xFFFF } else { u64::MAX };
                let want = fmt.round(f(fmt.value(x)));
                assert!(near(fmt, g[0] as u64, want, tol), "{kernel}({x:#x}): {:#x}, want {want:#x}", g[0]);
            }
        }
    }
    // -|x| and clamp; omod 2.
    let a =
        lanes_of(16, |r| [Fmt::F32.round(-20.0 + 40.0 * (r[0] as f64 / u32::MAX as f64)) as u32, 0, 0, 0, 0, 0, 0, 0]);
    let got = run("s_exp_f32_mods", &a, 0);
    for (l, g) in got.iter().enumerate() {
        let x = f32::from_bits(a[l / 32 * 32][0]) as f64;
        let want = Fmt::F32.round((-x.abs()).exp2().clamp(0.0, 1.0));
        assert!(near(Fmt::F32, g[0] as u64, want, 3), "s_exp_f32_mods({x}): {:#x}, want {want:#x}", g[0]);
    }
    let a = lanes_of(17, |r| [Fmt::F16.round(1000.0 * (r[0] as f64 / u32::MAX as f64)) as u32, 0, 0, 0, 0, 0, 0, 0]);
    let got = run("s_sqrt_f16_mul2", &a, 0);
    for (l, g) in got.iter().enumerate() {
        let x = Fmt::F16.value(a[l / 32 * 32][0] as u64);
        let want = Fmt::F16.round(2.0 * Fmt::F16.value(Fmt::F16.round(x.sqrt())));
        assert!(near(Fmt::F16, g[0] as u64, want, 1), "s_sqrt_f16_mul2({x}): {:#x}, want {want:#x}", g[0]);
    }
    // sqrt(4.0), rcp_f16(2.0), log(null) = log(0), rsq(0.5).
    let got = run("s_constants", &lanes_of(18, |_| [0; 8]), 0);
    for g in got {
        assert_eq!(&g[..3], &[0x4000_0000, 0x3800, 0xFF80_0000]);
        assert!(ulps(g[3] as u64, Fmt::F32.round(2f64.sqrt())) <= 2, "rsq(0.5): {:#x}", g[3]);
    }
}

#[test]
fn cndmask_b16() {
    if !here(true) {
        return;
    }
    let a = lanes_of(19, |r| [r[0], r[1], 0, r[3], r[4], 0, 0, 0]);
    let on = |x: &[u32; 8]| x[4] & 1 == 1;
    check("cndmask_b16", &a, 0, 1, |_, x| vec![x[3] & 0xFFFF_0000 | if on(x) { x[1] } else { x[0] } & 0xFFFF]);
    check("cndmask_b16_mods", &a, 0, 1, |_, x| {
        vec![x[3] & 0xFFFF_0000 | if on(x) { x[1] & 0x7FFF } else { (x[0] ^ 0x8000) & 0xFFFF }]
    });
    // op_sel:[1,0,0,1]: src0's high half, the result into the high half.
    check("cndmask_b16_sel", &a, 0, 1, |_, x| {
        vec![x[3] & 0xFFFF | if on(x) { x[1] & 0xFFFF } else { x[0] >> 16 } << 16]
    });
}

#[test]
fn permlane_groups() {
    if !here(true) {
        return;
    }
    let a = lanes_of(20, |r| [r[0], 0, 0, r[3], r[4] | (r[5] % 5 == 0) as u32, 0, 0, 0]);
    let active = |l: usize| a[l][4] & 1 == 1;
    let downs = [(1, 4), (3, 8), (5, 16), (16, 32), (40, 32), (0, 8), (2, 64), (7, 0)];
    let xors = [(1, 4), (5, 8), (9, 16), (31, 32), (33, 32), (63, 32), (16, 8), (3, 64), (1, 0)];
    for (kernel, cases) in [("permlane_down", &downs[..]), ("permlane_xor", &xors[..])] {
        for &(s1, w) in cases {
            check(kernel, &a, s1 | w << 16, 1, |l, x| {
                let (wave, li) = (l / 32 * 32, (l % 32) as u32);
                // A width of 0 or over 32 makes no group.
                if !active(l) || w == 0 || w > 32 {
                    return vec![x[3]];
                }
                let base = li / w * w;
                let from = if kernel == "permlane_down" {
                    let j = li - base + s1.min(w);
                    if j < w { base + j } else { li }
                } else {
                    let t = li ^ (s1 & 63);
                    if s1 >= 32 || t >= base + w { li } else { t }
                };
                vec![a[wave + from as usize][0]]
            });
        }
    }
    for w in [1u32, 4, 16, 32, 0] {
        check("permlane_idx_gen", &a, w, 1, |l, x| {
            let m = w.wrapping_sub(1);
            vec![((x[0] & 63 & m) + ((l as u32 % 32) & !m)) << 2]
        });
    }
}

/// The lane `l` reads with DPP: quad_perm, row_shr (None out of its row of 16), dpp8 or row_xmask.
#[derive(Clone, Copy)]
enum Dpp {
    Quad([usize; 4]),
    Shr(usize),
    Eight([usize; 8]),
    Xmask(usize),
}

impl Dpp {
    fn from(self, l: usize) -> Option<usize> {
        match self {
            Dpp::Quad(s) => Some(l & !3 | s[l & 3]),
            Dpp::Shr(n) => (l % 16 >= n).then(|| l - n),
            Dpp::Eight(s) => Some(l & !7 | s[l & 7]),
            Dpp::Xmask(m) => Some(l ^ m),
        }
    }
}

/// v_perm_b32: byte k of the result as byte k of the selector picks from {src0, src1}.
fn perm(a: u32, b: u32, sel: u32) -> u32 {
    let both = (a as u64) << 32 | b as u64;
    (0..4)
        .map(|k| {
            let s = sel >> (8 * k) & 0xFF;
            let byte = match s {
                0..=7 => (both >> (8 * s)) as u32 & 0xFF,
                8..=11 => {
                    let x = if s < 10 { b } else { a };
                    if x >> (if s.is_multiple_of(2) { 15 } else { 31 }) & 1 == 1 { 0xFF } else { 0 }
                }
                12 => 0,
                _ => 0xFF,
            };
            byte << (8 * k)
        })
        .fold(0, |r, b| r | b)
}

/// The bitwise operation of truth table `lut` on a, b, c.
fn bitop3(lut: u32, a: u32, b: u32, c: u32) -> u32 {
    (0..32).fold(0, |r, k| {
        let i = (a >> k & 1) << 2 | (b >> k & 1) << 1 | (c >> k & 1);
        r | (lut >> i & 1) << k
    })
}

#[test]
fn dpp_forms_of_vop3_ops() {
    if !here(true) {
        return;
    }
    let a = lanes_of(21, |r| [r[0], r[1], r[2] & 0x0F0F_0F0F | r[6] & 0x0808_0808, r[3], 0, 0, 0, 0]);
    let rev8 = Dpp::Eight([7, 6, 5, 4, 3, 2, 1, 0]);
    let pairs = Dpp::Eight([1, 0, 3, 2, 5, 4, 7, 6]);
    for (kernel, dpp) in [("perm_dpp", Dpp::Quad([3, 2, 1, 0])), ("perm_dpp8", rev8)] {
        check(kernel, &a, 0, 1, |l, x| vec![perm(a[dpp.from(l).unwrap()][0], x[1], x[2])]);
    }
    // row_shr:1 without bound_ctrl: lanes 0 and 16 are not written.
    check("bitop3_dpp", &a, 0, 1, |l, x| match Dpp::Shr(1).from(l) {
        Some(f) => vec![bitop3(0xe8, a[f][0], x[1], x[2])],
        None => vec![x[3]],
    });
    // bound_ctrl: they read 0; row_mask 0x2 writes lanes 16-31 only, bank_mask 0xd not lanes 4-7 of a row.
    check("bitop3_dpp_masks", &a, 0, 1, |l, x| {
        if l % 32 < 16 || l % 16 / 4 == 1 {
            return vec![x[3]];
        }
        vec![bitop3(0x96, Dpp::Shr(1).from(l).map_or(0, |f| a[f][0]), x[1], x[2])]
    });
    // op_sel:[1,0,1,1]: src0's and src2's high halves, src1's low one, into the high half.
    check("bitop3_b16_sel", &a, 0, 1, |_, x| vec![bitop3(0x96, x[0] >> 16, x[1], x[2] >> 16) << 16 | x[3] & 0xFFFF]);
    check("bitop3_b16_dpp8", &a, 0, 1, |l, x| {
        let s0 = a[pairs.from(l).unwrap()][0];
        vec![x[3] & 0xFFFF_0000 | bitop3(0x6c, s0, x[1], x[2]) & 0xFFFF]
    });
}

#[test]
fn dpp_forms_of_carry_ops() {
    if !here(true) {
        return;
    }
    let a = lanes_of(22, |r| {
        let s1 = if r[5] % 4 == 0 { !r[0] } else { r[1] };
        [r[0], s1, 0, r[3], r[4], 0, 0, 0]
    });
    let rev8 = Dpp::Eight([7, 6, 5, 4, 3, 2, 1, 0]);
    for (kernel, dpp) in [("addc_dpp", Dpp::Quad([1, 0, 3, 2])), ("subb_dpp", Dpp::Shr(1)), ("subbrev_dpp8", rev8)] {
        let got = run(kernel, &a, 0);
        for (l, (x, g)) in a.iter().zip(&got).enumerate() {
            let Some(f) = dpp.from(l) else {
                // An invalid source without bound_ctrl: the VGPR is not written.
                assert_eq!(g[0], x[3], "{kernel} lane {l}");
                continue;
            };
            let (s0, s1, c) = (a[f][0] as u64, x[1] as u64, (x[4] & 1) as u64);
            let (d, out) = match kernel {
                "addc_dpp" => (s0 + s1 + c, s0 + s1 + c > u32::MAX as u64),
                "subb_dpp" => (s0.wrapping_sub(s1 + c), s1 + c > s0),
                _ => (s1.wrapping_sub(s0 + c), s0 + c > s1),
            };
            assert_eq!([g[0], g[1]], [d as u32, out as u32], "{kernel} lane {l}: {x:08x?}");
        }
    }
}

/// 16-bit floats of `fmt` in [-4, 4] in both halves of the sources (as an f32, src2 is then a finite value too).
fn mix_inputs(fmt: Fmt, seed: u32) -> Vec<[u32; 8]> {
    lanes_of(seed, |r| {
        let v = |x: u32| fmt.round(-4.0 + 8.0 * (x as f64 / u32::MAX as f64)) as u32;
        let w = |k: usize| v(r[k]) | v(r[k].rotate_left(13)) << 16;
        [w(0), w(1), w(2), r[3], 0, 0, 0, 0]
    })
}

#[test]
fn fma_mix_bf16_and_dpp() {
    if !here(true) {
        return;
    }
    let lo = |x: u32| x & 0xFFFF;
    let hi = |x: u32| x >> 16;
    let fma = |a: f32, b: f32, c: f32| a.mul_add(b, c);
    let (bf, h) = (|x: u32| from_bf16(x as u16), |x: u32| from_f16(x as u16));
    let a = mix_inputs(Fmt::Bf16, 23);
    // op_sel:[1,0,0] op_sel_hi:[1,1,0], src1 negated: bf16 high, bf16 low, f32.
    check_f32("fma_mix_f32_bf16", &a, |x| fma(bf(hi(x[0])), -bf(lo(x[1])), f32::from_bits(x[2])));
    let round16 = |fmt: Fmt, v: f32| fmt.round(v as f64) as u32;
    check("fma_mixlo_bf16", &a, 0, 1, |_, x| {
        let r = fma(bf(lo(x[0])).abs(), bf(lo(x[1])), bf(lo(x[2])));
        vec![x[3] & 0xFFFF_0000 | round16(Fmt::Bf16, r)]
    });
    // op_sel:[0,1,1], clamp.
    check("fma_mixhi_bf16", &a, 0, 1, |_, x| {
        let r = fma(bf(lo(x[0])), bf(hi(x[1])), bf(hi(x[2]))).clamp(0.0, 1.0);
        vec![x[3] & 0xFFFF | round16(Fmt::Bf16, r) << 16]
    });
    // Inline constants: the half of the f32 constant OPSEL picks; null is 0.
    check_f32("fma_mix_f32_bf16_const", &a, |x| fma(2.0, bf(lo(x[1])), f32::from_bits(x[2])));
    check("fma_mixlo_bf16_const", &a, 0, 1, |_, x| {
        vec![x[3] & 0xFFFF_0000 | round16(Fmt::Bf16, fma(0.0, bf(lo(x[1])), bf(lo(x[2]))))]
    });
    check("fma_mixhi_bf16_null", &a, 0, 1, |_, x| {
        vec![x[3] & 0xFFFF | round16(Fmt::Bf16, fma(0.0, bf(lo(x[1])), bf(lo(x[2])))) << 16]
    });
    check("fma_mixhi_bf16_const_hi", &a, 0, 1, |_, x| {
        vec![x[3] & 0xFFFF | round16(Fmt::Bf16, fma(bf(lo(x[0])), -4.0, bf(lo(x[2])))) << 16]
    });
    let pairs = Dpp::Eight([1, 0, 3, 2, 5, 4, 7, 6]);
    check("fma_mixhi_bf16_dpp8", &a, 0, 1, |l, x| {
        let s0 = a[pairs.from(l).unwrap()][0];
        vec![x[3] & 0xFFFF | round16(Fmt::Bf16, fma(bf(lo(s0)), bf(lo(x[1])), bf(lo(x[2])))) << 16]
    });
    let a = mix_inputs(Fmt::F16, 24);
    let swap = Dpp::Quad([1, 0, 3, 2]);
    let got = run("fma_mix_f32_dpp", &a, 0);
    for (l, (x, g)) in a.iter().zip(&got).enumerate() {
        let s0 = a[swap.from(l).unwrap()][0];
        let w = fma(h(lo(s0)), h(lo(x[1])), f32::from_bits(x[2]));
        assert_eq!(g[0], w.to_bits(), "fma_mix_f32_dpp lane {l}: {x:08x?}");
    }
    // op_sel:[1,0,0], row_shr:2: lanes 0, 1, 16 and 17 are not written.
    check("fma_mixlo_f16_dpp", &a, 0, 1, |l, x| match Dpp::Shr(2).from(l) {
        Some(f) => vec![x[3] & 0xFFFF_0000 | round16(Fmt::F16, fma(h(hi(a[f][0])), h(lo(x[1])), h(lo(x[2]))))],
        None => vec![x[3]],
    });
}

#[test]
fn relative_moves_with_dpp_and_null() {
    if !here(true) {
        return;
    }
    let a = lanes_of(25, |r| r.try_into().unwrap());
    let m0 = 2 << 16 | 1;
    // v_movrelsd_2_b32 v40, v44 through DPP: v42 = v45 of the lane DPP picks.
    for (kernel, dpp) in [
        ("movrelsd_2_dpp", Dpp::Quad([1, 0, 3, 2])),
        ("movrelsd_2_dpp_shr", Dpp::Shr(1)),
        ("movrelsd_2_dpp8", Dpp::Eight([1, 0, 3, 2, 5, 4, 7, 6])),
        ("movrelsd_2_e64_dpp", Dpp::Xmask(3)),
    ] {
        check(kernel, &a, m0, 8, |l, x| {
            let mut w = x.to_vec();
            if let Some(f) = dpp.from(l) {
                w[2] = a[f][5];
            }
            w
        });
    }
    // null reads 0 and is not written: v40 = 0, v41 = 0, lanes 16-31 of v42 = 0, v45 = 0, v46 = 0.
    check("null_sources", &a, m0, 8, |l, x| {
        let mut w = x.to_vec();
        (w[0], w[1], w[5], w[6]) = (0, 0, 0, 0);
        if l % 32 >= 16 {
            w[2] = 0;
        }
        w
    });
    // A readfirstlane into src_scc writes nothing.
    check("readfirstlane_scc", &a, 0, 1, |_, _| vec![1]);
}

#[test]
fn dpp_with_lanes_off_and_out_of_range() {
    if !here(false) {
        return;
    }
    let a = lanes_of(26, |r| [r[0], r[1], r[2] & 0x0F0F_0F0F, r[3], r[4], 0, 0, 0]);
    let on = |l: usize| a[l][4] & 1 == 1;
    // row_shr:1: lane 0 of a row of 16 is out of range. Without bound_ctrl or FI an invalid source (out of range or
    // off) leaves the lane unwritten; with bound_ctrl it reads 0 (GCN3 / CDNA4 DPP, CDNA5 table 41).
    for (kernel, bc) in [("dpp_shr", false), ("dpp_shr_bc", true)] {
        check(kernel, &a, 0, 1, |l, x| {
            let src = (l % 16 >= 1).then(|| l - 1).filter(|&s| on(s));
            vec![match (on(l), src, bc) {
                (false, _, _) => x[3],
                (true, Some(s), _) => a[s][0],
                (true, None, true) => 0,
                (true, None, false) => x[3],
            }]
        });
    }
    if !gfx1250() {
        return;
    }
    // FI: lanes that are off are read; out of range reads 0 and is written.
    check("dpp_shr_fi", &a, 0, 1, |l, x| {
        vec![if !on(l) {
            x[3]
        } else if l % 16 == 0 {
            0
        } else {
            a[l - 1][0]
        }]
    });
    check("perm_dpp_shr_fi", &a, 0, 1, |l, x| {
        let s0 = if l % 16 == 0 { 0 } else { a[l - 1][0] };
        vec![if on(l) { perm(s0, x[1], x[2]) } else { x[3] }]
    });
    // DPP8 reads 0 from lanes that are off, DPP8FI their value (CDNA5 ISA 7.9.2).
    for (kernel, fi) in [("dpp8_partial", false), ("dpp8_fi_partial", true)] {
        check(kernel, &a, 0, 1, |l, x| {
            let s = l & !7 | (7 - (l & 7));
            vec![if !on(l) {
                x[3]
            } else if fi || on(s) {
                a[s][0]
            } else {
                0
            }]
        });
    }
    // VOP3P with DPP16: the DPP dword's abs / neg bits are ignored (CDNA5 ISA 7.9).
    let a = lanes_of(27, |r| {
        let f = |x: u32| Fmt::F32.round(-8.0 + 16.0 * (x as f64 / u32::MAX as f64)) as u32;
        [f(r[0]), f(r[1]), f(r[2]), 0, 0, 0, 0, 0]
    });
    let got = run("fma_mix_dpp_mods", &a, 0);
    for (l, (x, g)) in a.iter().zip(&got).enumerate() {
        let w = f32::from_bits(a[l ^ 1][0]).mul_add(f32::from_bits(x[1]), f32::from_bits(x[2]));
        assert_eq!(g[0], w.to_bits(), "fma_mix_dpp_mods lane {l}: {x:08x?}");
    }
}
