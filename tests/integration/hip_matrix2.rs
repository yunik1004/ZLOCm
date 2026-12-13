//! The kernels of tests/data/kernels/matrix2.hip run through zlocm and checked against the CPU: gfx950's MFMAs with
//! ABID but CBSZ 0 and f64 MFMAs negating by BLGP (layouts of AMD's matrix instruction calculator, as
//! hip_matrix.rs), gfx1250's GFX12 4-bit and sparse WMMAs (the calculator's RDNA 4 wave32 layouts and the RDNA 4
//! ISA's expansion of sparse A), its own sparse WMMAs with INDEX_KEY 1, the f8f6f4 WMMA with a reserved format and
//! block-scaled WMMAs (CDNA 5 ISA layouts), and kernels with a dynamic stack on both.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::{hipDeviceGetLimit, hipDeviceSetLimit};
use common::num::*;
use common::*;
use zlocm_hip_sys::{hipErrorInvalidValue, hipLimitStackSize};

fn matrix2() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/matrix2.co") } else { include_bytes!("../data/gfx950/matrix2.co") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum El {
    F32,
    F16,
    Bf16,
    I8,
    I4,
    F64,
    Fp8,
    Bf8,
}

impl El {
    fn parse(s: &str) -> El {
        match s {
            "f32" => El::F32,
            "f16" => El::F16,
            "bf16" => El::Bf16,
            "i8" | "iu8" | "i32" => El::I8,
            "iu4" => El::I4,
            "f64" => El::F64,
            "fp8" => El::Fp8,
            "bf8" => El::Bf8,
            _ => panic!("{s}"),
        }
    }
    fn bits(self) -> usize {
        match self {
            El::F32 => 32,
            El::F16 | El::Bf16 => 16,
            El::I8 | El::Fp8 | El::Bf8 => 8,
            El::I4 => 4,
            El::F64 => 64,
        }
    }
    /// The value of `bits` (the element's low bits); integers signed when `signed`.
    fn value(self, bits: u64, signed: bool) -> f64 {
        match self {
            El::F32 => f32::from_bits(bits as u32) as f64,
            El::F16 => from_f16(bits as u16) as f64,
            El::Bf16 => from_bf16(bits as u16) as f64,
            El::I8 if signed => bits as u8 as i8 as f64,
            El::I8 => bits as u8 as f64,
            El::I4 if signed => ((bits as u8) << 4) as i8 as f64 / 16.0,
            El::I4 => (bits & 15) as f64,
            El::F64 => f64::from_bits(bits),
            El::Fp8 => minifloat(bits & 0xff, 8, 3, 7),
            El::Bf8 => minifloat(bits & 0xff, 8, 2, 15),
        }
    }
    /// Bits of a small value from `r`: exact in every type, and products and sums of them exact in f32.
    fn sample(self, r: u32) -> u64 {
        let v = (r % 9) as i32 - 4;
        match self {
            El::F32 => (v as f32).to_bits() as u64,
            El::F16 => half(v as f32) as u64,
            El::Bf16 => ((v as f32).to_bits() >> 16) as u64,
            El::I8 => (r as u8) as u64,
            El::I4 => (r & 15) as u64,
            El::F64 => (v as f64).to_bits(),
            El::Fp8 => [0x38, 0xb8, 0x40, 0x3c, 0x00, 0x30, 0xc4, 0x34, 0x08][(r % 9) as usize],
            El::Bf8 => [0x3c, 0xbc, 0x40, 0x38, 0x00, 0x34, 0xc2, 0x3a, 0x04][(r % 9) as usize],
        }
    }
}

fn random(n: usize, seed: u32) -> Vec<u32> {
    xorshift(n, seed.wrapping_mul(2654435761) | 1)
}

/// `n` registers of elements of `el` drawn from `seed`.
fn fill(n: usize, el: El, seed: u32) -> Vec<u32> {
    if el == El::F64 {
        return random(n / 2, seed).iter().flat_map(|&r| [el.sample(r) as u32, (el.sample(r) >> 32) as u32]).collect();
    }
    let per = 32 / el.bits();
    let r = random(n * per, seed);
    (0..n).map(|w| (0..per).fold(0, |o, p| o | (el.sample(r[w * per + p]) as u32) << (p * el.bits()))).collect()
}

/// The `bits` bits at bit `at` of lane `lane`'s `per_lane` registers in `regs`.
fn bits_at(regs: &[u32], per_lane: usize, lane: usize, at: usize, bits: usize) -> u64 {
    let bit = lane * per_lane * 32 + at;
    let word = |w: usize| regs.get(w).copied().unwrap_or(0) as u64;
    let x = word(bit / 32) | word(bit / 32 + 1) << 32;
    (x >> (bit % 32)) & if bits == 64 { u64::MAX } else { (1 << bits) - 1 }
}

