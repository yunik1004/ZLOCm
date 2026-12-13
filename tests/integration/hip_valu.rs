//! The kernels of tests/data/kernels/valu.hip run through zlocm and checked against the CPU: lane i reads
//! a[4i .. 4i + 3] (x, y, z, w) and writes out[16i .. 16i + 15], every output starting as w.

mod common;

use common::num::*;
use common::*;

const LANES: usize = 1000;
const BLOCK: u32 = 256;

fn valu() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/valu.co") } else { include_bytes!("../data/gfx950/valu.co") }
}

/// Runs kernel `name` on `inputs` (four per lane) and returns 16 outputs per lane.
fn run(name: &str, inputs: &[[u32; 4]]) -> Vec<[u32; 16]> {
    let a: Vec<u32> = inputs.iter().flatten().copied().collect();
    let grid = (inputs.len() as u32).div_ceil(BLOCK);
    let out = run_kernel(valu(), name, grid, BLOCK, &a, &a, 16 * inputs.len());
    out.chunks(16).map(|c| c.try_into().unwrap()).collect()
}

fn random(seed: u32) -> Vec<[u32; 4]> {
    let d = xorshift(4 * LANES, seed.wrapping_mul(2654435761).wrapping_add(7));
    d.chunks(4).map(|c| c.try_into().unwrap()).collect()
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

/// v_div_fixup_f16's pseudocode (CDNA 4 ISA): q's magnitude with the sign of n / d, or the special quotient.
fn fixup16(q: u32, d: u32, n: u32) -> u32 {
    let (ad, an, sign) = (d & 0x7FFF, n & 0x7FFF, (d ^ n) & 0x8000);
    if an > 0x7C00 {
        n | 0x200
    } else if ad > 0x7C00 {
        d | 0x200
    } else if ad == 0 && an == 0 || ad == 0x7C00 && an == 0x7C00 {
        0xFE00
    } else if ad == 0 || an == 0x7C00 {
        sign | 0x7C00
    } else if ad == 0x7C00 || an == 0 {
        sign
    } else {
        sign | q & 0x7FFF
    }
}

/// The factor of a `mul:2` output modifier: 1 in IEEE mode, which gfx950 kernels run in (the CDNA 4 ISA: "Output
/// modifiers are ignored if the IEEE mode bit is set"), 2 on GFX12, which has no IEEE mode.
fn omod2() -> f32 {
    if gfx1250() { 2.0 } else { 1.0 }
}

fn h(b: u32) -> f64 {
    from_f16(b as u16) as f64
}

/// Whether two f16s are the same value (both NaN, or equal; zeros of either sign alike).
fn same16(got: u32, want: u32) -> bool {
    let (g, w) = (h(got & 0xFFFF), h(want & 0xFFFF));
    (g.is_nan() && w.is_nan()) || g == w
}

fn lo(v: u32) -> u32 {
    v & 0xFFFF
}

fn hi(v: u32) -> u32 {
    v >> 16
}

fn absdiff(a: u32, b: u32) -> u32 {
    a.max(b) - a.min(b)
}

fn sad8(a: u32, b: u32, masked: bool) -> u32 {
    (0..4)
        .map(|k| (a >> (8 * k) & 0xFF, b >> (8 * k) & 0xFF))
        .filter(|&(_, y)| !masked || y != 0)
        .map(|(x, y)| absdiff(x, y))
        .sum()
}

fn prng(x: u32) -> u32 {
    x << 1 ^ if x >> 31 == 1 { 197 } else { 0 }
}

fn cvt_off(x: u32) -> f32 {
    ((x & 15) ^ 8) as f32 / 16.0 - 0.5
}

/// The CDNA2 ISA's v_screen_partition_4se_b32 table.
#[rustfmt::skip]
const SCREEN: [u8; 256] = [
    0x1, 0x3, 0x7, 0xf, 0x5, 0xf, 0xf, 0xf, 0x7, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf,
    0xf, 0x2, 0x6, 0xe, 0xf, 0xa, 0xf, 0xf, 0xf, 0xb, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf,
    0xd, 0xf, 0x4, 0xc, 0xf, 0xf, 0x5, 0xf, 0xf, 0xf, 0xd, 0xf, 0xf, 0xf, 0xf, 0xf,
    0x9, 0xb, 0xf, 0x8, 0xf, 0xf, 0xf, 0xa, 0xf, 0xf, 0xf, 0xe, 0xf, 0xf, 0xf, 0xf,
    0xf, 0xf, 0xf, 0xf, 0x4, 0xc, 0xd, 0xf, 0x6, 0xf, 0xf, 0xf, 0xe, 0xf, 0xf, 0xf,
    0xf, 0xf, 0xf, 0xf, 0xf, 0x8, 0x9, 0xb, 0xf, 0x9, 0x9, 0xf, 0xf, 0xd, 0xf, 0xf,
    0xf, 0xf, 0xf, 0xf, 0x7, 0xf, 0x1, 0x3, 0xf, 0xf, 0x9, 0xf, 0xf, 0xf, 0xb, 0xf,
    0xf, 0xf, 0xf, 0xf, 0x6, 0xe, 0xf, 0x2, 0x6, 0xf, 0xf, 0x6, 0xf, 0xf, 0xf, 0x7,
    0xb, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0x2, 0x3, 0xb, 0xf, 0xa, 0xf, 0xf, 0xf,
    0xf, 0x7, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0x1, 0x9, 0xd, 0xf, 0x5, 0xf, 0xf,
    0xf, 0xf, 0xe, 0xf, 0xf, 0xf, 0xf, 0xf, 0xe, 0xf, 0x8, 0xc, 0xf, 0xf, 0xa, 0xf,
    0xf, 0xf, 0xf, 0xd, 0xf, 0xf, 0xf, 0xf, 0x6, 0x7, 0xf, 0x4, 0xf, 0xf, 0xf, 0x5,
    0x9, 0xf, 0xf, 0xf, 0xd, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0x8, 0xc, 0xe, 0xf,
    0xf, 0x6, 0x6, 0xf, 0xf, 0xe, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0x4, 0x6, 0x7,
    0xf, 0xf, 0x6, 0xf, 0xf, 0xf, 0x7, 0xf, 0xf, 0xf, 0xf, 0xf, 0xb, 0xf, 0x2, 0x3,
    0x9, 0xf, 0xf, 0x9, 0xf, 0xf, 0xf, 0xb, 0xf, 0xf, 0xf, 0xf, 0x9, 0xd, 0xf, 0x1,
];

/// Whether `got` is within a few ulps of `want` (both NaN, or equal infinities/zeros, alike).
fn close(got: u32, want: f64) -> bool {
    let (g, want) = (f32::from_bits(got) as f64, want as f32 as f64);
    if want.is_nan() || !want.is_finite() || want == 0.0 {
        return (g.is_nan() && want.is_nan()) || g == want;
    }
    (g - want).abs() <= want.abs() * 4.0 * f32::EPSILON as f64 + 4e-7
}

#[test]
fn sad_prng_lerp_and_offsets() {
    if !have_device() {
        return;
    }
    let mut inputs = random(1);
    for (k, v) in inputs.iter_mut().enumerate() {
        // w: an exponent k/8 in [-150, 150) for the legacy exp.
        v[3] = ((k as i32 * 37 % 2400 - 1200) as f32 / 8.0).to_bits();
    }
    let got = run("valu_words", &inputs);
    for (k, (&[x, y, z, w], g)) in inputs.iter().zip(&got).enumerate() {
        let lerp = (0..4).fold(0, |r, b| {
            let s = (x >> (8 * b) & 0xFF) + (y >> (8 * b) & 0xFF) + (z >> (8 * b) & 1);
            r | (s >> 1) << (8 * b)
        });
        let sad16 = absdiff(lo(x), lo(y)) + absdiff(hi(x), hi(y));
        let mut want = [
            cvt_off(x).to_bits(),
            prng(x),
            lerp,
            z.wrapping_add(sad8(x, y, false)),
            z.wrapping_add(sad8(x, y, false) << 16),
            z.wrapping_add(sad16),
            z.wrapping_add(absdiff(x, y)),
            z.wrapping_add(sad8(x, y, true)),
            z.saturating_add(absdiff(x, y)),
            (cvt_off(x) * omod2()).to_bits(),
            prng(y),
            w,
            w,
            w,
            w,
            w,
        ];
        if !gfx1250() {
            want[11] = SCREEN[(x & 0xFF) as usize] as u32;
            want[14] = lo(w) | (prng(x >> 8 & 0xFF) & 0xFFFF) << 16;
            want[15] = z.saturating_add(sad8(x, y, true));
            let e = f32::from_bits(w) as f64;
            assert!(close(g[12], if e < -126.0 { 0.0 } else { e.exp2() }), "lane {k} exp_legacy({e}): {:#x}", g[12]);
            // Denormal inputs flush to zero.
            let l = f32::from_bits(y);
            let l = if l.is_subnormal() { 0.0 * l.signum() } else { l } as f64;
            let lw = if l == 0.0 {
                f64::NEG_INFINITY
            } else if l < 0.0 {
                f64::NAN
            } else {
                l.log2()
            };
            assert!(close(g[13], lw), "lane {k} log_legacy({l}): {}", f32::from_bits(g[13]));
            want[12] = g[12];
            want[13] = g[13];
        }
        assert_eq!(g, &want, "lane {k}: x {x:#x} y {y:#x} z {z:#x}");
    }
}

/// The cube map ops on (x, y, z): face id, s, t, 2 * major axis.
fn cube(x: f32, y: f32, z: f32) -> [f32; 4] {
    let (ax, ay, az) = (x.abs(), y.abs(), z.abs());
    if az >= ax && az >= ay {
        [if z < 0.0 { 5.0 } else { 4.0 }, if z < 0.0 { -x } else { x }, -y, 2.0 * z]
    } else if ay >= ax {
        [if y < 0.0 { 3.0 } else { 2.0 }, x, if y < 0.0 { -z } else { z }, 2.0 * y]
    } else {
        [if x < 0.0 { 1.0 } else { 0.0 }, if x < 0.0 { z } else { -z }, -y, 2.0 * x]
    }
}

#[test]
fn cube_map() {
    if !have_device() {
        return;
    }
    let mut inputs: Vec<[u32; 4]> = random(2)
        .iter()
        .map(|r| [r[0], r[1], r[2], r[3]].map(|v| ((v % 4001) as f32 / 100.0 - 20.0).to_bits()))
        .collect();
    // Ties between the axes' magnitudes.
    for (k, v) in inputs.iter_mut().enumerate().step_by(7) {
        v[k % 3] = v[(k + 1) % 3] ^ (k as u32 & 1) << 31;
    }
    let got = run("valu_cube", &inputs);
    for (k, (&[x, y, z, w], g)) in inputs.iter().zip(&got).enumerate() {
        let (fx, fy, fz) = (f32::from_bits(x), f32::from_bits(y), f32::from_bits(z));
        let c = cube(fx, fy, fz);
        let mut want = [0; 16];
        want[..4].copy_from_slice(&c.map(f32::to_bits));
        want[4] = cube(-fx, fy.abs(), fz)[3].to_bits();
        // OMOD: ignored in IEEE mode (gfx950 kernels run with MODE.IEEE set), applied on GFX12, which has no such mode.
        want[5] = (cube(fx, -fy, fz)[1] * omod2()).to_bits();
        want[6] = c[0].clamp(0.0, 1.0).to_bits();
        want[7] = cube(fx, fy, -fz.abs())[2].to_bits();
        want[8..].fill(w);
        assert_eq!(g, &want, "lane {k}: ({fx}, {fy}, {fz})");
    }
}

#[test]
fn quad_sads() {
    if !have_device() {
        return;
    }
    let mut inputs = random(3);
    // Some zero bytes in src1 for the masked forms, small sums for the 16-bit ones.
    for (k, v) in inputs.iter_mut().enumerate() {
        v[2] &= [0xFFFFFFFF, 0xFF00FF00, 0x00FFFF00, 0x0F0F0F0F][k % 4];
        if k % 2 == 1 {
            v[1] &= 0xFF00FFFF;
        }
    }
    let got = run("valu_qsad", &inputs);
    for (k, (&[x, y, z, w], g)) in inputs.iter().zip(&got).enumerate() {
        let (s0, s2) = ((y as u64) << 32 | x as u64, (x as u64) << 32 | y as u64);
        let c = [x, y, z, w];
        let sums = |masked: bool, clamp: bool, s2: u64| -> [u32; 2] {
            let p: Vec<u32> = (0..4)
                .map(|j| {
                    let s = sad8((s0 >> (8 * j)) as u32, z, masked) + (s2 >> (16 * j) & 0xFFFF) as u32;
                    if clamp { s.min(0xFFFF) } else { s & 0xFFFF }
                })
                .collect();
            [p[0] | p[1] << 16, p[2] | p[3] << 16]
        };
        let mut want = [w; 16];
        want[..2].copy_from_slice(&sums(false, false, s2));
        want[2..4].copy_from_slice(&sums(true, false, s2));
        for j in 0..4 {
            want[4 + j] = c[j].wrapping_add(sad8((s0 >> (8 * j)) as u32, z, true));
        }
        want[8..10].copy_from_slice(&sums(false, true, s2));
        // src2 the inline constant 1.0: its f64 bits.
        want[10..12].copy_from_slice(&sums(false, false, 1f64.to_bits()));
        assert_eq!(g, &want, "lane {k}: x {x:#x} y {y:#x} z {z:#x}");
    }
}

/// f32_to_snorm / f32_to_unorm: x * 32767 (65535) to nearest even, saturated, NaN 0.
fn norm(x: f64, signed: bool) -> u32 {
    if x.is_nan() {
        return 0;
    }
    if signed {
        ((x * 32767.0).round_ties_even().clamp(-32767.0, 32767.0) as i32 as u32) & 0xFFFF
    } else {
        (x * 65535.0).round_ties_even().clamp(0.0, 65535.0) as u32
    }
}

fn u8_of(x: f32) -> u32 {
    if x.is_nan() { 0 } else { (x as f64).round_ties_even().clamp(0.0, 255.0) as u32 }
}

fn sat8(v: i32, signed: bool) -> u32 {
    (if signed { v.clamp(-128, 127) } else { v.clamp(0, 255) }) as u32 & 0xFF
}

#[test]
fn packing_conversions() {
    if !have_device() {
        return;
    }
    let inputs: Vec<[u32; 4]> = random(4)
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let x = (r[0] % 3001) as f32 / 1000.0 - 1.5;
            let y = if k % 17 == 5 { f32::NAN } else { (r[1] % 1281) as f32 / 4.0 - 20.0 };
            let w = if k.is_multiple_of(3) {
                r[3]
            } else {
                to_f16((r[3] % 3001) as f64 / 1000.0 - 1.5) as u32
                    | (to_f16((r[3] >> 16) as f64 / 20000.0 - 1.5) as u32) << 16
            };
            [x.to_bits(), y.to_bits(), r[2], w]
        })
        .collect();
    let got = run("valu_pack", &inputs);
    for (k, (&[x, y, z, w], g)) in inputs.iter().zip(&got).enumerate() {
        let (fx, fy) = (f32::from_bits(x), f32::from_bits(y));
        let byte = |into: u32, v: u32, at: u32| into & !(0xFF << (8 * at)) | v << (8 * at);
        let mut want = [w; 16];
        want[0] = byte(x, u8_of(fy), z & 3);
        if !gfx1250() {
            want[1] = byte(x, u8_of(fy), z & 3);
        }
        want[2] = norm(fx as f64, true) | norm(fy as f64, true) << 16;
        want[3] = norm(fx as f64, false) | norm(-fx as f64, false) << 16;
        want[4] = norm(h(lo(w)), true) | norm(h(hi(w)), true) << 16;
        want[5] = norm(-h(hi(w)), false) | norm(h(lo(w)), false) << 16;
        let s = y & 31;
        for (j, signed) in [(6, true), (7, false)] {
            want[j] = (w & 0xFFFF0000) | sat8(z as i32 >> s, signed) | sat8(w as i32 >> s, signed) << 8;
        }
        want[10] = byte(z, u8_of(-fy), 3);
        if gfx1250() {
            let big = fy * 200.0;
            let i16_of = |v: f32| (v as i32).clamp(-32768, 32767) as u32 & 0xFFFF;
            let u16_of = |v: f32| (v as u32).min(65535);
            want[8] = i16_of(big) | i16_of(fx) << 16;
            want[9] = u16_of(big) | u16_of(-big) << 16;
        }
        assert_eq!(g, &want, "lane {k}: x {fx} y {fy} z {z:#x} w {w:#x}");
    }
}

