//! The kernels of tests/data/kernels/memory.hip, run through zlocm and checked against the CPU: LDS
//! read-modify-writes, exchanges and permutes, transposing reads, 64-bit and conditional atomics, typed and swizzled
//! buffers (gfx950), gfx1250's LDS barriers, monitored, cluster, add-tid and block loads. Data is u32; kernels are
//! (out, a, b, n).

mod common;

use common::num::*;
use common::*;

/// tests/data/kernels/memory.hip, compiled for the architecture the tests run as.
fn memory() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/memory.co") } else { include_bytes!("../data/gfx950/memory.co") }
}

fn data(n: usize, seed: u32) -> Vec<u32> {
    xorshift(n, seed.wrapping_mul(2654435761).wrapping_add(1))
}

const F32: [f32; 14] =
    [0.0, -0.0, 1.0, -1.0, 2.5, -3.75, f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 1e-40, -1e-40, 3.4e38, 0.5, 7.0];

/// `x` (finite, infinite or NaN) rounded to nearest even to the IEEE format of `e` exponent and `m` mantissa bits,
/// with its sign; NaN gives the quiet NaN.
fn round_to(x: f64, e: u32, m: u32) -> u32 {
    let sign = (x.is_sign_negative() as u32) << (e + m);
    let inf = ((1 << e) - 1) << m;
    if x.is_nan() {
        return inf | 1 << (m - 1);
    }
    let a = x.abs();
    if a == 0.0 {
        return sign;
    }
    if a.is_infinite() {
        return sign | inf;
    }
    let bias = (1 << (e - 1)) - 1;
    let exp = (((a.to_bits() >> 52) & 0x7FF) as i32 - 1023).max(1 - bias);
    let q = (a / 2f64.powi(exp - m as i32)).round_ties_even() as u64;
    let code = (((exp + bias) as u64) << m) + q - (1 << m);
    sign | code.min(inf as u64) as u32
}

fn half_rne(x: f32) -> u32 {
    round_to(x as f64, 5, 10)
}

/// Whether `got` is `want`, or both are f32 NaNs.
fn same(want: u32, got: u32) -> bool {
    want == got || f32::from_bits(want).is_nan() && f32::from_bits(got).is_nan()
}

fn same64(want: u64, got: u64) -> bool {
    want == got || f64::from_bits(want).is_nan() && f64::from_bits(got).is_nan()
}

/// The float minimum (`max` false) or maximum the LDS and gfx1250 atomics make: the number of a NaN and a number;
/// of equal values, gfx1250's ordering -0 below +0, gfx950's keeping the memory's.
fn fminmax32(t: u32, d: u32, max: bool) -> u32 {
    let (x, y) = (f32::from_bits(t), f32::from_bits(d));
    match (x.is_nan(), y.is_nan()) {
        (true, true) => f32::NAN.to_bits(),
        (true, _) => d,
        (_, true) => t,
        _ if x == y && gfx1250() => {
            if max {
                t & d
            } else {
                t | d
            }
        }
        _ if x == y => t,
        _ if (y < x) != max => d,
        _ => t,
    }
}

fn fminmax64(t: u64, d: u64, max: bool) -> u64 {
    let (x, y) = (f64::from_bits(t), f64::from_bits(d));
    match (x.is_nan(), y.is_nan()) {
        (true, true) => f64::NAN.to_bits(),
        (true, _) => d,
        (_, true) => t,
        _ if x == y && gfx1250() => {
            if max {
                t & d
            } else {
                t | d
            }
        }
        _ if x == y => t,
        _ if (y < x) != max => d,
        _ => t,
    }
}

/// Random finite f16 (or, with `bf16`, bf16) halves of moderate size, some subnormal.
fn halves(n: usize, seed: u32, bf16: bool) -> Vec<u32> {
    data(n, seed)
        .iter()
        .map(|&x| {
            let half = |h: u32| {
                if bf16 {
                    (h & 0x807F) | (110 + h % 30) << 7
                } else if h.is_multiple_of(7) {
                    h & 0x83FF
                } else {
                    (h & 0x83FF) | (1 + h % 29) << 10
                }
            };
            half(x & 0xFFFF) | half(x >> 16) << 16
        })
        .collect()
}

fn pk_add(t: u32, d: u32, bf16: bool) -> u32 {
    let lane = |s: u32| {
        let (x, y) = ((t >> s) & 0xFFFF, (d >> s) & 0xFFFF);
        if bf16 {
            round_to(from_bf16(x as u16) as f64 + from_bf16(y as u16) as f64, 8, 7)
        } else {
            round_to(from_f16(x as u16) as f64 + from_f16(y as u16) as f64, 5, 10)
        }
    };
    lane(0) | lane(16) << 16
}

type Op32 = fn(u32, u32, u32) -> u32;

/// Memory and data words of a kernel of (out, a, b, n).
type Inputs = (Vec<u32>, Vec<u32>);

