//! The kernels of tests/data/kernels/matrix.hip run through zlocm and checked against the CPU: each MFMA's result
//! against the products of the matrices its lanes hold, by the register layouts of AMD's matrix instruction
//! calculator.

mod common;

use common::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum El {
    F32,
    F16,
    Bf16,
    I8,
    F64,
    Fp8,
    Bf8,
    Fp6,
    Bf6,
    Fp4,
}

impl El {
    fn bits(self) -> usize {
        match self {
            El::F32 => 32,
            El::F16 | El::Bf16 => 16,
            El::I8 | El::Fp8 | El::Bf8 => 8,
            El::Fp6 | El::Bf6 => 6,
            El::Fp4 => 4,
            El::F64 => 64,
        }
    }
    fn parse(s: &str) -> El {
        match s {
            "f32" => El::F32,
            "f16" => El::F16,
            "bf16" => El::Bf16,
            "i8" => El::I8,
            "f64" => El::F64,
            "fp8" => El::Fp8,
            "bf8" => El::Bf8,
            "fp6" => El::Fp6,
            "bf6" => El::Bf6,
            "fp4" => El::Fp4,
            _ => panic!("{s}"),
        }
    }
    /// The value of `bits` (the element's low bits).
    fn value(self, bits: u64) -> f64 {
        let f16 = |h: u64| {
            let (s, e, m) = ((h >> 15) & 1, (h >> 10) & 31, h & 1023);
            let v =
                if e == 0 { m as f64 * 2f64.powi(-24) } else { (1.0 + m as f64 / 1024.0) * 2f64.powi(e as i32 - 15) };
            if s == 1 { -v } else { v }
        };
        // A float of `width` bits: sign, exponent, `mbits` mantissa bits.
        let small = |x: u64, width: u32, mbits: u32, bias: i32| {
            let mag = x & ((1 << (width - 1)) - 1);
            let (s, e, m) = ((x >> (width - 1)) & 1, mag >> mbits, x & ((1 << mbits) - 1));
            let scale = (1u64 << mbits) as f64;
            let v = if e == 0 {
                m as f64 / scale * 2f64.powi(1 - bias)
            } else {
                (1.0 + m as f64 / scale) * 2f64.powi(e as i32 - bias)
            };
            if s == 1 { -v } else { v }
        };
        match self {
            El::F32 => f32::from_bits(bits as u32) as f64,
            El::F16 => f16(bits & 0xffff),
            El::Bf16 => f32::from_bits((bits as u32) << 16) as f64,
            El::I8 => bits as u8 as i8 as f64,
            El::F64 => f64::from_bits(bits),
            El::Fp8 => small(bits & 0xff, 8, 3, 7),
            El::Bf8 => small(bits & 0xff, 8, 2, 15),
            El::Fp6 => small(bits & 0x3f, 6, 3, 1),
            El::Bf6 => small(bits & 0x3f, 6, 2, 3),
            El::Fp4 => small(bits & 0xf, 4, 1, 1),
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
            El::F64 => (v as f64).to_bits(),
            // Any finite 8-bit float: E4M3 0x7f / 0xff and E5M2 0x7c.. are not.
            El::Fp8 => [0x38, 0xb8, 0x40, 0x3c, 0x00, 0x30, 0xc4, 0x34, 0x08][(r % 9) as usize],
            El::Bf8 => [0x3c, 0xbc, 0x40, 0x38, 0x00, 0x34, 0xc2, 0x3a, 0x04][(r % 9) as usize],
            // Every value of the 6- and 4-bit formats is finite: any bits.
            El::Fp6 | El::Bf6 => (r & 0x3f) as u64,
            El::Fp4 => (r & 0xf) as u64,
        }
    }
}

