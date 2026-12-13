//! zlocm's hipSPARSE format conversions, sorts and pruning (rocSPARSE's), against
//! matrices built on the CPU: CSR to and from COO, CSC, dense, BSR, general BSR, GEBSC and HYB (all three
//! partitions), dropping small entries (`nnz_compress`, `csr2csr_compress`), sorting CSR, CSC and COO indices with
//! their permutations, pruning dense and CSR matrices by threshold and by percentage, and the reused SpGEMM's
//! `nnz` step, in each precision a family has, both index bases and both pointer modes. Each test fails when there is
//! no CUDA device or no rocSPARSE handle.

#[path = "common/require.rs"]
mod require;
#[path = "common/sparse_links.rs"]
mod sparse_links;
use std::ffi::{c_int, c_void};
use std::fmt::Debug;
use std::ptr::{null, null_mut};
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_sparse::*;
use zlocm_sparse_sys::hipDataType::*;
use zlocm_sparse_sys::hipsparseAction_t::*;
use zlocm_sparse_sys::hipsparseCsr2CscAlg_t::*;
use zlocm_sparse_sys::hipsparseDirection_t::*;
use zlocm_sparse_sys::hipsparseHybPartition_t::*;
use zlocm_sparse_sys::hipsparseIndexBase_t::*;
use zlocm_sparse_sys::hipsparseIndexType_t::*;
use zlocm_sparse_sys::hipsparseMatrixType_t::*;
use zlocm_sparse_sys::hipsparseOperation_t::*;
use zlocm_sparse_sys::hipsparsePointerMode_t::*;
use zlocm_sparse_sys::hipsparseSpGEMMAlg_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::{
    hipComplex, hipDataType, hipDoubleComplex, hipsparseHandle_t, hipsparseHybMat_t, hipsparseMatDescr_t,
    hipsparseStatus_t, pruneInfo_t,
};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/num.rs"]
mod num;

use cuda::*;
use num::xorshift;

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, HIPSPARSE_STATUS_SUCCESS, "{}", stringify!($e))
    };
}

type H = hipsparseHandle_t;
type MD = hipsparseMatDescr_t;
type St = hipsparseStatus_t::Type;
type I = c_int;
type CI = *const c_int;
type MI = *mut c_int;
type Kind = u32;

/// Rows, columns and leading dimension of the test matrices.
const M: usize = 7;
const N: usize = 9;
const LD: usize = 8;
const BASES: [Kind; 2] = [HIPSPARSE_INDEX_BASE_ZERO, HIPSPARSE_INDEX_BASE_ONE];
const DIRS: [Kind; 2] = [HIPSPARSE_DIRECTION_ROW, HIPSPARSE_DIRECTION_COLUMN];

/// A hipSPARSE handle with the device's primary context current, destroyed when dropped.
struct Handle(H);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { hipsparseDestroy(self.0) };
    }
}

/// A hipSPARSE handle, or `None` (and the reason printed) without a device or a rocSPARSE handle.
fn setup() -> Option<Handle> {
    if !context() {
        return None;
    }
    let mut h = null_mut();
    match unsafe { hipsparseCreate(&mut h) } {
        HIPSPARSE_STATUS_SUCCESS => Some(Handle(h)),
        s => {
            require::missing(&format!("a rocSPARSE handle (status {s})"), require::TOOLKIT);
        }
    }
}

/// Sets the handle's pointer mode: device (`device`) or host.
fn mode(h: H, device: bool) {
    ok!(hipsparseSetPointerMode(h, if device { HIPSPARSE_POINTER_MODE_DEVICE } else { HIPSPARSE_POINTER_MODE_HOST }));
}

/// A general matrix descriptor of index base `base`, destroyed when dropped.
struct Descr(MD);

impl Descr {
    fn new(base: Kind) -> Self {
        let mut d = null_mut();
        ok!(hipsparseCreateMatDescr(&mut d));
        ok!(hipsparseSetMatIndexBase(d, base));
        Descr(d)
    }
}

impl Drop for Descr {
    fn drop(&mut self) {
        unsafe { hipsparseDestroyMatDescr(self.0) };
    }
}

/// Device memory, freed when dropped.
struct Dev(u64);

impl Dev {
    fn of<T: Copy>(data: &[T]) -> Self {
        Dev(upload(data))
    }

    /// `n` (at least one) zeroed values of `T`.
    fn zeroed<T: Copy + Default>(n: usize) -> Self {
        Dev::of(&vec![T::default(); n.max(1)])
    }

    fn bytes(n: usize) -> Self {
        Dev::of(&vec![0u8; n.max(1)])
    }

    fn p<T>(&self) -> *mut T {
        self.0 as *mut T
    }

    /// The first `n` values, once the context's work is done.
    fn get<T: Copy + Default>(&self, n: usize) -> Vec<T> {
        let d = driver().unwrap();
        let mut out = vec![T::default(); n];
        unsafe {
            assert_eq!((d.cuCtxSynchronize)(), CUDA_SUCCESS);
            if n > 0 {
                let bytes = size_of_val(out.as_slice());
                assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, self.0, bytes), CUDA_SUCCESS);
            }
        }
        out
    }
}

impl Drop for Dev {
    fn drop(&mut self) {
        free(self.0);
    }
}

/// The int a call writes through its pointer argument: a host one in host pointer mode, a device one in device
/// pointer mode (`device`). The handle is left in host mode.
fn total(h: H, device: bool, what: &str, f: impl FnOnce(MI) -> St) -> c_int {
    mode(h, device);
    let v = if device {
        let d = Dev::zeroed::<c_int>(1);
        assert_eq!(f(d.p()), HIPSPARSE_STATUS_SUCCESS, "{what}");
        d.get::<c_int>(1)[0]
    } else {
        let mut v = -1;
        assert_eq!(f(&mut v), HIPSPARSE_STATUS_SUCCESS, "{what}");
        v
    };
    mode(h, false);
    v
}

/// The four precisions of hipSPARSE's typed functions.
trait Num: Copy + Default + PartialEq + Debug {
    const DATA: hipDataType::Type;
    /// `re + im i`, or `re` for a real type.
    fn of(re: f64, im: f64) -> Self;
    /// The magnitude.
    fn mag(self) -> f64;
}

impl Num for f32 {
    const DATA: hipDataType::Type = HIP_R_32F;
    fn of(re: f64, _: f64) -> Self {
        re as f32
    }
    fn mag(self) -> f64 {
        f64::from(self).abs()
    }
}

impl Num for f64 {
    const DATA: hipDataType::Type = HIP_R_64F;
    fn of(re: f64, _: f64) -> Self {
        re
    }
    fn mag(self) -> f64 {
        self.abs()
    }
}

impl Num for hipComplex {
    const DATA: hipDataType::Type = HIP_C_32F;
    fn of(re: f64, im: f64) -> Self {
        hipComplex { x: re as f32, y: im as f32 }
    }
    fn mag(self) -> f64 {
        f64::from(self.x).hypot(f64::from(self.y))
    }
}

impl Num for hipDoubleComplex {
    const DATA: hipDataType::Type = HIP_C_64F;
    fn of(re: f64, im: f64) -> Self {
        hipDoubleComplex { x: re, y: im }
    }
    fn mag(self) -> f64 {
        self.x.hypot(self.y)
    }
}

/// The column-major m x n matrix of leading dimension ld (padding zero) with about 40% nonzeros and none in row 2
/// or column 1. Its k-th nonzero (from 1, column by column) is (-1)^(k+1) k/8 (1 + i/2): magnitudes are distinct,
/// and every value is exact in each precision.
fn dense<T: Num>(m: usize, n: usize, ld: usize, seed: u32) -> Vec<T> {
    let r = xorshift(ld * n, seed);
    let mut a = vec![T::default(); ld * n];
    let mut k = 0;
    for j in 0..n {
        for i in 0..m {
            if r[i + j * ld] % 5 < 2 && i != 2 && j != 1 {
                k += 1;
                let v = if k % 2 == 0 { -(k as f64) } else { k as f64 } / 8.0;
                a[i + j * ld] = T::of(v, v / 2.0);
            }
        }
    }
    a
}

/// A compressed sparse matrix: CSR (`ptr` per row, `ind` columns) or CSC (`ptr` per column, `ind` rows).
#[derive(Clone, Debug, PartialEq)]
struct Csr<T> {
    ptr: Vec<i32>,
    ind: Vec<i32>,
    val: Vec<T>,
}

impl<T> Csr<T> {
    fn nnz(&self) -> usize {
        self.ind.len()
    }

    /// The number of entries of each line.
    fn counts(&self) -> Vec<i32> {
        self.ptr.windows(2).map(|w| w[1] - w[0]).collect()
    }
}

/// The CSR (or, `by_col`, CSC) matrix of the entries of the m x n column-major `a` where `keep` holds, of index base
/// `base`.
fn compress_if<T: Num>(
    a: &[T],
    m: usize,
    n: usize,
    ld: usize,
    base: Kind,
    by_col: bool,
    keep: impl Fn(T) -> bool,
) -> Csr<T> {
    let b = base as i32;
    let (lines, len) = if by_col { (n, m) } else { (m, n) };
    let mut c = Csr { ptr: vec![b], ind: vec![], val: vec![] };
    for l in 0..lines {
        for k in 0..len {
            let x = if by_col { a[k + l * ld] } else { a[l + k * ld] };
            if keep(x) {
                c.ind.push(k as i32 + b);
                c.val.push(x);
            }
        }
        c.ptr.push(c.ind.len() as i32 + b);
    }
    c
}

