//! The kernels of tests/data/kernels/features.hip, one group of instructions each, run through zlocm and checked
//! against the CPU. Data is u32 (float as its bits); kernels are (out, a, b, n).

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use common::*;

/// Runs feature kernel `name` on `a`, `b` with `grid` blocks of `block` threads; `out_len` u32s come back.
fn run_feature(name: &str, grid: u32, block: u32, a: &[u32], b: &[u32], out_len: usize) -> Vec<u32> {
    let f = function_in(features(), name);
    let (mut out, mut pa, mut pb) = (upload(&vec![0xDEADu32; out_len]), upload(a), upload(b));
    let mut n = a.len() as i32;
    run(f, [grid, 1, 1], [block, 1, 1], &mut [arg(&mut out), arg(&mut pa), arg(&mut pb), arg(&mut n)]);
    download(out, out_len)
}

/// Deterministic pseudo-random data.
fn data(n: usize, seed: u32) -> Vec<u32> {
    let mut x = seed.wrapping_mul(2654435761).wrapping_add(1);
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        })
        .collect()
}

fn floats(n: usize, seed: u32) -> Vec<u32> {
    data(n, seed).iter().map(|&x| ((x % 20000) as f32 / 100.0 - 100.0).to_bits()).collect()
}

const N: usize = 1000;
const BLOCK: u32 = 256;
const GRID: u32 = (N as u32).div_ceil(BLOCK);

/// Wave `w`'s values, zero past the end.
fn wave(a: &[u32], w: usize) -> impl Iterator<Item = u32> + '_ {
    let l = lanes();
    (w * l..w * l + l).map(|i| a.get(i).copied().unwrap_or(0))
}

#[test]
fn shuffle_down_reduces_a_wave() {
    if !have_device() {
        return;
    }
    let a = data(N, 1).iter().map(|x| x % 1000).collect::<Vec<_>>();
    let waves = (GRID * BLOCK) as usize / lanes();
    let got = run_feature("shfl_down_sum", GRID, BLOCK, &a, &a, waves);
    for (w, &g) in got.iter().enumerate() {
        assert_eq!(g, wave(&a, w).sum::<u32>(), "wave {w}");
    }
}

#[test]
fn shuffle_xor_reduces_a_wave() {
    if !have_device() {
        return;
    }
    let a = data(N, 2).iter().map(|x| x % 1000).collect::<Vec<_>>();
    let got = run_feature("shfl_xor_sum", GRID, BLOCK, &a, &a, N);
    for (i, &g) in got.iter().enumerate() {
        assert_eq!(g, wave(&a, i / lanes()).sum::<u32>(), "lane {i}");
    }
}

#[test]
fn shuffle_by_index() {
    if !have_device() {
        return;
    }
    let a = data(N, 3);
    let got = run_feature("shfl_index", GRID, BLOCK, &a, &a, N);
    for (i, &g) in got.iter().enumerate() {
        let l = lanes();
        let src = i / l * l + (i % l * 7 + 3) % l;
        assert_eq!(g, a.get(src).copied().unwrap_or(0), "lane {i}");
    }
}

#[test]
fn ballot_and_lane_counts() {
    if !have_device() {
        return;
    }
    let a = data(N, 4);
    let got = run_feature("ballot_count", GRID, BLOCK, &a, &a, N);
    for (i, &g) in got.iter().enumerate() {
        let w = lanes();
        let odd: Vec<bool> = wave(&a, i / w).enumerate().map(|(l, x)| i / w * w + l < N && x & 1 == 1).collect();
        let total = odd.iter().filter(|&&o| o).count() as u32;
        let below = odd[..i % w].iter().filter(|&&o| o).count() as u32;
        assert_eq!(g, total << 16 | below, "lane {i}");
    }
}

#[test]
fn packed_f32_math() {
    if !have_device() {
        return;
    }
    let (a, b) = (floats(N, 5), floats(N, 6));
    let got = run_feature("packed_f32", GRID, BLOCK, &a, &b, N);
    for i in 0..N {
        let (x, y) = (f32::from_bits(a[i]), f32::from_bits(b[i]));
        assert_eq!(got[i], (x.mul_add(y, x) + y).to_bits(), "element {i}: {x} {y}");
    }
}

#[test]
fn ieee_division_and_square_root() {
    if !have_device() {
        return;
    }
    let (a, b) = (floats(N, 7), floats(N, 8));
    let got = run_feature("divide", GRID, BLOCK, &a, &b, 2 * N);
    for i in 0..N {
        let (x, y) = (f32::from_bits(a[i]), f32::from_bits(b[i]));
        assert_eq!(got[2 * i], (x / y).to_bits(), "{x} / {y}: {}", f32::from_bits(got[2 * i]));
        assert_eq!(got[2 * i + 1], x.abs().sqrt().to_bits(), "sqrt {x}: {}", f32::from_bits(got[2 * i + 1]));
    }
}

#[test]
fn leading_zeros() {
    if !have_device() {
        return;
    }
    let a = data(N, 9).iter().map(|x| x >> (x % 32)).collect::<Vec<_>>();
    let got = run_feature("count_zeros", GRID, BLOCK, &a, &a, N);
    for (i, &g) in got.iter().enumerate() {
        let uniform = (N as u32 + i as u32 / BLOCK).leading_zeros();
        assert_eq!(g, a[i].leading_zeros() << 8 | uniform, "element {i}");
    }
}

#[test]
fn block_sum_through_lds() {
    if !have_device() {
        return;
    }
    let a = data(N, 10).iter().map(|x| x % 1000).collect::<Vec<_>>();
    let got = run_feature("block_sum", GRID, BLOCK, &a, &a, GRID as usize);
    for (blk, &g) in got.iter().enumerate() {
        let want: u32 = a.iter().skip(blk * BLOCK as usize).take(BLOCK as usize).sum();
        assert_eq!(g, want, "block {blk}");
    }
}

