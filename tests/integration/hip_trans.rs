//! The kernels of tests/data/kernels/trans.hip (gfx950) run through zlocm: the transcendental instructions give the
//! correctly rounded result (to within the reference's own error near a rounding midpoint), with the ISA's flushing,
//! special values and NaNs; division as hipcc compiles it gives the correctly rounded quotient; the division steps
//! alone follow the ISA's pseudocode.

mod common;

use common::num::*;
use common::*;

const LANES: usize = 4096;
const BLOCK: u32 = 256;

const TRANS: &[u8] = include_bytes!("../data/gfx950/trans.co");

fn run(name: &str, inputs: &[[u32; 4]]) -> Vec<[u32; 16]> {
    let a: Vec<u32> = inputs.iter().flatten().copied().collect();
    let grid = (inputs.len() as u32).div_ceil(BLOCK);
    let out = run_kernel(TRANS, name, grid, BLOCK, &a, &a, 16 * inputs.len());
    out.chunks(16).map(|c| c.try_into().unwrap()).collect()
}

const SPECIAL32: &[u32] = &[
    0x00000000, 0x80000000, 0x7F800000, 0xFF800000, 0x7FC00000, 0x7F800001, 0xFFC12345, 0x3F800000, 0xBF800000,
    0x3E800000, 0x3F000000, 0xBE800000, 0x40800000, 0x00000001, 0x807FFFFF, 0x00800000, 0x7F7FFFFF, 0xFF7FFFFF,
    0x4B000001, 0x4AFFFFFF, 0xC2FC0000, 0xC3150000, 0x43000000, 0x42FFFFFF, 0x3F7FFFFF, 0x3F800001, 0x7E800001,
    0x7F000000, 0x00400000, 0x3EFFFFFF, 0x3E7FFFFF, 0x3F3504F3,
];

/// Four words per lane: special values first (x), then by turns random bits, floats in [-256, 256), floats of any
/// exponent, and floats near multiples of 1/8 (for sin and cos).
fn inputs(seed: u32) -> Vec<[u32; 4]> {
    let r = xorshift(8 * LANES, seed);
    (0..LANES)
        .map(|l| {
            let w = |k: usize| r[8 * l + k];
            let word = |k: usize| -> u32 {
                if l < SPECIAL32.len() && k == 0 {
                    return SPECIAL32[l];
                }
                match (l + k) % 4 {
                    0 => f32::from_bits(w(k)),
                    1 => (((w(k) as f64 / 2f64.powi(32)) - 0.5) * 512.0) as f32,
                    2 => f32::from_bits(w(k) & 0x807F_FFFF | (w(k + 4) % 254 + 1) << 23),
                    _ => {
                        let v = (w(k) % 4096) as f32 / 8.0 + (w(k + 4) % 64) as f32 * f32::EPSILON;
                        if w(k + 4) >> 31 == 1 { -v } else { v }
                    }
                }
                .to_bits()
            };
            [word(0), word(1), word(2), word(3)]
        })
        .collect()
}

fn f(b: u32) -> f64 {
    f32::from_bits(b) as f64
}

/// Whether the f32 bits `got` are `exact` rounded to nearest (or as near to it as that, within the reference's
/// error), denormal results flushed to signed zero when `ftz`.
fn rounds32(got: u32, exact: f64, ftz: bool) -> bool {
    let mut want = exact as f32;
    if ftz && want.is_subnormal() {
        want = if exact < 0.0 { -0.0 } else { 0.0 };
    }
    if got == want.to_bits() {
        return true;
    }
    let (dg, dw) = ((f(got) - exact).abs(), (want as f64 - exact).abs());
    dg <= dw * (1.0 + 1e-6) + exact.abs() * 1e-15 && !(ftz && f32::from_bits(got).is_subnormal())
}

/// The f16 nearest `x` (ties to even), subnormals included.
fn to_f16(x: f64) -> u16 {
    if x.is_nan() {
        return 0x7E00;
    }
    let s = if x.is_sign_negative() { 0x8000 } else { 0 };
    let a = x.abs();
    if a < 2f64.powi(-14) {
        return s | (a * 2f64.powi(24)).round_ties_even() as u16;
    }
    let mut e = ((a.to_bits() >> 52) as i32) - 1023;
    let mut frac = ((a / 2f64.powi(e) - 1.0) * 1024.0).round_ties_even() as u16;
    if frac == 1024 {
        (e, frac) = (e + 1, 0);
    }
    if e > 15 { s | 0x7C00 } else { s | ((e + 15) as u16) << 10 | frac }
}

fn rounds16(got: u32, exact: f64) -> bool {
    let want = to_f16(exact);
    if got == want as u32 {
        return true;
    }
    let g = from_f16(got as u16) as f64;
    got >> 16 == 0 && (g - exact).abs() <= (from_f16(want) as f64 - exact).abs() * (1.0 + 1e-6) + exact.abs() * 1e-15
}

/// sin and cos of `x` turns, as the ISA takes them: of x less its nearest integer (exact).
fn turns(x: f32) -> (f64, f64) {
    let r = x - x.round_ties_even();
    if (4.0 * r).fract() == 0.0 {
        // Quarter turns, exactly.
        return [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][(4.0 * r).rem_euclid(4.0) as usize];
    }
    let r = r as f64 * std::f64::consts::TAU;
    (r.sin(), r.cos())
}

fn f32_exact(op: usize, x: f32) -> (f64, bool) {
    let flushed = if x.is_subnormal() { 0.0 * x.signum() } else { x } as f64;
    match op {
        0 | 7 => (1.0 / flushed, true),
        1 => (1.0 / flushed.sqrt(), true),
        2 => (flushed.sqrt(), true),
        3 | 8 => ((x as f64).exp2(), true),
        4 | 9 => (flushed.log2(), true),
        5 => (if x == 0.0 { x as f64 } else { turns(x).0 }, false),
        _ => (turns(x).1, false),
    }
}