fn half(f: f32) -> u16 {
    if f == 0.0 {
        return 0;
    }
    let b = f.to_bits();
    let (s, e, m) = ((b >> 16) & 0x8000, ((b >> 23) & 0xff) as i32 - 112, (b >> 13) & 0x3ff);
    (s | (e as u32) << 10 | m) as u16
}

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
    fn of(kernel: &str) -> Shape {
        let rest = kernel.strip_prefix("mfma_").unwrap().trim_end_matches("_mods");
        let p: Vec<&str> = rest.split('_').collect();
        let out = match p[0] {
            "i32" => El::I8,
            o => El::parse(o),
        };
        let d: Vec<usize> = p[1].split('x').map(|x| x.parse().unwrap()).collect();
        let (blocks, ty) = match p[2].strip_suffix('b').and_then(|b| b.parse().ok()) {
            Some(b) => (b, &p[3..]),
            None => (1, &p[2..]),
        };
        let (a, b) = (El::parse(ty[0]), El::parse(ty.get(1).copied().unwrap_or(ty[0])));
        Shape { m: d[0], n: d[1], k: d[2], blocks, a, b, out }
    }
    /// (lane, element) of A[i][k] (outer m) or B[k][j] (outer n, i = j) of block b.
    fn input(&self, outer: usize, i: usize, k: usize, b: usize) -> (usize, usize) {
        let per_lane = self.k / (64 / (outer * self.blocks));
        (b * outer + k / per_lane * outer * self.blocks + i, k % per_lane)
    }
    /// As `input`, of a dense MFMA's `elem`: a lane holding 256 bits (an `f8f6f4` MFMA's 8-bit floats) holds two
    /// 128-bit chunks, the lane groups' chunks in turn along k, as gfx950 reads them (its block scales tell the
    /// order; CK: "8-bit datatypes require a NumAccess of 2").
    fn input_of(&self, outer: usize, i: usize, k: usize, b: usize, elem: El) -> (usize, usize) {
        let groups = 64 / (outer * self.blocks);
        if self.k / groups * elem.bits() != 256 {
            return self.input(outer, i, k, b);
        }
        let chunk = 128 / elem.bits();
        let (c, g, j) = (k / (chunk * groups), k / chunk % groups, k % chunk);
        (b * outer + g * outer * self.blocks + i, c * chunk + j)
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
    /// Dwords of a lane's A, B and C.
    fn dwords(&self) -> (usize, usize, usize) {
        let a = self.m * self.k * self.blocks * self.a.bits() / 64 / 32;
        let b = self.n * self.k * self.blocks * self.b.bits() / 64 / 32;
        let c = self.m * self.n * self.blocks * self.out.bits().max(32) / 64 / 32;
        (a.max(1), b.max(1), c.max(1))
    }
}

/// Element `e` (of `bits` bits) of lane `lane`'s `per_lane` dwords in `regs`.
fn element(regs: &[u32], per_lane: usize, lane: usize, e: usize, bits: usize) -> u64 {
    let bit = lane * per_lane * 32 + e * bits;
    let word = |w: usize| regs.get(w).copied().unwrap_or(0) as u64;
    // 64-bit elements and 6-bit ones that cross a register take the next.
    let x = word(bit / 32) | word(bit / 32 + 1) << 32;
    (x >> (bit % 32)) & if bits == 64 { u64::MAX } else { (1 << bits) - 1 }
}

fn random(n: usize, seed: u32) -> Vec<u32> {
    let mut x = seed.wrapping_mul(2654435761) | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        })
        .collect()
}

/// Fills `n` lane registers with elements of `el` drawn from `seed`.
fn fill(n: usize, el: El, seed: u32) -> Vec<u32> {
    let per = 32 / el.bits().min(32);
    let r = random(n * per, seed);
    let mut out = vec![0u32; n];
    if el.bits() == 6 {
        // Packed across registers: element e at bit 6e of the lane's registers (whole lanes of 16 elements per
        // 3 registers).
        let mut bits = vec![0u64; n.div_ceil(2) + 1];
        for e in 0..n * 32 / 6 {
            let (b, v) = (e * 6, el.sample(r[e % r.len()] ^ e as u32));
            bits[b / 64] |= v << (b % 64);
            if b % 64 > 58 {
                bits[b / 64 + 1] |= v >> (64 - b % 64);
            }
        }
        for (w, o) in out.iter_mut().enumerate() {
            *o = (bits[w / 2] >> (32 * (w % 2))) as u32;
        }
    } else if el.bits() == 64 {
        for (w, pair) in out.chunks_mut(2).enumerate() {
            let v = el.sample(r[w]);
            (pair[0], pair[1]) = (v as u32, (v >> 32) as u32);
        }
    } else {
        for (w, o) in out.iter_mut().enumerate() {
            for p in 0..per {
                *o |= (el.sample(r[w * per + p]) as u32) << (p * el.bits());
            }
        }
    }
    out
}

