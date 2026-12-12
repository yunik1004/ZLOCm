//! Helpers of the level 2 and 3 tests: dense products on the CPU and the matrix formats built from dense blocks.
//! Included with `#[path = "common/l23.rs"]` beside `common/sparse.rs`.
#![allow(dead_code)]

use super::sparse::*;

/// `op(A)` of a row-major `m` x `n` matrix as a row-major matrix (`trans` 0 none, 1 transpose, 2 conjugate
/// transpose), with its shape.
pub fn op<T: V>(a: &[T], m: usize, n: usize, trans: u32) -> (Vec<T>, usize, usize) {
    if trans == 0 {
        return (a.to_vec(), m, n);
    }
    let mut t = vec![T::zero(); m * n];
    for i in 0..m {
        for j in 0..n {
            let v = a[i * n + j];
            t[j * m + i] = if trans == 2 { v.conj() } else { v };
        }
    }
    (t, n, m)
}

/// `alpha * op(A) * x + beta * y`, A row-major `m` x `n`.
#[allow(clippy::too_many_arguments)]
pub fn mv<T: V>(a: &[T], m: usize, n: usize, trans: u32, alpha: T, x: &[T], beta: T, y: &[T]) -> Vec<T> {
    let (a, rows, cols) = op(a, m, n, trans);
    (0..rows)
        .map(|i| {
            let s = (0..cols).fold(T::zero(), |s, j| s.add(a[i * cols + j].mul(x[j])));
            alpha.mul(s).add(beta.mul(y[i]))
        })
        .collect()
}

/// `alpha * A * B + beta * C`, A row-major `m` x `k`, B and C column-major (`ldb`, `ldc`), C with `n` columns.
#[allow(clippy::too_many_arguments)]
pub fn mm<T: V>(
    a: &[T],
    m: usize,
    k: usize,
    alpha: T,
    b: &[T],
    ldb: usize,
    n: usize,
    beta: T,
    c: &[T],
    ldc: usize,
) -> Vec<T> {
    let mut out = c.to_vec();
    for j in 0..n {
        for i in 0..m {
            let s = (0..k).fold(T::zero(), |s, p| s.add(a[i * k + p].mul(b[j * ldb + p])));
            out[j * ldc + i] = alpha.mul(s).add(beta.mul(c[j * ldc + i]));
        }
    }
    out
}

/// A general BSR matrix of `mb` x `nb` blocks of `rbd` x `cbd` values (row-major blocks when `dir` is 0, column-major
/// when 1), indices 0-based.
pub struct Bsr<T> {
    pub mb: usize,
    pub nb: usize,
    pub rbd: usize,
    pub cbd: usize,
    pub ptr: Vec<i32>,
    pub ind: Vec<i32>,
    pub val: Vec<T>,
}

impl<T: V> Bsr<T> {
    /// Random blocks present with probability `density` (each block row with at least one).
    pub fn random(mb: usize, nb: usize, rbd: usize, cbd: usize, density: f64, seed: u64) -> Self {
        let mut r = Rng::new(seed);
        let (mut ptr, mut ind, mut val) = (vec![0i32], vec![], vec![]);
        for i in 0..mb {
            for j in 0..nb {
                if (r.next() + 1.0) / 2.0 < density || j == i % nb {
                    ind.push(j as i32);
                    val.extend(r.values::<T>(rbd * cbd));
                }
            }
            ptr.push(ind.len() as i32);
        }
        Self { mb, nb, rbd, cbd, ptr, ind, val }
    }

    pub fn nnzb(&self) -> usize {
        self.ind.len()
    }

    /// The dense matrix, row-major, the blocks read in direction `dir`.
    pub fn dense(&self, dir: u32) -> Vec<T> {
        let (m, n) = (self.mb * self.rbd, self.nb * self.cbd);
        let mut d = vec![T::zero(); m * n];
        for bi in 0..self.mb {
            for k in self.ptr[bi] as usize..self.ptr[bi + 1] as usize {
                let bj = self.ind[k] as usize;
                for i in 0..self.rbd {
                    for j in 0..self.cbd {
                        let v = self.val
                            [k * self.rbd * self.cbd + if dir == 0 { i * self.cbd + j } else { j * self.rbd + i }];
                        d[(bi * self.rbd + i) * n + bj * self.cbd + j] = v;
                    }
                }
            }
        }
        d
    }

    /// The indices with `base` added.
    pub fn based(&self, base: i32) -> (Vec<i32>, Vec<i32>) {
        (self.ptr.iter().map(|p| p + base).collect(), self.ind.iter().map(|p| p + base).collect())
    }
}

/// A descriptor of `base`, matrix type `mtype` and fill mode `fill`.
pub fn typed_descr(base: u32, mtype: u32, fill: u32) -> rocsparse_mat_descr {
    let d = descr(base);
    unsafe {
        assert_eq!(rocsparse_set_mat_type(d, mtype), 0);
        assert_eq!(rocsparse_set_mat_fill_mode(d, fill), 0);
    }
    d
}

/// Column-major `rows` x `cols` (`ld`) from a row-major matrix.
pub fn col_major<T: V>(a: &[T], rows: usize, cols: usize, ld: usize) -> Vec<T> {
    let mut out = vec![T::zero(); ld * cols];
    for i in 0..rows {
        for j in 0..cols {
            out[j * ld + i] = a[i * cols + j];
        }
    }
    out
}