#[test]
fn lds_atomics() {
    if !have_device() {
        return;
    }
    let a = data(N, 11);
    let got = run_feature("lds_histogram", GRID, BLOCK, &a, &a, GRID as usize * 16);
    for blk in 0..GRID as usize {
        let mut want = [0u32; 16];
        for x in a.iter().skip(blk * BLOCK as usize).take(BLOCK as usize) {
            want[(x % 16) as usize] += 1;
        }
        assert_eq!(&got[blk * 16..blk * 16 + 16], &want, "block {blk}");
    }
}

#[test]
fn welford_moments() {
    if !have_device() {
        return;
    }
    let a = floats(N, 12);
    let got = run_feature("welford", GRID, BLOCK, &a, &a, 3 * GRID as usize);
    for blk in 0..GRID as usize {
        let xs: Vec<f64> =
            a.iter().skip(blk * BLOCK as usize).take(BLOCK as usize).map(|&x| f32::from_bits(x) as f64).collect();
        let mean = xs.iter().sum::<f64>() / xs.len() as f64;
        let m2: f64 = xs.iter().map(|x| (x - mean) * (x - mean)).sum();
        let rstd = 1.0 / (m2 / xs.len() as f64 + 1e-5).sqrt();
        let g = |k: usize| f32::from_bits(got[k]) as f64;
        let close = |x: f64, y: f64| (x - y).abs() <= 1e-3 * y.abs().max(1.0);
        assert!(close(g(2 * blk), mean), "block {blk} mean {} want {mean}", g(2 * blk));
        assert!(close(g(2 * blk + 1), m2), "block {blk} m2 {} want {m2}", g(2 * blk + 1));
        assert!(close(g(2 * GRID as usize + blk), rstd), "block {blk} rstd {} want {rstd}", g(2 * GRID as usize + blk));
    }
}

#[test]
fn packed_swap_and_broadcast() {
    if !have_device() {
        return;
    }
    let (a, b) = (floats(N, 13), floats(N, 14));
    let got = run_feature("packed_swap", GRID, BLOCK, &a, &b, N);
    for i in (0..N).step_by(2) {
        let x = [f32::from_bits(a[i]), f32::from_bits(a[i + 1])];
        let y = [f32::from_bits(b[i]), f32::from_bits(b[i + 1])];
        // The compiler may contract y*y.x + x.yx into an fma.
        for (k, want) in
            [(0, [x[1] + y[0] * y[0], y[0].mul_add(y[0], x[1])]), (1, [x[0] + y[1] * y[0], y[1].mul_add(y[0], x[0])])]
        {
            let g = got[i + k];
            assert!(want.iter().any(|w| w.to_bits() == g), "element {}: {} want {want:?}", i + k, f32::from_bits(g));
        }
    }
}

/// The source lane of DPP control `k` of `dpp_moves` for lane `l` of a wave, if it has one.
fn dpp_source(k: usize, l: usize) -> Option<usize> {
    let (row, r) = (l / 16 * 16, l % 16);
    let quad = |sel: [usize; 4]| Some(l / 4 * 4 + sel[l % 4]);
    match k {
        0..=3 => {
            let n = [1, 2, 4, 8][k];
            (r >= n).then(|| l - n)
        }
        4 => (r + 1 < 16).then(|| l + 1),
        5 => Some(row + (r + 16 - 4) % 16),
        6 => Some(row + (r + 16 - 8) % 16),
        7 => quad([2, 3, 0, 1]),
        8 => quad([1, 0, 3, 2]),
        9 => (row >= 16).then(|| row - 1),
        10 => (row >= 32).then_some(31),
        _ => Some(row + 15 - r),
    }
}

#[test]
fn dpp_lane_moves() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = data(256, 15);
    let got = run_feature("dpp_moves", 1, 256, &a, &a, 256 * 12);
    for i in 0..256 {
        for k in 0..12 {
            let want = dpp_source(k, i % 64).map_or(0xFFFF_FFFF, |s| a[i / 64 * 64 + s]);
            assert_eq!(got[i * 12 + k], want, "lane {i} control {k}");
        }
    }
}

#[test]
fn dpp_wave_scan() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = data(256, 16).iter().map(|x| x % 1000).collect::<Vec<_>>();
    let got = run_feature("dpp_scan", 1, 256, &a, &a, 256);
    for i in 0..256 {
        let want: u32 = a[i / 64 * 64..=i].iter().sum();
        assert_eq!(got[i], want, "lane {i}");
    }
}

#[test]
fn shuffle_writing_its_source() {
    if !have_device() {
        return;
    }
    let a = data(256, 17);
    let got = run_feature("shfl_up_in_place", 1, 256, &a, &a, 256);
    for i in 0..256 {
        let want = if i % lanes() == 0 { a[i] } else { a[i - 1] };
        assert_eq!(got[i], want, "lane {i}");
    }
}

#[test]
fn saturating_integer_arithmetic() {
    if !have_device() {
        return;
    }
    let (a, b) = (data(N, 18), data(N, 19));
    let got = run_feature("saturate", GRID, BLOCK, &a, &b, 4 * N);
    for i in 0..N {
        let (x, y) = (a[i], b[i]);
        let want = [
            x.saturating_add(y),
            x.saturating_sub(y),
            (x as i32).saturating_add(y as i32) as u32,
            (x as i32).saturating_sub(y as i32) as u32,
        ];
        assert_eq!(&got[4 * i..4 * i + 4], &want, "element {i}: {x} {y}");
    }
}

#[test]
fn function_calls() {
    if !have_device() {
        return;
    }
    let mix = |x: u32, y: u32| {
        let t: Vec<u32> = (0..8).map(|k| x.wrapping_mul(k + 1).wrapping_add(y)).collect();
        t[(y & 7) as usize] ^ (x >> 3)
    };
    let (a, b) = (data(N, 20), data(N, 21));
    let got = run_feature("calls", GRID, BLOCK, &a, &b, N);
    for i in 0..N {
        let (x, y) = (a[i], b[i]);
        let mut want = mix(x, y).wrapping_add(mix(y, x));
        if x & 1 == 1 {
            want = want.wrapping_add(mix(want, x));
        }
        assert_eq!(got[i], want, "element {i}: {x} {y}");
    }
}

