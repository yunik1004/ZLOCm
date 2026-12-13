//! The kernels of tests/data/kernels/scalar.hip, scalar instructions in inline assembly, run through zlocm and
//! checked against the CPU: lane masks and SGPR indexing, MODE's rounding and denormal fields, fork and join,
//! scalar scratch and atomics, GFX12's scalar float and program control.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use common::num::*;
use common::*;

/// tests/data/kernels/scalar.hip, compiled for the architecture the tests run as.
fn scalar() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/scalar.co") } else { include_bytes!("../data/gfx950/scalar.co") }
}

fn wqm(x: u64, bits: u32) -> u64 {
    (0..bits).filter(|i| x >> (i & !3) & 15 != 0).fold(0, |m, i| m | 1 << i)
}

fn quadmask(x: u64, bits: u32) -> u64 {
    (0..bits / 4).filter(|i| x >> (4 * i) & 15 != 0).fold(0, |m, i| m | 1 << i)
}

fn bitreplicate(x: u32) -> u64 {
    (0..32).filter(|i| x >> i & 1 == 1).fold(0, |m, i| m | 3 << (2 * i))
}

#[test]
fn lane_masks_and_sgpr_indexing() {
    if !have_device() {
        return;
    }
    let mut a = xorshift(12, 7);
    let mut b = xorshift(12, 8);
    // Sparse masks too: quads with no bit set.
    a[0] = 0x1000_0201;
    b[0] = 0x8000_0010;
    a[1] = 0;
    b[1] = 0;
    a[2] = 0xF000_000F;
    let got = run_kernel(scalar(), "lane_masks", 1, lanes() as u32, &a, &b, 48 * a.len());
    for (k, (&x, &y)) in a.iter().zip(&b).enumerate() {
        let xy = (y as u64) << 32 | x as u64;
        let mut want = [0u32; 48];
        want[0] = wqm(x as u64, 32) as u32;
        want[1] = (want[0] != 0) as u32;
        let w = wqm(xy, 64);
        (want[2], want[3]) = (w as u32, (w >> 32) as u32);
        want[4] = quadmask(x as u64, 32) as u32;
        let q = quadmask(xy, 64);
        (want[5], want[6]) = (q as u32, (q >> 32) as u32);
        let r = bitreplicate(x);
        (want[7], want[8]) = (r as u32, (r >> 32) as u32);
        let (i4, i2) = ((x & 3) as usize, (x & 1) as usize * 2);
        want[9] = y + i4 as u32;
        (want[10], want[11]) = (y + i2 as u32, y + i2 as u32 + 1);
        want[12 + i4] = y;
        (want[16 + i2], want[17 + i2]) = (x, y);
        want[25 + i4] = 7;
        (want[29 + i2], want[30 + i2]) = (0xFFFF_FFFE, 0xFFFF_FFFF);
        if gfx1250() {
            want[20] = (y & 0xFFFF) << 16 | x >> 16;
            want[21 + (y & 3) as usize] = x + (x & 3);
            want[33 + (y & 3) as usize] = x;
        }
        assert_eq!(got[48 * k..48 * k + 48], want, "case {k}: x {x:#x}, y {y:#x}");
    }
}

/// `v` + `err` (`err` below `v`'s precision) rounded to f32 by AMD rounding mode `mode` (0 nearest even, 1 up, 2
/// down, 3 toward zero).
fn round_f32(v: f64, err: f64, mode: u32) -> f32 {
    let r = v as f32;
    let above = (r as f64 - v) - err;
    if above == 0.0 || mode == 0 {
        return r;
    }
    let (lo, hi) = if above < 0.0 { (r, r.next_up()) } else { (r.next_down(), r) };
    match mode {
        1 => hi,
        2 => lo,
        _ if v > 0.0 => lo,
        _ => hi,
    }
}

/// `x + y` in f64 and its rounding error.
fn two_sum(x: f64, y: f64) -> (f64, f64) {
    let s = x + y;
    let b = s - x;
    (s, (x - (s - b)) + (y - b))
}

