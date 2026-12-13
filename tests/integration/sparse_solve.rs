//! zlocm's hipSPARSE preconditioners, banded solvers, coloring and unsorted-CSR conversions on zlocm's
//! rocSPARSE, against results computed on the CPU: the incomplete factorizations csric02, csrilu02, bsric02 and
//! bsrilu02 (buffer sizes, analysis, factorization, zero pivots, numeric boost, info objects) against IC0 and ILU0 on
//! the sparsity pattern; gtsv2, gtsv2_nopivot, gtsv2StridedBatch, gtsvInterleavedBatch and gpsvInterleavedBatch
//! against a dense solve; csrcolor's coloring for validity; csru2csr and csr2csru against sorting and unsorting on
//! the CPU. Each test fails when there is no CUDA device or no rocSPARSE handle.

#[path = "common/require.rs"]
mod require;
#[path = "common/sparse_links.rs"]
mod sparse_links;
use std::ffi::{c_int, c_void};
use std::fmt::Debug;
use std::ops::{Add, Div, Mul, Neg, Sub};
use std::ptr::null_mut;
use zlocm_sparse::*;
use zlocm_sparse_sys::hipsparseDirection_t::*;
use zlocm_sparse_sys::hipsparseIndexBase_t::*;
use zlocm_sparse_sys::hipsparsePointerMode_t::*;
use zlocm_sparse_sys::hipsparseSolvePolicy_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::{
    bsric02Info_t, bsrilu02Info_t, csric02Info_t, csrilu02Info_t, csru2csrInfo_t, hipComplex, hipDoubleComplex,
    hipsparseColorInfo_t, hipsparseDirection_t, hipsparseHandle_t, hipsparseMatDescr_t, hipsparseSolvePolicy_t,
};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/num.rs"]
mod num;

use cuda::*;
use num::*;

macro_rules! ok {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        let s = unsafe { $e };
        assert_eq!(s, HIPSPARSE_STATUS_SUCCESS, "{}", stringify!($e))
    }};
}

type Handle = hipsparseHandle_t;
type Md = hipsparseMatDescr_t;
type St = u32;
type Ci = *const c_int;
type Dir = hipsparseDirection_t::Type;
type Policy = hipsparseSolvePolicy_t::Type;

/// A hipSPARSE handle with the device's primary context current, or `None` (and the reason printed) without a device
/// or rocSPARSE handle.
fn setup() -> Option<Handle> {
    if !context() {
        return None;
    }
    let mut h = null_mut();
    match unsafe { hipsparseCreate(&mut h) } {
        HIPSPARSE_STATUS_SUCCESS => Some(h),
        s => {
            require::missing(&format!("a rocSPARSE handle (status {s})"), require::TOOLKIT);
        }
    }
}

/// A general matrix descriptor of index base `base`.
fn descr(base: u32) -> Md {
    let mut d = null_mut();
    ok!(hipsparseCreateMatDescr(&mut d));
    ok!(hipsparseSetMatIndexBase(d, if base == 0 { HIPSPARSE_INDEX_BASE_ZERO } else { HIPSPARSE_INDEX_BASE_ONE }));
    d
}

/// A zeroed device buffer of `bytes` bytes (at least one).
fn buffer(bytes: usize) -> u64 {
    upload(&vec![0u8; bytes.max(1)])
}

// ---------------------------------------------------------------------------------------------------------------
// Numbers: the CPU references compute in complex f64, from inputs exact in the precision tested.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct C(f64, f64);

const ZERO: C = C(0.0, 0.0);

impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C(self.0 + o.0, self.1 + o.1)
    }
}
impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        C(self.0 - o.0, self.1 - o.1)
    }
}
impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
}
impl Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        let n = o.0 * o.0 + o.1 * o.1;
        C((self.0 * o.0 + self.1 * o.1) / n, (self.1 * o.0 - self.0 * o.1) / n)
    }
}
impl Neg for C {
    type Output = C;
    fn neg(self) -> C {
        C(-self.0, -self.1)
    }
}
impl C {
    fn conj(self) -> C {
        C(self.0, -self.1)
    }
    fn abs(self) -> f64 {
        self.0.hypot(self.1)
    }
}

/// The four precisions of hipSPARSE.
trait Num: Copy + Default + Debug + PartialEq {
    /// The real type of the precision (of `csrcolor`'s fraction).
    type Real: Copy;
    const COMPLEX: bool;
    /// Tolerance of a result relative to the largest reference value.
    const TOL: f64;
    /// `c` in this precision (its real part for a real type).
    fn of(c: C) -> Self;
    fn c(self) -> C;
    fn real(x: f64) -> Self::Real;
}

impl Num for f32 {
    type Real = f32;
    const COMPLEX: bool = false;
    const TOL: f64 = 1e-4;
    fn of(c: C) -> Self {
        c.0 as f32
    }
    fn c(self) -> C {
        C(self as f64, 0.0)
    }
    fn real(x: f64) -> f32 {
        x as f32
    }
}
impl Num for f64 {
    type Real = f64;
    const COMPLEX: bool = false;
    const TOL: f64 = 1e-11;
    fn of(c: C) -> Self {
        c.0
    }
    fn c(self) -> C {
        C(self, 0.0)
    }
    fn real(x: f64) -> f64 {
        x
    }
}
impl Num for hipComplex {
    type Real = f32;
    const COMPLEX: bool = true;
    const TOL: f64 = 1e-4;
    fn of(c: C) -> Self {
        hipComplex { x: c.0 as f32, y: c.1 as f32 }
    }
    fn c(self) -> C {
        C(self.x as f64, self.y as f64)
    }
    fn real(x: f64) -> f32 {
        x as f32
    }
}
impl Num for hipDoubleComplex {
    type Real = f64;
    const COMPLEX: bool = true;
    const TOL: f64 = 1e-11;
    fn of(c: C) -> Self {
        hipDoubleComplex { x: c.0, y: c.1 }
    }
    fn c(self) -> C {
        C(self.x, self.y)
    }
    fn real(x: f64) -> f64 {
        x
    }
}

/// `n` values in [-1, 1) (with an imaginary part for a complex type), exact in `T`.
fn randc<T: Num>(n: usize, seed: u32) -> Vec<C> {
    let (re, im) = (values(n, seed), values(n, seed ^ 0x5bd1));
    (0..n).map(|i| T::of(C(re[i], if T::COMPLEX { im[i] } else { 0.0 })).c()).collect()
}

fn to_t<T: Num>(v: &[C]) -> Vec<T> {
    v.iter().map(|&c| T::of(c)).collect()
}

