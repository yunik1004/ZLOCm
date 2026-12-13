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

/// Real arithmetic of one precision, each operation rounded once, for the CPU emulations of rocSPARSE's kernels.
pub trait Re: Copy + PartialEq + PartialOrd + Default + std::fmt::Debug {
    fn of(v: f64) -> Self;
    fn f(self) -> f64;
    fn add(self, o: Self) -> Self;
    fn sub(self, o: Self) -> Self;
    fn mul(self, o: Self) -> Self;
    fn div(self, o: Self) -> Self;
    fn fma(self, b: Self, c: Self) -> Self;
    fn sqrt(self) -> Self;
    fn neg(self) -> Self;
}

macro_rules! re_impl {
    ($t:ty) => {
        impl Re for $t {
            fn of(v: f64) -> Self {
                v as $t
            }
            fn f(self) -> f64 {
                self as f64
            }
            fn add(self, o: Self) -> Self {
                self + o
            }
            fn sub(self, o: Self) -> Self {
                self - o
            }
            fn mul(self, o: Self) -> Self {
                self * o
            }
            fn div(self, o: Self) -> Self {
                self / o
            }
            fn fma(self, b: Self, c: Self) -> Self {
                self.mul_add(b, c)
            }
            fn sqrt(self) -> Self {
                <$t>::sqrt(self)
            }
            fn neg(self) -> Self {
                -self
            }
        }
    };
}
re_impl!(f32);
re_impl!(f64);

/// A value as rocSPARSE's kernels compute with it: real (`c` false, `y` 0) or rocsparse_complex_num.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Amd<R> {
    pub x: R,
    pub y: R,
    pub c: bool,
}

impl<R: Re> Amd<R> {
    pub fn of<V_: V>(v: V_) -> Self {
        Self { x: R::of(v.re()), y: R::of(v.im()), c: V_::COMPLEX }
    }
    pub fn to<V_: V>(self) -> V_ {
        V_::new(self.x.f(), self.y.f())
    }
    fn re(x: R, c: bool) -> Self {
        Self { x, y: R::default(), c }
    }
    fn is_zero(self) -> bool {
        self.x == R::of(0.0) && self.y == R::of(0.0)
    }
    fn conj(self) -> Self {
        Self { y: self.y.neg(), ..self }
    }
    fn sub(self, o: Self) -> Self {
        Self { x: self.x.sub(o.x), y: self.y.sub(o.y), c: self.c }
    }
    fn add(self, o: Self) -> Self {
        Self { x: self.x.add(o.x), y: self.y.add(o.y), c: self.c }
    }
    /// rocsparse_complex_num's operator*=.
    fn mul(self, o: Self) -> Self {
        if !self.c {
            return Self::re(self.x.mul(o.x), false);
        }
        Self { x: self.x.fma(o.x, self.y.neg().mul(o.y)), y: self.y.fma(o.x, self.x.mul(o.y)), c: true }
    }
    /// rocsparse_complex_num's operator/=.
    fn div(self, o: Self) -> Self {
        if !self.c {
            return Self::re(self.x.div(o.x), false);
        }
        let s = R::of(1.0).div(o.x.fma(o.x, o.y.mul(o.y)));
        Self { x: self.x.fma(o.x, self.y.mul(o.y)).mul(s), y: self.y.fma(o.x, self.x.neg().mul(o.y)).mul(s), c: true }
    }
    /// rocSPARSE's fma (std::fma of rocsparse_complex_num for complex values).
    fn fma(self, q: Self, r: Self) -> Self {
        if !self.c {
            return Self::re(self.x.fma(q.x, r.x), false);
        }
        Self { x: self.y.neg().fma(q.y, self.x.fma(q.x, r.x)), y: self.x.fma(q.y, self.y.fma(q.x, r.y)), c: true }
    }
    /// rocsparse::abs.
    fn abs(self) -> R {
        let a = |v: R| if v < R::of(0.0) { v.neg() } else { v };
        if !self.c {
            return a(self.x);
        }
        let (re, im) = (a(self.x), a(self.y));
        if re > im {
            re.mul(im.div(re).fma(im.div(re), R::of(1.0)).sqrt())
        } else if im != R::of(0.0) {
            im.mul(re.div(im).fma(re.div(im), R::of(1.0)).sqrt())
        } else {
            R::of(0.0)
        }
    }
}

/// The sum of 64 lanes as `wfreduce_sum` makes it: a balanced tree over neighbouring lanes.
fn wf64<R: Re>(v: &[Amd<R>]) -> Amd<R> {
    if v.len() == 1 {
        return v[0];
    }
    let (l, r) = v.split_at(v.len() / 2);
    wf64(r).add(wf64(l))
}

/// The diagonal positions of a CSR matrix (-1 when missing) and the first row missing its diagonal.
fn diag_of<V_: V>(a: &Csr<V_>) -> (Vec<i64>, i32) {
    let d: Vec<i64> = (0..a.m)
        .map(|i| (a.ptr[i] as usize..a.ptr[i + 1] as usize).find(|&k| a.ind[k] as usize == i).map_or(-1, |k| k as i64))
        .collect();
    let z = d.iter().position(|&k| k == -1).map_or(i32::MAX, |i| i as i32);
    (d, z)
}

/// rocSPARSE 7.2.4's csric0 on gfx950 (`csric0_hash_kernel` for rows of up to 1024 entries, else
/// `csric0_binsearch_kernel`), emulated on the CPU operation by operation: the factor and the zero and singular
/// pivots (0-based, -1 for none) after an analysis and one factorization with singular tolerance `tol`.
pub fn ic0_rocsparse<R: Re, V_: V>(a: &Csr<V_>, tol: f64) -> (Vec<V_>, i32, i32) {
    let mut v: Vec<Amd<R>> = a.val.iter().map(|&x| Amd::of(x)).collect();
    let (diag, z) = diag_of(a);
    let (mut zp, mut sp) = (z, z);
    let cx = V_::COMPLEX;
    let zero = Amd::re(R::of(0.0), cx);
    let max_nnz = (0..a.m).map(|i| a.ptr[i + 1] - a.ptr[i]).max().unwrap_or(0);
    let bins = max_nnz > 1024;
    for row in 0..a.m {
        let rd = diag[row];
        let (rb, re) = (a.ptr[row] as i64, a.ptr[row + 1] as i64);
        let mut sum = zero;
        let find = |col: i32| (rb..re).find(|&k| a.ind[k as usize] == col);
        let mut j = rb;
        while j < rd {
            let c = a.ind[j as usize] as usize;
            let lv = v[j as usize];
            let lb = a.ptr[c] as i64;
            let ld = if diag[c] == -1 { rd - 1 } else { diag[c] };
            let dv = v[ld as usize];
            if dv.is_zero() {
                if bins {
                    zp = zp.min(c as i32);
                }
                break;
            }
            if bins && dv.y == R::of(0.0) && dv.x.f() <= tol {
                sp = sp.min(c as i32);
            }
            let dv = Amd::re(R::of(1.0), cx).div(dv);
            let mut parts = vec![zero; 64];
            for k in lb..ld {
                if let Some(at) = find(a.ind[k as usize]) {
                    let lane = ((k - lb) % 64) as usize;
                    parts[lane] = v[k as usize].fma(v[at as usize].conj(), parts[lane]);
                }
            }
            let ls = wf64(&parts);
            let lv = lv.sub(ls).mul(dv);
            sum = lv.fma(lv.conj(), sum);
            v[j as usize] = lv;
            j += 1;
        }
        if rd >= 0 {
            let d = v[rd as usize].sub(sum);
            if d.y == R::of(0.0) && d.x.f() <= tol * tol {
                sp = sp.min(row as i32);
            }
            let r = d.abs().sqrt();
            v[rd as usize] = Amd::re(r, cx);
            if r == R::of(0.0) {
                zp = zp.min(row as i32);
            }
        }
    }
    let f = |p: i32| if p == i32::MAX { -1 } else { p };
    (v.iter().map(|x| x.to()).collect(), f(zp), f(zp.min(sp)))
}

/// rocSPARSE 7.2.4's csrilu0 (`csrilu0_hash_kernel`, `csrilu0_binsearch_kernel`), emulated on the CPU as
/// `ic0_rocsparse`: with `boost` (tolerance, value) small diagonals become the value and no pivot is reported.
pub fn ilu0_rocsparse<R: Re, V_: V>(a: &Csr<V_>, tol: f64, boost: Option<(f64, V_)>) -> (Vec<V_>, i32, i32) {
    let mut v: Vec<Amd<R>> = a.val.iter().map(|&x| Amd::of(x)).collect();
    let (diag, z) = diag_of(a);
    let (mut zp, mut sp) = (z, z);
    for row in 0..a.m {
        let rd = diag[row];
        let re = a.ptr[row + 1] as i64;
        let mut j = a.ptr[row] as i64;
        while j < rd {
            let c = a.ind[j as usize] as usize;
            let le = a.ptr[c + 1] as i64;
            let ld = if diag[c] == -1 { le - 1 } else { diag[c] };
            let dv = v[ld as usize];
            if dv.is_zero() {
                break;
            }
            let lv = v[j as usize].div(dv);
            v[j as usize] = lv;
            let neg = Amd { x: lv.x.neg(), y: lv.y.neg(), c: lv.c };
            for k in ld + 1..le {
                if let Some(at) = (j + 1..re).find(|&q| a.ind[q as usize] == a.ind[k as usize]) {
                    v[at as usize] = neg.fma(v[k as usize], v[at as usize]);
                }
            }
            j += 1;
        }
        if rd >= 0 {
            let d = v[rd as usize];
            let ab = d.abs().f();
            match boost {
                Some((bt, bv)) => {
                    if ab <= bt {
                        v[rd as usize] = Amd::of(bv);
                    }
                }
                None => {
                    if ab <= tol {
                        sp = sp.min(row as i32);
                    }
                    if d.is_zero() {
                        zp = zp.min(row as i32);
                    }
                }
            }
        }
    }
    let f = |p: i32| if p == i32::MAX { -1 } else { p };
    (v.iter().map(|x| x.to()).collect(), f(zp), f(zp.min(sp)))
}