/// `v` to f16 by AMD rounding mode `mode` (nearest even or, 3, toward zero), for finite results.
fn round_f16(v: f64, mode: u32) -> u16 {
    if v.is_nan() {
        return 0x7E00;
    }
    let m = v.abs();
    // The largest magnitude at or below m, by its bits (f16 magnitudes grow with them).
    let (mut lo, mut hi) = (0u16, 0x7C00u16);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if from_f16(mid) as f64 <= m { lo = mid } else { hi = mid }
    }
    let (below, above) = (from_f16(lo) as f64, from_f16(lo + 1) as f64);
    let nearer_above = m - below > above - m || (m - below == above - m && lo & 1 == 1);
    let bits = if below != m && mode != 3 && nearer_above { lo + 1 } else { lo };
    bits | if v.is_sign_negative() { 0x8000 } else { 0 }
}

/// `x` with f32 denormals flushed to zero (sign kept).
fn flush(x: f32) -> f32 {
    if x.is_subnormal() { 0.0f32.copysign(x) } else { x }
}

#[test]
fn mode_rounding_and_denormals_apply() {
    if !have_device() {
        return;
    }
    let l = lanes();
    let mut x: Vec<f32> = values_f32(l, 11);
    let mut y: Vec<f32> = values_f32(l, 12);
    // Denormal operands and products.
    x[0] = 1e-39;
    y[0] = 3.0;
    x[1] = 1e-20;
    y[1] = -1e-20;
    x[2] = -2.5e-39;
    y[2] = 0.75;
    let a: Vec<u32> = x.iter().chain(&y).map(|v| v.to_bits()).collect();
    for b in [[2, 0, 0x4C, 3], [1, 3, 0xF3, 4], [3, 1, 0x1E, 0]] {
        let got = run_kernel(scalar(), "modes", 1, l as u32, &a, &b, 19 * l);
        let out = |j: usize, i: usize| got[j * l + i];
        let save = out(17, 0);
        let f32_flush = save >> 4 & 3 == 0;
        let arith = |(v, err): (f64, f64), mode: u32, flushing: bool| {
            // An exact zero sum of opposite numbers is -0 rounding down, +0 otherwise.
            let r = if v == 0.0 && mode == 2 { -0.0 } else { round_f32(v, err, mode) };
            if flushing { flush(r) } else { r }
        };
        for i in 0..l {
            let (p, q) = if f32_flush { (flush(x[i]), flush(y[i])) } else { (x[i], y[i]) };
            let (sum, product) = (two_sum(p as f64, q as f64), (p as f64 * q as f64, 0.0));
            for m in 0..4 {
                assert_eq!(out(m, i), arith(sum, m as u32, f32_flush).to_bits(), "add, mode {m}, lane {i}");
                assert_eq!(out(4 + m, i), arith(product, m as u32, f32_flush).to_bits(), "mul, mode {m}, lane {i}");
            }
            assert_eq!(out(8, i), arith(sum, b[0] & 3, f32_flush).to_bits(), "add, mode from a register, lane {i}");
            let flushed = flush(flush(x[i]) * flush(y[i]));
            assert_eq!(out(9, i), flushed.to_bits(), "mul with denormals flushed, lane {i}");
            // Denormal modes: 0 flushes inputs and outputs, 1 outputs, 2 inputs, 3 neither.
            let dm = b[1] & 3;
            let (fi, fo) = (dm == 0 || dm == 2, dm == 0 || dm == 1);
            let (p, q) = if fi { (flush(x[i]), flush(y[i])) } else { (x[i], y[i]) };
            let d = if fo { flush(p * q) } else { p * q };
            assert_eq!(out(10, i), d.to_bits(), "mul with the denormal mode from a register, lane {i}");
            assert_eq!(out(11, i), b[2] & 0xFF, "MODE read back");
            assert_eq!(out(12, i), round_f16(x[i] as f64, 3) as u32, "f16 conversion toward zero, lane {i}");
            let looped = if b[3] % 2 == 1 { 3 } else { 0 };
            assert_eq!(out(13, i), arith(sum, looped, f32_flush).to_bits(), "add after a loop, lane {i}");
            if !gfx1250() {
                let (dx, dy) = (x[i] as f64, y[i] as f64 * 2f64.powi(-40));
                let (s, err) = two_sum(dx, dy);
                let rz = if err != 0.0 && (err > 0.0) != (s > 0.0) {
                    if s > 0.0 { s.next_down() } else { s.next_up() }
                } else {
                    s
                };
                let r = (out(15, i) as u64) << 32 | out(14, i) as u64;
                assert_eq!(r, rz.to_bits(), "f64 add toward zero, lane {i}");
                assert_eq!(out(16, i), 0x1FF, "TRAPSTS read back");
                assert_eq!(out(18, i), 0, "TRAPSTS after v_clrexcp");
            }
        }
    }
}