#[test]
fn indexed_register_writes() {
    if !have_device() || gfx1250() {
        return;
    }
    // n = a.len() picks the register: v[40 + (n & 3)].
    for idx in 0..4 {
        let a = data(64 + idx, 17);
        let got = run_feature("indexed_registers", 1, 64, &a, &a, 64 * 4);
        for l in 0..64 {
            let want: Vec<u32> = (0..4).map(|k| if k == idx { a[l] } else { 0 }).collect();
            assert_eq!(got[4 * l..4 * l + 4], want[..], "index {idx}, lane {l}");
        }
    }
}

#[test]
fn sdwa_subtraction_borrows() {
    if !have_device() || gfx1250() {
        return;
    }
    let (a, b) = (data(256, 18), data(256, 19).iter().map(|x| x % 300).collect::<Vec<_>>());
    let got = run_feature("sdwa_borrow", 1, 256, &a, &b, 512);
    for i in 0..256 {
        let x = a[i] & 0xff;
        assert_eq!((got[2 * i], got[2 * i + 1]), (x.wrapping_sub(b[i]), (b[i] > x) as u32), "lane {i}");
    }
}

#[test]
fn clocks_advance() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = vec![1u32; 100_000];
    let got = run_feature("clocks", 1, 64, &a, &a, 3);
    assert!(got[0] > 0 && got[1] > 0, "shader clocks {} and 100 MHz ticks {}", got[0], got[1]);
    // Shader clocks run faster than 100 MHz.
    assert!(got[0] > got[1], "shader clocks {} and 100 MHz ticks {}", got[0], got[1]);
}

#[test]
fn indexed_register_reads() {
    if !have_device() || gfx1250() {
        return;
    }
    // n = a.len() picks the register: v[40 + (n & 3)] = a[i] + (n & 3).
    for idx in 0..4u32 {
        let a = data(64 + idx as usize, 20);
        let got = run_feature("indexed_register_reads", 1, 64, &a, &a, 64);
        for l in 0..64 {
            assert_eq!(got[l], a[l].wrapping_add(idx), "index {idx}, lane {l}");
        }
    }
}

/// The value of an OCP 8-bit float: E4M3 (`bf8` false; no infinities, 0x7F NaN) or E5M2.
fn from_fp8(b: u32, bf8: bool) -> f32 {
    let (mbits, bias) = if bf8 { (2, 15) } else { (3, 7) };
    let (s, mag) = (b >> 7 & 1, b & 0x7f);
    let (e, m) = (mag >> mbits, mag & ((1 << mbits) - 1));
    let v = if (!bf8 && mag == 0x7f) || (bf8 && mag > 0x7c) {
        f32::NAN
    } else if bf8 && mag == 0x7c {
        f32::INFINITY
    } else if e == 0 {
        m as f32 / (1 << mbits) as f32 * 2f32.powi(1 - bias)
    } else {
        (1.0 + m as f32 / (1 << mbits) as f32) * 2f32.powi(e as i32 - bias)
    };
    if s == 1 { -v } else { v }
}

/// `x` as an OCP 8-bit float, to nearest (ties to the even code), as gfx950 converts (ROCm's amd_hip_ocp_host.hpp):
/// past the largest finite value and infinities give NaN (0x7F) in E4M3 and the largest finite value (0x7B) in
/// E5M2; NaN gives 0x7F in E4M3, 0x7E in E5M2, with the sign.
fn to_fp8(x: f32, bf8: bool) -> u32 {
    let sign = (x.to_bits() >> 24) & 0x80;
    if x.is_nan() {
        return sign | if bf8 { 0x7e } else { 0x7f };
    }
    // The finite codes, and the one past them (the value the next code would have), which means out of range.
    let (last, past, over) = if bf8 { (0x7b, 65536.0, 0x7b) } else { (0x7e, 480.0, 0x7f) };
    let a = x.abs() as f64;
    if a.is_infinite() {
        return sign | over;
    }
    let value = |c: u32| if c > last { past } else { from_fp8(c, bf8) as f64 };
    let mut best = 0;
    for c in 1..=last + 1 {
        let (d, db) = ((value(c) - a).abs(), (value(best) - a).abs());
        if d < db || (d == db && c % 2 == 0) {
            best = c;
        }
    }
    sign | if best > last { over } else { best }
}

/// The value of the f16 `b`.
fn from_f16(b: u32) -> f32 {
    let (s, e, m) = (b >> 15 & 1, b >> 10 & 31, b & 0x3ff);
    let v = match e {
        0 => m as f32 * 2f32.powi(-24),
        31 if m == 0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + m as f32 / 1024.0) * 2f32.powi(e as i32 - 15),
    };
    if s == 1 { -v } else { v }
}

/// An f16 that is exactly the f32 `x` (normal, zero, infinity or NaN).
fn exact_half(x: f32) -> u32 {
    let b = x.to_bits();
    let s = (b >> 16) & 0x8000;
    if x.is_nan() {
        return s | 0x7e00;
    }
    if x == 0.0 {
        return s;
    }
    if x.is_infinite() || x.abs() > 65504.0 {
        return s | 0x7c00;
    }
    s | ((b >> 23 & 0xff) - 112) << 10 | (b >> 13 & 0x3ff)
}

