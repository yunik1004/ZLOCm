//! Helpers of the hipSOLVER tests: the four element types seen as complex doubles, column-major matrices of complex
//! doubles with the CPU arithmetic the references need, and device buffers. Included with
//! `#[path = "common/lapack.rs"]` (after `common/cuda.rs` as `cuda`).
#![allow(dead_code)]

use super::cuda::{download, upload};
use std::ops::{Add, Div, Mul, Neg, Sub};
use zlocm_solver_sys::{hipDoubleComplex, hipFloatComplex};

/// A complex double.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

pub const fn c(re: f64, im: f64) -> C {
    C { re, im }
}

impl C {
    pub fn conj(self) -> C {
        c(self.re, -self.im)
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn scale_by(self, s: f64) -> C {
        c(self.re * s, self.im * s)
    }
    pub fn sqrt(self) -> C {
        let r = self.abs();
        let re = ((r + self.re) / 2.0).max(0.0).sqrt();
        let im = ((r - self.re) / 2.0).max(0.0).sqrt();
        c(re, if self.im < 0.0 { -im } else { im })
    }
}

impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        c(self.re + o.re, self.im + o.im)
    }
}
impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        c(self.re - o.re, self.im - o.im)
    }
}
impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        c(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}
impl Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        let d = o.re * o.re + o.im * o.im;
        c((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
}
impl Neg for C {
    type Output = C;
    fn neg(self) -> C {
        c(-self.re, -self.im)
    }
}

/// One of hipSOLVER's element types.
pub trait El: Copy + Default + std::fmt::Debug + 'static {
    /// Its real type.
    type Re: Copy + Default + std::fmt::Debug + 'static;
    const COMPLEX: bool;
    /// The tolerance of results relative to their scale.
    const TOL: f64;
    fn to(self) -> C;
    fn of(v: C) -> Self;
    fn re(v: f64) -> Self::Re;
    fn re_to(v: Self::Re) -> f64;
}

impl El for f32 {
    type Re = f32;
    const COMPLEX: bool = false;
    const TOL: f64 = 2e-4;
    fn to(self) -> C {
        c(self as f64, 0.0)
    }
    fn of(v: C) -> Self {
        v.re as f32
    }
    fn re(v: f64) -> f32 {
        v as f32
    }
    fn re_to(v: f32) -> f64 {
        v as f64
    }
}

impl El for f64 {
    type Re = f64;
    const COMPLEX: bool = false;
    const TOL: f64 = 1e-10;
    fn to(self) -> C {
        c(self, 0.0)
    }
    fn of(v: C) -> Self {
        v.re
    }
    fn re(v: f64) -> f64 {
        v
    }
    fn re_to(v: f64) -> f64 {
        v
    }
}

impl El for hipFloatComplex {
    type Re = f32;
    const COMPLEX: bool = true;
    const TOL: f64 = 2e-4;
    fn to(self) -> C {
        c(self.x as f64, self.y as f64)
    }
    fn of(v: C) -> Self {
        Self { x: v.re as f32, y: v.im as f32 }
    }
    fn re(v: f64) -> f32 {
        v as f32
    }
    fn re_to(v: f32) -> f64 {
        v as f64
    }
}

impl El for hipDoubleComplex {
    type Re = f64;
    const COMPLEX: bool = true;
    const TOL: f64 = 1e-10;
    fn to(self) -> C {
        c(self.x, self.y)
    }
    fn of(v: C) -> Self {
        Self { x: v.re, y: v.im }
    }
    fn re(v: f64) -> f64 {
        v
    }
    fn re_to(v: f64) -> f64 {
        v
    }
}

/// A column-major matrix of complex doubles.
#[derive(Clone, Debug, PartialEq)]
pub struct Mat {
    pub m: usize,
    pub n: usize,
    pub v: Vec<C>,
}

