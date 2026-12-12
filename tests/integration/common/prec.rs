//! Helpers of the triangular solve and preconditioner tests: dense references on the CPU (triangular solves,
//! incomplete factorizations), BSR matrices, and descriptors and infos. Included with `#[path = "common/prec.rs"]`
//! beside `common/sparse.rs`.
#![allow(dead_code)]

use super::sparse::*;
use std::ptr::null_mut;

pub const OP_N: u32 = rocsparse_operation_::rocsparse_operation_none;
pub const OP_T: u32 = rocsparse_operation_::rocsparse_operation_transpose;
pub const OP_C: u32 = rocsparse_operation_::rocsparse_operation_conjugate_transpose;
pub const HOST: u32 = rocsparse_pointer_mode_::rocsparse_pointer_mode_host;
pub const DEVICE: u32 = rocsparse_pointer_mode_::rocsparse_pointer_mode_device;

/// A descriptor with `base`, `upper` fill and `unit` diagonal.
pub fn tri_descr(base: u32, upper: bool, unit: bool) -> rocsparse_mat_descr {
    let d = descr(base);
    unsafe {
        assert_eq!(rocsparse_set_mat_fill_mode(d, upper as u32), 0);
        assert_eq!(rocsparse_set_mat_diag_type(d, unit as u32), 0);
    }
    d
}

pub fn info() -> rocsparse_mat_info {
    let mut i = null_mut();
    assert_eq!(unsafe { rocsparse_create_mat_info(&mut i) }, 0);
    i
}

pub fn done(d: rocsparse_mat_descr, i: rocsparse_mat_info) {
    unsafe {
        assert_eq!(rocsparse_destroy_mat_descr(d), 0);
        assert_eq!(rocsparse_destroy_mat_info(i), 0);
    }
}

pub fn pointer_mode(h: rocsparse_handle, mode: u32) {
    assert_eq!(unsafe { rocsparse_set_pointer_mode(h, mode) }, 0);
}

/// op(tri(A)) of a dense row-major n x n matrix: its lower or upper triangle (a unit diagonal for `unit`), then
/// transposed or conjugate-transposed by `op`.
pub fn op_tri<V_: V>(a: &[V_], n: usize, upper: bool, unit: bool, op: u32) -> Vec<V_> {
    let mut t = vec![V_::zero(); n * n];
    for i in 0..n {
        for j in 0..n {
            let keep = if upper { j >= i } else { j <= i };
            let v = if i == j && unit {
                V_::one()
            } else if keep {
                a[i * n + j]
            } else {
                V_::zero()
            };
            let (r, c, v) = match op {
                OP_N => (i, j, v),
                OP_T => (j, i, v),
                _ => (j, i, v.conj()),
            };
            t[r * n + c] = v;
        }
    }
    t
}

/// Solves M y = b for a dense triangular M (lower or upper, found from its entries).
pub fn tri_solve<V_: V>(m: &[V_], n: usize, b: &[V_]) -> Vec<V_> {
    let lower = (0..n).all(|i| (i + 1..n).all(|j| m[i * n + j] == V_::zero()));
    let mut y = b.to_vec();
    let order: Vec<usize> = if lower { (0..n).collect() } else { (0..n).rev().collect() };
    for &i in &order {
        let mut s = y[i];
        for j in 0..n {
            if j != i && m[i * n + j] != V_::zero() {
                s = s.sub(m[i * n + j].mul(y[j]));
            }
        }
        y[i] = s.div(m[i * n + i]);
    }
    y
}

pub fn scale<V_: V>(a: V_, x: &[V_]) -> Vec<V_> {
    x.iter().map(|v| a.mul(*v)).collect()
}

