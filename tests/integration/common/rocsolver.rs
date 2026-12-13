//! Helpers of zlocm-rocsolver's tests: the library's functions by name, device batches of matrices in every form
//! rocSOLVER takes them, and CPU references in complex double precision. Included with
//! `#[path = "common/rocsolver.rs"]` after `common/cuda.rs` as `cuda` and a rocBLAS as `rocblas`: the stand-in of
//! `common/rocblas_mock.rs` or zlocm's rocBLAS (`common/rocblas_zlocm.rs`), whose handle functions the library
//! resolves from the process (the test binaries export them with -rdynamic).
#![allow(dead_code, clippy::missing_safety_doc, clippy::too_many_arguments)]

use super::cuda::*;
#[allow(unused_imports)] // size_query: for the tests that use it
pub use super::rocblas::{Handle, size_query};
use std::ptr::null_mut;
use std::sync::Mutex;
use zlocm_cuda::{CUDA_SUCCESS, driver};

/// The tests share the GPU's context; each takes this lock (cuSOLVER's handles are per thread anyway).
pub static GPU: Mutex<()> = Mutex::new(());

/// A handle with device 0's context current; the test fails without a device.
pub fn handle() -> Option<Handle> {
    if !context() {
        return None;
    }
    let mut h = null_mut();
    let create = call::<unsafe extern "C" fn(*mut Handle) -> u32>("rocsolver_create_handle");
    assert_eq!(unsafe { create(&mut h) }, 0);
    Some(h)
}

/// The library's exported function `name`, as the function pointer type F. With ZLOCM_ROCSOLVER_TEST_CALLS set to a
/// file path, appends `name` to that file (tests/README.md: checking that the tests call every function).
pub fn call<F: Copy>(name: &str) -> F {
    let p = zlocm_rocsolver::entry_point(name).unwrap_or_else(|| panic!("{name} is not exported"));
    if let Some(path) = std::env::var_os("ZLOCM_ROCSOLVER_TEST_CALLS") {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
        writeln!(f, "{name}").unwrap();
    }
    assert_eq!(size_of::<F>(), size_of::<*const ()>());
    unsafe { std::mem::transmute_copy(&p) }
}

/// Calls `name` with the signature written as `fn(types) -> u32` and the arguments, returning its status.
#[macro_export]
macro_rules! rs {
    ($name:expr, ($($t:ty),*) ; $($a:expr),* $(,)?) => {{
        // A safe function pointer: the tests pass the function valid arguments (call's caveat).
        let f = $crate::rocsolver::call::<extern "C" fn($($t),*) -> u32>(&$name);
        f($($a),*)
    }};
}

// ---------------------------------------------------------------------------------------------------------------
// Numbers

/// Complex double, the references' number.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Z {
    pub re: f64,
    pub im: f64,
}

pub const fn z(re: f64, im: f64) -> Z {
    Z { re, im }
}