/// Bitwise equality of two value arrays.
pub fn same<V_: V>(got: &[V_], want: &[V_], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: lengths");
    for (k, (g, w)) in got.iter().zip(want).enumerate() {
        let eq = |a: f64, b: f64| a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan());
        assert!(eq(g.re(), w.re()) && eq(g.im(), w.im()), "{what}[{k}]: got {g:?}, want {w:?}");
    }
}

impl<R: Re> Amd<R> {
    fn one(c: bool) -> Self {
        Self::re(R::of(1.0), c)
    }
    fn zero(c: bool) -> Self {
        Self::re(R::of(0.0), c)
    }
    fn neg(self) -> Self {
        Self { x: self.x.neg(), y: self.y.neg(), c: self.c }
    }
    /// `y - a * b` as hipcc compiles `y -= a * b`: one fma for real values, a product then a difference for
    /// complex ones.
    fn sub_mul(self, a: Self, b: Self) -> Self {
        if !self.c { a.neg().fma(b, self) } else { self.sub(a.mul(b)) }
    }
}

/// A triangle as a solve runs on it: CSR rows (0-based), values as rocSPARSE computes with them.
struct Oriented<R> {
    ptr: Vec<usize>,
    ind: Vec<usize>,
    val: Vec<Amd<R>>,
}

/// The rows of `ptr`/`ind` transposed, each column's entries by row: (offsets, rows, positions in the original).
fn transposed(m: usize, ptr: &[usize], ind: &[usize]) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let mut cols: Vec<Vec<(usize, usize)>> = vec![vec![]; m];
    for r in 0..m {
        for k in ptr[r]..ptr[r + 1] {
            cols[ind[k]].push((r, k));
        }
    }
    let (mut tp, mut ti, mut perm) = (vec![0], vec![], vec![]);
    for c in cols {
        for (r, k) in c {
            ti.push(r);
            perm.push(k);
        }
        tp.push(ti.len());
    }
    (tp, ti, perm)
}

/// The structure and values op(A) solves run on (rocSPARSE's transposed analysis and gathered values, conjugated
/// for the conjugate transpose).
fn oriented<R: Re, V_: V>(a: &Csr<V_>, op: u32) -> Oriented<R> {
    let ptr: Vec<usize> = a.ptr.iter().map(|&p| p as usize).collect();
    let ind: Vec<usize> = a.ind.iter().map(|&p| p as usize).collect();
    let val: Vec<Amd<R>> = a.val.iter().map(|&v| Amd::of(v)).collect();
    if op == OP_N {
        return Oriented { ptr, ind, val };
    }
    let (tp, ti, perm) = transposed(a.m, &ptr, &ind);
    let tv = perm.iter().map(|&k| if op == OP_C { val[k].conj() } else { val[k] }).collect();
    Oriented { ptr: tp, ind: ti, val: tv }
}

/// The rows of `m` in an order where each row comes after those an `upper` (or lower) triangle reads.
fn rows_in_order(m: usize, upper: bool) -> Vec<usize> {
    if upper { (0..m).rev().collect() } else { (0..m).collect() }
}

/// The first row (0-based) missing its diagonal entry, `usize::MAX` for none.
fn first_missing(m: usize, ptr: &[usize], ind: &[usize]) -> usize {
    (0..m).find(|&i| !(ptr[i]..ptr[i + 1]).any(|k| ind[k] == i)).unwrap_or(usize::MAX)
}

fn pos(p: usize) -> i32 {
    if p == usize::MAX { -1 } else { p as i32 }
}

/// rocSPARSE 7.2.4's csrsv (analysis, then `csrsv_kernel` on 64-lane wavefronts) emulated on the CPU operation by
/// operation: y = op(A)^-1 alpha x (x read at stride `inc`, without conjugation) and the zero pivot (0-based, -1 for
/// none) after the analysis and the solve.
pub fn csrsv_rocsparse<R: Re, V_: V>(
    a: &Csr<V_>,
    upper: bool,
    unit: bool,
    op: u32,
    alpha: V_,
    x: &[V_],
    inc: usize,
) -> (Vec<V_>, i32) {
    let m = a.m;
    let o = oriented::<R, V_>(a, op);
    let upper = upper != (op != OP_N);
    let cx = V_::COMPLEX;
    let al = Amd::<R>::of(alpha);
    let mut piv = if unit { usize::MAX } else { first_missing(m, &o.ptr, &o.ind) };
    let mut y = vec![Amd::<R>::zero(cx); m];
    for row in rows_in_order(m, upper) {
        let (rb, re) = (o.ptr[row], o.ptr[row + 1]);
        let mut lanes = vec![Amd::<R>::zero(cx); 64];
        lanes[0] = al.mul(Amd::of(x[inc * row]));
        let mut diag = None;
        for (l, lane) in lanes.iter_mut().enumerate() {
            let mut j = rb + l;
            while j < re {
                let (c, mut v) = (o.ind[j], o.val[j]);
                j += 64;
                if v.is_zero() && c == row && !unit {
                    piv = piv.min(row);
                    v = Amd::one(cx);
                }
                if upper {
                    if c < row {
                        continue;
                    }
                    if c == row {
                        if !unit {
                            diag = Some(Amd::one(cx).div(v));
                        }
                        continue;
                    }
                } else {
                    if c > row {
                        break;
                    }
                    if c == row {
                        if !unit {
                            diag = Some(Amd::one(cx).div(v));
                        }
                        break;
                    }
                }
                *lane = v.neg().fma(y[c], *lane);
            }
        }
        let s = wf64(&lanes);
        y[row] = match diag {
            Some(d) => s.mul(d),
            None => s,
        };
    }
    (y.iter().map(|v| v.to()).collect(), pos(piv))
}

/// rocSPARSE 7.2.4's csrsm (`csrsm_solve_core`) emulated on the CPU: B (`m` x `nrhs` column-major with leading
/// dimension `ldb` for op(B) = B, `nrhs` x `m` otherwise) overwritten by op(A)^-1 alpha op(B), and the zero pivot.
/// One right-hand side is csrsv's; more are solved one value at a time in row order, after a transpose times one for
/// op(B) = B. B is read conjugated for op(B) = B^H (one right-hand side too, where rocSPARSE 7.2.4 reads it
/// unconjugated and zlocm deliberately does not).
#[allow(clippy::too_many_arguments)] // the solve's own parameters
pub fn csrsm_rocsparse<R: Re, V_: V>(
    a: &Csr<V_>,
    upper: bool,
    unit: bool,
    op_a: u32,
    op_b: u32,
    nrhs: usize,
    alpha: V_,
    b: &[V_],
    ldb: usize,
) -> (Vec<V_>, i32) {
    let m = a.m;
    let at = |i: usize, j: usize| if op_b == OP_N { j * ldb + i } else { i * ldb + j };
    let mut out = b.to_vec();
    if nrhs == 1 {
        let inc = if op_b == OP_N { 1 } else { ldb };
        let x: Vec<V_> = if op_b == OP_C { b.iter().map(|v| v.conj()).collect() } else { b.to_vec() };
        let (y, p) = csrsv_rocsparse::<R, V_>(a, upper, unit, op_a, alpha, &x, inc);
        for i in 0..m {
            out[at(i, 0)] = y[i];
        }
        return (out, p);
    }
    let o = oriented::<R, V_>(a, op_a);
    let upper = upper != (op_a != OP_N);
    let cx = V_::COMPLEX;
    let al = Amd::<R>::of(alpha);
    let mut piv = if unit { usize::MAX } else { first_missing(m, &o.ptr, &o.ind) };
    let mut xv: Vec<Amd<R>> = (0..m * nrhs)
        .map(|k| {
            let v = Amd::of(b[at(k / nrhs, k % nrhs)]);
            if op_b == OP_N { Amd::one(cx).mul(v) } else { v }
        })
        .collect();
    for row in rows_in_order(m, upper) {
        let (rb, re) = (o.ptr[row], o.ptr[row + 1]);
        for col in 0..nrhs {
            let bv = xv[row * nrhs + col];
            let mut sum = al.mul(if op_b == OP_C { bv.conj() } else { bv });
            let mut diag = Amd::one(cx);
            for j in rb..re {
                let (c, mut v) = (o.ind[j], o.val[j]);
                if v.is_zero() && c == row && !unit {
                    piv = piv.min(row);
                    v = Amd::one(cx);
                }
                if upper {
                    if c < row {
                        continue;
                    }
                    if c == row {
                        if !unit {
                            diag = Amd::one(cx).div(v);
                        }
                        continue;
                    }
                } else {
                    if c > row {
                        break;
                    }
                    if c == row {
                        if !unit {
                            diag = Amd::one(cx).div(v);
                        }
                        break;
                    }
                }
                sum = v.neg().fma(xv[c * nrhs + col], sum);
            }
            if !unit {
                sum = sum.mul(diag);
            }
            xv[row * nrhs + col] = sum;
        }
    }
    for i in 0..m {
        for j in 0..nrhs {
            out[at(i, j)] = xv[i * nrhs + j].to();
        }
    }
    (out, pos(piv))
}

