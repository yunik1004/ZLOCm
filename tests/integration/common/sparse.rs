//! Helpers of the rocSPARSE tests: a handle on device 0, deterministic sparse matrices, the four value types with
//! their arithmetic on the CPU, and comparisons. Included with `#[path = "common/sparse.rs"]` beside
//! `common/cuda.rs`; the tests call zlocm's librocsparse through its C functions (`zlocm_rocsparse_sys`).
#![allow(dead_code)]

use std::ptr::null_mut;
pub use zlocm_rocsparse as _;
pub use zlocm_rocsparse_sys::*;

use super::cuda::*;

#[allow(unused_imports)]
pub use zlocm_rocsparse_sys::rocsparse_status_::*;

/// Asserts that a rocSPARSE call succeeds.
#[macro_export]
#[allow(clippy::macro_metavars_in_unsafe)]
macro_rules! ok {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        let status = unsafe { $e };
        assert_eq!(status, rocsparse_status_::rocsparse_status_success, "{}", stringify!($e))
    }};
}

/// A rocSPARSE handle with device 0's primary context current, or `None` (and the reason printed) without a device
/// or cuSPARSE.
pub fn setup() -> Option<rocsparse_handle> {
    if !context() {
        return None;
    }
    let mut h = null_mut();
    // A CUDA device without a working cuSPARSE is a failure, not a skip.
    let s = unsafe { rocsparse_create_handle(&mut h) };
    assert_eq!(s, 0, "rocsparse_create_handle: cuSPARSE did not load (see ZLOCM_LOG)");
    Some(h)
}

/// A matrix descriptor with `base`.
pub fn descr(base: u32) -> rocsparse_mat_descr {
    let mut d = null_mut();
    unsafe {
        assert_eq!(rocsparse_create_mat_descr(&mut d), 0);
        assert_eq!(rocsparse_set_mat_index_base(d, base), 0);
    }
    d
}

/// A value type of the typed functions, with arithmetic on the CPU.
pub trait V: Copy + Default + PartialEq + std::fmt::Debug + 'static {
    fn new(re: f64, im: f64) -> Self;
    fn re(self) -> f64;
    fn im(self) -> f64;
    /// Relative precision for comparisons.
    const EPS: f64;
    const COMPLEX: bool;
    /// The letter of the typed functions (`s`, `d`, `c`, `z`).
    const C: char;
    fn add(self, o: Self) -> Self {
        Self::new(self.re() + o.re(), self.im() + o.im())
    }
    fn sub(self, o: Self) -> Self {
        Self::new(self.re() - o.re(), self.im() - o.im())
    }
    fn mul(self, o: Self) -> Self {
        Self::new(self.re() * o.re() - self.im() * o.im(), self.re() * o.im() + self.im() * o.re())
    }
    fn div(self, o: Self) -> Self {
        let d = o.re() * o.re() + o.im() * o.im();
        Self::new((self.re() * o.re() + self.im() * o.im()) / d, (self.im() * o.re() - self.re() * o.im()) / d)
    }
    fn conj(self) -> Self {
        Self::new(self.re(), -self.im())
    }
    fn abs(self) -> f64 {
        self.re().hypot(self.im())
    }
    fn zero() -> Self {
        Self::new(0.0, 0.0)
    }
    fn one() -> Self {
        Self::new(1.0, 0.0)
    }
}

impl V for f32 {
    fn new(re: f64, _: f64) -> Self {
        re as f32
    }
    fn re(self) -> f64 {
        self as f64
    }
    fn im(self) -> f64 {
        0.0
    }
    const EPS: f64 = 1e-4;
    const COMPLEX: bool = false;
    const C: char = 's';
}

impl V for f64 {
    fn new(re: f64, _: f64) -> Self {
        re
    }
    fn re(self) -> f64 {
        self
    }
    fn im(self) -> f64 {
        0.0
    }
    const EPS: f64 = 1e-11;
    const COMPLEX: bool = false;
    const C: char = 'd';
}

impl V for rocsparse_float_complex {
    fn new(re: f64, im: f64) -> Self {
        Self { x: re as f32, y: im as f32 }
    }
    fn re(self) -> f64 {
        self.x as f64
    }
    fn im(self) -> f64 {
        self.y as f64
    }
    const EPS: f64 = 1e-4;
    const COMPLEX: bool = true;
    const C: char = 'c';
}

impl V for rocsparse_double_complex {
    fn new(re: f64, im: f64) -> Self {
        Self { x: re, y: im }
    }
    fn re(self) -> f64 {
        self.x
    }
    fn im(self) -> f64 {
        self.y
    }
    const EPS: f64 = 1e-11;
    const COMPLEX: bool = true;
    const C: char = 'z';
}

