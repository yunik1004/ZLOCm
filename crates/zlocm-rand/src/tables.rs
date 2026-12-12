//! rocRAND's Sobol tables, in host memory as `rocrand_get_direction_vectors*` and `rocrand_get_scramble_constants*`
//! return them, made on first use from what rocRAND made them from (its `tools/*_generator.cpp`):
//!
//! - the direction vectors (Joe and Kuo's 6.21201 numbers, 20000 dimensions of 32 or 64) are cuRAND's, which are
//!   rocRAND's bit for bit;
//! - the scrambled direction vectors are those plus 640000 (32-bit) or 1280000 (64-bit), wrapping;
//! - the scramble constants are the outputs of `std::mt19937` with its default seed through
//!   `std::uniform_int_distribution` over the whole range: one output each for the 32-bit constants, two (high word
//!   first) for the 64-bit ones, as libstdc++ draws them.

use crate::curand;
use std::sync::OnceLock;

/// Dimensions of every table.
pub const DIMENSIONS: usize = 20000;

/// The 32-bit or 64-bit direction vectors from cuRAND, `None` without cuRAND.
fn curand_vectors<T: Copy>(
    set: u32,
    n: usize,
    get: unsafe extern "C" fn(*mut *const std::ffi::c_void, u32) -> u32,
) -> Option<&'static [T]> {
    let _ = curand::curand().ok()?;
    let mut p = std::ptr::null();
    // SAFETY: cuRAND writes a pointer to its static table of `n` vectors of `T` for `set`.
    (unsafe { get(&mut p, set) } == curand::SUCCESS && !p.is_null())
        .then(|| unsafe { std::slice::from_raw_parts(p.cast::<T>(), n) })
}

/// The 32-bit direction vectors (`ROCRAND_DIRECTION_VECTORS_32_JOEKUO6`).
pub fn vectors32() -> Option<&'static [u32]> {
    let c = curand::curand().ok()?;
    curand_vectors(curand::DIRECTION_VECTORS_32_JOEKUO6, DIMENSIONS * 32, c.curandGetDirectionVectors32)
}

/// The 64-bit direction vectors (`ROCRAND_DIRECTION_VECTORS_64_JOEKUO6`).
pub fn vectors64() -> Option<&'static [u64]> {
    let c = curand::curand().ok()?;
    curand_vectors(curand::DIRECTION_VECTORS_64_JOEKUO6, DIMENSIONS * 64, c.curandGetDirectionVectors64)
}

/// The scrambled 32-bit direction vectors (`ROCRAND_SCRAMBLED_DIRECTION_VECTORS_32_JOEKUO6`).
pub fn scrambled_vectors32() -> Option<&'static [u32]> {
    static TABLE: OnceLock<Option<Vec<u32>>> = OnceLock::new();
    TABLE.get_or_init(|| Some(vectors32()?.iter().map(|v| v.wrapping_add(640000)).collect())).as_deref()
}

/// The scrambled 64-bit direction vectors (`ROCRAND_SCRAMBLED_DIRECTION_VECTORS_64_JOEKUO6`).
pub fn scrambled_vectors64() -> Option<&'static [u64]> {
    static TABLE: OnceLock<Option<Vec<u64>>> = OnceLock::new();
    TABLE.get_or_init(|| Some(vectors64()?.iter().map(|v| v.wrapping_add(1280000)).collect())).as_deref()
}

/// `std::mt19937` with its default seed (5489).
pub struct Mt19937 {
    state: [u32; 624],
    index: usize,
}

impl Default for Mt19937 {
    fn default() -> Self {
        let mut state = [0u32; 624];
        state[0] = 5489;
        for i in 1..624 {
            state[i] = 1812433253u32.wrapping_mul(state[i - 1] ^ (state[i - 1] >> 30)).wrapping_add(i as u32);
        }
        Self { state, index: 624 }
    }
}

impl Iterator for Mt19937 {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        if self.index == 624 {
            for i in 0..624 {
                let y = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % 624] & 0x7fff_ffff);
                let mag = if y & 1 == 0 { 0 } else { 0x9908_b0df };
                self.state[i] = self.state[(i + 397) % 624] ^ (y >> 1) ^ mag;
            }
            self.index = 0;
        }
        let mut y = self.state[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        Some(y)
    }
}

/// The 32-bit scramble constants.
pub fn constants32() -> &'static [u32] {
    static TABLE: OnceLock<Vec<u32>> = OnceLock::new();
    TABLE.get_or_init(|| Mt19937::default().take(DIMENSIONS).collect())
}

/// The 64-bit scramble constants.
pub fn constants64() -> &'static [u64] {
    static TABLE: OnceLock<Vec<u64>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut mt = Mt19937::default();
        (0..DIMENSIONS).map(|_| (u64::from(mt.next().unwrap_or(0)) << 32) | u64::from(mt.next().unwrap_or(0))).collect()
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-rand/tables.rs"]
mod tests;