/// The block rows op(A) BSR solves run on: (offsets, block columns, blocks as logical bs x bs row-major arrays).
fn oriented_bsr<R: Re, V_: V>(a: &Bsr<V_>, column: bool, op: u32) -> (Vec<usize>, Vec<usize>, Vec<Vec<Amd<R>>>) {
    let bs = a.bs;
    let ptr: Vec<usize> = a.ptr.iter().map(|&p| p as usize).collect();
    let ind: Vec<usize> = a.ind.iter().map(|&p| p as usize).collect();
    let block = |k: usize| -> Vec<Amd<R>> {
        (0..bs * bs)
            .map(|e| {
                let (i, j) = (e / bs, e % bs);
                Amd::of(a.val[k * bs * bs + if column { j * bs + i } else { i * bs + j }])
            })
            .collect()
    };
    if op == OP_N {
        return (ptr, ind, (0..a.nnzb()).map(block).collect());
    }
    let (tp, ti, perm) = transposed(a.mb, &ptr, &ind);
    let blocks = perm
        .iter()
        .map(|&k| {
            let b = block(k);
            (0..bs * bs).map(|e| b[(e % bs) * bs + e / bs]).collect()
        })
        .collect();
    (tp, ti, blocks)
}

/// rocSPARSE 7.2.4's bsrsv on a 64-lane GPU (`bsrsv_*_shared_device` for blocks of up to 32, padded to 8, 16 or 32,
/// `bsrsv_*_general_device` for larger) emulated on the CPU: y = op(A)^-1 alpha x and the zero pivot.
pub fn bsrsv_rocsparse<R: Re, V_: V>(
    a: &Bsr<V_>,
    column: bool,
    upper: bool,
    unit: bool,
    op: u32,
    alpha: V_,
    x: &[V_],
) -> (Vec<V_>, i32) {
    let (mb, bs) = (a.mb, a.bs);
    let (ptr, ind, blk) = oriented_bsr::<R, V_>(a, column, op);
    let upper = upper != (op != OP_N);
    let cx = V_::COMPLEX;
    let al = Amd::<R>::of(alpha);
    let mut piv = if unit { usize::MAX } else { first_missing(mb, &ptr, &ind) };
    let mut y = vec![Amd::<R>::zero(cx); mb * bs];
    for row in rows_in_order(mb, upper) {
        let js: Vec<usize> =
            if upper { (ptr[row]..ptr[row + 1]).rev().collect() } else { (ptr[row]..ptr[row + 1]).collect() };
        let mut diag_blk = None;
        let mut s: Vec<Amd<R>> = (0..bs).map(|i| al.mul(Amd::of(x[row * bs + i]))).collect();
        if bs <= 32 {
            let dim = if bs <= 8 {
                8
            } else if bs <= 16 {
                16
            } else {
                32
            };
            for &j in &js {
                let c = ind[j];
                if if upper { c <= row } else { c >= row } {
                    if c == row {
                        diag_blk = Some(j);
                    }
                    break;
                }
                for (i, si) in s.iter_mut().enumerate() {
                    for l in 0..dim {
                        let av = if l < bs { blk[j][i * bs + l] } else { Amd::zero(cx) };
                        let u = if l < bs { y[c * bs + l] } else { Amd::zero(cx) };
                        *si = av.neg().fma(u, *si);
                    }
                }
            }
            if let Some(j) = diag_blk {
                for t in 0..bs {
                    let bi = if upper { bs - 1 - t } else { t };
                    let d = if unit { Amd::one(cx) } else { blk[j][bi * bs + bi] };
                    let mut v = s[bi];
                    if d.is_zero() {
                        piv = piv.min(row);
                    } else {
                        v = v.div(d);
                    }
                    for (l, sl) in s.iter_mut().enumerate() {
                        if if upper { bi > l } else { bi < l } {
                            *sl = v.neg().fma(blk[j][l * bs + bi], *sl);
                        } else if l == bi {
                            *sl = v;
                        }
                    }
                }
            }
        } else {
            for &j in &js {
                let c = ind[j];
                if if upper { c <= row } else { c >= row } {
                    if c == row {
                        diag_blk = Some(j);
                    }
                    break;
                }
                for (i, si) in s.iter_mut().enumerate() {
                    let mut t = Amd::zero(cx);
                    for k in 0..bs {
                        t = blk[j][i * bs + k].fma(y[c * bs + k], t);
                    }
                    *si = si.sub(t);
                }
            }
            if let Some(j) = diag_blk {
                for t in 0..bs {
                    let bi = if upper { bs - 1 - t } else { t };
                    let d = if unit { Amd::one(cx) } else { blk[j][bi * bs + bi] };
                    let mut v = s[bi];
                    if d.is_zero() {
                        piv = piv.min(row);
                    } else {
                        v = v.div(d);
                        s[bi] = v;
                    }
                    let range: Vec<usize> = if upper { (0..bi).collect() } else { (bi + 1..bs).collect() };
                    for k in range {
                        s[k] = s[k].sub_mul(v, blk[j][k * bs + bi]);
                    }
                }
            }
        }
        y[row * bs..row * bs + bs].copy_from_slice(&s);
    }
    (y.iter().map(|v| v.to()).collect(), pos(piv))
}

/// rocSPARSE 7.2.4's bsrsm (`bsrsm_*_large_kernel`) emulated on the CPU: op(X) = op(A)^-1 alpha op(B), returned as
/// the `mb * bs` x `nrhs` values X(r, i) at `r * nrhs + i`, and the zero pivot.
#[allow(clippy::too_many_arguments)] // the solve's own parameters
pub fn bsrsm_rocsparse<R: Re, V_: V>(
    a: &Bsr<V_>,
    column: bool,
    upper: bool,
    unit: bool,
    op: u32,
    nrhs: usize,
    alpha: V_,
    b: &[V_],
) -> (Vec<V_>, i32) {
    let (mb, bs) = (a.mb, a.bs);
    let (ptr, ind, blk) = oriented_bsr::<R, V_>(a, column, op);
    let upper = upper != (op != OP_N);
    let cx = V_::COMPLEX;
    let al = Amd::<R>::of(alpha);
    let mut piv = if unit { usize::MAX } else { first_missing(mb, &ptr, &ind) };
    let mut xv: Vec<Amd<R>> = b.iter().map(|&v| al.mul(Amd::of(v))).collect();
    let at = |r: usize, i: usize| r * nrhs + i;
    for row in rows_in_order(mb, upper) {
        let js: Vec<usize> =
            if upper { (ptr[row]..ptr[row + 1]).rev().collect() } else { (ptr[row]..ptr[row + 1]).collect() };
        for cxr in 0..nrhs {
            let mut diag_blk = None;
            for &j in &js {
                let c = ind[j];
                if if upper { c <= row } else { c >= row } {
                    if c == row {
                        diag_blk = Some(j);
                    }
                    break;
                }
                for bi in 0..bs {
                    let mut t = Amd::zero(cx);
                    for k in 0..bs {
                        t = blk[j][bi * bs + k].fma(xv[at(c * bs + k, cxr)], t);
                    }
                    let p = at(row * bs + bi, cxr);
                    xv[p] = xv[p].sub(t);
                }
            }
            if let Some(j) = diag_blk {
                for t in 0..bs {
                    let bi = if upper { bs - 1 - t } else { t };
                    let d = if unit { Amd::one(cx) } else { blk[j][bi * bs + bi] };
                    let p = at(row * bs + bi, cxr);
                    let mut v = xv[p];
                    if d.is_zero() {
                        piv = piv.min(row);
                    } else {
                        v = v.div(d);
                        xv[p] = v;
                    }
                    let range: Vec<usize> = if upper { (0..bi).collect() } else { (bi + 1..bs).collect() };
                    for k in range {
                        let q = at(row * bs + k, cxr);
                        xv[q] = xv[q].sub_mul(v, blk[j][k * bs + bi]);
                    }
                }
            }
        }
    }
    (xv.iter().map(|v| v.to()).collect(), pos(piv))
}

/// A BSR matrix's arrays as the factorizations take them: `mb` block rows of blocks `bs` x `bs`, stored by rows
/// or columns (`column`), with 0-based block indices.
pub struct BsrRef<'a, V_> {
    pub mb: usize,
    pub bs: usize,
    pub column: bool,
    pub ptr: &'a [i32],
    pub ind: &'a [i32],
    pub val: &'a [V_],
}

impl<V_: V> BsrRef<'_, V_> {
    /// The position of value (r, c) of block j.
    fn at(&self, j: usize, r: usize, c: usize) -> usize {
        j * self.bs * self.bs + if self.column { r + c * self.bs } else { r * self.bs + c }
    }

    /// The position of each block row's diagonal block.
    fn diag(&self) -> Vec<Option<usize>> {
        (0..self.mb)
            .map(|i| (self.ptr[i] as usize..self.ptr[i + 1] as usize).find(|&k| self.ind[k] as usize == i))
            .collect()
    }

    /// The position of block column `col` in block row `row`.
    fn find(&self, row: usize, col: i32) -> Option<usize> {
        (self.ptr[row] as usize..self.ptr[row + 1] as usize).find(|&k| self.ind[k] == col)
    }
}