/// The CSR (or, `by_col`, CSC) matrix of the nonzeros of the m x n column-major `a`.
fn compress<T: Num>(a: &[T], m: usize, n: usize, ld: usize, base: Kind, by_col: bool) -> Csr<T> {
    compress_if(a, m, n, ld, base, by_col, |x| x != T::default())
}

/// A general BSR matrix: `mb` x `nb` blocks of `rb` x `cb`, each stored row-major (`row_major`) or column-major.
#[derive(Clone, Debug)]
struct Bsr<T> {
    mb: usize,
    nb: usize,
    rb: usize,
    cb: usize,
    row_major: bool,
    base: i32,
    m: Csr<T>,
}

impl<T: Num> Bsr<T> {
    /// The offset of entry (r, c) in a block.
    fn at(&self, r: usize, c: usize) -> usize {
        if self.row_major { r * self.cb + c } else { c * self.rb + r }
    }

    /// The general BSR matrix of the m x n matrix with entries `at`, whose blocks are those with an entry where
    /// `keep` holds.
    #[allow(clippy::too_many_arguments)]
    fn of(
        m: usize,
        n: usize,
        rb: usize,
        cb: usize,
        row_major: bool,
        base: Kind,
        at: impl Fn(usize, usize) -> T,
        keep: impl Fn(usize, usize) -> bool,
    ) -> Self {
        let b = base as i32;
        let (mb, nb) = (m.div_ceil(rb), n.div_ceil(cb));
        let mut s = Bsr { mb, nb, rb, cb, row_major, base: b, m: Csr { ptr: vec![b], ind: vec![], val: vec![] } };
        for bi in 0..mb {
            for bj in 0..nb {
                let cell = |r: usize, c: usize| (bi * rb + r, bj * cb + c);
                let inside = |(i, j): (usize, usize)| i < m && j < n;
                if !(0..rb).any(|r| (0..cb).any(|c| inside(cell(r, c)) && keep(cell(r, c).0, cell(r, c).1))) {
                    continue;
                }
                s.m.ind.push(bj as i32 + b);
                let first = s.m.val.len();
                s.m.val.resize(first + rb * cb, T::default());
                for r in 0..rb {
                    for c in 0..cb {
                        let (i, j) = cell(r, c);
                        if inside((i, j)) {
                            let e = s.at(r, c);
                            s.m.val[first + e] = at(i, j);
                        }
                    }
                }
            }
            s.m.ptr.push(s.m.ind.len() as i32 + b);
        }
        s
    }

    /// Whether the cell (i, j) is in a stored block.
    fn stored(&self, i: usize, j: usize) -> bool {
        let (bi, bj) = (i / self.rb, j / self.cb);
        let b = self.base;
        bi < self.mb && (self.m.ptr[bi] - b..self.m.ptr[bi + 1] - b).any(|k| self.m.ind[k as usize] - b == bj as i32)
    }

    /// The value of cell (i, j), zero outside the stored blocks.
    fn value(&self, i: usize, j: usize) -> T {
        let (bi, bj, b) = (i / self.rb, j / self.cb, self.base);
        for k in self.m.ptr[bi] - b..self.m.ptr[bi + 1] - b {
            if self.m.ind[k as usize] - b == bj as i32 {
                return self.m.val[k as usize * self.rb * self.cb + self.at(i % self.rb, j % self.cb)];
            }
        }
        T::default()
    }

    /// The CSR matrix of every entry of the stored blocks, of index base `base`.
    fn csr(&self, base: Kind) -> Csr<T> {
        let (b, o) = (self.base, base as i32);
        let mut c = Csr { ptr: vec![o], ind: vec![], val: vec![] };
        for bi in 0..self.mb {
            for r in 0..self.rb {
                for k in self.m.ptr[bi] - b..self.m.ptr[bi + 1] - b {
                    let bj = (self.m.ind[k as usize] - b) as usize;
                    for cc in 0..self.cb {
                        c.ind.push((bj * self.cb + cc) as i32 + o);
                        c.val.push(self.m.val[k as usize * self.rb * self.cb + self.at(r, cc)]);
                    }
                }
                c.ptr.push(c.ind.len() as i32 + o);
            }
        }
        c
    }

    /// The general BSC matrix: the blocks column by column, each as stored, of index base `base`.
    fn bsc(&self, base: Kind) -> Csr<T> {
        let (b, o, size) = (self.base, base as i32, self.rb * self.cb);
        let mut c = Csr { ptr: vec![o], ind: vec![], val: vec![] };
        for bj in 0..self.nb {
            for bi in 0..self.mb {
                for k in self.m.ptr[bi] - b..self.m.ptr[bi + 1] - b {
                    if self.m.ind[k as usize] - b == bj as i32 {
                        c.ind.push(bi as i32 + o);
                        c.val.extend_from_slice(&self.m.val[k as usize * size..(k as usize + 1) * size]);
                    }
                }
            }
            c.ptr.push(c.ind.len() as i32 + o);
        }
        c
    }
}

/// A compressed matrix on the device.
struct DevCsr {
    ptr: Dev,
    ind: Dev,
    val: Dev,
}

impl DevCsr {
    fn of<T: Num>(c: &Csr<T>) -> Self {
        DevCsr { ptr: Dev::of(&c.ptr), ind: Dev::of(&c.ind), val: Dev::of(&c.val) }
    }

    /// Room for `lines` lines and `nnz` entries of `T`.
    fn zeroed<T: Num>(lines: usize, nnz: usize) -> Self {
        Self::blocks::<T>(lines, nnz, 1)
    }

    /// Room for `lines` lines of `nnz` blocks of `size` values of `T`.
    fn blocks<T: Num>(lines: usize, nnz: usize, size: usize) -> Self {
        DevCsr { ptr: Dev::zeroed::<i32>(lines + 1), ind: Dev::zeroed::<i32>(nnz), val: Dev::zeroed::<T>(nnz * size) }
    }

    /// The matrix of `lines` lines and `nnz` entries.
    fn get<T: Num>(&self, lines: usize, nnz: usize) -> Csr<T> {
        self.get_blocks(lines, nnz, 1)
    }

    /// The matrix of `lines` lines and `nnz` blocks of `size` values.
    fn get_blocks<T: Num>(&self, lines: usize, nnz: usize, size: usize) -> Csr<T> {
        Csr { ptr: self.ptr.get(lines + 1), ind: self.ind.get(nnz), val: self.val.get(nnz * size) }
    }
}

#[test]
fn csr2coo_and_coo2csr_round_trip() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    let a = dense::<f32>(M, N, LD, 1);
    for base in BASES {
        let c = compress(&a, M, N, LD, base, false);
        let nnz = c.nnz();
        let rows: Vec<i32> =
            (0..M).flat_map(|i| std::iter::repeat_n(i as i32 + base as i32, c.counts()[i] as usize)).collect();
        let (ptr, coo, back) = (Dev::of(&c.ptr), Dev::zeroed::<i32>(nnz), Dev::zeroed::<i32>(M + 1));
        ok!(hipsparseXcsr2coo(h, ptr.p(), nnz as I, M as I, coo.p(), base));
        assert_eq!(coo.get::<i32>(nnz), rows, "csr2coo, base {base}");
        ok!(hipsparseXcoo2csr(h, coo.p(), nnz as I, M as I, back.p(), base));
        assert_eq!(back.get::<i32>(M + 1), c.ptr, "coo2csr, base {base}");
    }
}

type Csr2Csc<T> = unsafe extern "C" fn(H, I, I, I, *const T, CI, CI, *mut T, MI, MI, Kind, Kind) -> St;

/// `csr2csc` and `Csr2cscEx2` (each algorithm) in both actions and index bases.
fn check_csr2csc<T: Num>(h: H, csr2csc: Csr2Csc<T>) {
    let a = dense::<T>(M, N, LD, 2);
    for base in BASES {
        let (csr, csc) = (compress(&a, M, N, LD, base, false), compress(&a, M, N, LD, base, true));
        let nnz = csr.nnz();
        let x = DevCsr::of(&csr);
        for action in [HIPSPARSE_ACTION_NUMERIC, HIPSPARSE_ACTION_SYMBOLIC] {
            let check = |y: &DevCsr, what: &str| {
                let got = y.get::<T>(N, nnz);
                assert_eq!((&got.ptr, &got.ind), (&csc.ptr, &csc.ind), "{what}, base {base}, action {action}");
                if action == HIPSPARSE_ACTION_NUMERIC {
                    assert_eq!(got.val, csc.val, "{what} values, base {base}");
                }
            };
            let y = DevCsr::zeroed::<T>(N, nnz);
            ok!(csr2csc(
                h,
                M as I,
                N as I,
                nnz as I,
                x.val.p(),
                x.ptr.p(),
                x.ind.p(),
                y.val.p(),
                y.ind.p(),
                y.ptr.p(),
                action,
                base
            ));
            check(&y, "csr2csc");
            for alg in [HIPSPARSE_CSR2CSC_ALG_DEFAULT, HIPSPARSE_CSR2CSC_ALG1, HIPSPARSE_CSR2CSC_ALG2] {
                let y = DevCsr::zeroed::<T>(N, nnz);
                let mut size = usize::MAX;
                ok!(hipsparseCsr2cscEx2_bufferSize(
                    h,
                    M as I,
                    N as I,
                    nnz as I,
                    x.val.p(),
                    x.ptr.p(),
                    x.ind.p(),
                    y.val.p(),
                    y.ptr.p(),
                    y.ind.p(),
                    T::DATA,
                    action,
                    base,
                    alg,
                    &mut size
                ));
                assert!(size < 1 << 30, "Csr2cscEx2_bufferSize {size}");
                let buf = Dev::bytes(size);
                ok!(hipsparseCsr2cscEx2(
                    h,
                    M as I,
                    N as I,
                    nnz as I,
                    x.val.p(),
                    x.ptr.p(),
                    x.ind.p(),
                    y.val.p(),
                    y.ptr.p(),
                    y.ind.p(),
                    T::DATA,
                    action,
                    base,
                    alg,
                    buf.p()
                ));
                check(&y, &format!("Csr2cscEx2 alg {alg}"));
            }
        }
    }
}