#[test]
fn lds_read_modify_writes_32() {
    if !have_device() {
        return;
    }
    let ints = (data(512, 1), data(1024, 2));
    let small = (ints.0.iter().map(|x| x % 64).collect::<Vec<_>>(), ints.1.iter().map(|x| x % 64).collect::<Vec<_>>());
    let p = F32.len();
    let floats: (Vec<u32>, Vec<u32>) = (
        (0..512).map(|i| F32[i % p].to_bits()).collect(),
        (0..1024).map(|i| if i % 5 == 4 { F32[i % p] } else { F32[i / p % p] }.to_bits()).collect(),
    );
    let f16 = (halves(512, 3, false), halves(1024, 4, false));
    let bf16 = (halves(512, 5, true), halves(1024, 6, true));
    let mut cases: Vec<(&str, bool, Op32, &Inputs)> = vec![
        ("ds_rsub_rtn_u32", true, |t, d, _| d.wrapping_sub(t), &ints),
        ("ds_rsub_u32", false, |t, d, _| d.wrapping_sub(t), &ints),
        ("ds_mskor_rtn_b32", true, |t, d, e| (t & !d) | e, &ints),
        ("ds_mskor_b32", false, |t, d, e| (t & !d) | e, &ints),
        ("ds_min_rtn_f32", true, |t, d, _| fminmax32(t, d, false), &floats),
        ("ds_max_rtn_f32", true, |t, d, _| fminmax32(t, d, true), &floats),
        ("ds_max_f32", false, |t, d, _| fminmax32(t, d, true), &floats),
        ("ds_pk_add_rtn_f16", true, |t, d, _| pk_add(t, d, false), &f16),
        ("ds_pk_add_bf16", false, |t, d, _| pk_add(t, d, true), &bf16),
        ("ds_pk_add_rtn_bf16", true, |t, d, _| pk_add(t, d, true), &bf16),
    ];
    if gfx1250() {
        cases.extend([
            ("ds_cond_sub_rtn_u32", true, (|t, d, _| if t >= d { t - d } else { t }) as Op32, &small),
            ("ds_cond_sub_u32", false, |t, d, _| if t >= d { t - d } else { t }, &small),
            ("ds_sub_clamp_rtn_u32", true, |t, d, _| t.saturating_sub(d), &small),
        ]);
    } else {
        cases.extend([
            (
                "ds_cmpst_rtn_f32",
                true,
                (|t, d, e| if f32::from_bits(t) == f32::from_bits(d) { e } else { t }) as Op32,
                &floats,
            ),
            ("ds_wrap_rtn_b32", true, |t, d, e| if t >= d { t - d } else { t.wrapping_add(e) }, &small),
        ]);
    }
    for (name, rtn, op, (a, b)) in cases {
        let got = run_kernel(memory(), name, 1, 256, a, b, 512);
        for i in 0..256 {
            let (t, d, e) = (a[i], b[i], b[256 + i]);
            let ret = if rtn { t } else { 0xDEADBEEF };
            let want = op(t, d, e);
            assert!(
                same(ret, got[2 * i]) && same(want, got[2 * i + 1]),
                "{name} lane {i}: {t:#x} {d:#x} {e:#x}: want {ret:#x} {want:#x}, got {:#x} {:#x}",
                got[2 * i],
                got[2 * i + 1]
            );
        }
    }
}

type Op64 = fn(u64, u64, u64) -> u64;

#[test]
fn lds_read_modify_writes_64() {
    if !have_device() {
        return;
    }
    let ints = (data(512, 7), data(2048, 8));
    let pair = |v: &[u32], i: usize| v[2 * i] as u64 | (v[2 * i + 1] as u64) << 32;
    let split = |v: Vec<u64>| v.iter().flat_map(|&x| [x as u32, (x >> 32) as u32]).collect::<Vec<_>>();
    let counters = (
        split(
            data(256, 9)
                .iter()
                .enumerate()
                .map(|(i, x)| if i % 9 == 0 { u64::MAX - 1 } else { (x % 8) as u64 })
                .collect(),
        ),
        split(data(512, 10).iter().map(|x| (x % 8) as u64).collect()),
    );
    let fl = [0.0, -0.0, 1.0, -1.5, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 5e-324, 1e300, 0.25, 3.0];
    let p = fl.len();
    let floats = (
        split((0..256).map(|i| fl[i % p].to_bits()).collect()),
        split((0..512).map(|i| if i % 5 == 4 { fl[i % p] } else { fl[i / p % p] }.to_bits()).collect()),
    );
    let mut cases: Vec<(&str, bool, Op64, &Inputs)> = vec![
        ("ds_rsub_rtn_u64", true, |t, d, _| d.wrapping_sub(t), &ints),
        ("ds_inc_rtn_u64", true, |t, d, _| if t >= d { 0 } else { t + 1 }, &counters),
        ("ds_dec_rtn_u64", true, |t, d, _| if t == 0 || t > d { d } else { t - 1 }, &counters),
        ("ds_dec_u64", false, |t, d, _| if t == 0 || t > d { d } else { t - 1 }, &counters),
        ("ds_mskor_rtn_b64", true, |t, d, e| (t & !d) | e, &ints),
        ("ds_min_rtn_f64", true, |t, d, _| fminmax64(t, d, false), &floats),
        ("ds_max_f64", false, |t, d, _| fminmax64(t, d, true), &floats),
        (
            "ds_condxchg32_rtn_b64",
            true,
            |t, d, _| {
                let lo = if d & 1 << 31 != 0 { d & 0x7FFF_FFFF } else { t & 0xFFFF_FFFF };
                let hi = if d & 1 << 63 != 0 { d >> 32 & 0x7FFF_FFFF } else { t >> 32 };
                lo | hi << 32
            },
            &ints,
        ),
    ];
    if !gfx1250() {
        let cmpst: Op64 = |t, d, e| if f64::from_bits(t) == f64::from_bits(d) { e } else { t };
        cases.extend([("ds_cmpst_rtn_f64", true, cmpst, &floats), ("ds_cmpst_f64", false, cmpst, &floats)]);
    }
    for (name, rtn, op, (a, b)) in cases {
        let got = run_kernel(memory(), name, 1, 256, a, b, 1024);
        for i in 0..256 {
            let (t, d, e) = (pair(a, i), pair(b, i), pair(b, 256 + i));
            let ret = if rtn { t } else { 0xDEADBEEFDEADBEEF };
            let want = op(t, d, e);
            let (r, w) = (pair(&got, 2 * i), pair(&got, 2 * i + 1));
            assert!(
                same64(ret, r) && same64(want, w),
                "{name} lane {i}: {t:#x} {d:#x} {e:#x}: want {ret:#x} {want:#x}, got {r:#x} {w:#x}"
            );
        }
    }
}

