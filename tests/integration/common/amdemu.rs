//! CPU emulations of rocSPARSE 7.2.4's kernels need its arithmetic: the compute types (float, double, its complex
//! types, int32_t, _Float16) with each operation rounded as gfx950 rounds it (complex products and fused
//! multiply-adds as rocsparse_complex_num computes them), the 64-lane wavefront and block reductions its kernels make,
//! and values of every rocsparse_datatype encoded, decoded and stored as its kernels store them. Included with
//! `#[path = "common/amdemu.rs"]`.
#![allow(dead_code)]

use std::fmt::Debug;

/// A complex number as rocsparse_complex_num lays it out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cx<R> {
    pub re: R,
    pub im: R,
}

/// A compute type of rocSPARSE's kernels, with its arithmetic operation by operation.
pub trait Am: Copy + Debug + PartialEq + 'static {
    /// rocsparse_datatype of the type.
    const DT: u32;
    fn add(self, o: Self) -> Self;
    fn sub(self, o: Self) -> Self;
    fn mul(self, o: Self) -> Self;
    /// rocsparse::fma(self, b, c): one rounding for real types; for complex ones
    /// (fma(-p.y, q.y, fma(p.x, q.x, r.x)), fma(p.x, q.y, fma(p.y, q.x, r.y))).
    fn fma(self, b: Self, c: Self) -> Self;
    fn conj(self) -> Self;
    /// From a (re, im) pair, as static_cast<T> would make it (the imaginary part dropped for a real type).
    fn of(v: [f64; 2]) -> Self;
    fn c2(self) -> [f64; 2];
    /// Bitwise equality (the comparison of results with an emulation).
    fn same(self, o: Self) -> bool;
    fn zero() -> Self {
        Self::of([0.0, 0.0])
    }
    fn one() -> Self {
        Self::of([1.0, 0.0])
    }
    fn is_zero(self) -> bool {
        self.c2() == [0.0, 0.0]
    }
    fn conj_if(self, c: bool) -> Self {
        if c { self.conj() } else { self }
    }
}

impl Am for f32 {
    const DT: u32 = 151;
    fn add(self, o: Self) -> Self {
        self + o
    }
    fn sub(self, o: Self) -> Self {
        self - o
    }
    fn mul(self, o: Self) -> Self {
        self * o
    }
    fn fma(self, b: Self, c: Self) -> Self {
        self.mul_add(b, c)
    }
    fn conj(self) -> Self {
        self
    }
    fn of(v: [f64; 2]) -> Self {
        v[0] as f32
    }
    fn c2(self) -> [f64; 2] {
        [self as f64, 0.0]
    }
    fn same(self, o: Self) -> bool {
        self.to_bits() == o.to_bits() || (self.is_nan() && o.is_nan())
    }
}

impl Am for f64 {
    const DT: u32 = 152;
    fn add(self, o: Self) -> Self {
        self + o
    }
    fn sub(self, o: Self) -> Self {
        self - o
    }
    fn mul(self, o: Self) -> Self {
        self * o
    }
    fn fma(self, b: Self, c: Self) -> Self {
        self.mul_add(b, c)
    }
    fn conj(self) -> Self {
        self
    }
    fn of(v: [f64; 2]) -> Self {
        v[0]
    }
    fn c2(self) -> [f64; 2] {
        [self, 0.0]
    }
    fn same(self, o: Self) -> bool {
        self.to_bits() == o.to_bits() || (self.is_nan() && o.is_nan())
    }
}

impl Am for i32 {
    const DT: u32 = 162;
    fn add(self, o: Self) -> Self {
        self.wrapping_add(o)
    }
    fn sub(self, o: Self) -> Self {
        self.wrapping_sub(o)
    }
    fn mul(self, o: Self) -> Self {
        self.wrapping_mul(o)
    }
    fn fma(self, b: Self, c: Self) -> Self {
        self.wrapping_mul(b).wrapping_add(c)
    }
    fn conj(self) -> Self {
        self
    }
    fn of(v: [f64; 2]) -> Self {
        v[0] as i32
    }
    fn c2(self) -> [f64; 2] {
        [self as f64, 0.0]
    }
    fn same(self, o: Self) -> bool {
        self == o
    }
}