/// Runs kernel `name` (cbsz, abid, blgp as compiled in) and checks every element of D.
fn check(name: &str, (cbsz, abid, blgp): (usize, usize, usize)) {
    let s = Shape::of(name);
    let (na, nb, nc) = s.dwords();
    let ty_c = if s.out == El::I8 { El::I8 } else { s.out };
    let (a, b) = (fill(64 * na, s.a, 1), fill(64 * nb, s.b, 2));
    let c: Vec<u32> = match ty_c {
        El::F64 => fill(64 * nc, El::F64, 3),
        El::I8 => random(64 * nc, 3).iter().map(|x| (*x as i32 % 1000) as u32).collect(),
        _ => fill(64 * nc, El::F32, 3),
    };
    let f = function_in(MATRIX, name);
    let mut input = a.clone();
    input.extend(&c);
    let (mut po, mut pa, mut pb) = (upload(&vec![0xDEADu32; 64 * nc]), upload(&input), upload(&b));
    let mut n = 0i32;
    run(f, [1, 1, 1], [64, 1, 1], &mut [arg(&mut po), arg(&mut pa), arg(&mut pb), arg(&mut n)]);
    let got: Vec<u32> = download(po, 64 * nc);
    let blgp_lane = |l: usize| match blgp {
        3 => (l + 16) % 64,
        0 => l,
        _ => unimplemented!(),
    };
    let out_bits = s.out.bits().max(32);
    for blk in 0..s.blocks {
        let ablk = blk / (1 << cbsz) * (1 << cbsz) + abid;
        for i in 0..s.m {
            for j in 0..s.n {
                let (lane, e) = s.output(i, j, blk);
                let mut want = match ty_c {
                    El::F64 => El::F64.value(element(&c, nc, lane, e, 64)),
                    El::I8 => element(&c, nc, lane, e, 32) as u32 as i32 as f64,
                    _ => El::F32.value(element(&c, nc, lane, e, 32)),
                };
                for k in 0..s.k {
                    let (la, ea) = s.input_of(s.m, i, k, ablk, s.a);
                    let (lb, eb) = s.input_of(s.n, j, k, blk, s.b);
                    let x = s.a.value(element(&a, na, la, ea, s.a.bits()));
                    let y = s.b.value(element(&b, nb, blgp_lane(lb), eb, s.b.bits()));
                    want += x * y;
                }
                let g = element(&got, nc, lane, e, out_bits);
                let g = match s.out {
                    El::F64 => f64::from_bits(g),
                    El::I8 => g as u32 as i32 as f64,
                    _ => f32::from_bits(g as u32) as f64,
                };
                let narrow = matches!(s.a, El::Fp8 | El::Bf8 | El::Fp6 | El::Bf6 | El::Fp4);
                let tol = if narrow { want.abs() * 1e-6 } else { 0.0 };
                assert!((g - want).abs() <= tol, "{name}: D[{i}][{j}] of block {blk} = {g}, not {want}");
            }
        }
    }
}

macro_rules! mfma_tests {
    ($($test:ident: $kernel:literal $(, $mods:expr)?;)*) => {
        $(
            #[test]
            fn $test() {
                if !have_device() {
                    return;
                }
                #[allow(unused_mut, unused_assignments)]
                let mut mods = (0, 0, 0);
                $(mods = $mods;)?
                check($kernel, mods);
            }
        )*
    };
}