/// Median of three f16 values; with a NaN, the least of the others (as IEEE minNum).
fn med3(a: f64, b: f64, c: f64) -> f64 {
    if a.is_nan() || b.is_nan() || c.is_nan() {
        return [a, b, c].into_iter().fold(f64::NAN, f64::min);
    }
    a.min(b).max(a.max(b).min(c))
}

/// v_min_f16 / v_max_f16 of f16 bits in IEEE mode (CDNA 4 ISA pseudocode): a signaling NaN quieted (src0's first),
/// else a NaN gives the other source, -0 below +0.
fn minmax16(a: u32, b: u32, max: bool) -> u32 {
    let (a, b) = (a & 0xFFFF, b & 0xFFFF);
    let nan = |x: u32| x & 0x7FFF > 0x7C00;
    let snan = |x: u32| nan(x) && x & 0x200 == 0;
    if snan(a) {
        return a | 0x200;
    }
    if snan(b) {
        return b | 0x200;
    }
    if nan(a) {
        return b;
    }
    if nan(b) {
        return a;
    }
    let (x, y) = (h(a), h(b));
    if x == y {
        return if max { a & b } else { a | b };
    }
    if (x < y) != max { a } else { b }
}

/// v_med3_f16 of f16 bits (CDNA 4 ISA pseudocode): v_min3_f16 with a NaN among them, else the median.
fn med3_16(a: u32, b: u32, c: u32) -> u32 {
    let nan = |x: u32| x & 0x7FFF > 0x7C00;
    if nan(a) || nan(b) || nan(c) {
        return minmax16(minmax16(a, b, false), c, false);
    }
    let max3 = h(minmax16(minmax16(a, b, true), c, true));
    if max3 == h(a) {
        minmax16(b, c, true)
    } else if max3 == h(b) {
        minmax16(a, c, true)
    } else {
        minmax16(a, b, true)
    }
}