impl Mat {
    pub fn zeros(m: usize, n: usize) -> Mat {
        Mat { m, n, v: vec![C::default(); m * n] }
    }
    pub fn eye(n: usize) -> Mat {
        let mut a = Mat::zeros(n, n);
        for i in 0..n {
            a[(i, i)] = c(1.0, 0.0);
        }
        a
    }
    /// Entries in [-1, 1) (imaginary parts only for complex `T`), the same for a seed on every run.
    pub fn random<T: El>(m: usize, n: usize, seed: u32) -> Mat {
        let mut s = seed.wrapping_mul(2_654_435_761).wrapping_add(12345);
        let mut next = || {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (s >> 8) as f64 / (1 << 23) as f64 - 1.0
        };
        let v = (0..m * n)
            .map(|_| {
                let re = next();
                let im = next();
                c(re, if T::COMPLEX { im } else { 0.0 })
            })
            .collect();
        Mat { m, n, v }
    }
    /// A Hermitian positive definite matrix: `A A^H + n I`.
    pub fn hpd<T: El>(n: usize, seed: u32) -> Mat {
        let a = Mat::random::<T>(n, n, seed);
        let mut h = a.mul(&a.h());
        for i in 0..n {
            h[(i, i)] = h[(i, i)] + c(n as f64, 0.0);
            h[(i, i)].im = 0.0;
        }
        h
    }
    /// A Hermitian matrix: `(A + A^H) / 2`.
    pub fn herm<T: El>(n: usize, seed: u32) -> Mat {
        let a = Mat::random::<T>(n, n, seed);
        let mut h = a.add(&a.h()).scale(0.5);
        for i in 0..n {
            h[(i, i)].im = 0.0;
        }
        h
    }
    /// The conjugate transpose.
    pub fn h(&self) -> Mat {
        let mut t = Mat::zeros(self.n, self.m);
        for i in 0..self.m {
            for j in 0..self.n {
                t[(j, i)] = self[(i, j)].conj();
            }
        }
        t
    }
    /// The transpose.
    pub fn t(&self) -> Mat {
        let mut t = Mat::zeros(self.n, self.m);
        for i in 0..self.m {
            for j in 0..self.n {
                t[(j, i)] = self[(i, j)];
            }
        }
        t
    }
    pub fn mul(&self, b: &Mat) -> Mat {
        assert_eq!(self.n, b.m);
        let mut r = Mat::zeros(self.m, b.n);
        for j in 0..b.n {
            for k in 0..self.n {
                let bkj = b[(k, j)];
                for i in 0..self.m {
                    r[(i, j)] = r[(i, j)] + self[(i, k)] * bkj;
                }
            }
        }
        r
    }
    pub fn add(&self, b: &Mat) -> Mat {
        Mat { m: self.m, n: self.n, v: self.v.iter().zip(&b.v).map(|(x, y)| *x + *y).collect() }
    }
    pub fn sub(&self, b: &Mat) -> Mat {
        Mat { m: self.m, n: self.n, v: self.v.iter().zip(&b.v).map(|(x, y)| *x - *y).collect() }
    }
    pub fn scale(&self, s: f64) -> Mat {
        Mat { m: self.m, n: self.n, v: self.v.iter().map(|x| *x * c(s, 0.0)).collect() }
    }
    pub fn cscale(&self, s: C) -> Mat {
        Mat { m: self.m, n: self.n, v: self.v.iter().map(|x| *x * s).collect() }
    }
    pub fn norm(&self) -> f64 {
        self.v.iter().map(|x| x.abs() * x.abs()).sum::<f64>().sqrt()
    }
    /// Rows `r0..r1`, columns `c0..c1`.
    pub fn block(&self, r0: usize, r1: usize, c0: usize, c1: usize) -> Mat {
        let mut b = Mat::zeros(r1 - r0, c1 - c0);
        for j in c0..c1 {
            for i in r0..r1 {
                b[(i - r0, j - c0)] = self[(i, j)];
            }
        }
        b
    }
    /// The upper (or lower) triangle, the rest zero.
    pub fn triangle(&self, upper: bool) -> Mat {
        let mut t = self.clone();
        for j in 0..self.n {
            for i in 0..self.m {
                if (upper && i > j) || (!upper && i < j) {
                    t[(i, j)] = C::default();
                }
            }
        }
        t
    }
    /// The Hermitian matrix whose `upper` (or lower) triangle `self` holds.
    pub fn hermitian_from(&self, upper: bool) -> Mat {
        let mut h = self.clone();
        for j in 0..self.n {
            for i in 0..self.n {
                if (upper && i > j) || (!upper && i < j) {
                    h[(i, j)] = self[(j, i)].conj();
                }
            }
            h[(j, j)].im = 0.0;
        }
        h
    }
    /// The symmetric (not conjugated) matrix whose `upper` (or lower) triangle `self` holds.
    pub fn symmetric_from(&self, upper: bool) -> Mat {
        let mut h = self.clone();
        for j in 0..self.n {
            for i in 0..self.n {
                if (upper && i > j) || (!upper && i < j) {
                    h[(i, j)] = self[(j, i)];
                }
            }
        }
        h
    }
    /// Element-wise as `T`, with leading dimension `ld` (padding zero).
    pub fn to<T: El>(&self, ld: usize) -> Vec<T> {
        let mut out = vec![T::default(); ld * self.n.max(1)];
        for j in 0..self.n {
            for i in 0..self.m {
                out[i + j * ld] = T::of(self[(i, j)]);
            }
        }
        out
    }
    /// The `m` x `n` matrix of `v` with leading dimension `ld`.
    pub fn from<T: El>(v: &[T], m: usize, n: usize, ld: usize) -> Mat {
        let mut a = Mat::zeros(m, n);
        for j in 0..n {
            for i in 0..m {
                a[(i, j)] = v[i + j * ld].to();
            }
        }
        a
    }
    /// Columns permuted by `perm`, column `j` of the result being column `perm[j]`.
    pub fn columns(&self, perm: &[usize]) -> Mat {
        let mut r = Mat::zeros(self.m, perm.len());
        for (j, &p) in perm.iter().enumerate() {
            for i in 0..self.m {
                r[(i, j)] = self[(i, p)];
            }
        }
        r
    }
    /// The inverse, by Gauss-Jordan elimination with partial pivoting.
    pub fn inverse(&self) -> Mat {
        let n = self.n;
        let (mut a, mut inv) = (self.clone(), Mat::eye(n));
        for k in 0..n {
            let p = (k..n).max_by(|&x, &y| a[(x, k)].abs().total_cmp(&a[(y, k)].abs())).unwrap();
            for j in 0..n {
                a.v.swap(k + j * n, p + j * n);
                inv.v.swap(k + j * n, p + j * n);
            }
            let d = a[(k, k)];
            for j in 0..n {
                a[(k, j)] = a[(k, j)] / d;
                inv[(k, j)] = inv[(k, j)] / d;
            }
            for i in 0..n {
                if i != k {
                    let f = a[(i, k)];
                    for j in 0..n {
                        a[(i, j)] = a[(i, j)] - f * a[(k, j)];
                        inv[(i, j)] = inv[(i, j)] - f * inv[(k, j)];
                    }
                }
            }
        }
        inv
    }
}

