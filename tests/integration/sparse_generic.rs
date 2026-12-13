//! zlocm's hipSPARSE generic API (sparse and dense vector and matrix descriptors in every format, Axpby, Gather,
//! Scatter, Rot, SpVV, SpMV, SpMM, SpSV, SpSM, SpGEMM, SpGEMMreuse, SDDMM, DenseToSparse and SparseToDense) and its
//! legacy sparse sums and products (csrgeam, csrgeam2, csrgemm, csrgemm2) on zlocm's rocSPARSE, against
//! results computed on the CPU. Each test fails when there is no CUDA device or no rocSPARSE handle.

#[path = "common/require.rs"]
mod require;
#[path = "common/sparse_links.rs"]
mod sparse_links;
use std::collections::BTreeMap;
use std::ffi::{c_int, c_void};
use std::fmt::Debug;
use std::ptr::{null, null_mut};
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_sparse::*;
use zlocm_sparse_sys::hipDataType::*;
use zlocm_sparse_sys::hipsparseDenseToSparseAlg_t::*;
use zlocm_sparse_sys::hipsparseDiagType_t::*;
use zlocm_sparse_sys::hipsparseFillMode_t::*;
use zlocm_sparse_sys::hipsparseFormat_t::*;
use zlocm_sparse_sys::hipsparseIndexBase_t::*;
use zlocm_sparse_sys::hipsparseIndexType_t::*;
use zlocm_sparse_sys::hipsparseOperation_t::*;
use zlocm_sparse_sys::hipsparseOrder_t::*;
use zlocm_sparse_sys::hipsparsePointerMode_t::*;
use zlocm_sparse_sys::hipsparseSDDMMAlg_t::*;
use zlocm_sparse_sys::hipsparseSpGEMMAlg_t::*;
use zlocm_sparse_sys::hipsparseSpMMAlg_t::*;
use zlocm_sparse_sys::hipsparseSpMVAlg_t::*;
use zlocm_sparse_sys::hipsparseSpMatAttribute_t::*;
use zlocm_sparse_sys::hipsparseSpSMAlg_t::*;
use zlocm_sparse_sys::hipsparseSpSVAlg_t::*;
use zlocm_sparse_sys::hipsparseSparseToDenseAlg_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::{
    csrgemm2Info_t, hipComplex, hipDataType, hipDoubleComplex, hipsparseHandle_t, hipsparseIndexBase_t,
    hipsparseMatDescr_t, hipsparseOperation_t, hipsparseOrder_t, hipsparseSpMatDescr_t,
};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/num.rs"]
mod num;

use cuda::*;
use num::*;

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, HIPSPARSE_STATUS_SUCCESS, "{}", stringify!($e))
    };
}

macro_rules! status {
    ($e:expr, $want:expr) => {
        assert_eq!(unsafe { $e }, $want, "{}", stringify!($e))
    };
}

type Op = hipsparseOperation_t::Type;
type Order = hipsparseOrder_t::Type;
const OP_N: Op = HIPSPARSE_OPERATION_NON_TRANSPOSE;
const OP_T: Op = HIPSPARSE_OPERATION_TRANSPOSE;
const OP_C: Op = HIPSPARSE_OPERATION_CONJUGATE_TRANSPOSE;
const ORDERS: [Order; 2] = [HIPSPARSE_ORDER_COL, HIPSPARSE_ORDER_ROW];

/// A hipSPARSE handle with the device's primary context current, or `None` (and the reason printed) without a device
/// or rocSPARSE handle.
fn setup() -> Option<hipsparseHandle_t> {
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

/// A complex number in f64, the CPU's arithmetic for every precision.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Z(f64, f64);

impl std::ops::Add for Z {
    type Output = Z;
    fn add(self, o: Z) -> Z {
        Z(self.0 + o.0, self.1 + o.1)
    }
}

impl std::ops::Sub for Z {
    type Output = Z;
    fn sub(self, o: Z) -> Z {
        Z(self.0 - o.0, self.1 - o.1)
    }
}

impl std::ops::Mul for Z {
    type Output = Z;
    fn mul(self, o: Z) -> Z {
        Z(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
}

impl std::ops::AddAssign for Z {
    fn add_assign(&mut self, o: Z) {
        *self = *self + o;
    }
}

impl Z {
    fn conj(self) -> Z {
        Z(self.0, -self.1)
    }

    fn abs(self) -> f64 {
        self.0.hypot(self.1)
    }

    fn div(self, o: Z) -> Z {
        let d = o.0 * o.0 + o.1 * o.1;
        let p = self * o.conj();
        Z(p.0 / d, p.1 / d)
    }
}

/// The value types of hipSPARSE: f32, f64, hipComplex and hipDoubleComplex.
trait Num: Copy + Default + Debug + PartialEq + 'static {
    const DATA: hipDataType::Type;
    const COMPLEX: bool;
    /// The relative error allowed of a result.
    const TOL: f64;
    /// `z`, its imaginary part dropped for a real type.
    fn of(z: Z) -> Self;
    fn z(self) -> Z;
}

impl Num for f32 {
    const DATA: hipDataType::Type = HIP_R_32F;
    const COMPLEX: bool = false;
    const TOL: f64 = 1e-4;
    fn of(z: Z) -> Self {
        z.0 as f32
    }
    fn z(self) -> Z {
        Z(self as f64, 0.0)
    }
}

impl Num for f64 {
    const DATA: hipDataType::Type = HIP_R_64F;
    const COMPLEX: bool = false;
    const TOL: f64 = 1e-10;
    fn of(z: Z) -> Self {
        z.0
    }
    fn z(self) -> Z {
        Z(self, 0.0)
    }
}

impl Num for hipComplex {
    const DATA: hipDataType::Type = HIP_C_32F;
    const COMPLEX: bool = true;
    const TOL: f64 = 1e-4;
    fn of(z: Z) -> Self {
        hipComplex { x: z.0 as f32, y: z.1 as f32 }
    }
    fn z(self) -> Z {
        Z(self.x as f64, self.y as f64)
    }
}

impl Num for hipDoubleComplex {
    const DATA: hipDataType::Type = HIP_C_64F;
    const COMPLEX: bool = true;
    const TOL: f64 = 1e-10;
    fn of(z: Z) -> Self {
        hipDoubleComplex { x: z.0, y: z.1 }
    }
    fn z(self) -> Z {
        Z(self.x, self.y)
    }
}

/// `n` values in the unit square (on the real line for a real type), the same on every run.
fn rand<T: Num>(n: usize, seed: u32) -> Vec<T> {
    let (re, im) = (values(n, seed), values(n, seed ^ 0x5a5a));
    (0..n).map(|i| T::of(Z(re[i], im[i]))).collect()
}

fn zs<T: Num>(v: &[T]) -> Vec<Z> {
    v.iter().map(|x| x.z()).collect()
}

/// The operations hipSPARSE has for a type: conjugate transposition only for complex ones.
fn ops<T: Num>() -> Vec<Op> {
    if T::COMPLEX { vec![OP_N, OP_T, OP_C] } else { vec![OP_N, OP_T] }
}

/// `v` with `base` added.
fn based(v: &[i32], base: i32) -> Vec<i32> {
    v.iter().map(|x| x + base).collect()
}

fn index_base(base: i32) -> hipsparseIndexBase_t::Type {
    if base == 1 { HIPSPARSE_INDEX_BASE_ONE } else { HIPSPARSE_INDEX_BASE_ZERO }
}

/// Asserts each of `got` is `want`'s within the type's tolerance.
fn close<T: Num>(got: &[T], want: &[Z], what: &str) {
    close_to(got, want, T::TOL, what);
}

/// Asserts each of `got` is `want`'s within `tol` relative to it.
fn close_to<T: Num>(got: &[T], want: &[Z], tol: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g.z() - *w).abs() <= tol * (1.0 + w.abs()), "{what}[{i}]: {g:?}, not {w:?}");
    }
}

/// A CSR matrix (zero-based, columns sorted in each row) on the CPU.
#[derive(Clone, Debug)]
struct Csr<T> {
    m: usize,
    n: usize,
    ptr: Vec<i32>,
    col: Vec<i32>,
    val: Vec<T>,
}

impl<T: Num> Csr<T> {
    /// The entries of the row-major `d` that are not zero.
    fn from_dense(m: usize, n: usize, d: &[T]) -> Self {
        let mut a = Self { m, n, ptr: vec![0], col: Vec::new(), val: Vec::new() };
        for i in 0..m {
            for j in 0..n {
                if d[i * n + j] != T::default() {
                    a.col.push(j as i32);
                    a.val.push(d[i * n + j]);
                }
            }
            a.ptr.push(a.col.len() as i32);
        }
        a
    }

    /// About `percent` of the m x n positions, with values of `rand`.
    fn random(m: usize, n: usize, percent: u32, seed: u32) -> Self {
        let keep = xorshift(m * n, seed.wrapping_mul(2_654_435_761) | 1);
        let v = rand::<T>(m * n, seed);
        let d: Vec<T> = (0..m * n).map(|p| if keep[p] % 100 < percent { v[p] } else { T::default() }).collect();
        Self::from_dense(m, n, &d)
    }

    fn nnz(&self) -> usize {
        self.col.len()
    }

    /// Row-major.
    fn dense(&self) -> Vec<Z> {
        let mut d = vec![Z::default(); self.m * self.n];
        for i in 0..self.m {
            for p in self.ptr[i] as usize..self.ptr[i + 1] as usize {
                d[i * self.n + self.col[p] as usize] = self.val[p].z();
            }
        }
        d
    }

    /// The row index of each entry.
    fn rows(&self) -> Vec<i32> {
        (0..self.m).flat_map(|i| std::iter::repeat_n(i as i32, (self.ptr[i + 1] - self.ptr[i]) as usize)).collect()
    }

    /// Column offsets, row indices and values of the CSC form.
    fn csc(&self) -> (Vec<i32>, Vec<i32>, Vec<T>) {
        let (mut ptr, mut row, mut val) = (vec![0], Vec::new(), Vec::new());
        let rows = self.rows();
        for j in 0..self.n {
            for p in 0..self.nnz() {
                if self.col[p] as usize == j {
                    row.push(rows[p]);
                    val.push(self.val[p]);
                }
            }
            ptr.push(row.len() as i32);
        }
        (ptr, row, val)
    }

    /// `s` times the matrix, by rows.
    fn entries(&self, s: Z) -> Rows {
        (0..self.m)
            .map(|i| {
                (self.ptr[i] as usize..self.ptr[i + 1] as usize)
                    .map(|p| (self.col[p] as usize, s * self.val[p].z()))
                    .collect()
            })
            .collect()
    }
}

/// A sparse matrix by rows, its structure the keys: for the references of sums and products.
type Rows = Vec<BTreeMap<usize, Z>>;

/// `s A B`, every structural product in the structure.
fn product<T: Num>(a: &Csr<T>, b: &Csr<T>, s: Z) -> Rows {
    let (ea, eb) = (a.entries(s), b.entries(Z(1.0, 0.0)));
    ea.iter()
        .map(|row| {
            let mut out = BTreeMap::new();
            for (&p, &x) in row {
                for (&j, &y) in &eb[p] {
                    *out.entry(j).or_default() += x * y;
                }
            }
            out
        })
        .collect()
}

/// `x + y`, the union of the structures.
fn sum(x: &Rows, y: &Rows) -> Rows {
    x.iter()
        .zip(y)
        .map(|(r, s)| {
            let mut out = r.clone();
            for (&j, &v) in s {
                *out.entry(j).or_default() += v;
            }
            out
        })
        .collect()
}

/// `op(A)` of the row-major rows x cols `a`, row-major.
fn op_of(a: &[Z], rows: usize, cols: usize, op: Op) -> Vec<Z> {
    if op == OP_N {
        return a.to_vec();
    }
    let mut t = vec![Z::default(); rows * cols];
    for i in 0..rows {
        for j in 0..cols {
            let v = a[i * cols + j];
            t[j * rows + i] = if op == OP_C { v.conj() } else { v };
        }
    }
    t
}

/// `a b`, a m x k and b k x n, row-major.
fn matmul(a: &[Z], m: usize, k: usize, b: &[Z], n: usize) -> Vec<Z> {
    let mut c = vec![Z::default(); m * n];
    for i in 0..m {
        for p in 0..k {
            for j in 0..n {
                c[i * n + j] += a[i * k + p] * b[p * n + j];
            }
        }
    }
    c
}

/// `s x + t y`, elementwise.
fn axpby(s: Z, x: &[Z], t: Z, y: &[Z]) -> Vec<Z> {
    x.iter().zip(y).map(|(&a, &b)| s * a + t * b).collect()
}