/// Runs `name` on one wave with lane registers A (then C) in a and B (then `extra`) in b; D's `nd` registers a lane.
fn run_wave(name: &str, a: &[u32], b: &[u32], nd: usize) -> Vec<u32> {
    let lanes = lanes();
    let f = function_in(matrix2(), name);
    let (mut po, mut pa, mut pb) = (upload(&vec![0xDEADu32; lanes * nd]), upload(a), upload(b));
    let mut n = 0i32;
    run(f, [1, 1, 1], [lanes as u32, 1, 1], &mut [arg(&mut po), arg(&mut pa), arg(&mut pb), arg(&mut n)]);
    download(po, lanes * nd)
}

/// An MFMA's shape, as hip_matrix.rs reads it from the kernel name (`mfma_<out>_<m>x<n>x<k>[_<b>b]_<in>[_<in>]`).
struct Shape {
    m: usize,
    n: usize,
    k: usize,
    blocks: usize,
    a: El,
    b: El,
    out: El,
}

impl Shape {
    fn of(name: &str) -> Shape {
        let p: Vec<&str> = name.strip_prefix("mfma_").unwrap().split('_').collect();
        let d: Vec<usize> = p[1].split('x').map(|x| x.parse().unwrap()).collect();
        let (blocks, ty) = match p[2].strip_suffix('b').and_then(|b| b.parse().ok()) {
            Some(b) => (b, &p[3..]),
            None => (1, &p[2..]),
        };
        // The last part is the modifiers.
        let ty = &ty[..ty.len() - 1];
        let (a, b) = (El::parse(ty[0]), El::parse(ty.get(1).copied().unwrap_or(ty[0])));
        Shape { m: d[0], n: d[1], k: d[2], blocks, a, b, out: El::parse(p[0]) }
    }
    fn input(&self, outer: usize, i: usize, k: usize, b: usize) -> (usize, usize) {
        let per_lane = self.k / (64 / (outer * self.blocks));
        (b * outer + k / per_lane * outer * self.blocks + i, k % per_lane)
    }
    fn output(&self, i: usize, j: usize, b: usize) -> (usize, usize) {
        let (m, n) = (self.m, self.n);
        let rows = 64 / n;
        let height = if self.out == El::F64 { 1 } else { 4 };
        let per_reg = 64usize.div_ceil(n * m / height);
        (
            (b % per_reg) * n + (i / height) % rows * per_reg * n + j,
            b * (m * n / 64) + i / (height * rows) * height + i % height,
        )
    }
}

/// Runs the MFMA kernel `name` and checks every element of D: with CBSZ 0 no broadcast whatever ABID is; an f64
/// MFMA negates A, B and C by `neg`'s bits 0, 1 and 2.
fn check_mfma(name: &str, neg: u32) {
    let s = Shape::of(name);
    let words = |rows: usize, el: El| (rows * s.k * s.blocks * el.bits() / 64 / 32).max(1);
    let (na, nb) = (words(s.m, s.a), words(s.n, s.b));
    let nc = (s.m * s.n * s.blocks * s.out.bits().max(32) / 64 / 32).max(1);
    let (a, b) = (fill(64 * na, s.a, 1), fill(64 * nb, s.b, 2));
    let c: Vec<u32> = match s.out {
        El::F64 => fill(64 * nc, El::F64, 3),
        El::I8 => random(64 * nc, 3).iter().map(|x| (*x as i32 % 1000) as u32).collect(),
        _ => fill(64 * nc, El::F32, 3),
    };
    let got = run_wave(name, &[a.clone(), c.clone()].concat(), &b, nc);
    let sign = |bit: u32| if neg >> bit & 1 == 1 { -1.0 } else { 1.0 };
    let out_bits = s.out.bits().max(32);
    for blk in 0..s.blocks {
        for i in 0..s.m {
            for j in 0..s.n {
                let (lane, e) = s.output(i, j, blk);
                let c = bits_at(&c, nc, lane, e * out_bits, out_bits);
                let mut want = match s.out {
                    El::F64 => f64::from_bits(c) * sign(2),
                    El::I8 => c as u32 as i32 as f64,
                    _ => f32::from_bits(c as u32) as f64,
                };
                for k in 0..s.k {
                    let ((la, ea), (lb, eb)) = (s.input(s.m, i, k, blk), s.input(s.n, j, k, blk));
                    let x = s.a.value(bits_at(&a, na, la, ea * s.a.bits(), s.a.bits()), true) * sign(0);
                    let y = s.b.value(bits_at(&b, nb, lb, eb * s.b.bits(), s.b.bits()), true) * sign(1);
                    want += x * y;
                }
                let g = bits_at(&got, nc, lane, e * out_bits, out_bits);
                let g = match s.out {
                    El::F64 => f64::from_bits(g),
                    El::I8 => g as u32 as i32 as f64,
                    _ => f32::from_bits(g as u32) as f64,
                };
                let tol = if matches!(s.a, El::Fp8 | El::Bf8) { want.abs() * 1e-6 } else { 0.0 };
                assert!((g - want).abs() <= tol, "{name}: D[{i}][{j}] of block {blk} = {g}, not {want}");
            }
        }
    }
}