impl std::ops::Index<(usize, usize)> for Mat {
    type Output = C;
    fn index(&self, (i, j): (usize, usize)) -> &C {
        &self.v[i + j * self.m]
    }
}

impl std::ops::IndexMut<(usize, usize)> for Mat {
    fn index_mut(&mut self, (i, j): (usize, usize)) -> &mut C {
        &mut self.v[i + j * self.m]
    }
}

/// Asserts `got` is `want` within `tol` relative to `want`'s norm (at least 1).
#[track_caller]
pub fn assert_close(got: &Mat, want: &Mat, tol: f64, what: &str) {
    assert_eq!((got.m, got.n), (want.m, want.n), "{what}: shape");
    let err = got.sub(want).norm() / want.norm().max(1.0);
    assert!(
        err <= tol,
        "{what}: relative error {err:e} > {tol:e}\ngot  {:?}\nwant {:?}",
        &got.v[..got.v.len().min(6)],
        &want.v[..want.v.len().min(6)]
    );
}

/// Asserts the columns of `q` (m x k) are orthonormal.
#[track_caller]
pub fn assert_orthonormal(q: &Mat, tol: f64, what: &str) {
    assert_close(&q.h().mul(q), &Mat::eye(q.n), tol, what);
}

/// LAPACK's Householder vector convention: `Q = H(1) ... H(k)` with `H(i) = I - tau(i) v v^H`, `v(i) = 1`, `v(i+1:)`
/// below the diagonal of column `i` of `a` (from row `i + offset`), as geqrf, orgqr and gebrd's Q store them.
pub fn householder_q(a: &Mat, tau: &[C], m: usize, offset: usize) -> Mat {
    let mut q = Mat::eye(m);
    for (i, &t) in tau.iter().enumerate() {
        let mut v = Mat::zeros(m, 1);
        if i + offset >= m {
            continue;
        }
        v[(i + offset, 0)] = c(1.0, 0.0);
        for r in i + offset + 1..m {
            v[(r, 0)] = a[(r, i)];
        }
        let h = Mat::eye(m).sub(&v.mul(&v.h()).cscale(t));
        q = q.mul(&h);
    }
    q
}