#[test]
fn lds_exchanges_of_two() {
    if !have_device() {
        return;
    }
    let (a, b) = (data(512, 11), data(1024, 12));
    let got = run_kernel(memory(), "ds_exchange2", 1, 256, &a, &b, 256);
    for i in 0..64 {
        assert_eq!(got[4 * i..4 * i + 4], [a[2 * i], a[2 * i + 1], b[i], b[256 + i]], "lane {i}");
    }
    let got = run_kernel(memory(), "ds_exchange2_st64", 1, 256, &a, &b, 512);
    for i in 0..64 {
        let (p, q) = (2 * i, 2 * (i + 64));
        let want = [a[p], a[p + 1], a[q], a[q + 1], b[2 * i], b[2 * i + 1], b[512 + 2 * i], b[513 + 2 * i]];
        assert_eq!(got[8 * i..8 * i + 8], want, "lane {i}");
    }
}

#[test]
fn lds_atomics_under_contention() {
    if !have_device() {
        return;
    }
    let a: Vec<u32> = data(256, 13).iter().map(|&x| ((x % 100000) as f32 - 50000.0).to_bits()).collect();
    let got = run_kernel(memory(), "ds_contention", 1, 256, &a, &[1000], 515);
    let mut counts = got[..256].to_vec();
    counts.sort();
    assert_eq!(counts, (0..256).collect::<Vec<u32>>());
    let max = a.iter().map(|&x| f32::from_bits(x)).fold(f32::NEG_INFINITY, f32::max);
    assert_eq!(got[512..515], [256, 0, max.to_bits()]);
    for &m in &got[256..512] {
        assert!(m == f32::NEG_INFINITY.to_bits() || a.contains(&m), "{m:#x}");
    }
}

#[test]
fn forward_and_backward_permutes() {
    if !have_device() {
        return;
    }
    let n = 512;
    let (a, b) = (data(n, 14), data(n, 15));
    let got = run_kernel(memory(), "permutes", 2, 256, &a, &b, 3 * n);
    let l = lanes();
    for w in 0..n / l {
        let active = |j: usize| a[w * l + j] & 1 == 1;
        let mut sent = vec![0; l];
        for j in (0..l).filter(|&j| active(j)) {
            sent[(5 * j + 3) % l] = b[w * l + j];
        }
        for (j, &sent) in sent.iter().enumerate() {
            let i = w * l + j;
            let src = (7 * j + 1) % l;
            let (r, q, f) = if active(j) {
                let fi = if gfx1250() { b[w * l + src] } else { 0x5555 };
                (sent, if active(src) { b[w * l + src] } else { 0 }, fi)
            } else {
                (0x5555, 0x5555, 0x5555)
            };
            assert_eq!([got[i], got[n + i], got[2 * n + i]], [r, q, f], "lane {i}");
        }
    }
}

/// The words lane `i` of a transposing read of `w`-bit elements, `bits` a lane, gets, lane `j` reading at byte
/// `at(j)` of `mem`.
fn transposed(mem: &[u8], at: impl Fn(usize) -> usize, w: usize, bits: usize, i: usize) -> Vec<u32> {
    let n = bits / w;
    let mut out = vec![0u32; bits / 32];
    for k in 0..n {
        let src = 16 * (i / 16) + k * 16 / n + i % 16 / n;
        let bit = w * (i % n);
        let mut v = 0u64;
        for b in 0..3 {
            v |= (*mem.get(at(src) + bit / 8 + b).unwrap_or(&0) as u64) << (8 * b);
        }
        let e = (v >> (bit % 8)) & ((1 << w) - 1);
        let at = k * w;
        out[at / 32] |= (e << (at % 32)) as u32;
        if at % 32 + w > 32 {
            out[at / 32 + 1] |= (e >> (32 - at % 32)) as u32;
        }
    }
    out
}