mfma_tests! {
    f32_32x32x1_2b: "mfma_f32_32x32x1_2b_f32";
    f32_16x16x1_4b: "mfma_f32_16x16x1_4b_f32";
    f32_4x4x1_16b: "mfma_f32_4x4x1_16b_f32";
    f32_32x32x2: "mfma_f32_32x32x2_f32";
    f32_16x16x4: "mfma_f32_16x16x4_f32";
    f16_32x32x4_2b: "mfma_f32_32x32x4_2b_f16";
    f16_16x16x4_4b: "mfma_f32_16x16x4_4b_f16";
    f16_4x4x4_16b: "mfma_f32_4x4x4_16b_f16";
    f16_32x32x8: "mfma_f32_32x32x8_f16";
    f16_16x16x16: "mfma_f32_16x16x16_f16";
    bf16_32x32x8: "mfma_f32_32x32x8_bf16";
    bf16_16x16x16: "mfma_f32_16x16x16_bf16";
    f16_16x16x32: "mfma_f32_16x16x32_f16";
    f16_32x32x16: "mfma_f32_32x32x16_f16";
    bf16_16x16x32: "mfma_f32_16x16x32_bf16";
    bf16_32x32x16: "mfma_f32_32x32x16_bf16";
    i8_32x32x16: "mfma_i32_32x32x16_i8";
    i8_16x16x32: "mfma_i32_16x16x32_i8";
    i8_16x16x64: "mfma_i32_16x16x64_i8";
    f64_16x16x4: "mfma_f64_16x16x4_f64";
    f64_4x4x4_4b: "mfma_f64_4x4x4_4b_f64";
    fp8_16x16x32: "mfma_f32_16x16x32_fp8_fp8";
    bf8_fp8_32x32x16: "mfma_f32_32x32x16_bf8_fp8";
    f8f6f4_fp8_16x16x128: "mfma_f32_16x16x128_fp8_fp8";
    f8f6f4_bf8_fp6_32x32x64: "mfma_f32_32x32x64_bf8_fp6";
    f8f6f4_bf6_fp4_16x16x128: "mfma_f32_16x16x128_bf6_fp4";
    f8f6f4_fp4_32x32x64: "mfma_f32_32x32x64_fp4_fp4";
    f16_with_block_broadcast_and_lane_rotation: "mfma_f32_16x16x4_4b_f16_mods", (1, 1, 3);
}

/// Runs the sparse MFMA kernel `name` (ABID `abid`, CBSZ 0) and checks every element of D: A holds two of each four
/// elements along k, in the layout of the dense MFMA of half the k; the index register says where each sits in its
/// four (two bits per element of A, from bit (bits per lane) x ABID).
fn check_sparse(name: &str, abid: usize) {
    let s = Shape::of(&name.replacen("smfmac_", "mfma_", 1));
    let packed = Shape { k: s.k / 2, ..Shape::of(&name.replacen("smfmac_", "mfma_", 1)) };
    let (na, _, nc) = packed.dwords();
    let (_, nb, _) = s.dwords();
    let a = fill(64 * na, s.a, 1);
    let mut b = fill(64 * nb, s.b, 2);
    // Index pairs of distinct places, the first below the second, as compressed 4:2 data has.
    const PAIRS: [u32; 6] = [0b0100, 0b1000, 0b1100, 0b1001, 0b1101, 0b1110];
    let idx: Vec<u32> = random(64 * 8, 4)
        .chunks(8)
        .map(|r| r.iter().enumerate().fold(0, |w, (q, x)| w | PAIRS[(*x % 6) as usize] << (4 * q)))
        .collect();
    b.extend(&idx);
    let c: Vec<u32> = match s.out {
        El::I8 => random(64 * nc, 3).iter().map(|x| (*x as i32 % 1000) as u32).collect(),
        _ => fill(64 * nc, El::F32, 3),
    };
    let f = function_in(MATRIX, name);
    let mut input = a.clone();
    input.extend(&c);
    let (mut po, mut pa, mut pb) = (upload(&vec![0xDEADu32; 64 * nc]), upload(&input), upload(&b));
    let mut n = 0i32;
    run(f, [1, 1, 1], [64, 1, 1], &mut [arg(&mut po), arg(&mut pa), arg(&mut pb), arg(&mut n)]);
    let got: Vec<u32> = download(po, 64 * nc);
    let set = 2 * (packed.k / (64 / s.m)) * abid;
    for i in 0..s.m {
        for j in 0..s.n {
            let (lane, e) = s.output(i, j, 0);
            let mut want = match s.out {
                El::I8 => element(&c, nc, lane, e, 32) as u32 as i32 as f64,
                _ => El::F32.value(element(&c, nc, lane, e, 32)),
            };
            for kc in 0..packed.k {
                let (la, ea) = packed.input(s.m, i, kc, 0);
                let x = s.a.value(element(&a, na, la, ea, s.a.bits()));
                let place = (idx[la] >> (set + 2 * ea)) as usize & 3;
                let (lb, eb) = s.input(s.n, j, kc / 2 * 4 + place, 0);
                want += x * s.b.value(element(&b, nb, lb, eb, s.b.bits()));
            }
            let g = element(&got, nc, lane, e, 32);
            let g = if s.out == El::I8 { g as u32 as i32 as f64 } else { f32::from_bits(g as u32) as f64 };
            let tol = if s.a == El::Fp8 { want.abs() * 1e-6 } else { 0.0 };
            assert!((g - want).abs() <= tol, "{name}: D[{i}][{j}] = {g}, not {want}");
        }
    }
}