#[test]
fn fp8_conversions() {
    if !have_device() || gfx1250() {
        return;
    }
    // Specials, values at and around rounding ties and range limits, subnormals, and random bits.
    let mut x: Vec<u32> = [
        0.0f32,
        -0.0,
        1.0,
        -1.5,
        448.0,
        464.0,
        465.0,
        500.0,
        57344.0,
        61440.0,
        61441.0,
        1e6,
        2f32.powi(-9),
        2f32.powi(-10),
        3.0 * 2f32.powi(-10),
        2f32.powi(-16),
        2f32.powi(-17),
        1.0625,
        1.1875,
        0.3,
        -7.77,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ]
    .iter()
    .map(|v| v.to_bits())
    .collect();
    x.extend(data(256 - x.len(), 21).iter().map(|r| {
        // Random values over the 8-bit range (sign, exponent -20..20, mantissa).
        let e = (r >> 8) % 41;
        (r & 0x8000_0000) | (107 + e) << 23 | (r & 0x7f_ffff)
    }));
    let y: Vec<u32> = x.iter().rev().copied().collect();
    let got = run_feature("fp8_conversions", 1, 256, &x, &y, 256 * 10);
    let same = |g: u32, w: f32| f32::from_bits(g) == w || (w.is_nan() && f32::from_bits(g).is_nan());
    for i in 0..256 {
        let (fx, fy) = (f32::from_bits(x[i]), f32::from_bits(y[i]));
        let o = &got[10 * i..10 * i + 10];
        let fp8 = (to_fp8(fx, false) | to_fp8(fy, false) << 8) << 16 | 0x5a5a;
        assert_eq!(o[0], fp8, "lane {i}: {fx} {fy} to FP8");
        let bf8 = 0xa5a5_0000 | to_fp8(fx, true) | to_fp8(fy, true) << 8;
        assert_eq!(o[1], bf8, "lane {i}: {fx} {fy} to BF8");
        assert!(same(o[2], from_fp8(x[i] >> 16 & 0xff, false)), "lane {i}: FP8 byte 2 of {:#x}: {:#x}", x[i], o[2]);
        assert!(same(o[3], from_fp8(x[i] >> 24, true)), "lane {i}: BF8 byte 3 of {:#x}: {:#x}", x[i], o[3]);
        assert!(same(o[4], from_fp8(x[i] >> 16 & 0xff, true)), "lane {i}: BF8 word 1 of {:#x}", x[i]);
        assert!(same(o[5], from_fp8(x[i] >> 24, true)), "lane {i}: BF8 word 1 of {:#x}", x[i]);
        let h =
            exact_half(2.0 * from_fp8(x[i] >> 16 & 0xff, false)) | exact_half(2.0 * from_fp8(x[i] >> 24, false)) << 16;
        let nan_ok = (0..2).all(|k| {
            let (g, w) = ((o[6] >> (16 * k)) & 0xffff, (h >> (16 * k)) & 0xffff);
            g == w || (w & 0x7c00 == 0x7c00 && w & 0x3ff != 0 && g & 0x7c00 == 0x7c00 && g & 0x3ff != 0)
        });
        assert!(nan_ok, "lane {i}: FP8 word 1 of {:#x} to f16 x 2: {:#x}, not {h:#x}", x[i], o[6]);
        assert_eq!(o[7], !(x[i] ^ y[i]), "lane {i}: xnor");
        // The f16 / bf16 halves (x's high half, y's high half) divided by 4.
        let halves = [x[i] >> 16, y[i] >> 16];
        let f16 = |b: u32| from_f16(b) / 4.0;
        let bf16 = |b: u32| f32::from_bits(b << 16) / 4.0;
        let want = (to_fp8(f16(halves[0]), false) | to_fp8(f16(halves[1]), false) << 8) << 16 | 0x5a5a;
        assert_eq!(o[8], want, "lane {i}: f16s {halves:x?} / 4 to FP8");
        let want = 0xa5a5_0000 | to_fp8(bf16(halves[0]), true) | to_fp8(bf16(halves[1]), true) << 8;
        assert_eq!(o[9], want, "lane {i}: bf16s {halves:x?} / 4 to BF8");
    }
}

#[test]
fn lds_half_reads() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = data(64, 22);
    let got = run_feature("lds_half_reads", 1, 64, &a, &a, 256);
    let bytes: Vec<u8> = a.iter().flat_map(|w| w.to_le_bytes()).collect();
    let u16_at = |at: usize| bytes.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as u32);
    for l in 0..64 {
        let byte = |at: usize| bytes.get(at).copied().unwrap_or(0);
        assert_eq!(got[4 * l], u16_at(2 * l + 2) << 16 | 0x2222, "lane {l}: u16 to the high half");
        assert_eq!(got[4 * l + 1], 0x3333_0000 | byte(3 * l) as u32, "lane {l}: u8 to the low half");
        let i8hi = (byte(3 * l + 1) as i8 as i16 as u16 as u32) << 16 | 0x6666;
        assert_eq!(got[4 * l + 2], i8hi, "lane {l}: i8 to the high half");
        assert_eq!(got[4 * l + 3], 0x7777_0000 | u16_at(2 * l), "lane {l}: u16 to the low half");
    }
}

#[test]
fn atomic_f64_minmax() {
    if !have_device() || gfx1250() {
        return;
    }
    let values: Vec<f64> = data(64, 23).iter().map(|r| (*r as i32) as f64 / 1000.0).collect();
    let a: Vec<u32> = values.iter().flat_map(|v| [v.to_bits() as u32, (v.to_bits() >> 32) as u32]).collect();
    let got = run_feature("atomic_f64_minmax", 1, 64, &a, &a, 8);
    let f = |k: usize| f64::from_bits(got[k] as u64 | (got[k + 1] as u64) << 32);
    let (max, min) = (values.iter().copied().fold(f64::MIN, f64::max), values.iter().copied().fold(f64::MAX, f64::min));
    assert_eq!((f(0), f(2), f(6)), (max, min, max));
    // Lane 0's returning max saw -inf or one of the values.
    assert!(f(4) == f64::NEG_INFINITY || values.contains(&f(4)), "returned {}", f(4));
}

#[test]
fn hardware_registers() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = vec![0u32; 64];
    let got = run_feature("hardware_registers", 1, 64, &a, &a, 128);
    for l in 0..64 {
        assert_eq!(got[2 * l], 0, "lane {l}: XCC");
        assert!(got[2 * l + 1] < 64, "lane {l}: HW_ID wave and SIMD {}", got[2 * l + 1]);
    }
}

#[test]
fn scalar_store() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = vec![0u32; 41];
    let got = run_feature("scalar_store", 1, 64, &a, &a, 3);
    assert_eq!(got, [41, 42, 0xDEAD]);
}