#[test]
fn fork_and_join_split_and_rejoin_the_wave() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = xorshift(64, 21).iter().map(|x| x % 100000).collect::<Vec<_>>();
    // Fewer lanes pass (i_fork), more pass (g_fork), all (i_fork), none (g_fork); then the index 2.
    let b = [0x0000_0103, 0x8000_0000, 0xFFFF_7FFF, 0x0FFF_FFFF, !0, !0, 0, 0, 2];
    let got = run_kernel(scalar(), "control_gfx950", 1, 64, &a, &b, 516);
    for k in 0..4 {
        let mask = (b[2 * k + 1] as u64) << 32 | b[2 * k] as u64;
        for l in 0..64 {
            let want = if mask >> l & 1 == 1 { a[l] + 100 } else { a[l] * 3 };
            assert_eq!(got[64 * k + l], want, "fork {k}, lane {l}");
        }
        assert_eq!(got[256 + k], 0, "control stack pointer after fork {k}");
    }
    for l in 0..64 {
        assert_eq!(got[260 + l], a[l] + 2, "s_set_gpr_idx_idx / _mode, lane {l}");
        assert_eq!(got[324 + l], 7, "s_rfe_b64, lane {l}");
        assert_eq!(got[388 + l], 7, "debug branches, lane {l}");
        assert_eq!(got[452 + l], a[l] + 3, "s_set_gpr_idx_on with a constant index, lane {l}");
    }
}

#[test]
fn scalar_scratch_is_the_lanes_private_memory() {
    if !have_device() || gfx1250() {
        return;
    }
    let (j0, j1, f) = (9u32, 33u32, 5u32);
    let b = [11, 22, 33, 44, j0, 55, j1, f];
    let got = run_kernel(scalar(), "scratch_gfx950", 1, 64, &[0; 64], &b, 262);
    for l in 0..64u32 {
        let mut want = [1000 * l, 1000 * l + 1, 1000 * l + 2, 1000 * l + 3];
        if (j0..j0 + 4).contains(&l) {
            want[0] = b[(l - j0) as usize];
        }
        if l == j1 {
            want[1] = 55;
        }
        assert_eq!(got[4 * l as usize..4 * l as usize + 4], want, "lane {l}");
    }
    let x4: Vec<u32> = (0..4).map(|i| 1000 * (f + 16 + i) + 2).collect();
    assert_eq!(got[256..260], x4, "s_scratch_load_dwordx4");
    assert_eq!(got[260..262], [1000 * f + 3, 1000 * (f + 1) + 3], "s_scratch_load_dwordx2");
}

#[test]
fn wrapping_scalar_atomics() {
    if !have_device() || gfx1250() {
        return;
    }
    let mut counters: Vec<u64> = vec![5, 3, 1 << 40, 0];
    let operands: Vec<u64> = vec![5, 10, (1 << 40) + 7, 0, 7, 2, 1 << 41, 0];
    let a: Vec<u32> = counters.iter().flat_map(|&c| [c as u32, (c >> 32) as u32]).collect();
    let b: Vec<u32> = operands.iter().flat_map(|&c| [c as u32, (c >> 32) as u32]).collect();
    let n = a.len();
    let got = run_kernel(scalar(), "atomics_gfx950", 1, 64, &a, &b, 12 + 2 * n);
    let word = |k: usize| (got[k + 1] as u64) << 32 | got[k] as u64;
    let mut apply = |c: usize, s: u64, inc: bool| {
        let old = counters[c];
        counters[c] = match inc {
            true if old >= s => 0,
            true => old + 1,
            false if old == 0 || old > s => s,
            false => old - 1,
        };
        old
    };
    for (k, &s) in operands.iter().enumerate() {
        assert_eq!(word(8 + 2 * k), apply(k % 4, s, k % 8 < 4), "atomic {k}");
    }
    assert_eq!(word(8 + 2 * n), apply(3, 5, true), "s_buffer_atomic_inc_x2");
    assert_eq!(word(10 + 2 * n), apply(3, 5, false), "s_buffer_atomic_dec_x2");
    for (c, &want) in counters.iter().enumerate() {
        assert_eq!(word(2 * c), want, "counter {c}");
    }
}