fn bytes(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

#[test]
fn lds_transposing_read_of_6_bits() {
    if !have_device() {
        return;
    }
    let l = lanes();
    let a = data(768, 16);
    let got = run_kernel(memory(), "ds_tr6", 1, l as u32, &a, &a, 3 * l);
    let mem = bytes(&a);
    for i in 0..l {
        assert_eq!(got[3 * i..3 * i + 3], transposed(&mem, |j| 12 * (5 * j % l), 6, 96, i), "lane {i}");
    }
}

#[test]
fn gfx1250_transposing_lds_formats() {
    if !have_device() || !gfx1250() {
        return;
    }
    let a = data(768, 43);
    let got = run_kernel(memory(), "ds_tr_formats", 1, 32, &a, &a, 256);
    let mem = bytes(&a);
    for i in 0..32 {
        for (base, stride, permutation, width, bits) in [(0, 2, 5, 4, 64), (64, 2, 7, 8, 64), (128, 4, 11, 16, 128)] {
            let at = |lane: usize| 4 * (base + stride * ((permutation * lane) % 32));
            let words = bits / 32;
            let first = base + words * i;
            assert_eq!(got[first..first + words], transposed(&mem, at, width, bits, i), "tr{width}_b{bits} lane {i}");
        }
    }
}

#[test]
fn increments_and_decrements_of_64_bits() {
    if !have_device() {
        return;
    }
    let mut a = data(512, 17);
    let b: Vec<u32> = data(512, 18).iter().map(|x| x % 6).collect();
    for i in 0..256 {
        // Small counters, some at their limit or past it.
        a[2 * i] %= 7;
        a[2 * i + 1] = if i % 11 == 0 { 1 } else { 0 };
    }
    let got = run_kernel(memory(), "atomic_inc_dec_x2", 1, 256, &a, &b, 1024);
    let pair = |v: &[u32], i: usize| v[2 * i] as u64 | (v[2 * i + 1] as u64) << 32;
    for i in 0..256 {
        let (t, d) = (pair(&a, i), pair(&b, i));
        let want = if (64..128).contains(&i) {
            if t == 0 || t > d { d } else { t - 1 }
        } else if t >= d {
            0
        } else {
            t + 1
        };
        assert_eq!((pair(&got, i), pair(&got, 256 + i)), (want, t), "lane {i}: {t} {d}");
    }
    let got = run_kernel(memory(), "atomic_inc_x2_contention", 4, 256, &[0; 1024], &[u32::MAX, u32::MAX], 1026);
    let mut seen = got[2..].to_vec();
    seen.sort();
    assert_eq!(seen, (0xDEAD..0xDEAD + 1024).collect::<Vec<u32>>());
    assert_eq!(got[..2], [0xDEAD + 1024, 0xDEAD]);
}

/// Component widths (LSB first) of each buffer data format.
const WIDTHS: [[u32; 4]; 16] = [
    [0; 4],
    [8, 0, 0, 0],
    [16, 0, 0, 0],
    [8, 8, 0, 0],
    [32, 0, 0, 0],
    [16, 16, 0, 0],
    [11, 11, 10, 0],
    [10, 11, 11, 0],
    [2, 10, 10, 10],
    [10, 10, 10, 2],
    [8, 8, 8, 8],
    [32, 32, 0, 0],
    [16, 16, 16, 16],
    [32, 32, 32, 0],
    [32, 32, 32, 32],
    [0; 4],
];

fn small_float(raw: u32, m: u32) -> f32 {
    let (e, man) = (raw >> m & 31, raw & ((1 << m) - 1));
    match e {
        31 if man == 0 => f32::INFINITY,
        31 => f32::NAN,
        0 => man as f32 * 2f32.powi(-14 - m as i32),
        _ => (1.0 + man as f32 / (1 << m) as f32) * 2f32.powi(e as i32 - 15),
    }
}

fn is_float_format(nfmt: u32) -> bool {
    nfmt < 4 || nfmt == 7
}

/// The components of the element at `mem` in format (dfmt, nfmt), converted as the ISA says (absent ones 0).
fn unpack(mem: &[u8], dfmt: u32, nfmt: u32) -> [u32; 4] {
    let bits = mem.iter().take(16).enumerate().fold(0u128, |v, (k, &b)| v | (b as u128) << (8 * k));
    let mut off = 0;
    let mut out = [0; 4];
    for c in 0..4 {
        let w = WIDTHS[dfmt as usize][c];
        if w == 0 {
            continue;
        }
        let raw = (bits >> off) as u32 & (((1u64 << w) - 1) as u32);
        off += w;
        let s = ((raw << (32 - w)) as i32) >> (32 - w);
        out[c] = if w == 32 {
            raw
        } else {
            match nfmt {
                0 => (raw as f32 / ((1u32 << w) - 1) as f32).to_bits(),
                1 => (s as f32 / ((1u32 << (w - 1)) - 1) as f32).max(-1.0).to_bits(),
                2 => (raw as f32).to_bits(),
                3 => (s as f32).to_bits(),
                5 => s as u32,
                7 if w == 16 => from_f16(raw as u16).to_bits(),
                7 if w == 11 => small_float(raw, 6).to_bits(),
                7 if w == 10 => small_float(raw, 5).to_bits(),
                _ => raw,
            }
        };
    }
    out
}

/// What a format load with word 3 `word3` returns of `mem` (None: out of range).
fn format_load(mem: Option<&[u8]>, word3: u32) -> [u32; 4] {
    let (dfmt, nfmt) = (word3 >> 15 & 15, word3 >> 12 & 7);
    let comps = match mem {
        Some(m) if WIDTHS[dfmt as usize][0] != 0 => unpack(m, dfmt, nfmt),
        _ => [0; 4],
    };
    let one = if is_float_format(nfmt) { 1f32.to_bits() } else { 1 };
    std::array::from_fn(|j| match word3 >> (3 * j) & 7 {
        1 => one,
        s @ 4..=7 => comps[s as usize - 4],
        _ => 0,
    })
}

const IDENTITY: u32 = 4 | 5 << 3 | 6 << 6 | 7 << 9;

fn d16(v: u32, nfmt: u32) -> u32 {
    if is_float_format(nfmt) { half_rne(f32::from_bits(v)) } else { v & 0xFFFF }
}

fn same16(want: u32, got: u32) -> bool {
    let nan = |h: u32| h & 0x7C00 == 0x7C00 && h & 0x3FF != 0;
    want == got || nan(want) && nan(got)
}

#[test]
fn typed_buffer_loads() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = data(256, 19);
    let mem = bytes(&a);
    let sel = |x: u32, y: u32, z: u32, w: u32| x | y << 3 | z << 6 | w << 9;
    let formats = [
        (10, 0, IDENTITY),
        (10, 1, IDENTITY),
        (10, 2, IDENTITY),
        (10, 3, IDENTITY),
        (10, 4, IDENTITY),
        (10, 5, IDENTITY),
        (12, 7, IDENTITY),
        (5, 1, sel(5, 4, 1, 0)),
        (6, 7, IDENTITY),
        (7, 7, IDENTITY),
        (9, 0, IDENTITY),
        (8, 5, IDENTITY),
        (13, 7, IDENTITY),
        (2, 0, sel(4, 1, 0, 4)),
        (14, 4, IDENTITY),
        (4, 0, IDENTITY),
        (11, 4, IDENTITY),
        (3, 3, sel(5, 5, 4, 1)),
        (1, 1, IDENTITY),
    ];
    for (dfmt, nfmt, s) in formats {
        let word3 = dfmt << 15 | nfmt << 12 | s;
        let got = run_kernel(memory(), "format_load", 1, 64, &a, &[word3, 16, 50], 256);
        for i in 0..64 {
            let want = format_load((i < 50).then(|| &mem[16 * i..]), word3);
            let ok = (0..4).all(|j| same(want[j], got[4 * i + j]));
            assert!(ok, "format {dfmt} {nfmt} lane {i}: want {want:x?}, got {:x?}", &got[4 * i..4 * i + 4]);
        }
        if ![(10, 0), (12, 7), (10, 4), (6, 7), (5, 1)].contains(&(dfmt, nfmt)) {
            continue;
        }
        let got = run_kernel(memory(), "format_load_d16", 1, 64, &a, &[word3, 16, 50], 512);
        for i in 0..64 {
            let v = format_load((i < 50).then(|| &mem[16 * i..]), word3).map(|v| d16(v, nfmt));
            let want = [
                (v[0], got[8 * i] & 0xFFFF),
                (v[1], got[8 * i] >> 16),
                (v[2], got[8 * i + 1] & 0xFFFF),
                (v[3], got[8 * i + 1] >> 16),
                (v[0], got[8 * i + 2] & 0xFFFF),
                (v[1], got[8 * i + 2] >> 16),
                (v[2], got[8 * i + 3] & 0xFFFF),
                (0xAAAA, got[8 * i + 3] >> 16),
                (0x5555, got[8 * i + 4] & 0xFFFF),
                (v[0], got[8 * i + 4] >> 16),
                (v[0], got[8 * i + 5] & 0xFFFF),
                (0x7777, got[8 * i + 5] >> 16),
            ];
            assert!(want.iter().all(|&(w, g)| same16(w, g)), "d16 format {dfmt} {nfmt} lane {i}: {want:x?}");
        }
    }
}