impl std::ops::Add for Z {
    type Output = Z;
    fn add(self, o: Z) -> Z {
        z(self.re + o.re, self.im + o.im)
    }
}
impl std::ops::Sub for Z {
    type Output = Z;
    fn sub(self, o: Z) -> Z {
        z(self.re - o.re, self.im - o.im)
    }
}
impl std::ops::Mul for Z {
    type Output = Z;
    fn mul(self, o: Z) -> Z {
        z(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}
impl std::ops::Div for Z {
    type Output = Z;
    fn div(self, o: Z) -> Z {
        let d = o.re * o.re + o.im * o.im;
        z((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
}
impl std::ops::Neg for Z {
    type Output = Z;
    fn neg(self) -> Z {
        z(-self.re, -self.im)
    }
}
impl Z {
    pub fn conj(self) -> Z {
        z(self.re, -self.im)
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn abs1(self) -> f64 {
        self.re.abs() + self.im.abs()
    }
    pub fn r(x: f64) -> Z {
        z(x, 0.0)
    }
}

/// A complex single in rocSOLVER's layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C32 {
    pub re: f32,
    pub im: f32,
}

/// A complex double in rocSOLVER's layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C64 {
    pub re: f64,
    pub im: f64,
}

/// An element type of the library's arrays.
pub trait S: Copy + Default + std::fmt::Debug + 'static {
    type R: S<R = Self::R> + Into<f64>;
    /// The precision's letter in the functions' names.
    const P: &'static str;
    const COMPLEX: bool;
    /// The precision's machine epsilon.
    const EPS: f64;
    fn to(self) -> Z;
    fn from(z: Z) -> Self;
}

impl S for f32 {
    type R = f32;
    const P: &'static str = "s";
    const COMPLEX: bool = false;
    const EPS: f64 = f32::EPSILON as f64;
    fn to(self) -> Z {
        Z::r(self as f64)
    }
    fn from(z: Z) -> Self {
        z.re as f32
    }
}
impl S for f64 {
    type R = f64;
    const P: &'static str = "d";
    const COMPLEX: bool = false;
    const EPS: f64 = f64::EPSILON;
    fn to(self) -> Z {
        Z::r(self)
    }
    fn from(z: Z) -> Self {
        z.re
    }
}
impl S for C32 {
    type R = f32;
    const P: &'static str = "c";
    const COMPLEX: bool = true;
    const EPS: f64 = f32::EPSILON as f64;
    fn to(self) -> Z {
        z(self.re as f64, self.im as f64)
    }
    fn from(v: Z) -> Self {
        C32 { re: v.re as f32, im: v.im as f32 }
    }
}
impl S for C64 {
    type R = f64;
    const P: &'static str = "z";
    const COMPLEX: bool = true;
    const EPS: f64 = f64::EPSILON;
    fn to(self) -> Z {
        z(self.re, self.im)
    }
    fn from(v: Z) -> Self {
        C64 { re: v.re, im: v.im }
    }
}

/// Integer types of rocSOLVER's APIs: rocblas_int and the _64 API's int64_t.
pub trait I: Copy + Default + std::fmt::Debug + PartialEq + 'static {
    /// The function name suffix of the API.
    const SUFFIX: &'static str;
    fn i(v: i64) -> Self;
    fn v(self) -> i64;
}
impl I for i32 {
    const SUFFIX: &'static str = "";
    fn i(v: i64) -> Self {
        v as i32
    }
    fn v(self) -> i64 {
        self as i64
    }
}
impl I for i64 {
    const SUFFIX: &'static str = "_64";
    fn i(v: i64) -> Self {
        v
    }
    fn v(self) -> i64 {
        self
    }
}

/// A deterministic pseudo-random source.
pub struct Rng(pub u64);

impl Rng {
    pub fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    }
    /// A random element of T's kind (complex or real).
    pub fn z<T: S>(&mut self) -> Z {
        if T::COMPLEX { z(self.f(), self.f()) } else { Z::r(self.f()) }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Matrices: column-major, complex double on the host.

#[derive(Clone, Debug)]
pub struct M {
    pub r: usize,
    pub c: usize,
    pub a: Vec<Z>,
}

impl M {
    pub fn zeros(r: usize, c: usize) -> M {
        M { r, c, a: vec![Z::default(); r * c] }
    }
    pub fn eye(n: usize) -> M {
        let mut m = M::zeros(n, n);
        for i in 0..n {
            m[(i, i)] = Z::r(1.0);
        }
        m
    }
    pub fn random<T: S>(r: usize, c: usize, rng: &mut Rng) -> M {
        M { r, c, a: (0..r * c).map(|_| rng.z::<T>()).collect() }
    }
    /// A random Hermitian matrix.
    pub fn hermitian<T: S>(n: usize, rng: &mut Rng) -> M {
        let x = M::random::<T>(n, n, rng);
        let mut h = x.add(&x.h());
        for i in 0..n {
            h[(i, i)] = Z::r(h[(i, i)].re);
        }
        h
    }
    /// A random Hermitian positive definite matrix.
    pub fn hpd<T: S>(n: usize, rng: &mut Rng) -> M {
        let x = M::random::<T>(n, n, rng);
        let mut h = x.h().mul(&x);
        for i in 0..n {
            h[(i, i)] = Z::r(h[(i, i)].re + n as f64);
        }
        h
    }
    pub fn h(&self) -> M {
        let mut m = M::zeros(self.c, self.r);
        for i in 0..self.r {
            for j in 0..self.c {
                m[(j, i)] = self[(i, j)].conj();
            }
        }
        m
    }
    pub fn t(&self) -> M {
        let mut m = M::zeros(self.c, self.r);
        for i in 0..self.r {
            for j in 0..self.c {
                m[(j, i)] = self[(i, j)];
            }
        }
        m
    }
    pub fn mul(&self, o: &M) -> M {
        assert_eq!(self.c, o.r);
        let mut m = M::zeros(self.r, o.c);
        for j in 0..o.c {
            for k in 0..self.c {
                let b = o[(k, j)];
                for i in 0..self.r {
                    m.a[i + j * self.r] = m.a[i + j * self.r] + self.a[i + k * self.r] * b;
                }
            }
        }
        m
    }
    pub fn add(&self, o: &M) -> M {
        M { r: self.r, c: self.c, a: self.a.iter().zip(&o.a).map(|(x, y)| *x + *y).collect() }
    }
    pub fn sub(&self, o: &M) -> M {
        assert_eq!((self.r, self.c), (o.r, o.c));
        M { r: self.r, c: self.c, a: self.a.iter().zip(&o.a).map(|(x, y)| *x - *y).collect() }
    }
    pub fn norm(&self) -> f64 {
        self.a.iter().map(|x| x.re * x.re + x.im * x.im).sum::<f64>().sqrt()
    }
    /// Columns c0..c1.
    pub fn cols(&self, c0: usize, c1: usize) -> M {
        M { r: self.r, c: c1 - c0, a: self.a[c0 * self.r..c1 * self.r].to_vec() }
    }
    /// Rows r0..r1.
    pub fn rows(&self, r0: usize, r1: usize) -> M {
        let mut m = M::zeros(r1 - r0, self.c);
        for j in 0..self.c {
            for i in r0..r1 {
                m[(i - r0, j)] = self[(i, j)];
            }
        }
        m
    }
    pub fn diag(d: &[f64]) -> M {
        let mut m = M::zeros(d.len(), d.len());
        for (i, &x) in d.iter().enumerate() {
            m[(i, i)] = Z::r(x);
        }
        m
    }
    /// The upper (or lower) triangle, with the diagonal unit when `unit`.
    pub fn tri(&self, upper: bool, unit: bool) -> M {
        let mut m = M::zeros(self.r, self.c);
        for j in 0..self.c {
            for i in 0..self.r {
                if (upper && i <= j) || (!upper && i >= j) {
                    m[(i, j)] = if unit && i == j { Z::r(1.0) } else { self[(i, j)] };
                }
            }
        }
        m
    }
    /// The Hermitian matrix of the `upper` (or lower) triangle.
    pub fn herm_from(&self, upper: bool) -> M {
        let mut m = self.clone();
        for j in 0..self.c {
            for i in 0..self.r {
                if (upper && i > j) || (!upper && i < j) {
                    m[(i, j)] = self[(j, i)].conj();
                }
            }
            m[(j, j)] = Z::r(self[(j, j)].re);
        }
        m
    }
}

impl std::ops::Index<(usize, usize)> for M {
    type Output = Z;
    fn index(&self, (i, j): (usize, usize)) -> &Z {
        &self.a[i + j * self.r]
    }
}
impl std::ops::IndexMut<(usize, usize)> for M {
    fn index_mut(&mut self, (i, j): (usize, usize)) -> &mut Z {
        &mut self.a[i + j * self.r]
    }
}

/// Asserts |got - want| <= tol (|want| + 1), elementwise, with context.
pub fn close(got: &M, want: &M, tol: f64, what: &str) {
    assert_eq!((got.r, got.c), (want.r, want.c), "{what}: shape");
    let scale = want.norm().max(1.0);
    let d = got.sub(want).norm();
    assert!(d <= tol * scale, "{what}: difference {d:e} (scale {scale:e}, tol {tol:e})\ngot {got:?}\nwant {want:?}");
}

/// Asserts got equals want rounded to precision T (data the routine only moves or keeps).
pub fn same<T: S>(got: &M, want: &M, what: &str) {
    let r = M { r: want.r, c: want.c, a: want.a.iter().map(|&x| T::from(x).to()).collect() };
    close(got, &r, 0.0, what);
}

pub fn close_v(got: &[f64], want: &[f64], tol: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    let scale = want.iter().map(|x| x * x).sum::<f64>().sqrt().max(1.0);
    let d = got.iter().zip(want).map(|(a, b)| (a - b) * (a - b)).sum::<f64>().sqrt();
    assert!(d <= tol * scale, "{what}: difference {d:e}\ngot {got:?}\nwant {want:?}");
}

/// The tolerance of results of precision T on problems of order n.
pub fn tol<T: S>(n: usize) -> f64 {
    T::EPS * 200.0 * (n.max(1) as f64)
}

/// Asserts that the columns of q are orthonormal.
pub fn orthonormal<T: S>(q: &M, what: &str) {
    close(&q.h().mul(q), &M::eye(q.c), tol::<T>(q.r), what);
}

// ---------------------------------------------------------------------------------------------------------------
// CPU references

/// Eigenvalues (ascending) of the real symmetric s (n x n, row-major n*n) by cyclic Jacobi.
pub fn jacobi_sym(mut s: Vec<f64>, n: usize) -> Vec<f64> {
    for _ in 0..100 {
        let mut off = 0.0;
        for p in 0..n {
            for q in p + 1..n {
                off += s[p * n + q] * s[p * n + q];
            }
        }
        if off < 1e-30 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = s[p * n + q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (s[q * n + q] - s[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let sn = t * c;
                for k in 0..n {
                    let (akp, akq) = (s[k * n + p], s[k * n + q]);
                    s[k * n + p] = c * akp - sn * akq;
                    s[k * n + q] = sn * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (s[p * n + k], s[q * n + k]);
                    s[p * n + k] = c * apk - sn * aqk;
                    s[q * n + k] = sn * apk + c * aqk;
                }
            }
        }
    }
    let mut d: Vec<f64> = (0..n).map(|i| s[i * n + i]).collect();
    d.sort_by(|a, b| a.partial_cmp(b).unwrap());
    d
}

/// Eigenvalues (ascending) of the Hermitian h: through its real embedding [[X, -Y], [Y, X]] (each twice).
pub fn eigvals(h: &M) -> Vec<f64> {
    let n = h.r;
    let m = 2 * n;
    let mut s = vec![0.0; m * m];
    for i in 0..n {
        for j in 0..n {
            let v = h[(i, j)];
            s[i * m + j] = v.re;
            s[(i + n) * m + j + n] = v.re;
            s[i * m + j + n] = -v.im;
            s[(i + n) * m + j] = v.im;
        }
    }
    jacobi_sym(s, m).into_iter().step_by(2).collect()
}

/// Singular values (descending) of a.
pub fn svals(a: &M) -> Vec<f64> {
    let g = if a.r >= a.c { a.h().mul(a) } else { a.mul(&a.h()) };
    let mut s: Vec<f64> = eigvals(&g).into_iter().map(|x| x.max(0.0).sqrt()).collect();
    s.reverse();
    s
}

/// The tridiagonal matrix of (d, e).
pub fn tridiag(d: &[f64], e: &[f64]) -> M {
    let n = d.len();
    let mut m = M::diag(d);
    for i in 0..n.saturating_sub(1) {
        m[(i, i + 1)] = Z::r(e[i]);
        m[(i + 1, i)] = Z::r(e[i]);
    }
    m
}

/// LU with partial pivoting (LAPACK's getf2, pivots by |re| + |im|): the factors in place, 1-based pivots, info.
pub fn getf2(a: &mut M, pivot: bool) -> (Vec<i64>, i64) {
    let (m, n) = (a.r, a.c);
    let mut ipiv = vec![];
    let mut info = 0;
    for j in 0..m.min(n) {
        let mut p = j;
        if pivot {
            for i in j..m {
                if a[(i, j)].abs1() > a[(p, j)].abs1() {
                    p = i;
                }
            }
        }
        ipiv.push(p as i64 + 1);
        if a[(p, j)].abs1() != 0.0 {
            if p != j {
                for k in 0..n {
                    a.a.swap(p + k * m, j + k * m);
                }
            }
            let d = a[(j, j)];
            for i in j + 1..m {
                a[(i, j)] = a[(i, j)] / d;
            }
        } else if info == 0 {
            info = j as i64 + 1;
        }
        for k in j + 1..n {
            let u = a[(j, k)];
            for i in j + 1..m {
                let l = a[(i, j)];
                a[(i, k)] = a[(i, k)] - l * u;
            }
        }
    }
    (ipiv, info)
}

/// Applies the row interchanges ipiv (1-based) of rows 0..ipiv.len() to a, forward.
pub fn swap_rows(a: &mut M, ipiv: &[i64]) {
    for (i, &p) in ipiv.iter().enumerate() {
        let p = p as usize - 1;
        if p != i {
            for k in 0..a.c {
                a.a.swap(i + k * a.r, p + k * a.r);
            }
        }
    }
}

/// Solves a x = b by Gaussian elimination with partial pivoting (a square).
pub fn solve(a: &M, b: &M) -> M {
    let mut lu = a.clone();
    let (ipiv, _) = getf2(&mut lu, true);
    let mut x = b.clone();
    swap_rows(&mut x, &ipiv);
    let n = a.r;
    for c in 0..x.c {
        for i in 0..n {
            for k in 0..i {
                let v = x[(i, c)] - lu[(i, k)] * x[(k, c)];
                x[(i, c)] = v;
            }
        }
        for i in (0..n).rev() {
            for k in i + 1..n {
                let v = x[(i, c)] - lu[(i, k)] * x[(k, c)];
                x[(i, c)] = v;
            }
            x[(i, c)] = x[(i, c)] / lu[(i, i)];
        }
    }
    x
}

pub fn inverse(a: &M) -> M {
    solve(a, &M::eye(a.r))
}

/// The reflector H = I - tau v v^H of length n with v = (zeros before `unit`, 1 at `unit`, then `tail`).
pub fn reflector(n: usize, unit: usize, below: &[Z], before: bool, tau: Z) -> M {
    let mut v = vec![Z::default(); n];
    v[unit] = Z::r(1.0);
    if before {
        // v = (x, 1, zeros): `below` holds the elements before the unit
        v[..unit].copy_from_slice(&below[..unit]);
    } else {
        for (k, x) in below.iter().enumerate() {
            v[unit + 1 + k] = *x;
        }
    }
    let mut h = M::eye(n);
    for i in 0..n {
        for j in 0..n {
            h[(i, j)] = h[(i, j)] - tau * v[i] * v[j].conj();
        }
    }
    h
}

/// v of `reflector(n, unit, part, before, tau)`.
pub fn reflector_v(n: usize, unit: usize, part: &[Z], before: bool) -> Vec<Z> {
    let mut v = vec![Z::default(); n];
    v[unit] = Z::r(1.0);
    if before {
        v[..unit].copy_from_slice(&part[..unit]);
    } else {
        for (k, x) in part.iter().enumerate() {
            v[unit + 1 + k] = *x;
        }
    }
    v
}

/// q := q H, or q H^H when `adj` (H = I - tau v v^H), as rank-1 updates.
pub fn times_reflector(q: &mut M, v: &[Z], tau: Z, adj: bool) {
    let t = if adj { tau.conj() } else { tau };
    for i in 0..q.r {
        let mut s = Z::default();
        for (j, &x) in v.iter().enumerate() {
            s = s + q[(i, j)] * x;
        }
        let s = t * s;
        for (j, &x) in v.iter().enumerate() {
            q[(i, j)] = q[(i, j)] - s * x.conj();
        }
    }
}

/// q := H q, or H^H q when `adj`, as rank-1 updates.
pub fn reflector_times(q: &mut M, v: &[Z], tau: Z, adj: bool) {
    let t = if adj { tau.conj() } else { tau };
    for j in 0..q.c {
        let mut s = Z::default();
        for (i, &x) in v.iter().enumerate() {
            s = s + x.conj() * q[(i, j)];
        }
        let s = t * s;
        for (i, &x) in v.iter().enumerate() {
            q[(i, j)] = q[(i, j)] - x * s;
        }
    }
}

/// Q = H(0) H(1) ... H(k-1) of geqrf's reflectors stored below the diagonal of a (m x k used).
pub fn q_of_qr(a: &M, tau: &[Z]) -> M {
    let m = a.r;
    let mut q = M::eye(m);
    for (i, &t) in tau.iter().enumerate() {
        let below: Vec<Z> = (i + 1..m).map(|r| a[(r, i)]).collect();
        times_reflector(&mut q, &reflector_v(m, i, &below, false), t, false);
    }
    q
}

/// Q = H(k-1)^H ... H(0)^H of gelqf's reflectors stored (conjugated) right of the diagonal of a.
pub fn q_of_lq(a: &M, tau: &[Z]) -> M {
    let n = a.c;
    let mut q = M::eye(n);
    for (i, &t) in tau.iter().enumerate() {
        let right: Vec<Z> = (i + 1..n).map(|c| a[(i, c)].conj()).collect();
        reflector_times(&mut q, &reflector_v(n, i, &right, false), t, true);
    }
    q
}

/// Q = H(k-1) ... H(0) of geqlf's reflectors: column n-k+i of a holds v(0..m-k+i) above its unit at m-k+i.
pub fn q_of_ql(a: &M, tau: &[Z]) -> M {
    let (m, n, k) = (a.r, a.c, tau.len());
    let mut q = M::eye(m);
    for (i, &t) in tau.iter().enumerate() {
        let col = n - k + i;
        let unit = m - k + i;
        let above: Vec<Z> = (0..unit).map(|r| a[(r, col)]).collect();
        reflector_times(&mut q, &reflector_v(m, unit, &above, true), t, false);
    }
    q
}

/// Q = H(0)^H ... H(k-1)^H of gerqf's reflectors: row m-k+i of a holds conj(v(0..n-k+i)) left of its unit.
pub fn q_of_rq(a: &M, tau: &[Z]) -> M {
    let (m, n, k) = (a.r, a.c, tau.len());
    let mut q = M::eye(n);
    for (i, &t) in tau.iter().enumerate() {
        let row = m - k + i;
        let unit = n - k + i;
        let left: Vec<Z> = (0..unit).map(|c| a[(row, c)].conj()).collect();
        times_reflector(&mut q, &reflector_v(n, unit, &left, true), t, true);
    }
    q
}

// ---------------------------------------------------------------------------------------------------------------
// Device data in every form: batches of matrices (`batch` problems, each `ld * cols` elements `stride` apart, with
// a device array of their pointers), and integer arrays of 32 or 64 bits.

pub struct Dev<T: Copy> {
    pub p: u64,
    pub arr: u64,
    pub len: usize,
    pub stride: i64,
    pub batch: usize,
    _t: std::marker::PhantomData<T>,
}

impl<T: Copy + Default> Dev<T> {
    /// `batch` arrays of `len` elements from `data` (len * batch, problem-major), `stride` >= len apart (padding
    /// filled with a sentinel).
    pub fn new(data: &[T], len: usize, batch: usize) -> Self {
        Self::with_stride(data, len, batch, len + 3)
    }
    /// The arrays packed (`stride` = `len`), as rocSOLVER's info arrays are.
    pub fn packed(data: &[T], len: usize, batch: usize) -> Self {
        Self::with_stride(data, len, batch, len)
    }
    pub fn with_stride(data: &[T], len: usize, batch: usize, stride: usize) -> Self {
        let mut all = vec![T::default(); stride * batch.max(1)];
        for b in 0..batch {
            all[b * stride..b * stride + len].copy_from_slice(&data[b * len..(b + 1) * len]);
        }
        let p = upload(&all);
        let ptrs: Vec<u64> = (0..batch.max(1)).map(|b| p + (b * stride * size_of::<T>()) as u64).collect();
        let arr = upload(&ptrs);
        Dev { p, arr, len, stride: stride as i64, batch, _t: Default::default() }
    }
    pub fn zeros(len: usize, batch: usize) -> Self {
        Self::new(&vec![T::default(); len * batch], len, batch)
    }
    pub fn ptr(&self) -> *mut T {
        self.p as *mut T
    }
    pub fn array(&self) -> *const *mut T {
        self.arr as *const *mut T
    }
    /// Problem b's elements.
    pub fn get(&self, b: usize) -> Vec<T> {
        let d = driver().unwrap();
        let mut out = vec![T::default(); self.len];
        unsafe {
            assert_eq!((d.cuCtxSynchronize)(), CUDA_SUCCESS);
            let src = self.p + (b as i64 * self.stride) as u64 * size_of::<T>() as u64;
            assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, src, self.len * size_of::<T>()), CUDA_SUCCESS);
        }
        out
    }
}

impl<T: Copy> Drop for Dev<T> {
    fn drop(&mut self) {
        let _ = unsafe { (driver().unwrap().cuCtxSynchronize)() };
        free(self.p);
        free(self.arr);
    }
}

/// A batch of matrices (rows x cols, leading dimension ld) of precision T on the device.
pub fn dev_mats<T: S>(ms: &[M], ld: usize) -> Dev<T> {
    let (r, c) = (ms[0].r, ms[0].c);
    let len = ld * c.max(1);
    let mut data = vec![T::default(); len * ms.len()];
    for (b, m) in ms.iter().enumerate() {
        for j in 0..c {
            for i in 0..r {
                data[b * len + i + j * ld] = T::from(m[(i, j)]);
            }
        }
        // junk outside the matrix, which the routines must keep
        for j in 0..c {
            for i in r..ld {
                data[b * len + i + j * ld] = T::from(z(7.0, 0.0));
            }
        }
    }
    Dev::new(&data, len, ms.len())
}

/// Problem b of a batch of matrices as an M (rows x cols, leading dimension ld).
pub fn get_mat<T: S>(d: &Dev<T>, b: usize, r: usize, c: usize, ld: usize) -> M {
    let v = d.get(b);
    let mut m = M::zeros(r, c);
    for j in 0..c {
        for i in 0..r {
            m[(i, j)] = v[i + j * ld].to();
        }
    }
    m
}

/// Asserts the rows ld > r of each column kept the junk dev_mats put there.
pub fn kept_junk<T: S>(d: &Dev<T>, b: usize, r: usize, c: usize, ld: usize) {
    let v = d.get(b);
    for j in 0..c {
        for i in r..ld {
            assert_eq!(v[i + j * ld].to(), z(7.0, 0.0), "element ({i}, {j}) outside the matrix changed");
        }
    }
}

/// Reals of precision T of problem b as f64.
pub fn get_reals<T: S>(d: &Dev<T::R>, b: usize, n: usize) -> Vec<f64> {
    d.get(b)[..n].iter().map(|&x| x.into()).collect()
}

/// A batch of real vectors.
pub fn dev_reals<T: S>(vs: &[Vec<f64>], len: usize) -> Dev<T::R> {
    let mut data = vec![T::R::default(); len * vs.len()];
    for (b, v) in vs.iter().enumerate() {
        for (i, &x) in v.iter().enumerate() {
            data[b * len + i] = <T::R as S>::from(Z::r(x));
        }
    }
    Dev::new(&data, len, vs.len())
}

/// A batch of complex/real vectors of T.
pub fn dev_vecs<T: S>(vs: &[Vec<Z>], len: usize) -> Dev<T> {
    let mut data = vec![T::default(); len * vs.len()];
    for (b, v) in vs.iter().enumerate() {
        for (i, &x) in v.iter().enumerate() {
            data[b * len + i] = T::from(x);
        }
    }
    Dev::new(&data, len, vs.len())
}

pub fn get_vec<T: S>(d: &Dev<T>, b: usize, n: usize) -> Vec<Z> {
    d.get(b)[..n].iter().map(|x| x.to()).collect()
}

/// A batch of integer arrays of the API's integer type.
pub fn dev_ints<N: I>(len: usize, batch: usize, fill: i64) -> Dev<N> {
    Dev::new(&vec![N::i(fill); len.max(1) * batch.max(1)], len.max(1), batch.max(1))
}

/// One integer per problem, packed (rocSOLVER's info, nev, ... arrays).
pub fn dev_info<N: I>(batch: usize) -> Dev<N> {
    Dev::packed(&vec![N::i(-77); batch.max(1)], 1, batch.max(1))
}

pub fn get_ints<N: I>(d: &Dev<N>, b: usize, n: usize) -> Vec<i64> {
    d.get(b)[..n].iter().map(|x| x.v()).collect()
}

/// rocSOLVER's forms of a function: plain, batched (arrays of pointers) and strided batched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Plain,
    Batched,
    Strided,
}

pub const FORMS: [Form; 3] = [Form::Plain, Form::Batched, Form::Strided];

impl Form {
    /// The function name of routine `r` of precision T in this form, with the integer API's suffix.
    pub fn name<T: S, N: I>(self, r: &str) -> String {
        let f = match self {
            Form::Plain => "",
            Form::Batched => "_batched",
            Form::Strided => "_strided_batched",
        };
        format!("rocsolver_{}{r}{f}{}", T::P, N::SUFFIX)
    }
    /// The batch size a test uses in this form.
    pub fn batch(self) -> usize {
        if self == Form::Plain { 1 } else { 3 }
    }
}

/// The handle's stream synchronized: the call's work is done.
pub fn sync() {
    assert_eq!(unsafe { (driver().unwrap().cuCtxSynchronize)() }, CUDA_SUCCESS);
}

/// Runs f for each precision.
#[macro_export]
macro_rules! each_type {
    ($f:ident $(, $a:expr)*) => {{
        $f::<f32>($($a),*);
        $f::<f64>($($a),*);
        $f::<$crate::rocsolver::C32>($($a),*);
        $f::<$crate::rocsolver::C64>($($a),*);
    }};
}

/// Runs f for each real precision.
#[macro_export]
macro_rules! each_real {
    ($f:ident $(, $a:expr)*) => {{
        $f::<f32>($($a),*);
        $f::<f64>($($a),*);
    }};
}

/// Runs f for each complex precision.
#[macro_export]
macro_rules! each_complex {
    ($f:ident $(, $a:expr)*) => {{
        $f::<$crate::rocsolver::C32>($($a),*);
        $f::<$crate::rocsolver::C64>($($a),*);
    }};
}

/// Takes the GPU lock and a handle, failing the test without a device.
#[macro_export]
macro_rules! setup {
    () => {{
        let guard = $crate::rocsolver::GPU.lock().unwrap_or_else(|e| e.into_inner());
        match $crate::rocsolver::handle() {
            Some(h) => (guard, h),
            None => return,
        }
    }};
}

/// A random unitary (orthogonal for real T) n x n matrix: Gram-Schmidt of a random one.
pub fn unitary<T: S>(n: usize, rng: &mut Rng) -> M {
    let mut q = M::random::<T>(n, n, rng);
    for j in 0..n {
        // modified Gram-Schmidt twice: orthonormal to rounding whatever the random matrix's condition
        for k in (0..j).chain(0..j) {
            let mut d = Z::default();
            for i in 0..n {
                d = d + q[(i, k)].conj() * q[(i, j)];
            }
            for i in 0..n {
                let v = q[(i, k)];
                q[(i, j)] = q[(i, j)] - d * v;
            }
        }
        let nrm = (0..n).map(|i| q[(i, j)].abs().powi(2)).sum::<f64>().sqrt();
        for i in 0..n {
            q[(i, j)] = q[(i, j)] / Z::r(nrm);
        }
    }
    q
}

/// Asserts a v = v diag(w) (each column of v an eigenvector of a for w) and orthonormal columns.
pub fn eigpairs<T: S>(a: &M, v: &M, w: &[f64], what: &str) {
    let n = a.r;
    close(&a.mul(v), &v.mul(&M::diag(w)), tol::<T>(n) * 10.0 * a.norm().max(1.0), what);
    orthonormal::<T>(v, what);
}