/// IEEE minNum / maxNum of f16 or f32 bits (`quiet`: the quiet bit), as `s_min_num` has it: a NaN loses, of two
/// the first is quieted; -0 below +0.
fn min_max_num(a: u32, b: u32, value: impl Fn(u32) -> f32, quiet: u32, sign: u32, min: bool) -> u32 {
    let (x, y) = (value(a), value(b));
    match (x.is_nan(), y.is_nan()) {
        (true, true) => a | quiet,
        (true, false) => b,
        (false, true) => a,
        _ => ordered(a, b, x, y, sign, min),
    }
}

/// IEEE minimum / maximum, as `s_minimum` has it: a signaling NaN quieted, then a quiet one, the first before the
/// second; -0 below +0.
fn minimum_maximum(a: u32, b: u32, value: impl Fn(u32) -> f32, quiet: u32, sign: u32, min: bool) -> u32 {
    let (x, y) = (value(a), value(b));
    let signaling = |v: u32, f: f32| f.is_nan() && v & quiet == 0;
    if signaling(a, x) {
        a | quiet
    } else if signaling(b, y) {
        b | quiet
    } else if x.is_nan() {
        a
    } else if y.is_nan() {
        b
    } else {
        ordered(a, b, x, y, sign, min)
    }
}

fn ordered(a: u32, b: u32, x: f32, y: f32, sign: u32, min: bool) -> u32 {
    let a_first = if min { x < y || (a == sign && b == 0) } else { x > y || (a == 0 && b == sign) };
    if a_first { a } else { b }
}