#[test]
fn scalar_atomics() {
    if !have_device() || gfx1250() {
        return;
    }
    // 8 waves decrement from 3: wrapping at 0 to 5 (dec stores the data when the old value is 0 or above it).
    let a = vec![0u32; 3];
    let got = run_feature("scalar_atomics", 1, 512, &a, &a, 10);
    let mut olds = got[2..10].to_vec();
    olds.sort();
    let (mut v, mut want) = (3u32, Vec::new());
    for _ in 0..8 {
        want.push(v);
        v = if v == 0 || v > 5 { 5 } else { v - 1 };
    }
    assert_eq!(got[0], v, "final count");
    want.sort();
    assert_eq!(olds, want, "old values");
    assert_eq!(got[1], 24, "adds");
}

/// The source lane of GFX12 DPP control `k` of `dpp_gfx12` for lane `l` of a wave, if it has one.
fn dpp12_source(k: usize, l: usize) -> Option<usize> {
    let (row, r) = (l / 16 * 16, l % 16);
    match k {
        0 => Some(row + 3),
        1 => Some(row + (r ^ 5)),
        2 => Some(l / 4 * 4 + 3 - l % 4),
        3 => (r >= 1).then(|| l - 1),
        4 => Some(l),
        _ => Some(l / 8 * 8 + (l + 1) % 8),
    }
}

#[test]
fn dpp_gfx12_lane_moves() {
    if !have_device() || !gfx1250() {
        return;
    }
    let a = data(256, 24);
    let got = run_feature("dpp_gfx12", 1, 256, &a, &a, 256 * 6);
    for i in 0..256 {
        for k in 0..6 {
            let want = dpp12_source(k, i % 32).map_or(0xFFFF_FFFF, |s| a[i / 32 * 32 + s]);
            assert_eq!(got[i * 6 + k], want, "lane {i} control {k}");
        }
    }
}

#[test]
fn wide_math_with_64_bit_literals() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (a, b) = (data(N, 25), data(N, 26));
    let got = run_feature("wide_math", GRID, BLOCK, &a, &b, 6 * N);
    for i in 0..N {
        let x = (a[i] as u64) << 32 | b[i] as u64;
        // The compiler contracts a * 0.37 - b into an fma.
        let d = (a[i] as f64).mul_add(0.37, -(b[i] as f64));
        let u = |k: usize| got[k] as u64 | (got[k + 1] as u64) << 32;
        assert_eq!(u(6 * i), x.wrapping_mul(0x9E3779B97F4A7C15).wrapping_add(0x123456789ABCDEF), "element {i}");
        assert_eq!(f64::from_bits(u(6 * i + 2)), d.mul_add(1.0000001, -3.25e10), "element {i}");
        assert_eq!(got[6 * i + 4], a[i].wrapping_mul(b[i]).wrapping_add(12345), "element {i}");
        assert_eq!(got[6 * i + 5], (x >> 17) as u32, "element {i}");
    }
}

#[test]
fn buffer_resources_check_ranges() {
    if !have_device() || !gfx1250() {
        return;
    }
    let a = data(N, 27);
    let got = run_feature("buffer_copy", GRID, BLOCK, &a, &a, GRID as usize * BLOCK as usize);
    for (i, &g) in got.iter().enumerate() {
        assert_eq!(g, a.get(i).copied().unwrap_or(0).wrapping_add(1), "element {i}");
    }
}

#[test]
fn small_scalar_loads() {
    if !have_device() || !gfx1250() {
        return;
    }
    let mut b = data(N, 28);
    b[N / 4] = 0x8001_00F3;
    let n = N / 4 * 4;
    let a = vec![0u32; n];
    let got = run_feature("scalar_small", 1, 64, &a, &b, 64);
    let bytes: Vec<u8> = b.iter().flat_map(|w| w.to_le_bytes()).collect();
    let want = bytes[n] as i32 + i16::from_le_bytes([bytes[2 * n + 2], bytes[2 * n + 3]]) as i32 * 3;
    assert!(got.iter().all(|&g| g == want as u32), "{:#x} want {want:#x}", got[0]);
}

/// An f16's value.
fn f16_value(h: u16) -> f32 {
    let (s, e, m) = (h >> 15, (h >> 10) & 31, (h & 1023) as f32);
    let v = match e {
        0 => m * 2f32.powi(-24),
        31 => f32::INFINITY,
        _ => (1.0 + m / 1024.0) * 2f32.powi(e as i32 - 15),
    };
    if s == 1 { -v } else { v }
}

/// An OCP E4M3 float's value (no NaNs: the test keeps magnitudes below 0x7F).
fn fp8_value(x: u8) -> f32 {
    let (e, m) = ((x >> 3) & 15, (x & 7) as f32);
    let v = if e == 0 { m / 8.0 * 2f32.powi(-6) } else { (1.0 + m / 8.0) * 2f32.powi(e as i32 - 7) };
    if x >> 7 == 1 { -v } else { v }
}