/// rocSPARSE 7.2.4's bsrilu0 (bsrilu0_device.h, each kernel gfx950 runs doing each value's operations in one
/// order) emulated on the CPU: the factor and the zero pivot (0-based block row, -1 for none) after an analysis
/// and one factorization, with the boost `(tolerance, value)` when given.
pub fn bsrilu0_rocsparse<R: Re, V_: V>(a: &BsrRef<V_>, boost: Option<(f64, V_)>) -> (Vec<V_>, i32) {
    let (mb, bs) = (a.mb, a.bs);
    let cx = V_::COMPLEX;
    let mut v: Vec<Amd<R>> = a.val.iter().map(|&x| Amd::of(x)).collect();
    let diag = a.diag();
    let mut piv = usize::MAX;
    for row in 0..mb {
        let (rb, re) = (a.ptr[row] as usize, a.ptr[row + 1] as usize);
        let Some(rd) = diag[row] else {
            piv = piv.min(row);
            continue;
        };
        for j in rb..rd {
            let c = a.ind[j] as usize;
            let Some(dj) = diag[c] else {
                piv = piv.min(row);
                break;
            };
            for bk in 0..bs {
                for bi in 0..bs {
                    let x = v[a.at(j, bk, bi)].div(v[a.at(dj, bi, bi)]);
                    v[a.at(j, bk, bi)] = x;
                    for bj in bi + 1..bs {
                        v[a.at(j, bk, bj)] = x.neg().fma(v[a.at(dj, bi, bj)], v[a.at(j, bk, bj)]);
                    }
                }
            }
            for k in dj + 1..a.ptr[c + 1] as usize {
                let Some(m) = a.find(row, a.ind[k]) else { continue };
                for bi in 0..bs {
                    for bj in 0..bs {
                        let mut s = Amd::zero(cx);
                        for bk in 0..bs {
                            s = v[a.at(j, bi, bk)].fma(v[a.at(k, bk, bj)], s);
                        }
                        v[a.at(m, bi, bj)] = v[a.at(m, bi, bj)].sub(s);
                    }
                }
            }
        }
        for bi in 0..bs {
            let mut d = v[a.at(rd, bi, bi)];
            if let Some((tol, bv)) = boost {
                if tol >= d.abs().f() {
                    d = Amd::of(bv);
                }
                v[a.at(rd, bi, bi)] = d;
            } else if d.is_zero() {
                piv = piv.min(row);
                continue;
            }
            for bk in bi + 1..bs {
                let x = v[a.at(rd, bk, bi)].div(d);
                v[a.at(rd, bk, bi)] = x;
                for bj in bi + 1..bs {
                    v[a.at(rd, bk, bj)] = x.neg().fma(v[a.at(rd, bi, bj)], v[a.at(rd, bk, bj)]);
                }
            }
        }
        for j in rd + 1..re {
            for bk in 0..bs {
                for bi in 0..bs {
                    for bj in bi + 1..bs {
                        v[a.at(j, bj, bk)] = v[a.at(rd, bj, bi)].neg().fma(v[a.at(j, bi, bk)], v[a.at(j, bj, bk)]);
                    }
                }
            }
        }
    }
    (v.iter().map(|x| x.to()).collect(), pos(piv))
}

/// rocSPARSE 7.2.4's bsric0 on gfx950 (`bsric0_launcher`: the 2_8 kernels for blocks of up to 8, the 9_16 and
/// 17_32 kernels, which sum each block's products apart, for blocks of up to 32, the binary-search kernel for larger
/// blocks or block rows of more than 128 blocks) emulated on the CPU: the factor and the zero pivot (0-based block
/// row, -1 for none). Left of the diagonal its sums are of L(k, q) conj(L(r, q)); in the diagonal block, of
/// L(r, q) conj(L(k, q)) (the binary-search kernel: L(k, q) conj(L(r, q))).
pub fn bsric0_rocsparse<R: Re, V_: V>(a: &BsrRef<V_>) -> (Vec<V_>, i32) {
    let (mb, bs) = (a.mb, a.bs);
    let cx = V_::COMPLEX;
    let max_nnzb = (0..mb).map(|i| a.ptr[i + 1] - a.ptr[i]).max().unwrap_or(0);
    let bins = bs > 32 || max_nnzb > 128;
    let apart = !bins && bs > 8;
    let mut v: Vec<Amd<R>> = a.val.iter().map(|&x| Amd::of(x)).collect();
    let diag = a.diag();
    let mut piv = usize::MAX;
    for row in 0..mb {
        let rb = a.ptr[row] as usize;
        let Some(rd) = diag[row] else {
            piv = piv.min(row);
            continue;
        };
        let mut stop = rd;
        for j in rb..rd {
            let c = a.ind[j] as usize;
            let Some(ldc) = diag[c] else {
                stop = j;
                break;
            };
            let lb = a.ptr[c] as usize;
            for r in 0..bs {
                for k in 0..bs {
                    let mut dv = v[a.at(ldc, k, k)];
                    if dv.is_zero() {
                        piv = piv.min(c);
                        dv = Amd::one(cx);
                    }
                    let mut s = Amd::zero(cx);
                    for p in lb..ldc {
                        let Some(m) = a.find(row, a.ind[p]) else { continue };
                        let mut ls = if apart { Amd::zero(cx) } else { s };
                        for q in 0..bs {
                            ls = v[a.at(p, k, q)].fma(v[a.at(m, r, q)].conj(), ls);
                        }
                        s = if apart { s.add(ls) } else { ls };
                    }
                    for q in 0..k {
                        s = v[a.at(ldc, k, q)].fma(v[a.at(j, r, q)].conj(), s);
                    }
                    v[a.at(j, r, k)] = v[a.at(j, r, k)].sub(s).div(dv);
                }
            }
        }
        if bins && (64..bs).any(|k| v[a.at(rd, k, k)].is_zero()) {
            piv = piv.min(row);
        }
        for k in 0..bs {
            let mut s = Amd::zero(cx);
            for j in rb..stop {
                for q in 0..bs {
                    let x = v[a.at(j, k, q)];
                    s = x.fma(x.conj(), s);
                }
            }
            for q in 0..k {
                let x = v[a.at(rd, k, q)];
                s = x.fma(x.conj(), s);
            }
            let d = Amd::re(v[a.at(rd, k, k)].sub(s).abs().sqrt(), cx);
            v[a.at(rd, k, k)] = d;
            let dv = if d.is_zero() {
                piv = piv.min(row);
                Amd::one(cx)
            } else {
                d
            };
            for r in k + 1..bs {
                let mut s = Amd::zero(cx);
                let (x, y) = if bins { (k, r) } else { (r, k) };
                for j in rb..if bins { rd } else { stop } {
                    for q in 0..bs {
                        s = v[a.at(j, x, q)].fma(v[a.at(j, y, q)].conj(), s);
                    }
                }
                for q in 0..k {
                    s = v[a.at(rd, x, q)].fma(v[a.at(rd, y, q)].conj(), s);
                }
                v[a.at(rd, r, k)] = v[a.at(rd, r, k)].sub(s).div(dv);
            }
        }
    }
    (v.iter().map(|x| x.to()).collect(), pos(piv))
}

impl<R: Re> Amd<R> {
    /// `y + a * b` as hipcc compiles it: one fma for real values, a product then a sum for complex ones.
    fn add_mul(self, a: Self, b: Self) -> Self {
        if !self.c { a.fma(b, self) } else { self.add(a.mul(b)) }
    }
    /// `a * b + c * d` as hipcc compiles it: one fma on the first product for real values.
    fn dot2(a: Self, b: Self, c: Self, d: Self) -> Self {
        if !a.c { a.fma(b, c.mul(d)) } else { a.mul(b).add(c.mul(d)) }
    }
    /// rocsparse::sqrt(rocsparse::abs(self)) as a value.
    fn sqrt_abs(self) -> Self {
        Self::re(self.abs().sqrt(), self.c)
    }
    fn rot_i(a: Self, b: Self, cs: Self, sn: Self) -> Self {
        a.fma(cs, b.mul(sn))
    }
    fn rot_j(a: Self, b: Self, cs: Self, sn: Self) -> Self {
        a.neg().fma(sn.conj(), b.mul(cs.conj()))
    }
}

/// An interleaved batch's arrays as rocSPARSE's kernels compute with them, element i of system b at i * stride + b.
fn amd_vec<R: Re, V_: V>(v: &[V_]) -> Vec<Amd<R>> {
    v.iter().map(|&x| Amd::of(x)).collect()
}

/// The back substitution of rocSPARSE's interleaved LU and QR: upper triangle d, du, u2 (u2[k] of row k).
fn tri_back<R: Re>(
    m: usize,
    at: impl Fn(usize) -> usize,
    d: &[Amd<R>],
    du: &[Amd<R>],
    u2: &[Amd<R>],
    x: &mut [Amd<R>],
) {
    let (l, l2) = (at(m - 1), at(m - 2));
    x[l] = x[l].div(d[l]);
    x[l2] = x[l2].sub_mul(du[l2], x[l]).div(d[l2]);
    for k in (0..m.saturating_sub(2)).rev() {
        let (i, i1, i2) = (at(k), at(k + 1), at(k + 2));
        x[i] = x[i].sub_mul(du[i], x[i1]).sub_mul(u2[k], x[i2]).div(d[i]);
    }
}