/// Deterministic pseudo-random numbers in [-1, 1) (a linear congruential generator seeded by `seed`).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407))
    }
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    }
    /// An integer in [0, n).
    pub fn below(&mut self, n: usize) -> usize {
        (((self.next() + 1.0) / 2.0) * n as f64) as usize % n.max(1)
    }
    pub fn value<T: V>(&mut self) -> T {
        let re = self.next();
        let im = if T::COMPLEX { self.next() } else { 0.0 };
        T::new(re, im)
    }
    pub fn values<T: V>(&mut self, n: usize) -> Vec<T> {
        (0..n).map(|_| self.value()).collect()
    }
}

/// A CSR matrix on the host (0-based, sorted columns, no duplicates).
#[derive(Clone, Debug)]
pub struct Csr<T> {
    pub m: usize,
    pub n: usize,
    pub ptr: Vec<i32>,
    pub ind: Vec<i32>,
    pub val: Vec<T>,
}

impl<T: V> Csr<T> {
    /// An `m` x `n` matrix with each entry present with probability `density` (and the diagonal when `diag`, its
    /// values made large enough for triangular solves and factorizations to be well conditioned).
    pub fn random(m: usize, n: usize, density: f64, diag: bool, seed: u64) -> Self {
        let mut r = Rng::new(seed);
        let (mut ptr, mut ind, mut val) = (vec![0i32], vec![], vec![]);
        for i in 0..m {
            for j in 0..n {
                let on_diag = diag && i == j;
                if on_diag || (r.next() + 1.0) / 2.0 < density {
                    ind.push(j as i32);
                    let v: T = r.value();
                    val.push(if on_diag { v.add(T::new(4.0 + n as f64 * density * 2.0, 0.0)) } else { v });
                }
            }
            ptr.push(ind.len() as i32);
        }
        Self { m, n, ptr, ind, val }
    }

    pub fn nnz(&self) -> usize {
        self.ind.len()
    }

    /// The dense matrix, row-major.
    pub fn dense(&self) -> Vec<T> {
        let mut d = vec![T::zero(); self.m * self.n];
        for i in 0..self.m {
            for k in self.ptr[i] as usize..self.ptr[i + 1] as usize {
                d[i * self.n + self.ind[k] as usize] = self.val[k];
            }
        }
        d
    }

    /// The lower (`upper` false) or upper triangle, the diagonal included.
    pub fn triangle(&self, upper: bool) -> Self {
        let (mut ptr, mut ind, mut val) = (vec![0i32], vec![], vec![]);
        for i in 0..self.m {
            for k in self.ptr[i] as usize..self.ptr[i + 1] as usize {
                let j = self.ind[k] as usize;
                if (upper && j >= i) || (!upper && j <= i) {
                    ind.push(j as i32);
                    val.push(self.val[k]);
                }
            }
            ptr.push(ind.len() as i32);
        }
        Self { m: self.m, n: self.n, ptr, ind, val }
    }

    /// The indices with `base` added.
    pub fn based(&self, base: i32) -> (Vec<i32>, Vec<i32>) {
        (self.ptr.iter().map(|p| p + base).collect(), self.ind.iter().map(|p| p + base).collect())
    }
}

/// Asserts that `got` matches `want` to `T`'s precision relative to the largest magnitude of `want` (and at least 1).
#[track_caller]
pub fn close<T: V>(got: &[T], want: &[T], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    let scale = want.iter().map(|v| v.abs()).fold(1.0, f64::max);
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let e = g.sub(*w).abs();
        assert!(e <= T::EPS * 10.0 * scale, "{what}[{i}]: got {g:?}, want {w:?} (error {e:e}, scale {scale})");
    }
}

/// Dense `n`-vector device memory holding `data`, read back after the call (`download`).
pub fn dev<T: Copy>(data: &[T]) -> *mut T {
    upload(data) as *mut T
}

/// Reads back and frees device memory.
pub fn get<T: Copy + Default>(p: *mut T, n: usize) -> Vec<T> {
    download(p as u64, n)
}

/// Calls the typed function `rocsparse_<letter><base>` of value type `T` (`typed!(T, axpyi(h, n, ...))`), each
/// argument cast with `as _` to the function's parameter type.
#[macro_export]
#[allow(clippy::macro_metavars_in_unsafe)]
macro_rules! typed {
    ($T:ty, $base:ident($($a:expr),* $(,)?)) => {
        paste::paste! {
            unsafe {
                match <$T as V>::C {
                    's' => [<rocsparse_s $base>]($($a as _),*),
                    'd' => [<rocsparse_d $base>]($($a as _),*),
                    'c' => [<rocsparse_c $base>]($($a as _),*),
                    _ => [<rocsparse_z $base>]($($a as _),*),
                }
            }
        }
    };
}

/// Runs `f` once for each value type.
#[macro_export]
macro_rules! each_type {
    ($f:ident) => {
        $f::<f32>();
        $f::<f64>();
        $f::<rocsparse_float_complex>();
        $f::<rocsparse_double_complex>();
    };
}