/// frexp of an f16: (significand, exponent), the value itself and 0 for zeros, infinities and NaN.
fn frexp16(b: u32) -> (u32, u32) {
    let v = h(b);
    if v == 0.0 || !v.is_finite() {
        return (b, 0);
    }
    let e = ((v.abs().to_bits() >> 52) as i32) - 1022;
    (to_f16(v / 2f64.powi(e)) as u32, e as u32 & 0xFFFF)
}

fn clamp01(v: f64) -> f64 {
    if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) }
}

#[test]
fn sixteen_bit_ops() {
    if !have_device() {
        return;
    }
    let inputs: Vec<[u32; 4]> = random(5)
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let small = |v: u32| to_f16((v % 4001) as f64 / 1000.0 - 2.0) as u32;
            let mix = |v: u32, j: usize| if (k + j).is_multiple_of(2) { v } else { small(v) | small(v >> 16) << 16 };
            [mix(r[0], 0), mix(r[1], 1), mix(r[2], k / 2), r[3]]
        })
        .collect();
    let got = run("valu_half", &inputs);
    let gfx9 = !gfx1250();
    for (k, (&[x, y, z, w], g)) in inputs.iter().zip(&got).enumerate() {
        let keep = |v: u32| w & 0xFFFF0000 | v & 0xFFFF;
        let high = |v: u32| w & 0xFFFF | (v & 0xFFFF) << 16;
        // GFX9 zeroes the high half of 16-bit VOP1 / VOP2 results, GFX12 keeps it.
        let vop1 = |v: u32| if gfx9 { v & 0xFFFF } else { keep(v) };
        let f = |v: f64| to_f16(v) as u32;
        let i16v = |v: u32| v as u16 as i16 as i32;
        let mut want = [w; 16];
        want[0] = keep(x.wrapping_add(y));
        want[1] = high(hi(x).wrapping_add(lo(y)));
        want[2] = keep((i16v(x) - i16v(y)).clamp(-32768, 32767) as u32);
        if gfx9 {
            want[3] = keep(med3_16(x, y, z));
            want[4] = high(med3_16(hi(x) ^ 0x8000, hi(y), z & 0x7FFF));
        } else {
            want[3] = keep(f(med3(h(x), h(y), h(z))));
            want[4] = high(f(med3(-h(hi(x)), h(hi(y)), h(z).abs())));
        }
        let (mant, exp) = frexp16(lo(x));
        want[8] = vop1(mant);
        want[9] = vop1(exp);
        want[10] = vop1(norm(h(x), true));
        want[11] = vop1(norm(h(x), false));
        want[15] = vop1(norm(-h(x).abs(), true));
        if gfx9 {
            want[5] = f(h(f(h(x) * h(y))) + h(z));
            want[6] = f(clamp01(h(f((-h(x)).mul_add(h(y), h(z))))));
            want[7] = fixup16(lo(z), lo(y), lo(x));
            want[12] = high(frexp16(hi(x)).0);
            want[13] = f(h(f(h(x) * 1.5)) + h(y));
            want[14] = f(h(f(h(x) * h(y))) - 1.0);
        } else {
            want[12] = keep(f(clamp01(-h(mant))));
            want[13] = keep(f(h(x).mul_add(1.5, h(y))));
            want[14] = keep(f(h(x).mul_add(h(y), -1.0)));
        }
        for j in 0..16 {
            let (gj, wj) = (g[j], want[j]);
            // f16 results: as values (NaN payloads and zero signs aside) in the half they are in.
            let float = matches!(j, 3 | 4 | 8 | 12..=14) || (gfx9 && matches!(j, 5..=7));
            let ok = if float {
                let half = if j == 4 || (j == 12 && gfx9) { 16 } else { 0 };
                same16(gj >> half, wj >> half) && (gj ^ wj) & (0xFFFF << (16 - half)) == 0
            } else {
                gj == wj
            };
            assert!(ok, "lane {k} output {j}: {gj:#x}, want {wj:#x} (x {x:#x} y {y:#x} z {z:#x} w {w:#x})");
        }
    }
}