/// A BSR matrix of `mb` x `mb` blocks of `bs` x `bs` (diagonal blocks always present and dominant), with its
/// dense form.
pub struct Bsr<V_> {
    pub mb: usize,
    pub bs: usize,
    pub ptr: Vec<i32>,
    pub ind: Vec<i32>,
    /// Each block's values, row-major within the block (`dir` row) or column-major (`dir` column).
    pub val: Vec<V_>,
    pub dense: Vec<V_>,
}

impl<V_: V> Bsr<V_> {
    pub fn random(mb: usize, bs: usize, density: f64, column: bool, seed: u64) -> Self {
        let mut r = Rng::new(seed);
        let n = mb * bs;
        let (mut ptr, mut ind, mut val) = (vec![0i32], vec![], vec![]);
        let mut dense = vec![V_::zero(); n * n];
        for bi in 0..mb {
            for bj in 0..mb {
                if bi != bj && (r.next() + 1.0) / 2.0 >= density {
                    continue;
                }
                ind.push(bj as i32);
                let mut blk = vec![V_::zero(); bs * bs];
                for i in 0..bs {
                    for j in 0..bs {
                        let mut v: V_ = r.value();
                        if bi == bj && i == j {
                            v = v.add(V_::new(4.0 + (mb as f64 * density + 1.0) * bs as f64 * 2.0, 0.0));
                        }
                        blk[i * bs + j] = v;
                        dense[(bi * bs + i) * n + bj * bs + j] = v;
                    }
                }
                for a in 0..bs {
                    for b in 0..bs {
                        val.push(if column { blk[b * bs + a] } else { blk[a * bs + b] });
                    }
                }
            }
            ptr.push(ind.len() as i32);
        }
        Self { mb, bs, ptr, ind, val, dense }
    }

    pub fn nnzb(&self) -> usize {
        self.ind.len()
    }

    pub fn based(&self, base: i32) -> (Vec<i32>, Vec<i32>) {
        (self.ptr.iter().map(|p| p + base).collect(), self.ind.iter().map(|p| p + base).collect())
    }
}

/// A column-major `rows` x `cols` matrix of leading dimension `ld` from a row-major one.
pub fn col_major<V_: V>(a: &[V_], rows: usize, cols: usize, ld: usize) -> Vec<V_> {
    let mut out = vec![V_::zero(); ld * cols];
    for i in 0..rows {
        for j in 0..cols {
            out[j * ld + i] = a[i * cols + j];
        }
    }
    out
}

/// A position written by a `*_zero_pivot` function and its status, in host or device pointer mode.
pub fn pivot(
    h: rocsparse_handle,
    mode: u32,
    f: impl FnOnce(*mut rocsparse_int) -> rocsparse_status,
) -> (rocsparse_status, i32) {
    pointer_mode(h, mode);
    let r = if mode == DEVICE {
        let p = dev(&[-7i32]);
        let s = f(p);
        (s, get(p, 1)[0])
    } else {
        let mut pos = -7;
        (f(&mut pos), pos)
    };
    pointer_mode(h, HOST);
    r
}

/// rocSPARSE's ILU(0) of a CSR matrix on the CPU: the factors' values on its pattern (L unit lower, U upper).
pub fn ilu0_ref<V_: V>(a: &Csr<V_>) -> Vec<V_> {
    let mut v = a.val.clone();
    let find = |i: usize, j: usize| (a.ptr[i] as usize..a.ptr[i + 1] as usize).find(|&k| a.ind[k] as usize == j);
    for i in 0..a.m {
        for k in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            let c = a.ind[k] as usize;
            if c >= i {
                break;
            }
            let d = find(c, c).expect("diagonal");
            v[k] = v[k].div(v[d]);
            for q in k + 1..a.ptr[i + 1] as usize {
                let j = a.ind[q] as usize;
                if let Some(p) = find(c, j) {
                    v[q] = v[q].sub(v[k].mul(v[p]));
                }
            }
        }
    }
    v
}