/// rocSPARSE's gtsv_interleaved_batch on the CPU (gtsv_interleaved_batch_device.h): algorithm `alg` (0 default =
/// QR, 1 Thomas, 2 LU, 3 QR) on `count` systems of `m` rows interleaved at `stride`; the right-hand sides' solutions.
#[allow(clippy::too_many_arguments)]
pub fn gtsv_interleaved_rocsparse<R: Re, V_: V>(
    alg: u32,
    m: usize,
    count: usize,
    stride: usize,
    dl: &[V_],
    d: &[V_],
    du: &[V_],
    x: &[V_],
) -> Vec<V_> {
    let (mut dl, mut d, mut du, mut x) =
        (amd_vec::<R, V_>(dl), amd_vec::<R, V_>(d), amd_vec::<R, V_>(du), amd_vec::<R, V_>(x));
    let c = V_::COMPLEX;
    for b in 0..count {
        let at = |i: usize| i * stride + b;
        match alg {
            1 => {
                let (mut c1, mut x1) = (vec![Amd::zero(c); m], vec![Amd::zero(c); m]);
                c1[0] = du[at(0)].div(d[at(0)]);
                x1[0] = x[at(0)].div(d[at(0)]);
                for k in 1..m {
                    let s = at(k);
                    let den = d[s].sub_mul(c1[k - 1], dl[s]);
                    c1[k] = du[s].div(den);
                    x1[k] = x[s].sub_mul(x1[k - 1], dl[s]).div(den);
                }
                x[at(m - 1)] = x1[m - 1];
                for k in (0..m - 1).rev() {
                    x[at(k)] = x1[k].sub_mul(c1[k], x[at(k + 1)]);
                }
            }
            2 => {
                let (mut u2, mut p) = (vec![Amd::zero(c); m], vec![0usize; m]);
                for k in 0..m - 1 {
                    let (ik, ik1) = (at(k), at(k + 1));
                    let (ak1, bk) = (dl[ik1], d[ik]);
                    let l = if bk.abs() < ak1.abs() {
                        let (bk1, ck, ck1, dk) = (d[ik1], du[ik], du[ik1], u2[k]);
                        d[ik] = ak1;
                        du[ik] = bk1;
                        u2[k] = ck1;
                        d[ik1] = ck;
                        du[ik1] = dk;
                        let pk = p[k];
                        p[k] = k + 1;
                        p[k + 1] = pk;
                        x.swap(ik, ik1);
                        bk.div(ak1)
                    } else {
                        p[k + 1] = k + 1;
                        ak1.div(bk)
                    };
                    dl[ik1] = l;
                    d[ik1] = d[ik1].sub_mul(l, du[ik]);
                    du[ik1] = du[ik1].sub_mul(l, u2[k]);
                }
                let mut start = 0;
                for k in 1..m {
                    if p[k] <= k {
                        let mut t = Amd::zero(c);
                        for s in start..k {
                            t = t.sub_mul(dl[at(s + 1)], x[at(s)]);
                        }
                        x[at(k)] = x[at(k)].add(t);
                        start = k;
                    }
                }
                tri_back(m, at, &d, &du, &u2, &mut x);
            }
            _ => {
                let mut r2 = vec![Amd::zero(c); m];
                #[allow(clippy::needless_range_loop)] // rows i and i + 1 of several arrays
                for i in 0..m - 1 {
                    let (ik, ik1) = (at(i), at(i + 1));
                    let (ak1, bk, bk1, ck, ck1) = (dl[ik1], d[ik], d[ik1], du[ik], du[ik1]);
                    let radius = Amd::dot2(bk, bk.conj(), ak1, ak1.conj()).sqrt_abs();
                    let (cs, sn) = (bk.conj().div(radius), ak1.conj().div(radius));
                    d[ik] = Amd::rot_i(bk, ak1, cs, sn);
                    d[ik1] = Amd::rot_j(ck, bk1, cs, sn);
                    du[ik] = Amd::rot_i(ck, bk1, cs, sn);
                    du[ik1] = ck1.mul(cs.conj());
                    r2[i] = ck1.mul(sn);
                    let (xk, xk1) = (x[ik], x[ik1]);
                    x[ik] = Amd::rot_i(xk, xk1, cs, sn);
                    x[ik1] = Amd::rot_j(xk, xk1, cs, sn);
                }
                tri_back(m, at, &d, &du, &r2, &mut x);
            }
        }
    }
    x.iter().map(|v| v.to()).collect()
}

/// rocSPARSE's gpsv_interleaved_batch on the CPU (gpsv_interleaved_batch_device.h): Householder QR for real
/// values, Givens QR for complex ones; the right-hand sides' solutions. `a` holds ds, dl, d, du, dw.
pub fn gpsv_interleaved_rocsparse<R: Re, V_: V>(
    m: usize,
    count: usize,
    stride: usize,
    a: [&[V_]; 5],
    x: &[V_],
) -> Vec<V_> {
    let [mut ds, mut dl, mut d, mut du, mut dw] = a.map(amd_vec::<R, V_>);
    let mut x = amd_vec::<R, V_>(x);
    let c = V_::COMPLEX;
    let z = Amd::<R>::zero(c);
    for b in 0..count {
        let at = |i: usize| i * stride + b;
        if !c {
            let (mut t1, mut t2) = (vec![z; m], vec![z; m]);
            let mut bb: Vec<Amd<R>> = (0..m).map(|k| x[at(k)]).collect();
            let two = Amd::re(R::of(2.0), false);
            for row in 0..m - 1 {
                let last = row == m - 2;
                let (p0, p1) = (at(row), at(row + 1));
                let (dlp1, dp1, dup1, dwp1, bp1) = (dl[p1], d[p1], du[p1], dw[p1], bb[row + 1]);
                let (mut dsp2, mut dlp2, mut dp2, mut dup2, mut dwp2, mut bp2) = (z, z, z, z, z, z);
                if !last {
                    let p2 = at(row + 2);
                    (dsp2, dlp2, dp2, dup2, dwp2, bp2) = (ds[p2], dl[p2], d[p2], du[p2], dw[p2], bb[row + 2]);
                }
                let (mut v1, mut v2) = (dlp1, dsp2);
                let v1v2sq = v1.fma(v1, v2.mul(v2));
                if v1v2sq.is_zero() {
                    continue;
                }
                let diag = d[p0];
                let val = Amd::re(diag.fma(diag, v1v2sq).x.sqrt(), false);
                let aii = if diag.x > R::of(0.0) { diag.add(val) } else { diag.sub(val) };
                v1 = v1.div(aii);
                v2 = v2.div(aii);
                let sq = aii.mul(aii);
                let beta = two.mul(sq).div(v1v2sq.add(sq));
                let tau = two.div(v2.fma(v2, v1.fma(v1, Amd::one(false))));
                let d1 = v2.fma(dsp2, v1.fma(dlp1, diag)).mul(beta);
                let d2 = v2.fma(dlp2, v1.fma(dp1, du[p0])).mul(beta);
                let d3 = v2.fma(dp2, v1.fma(dup1, dw[p0])).mul(beta);
                let d4 = v2.fma(dup2, v1.fma(dwp1, t1[row])).mul(beta);
                let d5 = v2.fma(dwp2, v1.fma(t1[row + 1], t2[row])).mul(beta);
                let fs = v2.fma(bp2, v1.fma(bp1, bb[row])).mul(tau);
                d[p0] = d[p0].sub(d1);
                du[p0] = du[p0].sub(d2);
                dw[p0] = dw[p0].sub(d3);
                t1[row] = t1[row].sub(d4);
                t2[row] = t2[row].sub(d5);
                bb[row] = bb[row].sub(fs);
                dl[p1] = v1;
                d[p1] = d2.neg().fma(v1, dp1);
                du[p1] = d3.neg().fma(v1, dup1);
                dw[p1] = d4.neg().fma(v1, dwp1);
                t1[row + 1] = d5.neg().fma(v1, t1[row + 1]);
                bb[row + 1] = v1.neg().fma(fs, bp1);
                if !last {
                    let p2 = at(row + 2);
                    ds[p2] = v2;
                    dl[p2] = d2.neg().fma(v2, dlp2);
                    d[p2] = d3.neg().fma(v2, dp2);
                    du[p2] = d4.neg().fma(v2, dup2);
                    dw[p2] = d5.neg().fma(v2, dwp2);
                    bb[row + 2] = v2.neg().fma(fs, bp2);
                }
            }
            for row in (0..m).rev() {
                let p0 = at(row);
                let mut sum = z;
                if row + 1 < m {
                    sum = sum.add_mul(du[p0], x[at(row + 1)]);
                }
                if row + 2 < m {
                    sum = sum.add_mul(dw[p0], x[at(row + 2)]);
                }
                if row + 3 < m {
                    sum = sum.add_mul(t1[row], x[at(row + 3)]);
                }
                if row + 4 < m {
                    sum = sum.add_mul(t2[row], x[at(row + 4)]);
                }
                x[p0] = bb[row].sub(sum).div(d[p0]);
            }
            continue;
        }
        let (mut r3, mut r4) = (vec![z; m], vec![z; m]);
        let (ri, rj) = (Amd::rot_i, Amd::rot_j);
        for i in 0..m - 2 {
            let (k0, k1, k2) = (at(i), at(i + 1), at(i + 2));
            let (sk2, lk1, lk2, dk1, dk2) = (ds[k2], dl[k1], dl[k2], d[k1], d[k2]);
            let (uk1, uk2, wk1, wk2) = (du[k1], du[k2], dw[k1], dw[k2]);
            let radius = lk1.fma(lk1.conj(), sk2.mul(sk2.conj())).sqrt_abs();
            let (cs, sn) = (lk1.conj().div(radius), sk2.conj().div(radius));
            let (dl1, d1, du1, dw1) =
                (ri(lk1, sk2, cs, sn), ri(dk1, lk2, cs, sn), ri(uk1, dk2, cs, sn), ri(wk1, uk2, cs, sn));
            dl[k1] = dl1;
            dl[k2] = rj(dk1, lk2, cs, sn);
            d[k1] = d1;
            d[k2] = rj(uk1, dk2, cs, sn);
            du[k1] = du1;
            du[k2] = rj(wk1, uk2, cs, sn);
            dw[k1] = dw1;
            dw[k2] = wk2.mul(cs.conj());
            r3[i + 1] = wk2.mul(sn);
            let (xk1, xk2) = (x[k1], x[k2]);
            x[k1] = ri(xk1, xk2, cs, sn);
            x[k2] = rj(xk1, xk2, cs, sn);
            let (dk, uk, wk, rk, rk1) = (d[k0], du[k0], dw[k0], r3[i], r3[i + 1]);
            let radius = dk.fma(dk.conj(), dl1.mul(dl1.conj())).sqrt_abs();
            let (cs, sn) = (dk.conj().div(radius), dl1.conj().div(radius));
            d[k0] = ri(dk, dl1, cs, sn);
            d[k1] = rj(uk, d1, cs, sn);
            du[k0] = ri(uk, d1, cs, sn);
            du[k1] = rj(wk, du1, cs, sn);
            dw[k0] = ri(wk, du1, cs, sn);
            dw[k1] = rj(rk, dw1, cs, sn);
            r3[i] = ri(rk, dw1, cs, sn);
            r3[i + 1] = rk1.mul(cs.conj());
            r4[i] = rk1.mul(sn);
            let (xk, xk1) = (x[k0], x[k1]);
            x[k0] = ri(xk, xk1, cs, sn);
            x[k1] = rj(xk, xk1, cs, sn);
        }
        let (a_, z_) = (at(m - 2), at(m - 1));
        let (lk1, dk, dk1, uk, uk1, wk, wk1) = (dl[z_], d[a_], d[z_], du[a_], du[z_], dw[a_], dw[z_]);
        let (rk, rk1) = (r3[m - 2], r3[m - 1]);
        let radius = dk.fma(dk.conj(), lk1.mul(lk1.conj())).sqrt_abs();
        let (cs, sn) = (dk.conj().div(radius), lk1.conj().div(radius));
        d[a_] = ri(dk, lk1, cs, sn);
        d[z_] = rj(uk, dk1, cs, sn);
        du[a_] = ri(uk, dk1, cs, sn);
        du[z_] = rj(wk, uk1, cs, sn);
        dw[a_] = ri(wk, uk1, cs, sn);
        dw[z_] = rj(rk, wk1, cs, sn);
        r3[m - 2] = ri(rk, wk1, cs, sn);
        r3[m - 1] = rk1.mul(cs.conj());
        r4[m - 2] = rk1.mul(sn);
        let (xk, xk1) = (x[a_], x[z_]);
        x[a_] = ri(xk, xk1, cs, sn);
        x[z_] = rj(xk, xk1, cs, sn);
        x[z_] = x[z_].div(d[z_]);
        x[a_] = x[a_].sub_mul(du[a_], x[z_]).div(d[a_]);
        let q = at(m - 3);
        x[q] = x[q].sub_mul(du[q], x[a_]).sub_mul(dw[q], x[z_]).div(d[q]);
        if m >= 4 {
            let r = at(m - 4);
            x[r] = x[r].sub_mul(du[r], x[q]).sub_mul(dw[r], x[a_]).sub_mul(r3[m - 4], x[z_]).div(d[r]);
        }
        for i in (0..m.saturating_sub(4)).rev() {
            let k = [0, 1, 2, 3, 4].map(|o| at(i + o));
            let v = x[k[0]].sub_mul(du[k[0]], x[k[1]]).sub_mul(dw[k[0]], x[k[2]]);
            x[k[0]] = v.sub_mul(r3[i], x[k[3]]).sub_mul(r4[i], x[k[4]]).div(d[k[0]]);
        }
    }
    x.iter().map(|v| v.to()).collect()
}