/// Two f16s in [-2, 2] packed, from the halves of `v`.
fn small_pair(v: u32) -> u32 {
    let s = |v: u32| to_f16((v % 4001) as f64 / 1000.0 - 2.0) as u32;
    s(v) | s(v >> 16) << 16
}

/// The f16 fma of the low halves of a, b, c (in the low half).
fn fma16(a: u32, b: u32, c: u32) -> u32 {
    to_f16(h(a).mul_add(h(b), h(c))) as u32
}

#[test]
fn dpp_and_sdwa_forms() {
    if !have_device() || gfx1250() {
        return;
    }
    let inputs: Vec<[u32; 4]> = random(6)
        .iter()
        .map(|r| {
            [small_pair(r[0]), small_pair(r[1]), ((r[2] % 2001) as f32 / 100.0 - 10.0).to_bits(), small_pair(r[3])]
        })
        .collect();
    let got = run("valu_forms", &inputs);
    for (l, ([x, y, z, w], g)) in inputs.iter().zip(&got).enumerate() {
        let (x, y, z, w) = (*x, *y, *z, *w);
        let swap = inputs[l ^ 1][0];
        let shr = (l % 16 != 0).then(|| inputs[l - 1][0]);
        let mut want = [w; 16];
        // dot2c f16: -x of the neighbour lane, |y|.
        let (a, b) = (swap ^ 0x80008000, y & 0x7FFF7FFF);
        let mut acc = f32::from_bits(z);
        acc = (h(lo(a)) as f32).mul_add(h(lo(b)) as f32, acc);
        acc = (h(hi(a)) as f32).mul_add(h(hi(b)) as f32, acc);
        want[0] = acc.to_bits();
        // dot2c bf16, rows 0 and 2 written.
        let b = y ^ 0x80008000;
        let mut acc = f32::from_bits(z);
        acc = f32::from_bits(swap << 16).mul_add(f32::from_bits(b << 16), acc);
        acc = f32::from_bits(swap & 0xFFFF0000).mul_add(f32::from_bits(b & 0xFFFF0000), acc);
        want[1] = if (l % 64 / 16) % 2 == 0 { acc.to_bits() } else { z };
        let dot = |a: u32, b: u32, bits: u32| -> u32 {
            (0..32 / bits).fold(z, |s, k| {
                let e = |v: u32| ((v >> (k * bits)) << (32 - bits)) as i32 >> (32 - bits);
                s.wrapping_add((e(a) * e(b)) as u32)
            })
        };
        want[2] = dot(swap, y, 16);
        want[3] = shr.map_or(z, |a| dot(a, y, 8));
        want[4] = dot(shr.unwrap_or(0), y, 4);
        want[5] = z;
        let c = (z < w) as u32;
        let s = swap as u64 + y as u64 + c as u64;
        (want[6], want[12]) = (s as u32, (s >> 32) as u32);
        let (a, b) = ((x >> 8) & 0xFF, y & 0xFFFF);
        want[7] = lo(w) | (a.wrapping_sub(b).wrapping_sub(c) & 0xFFFF) << 16;
        want[13] = (b + c > a) as u32;
        let (a, b) = (x & 0xFF, y & 0xFF);
        want[14] = (a + c > b) as u32;
        want[8] = if want[14] == 1 { 0 } else { b - a - c };
        let s = x as u64 + y as u64 + c as u64;
        want[15] = (s >> 32) as u32;
        want[9] = if want[15] == 1 { u32::MAX } else { s as u32 };
        // pk_fmac SDWA: src0 its high word (zero-extended), result's low half to the high word, low word kept.
        want[10] = lo(w) | fma16(hi(x), y, w) << 16;
        let cl = |v: u32| to_f16(clamp01(h(v))) as u32;
        want[11] = cl(fma16(x ^ 0x8000, y, y)) | cl(fma16(hi(x) ^ 0x8000, 0, hi(y))) << 16;
        assert_eq!(g, &want, "lane {l}: x {x:#x} y {y:#x} z {z:#x} w {w:#x}");
    }
}