#[test]
fn f32_transcendentals() {
    if !have_device() || gfx1250() {
        return;
    }
    let ins = inputs(11);
    let out = run("trans_f32", &ins);
    let mut bad = Vec::new();
    for (l, (inp, o)) in ins.iter().zip(&out).enumerate() {
        let (x, y) = (f32::from_bits(inp[0]), f32::from_bits(inp[1]));
        let mut check = |k: usize, src: u32, v: f32, op: usize| {
            let (exact, ftz) = f32_exact(op, v);
            let ok = if v.is_nan() {
                o[k] == src | 0x0040_0000
            } else if exact.is_nan() {
                o[k] == 0xFFC0_0000
            } else if exact == 0.0 && (5..=6).contains(&op) && v != 0.0 {
                o[k] == 0
            } else {
                rounds32(o[k], exact, ftz)
            };
            if !ok {
                bad.push(format!("lane {l} op {op} of {src:#010X}: {:#010X}, exact {exact:e}", o[k]));
            }
        };
        for op in 0..10 {
            check(op, inp[0], x, op);
        }
        check(10, (-y).to_bits(), -y, 5);
        check(11, y.abs().to_bits(), y.abs(), 6);
    }
    assert!(bad.is_empty(), "{} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
    // The ISA's examples (CDNA 4 ISA 12.8).
    let at = |b: u32| SPECIAL32.iter().position(|&s| s == b).unwrap();
    assert_eq!(out[at(0xFF7FFFFF)][5], 0, "sin(-MaxFloat)");
    assert_eq!(out[at(0xFF7FFFFF)][6], 0x3F800000, "cos(-MaxFloat)");
    assert_eq!(out[at(0x3E800000)][5], 0x3F800000, "sin(0.25)");
    assert_eq!(out[at(0x3E800000)][6], 0, "cos(0.25)");
    assert_eq!(out[at(0x80000000)][5], 0x80000000, "sin(-0)");
    assert_eq!(out[at(0xBF800000)][4], 0xFFC00000, "log(-1)");
    assert_eq!(out[at(0x80000000)][4], 0xFF800000, "log(-0)");
    assert_eq!(out[at(0xFF800000)][2], 0xFFC00000, "sqrt(-inf)");
    assert_eq!(out[at(0x80000000)][2], 0x80000000, "sqrt(-0)");
    assert_eq!(out[at(0x80000000)][1], 0xFF800000, "rsq(-0)");
    assert_eq!(out[at(0x80000000)][0], 0xFF800000, "rcp(-0)");
    assert_eq!(out[at(0x80000000)][3], 0x3F800000, "exp(-0)");
    assert_eq!(out[at(0xFF800000)][3], 0, "exp(-inf)");
    assert_eq!(out[at(0x7F800000)][5], 0xFFC00000, "sin(inf)");
    // Denormals: rcp flushes the input, exp the result, sin keeps both.
    assert_eq!(out[at(0x00000001)][0], 0x7F800000);
    assert_eq!(out[at(0xC3150000)][3], 0);
    assert_eq!(out[at(0x00000001)][5], ((f32::from_bits(1) as f64 * std::f64::consts::TAU) as f32).to_bits());
}

#[test]
fn f16_transcendentals() {
    if !have_device() || gfx1250() {
        return;
    }
    // Every f16.
    let ins: Vec<[u32; 4]> = (0..65536u32).map(|h| [h | 0xABCD_0000, 0, 0, 0]).collect();
    let out = run("trans_f16", &ins);
    let mut bad = Vec::new();
    for (h, o) in out.iter().enumerate() {
        let x = from_f16(h as u16);
        let xd = x as f64;
        for (op, &got) in o.iter().enumerate().take(7) {
            let exact = match op {
                0 => 1.0 / xd,
                1 => 1.0 / xd.sqrt(),
                2 => xd.sqrt(),
                3 => xd.exp2(),
                4 => xd.log2(),
                5 => {
                    if x == 0.0 {
                        xd
                    } else {
                        turns(x).0
                    }
                }
                _ => turns(x).1,
            };
            let ok = if x.is_nan() {
                got == (h as u32 | 0x200)
            } else if exact.is_nan() {
                got == 0xFE00
            } else if exact == 0.0 && op >= 5 && x != 0.0 {
                got == 0
            } else {
                rounds16(got, exact)
            };
            if !ok {
                bad.push(format!("op {op} of {h:#06X}: {:#06X}, exact {exact:e}", got));
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

#[test]
fn f64_transcendentals() {
    if !have_device() || gfx1250() {
        return;
    }
    let mut ins = inputs(12);
    for (l, w) in ins.iter_mut().enumerate() {
        // Some f64s of small exponent, and denormals.
        if l % 8 == 5 {
            w[1] = w[1] & 0x800F_FFFF | (l as u32 % 2046 + 1) << 20;
        }
        if l % 16 == 7 {
            w[1] &= 0x800F_FFFF;
        }
    }
    let out = run("trans_f64", &ins);
    for (inp, o) in ins.iter().zip(&out) {
        let bits = (inp[1] as u64) << 32 | inp[0] as u64;
        let v = f64::from_bits(bits);
        for (k, want) in [1.0 / v, 1.0 / v.sqrt(), v.sqrt()].into_iter().enumerate() {
            let got = (o[2 * k + 1] as u64) << 32 | o[2 * k] as u64;
            let want = if v.is_nan() {
                bits | 1 << 51
            } else if want.is_nan() {
                0xFFF8_0000_0000_0000
            } else {
                want.to_bits()
            };
            assert_eq!(got, want, "op {k} of {v:e} ({bits:#018X})");
        }
    }
}

/// v_div_fixup's pseudocode (CDNA 4 ISA): q's magnitude with the sign of n / d, or the special quotient.
fn fixup32(q: u32, d: u32, n: u32) -> u32 {
    let (ad, an) = (d & 0x7FFF_FFFF, n & 0x7FFF_FFFF);
    let sign = (d ^ n) & 0x8000_0000;
    let inf = 0x7F80_0000;
    if an > inf {
        n | 0x40_0000
    } else if ad > inf {
        d | 0x40_0000
    } else if ad == 0 && an == 0 || ad == inf && an == inf {
        0xFFC0_0000
    } else if ad == 0 || an == inf {
        sign | inf
    } else if ad == inf || an == 0 || ((an >> 23) as i32) - ((ad >> 23) as i32) < -150 {
        sign
    } else if q & 0x7FFF_FFFF >= inf {
        sign | inf
    } else {
        sign | q & 0x7FFF_FFFF
    }
}

/// v_div_scale_f32 of (s0, d, n) as zlocm reads its pseudocode: the scaled s0 and VCC.
fn scale32(s0: f32, d: f32, n: f32) -> (u32, bool) {
    let (ed, en) = ((d.to_bits() >> 23 & 0xFF) as i32, (n.to_bits() >> 23 & 0xFF) as i32);
    let rcp_den = d.abs() > 2f32.powi(126) && d.abs() < f32::INFINITY;
    let q = n / d;
    let q_den = q != 0.0 && q.abs() < f32::MIN_POSITIVE;
    let (up, down) = (s0 * 2f32.powi(64), s0 * 2f32.powi(-64));
    if n == 0.0 || d == 0.0 {
        (0x7FC0_0000, false)
    } else if en - ed >= 96 {
        (if s0 == d { up } else { s0 }.to_bits(), true)
    } else if d.is_subnormal() {
        (up.to_bits(), false)
    } else if rcp_den && q_den {
        (if s0 == d { down } else { s0 }.to_bits(), true)
    } else if rcp_den {
        (down.to_bits(), false)
    } else if q_den {
        (if s0 == n { up } else { s0 }.to_bits(), true)
    } else if en <= 23 {
        (up.to_bits(), false)
    } else {
        (s0.to_bits(), false)
    }
}

fn nan_quotient32(x: u32, y: u32) -> u32 {
    let (ax, ay) = (x & 0x7FFF_FFFF, y & 0x7FFF_FFFF);
    if ax > 0x7F80_0000 {
        x | 0x40_0000
    } else if ay > 0x7F80_0000 {
        y | 0x40_0000
    } else {
        0xFFC0_0000
    }
}

#[test]
fn division() {
    if !have_device() || gfx1250() {
        return;
    }
    let mut ins = inputs(13);
    let r = xorshift(4 * LANES, 99);
    for (l, w) in ins.iter_mut().enumerate().skip(SPECIAL32.len()) {
        // Quotients near the ends of the range and denormal: exponents far apart; f64 alike.
        if l % 3 == 0 {
            let e = r[4 * l] % 254;
            w[0] = w[0] & 0x807F_FFFF | (e + 1) << 23;
            w[1] = w[1] & 0x807F_FFFF | (253 - e.min(252) + (r[4 * l + 1] % 3)) << 23;
            w[3] = w[3] & 0x800F_FFFF | (r[4 * l + 2] % 2047 / 4 + 1) << 20;
            w[1] = if l % 6 == 0 { w[1] & 0x800F_FFFF | (2046 - r[4 * l + 3] % 300) << 20 } else { w[1] };
        }
    }
    let out = run("trans_div", &ins);
    let mut bad = Vec::new();
    for (l, (w, o)) in ins.iter().zip(&out).enumerate() {
        let (x, y, z) = (f32::from_bits(w[0]), f32::from_bits(w[1]), f32::from_bits(w[2]));
        let q = x / y;
        let want = if q.is_nan() { nan_quotient32(w[0], w[1]) } else { q.to_bits() };
        if o[0] != want {
            bad.push(format!("lane {l}: {x:e} / {y:e} = {:#010X}, want {want:#010X}", o[0]));
        }
        let (a, b) =
            (f64::from_bits((w[1] as u64) << 32 | w[0] as u64), f64::from_bits((w[3] as u64) << 32 | w[2] as u64));
        let q = a / b;
        let got = (o[2] as u64) << 32 | o[1] as u64;
        if !q.is_nan() && got != q.to_bits() || q.is_nan() && !f64::from_bits(got).is_nan() {
            bad.push(format!("lane {l}: {a:e} / {b:e} = {:e}, want {q:e}", f64::from_bits(got)));
        }
        if o[3] != fixup32(w[2], w[1], w[0]) {
            bad.push(format!("lane {l}: div_fixup({z:e}, {y:e}, {x:e}) = {:#010X}", o[3]));
        }
        let (s, vcc) = scale32(x, y, x);
        let s_ok = o[4] == s || f32::from_bits(o[4]).is_nan() && f32::from_bits(s).is_nan();
        if !s_ok || o[5] != vcc as u32 {
            bad.push(format!(
                "lane {l}: div_scale({x:e}, {y:e}, {x:e}) = {:#010X} {}, want {s:#010X} {vcc}",
                o[4], o[5]
            ));
        }
        let fma = (x as f64).mul_add(y as f64, z as f64);
        let scale = if z.to_bits() >> 23 & 0xFF >= 127 { 2f64.powi(64) } else { 2f64.powi(-64) };
        for (k, exact) in [(6, fma), (7, fma * scale)] {
            let ok = if exact.is_nan() { f32::from_bits(o[k]).is_nan() } else { rounds32(o[k], exact, false) };
            if !ok {
                bad.push(format!("lane {l}: div_fmas({x:e}, {y:e}, {z:e}) [{k}] = {:#010X}, exact {exact:e}", o[k]));
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

/// `v` rounded to f16 by AMD rounding mode `mode` (1 up, 2 down, 3 toward zero), for a finite nonzero `v`.
fn round16(v: f64, mode: u32) -> u32 {
    let w = to_f16(v);
    let wv = from_f16(w) as f64;
    let away = |b: u16| b + 1;
    let toward = |b: u16| b - 1;
    // Steps on sign and magnitude: up is away from zero for a positive result.
    let r = match mode {
        1 if wv < v => {
            if v > 0.0 {
                away(w)
            } else {
                toward(w)
            }
        }
        2 if wv > v => {
            if v < 0.0 {
                away(w)
            } else {
                toward(w)
            }
        }
        3 if wv.abs() > v.abs() => toward(w),
        _ => w,
    };
    r as u32
}

fn flush32(v: f32) -> f32 {
    if v.is_subnormal() { 0.0 * v.signum() } else { v }
}

fn flush64(v: f64) -> f64 {
    if v.is_subnormal() { 0.0 * v.signum() } else { v }
}

#[test]
fn mode_fields_ptx_lacks() {
    if !have_device() || gfx1250() {
        return;
    }
    let r = xorshift(4 * LANES, 21);
    let ins: Vec<[u32; 4]> = (0..LANES)
        .map(|l| {
            let word = |k: usize| {
                let v = r[4 * l + k];
                // A finite f16 low half; an f32 exponent field (bits 30:23) of 0 to 130.
                let lo = v & 0xFFFF;
                let lo = if lo & 0x7C00 == 0x7C00 { lo & 0xBFFF } else { lo };
                v & 0x8000_0000 | ((v >> 16 & 0x7F) % 131) << 23 | (v >> 3 & 0x7F) << 16 | lo
            };
            [word(0), word(1), word(2), word(3)]
        })
        .collect();
    let out = run("trans_mode", &ins);
    let mut bad = Vec::new();
    for (l, (w, o)) in ins.iter().zip(&out).enumerate() {
        let h = |b: u32| from_f16(b as u16) as f64;
        let (x, y, z) = (h(w[0]), h(w[1]), h(w[2]));
        for (k, v, mode) in [(0, x + y, 1), (1, x * y, 2), (2, x.mul_add(y, z), 3), (3, x - y, 3)] {
            let got = o[k] & 0xFFFF;
            let ok = if v == 0.0 { h(got) == 0.0 } else { got == round16(v, mode) };
            if !ok {
                bad.push(format!("lane {l} [{k}] {x:e} {y:e} {z:e} mode {mode}: {got:#06X}"));
            }
        }
        let (a, b) = (f32::from_bits(w[0]), f32::from_bits(w[1]));
        for (k, want) in [(4, flush32(a * b)), (5, flush32(a) * flush32(b))] {
            if o[k] != want.to_bits() {
                bad.push(format!("lane {l} [{k}] {a:e} * {b:e}: {:#010X}, want {:#010X}", o[k], want.to_bits()));
            }
        }
        let u = f64::from_bits((w[1] as u64) << 32 | w[0] as u64);
        let v = f64::from_bits((w[3] as u64) << 32 | w[2] as u64);
        for (k, want) in [(6, flush64(flush64(u) * flush64(v))), (8, flush64(u) + flush64(v))] {
            let got = (o[k + 1] as u64) << 32 | o[k] as u64;
            if got != want.to_bits() {
                bad.push(format!("lane {l} [{k}] {u:e} {v:e}: {:e}, want {want:e}", f64::from_bits(got)));
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

/// v_min / v_max of float bits (`bits` wide) by the CDNA 4 pseudocode, MODE.IEEE `ieee`.
fn minmax(a: u64, b: u64, max: bool, ieee: bool, bits: u32) -> u64 {
    let (mbits, q) = if bits == 32 { (23, 1 << 22) } else { (52, 1 << 51) };
    let exp = ((1u64 << (bits - 1 - mbits)) - 1) << mbits;
    let mag = (1u64 << (bits - 1)) - 1;
    let nan = |x: u64| x & mag > exp;
    let snan = |x: u64| nan(x) && x & q == 0;
    let val = |x: u64| if bits == 32 { f32::from_bits(x as u32) as f64 } else { f64::from_bits(x) };
    if ieee && snan(a) {
        return a | q;
    }
    if ieee && snan(b) {
        return b | q;
    }
    if nan(a) {
        return b;
    }
    if nan(b) {
        return a;
    }
    let (x, y) = (val(a), val(b));
    if x == y {
        return if max { a & b } else { a | b };
    }
    if (x < y) != max { a } else { b }
}

fn med3(a: u64, b: u64, c: u64, ieee: bool) -> u64 {
    let m = |x, y, max| minmax(x, y, max, ieee, 32);
    let nan = |x: u64| x & 0x7FFF_FFFF > 0x7F80_0000;
    if nan(a) || nan(b) || nan(c) {
        return m(m(a, b, false), c, false);
    }
    let f = |x: u64| f32::from_bits(x as u32);
    let max3 = f(m(m(a, b, true), c, true));
    if max3 == f(a) {
        m(b, c, true)
    } else if max3 == f(b) {
        m(a, c, true)
    } else {
        m(a, b, true)
    }
}

#[test]
fn minimum_maximum_median_and_output_modifiers() {
    if !have_device() || gfx1250() {
        return;
    }
    // Signaling and quiet NaNs, zeros of both signs, and equal values, often.
    let pool = [0x7F800001, 0xFF812345, 0x7FC00000, 0xFFC00001, 0, 0x80000000, 0x3F800000, 0xBF800000, 0x7F800000];
    let mut ins = inputs(31);
    let r = xorshift(4 * LANES, 32);
    for (l, w) in ins.iter_mut().enumerate() {
        for k in 0..4 {
            if r[4 * l + k].is_multiple_of(3) {
                w[k] = pool[(r[4 * l + k] >> 8) as usize % pool.len()];
            }
        }
    }
    let out = run("trans_minmax", &ins);
    let mut bad = Vec::new();
    for (l, (w, o)) in ins.iter().zip(&out).enumerate() {
        let [x, y, z, _] = w.map(u64::from);
        let m = |a, b, max, ieee| minmax(a, b, max, ieee, 32) as u32;
        let (fx, fy) = (f32::from_bits(w[0]), f32::from_bits(w[1]));
        // Clamp: NaN to 0 under DX10_CLAMP (the kernel's), passed through without.
        let mx = f32::from_bits(m(x, y, true, true));
        let sum = fx + fy;
        let want = [
            m(x, y, false, true),
            m(x, y, true, true),
            m(m(x, y, false, true) as u64, z, false, true),
            m(m(x, y, true, true) as u64, z, true, true),
            med3(x, y, z, true) as u32,
            m(x, y, false, false),
            med3(x, y, z, false) as u32,
            if mx.is_nan() { 0 } else { mx.clamp(0.0, 1.0).to_bits() },
            if mx.is_nan() { mx.to_bits() } else { mx.clamp(0.0, 1.0).to_bits() },
            // OMOD: ignored in IEEE mode; applied with IEEE clear and f32 output denormals flushed, as is -0 to +0.
            sum.to_bits(),
            if sum.is_nan() { sum.to_bits() } else { (flush32(flush32(fx) + flush32(fy)) * 2.0 + 0.0).to_bits() },
        ];
        for (j, (k, want)) in [0, 1, 2, 3, 4, 5, 6, 12, 13, 14, 15].into_iter().zip(want).enumerate() {
            let nan_ok = j >= 9 && f32::from_bits(want).is_nan() && f32::from_bits(o[k]).is_nan();
            if o[k] != want && !nan_ok {
                bad.push(format!("lane {l} [{k}] ({x:#X}, {y:#X}, {z:#X}): {:#010X}, want {want:#010X}", o[k]));
            }
        }
        let (u, v) = ((w[1] as u64) << 32 | x, (w[3] as u64) << 32 | z);
        for (k, max) in [(8, false), (10, true)] {
            let got = (o[k + 1] as u64) << 32 | o[k] as u64;
            let want = minmax(u, v, max, true, 64);
            if got != want {
                bad.push(format!("lane {l} [{k}] ({u:#X}, {v:#X}): {got:#X}, want {want:#X}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

/// MODE in an MFMA (CDNA 4 ISA 7.1, 7.4): an f32 MFMA's sources flushed by the f32 input-denormal control, C and D
/// not; FP16_OVFL clamping an f32 overflow (not a true infinity) to +/-MAX and saturating i32 sums.
#[test]
fn matrix_instructions_follow_mode() {
    if !have_device() || gfx1250() {
        return;
    }
    let r = xorshift(4 * LANES, 41);
    let pick = [0x0000_0001, 0x8040_0000, 0x7149_F2CA, 0xF149_F2CA, 0x7F80_0000, 0x3F80_0000, 0x0080_0000, 0x7F7F_FFFF];
    let ins: Vec<[u32; 4]> = (0..LANES)
        .map(|l| {
            let w = |k: usize| r[4 * l + k];
            let float = |v: u32| if v.is_multiple_of(3) { pick[(v >> 8) as usize % pick.len()] } else { v };
            let c = match w(2) % 4 {
                0 => 0x7FFF_FF00 | w(2) >> 24,
                1 => 0x8000_0100 - (w(2) >> 24),
                _ => float(w(2)),
            };
            [float(w(0)), float(w(1)), c, 0]
        })
        .collect();
    let out = run("trans_mfma", &ins);
    let mut bad = Vec::new();
    let same = |got: u32, want: f32| got == want.to_bits() || (want.is_nan() && f32::from_bits(got).is_nan());
    for (l, o) in out.iter().enumerate() {
        let (b, c) = (ins[l][1], ins[l][2]);
        for e in 0..4 {
            let a = ins[l / 4 * 4 + e][0];
            let (fa, fb, fc) = (f32::from_bits(a), f32::from_bits(b), f32::from_bits(c));
            let plain = fa.mul_add(fb, fc);
            let flushed = flush32(fa).mul_add(flush32(fb), fc);
            let clamped = if plain.is_infinite() && ![fa, fb, fc].iter().any(|v| v.is_infinite()) {
                f32::MAX.copysign(plain)
            } else {
                plain
            };
            let dot: i32 = (0..4).map(|k| (a >> (8 * k)) as i8 as i32 * (b >> (8 * k)) as i8 as i32).sum();
            let sum = (c as i32).saturating_add(dot);
            for (k, ok) in [
                (e, same(o[e], plain)),
                (4 + e, same(o[4 + e], flushed)),
                (8 + e, same(o[8 + e], clamped)),
                (12 + e, o[12 + e] == sum as u32),
            ] {
                if !ok {
                    bad.push(format!("lane {l} [{k}] a {a:#010X} b {b:#010X} c {c:#010X}: {:#010X}", o[k]));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

/// The E4M3 code of `x`, nearest (ties to even) by ROCm's model of gfx950: NaN, infinities and values past the
/// largest (448) 0x7F, or with FP16_OVFL (`ovfl`) the largest, 0x7E.
fn fp8(x: f32, ovfl: bool) -> u32 {
    let s = if x.is_sign_negative() { 0x80 } else { 0 };
    if x.is_nan() {
        return s | 0x7F;
    }
    if x.is_infinite() {
        return s | if ovfl { 0x7E } else { 0x7F };
    }
    let a = x.abs() as f64;
    // Code 0x7F as 480, the value past 448, to round to.
    let value = |c: u32| if c == 0x7F { 480.0 } else { from_fp8(c, false) as f64 };
    let mut best = 0;
    for c in 1..=0x7F {
        let (d, db) = ((value(c) - a).abs(), (value(best) - a).abs());
        if d < db || (d == db && c % 2 == 0) {
            best = c;
        }
    }
    if best == 0x7F && ovfl { s | 0x7E } else { s | best }
}

/// MODE.FP16_OVFL (CDNA 4 ISA, MODE and 7.3): f16 results that overflowed clamped to +/-65504, a true infinity
/// kept; conversions to FP8 past its range the largest code.
#[test]
fn fp16_overflow_mode() {
    if !have_device() || gfx1250() {
        return;
    }
    let r = xorshift(4 * LANES, 51);
    let ins: Vec<[u32; 4]> = (0..LANES)
        .map(|l| {
            let v = |k: usize| r[4 * l + k];
            // f16 halves of exponent 26 to 31 (infinities and NaNs among them); f32s of exponent 2^5 to 2^20 or
            // infinite.
            let h = |x: u32| x & 0x83FF | (26 + (x >> 10 & 7) % 6) << 10;
            let f = |x: u32| {
                if x.is_multiple_of(7) { x & 0x8000_0000 | 0x7F80_0000 } else { x & 0x807F_FFFF | (132 + x % 16) << 23 }
            };
            [h(v(0)) | h(v(0) >> 16) << 16, h(v(1)) | h(v(1) >> 16) << 16, f(v(2)), f(v(3))]
        })
        .collect();
    let out = run("trans_ovfl", &ins);
    let mut bad = Vec::new();
    let f16 = |b: u32| from_f16(b as u16) as f64;
    let clamp = |want: u16, srcs: &[f64]| {
        if want & 0x7FFF == 0x7C00 && srcs.iter().all(|s| s.is_finite()) { want & 0x8000 | 0x7BFF } else { want }
    };
    let same = |got: u32, want: u16| got & 0xFFFF == want as u32 || (want & 0x7FFF > 0x7C00 && got & 0x7FFF > 0x7C00);
    for (l, (w, o)) in ins.iter().zip(&out).enumerate() {
        let (x, y, xh, yh) = (f16(w[0]), f16(w[1]), f16(w[0] >> 16), f16(w[1] >> 16));
        let (z, u) = (f32::from_bits(w[2]), f32::from_bits(w[3]));
        let checks = [
            (0, o[0], clamp(to_f16(x + y), &[x, y])),
            (1, o[1], clamp(to_f16(x * y), &[x, y])),
            (2, o[2], clamp(to_f16(z as f64), &[z as f64])),
            (5, o[5], clamp(to_f16(x + y), &[x, y])),
            (5, o[5] >> 16, clamp(to_f16(xh + yh), &[xh, yh])),
            (6, o[6], to_f16(x + y)),
            (7, o[7], to_f16(z as f64)),
        ];
        for (k, got, want) in checks {
            if !same(got, want) {
                bad.push(format!("lane {l} [{k}] {w:08X?}: {got:#06X}, want {want:#06X}"));
            }
        }
        for (k, ovfl) in [(3, true), (4, false)] {
            let want = fp8(z, ovfl) | fp8(u, ovfl) << 8;
            if o[k] & 0xFFFF != want {
                bad.push(format!("lane {l} [{k}] {z:e} {u:e}: {:#06X}, want {want:#06X}", o[k] & 0xFFFF));
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

/// Float dot products flush input and output denormals (CDNA 4 ISA 6.4): f16 and bf16 elements, the f32
/// accumulator and each fused step's result.
#[test]
fn dot_products_flush_denormals() {
    if !have_device() || gfx1250() {
        return;
    }
    let r = xorshift(4 * LANES, 61);
    let ins: Vec<[u32; 4]> = (0..LANES)
        .map(|l| {
            let v = |k: usize| r[4 * l + k];
            // Halves of exponent 0 to 3 (f16 denormals and small normals) or anything; f32s near the smallest
            // normal.
            let h = |x: u32| if x & 0x10000 != 0 { x & 0x83FF | (x >> 11 & 3) << 10 } else { x & 0xFFFF };
            let pair = |x: u32| h(x) | h(x.rotate_left(16)) << 16;
            [pair(v(0)), pair(v(1)), v(2) & 0x80FF_FFFF, 0]
        })
        .collect();
    let out = run("trans_dot", &ins);
    let flush16 = |b: u32| if b & 0x7C00 == 0 { b & 0x8000 } else { b & 0xFFFF };
    let mut bad = Vec::new();
    for (l, (w, o)) in ins.iter().zip(&out).enumerate() {
        let (x, y, c) = (w[0], w[1], flush32(f32::from_bits(w[2])));
        let f16 = |v: u32, k: u32| from_f16(flush16(v >> (16 * k)) as u16);
        let b16 = |v: u32, k: u32| flush32(f32::from_bits((v >> (16 * k)) << 16));
        let fold = |e: &dyn Fn(u32, u32) -> f32| (0..2).fold(c, |s, k| flush32(e(x, k).mul_add(e(y, k), s)));
        let (wf, wb) = (fold(&f16), fold(&b16));
        for (k, want) in [(0, wf), (1, wb), (2, wf)] {
            if o[k] != want.to_bits() && !(want.is_nan() && f32::from_bits(o[k]).is_nan()) {
                bad.push(format!("lane {l} [{k}] {w:08X?}: {:#010X}, want {:#010X}", o[k], want.to_bits()));
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

/// An indirect jump to an address loaded from a table the image relocates (not computed in the code): each entry.
#[test]
fn jump_through_a_table() {
    if !have_device() || gfx1250() {
        return;
    }
    for (lanes, want) in [(LANES, 1), (LANES - 1, 2)] {
        let out = run("trans_jump_table", &vec![[0; 4]; lanes]);
        assert!(out.iter().all(|o| o[0] == want), "{lanes} lanes: {:?}", out[0]);
    }
}

/// `llvm.debugtrap` (s_trap 3) with no debugger attached is a no-operation (LLVM AMDGPUUsage, trap handler ABI).
#[test]
fn debugtrap_goes_on() {
    if !have_device() || gfx1250() {
        return;
    }
    let ins: Vec<[u32; 4]> = (0..LANES as u32).map(|l| [l, 0, 0, 0]).collect();
    let out = run("trans_debugtrap", &ins);
    assert!(out.iter().enumerate().all(|(l, o)| o[0] == l as u32));
}

/// An undecodable instruction traps only when reached (the hardware's illegal instruction exception): a kernel
/// holding one on a path not taken runs.
#[test]
fn undecodable_instructions_trap_only_when_reached() {
    if !have_device() || gfx1250() {
        return;
    }
    let ins: Vec<[u32; 4]> = (0..LANES as u32).map(|l| [l, 0, 0, 0]).collect();
    let out = run("trans_undecodable", &ins);
    assert!(out.iter().enumerate().all(|(l, o)| o[0] == l as u32));
}

/// The exact sum of two f64s as (rounded, whether exact): Knuth's two-sum.
fn two_sum(a: f64, b: f64) -> (f64, bool) {
    let s = a + b;
    let bb = s - a;
    let err = (a - (s - bb)) + (b - bb);
    (s, err == 0.0 || !s.is_finite())
}

/// TRAPSTS.EXCP bits of one operation (CDNA 4 ISA 3.10): invalid 1, input denormal 2, overflow 8, underflow 16,
/// inexact 32, from the sources (as f64, with whether each is a denormal or a signaling NaN of its format), the
/// rounded result and whether rounding was exact.
fn excp(srcs: &[(f64, bool, bool)], r: f64, r_tiny: bool, exact: bool) -> u32 {
    let nan_in = srcs.iter().any(|s| s.0.is_nan());
    let inf_in = srcs.iter().any(|s| s.0.is_infinite());
    let inexact = !exact && !r.is_nan() && !nan_in;
    let mut f = 0;
    if (r.is_nan() && !nan_in) || srcs.iter().any(|s| s.2) {
        f |= 1;
    }
    if srcs.iter().any(|s| s.1) {
        f |= 2;
    }
    if r.is_infinite() && !inf_in {
        f |= 8;
    }
    if r_tiny && inexact {
        f |= 16;
    }
    if inexact {
        f |= 32;
    }
    f
}

fn src32(b: u32) -> (f64, bool, bool) {
    let x = f32::from_bits(b);
    (x as f64, x.is_subnormal(), x.is_nan() && b & 0x0040_0000 == 0)
}

fn src16(b: u32) -> (f64, bool, bool) {
    let b = b & 0xFFFF;
    (
        from_f16(b as u16) as f64,
        b & 0x7C00 == 0 && b & 0x3FF != 0,
        b & 0x7C00 == 0x7C00 && b & 0x3FF != 0 && b & 0x200 == 0,
    )
}

fn tiny32(r: f32) -> bool {
    r.abs() < f32::MIN_POSITIVE
}

/// Per lane, the exception flags of `trans_flags`'s operations (r[0..6]) and of the even-lane multiply (r[6]).
fn lane_flags(w: &[u32; 4]) -> [u32; 7] {
    let (x, y, z) = (f32::from_bits(w[0]), f32::from_bits(w[1]), f32::from_bits(w[2]));
    let (sx, sy, sz) = (src32(w[0]), src32(w[1]), src32(w[2]));
    let add = x + y;
    let (s, exact) = two_sum(x as f64, y as f64);
    let f_add = excp(&[sx, sy], add as f64, tiny32(add), exact && (add as f64 == s));
    let mul = x * y;
    let f_mul = excp(&[sx, sy], mul as f64, tiny32(mul), mul as f64 == x as f64 * y as f64);
    let fma = x.mul_add(y, z);
    let (s, exact) = two_sum(x as f64 * y as f64, z as f64);
    let f_fma = excp(&[sx, sy, sz], fma as f64, tiny32(fma), exact && fma as f64 == s);
    let h = to_f16(x as f64);
    let hv = from_f16(h) as f64;
    let f_cvt = excp(&[sx], hv, hv.abs() < 2f64.powi(-14), hv == x as f64);
    let (a, b) = (src16(w[0]), src16(w[1]));
    let sum = a.0 + b.0;
    let hs = from_f16(to_f16(sum)) as f64;
    let f_h = excp(&[a, b], hs, hs.abs() < 2f64.powi(-14), hs == sum);
    let u = f64::from_bits((w[1] as u64) << 32 | w[0] as u64);
    let v = f64::from_bits((w[3] as u64) << 32 | w[2] as u64);
    let snan64 = |d: f64| d.is_nan() && d.to_bits() & (1 << 51) == 0;
    let (d, exact) = two_sum(u, v);
    let f_d = excp(
        &[(u, u.is_subnormal(), snan64(u)), (v, v.is_subnormal(), snan64(v))],
        d,
        d.abs() < f64::MIN_POSITIVE,
        exact,
    );
    [f_add, f_mul, f_fma, f_cvt, f_h, f_d, f_mul]
}

/// TRAPSTS.EXCP after float arithmetic, the wave's (every active lane's flags), sticky: with exceptions detected
/// because the kernel reads TRAPSTS, none enabled.
#[test]
fn exception_flags() {
    if !have_device() || gfx1250() {
        return;
    }
    let mut ins = inputs(71);
    // Waves whose lanes are all tame (so that one lane's flags show) and some with overflowing odd lanes, which
    // the even-lane multiply must not count.
    for (l, w) in ins.iter_mut().enumerate() {
        if l / 64 % 4 == 1 {
            *w = [1.5f32.to_bits(), 2.0f32.to_bits(), 0.25f32.to_bits(), 0];
        }
        if l / 64 % 4 == 2 {
            let big = if l % 2 == 1 { 3e38f32 } else { 1.0 };
            *w = [big.to_bits(), big.to_bits(), 0, 0];
        }
    }
    let out = run("trans_flags", &ins);
    let mut bad = Vec::new();
    for (wave, (lanes, got)) in ins.chunks(64).zip(out.chunks(64)).enumerate() {
        let mut want = [0u32; 7];
        for (l, w) in lanes.iter().enumerate() {
            let f = lane_flags(w);
            for (k, v) in want.iter_mut().enumerate().take(6) {
                *v |= f[k];
            }
            if l % 2 == 0 {
                want[6] |= f[6];
            }
        }
        for (l, o) in got.iter().enumerate() {
            for (k, v) in want.iter().enumerate() {
                if o[k] & 0x7F != *v {
                    bad.push(format!("wave {wave} lane {l} [{k}]: {:#x}, want {v:#x}", o[k]));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong, first: {:?}", bad.len(), &bad[..bad.len().min(10)]);
}

/// MODE.EXCP_EN with overflow enabled: no lane overflows, so no trap, and the product is the product.
#[test]
fn enabled_exceptions_not_raised_do_not_trap() {
    if !have_device() || gfx1250() {
        return;
    }
    let ins: Vec<[u32; 4]> = (0..LANES).map(|l| [(l as f32).to_bits(), 3.0f32.to_bits(), 0, 0]).collect();
    let out = run("trans_trap_overflow", &ins);
    assert!(out.iter().enumerate().all(|(l, o)| o[0] == (l as f32 * 3.0).to_bits()));
}

/// A float's class from its bits (`w` wide): NaN, signaling NaN, infinity, zero, denormal.
fn class_of(b: u64, w: u32) -> [bool; 5] {
    let (mag, inf, quiet, min) = match w {
        16 => (0x7FFF, 0x7C00, 0x200, 0x400),
        32 => (0x7FFF_FFFF, 0x7F80_0000, 0x40_0000, 0x80_0000),
        _ => (0x7FFF_FFFF_FFFF_FFFFu64, 0x7FF0_0000_0000_0000, 1 << 51, 1 << 52),
    };
    let m = b & mag;
    [m > inf, m > inf && b & quiet == 0, m == inf, m == 0, m != 0 && m < min]
}

/// TRAPSTS.EXCP of an f32 transcendental (`op` of x giving r), as the translator documents them (zlocm-ptx
/// excp.rs).
fn trans_excp(op: &str, xb: u32, rb: u32) -> u32 {
    let [xn, xs, xi, xz, xd] = class_of(xb as u64, 32);
    let [rn, _, ri, _, _] = class_of(rb as u64, 32);
    let (x, r) = (f32::from_bits(xb) as f64, f32::from_bits(rb) as f64);
    let mut f = 0;
    if xs || (rn && !xn) {
        f |= 1;
    }
    if xd {
        f |= 2;
    }
    let div0 = matches!(op, "rcp" | "rsq" | "log") && (xz || xd) && ri;
    if div0 {
        f |= 4;
    }
    if ri && !xn && !xi && !div0 {
        f |= 8;
    }
    let (mant, exp, sign) = (xb & 0x7F_FFFF, xb >> 23 & 0xFF, xb >> 31);
    let exact = match op {
        "rcp" => r * x == 1.0,
        "sqrt" => r * r == x,
        "rsq" => mant == 0 && exp != 0 && exp % 2 == 1,
        "log" => mant == 0 && exp != 0 && sign == 0,
        "exp" => x.round() == x && r.abs() >= f32::MIN_POSITIVE as f64 && r.is_finite(),
        _ => (4.0 * x).round() == 4.0 * x,
    };
    let inexact = !(xn || xi || div0 || rn || exact);
    if inexact && r.abs() < f32::MIN_POSITIVE as f64 {
        f |= 16;
    }
    if inexact {
        f |= 32;
    }
    f
}

/// Per wave one input (`cases`, then random ones), all its lanes alike so that the wave's flags are one lane's.
fn wave_inputs() -> Vec<[u32; 4]> {
    let f = |v: f32| v.to_bits();
    let snan = 0x7F80_0001;
    let qnan = 0x7FC0_0000;
    let cases: Vec<[u32; 4]> = vec![
        [f(1.0), f(1.0), f(1.0), 0],
        [f(2.0), f(4.0), f(8.0), 0],
        [f(3.0), f(7.0), f(21.0), 0],
        [0, f(1.0), f(1.0), 0],
        [0x8000_0000, 0, 0, 0],
        [0x7F80_0000, 0x7F80_0000, 0x7F80_0000, 0],
        [0xFF80_0000, f(1.0), 0x7F80_0000, 0],
        [snan, f(1.0), f(2.0), 0],
        [f(1.0), snan, f(2.0), 0],
        [f(1.0), f(2.0), snan, 0],
        [qnan, f(1.0), f(2.0), 0],
        [f(1.0), qnan, f(2.0), 0],
        [1, f(1.0), f(2.0), 0],
        [f(1.0), 1, f(2.0), 0],
        [f(1.0), f(2.0), 1, 0],
        [f(-1.0), f(-4.0), f(2.0), 0],
        [f(-4.0), f(0.0), f(5.0), 0],
        [f(0.25), f(0.5), f(0.75), 0],
        [f(0.5), f(3e38), f(3e38), 0],
        [f(3e38), f(3e38), f(1e-38), 0],
        [f(200.0), f(1e-30), f(1e-30), 0],
        [f(-200.0), f(1e30), f(1.0), 0],
        [f(1e-38), f(1e-38), f(1e-38), 0],
        [f(1e38), f(1e-5), f(1e33), 0],
        [f(16.0), f(0.0), f(0.0), 0],
        [f(1.5), f(2.5), f(3.75), 0],
        [f(-0.5), f(-0.5), f(0.25), 0],
        [f(127.0), f(128.0), f(-150.0), 0],
        [0x7F7F_FFFF, 0x0080_0000, f(1.0), 0],
        [0x3C00_7E01, 0x7C01_3C00, 0, 0x7FF0_0000],
        [0x7E00_3C00, 0x3C00_FC01, 0, 0x7FF8_0000],
        [0x0001_3C00, 0x3C00_0000, 0x0000_0001, 0x3FF0_0000],
    ];
    let r = xorshift(4 * 64, 977);
    (0..LANES)
        .map(|l| {
            let wave = l / 64;
            cases.get(wave).copied().unwrap_or_else(|| {
                let k = 4 * wave;
                [r[k], ((((r[k + 1] as f64 / 2f64.powi(32)) - 0.5) * 512.0) as f32).to_bits(), r[k + 2], r[k + 3]]
            })
        })
        .collect()
}

/// Exception flags of the transcendentals and division steps, from their sources and (the GPU's) results.
#[test]
fn transcendental_and_division_exceptions() {
    if !have_device() || gfx1250() {
        return;
    }
    let ins = wave_inputs();
    let out = run("trans_flags_trans", &ins);
    let mut bad = Vec::new();
    for (l, (w, o)) in ins.iter().zip(&out).enumerate().step_by(64) {
        let (x, y, z) = (w[0], w[1], w[2]);
        let mut want = [0u32; 8];
        for (k, op) in [(0, "rcp"), (1, "sqrt"), (2, "log"), (3, "exp"), (6, "rsq"), (7, "sin")] {
            want[k] = trans_excp(op, x, o[8 + k]);
        }
        // div_fixup: quotient x, denominator y, numerator z.
        let ([dn, ds, di, dz, dd], [nn, ns, ni, nz, nd]) = (class_of(y as u64, 32), class_of(z as u64, 32));
        let r = o[12];
        let [_, _, ri, _, _] = class_of(r as u64, 32);
        let mut f = 0;
        if ds || ns || (dz && nz) || (di && ni) {
            f |= 1;
        }
        if dd || nd {
            f |= 2;
        }
        let n_special = nn || ni || nz;
        if dz && !n_special {
            f |= 4;
        }
        let normal = !n_special && !(dn || di || dz);
        if normal && ri {
            f |= 8;
        }
        let (q, d, n) =
            (f32::from_bits(r).abs() as f64, f32::from_bits(y).abs() as f64, f32::from_bits(z).abs() as f64);
        let inexact = normal && q * d != n;
        if inexact && q < f32::MIN_POSITIVE as f64 {
            f |= 16;
        }
        if inexact {
            f |= 32;
        }
        want[4] = f;
        // div_fmas with VCC clear: an fma.
        let src: Vec<[bool; 5]> = [x, y, z].iter().map(|b| class_of(*b as u64, 32)).collect();
        let r = o[13];
        let [rn, _, ri, _, _] = class_of(r as u64, 32);
        let nan_in = src.iter().any(|c| c[0]);
        let special = nan_in || src.iter().any(|c| c[2]);
        let mut f = 0;
        if src.iter().any(|c| c[1]) || (rn && !nan_in) {
            f |= 1;
        }
        if src.iter().any(|c| c[4]) {
            f |= 2;
        }
        if ri && !special {
            f |= 8;
        }
        let (a, b, c) = (f32::from_bits(x) as f64, f32::from_bits(y) as f64, f32::from_bits(z) as f64);
        let (s, exact) = two_sum(a * b, c);
        let inexact = !special && !(exact && f32::from_bits(r) as f64 == s);
        if inexact && tiny32(f32::from_bits(r)) {
            f |= 16;
        }
        if inexact {
            f |= 32;
        }
        want[5] = f;
        for k in 0..8 {
            if o[k] & 0x7F != want[k] {
                bad.push(format!(
                    "lane {l} {w:08x?} [{k}]: {:#x}, want {:#x} (result {:#010x})",
                    o[k],
                    want[k],
                    o[8 + k]
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong: {:?}", bad.len(), &bad[..bad.len().min(12)]);
}

/// Exception flags of rcp_iflag, div_scale, minimum/maximum/median and compares (IEEE mode, the kernel's).
#[test]
fn ieee_mode_exceptions() {
    if !have_device() || gfx1250() {
        return;
    }
    let ins = wave_inputs();
    let out = run("trans_flags_ieee", &ins);
    let mut bad = Vec::new();
    for (l, (w, o)) in ins.iter().zip(&out).enumerate().step_by(64) {
        let c32: Vec<[bool; 5]> = w[..3].iter().map(|b| class_of(*b as u64, 32)).collect();
        let c16: Vec<[bool; 5]> = w[..2].iter().map(|b| class_of((b & 0xFFFF) as u64, 16)).collect();
        let hi16: Vec<[bool; 5]> = w[..2].iter().map(|b| class_of((b >> 16) as u64, 16)).collect();
        let c64 = [w[0] as u64 | (w[1] as u64) << 32, w[2] as u64 | (w[3] as u64) << 32].map(|b| class_of(b, 64));
        let snan = |c: &[[bool; 5]]| u32::from(c.iter().any(|c| c[1]));
        let nan = |c: &[[bool; 5]]| u32::from(c.iter().any(|c| c[0]));
        let mut want = [0u32; 14];
        want[0] = if c32[0][3] || c32[0][4] { 64 } else { 0 };
        want[1] = snan(&c32) | if c32.iter().any(|c| c[4]) { 2 } else { 0 };
        want[2] = snan(&c32[..2]);
        want[3] = snan(&c32);
        want[4] = nan(&c32[..2]);
        want[5] = snan(&c32[..2]);
        want[6] = nan(&c32[..2]);
        want[7] = snan(&c16) | snan(&hi16);
        want[8] = 0;
        want[9] = {
            // sqrt of an f16: invalid, denormal, inexact (and the rest cannot happen).
            let b = w[0] & 0xFFFF;
            let [n, s, _, _, d] = c16[0];
            let v = from_f16(b as u16) as f64;
            let r = from_f16(to_f16(v.sqrt())) as f64;
            let mut f = 0;
            if s || (v < 0.0 && !n) {
                f |= 1;
            }
            if d {
                f |= 2;
            }
            if !n && v >= 0.0 && v.is_finite() && r * r != v {
                f |= 32;
            }
            f
        };
        want[10] = nan(&c16);
        want[11] = snan(&c64);
        want[12] = 0;
        want[13] = 1;
        for k in 0..14 {
            if o[k] & 0x7F != want[k] {
                bad.push(format!("lane {l} {w:08x?} [{k}]: {:#x}, want {:#x}", o[k], want[k]));
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong: {:?}", bad.len(), &bad[..bad.len().min(12)]);
}

/// Exception flags of sources from other lanes (DPP: only the lanes that execute) and halves (SDWA selection,
/// packed op_sel / op_sel_hi).
#[test]
fn cross_lane_and_half_exceptions() {
    if !have_device() || gfx1250() {
        return;
    }
    let out = run("trans_flags_lanes", &inputs(5));
    let want = [1, 0, 1, 0, 0, 1];
    for (l, o) in out.iter().enumerate() {
        assert_eq!(o[..6].iter().map(|f| f & 0x7F).collect::<Vec<_>>(), want, "lane {l}");
    }
}