#[test]
fn gfx1250_scalar_float() {
    if !have_device() || !gfx1250() {
        return;
    }
    let h16 = |v: f32| round_f16(v as f64, 0) as u32;
    let f = |v: f32| v.to_bits();
    // Pairs of f16s (low halves the operands) and of f32s, NaNs, zeros and infinities among them.
    let mut h = vec![
        h16(1.5) | h16(-2.25) << 16,
        h16(-0.0),
        0x7C01,
        0x7E00,
        h16(3.75),
        h16(0.0),
        0x7C00,
        h16(-7.5) | h16(1.0) << 16,
    ];
    let mut g = vec![h16(2.0) | h16(0.5) << 16, h16(0.0), h16(1.0), 0x7C02, 0x7E01, h16(-0.0), h16(-1.0), h16(2.5)];
    let mut x = vec![f(1.0e-3), f(-0.0), 0x7F80_0001, f(f32::NAN), f(70000.0), f(0.0), f(-3.3), f(65519.0)];
    let mut y = vec![f(2.5), f(0.0), f(1.0), 0x7F80_0002, 0x7FC0_0001, f(-0.0), f(f32::INFINITY), f(1e-8)];
    for (k, r) in xorshift(16, 31).chunks(2).enumerate() {
        let v = |s: u32| (s % 4000) as f32 / 37.0 - 54.0;
        h.push(h16(v(r[0])) | h16(v(r[1])) << 16);
        g.push(h16(v(r[1] >> 8)) | h16(v(r[0] >> 8)) << 16);
        x.push(f(v(r[0] >> 4) * 1.37));
        y.push(f(v(r[1] >> 4) * if k % 2 == 0 { 1.0 } else { -0.71 }));
    }
    let n = h.len();
    let a: Vec<u32> = h.iter().chain(&x).copied().collect();
    let b: Vec<u32> = g.iter().chain(&y).copied().collect();
    let got = run_kernel(scalar(), "float_gfx1250", 1, 32, &a, &b, 32 * n);
    let half_value = |v: u32| from_f16(v as u16);
    for k in 0..n {
        let r = &got[32 * k..32 * k + 32];
        let (hb, gb) = (h[k] & 0xFFFF, g[k] & 0xFFFF);
        let (p, q) = (half_value(hb) as f64, half_value(gb) as f64);
        let (xf, yf) = (f32::from_bits(x[k]), f32::from_bits(y[k]));
        let case = format!("case {k}: h {:#x}, g {:#x}, x {:#x}, y {:#x}", h[k], g[k], x[k], y[k]);
        let finite = p.is_finite() && q.is_finite();
        if finite {
            let c = half_value(g[k] >> 16) as f64;
            let want = [p + q, p - q, p * q, p * q + c].map(|v| round_f16(v, 0) as u32);
            assert_eq!(r[0..4], want, "f16 arithmetic, {case}");
            let fns: [fn(f32) -> f32; 4] = [f32::ceil, f32::floor, f32::trunc, f32::round_ties_even];
            let want = fns.map(|op| round_f16(op(p as f32) as f64, 0) as u32);
            assert_eq!(r[14..18], want, "f16 rounding, {case}");
        }
        for (j, min) in [(4, true), (5, false)] {
            assert_eq!(r[j], min_max_num(hb, gb, half_value, 0x200, 0x8000, min), "min/max_num f16 {j}, {case}");
        }
        for (j, min) in [(6, true), (7, false)] {
            assert_eq!(r[j], minimum_maximum(hb, gb, half_value, 0x200, 0x8000, min), "minimum f16 {j}, {case}");
        }
        for (j, min) in [(8, true), (9, false)] {
            let want = minimum_maximum(x[k], y[k], f32::from_bits, 0x40_0000, 0x8000_0000, min);
            assert_eq!(r[j], want, "minimum f32 {j}, {case}");
        }
        if xf.is_finite() && xf.abs() < 65504.0 {
            assert_eq!(r[10], round_f16(xf as f64, 0) as u32, "s_cvt_f16_f32, {case}");
        }
        if finite {
            assert_eq!(r[11], f(p as f32), "s_cvt_f32_f16, {case}");
        }
        if half_value(h[k] >> 16).is_finite() {
            assert_eq!(r[12], f(half_value(h[k] >> 16)), "s_cvt_hi_f32_f16, {case}");
        }
        if xf.is_finite() && yf.is_finite() && xf.abs() < 65504.0 && yf.abs() < 65504.0 {
            let want = round_f16(xf as f64, 3) as u32 | (round_f16(yf as f64, 3) as u32) << 16;
            assert_eq!(r[13], want, "s_cvt_pk_rtz_f16_f32, {case}");
        }
        let compares = |a: f32, b: f32| {
            let o = !a.is_nan() && !b.is_nan();
            let lg = o && a != b;
            // The n forms: true unordered.
            let (nge, nlg, ngt, nle, nlt) = (!o || a < b, !o || a == b, !o || a <= b, !o || a > b, !o || a >= b);
            [a < b, a == b, a <= b, a > b, lg, a >= b, o, !o, nge, nlg, ngt, nle, a != b, nlt]
        };
        let bits = |c: &[bool]| c.iter().enumerate().fold(0, |m, (i, &t)| m | (t as u32) << i);
        let c16 = compares(p as f32, q as f32);
        assert_eq!(r[18], bits(&c16), "f16 compares, {case}");
        let c32 = compares(xf, yf);
        assert_eq!(r[19], bits(&[c32[6], c32[7], c32[8], c32[9], c32[10], c32[11], c32[13]]), "f32 compares, {case}");
        assert!(r[20..].iter().all(|&v| v == 0), "{case}");
    }
}

#[test]
fn gfx1250_program_control_and_messages() {
    if !have_device() || !gfx1250() {
        return;
    }
    let got = run_kernel(scalar(), "control_gfx1250", 1, 32, &[0; 50], &[0; 1], 6);
    assert_eq!(got, [7, 7, 1, 1, 1, 1]);
}