// --- rocSPARSE's gtsv, gtsv_no_pivot and gtsv_no_pivot_strided_batch (cu/gtsv.cu) on the CPU ---

impl<R: Re> Amd<R> {
    /// `a * b - c * d` as hipcc compiles it: one fma on the first product for real values.
    fn dot_diff(a: Self, b: Self, c: Self, d: Self) -> Self {
        if !a.c { a.fma(b, c.mul(d).neg()) } else { a.mul(b).sub(c.mul(d)) }
    }
}

/// gtsv's shape: rows per block, padded rows, spike blocks (rocsparse_gtsv.cpp).
pub fn gtsv_dims(m: usize) -> (usize, usize, usize) {
    let pad = |bd: usize| ((m - 1) / (bd * 256) + 1) * (bd * 256);
    let mut bd = 2;
    let (mut m_pad, mut grid) = (pad(bd), (pad(bd) / bd - 1) / 256 + 1);
    while grid > 512 {
        bd *= 2;
        m_pad = pad(bd);
        grid = (m_pad / bd - 1) / 256 + 1;
    }
    (bd, m_pad, grid.next_power_of_two())
}

/// rocSPARSE's gtsv buffer size of `m` rows, `n` right-hand sides and values of `sz` bytes.
pub fn gtsv_buffer_bytes(m: usize, n: usize, sz: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let r = |b: usize| (b - 1) / 256 * 256 + 256;
    let (_, mp, g) = gtsv_dims(m);
    8 * r(sz * mp) + r(sz * mp * n) + r(sz * 2 * g * n) + 2 * r(sz * 2 * g) + r(4 * mp)
}

/// rocSPARSE's gtsv_no_pivot (`count` = n, `strided` false) or strided batch buffer size.
pub fn np_buffer_bytes(m: usize, count: usize, sz: usize, strided: bool) -> usize {
    if count == 0 || m <= 512 {
        return 0;
    }
    let r = |b: usize| (b - 1) / 256 * 256 + 256;
    let diag = if strided { m * count } else { m };
    6 * r(sz * diag) + 2 * r(sz * m * count)
}

/// One spike reduction step sequence over `bs` blocks' outer values (top i, bottom i + bs).
fn spike_reduce<R: Re>(bs: usize, sw: &mut [Amd<R>], sv: &mut [Amd<R>], srhs: &mut [Amd<R>]) {
    let one = Amd::one(sw[0].c);
    let mut stride = 2;
    while stride <= bs {
        for t in 0..bs / stride {
            let index = stride * t + stride / 2 - 1;
            let (minus, plus) = (index as isize - (stride / 2) as isize, index + stride / 2);
            let mi = (minus + 1) as usize;
            let det = one.div(one.sub_mul(sw[index + 1], sv[index + bs]));
            let (tmp1, tmp2) = (srhs[index + bs], srhs[index + 1]);
            srhs[index + bs] = tmp1.sub_mul(sv[index + bs], tmp2).mul(det);
            srhs[index + 1] = tmp2.sub_mul(tmp1, sw[index + 1]).mul(det);
            srhs[mi] = srhs[mi].sub_mul(sv[mi], srhs[index + 1]);
            srhs[plus + bs] = srhs[plus + bs].sub_mul(sw[plus + bs], srhs[index + bs]);
            sv[index + bs] = det.neg().mul(sv[index + bs].mul(sv[index + 1]));
            sv[index + 1] = det.mul(sv[index + 1]);
            sw[index + 1] = det.neg().mul(sw[index + bs].mul(sw[index + 1]));
            sw[index + bs] = det.mul(sw[index + bs]);
            sw[mi] = sw[mi].sub_mul(sv[mi], sw[index + 1]);
            sv[mi] = sv[mi].neg().mul(sv[index + 1]);
            sv[plus + bs] = sv[plus + bs].sub_mul(sv[index + bs], sw[plus + bs]);
            sw[plus + bs] = sw[plus + bs].neg().mul(sw[index + bs]);
        }
        stride *= 2;
    }
}

