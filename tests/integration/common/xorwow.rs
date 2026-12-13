//! A CPU model of rocRAND's XORWOW as MIOpen's dropout uses it: `rocrand_init(seed, i, 0)` states and MIOpen's
//! `prng::uniform_distribution` of a draw.

/// One step of XORWOW's xorshift part, linear over GF(2) on the 160-bit vector `v`.
fn xorshift_step(v: [u32; 5]) -> [u32; 5] {
    let t = v[0] ^ (v[0] >> 2);
    [v[1], v[2], v[3], v[4], (v[4] ^ (v[4] << 4)) ^ (t ^ (t << 1))]
}

/// A 160 x 160 matrix over GF(2): row `b` is the image of unit vector `b`.
type Matrix = Vec<[u32; 5]>;

fn apply(m: &Matrix, v: [u32; 5]) -> [u32; 5] {
    let mut r = [0u32; 5];
    for (b, row) in m.iter().enumerate() {
        if v[b / 32] >> (b % 32) & 1 != 0 {
            for k in 0..5 {
                r[k] ^= row[k];
            }
        }
    }
    r
}

/// `rocrand_init(seed, i, 0)` for `i` in `0..n`: the seeded state advanced `i * 2^67` steps (the Weyl word `d`
/// unchanged, 2^67 being a multiple of 2^32).
pub fn rocrand_states(seed: u64, n: usize) -> Vec<([u32; 5], u32)> {
    let unit = |b: usize| {
        let mut v = [0u32; 5];
        v[b / 32] = 1 << (b % 32);
        v
    };
    let mut m: Matrix = (0..160).map(|b| xorshift_step(unit(b))).collect();
    for _ in 0..67 {
        m = m.iter().map(|&row| apply(&m, row)).collect();
    }
    let mut x = [123456789u32, 362436069, 521288629, 88675123, 5783321];
    let s0 = (seed as u32) ^ 0x2c7f967f;
    let s1 = ((seed >> 32) as u32) ^ 0xa03697cb;
    let t0 = 1228688033u32.wrapping_mul(s0);
    let t1 = 2073658381u32.wrapping_mul(s1);
    x[0] = x[0].wrapping_add(t0);
    x[1] ^= t0;
    x[2] = x[2].wrapping_add(t1);
    x[3] ^= t1;
    x[4] = x[4].wrapping_add(t0);
    let d = 6615241u32.wrapping_add(t1).wrapping_add(t0);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push((x, d));
        x = apply(&m, x);
    }
    out
}

/// rocRAND's XORWOW draw and MIOpen's `prng::uniform_distribution` of it, in (0, 1].
pub fn uniform(s: &mut ([u32; 5], u32)) -> f32 {
    s.0 = xorshift_step(s.0);
    s.1 = s.1.wrapping_add(362437);
    let v = s.1.wrapping_add(s.0[4]);
    (v as f32).mul_add(2.3283064e-10, 2.3283064e-10)
}