#[test]
fn csr2csc_and_csr2csc_ex2_transpose_the_structure() {
    let Some(hd) = setup() else { return };
    check_csr2csc::<f32>(hd.0, hipsparseScsr2csc);
    check_csr2csc::<f64>(hd.0, hipsparseDcsr2csc);
    check_csr2csc::<hipComplex>(hd.0, hipsparseCcsr2csc);
    check_csr2csc::<hipDoubleComplex>(hd.0, hipsparseZcsr2csc);
}

type Nnz<T> = unsafe extern "C" fn(H, Kind, I, I, MD, *const T, I, MI, MI) -> St;
type Dense2Sparse<T> = unsafe extern "C" fn(H, I, I, MD, *const T, I, CI, *mut T, MI, MI) -> St;
type Sparse2Dense<T> = unsafe extern "C" fn(H, I, I, MD, *const T, CI, CI, *mut T, I) -> St;

/// `nnz` by rows and columns, dense to CSR and CSC and back, with a leading dimension above the rows.
fn check_dense<T: Num>(
    h: H,
    nnz: Nnz<T>,
    dense2csr: Dense2Sparse<T>,
    dense2csc: Dense2Sparse<T>,
    csr2dense: Sparse2Dense<T>,
    csc2dense: Sparse2Dense<T>,
) {
    let a = dense::<T>(M, N, LD, 3);
    let da = Dev::of(&a);
    for base in BASES {
        let d = Descr::new(base);
        for device in [false, true] {
            for (dir, by_col) in [(HIPSPARSE_DIRECTION_ROW, false), (HIPSPARSE_DIRECTION_COLUMN, true)] {
                let want = compress(&a, M, N, LD, base, by_col);
                let lines = if by_col { N } else { M };
                let per = Dev::zeroed::<i32>(lines);
                let t = total(h, device, "nnz", |p| unsafe {
                    nnz(h, dir, M as I, N as I, d.0, da.p(), LD as I, per.p(), p)
                });
                assert_eq!(t, want.nnz() as I, "nnz total, dir {dir}, device mode {device}");
                assert_eq!(per.get::<i32>(lines), want.counts(), "nnz per line, dir {dir}");
                let y = DevCsr::zeroed::<T>(lines, want.nnz());
                // CSR functions take the row offsets then the column indices, CSC ones the row indices then the
                // column offsets.
                let (first, second) = if by_col { (y.ind.p(), y.ptr.p()) } else { (y.ptr.p(), y.ind.p()) };
                let to_sparse = if by_col { dense2csc } else { dense2csr };
                ok!(to_sparse(h, M as I, N as I, d.0, da.p(), LD as I, per.p(), y.val.p(), first, second));
                assert_eq!(y.get::<T>(lines, want.nnz()), want, "dense to sparse, by columns {by_col}, base {base}");
                // Back: the padding rows keep what they held.
                let fill = T::of(99.0, -99.0);
                let out = Dev::of(&[fill; LD * N]);
                let to_dense = if by_col { csc2dense } else { csr2dense };
                ok!(to_dense(h, M as I, N as I, d.0, y.val.p(), first, second, out.p(), LD as I));
                let got = out.get::<T>(LD * N);
                for j in 0..N {
                    for i in 0..LD {
                        let w = if i < M { a[i + j * LD] } else { fill };
                        assert_eq!(got[i + j * LD], w, "sparse to dense ({i}, {j}), by columns {by_col}");
                    }
                }
            }
        }
    }
}

#[test]
fn dense_to_csr_and_csc_and_back() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    check_dense::<f32>(
        h,
        hipsparseSnnz,
        hipsparseSdense2csr,
        hipsparseSdense2csc,
        hipsparseScsr2dense,
        hipsparseScsc2dense,
    );
    check_dense::<f64>(
        h,
        hipsparseDnnz,
        hipsparseDdense2csr,
        hipsparseDdense2csc,
        hipsparseDcsr2dense,
        hipsparseDcsc2dense,
    );
    check_dense::<hipComplex>(
        h,
        hipsparseCnnz,
        hipsparseCdense2csr,
        hipsparseCdense2csc,
        hipsparseCcsr2dense,
        hipsparseCcsc2dense,
    );
    check_dense::<hipDoubleComplex>(
        h,
        hipsparseZnnz,
        hipsparseZdense2csr,
        hipsparseZdense2csc,
        hipsparseZcsr2dense,
        hipsparseZcsc2dense,
    );
}

type NnzCompress<T> = unsafe extern "C" fn(H, I, MD, *const T, CI, MI, MI, T) -> St;
type CsrCompress<T> = unsafe extern "C" fn(H, I, I, MD, *const T, CI, CI, I, CI, *mut T, MI, MI, T) -> St;

/// `nnz_compress` and `csr2csr_compress` dropping the entries of magnitude at most a tolerance, of a matrix of
/// magnitudes (`positive`) or signed values.
fn check_compress<T: Num>(h: H, nnz_compress: NnzCompress<T>, csr2csr_compress: CsrCompress<T>, positive: bool) {
    let mut a = dense::<T>(M, N, LD, 4);
    if positive {
        a.iter_mut().for_each(|x| *x = T::of(x.mag(), 0.0));
    }
    // Between the magnitudes of the 5th and 6th nonzeros.
    let tol = T::of(5.5 / 8.0, 5.5 / 16.0).mag();
    for base in BASES {
        let d = Descr::new(base);
        let (x, want) =
            (compress(&a, M, N, LD, base, false), compress_if(&a, M, N, LD, base, false, |v| v.mag() > tol));
        assert!(want.nnz() > 0 && want.nnz() < x.nnz());
        let dx = DevCsr::of(&x);
        for device in [false, true] {
            let per = Dev::zeroed::<i32>(M);
            let t = total(h, device, "nnz_compress", |p| unsafe {
                nnz_compress(h, M as I, d.0, dx.val.p(), dx.ptr.p(), per.p(), p, T::of(tol, 0.0))
            });
            assert_eq!(t, want.nnz() as I, "nnz_compress total, base {base}, device mode {device}");
            assert_eq!(per.get::<i32>(M), want.counts(), "nnz_compress per row");
            let y = DevCsr::zeroed::<T>(M, want.nnz());
            ok!(csr2csr_compress(
                h,
                M as I,
                N as I,
                d.0,
                dx.val.p(),
                dx.ind.p(),
                dx.ptr.p(),
                x.nnz() as I,
                per.p(),
                y.val.p(),
                y.ind.p(),
                y.ptr.p(),
                T::of(tol, 0.0)
            ));
            assert_eq!(y.get::<T>(M, want.nnz()), want, "csr2csr_compress, base {base}");
        }
    }
}

#[test]
fn nnz_compress_and_csr2csr_compress_drop_small_entries() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    // rocSPARSE keeps the entries of magnitude above the tolerance (csr2csr_compress_device.h): negative ones too.
    check_compress::<f32>(h, hipsparseSnnz_compress, hipsparseScsr2csr_compress, false);
    check_compress::<f64>(h, hipsparseDnnz_compress, hipsparseDcsr2csr_compress, false);
    check_compress::<hipComplex>(h, hipsparseCnnz_compress, hipsparseCcsr2csr_compress, false);
    check_compress::<hipDoubleComplex>(h, hipsparseZnnz_compress, hipsparseZcsr2csr_compress, false);
}

type BlockConvert<T> = unsafe extern "C" fn(H, Kind, I, I, MD, *const T, CI, CI, I, MD, *mut T, MI, MI) -> St;