#[test]
fn integer_clamp() {
    if !have_device() {
        return;
    }
    let inputs: Vec<[u32; 4]> = random(7)
        .iter()
        .enumerate()
        .map(|(k, r)| if k % 2 == 1 { [r[0] & 0x80000FFF, r[1] & 0x800003FF, r[2] & 0x8000FFFF, r[3]] } else { *r })
        .collect();
    let got = run("valu_clamp", &inputs);
    let (si, su) =
        (|v: i64| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32 as u32, |v: u64| v.min(u32::MAX as u64) as u32);
    for (l, (&[x, y, z, w], g)) in inputs.iter().zip(&got).enumerate() {
        let s24 = |v: u32| ((v << 8) as i32 >> 8) as i64;
        let u24 = |v: u32| (v & 0xFFFFFF) as u64;
        let s16 = |v: u32| v as u16 as i16 as i64;
        let mut want = [w; 16];
        want[0] = si(s24(x) * s24(y));
        want[1] = su(u24(x) * u24(y));
        want[2] = si(s24(x) * s24(y) + z as i32 as i64);
        want[3] = su(u24(x) * u24(y) + z as u64);
        let mad_u16 = (lo(x) * lo(y) + lo(z)).min(0xFFFF);
        want[4] = w & 0xFFFF0000 | mad_u16;
        let mad_i16 = (s16(hi(x)) * s16(lo(y)) + s16(hi(z))).clamp(-32768, 32767) as u32 & 0xFFFF;
        want[5] = lo(w) | mad_i16 << 16;
        want[6] = su(lo(x) as u64 * lo(y) as u64 + z as u64);
        want[7] = si(s16(lo(x)) * s16(hi(y)) + z as i32 as i64);
        want[8] = w & 0xFFFF0000 | (lo(x) * lo(y) + lo(z)) & 0xFFFF;
        if !gfx1250() {
            want[9] = mad_u16;
            want[10] = (s16(x) * s16(y) + s16(z)).clamp(-32768, 32767) as u32 & 0xFFFF;
        }
        assert_eq!(g, &want, "lane {l}: x {x:#x} y {y:#x} z {z:#x} w {w:#x}");
    }
}