/// An unsigned float of 5 exponent and `m` mantissa bits from `x`: negatives 0, NaN all ones.
fn to_small(x: f32, m: u32) -> u32 {
    if x.is_nan() {
        (32 << m) - 1
    } else if x.is_sign_negative() {
        0
    } else {
        round_to(x as f64, 5, m)
    }
}

/// `x` (f32 bits or an integer) in an `w`-bit component of NFMT `nfmt`, as `memory::format_store` converts it.
fn pack(x: u32, w: u32, nfmt: u32) -> u32 {
    if w == 32 {
        return x;
    }
    let f = f32::from_bits(x);
    let f = if f.is_nan() { 0.0 } else { f };
    let mask = ((1u64 << w) - 1) as u32;
    let (lo, hi) = (-(1i64 << (w - 1)), (1i64 << (w - 1)) - 1);
    match nfmt {
        0 => (f.clamp(0.0, 1.0) * mask as f32).round_ties_even() as u32,
        1 => ((f.clamp(-1.0, 1.0) * hi as f32).round_ties_even() as i32 as u32) & mask,
        2 => (f.round_ties_even() as u32).min(mask),
        3 => ((f.round_ties_even() as i32 as i64).clamp(lo, hi) as u32) & mask,
        7 if w == 16 => half_rne(f32::from_bits(x)),
        7 if w == 11 => to_small(f32::from_bits(x), 6),
        7 if w == 10 => to_small(f32::from_bits(x), 5),
        _ => x & mask,
    }
}

