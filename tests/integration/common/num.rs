//! Number formats and deterministic test data, on the CPU alone: for the kernel tests (through `common`) and the
//! hipBLAS tests (`#[path = "common/num.rs"]`).
#![allow(dead_code)]

/// `n` values of the xorshift32 generator from `state` (not 0), each after one step.
pub fn xorshift(n: usize, mut state: u32) -> Vec<u32> {
    (0..n)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        })
        .collect()
}

/// `n` values in [-1, 1) from a small LCG, the same on every run. Each is a multiple of 2^-23, exact in f32 too.
pub fn values(n: usize, seed: u32) -> Vec<f64> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (s >> 8) as f64 / (1 << 23) as f64 - 1.0
        })
        .collect()
}

/// `values` as f32.
pub fn values_f32(n: usize, seed: u32) -> Vec<f32> {
    values(n, seed).into_iter().map(|v| v as f32).collect()
}

/// The value of the low `width` bits of `x` as a float without infinities and NaNs: sign, exponent of bias `bias`,
/// `mbits` mantissa bits (OCP's FP6 and FP4, and the finite values of its FP8).
pub fn minifloat(x: u64, width: u32, mbits: u32, bias: i32) -> f64 {
    let mag = x & ((1 << (width - 1)) - 1);
    let (s, e, m) = ((x >> (width - 1)) & 1, mag >> mbits, x & ((1 << mbits) - 1));
    let scale = (1u64 << mbits) as f64;
    let v = if e == 0 {
        m as f64 / scale * 2f64.powi(1 - bias)
    } else {
        (1.0 + m as f64 / scale) * 2f64.powi(e as i32 - bias)
    };
    if s == 1 { -v } else { v }
}

/// The value of the OCP 8-bit float in the low byte of `b`: E4M3 (`bf8` false; no infinities, 0x7F NaN) or E5M2.
pub fn from_fp8(b: u32, bf8: bool) -> f32 {
    let (b, mag) = (b & 0xff, b & 0x7f);
    if bf8 && mag < 0x7c {
        return minifloat(b as u64, 8, 2, 15) as f32;
    }
    if !bf8 && mag < 0x7f {
        return minifloat(b as u64, 8, 3, 7) as f32;
    }
    let v = if bf8 && mag == 0x7c { f32::INFINITY } else { f32::NAN };
    if b >> 7 == 1 { -v } else { v }
}

/// The value of the f16 `b`.
pub fn from_f16(b: u16) -> f32 {
    let (s, e, m) = (b >> 15 & 1, b >> 10 & 31, b & 0x3ff);
    let v = match e {
        0 => m as f32 * 2f32.powi(-24),
        31 if m == 0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + m as f32 / 1024.0) * 2f32.powi(e as i32 - 15),
    };
    if s == 1 { -v } else { v }
}

/// The f16 that is exactly the f32 `x` (normal, zero, infinity or NaN).
pub fn half(x: f32) -> u16 {
    let b = x.to_bits();
    let s = (b >> 16) & 0x8000;
    let h = if x.is_nan() {
        s | 0x7e00
    } else if x == 0.0 {
        s
    } else if x.is_infinite() || x.abs() > 65504.0 {
        s | 0x7c00
    } else {
        s | ((b >> 23 & 0xff) - 112) << 10 | (b >> 13 & 0x3ff)
    };
    h as u16
}

/// `x` as a bf16, to nearest (ties to even).
pub fn bf16(x: f32) -> u16 {
    let b = x.to_bits();
    ((b + 0x7FFF + ((b >> 16) & 1)) >> 16) as u16
}

/// The value of the bf16 `x`.
pub fn from_bf16(x: u16) -> f32 {
    f32::from_bits((x as u32) << 16)
}