#[test]
fn sgpr_sources_of_f16_ops() {
    if !have_device() {
        return;
    }
    let inputs: Vec<[u32; 4]> =
        random(8).iter().map(|r| [small_pair(r[0]), small_pair(r[1]), small_pair(r[2]), r[3]]).collect();
    let got = run("valu_sgpr", &inputs);
    for (l, (&[x, y, _, w], g)) in inputs.iter().zip(&got).enumerate() {
        let s = inputs[l / lanes() * lanes()][2];
        let f = |v: f64| to_f16(v) as u32;
        let mut want = [w; 16];
        want[0] = w & 0xFFFF0000 | if gfx1250() { f(med3(h(s), h(x), h(y))) } else { med3_16(s, x, y) };
        if gfx1250() {
            want[3] = w & 0xFFFF0000 | fma16(s, x, 0x3c00);
            want[4] = w & 0xFFFF0000 | fma16(s, 0x3e00, x);
        } else {
            want[1] = f(h(f(h(x) * h(s))) + h(y));
            want[2] = fma16(x, y, s);
        }
        assert_eq!(g, &want, "lane {l}: x {x:#x} y {y:#x} s {s:#x} w {w:#x}");
    }
}

#[test]
fn dpp_of_f64() {
    if !have_device() || gfx1250() {
        return;
    }
    let vals = values(2 * LANES, 9);
    let inputs: Vec<[u32; 4]> = vals
        .chunks(2)
        .map(|v| {
            let (d, e) = (v[0].to_bits(), v[1].to_bits());
            [d as u32, (d >> 32) as u32, e as u32, (e >> 32) as u32]
        })
        .collect();
    let got = run("valu_dpp64", &inputs);
    let pair = |r: &[u32; 4], k: usize| f64::from_bits(r[k] as u64 | (r[k + 1] as u64) << 32);
    for (l, (r, g)) in inputs.iter().zip(&got).enumerate() {
        let (d, e) = (|s: usize| inputs.get(s).map(|r| pair(r, 0)), pair(r, 2));
        let bits = |v: f64| [v.to_bits() as u32, (v.to_bits() >> 32) as u32];
        let row = l & !15;
        let mut want = [r[3]; 16];
        // A source lane past the end is inactive: the lane is not written (no bound_ctrl).
        want[0..2].copy_from_slice(&bits(d(row + 3).unwrap_or(e)));
        want[2..4].copy_from_slice(&bits(d(row + 14).map_or(e, |s| s.mul_add(-e, e))));
        let q = if l % 16 == 0 { e } else { d(l - 1).unwrap().abs().sqrt() };
        want[4..6].copy_from_slice(&bits(q));
        want[6..8].copy_from_slice(&bits(d(l ^ 1).map_or(e, |s| (-s).mul_add(e, e))));
        assert_eq!(g, &want, "lane {l}: d {:?} e {e}", d(l));
    }
}
