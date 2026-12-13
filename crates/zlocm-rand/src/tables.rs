//! rocRAND's Sobol tables, in host memory as `rocrand_get_direction_vectors*` and `rocrand_get_scramble_constants*`
//! return them:
//!
//! - the direction vectors and the scrambled ones are librocrand's exported data symbols
//!   (`rocrand_h_sobol32_direction_vectors` and the like, `library/src/rocrand_*sobol*_precomputed.S`), made at build
//!   time from Joe and Kuo's 6.21201 numbers as rocRAND's `tools/*sobol*_direction_vector_generator.cpp` make them
//!   (`build.rs`): 20000 dimensions of 32 or 64 vectors, the scrambled ones each plus 640000 (32-bit) or 1280000
//!   (64-bit), wrapping;
//! - MT19937's jump table is the exported `rocrand_h_mt19937_jump` (`library/src/rocrand_mt19937_precomputed.cpp`);
//! - the scramble constants are the outputs of `std::mt19937` with its default seed through
//!   `std::uniform_int_distribution` over the whole range: one output each for the 32-bit constants, two (high word
//!   first) for the 64-bit ones, as libstdc++ draws them (`tools/scrambled_sobol*_constants_generator.cpp`).

#![allow(non_upper_case_globals)]

use std::sync::{Mutex, OnceLock};

/// Dimensions of every table.
pub const DIMENSIONS: usize = 20000;

/// A table as rocRAND's `.S` files lay it out: its bytes, 256-byte aligned (`.p2align 8`).
#[repr(C, align(256))]
pub struct Table<const N: usize>(pub [u8; N]);

impl<const N: usize> Table<N> {
    /// The table as words of `T` (`N` is a multiple of their size; the alignment is theirs).
    pub fn words<T: Copy>(&'static self) -> &'static [T] {
        // SAFETY: the bytes are 256-byte aligned, `N / size_of::<T>()` words of plain integers.
        unsafe { std::slice::from_raw_parts(self.0.as_ptr().cast(), N / size_of::<T>()) }
    }
}

/// MT19937's jump table as `rocrand_mt19937_precomputed.cpp` defines it: a C array of `unsigned int`, of its exact
/// size (16-byte aligned, as a large array is in the x86-64 ABI).
#[repr(C, align(16))]
pub struct Array<const N: usize>(pub [u8; N]);

macro_rules! table {
    ($name:ident, $file:literal) => {
        table!($name, $file, Table);
    };
    ($name:ident, $file:literal, $ty:ident) => {
        #[unsafe(no_mangle)]
        pub static $name: $ty<{ include_bytes!(concat!(env!("OUT_DIR"), "/", $file)).len() }> =
            $ty(*include_bytes!(concat!(env!("OUT_DIR"), "/", $file)));
    };
}

table!(rocrand_h_sobol32_direction_vectors, "sobol32.bin");
table!(rocrand_h_scrambled_sobol32_direction_vectors, "scrambled_sobol32.bin");
table!(rocrand_h_sobol64_direction_vectors, "sobol64.bin");
table!(rocrand_h_scrambled_sobol64_direction_vectors, "scrambled_sobol64.bin");
table!(rocrand_h_mt19937_jump, "mt19937_jump.bin", Array);

/// The 32-bit direction vectors (`ROCRAND_DIRECTION_VECTORS_32_JOEKUO6`).
pub fn vectors32() -> &'static [u32] {
    rocrand_h_sobol32_direction_vectors.words()
}

/// The 64-bit direction vectors (`ROCRAND_DIRECTION_VECTORS_64_JOEKUO6`).
pub fn vectors64() -> &'static [u64] {
    rocrand_h_sobol64_direction_vectors.words()
}

/// The scrambled 32-bit direction vectors (`ROCRAND_SCRAMBLED_DIRECTION_VECTORS_32_JOEKUO6`).
pub fn scrambled_vectors32() -> &'static [u32] {
    rocrand_h_scrambled_sobol32_direction_vectors.words()
}

/// The scrambled 64-bit direction vectors (`ROCRAND_SCRAMBLED_DIRECTION_VECTORS_64_JOEKUO6`).
pub fn scrambled_vectors64() -> &'static [u64] {
    rocrand_h_scrambled_sobol64_direction_vectors.words()
}

/// The device copy, in context `ctx`, of the whole table of the 32- or 64-bit (`wide`), plain or `scrambled`
/// direction vectors: made once in each context, by a synchronous copy (as rocRAND's `sobol_constant_accessor`
/// makes its device copy when the first Sobol generator of the type is created), and kept for the process.
pub fn device_vectors(ctx: usize, wide: bool, scrambled: bool) -> Result<u64, crate::gpu::Status> {
    static COPIES: Mutex<Vec<(usize, bool, bool, u64)>> = Mutex::new(Vec::new());
    let mut copies = COPIES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&(.., p)) = copies.iter().find(|c| (c.0, c.1, c.2) == (ctx, wide, scrambled)) {
        return Ok(p);
    }
    let copy = |bytes: &[u8]| -> Result<u64, crate::gpu::Status> {
        let p = crate::gpu::alloc(bytes.len())?;
        crate::gpu::write_slice(p, bytes).inspect_err(|_| {
            let _ = crate::gpu::free(p);
        })?;
        Ok(p)
    };
    let p = match (wide, scrambled) {
        (false, false) => copy(&rocrand_h_sobol32_direction_vectors.0)?,
        (false, true) => copy(&rocrand_h_scrambled_sobol32_direction_vectors.0)?,
        (true, false) => copy(&rocrand_h_sobol64_direction_vectors.0)?,
        (true, true) => copy(&rocrand_h_scrambled_sobol64_direction_vectors.0)?,
    };
    copies.push((ctx, wide, scrambled, p));
    Ok(p)
}

/// MT19937's jump table (`mt19937_jumps_count * mt19937_p_size` words).
pub fn mt19937_jump() -> &'static [u32] {
    let bytes = &rocrand_h_mt19937_jump.0;
    // SAFETY: 16-byte aligned bytes, a whole number of `u32`s.
    unsafe { std::slice::from_raw_parts(bytes.as_ptr().cast(), bytes.len() / 4) }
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