/// The diagonal matrix of `v`.
pub fn diag(v: &[C]) -> Mat {
    let mut d = Mat::zeros(v.len(), v.len());
    for (i, &x) in v.iter().enumerate() {
        d[(i, i)] = x;
    }
    d
}

/// Device memory holding a copy of `data`, freed on drop unless taken.
pub struct Dev<T: Copy + Default> {
    pub ptr: u64,
    pub len: usize,
    _t: std::marker::PhantomData<T>,
}

impl<T: Copy + Default> Dev<T> {
    pub fn new(data: &[T]) -> Self {
        Self { ptr: upload(data), len: data.len(), _t: std::marker::PhantomData }
    }
    pub fn zeros(len: usize) -> Self {
        Self::new(&vec![T::default(); len.max(1)])
    }
    pub fn p(&self) -> *mut T {
        self.ptr as *mut T
    }
    /// The contents, once the device's work is done.
    pub fn get(self) -> Vec<T> {
        let (p, n) = (self.ptr, self.len);
        std::mem::forget(self);
        download(p, n)
    }
}

impl<T: Copy + Default> Drop for Dev<T> {
    fn drop(&mut self) {
        super::cuda::free(self.ptr);
    }
}

/// |re| + |im|, which LAPACK's pivoting compares for complex matrices.
pub fn cabs1(x: C) -> f64 {
    x.re.abs() + x.im.abs()
}

/// LU with partial pivoting on the CPU, as LAPACK's getrf: the factors in one matrix and the 1-based pivots.
pub fn lu_cpu(a: &Mat) -> (Mat, Vec<i32>) {
    let (m, n) = (a.m, a.n);
    let mut a = a.clone();
    let mut piv = vec![];
    for k in 0..m.min(n) {
        let mut p = k;
        for i in k + 1..m {
            if cabs1(a[(i, k)]) > cabs1(a[(p, k)]) {
                p = i;
            }
        }
        piv.push(p as i32 + 1);
        for j in 0..n {
            a.v.swap(k + j * m, p + j * m);
        }
        let d = a[(k, k)];
        for i in k + 1..m {
            a[(i, k)] = a[(i, k)] / d;
        }
        for j in k + 1..n {
            let akj = a[(k, j)];
            for i in k + 1..m {
                a[(i, j)] = a[(i, j)] - a[(i, k)] * akj;
            }
        }
    }
    (a, piv)
}

/// The Cholesky factor `L` (`A = L L^H`) of a Hermitian positive definite matrix.
pub fn cholesky_cpu(a: &Mat) -> Mat {
    let n = a.n;
    let mut l = Mat::zeros(n, n);
    for j in 0..n {
        let mut d = a[(j, j)].re;
        for k in 0..j {
            d -= l[(j, k)].abs().powi(2);
        }
        let d = d.sqrt();
        l[(j, j)] = c(d, 0.0);
        for i in j + 1..n {
            let mut s = a[(i, j)];
            for k in 0..j {
                s = s - l[(i, k)] * l[(j, k)].conj();
            }
            l[(i, j)] = s / c(d, 0.0);
        }
    }
    l
}