/// Memory `mem` after a format store of `vals` (the first `n`) at byte `at`: the bytes of the components stored.
fn format_store(mem: &mut [u8], at: usize, vals: [u32; 4], n: usize, dfmt: u32, nfmt: u32) {
    let (mut off, mut bits, mut mask) = (0, 0u128, 0u32);
    for (c, &v) in vals.iter().enumerate().take(n) {
        let w = WIDTHS[dfmt as usize][c];
        if w == 0 {
            break;
        }
        bits |= (pack(v, w, nfmt) as u128) << off;
        mask |= ((1u32 << (off + w).div_ceil(8)) - 1) & !((1u32 << (off / 8)) - 1);
        off += w;
    }
    for byte in (0..16).filter(|b| mask >> b & 1 == 1) {
        mem[at + byte] = (bits >> (8 * byte)) as u8;
    }
}

#[test]
fn typed_buffer_stores() {
    if !have_device() || gfx1250() {
        return;
    }
    let formats =
        [(10, 0), (10, 1), (5, 1), (12, 7), (6, 7), (7, 7), (9, 4), (8, 3), (11, 7), (1, 2), (3, 5), (13, 4), (2, 0)];
    let pool = [0.0f32, -0.0, 0.25, -0.6, 1.0, -1.0, 1.7, 300.5, -7.5, 65519.0, 1e-6, 2.5, f32::INFINITY, f32::NAN];
    let ints = data(256, 20);
    for (dfmt, nfmt) in formats {
        // f16 NaNs have no one encoding: none for f16 formats.
        let f16_format = nfmt == 7 && WIDTHS[dfmt as usize][0] == 16;
        let mut a: Vec<u32> = (0..256)
            .map(|k| match (nfmt, pool[(k * 5 + k / 14) % pool.len()]) {
                (4 | 5, _) => ints[k],
                (_, x) if f16_format && x.is_nan() => 1.5f32.to_bits(),
                (_, x) => x.to_bits(),
            })
            .collect();
        for i in 32..64 {
            // d16 data: two f16 halves (finite), or two 16-bit integers.
            a[4 * i] = if is_float_format(nfmt) { halves(1, i as u32, false)[0] } else { ints[i] };
        }
        let word3 = dfmt << 15 | nfmt << 12 | IDENTITY;
        let got = run_kernel(memory(), "format_store", 1, 64, &a, &[word3, 16, 60], 256);
        let mut want = bytes(&[0xDEAD; 256]);
        for i in 0..60 {
            if i < 32 {
                format_store(&mut want, 16 * i, [a[4 * i], a[4 * i + 1], a[4 * i + 2], a[4 * i + 3]], 4, dfmt, nfmt);
            } else {
                let h = |x: u32| if is_float_format(nfmt) { from_f16(x as u16).to_bits() } else { x & 0xFFFF };
                format_store(&mut want, 16 * i, [h(a[4 * i]), h(a[4 * i] >> 16), 0, 0], 2, dfmt, nfmt);
            }
        }
        let got = bytes(&got);
        for i in 0..64 {
            assert_eq!(
                got[16 * i..16 * i + 16],
                want[16 * i..16 * i + 16],
                "format {dfmt} {nfmt} lane {i}: {:x?}",
                &a[4 * i..4 * i + 4]
            );
        }
    }
}

#[test]
fn typed_buffers_with_the_format_in_the_instruction() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = data(576, 21);
    let mut b = vec![0, 0, 60, 0];
    b.extend(data(256, 22).iter().map(|&x| ((x % 3000) as f32 / 1000.0 - 1.0).to_bits()));
    let got = run_kernel(memory(), "tbuffer", 1, 64, &a, &b, 1088);
    let mem = bytes(&a);
    for i in 0..64 {
        let want = if i < 60 { unpack(&mem[8 * i..], 12, 1) } else { [0; 4] };
        assert!((0..4).all(|j| same(want[j], got[4 * i + j])), "lane {i}: {want:x?} {:x?}", &got[4 * i..4 * i + 4]);
        let xy = unpack(&mem[2048 + 4 * i..], 6, 7);
        let h = got[256 + i];
        assert!(
            same16(half_rne(f32::from_bits(xy[0])), h & 0xFFFF) && same16(half_rne(f32::from_bits(xy[1])), h >> 16),
            "lane {i}: {h:#x}"
        );
        let mut want = bytes(&[0xDEAD]);
        format_store(&mut want, 0, [b[4 + 4 * i], b[5 + 4 * i], b[6 + 4 * i], 0], 3, 10, 0);
        assert_eq!(got[1024 + i].to_le_bytes()[..], want[..], "lane {i}");
    }
}

#[test]
fn swizzled_buffer_loads() {
    if !have_device() || gfx1250() {
        return;
    }
    let a: Vec<u32> = (0..4096).map(|k| 7 * k + 1).collect();
    for k in 0..4 {
        let got = run_kernel(memory(), "swizzled_load", 1, 64, &a, &[k, 16, 50], 64);
        let stride = 8 << k;
        for (i, &g) in got.iter().enumerate() {
            let off = 4 * (i % 3);
            let at = ((i / stride) * 16 + off / 4 * 4) * stride + i % stride * 4 + off % 4;
            assert_eq!(g, if i < 50 { a[at / 4] } else { 0 }, "index stride {stride} lane {i}");
        }
    }
}