macro_rules! mfma_tests {
    ($($test:ident: $kernel:literal, $neg:expr;)*) => {
        $(
            #[test]
            fn $test() {
                if have_device() && !gfx1250() {
                    check_mfma($kernel, $neg);
                }
            }
        )*
    };
}

mfma_tests! {
    abid_without_broadcast_f16_16x16x16: "mfma_f32_16x16x16_f16_abid8", 0;
    abid_without_broadcast_f16_16x16x32: "mfma_f32_16x16x32_f16_abid3", 0;
    abid_without_broadcast_f32_4x4x1_16b: "mfma_f32_4x4x1_16b_f32_abid15", 0;
    abid_without_broadcast_f32_16x16x1_4b: "mfma_f32_16x16x1_4b_f32_abid2", 0;
    abid_without_broadcast_i8_16x16x64: "mfma_i32_16x16x64_i8_abid8", 0;
    abid_without_broadcast_i8_4x4x4_16b: "mfma_i32_4x4x4_16b_i8_abid7", 0;
    abid_without_broadcast_fp8_bf8_16x16x32: "mfma_f32_16x16x32_fp8_bf8_abid8", 0;
    f64_negating_a_and_c: "mfma_f64_16x16x4_f64_neg5", 5;
    f64_4x4x4_4b_negating_b: "mfma_f64_4x4x4_4b_f64_neg2", 2;
    f64_negating_b_and_c_ignoring_broadcast: "mfma_f64_16x16x4_f64_neg6", 6;
}

/// A GFX12 WMMA kernel of matrix2.hip: `<kind>_<out>_16x16x<k>_<in>[_<in of B>]_<mods>`, with A's and B's
/// signedness (integers), the index key (sparse), the negation of the low or high halves of a sparse A's registers
/// (`negl`, `negh`) and `clamp` from the modifiers.
struct Wmma {
    sparse: bool,
    k: usize,
    a: El,
    b: El,
    out: El,
    signed: [bool; 2],
    key: usize,
    neg: [bool; 2],
    clamp: bool,
}

impl Wmma {
    fn of(name: &str) -> Wmma {
        let p: Vec<&str> = name.split('_').collect();
        let k = p[2].rsplit('x').next().unwrap().parse().unwrap();
        let (a, b) = match p.get(4) {
            Some(m) if !m.starts_with(['k', 'u', 's', 'n', 'c']) => (El::parse(p[3]), El::parse(m)),
            _ => (El::parse(p[3]), El::parse(p[3])),
        };
        let mods: Vec<&str> = p[4..].iter().copied().filter(|m| m.starts_with('k') || m.len() == 2).collect();
        let key = mods.iter().find_map(|m| m.strip_prefix('k')).map_or(0, |k| k.parse().unwrap());
        let su = mods.iter().find(|m| m.len() == 2 && !m.starts_with('k')).map_or("uu", |m| m);
        let signed = [su.as_bytes()[0] == b's', su.as_bytes()[1] == b's'];
        let neg = ["negl", "negh"].map(|m| p.contains(&m));
        let clamp = p.contains(&"clamp");
        Wmma { sparse: p[0] == "swmmac", k, a, b, out: El::parse(p[1]), signed, key, neg, clamp }
    }
    /// Lane registers of A (packed when sparse) and B.
    fn words(&self) -> (usize, usize) {
        let ka = if self.sparse { self.k / 2 } else { self.k };
        (16 * ka * self.a.bits() / 32 / 32, 16 * self.k * self.b.bits() / 32 / 32)
    }
}

/// (lane, bit) of a dense GFX12 WMMA's A[i][k] (B[k][j] with i = j) of `bits` and depth `depth`, as AMD's matrix
/// instruction calculator gives it for RDNA 4 in wave32.
fn dense_at(i: usize, k: usize, bits: usize, depth: usize) -> (usize, usize) {
    match (bits, depth) {
        (8, 16) => (16 * (k / 8) + i, 32 * (k / 4 % 2) + 8 * (k % 4)),
        (4, 16) => (16 * (k / 8) + i, 4 * (k % 8)),
        (4, _) => (16 * (k / 16) + i, 32 * (k / 8 % 2) + 4 * (k % 8)),
        _ => unreachable!(),
    }
}

/// Places a nonzero element in an otherwise zero row or column.
fn place_element(regs: &mut [u32], words: usize, (lane, bit): (usize, usize), value: u32) {
    regs[lane * words + bit / 32] |= value << (bit % 32);
}