/// `csr2bsr` (with `Xcsr2bsrNnz`) and `bsr2csr`, of rows and columns not multiples of the block size, in both
/// block orders, index bases (also different ones for the two matrices) and pointer modes.
fn check_bsr<T: Num>(h: H, csr2bsr: BlockConvert<T>, bsr2csr: BlockConvert<T>) {
    let a = dense::<T>(M, N, LD, 5);
    let bd = 3;
    let (mb, nb) = (M.div_ceil(bd), N.div_ceil(bd));
    for (base, dir, device) in
        BASES.into_iter().flat_map(|b| DIRS.into_iter().flat_map(move |d| [(b, d, false), (b, d, true)]))
    {
        // The BSR matrix's base differs from the CSR one's in device mode.
        let bsr_base = if device { 1 - base } else { base };
        let (da, dc) = (Descr::new(base), Descr::new(bsr_base));
        let x = compress(&a, M, N, LD, base, false);
        let at = |i: usize, j: usize| a[i + j * LD];
        let want = Bsr::of(M, N, bd, bd, dir == HIPSPARSE_DIRECTION_ROW, bsr_base, at, |i, j| at(i, j) != T::default());
        let nnzb = want.m.nnz();
        let dx = DevCsr::of(&x);
        let y = DevCsr::blocks::<T>(mb, nnzb, bd * bd);
        let t = total(h, device, "Xcsr2bsrNnz", |p| unsafe {
            hipsparseXcsr2bsrNnz(h, dir, M as I, N as I, da.0, dx.ptr.p(), dx.ind.p(), bd as I, dc.0, y.ptr.p(), p)
        });
        assert_eq!(t, nnzb as I, "Xcsr2bsrNnz, dir {dir}, base {base}, device mode {device}");
        ok!(csr2bsr(
            h,
            dir,
            M as I,
            N as I,
            da.0,
            dx.val.p(),
            dx.ptr.p(),
            dx.ind.p(),
            bd as I,
            dc.0,
            y.val.p(),
            y.ptr.p(),
            y.ind.p()
        ));
        assert_eq!(y.get_blocks::<T>(mb, nnzb, bd * bd), want.m, "csr2bsr, dir {dir}, base {base}");
        let back = want.csr(base);
        let z = DevCsr::zeroed::<T>(mb * bd, back.nnz());
        ok!(bsr2csr(
            h,
            dir,
            mb as I,
            nb as I,
            dc.0,
            y.val.p(),
            y.ptr.p(),
            y.ind.p(),
            bd as I,
            da.0,
            z.val.p(),
            z.ptr.p(),
            z.ind.p()
        ));
        assert_eq!(z.get::<T>(mb * bd, back.nnz()), back, "bsr2csr, dir {dir}, base {base}");
    }
}

#[test]
fn csr2bsr_and_bsr2csr_match_blocks_built_on_the_cpu() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    check_bsr::<f32>(h, hipsparseScsr2bsr, hipsparseSbsr2csr);
    check_bsr::<f64>(h, hipsparseDcsr2bsr, hipsparseDbsr2csr);
    check_bsr::<hipComplex>(h, hipsparseCcsr2bsr, hipsparseCbsr2csr);
    check_bsr::<hipDoubleComplex>(h, hipsparseZcsr2bsr, hipsparseZbsr2csr);
}

/// The typed general BSR functions of one precision.
#[allow(clippy::type_complexity)]
struct Gebsr<T> {
    csr2gebsr_buffer_size: unsafe extern "C" fn(H, Kind, I, I, MD, *const T, CI, CI, I, I, *mut usize) -> St,
    csr2gebsr: unsafe extern "C" fn(H, Kind, I, I, MD, *const T, CI, CI, MD, *mut T, MI, MI, I, I, *mut c_void) -> St,
    gebsr2csr: unsafe extern "C" fn(H, Kind, I, I, MD, *const T, CI, CI, I, I, MD, *mut T, MI, MI) -> St,
    gebsr2gebsc_buffer_size: unsafe extern "C" fn(H, I, I, I, *const T, CI, CI, I, I, *mut usize) -> St,
    gebsr2gebsc:
        unsafe extern "C" fn(H, I, I, I, *const T, CI, CI, I, I, *mut T, MI, MI, Kind, Kind, *mut c_void) -> St,
    gebsr2gebsr_buffer_size: unsafe extern "C" fn(H, Kind, I, I, I, MD, *const T, CI, CI, I, I, I, I, MI) -> St,
    gebsr2gebsr:
        unsafe extern "C" fn(H, Kind, I, I, I, MD, *const T, CI, CI, I, I, MD, *mut T, MI, MI, I, I, *mut c_void) -> St,
}

/// CSR to 2 x 3 general BSR (`Xcsr2gebsrNnz`, `csr2gebsr`) and back (`gebsr2csr`), to GEBSC (`gebsr2gebsc`) and to
/// 3 x 2 blocks (`Xgebsr2gebsrNnz`, `gebsr2gebsr`), with their buffer sizes.
fn check_gebsr<T: Num>(h: H, f: Gebsr<T>) {
    let a = dense::<T>(M, N, LD, 6);
    let (rb, cb) = (2, 3);
    let (mb, nb) = (M.div_ceil(rb), N.div_ceil(cb));
    let (rc, cc) = (3, 2);
    let (mc, nc) = ((mb * rb).div_ceil(rc), (nb * cb).div_ceil(cc));
    for (base, dir, device) in
        BASES.into_iter().flat_map(|b| DIRS.into_iter().flat_map(move |d| [(b, d, false), (b, d, true)]))
    {
        let row_major = dir == HIPSPARSE_DIRECTION_ROW;
        let other = 1 - base;
        let (da, db) = (Descr::new(base), Descr::new(other));
        let x = compress(&a, M, N, LD, base, false);
        let dx = DevCsr::of(&x);
        let at = |i: usize, j: usize| a[i + j * LD];
        let want = Bsr::of(M, N, rb, cb, row_major, other, at, |i, j| at(i, j) != T::default());
        let nnzb = want.m.nnz();
        let what = format!("dir {dir}, base {base}, device mode {device}");

        let mut size = usize::MAX;
        ok!((f.csr2gebsr_buffer_size)(
            h,
            dir,
            M as I,
            N as I,
            da.0,
            dx.val.p(),
            dx.ptr.p(),
            dx.ind.p(),
            rb as I,
            cb as I,
            &mut size
        ));
        assert!(size < 1 << 30, "csr2gebsr_bufferSize {size}");
        let buf = Dev::bytes(size);
        let y = DevCsr::blocks::<T>(mb, nnzb, rb * cb);
        let t = total(h, device, "Xcsr2gebsrNnz", |p| unsafe {
            hipsparseXcsr2gebsrNnz(
                h,
                dir,
                M as I,
                N as I,
                da.0,
                dx.ptr.p(),
                dx.ind.p(),
                db.0,
                y.ptr.p(),
                rb as I,
                cb as I,
                p,
                buf.p(),
            )
        });
        assert_eq!(t, nnzb as I, "Xcsr2gebsrNnz, {what}");
        ok!((f.csr2gebsr)(
            h,
            dir,
            M as I,
            N as I,
            da.0,
            dx.val.p(),
            dx.ptr.p(),
            dx.ind.p(),
            db.0,
            y.val.p(),
            y.ptr.p(),
            y.ind.p(),
            rb as I,
            cb as I,
            buf.p()
        ));
        assert_eq!(y.get_blocks::<T>(mb, nnzb, rb * cb), want.m, "csr2gebsr, {what}");

        let back = want.csr(base);
        let z = DevCsr::zeroed::<T>(mb * rb, back.nnz());
        ok!((f.gebsr2csr)(
            h,
            dir,
            mb as I,
            nb as I,
            db.0,
            y.val.p(),
            y.ptr.p(),
            y.ind.p(),
            rb as I,
            cb as I,
            da.0,
            z.val.p(),
            z.ptr.p(),
            z.ind.p()
        ));
        assert_eq!(z.get::<T>(mb * rb, back.nnz()), back, "gebsr2csr, {what}");

        let mut size = usize::MAX;
        ok!((f.gebsr2gebsc_buffer_size)(
            h,
            mb as I,
            nb as I,
            nnzb as I,
            y.val.p(),
            y.ptr.p(),
            y.ind.p(),
            rb as I,
            cb as I,
            &mut size
        ));
        assert!(size < 1 << 30, "gebsr2gebsc_bufferSize {size}");
        let buf = Dev::bytes(size);
        let bsc = want.bsc(other);
        for action in [HIPSPARSE_ACTION_NUMERIC, HIPSPARSE_ACTION_SYMBOLIC] {
            let s = DevCsr::blocks::<T>(nb, nnzb, rb * cb);
            ok!((f.gebsr2gebsc)(
                h,
                mb as I,
                nb as I,
                nnzb as I,
                y.val.p(),
                y.ptr.p(),
                y.ind.p(),
                rb as I,
                cb as I,
                s.val.p(),
                s.ind.p(),
                s.ptr.p(),
                action,
                other,
                buf.p()
            ));
            let got = s.get_blocks::<T>(nb, nnzb, rb * cb);
            assert_eq!((&got.ptr, &got.ind), (&bsc.ptr, &bsc.ind), "gebsr2gebsc structure, action {action}, {what}");
            if action == HIPSPARSE_ACTION_NUMERIC {
                assert_eq!(got.val, bsc.val, "gebsr2gebsc values, {what}");
            }
        }

        // 3 x 2 blocks: those meeting a stored 2 x 3 block, of the 8 x 9 matrix the 2 x 3 blocks cover.
        let wc = Bsr::of(mb * rb, nb * cb, rc, cc, row_major, base, |i, j| want.value(i, j), |i, j| want.stored(i, j));
        assert_eq!((wc.mb, wc.nb), (mc, nc));
        let mut isize = -1;
        ok!((f.gebsr2gebsr_buffer_size)(
            h,
            dir,
            mb as I,
            nb as I,
            nnzb as I,
            db.0,
            y.val.p(),
            y.ptr.p(),
            y.ind.p(),
            rb as I,
            cb as I,
            rc as I,
            cc as I,
            &mut isize
        ));
        assert!((0..1 << 30).contains(&isize), "gebsr2gebsr_bufferSize {isize}");
        let buf = Dev::bytes(isize as usize);
        let w = DevCsr::blocks::<T>(mc, wc.m.nnz(), rc * cc);
        let t = total(h, device, "Xgebsr2gebsrNnz", |p| unsafe {
            hipsparseXgebsr2gebsrNnz(
                h,
                dir,
                mb as I,
                nb as I,
                nnzb as I,
                db.0,
                y.ptr.p(),
                y.ind.p(),
                rb as I,
                cb as I,
                da.0,
                w.ptr.p(),
                rc as I,
                cc as I,
                p,
                buf.p(),
            )
        });
        assert_eq!(t, wc.m.nnz() as I, "Xgebsr2gebsrNnz, {what}");
        ok!((f.gebsr2gebsr)(
            h,
            dir,
            mb as I,
            nb as I,
            nnzb as I,
            db.0,
            y.val.p(),
            y.ptr.p(),
            y.ind.p(),
            rb as I,
            cb as I,
            da.0,
            w.val.p(),
            w.ptr.p(),
            w.ind.p(),
            rc as I,
            cc as I,
            buf.p()
        ));
        assert_eq!(w.get_blocks::<T>(mc, wc.m.nnz(), rc * cc), wc.m, "gebsr2gebsr, {what}");
    }
}