/// The solution of `a y = b`, `a` n x n (row-major) lower or upper triangular.
fn tri_solve(a: &[Z], n: usize, lower: bool, b: &[Z]) -> Vec<Z> {
    let mut y = vec![Z::default(); n];
    let order: Vec<usize> = if lower { (0..n).collect() } else { (0..n).rev().collect() };
    for &i in &order {
        let mut s = b[i];
        for j in 0..n {
            if j != i && a[i * n + j] != Z::default() {
                s = s - a[i * n + j] * y[j];
            }
        }
        y[i] = s.div(a[i * n + i]);
    }
    y
}

/// A n x n lower or upper triangular matrix: its diagonal at least 1.5 in magnitude, about 40% of the rest of the
/// triangle at most 0.5.
fn tri<T: Num>(n: usize, lower: bool, seed: u32) -> Csr<T> {
    let keep = xorshift(n * n, seed | 1);
    let v = rand::<T>(n * n, seed);
    let d: Vec<T> = (0..n * n)
        .map(|p| {
            let (i, j) = (p / n, p % n);
            if i == j {
                T::of(Z(2.0, 0.0) + v[p].z() * Z(0.5, 0.0))
            } else if (j < i) == lower && keep[p] % 100 < 40 {
                T::of(v[p].z() * Z(0.5, 0.0))
            } else {
                T::default()
            }
        })
        .collect();
    Csr::from_dense(n, n, &d)
}

/// The row-major rows x cols `d` in `order` with leading dimension `ld`, the padding zero.
fn lay<T: Copy + Default>(d: &[T], rows: usize, cols: usize, ld: usize, order: Order) -> Vec<T> {
    let col = order == HIPSPARSE_ORDER_COL;
    let mut v = vec![T::default(); ld * if col { cols } else { rows }];
    for i in 0..rows {
        for j in 0..cols {
            v[if col { j * ld + i } else { i * ld + j }] = d[i * cols + j];
        }
    }
    v
}

/// The rows x cols matrix `v` in `order` with leading dimension `ld`, row-major.
fn unlay<T: Copy>(v: &[T], rows: usize, cols: usize, ld: usize, order: Order) -> Vec<T> {
    let col = order == HIPSPARSE_ORDER_COL;
    (0..rows * cols).map(|p| v[if col { (p % cols) * ld + p / cols } else { (p / cols) * ld + p % cols }]).collect()
}

/// A leading dimension with padding for a rows x cols matrix in `order`.
fn ld_of(rows: usize, cols: usize, order: Order) -> usize {
    (if order == HIPSPARSE_ORDER_COL { rows } else { cols }) + 2
}

/// Device memory of a test, freed with it.
#[derive(Default)]
struct Arena(Vec<u64>);

impl Arena {
    fn put<T: Copy>(&mut self, data: &[T]) -> *mut c_void {
        let p = if data.is_empty() { upload(&[0u8]) } else { upload(data) };
        self.0.push(p);
        p as *mut c_void
    }

    fn zeros(&mut self, bytes: usize) -> *mut c_void {
        self.put(&vec![0u8; bytes.max(1)])
    }

    /// `n` values at `p`, once the context's work is done.
    fn get<T: Copy + Default>(&self, p: *const c_void, n: usize) -> Vec<T> {
        let d = driver().unwrap();
        let mut out = vec![T::default(); n];
        unsafe {
            assert_eq!((d.cuCtxSynchronize)(), CUDA_SUCCESS);
            if n > 0 {
                let bytes = size_of_val(out.as_slice());
                assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, p as u64, bytes), CUDA_SUCCESS);
            }
        }
        out
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        for &p in &self.0 {
            free(p);
        }
    }
}

/// Sets the handle's pointer mode: device or host.
fn pointer_mode(h: hipsparseHandle_t, device: bool) {
    let mode = if device { HIPSPARSE_POINTER_MODE_DEVICE } else { HIPSPARSE_POINTER_MODE_HOST };
    ok!(hipsparseSetPointerMode(h, mode));
}

