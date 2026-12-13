//! A stable radix sort of (key, value) pairs on the device (`cu/sort.cuh`, in every kernel file that sorts), in
//! parts of a caller's buffer: rocSPARSE sorts with rocPRIM's stable radix sort, and so equal keys keep their order.

use crate::core::*;
use crate::descr::Handle;
use zlocm_kernels::{Kernels, Shape, args};

/// Pairs sorted per tile of the sort's kernels.
const TILE: i64 = 256;
/// Bits sorted per pass.
const DIGIT_BITS: u32 = 4;

/// The arrays of a sort of `n` pairs: keys and values twice (each pass moves them to the other copy), and the
/// per-tile digit counts with their offsets.
pub struct Sort {
    pub n: i64,
    keys: [*mut u64; 2],
    vals: [*mut i64; 2],
    hist: *mut i64,
    offs: *mut i64,
}

impl Sort {
    /// The parts of `ws` a sort of `n` pairs takes.
    pub fn take(n: i64, ws: &mut Ws) -> Self {
        let n = n.max(0);
        let len = n.max(1) as usize;
        let counts = 16 * ((n + TILE - 1) / TILE).max(1) as usize;
        Sort {
            n,
            keys: [ws.take::<u64>(len), ws.take::<u64>(len)],
            vals: [ws.take::<i64>(len), ws.take::<i64>(len)],
            hist: ws.take::<i64>(counts),
            offs: ws.take::<i64>(counts + 1),
        }
    }

    /// The keys to sort, filled by the caller.
    pub fn keys(&self) -> *mut u64 {
        self.keys[0]
    }

    /// Sets the values to 0, 1, .. n - 1: the sort then gives the permutation that sorts the keys.
    pub fn iota(&self, h: &Handle, k: &Kernels) -> Result {
        let (n, v) = (self.n, self.vals[0]);
        if n == 0 {
            return Ok(());
        }
        // SAFETY: the values hold n entries.
        unsafe { h.launch(k, "rs_iota", n as u64, &args![n, v]) }
    }

    /// Sorts the pairs by the low `bits` bits of their keys, stably, with the kernels of `k`; returns the keys and
    /// values sorted.
    pub fn run(&self, h: &Handle, k: &Kernels, bits: u32) -> Result<(*mut u64, *mut i64)> {
        let n = self.n;
        let tiles = (n + TILE - 1) / TILE;
        let mut cur = 0;
        if n > 1 {
            let counts = 16 * tiles;
            let one = Shape { grid: (1, 1, 1), block: (1024, 1, 1), shared: 0 };
            for pass in 0..bits.div_ceil(DIGIT_BITS) {
                let shift = (pass * DIGIT_BITS) as i32;
                let (ki, vi, ko, vo) = (self.keys[cur], self.vals[cur], self.keys[1 - cur], self.vals[1 - cur]);
                let (hist, offs) = (self.hist, self.offs);
                // SAFETY: the parts hold n pairs and 16 counts per tile.
                unsafe {
                    h.launch(k, "rs_hist", tiles as u64, &args![n, ki, shift, tiles, hist])?;
                    h.launch_shape(k, "scan_offsets_i64", one, &args![counts, hist, offs])?;
                    h.launch(k, "rs_scatter", tiles as u64, &args![n, ki, vi, ko, vo, shift, tiles, offs])?;
                }
                cur = 1 - cur;
            }
        }
        Ok((self.keys[cur], self.vals[cur]))
    }
}

/// The bits of the largest key `max`.
pub fn bits_of(max: u64) -> u32 {
    64 - max.leading_zeros()
}