#[test]
fn general_bsr_conversions_match_blocks_built_on_the_cpu() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    check_gebsr::<f32>(
        h,
        Gebsr {
            csr2gebsr_buffer_size: hipsparseScsr2gebsr_bufferSize,
            csr2gebsr: hipsparseScsr2gebsr,
            gebsr2csr: hipsparseSgebsr2csr,
            gebsr2gebsc_buffer_size: hipsparseSgebsr2gebsc_bufferSize,
            gebsr2gebsc: hipsparseSgebsr2gebsc,
            gebsr2gebsr_buffer_size: hipsparseSgebsr2gebsr_bufferSize,
            gebsr2gebsr: hipsparseSgebsr2gebsr,
        },
    );
    check_gebsr::<f64>(
        h,
        Gebsr {
            csr2gebsr_buffer_size: hipsparseDcsr2gebsr_bufferSize,
            csr2gebsr: hipsparseDcsr2gebsr,
            gebsr2csr: hipsparseDgebsr2csr,
            gebsr2gebsc_buffer_size: hipsparseDgebsr2gebsc_bufferSize,
            gebsr2gebsc: hipsparseDgebsr2gebsc,
            gebsr2gebsr_buffer_size: hipsparseDgebsr2gebsr_bufferSize,
            gebsr2gebsr: hipsparseDgebsr2gebsr,
        },
    );
    check_gebsr::<hipComplex>(
        h,
        Gebsr {
            csr2gebsr_buffer_size: hipsparseCcsr2gebsr_bufferSize,
            csr2gebsr: hipsparseCcsr2gebsr,
            gebsr2csr: hipsparseCgebsr2csr,
            gebsr2gebsc_buffer_size: hipsparseCgebsr2gebsc_bufferSize,
            gebsr2gebsc: hipsparseCgebsr2gebsc,
            gebsr2gebsr_buffer_size: hipsparseCgebsr2gebsr_bufferSize,
            gebsr2gebsr: hipsparseCgebsr2gebsr,
        },
    );
    check_gebsr::<hipDoubleComplex>(
        h,
        Gebsr {
            csr2gebsr_buffer_size: hipsparseZcsr2gebsr_bufferSize,
            csr2gebsr: hipsparseZcsr2gebsr,
            gebsr2csr: hipsparseZgebsr2csr,
            gebsr2gebsc_buffer_size: hipsparseZgebsr2gebsc_bufferSize,
            gebsr2gebsc: hipsparseZgebsr2gebsc,
            gebsr2gebsr_buffer_size: hipsparseZgebsr2gebsr_bufferSize,
            gebsr2gebsr: hipsparseZgebsr2gebsr,
        },
    );
}

type Csr2Hyb<T> = unsafe extern "C" fn(H, I, I, MD, *const T, CI, CI, hipsparseHybMat_t, I, Kind) -> St;
type Hyb2Csr<T> = unsafe extern "C" fn(H, MD, hipsparseHybMat_t, *mut T, MI, MI) -> St;

/// CSR to HYB and back, for each partition (automatic, the caller's ELL width below and above the longest row,
/// the longest row), one HYB matrix reused. rocSPARSE's HYB matrix keeps the indices of the CSR one, so hyb2csr takes
/// a descriptor of the same base (rocSPARSE's hyb2csr_device.h reads and writes them under one base).
fn check_hyb<T: Num>(h: H, csr2hyb: Csr2Hyb<T>, hyb2csr: Hyb2Csr<T>) {
    let a = dense::<T>(M, N, LD, 7);
    for base in BASES {
        let (da, db) = (Descr::new(base), Descr::new(base));
        let x = compress(&a, M, N, LD, base, false);
        let want = x.clone();
        let dx = DevCsr::of(&x);
        let mut hyb = null_mut();
        ok!(hipsparseCreateHybMat(&mut hyb));
        let longest = *x.counts().iter().max().unwrap();
        for (part, width) in [
            (HIPSPARSE_HYB_PARTITION_AUTO, 0),
            (HIPSPARSE_HYB_PARTITION_USER, 1),
            (HIPSPARSE_HYB_PARTITION_USER, longest + 1),
            (HIPSPARSE_HYB_PARTITION_MAX, 0),
        ] {
            let st = unsafe { csr2hyb(h, M as I, N as I, da.0, dx.val.p(), dx.ptr.p(), dx.ind.p(), hyb, width, part) };
            // rocSPARSE's ELL part is at most 2 (nnz - 1) / m + 1 wide (rocsparse_csr2hyb.cpp:166-245).
            let cap = 2 * (x.nnz() as I - 1) / M as I + 1;
            let ell = if part == HIPSPARSE_HYB_PARTITION_USER { width } else { longest };
            if part != HIPSPARSE_HYB_PARTITION_AUTO && ell > cap {
                assert_eq!(st, HIPSPARSE_STATUS_INVALID_VALUE, "partition {part}, width {width} above {cap}");
                continue;
            }
            assert_eq!(st, HIPSPARSE_STATUS_SUCCESS, "partition {part}, width {width}");
            let y = DevCsr::zeroed::<T>(M, x.nnz());
            ok!(hyb2csr(h, db.0, hyb, y.val.p(), y.ptr.p(), y.ind.p()));
            assert_eq!(y.get::<T>(M, x.nnz()), want, "hyb round trip, partition {part}, width {width}, base {base}");
        }
        // A negative width of the caller's, and a matrix other than general.
        let st = unsafe {
            csr2hyb(h, M as I, N as I, da.0, dx.val.p(), dx.ptr.p(), dx.ind.p(), hyb, -1, HIPSPARSE_HYB_PARTITION_USER)
        };
        assert_eq!(st, HIPSPARSE_STATUS_INVALID_VALUE);
        let tri = Descr::new(base);
        ok!(hipsparseSetMatType(tri.0, HIPSPARSE_MATRIX_TYPE_TRIANGULAR));
        let st = unsafe {
            csr2hyb(h, M as I, N as I, tri.0, dx.val.p(), dx.ptr.p(), dx.ind.p(), hyb, 0, HIPSPARSE_HYB_PARTITION_AUTO)
        };
        assert_eq!(st, HIPSPARSE_STATUS_NOT_SUPPORTED);
        ok!(hipsparseDestroyHybMat(hyb));
    }
}

#[test]
fn csr2hyb_and_hyb2csr_round_trip_in_every_partition() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    check_hyb::<f32>(h, hipsparseScsr2hyb, hipsparseShyb2csr);
    check_hyb::<f64>(h, hipsparseDcsr2hyb, hipsparseDhyb2csr);
    check_hyb::<hipComplex>(h, hipsparseCcsr2hyb, hipsparseChyb2csr);
    check_hyb::<hipDoubleComplex>(h, hipsparseZcsr2hyb, hipsparseZhyb2csr);
}

/// A permutation of 0..n, the same on every run.
fn shuffle(n: usize, seed: u32) -> Vec<usize> {
    let keys = xorshift(n, seed);
    let mut p: Vec<usize> = (0..n).collect();
    p.sort_by_key(|&i| keys[i]);
    p
}

/// The identity permutation of `n` on the device.
fn identity(h: H, n: usize) -> Dev {
    let p = Dev::zeroed::<i32>(n);
    ok!(hipsparseCreateIdentityPermutation(h, n as I, p.p()));
    assert_eq!(p.get::<i32>(n), (0..n as i32).collect::<Vec<_>>(), "CreateIdentityPermutation");
    p
}