#[test]
fn buffer_loads_to_lds() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = data(1024, 23);
    let mem = bytes(&a);
    let got = run_kernel(memory(), "buffer_load_lds", 1, 64, &a, &a, 384);
    for l in 0..64 {
        assert_eq!(got[l], mem[3 * l] as u32, "ubyte {l}");
        assert_eq!(got[64 + l], i16::from_le_bytes([mem[2 * l + 1], mem[2 * l + 2]]) as i32 as u32, "sshort {l}");
        assert_eq!(got[128 + 4 * l..132 + 4 * l], [a[3 * l], a[3 * l + 1], a[3 * l + 2], 0x5A5A5A5A], "dwordx3 {l}");
    }
}

#[test]
fn conditional_and_float_atomics() {
    if !have_device() || !gfx1250() {
        return;
    }
    let ints = data(512, 24);
    let p = F32.len();
    let (a, b): (Vec<u32>, Vec<u32>) = (0..256)
        .map(|i| match i % 4 {
            0 | 1 => (ints[i] % 50, ints[256 + i] % 50),
            _ => (F32[i / 4 % p].to_bits(), F32[i / 4 / p % p].to_bits()),
        })
        .unzip();
    let got = run_kernel(memory(), "atomics_gfx12", 1, 256, &a, &b, 512);
    for i in 0..256 {
        let (t, d) = (a[i], b[i]);
        let (want, ret) = if i >= 192 {
            (t, 0)
        } else {
            let w = match i % 4 {
                0 => {
                    if t >= d {
                        t - d
                    } else {
                        t
                    }
                }
                1 => t.saturating_sub(d),
                2 => fminmax32(t, d, false),
                _ => fminmax32(t, d, true),
            };
            (w, t)
        };
        assert!(
            same(want, got[i]) && same(ret, got[256 + i]),
            "lane {i}: {t:#x} {d:#x}: {:#x} {:#x}",
            got[i],
            got[256 + i]
        );
    }
}

#[test]
fn lds_barrier_arrivals() {
    if !have_device() || !gfx1250() {
        return;
    }
    let got = run_kernel(memory(), "lds_barriers", 1, 256, &[0; 256], &[100], 516);
    // Pending 99 to 0, then reloaded with the phase one less (mod 16).
    let state = |k: u64| {
        let (phase, pending) = ((16 - k / 100 % 16) % 16, 99 - k % 100);
        99 << 32 | phase << 28 | pending
    };
    let mut seen: Vec<u64> = (0..256).map(|i| got[2 * i] as u64 | (got[2 * i + 1] as u64) << 32).collect();
    seen.sort();
    let mut want: Vec<u64> = (0..256).map(state).collect();
    want.sort();
    assert_eq!(seen, want);
    let end = state(256);
    assert_eq!(got[512..516], [end as u32, (end >> 32) as u32, end as u32, (end >> 32) as u32]);
}

#[test]
fn global_transposing_reads() {
    if !have_device() || !gfx1250() {
        return;
    }
    let a = data(1024, 25);
    let mem = bytes(&a);
    let got = run_kernel(memory(), "global_tr", 1, 32, &a, &a, 352);
    for i in 0..32 {
        let at = |bytes: usize| move |j: usize| bytes * (5 * j % 32);
        assert_eq!(got[2 * i..2 * i + 2], transposed(&mem, at(8), 4, 64, i), "tr4 lane {i}");
        assert_eq!(got[64 + 3 * i..67 + 3 * i], transposed(&mem, at(12), 6, 96, i), "tr6 lane {i}");
        assert_eq!(got[160 + 2 * i..162 + 2 * i], transposed(&mem, at(8), 8, 64, i), "tr8 lane {i}");
        assert_eq!(got[224 + 4 * i..228 + 4 * i], transposed(&mem, at(16), 16, 128, i), "tr16 lane {i}");
    }
}

#[test]
fn monitored_cluster_and_add_tid_loads() {
    if !have_device() || !gfx1250() {
        return;
    }
    let a = data(256, 26);
    let got = run_kernel(memory(), "gfx12_loads", 1, 32, &a, &a, 480);
    for l in 0..32 {
        let p = &a[4 * l..];
        let want = [p[0], p[0], p[1], p[0], p[1], p[2], p[3], p[0], p[0], p[1], p[0], p[3]];
        assert_eq!(got[12 * l..12 * l + 12], want, "lane {l}");
        assert_eq!([got[384 + l], got[416 + l], got[448 + l]], [a[l], a[2 + l], l as u32], "lane {l}");
    }
}

#[test]
fn block_loads_and_stores() {
    if !have_device() || !gfx1250() {
        return;
    }
    let a = data(1024, 27);
    let (m0, m1) = (0xF0F0_3C5Au32, 0x0FF0_FF0Fu32);
    let got = run_kernel(memory(), "blocks", 1, 32, &a, &[m0, m1], 1024);
    for l in 0..32 {
        for k in 0..32 {
            let want = match (m1 >> k & 1, m0 >> k & 1) {
                (0, _) => 2000 + k as u32,
                (_, 0) => 1000 + k as u32,
                _ => a[32 * l + k],
            };
            assert_eq!(got[32 * l + k], want, "lane {l} register {k}");
        }
    }
}