/// The scalar `v` as the pointer mode takes it: a copy in device memory, or `v` itself.
fn scalar<T: Copy>(ar: &mut Arena, device: bool, v: &T) -> *const c_void {
    if device { ar.put(std::slice::from_ref(v)) } else { (v as *const T).cast() }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fmt {
    Csr,
    Csc,
    Coo,
    CooAos,
}

const FORMATS: [Fmt; 4] = [Fmt::Csr, Fmt::Csc, Fmt::Coo, Fmt::CooAos];

/// The formats of the triangular solves: rocSPARSE's SpSV and SpSM take no CSC matrix (rocsparse_spsv.cpp:282,
/// rocsparse_spsm.cpp:245); COO array-of-structures ones they refuse.
const SOLVE_FORMATS: [Fmt; 3] = [Fmt::Csr, Fmt::Coo, Fmt::CooAos];

/// A sparse-matrix descriptor of `a` in `fmt` with indices of `base` (COO array-of-structures ones 64-bit for base
/// one), in `ar`'s memory; and its values.
fn sp_mat<T: Num>(ar: &mut Arena, a: &Csr<T>, fmt: Fmt, base: i32) -> (hipsparseSpMatDescr_t, *mut c_void) {
    let (m, n, nnz, b) = (a.m as i64, a.n as i64, a.nnz() as i64, index_base(base));
    let mut d = null_mut();
    let i32_ = HIPSPARSE_INDEX_32I;
    let v;
    match fmt {
        Fmt::Csr => {
            let (p, c) = (ar.put(&based(&a.ptr, base)), ar.put(&based(&a.col, base)));
            v = ar.put(&a.val);
            ok!(hipsparseCreateCsr(&mut d, m, n, nnz, p, c, v, i32_, i32_, b, T::DATA));
        }
        Fmt::Csc => {
            let (cp, ri, cv) = a.csc();
            let (p, r) = (ar.put(&based(&cp, base)), ar.put(&based(&ri, base)));
            v = ar.put(&cv);
            ok!(hipsparseCreateCsc(&mut d, m, n, nnz, p, r, v, i32_, i32_, b, T::DATA));
        }
        Fmt::Coo => {
            let (r, c) = (ar.put(&based(&a.rows(), base)), ar.put(&based(&a.col, base)));
            v = ar.put(&a.val);
            ok!(hipsparseCreateCoo(&mut d, m, n, nnz, r, c, v, i32_, b, T::DATA));
        }
        Fmt::CooAos => {
            let pairs: Vec<i32> = a.rows().iter().zip(&a.col).flat_map(|(&r, &c)| [r + base, c + base]).collect();
            let ind =
                if base == 1 { ar.put(&pairs.iter().map(|&x| x as i64).collect::<Vec<_>>()) } else { ar.put(&pairs) };
            let it = if base == 1 { HIPSPARSE_INDEX_64I } else { i32_ };
            v = ar.put(&a.val);
            ok!(hipsparseCreateCooAoS(&mut d, m, n, nnz, ind, v, it, b, T::DATA));
        }
    }
    (d, v)
}

/// A dense-vector descriptor of `v` in `ar`'s memory, and its values.
fn dn_vec<T: Num>(ar: &mut Arena, v: &[T]) -> (*mut c_void, *mut c_void) {
    let p = ar.put(v);
    let mut d = null_mut();
    ok!(hipsparseCreateDnVec(&mut d, v.len() as i64, p, T::DATA));
    (d, p)
}

/// A dense-matrix descriptor of the rows x cols `data` (laid out by `lay`), in `ar`'s memory; and its values.
fn dn_mat<T: Num>(
    ar: &mut Arena,
    rows: usize,
    cols: usize,
    ld: usize,
    data: &[T],
    order: Order,
) -> (*mut c_void, *mut c_void) {
    let p = ar.put(data);
    let mut d = null_mut();
    ok!(hipsparseCreateDnMat(&mut d, rows as i64, cols as i64, ld as i64, p, T::DATA, order));
    (d, p)
}

/// Asserts the CSR matrix at `rp`, `cp`, `vp` (indices of `base`) is `want`: the structure exactly, the values
/// within the type's tolerance.
fn check_csr<T: Num>(
    ar: &Arena,
    (rp, cp, vp): (*mut c_void, *mut c_void, *mut c_void),
    want: &Rows,
    base: i32,
    what: &str,
) {
    let m = want.len();
    let nnz: usize = want.iter().map(|r| r.len()).sum();
    let mut want_ptr = vec![base];
    for r in want {
        want_ptr.push(want_ptr.last().unwrap() + r.len() as i32);
    }
    assert_eq!(ar.get::<i32>(rp, m + 1), want_ptr, "{what}: row offsets");
    let want_col: Vec<i32> = want.iter().flat_map(|r| r.keys().map(|&j| j as i32 + base)).collect();
    assert_eq!(ar.get::<i32>(cp, nnz), want_col, "{what}: columns");
    let want_val: Vec<Z> = want.iter().flat_map(|r| r.values().copied()).collect();
    close(&ar.get::<T>(vp, nnz), &want_val, what);
}

/// Runs `check` for the four value types.
macro_rules! every_type {
    ($check:ident, $h:expr) => {
        $check::<f32>($h);
        $check::<f64>($h);
        $check::<hipComplex>($h);
        $check::<hipDoubleComplex>($h);
    };
}

#[test]
fn descriptors_report_what_they_were_created_with() {
    let Some(h) = setup() else { return };
    let mut ar = Arena::default();
    let (i32_, f64_) = (HIPSPARSE_INDEX_32I, HIP_R_64F);
    let (zero, one) = (HIPSPARSE_INDEX_BASE_ZERO, HIPSPARSE_INDEX_BASE_ONE);
    let (ind, vals, vals2) = (ar.put(&[0i32, 2, 4]), ar.put(&[1.0f64, 2.0, 3.0]), ar.put(&[0f64; 3]));

    // Sparse vectors.
    let mut x = null_mut();
    ok!(hipsparseCreateSpVec(&mut x, 7, 3, ind, vals, i32_, one, f64_));
    let (mut size, mut nnz, mut pi, mut pv, mut it, mut ib, mut vt) = (0, 0, null_mut(), null_mut(), 0, 0, 0);
    ok!(hipsparseSpVecGet(x, &mut size, &mut nnz, &mut pi, &mut pv, &mut it, &mut ib, &mut vt));
    assert_eq!((size, nnz, pi, pv, it, ib, vt), (7, 3, ind, vals, i32_, one, f64_));
    ib = zero;
    ok!(hipsparseSpVecGetIndexBase(x, &mut ib));
    assert_eq!(ib, one);
    ok!(hipsparseSpVecSetValues(x, vals2));
    ok!(hipsparseSpVecGetValues(x, &mut pv));
    assert_eq!(pv, vals2);
    ok!(hipsparseDestroySpVec(x));
    let mut cx = null();
    ok!(hipsparseCreateConstSpVec(&mut cx, 9, 3, ind, vals, i32_, zero, f64_));
    let (mut ci, mut cv) = (null(), null());
    ok!(hipsparseConstSpVecGet(cx, &mut size, &mut nnz, &mut ci, &mut cv, &mut it, &mut ib, &mut vt));
    assert_eq!((size, nnz, ci, cv, it, ib, vt), (9, 3, ind.cast_const(), vals.cast_const(), i32_, zero, f64_));
    cv = null();
    ok!(hipsparseConstSpVecGetValues(cx, &mut cv));
    assert_eq!(cv, vals.cast_const());
    ok!(hipsparseDestroySpVec(cx));

    // Dense vectors.
    let mut y = null_mut();
    ok!(hipsparseCreateDnVec(&mut y, 3, vals, f64_));
    ok!(hipsparseDnVecGet(y, &mut size, &mut pv, &mut vt));
    assert_eq!((size, pv, vt), (3, vals, f64_));
    ok!(hipsparseDnVecSetValues(y, vals2));
    ok!(hipsparseDnVecGetValues(y, &mut pv));
    assert_eq!(pv, vals2);
    ok!(hipsparseDestroyDnVec(y));
    let mut cy = null();
    ok!(hipsparseCreateConstDnVec(&mut cy, 2, vals, f64_));
    ok!(hipsparseConstDnVecGet(cy, &mut size, &mut cv, &mut vt));
    assert_eq!((size, cv, vt), (2, vals.cast_const(), f64_));
    cv = null();
    ok!(hipsparseConstDnVecGetValues(cy, &mut cv));
    assert_eq!(cv, vals.cast_const());
    ok!(hipsparseDestroyDnVec(cy));

    // Dense matrices.
    let dm = ar.zeros(64 * 8);
    let mut b = null_mut();
    ok!(hipsparseCreateDnMat(&mut b, 5, 4, 7, dm, f64_, HIPSPARSE_ORDER_COL));
    let (mut rows, mut cols, mut ld, mut order) = (0, 0, 0, 0);
    ok!(hipsparseDnMatGet(b, &mut rows, &mut cols, &mut ld, &mut pv, &mut vt, &mut order));
    assert_eq!((rows, cols, ld, pv, vt, order), (5, 4, 7, dm, f64_, HIPSPARSE_ORDER_COL));
    ok!(hipsparseDnMatSetValues(b, vals2));
    ok!(hipsparseDnMatGetValues(b, &mut pv));
    assert_eq!(pv, vals2);
    let (mut count, mut stride) = (0, 0);
    ok!(hipsparseDnMatSetStridedBatch(b, 2, 28));
    ok!(hipsparseDnMatGetStridedBatch(b, &mut count, &mut stride));
    assert_eq!((count, stride), (2, 28));
    ok!(hipsparseDestroyDnMat(b));
    let mut cb = null();
    ok!(hipsparseCreateConstDnMat(&mut cb, 3, 6, 6, dm, f64_, HIPSPARSE_ORDER_ROW));
    ok!(hipsparseConstDnMatGet(cb, &mut rows, &mut cols, &mut ld, &mut cv, &mut vt, &mut order));
    assert_eq!((rows, cols, ld, cv, vt, order), (3, 6, 6, dm.cast_const(), f64_, HIPSPARSE_ORDER_ROW));
    cv = null();
    ok!(hipsparseConstDnMatGetValues(cb, &mut cv));
    assert_eq!(cv, dm.cast_const());
    ok!(hipsparseDestroyDnMat(cb));

    // Sparse matrices: what each format's getter answers, and the common queries.
    let (r0, c0, r1, c1) = (ar.put(&[0i32, 1, 1]), ar.put(&[1i32, 0, 2]), ar.put(&[0i32, 0, 1]), ar.put(&[0i32, 2, 1]));
    let offs = ar.put(&[0i32, 1, 3]);
    let format = |d: hipsparseSpMatDescr_t| {
        let mut f = 0;
        ok!(hipsparseSpMatGetFormat(d, &mut f));
        f
    };
    let (mut p0, mut p1, mut p2) = (null_mut(), null_mut(), null_mut());
    let (mut q0, mut q1, mut q2) = (null(), null(), null());
    let (mut t0, mut t1) = (0, 0);
    let mut a = null_mut();
    ok!(hipsparseCreateCoo(&mut a, 2, 3, 3, r0, c0, vals, i32_, one, f64_));
    ok!(hipsparseCooGet(a, &mut rows, &mut cols, &mut nnz, &mut p0, &mut p1, &mut p2, &mut it, &mut ib, &mut vt));
    assert_eq!((rows, cols, nnz, p0, p1, p2, it, ib, vt), (2, 3, 3, r0, c0, vals, i32_, one, f64_));
    assert_eq!(format(a), HIPSPARSE_FORMAT_COO);
    ok!(hipsparseSpMatGetIndexBase(a, &mut ib));
    assert_eq!(ib, one);
    ok!(hipsparseSpMatGetSize(a, &mut rows, &mut cols, &mut nnz));
    assert_eq!((rows, cols, nnz), (2, 3, 3));
    ok!(hipsparseSpMatSetValues(a, vals2));
    ok!(hipsparseSpMatGetValues(a, &mut pv));
    assert_eq!(pv, vals2);
    ok!(hipsparseConstSpMatGetValues(a, &mut cv));
    assert_eq!(cv, vals2.cast_const());
    ok!(hipsparseCooSetPointers(a, r1, c1, vals));
    ok!(hipsparseCooGet(a, &mut rows, &mut cols, &mut nnz, &mut p0, &mut p1, &mut p2, &mut it, &mut ib, &mut vt));
    assert_eq!((p0, p1, p2), (r1, c1, vals));
    // The batch count alone keeps the stride last set.
    ok!(hipsparseCooSetStridedBatch(a, 2, 3));
    ok!(hipsparseSpMatGetStridedBatch(a, &mut count));
    assert_eq!(count, 2);
    ok!(hipsparseSpMatSetStridedBatch(a, 3));
    ok!(hipsparseSpMatGetStridedBatch(a, &mut count));
    assert_eq!(count, 3);
    status!(hipsparseSpMatSetStridedBatch(a, 0), HIPSPARSE_STATUS_INVALID_VALUE);
    // Not an array-of-structures matrix.
    status!(
        hipsparseCooAoSGet(a, &mut rows, &mut cols, &mut nnz, &mut p0, &mut p1, &mut it, &mut ib, &mut vt),
        HIPSPARSE_STATUS_INVALID_VALUE
    );
    // Attributes.
    let (fill, diag) = (HIPSPARSE_FILL_MODE_UPPER, HIPSPARSE_DIAG_TYPE_UNIT);
    let sz = size_of::<u32>();
    ok!(hipsparseSpMatSetAttribute(a, HIPSPARSE_SPMAT_FILL_MODE, (&raw const fill).cast(), sz));
    ok!(hipsparseSpMatSetAttribute(a, HIPSPARSE_SPMAT_DIAG_TYPE, (&raw const diag).cast(), sz));
    let (mut f, mut g) = (0u32, 0u32);
    ok!(hipsparseSpMatGetAttribute(a, HIPSPARSE_SPMAT_FILL_MODE, (&raw mut f).cast(), sz));
    ok!(hipsparseSpMatGetAttribute(a, HIPSPARSE_SPMAT_DIAG_TYPE, (&raw mut g).cast(), sz));
    assert_eq!((f, g), (fill, diag));
    ok!(hipsparseDestroySpMat(a));
    let mut ca = null();
    ok!(hipsparseCreateConstCoo(&mut ca, 4, 3, 3, r0, c0, vals, i32_, zero, f64_));
    ok!(hipsparseConstCooGet(ca, &mut rows, &mut cols, &mut nnz, &mut q0, &mut q1, &mut q2, &mut it, &mut ib, &mut vt));
    assert_eq!(
        (rows, cols, nnz, q0, q1, q2, it, ib, vt),
        (4, 3, 3, r0.cast_const(), c0.cast_const(), vals.cast_const(), i32_, zero, f64_)
    );
    ok!(hipsparseDestroySpMat(ca));

    // CSR.
    ok!(hipsparseCreateCsr(&mut a, 2, 3, 3, offs, c0, vals, i32_, i32_, zero, f64_));
    ok!(hipsparseCsrGet(
        a, &mut rows, &mut cols, &mut nnz, &mut p0, &mut p1, &mut p2, &mut t0, &mut t1, &mut ib, &mut vt
    ));
    assert_eq!((rows, cols, nnz, p0, p1, p2, t0, t1, ib, vt), (2, 3, 3, offs, c0, vals, i32_, i32_, zero, f64_));
    assert_eq!(format(a), HIPSPARSE_FORMAT_CSR);
    ok!(hipsparseCsrSetPointers(a, offs, c1, vals2));
    ok!(hipsparseCsrGet(
        a, &mut rows, &mut cols, &mut nnz, &mut p0, &mut p1, &mut p2, &mut t0, &mut t1, &mut ib, &mut vt
    ));
    assert_eq!((p0, p1, p2), (offs, c1, vals2));
    ok!(hipsparseCsrSetStridedBatch(a, 4, 3, 3));
    ok!(hipsparseSpMatGetStridedBatch(a, &mut count));
    assert_eq!(count, 4);
    ok!(hipsparseSpMatSetStridedBatch(a, 2));
    ok!(hipsparseSpMatGetStridedBatch(a, &mut count));
    assert_eq!(count, 2);
    ok!(hipsparseDestroySpMat(a));
    ok!(hipsparseCreateConstCsr(&mut ca, 2, 5, 3, offs, c0, vals, i32_, i32_, one, f64_));
    ok!(hipsparseConstCsrGet(
        ca, &mut rows, &mut cols, &mut nnz, &mut q0, &mut q1, &mut q2, &mut t0, &mut t1, &mut ib, &mut vt
    ));
    assert_eq!(
        (rows, cols, nnz, q0, q1, q2, ib),
        (2, 5, 3, offs.cast_const(), c0.cast_const(), vals.cast_const(), one)
    );
    ok!(hipsparseDestroySpMat(ca));

    // CSC.
    ok!(hipsparseCreateCsc(&mut a, 3, 2, 3, offs, r0, vals, i32_, i32_, one, f64_));
    ok!(hipsparseCscGet(
        a, &mut rows, &mut cols, &mut nnz, &mut p0, &mut p1, &mut p2, &mut t0, &mut t1, &mut ib, &mut vt
    ));
    assert_eq!((rows, cols, nnz, p0, p1, p2, t0, t1, ib, vt), (3, 2, 3, offs, r0, vals, i32_, i32_, one, f64_));
    assert_eq!(format(a), HIPSPARSE_FORMAT_CSC);
    ok!(hipsparseCscSetPointers(a, offs, r1, vals2));
    ok!(hipsparseCscGet(
        a, &mut rows, &mut cols, &mut nnz, &mut p0, &mut p1, &mut p2, &mut t0, &mut t1, &mut ib, &mut vt
    ));
    assert_eq!((p0, p1, p2), (offs, r1, vals2));
    ok!(hipsparseDestroySpMat(a));
    ok!(hipsparseCreateConstCsc(&mut ca, 3, 2, 3, offs, r0, vals, i32_, i32_, zero, f64_));
    ok!(hipsparseConstCscGet(
        ca, &mut rows, &mut cols, &mut nnz, &mut q0, &mut q1, &mut q2, &mut t0, &mut t1, &mut ib, &mut vt
    ));
    assert_eq!(
        (rows, cols, nnz, q0, q1, q2, ib),
        (3, 2, 3, offs.cast_const(), r0.cast_const(), vals.cast_const(), zero)
    );
    ok!(hipsparseDestroySpMat(ca));

    // Blocked ELL: 4 x 4 in 2 x 2 blocks, one block column per block row.
    let (bcol, bval) = (ar.put(&[1i32, 0]), ar.zeros(8 * 8));
    let (mut bs, mut ec) = (0, 0);
    ok!(hipsparseCreateBlockedEll(&mut a, 4, 4, 2, 2, bcol, bval, i32_, zero, f64_));
    ok!(hipsparseBlockedEllGet(a, &mut rows, &mut cols, &mut bs, &mut ec, &mut p0, &mut p1, &mut it, &mut ib, &mut vt));
    assert_eq!((rows, cols, bs, ec, p0, p1, it, ib, vt), (4, 4, 2, 2, bcol, bval, i32_, zero, f64_));
    assert_eq!(format(a), HIPSPARSE_FORMAT_BLOCKED_ELL);
    ok!(hipsparseDestroySpMat(a));
    ok!(hipsparseCreateConstBlockedEll(&mut ca, 4, 4, 2, 2, bcol, bval, i32_, one, f64_));
    ok!(hipsparseConstBlockedEllGet(
        ca, &mut rows, &mut cols, &mut bs, &mut ec, &mut q0, &mut q1, &mut it, &mut ib, &mut vt
    ));
    assert_eq!((rows, cols, bs, ec, q0, q1, ib), (4, 4, 2, 2, bcol.cast_const(), bval.cast_const(), one));
    ok!(hipsparseDestroySpMat(ca));

    // COO array of structures.
    let pairs = ar.put(&[0i32, 1, 1, 0, 1, 2]);
    ok!(hipsparseCreateCooAoS(&mut a, 2, 3, 3, pairs, vals, i32_, one, f64_));
    ok!(hipsparseCooAoSGet(a, &mut rows, &mut cols, &mut nnz, &mut p0, &mut p1, &mut it, &mut ib, &mut vt));
    assert_eq!((rows, cols, nnz, p0, p1, it, ib, vt), (2, 3, 3, pairs, vals, i32_, one, f64_));
    assert_eq!(format(a), HIPSPARSE_FORMAT_COO_AOS);
    ok!(hipsparseSpMatGetSize(a, &mut rows, &mut cols, &mut nnz));
    assert_eq!((rows, cols, nnz), (2, 3, 3));
    ok!(hipsparseDestroySpMat(a));
    status!(hipsparseCreateCooAoS(&mut a, 2, 3, -1, pairs, vals, i32_, one, f64_), HIPSPARSE_STATUS_INVALID_VALUE);
    // An index type rocSPARSE has no counterpart of: ROCm's hipSPARSE throws (std::terminate), zlocm reports an
    // internal error.
    status!(
        hipsparseCreateCooAoS(&mut a, 2, 3, 3, pairs, vals, HIPSPARSE_INDEX_16U, one, f64_),
        HIPSPARSE_STATUS_INTERNAL_ERROR
    );
    drop(ar);
    ok!(hipsparseDestroy(h));
}

/// Axpby, Gather, Scatter, Rot and SpVV on a sparse vector of 13 entries in 40, both bases and pointer modes.
fn check_level1<T: Num>(h: hipsparseHandle_t) {
    let size = 40;
    let idx: Vec<i32> = (0..13).map(|i| 3 * i + 1).collect();
    let nnz = idx.len();
    let (alpha, beta) = (T::of(Z(0.75, -0.5)), T::of(Z(-1.25, 0.25)));
    let (c, s) = (T::of(Z(0.8, 0.1)), T::of(Z(0.6, -0.2)));
    for device in [false, true] {
        pointer_mode(h, device);
        for base in [0, 1] {
            let what = |op: &str| format!("{op} {:?} base {base} device {device}", T::DATA);
            let mut ar = Arena::default();
            let (xv, yv) = (rand::<T>(nnz, 11 + base as u32), rand::<T>(size, 12 + base as u32));
            let (xz, yz) = (zs(&xv), zs(&yv));
            let ind = ar.put(&based(&idx, base));
            let vecs = |ar: &mut Arena| {
                let (xp, yp) = (ar.put(&xv), ar.put(&yv));
                let (mut x, mut y) = (null_mut(), null_mut());
                let b = index_base(base);
                ok!(hipsparseCreateSpVec(&mut x, size as i64, nnz as i64, ind, xp, HIPSPARSE_INDEX_32I, b, T::DATA));
                ok!(hipsparseCreateDnVec(&mut y, size as i64, yp, T::DATA));
                (x, xp, y, yp)
            };
            let destroy = |x, y| {
                ok!(hipsparseDestroySpVec(x));
                ok!(hipsparseDestroyDnVec(y));
            };

            // y = alpha x + beta y.
            let (x, _, y, yp) = vecs(&mut ar);
            let (al, be) = (scalar(&mut ar, device, &alpha), scalar(&mut ar, device, &beta));
            ok!(hipsparseAxpby(h, al, x, be, y));
            let mut want: Vec<Z> = yz.iter().map(|&v| beta.z() * v).collect();
            for (k, &i) in idx.iter().enumerate() {
                want[i as usize] += alpha.z() * xz[k];
            }
            close(&ar.get::<T>(yp, size), &want, &what("Axpby"));
            destroy(x, y);

            // x = y[ind].
            let (x, xp, y, _) = vecs(&mut ar);
            ok!(hipsparseGather(h, y, x));
            let want: Vec<T> = idx.iter().map(|&i| yv[i as usize]).collect();
            assert_eq!(ar.get::<T>(xp, nnz), want, "{}", what("Gather"));
            destroy(x, y);

            // y[ind] = x.
            let (x, _, y, yp) = vecs(&mut ar);
            ok!(hipsparseScatter(h, x, y));
            let mut want = yv.clone();
            for (k, &i) in idx.iter().enumerate() {
                want[i as usize] = xv[k];
            }
            assert_eq!(ar.get::<T>(yp, size), want, "{}", what("Scatter"));
            destroy(x, y);

            // The Givens rotation of x and y[ind].
            let (x, xp, y, yp) = vecs(&mut ar);
            let (cp, sp) = (scalar(&mut ar, device, &c), scalar(&mut ar, device, &s));
            ok!(hipsparseRot(h, cp, sp, x, y));
            let (mut want_x, mut want_y) = (xz.clone(), yz.clone());
            for (k, &i) in idx.iter().enumerate() {
                let (xk, yk) = (xz[k], yz[i as usize]);
                want_x[k] = c.z() * xk + s.z() * yk;
                want_y[i as usize] = c.z() * yk - s.z() * xk;
            }
            close(&ar.get::<T>(xp, nnz), &want_x, &what("Rot x"));
            close(&ar.get::<T>(yp, size), &want_y, &what("Rot y"));
            destroy(x, y);

            // The dot product, of x or its conjugate.
            for &op in &ops::<T>() {
                if op == OP_T {
                    continue;
                }
                let (x, _, y, _) = vecs(&mut ar);
                let rp = ar.zeros(size_of::<T>());
                let mut host = T::default();
                let result: *mut c_void = if device { rp } else { (&raw mut host).cast() };
                let mut bytes = 0;
                ok!(hipsparseSpVV_bufferSize(h, op, x, y, result, T::DATA, &mut bytes));
                let buf = ar.zeros(bytes);
                ok!(hipsparseSpVV(h, op, x, y, result, T::DATA, buf));
                let got = if device {
                    ar.get::<T>(rp, 1)[0]
                } else {
                    ar.get::<T>(rp, 0);
                    host
                };
                let want = idx.iter().enumerate().fold(Z::default(), |acc, (k, &i)| {
                    let xk = if op == OP_C { xz[k].conj() } else { xz[k] };
                    acc + xk * yz[i as usize]
                });
                close(&[got], &[want], &what(&format!("SpVV op {op}")));
                destroy(x, y);
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn sparse_vector_operations_match_the_cpu() {
    let Some(h) = setup() else { return };
    every_type!(check_level1, h);
    ok!(hipsparseDestroy(h));
}

/// SpMV in every sparse format and operation, both bases and pointer modes, with its buffer size and preprocessing.
fn check_spmv<T: Num>(h: hipsparseHandle_t) {
    let (m, n) = (13, 9);
    let a = Csr::<T>::random(m, n, 35, 21);
    let ad = a.dense();
    let (alpha, beta) = (T::of(Z(1.5, -0.5)), T::of(Z(-0.75, 0.25)));
    for device in [false, true] {
        pointer_mode(h, device);
        for base in [0, 1] {
            for fmt in FORMATS {
                for &op in &ops::<T>() {
                    let what = format!("SpMV {:?} {fmt:?} op {op} base {base} device {device}", T::DATA);
                    let mut ar = Arena::default();
                    let (rows, cols) = if op == OP_N { (m, n) } else { (n, m) };
                    let (x, y) = (rand::<T>(cols, 31), rand::<T>(rows, 32));
                    let (sa, _) = sp_mat(&mut ar, &a, fmt, base);
                    let ((dx, _), (dy, yp)) = (dn_vec(&mut ar, &x), dn_vec(&mut ar, &y));
                    let (al, be) = (scalar(&mut ar, device, &alpha), scalar(&mut ar, device, &beta));
                    let alg = HIPSPARSE_SPMV_ALG_DEFAULT;
                    let mut size = 0;
                    ok!(hipsparseSpMV_bufferSize(h, op, al, sa, dx, be, dy, T::DATA, alg, &mut size));
                    // rocSPARSE's analysis takes no buffer (size 0), and with size 0 a buffer must be null, as
                    // hipMalloc of 0 bytes gives (rocsparse_v2_spmv.cpp:919-925).
                    assert_eq!(size, 0, "{what}: buffer size");
                    let buf = null_mut();
                    ok!(hipsparseSpMV_preprocess(h, op, al, sa, dx, be, dy, T::DATA, alg, buf));
                    let st = unsafe { hipsparseSpMV(h, op, al, sa, dx, be, dy, T::DATA, alg, buf) };
                    // The default algorithm is csrmv's adaptive one, which rocsparse_v2_spmv runs without falling
                    // back to row split and which multiplies by A only (rocsparse_csrmv_template_adaptive.cpp:611;
                    // CSC is csrmv of the transpose, rocsparse_cscmv_impl.cpp:128-176): hipSPARSE passes the
                    // refusal on.
                    let csr_op = if fmt == Fmt::Csc { op == OP_N } else { op != OP_N };
                    if matches!(fmt, Fmt::Csr | Fmt::Csc) && csr_op {
                        assert_eq!(st, HIPSPARSE_STATUS_NOT_SUPPORTED, "{what}");
                        ok!(hipsparseDestroySpMat(sa));
                        ok!(hipsparseDestroyDnVec(dx));
                        ok!(hipsparseDestroyDnVec(dy));
                        continue;
                    }
                    assert_eq!(st, HIPSPARSE_STATUS_SUCCESS, "{what}");
                    let ax = matmul(&op_of(&ad, m, n, op), rows, cols, &zs(&x), 1);
                    close(&ar.get::<T>(yp, rows), &axpby(alpha.z(), &ax, beta.z(), &zs(&y)), &what);
                    ok!(hipsparseDestroySpMat(sa));
                    ok!(hipsparseDestroyDnVec(dx));
                    ok!(hipsparseDestroyDnVec(dy));
                }
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn spmv_matches_the_cpu() {
    let Some(h) = setup() else { return };
    every_type!(check_spmv, h);
    ok!(hipsparseDestroy(h));
}

/// SpMM in every sparse format, operation of A and B and dense order, both bases and pointer modes.
fn check_spmm<T: Num>(h: hipsparseHandle_t) {
    let (m, k, n) = (11, 7, 5);
    let (alpha, beta) = (T::of(Z(1.25, 0.5)), T::of(Z(-0.5, -0.25)));
    for device in [false, true] {
        pointer_mode(h, device);
        for base in [0, 1] {
            for fmt in FORMATS {
                for &opa in &ops::<T>() {
                    for opb in [OP_N, OP_T] {
                        for order in ORDERS {
                            let what = format!(
                                "SpMM {:?} {fmt:?} opA {opa} opB {opb} order {order} base {base} device {device}",
                                T::DATA
                            );
                            let mut ar = Arena::default();
                            let (ra, ca) = if opa == OP_N { (m, k) } else { (k, m) };
                            let (rb, cb) = if opb == OP_N { (k, n) } else { (n, k) };
                            let a = Csr::<T>::random(ra, ca, 40, 41);
                            let (bd, cd) = (rand::<T>(rb * cb, 42), rand::<T>(m * n, 43));
                            let (ldb, ldc) = (ld_of(rb, cb, order), ld_of(m, n, order));
                            let (sa, _) = sp_mat(&mut ar, &a, fmt, base);
                            let (db, _) = dn_mat(&mut ar, rb, cb, ldb, &lay(&bd, rb, cb, ldb, order), order);
                            let (dc, cp) = dn_mat(&mut ar, m, n, ldc, &lay(&cd, m, n, ldc, order), order);
                            let (al, be) = (scalar(&mut ar, device, &alpha), scalar(&mut ar, device, &beta));
                            let alg = HIPSPARSE_SPMM_ALG_DEFAULT;
                            let mut size = 0;
                            let st = unsafe {
                                hipsparseSpMM_bufferSize(h, opa, opb, al, sa, db, be, dc, T::DATA, alg, &mut size)
                            };
                            if fmt == Fmt::CooAos {
                                // rocSPARSE's SpMM takes no COO array-of-structures matrix (rocsparse_spmm.cpp:782).
                                assert_eq!(st, HIPSPARSE_STATUS_NOT_SUPPORTED, "{what}");
                                ok!(hipsparseDestroySpMat(sa));
                                ok!(hipsparseDestroyDnMat(db));
                                ok!(hipsparseDestroyDnMat(dc));
                                continue;
                            }
                            assert_eq!(st, HIPSPARSE_STATUS_SUCCESS, "{what}");
                            let buf = ar.zeros(size);
                            ok!(hipsparseSpMM_preprocess(h, opa, opb, al, sa, db, be, dc, T::DATA, alg, buf));
                            ok!(hipsparseSpMM(h, opa, opb, al, sa, db, be, dc, T::DATA, alg, buf));
                            let ab = matmul(&op_of(&a.dense(), ra, ca, opa), m, k, &op_of(&zs(&bd), rb, cb, opb), n);
                            let got = unlay(
                                &ar.get::<T>(cp, ldc * if order == HIPSPARSE_ORDER_COL { n } else { m }),
                                m,
                                n,
                                ldc,
                                order,
                            );
                            close(&got, &axpby(alpha.z(), &ab, beta.z(), &zs(&cd)), &what);
                            ok!(hipsparseDestroySpMat(sa));
                            ok!(hipsparseDestroyDnMat(db));
                            ok!(hipsparseDestroyDnMat(dc));
                        }
                    }
                }
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn spmm_matches_the_cpu() {
    let Some(h) = setup() else { return };
    every_type!(check_spmm, h);
    ok!(hipsparseDestroy(h));
}

/// SpMM of a Blocked ELL matrix: 8 x 6 in 2 x 2 blocks, two block slots per block row, some empty.
fn check_spmm_blocked_ell<T: Num>(h: hipsparseHandle_t) {
    let (m, k, n, bs, slots) = (8, 6, 4, 2, 2);
    let mb = m / bs;
    // Block columns of each block row (row by row here); -1 an empty slot.
    let bcols = [0i32, 2, 1, -1, 0, 1, 2, -1];
    let ell_cols = bs * slots;
    // rocSPARSE's layout, which hipSPARSE's descriptor hands it (block direction column): slot j of block row i is
    // block j mb + i, its values contiguous, column by column (bellmm_device_general.h).
    let at = |br: usize, slot: usize| slot * mb + br;
    let vals = rand::<T>(m * ell_cols, 51);
    let mut vals_t = vals.clone();
    let mut ad = vec![Z::default(); m * k];
    for (s, &bc) in bcols.iter().enumerate() {
        let (br, slot) = (s / slots, s % slots);
        for r in 0..bs {
            for c in 0..bs {
                let p = bs * bs * at(br, slot) + bs * c + r;
                if bc < 0 {
                    vals_t[p] = T::default();
                } else {
                    ad[(br * bs + r) * k + bc as usize * bs + c] = vals[p].z();
                }
            }
        }
    }
    let (alpha, beta) = (T::of(Z(0.5, 1.0)), T::of(Z(1.5, 0.0)));
    for base in [0, 1] {
        for order in ORDERS {
            let what = format!("SpMM Blocked ELL {:?} order {order} base {base}", T::DATA);
            let mut ar = Arena::default();
            let mut cols = vec![0i32; bcols.len()];
            for (s, &c) in bcols.iter().enumerate() {
                cols[at(s / slots, s % slots)] = if c < 0 { base - 1 } else { c + base };
            }
            let (ci, vp) = (ar.put(&cols), ar.put(&vals_t));
            let mut sa = null_mut();
            let b = index_base(base);
            let (mm, kk) = (m as i64, k as i64);
            ok!(hipsparseCreateBlockedEll(
                &mut sa,
                mm,
                kk,
                bs as i64,
                ell_cols as i64,
                ci,
                vp,
                HIPSPARSE_INDEX_32I,
                b,
                T::DATA
            ));
            let (bd, cd) = (rand::<T>(k * n, 52), rand::<T>(m * n, 53));
            let (ldb, ldc) = (ld_of(k, n, order), ld_of(m, n, order));
            let (db, _) = dn_mat(&mut ar, k, n, ldb, &lay(&bd, k, n, ldb, order), order);
            let (dc, cp) = dn_mat(&mut ar, m, n, ldc, &lay(&cd, m, n, ldc, order), order);
            let (al, be) = ((&raw const alpha).cast(), (&raw const beta).cast());
            let alg = HIPSPARSE_SPMM_BLOCKED_ELL_ALG1;
            let mut size = 0;
            ok!(hipsparseSpMM_bufferSize(h, OP_N, OP_N, al, sa, db, be, dc, T::DATA, alg, &mut size));
            let buf = ar.zeros(size);
            ok!(hipsparseSpMM_preprocess(h, OP_N, OP_N, al, sa, db, be, dc, T::DATA, alg, buf));
            ok!(hipsparseSpMM(h, OP_N, OP_N, al, sa, db, be, dc, T::DATA, alg, buf));
            let ab = matmul(&ad, m, k, &zs(&bd), n);
            let len = ldc * if order == HIPSPARSE_ORDER_COL { n } else { m };
            let got = unlay(&ar.get::<T>(cp, len), m, n, ldc, order);
            close(&got, &axpby(alpha.z(), &ab, beta.z(), &zs(&cd)), &what);
            ok!(hipsparseDestroySpMat(sa));
            ok!(hipsparseDestroyDnMat(db));
            ok!(hipsparseDestroyDnMat(dc));
        }
    }
}

#[test]
fn spmm_of_a_blocked_ell_matrix_matches_the_cpu() {
    let Some(h) = setup() else { return };
    check_spmm_blocked_ell::<f32>(h);
    check_spmm_blocked_ell::<f64>(h);
    check_spmm_blocked_ell::<hipComplex>(h);
    check_spmm_blocked_ell::<hipDoubleComplex>(h);
    ok!(hipsparseDestroy(h));
}

/// SpMM of two CSR or COO matrices of the same structure, their batch set with the format's strides or (CSR) with
/// the count alone after the strides.
fn check_spmm_batched<T: Num>(h: hipsparseHandle_t) {
    let (m, k, n, batch) = (9, 6, 4, 2);
    let a = Csr::<T>::random(m, k, 40, 61);
    let nnz = a.nnz();
    let vals = rand::<T>(nnz * batch, 62);
    let (alpha, beta) = (T::of(Z(1.0, 0.5)), T::of(Z(0.5, 0.0)));
    for base in [0, 1] {
        for (fmt, count_alone) in [(Fmt::Csr, false), (Fmt::Csr, true), (Fmt::Coo, false)] {
            for order in ORDERS {
                let what =
                    format!("batched SpMM {:?} {fmt:?} count alone {count_alone} order {order} base {base}", T::DATA);
                let mut ar = Arena::default();
                let rep = |v: &[i32]| based(&[v, v].concat(), base);
                let (cols, vp) = (ar.put(&rep(&a.col)), ar.put(&vals));
                let mut sa = null_mut();
                let (i32_, b) = (HIPSPARSE_INDEX_32I, index_base(base));
                let (mm, kk, nz) = (m as i64, k as i64, nnz as i64);
                if fmt == Fmt::Csr {
                    let offs = ar.put(&rep(&a.ptr));
                    ok!(hipsparseCreateCsr(&mut sa, mm, kk, nz, offs, cols, vp, i32_, i32_, b, T::DATA));
                    if count_alone {
                        ok!(hipsparseCsrSetStridedBatch(sa, 1, mm + 1, nz));
                        ok!(hipsparseSpMatSetStridedBatch(sa, batch as c_int));
                    } else {
                        ok!(hipsparseCsrSetStridedBatch(sa, batch as c_int, mm + 1, nz));
                    }
                } else {
                    let rows = ar.put(&rep(&a.rows()));
                    ok!(hipsparseCreateCoo(&mut sa, mm, kk, nz, rows, cols, vp, i32_, b, T::DATA));
                    ok!(hipsparseCooSetStridedBatch(sa, batch as c_int, nz));
                }
                let mut count = 0;
                ok!(hipsparseSpMatGetStridedBatch(sa, &mut count));
                assert_eq!(count, batch as c_int, "{what}");
                let (ldb, ldc) = (ld_of(k, n, order), ld_of(m, n, order));
                let (sb, sc) = (
                    ldb * if order == HIPSPARSE_ORDER_COL { n } else { k },
                    ldc * if order == HIPSPARSE_ORDER_COL { n } else { m },
                );
                let (bd, cd) = (rand::<T>(k * n * batch, 63), rand::<T>(m * n * batch, 64));
                let bl: Vec<T> = (0..batch).flat_map(|i| lay(&bd[i * k * n..][..k * n], k, n, ldb, order)).collect();
                let cl: Vec<T> = (0..batch).flat_map(|i| lay(&cd[i * m * n..][..m * n], m, n, ldc, order)).collect();
                let (db, _) = dn_mat(&mut ar, k, n, ldb, &bl, order);
                let (dc, cp) = dn_mat(&mut ar, m, n, ldc, &cl, order);
                ok!(hipsparseDnMatSetStridedBatch(db, batch as c_int, sb as i64));
                ok!(hipsparseDnMatSetStridedBatch(dc, batch as c_int, sc as i64));
                let (al, be) = ((&raw const alpha).cast(), (&raw const beta).cast());
                let alg = HIPSPARSE_SPMM_ALG_DEFAULT;
                let mut size = 0;
                ok!(hipsparseSpMM_bufferSize(h, OP_N, OP_N, al, sa, db, be, dc, T::DATA, alg, &mut size));
                let buf = ar.zeros(size);
                ok!(hipsparseSpMM(h, OP_N, OP_N, al, sa, db, be, dc, T::DATA, alg, buf));
                let got = ar.get::<T>(cp, sc * batch);
                for i in 0..batch {
                    let ai = Csr { val: vals[i * nnz..][..nnz].to_vec(), ..a.clone() };
                    let ab = matmul(&ai.dense(), m, k, &zs(&bd[i * k * n..][..k * n]), n);
                    let want = axpby(alpha.z(), &ab, beta.z(), &zs(&cd[i * m * n..][..m * n]));
                    close(&unlay(&got[i * sc..][..sc], m, n, ldc, order), &want, &format!("{what} batch {i}"));
                }
                ok!(hipsparseDestroySpMat(sa));
                ok!(hipsparseDestroyDnMat(db));
                ok!(hipsparseDestroyDnMat(dc));
            }
        }
    }
}

#[test]
fn strided_batched_spmm_matches_the_cpu() {
    let Some(h) = setup() else { return };
    every_type!(check_spmm_batched, h);
    ok!(hipsparseDestroy(h));
}

/// Sets a sparse matrix's fill mode and diagonal type, and checks they read back.
fn triangle(sa: hipsparseSpMatDescr_t, lower: bool, unit: bool) {
    let fill = if lower { HIPSPARSE_FILL_MODE_LOWER } else { HIPSPARSE_FILL_MODE_UPPER };
    let diag = if unit { HIPSPARSE_DIAG_TYPE_UNIT } else { HIPSPARSE_DIAG_TYPE_NON_UNIT };
    let sz = size_of::<u32>();
    ok!(hipsparseSpMatSetAttribute(sa, HIPSPARSE_SPMAT_FILL_MODE, (&raw const fill).cast(), sz));
    ok!(hipsparseSpMatSetAttribute(sa, HIPSPARSE_SPMAT_DIAG_TYPE, (&raw const diag).cast(), sz));
    let (mut f, mut d) = (9u32, 9u32);
    ok!(hipsparseSpMatGetAttribute(sa, HIPSPARSE_SPMAT_FILL_MODE, (&raw mut f).cast(), sz));
    ok!(hipsparseSpMatGetAttribute(sa, HIPSPARSE_SPMAT_DIAG_TYPE, (&raw mut d).cast(), sz));
    assert_eq!((f, d), (fill, diag));
}

/// The dense form of the triangular `a` as a solve sees it: a unit diagonal for `unit`.
fn solve_matrix<T: Num>(a: &Csr<T>, unit: bool) -> Vec<Z> {
    let mut d = a.dense();
    if unit {
        for i in 0..a.n {
            d[i * a.n + i] = Z(1.0, 0.0);
        }
    }
    d
}

/// SpSV of lower and upper, unit and non-unit triangular matrices in every format and operation.
fn check_spsv<T: Num>(h: hipsparseHandle_t) {
    let n = 12;
    let alpha = T::of(Z(1.25, 0.5));
    for device in [false, true] {
        pointer_mode(h, device);
        for base in [0, 1] {
            for fmt in SOLVE_FORMATS {
                for lower in [true, false] {
                    for unit in [false, true] {
                        for &op in &ops::<T>() {
                            let what = format!(
                                "SpSV {:?} {fmt:?} lower {lower} unit {unit} op {op} base {base} device {device}",
                                T::DATA
                            );
                            let mut ar = Arena::default();
                            let a = tri::<T>(n, lower, 71 + lower as u32);
                            let x = rand::<T>(n, 72);
                            let (sa, _) = sp_mat(&mut ar, &a, fmt, base);
                            triangle(sa, lower, unit);
                            let ((dx, _), (dy, yp)) = (dn_vec(&mut ar, &x), dn_vec(&mut ar, &vec![T::default(); n]));
                            let al = scalar(&mut ar, device, &alpha);
                            let mut d = null_mut();
                            ok!(hipsparseSpSV_createDescr(&mut d));
                            let alg = HIPSPARSE_SPSV_ALG_DEFAULT;
                            let mut size = 0;
                            let st =
                                unsafe { hipsparseSpSV_bufferSize(h, op, al, sa, dx, dy, T::DATA, alg, d, &mut size) };
                            if fmt == Fmt::CooAos {
                                // rocSPARSE's SpSV takes no COO array-of-structures matrix (rocsparse_spsv.cpp:286).
                                assert_eq!(st, HIPSPARSE_STATUS_NOT_SUPPORTED, "{what}");
                                ok!(hipsparseSpSV_destroyDescr(d));
                                ok!(hipsparseDestroySpMat(sa));
                                ok!(hipsparseDestroyDnVec(dx));
                                ok!(hipsparseDestroyDnVec(dy));
                                continue;
                            }
                            assert_eq!(st, HIPSPARSE_STATUS_SUCCESS, "{what}");
                            let buf = ar.zeros(size);
                            ok!(hipsparseSpSV_analysis(h, op, al, sa, dx, dy, T::DATA, alg, d, buf));
                            ok!(hipsparseSpSV_solve(h, op, al, sa, dx, dy, T::DATA, alg, d));
                            let opa = op_of(&solve_matrix(&a, unit), n, n, op);
                            let rhs: Vec<Z> = zs(&x).iter().map(|&v| alpha.z() * v).collect();
                            close(&ar.get::<T>(yp, n), &tri_solve(&opa, n, lower == (op == OP_N), &rhs), &what);
                            ok!(hipsparseSpSV_destroyDescr(d));
                            ok!(hipsparseDestroySpMat(sa));
                            ok!(hipsparseDestroyDnVec(dx));
                            ok!(hipsparseDestroyDnVec(dy));
                        }
                    }
                }
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn spsv_matches_the_cpu() {
    let Some(h) = setup() else { return };
    every_type!(check_spsv, h);
    ok!(hipsparseDestroy(h));
}

/// SpSM of lower and upper triangular matrices in every format and operation of A, three right-hand sides in
/// either order.
fn check_spsm<T: Num>(h: hipsparseHandle_t) {
    let (n, nrhs) = (10, 3);
    let alpha = T::of(Z(0.75, -0.25));
    for device in [false, true] {
        pointer_mode(h, device);
        for base in [0, 1] {
            for fmt in SOLVE_FORMATS {
                for lower in [true, false] {
                    for &op in &ops::<T>() {
                        for order in ORDERS {
                            let unit = !lower;
                            let what = format!(
                                "SpSM {:?} {fmt:?} lower {lower} op {op} order {order} base {base} device {device}",
                                T::DATA
                            );
                            let mut ar = Arena::default();
                            let a = tri::<T>(n, lower, 81 + lower as u32);
                            let b = rand::<T>(n * nrhs, 82);
                            let ld = ld_of(n, nrhs, order);
                            let (sa, _) = sp_mat(&mut ar, &a, fmt, base);
                            triangle(sa, lower, unit);
                            let (db, _) = dn_mat(&mut ar, n, nrhs, ld, &lay(&b, n, nrhs, ld, order), order);
                            let zero = vec![T::default(); n * nrhs];
                            let (dc, cp) = dn_mat(&mut ar, n, nrhs, ld, &lay(&zero, n, nrhs, ld, order), order);
                            let al = scalar(&mut ar, device, &alpha);
                            let mut d = null_mut();
                            ok!(hipsparseSpSM_createDescr(&mut d));
                            let alg = HIPSPARSE_SPSM_ALG_DEFAULT;
                            let mut size = 0;
                            let st = unsafe {
                                hipsparseSpSM_bufferSize(h, op, OP_N, al, sa, db, dc, T::DATA, alg, d, &mut size)
                            };
                            if fmt == Fmt::CooAos {
                                // rocSPARSE's SpSM takes no COO array-of-structures matrix (rocsparse_spsm.cpp:244).
                                assert_eq!(st, HIPSPARSE_STATUS_NOT_SUPPORTED, "{what}");
                                ok!(hipsparseSpSM_destroyDescr(d));
                                ok!(hipsparseDestroySpMat(sa));
                                ok!(hipsparseDestroyDnMat(db));
                                ok!(hipsparseDestroyDnMat(dc));
                                continue;
                            }
                            assert_eq!(st, HIPSPARSE_STATUS_SUCCESS, "{what}");
                            let buf = ar.zeros(size);
                            ok!(hipsparseSpSM_analysis(h, op, OP_N, al, sa, db, dc, T::DATA, alg, d, buf));
                            ok!(hipsparseSpSM_solve(h, op, OP_N, al, sa, db, dc, T::DATA, alg, d, buf));
                            let opa = op_of(&solve_matrix(&a, unit), n, n, op);
                            let len = ld * if order == HIPSPARSE_ORDER_COL { nrhs } else { n };
                            let got = unlay(&ar.get::<T>(cp, len), n, nrhs, ld, order);
                            let bz = zs(&b);
                            for j in 0..nrhs {
                                let rhs: Vec<Z> = (0..n).map(|i| alpha.z() * bz[i * nrhs + j]).collect();
                                let want = tri_solve(&opa, n, lower == (op == OP_N), &rhs);
                                let col: Vec<T> = (0..n).map(|i| got[i * nrhs + j]).collect();
                                close(&col, &want, &format!("{what} column {j}"));
                            }
                            ok!(hipsparseSpSM_destroyDescr(d));
                            ok!(hipsparseDestroySpMat(sa));
                            ok!(hipsparseDestroyDnMat(db));
                            ok!(hipsparseDestroyDnMat(dc));
                        }
                    }
                }
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn spsm_matches_the_cpu() {
    let Some(h) = setup() else { return };
    every_type!(check_spsm, h);
    ok!(hipsparseDestroy(h));
}

/// An empty m x n CSR descriptor for a product, of `base`.
fn empty_csr<T: Num>(m: usize, n: usize, base: i32) -> hipsparseSpMatDescr_t {
    let mut c = null_mut();
    let i32_ = HIPSPARSE_INDEX_32I;
    let (m, n, b) = (m as i64, n as i64, index_base(base));
    ok!(hipsparseCreateCsr(&mut c, m, n, 0, null_mut(), null_mut(), null_mut(), i32_, i32_, b, T::DATA));
    c
}

/// C's arrays, sized by its descriptor, set on it.
fn alloc_csr<T: Num>(ar: &mut Arena, c: hipsparseSpMatDescr_t, m: usize) -> (*mut c_void, *mut c_void, *mut c_void) {
    let (mut rows, mut cols, mut nnz) = (0, 0, 0);
    ok!(hipsparseSpMatGetSize(c, &mut rows, &mut cols, &mut nnz));
    let nnz = nnz as usize;
    let p = (ar.zeros((m + 1) * 4), ar.zeros(nnz * 4), ar.zeros(nnz * size_of::<T>()));
    ok!(hipsparseCsrSetPointers(c, p.0, p.1, p.2));
    p
}

/// SpGEMM (C = alpha A B) of CSR matrices, both bases and pointer modes.
fn check_spgemm<T: Num>(h: hipsparseHandle_t) {
    let (m, k, n) = (9, 8, 7);
    let (a, b) = (Csr::<T>::random(m, k, 35, 91), Csr::<T>::random(k, n, 35, 92));
    let (alpha, zero) = (T::of(Z(1.25, -0.5)), T::default());
    let want = product(&a, &b, alpha.z());
    for device in [false, true] {
        pointer_mode(h, device);
        for base in [0, 1] {
            let what = format!("SpGEMM {:?} base {base} device {device}", T::DATA);
            let mut ar = Arena::default();
            let ((sa, _), (sb, _)) = (sp_mat(&mut ar, &a, Fmt::Csr, base), sp_mat(&mut ar, &b, Fmt::Csr, base));
            let sc = empty_csr::<T>(m, n, base);
            let (al, be) = (scalar(&mut ar, device, &alpha), scalar(&mut ar, device, &zero));
            let mut d = null_mut();
            ok!(hipsparseSpGEMM_createDescr(&mut d));
            let alg = HIPSPARSE_SPGEMM_DEFAULT;
            let (mut s1, mut s2) = (0, 0);
            ok!(hipsparseSpGEMM_workEstimation(
                h,
                OP_N,
                OP_N,
                al,
                sa,
                sb,
                be,
                sc,
                T::DATA,
                alg,
                d,
                &mut s1,
                null_mut()
            ));
            let b1 = ar.zeros(s1);
            ok!(hipsparseSpGEMM_workEstimation(h, OP_N, OP_N, al, sa, sb, be, sc, T::DATA, alg, d, &mut s1, b1));
            ok!(hipsparseSpGEMM_compute(h, OP_N, OP_N, al, sa, sb, be, sc, T::DATA, alg, d, &mut s2, null_mut()));
            let b2 = ar.zeros(s2);
            ok!(hipsparseSpGEMM_compute(h, OP_N, OP_N, al, sa, sb, be, sc, T::DATA, alg, d, &mut s2, b2));
            let p = alloc_csr::<T>(&mut ar, sc, m);
            ok!(hipsparseSpGEMM_copy(h, OP_N, OP_N, al, sa, sb, be, sc, T::DATA, alg, d));
            check_csr::<T>(&ar, p, &want, base, &what);
            ok!(hipsparseSpGEMM_destroyDescr(d));
            for s in [sa, sb, sc] {
                ok!(hipsparseDestroySpMat(s));
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn spgemm_matches_the_cpu() {
    let Some(h) = setup() else { return };
    every_type!(check_spgemm, h);
    ok!(hipsparseDestroy(h));
}

/// SpGEMMreuse: C's structure once, then C = alpha A B, and again with new values of A and beta one.
fn check_spgemm_reuse<T: Num>(h: hipsparseHandle_t) {
    let (m, k, n) = (8, 9, 6);
    let (a, b) = (Csr::<T>::random(m, k, 35, 101), Csr::<T>::random(k, n, 35, 102));
    let a2 = Csr { val: rand::<T>(a.nnz(), 103), ..a.clone() };
    let (alpha, zero, one) = (T::of(Z(0.75, 0.5)), T::default(), T::of(Z(1.0, 0.0)));
    for device in [false, true] {
        pointer_mode(h, device);
        for base in [0, 1] {
            let what = format!("SpGEMMreuse {:?} base {base} device {device}", T::DATA);
            let mut ar = Arena::default();
            let ((sa, _), (sb, _)) = (sp_mat(&mut ar, &a, Fmt::Csr, base), sp_mat(&mut ar, &b, Fmt::Csr, base));
            let sc = empty_csr::<T>(m, n, base);
            let mut d = null_mut();
            ok!(hipsparseSpGEMM_createDescr(&mut d));
            let alg = HIPSPARSE_SPGEMM_DEFAULT;
            let nul = null_mut();
            let mut s1 = 0;
            ok!(hipsparseSpGEMMreuse_workEstimation(h, OP_N, OP_N, sa, sb, sc, alg, d, &mut s1, nul));
            let b1 = ar.zeros(s1);
            ok!(hipsparseSpGEMMreuse_workEstimation(h, OP_N, OP_N, sa, sb, sc, alg, d, &mut s1, b1));
            let (mut s2, mut s3, mut s4) = (0, 0, 0);
            ok!(hipsparseSpGEMMreuse_nnz(h, OP_N, OP_N, sa, sb, sc, alg, d, &mut s2, nul, &mut s3, nul, &mut s4, nul));
            let (b2, b3, b4) = (ar.zeros(s2), ar.zeros(s3), ar.zeros(s4));
            ok!(hipsparseSpGEMMreuse_nnz(h, OP_N, OP_N, sa, sb, sc, alg, d, &mut s2, b2, &mut s3, b3, &mut s4, b4));
            let p = alloc_csr::<T>(&mut ar, sc, m);
            let mut s5 = 0;
            ok!(hipsparseSpGEMMreuse_copy(h, OP_N, OP_N, sa, sb, sc, alg, d, &mut s5, nul));
            let b5 = ar.zeros(s5);
            ok!(hipsparseSpGEMMreuse_copy(h, OP_N, OP_N, sa, sb, sc, alg, d, &mut s5, b5));
            let (al, be) = (scalar(&mut ar, device, &alpha), scalar(&mut ar, device, &zero));
            ok!(hipsparseSpGEMMreuse_compute(h, OP_N, OP_N, al, sa, sb, be, sc, T::DATA, alg, d));
            let first = product(&a, &b, alpha.z());
            check_csr::<T>(&ar, p, &first, base, &what);
            let v2 = ar.put(&a2.val);
            ok!(hipsparseSpMatSetValues(sa, v2));
            let be = scalar(&mut ar, device, &one);
            ok!(hipsparseSpGEMMreuse_compute(h, OP_N, OP_N, al, sa, sb, be, sc, T::DATA, alg, d));
            check_csr::<T>(&ar, p, &sum(&product(&a2, &b, alpha.z()), &first), base, &format!("{what}, again"));
            ok!(hipsparseSpGEMM_destroyDescr(d));
            for s in [sa, sb, sc] {
                ok!(hipsparseDestroySpMat(s));
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn spgemm_reuse_matches_the_cpu() {
    let Some(h) = setup() else { return };
    every_type!(check_spgemm_reuse, h);
    ok!(hipsparseDestroy(h));
}

/// SDDMM (C = alpha op(A) op(B) on C's structure + beta C) of a CSR C, every operation of A and B, both orders.
fn check_sddmm<T: Num>(h: hipsparseHandle_t) {
    let (m, n, k) = (8, 6, 5);
    let c = Csr::<T>::random(m, n, 40, 111);
    let (alpha, beta) = (T::of(Z(0.75, 0.5)), T::of(Z(-0.5, 0.25)));
    for device in [false, true] {
        pointer_mode(h, device);
        for base in [0, 1] {
            for opa in [OP_N, OP_T] {
                for opb in [OP_N, OP_T] {
                    for order in ORDERS {
                        let what = format!(
                            "SDDMM {:?} opA {opa} opB {opb} order {order} base {base} device {device}",
                            T::DATA
                        );
                        let mut ar = Arena::default();
                        let (ra, ca) = if opa == OP_N { (m, k) } else { (k, m) };
                        let (rb, cb) = if opb == OP_N { (k, n) } else { (n, k) };
                        let (ad, bd) = (rand::<T>(ra * ca, 112), rand::<T>(rb * cb, 113));
                        let (lda, ldb) = (ld_of(ra, ca, order), ld_of(rb, cb, order));
                        let (da, _) = dn_mat(&mut ar, ra, ca, lda, &lay(&ad, ra, ca, lda, order), order);
                        let (db, _) = dn_mat(&mut ar, rb, cb, ldb, &lay(&bd, rb, cb, ldb, order), order);
                        let (sc, vp) = sp_mat(&mut ar, &c, Fmt::Csr, base);
                        let (al, be) = (scalar(&mut ar, device, &alpha), scalar(&mut ar, device, &beta));
                        let alg = HIPSPARSE_SDDMM_ALG_DEFAULT;
                        let mut size = 0;
                        ok!(hipsparseSDDMM_bufferSize(h, opa, opb, al, da, db, be, sc, T::DATA, alg, &mut size));
                        let buf = ar.zeros(size);
                        ok!(hipsparseSDDMM_preprocess(h, opa, opb, al, da, db, be, sc, T::DATA, alg, buf));
                        ok!(hipsparseSDDMM(h, opa, opb, al, da, db, be, sc, T::DATA, alg, buf));
                        let ab = matmul(&op_of(&zs(&ad), ra, ca, opa), m, k, &op_of(&zs(&bd), rb, cb, opb), n);
                        let rows = c.rows();
                        let want: Vec<Z> = (0..c.nnz())
                            .map(|p| {
                                let (i, j) = (rows[p] as usize, c.col[p] as usize);
                                alpha.z() * ab[i * n + j] + beta.z() * c.val[p].z()
                            })
                            .collect();
                        close(&ar.get::<T>(vp, c.nnz()), &want, &what);
                        ok!(hipsparseDestroyDnMat(da));
                        ok!(hipsparseDestroyDnMat(db));
                        ok!(hipsparseDestroySpMat(sc));
                    }
                }
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn sddmm_matches_the_cpu() {
    let Some(h) = setup() else { return };
    every_type!(check_sddmm, h);
    ok!(hipsparseDestroy(h));
}

/// DenseToSparse into CSR, CSC and COO, and SparseToDense from every format, both orders and bases: exact.
fn check_dense_sparse<T: Num>(h: hipsparseHandle_t) {
    let (m, n) = (7, 9);
    let a = Csr::<T>::random(m, n, 30, 121);
    let dense: Vec<T> = (0..m * n).map(|_| T::default()).collect();
    let mut dense = dense;
    for (p, &r) in a.rows().iter().enumerate() {
        dense[r as usize * n + a.col[p] as usize] = a.val[p];
    }
    let (cp, ri, cv) = a.csc();
    let nnz = a.nnz();
    for base in [0, 1] {
        for order in ORDERS {
            let ld = ld_of(m, n, order);
            let len = ld * if order == HIPSPARSE_ORDER_COL { n } else { m };
            let what = |s: &str| format!("{s} {:?} order {order} base {base}", T::DATA);
            let mut ar = Arena::default();
            let (dd, _) = dn_mat(&mut ar, m, n, ld, &lay(&dense, m, n, ld, order), order);
            let alg = HIPSPARSE_DENSETOSPARSE_ALG_DEFAULT;
            let (i32_, b) = (HIPSPARSE_INDEX_32I, index_base(base));
            let (mm, nn) = (m as i64, n as i64);
            for fmt in [Fmt::Csr, Fmt::Csc, Fmt::Coo] {
                let mut s = null_mut();
                let offsets = match fmt {
                    Fmt::Csr => ar.zeros((m + 1) * 4),
                    Fmt::Csc => ar.zeros((n + 1) * 4),
                    _ => null_mut(),
                };
                let nul = null_mut();
                match fmt {
                    Fmt::Csr => ok!(hipsparseCreateCsr(&mut s, mm, nn, 0, offsets, nul, nul, i32_, i32_, b, T::DATA)),
                    Fmt::Csc => ok!(hipsparseCreateCsc(&mut s, mm, nn, 0, offsets, nul, nul, i32_, i32_, b, T::DATA)),
                    _ => ok!(hipsparseCreateCoo(&mut s, mm, nn, 0, nul, nul, nul, i32_, b, T::DATA)),
                }
                let mut size = 0;
                ok!(hipsparseDenseToSparse_bufferSize(h, dd, s, alg, &mut size));
                let buf = ar.zeros(size);
                ok!(hipsparseDenseToSparse_analysis(h, dd, s, alg, buf));
                let (mut r, mut c, mut z) = (0, 0, 0);
                ok!(hipsparseSpMatGetSize(s, &mut r, &mut c, &mut z));
                assert_eq!((r, c, z), (mm, nn, nnz as i64), "{}", what(&format!("DenseToSparse {fmt:?} size")));
                let (ip, vp) = (ar.zeros(nnz * 4), ar.zeros(nnz * size_of::<T>()));
                let (want_a, want_b, want_v) = match fmt {
                    Fmt::Csr => {
                        ok!(hipsparseCsrSetPointers(s, offsets, ip, vp));
                        (based(&a.ptr, base), based(&a.col, base), a.val.clone())
                    }
                    Fmt::Csc => {
                        ok!(hipsparseCscSetPointers(s, offsets, ip, vp));
                        (based(&cp, base), based(&ri, base), cv.clone())
                    }
                    _ => {
                        let rp = ar.zeros(nnz * 4);
                        ok!(hipsparseCooSetPointers(s, rp, ip, vp));
                        (based(&a.rows(), base), based(&a.col, base), a.val.clone())
                    }
                };
                ok!(hipsparseDenseToSparse_convert(h, dd, s, alg, buf));
                let (mut p0, mut p1, mut p2) = (null_mut(), null_mut(), null_mut());
                let (mut t0, mut t1, mut ib, mut vt) = (0, 0, 0, 0);
                let first = match fmt {
                    Fmt::Csr => {
                        ok!(hipsparseCsrGet(
                            s, &mut r, &mut c, &mut z, &mut p0, &mut p1, &mut p2, &mut t0, &mut t1, &mut ib, &mut vt
                        ));
                        ar.get::<i32>(offsets, m + 1)
                    }
                    Fmt::Csc => ar.get::<i32>(offsets, n + 1),
                    _ => {
                        ok!(hipsparseCooGet(
                            s, &mut r, &mut c, &mut z, &mut p0, &mut p1, &mut p2, &mut t0, &mut ib, &mut vt
                        ));
                        ar.get::<i32>(p0, nnz)
                    }
                };
                let w = what(&format!("DenseToSparse {fmt:?}"));
                assert_eq!(first, want_a, "{w}: offsets or rows");
                assert_eq!(ar.get::<i32>(ip, nnz), want_b, "{w}: indices");
                assert_eq!(ar.get::<T>(vp, nnz), want_v, "{w}: values");
                ok!(hipsparseDestroySpMat(s));
            }
            ok!(hipsparseDestroyDnMat(dd));

            let alg = HIPSPARSE_SPARSETODENSE_ALG_DEFAULT;
            for fmt in FORMATS {
                let (sa, _) = sp_mat(&mut ar, &a, fmt, base);
                // Every element is written: start from values that are not the matrix's.
                let junk = lay(&rand::<T>(m * n, 122), m, n, ld, order);
                let (dd, dp) = dn_mat(&mut ar, m, n, ld, &junk, order);
                let mut size = 0;
                ok!(hipsparseSparseToDense_bufferSize(h, sa, dd, alg, &mut size));
                let buf = ar.zeros(size);
                if fmt == Fmt::CooAos {
                    // rocSPARSE converts COO, CSR and CSC matrices only (rocsparse_sparse_to_dense.cpp:84-134).
                    status!(hipsparseSparseToDense(h, sa, dd, alg, buf), HIPSPARSE_STATUS_NOT_SUPPORTED);
                    ok!(hipsparseDestroySpMat(sa));
                    ok!(hipsparseDestroyDnMat(dd));
                    continue;
                }
                ok!(hipsparseSparseToDense(h, sa, dd, alg, buf));
                let got = unlay(&ar.get::<T>(dp, len), m, n, ld, order);
                assert_eq!(got, dense, "{}", what(&format!("SparseToDense {fmt:?}")));
                ok!(hipsparseDestroySpMat(sa));
                ok!(hipsparseDestroyDnMat(dd));
            }
        }
    }
}

#[test]
fn dense_to_sparse_and_back_are_exact() {
    let Some(h) = setup() else { return };
    every_type!(check_dense_sparse, h);
    ok!(hipsparseDestroy(h));
}

/// A general matrix descriptor of `base`.
fn mat_descr(base: i32) -> hipsparseMatDescr_t {
    let mut d = null_mut();
    ok!(hipsparseCreateMatDescr(&mut d));
    ok!(hipsparseSetMatIndexBase(d, index_base(base)));
    d
}

/// A CSR matrix in device memory with indices of `base`: values, row offsets, columns.
fn put_csr<T: Num>(ar: &mut Arena, a: &Csr<T>, base: i32) -> (*const T, *const c_int, *const c_int) {
    let v = ar.put(&a.val).cast_const().cast();
    (v, ar.put(&based(&a.ptr, base)).cast_const().cast(), ar.put(&based(&a.col, base)).cast_const().cast())
}

/// The size of C as the pointer mode returns it: from a host or a device integer.
struct Total {
    host: c_int,
    dev: *mut c_void,
    device: bool,
}

impl Total {
    fn new(ar: &mut Arena, device: bool) -> Self {
        Self { host: -1, dev: ar.zeros(4), device }
    }

    fn ptr(&mut self) -> *mut c_int {
        if self.device { self.dev.cast() } else { &raw mut self.host }
    }

    fn get(&self, ar: &Arena) -> c_int {
        if self.device { ar.get::<c_int>(self.dev, 1)[0] } else { self.host }
    }
}

type Mat = hipsparseMatDescr_t;
type Geam<T> = unsafe extern "C" fn(
    hipsparseHandle_t,
    c_int,
    c_int,
    *const T,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    *const T,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    Mat,
    *mut T,
    *mut c_int,
    *mut c_int,
) -> u32;
type Geam2<T> = unsafe extern "C" fn(
    hipsparseHandle_t,
    c_int,
    c_int,
    *const T,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    *const T,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    Mat,
    *mut T,
    *mut c_int,
    *mut c_int,
    *mut c_void,
) -> u32;
type Geam2Size<T> = unsafe extern "C" fn(
    hipsparseHandle_t,
    c_int,
    c_int,
    *const T,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    *const T,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    Mat,
    *const T,
    *const c_int,
    *const c_int,
    *mut usize,
) -> u32;
type Gemm<T> = unsafe extern "C" fn(
    hipsparseHandle_t,
    Op,
    Op,
    c_int,
    c_int,
    c_int,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    Mat,
    *mut T,
    *const c_int,
    *mut c_int,
) -> u32;
type Gemm2<T> = unsafe extern "C" fn(
    hipsparseHandle_t,
    c_int,
    c_int,
    c_int,
    *const T,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    *const T,
    Mat,
    c_int,
    *const T,
    *const c_int,
    *const c_int,
    Mat,
    *mut T,
    *const c_int,
    *mut c_int,
    csrgemm2Info_t,
    *mut c_void,
) -> u32;
type Gemm2Size<T> = unsafe extern "C" fn(
    hipsparseHandle_t,
    c_int,
    c_int,
    c_int,
    *const T,
    Mat,
    c_int,
    *const c_int,
    *const c_int,
    Mat,
    c_int,
    *const c_int,
    *const c_int,
    *const T,
    Mat,
    c_int,
    *const c_int,
    *const c_int,
    csrgemm2Info_t,
    *mut usize,
) -> u32;

/// The bases of the matrices of a legacy sum or product: the operands', then C's.
const BASES: [(i32, i32, i32, i32); 3] = [(0, 0, 0, 0), (1, 1, 1, 1), (1, 0, 1, 0)];

/// csrgeam (with XcsrgeamNnz) and csrgeam2 (with its buffer size and Xcsrgeam2Nnz): C = alpha A + beta B.
fn check_csrgeam<T: Num>(h: hipsparseHandle_t, geam: Geam<T>, geam2: Geam2<T>, geam2_size: Geam2Size<T>) {
    let (m, n) = (10, 12);
    let (a, b) = (Csr::<T>::random(m, n, 30, 131), Csr::<T>::random(m, n, 30, 132));
    let (alpha, beta) = (T::of(Z(1.5, -0.25)), T::of(Z(-0.5, 0.75)));
    let want = sum(&a.entries(alpha.z()), &b.entries(beta.z()));
    let nnz_c: usize = want.iter().map(|r| r.len()).sum();
    let (mi, ni, nza, nzb) = (m as c_int, n as c_int, a.nnz() as c_int, b.nnz() as c_int);
    for device in [false, true] {
        pointer_mode(h, device);
        for (ba, bb, _, bc) in BASES {
            let what = |s: &str| format!("{s} {:?} bases {ba} {bb} {bc} device {device}", T::DATA);
            let mut ar = Arena::default();
            let (da, db, dc) = (mat_descr(ba), mat_descr(bb), mat_descr(bc));
            let ((va, ra, ca), (vb, rb, cb)) = (put_csr(&mut ar, &a, ba), put_csr(&mut ar, &b, bb));
            let (al, be) = (scalar(&mut ar, device, &alpha).cast(), scalar(&mut ar, device, &beta).cast());

            let rc = ar.zeros((m + 1) * 4).cast::<c_int>();
            let mut total = Total::new(&mut ar, device);
            ok!(hipsparseXcsrgeamNnz(h, mi, ni, da, nza, ra, ca, db, nzb, rb, cb, dc, rc, total.ptr()));
            assert_eq!(total.get(&ar), nnz_c as c_int, "{}", what("XcsrgeamNnz"));
            let (cc, vc) = (ar.zeros(nnz_c * 4).cast(), ar.zeros(nnz_c * size_of::<T>()).cast());
            ok!(geam(h, mi, ni, al, da, nza, va, ra, ca, be, db, nzb, vb, rb, cb, dc, vc, rc, cc));
            check_csr::<T>(&ar, (rc.cast(), cc.cast(), vc.cast()), &want, bc, &what("csrgeam"));

            let rc = ar.zeros((m + 1) * 4).cast::<c_int>();
            let mut size = 0;
            let (nv, ni_) = (null::<T>(), null::<c_int>());
            ok!(geam2_size(h, mi, ni, al, da, nza, va, ra, ca, be, db, nzb, vb, rb, cb, dc, nv, rc, ni_, &mut size));
            let buf = ar.zeros(size);
            let mut total = Total::new(&mut ar, device);
            ok!(hipsparseXcsrgeam2Nnz(h, mi, ni, da, nza, ra, ca, db, nzb, rb, cb, dc, rc, total.ptr(), buf));
            assert_eq!(total.get(&ar), nnz_c as c_int, "{}", what("Xcsrgeam2Nnz"));
            let (cc, vc) = (ar.zeros(nnz_c * 4).cast(), ar.zeros(nnz_c * size_of::<T>()).cast());
            ok!(geam2(h, mi, ni, al, da, nza, va, ra, ca, be, db, nzb, vb, rb, cb, dc, vc, rc, cc, buf));
            check_csr::<T>(&ar, (rc.cast(), cc.cast(), vc.cast()), &want, bc, &what("csrgeam2"));
            for d in [da, db, dc] {
                ok!(hipsparseDestroyMatDescr(d));
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn csrgeam_and_csrgeam2_match_the_cpu() {
    let Some(h) = setup() else { return };
    check_csrgeam::<f32>(h, hipsparseScsrgeam, hipsparseScsrgeam2, hipsparseScsrgeam2_bufferSizeExt);
    check_csrgeam::<f64>(h, hipsparseDcsrgeam, hipsparseDcsrgeam2, hipsparseDcsrgeam2_bufferSizeExt);
    check_csrgeam::<hipComplex>(h, hipsparseCcsrgeam, hipsparseCcsrgeam2, hipsparseCcsrgeam2_bufferSizeExt);
    check_csrgeam::<hipDoubleComplex>(h, hipsparseZcsrgeam, hipsparseZcsrgeam2, hipsparseZcsrgeam2_bufferSizeExt);
    ok!(hipsparseDestroy(h));
}

/// csrgemm (with XcsrgemmNnz; C = A B) and csrgemm2 (with its buffer size and Xcsrgemm2Nnz; C = alpha A B, beta D
/// or both).
fn check_csrgemm<T: Num>(h: hipsparseHandle_t, gemm: Gemm<T>, gemm2: Gemm2<T>, gemm2_size: Gemm2Size<T>) {
    let (m, k, n) = (9, 8, 7);
    let (a, b, dm) =
        (Csr::<T>::random(m, k, 30, 141), Csr::<T>::random(k, n, 30, 142), Csr::<T>::random(m, n, 25, 143));
    let (alpha, beta) = (T::of(Z(1.25, 0.5)), T::of(Z(-0.75, 0.25)));
    let (mi, ni, ki) = (m as c_int, n as c_int, k as c_int);
    let (nza, nzb, nzd) = (a.nnz() as c_int, b.nnz() as c_int, dm.nnz() as c_int);
    for device in [false, true] {
        pointer_mode(h, device);
        for (ba, bb, bd, bc) in BASES {
            let what = |s: &str| format!("{s} {:?} bases {ba} {bb} {bd} {bc} device {device}", T::DATA);
            let mut ar = Arena::default();
            let (da, db, dd, dc) = (mat_descr(ba), mat_descr(bb), mat_descr(bd), mat_descr(bc));
            let ((va, ra, ca), (vb, rb, cb)) = (put_csr(&mut ar, &a, ba), put_csr(&mut ar, &b, bb));
            let (vd, rd, cd) = put_csr(&mut ar, &dm, bd);

            let want = product(&a, &b, Z(1.0, 0.0));
            let nnz_c: usize = want.iter().map(|r| r.len()).sum();
            let rc = ar.zeros((m + 1) * 4).cast::<c_int>();
            let mut total = Total::new(&mut ar, device);
            ok!(hipsparseXcsrgemmNnz(h, OP_N, OP_N, mi, ni, ki, da, nza, ra, ca, db, nzb, rb, cb, dc, rc, total.ptr()));
            assert_eq!(total.get(&ar), nnz_c as c_int, "{}", what("XcsrgemmNnz"));
            let (cc, vc) = (ar.zeros(nnz_c * 4).cast(), ar.zeros(nnz_c * size_of::<T>()).cast());
            ok!(gemm(h, OP_N, OP_N, mi, ni, ki, da, nza, va, ra, ca, db, nzb, vb, rb, cb, dc, vc, rc, cc));
            check_csr::<T>(&ar, (rc.cast(), cc.cast(), vc.cast()), &want, bc, &what("csrgemm"));
            // Transposed operands are not implemented in rocSPARSE either (rocsparse_csrgemm.cpp:383-400), checked
            // after the sizes.
            status!(
                hipsparseXcsrgemmNnz(h, OP_T, OP_N, -1, ni, ki, da, nza, ra, ca, db, nzb, rb, cb, dc, rc, total.ptr()),
                HIPSPARSE_STATUS_INVALID_VALUE
            );
            status!(
                gemm(h, OP_T, OP_T, mi, ni, ki, da, -1, va, ra, ca, db, nzb, vb, rb, cb, dc, vc, rc, cc),
                HIPSPARSE_STATUS_INVALID_VALUE
            );
            status!(
                gemm(h, OP_T, OP_N, mi, ni, ki, da, nza, va, ra, ca, db, nzb, vb, rb, cb, dc, vc, rc, cc),
                HIPSPARSE_STATUS_NOT_SUPPORTED
            );
            status!(
                hipsparseXcsrgemmNnz(h, OP_N, OP_T, mi, ni, ki, da, nza, ra, ca, db, nzb, rb, cb, dc, rc, total.ptr()),
                HIPSPARSE_STATUS_NOT_SUPPORTED
            );

            for (use_alpha, use_beta) in [(true, false), (false, true), (true, true)] {
                let w = what(&format!("csrgemm2 alpha {use_alpha} beta {use_beta}"));
                let al = if use_alpha { scalar(&mut ar, device, &alpha).cast() } else { null() };
                let be = if use_beta { scalar(&mut ar, device, &beta).cast() } else { null() };
                let mut want: Rows = vec![BTreeMap::new(); m];
                if use_alpha {
                    want = sum(&want, &product(&a, &b, alpha.z()));
                }
                if use_beta {
                    want = sum(&want, &dm.entries(beta.z()));
                }
                let nnz_c: usize = want.iter().map(|r| r.len()).sum();
                let mut info = null_mut();
                ok!(hipsparseCreateCsrgemm2Info(&mut info));
                let mut size = 0;
                ok!(gemm2_size(
                    h, mi, ni, ki, al, da, nza, ra, ca, db, nzb, rb, cb, be, dd, nzd, rd, cd, info, &mut size
                ));
                assert!(size > 0, "{w}: buffer size");
                let buf = ar.zeros(size);
                let rc = ar.zeros((m + 1) * 4).cast::<c_int>();
                let mut total = Total::new(&mut ar, device);
                ok!(hipsparseXcsrgemm2Nnz(
                    h,
                    mi,
                    ni,
                    ki,
                    da,
                    nza,
                    ra,
                    ca,
                    db,
                    nzb,
                    rb,
                    cb,
                    dd,
                    nzd,
                    rd,
                    cd,
                    dc,
                    rc,
                    total.ptr(),
                    info,
                    buf
                ));
                assert_eq!(total.get(&ar), nnz_c as c_int, "{w}: Xcsrgemm2Nnz");
                let (cc, vc) = (ar.zeros(nnz_c * 4).cast(), ar.zeros(nnz_c * size_of::<T>()).cast());
                ok!(gemm2(
                    h, mi, ni, ki, al, da, nza, va, ra, ca, db, nzb, vb, rb, cb, be, dd, nzd, vd, rd, cd, dc, vc, rc,
                    cc, info, buf
                ));
                check_csr::<T>(&ar, (rc.cast(), cc.cast(), vc.cast()), &want, bc, &w);
                ok!(hipsparseDestroyCsrgemm2Info(info));
            }
            for d in [da, db, dd, dc] {
                ok!(hipsparseDestroyMatDescr(d));
            }
        }
    }
    pointer_mode(h, false);
}

#[test]
fn csrgemm_and_csrgemm2_match_the_cpu() {
    let Some(h) = setup() else { return };
    check_csrgemm::<f32>(h, hipsparseScsrgemm, hipsparseScsrgemm2, hipsparseScsrgemm2_bufferSizeExt);
    check_csrgemm::<f64>(h, hipsparseDcsrgemm, hipsparseDcsrgemm2, hipsparseDcsrgemm2_bufferSizeExt);
    check_csrgemm::<hipComplex>(h, hipsparseCcsrgemm, hipsparseCcsrgemm2, hipsparseCcsrgemm2_bufferSizeExt);
    check_csrgemm::<hipDoubleComplex>(h, hipsparseZcsrgemm, hipsparseZcsrgemm2, hipsparseZcsrgemm2_bufferSizeExt);
    ok!(hipsparseDestroy(h));
}

#[test]
fn legacy_sums_and_products_check_their_arguments() {
    let Some(h) = setup() else { return };
    let (d, nh) = (mat_descr(0), null_mut());
    let (ni, nf, nd) = (null::<c_int>(), null::<f32>(), null::<f64>());
    let (mut total, mut size) = (0, 0usize);
    let mut info = null_mut();
    ok!(hipsparseCreateCsrgemm2Info(&mut info));
    let nm = null_mut::<c_int>();
    let (nfm, ncm) = (null_mut::<f32>(), null_mut::<hipComplex>());
    // A null handle.
    let not_init = HIPSPARSE_STATUS_INVALID_VALUE; // rocSPARSE's invalid handle, as hipSPARSE maps it
    status!(hipsparseXcsrgeamNnz(nh, 2, 2, d, 0, ni, ni, d, 0, ni, ni, d, nm, &mut total), not_init);
    status!(hipsparseXcsrgemmNnz(nh, OP_N, OP_N, 2, 2, 2, d, 0, ni, ni, d, 0, ni, ni, d, nm, &mut total), not_init);
    status!(
        hipsparseXcsrgemm2Nnz(
            nh,
            2,
            2,
            2,
            d,
            0,
            ni,
            ni,
            d,
            0,
            ni,
            ni,
            d,
            0,
            ni,
            ni,
            d,
            nm,
            &mut total,
            info,
            null_mut()
        ),
        not_init
    );
    status!(
        hipsparseScsrgemm2_bufferSizeExt(
            nh, 2, 2, 2, nf, d, 0, ni, ni, d, 0, ni, ni, nf, d, 0, ni, ni, info, &mut size
        ),
        not_init
    );
    status!(hipsparseDcsrgeam(nh, 2, 2, nd, d, 0, nd, ni, ni, nd, d, 0, nd, ni, ni, d, null_mut(), nm, nm), not_init);
    status!(hipsparseScsrgemm(nh, OP_N, OP_N, 2, 2, 2, d, 0, nf, ni, ni, d, 0, nf, ni, ni, d, nfm, ni, nm), not_init);
    // Negative sizes.
    let invalid = HIPSPARSE_STATUS_INVALID_VALUE;
    status!(hipsparseXcsrgeamNnz(h, -1, 2, d, 0, ni, ni, d, 0, ni, ni, d, nm, &mut total), invalid);
    status!(
        hipsparseXcsrgemm2Nnz(
            h,
            2,
            2,
            -1,
            d,
            0,
            ni,
            ni,
            d,
            0,
            ni,
            ni,
            d,
            0,
            ni,
            ni,
            d,
            nm,
            &mut total,
            info,
            null_mut()
        ),
        invalid
    );
    status!(
        hipsparseScsrgemm2_bufferSizeExt(
            h, -1, 2, 2, nf, d, 0, ni, ni, d, 0, ni, ni, nf, d, 0, ni, ni, info, &mut size
        ),
        invalid
    );
    let one = hipComplex { x: 1.0, y: 0.0 };
    status!(
        hipsparseCcsrgeam(h, 2, -1, &one, d, 0, null(), ni, ni, &one, d, 0, null(), ni, ni, d, ncm, nm, nm),
        invalid
    );
    // No info.
    status!(
        hipsparseXcsrgemm2Nnz(
            h,
            2,
            2,
            2,
            d,
            0,
            ni,
            ni,
            d,
            0,
            ni,
            ni,
            d,
            0,
            ni,
            ni,
            d,
            nm,
            &mut total,
            null_mut(),
            null_mut()
        ),
        invalid
    );
    ok!(hipsparseDestroyCsrgemm2Info(info));
    ok!(hipsparseDestroyMatDescr(d));
    ok!(hipsparseDestroy(h));
}