#[test]
fn wmma_products() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (a, b) = (data(1024, 31), data(1024, 32));
    let got = run_feature("wmma12", 1, 32, &a, &b, 1408);
    let f = |x: &[u32]| x.iter().map(|&w| f32::from_bits(w)).collect::<Vec<_>>();
    for i in 0..16 {
        for j in 0..16 {
            let at = i * 16 + j;
            // f16 inputs: products and sums are exact.
            let ab: f32 = (0..32)
                .map(|k| ((a[i * 32 + k] % 17) as f32 - 8.0) * 0.25 * ((b[k * 16 + j] % 13) as f32 - 6.0) * 0.5)
                .sum();
            assert_eq!(f(&got[..256])[at], ab + i as f32 - j as f32, "f32 = f16 x f16 at {i},{j}");
            let half = (got[256 + at / 2] >> (16 * (at % 2))) as u16;
            assert_eq!(f16_value(half), -ab + (i + j) as f32 * 0.5, "f16 at {i},{j}");
            let iu8: i32 = (0..64).map(|k| a[i * 64 + k] as u8 as i8 as i32 * (b[k * 16 + j] as u8) as i32).sum();
            assert_eq!(got[384 + at] as i32, iu8 + (i * j) as i32, "i32 = i8 x u8 at {i},{j}");
            let s: f32 =
                (0..4).map(|k| ((a[i * 4 + k] % 101) as f32 - 50.0) * ((b[k * 16 + j] % 7) as f32 - 3.0)).sum();
            assert_eq!(f(&got[640..896])[at], s, "f32 x f32 at {i},{j}");
            // fp8 products are exact in f32; their sum rounds by the order it is accumulated in.
            let products: Vec<f64> = (0..64)
                .map(|k| fp8_value(a[i * 64 + k] as u8 & 0xF7) as f64 * fp8_value(b[k * 16 + j] as u8 & 0xF7) as f64)
                .collect();
            let want: f64 = products.iter().sum();
            let bound = products.iter().map(|p| p.abs()).sum::<f64>() * 64.0 * f32::EPSILON as f64;
            let g = f(&got[896..1152])[at] as f64;
            assert!((g - want).abs() <= bound, "fp8 at {i},{j}: {g} want {want}");
            // E2M3 x E2M1: products and sums are exact.
            let fp6 = |x: u32| {
                let (e, m) = ((x >> 3) & 3, (x & 7) as f32);
                let v = if e == 0 { m / 8.0 } else { (1.0 + m / 8.0) * 2f32.powi(e as i32 - 1) };
                if x >> 5 & 1 == 1 { -v } else { v }
            };
            let fp4 = |x: u32| {
                let (e, m) = ((x >> 1) & 3, (x & 1) as f32);
                let v = if e == 0 { m / 2.0 } else { (1.0 + m / 2.0) * 2f32.powi(e as i32 - 1) };
                if x >> 3 & 1 == 1 { -v } else { v }
            };
            let s64: f32 =
                (0..128).map(|k| fp6(a[(i * 128 + k) % 1024] & 0x3F) * fp4(b[(k * 16 + j) % 1024] & 0xF)).sum();
            assert_eq!(f(&got[1152..])[at], s64, "fp6 x fp4 at {i},{j}");
        }
    }
}

#[test]
fn more_than_256_vgprs() {
    if !have_device() || !gfx1250() {
        return;
    }
    const WIDE: usize = 384;
    let a = data(WIDE * 32, 33);
    let got = run_feature("many_vgprs", 1, 32, &a, &[0], 32);
    for (l, &g) in got.iter().enumerate() {
        let v: Vec<u32> = (0..WIDE).map(|k| a[k * 32 + l].wrapping_mul(k as u32 + 1)).collect();
        let want = (0..WIDE).fold(0u32, |acc, k| acc.wrapping_add(v[k] ^ (v[(k * 7 + 3) % WIDE] >> (k % 5))));
        assert_eq!(g, want, "lane {l}");
    }
}

/// An OCP E2M1 float's value.
fn fp4_value(x: u32) -> f64 {
    let (e, m) = ((x >> 1) & 3, (x & 1) as f64);
    let v = if e == 0 { m / 2.0 } else { (1.0 + m / 2.0) * 2f64.powi(e as i32 - 1) };
    if x >> 3 & 1 == 1 { -v } else { v }
}

/// Whether `got` is the sum of `products` up to f32 rounding in any order.
fn sum_close(got: f32, products: &[f64]) -> bool {
    let bound = products.iter().map(|p| p.abs()).sum::<f64>() * products.len() as f64 * f32::EPSILON as f64;
    (got as f64 - products.iter().sum::<f64>()).abs() <= bound
}

#[test]
fn scaled_and_32_row_wmma() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (a, b) = (data(1024, 41), data(1024, 42));
    let got: Vec<f32> = run_feature("wmma12_scaled", 1, 32, &a, &b, 1024).into_iter().map(f32::from_bits).collect();
    let fp4 = |x: u32| fp4_value(x & 0xF);
    for i in 0..16usize {
        for j in 0..16usize {
            let at = i * 16 + j;
            // E8M0 scales: A's as lanes 16-31 hold them, B's as lanes 0-15.
            let p: Vec<f64> = (0..128usize)
                .map(|k| {
                    let q = k / 32;
                    let sa = 2f64.powi(((i + q + 3) % 5) as i32 - 2);
                    let sb = 2f64.powi(((j * 3 + q) % 4) as i32 - 1);
                    fp8_value(a[(i * 128 + k) % 1024] as u8 & 0xF7) as f64 * sa * fp4(b[(k * 16 + j) % 1024]) * sb
                })
                .collect();
            assert!(sum_close(got[at], &p), "scaled fp8 x fp4 at {i},{j}: {}", got[at]);
            let halves = [0.5, 1.0, 2.0];
            let p: Vec<f64> = (0..128usize)
                .map(|k| {
                    let q = k / 16;
                    let sa = halves[(i + q) % 3];
                    let sb = halves[(j + 2 * q + 1) % 3];
                    fp4(a[(i * 128 + k + 7) % 1024]) * sa * fp4(b[(k * 16 + j) % 1024]) * sb
                })
                .collect();
            assert!(sum_close(got[256 + at], &p), "scale16 fp4 x fp4 at {i},{j}: {}", got[256 + at]);
        }
    }
    for i in 0..32usize {
        for j in 0..16usize {
            let p: Vec<f64> =
                (0..128usize).map(|k| fp4(a[(i * 128 + k + 3) % 1024]) * fp4(b[(k * 16 + j) % 1024])).collect();
            assert!(sum_close(got[512 + i * 16 + j], &p), "32 x 16 fp4 at {i},{j}: {}", got[512 + i * 16 + j]);
        }
    }
}