/// Asserts that `got` is `want` within `T::TOL` relative to the largest reference value.
fn assert_close<T: Num>(got: &[T], want: &[C], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    let scale = want.iter().fold(1f64, |s, w| s.max(w.abs()));
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let e = (g.c() - *w).abs();
        assert!(e <= T::TOL * scale, "{what}[{i}] = {g:?} not {w:?} (error {e:e}, scale {scale})");
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Matrices: a dense m x m matrix (row-major) with its sparsity pattern.

#[derive(Clone)]
struct Dense {
    m: usize,
    mask: Vec<bool>,
    a: Vec<C>,
}

/// An m x m pattern with the diagonal and about `pct` percent of the other entries, symmetric if `sym`.
fn pattern(m: usize, seed: u32, pct: u32, sym: bool) -> Vec<bool> {
    let r = xorshift(m * m, seed);
    let mut mask = vec![false; m * m];
    for i in 0..m {
        for j in 0..m {
            let k = if sym && j > i { j * m + i } else { i * m + j };
            mask[i * m + j] = i == j || r[k] % 100 < pct;
        }
    }
    mask
}

/// The scalar pattern of the block pattern `bmask` (mb x mb) of blocks bd x bd, each dense.
fn expand(bmask: &[bool], mb: usize, bd: usize) -> Vec<bool> {
    let m = mb * bd;
    (0..m * m).map(|k| bmask[(k / m / bd) * mb + (k % m) / bd]).collect()
}

/// A strictly diagonally dominant matrix of pattern `mask`, Hermitian positive definite if `herm` (and `mask`
/// symmetric).
fn dominant<T: Num>(mask: Vec<bool>, m: usize, seed: u32, herm: bool) -> Dense {
    let r = randc::<T>(m * m, seed);
    let mut a = vec![ZERO; m * m];
    for i in 0..m {
        for j in 0..m {
            if mask[i * m + j] && i != j {
                a[i * m + j] = if herm && j > i { r[j * m + i].conj() } else { r[i * m + j] };
            }
        }
    }
    for i in 0..m {
        let s: f64 = (0..m).filter(|&j| j != i).map(|j| a[i * m + j].abs()).sum();
        let im = if herm { 0.0 } else { r[i * m + i].1 };
        a[i * m + i] = T::of(C(1.0 + s, im)).c();
    }
    Dense { m, mask, a }
}

/// Removes the entries coupling rows and columns lo..hi to the others and zeroes the block lo..hi x lo..hi (whose
/// pattern stays): the factorization meets a zero pivot at row lo.
fn isolate(d: &mut Dense, lo: usize, hi: usize) {
    let m = d.m;
    for r in 0..m {
        for c in 0..m {
            let (ri, ci) = ((lo..hi).contains(&r), (lo..hi).contains(&c));
            if ri != ci {
                d.mask[r * m + c] = false;
                d.a[r * m + c] = ZERO;
            } else if ri {
                d.a[r * m + c] = ZERO;
            }
        }
    }
}

/// CSR row pointers, column indices (0-based) and the (row, column) of each stored value of `d`.
fn csr(d: &Dense) -> (Vec<i32>, Vec<i32>, Vec<(usize, usize)>) {
    let m = d.m;
    let (mut ptr, mut col, mut pos) = (vec![0], vec![], vec![]);
    for r in 0..m {
        for c in 0..m {
            if d.mask[r * m + c] {
                col.push(c as i32);
                pos.push((r, c));
            }
        }
        ptr.push(col.len() as i32);
    }
    (ptr, col, pos)
}

/// BSR block row pointers, block column indices (0-based) and the (row, column) of each stored value of `d`, of
/// blocks bd x bd stored by rows or columns (`dir`).
fn bsr(d: &Dense, bd: usize, dir: Dir) -> (Vec<i32>, Vec<i32>, Vec<(usize, usize)>) {
    let (m, mb) = (d.m, d.m / bd);
    let (mut ptr, mut col, mut pos) = (vec![0], vec![], vec![]);
    for bi in 0..mb {
        for bj in 0..mb {
            if d.mask[bi * bd * m + bj * bd] {
                col.push(bj as i32);
                for t in 0..bd * bd {
                    let (r, c) = if dir == HIPSPARSE_DIRECTION_ROW { (t / bd, t % bd) } else { (t % bd, t / bd) };
                    pos.push((bi * bd + r, bj * bd + c));
                }
            }
        }
        ptr.push(col.len() as i32);
    }
    (ptr, col, pos)
}

fn based(v: &[i32], base: u32) -> Vec<i32> {
    v.iter().map(|&x| x + base as i32).collect()
}

/// ILU0 of `d` in place on its pattern (unit lower L below the diagonal, U on and above it), with hipSPARSE's
/// numeric boost: a diagonal of magnitude at most `tol` becomes `val`. The first zero pivot without boost.
fn ilu0(d: &mut Dense, boost: Option<(f64, C)>) -> Option<usize> {
    let (m, mask, a) = (d.m, &d.mask, &mut d.a);
    let mut pivot = None;
    for i in 0..m {
        for k in 0..i {
            if !mask[i * m + k] {
                continue;
            }
            a[i * m + k] = a[i * m + k] / a[k * m + k];
            for j in k + 1..m {
                if mask[k * m + j] && mask[i * m + j] {
                    a[i * m + j] = a[i * m + j] - a[i * m + k] * a[k * m + j];
                }
            }
        }
        match boost {
            Some((tol, v)) if a[i * m + i].abs() <= tol => a[i * m + i] = v,
            None if a[i * m + i] == ZERO && pivot.is_none() => pivot = Some(i),
            _ => {}
        }
    }
    pivot
}

/// IC0 of the Hermitian `d` in place on its lower pattern: L with A = L L^H as rocSPARSE computes it with blocks of
/// `bd` x `bd` (csric0 with 1): its sums for L_ij are of L_jk conj(L_ik), the conjugate of the textbook's
/// L_ik conj(L_jk), as rocSPARSE's csric0 and bsric0 compute them (csric0_device.h; bsric0_device.h:190-214), except
/// within a diagonal block, where bsric0's kernels for blocks of up to 32 sum the textbook's (bsric0_device.h:
/// 327-328, 384-398); equal for real values. The first zero pivot.
fn ic0(d: &mut Dense, bd: usize) -> Option<usize> {
    let (m, mask, a) = (d.m, &d.mask, &mut d.a);
    let mut pivot = None;
    for i in 0..m {
        for j in 0..i {
            if !mask[i * m + j] {
                continue;
            }
            let mut s = a[i * m + j];
            for k in 0..j {
                if mask[i * m + k] && mask[j * m + k] {
                    let conj_sums = i / bd != j / bd;
                    let (x, y) = if conj_sums { (a[j * m + k], a[i * m + k]) } else { (a[i * m + k], a[j * m + k]) };
                    s = s - x * y.conj();
                }
            }
            a[i * m + j] = s / a[j * m + j];
        }
        let s = a[i * m + i].0 - (0..i).filter(|&k| mask[i * m + k]).map(|k| a[i * m + k].abs().powi(2)).sum::<f64>();
        if s <= 0.0 && pivot.is_none() {
            pivot = Some(i);
        }
        a[i * m + i] = C(s.max(0.0).sqrt(), 0.0);
    }
    pivot
}

/// The solution of the dense system A X = B (A m x m row-major, B m x n column-major), by Gaussian elimination
/// with partial pivoting.
fn dense_solve(m: usize, mut a: Vec<C>, mut b: Vec<C>, n: usize) -> Vec<C> {
    for k in 0..m {
        let p = (k..m).max_by(|&x, &y| a[x * m + k].abs().total_cmp(&a[y * m + k].abs())).unwrap();
        for j in 0..m {
            a.swap(k * m + j, p * m + j);
        }
        for c in 0..n {
            b.swap(c * m + k, c * m + p);
        }
        for i in k + 1..m {
            let f = a[i * m + k] / a[k * m + k];
            for j in k..m {
                a[i * m + j] = a[i * m + j] - f * a[k * m + j];
            }
            for c in 0..n {
                b[c * m + i] = b[c * m + i] - f * b[c * m + k];
            }
        }
    }
    for c in 0..n {
        for i in (0..m).rev() {
            let mut s = b[c * m + i];
            for j in i + 1..m {
                s = s - a[i * m + j] * b[c * m + j];
            }
            b[c * m + i] = s / a[i * m + i];
        }
    }
    b
}

/// The dense m x m matrix of diagonals `(offset, values)`: entry (i, i + offset) is `values[i]`.
fn banded(m: usize, diags: &[(isize, &[C])]) -> Vec<C> {
    let mut a = vec![ZERO; m * m];
    for &(o, v) in diags {
        for i in 0..m {
            let j = i as isize + o;
            if (0..m as isize).contains(&j) {
                a[i * m + j as usize] = v[i];
            }
        }
    }
    a
}

/// A diagonal of `m` values of magnitude below `scale`, plus `shift`, with its entries outside the matrix (the
/// first `-offset` or the last `offset`) zero.
fn diagonal<T: Num>(m: usize, seed: u32, offset: isize, scale: f64, shift: f64) -> Vec<C> {
    randc::<T>(m, seed)
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let j = i as isize + offset;
            if (0..m as isize).contains(&j) { T::of(C(c.0 * scale + shift, c.1 * scale)).c() } else { ZERO }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// Incomplete factorizations: one engine for the four families, through `Factor`.

/// A pointer argument made from device memory.
trait DevPtr: Copy {
    fn at(p: u64) -> Self;
}
impl<T> DevPtr for *const T {
    fn at(p: u64) -> Self {
        p as *const T
    }
}
impl<T> DevPtr for *mut T {
    fn at(p: u64) -> Self {
        p as *mut T
    }
}

/// An info object of an incomplete factorization.
trait Info: Copy {
    fn null() -> Self;
    unsafe fn create(p: *mut Self) -> St;
    unsafe fn destroy(self) -> St;
    unsafe fn zero_pivot(h: Handle, info: Self, position: *mut c_int) -> St;
}

macro_rules! info {
    ($t:ty, $create:ident, $destroy:ident, $pivot:ident) => {
        impl Info for $t {
            fn null() -> Self {
                null_mut()
            }
            unsafe fn create(p: *mut Self) -> St {
                unsafe { $create(p) }
            }
            unsafe fn destroy(self) -> St {
                unsafe { $destroy(self) }
            }
            unsafe fn zero_pivot(h: Handle, info: Self, position: *mut c_int) -> St {
                unsafe { $pivot(h, info, position) }
            }
        }
    };
}
info!(csric02Info_t, hipsparseCreateCsric02Info, hipsparseDestroyCsric02Info, hipsparseXcsric02_zeroPivot);
info!(csrilu02Info_t, hipsparseCreateCsrilu02Info, hipsparseDestroyCsrilu02Info, hipsparseXcsrilu02_zeroPivot);
info!(bsric02Info_t, hipsparseCreateBsric02Info, hipsparseDestroyBsric02Info, hipsparseXbsric02_zeroPivot);
info!(bsrilu02Info_t, hipsparseCreateBsrilu02Info, hipsparseDestroyBsrilu02Info, hipsparseXbsrilu02_zeroPivot);

/// A matrix on the device: CSR, or BSR of blocks bd x bd stored by `dir`.
struct Mat {
    descr: Md,
    rows: c_int,
    nnz: c_int,
    ptr: u64,
    col: u64,
    val: u64,
    bd: c_int,
    dir: Dir,
}

/// The functions of one incomplete factorization in one precision.
trait Factor<T> {
    type I: Info;
    const BLOCKED: bool;
    /// The buffer size, from every buffer-size function the family has (which must agree).
    unsafe fn size(&self, h: Handle, a: &Mat, info: Self::I) -> usize;
    unsafe fn analysis(&self, h: Handle, a: &Mat, info: Self::I, policy: Policy, buf: u64) -> St;
    unsafe fn factor(&self, h: Handle, a: &Mat, info: Self::I, policy: Policy, buf: u64) -> St;
    /// The numeric boost function, for an LU factorization.
    unsafe fn boost(&self, h: Handle, info: Self::I, enable: c_int, tol: *mut f64, val: *mut T) -> St;
}

type Boost<T, I> = unsafe extern "C" fn(Handle, I, c_int, *mut f64, *mut T) -> St;

type CsrSize<T, I, S> = unsafe extern "C" fn(Handle, c_int, c_int, Md, *mut T, Ci, Ci, I, *mut S) -> St;
type CsrStep<I, P> = unsafe extern "C" fn(Handle, c_int, c_int, Md, P, Ci, Ci, I, Policy, *mut c_void) -> St;

struct CsrFactor<T, I, P> {
    size: CsrSize<T, I, c_int>,
    size_ext: CsrSize<T, I, usize>,
    analysis: CsrStep<I, P>,
    factor: CsrStep<I, *mut T>,
    boost: Option<Boost<T, I>>,
}

impl<T: Num, I: Info, P: DevPtr> Factor<T> for CsrFactor<T, I, P> {
    type I = I;
    const BLOCKED: bool = false;
    unsafe fn size(&self, h: Handle, a: &Mat, info: I) -> usize {
        let (mut s, mut e) = (-1, 0usize);
        let v = a.val as *mut T;
        ok!((self.size)(h, a.rows, a.nnz, a.descr, v, a.ptr as Ci, a.col as Ci, info, &mut s));
        ok!((self.size_ext)(h, a.rows, a.nnz, a.descr, v, a.ptr as Ci, a.col as Ci, info, &mut e));
        assert!(s > 0 && e == s as usize, "bufferSize {s}, bufferSizeExt {e}");
        e
    }
    unsafe fn analysis(&self, h: Handle, a: &Mat, info: I, policy: Policy, buf: u64) -> St {
        let v = P::at(a.val);
        unsafe { (self.analysis)(h, a.rows, a.nnz, a.descr, v, a.ptr as Ci, a.col as Ci, info, policy, buf as _) }
    }
    unsafe fn factor(&self, h: Handle, a: &Mat, info: I, policy: Policy, buf: u64) -> St {
        let v = a.val as *mut T;
        unsafe { (self.factor)(h, a.rows, a.nnz, a.descr, v, a.ptr as Ci, a.col as Ci, info, policy, buf as _) }
    }
    unsafe fn boost(&self, h: Handle, info: I, enable: c_int, tol: *mut f64, val: *mut T) -> St {
        unsafe { (self.boost.unwrap())(h, info, enable, tol, val) }
    }
}

type BsrSize<T, I> = unsafe extern "C" fn(Handle, Dir, c_int, c_int, Md, *mut T, Ci, Ci, c_int, I, *mut c_int) -> St;
type BsrStep<I, P> =
    unsafe extern "C" fn(Handle, Dir, c_int, c_int, Md, P, Ci, Ci, c_int, I, Policy, *mut c_void) -> St;

struct BsrFactor<T, I, P> {
    size: BsrSize<T, I>,
    analysis: BsrStep<I, P>,
    factor: BsrStep<I, *mut T>,
    boost: Option<Boost<T, I>>,
}

impl<T: Num, I: Info, P: DevPtr> Factor<T> for BsrFactor<T, I, P> {
    type I = I;
    const BLOCKED: bool = true;
    unsafe fn size(&self, h: Handle, a: &Mat, info: I) -> usize {
        let mut s = -1;
        let (v, p, c) = (a.val as *mut T, a.ptr as Ci, a.col as Ci);
        ok!((self.size)(h, a.dir, a.rows, a.nnz, a.descr, v, p, c, a.bd, info, &mut s));
        assert!(s > 0, "bufferSize {s}");
        s as usize
    }
    unsafe fn analysis(&self, h: Handle, a: &Mat, info: I, policy: Policy, buf: u64) -> St {
        let (v, p, c) = (P::at(a.val), a.ptr as Ci, a.col as Ci);
        unsafe { (self.analysis)(h, a.dir, a.rows, a.nnz, a.descr, v, p, c, a.bd, info, policy, buf as _) }
    }
    unsafe fn factor(&self, h: Handle, a: &Mat, info: I, policy: Policy, buf: u64) -> St {
        let (v, p, c) = (a.val as *mut T, a.ptr as Ci, a.col as Ci);
        unsafe { (self.factor)(h, a.dir, a.rows, a.nnz, a.descr, v, p, c, a.bd, info, policy, buf as _) }
    }
    unsafe fn boost(&self, h: Handle, info: I, enable: c_int, tol: *mut f64, val: *mut T) -> St {
        unsafe { (self.boost.unwrap())(h, info, enable, tol, val) }
    }
}

/// The zero-pivot status and position of `info`, read into host or device memory per the pointer mode.
unsafe fn pivot<I: Info>(h: Handle, info: I, device: bool) -> (St, i32) {
    if device {
        let p = upload(&[7i32]);
        let s = unsafe { I::zero_pivot(h, info, p as *mut c_int) };
        (s, download::<i32>(p, 1)[0])
    } else {
        let mut p = 7;
        (unsafe { I::zero_pivot(h, info, &mut p) }, p)
    }
}

/// Factorized values, the (row, column) of each, and the zero pivots after the analysis and the factorization.
type Factorized<T> = (Vec<T>, Vec<(usize, usize)>, (St, i32), (St, i32));

/// One configuration of a factorization run.
#[derive(Clone, Copy)]
struct Run {
    base: u32,
    device: bool,
    policy: Policy,
    bd: usize,
    dir: Dir,
}

/// Factorizes `d` on the device: the values (with the (row, column) of each) and the zero pivots after the analysis
/// and after the factorization.
fn factorize<T: Num, F: Factor<T>>(h: Handle, f: &F, d: &Dense, r: Run, boost: Option<(f64, C)>) -> Factorized<T> {
    let (ptr, col, pos) = if F::BLOCKED { bsr(d, r.bd, r.dir) } else { csr(d) };
    let vals: Vec<T> = pos.iter().map(|&(i, j)| T::of(d.a[i * d.m + j])).collect();
    let a = Mat {
        descr: descr(r.base),
        rows: (ptr.len() - 1) as c_int,
        nnz: col.len() as c_int,
        ptr: upload(&based(&ptr, r.base)),
        col: upload(&based(&col, r.base)),
        val: upload(&vals),
        bd: r.bd as c_int,
        dir: r.dir,
    };
    let mut info = F::I::null();
    ok!(F::I::create(&mut info));
    unsafe {
        let buf = buffer(f.size(h, &a, info));
        ok!(f.analysis(h, &a, info, r.policy, buf));
        let after_analysis = pivot(h, info, r.device);
        // Host scalars live until the factorization reads them.
        let (mut tol, mut val) = boost.map_or((0.0, T::default()), |(t, v)| (t, T::of(v)));
        let (mut dtol, mut dval) = (0, 0);
        if boost.is_some() {
            if r.device {
                (dtol, dval) = (upload(&[tol]), upload(&[val]));
                ok!(f.boost(h, info, 1, dtol as *mut f64, dval as *mut T));
            } else {
                ok!(f.boost(h, info, 1, &mut tol, &mut val));
            }
        }
        ok!(f.factor(h, &a, info, r.policy, buf));
        let after_factor = pivot(h, info, r.device);
        if boost.is_some() {
            let (mut t, mut v) = (0f64, T::default());
            let mode = if r.device { HIPSPARSE_POINTER_MODE_DEVICE } else { HIPSPARSE_POINTER_MODE_HOST };
            ok!(hipsparseSetPointerMode(h, HIPSPARSE_POINTER_MODE_HOST));
            ok!(f.boost(h, info, 0, &mut t, &mut v));
            ok!(hipsparseSetPointerMode(h, mode));
            if r.device {
                free(dtol);
                free(dval);
            }
        }
        ok!(info.destroy());
        let got = download::<T>(a.val, vals.len());
        free(buf);
        free(a.ptr);
        free(a.col);
        ok!(hipsparseDestroyMatDescr(a.descr));
        (got, pos, after_analysis, after_factor)
    }
}

/// Checks an incomplete factorization (LU if `lu`, else Cholesky) against the CPU's on a CSR matrix (or BSR of
/// blocks 3 x 3): both index bases and pointer modes, both solve policies and (BSR) block directions, the zero pivot
/// of a zero diagonal and, for LU, the numeric boost replacing it.
fn check_factor<T: Num, F: Factor<T>>(h: Handle, f: &F, lu: bool) {
    let bd = if F::BLOCKED { 3 } else { 1 };
    let mb = if F::BLOCKED { 8 } else { 24 };
    let m = mb * bd;
    let runs = [
        Run { base: 0, device: false, policy: HIPSPARSE_SOLVE_POLICY_USE_LEVEL, bd, dir: HIPSPARSE_DIRECTION_ROW },
        Run { base: 1, device: true, policy: HIPSPARSE_SOLVE_POLICY_NO_LEVEL, bd, dir: HIPSPARSE_DIRECTION_COLUMN },
    ];
    for (n, r) in runs.into_iter().enumerate() {
        let what = format!(
            "{} {}, base {}, device {}",
            if lu { "LU" } else { "IC" },
            std::any::type_name::<T>(),
            r.base,
            r.device
        );
        let mode = if r.device { HIPSPARSE_POINTER_MODE_DEVICE } else { HIPSPARSE_POINTER_MODE_HOST };
        ok!(hipsparseSetPointerMode(h, mode));
        let mut d = dominant::<T>(expand(&pattern(mb, 20 + n as u32, 30, !lu), mb, bd), m, 30 + n as u32, !lu);

        let (got, pos, pa, pf) = factorize(h, f, &d, r, None);
        assert_eq!((pa, pf), ((HIPSPARSE_STATUS_SUCCESS, -1), (HIPSPARSE_STATUS_SUCCESS, -1)), "{what}: pivots");
        let mut want = d.clone();
        assert_eq!(if lu { ilu0(&mut want, None) } else { ic0(&mut want, bd) }, None);
        // IC0 defines the lower triangle only.
        let keep: Vec<usize> = (0..pos.len()).filter(|&k| lu || pos[k].0 >= pos[k].1).collect();
        let w: Vec<C> = keep.iter().map(|&k| want.a[pos[k].0 * m + pos[k].1]).collect();
        assert_close(&keep.iter().map(|&k| got[k]).collect::<Vec<_>>(), &w, &what);

        // A zero diagonal (block) at (block) row 3.
        let k = 3;
        isolate(&mut d, k * bd, (k + 1) * bd);
        let (_, _, pa, pf) = factorize(h, f, &d, r, None);
        assert_eq!(pa, (HIPSPARSE_STATUS_SUCCESS, -1), "{what}: analysis pivot");
        assert_eq!(pf, (HIPSPARSE_STATUS_ZERO_PIVOT, (k + r.base as usize) as i32), "{what}: zero pivot");

        if lu {
            let b = T::of(C(0.3, 0.2)).c();
            let (got, pos, _, pf) = factorize(h, f, &d, r, Some((0.5, b)));
            assert_eq!(pf, (HIPSPARSE_STATUS_SUCCESS, -1), "{what}: boosted pivot");
            let mut want = d.clone();
            ilu0(&mut want, Some((0.5, b)));
            let w: Vec<C> = pos.iter().map(|&(i, j)| want.a[i * m + j]).collect();
            assert_close(&got, &w, &format!("{what}, boosted"));
        }
    }
    ok!(hipsparseSetPointerMode(h, HIPSPARSE_POINTER_MODE_HOST));
}

#[test]
fn csric02_matches_ic0_on_the_cpu() {
    let Some(h) = setup() else { return };
    macro_rules! go {
        ($t:ty, $size:ident, $ext:ident, $analysis:ident, $factor:ident) => {
            check_factor::<$t, _>(
                h,
                &CsrFactor { size: $size, size_ext: $ext, analysis: $analysis, factor: $factor, boost: None },
                false,
            )
        };
    }
    go!(
        f32,
        hipsparseScsric02_bufferSize,
        hipsparseScsric02_bufferSizeExt,
        hipsparseScsric02_analysis,
        hipsparseScsric02
    );
    go!(
        f64,
        hipsparseDcsric02_bufferSize,
        hipsparseDcsric02_bufferSizeExt,
        hipsparseDcsric02_analysis,
        hipsparseDcsric02
    );
    go!(
        hipComplex,
        hipsparseCcsric02_bufferSize,
        hipsparseCcsric02_bufferSizeExt,
        hipsparseCcsric02_analysis,
        hipsparseCcsric02
    );
    go!(
        hipDoubleComplex,
        hipsparseZcsric02_bufferSize,
        hipsparseZcsric02_bufferSizeExt,
        hipsparseZcsric02_analysis,
        hipsparseZcsric02
    );
    ok!(hipsparseDestroy(h));
}

#[test]
fn csrilu02_matches_ilu0_on_the_cpu() {
    let Some(h) = setup() else { return };
    macro_rules! go {
        ($t:ty, $size:ident, $ext:ident, $analysis:ident, $factor:ident, $boost:ident) => {
            check_factor::<$t, _>(
                h,
                &CsrFactor { size: $size, size_ext: $ext, analysis: $analysis, factor: $factor, boost: Some($boost) },
                true,
            )
        };
    }
    go!(
        f32,
        hipsparseScsrilu02_bufferSize,
        hipsparseScsrilu02_bufferSizeExt,
        hipsparseScsrilu02_analysis,
        hipsparseScsrilu02,
        hipsparseScsrilu02_numericBoost
    );
    go!(
        f64,
        hipsparseDcsrilu02_bufferSize,
        hipsparseDcsrilu02_bufferSizeExt,
        hipsparseDcsrilu02_analysis,
        hipsparseDcsrilu02,
        hipsparseDcsrilu02_numericBoost
    );
    go!(
        hipComplex,
        hipsparseCcsrilu02_bufferSize,
        hipsparseCcsrilu02_bufferSizeExt,
        hipsparseCcsrilu02_analysis,
        hipsparseCcsrilu02,
        hipsparseCcsrilu02_numericBoost
    );
    go!(
        hipDoubleComplex,
        hipsparseZcsrilu02_bufferSize,
        hipsparseZcsrilu02_bufferSizeExt,
        hipsparseZcsrilu02_analysis,
        hipsparseZcsrilu02,
        hipsparseZcsrilu02_numericBoost
    );
    ok!(hipsparseDestroy(h));
}

#[test]
fn bsric02_matches_ic0_on_the_cpu() {
    let Some(h) = setup() else { return };
    macro_rules! go {
        ($t:ty, $size:ident, $analysis:ident, $factor:ident) => {
            check_factor::<$t, _>(
                h,
                &BsrFactor { size: $size, analysis: $analysis, factor: $factor, boost: None },
                false,
            )
        };
    }
    go!(f32, hipsparseSbsric02_bufferSize, hipsparseSbsric02_analysis, hipsparseSbsric02);
    go!(f64, hipsparseDbsric02_bufferSize, hipsparseDbsric02_analysis, hipsparseDbsric02);
    go!(hipComplex, hipsparseCbsric02_bufferSize, hipsparseCbsric02_analysis, hipsparseCbsric02);
    go!(hipDoubleComplex, hipsparseZbsric02_bufferSize, hipsparseZbsric02_analysis, hipsparseZbsric02);
    ok!(hipsparseDestroy(h));
}

#[test]
fn bsrilu02_matches_ilu0_on_the_cpu() {
    let Some(h) = setup() else { return };
    macro_rules! go {
        ($t:ty, $size:ident, $analysis:ident, $factor:ident, $boost:ident) => {
            check_factor::<$t, _>(
                h,
                &BsrFactor { size: $size, analysis: $analysis, factor: $factor, boost: Some($boost) },
                true,
            )
        };
    }
    go!(
        f32,
        hipsparseSbsrilu02_bufferSize,
        hipsparseSbsrilu02_analysis,
        hipsparseSbsrilu02,
        hipsparseSbsrilu02_numericBoost
    );
    go!(
        f64,
        hipsparseDbsrilu02_bufferSize,
        hipsparseDbsrilu02_analysis,
        hipsparseDbsrilu02,
        hipsparseDbsrilu02_numericBoost
    );
    go!(
        hipComplex,
        hipsparseCbsrilu02_bufferSize,
        hipsparseCbsrilu02_analysis,
        hipsparseCbsrilu02,
        hipsparseCbsrilu02_numericBoost
    );
    go!(
        hipDoubleComplex,
        hipsparseZbsrilu02_bufferSize,
        hipsparseZbsrilu02_analysis,
        hipsparseZbsrilu02,
        hipsparseZbsrilu02_numericBoost
    );
    ok!(hipsparseDestroy(h));
}

// ---------------------------------------------------------------------------------------------------------------
// Tridiagonal and pentadiagonal solvers.

type GtsvSize<T> =
    unsafe extern "C" fn(Handle, c_int, c_int, *const T, *const T, *const T, *const T, c_int, *mut usize) -> St;
type Gtsv<T> =
    unsafe extern "C" fn(Handle, c_int, c_int, *const T, *const T, *const T, *mut T, c_int, *mut c_void) -> St;

/// gtsv2 (`pivot`, on a matrix that needs pivoting) or gtsv2_nopivot (on a diagonally dominant one): 3 right-hand
/// sides of leading dimension m + 3, whose padding stays.
fn check_gtsv2<T: Num>(h: Handle, size: GtsvSize<T>, solve: Gtsv<T>, pivot: bool) {
    let (m, n, ldb) = (17, 3, 20);
    let (scale, shift) = if pivot { (0.2, 0.0) } else { (1.0, 4.0) };
    let (dl, d, du) =
        (diagonal::<T>(m, 1, -1, 1.0, 0.0), diagonal::<T>(m, 2, 0, scale, shift), diagonal::<T>(m, 3, 1, 1.0, 0.0));
    let b = randc::<T>(ldb * n, 4);
    let (ddl, dd, ddu, db) =
        (upload(&to_t::<T>(&dl)), upload(&to_t::<T>(&d)), upload(&to_t::<T>(&du)), upload(&to_t::<T>(&b)));
    let mut bytes = 0;
    ok!(size(h, m as c_int, n as c_int, ddl as _, dd as _, ddu as _, db as _, ldb as c_int, &mut bytes));
    let buf = buffer(bytes);
    ok!(solve(h, m as c_int, n as c_int, ddl as _, dd as _, ddu as _, db as _, ldb as c_int, buf as _));
    let got = download::<T>(db, ldb * n);
    let a = banded(m, &[(-1, &dl), (0, &d), (1, &du)]);
    let packed: Vec<C> = (0..n).flat_map(|c| b[c * ldb..c * ldb + m].to_vec()).collect();
    let x = dense_solve(m, a, packed, n);
    for c in 0..n {
        let what = format!("gtsv2 {} pivot {pivot}, column {c}", std::any::type_name::<T>());
        assert_close(&got[c * ldb..c * ldb + m], &x[c * m..(c + 1) * m], &what);
        assert_eq!(&got[c * ldb + m..(c + 1) * ldb], &to_t::<T>(&b[c * ldb + m..(c + 1) * ldb])[..], "{what}: padding");
    }
    for p in [ddl, dd, ddu, buf] {
        free(p);
    }
}

#[test]
fn gtsv2_and_gtsv2_nopivot_match_a_dense_solve() {
    let Some(h) = setup() else { return };
    check_gtsv2::<f32>(h, hipsparseSgtsv2_bufferSizeExt, hipsparseSgtsv2, true);
    check_gtsv2::<f64>(h, hipsparseDgtsv2_bufferSizeExt, hipsparseDgtsv2, true);
    check_gtsv2::<hipComplex>(h, hipsparseCgtsv2_bufferSizeExt, hipsparseCgtsv2, true);
    check_gtsv2::<hipDoubleComplex>(h, hipsparseZgtsv2_bufferSizeExt, hipsparseZgtsv2, true);
    check_gtsv2::<f32>(h, hipsparseSgtsv2_nopivot_bufferSizeExt, hipsparseSgtsv2_nopivot, false);
    check_gtsv2::<f64>(h, hipsparseDgtsv2_nopivot_bufferSizeExt, hipsparseDgtsv2_nopivot, false);
    check_gtsv2::<hipComplex>(h, hipsparseCgtsv2_nopivot_bufferSizeExt, hipsparseCgtsv2_nopivot, false);
    check_gtsv2::<hipDoubleComplex>(h, hipsparseZgtsv2_nopivot_bufferSizeExt, hipsparseZgtsv2_nopivot, false);
    ok!(hipsparseDestroy(h));
}

type StridedSize<T> =
    unsafe extern "C" fn(Handle, c_int, *const T, *const T, *const T, *const T, c_int, c_int, *mut usize) -> St;
type Strided<T> =
    unsafe extern "C" fn(Handle, c_int, *const T, *const T, *const T, *mut T, c_int, c_int, *mut c_void) -> St;

/// gtsv2StridedBatch: 3 diagonally dominant systems m = 17 at a stride of 19.
fn check_gtsv2_strided<T: Num>(h: Handle, size: StridedSize<T>, solve: Strided<T>) {
    let (m, batch, stride) = (17, 3, 19);
    let mut all = [vec![], vec![], vec![], vec![]];
    for s in 0..batch {
        let seed = 10 * s as u32;
        let parts = [
            diagonal::<T>(m, seed + 1, -1, 1.0, 0.0),
            diagonal::<T>(m, seed + 2, 0, 1.0, 4.0),
            diagonal::<T>(m, seed + 3, 1, 1.0, 0.0),
            randc::<T>(m, seed + 4),
        ];
        for (v, p) in all.iter_mut().zip(parts) {
            v.extend(p);
            v.extend([C(9.0, 0.0); 2]);
        }
    }
    let dev: Vec<u64> = all.iter().map(|v| upload(&to_t::<T>(v))).collect();
    let (b, st) = (batch as c_int, stride as c_int);
    let mut bytes = 0;
    ok!(size(h, m as c_int, dev[0] as _, dev[1] as _, dev[2] as _, dev[3] as _, b, st, &mut bytes));
    let buf = buffer(bytes);
    ok!(solve(h, m as c_int, dev[0] as _, dev[1] as _, dev[2] as _, dev[3] as _, b, st, buf as _));
    let got = download::<T>(dev[3], stride * batch);
    for s in 0..batch {
        let o = s * stride;
        let a = banded(m, &[(-1, &all[0][o..]), (0, &all[1][o..]), (1, &all[2][o..])]);
        let x = dense_solve(m, a, all[3][o..o + m].to_vec(), 1);
        assert_close(&got[o..o + m], &x, &format!("gtsv2StridedBatch {} system {s}", std::any::type_name::<T>()));
    }
    for p in [dev[0], dev[1], dev[2], buf] {
        free(p);
    }
}

#[test]
fn gtsv2_strided_batch_matches_a_dense_solve() {
    let Some(h) = setup() else { return };
    check_gtsv2_strided::<f32>(h, hipsparseSgtsv2StridedBatch_bufferSizeExt, hipsparseSgtsv2StridedBatch);
    check_gtsv2_strided::<f64>(h, hipsparseDgtsv2StridedBatch_bufferSizeExt, hipsparseDgtsv2StridedBatch);
    check_gtsv2_strided::<hipComplex>(h, hipsparseCgtsv2StridedBatch_bufferSizeExt, hipsparseCgtsv2StridedBatch);
    check_gtsv2_strided::<hipDoubleComplex>(h, hipsparseZgtsv2StridedBatch_bufferSizeExt, hipsparseZgtsv2StridedBatch);
    ok!(hipsparseDestroy(h));
}

/// The diagonals (offsets `offsets`) and right-hand sides of `batch` diagonally dominant systems m x m, each array
/// interleaved (entry i of system s at i * batch + s), and each system's dense solution.
fn interleaved<T: Num>(m: usize, batch: usize, offsets: &[isize], seed: u32) -> (Vec<Vec<C>>, Vec<Vec<C>>) {
    let mut arrays = vec![vec![ZERO; m * batch]; offsets.len() + 1];
    let mut solutions = vec![];
    for s in 0..batch {
        let seed = seed + 10 * s as u32;
        let diags: Vec<Vec<C>> = offsets
            .iter()
            .enumerate()
            .map(|(k, &o)| diagonal::<T>(m, seed + k as u32, o, 1.0, if o == 0 { 6.0 } else { 0.0 }))
            .collect();
        let rhs = randc::<T>(m, seed + 9);
        let a = banded(m, &offsets.iter().zip(&diags).map(|(&o, v)| (o, &v[..])).collect::<Vec<_>>());
        solutions.push(dense_solve(m, a, rhs.clone(), 1));
        for (arr, v) in arrays.iter_mut().zip(diags.iter().chain([&rhs])) {
            for i in 0..m {
                arr[i * batch + s] = v[i];
            }
        }
    }
    (arrays, solutions)
}

type InterSize<T> =
    unsafe extern "C" fn(Handle, c_int, c_int, *const T, *const T, *const T, *const T, c_int, *mut usize) -> St;
type Inter<T> = unsafe extern "C" fn(Handle, c_int, c_int, *mut T, *mut T, *mut T, *mut T, c_int, *mut c_void) -> St;

/// gtsvInterleavedBatch with each algorithm (0 Thomas, 1 LU, 2 QR): 5 systems m = 17.
fn check_gtsv_interleaved<T: Num>(h: Handle, size: InterSize<T>, solve: Inter<T>) {
    let (m, batch) = (17, 5);
    let (arrays, x) = interleaved::<T>(m, batch, &[-1, 0, 1], 40);
    for algo in 0..3 {
        let dev: Vec<u64> = arrays.iter().map(|v| upload(&to_t::<T>(v))).collect();
        let (mc, b) = (m as c_int, batch as c_int);
        let mut bytes = 0;
        ok!(size(h, algo, mc, dev[0] as _, dev[1] as _, dev[2] as _, dev[3] as _, b, &mut bytes));
        let buf = buffer(bytes);
        ok!(solve(h, algo, mc, dev[0] as _, dev[1] as _, dev[2] as _, dev[3] as _, b, buf as _));
        let got = download::<T>(dev[3], m * batch);
        for (s, xs) in x.iter().enumerate() {
            let g: Vec<T> = (0..m).map(|i| got[i * batch + s]).collect();
            assert_close(
                &g,
                xs,
                &format!("gtsvInterleavedBatch {} algo {algo} system {s}", std::any::type_name::<T>()),
            );
        }
        for p in [dev[0], dev[1], dev[2], buf] {
            free(p);
        }
    }
}

#[test]
fn gtsv_interleaved_batch_matches_a_dense_solve() {
    let Some(h) = setup() else { return };
    check_gtsv_interleaved::<f32>(h, hipsparseSgtsvInterleavedBatch_bufferSizeExt, hipsparseSgtsvInterleavedBatch);
    check_gtsv_interleaved::<f64>(h, hipsparseDgtsvInterleavedBatch_bufferSizeExt, hipsparseDgtsvInterleavedBatch);
    check_gtsv_interleaved::<hipComplex>(
        h,
        hipsparseCgtsvInterleavedBatch_bufferSizeExt,
        hipsparseCgtsvInterleavedBatch,
    );
    check_gtsv_interleaved::<hipDoubleComplex>(
        h,
        hipsparseZgtsvInterleavedBatch_bufferSizeExt,
        hipsparseZgtsvInterleavedBatch,
    );
    ok!(hipsparseDestroy(h));
}

type GpsvSize<T> = unsafe extern "C" fn(
    Handle,
    c_int,
    c_int,
    *const T,
    *const T,
    *const T,
    *const T,
    *const T,
    *const T,
    c_int,
    *mut usize,
) -> St;
type Gpsv<T> = unsafe extern "C" fn(
    Handle,
    c_int,
    c_int,
    *mut T,
    *mut T,
    *mut T,
    *mut T,
    *mut T,
    *mut T,
    c_int,
    *mut c_void,
) -> St;

/// gpsvInterleavedBatch (algorithm 0, QR): 5 pentadiagonal systems of 17 rows, then of 3 and of 4.
fn check_gpsv<T: Num>(h: Handle, size: GpsvSize<T>, solve: Gpsv<T>) {
    for m in [17, 3, 4] {
        check_gpsv_of::<T>(h, size, solve, m);
    }
}

fn check_gpsv_of<T: Num>(h: Handle, size: GpsvSize<T>, solve: Gpsv<T>, m: usize) {
    let batch = 5;
    let (arrays, x) = interleaved::<T>(m, batch, &[-2, -1, 0, 1, 2], 50);
    let d: Vec<u64> = arrays.iter().map(|v| upload(&to_t::<T>(v))).collect();
    let (mc, b) = (m as c_int, batch as c_int);
    let mut bytes = 0;
    ok!(size(h, 0, mc, d[0] as _, d[1] as _, d[2] as _, d[3] as _, d[4] as _, d[5] as _, b, &mut bytes));
    let buf = buffer(bytes);
    ok!(solve(h, 0, mc, d[0] as _, d[1] as _, d[2] as _, d[3] as _, d[4] as _, d[5] as _, b, buf as _));
    let got = download::<T>(d[5], m * batch);
    for (s, xs) in x.iter().enumerate() {
        let g: Vec<T> = (0..m).map(|i| got[i * batch + s]).collect();
        assert_close(&g, xs, &format!("gpsvInterleavedBatch {} system {s}", std::any::type_name::<T>()));
    }
    for p in [d[0], d[1], d[2], d[3], d[4], buf] {
        free(p);
    }
}

#[test]
fn gpsv_interleaved_batch_matches_a_dense_solve() {
    let Some(h) = setup() else { return };
    check_gpsv::<f32>(h, hipsparseSgpsvInterleavedBatch_bufferSizeExt, hipsparseSgpsvInterleavedBatch);
    check_gpsv::<f64>(h, hipsparseDgpsvInterleavedBatch_bufferSizeExt, hipsparseDgpsvInterleavedBatch);
    check_gpsv::<hipComplex>(h, hipsparseCgpsvInterleavedBatch_bufferSizeExt, hipsparseCgpsvInterleavedBatch);
    check_gpsv::<hipDoubleComplex>(h, hipsparseZgpsvInterleavedBatch_bufferSizeExt, hipsparseZgpsvInterleavedBatch);
    ok!(hipsparseDestroy(h));
}

// ---------------------------------------------------------------------------------------------------------------
// Coloring and unsorted CSR.

type Color<T, R> = unsafe extern "C" fn(
    Handle,
    c_int,
    c_int,
    Md,
    *const T,
    Ci,
    Ci,
    *const R,
    *mut c_int,
    *mut c_int,
    *mut c_int,
    hipsparseColorInfo_t,
) -> St;

/// csrcolor on a symmetric pattern, both index bases, coloring all nodes and half of them: colors below ncolors, no
/// two adjacent rows of one color, and a reordering that is a permutation grouping each color.
fn check_csrcolor<T: Num>(h: Handle, color: Color<T, T::Real>) {
    let m = 40;
    let d = dominant::<T>(pattern(m, 60, 12, true), m, 61, true);
    let (ptr, col, pos) = csr(&d);
    let vals: Vec<T> = pos.iter().map(|&(i, j)| T::of(d.a[i * m + j])).collect();
    for (base, fraction) in [(0, 1.0), (1, 1.0), (0, 0.5)] {
        let what = format!("csrcolor {} base {base} fraction {fraction}", std::any::type_name::<T>());
        let ds = descr(base);
        let (dp, dc, dv) = (upload(&based(&ptr, base)), upload(&based(&col, base)), upload(&vals));
        let (dcolor, dreorder) = (upload(&vec![-1i32; m]), upload(&vec![-1i32; m]));
        let mut info = null_mut();
        ok!(hipsparseCreateColorInfo(&mut info));
        let (frac, mut ncolors) = (T::real(fraction), -1);
        ok!(color(
            h,
            m as c_int,
            col.len() as c_int,
            ds,
            dv as _,
            dp as _,
            dc as _,
            &frac,
            &mut ncolors,
            dcolor as _,
            dreorder as _,
            info
        ));
        let (coloring, reordering) = (download::<i32>(dcolor, m), download::<i32>(dreorder, m));
        ok!(hipsparseDestroyColorInfo(info));
        ok!(hipsparseDestroyMatDescr(ds));
        for p in [dp, dc, dv] {
            free(p);
        }
        assert!(ncolors >= 1 && ncolors as usize <= m, "{what}: {ncolors} colors");
        // rocSPARSE's colors and reordering count from zero whatever the index base (rocsparse_csrcolor.cpp: the
        // JPL kernels write colors from 0, the reordering is a sorted identity).
        let b = 0;
        assert!(coloring.iter().all(|&c| (b..ncolors + b).contains(&c)), "{what}: coloring {coloring:?}");
        for &(i, j) in &pos {
            assert!(i == j || coloring[i] != coloring[j], "{what}: rows {i} and {j} share color {}", coloring[i]);
        }
        // The reordering is a permutation of the rows.
        let mut sorted = reordering.clone();
        sorted.sort();
        assert_eq!(sorted, (b..m as i32 + b).collect::<Vec<_>>(), "{what}: reordering {reordering:?}");
        // Each color used is one run of the reordering.
        let colors: Vec<i32> = reordering.iter().map(|&r| coloring[(r - b) as usize]).collect();
        let mut used: Vec<i32> = coloring.clone();
        used.sort();
        used.dedup();
        let runs = colors.windows(2).filter(|w| w[0] != w[1]).count() + 1;
        assert_eq!(runs, used.len(), "{what}: colors in reordering {colors:?}");
    }
}

#[test]
fn csrcolor_colors_adjacent_rows_differently() {
    let Some(h) = setup() else { return };
    check_csrcolor::<f32>(h, hipsparseScsrcolor);
    check_csrcolor::<f64>(h, hipsparseDcsrcolor);
    check_csrcolor::<hipComplex>(h, hipsparseCcsrcolor);
    check_csrcolor::<hipDoubleComplex>(h, hipsparseZcsrcolor);
    ok!(hipsparseDestroy(h));
}

type U2cSize<T> =
    unsafe extern "C" fn(Handle, c_int, c_int, c_int, *mut T, Ci, *mut c_int, csru2csrInfo_t, *mut usize) -> St;
type U2c<T> =
    unsafe extern "C" fn(Handle, c_int, c_int, c_int, Md, *mut T, Ci, *mut c_int, csru2csrInfo_t, *mut c_void) -> St;

/// csru2csr sorts each row of an unsorted 12 x 15 CSR matrix (values with their columns); csr2csru restores the
/// unsorted order. Both index bases.
fn check_csru2csr<T: Num>(h: Handle, size: U2cSize<T>, sort: U2c<T>, unsort: U2c<T>) {
    let (m, n) = (12, 15);
    let r = xorshift(m * n, 70);
    let mask: Vec<bool> = (0..m * n).map(|k| r[k] % 100 < 40).collect();
    let v = randc::<T>(m * n, 71);
    let (mut ptr, mut col, mut val) = (vec![0], vec![], vec![]);
    for i in 0..m {
        ptr.push(ptr[i] + (0..n).filter(|&j| mask[i * n + j]).count() as i32);
        col.extend((0..n as i32).filter(|&j| mask[i * n + j as usize]));
        val.extend((0..n).filter(|&j| mask[i * n + j]).map(|j| T::of(v[i * n + j])));
    }
    // Unsorted: each row rotated and its first two entries swapped.
    let (mut ucol, mut uval) = (col.clone(), val.clone());
    for i in 0..m {
        let (lo, hi) = (ptr[i] as usize, ptr[i + 1] as usize);
        if hi - lo >= 2 {
            ucol[lo..hi].rotate_left(i % (hi - lo));
            uval[lo..hi].rotate_left(i % (hi - lo));
            ucol.swap(lo, lo + 1);
            uval.swap(lo, lo + 1);
        }
    }
    assert_ne!(ucol, col);
    let nnz = col.len();
    for base in [0, 1] {
        let what = format!("csru2csr {} base {base}", std::any::type_name::<T>());
        let ds = descr(base);
        let (dp, dc, dv) = (upload(&based(&ptr, base)), upload(&based(&ucol, base)), upload(&uval));
        let mut info = null_mut();
        ok!(hipsparseCreateCsru2csrInfo(&mut info));
        let (mc, nc, z) = (m as c_int, n as c_int, nnz as c_int);
        let mut bytes = 0;
        ok!(size(h, mc, nc, z, dv as _, dp as _, dc as _, info, &mut bytes));
        let buf = buffer(bytes);
        ok!(sort(h, mc, nc, z, ds, dv as _, dp as _, dc as _, info, buf as _));
        let got_col = download_keep::<i32>(dc, nnz);
        let got_val = download_keep::<T>(dv, nnz);
        assert_eq!(got_col, based(&col, base), "{what}: columns");
        assert_eq!(got_val, val, "{what}: values");
        ok!(unsort(h, mc, nc, z, ds, dv as _, dp as _, dc as _, info, buf as _));
        assert_eq!(download::<i32>(dc, nnz), based(&ucol, base), "{what}: csr2csru columns");
        assert_eq!(download::<T>(dv, nnz), uval, "{what}: csr2csru values");
        ok!(hipsparseDestroyCsru2csrInfo(info));
        ok!(hipsparseDestroyMatDescr(ds));
        free(dp);
        free(buf);
    }
}

/// `n` values of the device memory `p`, which stays allocated.
fn download_keep<T: Copy + Default>(p: u64, n: usize) -> Vec<T> {
    let copy = upload(&vec![T::default(); n]);
    let d = zlocm_cuda::driver().unwrap();
    assert_eq!(unsafe { (d.cuMemcpy)(copy, p, n * size_of::<T>()) }, zlocm_cuda::CUDA_SUCCESS);
    download(copy, n)
}

#[test]
fn csru2csr_and_csr2csru_sort_and_restore_rows() {
    let Some(h) = setup() else { return };
    check_csru2csr::<f32>(h, hipsparseScsru2csr_bufferSizeExt, hipsparseScsru2csr, hipsparseScsr2csru);
    check_csru2csr::<f64>(h, hipsparseDcsru2csr_bufferSizeExt, hipsparseDcsru2csr, hipsparseDcsr2csru);
    check_csru2csr::<hipComplex>(h, hipsparseCcsru2csr_bufferSizeExt, hipsparseCcsru2csr, hipsparseCcsr2csru);
    check_csru2csr::<hipDoubleComplex>(h, hipsparseZcsru2csr_bufferSizeExt, hipsparseZcsru2csr, hipsparseZcsr2csru);
    ok!(hipsparseDestroy(h));
}

// ---------------------------------------------------------------------------------------------------------------
// Invalid arguments.

#[test]
fn invalid_arguments_return_their_status() {
    let Some(h) = setup() else { return };
    let nul = null_mut();
    let dm = upload(&[1f64; 4]);
    let di = upload(&[0i32; 4]);
    let (v, p) = (dm as *mut f64, di as *mut c_int);
    let ds = descr(0);
    let mut bytes = 0usize;
    let mut size = 0;
    unsafe {
        // Null handle.
        let mut ic = null_mut();
        ok!(hipsparseCreateCsric02Info(&mut ic));
        assert_eq!(hipsparseDcsric02_bufferSize(nul, 1, 1, ds, v, p, p, ic, &mut size), HIPSPARSE_STATUS_INVALID_VALUE);
        assert_eq!(
            hipsparseDcsric02_bufferSizeExt(nul, 1, 1, ds, v, p, p, ic, &mut bytes),
            HIPSPARSE_STATUS_INVALID_VALUE
        );
        let mut pos = 0;
        assert_eq!(hipsparseXcsric02_zeroPivot(nul, ic, &mut pos), HIPSPARSE_STATUS_INVALID_VALUE);
        // Negative sizes.
        assert_eq!(hipsparseDcsric02_bufferSize(h, -1, 1, ds, v, p, p, ic, &mut size), HIPSPARSE_STATUS_INVALID_VALUE);
        assert_eq!(
            hipsparseDcsric02_bufferSizeExt(h, -1, 1, ds, v, p, p, ic, &mut bytes),
            HIPSPARSE_STATUS_INVALID_VALUE
        );
        ok!(hipsparseDestroyCsric02Info(ic));
        let mut ilu = null_mut();
        ok!(hipsparseCreateCsrilu02Info(&mut ilu));
        // A null size.
        assert_eq!(
            hipsparseDcsrilu02_bufferSizeExt(h, 1, 1, ds, v, p, p, ilu, null_mut()),
            HIPSPARSE_STATUS_INVALID_VALUE
        );
        ok!(hipsparseDestroyCsrilu02Info(ilu));
        let mut ci = null_mut();
        ok!(hipsparseCreateColorInfo(&mut ci));
        let (frac, mut nc) = (1f64, 0);
        assert_eq!(
            hipsparseDcsrcolor(h, -1, 1, ds, v, p, p, &frac, &mut nc, p, null_mut(), ci),
            HIPSPARSE_STATUS_INVALID_VALUE
        );
        ok!(hipsparseDestroyColorInfo(ci));
        let mut ui = null_mut();
        ok!(hipsparseCreateCsru2csrInfo(&mut ui));
        assert_eq!(
            hipsparseDcsru2csr_bufferSizeExt(nul, 1, 1, 1, v, p, p, ui, &mut bytes),
            HIPSPARSE_STATUS_INVALID_VALUE
        );
        ok!(hipsparseDestroyCsru2csrInfo(ui));
    }
    ok!(hipsparseDestroyMatDescr(ds));
    free(dm);
    free(di);
    ok!(hipsparseDestroy(h));
}