macro_rules! complex {
    ($r:ty, $dt:expr) => {
        impl Am for Cx<$r> {
            const DT: u32 = $dt;
            fn add(self, o: Self) -> Self {
                Cx { re: self.re + o.re, im: self.im + o.im }
            }
            fn sub(self, o: Self) -> Self {
                Cx { re: self.re - o.re, im: self.im - o.im }
            }
            // operator*=: real = fma(x, rx, -y * ry), imag = fma(y, rx, x * ry).
            fn mul(self, o: Self) -> Self {
                Cx { re: self.re.mul_add(o.re, -self.im * o.im), im: self.im.mul_add(o.re, self.re * o.im) }
            }
            fn fma(self, q: Self, r: Self) -> Self {
                Cx {
                    re: (-self.im).mul_add(q.im, self.re.mul_add(q.re, r.re)),
                    im: self.re.mul_add(q.im, self.im.mul_add(q.re, r.im)),
                }
            }
            fn conj(self) -> Self {
                Cx { re: self.re, im: -self.im }
            }
            fn of(v: [f64; 2]) -> Self {
                Cx { re: v[0] as $r, im: v[1] as $r }
            }
            fn c2(self) -> [f64; 2] {
                [self.re as f64, self.im as f64]
            }
            fn same(self, o: Self) -> bool {
                self.re.same(o.re) && self.im.same(o.im)
            }
        }
    };
}
complex!(f32, 154);
complex!(f64, 155);

pub type C32 = Cx<f32>;
pub type C64 = Cx<f64>;

/// IEEE half precision, as _Float16, held as its bits; arithmetic rounds each result to half precision (exact
/// through f64: the product and sum of two halves are exact in double precision, a fused multiply-add too).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct F16(pub u16);

impl F16 {
    pub fn from_f64(v: f64) -> Self {
        F16(f64_to_f16(v))
    }
    pub fn to_f64(self) -> f64 {
        f16_to_f64(self.0)
    }
}

impl Am for F16 {
    const DT: u32 = 150;
    fn add(self, o: Self) -> Self {
        F16::from_f64(self.to_f64() + o.to_f64())
    }
    fn sub(self, o: Self) -> Self {
        F16::from_f64(self.to_f64() - o.to_f64())
    }
    fn mul(self, o: Self) -> Self {
        F16::from_f64(self.to_f64() * o.to_f64())
    }
    fn fma(self, b: Self, c: Self) -> Self {
        F16::from_f64(self.to_f64().mul_add(b.to_f64(), c.to_f64()))
    }
    fn conj(self) -> Self {
        self
    }
    fn of(v: [f64; 2]) -> Self {
        F16::from_f64(v[0])
    }
    fn c2(self) -> [f64; 2] {
        [self.to_f64(), 0.0]
    }
    fn same(self, o: Self) -> bool {
        self.0 == o.0
    }
}

/// A half's value.
pub fn f16_to_f64(h: u16) -> f64 {
    let (s, e, m) = ((h >> 15) as i32, ((h >> 10) & 0x1f) as i32, (h & 0x3ff) as f64);
    let v = match e {
        0 => m * 2f64.powi(-24),
        31 => {
            if m == 0.0 {
                f64::INFINITY
            } else {
                f64::NAN
            }
        }
        _ => (1.0 + m / 1024.0) * 2f64.powi(e - 15),
    };
    if s == 1 { -v } else { v }
}