/// The singular values of `a`, descending, by one-sided Jacobi.
pub fn singular_values(a: &Mat) -> Vec<f64> {
    let mut a = if a.m >= a.n { a.clone() } else { a.h() };
    let (m, n) = (a.m, a.n);
    for _sweep in 0..60 {
        let mut off = 0f64;
        for p in 0..n {
            for q in p + 1..n {
                let (mut alpha, mut beta, mut gamma) = (0.0, 0.0, C::default());
                for i in 0..m {
                    alpha += a[(i, p)].abs().powi(2);
                    beta += a[(i, q)].abs().powi(2);
                    gamma = gamma + a[(i, p)].conj() * a[(i, q)];
                }
                let g = gamma.abs();
                if g <= 1e-300 || g <= 1e-15 * (alpha * beta).sqrt() {
                    continue;
                }
                off = off.max(g / (alpha * beta).sqrt());
                let phase = gamma / c(g, 0.0);
                let zeta = (beta - alpha) / (2.0 * g);
                let t = zeta.signum() / (zeta.abs() + (1.0 + zeta * zeta).sqrt());
                let cs = 1.0 / (1.0 + t * t).sqrt();
                let sn = cs * t;
                for i in 0..m {
                    let ap = a[(i, p)];
                    let aq = a[(i, q)] * phase.conj();
                    a[(i, p)] = ap * c(cs, 0.0) - aq * c(sn, 0.0);
                    a[(i, q)] = ap * c(sn, 0.0) + aq * c(cs, 0.0);
                }
            }
        }
        if off < 1e-15 {
            break;
        }
    }
    let mut s: Vec<f64> = (0..n).map(|j| (0..m).map(|i| a[(i, j)].abs().powi(2)).sum::<f64>().sqrt()).collect();
    s.sort_by(|x, y| y.total_cmp(x));
    s
}

/// The eigenvalues of a Hermitian matrix, ascending: the singular values of it shifted to be positive definite.
pub fn eigenvalues(h: &Mat) -> Vec<f64> {
    let shift = h.norm() + 1.0;
    let mut w: Vec<f64> = singular_values(&h.add(&Mat::eye(h.n).scale(shift))).iter().map(|s| s - shift).collect();
    w.sort_by(|x, y| x.total_cmp(y));
    w
}

/// Asserts `got` is `want` element-wise within `tol` relative to the largest magnitude (at least 1).
#[track_caller]
pub fn assert_values(got: &[f64], want: &[f64], tol: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: count");
    let scale = want.iter().fold(1f64, |m, x| m.max(x.abs()));
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= tol * scale, "{what}: {got:?} != {want:?}");
    }
}

/// `A` from the Bunch-Kaufman factors of LAPACK's sytrf (`upper`: `A = U D U^T`, else `A = L D L^T`; symmetric,
/// not Hermitian): `f` the factored matrix, `ipiv` its 1-based pivots (negative for 2 x 2 blocks).
pub fn sytrf_product(f: &Mat, ipiv: &[i32], upper: bool) -> Mat {
    let n = f.n;
    // The blocks: (first index, size), in the order the factorization made them.
    let mut blocks = vec![];
    if upper {
        let mut k = n as isize - 1;
        while k >= 0 {
            let s = if ipiv[k as usize] > 0 { 1 } else { 2 };
            blocks.push((k as usize + 1 - s, s));
            k -= s as isize;
        }
    } else {
        let mut k = 0;
        while k < n {
            let s = if ipiv[k] > 0 { 1 } else { 2 };
            blocks.push((k, s));
            k += s;
        }
    }
    let mut d = Mat::zeros(n, n);
    for &(k, s) in &blocks {
        for i in k..k + s {
            for j in k..k + s {
                let (r, cl) = if (upper && i <= j) || (!upper && i >= j) { (i, j) } else { (j, i) };
                d[(i, j)] = f[(r, cl)];
            }
        }
    }
    // A = P1 M1 P2 M2 ... D ... M2^T P2^T M1^T P1^T: the last block's factor innermost.
    let mut a = d;
    for &(k, s) in blocks.iter().rev() {
        let mut mk = Mat::eye(n);
        for j in k..k + s {
            let rows: Vec<usize> = if upper { (0..k).collect() } else { (k + s..n).collect() };
            for i in rows {
                mk[(i, j)] = f[(i, j)];
            }
        }
        a = mk.mul(&a).mul(&mk.t());
        let p = if s == 1 { ipiv[k] as usize - 1 } else { (-ipiv[k]) as usize - 1 };
        let swapped = if upper { k } else { k + s - 1 };
        let swapped = if s == 1 { k } else { swapped };
        let mut perm = Mat::eye(n);
        perm.v.swap(swapped + swapped * n, p + swapped * n);
        perm.v.swap(p + p * n, swapped + p * n);
        a = perm.mul(&a).mul(&perm.t());
    }
    a
}