#[test]
fn lane_and_lds_instructions_of_gfx1250() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (a, b) = (data(256, 51), data(256, 52));
    let got = run_feature("lanes_gfx1250", 1, 32, &a, &b, 321);
    let nibble = |w: u32, i: usize| (w >> (4 * (i % 8))) as usize & 15;
    for i in 0..32 {
        // x16 reads the other row of 16; the selector of lane i is nibble i mod 8 of the low or the high word.
        let (lo, hi) = (0x76543210, 0xfedcba98);
        let sel = nibble(if i % 16 < 8 { lo } else { hi }, i);
        assert_eq!(got[i], a[(16 - i / 16 * 16) + sel], "permlanex16 lane {i}");
        let (lo, hi) = (0x01234567, 0x89abcdef);
        let sel = nibble(if i % 16 < 8 { lo } else { hi }, i);
        assert_eq!(got[32 + i], a[i / 16 * 16 + sel], "permlane16 lane {i}");
        assert_eq!(got[64 + i], a[i], "async b32 word {i}");
        assert_eq!(got[96 + i], a[4 + i], "async b128 word {}", 132 + i);
    }
    // Transposed loads as zlocm takes them: lane i's element k is element i mod n of lane 16 (i / 16) + k 16 / n
    // + i mod 16 / n, n elements a lane.
    let half = |w: &[u32], e: usize| (w[e / 2] >> (16 * (e % 2))) & 0xffff;
    let byte = |w: &[u32], e: usize| (w[e / 4] >> (8 * (e % 4))) & 0xff;
    for i in 0..32 {
        for k in 0..8 {
            let src = 16 * (i / 16) + 2 * k + i % 16 / 8;
            assert_eq!(half(&got[128 + 4 * i..], k), half(&b[4 * src..], i % 8), "tr16 lane {i} element {k}");
            assert_eq!(byte(&got[256 + 2 * i..], k), byte(&b[2 * src..], i % 8), "tr8 lane {i} element {k}");
        }
    }
    assert_eq!(got[320], 384, "256 * 1.5 + 0.25, truncated");
}

#[test]
fn scaled_conversions_of_gfx1250() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (a, b) = (data(256, 61), data(256, 62));
    let got = run_feature("scale_cvt_gfx1250", 1, 32, &a, &b, 768);
    // Sign, exponent and mantissa bits: an OCP small float's value (no NaN among the inputs).
    let small = |x: u32, e_bits: u32, m_bits: u32, bias: i32| {
        let (e, m) = ((x >> m_bits) & ((1 << e_bits) - 1), (x & ((1 << m_bits) - 1)) as f64);
        let v = if e == 0 {
            m / (1u32 << m_bits) as f64 * 2f64.powi(1 - bias)
        } else {
            (1.0 + m / (1u32 << m_bits) as f64) * 2f64.powi(e as i32 - bias)
        };
        if x >> (e_bits + m_bits) & 1 == 1 { -v } else { v }
    };
    let scale =
        |lane: usize, byte: usize| 2f64.powi((((b[lane] & 0x0f0f0f0f) + 0x78787878) >> (8 * byte) & 0xff) as i32 - 127);
    let close = |got: f32, want: f64, what: &str| {
        assert!((got as f64 - want).abs() <= want.abs() / 256.0, "{what}: {got} for {want}");
    };
    for l in 0..32 {
        let row = l % 16;
        for k in 0..8 {
            let byte = ((a[2 * l + k / 4] & 0x77777777) >> (8 * (k % 4))) & 0xff;
            let x = small(byte, 4, 3, 7);
            let bf16 = |w: &[u32]| f32::from_bits((w[k / 2] >> (16 * (k % 2)) & 0xffff) << 16);
            // scale_sel 3: lanes 16-31's scales, byte 2 (bits 1-2 = 1); 8: lanes 0-15's, byte 0 or 1 by half.
            close(bf16(&got[4 * l..]), x * scale(16 + row, 2), &format!("fp8 sel 3 lane {l} element {k}"));
            close(bf16(&got[128 + 4 * l..]), x * scale(row, l / 16), &format!("fp8 sel 8 lane {l} element {k}"));
            // scale_sel 5: lanes 16-31's scales, byte 0 + 2 (lane / 16) (bit 2).
            let want = fp4_value(a[l] >> (4 * k) & 15) * scale(16 + row, 2 * (l / 16));
            assert_eq!(f32::from_bits(got[256 + 8 * l + k]) as f64, want, "fp4 lane {l} element {k}");
        }
        let bits = a[3 * l] as u128 | (a[3 * l + 1] as u128) << 32 | (a[3 * l + 2] as u128) << 64;
        for k in 0..16 {
            // scale_sel 1: lanes 16-31's scales, byte lane / 16.
            let want = small((bits >> (6 * k)) as u32 & 63, 2, 3, 1) * scale(16 + row, l / 16);
            let h = got[512 + 8 * l + k / 2] >> (16 * (k % 2)) & 0xffff;
            close(from_f16(h), want, &format!("fp6 lane {l} element {k}"));
        }
    }
}