/// For a sparse GFX12 WMMA: (lane, bit) of the two kept values of group k / 4 of A's row i (the first at the bit,
/// the second `bits` above), the bit of that group's index field in the lane's index register, and (lane, bit) of
/// B[k][j]: the calculator's layouts for RDNA 4 in wave32.
fn sparse_at(s: &Wmma, i: usize, k: usize) -> ((usize, usize), usize, (usize, usize)) {
    let bits = s.a.bits();
    match (bits, s.k) {
        (16, _) => (
            (16 * (k / 8 % 2) + i, 32 * (2 * (k / 16) + k / 4 % 2)),
            8 * (k / 16) + 4 * (k / 4 % 2),
            (16 * (k / 8 % 2) + i, 32 * (4 * (k / 16) + k / 2 % 4) + 16 * (k % 2)),
        ),
        (8, _) => (
            (16 * (k / 16) + i, 32 * (k / 8 % 2) + 16 * (k / 4 % 2)),
            4 * (k / 4 % 4),
            (16 * (k / 16) + i, 32 * (k / 4 % 4) + 8 * (k % 4)),
        ),
        (4, 32) => {
            ((16 * (k / 16) + i, 8 * (k / 4 % 4)), 4 * (k / 4 % 4), (16 * (k / 16) + i, 32 * (k / 8 % 2) + 4 * (k % 8)))
        }
        _ => (
            (16 * (k / 32) + i, 32 * (k / 16 % 2) + 8 * (k / 4 % 4)),
            4 * (k / 4 % 8),
            (16 * (k / 32) + i, 32 * (k / 8 % 4) + 4 * (k % 8)),
        ),
    }
}

/// Index words of 2:4 sparsity, `fields` four-bit fields each (two places, the first lower), at bit 16 `key` of
/// each word, the rest of the word random.
fn index_words(n: usize, fields: usize, key: usize, seed: u32) -> Vec<u32> {
    const PAIRS: [u32; 6] = [0b0100, 0b1000, 0b1100, 0b1001, 0b1101, 0b1110];
    let r = random(n * (fields + 1), seed);
    (0..n)
        .map(|w| {
            let set = (0..fields).fold(0u32, |x, q| x | PAIRS[(r[w * (fields + 1) + q] % 6) as usize] << (4 * q));
            if fields == 8 { set } else { set << (16 * key) | r[w * (fields + 1) + fields] & 0xffff << (16 - 16 * key) }
        })
        .collect()
}

/// Runs a GFX12 WMMA kernel of gfx1250 and checks every element of D against the products of A and B, expanding a
/// sparse A by its index as the RDNA 4 ISA says (7.12.3).
fn check_wmma(name: &str) {
    let s = Wmma::of(name);
    let (na, nb) = s.words();
    let nc = if s.out.bits() == 16 { 4 } else { 8 };
    let (a, b) = (fill(32 * na, s.a, 11), fill(32 * nb, s.b, 12));
    let c: Vec<u32> = match s.out {
        // Near the ends of the i32 range when clamping, so some sums saturate.
        El::I8 if s.clamp => random(32 * nc, 13)
            .iter()
            .map(|x| match x % 3 {
                0 => i32::MAX - (x >> 2) as i32 % 1000,
                1 => i32::MIN + (x >> 2) as i32 % 1000,
                _ => *x as i32 % 1000,
            } as u32)
            .collect(),
        El::I8 => random(32 * nc, 13).iter().map(|x| (*x as i32 % 1000) as u32).collect(),
        El::F32 => fill(32 * nc, El::F32, 13),
        o => fill(32 * nc, o, 13),
    };
    let index = index_words(32, if s.k == 64 { 8 } else { 4 }, s.key, 14);
    let b_in = if s.sparse { [b.clone(), index.clone()].concat() } else { b.clone() };
    let got = run_wave(name, &[a.clone(), c.clone()].concat(), &b_in, nc);
    let (ab, bb) = (s.a.bits(), s.b.bits());
    for i in 0..16 {
        // Row i of A, expanded when sparse.
        let row: Vec<f64> = if s.sparse {
            let mut row = vec![0.0; s.k];
            for g in 0..s.k / 4 {
                let ((lane, at), idx, _) = sparse_at(&s, i, 4 * g);
                let v = [0, 1].map(|n| {
                    let x = s.a.value(bits_at(&a, na, lane, at + n * ab, ab), s.signed[0]);
                    if s.neg[n] { -x } else { x }
                });
                let f = index[lane] >> (16 * s.key * (s.k != 64) as usize + idx);
                let (i0, i1) = (f as usize & 3, f as usize >> 2 & 3);
                for (t, x) in row[4 * g..4 * g + 4].iter_mut().enumerate() {
                    *x = if i0 == t && t < 3 {
                        v[0]
                    } else if i1 == t && t > 0 {
                        v[1]
                    } else {
                        0.0
                    };
                }
            }
            row
        } else {
            (0..s.k)
                .map(|k| {
                    let (lane, at) = dense_at(i, k, ab, s.k);
                    s.a.value(bits_at(&a, na, lane, at, ab), s.signed[0])
                })
                .collect()
        };
        for j in 0..16 {
            let lane = 16 * (i / 8) + j;
            let at = if nc == 4 { 32 * (i % 8 / 2) + 16 * (i % 2) } else { 32 * (i % 8) };
            let c = bits_at(&c, nc, lane, at, s.out.bits().max(32).min(if nc == 4 { 16 } else { 32 }));
            let mut want = match s.out {
                El::I8 => c as u32 as i32 as f64,
                o => o.value(c, true),
            };
            for (k, x) in row.iter().enumerate() {
                let (lb, bt) = if s.sparse { sparse_at(&s, j, k).2 } else { dense_at(j, k, bb, s.k) };
                want += x * s.b.value(bits_at(&b, nb, lb, bt, bb), s.signed[1]);
            }
            let g = bits_at(&got, nc, lane, at, if nc == 4 { 16 } else { 32 });
            let g = match s.out {
                El::I8 => g as u32 as i32 as f64,
                o => o.value(g, true),
            };
            let want = match s.out {
                El::I8 if s.clamp => want.clamp(i32::MIN as f64, i32::MAX as f64),
                El::F16 => from_f16(half(want as f32)) as f64,
                El::Bf16 => from_bf16(bf16(want as f32)) as f64,
                _ => want,
            };
            let tol = if matches!(s.a, El::Fp8 | El::Bf8) { want.abs() * 1e-6 } else { 0.0 };
            assert!((g - want).abs() <= tol, "{name}: D[{i}][{j}] = {g}, not {want}");
        }
    }
}