#[test]
fn gpr_indexing_switched_from_a_register() {
    if !have_device() || gfx1250() {
        return;
    }
    // (GPR_IDX_EN, M0): source index 2, off, both index 1, destination index 3.
    let b = [1, 0x1002, 0, 0x8003, 1, 0x9001, 1, 0x8003];
    let got = run_kernel(scalar(), "gpr_index_gfx950", 1, 64, &[0; 64], &b, 96 * 64);
    for c in 0..4 {
        let (en, m) = (b[2 * c] & 1 == 1, b[2 * c + 1]);
        let (idx, mode) = ((m & 0xFF) as usize, m >> 12 & 15);
        for (half, on) in [(0, en), (8, true), (16, en && c % 2 == 1)] {
            for l in 0..64u32 {
                let mut r: Vec<u32> = (0..8).map(|k| 100 * l + k).collect();
                let s = if on && mode & 1 != 0 { idx } else { 0 };
                let d = if on && mode & 8 != 0 { idx } else { 0 };
                r[d] = 100 * l + 1 + s as u32;
                for (k, &want) in r.iter().enumerate() {
                    let at = (24 * c + half + k) * 64 + l as usize;
                    let how = ["setreg", "M0 after", "branch"][half / 8];
                    assert_eq!(got[at], want, "case {c}, {how}, v{}, lane {l}", 40 + k);
                }
            }
        }
    }
}

#[test]
fn vgpr_msbs_from_a_register() {
    if !have_device() || !gfx1250() {
        return;
    }
    let b = [1, 3, 0, 2];
    let got = run_kernel(scalar(), "vgpr_msb_gfx1250", 1, 32, &[0; 4], &b, 32 * 32);
    for l in 0..32u32 {
        for (c, &q) in b.iter().enumerate() {
            let at = 32 * l as usize + 8 * c;
            assert_eq!(got[at], [11, 22, 33, 44][q as usize] + 1000 * l, "src0 field {q}, lane {l}");
            let want: Vec<u32> = (0..4).map(|f| if f == q { 55 + 1000 * l } else { 0 }).collect();
            assert_eq!(got[at + 1..at + 5], want, "destination field {q}, lane {l}");
            let q = if c % 2 == 1 { 1 } else { q };
            assert_eq!(got[at + 5], [11, 22, 33, 44][q as usize] + 1000 * l, "case {c} after a branch, lane {l}");
            assert_eq!(got[at + 6], 5, "MODE[19:12] read after s_set_vgpr_msb 0x41");
        }
    }
}

#[test]
fn mode_restored_from_a_register_keeps_matrix_and_fp8_results() {
    if !have_device() || gfx1250() {
        return;
    }
    let small = |n: usize, seed: u32| -> Vec<u32> {
        xorshift(n, seed).iter().map(|x| ((x % 17) as f32 - 8.0).to_bits()).collect()
    };
    let mut a = small(320, 41);
    a.extend(xorshift(64, 42).iter().map(|x| x & 0x7E7E));
    let b = small(64, 43);
    let got = run_kernel(scalar(), "mode_restore_gfx950", 1, 64, &a, &b, 384);
    let f = |v: u32| f32::from_bits(v);
    // 16x16x4: A[i][k] in lane i + 16 k, B[k][j] in lane j + 16 k, D[i][j] in lane j + 16 (i / 4), register i % 4.
    for l in 0..64 {
        for r in 0..4 {
            let (i, j) = (4 * (l / 16) + r, l % 16);
            let sum: f32 = (0..4).map(|k| f(a[i + 16 * k]) * f(b[j + 16 * k])).sum::<f32>() + f(a[64 + 4 * l + r]);
            assert_eq!(f(got[4 * l + r]), sum, "D[{i}][{j}]");
        }
        for byte in 0..2 {
            let want = from_fp8(a[320 + l] >> (8 * byte) & 0xFF, false);
            assert_eq!(got[256 + 2 * l + byte], want.to_bits(), "fp8 byte {byte}, lane {l}");
        }
    }
}