/// The half nearest `v` (ties to even). Rounding a double that is the exact result of a half operation once is
/// the operation's correctly rounded result.
pub fn f64_to_f16(v: f64) -> u16 {
    if v.is_nan() {
        return 0x7e00;
    }
    let sign = if v.is_sign_negative() { 0x8000u16 } else { 0 };
    let a = v.abs();
    if a == 0.0 {
        return sign;
    }
    if a.is_infinite() {
        return sign | 0x7c00;
    }
    let exp = (((a.to_bits() >> 52) & 0x7ff) as i32 - 1023).max(-14);
    // a in units of the half's last place at exponent `exp` (an exact scaling), rounded to nearest even.
    let scaled = a * 2f64.powi(10 - exp);
    let fl = scaled.floor();
    let mut r = match (scaled - fl).partial_cmp(&0.5).unwrap() {
        std::cmp::Ordering::Less => fl,
        std::cmp::Ordering::Greater => fl + 1.0,
        std::cmp::Ordering::Equal => fl + (fl % 2.0),
    } as u32;
    let mut e = exp;
    if r >= 2048 {
        r /= 2;
        e += 1;
    }
    if e > 15 {
        return sign | 0x7c00;
    }
    if r < 1024 {
        // Subnormal (e is -14).
        return sign | r as u16;
    }
    sign | (((e + 15) as u16) << 10) | (r as u16 - 1024)
}

/// float to half, rounded to nearest even (static_cast<_Float16>(float)).
pub fn f32_to_f16(v: f32) -> u16 {
    f64_to_f16(v as f64)
}

/// rocsparse_bfloat16's operator=(float): the upper 16 bits.
pub fn bf16_assign(f: f32) -> u16 {
    (f.to_bits() >> 16) as u16
}

/// rocsparse_bfloat16(float): rounded to nearest even, NaNs kept.
pub fn bf16_cast(f: f32) -> u16 {
    let mut u = f.to_bits();
    if !u & 0x7f80_0000 != 0 {
        u = u.wrapping_add(0x7fff + ((u >> 16) & 1));
    } else if u & 0xffff != 0 {
        u |= 0x10000;
    }
    (u >> 16) as u16
}

pub fn bf16_to_f32(b: u16) -> f32 {
    f32::from_bits((b as u32) << 16)
}

/// rocsparse_datatype values.
pub mod dt {
    pub const F16: u32 = 150;
    pub const F32: u32 = 151;
    pub const F64: u32 = 152;
    pub const C32: u32 = 154;
    pub const C64: u32 = 155;
    pub const I8: u32 = 160;
    pub const U8: u32 = 161;
    pub const I32: u32 = 162;
    pub const U32: u32 = 163;
    pub const BF16: u32 = 168;
}

/// Bytes of a value of data type `t`.
pub fn dsize(t: u32) -> usize {
    match t {
        dt::F16 | dt::BF16 => 2,
        dt::F32 | dt::I32 | dt::U32 => 4,
        dt::F64 | dt::C32 => 8,
        dt::C64 => 16,
        _ => 1,
    }
}

/// Encodes (re, im) pairs as data type `t` (exact for values the type holds; halves and bfloat16s rounded to
/// nearest even).
pub fn enc(t: u32, v: &[[f64; 2]]) -> Vec<u8> {
    let mut b = Vec::with_capacity(v.len() * dsize(t));
    for x in v {
        match t {
            dt::F16 => b.extend(f64_to_f16(x[0]).to_le_bytes()),
            dt::BF16 => b.extend(bf16_cast(x[0] as f32).to_le_bytes()),
            dt::F32 => b.extend((x[0] as f32).to_le_bytes()),
            dt::F64 => b.extend(x[0].to_le_bytes()),
            dt::C32 => {
                b.extend((x[0] as f32).to_le_bytes());
                b.extend((x[1] as f32).to_le_bytes());
            }
            dt::C64 => {
                b.extend(x[0].to_le_bytes());
                b.extend(x[1].to_le_bytes());
            }
            dt::I8 => b.push(x[0] as i8 as u8),
            dt::U8 => b.push(x[0] as u8),
            dt::I32 => b.extend((x[0] as i32).to_le_bytes()),
            dt::U32 => b.extend((x[0] as u32).to_le_bytes()),
            _ => panic!("data type {t}"),
        }
    }
    b
}