macro_rules! wmma_tests {
    ($($test:ident: $kernel:literal;)*) => {
        $(
            #[test]
            fn $test() {
                if have_device() && gfx1250() {
                    check_wmma($kernel);
                }
            }
        )*
    };
}

wmma_tests! {
    iu4_16x16x16_unsigned: "wmma_i32_16x16x16_iu4_uu";
    iu4_16x16x16_signed_a: "wmma_i32_16x16x16_iu4_su";
    iu4_16x16x32_signed_b: "wmma_i32_16x16x32_iu4_us";
    iu4_16x16x32_signed: "wmma_i32_16x16x32_iu4_ss";
    sparse_f16_16x16x32: "swmmac_f32_16x16x32_f16_k0";
    sparse_bf16_16x16x32_key1: "swmmac_f32_16x16x32_bf16_k1";
    sparse_f16_out_16x16x32_key1: "swmmac_f16_16x16x32_f16_k1";
    sparse_bf16_out_16x16x32: "swmmac_bf16_16x16x32_bf16_k0";
    sparse_iu8_16x16x32_key1: "swmmac_i32_16x16x32_iu8_k1_su";
    sparse_iu4_16x16x32: "swmmac_i32_16x16x32_iu4_k0_us";
    sparse_iu4_16x16x32_key1: "swmmac_i32_16x16x32_iu4_k1_ss";
    sparse_iu4_16x16x64: "swmmac_i32_16x16x64_iu4_k0_ss";
    sparse_fp8_16x16x32: "swmmac_f32_16x16x32_fp8_fp8_k0";
    sparse_fp8_bf8_16x16x32_key1: "swmmac_f32_16x16x32_fp8_bf8_k1";
    sparse_bf8_fp8_16x16x32: "swmmac_f32_16x16x32_bf8_fp8_k0";
    sparse_bf8_16x16x32_key1: "swmmac_f32_16x16x32_bf8_bf8_k1";
    clamp_iu8_16x16x16: "wmma_i32_16x16x16_iu8_ss_clamp";
    clamp_iu4_16x16x16: "wmma_i32_16x16x16_iu4_uu_clamp";
    clamp_iu4_16x16x32: "wmma_i32_16x16x32_iu4_ss_clamp";
    clamp_sparse_iu4_16x16x64: "swmmac_i32_16x16x64_iu4_k0_ss_clamp";
    clamp_sparse_iu8_16x16x32_key1: "swmmac_i32_16x16x32_iu8_k1_su_clamp";
    sparse_f16_negating_high_halves: "swmmac_f32_16x16x32_f16_k0_negh";
    sparse_f16_out_negating_low_halves: "swmmac_f16_16x16x32_f16_k1_negl";
}

/// WMMAs with a null A read it as zeros: D is C. (Kernel, A's, B's and C's registers a lane.)
#[test]
fn null_a_reads_zero() {
    if !have_device() || !gfx1250() {
        return;
    }
    let null_a = [
        ("wmma_f32_16x16x32_f16_null", 8, El::F16, 8),
        ("wmma_i32_16x16x16_iu8_null", 2, El::I8, 8),
        ("swmmac_f32_16x16x64_f16_null", 16, El::F16, 8),
        ("swmmac_i32_16x16x128_iu8_null", 16, El::I8, 8),
        ("swmmac_f32_16x16x32_f16_null", 8, El::F16, 8),
        ("wmma_f32_32x16x128_f4_null", 8, El::I8, 16),
    ];
    for (n, &(name, nb, eb, nc)) in null_a.iter().enumerate() {
        let seed = 90 + 4 * n as u32;
        let a = random(32, seed);
        let c = if eb == El::I8 && nc == 8 { random(32 * nc, seed + 1) } else { fill(32 * nc, El::F32, seed + 1) };
        let got = run_wave(name, &[a, c.clone()].concat(), &fill(32 * nb, eb, seed + 2), nc);
        assert_eq!(got, c, "{name}");
    }
}