/// rocSPARSE's gtsv on the CPU (gtsv_device.h): B (n columns of ldb) solved with the tridiagonal matrix.
#[allow(clippy::too_many_arguments, clippy::needless_range_loop)]
pub fn gtsv_rocsparse<R: Re, V_: V>(
    m: usize,
    n: usize,
    dl: &[V_],
    d: &[V_],
    du: &[V_],
    b: &[V_],
    ldb: usize,
) -> Vec<V_> {
    let c = V_::COMPLEX;
    let (zero, one) = (Amd::<R>::zero(c), Amd::<R>::one(c));
    let (bd, mp, grid) = gtsv_dims(m);
    let nb = mp / bd;
    let last = (bd - 1) * nb;
    // gtsv_pad: input row g of each 256-row block to its transposed place.
    let pad = |src: &[V_], off: usize, fill: Amd<R>| {
        let mut out = vec![zero; mp];
        let per = 256 / bd;
        for g in 0..mp {
            let (bidx, tidx) = (g / 256, g % 256);
            let (wid, lid) = (tidx / per, tidx % per);
            let k = per * bidx + nb * wid + lid;
            let src_g = 256 * bidx + bd * lid + wid;
            if k < mp {
                out[k] = if src_g < m { Amd::of(src[src_g + off]) } else { fill };
            }
        }
        out
    };
    let (a, bb, cc) = (pad(dl, 0, zero), pad(d, 0, one), pad(du, 0, zero));
    let mut rhs: Vec<Vec<Amd<R>>> = (0..n).map(|j| pad(b, j * ldb, zero)).collect();
    let (mut w, mut v, mut mt, mut piv) = (vec![zero; mp], vec![zero; mp], vec![zero; mp], vec![0u8; mp]);
    let dabs = |x: Amd<R>| x.abs().f();
    let kappa = 0.5 * (5f64.sqrt() - 1.0);
    for gid in 0..nb {
        let mut bk = bb[gid];
        w[gid] = a[gid];
        v[gid + last] = cc[gid + last];
        let mut k = 0;
        while k < mp {
            let mut ck = cc[k + gid];
            let (r1, r2) = (k < last, k + nb < last);
            let ak_1 = if r1 { a[k + nb + gid] } else { zero };
            let mut bk_1 = if r1 { bb[k + nb + gid] } else { zero };
            let ck_1 = if r1 { cc[k + nb + gid] } else { zero };
            let ak_2 = if r2 { a[k + 2 * nb + gid] } else { zero };
            let mx = |x: f64, y: f64| if x < y { y } else { x };
            let mut sigma = mx(dabs(ak_1), dabs(ak_2));
            sigma = mx(dabs(bk_1), sigma);
            sigma = mx(dabs(ck), sigma);
            sigma = mx(dabs(ck_1), sigma);
            if dabs(bk) * sigma >= kappa * dabs(ak_1.mul(ck)) || k == last {
                let ibk = one.div(bk);
                bk_1 = bk_1.sub_mul(ak_1.mul(ck), ibk);
                let ak1 = ak_1.mul(ibk);
                ck = ck.mul(ibk);
                let (wk, vk) = (w[k + gid], v[k + gid]);
                w[k + gid] = wk.mul(ibk);
                v[k + gid] = vk.mul(ibk);
                mt[k + gid] = ck;
                piv[k + gid] = 1;
                if r1 {
                    w[k + nb + gid] = w[k + nb + gid].sub_mul(ak1, wk);
                }
                bk = bk_1;
                k += nb;
            } else {
                let det = one.div(Amd::dot_diff(bk, bk_1, ak_1, ck));
                let (wk, wk_1, vk, vk_1) = (w[k + gid], w[k + nb + gid], v[k + gid], v[k + nb + gid]);
                w[k + gid] = Amd::dot_diff(bk_1, wk, ck, wk_1).mul(det);
                v[k + gid] = Amd::dot_diff(bk_1, vk, ck, vk_1).mul(det);
                mt[k + gid] = ck.neg().mul(ck_1).mul(det);
                piv[k + gid] = 2;
                if r1 {
                    w[k + nb + gid] = Amd::dot_diff(bk, wk_1, ak_1, wk).mul(det);
                    v[k + nb + gid] = Amd::dot_diff(bk, vk_1, ak_1, vk).mul(det);
                    mt[k + nb + gid] = bk.mul(ck_1).mul(det);
                    piv[k + nb + gid] = 2;
                }
                let mut bk_2 = zero;
                if r2 {
                    let (p, q) = (ak_1.mul(ak_2).mul(det), bk.mul(ak_2).mul(det));
                    w[k + 2 * nb + gid] = w[k + 2 * nb + gid].add(Amd::dot_diff(p, wk, q, wk_1));
                    bk_2 = bb[k + 2 * nb + gid].sub_mul(ak_2.mul(bk).mul(ck_1), det);
                }
                bk = bk_2;
                k += 2 * nb;
            }
        }
        let mut k = k as isize - nb as isize;
        k -= (nb * piv[k as usize + gid] as usize) as isize;
        while k >= 0 {
            let ku = k as usize;
            if piv[ku + gid] == 1 {
                let t = mt[ku + gid];
                w[ku + gid] = w[ku + gid].sub_mul(t, w[ku + nb + gid]);
                v[ku + gid] = v[ku + gid].sub_mul(t, v[ku + nb + gid]);
                k -= nb as isize;
            } else {
                let (t1, t2) = (mt[ku + gid], mt[ku - nb + gid]);
                w[ku + gid] = w[ku + gid].sub_mul(t1, w[ku + nb + gid]);
                w[ku - nb + gid] = w[ku - nb + gid].sub_mul(t2, w[ku + nb + gid]);
                v[ku + gid] = v[ku + gid].sub_mul(t1, v[ku + nb + gid]);
                v[ku - nb + gid] = v[ku - nb + gid].sub_mul(t2, v[ku + nb + gid]);
                k -= 2 * nb as isize;
            }
        }
    }
    // gtsv_rhs, column by column.
    for r in rhs.iter_mut() {
        for gid in 0..nb {
            let mut bk = bb[gid];
            let mut k = 0;
            while k < mp {
                let ck = cc[k + gid];
                let (r1, r2) = (k < last, k + nb < last);
                let ak_1 = if r1 { a[k + nb + gid] } else { zero };
                let mut bk_1 = if r1 { bb[k + nb + gid] } else { zero };
                let ck_1 = if r1 { cc[k + nb + gid] } else { zero };
                let ak_2 = if r2 { a[k + 2 * nb + gid] } else { zero };
                if piv[k + gid] == 1 || k == last {
                    let ibk = one.div(bk);
                    bk_1 = bk_1.sub_mul(ak_1.mul(ck), ibk);
                    let rk = r[k + gid].mul(ibk);
                    r[k + gid] = rk;
                    if r1 {
                        r[k + nb + gid] = ak_1.neg().fma(rk, r[k + nb + gid]);
                    }
                    bk = bk_1;
                    k += nb;
                } else {
                    let det = one.div(Amd::dot_diff(bk, bk_1, ak_1, ck));
                    let (t1, t2) = (ak_1.mul(ak_2), bk.mul(ak_2));
                    let (rk, rk_1) = (r[k + gid].mul(det), r[k + nb + gid].mul(det));
                    r[k + gid] = Amd::dot_diff(bk_1, rk, ck, rk_1);
                    r[k + nb + gid] = Amd::dot_diff(bk, rk_1, ak_1, rk);
                    let mut bk_2 = zero;
                    if r2 {
                        r[k + 2 * nb + gid] = r[k + 2 * nb + gid].add(Amd::dot_diff(t1, rk, t2, rk_1));
                        bk_2 = bb[k + 2 * nb + gid].sub_mul(ak_2.mul(bk).mul(ck_1), det);
                    }
                    bk = bk_2;
                    k += 2 * nb;
                }
            }
            let mut k = k as isize - nb as isize;
            k -= (nb * piv[k as usize + gid] as usize) as isize;
            while k >= 0 {
                let ku = k as usize;
                if piv[ku + gid] == 1 {
                    r[ku + gid] = mt[ku + gid].neg().fma(r[ku + nb + gid], r[ku + gid]);
                    k -= nb as isize;
                } else {
                    let x = r[ku + nb + gid];
                    r[ku + gid] = mt[ku + gid].neg().fma(x, r[ku + gid]);
                    r[ku - nb + gid] = mt[ku - nb + gid].neg().fma(x, r[ku - nb + gid]);
                    k -= 2 * nb as isize;
                }
            }
        }
    }
    // gtsv_spike, per column and block (w2, v2 the same for every column).
    let (mut w2, mut v2) = (w.clone(), v.clone());
    let mut scratch = vec![vec![zero; 2 * grid]; n];
    let (mut wsc, mut vsc) = (vec![zero; 2 * grid], vec![zero; 2 * grid]);
    for (y, r) in rhs.iter_mut().enumerate() {
        for bidx in 0..grid {
            let (mut sw, mut sv, mut sr) = (vec![zero; 512], vec![zero; 512], vec![zero; 512]);
            for t in 0..256 {
                let gid = t + 256 * bidx;
                if gid < nb {
                    (sw[t], sw[t + 256], sv[t], sv[t + 256]) = (w[gid], w[gid + last], v[gid], v[gid + last]);
                    (sr[t], sr[t + 256]) = (r[gid], r[gid + last]);
                }
            }
            spike_reduce(256, &mut sw, &mut sv, &mut sr);
            for t in 0..256 {
                let gid = t + 256 * bidx;
                if gid < nb {
                    if y == 0 {
                        (w2[gid], w2[gid + last], v2[gid], v2[gid + last]) = (sw[t], sw[t + 256], sv[t], sv[t + 256]);
                    }
                    (r[gid], r[gid + last]) = (sr[t], sr[t + 256]);
                }
            }
            if y == 0 {
                (wsc[bidx], wsc[grid + bidx], vsc[bidx], vsc[grid + bidx]) = (sw[0], sw[511], sv[0], sv[511]);
            }
            (scratch[y][bidx], scratch[y][grid + bidx]) = (sr[0], sr[511]);
        }
    }
    // gtsv_grid.
    if grid >= 2 {
        let bs = grid;
        for s in scratch.iter_mut() {
            let (mut sw, mut sv) = (wsc.clone(), vsc.clone());
            spike_reduce(bs, &mut sw, &mut sv, s);
            let mut stride = bs / 2;
            while stride >= 2 {
                for t in 0..bs / stride {
                    let index = stride * t + stride / 2 - 1;
                    let minus = (index as isize - (stride / 2) as isize).max(0) as usize;
                    let plus = (index + stride / 2 + 1).min(bs - 1);
                    s[index + bs] = s[index + bs].sub_mul(sw[index + bs], s[minus + bs]);
                    s[index + bs] = s[index + bs].sub_mul(sv[index + bs], s[plus]);
                    s[index + 1] = s[index + 1].sub_mul(sw[index + 1], s[minus + bs]);
                    s[index + 1] = s[index + 1].sub_mul(sv[index + 1], s[plus]);
                }
                stride /= 2;
            }
        }
    }
    // gtsv_prop, then gtsv_bsub.
    for (y, r) in rhs.iter_mut().enumerate() {
        let s = &scratch[y];
        for bidx in 0..grid {
            let (mut sw, mut sv, mut sr) = (vec![zero; 512], vec![zero; 512], vec![zero; 514]);
            for t in 0..256 {
                let gid = t + 256 * bidx;
                if gid < nb {
                    (sw[t], sw[t + 256], sv[t], sv[t + 256]) = (w2[gid], w2[gid + last], v2[gid], v2[gid + last]);
                    (sr[t + 1], sr[t + 257]) = (r[gid + last], r[gid]);
                }
            }
            sr[0] = if bidx > 0 { s[bidx + grid - 1] } else { zero };
            sr[513] = if bidx + 1 < grid { s[bidx + 1] } else { zero };
            sr[257] = s[bidx];
            sr[256] = s[bidx + grid];
            let mut stride = 256;
            while stride >= 2 {
                for t in 0..256 / stride {
                    let index = stride * t + stride / 2 - 1;
                    let (minus, plus) = (index as isize - (stride / 2) as isize, index + stride / 2);
                    let mi = (minus + 1) as usize;
                    sr[index + 1] = sr[index + 1].sub_mul(sv[index + 256], sr[plus + 258]);
                    sr[index + 1] = sr[index + 1].sub_mul(sw[index + 256], sr[mi]);
                    sr[index + 258] = sr[index + 258].sub_mul(sv[index + 1], sr[plus + 258]);
                    sr[index + 258] = sr[index + 258].sub_mul(sw[index + 1], sr[mi]);
                }
                stride /= 2;
            }
            for t in 0..256 {
                let gid = t + 256 * bidx;
                if gid < nb {
                    (r[gid], r[gid + last]) = (sr[t + 257], sr[t + 1]);
                }
            }
        }
        for gid in 0..nb {
            let tmp1 = if gid > 0 { r[gid - 1 + last] } else { zero };
            let tmp2 = if gid + bd < mp { r[gid + 1] } else { zero };
            for i in 1..bd - 1 {
                let at = gid + i * nb;
                r[at] = r[at].sub_mul(w2[at], tmp1);
                r[at] = r[at].sub_mul(v2[at], tmp2);
            }
        }
    }
    // gtsv_back.
    let mut out = b.to_vec();
    for (y, r) in rhs.iter().enumerate() {
        for g in 0..mp {
            let k = (g * bd) % mp + (g * bd) / mp;
            if k < m {
                out[k + y * ldb] = r[g].to();
            }
        }
    }
    out
}