macro_rules! smfmac_tests {
    ($($test:ident: $kernel:literal, $abid:expr;)*) => {
        $(
            #[test]
            fn $test() {
                if have_device() {
                    check_sparse($kernel, $abid);
                }
            }
        )*
    };
}

smfmac_tests! {
    sparse_f16_16x16x32: "smfmac_f32_16x16x32_f16", 1;
    sparse_bf16_32x32x16: "smfmac_f32_32x32x16_bf16", 0;
    sparse_i8_16x16x64: "smfmac_i32_16x16x64_i8", 1;
    sparse_f16_16x16x64: "smfmac_f32_16x16x64_f16", 0;
    sparse_fp8_16x16x128: "smfmac_f32_16x16x128_fp8_fp8", 0;
}

/// Two dependent MFMAs: D = A B + (A B + C).
#[test]
fn chained_mfmas() {
    if !have_device() {
        return;
    }
    let s = Shape::of("mfma_f32_16x16x16_f16");
    let (a, b, c) = (fill(128, El::F16, 1), fill(128, El::F16, 2), fill(256, El::F32, 3));
    let f = function_in(MATRIX, "mfma_chain");
    let mut input = a.clone();
    input.extend(&c);
    let (mut po, mut pa, mut pb) = (upload(&vec![0u32; 256]), upload(&input), upload(&b));
    let mut n = 0i32;
    run(f, [1, 1, 1], [64, 1, 1], &mut [arg(&mut po), arg(&mut pa), arg(&mut pb), arg(&mut n)]);
    let got: Vec<u32> = download(po, 256);
    for i in 0..16 {
        for j in 0..16 {
            let (lane, e) = s.output(i, j, 0);
            let p: f64 = (0..16)
                .map(|k| {
                    let ((la, ea), (lb, eb)) = (s.input(16, i, k, 0), s.input(16, j, k, 0));
                    El::F16.value(element(&a, 2, la, ea, 16)) * El::F16.value(element(&b, 2, lb, eb, 16))
                })
                .sum();
            let want = El::F32.value(element(&c, 4, lane, e, 32)) + 2.0 * p;
            assert_eq!(f32::from_bits(got[lane * 4 + e]) as f64, want, "D[{i}][{j}]");
        }
    }
}

/// Buffer loads of every size, some past the buffer's range (n dwords of a larger allocation), and stores, some
/// past it.
#[test]
fn buffer_loads_and_stores() {
    if !have_device() {
        return;
    }
    let a = random(300, 7);
    let n = 60usize;
    let f = function_in(MATRIX, "buffer_loads");
    let (mut po, mut pa, mut pb) = (upload(&vec![0xDEADu32; 1024]), upload(&a), upload(&[0u32]));
    let mut ni = n as i32;
    run(f, [1, 1, 1], [64, 1, 1], &mut [arg(&mut po), arg(&mut pa), arg(&mut pb), arg(&mut ni)]);
    let got: Vec<u32> = download(po, 1024);
    let bytes: Vec<u8> = a.iter().flat_map(|w| w.to_le_bytes()).collect();
    let in_range = |off: usize, size: usize| off + size <= 4 * n;
    for l in 0..64 {
        assert_eq!(got[l], if in_range(4 * l, 4) { a[l] } else { 0 }, "dword, lane {l}");
        for c in 0..2 {
            // soffset 4 moves the address and counts in the range, as Tensile's GEMMs need.
            let want = if in_range(4 + 8 * l + 4 * c, 4) { a[1 + 2 * l + c] } else { 0 };
            assert_eq!(got[64 + 2 * l + c], want, "dwordx2, lane {l}.{c}");
        }
        for c in 0..4 {
            let want = if in_range(16 * l + 4 * c, 4) { a[4 * l + c] } else { 0 };
            assert_eq!(got[192 + 4 * l + c], want, "dwordx4, lane {l}.{c}");
        }
        let s = u16::from_le_bytes([bytes[2 * l + 1], bytes[2 * l + 2]]) as u32;
        assert_eq!(got[448 + l], s, "unaligned ushort, lane {l}");
        assert_eq!(got[512 + l], bytes[3 * l] as u32, "ubyte, lane {l}");
    }
    let out: Vec<u8> = got.iter().flat_map(|w| w.to_le_bytes()).collect();
    for l in 0..64 {
        assert_eq!(out[2560 + l], l as u8 + 1, "byte store, lane {l}");
        assert_eq!(u16::from_le_bytes([out[2624 + 2 * l], out[2625 + 2 * l]]), 3 * l as u16, "short store, lane {l}");
        assert_eq!(got[688 + l], if l % 2 == 0 { 0x77 } else { 0xDEAD }, "store out of range, lane {l}");
    }
}