/// gfx1250's sparse WMMAs with INDEX_KEY 1: the f16 form's index is its register shifted right by 16, the fp8
/// form's is its second register (then zeros); the f16 form also negating the low or high halves of A's registers. Layouts as hip_features.rs's `sparse_wmma_of_gfx1250`.
#[test]
fn gfx1250_sparse_wmma_with_index_key_1() {
    if !have_device() || !gfx1250() {
        return;
    }
    let h = |x: u32| half((x % 17) as f32 * 0.25 - 2.0) as u32;
    let fp8 = |x: u32| (0..4).map(|n| (x >> (8 * n) & 0x8f | 0x30) << (8 * n)).sum::<u32>();
    let (ra, rb) = (random(256, 71), random(512, 72));
    let index = index_words(64, 8, 0, 73);
    let c: Vec<u32> = (0..256).map(|n| ((n % 19) as f32 / 4.0 - 2.0).to_bits()).collect();
    let forms = [
        ("swmmac_f32_16x16x64_f16_k1", 16, 1, [false, false]),
        ("swmmac_f32_16x16x64_f16_k1_negl", 16, 1, [true, false]),
        ("swmmac_f32_16x16x64_f16_k1_negh", 16, 1, [false, true]),
        ("swmmac_f32_16x16x128_fp8_fp8_k1", 8, 2, [false, false]),
    ];
    for (name, bits, ni, neg) in forms {
        let el = |x: u32| if bits == 16 { h(x) | h(x >> 8) << 16 } else { fp8(x) };
        let a: Vec<u32> = ra.iter().map(|&x| el(x)).chain(c.clone()).collect();
        let b: Vec<u32> = rb.iter().map(|&x| el(x)).chain(index[..32 * ni].iter().copied()).collect();
        let got = run_wave(name, &a, &b, 8);
        let element = |w: &[u32], per: usize, r: usize, k: usize| {
            let lane = r + 16 * (k % 32 / 16);
            let at = if bits == 16 {
                32 * (8 * (k / 32) + k % 16 / 2) + 16 * (k % 2)
            } else {
                32 * (8 * (k / 64) + 4 * (k % 64 / 32) + k % 16 / 4) + 8 * (k % 4)
            };
            let x = w[per * lane + at / 32] >> (at % 32) & if bits == 16 { 0xffff } else { 0xff };
            if bits == 16 { from_f16(x as u16) } else { from_fp8(x, false) }
        };
        // The index the key selects: register 0 >> 16, or registers 1 and none.
        let word = |lane: usize, reg: usize| {
            let w = &index[ni * lane..];
            if bits == 16 {
                w[0] >> 16
            } else if reg == 0 {
                w[1]
            } else {
                0
            }
        };
        let depth = if bits == 16 { 64 } else { 128 };
        for i in 0..16 {
            let mut row = vec![0.0f32; depth];
            for j in 0..depth / 4 {
                let k0 = 2 * j;
                let w = word(i + 16 * (k0 % 32 / 16), k0 / 32);
                let (i0, i1) = (w >> (2 * (k0 % 16)) & 3, w >> (2 * (k0 % 16) + 2) & 3);
                // NEG_LO and NEG_HI negate the low and high halves of the packed registers: k0 and k0 + 1.
                let sign = |h: usize| if neg[h] { -1.0 } else { 1.0 };
                row[4 * j + i1 as usize] = sign(1) * element(&a, 8, i, k0 + 1);
                row[4 * j + i0 as usize] = sign(0) * element(&a, 8, i, k0);
            }
            for j in 0..16 {
                let ab: f32 = (0..depth).map(|k| row[k] * element(&b, 16, j, k)).sum();
                let at = 8 * (j + 16 * (i / 8)) + i % 8;
                assert_eq!(f32::from_bits(got[at]), ab + f32::from_bits(a[256 + at]), "{name}: D at {i},{j}");
            }
        }
    }
}

/// The f8f6f4 WMMA with B's format 7, reserved, reads B as FP8 (A is FP8 too): gfx1250's dense layout, element k
/// of row i in lane i + 16 (k / 16 % 2), byte (k / 32) 16 + k % 16.
#[test]
fn f8f6f4_wmma_with_reserved_format() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (a, b, c) = (fill(512, El::Fp8, 21), fill(512, El::Fp8, 22), fill(256, El::F32, 23));
    let got = run_wave("wmma_f8f6f4_b_fmt7", &[a.clone(), c.clone()].concat(), &b, 8);
    let el = |w: &[u32], i: usize, k: usize| {
        El::Fp8.value(bits_at(w, 16, i + 16 * (k / 16 % 2), 8 * ((k / 32) * 16 + k % 16), 8), true)
    };
    for i in 0..16 {
        for j in 0..16 {
            let at = 8 * (16 * (i / 8) + j) + i % 8;
            let want = f32::from_bits(c[at]) as f64 + (0..128).map(|k| el(&a, i, k) * el(&b, j, k)).sum::<f64>();
            let g = f32::from_bits(got[at]) as f64;
            assert!((g - want).abs() <= want.abs() * 1e-6, "D[{i}][{j}] = {g}, not {want}");
        }
    }
}