#[test]
fn csrsort_cscsort_and_coosort_sort_indices_and_permutations() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    let a = dense::<f32>(M, N, LD, 8);
    // CSR and CSC: each line's indices reversed and rotated; sorting restores them.
    for (by_col, base) in [false, true].into_iter().flat_map(|c| BASES.map(|b| (c, b))) {
        let sorted = compress(&a, M, N, LD, base, by_col);
        let mut mixed = sorted.ind.clone();
        for w in sorted.ptr.windows(2) {
            let line = &mut mixed[(w[0] - base as i32) as usize..(w[1] - base as i32) as usize];
            line.reverse();
            line.rotate_left(line.len() / 3);
        }
        let nnz = sorted.nnz();
        let (m, n) = (M as I, N as I);
        let d = Descr::new(base);
        let (ptr, ind) = (Dev::of(&sorted.ptr), Dev::of(&mixed));
        let mut size = usize::MAX;
        if by_col {
            ok!(hipsparseXcscsort_bufferSizeExt(h, m, n, nnz as I, ptr.p(), ind.p(), &mut size));
        } else {
            ok!(hipsparseXcsrsort_bufferSizeExt(h, m, n, nnz as I, ptr.p(), ind.p(), &mut size));
        }
        assert!(size < 1 << 30, "sort buffer size {size}");
        let (buf, perm) = (Dev::bytes(size), identity(h, nnz));
        if by_col {
            ok!(hipsparseXcscsort(h, m, n, nnz as I, d.0, ptr.p(), ind.p(), perm.p(), buf.p()));
        } else {
            ok!(hipsparseXcsrsort(h, m, n, nnz as I, d.0, ptr.p(), ind.p(), perm.p(), buf.p()));
        }
        assert_eq!(ind.get::<i32>(nnz), sorted.ind, "sorted indices, by columns {by_col}, base {base}");
        let perm = perm.get::<i32>(nnz);
        for (k, &p) in perm.iter().enumerate() {
            assert_eq!(mixed[p as usize], sorted.ind[k], "permutation at {k}, by columns {by_col}, base {base}");
        }
    }
    // COO: the entries shuffled, sorted by row then column, and by column then row.
    let c = compress(&a, M, N, LD, HIPSPARSE_INDEX_BASE_ZERO, false);
    let nnz = c.nnz();
    let pairs: Vec<(i32, i32)> = (0..M)
        .flat_map(|i| (c.ptr[i]..c.ptr[i + 1]).map(move |k| (i as i32, k)))
        .map(|(i, k)| (i, c.ind[k as usize]))
        .collect();
    let mixed: Vec<(i32, i32)> = shuffle(nnz, 9).into_iter().map(|k| pairs[k]).collect();
    for by_row in [true, false] {
        let (rows, cols) = (
            Dev::of(&mixed.iter().map(|p| p.0).collect::<Vec<_>>()),
            Dev::of(&mixed.iter().map(|p| p.1).collect::<Vec<_>>()),
        );
        let mut size = usize::MAX;
        ok!(hipsparseXcoosort_bufferSizeExt(h, M as I, N as I, nnz as I, rows.p(), cols.p(), &mut size));
        assert!(size < 1 << 30, "coosort buffer size {size}");
        let (buf, perm) = (Dev::bytes(size), identity(h, nnz));
        if by_row {
            ok!(hipsparseXcoosortByRow(h, M as I, N as I, nnz as I, rows.p(), cols.p(), perm.p(), buf.p()));
        } else {
            ok!(hipsparseXcoosortByColumn(h, M as I, N as I, nnz as I, rows.p(), cols.p(), perm.p(), buf.p()));
        }
        let got: Vec<(i32, i32)> = rows.get::<i32>(nnz).into_iter().zip(cols.get::<i32>(nnz)).collect();
        let mut want = mixed.clone();
        if by_row {
            want.sort();
        } else {
            want.sort_by_key(|&(i, j)| (j, i));
        }
        assert_eq!(got, want, "coosort, by rows {by_row}");
        for (k, &p) in perm.get::<i32>(nnz).iter().enumerate() {
            assert_eq!(mixed[p as usize], got[k], "coosort permutation at {k}, by rows {by_row}");
        }
    }
}

/// The threshold pruning by `percentage` keeps the entries above: the magnitude at position ceil(count *
/// percentage / 100) - 1 of the `count` magnitudes sorted.
fn percentile(mut mags: Vec<f64>, percentage: f64) -> f64 {
    mags.sort_by(f64::total_cmp);
    let count = mags.len() as f64;
    let pos = count * percentage / 100.0;
    assert!(pos.fract() > 0.01 && pos.fract() < 0.99, "position {pos} too close to an integer");
    mags[(pos.ceil() as usize).saturating_sub(1).min(mags.len() - 1)]
}

/// The typed dense pruning functions of one precision.
#[allow(clippy::type_complexity)]
struct PruneDense<T> {
    buffer_size: unsafe extern "C" fn(H, I, I, *const T, I, *const T, MD, *const T, CI, CI, *mut usize) -> St,
    buffer_size_ext: unsafe extern "C" fn(H, I, I, *const T, I, *const T, MD, *const T, CI, CI, *mut usize) -> St,
    nnz: unsafe extern "C" fn(H, I, I, *const T, I, *const T, MD, MI, MI, *mut c_void) -> St,
    prune: unsafe extern "C" fn(H, I, I, *const T, I, *const T, MD, *mut T, CI, MI, *mut c_void) -> St,
    pct_buffer_size: unsafe extern "C" fn(H, I, I, *const T, I, T, MD, *const T, CI, CI, pruneInfo_t, *mut usize) -> St,
    pct_buffer_size_ext:
        unsafe extern "C" fn(H, I, I, *const T, I, T, MD, *const T, CI, CI, pruneInfo_t, *mut usize) -> St,
    pct_nnz: unsafe extern "C" fn(H, I, I, *const T, I, T, MD, MI, MI, pruneInfo_t, *mut c_void) -> St,
    pct_prune: unsafe extern "C" fn(H, I, I, *const T, I, T, MD, *mut T, CI, MI, pruneInfo_t, *mut c_void) -> St,
}

/// The nonzero count a prune `Nnz` call writes, with `call` given the count's pointer (host or device, as the
/// pointer mode the caller set).
fn count(device: bool, what: &str, call: impl FnOnce(MI) -> St) -> I {
    let (d, mut v) = (Dev::zeroed::<I>(1), -1);
    let p = if device { d.p() } else { &mut v as MI };
    assert_eq!(call(p), HIPSPARSE_STATUS_SUCCESS, "{what}");
    if device { d.get::<I>(1)[0] } else { v }
}

/// Dense to CSR keeping the entries above a threshold (host or device, as the pointer mode) and above a percentile.
fn check_prune_dense<T: Num>(h: H, f: PruneDense<T>) {
    let a = dense::<T>(M, N, LD, 10);
    let da = Dev::of(&a);
    let (m, n, ld) = (M as I, N as I, LD as I);
    for (base, device) in BASES.into_iter().flat_map(|b| [(b, false), (b, true)]) {
        let d = Descr::new(base);
        let what = format!("base {base}, device mode {device}");
        mode(h, device);
        let t = T::of(6.5 / 8.0, 0.0);
        let dt = Dev::of(&[t]);
        let tp: *const T = if device { dt.p() } else { &t };
        let want = compress_if(&a, M, N, LD, base, false, |x| x.mag() > t.mag());
        let y = DevCsr::zeroed::<T>(M, want.nnz());
        let (mut s1, mut s2) = (usize::MAX, usize::MAX);
        ok!((f.buffer_size)(h, m, n, da.p(), ld, tp, d.0, null(), y.ptr.p(), null(), &mut s1));
        ok!((f.buffer_size_ext)(h, m, n, da.p(), ld, tp, d.0, null(), y.ptr.p(), null(), &mut s2));
        assert!(s1 < 1 << 30 && s2 < 1 << 30, "pruneDense2csr buffer sizes {s1} {s2}");
        let buf = Dev::bytes(s1.max(s2));
        let c = count(device, "pruneDense2csrNnz", |p| unsafe {
            (f.nnz)(h, m, n, da.p(), ld, tp, d.0, y.ptr.p(), p, buf.p())
        });
        assert_eq!(c, want.nnz() as I, "pruneDense2csrNnz, {what}");
        ok!((f.prune)(h, m, n, da.p(), ld, tp, d.0, y.val.p(), y.ptr.p(), y.ind.p(), buf.p()));
        assert_eq!(y.get::<T>(M, want.nnz()), want, "pruneDense2csr, {what}");

        for pct in [33.0, 71.0] {
            let mags = (0..N).flat_map(|j| (0..M).map(move |i| (i, j))).map(|(i, j)| a[i + j * LD].mag()).collect();
            let thr = percentile(mags, pct);
            let want = compress_if(&a, M, N, LD, base, false, |x| x.mag() > thr);
            let p = T::of(pct, 0.0);
            let mut info = null_mut();
            ok!(hipsparseCreatePruneInfo(&mut info));
            let y = DevCsr::zeroed::<T>(M, want.nnz());
            let (mut s1, mut s2) = (usize::MAX, usize::MAX);
            ok!((f.pct_buffer_size)(h, m, n, da.p(), ld, p, d.0, null(), y.ptr.p(), null(), info, &mut s1));
            ok!((f.pct_buffer_size_ext)(h, m, n, da.p(), ld, p, d.0, null(), y.ptr.p(), null(), info, &mut s2));
            assert!(s1 < 1 << 30 && s2 < 1 << 30, "pruneDense2csrByPercentage buffer sizes {s1} {s2}");
            let buf = Dev::bytes(s1.max(s2));
            let c = count(device, "pruneDense2csrNnzByPercentage", |q| unsafe {
                (f.pct_nnz)(h, m, n, da.p(), ld, p, d.0, y.ptr.p(), q, info, buf.p())
            });
            assert_eq!(c, want.nnz() as I, "pruneDense2csrNnzByPercentage {pct}, {what}");
            ok!((f.pct_prune)(h, m, n, da.p(), ld, p, d.0, y.val.p(), y.ptr.p(), y.ind.p(), info, buf.p()));
            assert_eq!(y.get::<T>(M, want.nnz()), want, "pruneDense2csrByPercentage {pct}, {what}");
            ok!(hipsparseDestroyPruneInfo(info));
        }
        mode(h, false);
    }
}