#[test]
fn buffer_atomic_adds() {
    if !have_device() {
        return;
    }
    let a: Vec<u32> = (0..64).map(|l| ((l % 7) as f32 - 2.0).to_bits()).collect();
    let f = function_in(MATRIX, "buffer_atomics");
    let (mut po, mut pa, mut pb) = (upload(&[0u32; 16]), upload(&a), upload(&[0u32]));
    let mut n = 64i32;
    run(f, [1, 1, 1], [64, 1, 1], &mut [arg(&mut po), arg(&mut pa), arg(&mut pb), arg(&mut n)]);
    let got: Vec<u32> = download(po, 16);
    for q in 0..4 {
        let want: f32 = (q..64).step_by(4).map(|l| f32::from_bits(a[l])).sum();
        assert_eq!(f32::from_bits(got[q]), want, "float sum {q}");
        assert_eq!(got[4 + q], 16, "count {q}");
    }
}

#[test]
fn integer_dot_products() {
    if !have_device() {
        return;
    }
    let n = 1000usize;
    let (a, mut b) = (random(n, 11), random(n, 12));
    b[0] = 0x7f7f7f7f;
    let mut a = a;
    a[0] = 0x7f7f7f7f;
    let f = function_in(MATRIX, "dots");
    let (mut po, mut pa, mut pb) = (upload(&vec![0u32; 4 * n]), upload(&a), upload(&b));
    let mut ni = n as i32;
    run(f, [4, 1, 1], [256, 1, 1], &mut [arg(&mut po), arg(&mut pa), arg(&mut pb), arg(&mut ni)]);
    let got: Vec<u32> = download(po, 4 * n);
    let bytes = |x: u32| x.to_le_bytes();
    for i in 0..n {
        let (x, y) = (bytes(a[i]), bytes(b[i]));
        let s: i64 = (0..4).map(|k| x[k] as i8 as i64 * y[k] as i8 as i64).sum();
        let u: u64 = (0..4).map(|k| x[k] as u64 * y[k] as u64).sum();
        assert_eq!(got[4 * i] as i32, (s + i as i64) as i32, "sdot4 {i}");
        assert_eq!(got[4 * i + 1], (u + 7) as u32, "udot4 {i}");
        let clamped = (s - i as i64).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        assert_eq!(got[4 * i + 2] as i32, clamped, "sdot4 clamp {i}");
        assert_eq!(got[4 * i + 3] as i32, (s + i as i64) as i32, "dot4c {i}");
    }
}

/// Runs one wave of `name` on `a`, `b` (n = `a`'s length) and returns `out_len` dwords, `out` starting as 0xDEAD.
fn run_wave(name: &str, a: &[u32], b: &[u32], out_len: usize) -> Vec<u32> {
    let f = function_in(MATRIX, name);
    let (mut po, mut pa, mut pb) = (upload(&vec![0xDEADu32; out_len]), upload(a), upload(b));
    let mut ni = a.len() as i32;
    run(f, [1, 1, 1], [64, 1, 1], &mut [arg(&mut po), arg(&mut pa), arg(&mut pb), arg(&mut ni)]);
    download(po, out_len)
}

