//! A CPU discrete Fourier transform, the reference of the FFT tests (`#[path = "common/dft.rs"]`), and data of the
//! element formats the FFT libraries take.
#![allow(dead_code)]

/// A complex value, real part first.
pub type C = [f64; 2];

/// The unnormalized DFT of `batch` packed transforms of `lengths` (slowest first, row-major), with the exponent's
/// sign `sign` (-1 forward, 1 inverse), computed in f64 one dimension at a time.
pub fn dft(data: &[C], lengths: &[usize], batch: usize, sign: f64) -> Vec<C> {
    let total: usize = lengths.iter().product();
    let mut out = data[..total * batch].to_vec();
    for b in 0..batch {
        let x = &mut out[b * total..(b + 1) * total];
        let mut stride = total;
        for &n in lengths {
            stride /= n;
            let outer = total / (n * stride);
            for o in 0..outer {
                for s in 0..stride {
                    let base = o * n * stride + s;
                    let line: Vec<C> = (0..n).map(|k| x[base + k * stride]).collect();
                    for k in 0..n {
                        let mut acc = [0.0, 0.0];
                        for (j, v) in line.iter().enumerate() {
                            let a = sign * 2.0 * std::f64::consts::PI * ((j * k) % n) as f64 / n as f64;
                            let (c, s) = (a.cos(), a.sin());
                            acc[0] += v[0] * c - v[1] * s;
                            acc[1] += v[0] * s + v[1] * c;
                        }
                        x[base + k * stride] = acc;
                    }
                }
            }
        }
    }
    out
}

/// The Hermitian half (`n/2 + 1` of the last, fastest dimension) of the forward DFT of real data.
pub fn r2c(data: &[f64], lengths: &[usize], batch: usize) -> Vec<C> {
    let full = dft(&data.iter().map(|&v| [v, 0.0]).collect::<Vec<_>>(), lengths, batch, -1.0);
    let n = *lengths.last().unwrap();
    let h = n / 2 + 1;
    full.chunks(n).flat_map(|row| row[..h].to_vec()).collect()
}

/// `n` complex values from `values`.
pub fn complex(n: usize, seed: u32) -> Vec<C> {
    let v = values(2 * n, seed);
    v.chunks(2).map(|c| [c[0], c[1]]).collect()
}

/// `n` values in [-1, 1), the same on every run, multiples of 2^-10 (exact in half precision too).
pub fn values(n: usize, seed: u32) -> Vec<f64> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (s >> 21) as f64 / 1024.0 - 1.0
        })
        .collect()
}

/// The largest difference between `got` and `want`, relative to the largest magnitude of `want`.
pub fn error(got: &[C], want: &[C]) -> f64 {
    assert_eq!(got.len(), want.len());
    let scale = want.iter().map(|w| w[0].abs().max(w[1].abs())).fold(1e-30, f64::max);
    got.iter().zip(want).map(|(g, w)| (g[0] - w[0]).abs().max((g[1] - w[1]).abs())).fold(0.0, f64::max) / scale
}

/// `error` of real values.
pub fn error_real(got: &[f64], want: &[f64]) -> f64 {
    let c = |v: &[f64]| v.iter().map(|&x| [x, 0.0]).collect::<Vec<_>>();
    error(&c(got), &c(want))
}

/// A float the FFT libraries take: f64, f32 or IEEE half (stored as its bits).
pub trait Real: Copy + Default {
    const BYTES: usize;
    fn from_f64(v: f64) -> Self;
    fn to_f64(self) -> f64;
}

impl Real for f64 {
    const BYTES: usize = 8;
    fn from_f64(v: f64) -> Self {
        v
    }
    fn to_f64(self) -> f64 {
        self
    }
}

impl Real for f32 {
    const BYTES: usize = 4;
    fn from_f64(v: f64) -> Self {
        v as f32
    }
    fn to_f64(self) -> f64 {
        self as f64
    }
}

/// IEEE binary16 bits.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Half(pub u16);

impl Real for Half {
    const BYTES: usize = 2;
    fn from_f64(v: f64) -> Self {
        let f = v as f32;
        let bits = f.to_bits();
        let sign = ((bits >> 16) & 0x8000) as u16;
        let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
        let mant = bits & 0x7f_ffff;
        if f == 0.0 {
            return Half(sign);
        }
        if exp >= 31 {
            return Half(sign | 0x7c00);
        }
        if exp <= 0 {
            // Subnormal, rounded to nearest even.
            let m = (mant | 0x80_0000) as u64;
            let shift = (14 - exp) as u64;
            let half = 1u64 << (shift - 1);
            let mut r = m >> shift;
            let rem = m & ((1 << shift) - 1);
            if rem > half || (rem == half && r & 1 == 1) {
                r += 1;
            }
            return Half(sign | r as u16);
        }
        let mut r = ((exp as u32) << 10) | (mant >> 13);
        let rem = mant & 0x1fff;
        if rem > 0x1000 || (rem == 0x1000 && r & 1 == 1) {
            r += 1;
        }
        Half(sign | r as u16)
    }
    fn to_f64(self) -> f64 {
        let h = self.0 as u32;
        let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
        let exp = (h >> 10) & 0x1f;
        let mant = (h & 0x3ff) as f64;
        sign * match exp {
            0 => mant * 2f64.powi(-24),
            31 => f64::INFINITY,
            e => (1.0 + mant / 1024.0) * 2f64.powi(e as i32 - 15),
        }
    }
}

/// Complex values as interleaved floats of `T`.
pub fn interleave<T: Real>(data: &[C]) -> Vec<T> {
    data.iter().flat_map(|c| [T::from_f64(c[0]), T::from_f64(c[1])]).collect()
}

/// Interleaved floats of `T` as complex values.
pub fn deinterleave<T: Real>(data: &[T]) -> Vec<C> {
    data.chunks(2).map(|c| [c[0].to_f64(), c[1].to_f64()]).collect()
}

/// Real values as floats of `T`.
pub fn reals<T: Real>(data: &[f64]) -> Vec<T> {
    data.iter().map(|&v| T::from_f64(v)).collect()
}

/// Floats of `T` as f64.
pub fn f64s<T: Real>(data: &[T]) -> Vec<f64> {
    data.iter().map(|v| v.to_f64()).collect()
}