/// The small float `x` of `bits` in a block-scaled WMMA: FP8 (E4M3), FP6 (E2M3) or FP4 (E2M1).
fn small(x: u64, bits: usize) -> f64 {
    match bits {
        8 => minifloat(x, 8, 3, 7),
        6 => minifloat(x, 6, 3, 1),
        _ => minifloat(x, 4, 1, 1),
    }
}

/// A WMMA scale byte as CDNA 5's table of scale formats has it: E8M0 (`fmt` 0, 0xFF NaN), E5M3 (1, unsigned, bias
/// 15, 0xFF NaN), E4M3 (2, 0x7F NaN).
fn scale_of(x: u64, fmt: u8) -> f64 {
    match fmt {
        _ if fmt < 2 && x == 0xFF => f64::NAN,
        0 => 2f64.powi(x as i32 - 127),
        1 => minifloat(x, 9, 3, 15),
        _ if x & 0x7F == 0x7F => f64::NAN,
        _ => minifloat(x, 8, 3, 7),
    }
}

/// Block-scaled WMMAs (16x16x128), checked against CDNA 5's layouts (ISA 7.12.6.1): k goes to the lane halves by
/// turns, 16 FP8 or 32 FP6 or FP4 at a time, and the scale of row i's block b is byte b of lane i's scale registers.
/// Wrong runs of k move elements between scale blocks (and, of FP6 against FP8, pair a row's k with another k of the
/// column), so the order shows. Each runs again with one NaN scale for A (row 5, block 2) and B (column 11, block 1).
#[test]
fn block_scaled_wmmas() {
    if !have_device() || !gfx1250() {
        return;
    }
    let block_scaled = [
        ("wmma_scale16_fp8_fp8_e8m0", 8, 8, 16, 0u8),
        ("wmma_scale_fp6_fp8_e8m0", 6, 8, 32, 0),
        ("wmma_scale_fp4_fp4_e5m3", 4, 4, 32, 1),
        ("wmma_scale16_fp4_fp4_e4m3", 4, 4, 16, 2),
    ];
    for (n, &(name, ba, bb, block, fmt)) in block_scaled.iter().enumerate() {
        let seed = 40 + 10 * n as u32;
        let data = |bits: usize, seed: u32| if bits == 8 { fill(512, El::Fp8, seed) } else { random(512, seed) };
        let (a, b, c) = (data(ba, seed), data(bb, seed + 1), fill(256, El::F32, seed + 2));
        let picks: [u64; 4] = match fmt {
            0 => [125, 126, 128, 129],
            1 => [0x68, 0x70, 0x80, 0x88],
            _ => [0x28, 0x30, 0x40, 0x48],
        };
        let scales = |seed: u32| -> Vec<u32> {
            random(64 * 4, seed)
                .chunks(4)
                .map(|r| (0..4).fold(0, |w, q| w | (picks[(r[q] % 4) as usize] as u32) << (8 * q)))
                .collect()
        };
        for nan in [false, true] {
            let (mut sa, mut sb) = (scales(seed + 3), scales(seed + 4));
            if nan {
                let byte = if fmt == 2 { 0x7F } else { 0xFF };
                sa[2 * 5] = sa[2 * 5] & !0xFF_0000 | byte << 16;
                sb[2 * 11] = sb[2 * 11] & !0xFF00 | byte << 8;
            }
            let got =
                run_wave(name, &[a.clone(), c.clone(), sa.clone()].concat(), &[b.clone(), sb.clone()].concat(), 8);
            let el = |w: &[u32], bits: usize, i: usize, k: usize| {
                let run = if bits == 8 { 16 } else { 32 };
                small(bits_at(w, 16, i + 16 * (k / run % 2), bits * (k / (2 * run) * run + k % run), bits), bits)
            };
            let scale = |w: &[u32], i: usize, k: usize| scale_of(bits_at(w, 2, i, 8 * (k / block), 8), fmt);
            for i in 0..16 {
                for j in 0..16 {
                    let at = 8 * (16 * (i / 8) + j) + i % 8;
                    let terms: Vec<f64> = (0..128)
                        .map(|k| el(&a, ba, i, k) * scale(&sa, i, k) * el(&b, bb, j, k) * scale(&sb, j, k))
                        .collect();
                    let cv = f32::from_bits(c[at]) as f64;
                    let want = cv + terms.iter().sum::<f64>();
                    let g = f32::from_bits(got[at]) as f64;
                    let what =
                        format!("{name}{}: D[{i}][{j}] = {g}, not {want}", if nan { " with NaN scales" } else { "" });
                    if nan && (i == 5 || j == 11) {
                        assert!(g.is_nan(), "{what}");
                    } else {
                        let size = cv.abs() + terms.iter().map(|t| t.abs()).sum::<f64>();
                        assert!((g - want).abs() <= size * 1e-6, "{what}");
                    }
                }
            }
        }
    }
}