#[test]
fn global_and_scratch_loads_to_lds() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = data(1024, 28);
    let mem = bytes(&a);
    let got = run_kernel(memory(), "load_lds_forms", 1, 64, &a, &a, 512);
    let mut want = vec![0x5A5A5A5A; 512];
    for l in 0..64 {
        want[l] = mem[3 * l] as u32;
        want[64 + l] = mem[3 * l + 1] as i8 as i32 as u32;
        want[128 + l] = u16::from_le_bytes([mem[2 * l + 1], mem[2 * l + 2]]) as u32;
        want[192 + l] = i16::from_le_bytes([mem[2 * l], mem[2 * l + 1]]) as i32 as u32;
        want[257 + l] = a[l + 1];
        want[384 + l] = a[16 * l + 3];
        want[448 + l] = a[16 * l + 5] >> 16;
    }
    for (k, (g, w)) in got.iter().zip(&want).enumerate() {
        assert_eq!(g, w, "dword {k}");
    }
}

#[test]
fn typed_buffers_without_an_index() {
    if !have_device() || gfx1250() {
        return;
    }
    let a = data(512, 29);
    let mem = bytes(&a);
    let pool = [0.0f32, 0.25, -0.6, 1.0, 1.7, 0.5, -3.0, f32::NAN, 0.75, 1e-3];
    for (dfmt, nfmt) in [(10, 0), (14, 4), (12, 7), (5, 1)] {
        let word3 = dfmt << 15 | nfmt << 12 | IDENTITY;
        // 50 records of 16 bytes to load (the last element straddling the end for 16_16_16_16 at 8i), 44 to store.
        let mut b = vec![word3, 0, 50 * 16, 40, 44 * 16 + 4];
        b.resize(16, 0);
        // f16 NaNs have no one encoding: none for 16_16_16_16 float.
        let value = |x: f32| if x.is_nan() && dfmt == 12 { 2.0 } else { x };
        b.extend((0..256).map(|k| value(pool[(k * 3 + k / 10) % pool.len()]).to_bits()));
        let got = run_kernel(memory(), "typed_raw", 1, 64, &a, &b, 1024 + 512);
        let at = |byte: usize, size: usize| (byte + size <= 50 * 16).then(|| &mem[byte..]);
        let size = WIDTHS[dfmt as usize].iter().sum::<u32>() as usize / 8;
        let plain = format_load(at(40, size), word3);
        for i in 0..64 {
            let want = format_load(at(16 * i, size), word3);
            assert!((0..4).all(|j| same(want[j], got[4 * i + j])), "format {dfmt} {nfmt} offen lane {i}");
            assert!(same(plain[0], got[256 + i]), "format {dfmt} {nfmt} plain lane {i}");
            let want = at(8 * i, 8).map_or([0; 4], |m| unpack(m, 12, 1));
            assert!((0..4).all(|j| same(want[j], got[320 + 4 * i + j])), "tbuffer offen lane {i}");
            let xy = unpack(&mem[44..], 6, 7);
            let h = got[576 + i];
            assert!(same16(half_rne(f32::from_bits(xy[0])), h & 0xFFFF), "tbuffer plain lane {i}: {h:#x}");
            assert!(same16(half_rne(f32::from_bits(xy[1])), h >> 16), "tbuffer plain lane {i}: {h:#x}");
        }
        let mut want = bytes(&[0xDEAD; 512]);
        for i in 0..64 {
            if 16 * i + size <= 44 * 16 + 4 {
                format_store(
                    &mut want,
                    16 * i,
                    [b[16 + 4 * i], b[17 + 4 * i], b[18 + 4 * i], b[19 + 4 * i]],
                    4,
                    dfmt,
                    nfmt,
                );
            }
        }
        format_store(&mut want, 704, [b[16], b[17], 0, 0], 2, 5, 0);
        let got = bytes(&got[1024..]);
        for k in (0..2048).step_by(16) {
            assert_eq!(got[k..k + 16], want[k..k + 16], "format {dfmt} {nfmt} stored bytes {k}");
        }
    }
}

/// The tensor data mover's descriptor iteration (three 4 x 2 tiles, the addresses moving on each time) and its
/// atomic barrier (one arrive after the copy): CDNA 5 ISA 10.11.3.
#[test]
fn tensor_iteration_and_atomic_barrier() {
    if !have_device() || !gfx1250() {
        return;
    }
    let a: Vec<u32> = (0..512).map(|k| 1000 + k).collect();
    let got = run_kernel(include_bytes!("../data/gfx1250/tdm.co"), "tdm_iterate", 1, 32, &a, &a, 34);
    let mut want = [0xDEAD; 32];
    for it in 0..3 {
        for r in 0..2 {
            for c in 0..4 {
                want[it * 8 + r * 4 + c] = a[it * 4 + r * 16 + c];
            }
        }
    }
    assert_eq!(&got[..32], &want[..]);
    assert_eq!(&got[32..], &[4, 5], "barrier state");
}