/// Decodes values of data type `t` to (re, im) pairs (exactly).
pub fn dec(t: u32, b: &[u8]) -> Vec<[f64; 2]> {
    b.chunks_exact(dsize(t))
        .map(|c| {
            let f = |i: usize| f32::from_le_bytes(c[i..i + 4].try_into().unwrap()) as f64;
            let d = |i: usize| f64::from_le_bytes(c[i..i + 8].try_into().unwrap());
            match t {
                dt::F16 => [f16_to_f64(u16::from_le_bytes([c[0], c[1]])), 0.0],
                dt::BF16 => [bf16_to_f32(u16::from_le_bytes([c[0], c[1]])) as f64, 0.0],
                dt::F32 => [f(0), 0.0],
                dt::F64 => [d(0), 0.0],
                dt::C32 => [f(0), f(4)],
                dt::C64 => [d(0), d(8)],
                dt::I8 => [c[0] as i8 as f64, 0.0],
                dt::U8 => [c[0] as f64, 0.0],
                dt::I32 => [i32::from_le_bytes(c[..4].try_into().unwrap()) as f64, 0.0],
                dt::U32 => [u32::from_le_bytes(c[..4].try_into().unwrap()) as f64, 0.0],
                _ => panic!("data type {t}"),
            }
        })
        .collect()
}

/// Values of data type `t` as compute type T (as rocsparse's kernels convert their operands: exactly here, every
/// allowed pair widening).
pub fn load<T: Am>(t: u32, b: &[u8]) -> Vec<T> {
    dec(t, b).into_iter().map(T::of).collect()
}

/// Stores T values as data type `t` the way `y[k] = v` does (`Y` of the precisions rocSPARSE allows: the same
/// type, a half rounded to nearest even, a bfloat16 truncated).
pub fn store<T: Am>(t: u32, v: &[T]) -> Vec<u8> {
    match t {
        dt::BF16 => v.iter().flat_map(|x| bf16_assign(x.c2()[0] as f32).to_le_bytes()).collect(),
        _ => enc(t, &v.iter().map(|x| x.c2()).collect::<Vec<_>>()),
    }
}

/// rocsparse::wfreduce_sum over `v` (a power-of-two count of lanes, up to 64): what lane `v.len() - 1` holds, the
/// balanced tree of pairwise sums of neighbouring lanes.
pub fn wf_sum<T: Am>(v: &[T]) -> T {
    assert!(v.len().is_power_of_two());
    let mut s = v.to_vec();
    while s.len() > 1 {
        s = s.chunks(2).map(|p| p[1].add(p[0])).collect();
    }
    s[0]
}

/// rocsparse::blockreduce_sum<BLOCKSIZE> over `data` (BLOCKSIZE entries): data[i] = data[i] + data[i + h] for
/// h = 512, 256, .., 1 (where i + h < BLOCKSIZE); returns data[0].
pub fn block_sum<T: Am>(data: &mut [T]) -> T {
    let bs = data.len();
    let mut h = 512;
    while h >= 1 {
        if bs > h {
            for i in 0..h.min(bs - h) {
                data[i] = data[i].add(data[i + h]);
            }
        }
        h /= 2;
    }
    data[0]
}

/// A deterministic generator of test values.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Uniform in [0, n).
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n.max(1)
    }
    /// A value of data type `t` with rounding to exercise: a random fraction in [-1, 1) for floating types (rounded
    /// to the type when stored), a small integer for integer types, both parts for complex types.
    pub fn value(&mut self, t: u32) -> [f64; 2] {
        let mut f = || self.unit() * 2.0 - 1.0;
        match t {
            dt::I8 | dt::I32 => [((f() * 8.0).round()), 0.0],
            dt::U8 | dt::U32 => [((f().abs() * 8.0).round()), 0.0],
            dt::C32 | dt::C64 => [f(), f()],
            _ => [f(), 0.0],
        }
    }
}