#[test]
fn gfx1250_wmma_one_position_at_a_time() {
    if !have_device() || !gfx1250() {
        return;
    }
    let (row, col) = (11, 5);
    let result = 8 * (16 * (row / 8) + col) + row % 8;
    for name in ["wmma_i32_16x16x16_iu4_uu", "swmmac_f32_16x16x32_f16_k0"] {
        let s = Wmma::of(name);
        let (na, nb) = s.words();
        for k in if s.sparse { [1, 9, 17, 25] } else { [0, 7, 8, 15] } {
            let (mut a, mut b) = (vec![0; 32 * (na + 8)], vec![0; 32 * nb]);
            let value = if s.sparse {
                let ((lane, at), _, _) = sparse_at(&s, row, k);
                place_element(&mut a, na, (lane, at + 16 * (k % 4)), 0x3e00);
                place_element(&mut b, nb, sparse_at(&s, col, k).2, 0x4000);
                // Select elements 0 and 1 of each 2:4 group, using INDEX_KEY 0.
                b.extend([0x4444; 32]);
                3.0f32.to_bits()
            } else {
                place_element(&mut a, na, dense_at(row, k, 4, s.k), 3);
                place_element(&mut b, nb, dense_at(col, k, 4, s.k), 2);
                6
            };
            let mut want = vec![0; 256];
            want[result] = value;
            assert_eq!(run_wave(name, &a, &b, 8), want, "{name} k={k}");
        }
    }

    // A nonzero element and its block scale must both reach the same output. Use the edges of
    // different scale blocks and both lane halves of the FP4 fragment.
    for k in [15, 16, 31, 32, 95, 127] {
        let (mut a, mut b) = (vec![0; 512 + 256 + 64], vec![0; 512 + 64]);
        let bit = 4 * (32 * (k / 64) + k % 32);
        let lane_half = 16 * (k / 32 % 2);
        place_element(&mut a, 16, (row + lane_half, bit), 2);
        place_element(&mut b, 16, (col + lane_half, bit), 3);
        place_element(&mut a[768..], 2, (row, 8 * (k / 16)), 0x40);
        place_element(&mut b[512..], 2, (col, 8 * (k / 16)), 0x48);
        let mut want = vec![0; 256];
        want[result] = 12.0f32.to_bits();
        assert_eq!(run_wave("wmma_scale16_fp4_fp4_e4m3", &a, &b, 8), want, "block scale at k={k}");
    }
}

fn fib(m: u32) -> u32 {
    if m < 2 { m } else { fib(m - 1) + fib(m - 2) }
}

/// Kernels with a dynamic stack: recursion, and variable-size arrays larger than the kernel's fixed private
/// segment, within the stack size limit (1024 bytes, as ROCm's, until set; set values rounded up to 16, values
/// past what scratch can address refused).
#[test]
fn dynamic_stacks() {
    if !have_device() {
        return;
    }
    let mut limit = 0usize;
    ok!(hipDeviceGetLimit(&mut limit, hipLimitStackSize));
    assert_eq!(limit, 1024);
    let threads = 2 * lanes();
    let a = random(threads, 31);
    let got = run_kernel(matrix2(), "recursion", 2, lanes() as u32, &a, &[0], threads);
    for t in 0..threads {
        assert_eq!(got[t], fib(a[t] % 16), "recursion, thread {t}");
    }
    let array = |max: u32, seed: u32| {
        let len: Vec<u32> = random(threads, seed).iter().map(|r| r % max + 1).collect();
        let b = random(threads, seed + 1);
        let got = run_kernel(matrix2(), "variable_array", 2, lanes() as u32, &len, &b, threads);
        for t in 0..threads {
            let want = (0..len[t] as usize)
                .rev()
                .fold(0u32, |s, i| s.wrapping_mul(31).wrapping_add(b[(t + i) % threads] ^ i as u32));
            assert_eq!(got[t], want, "variable array of {} words, thread {t}", len[t]);
        }
    };
    array(200, 41);
    ok!(hipDeviceSetLimit(hipLimitStackSize, 9000));
    ok!(hipDeviceGetLimit(&mut limit, hipLimitStackSize));
    assert_eq!(limit, 9008);
    array(2000, 51);
    assert_eq!(unsafe { hipDeviceSetLimit(hipLimitStackSize, 64 << 20) }, hipErrorInvalidValue);
    // gfx1250's scratch addresses 2 MiB a lane: 1 MiB is taken whether or not CUDA can give its threads as much.
    if gfx1250() {
        ok!(hipDeviceSetLimit(hipLimitStackSize, 1 << 20));
        ok!(hipDeviceGetLimit(&mut limit, hipLimitStackSize));
        assert_eq!(limit, 1 << 20);
    }
    // A smaller size leaves CUDA's stack as large as the recursion needs.
    ok!(hipDeviceSetLimit(hipLimitStackSize, 1024));
    let got = run_kernel(matrix2(), "recursion", 2, lanes() as u32, &a, &[0], threads);
    for t in 0..threads {
        assert_eq!(got[t], fib(a[t] % 16), "recursion after a smaller stack, thread {t}");
    }
}