#[test]
fn prune_dense2csr_by_threshold_and_percentage() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    check_prune_dense::<f32>(
        h,
        PruneDense {
            buffer_size: hipsparseSpruneDense2csr_bufferSize,
            buffer_size_ext: hipsparseSpruneDense2csr_bufferSizeExt,
            nnz: hipsparseSpruneDense2csrNnz,
            prune: hipsparseSpruneDense2csr,
            pct_buffer_size: hipsparseSpruneDense2csrByPercentage_bufferSize,
            pct_buffer_size_ext: hipsparseSpruneDense2csrByPercentage_bufferSizeExt,
            pct_nnz: hipsparseSpruneDense2csrNnzByPercentage,
            pct_prune: hipsparseSpruneDense2csrByPercentage,
        },
    );
    check_prune_dense::<f64>(
        h,
        PruneDense {
            buffer_size: hipsparseDpruneDense2csr_bufferSize,
            buffer_size_ext: hipsparseDpruneDense2csr_bufferSizeExt,
            nnz: hipsparseDpruneDense2csrNnz,
            prune: hipsparseDpruneDense2csr,
            pct_buffer_size: hipsparseDpruneDense2csrByPercentage_bufferSize,
            pct_buffer_size_ext: hipsparseDpruneDense2csrByPercentage_bufferSizeExt,
            pct_nnz: hipsparseDpruneDense2csrNnzByPercentage,
            pct_prune: hipsparseDpruneDense2csrByPercentage,
        },
    );
}

/// The typed CSR pruning functions of one precision.
#[allow(clippy::type_complexity)]
struct PruneCsr<T> {
    buffer_size:
        unsafe extern "C" fn(H, I, I, I, MD, *const T, CI, CI, *const T, MD, *const T, CI, CI, *mut usize) -> St,
    buffer_size_ext:
        unsafe extern "C" fn(H, I, I, I, MD, *const T, CI, CI, *const T, MD, *const T, CI, CI, *mut usize) -> St,
    nnz: unsafe extern "C" fn(H, I, I, I, MD, *const T, CI, CI, *const T, MD, MI, MI, *mut c_void) -> St,
    prune: unsafe extern "C" fn(H, I, I, I, MD, *const T, CI, CI, *const T, MD, *mut T, CI, MI, *mut c_void) -> St,
    pct_buffer_size:
        unsafe extern "C" fn(H, I, I, I, MD, *const T, CI, CI, T, MD, *const T, CI, CI, pruneInfo_t, *mut usize) -> St,
    pct_buffer_size_ext:
        unsafe extern "C" fn(H, I, I, I, MD, *const T, CI, CI, T, MD, *const T, CI, CI, pruneInfo_t, *mut usize) -> St,
    pct_nnz: unsafe extern "C" fn(H, I, I, I, MD, *const T, CI, CI, T, MD, MI, MI, pruneInfo_t, *mut c_void) -> St,
    pct_prune:
        unsafe extern "C" fn(H, I, I, I, MD, *const T, CI, CI, T, MD, *mut T, CI, MI, pruneInfo_t, *mut c_void) -> St,
}

/// CSR to CSR keeping the entries above a threshold (host or device, as the pointer mode) and above a percentile,
/// with the two matrices of each pair of index bases.
fn check_prune_csr<T: Num>(h: H, f: PruneCsr<T>) {
    let a = dense::<T>(M, N, LD, 11);
    let (m, n) = (M as I, N as I);
    for (base, other, device) in
        BASES.into_iter().flat_map(|b| BASES.into_iter().flat_map(move |o| [(b, o, false), (b, o, true)]))
    {
        let (da, dc) = (Descr::new(base), Descr::new(other));
        let x = compress(&a, M, N, LD, base, false);
        let nnz = x.nnz() as I;
        let dx = DevCsr::of(&x);
        let what = format!("bases {base} to {other}, device mode {device}");
        mode(h, device);
        let t = T::of(6.5 / 8.0, 0.0);
        let dt = Dev::of(&[t]);
        let tp: *const T = if device { dt.p() } else { &t };
        let want = compress_if(&a, M, N, LD, other, false, |v| v.mag() > t.mag());
        let y = DevCsr::zeroed::<T>(M, want.nnz());
        let (xv, xp, xi) = (dx.val.p(), dx.ptr.p(), dx.ind.p());
        let (mut s1, mut s2) = (usize::MAX, usize::MAX);
        ok!((f.buffer_size)(h, m, n, nnz, da.0, xv, xp, xi, tp, dc.0, null(), y.ptr.p(), null(), &mut s1));
        ok!((f.buffer_size_ext)(h, m, n, nnz, da.0, xv, xp, xi, tp, dc.0, null(), y.ptr.p(), null(), &mut s2));
        assert!(s1 < 1 << 30 && s2 < 1 << 30, "pruneCsr2csr buffer sizes {s1} {s2}");
        let buf = Dev::bytes(s1.max(s2));
        let c = count(device, "pruneCsr2csrNnz", |p| unsafe {
            (f.nnz)(h, m, n, nnz, da.0, xv, xp, xi, tp, dc.0, y.ptr.p(), p, buf.p())
        });
        assert_eq!(c, want.nnz() as I, "pruneCsr2csrNnz, {what}");
        ok!((f.prune)(h, m, n, nnz, da.0, xv, xp, xi, tp, dc.0, y.val.p(), y.ptr.p(), y.ind.p(), buf.p()));
        assert_eq!(y.get::<T>(M, want.nnz()), want, "pruneCsr2csr, {what}");

        for pct in [33.0, 71.0] {
            let thr = percentile(x.val.iter().map(|v| v.mag()).collect(), pct);
            let want = compress_if(&a, M, N, LD, other, false, |v| v.mag() > thr);
            let p = T::of(pct, 0.0);
            let mut info = null_mut();
            ok!(hipsparseCreatePruneInfo(&mut info));
            let y = DevCsr::zeroed::<T>(M, want.nnz());
            let (mut s1, mut s2) = (usize::MAX, usize::MAX);
            ok!((f.pct_buffer_size)(h, m, n, nnz, da.0, xv, xp, xi, p, dc.0, null(), y.ptr.p(), null(), info, &mut s1));
            ok!((f.pct_buffer_size_ext)(
                h,
                m,
                n,
                nnz,
                da.0,
                xv,
                xp,
                xi,
                p,
                dc.0,
                null(),
                y.ptr.p(),
                null(),
                info,
                &mut s2
            ));
            assert!(s1 < 1 << 30 && s2 < 1 << 30, "pruneCsr2csrByPercentage buffer sizes {s1} {s2}");
            let buf = Dev::bytes(s1.max(s2));
            let c = count(device, "pruneCsr2csrNnzByPercentage", |q| unsafe {
                (f.pct_nnz)(h, m, n, nnz, da.0, xv, xp, xi, p, dc.0, y.ptr.p(), q, info, buf.p())
            });
            assert_eq!(c, want.nnz() as I, "pruneCsr2csrNnzByPercentage {pct}, {what}");
            ok!((f.pct_prune)(h, m, n, nnz, da.0, xv, xp, xi, p, dc.0, y.val.p(), y.ptr.p(), y.ind.p(), info, buf.p()));
            assert_eq!(y.get::<T>(M, want.nnz()), want, "pruneCsr2csrByPercentage {pct}, {what}");
            ok!(hipsparseDestroyPruneInfo(info));
        }
        mode(h, false);
    }
}

#[test]
fn prune_csr2csr_by_threshold_and_percentage() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    check_prune_csr::<f32>(
        h,
        PruneCsr {
            buffer_size: hipsparseSpruneCsr2csr_bufferSize,
            buffer_size_ext: hipsparseSpruneCsr2csr_bufferSizeExt,
            nnz: hipsparseSpruneCsr2csrNnz,
            prune: hipsparseSpruneCsr2csr,
            pct_buffer_size: hipsparseSpruneCsr2csrByPercentage_bufferSize,
            pct_buffer_size_ext: hipsparseSpruneCsr2csrByPercentage_bufferSizeExt,
            pct_nnz: hipsparseSpruneCsr2csrNnzByPercentage,
            pct_prune: hipsparseSpruneCsr2csrByPercentage,
        },
    );
    check_prune_csr::<f64>(
        h,
        PruneCsr {
            buffer_size: hipsparseDpruneCsr2csr_bufferSize,
            buffer_size_ext: hipsparseDpruneCsr2csr_bufferSizeExt,
            nnz: hipsparseDpruneCsr2csrNnz,
            prune: hipsparseDpruneCsr2csr,
            pct_buffer_size: hipsparseDpruneCsr2csrByPercentage_bufferSize,
            pct_buffer_size_ext: hipsparseDpruneCsr2csrByPercentage_bufferSizeExt,
            pct_nnz: hipsparseDpruneCsr2csrNnzByPercentage,
            pct_prune: hipsparseDpruneCsr2csrByPercentage,
        },
    );
}