#[test]
fn lane_swaps() {
    if !have_device() {
        return;
    }
    let (a, b) = (random(64, 21), random(64, 22));
    let got = run_wave("lane_swaps", &a, &b, 256);
    for l in 0..64 {
        // 32-swap: lanes 32-63 of x trade with lanes 0-31 of y.
        let (x, y) = if l >= 32 { (b[l - 32], b[l]) } else { (a[l], a[l + 32]) };
        assert_eq!((got[l], got[64 + l]), (x, y), "permlane32 swap, lane {l}");
        // 16-swap: lanes 16-31 of each 32 of x trade with lanes 0-15 of y.
        let (p, q) = if l % 32 >= 16 { (b[l - 16], b[l]) } else { (a[l], a[l + 16]) };
        assert_eq!((got[128 + l], got[192 + l]), (p, q), "permlane16 swap, lane {l}");
    }
}

#[test]
fn transpose_reads() {
    if !have_device() {
        return;
    }
    let a = random(128, 23);
    let got = run_wave("transpose_reads", &a, &[0], 256);
    // Lane `src`'s 8 bytes are a[2 src], a[2 src + 1]; element e of w bits of them.
    let elem = |src: usize, e: usize, w: usize| {
        ((a[2 * src] as u64 | (a[2 * src + 1] as u64) << 32) >> (e * w)) & ((1 << w) - 1)
    };
    for l in 0..64 {
        let mine = got[2 * l] as u64 | (got[2 * l + 1] as u64) << 32;
        for k in 0..4 {
            let want = elem(l / 16 * 16 + 4 * k + l % 16 / 4, l % 4, 16);
            assert_eq!(mine >> (16 * k) & 0xFFFF, want, "tr_b16, lane {l} element {k}");
        }
        let mine = got[128 + 2 * l] as u64 | (got[128 + 2 * l + 1] as u64) << 32;
        for k in 0..8 {
            let want = elem(l / 16 * 16 + 2 * k + l % 16 / 8, l % 8, 8);
            assert_eq!(mine >> (8 * k) & 0xFF, want, "tr_b8, lane {l} element {k}");
        }
    }
}

#[test]
fn bf16_pairs() {
    if !have_device() {
        return;
    }
    let mut a: Vec<u32> = random(64, 24).iter().map(|x| (x % 2_000_000) as f32 / 7.0).map(f32::to_bits).collect();
    let b: Vec<u32> = random(64, 25).iter().map(|x| -((x % 3_000_000) as f32) / 13.0).map(f32::to_bits).collect();
    // Exact ties round to even.
    a[0] = 0x3f80_8000;
    a[1] = 0x3f81_8000;
    let got = run_wave("bf16_pairs", &a, &b, 64);
    let bf16 = |x: u32| ((x + 0x7FFF + (x >> 16 & 1)) >> 16) & 0xFFFF;
    for i in 0..64 {
        assert_eq!(got[i], bf16(a[i]) | bf16(b[i]) << 16, "pair {i}");
    }
}

#[test]
fn lds_past_the_allocation() {
    if !have_device() {
        return;
    }
    let a = random(64, 26);
    let got = run_wave("lds_bounds", &a, &[0], 64);
    for l in 0..64 {
        assert_eq!(got[l], if l % 2 == 1 { 0 } else { a[l] }, "lane {l}");
    }
}

#[test]
fn subroutine_calls() {
    if !have_device() {
        return;
    }
    let a = random(64, 27);
    let got = run_wave("subroutine_calls", &a, &[0], 64);
    for l in 0..64 {
        assert_eq!(got[l], a[l].wrapping_add(10), "lane {l}");
    }
}

#[test]
fn disabled_buffers() {
    if !have_device() {
        return;
    }
    let a = random(64, 28);
    let got = run_wave("buffer_disabled", &a, &[0], 128);
    assert_eq!(&got[..64], &[0u32; 64][..], "loads");
    assert_eq!(&got[64..], &[0xDEADu32; 64][..], "stores");
}

#[test]
fn large_argument_blocks() {
    if !have_device() {
        return;
    }
    let mut big: Vec<u32> = random(1200, 29);
    let f = function_in(MATRIX, "large_arguments");
    let mut po = upload(&vec![0u32; 64]);
    run(f, [1, 1, 1], [64, 1, 1], &mut [arg(&mut po), big.as_mut_ptr() as *mut std::ffi::c_void]);
    let got: Vec<u32> = download(po, 64);
    for l in 0..64 {
        assert_eq!(got[l], big[l * 17], "lane {l}");
    }
}