/// IC(0) on the CPU: L with L L^H ~ A on A's lower pattern; the entries above the diagonal unchanged.
pub fn ic0_ref<V_: V>(a: &Csr<V_>) -> Vec<V_> {
    let mut v = a.val.clone();
    let find = |i: usize, j: usize| (a.ptr[i] as usize..a.ptr[i + 1] as usize).find(|&k| a.ind[k] as usize == j);
    for i in 0..a.m {
        for k in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            let j = a.ind[k] as usize;
            if j > i {
                break;
            }
            let mut s = v[k];
            for p in a.ptr[i] as usize..k {
                let c = a.ind[p] as usize;
                if let Some(q) = find(j, c) {
                    s = s.sub(v[p].mul(v[q].conj()));
                }
            }
            v[k] = if j < i { s.div(v[find(j, j).unwrap()]) } else { V_::new(s.re().sqrt(), 0.0) };
        }
    }
    v
}

/// A CSR matrix of the entries of a dense row-major n x n matrix where `keep(i, j)`.
pub fn csr_of<V_: V>(d: &[V_], n: usize, keep: impl Fn(usize, usize) -> bool) -> Csr<V_> {
    let (mut ptr, mut ind, mut val) = (vec![0i32], vec![], vec![]);
    for i in 0..n {
        for j in 0..n {
            if keep(i, j) {
                ind.push(j as i32);
                val.push(d[i * n + j]);
            }
        }
        ptr.push(ind.len() as i32);
    }
    Csr { m: n, n, ptr, ind, val }
}

/// A Hermitian positive definite dense matrix with a random symmetric pattern (diagonal dominant).
pub fn hpd<V_: V>(n: usize, density: f64, seed: u64) -> Vec<V_> {
    let mut r = Rng::new(seed);
    let mut d = vec![V_::zero(); n * n];
    for i in 0..n {
        for j in 0..i {
            if (r.next() + 1.0) / 2.0 < density {
                let v: V_ = r.value();
                d[i * n + j] = v;
                d[j * n + i] = v.conj();
            }
        }
        d[i * n + i] = V_::new(4.0 + n as f64 * density * 4.0 + r.next(), 0.0);
    }
    d
}

/// The BSR arrays of a dense row-major (mb bs) x (mb bs) matrix keeping the blocks where `keep(bi, bj)`, blocks
/// stored by rows or (`column`) by columns.
pub fn bsr_of<V_: V>(
    d: &[V_],
    mb: usize,
    bs: usize,
    column: bool,
    keep: impl Fn(usize, usize) -> bool,
) -> (Vec<i32>, Vec<i32>, Vec<V_>) {
    let n = mb * bs;
    let (mut ptr, mut ind, mut val) = (vec![0i32], vec![], vec![]);
    for bi in 0..mb {
        for bj in 0..mb {
            if !keep(bi, bj) {
                continue;
            }
            ind.push(bj as i32);
            for a in 0..bs {
                for b in 0..bs {
                    let (i, j) = if column { (b, a) } else { (a, b) };
                    val.push(d[(bi * bs + i) * n + bj * bs + j]);
                }
            }
        }
        ptr.push(ind.len() as i32);
    }
    (ptr, ind, val)
}

/// The dense values of BSR values (as `bsr_of` stores them) on the dense matrix's positions.
pub fn bsr_dense<V_: V>(ptr: &[i32], ind: &[i32], val: &[V_], mb: usize, bs: usize, column: bool) -> Vec<V_> {
    let n = mb * bs;
    let mut d = vec![V_::zero(); n * n];
    for bi in 0..mb {
        for k in ptr[bi] as usize..ptr[bi + 1] as usize {
            let bj = ind[k] as usize;
            for a in 0..bs {
                for b in 0..bs {
                    let (i, j) = if column { (b, a) } else { (a, b) };
                    d[(bi * bs + i) * n + bj * bs + j] = val[k * bs * bs + a * bs + b];
                }
            }
        }
    }
    d
}