#[test]
fn spgemm_reuse_nnz_gives_the_product_structure() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    // C (7 x 5) = A (7 x 9) B (9 x 5).
    let k = 5;
    let (a, b) = (dense::<f32>(M, N, LD, 12), dense::<f32>(N, k, N, 13));
    let z = HIPSPARSE_INDEX_BASE_ZERO;
    let (ca, cb) = (compress(&a, M, N, LD, z, false), compress(&b, N, k, N, z, false));
    let mut prod = vec![0f32; M * k];
    let mut pattern = vec![false; M * k];
    for i in 0..M {
        for p in 0..N {
            for j in 0..k {
                if a[i + p * LD] != 0.0 && b[p + j * N] != 0.0 {
                    pattern[i + j * M] = true;
                    prod[i + j * M] += a[i + p * LD] * b[p + j * N];
                }
            }
        }
    }
    let want_ptr: Vec<i32> = std::iter::once(0)
        .chain((0..M).scan(0, |s, i| {
            *s += (0..k).filter(|&j| pattern[i + j * M]).count() as i32;
            Some(*s)
        }))
        .collect();
    let nnzc = want_ptr[M] as usize;
    let (da, db) = (DevCsr::of(&ca), DevCsr::of(&cb));
    let cptr = Dev::zeroed::<i32>(M + 1);
    let (mut ma, mut mb, mut mc) = (null_mut(), null_mut(), null_mut());
    let (i32i, r32) = (HIPSPARSE_INDEX_32I, HIP_R_32F);
    ok!(hipsparseCreateCsr(
        &mut ma,
        M as i64,
        N as i64,
        ca.nnz() as i64,
        da.ptr.p(),
        da.ind.p(),
        da.val.p(),
        i32i,
        i32i,
        z,
        r32
    ));
    ok!(hipsparseCreateCsr(
        &mut mb,
        N as i64,
        k as i64,
        cb.nnz() as i64,
        db.ptr.p(),
        db.ind.p(),
        db.val.p(),
        i32i,
        i32i,
        z,
        r32
    ));
    ok!(hipsparseCreateCsr(&mut mc, M as i64, k as i64, 0, cptr.p(), null_mut(), null_mut(), i32i, i32i, z, r32));
    let mut sd = null_mut();
    ok!(hipsparseSpGEMM_createDescr(&mut sd));
    let (op, alg) = (HIPSPARSE_OPERATION_NON_TRANSPOSE, HIPSPARSE_SPGEMM_DEFAULT);
    let mut s1 = 0;
    ok!(hipsparseSpGEMMreuse_workEstimation(h, op, op, ma, mb, mc, alg, sd, &mut s1, null_mut()));
    let b1 = Dev::bytes(s1);
    ok!(hipsparseSpGEMMreuse_workEstimation(h, op, op, ma, mb, mc, alg, sd, &mut s1, b1.p()));
    let (mut s2, mut s3, mut s4) = (0, 0, 0);
    ok!(hipsparseSpGEMMreuse_nnz(
        h,
        op,
        op,
        ma,
        mb,
        mc,
        alg,
        sd,
        &mut s2,
        null_mut(),
        &mut s3,
        null_mut(),
        &mut s4,
        null_mut()
    ));
    assert!(s2 < 1 << 30 && s3 < 1 << 30 && s4 < 1 << 30, "SpGEMMreuse_nnz buffer sizes {s2} {s3} {s4}");
    let (b2, b3, b4) = (Dev::bytes(s2), Dev::bytes(s3), Dev::bytes(s4));
    ok!(hipsparseSpGEMMreuse_nnz(h, op, op, ma, mb, mc, alg, sd, &mut s2, b2.p(), &mut s3, b3.p(), &mut s4, b4.p()));
    let (mut rows, mut cols, mut nnz) = (0, 0, 0);
    ok!(hipsparseSpMatGetSize(mc, &mut rows, &mut cols, &mut nnz));
    assert_eq!((rows, cols, nnz), (M as i64, k as i64, nnzc as i64), "C's size after SpGEMMreuse_nnz");
    let (cind, cval) = (Dev::zeroed::<i32>(nnzc), Dev::zeroed::<f32>(nnzc));
    ok!(hipsparseCsrSetPointers(mc, cptr.p(), cind.p(), cval.p()));
    let mut s5 = 0;
    ok!(hipsparseSpGEMMreuse_copy(h, op, op, ma, mb, mc, alg, sd, &mut s5, null_mut()));
    let b5 = Dev::bytes(s5);
    ok!(hipsparseSpGEMMreuse_copy(h, op, op, ma, mb, mc, alg, sd, &mut s5, b5.p()));
    let (alpha, beta) = (1f32, 0f32);
    ok!(hipsparseSpGEMMreuse_compute(
        h,
        op,
        op,
        (&raw const alpha).cast(),
        ma,
        mb,
        (&raw const beta).cast(),
        mc,
        r32,
        alg,
        sd
    ));
    assert_eq!(cptr.get::<i32>(M + 1), want_ptr, "C's row offsets");
    let (ind, val) = (cind.get::<i32>(nnzc), cval.get::<f32>(nnzc));
    let mut e = 0;
    for i in 0..M {
        for j in (0..k).filter(|&j| pattern[i + j * M]) {
            assert_eq!(ind[e], j as i32, "C's column at {e}");
            assert!((val[e] - prod[i + j * M]).abs() < 1e-5, "C[{i}, {j}] = {} not {}", val[e], prod[i + j * M]);
            e += 1;
        }
    }
    ok!(hipsparseSpGEMM_destroyDescr(sd));
    for mat in [ma, mb, mc] {
        ok!(hipsparseDestroySpMat(mat));
    }
}

#[test]
fn zlocm_checks_its_handle_and_sizes() {
    let Some(hd) = setup() else { return };
    let h = hd.0;
    let d = Descr::new(HIPSPARSE_INDEX_BASE_ZERO);
    let (nf, ni) = (null_mut::<f32>(), null_mut::<c_int>());
    let (action, base) = (HIPSPARSE_ACTION_NUMERIC, HIPSPARSE_INDEX_BASE_ZERO);
    let inval = HIPSPARSE_STATUS_INVALID_VALUE;
    let uninit = HIPSPARSE_STATUS_INVALID_VALUE; // rocSPARSE's invalid handle, as hipSPARSE maps it
    unsafe {
        assert_eq!(hipsparseScsr2csc(null_mut(), 2, 2, 0, nf, ni, ni, nf, ni, ni, action, base), uninit);
        assert_eq!(hipsparseScsr2csc(h, -1, 2, 0, nf, ni, ni, nf, ni, ni, action, base), inval);
        assert_eq!(hipsparseScsr2csc(h, 2, 2, -1, nf, ni, ni, nf, ni, ni, action, base), inval);
        assert_eq!(hipsparseScsr2dense(null_mut(), 2, 2, d.0, nf, ni, ni, nf, 2), uninit);
        assert_eq!(hipsparseScsr2dense(h, -1, 2, d.0, nf, ni, ni, nf, 2), inval);
        assert_eq!(hipsparseScsr2dense(h, 3, 2, d.0, nf, ni, ni, nf, 2), inval, "ld below the rows");
        assert_eq!(hipsparseScsc2dense(h, 2, -1, d.0, nf, ni, ni, nf, 2), inval);
        assert_eq!(hipsparseSdense2csr(null_mut(), 2, 2, d.0, nf, 2, ni, nf, ni, ni), uninit);
        assert_eq!(hipsparseSdense2csr(h, 2, -1, d.0, nf, 2, ni, nf, ni, ni), inval);
        assert_eq!(hipsparseSdense2csc(h, -1, 2, d.0, nf, 2, ni, nf, ni, ni), inval);
        let mut hyb = null_mut();
        assert_eq!(hipsparseCreateHybMat(&mut hyb), HIPSPARSE_STATUS_SUCCESS);
        assert_eq!(hipsparseScsr2hyb(null_mut(), 2, 2, d.0, nf, ni, ni, hyb, 0, HIPSPARSE_HYB_PARTITION_AUTO), uninit);
        assert_eq!(hipsparseScsr2hyb(h, -1, 2, d.0, nf, ni, ni, hyb, 0, HIPSPARSE_HYB_PARTITION_AUTO), inval);
        assert_eq!(hipsparseShyb2csr(null_mut(), d.0, hyb, nf, ni, ni), uninit);
        assert_eq!(hipsparseDestroyHybMat(hyb), HIPSPARSE_STATUS_SUCCESS);
        let dir = HIPSPARSE_DIRECTION_ROW;
        assert_eq!(hipsparseScsr2gebsr_bufferSize(h, dir, 2, 2, d.0, nf, ni, ni, 1, 1, null_mut()), inval);
        assert_eq!(hipsparseSgebsr2gebsc_bufferSize(h, 1, 1, 0, nf, ni, ni, 1, 1, null_mut()), inval);
    }
}