/// One PCR step of every row (neighbours clamped to 0 and `last`).
#[allow(clippy::type_complexity)]
fn pcr_step<R: Re>(
    a: &[Amd<R>],
    b: &[Amd<R>],
    c: &[Amd<R>],
    r: &[Amd<R>],
    rows: usize,
    stride: usize,
    last: usize,
) -> (Vec<Amd<R>>, Vec<Amd<R>>, Vec<Amd<R>>, Vec<Amd<R>>) {
    let (mut ta, mut tb, mut tc, mut tr) = (a.to_vec(), b.to_vec(), c.to_vec(), r.to_vec());
    for t in 0..rows {
        let right = (t + stride).min(last);
        let left = t.saturating_sub(stride);
        let k1 = a[t].div(b[left]);
        let k2 = c[t].div(b[right]);
        tb[t] = b[t].sub_mul(c[left], k1).sub_mul(a[right], k2);
        tr[t] = r[t].sub_mul(r[left], k1).sub_mul(r[right], k2);
        ta[t] = a[left].neg().mul(k1);
        tc[t] = c[right].neg().mul(k2);
    }
    (ta, tb, tc, tr)
}

/// The 2 x 2 system of rows i and j into x.
fn solve2<R: Re>(a: &[Amd<R>], b: &[Amd<R>], c: &[Amd<R>], r: &[Amd<R>], x: &mut [Amd<R>], i: usize, j: usize) {
    let one = Amd::one(a[0].c);
    let det = one.div(Amd::dot_diff(b[j], b[i], c[i], a[j]));
    x[i] = Amd::dot_diff(b[j], r[i], c[i], r[j]).mul(det);
    x[j] = Amd::dot_diff(r[j], b[i], r[i], a[j]).mul(det);
}

/// PCR over `n` rows (clamped to `last`), then the 2 x 2 systems (a row without partner below `valid` alone).
fn pcr_solve<R: Re>(mut s: [Vec<Amd<R>>; 4], n: usize, last: usize, valid: usize) -> Vec<Amd<R>> {
    let mut stride = 1;
    while 2 * stride < n {
        let (a, b, c, r) = pcr_step(&s[0], &s[1], &s[2], &s[3], n, stride, last);
        s = [a, b, c, r];
        stride *= 2;
    }
    let [a, b, c, r] = &s;
    let mut x = vec![Amd::zero(a[0].c); n];
    for i in 0..n / 2 {
        if i + stride < valid {
            solve2(a, b, c, r, &mut x, i, i + stride);
        } else {
            x[i] = r[i].div(b[i]);
        }
    }
    x
}

/// Cyclic reduction of 2 * bs rows in place: `steps` reductions from stride 1; the stride they leave.
fn cr_forward<R: Re>(s: &mut [Vec<Amd<R>>; 4], bs: usize, steps: usize) -> usize {
    let (mut stride, mut i) = (1, bs);
    let [a, b, c, r] = s;
    for _ in 0..steps {
        stride <<= 1;
        for t in 0..i {
            let index = stride * t + stride - 1;
            let left = index - stride / 2;
            let right = (index + stride / 2).min(2 * bs - 1);
            let k1 = a[index].div(b[left]);
            let k2 = c[index].div(b[right]);
            b[index] = b[index].sub_mul(c[left], k1).sub_mul(a[right], k2);
            r[index] = r[index].sub_mul(r[left], k1).sub_mul(r[right], k2);
            a[index] = a[left].neg().mul(k1);
            c[index] = c[right].neg().mul(k2);
        }
        i >>= 1;
    }
    stride
}

fn cr_backward<R: Re>(s: &[Vec<Amd<R>>; 4], x: &mut [Amd<R>], steps: usize, mut stride: usize, mut i: usize) {
    let [a, b, c, r] = s;
    for _ in 0..steps {
        for t in 0..i {
            let index = stride * t + stride / 2 - 1;
            let right = index + stride / 2;
            x[index] = if index < stride / 2 {
                r[index].sub_mul(c[index], x[right]).div(b[index])
            } else {
                r[index].sub_mul(a[index], x[index - stride / 2]).sub_mul(c[index], x[right]).div(b[index])
            };
        }
        stride >>= 1;
        i <<= 1;
    }
}

/// One system of `m` rows of gtsv_no_pivot (or a strided batch's) as rocSPARSE solves it; `thomas`: the Thomas
/// stage 2 of gtsv_no_pivot past 65536 rows.
fn np_one<R: Re>(s: [Vec<Amd<R>>; 4], m: usize, thomas: bool) -> Vec<Amd<R>> {
    let c = s[0][0].c;
    let zero = Amd::<R>::zero(c);
    let pow2 = m.is_power_of_two();
    if m <= 512 {
        if pow2 && m >= 128 {
            let bs = m / 2;
            let mut s = s;
            let steps = bs.trailing_zeros() as usize - 5;
            let stride = cr_forward(&mut s, bs, steps);
            let pick = |v: &Vec<Amd<R>>| (0..64).map(|t| v[t * stride + stride - 1]).collect::<Vec<_>>();
            let px = pcr_solve([pick(&s[0]), pick(&s[1]), pick(&s[2]), pick(&s[3])], 64, 63, 64);
            let mut x = vec![zero; m];
            for t in 0..64 {
                x[t * stride + stride - 1] = px[t];
            }
            cr_backward(&s, &mut x, steps, stride, 64);
            return x;
        }
        let bs = m.next_power_of_two().max(if pow2 { 2 } else { 4 });
        let ext = |v: &Vec<Amd<R>>| (0..bs).map(|t| if t < m { v[t] } else { zero }).collect::<Vec<_>>();
        let x = pcr_solve([ext(&s[0]), ext(&s[1]), ext(&s[2]), ext(&s[3])], bs, m - 1, m);
        return x[..m].to_vec();
    }
    let iter = m.ilog2() as usize - 9 + usize::from(!pow2);
    let mut s = s;
    let mut stride = 1;
    for _ in 0..iter {
        let (a, b, cc, r) = pcr_step(&s[0], &s[1], &s[2], &s[3], m, stride, m - 1);
        s = [a, b, cc, r];
        stride *= 2;
    }
    let sub = 1usize << iter;
    let mut x = vec![zero; m];
    if thomas {
        let [a, b, cc, r] = &s;
        let one = Amd::one(c);
        let (mut c1, mut r1) = (vec![zero; m], vec![zero; m]);
        for gid in 0..sub {
            let size = (m - gid - 1) / sub + 1;
            c1[gid] = cc[gid].div(b[gid]);
            r1[gid] = r[gid].div(b[gid]);
            for i in 1..size {
                let (index, minus) = (sub * i + gid, sub * (i - 1) + gid);
                let k = one.div(b[index].sub_mul(c1[minus], a[index]));
                c1[index] = cc[index].mul(k);
                r1[index] = r[index].sub_mul(r1[minus], a[index]).mul(k);
            }
            x[sub * (size - 1) + gid] = r1[sub * (size - 1) + gid];
            for i in (0..size - 1).rev() {
                let (index, plus) = (sub * i + gid, sub * (i + 1) + gid);
                x[index] = r1[index].sub_mul(c1[index], x[plus]);
            }
        }
    } else if pow2 {
        for g in 0..sub {
            let mut t = [0, 1, 2, 3].map(|q| (0..512).map(|i| s[q][sub * i + g]).collect::<Vec<_>>());
            let iterations = 8;
            let stride = cr_forward(&mut t, 256, iterations);
            let mut tx = vec![zero; 512];
            solve2(&t[0], &t[1], &t[2], &t[3], &mut tx, stride - 1, 2 * stride - 1);
            cr_backward(&t, &mut tx, iterations, stride, 2);
            for i in 0..512 {
                x[sub * i + g] = tx[i];
            }
        }
    } else {
        for g in 0..sub {
            let at = |i: usize| if sub * i + g < m { sub * i + g } else { m - sub + g };
            let t = [0, 1, 2, 3].map(|q| (0..512).map(|i| s[q][at(i)]).collect::<Vec<_>>());
            let tx = pcr_solve(t, 512, 511, 512);
            for i in 0..512 {
                if sub * i + g < m {
                    x[sub * i + g] = tx[i];
                }
            }
        }
    }
    x
}

/// rocSPARSE's gtsv_no_pivot on the CPU: B (n columns of ldb) solved with the tridiagonal matrix.
pub fn gtsv_no_pivot_rocsparse<R: Re, V_: V>(
    m: usize,
    n: usize,
    dl: &[V_],
    d: &[V_],
    du: &[V_],
    b: &[V_],
    ldb: usize,
) -> Vec<V_> {
    let mut out = b.to_vec();
    let v = |s: &[V_]| s[..m].iter().map(|&x| Amd::<R>::of(x)).collect::<Vec<_>>();
    for j in 0..n {
        let x = np_one([v(dl), v(d), v(du), v(&b[j * ldb..])], m, m > 65536);
        for (i, xi) in x.iter().enumerate() {
            out[j * ldb + i] = xi.to();
        }
    }
    out
}

/// rocSPARSE's gtsv_no_pivot_strided_batch on the CPU: system k's element i at k * stride + i.
pub fn gtsv_strided_rocsparse<R: Re, V_: V>(
    m: usize,
    count: usize,
    stride: usize,
    dl: &[V_],
    d: &[V_],
    du: &[V_],
    x: &[V_],
) -> Vec<V_> {
    let mut out = x.to_vec();
    let v = |s: &[V_], k: usize| s[k * stride..k * stride + m].iter().map(|&x| Amd::<R>::of(x)).collect::<Vec<_>>();
    for k in 0..count {
        let sol = np_one([v(dl, k), v(d, k), v(du, k), v(x, k)], m, false);
        for (i, xi) in sol.iter().enumerate() {
            out[k * stride + i] = xi.to();
        }
    }
    out
}