#[test]
fn sparse_wmma_of_gfx1250() {
    if !have_device() || !gfx1250() {
        return;
    }
    // Halves of multiples of 1/4 from -2 to 2 and FP8 of 0.5 to 1.875 either sign: products and sums exact in f32.
    let h = |x: u32| exact_half((x % 17) as f32 * 0.25 - 2.0);
    let halves = |x: u32| h(x) | h(x >> 8) << 16;
    let fp8 = |x: u32| (0..4).map(|n| (x >> (8 * n) & 0x8f | 0x30) << (8 * n)).sum::<u32>();
    let (ra, rb) = (data(256, 71), data(512, 72));
    // Index words: for each pair, two places out of four, the first lower (valid 2:4 sparsity).
    let fields = |x: u32| {
        (0..8).fold(0u32, |w, q| {
            let lo = (x >> (4 * q) & 3) % 3;
            let hi = lo + 1 + (x >> (4 * q + 2) & 3) % (3 - lo);
            w | (lo | hi << 2) << (4 * q)
        })
    };
    let index: Vec<u32> = data(64, 73).into_iter().map(fields).collect();
    let c: Vec<u32> = (0..256).map(|n| ((n % 19) as f32 / 4.0 - 2.0).to_bits()).collect();
    for (form, bits) in [(0, 16), (1, 8)] {
        let a: Vec<u32> = ra.iter().map(|&x| if bits == 16 { halves(x) } else { fp8(x) }).chain(c.clone()).collect();
        let b: Vec<u32> =
            rb.iter().map(|&x| if bits == 16 { halves(x) } else { fp8(x) }).chain(index.clone()).collect();
        let got = run_feature("swmmac_gfx1250", 1, 32, &a, &b, 512);
        let got = &got[256 * form..];
        // Element k of row (column) r of an operand stored 'per' words a lane from `w`, as the sparse forms lay out.
        let element = |w: &[u32], per: usize, r: usize, k: usize| {
            let lane = r + 16 * (k % 32 / 16);
            let at = if bits == 16 {
                32 * (8 * (k / 32) + k % 16 / 2) + 16 * (k % 2)
            } else {
                32 * (8 * (k / 64) + 4 * (k % 64 / 32) + k % 16 / 4) + 8 * (k % 4)
            };
            let x = w[per * lane + at / 32] >> (at % 32) & if bits == 16 { 0xffff } else { 0xff };
            if bits == 16 { from_f16(x) } else { from_fp8(x, false) }
        };
        let depth = if bits == 16 { 64 } else { 128 };
        for i in 0..16 {
            // Row i of A, expanded: pair j's two values at the places its index field gives.
            let mut row = vec![0.0f32; depth];
            for j in 0..depth / 4 {
                let k0 = 2 * j;
                let word = b[512 + 2 * (i + 16 * (k0 % 32 / 16)) + k0 / 32];
                let (i0, i1) = (word >> (2 * (k0 % 16)) & 3, word >> (2 * (k0 % 16) + 2) & 3);
                row[4 * j + i1 as usize] = element(&a, 8, i, k0 + 1);
                row[4 * j + i0 as usize] = element(&a, 8, i, k0);
            }
            for j in 0..16 {
                let ab: f32 = (0..depth).map(|k| row[k] * element(&b, 16, j, k)).sum();
                // C and D: element i % 8 of lane j + 16 (i / 8).
                let at = 8 * (j + 16 * (i / 8)) + i % 8;
                let want = ab + f32::from_bits(a[256 + at]);
                assert_eq!(f32::from_bits(got[at]), want, "{bits}-bit form: D at {i},{j}");
            }
        }
    }
}

#[test]
fn named_barriers_of_gfx1250() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (a, b) = (data(128, 81), data(128, 82));
    let got = run_feature("named_barrier_gfx1250", 1, 128, &a, &b, 128);
    for t in 0..128 {
        assert_eq!(got[t], a[t ^ 32].wrapping_mul(3).wrapping_add(1), "thread {t}");
    }
}

#[test]
fn bf16_wmma_with_f32_c_of_gfx1250() {
    if !have_device() || !gfx1250() {
        return;
    }
    // bf16 of small multiples of 1/4 and 1/2 (products and sums exact in f32), C multiples of 1/8.
    let bits = |x: f32| x.to_bits() >> 16;
    let (ra, rb) = (data(256, 91), data(256, 92));
    let a: Vec<u32> =
        ra.iter().map(|&x| bits((x % 17) as f32 * 0.25 - 2.0) | bits((x >> 8 & 15) as f32 * 0.5 - 3.0) << 16).collect();
    let mut b: Vec<u32> =
        rb.iter().map(|&x| bits((x % 13) as f32 * 0.5 - 3.0) | bits((x >> 8 & 7) as f32 * 0.25 - 1.0) << 16).collect();
    b.extend((0..256).map(|n| ((n % 23) as f32 / 8.0 - 1.0).to_bits()));
    let got = run_feature("wmma_bf16f32_gfx1250", 1, 32, &a, &b, 128);
    let half = |w: &[u32], e: usize| f32::from_bits((w[e / 2] >> (16 * (e % 2)) & 0xffff) << 16);
    // The nearest bf16 (ties to even) of a finite f32.
    let round = |x: f32| {
        let b = x.to_bits();
        (b + 0x7fff + (b >> 16 & 1)) >> 16
    };
    for i in 0..16 {
        for j in 0..16 {
            // Row i of A and column j of B pair up by lane half and element (k = 16 h + e, as `wmma12`).
            let ab: f32 = (0..32)
                .map(|k| half(&a[8 * (i + 16 * (k / 16))..], k % 16) * half(&b[8 * (j + 16 * (k / 16))..], k % 16))
                .sum();
            // D[i][j] (and C's): element i % 8 of lane j + 16 (i / 8).
            let (lane, e) = (j + 16 * (i / 8), i % 8);
            let want = round(ab + f32::from_bits(b[256 + 8 * lane + e]));
            assert_eq!(got[4 * lane + e / 2] >> (16 * (e % 2)) & 0xffff, want, "D at {i},{j}");
        }
    }
}

#[test]
fn joined_named_barriers_of_gfx1250() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (a, b) = (data(128, 83), data(128, 84));
    let got = run_feature("joined_barrier_gfx1250", 1, 128, &a, &b, 134);
    for t in 0..96 {
        assert_eq!(got[t], a[(t + 32) % 96] + 5, "thread {t}");
    }
    assert!(got[96..128].iter().all(|&x| x == 7));
    assert_eq!(got[128..132].iter().sum::<u32>(), 1, "waves first at the workgroup's barrier: {:?}", &got[128..132]);
    // 16 / 4 named barriers, 0 arrived, 3 and 4 waves expected, valid.
    assert_eq!(got[132..], [0x0400_0031, 0x0400_0041], "barrier states");
}

#[test]
fn named_barrier_16_of_gfx1250() {
    if !have_device() || !gfx1250() {
        return;
    }
    let a = data(128, 85);
    let got = run_feature("barrier16_gfx1250", 1, 128, &a, &a, 128);
    for t in 0..128 {
        assert_eq!(got[t], a[(t + 64) % 128].wrapping_mul(2), "thread {t}");
    }
}

#[test]
fn swizzles() {
    if !have_device() {
        return;
    }
    let a = data(256, 22);
    let got = run_feature("swizzle", 1, 256, &a, &a, 3 * 256);
    for i in 0..256 {
        let group = i & !31;
        let quad = [2, 0, 3, 1][i % 4];
        let want = [a[group + ((i & 31) ^ 5)], a[group + ((i & 0x18) | 3)], a[(i & !3) + quad]];
        assert_eq!(&got[3 * i..3 * i + 3], &want, "lane {i}");
    }
}
