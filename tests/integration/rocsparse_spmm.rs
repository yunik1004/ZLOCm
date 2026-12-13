#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks
#![allow(non_upper_case_globals)] // the C API's enum constants, matched by name
#![allow(clippy::too_many_arguments, clippy::needless_range_loop)]
//! zlocm's rocsparse_spmm against CPU emulations of rocSPARSE 7.2.4's kernels (csrmm's row split, merge path and
//! nnz split, cscmm, coomm's atomic, segmented and segmented atomic algorithms, bsrmm, bellmm), bit for bit: every
//! emulated kernel computes in the order its lanes do, with gfx950's rounding (amdemu.rs). Where rocSPARSE adds
//! with atomics the order of those additions is not fixed: such cases use small integers (exact in every type, so
//! that any order gives the same bits) for the bitwise comparison, and random values compared within a tolerance.
//! Every emulation is also checked against a plain product within a tolerance. Over every format, algorithm,
//! operation on A and B, order of B and C, precision, index type, base and pointer mode, sizes that select each
//! kernel variant, and batches.

#[path = "common/amdemu.rs"]
mod amdemu;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use amdemu::{Am, C32, C64, Rng, dsize, dt, enc, load, wf_sum};
use sparse::setup;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_rocsparse_sys::rocsparse_indextype_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_order_::*;
use zlocm_rocsparse_sys::rocsparse_spmm_alg_::*;
use zlocm_rocsparse_sys::rocsparse_spmm_stage_::*;
use zlocm_rocsparse_sys::rocsparse_status_::*;
use zlocm_rocsparse_sys::*;

const NONE: u32 = rocsparse_operation_none;
const TR: u32 = rocsparse_operation_transpose;
const CT: u32 = rocsparse_operation_conjugate_transpose;
const OPS: [u32; 3] = [NONE, TR, CT];
const I32: u32 = rocsparse_indextype_i32;
const I64: u32 = rocsparse_indextype_i64;

/// The precisions of csrmm, coomm and bsrmm (compute type, A's and B's type).
const PRECISIONS: [(u32, u32); 8] = [
    (dt::F32, dt::F32),
    (dt::F64, dt::F64),
    (dt::C32, dt::C32),
    (dt::C64, dt::C64),
    (dt::I32, dt::I8),
    (dt::F32, dt::I8),
    (dt::F32, dt::F16),
    (dt::F32, dt::BF16),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fmt {
    Csr,
    Csc,
    Coo,
    /// Block dimension and blocks stored by rows.
    Bsr(i64, bool),
    Bell(i64, bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CsrAlg {
    RowSplit,
    NnzSplit,
    Merge,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CooAlg {
    Atomic,
    Segmented,
    SegmentedAtomic,
}

/// One rocsparse_spmm call.
#[derive(Clone, Debug)]
struct Case {
    fmt: Fmt,
    alg: u32,
    ta: u32,
    tb: u32,
    b_col: bool,
    c_col: bool,
    t: u32,
    at: u32,
    it: u32,
    jt: u32,
    base: i64,
    device: bool,
    /// A's rows and columns (block rows and block columns for BSR and BELL).
    m: i64,
    k: i64,
    n: i64,
    /// Longest row (in entries or blocks).
    maxlen: i64,
    /// Batch counts of A, B, C.
    batches: (i64, i64, i64),
    /// Small integers (else random values).
    exact: bool,
    /// Scalars: None for random.
    alpha: Option<[f64; 2]>,
    beta: Option<[f64; 2]>,
    /// Padding of the leading dimensions.
    pad: i64,
    seed: u64,
    /// The buffer filled with nonzero bytes past nnz split's row limits and block rows (else zeros).
    junk: bool,
    /// Check a guard immediately after the queried workspace.
    guard: bool,
}

impl Case {
    fn new(fmt: Fmt, alg: u32, t: (u32, u32), m: i64, k: i64, n: i64) -> Case {
        Case {
            fmt,
            alg,
            ta: NONE,
            tb: NONE,
            b_col: true,
            c_col: true,
            t: t.0,
            at: t.1,
            it: I32,
            jt: I32,
            base: 0,
            device: false,
            m,
            k,
            n,
            maxlen: k,
            batches: (1, 1, 1),
            exact: false,
            alpha: None,
            beta: None,
            pad: 1,
            seed: 1,
            junk: false,
            guard: false,
        }
    }
}

// ---- the emulation ----

/// The operands as rocSPARSE's kernels see them.
#[derive(Clone)]
struct Em<T> {
    m: i64,
    n: i64,
    k: i64,
    nnz: i64,
    ptr: Vec<i64>,
    ind: Vec<i64>,
    val: Vec<T>,
    base: i64,
    sa: i64,
    sv: i64,
    b: Vec<T>,
    ldb: i64,
    sb: i64,
    c: Vec<T>,
    ldc: i64,
    sc: i64,
    colc: bool,
    ca: bool,
    cb: bool,
    alpha: T,
    beta: T,
    bd: i64,
    dirrow: bool,
    ell: i64,
    ta: u32,
    tb: u32,
    b_col: bool,
    bc: i64,
    device: bool,
    /// The segmented COO kernels' block tails (row, value per column), for the block reduction.
    segtails: Vec<(i64, Vec<T>)>,
}

/// v[i] = v[i] + v[i ^ o] for o = start, 2 start, .. below v.len() (a butterfly over lanes).
fn bfly<T: Am>(v: &mut [T], start: usize) {
    let mut o = start;
    while o < v.len() {
        let old = v.to_vec();
        for i in 0..v.len() {
            v[i] = old[i].add(old[i ^ o]);
        }
        o *= 2;
    }
}

/// A segmented inclusive scan over lanes of equal `rows` (Hillis-Steele: v = v + v[t - j] for j = 1, 2, ..).
fn seg_scan<T: Am>(v: &mut [T], rows: &[i64]) {
    let mut j = 1;
    while j < v.len() {
        let old = v.to_vec();
        for t in j..v.len() {
            if rows[t] == rows[t - j] {
                v[t] = old[t].add(old[t - j]);
            }
        }
        j *= 2;
    }
}

fn is_one<T: Am>(v: T) -> bool {
    v.c2() == [1.0, 0.0]
}

impl<T: Am> Em<T> {
    fn p(&self, i: i64) -> i64 {
        self.ptr[i as usize]
    }
    fn j(&self, i: i64) -> i64 {
        self.ind[i as usize]
    }
    fn a(&self, i: i64) -> T {
        self.val[i as usize].conj_if(self.ca)
    }
    fn bv(&self, i: i64) -> T {
        self.b[i as usize].conj_if(self.cb)
    }
    fn cix(&self, r: i64, c: i64) -> i64 {
        if self.colc { r + c * self.ldc } else { r * self.ldc + c }
    }
    fn put(&mut self, i: i64, sum: T) {
        let i = i as usize;
        self.c[i] =
            if self.beta.is_zero() { self.alpha.mul(sum) } else { self.beta.fma(self.c[i], self.alpha.mul(sum)) };
    }
    fn atomic(&mut self, i: i64, v: T) {
        let i = i as usize;
        self.c[i] = self.c[i].add(v);
    }
    fn skip(&self) -> bool {
        self.alpha.is_zero() && is_one(self.beta)
    }
    fn nn(&self) -> bool {
        (self.b_col && self.tb == NONE) || (!self.b_col && self.tb != NONE)
    }
    fn rows(&self, row: i64, b: i64) -> (i64, i64) {
        (self.p(row + self.sa * b) - self.base, self.p(row + 1 + self.sa * b) - self.base)
    }

    /// `f` on each batch of C as an emulation of one batch: A's offsets, indices and values (`per` values to an
    /// index), B and C from their batch strides on (as the row split kernels index batch b), C written back.
    fn per_batch(&mut self, per: i64, f: impl Fn(&mut Self)) {
        for q in 0..self.bc {
            let mut e = self.clone();
            e.ptr = self.ptr[(self.sa * q) as usize..].to_vec();
            e.ind = self.ind[(self.sv * q) as usize..].to_vec();
            e.val = self.val[(self.sv * q * per) as usize..].to_vec();
            e.b = self.b[(self.sb * q) as usize..].to_vec();
            e.c = self.c[(self.sc * q) as usize..].to_vec();
            (e.sa, e.sv, e.sb, e.sc, e.bc) = (0, 0, 0, 0, 1);
            f(&mut e);
            let at = (self.sc * q) as usize;
            self.c[at..].copy_from_slice(&e.c);
        }
    }

    /// scale_2d_array.
    fn scale(&mut self, rows: i64, n: i64, batches: i64, stride: i64) {
        if is_one(self.beta) {
            return;
        }
        for b in 0..batches {
            for gid in 0..rows * n {
                let (w, l) = if self.colc { (gid / rows, gid % rows) } else { (gid / n, gid % n) };
                let i = (l + self.ldc * w + stride * b) as usize;
                self.c[i] = if self.beta.is_zero() { T::zero() } else { self.c[i].mul(self.beta) };
            }
        }
    }

    // ---- csrmm ----

    fn csrmm(&mut self, alg: CsrAlg) {
        let (m, n, k) = (self.m, self.n, self.k);
        if m == 0 || n == 0 || k == 0 {
            let rows = if self.ta == NONE { m } else { k };
            if rows * n > 0 {
                self.scale(rows, n, self.bc, self.sc);
            }
            return;
        }
        if !self.device && self.skip() {
            return;
        }
        self.csrmm_dispatch(alg);
    }

    fn csrmm_dispatch(&mut self, alg: CsrAlg) {
        match alg {
            CsrAlg::NnzSplit if self.ta == NONE => self.nnz_split(),
            CsrAlg::Merge if self.ta == NONE => self.merge(),
            _ => self.row_split(),
        }
    }

    fn row_split(&mut self) {
        let (m, n, k, bc) = (self.m, self.n, self.k, self.bc);
        let nn = self.nn();
        if self.ta != NONE {
            self.scale(k, n, bc, self.sc);
            for b in 0..bc {
                self.rs_t(b, !nn);
            }
            return;
        }
        let _ = m;
        if nn {
            for b in 0..bc {
                if n <= 32 {
                    self.rs_nn_shared(b);
                } else {
                    let end = n - n % 8;
                    self.rs_nn(b, 0, 8, (end - 1) / 8 + 1);
                    if end < n {
                        self.rs_nn(b, end, 1, n - end);
                    }
                }
            }
            return;
        }
        let (mut start, mut end) = (0, n);
        while end - start >= 16 {
            let cols = end - start;
            let (l, e) = if cols >= 64 {
                end = start + cols - cols % 64;
                (8, 0)
            } else {
                (cols / 8, cols % 8)
            };
            for b in 0..bc {
                self.rs_nt(b, start, end, l, e);
            }
            start = end;
            end = n;
        }
        if end - start > 0 {
            let w = if end - start <= 8 { 8 } else { 16 };
            for b in 0..bc {
                self.rs_nt_rem(b, start, end, w);
            }
        }
    }

    /// csrmmnn_row_split_shared_device<256, 8>.
    fn rs_nn_shared(&mut self, b: i64) {
        if self.skip() {
            return;
        }
        for row in 0..self.m {
            let (rs, re) = self.rows(row, b);
            for col in 0..self.n {
                let mut sum = T::zero();
                let mut j = rs;
                while j < re {
                    for i in 0..8 {
                        let kk = j + i;
                        let (sc, sv) = if kk < re {
                            (self.j(kk + self.sv * b) - self.base, self.a(kk + self.sv * b))
                        } else {
                            (0, T::zero())
                        };
                        sum = sv.fma(self.bv(sc + col * self.ldb + self.sb * b), sum);
                    }
                    j += 8;
                }
                let ci = self.cix(row, col) + self.sc * b;
                self.put(ci, sum);
            }
        }
    }

    /// csrmmnn_row_split_device<256, 8, L>: columns offset + L by .. + L - 1 for by < ny.
    fn rs_nn(&mut self, b: i64, offset: i64, l: i64, ny: i64) {
        if self.skip() {
            return;
        }
        for row in 0..self.m {
            let (rs, re) = self.rows(row, b);
            for by in 0..ny {
                let colb = offset + l * by;
                let mut s = vec![vec![T::zero(); l as usize]; 8];
                for lane in 0..8 {
                    let mut j = rs + lane;
                    while j < re {
                        let col = self.j(j + self.sv * b) - self.base;
                        let v = self.a(j + self.sv * b);
                        for q in 0..l {
                            let x = self.bv(col + (colb + q) * self.ldb + self.sb * b);
                            s[lane as usize][q as usize] = v.fma(x, s[lane as usize][q as usize]);
                        }
                        j += 8;
                    }
                }
                for q in 0..l {
                    let lanes: Vec<T> = (0..8).map(|x| s[x][q as usize]).collect();
                    let ci = self.cix(row, colb + q) + self.sc * b;
                    self.put(ci, wf_sum(&lanes));
                }
            }
        }
    }

    /// csrmmnt_row_split_subwfsize_x_loop_columns_device<256, 16, 8, L> (e = 0) and
    /// csrmmnt_row_split_subwfsize_x_loop_plus_swfs_columns_device<256, 16, 8, L, e's bits 4, 2, 1>.
    fn rs_nt(&mut self, b: i64, cs: i64, ce: i64, l: i64, e: i64) {
        if self.skip() {
            return;
        }
        let xs: Vec<usize> = [4usize, 2, 1].into_iter().filter(|s| e as usize & s != 0).collect();
        let (ldb, sb) = (self.ldb, self.sb * b);
        for row in 0..self.m {
            let (rs, re) = self.rows(row, b);
            let mut lo = cs;
            while lo < ce {
                let mut colx = vec![[0i64; 16]; xs.len()];
                let mut next = lo + 8 * l;
                for (q, &s) in xs.iter().enumerate() {
                    for lane in 0..16 {
                        colx[q][lane] = next + (lane & (s - 1)) as i64;
                    }
                    next += s as i64;
                }
                let mut sum = vec![vec![T::zero(); l as usize]; 16];
                let mut sumx = vec![vec![T::zero(); xs.len()]; 16];
                let mut j = rs;
                while j < re {
                    let mut cc = [0i64; 16];
                    let mut v = [T::zero(); 16];
                    for lane in 0..16 {
                        let kk = j + lane as i64;
                        if kk < re {
                            cc[lane] = self.j(kk + self.sv * b) - self.base;
                            v[lane] = self.a(kk + self.sv * b);
                        }
                    }
                    for lane in 0..16 {
                        let col = lo + (lane & 7) as i64;
                        for i in 0..8 {
                            let src = (lane & !7) + i;
                            for p in 0..l as usize {
                                let x = self.bv(col + 8 * p as i64 + ldb * cc[src] + sb);
                                sum[lane][p] = v[src].fma(x, sum[lane][p]);
                            }
                        }
                        for (q, &s) in xs.iter().enumerate() {
                            for i in 0..s {
                                let src = (lane & !(s - 1)) + i;
                                let x = self.bv(colx[q][lane] + ldb * cc[src] + sb);
                                sumx[lane][q] = v[src].fma(x, sumx[lane][q]);
                            }
                        }
                    }
                    j += 16;
                }
                for p in 0..l as usize {
                    let mut lanes: Vec<T> = (0..16).map(|x| sum[x][p]).collect();
                    bfly(&mut lanes, 8);
                    for lane in 8..16 {
                        let ci = self.cix(row, lo + (lane & 7) as i64 + 8 * p as i64) + self.sc * b;
                        self.put(ci, lanes[lane]);
                    }
                }
                for (q, &s) in xs.iter().enumerate() {
                    let mut lanes: Vec<T> = (0..16).map(|x| sumx[x][q]).collect();
                    bfly(&mut lanes, s);
                    for lane in 16 - s..16 {
                        let ci = self.cix(row, colx[q][lane]) + self.sc * b;
                        self.put(ci, lanes[lane]);
                    }
                }
                lo += 8 * l + e;
            }
        }
    }

    /// csrmmnt_row_split_shared_remainder_device<256, W, W>.
    fn rs_nt_rem(&mut self, b: i64, cs: i64, ce: i64, w: i64) {
        if self.skip() {
            return;
        }
        for row in 0..self.m {
            let (rs, re) = self.rows(row, b);
            for lane in 0..w {
                let col = cs + lane;
                if col >= ce {
                    continue;
                }
                let mut sum = T::zero();
                let mut j = rs;
                while j < re {
                    for i in 0..w {
                        let kk = j + i;
                        let (scl, sv) = if kk < re {
                            let c = self.j(kk + self.sv * b) - self.base;
                            (self.ldb * c + self.sb * b, self.a(kk + self.sv * b))
                        } else {
                            (0, T::zero())
                        };
                        sum = sv.fma(self.bv(col + scl), sum);
                    }
                    j += w;
                }
                let ci = self.cix(row, col) + self.sc * b;
                self.put(ci, sum);
            }
        }
    }

    /// csrmmtn_row_split_device<256, 4> (bt = false) and csrmmtt_row_split_device<256, 4>.
    fn rs_t(&mut self, b: i64, bt: bool) {
        if self.skip() {
            return;
        }
        let n = self.n;
        for row in 0..self.m {
            let (rs, re) = self.rows(row, b);
            for by in 0..(n - 1) / 4 + 1 {
                let c0 = by * 4;
                let mut sh = [T::zero(); 4];
                for i in 0..4 {
                    let cid = c0 + i as i64;
                    if cid < n {
                        let bi = if bt { self.ldb * row + cid } else { row + cid * self.ldb };
                        sh[i] = self.bv(bi + self.sb * b);
                    }
                }
                for jj in rs..re {
                    let col = self.j(jj + self.sv * b) - self.base;
                    let v = self.alpha.mul(self.a(jj + self.sv * b));
                    for i in 0..4 {
                        if i as i64 + c0 >= n {
                            break;
                        }
                        let ci = self.cix(col, i as i64 + c0) + self.sc * b;
                        self.atomic(ci, v.mul(sh[i]));
                    }
                }
            }
        }
    }

    /// csrmm_template_merge on every batch.
    fn merge(&mut self) {
        self.per_batch(1, |e| e.merge_one());
    }

    /// csrmm_template_merge on one batch: the merge path coordinates, then each merge block's rows.
    fn merge_one(&mut self) {
        let (m, n, nnz, base) = (self.m, self.n, self.nnz, self.base);
        self.scale(m, n, 1, 0);
        if self.skip() {
            return;
        }
        let coord = |diag: i64| {
            let (mut begin, mut end) = (if diag < nnz { 0 } else { diag - nnz }, diag.min(m));
            while begin < end {
                let a = (begin + end) / 2;
                let bb = diag - 1 - a;
                if base + bb >= self.p(a + 1) {
                    begin = a + 1;
                } else {
                    end = a;
                }
            }
            (begin.min(m), diag - begin)
        };
        let count = (m + nnz - 1) / 256 + 1;
        let coords: Vec<_> = (0..count).map(|bid| (coord(bid * 256), coord((m + nnz).min((bid + 1) * 256)))).collect();
        let nn = self.nn();
        let alpha = self.alpha;
        for ((x0, y0), (x1, y1)) in coords {
            let (pstart, pend) = (self.p(x0) - base, self.p(x1) - base);
            let start_nz = if y0 == pstart { 0 } else { y0 };
            let end_nz = if y1 == pend { 0 } else { y1 };
            for colb in 0..n {
                let mut sr = x0;
                if start_nz != 0 {
                    if sr == x1 && end_nz != 0 {
                        let v = alpha.mul(self.seg(start_nz, end_nz, colb, nn));
                        let ci = self.cix(sr, colb);
                        self.atomic(ci, v);
                        continue;
                    }
                    let v = alpha.mul(self.seg(start_nz, self.p(sr + 1) - base, colb, nn));
                    let ci = self.cix(sr, colb);
                    self.atomic(ci, v);
                    sr += 1;
                }
                for i in sr..x1 {
                    let s = self.seg(self.p(i) - base, self.p(i + 1) - base, colb, nn);
                    let ci = self.cix(i, colb) as usize;
                    self.c[ci] = alpha.fma(s, self.c[ci]);
                }
                if end_nz != 0 {
                    let v = alpha.mul(self.seg(pend, end_nz, colb, nn));
                    let ci = self.cix(x1, colb);
                    self.atomic(ci, v);
                }
            }
        }
    }

    /// The sum of row segment [s, e) for column colb (merge path).
    fn seg(&self, s: i64, e: i64, colb: i64, nn: bool) -> T {
        let mut sum = T::zero();
        for jj in s..e {
            let col = self.j(jj) - self.base;
            let bi = if nn { col + self.ldb * colb } else { self.ldb * col + colb };
            sum = self.a(jj).fma(self.bv(bi), sum);
        }
        sum
    }

    /// The row of each nonzero, as csrmm's nnz split finds it (row limits, then a dichotomic search).
    fn nnz_rows(&self) -> Vec<i64> {
        let (m, nnz, base) = (self.m, self.nnz, self.base);
        let nblocks = (nnz - 1) / 256 + 1;
        let mut limits = vec![0i64; nblocks as usize + 1];
        for gid in 0..nblocks {
            let s0 = 256 * gid;
            let (mut left, mut right) = (0, m);
            let mut mid = (left + right) / 2;
            while self.p(left) - base < s0 && left < mid && right > mid {
                if self.p(mid) - base <= s0 {
                    left = mid;
                } else {
                    right = mid;
                }
                mid = (left + right) / 2;
            }
            limits[gid as usize] = left;
            if gid == nblocks - 1 {
                limits[gid as usize + 1] = m;
            }
        }
        (0..nnz)
            .map(|g| {
                let bid = (g / 256) as usize;
                let (mut left, mut right) = (limits[bid], limits[bid + 1]);
                let val = g + base;
                if val >= nnz + base {
                    return 0;
                }
                while left < right {
                    let mid = (left + right) / 2;
                    if self.p(mid + 1) <= val {
                        left = mid + 1;
                    } else {
                        right = mid;
                    }
                }
                left
            })
            .collect()
    }

    /// csrmm_template_nnz_split on every batch.
    fn nnz_split(&mut self) {
        self.per_batch(1, |e| e.nnz_split_one());
    }

    /// csrmm_template_nnz_split on one batch.
    fn nnz_split_one(&mut self) {
        let (m, n, nnz) = (self.m, self.n, self.nnz);
        self.scale(m, n, 1, 0);
        let rows = self.nnz_rows();
        if !self.nn() {
            let w: Vec<(i64, i64, T)> =
                (0..nnz).map(|g| (rows[g as usize], self.j(g) - self.base, self.a(g))).collect();
            let alpha = self.alpha;
            return self.seg_atomic(
                0,
                &w,
                &w,
                (0, 0, T::zero()),
                (0, 0, T::zero()),
                |s| alpha.mul(s),
                |s| alpha.mul(s),
                |e, c, col| c * e.ldb + col,
            );
        }
        if self.skip() {
            return;
        }
        let nblocks = (nnz - 1) / 256 + 1;
        let mut rbr = vec![-1i64; nblocks as usize];
        let mut vbr = vec![T::zero(); (nblocks * n) as usize];
        for bid in 0..nblocks {
            let mut r = [-1i64; 256];
            let mut cc = [0i64; 256];
            let mut v = [T::zero(); 256];
            for t in 0..256 {
                let g = 256 * bid + t as i64;
                if g < nnz {
                    r[t] = rows[g as usize];
                    cc[t] = self.j(g) - self.base;
                    v[t] = self.alpha.mul(self.a(g));
                }
            }
            for col in 0..n {
                let mut x: Vec<T> = (0..256).map(|t| v[t].mul(self.bv(cc[t] + self.ldb * col))).collect();
                seg_scan(&mut x, &r);
                for t in 0..255 {
                    if r[t] != r[t + 1] && r[t] >= 0 {
                        let ci = self.cix(r[t], col);
                        self.atomic(ci, x[t]);
                    }
                }
                vbr[(nblocks * col + bid) as usize] = x[255];
            }
            rbr[bid as usize] = r[255];
        }
        // csrmmnn_general_block_reduce<1024>: the lanes past nblocks keep what they last held.
        for col in 0..n {
            let mut srow = vec![-1i64; 1024];
            let mut sval = vec![T::zero(); 1024];
            let mut i0 = 0;
            while i0 < nblocks {
                let on: Vec<bool> = (0..1024).map(|t| i0 + t < nblocks).collect();
                for t in 0..1024 {
                    if on[t] {
                        srow[t] = rbr[(i0 + t as i64) as usize];
                        sval[t] = vbr[(i0 + t as i64 + nblocks * col) as usize];
                    }
                }
                let mut j = 1;
                while j < 1024 {
                    let old = sval.clone();
                    for t in 0..1024 {
                        if on[t] {
                            let x = if t >= j && srow[t] == srow[t - j] { old[t - j] } else { T::zero() };
                            sval[t] = old[t].add(x);
                        }
                    }
                    j *= 2;
                }
                for t in 0..1024 {
                    if on[t] {
                        let (row, next) = (srow[t], if t < 1023 { srow[t + 1] } else { -1 });
                        if row != next && row >= 0 {
                            let ci = self.cix(row, col);
                            self.atomic(ci, sval[t]);
                        }
                    }
                }
                i0 += 1024;
            }
        }
    }

    /// csrmmnt_nnz_split main and remainder kernels, coommnn_atomic main and remainder kernels: for each block of
    /// 256 nonzeros (`main`, `rem`: row, column and value of each, `pad_*` past the last), the main kernel's
    /// columns by wavefronts of 64 and the remainder's by groups of W with their scan across groups. Batch `b`.
    fn seg_atomic(
        &mut self,
        b: i64,
        main: &[(i64, i64, T)],
        rem: &[(i64, i64, T)],
        pad_main: (i64, i64, T),
        pad_rem: (i64, i64, T),
        out_main: impl Fn(T) -> T,
        out_rem: impl Fn(T) -> T,
        bix: impl Fn(&Self, i64, i64) -> i64,
    ) {
        let (n, nnz) = (self.n, self.nnz);
        let loops = [4i64, 3, 2, 1].into_iter().find(|&l| n >= 64 * l);
        let mainc = loops.map_or(0, |l| n - n % (64 * l));
        let rest = n - mainc;
        let w = [1i64, 2, 4, 8, 16, 32].into_iter().find(|&w| rest <= w).unwrap_or(64) as usize;
        let (sb, sc) = (self.sb * b, self.sc * b);
        for bid in 0..(nnz - 1) / 256 + 1 {
            let lane = |src: &[(i64, i64, T)], pad: (i64, i64, T), t: usize| {
                let g = (256 * bid) as usize + t;
                if g < nnz as usize { src[g] } else { pad }
            };
            // The main kernel: each wavefront's 64 nonzeros in turn, an addition whenever the row changes.
            for wv in 0..4 {
                for col in 0..mainc {
                    let first = lane(main, pad_main, 64 * wv).0;
                    let (mut cur, mut sum) = (first, T::zero());
                    for i in 0..64 {
                        let (r, c, v) = lane(main, pad_main, 64 * wv + i);
                        if r != cur {
                            let ci = self.cix(cur, col) + sc;
                            self.atomic(ci, out_main(sum));
                            sum = T::zero();
                            cur = r;
                        }
                        sum = v.fma(self.bv(bix(self, c, col) + sb), sum);
                    }
                    let ci = self.cix(cur, col) + sc;
                    self.atomic(ci, out_main(sum));
                }
            }
            // The remainder kernel: groups of w, then a scan of the groups' last rows.
            let nw = 256 / w;
            for col in mainc..n {
                let mut cur = vec![0i64; nw];
                let mut sum = vec![T::zero(); nw];
                for g in 0..nw {
                    cur[g] = lane(rem, pad_rem, g * w).0;
                    for i in 0..w {
                        let (r, c, v) = lane(rem, pad_rem, g * w + i);
                        if r != cur[g] {
                            let ci = self.cix(cur[g], col) + sc;
                            self.atomic(ci, out_rem(sum[g]));
                            sum[g] = T::zero();
                            cur[g] = r;
                        }
                        sum[g] = v.fma(self.bv(bix(self, c, col) + sb), sum[g]);
                    }
                }
                seg_scan(&mut sum, &cur);
                for g in 0..nw {
                    let last = g == nw - 1;
                    if cur[g] >= 0 && (last || cur[g] != cur[g + 1]) {
                        let ci = self.cix(cur[g], col) + sc;
                        self.atomic(ci, out_rem(sum[g]));
                    }
                }
            }
        }
    }

    // ---- coomm ----

    fn coomm(&mut self, alg: CooAlg) {
        let (m, n, k) = (self.m, self.n, self.k);
        let rows = if self.ta == NONE { m } else { k };
        if m == 0 || n == 0 || k == 0 {
            if rows * n > 0 {
                self.scale(rows, n, self.bc, self.sc);
            }
            return;
        }
        if !self.device && self.skip() {
            return;
        }
        self.scale(rows, n, self.bc, self.sc);
        let transb = !self.nn();
        if self.alpha.is_zero() {
            return;
        }
        for b in 0..self.bc {
            let base = self.base;
            let ent: Vec<(i64, i64, T)> = (0..self.nnz)
                .map(|g| {
                    (
                        self.p(g + self.sv * b) - base,
                        self.j(g + self.sv * b) - base,
                        self.val[(g + self.sv * b) as usize],
                    )
                })
                .collect();
            if self.ta != NONE {
                for &(row, col, v) in &ent {
                    let v = v.conj_if(self.ca);
                    for y in 0..n {
                        let bi = if transb { self.ldb * row + y } else { y * self.ldb + row };
                        let bval = self.bv(bi + self.sb * b);
                        let ci = self.cix(col, y) + self.sc * b;
                        self.atomic(ci, self.alpha.mul(v.mul(bval)));
                    }
                }
                continue;
            }
            match alg {
                CooAlg::Atomic => {
                    let alpha = self.alpha;
                    let rem: Vec<_> = ent.iter().map(|&(r, c, v)| (r, c, alpha.mul(v))).collect();
                    let bix = move |e: &Self, c: i64, col: i64| if transb { c * e.ldb + col } else { col * e.ldb + c };
                    let z = T::zero();
                    self.seg_atomic(b, &ent, &rem, (0, 0, z), (-1, 0, z), |s| alpha.mul(s), |s| s, bix);
                }
                CooAlg::Segmented => self.coo_segmented(b, &ent, transb),
                CooAlg::SegmentedAtomic => self.coo_segmented_atomic(b, &ent, transb),
            }
        }
        if alg == CooAlg::Segmented && self.ta == NONE {
            self.coo_reduce();
        }
    }

    /// coommnn_segmented main and remainder kernels (their block tails kept in `seg`).
    fn coo_segmented(&mut self, b: i64, ent: &[(i64, i64, T)], transb: bool) {
        let (n, nnz) = (self.n, self.nnz);
        let nblk = (nnz - 1) / 1024 + 1;
        if self.segtails.is_empty() {
            self.segtails = vec![(-1, vec![T::zero(); n as usize]); (nblk * self.bc) as usize];
        }
        for bid in 0..nblk {
            let offset = bid * 1024;
            let mut tail_row = -1;
            for col in 0..n {
                let mut prev_rows = [-1i64; 256];
                let mut sprev = T::zero();
                let mut x = vec![T::zero(); 256];
                let mut r = [-1i64; 256];
                for chunk in 0..4 {
                    let mut cc = [0i64; 256];
                    let mut v = [T::zero(); 256];
                    r = [-1i64; 256];
                    for t in 0..256 {
                        let idx = offset + chunk * 256 + t as i64;
                        if idx < nnz {
                            let (rr, c, vv) = ent[idx as usize];
                            r[t] = rr;
                            cc[t] = c;
                            v[t] = self.alpha.mul(vv.conj_if(self.ca));
                        }
                    }
                    for t in 0..256 {
                        let bi = if transb { self.ldb * cc[t] + col } else { cc[t] + self.ldb * col };
                        x[t] = v[t].mul(self.bv(bi + self.sb * b));
                    }
                    if chunk > 0 {
                        let prevrow = prev_rows[255];
                        if r[0] == prevrow {
                            x[0] = x[0].add(sprev);
                        } else if prevrow >= 0 {
                            let ci = self.cix(prevrow, col) + self.sc * b;
                            self.atomic(ci, sprev);
                        }
                    }
                    seg_scan(&mut x, &r);
                    sprev = x[255];
                    for t in 0..255 {
                        if r[t] != r[t + 1] && r[t] >= 0 {
                            let ci = self.cix(r[t], col) + self.sc * b;
                            self.atomic(ci, x[t]);
                        }
                    }
                    prev_rows = r;
                }
                tail_row = r[255];
                self.segtails[(bid + nblk * b) as usize].1[col as usize] = x[255];
            }
            self.segtails[(bid + nblk * b) as usize].0 = tail_row;
        }
    }

    /// coommnn_general_block_reduce<1024>.
    fn coo_reduce(&mut self) {
        let (n, nnz) = (self.n, self.nnz);
        let nblk = (nnz - 1) / 1024 + 1;
        if self.segtails.is_empty() {
            return;
        }
        for b in 0..self.bc {
            for col in 0..n {
                let mut i0 = 0;
                while i0 < nblk {
                    let mut srow = vec![-1i64; 1024];
                    let mut sval = vec![T::zero(); 1024];
                    for t in 0..1024 {
                        if t as i64 + i0 < nblk {
                            let tail = &self.segtails[(t as i64 + i0 + nblk * b) as usize];
                            srow[t] = tail.0;
                            sval[t] = tail.1[col as usize];
                        }
                    }
                    let mut j = 1;
                    while j < 1024 {
                        let old = sval.clone();
                        for t in 0..1024 {
                            let x = if t >= j && srow[t] == srow[t - j] { old[t - j] } else { T::zero() };
                            sval[t] = old[t].add(x);
                        }
                        j *= 2;
                    }
                    for t in 0..1024 {
                        let (row, next) = (srow[t], if t < 1023 { srow[t + 1] } else { -1 });
                        if row != next && row >= 0 {
                            let ci = self.cix(row, col) + self.sc * b;
                            self.atomic(ci, sval[t]);
                        }
                    }
                    i0 += 1024;
                }
            }
        }
    }

    /// coommnn_segmented_atomic<64, 16, COLS, NT>.
    fn coo_segmented_atomic(&mut self, b: i64, ent: &[(i64, i64, T)], nt: bool) {
        let (n, nnz) = (self.n, self.nnz);
        let nblk = (nnz - 1) / 1024 + 1;
        for bid in 0..nblk {
            let offset = bid * 1024;
            if offset >= nnz {
                continue;
            }
            for col in 0..n {
                let mut prev_rows = [-1i64; 64];
                let mut prev = [T::zero(); 64];
                for chunk in 0..16 {
                    let mut r = [-1i64; 64];
                    let mut x = [T::zero(); 64];
                    for lid in 0..64 {
                        let idx = offset + chunk * 64 + lid as i64;
                        let (rr, c, v) = if idx < nnz { ent[idx as usize] } else { (-1, 0, T::zero()) };
                        r[lid] = rr;
                        let v = self.alpha.mul(v);
                        let bi = if nt { c * self.ldb + col } else { col * self.ldb + c };
                        x[lid] = v.mul(self.bv(bi + self.sb * b));
                    }
                    if chunk > 0 {
                        let prevrow = prev_rows[63];
                        if r[0] == prevrow {
                            x[0] = x[0].add(prev[63]);
                        } else if prevrow >= 0 {
                            let ci = self.cix(prevrow, col) + self.sc * b;
                            self.atomic(ci, prev[63]);
                        }
                    }
                    seg_scan(&mut x, &r);
                    for lid in 0..63 {
                        if r[lid] != r[lid + 1] && r[lid] >= 0 {
                            let ci = self.cix(r[lid], col) + self.sc * b;
                            self.atomic(ci, x[lid]);
                        }
                    }
                    prev_rows = r;
                    prev = x;
                }
                if prev_rows[63] >= 0 {
                    let ci = self.cix(prev_rows[63], col) + self.sc * b;
                    self.atomic(ci, prev[63]);
                }
            }
        }
    }

    // ---- bsrmm ----

    fn bsrmm(&mut self) {
        let (mb, n, kb, bd) = (self.m, self.n, self.k, self.bd);
        if mb == 0 || n == 0 || kb == 0 {
            if bd * mb * n > 0 {
                let rows = if self.ta == NONE { bd * mb } else { bd * kb };
                self.scale(rows, n, self.bc, self.sc);
            }
            return;
        }
        if bd == 1 {
            return self.csrmm_dispatch(CsrAlg::RowSplit);
        }
        if self.skip() {
            return;
        }
        self.per_batch(bd * bd, |e| e.bsralg());
    }

    /// bsrmm_template_bsralg on one batch.
    fn bsralg(&mut self) {
        let (mb, bd) = (self.m, self.bd);
        let nn = self.nn();
        if bd == 2 {
            let avg = (self.nnz - 1) / mb + 1;
            let w = if avg < 16 {
                8
            } else if avg < 32 {
                16
            } else if avg < 64 {
                32
            } else {
                64
            };
            return self.bsr_small(if nn { 8 } else { w }, nn);
        }
        self.bsr_dense(nn, bd <= 32);
    }

    /// Entry (r, c) of block kk.
    fn blk(&self, kk: i64, r: i64, c: i64) -> T {
        let bd = self.bd;
        self.val[(bd * bd * kk + if self.dirrow { bd * r + c } else { bd * c + r }) as usize]
    }

    /// bsrmmnn_small_blockdim_device<64, 8, 2> (nn) and bsrmmnt_small_blockdim_device<64, w, 2>.
    fn bsr_small(&mut self, w: i64, nn: bool) {
        for gr in 0..2 * self.m {
            let (br, lr) = (gr / 2, gr % 2);
            let (rs, re) = (self.p(br) - self.base, self.p(br + 1) - self.base);
            for col in 0..self.n {
                let mut sum = T::zero();
                let mut j = rs;
                while j < re {
                    for i in 0..w {
                        let kk = j + i;
                        let (scol, v0, v1) = if kk < re {
                            (2 * (self.j(kk) - self.base), self.blk(kk, lr, 0), self.blk(kk, lr, 1))
                        } else {
                            (0, T::zero(), T::zero())
                        };
                        let (b0, b1) = if nn {
                            (self.bv(scol + col * self.ldb), self.bv(scol + 1 + col * self.ldb))
                        } else {
                            (self.bv(col + self.ldb * scol), self.bv(col + self.ldb * (1 + scol)))
                        };
                        sum = v0.fma(b0, sum);
                        sum = v1.fma(b1, sum);
                    }
                    j += w;
                }
                let ci = self.cix(gr, col);
                self.put(ci, sum);
            }
        }
    }

    /// bsrmm_large_blockdim_device_ext (ext) and bsrmm_general_blockdim_device<32, 32>.
    fn bsr_dense(&mut self, nn: bool, ext: bool) {
        let bd = self.bd;
        let bget = |e: &Self, r: i64, c: i64| e.bv(if nn { r + c * e.ldb } else { c + e.ldb * r });
        for br in 0..self.m {
            let (rs, re) = (self.p(br) - self.base, self.p(br + 1) - self.base);
            for r in 0..bd {
                for col in 0..self.n {
                    let mut sum = T::zero();
                    for kk in rs..re {
                        let bcol = self.j(kk) - self.base;
                        if ext {
                            for j in 0..bd {
                                sum = self.blk(kk, r, j).fma(bget(self, bd * bcol + j, col), sum);
                            }
                        } else {
                            let mut y = 0;
                            while y < bd {
                                for j in 0..32 {
                                    let a = if j + y < bd { self.blk(kk, r, j + y) } else { T::zero() };
                                    let bb = if j + y < bd { bget(self, bd * bcol + j + y, col) } else { T::zero() };
                                    sum = a.fma(bb, sum);
                                }
                                y += 32;
                            }
                        }
                    }
                    let ci = self.cix(br * bd + r, col);
                    self.put(ci, sum);
                }
            }
        }
    }

    /// bellmm_general_blockdim_device<32, 32>.
    fn bellmm(&mut self) {
        let (mb, n, bd) = (self.m, self.n, self.bd);
        if mb == 0 || n == 0 || self.k == 0 || self.ell == 0 || self.skip() {
            return;
        }
        let bcol_major = (self.tb == NONE && self.b_col) || (self.tb != NONE && !self.b_col);
        let width = self.ell / bd;
        for br in 0..mb {
            for r in 0..bd {
                for col in 0..n {
                    let mut sum = T::zero();
                    for j in 0..width {
                        let e = j * mb + br;
                        let bcol = self.j(e) - self.base;
                        if bcol < 0 {
                            continue;
                        }
                        let mut y = 0;
                        while y < bd {
                            for l in 0..32 {
                                let ok = l + y < bd;
                                let a = if ok { self.blk(e, r, l + y) } else { T::zero() };
                                let row = bd * bcol + l + y;
                                let bi = if bcol_major { row + col * self.ldb } else { col + self.ldb * row };
                                let bb = if ok { self.b[bi as usize] } else { T::zero() };
                                sum = a.conj_if(self.ca).fma(bb.conj_if(self.cb), sum);
                            }
                            y += 32;
                        }
                    }
                    let ci = self.cix(br * bd + r, col);
                    self.put(ci, sum);
                }
            }
        }
    }
}

// ---- the cases on the device ----

fn complex(t: u32) -> bool {
    t == dt::C32 || t == dt::C64
}

fn isz(it: u32) -> i64 {
    if it == I64 { 8 } else { 4 }
}

fn up256(x: i64) -> i64 {
    ((x - 1) / 256 + 1) * 256
}

/// A value of type `t`: a small integer (both parts for a complex type) when `exact`, else a random one.
fn value(r: &mut Rng, t: u32, exact: bool) -> [f64; 2] {
    if !exact {
        return r.value(t);
    }
    let mut i = || r.below(7) as f64 - 3.0;
    if complex(t) { [i(), i()] } else { [i(), 0.0] }
}

/// The rows of a `rows` x `cols` pattern for each of `batches` batches: sorted distinct columns, at most `maxlen`
/// per row; every batch has as many entries (batch q's row lengths are batch 0's rotated). `long`: rows of about
/// `maxlen` entries, else mixed (empty, short, middling and long rows).
fn pattern(rows: i64, cols: i64, maxlen: i64, batches: i64, long: bool, r: &mut Rng) -> Vec<Vec<Vec<i64>>> {
    let maxlen = maxlen.min(cols).max(0);
    let lens: Vec<i64> = (0..rows)
        .map(|_| {
            if maxlen == 0 {
                return 0;
            }
            if long {
                return maxlen - r.below((maxlen / 4 + 1) as u64) as i64;
            }
            match r.below(10) {
                0 | 1 => 0,
                2..=6 => 1 + r.below(maxlen.min(9) as u64) as i64,
                7 | 8 => 1 + r.below(maxlen.min(40) as u64) as i64,
                _ => maxlen - r.below((maxlen / 4 + 1) as u64) as i64,
            }
        })
        .collect();
    (0..batches)
        .map(|q| {
            (0..rows)
                .map(|i| {
                    let l = lens[((i + 7 * q) % rows.max(1)) as usize];
                    let mut all: Vec<i64> = (0..cols).collect();
                    for x in 0..l as usize {
                        let y = x + r.below((cols as usize - x) as u64) as usize;
                        all.swap(x, y);
                    }
                    let mut pick = all[..l as usize].to_vec();
                    pick.sort();
                    pick
                })
                .collect()
        })
        .collect()
}

fn idx_bytes(it: u32, v: &[i64]) -> Vec<u8> {
    if it == I64 {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    } else {
        v.iter().flat_map(|&x| (x as i32).to_le_bytes()).collect()
    }
}

fn dev(bytes: &[u8]) -> *mut c_void {
    cuda::upload(bytes) as *mut c_void
}

/// What rocSPARSE's kernels see of a case, its host data, and the descriptors made of it.
struct Built<T> {
    em: Em<T>,
    a: rocsparse_spmat_descr,
    b: rocsparse_dnmat_descr,
    c: rocsparse_dnmat_descr,
    pc: *mut c_void,
    clen: usize,
    alpha: [f64; 2],
    beta: [f64; 2],
    /// Dense A per batch (rows x columns of the descriptor, row major), B's and C's values.
    dense: Vec<Vec<T>>,
    rows: i64,
    cols: i64,
    keep: Vec<*mut c_void>,
}

fn build<T: Am>(cs: &Case) -> Built<T> {
    let mut r = Rng::new(cs.seed);
    let (ba, bb, bc) = cs.batches;
    let (bd, dirrow) = match cs.fmt {
        Fmt::Bsr(bd, d) | Fmt::Bell(bd, d) => (bd, d),
        _ => (1, true),
    };
    let blocked = matches!(cs.fmt, Fmt::Bsr(..) | Fmt::Bell(..));
    let (rows, cols) = if blocked { (cs.m * bd, cs.k * bd) } else { (cs.m, cs.k) };
    let bsz = (bd * bd) as usize;
    let long = cs.maxlen < 0;
    let maxlen = cs.maxlen.abs();
    // The pattern's rows: A's (block) rows, or its columns for CSC.
    let (urows, ucols) = if cs.fmt == Fmt::Csc { (cs.k, cs.m) } else { (cs.m, cs.k) };
    let pat = pattern(urows, ucols, maxlen, ba, long, &mut r);
    let nnz: i64 = pat[0].iter().map(|x| x.len() as i64).sum();
    let base = cs.base;
    let mut keep = Vec::new();
    let mut em_ptr = Vec::new();
    let em_ind: Vec<i64>;
    let mut vals: Vec<[f64; 2]> = Vec::new();
    let (mut sa, mut sv) = (0, 0);
    let mut dense = vec![vec![T::zero(); (rows * cols) as usize]; ba as usize];
    let mut ell = 0;
    let mut d: rocsparse_spmat_descr = null_mut();
    let it = cs.it;
    match cs.fmt {
        Fmt::Csr | Fmt::Csc | Fmt::Bsr(..) | Fmt::Coo => {
            let so = urows + 1 + 2;
            let svs = nnz + 3;
            if ba > 1 {
                (sa, sv) = (so, svs);
            }
            let coo = cs.fmt == Fmt::Coo;
            let (mut offs, mut ri, mut ci) = (Vec::new(), Vec::new(), Vec::new());
            for q in 0..ba as usize {
                let mut o = vec![base];
                for (i, row) in pat[q].iter().enumerate() {
                    o.push(o[i] + row.len() as i64);
                    for &c in row {
                        ri.push(i as i64 + base);
                        ci.push(c + base);
                        for _ in 0..bsz {
                            vals.push(value(&mut r, cs.at, cs.exact));
                        }
                    }
                }
                if ba > 1 {
                    o.resize(so as usize, base);
                    ri.resize((svs * (q as i64 + 1)) as usize, base);
                    ci.resize((svs * (q as i64 + 1)) as usize, base);
                    vals.resize(svs as usize * bsz * (q + 1), [0.0, 0.0]);
                }
                offs.extend(o);
            }
            if vals.is_empty() {
                vals.push([0.0, 0.0]);
            }
            let pv = dev(&enc(cs.at, &vals));
            if coo {
                let (pr, pcol) = (dev(&idx_bytes(it, &ri)), dev(&idx_bytes(it, &ci)));
                keep.extend([pr, pcol]);
                ok!(rocsparse_create_coo_descr(&mut d, rows, cols, nnz, pr, pcol, pv, it, base as u32, cs.at));
                if ba > 1 {
                    ok!(rocsparse_coo_set_strided_batch(d, ba as i32, svs));
                }
                (em_ptr, em_ind) = (ri, ci);
            } else {
                let (po, pi) = (dev(&idx_bytes(cs.it, &offs)), dev(&idx_bytes(cs.jt, &ci)));
                keep.extend([po, pi]);
                let (b32, at) = (base as u32, cs.at);
                match cs.fmt {
                    Fmt::Csr => {
                        ok!(rocsparse_create_csr_descr(&mut d, rows, cols, nnz, po, pi, pv, it, cs.jt, b32, at))
                    }
                    Fmt::Csc => {
                        ok!(rocsparse_create_csc_descr(&mut d, rows, cols, nnz, po, pi, pv, it, cs.jt, b32, at))
                    }
                    _ => {
                        let dir = if dirrow { 0 } else { 1 };
                        ok!(rocsparse_create_bsr_descr(
                            &mut d, cs.m, cs.k, nnz, dir, bd, po, pi, pv, it, cs.jt, b32, at
                        ));
                    }
                }
                if ba > 1 {
                    ok!(rocsparse_csr_set_strided_batch(d, ba as i32, so, svs));
                }
                (em_ptr, em_ind) = (offs, ci);
            }
            keep.push(pv);
        }
        Fmt::Bell(..) => {
            let w = maxlen.min(cs.k);
            ell = w * bd;
            let mut ci = vec![-1 + base; (cs.m * w) as usize];
            for (i, row) in pat[0].iter().enumerate() {
                for (j, &c) in row.iter().take(w as usize).enumerate() {
                    ci[j * cs.m as usize + i] = c + base;
                }
            }
            for _ in 0..cs.m * w * bd * bd {
                vals.push(value(&mut r, cs.at, cs.exact));
            }
            if vals.is_empty() {
                vals.push([0.0, 0.0]);
            }
            let (pi, pv) = (dev(&idx_bytes(it, &ci)), dev(&enc(cs.at, &vals)));
            keep.extend([pi, pv]);
            let dir = if dirrow { 0 } else { 1 };
            ok!(rocsparse_create_bell_descr(&mut d, rows, cols, dir, bd, ell, pi, pv, it, base as u32, cs.at));
            em_ind = ci;
        }
    }
    let val = load::<T>(cs.at, &enc(cs.at, &vals));
    // Dense A for the plain product.
    for q in 0..ba as usize {
        let mut put = |i: i64, j: i64, v: T| dense[q][(i * cols + j) as usize] = v;
        match cs.fmt {
            Fmt::Bell(..) => {
                for e in 0..em_ind.len() {
                    let bcol = em_ind[e] - base;
                    if bcol < 0 {
                        continue;
                    }
                    let br = e as i64 % cs.m;
                    for x in 0..bd {
                        for y in 0..bd {
                            let o = if dirrow { bd * x + y } else { bd * y + x };
                            put(br * bd + x, bcol * bd + y, val[e * bsz + o as usize]);
                        }
                    }
                }
            }
            _ => {
                let mut kk = (sv * q as i64) as usize;
                for (i, row) in pat[q].iter().enumerate() {
                    for &c in row {
                        for x in 0..bd {
                            for y in 0..bd {
                                let o = if dirrow { bd * x + y } else { bd * y + x };
                                let v = val[kk * bsz + o as usize];
                                if cs.fmt == Fmt::Csc {
                                    put(c, i as i64, v)
                                } else {
                                    put(i as i64 * bd + x, c * bd + y, v)
                                }
                            }
                        }
                        kk += 1;
                    }
                }
            }
        }
    }
    // B and C.
    let inner = if cs.ta == NONE { cols } else { rows };
    let crows = if cs.ta == NONE { rows } else { cols };
    let n = cs.n;
    let (brs, bcs) = if cs.tb == NONE { (inner, n) } else { (n, inner) };
    let ldb = ((if cs.b_col { brs } else { bcs }) + cs.pad).max(1);
    let bsize = ldb * if cs.b_col { bcs } else { brs };
    let sb = if bb > 1 { bsize + 5 } else { 0 };
    let blen = ((bb - 1) * sb + bsize).max(1) as usize;
    let bvals: Vec<[f64; 2]> = (0..blen).map(|_| value(&mut r, cs.at, cs.exact)).collect();
    let ldc = ((if cs.c_col { crows } else { n }) + cs.pad).max(1);
    let csize = ldc * if cs.c_col { n } else { crows };
    let sc = if bc > 1 { csize + 3 } else { 0 };
    let clen = ((bc - 1) * sc + csize).max(1) as usize;
    let cvals: Vec<[f64; 2]> = (0..clen).map(|_| value(&mut r, cs.t, cs.exact)).collect();
    let ord = |col: bool| if col { rocsparse_order_column } else { rocsparse_order_row };
    let (pb, pc) = (dev(&enc(cs.at, &bvals)), dev(&enc(cs.t, &cvals)));
    keep.push(pb);
    let (mut db, mut dc) = (null_mut(), null_mut());
    ok!(rocsparse_create_dnmat_descr(&mut db, brs, bcs, ldb, pb, cs.at, ord(cs.b_col)));
    ok!(rocsparse_create_dnmat_descr(&mut dc, crows, n, ldc, pc, cs.t, ord(cs.c_col)));
    if bb > 1 {
        ok!(rocsparse_dnmat_set_strided_batch(db, bb as i32, sb));
    }
    if bc > 1 {
        ok!(rocsparse_dnmat_set_strided_batch(dc, bc as i32, sc));
    }
    let scal = |r: &mut Rng, s: Option<[f64; 2]>| s.unwrap_or_else(|| value(r, cs.t, cs.exact));
    let (alpha, beta) = (scal(&mut r, cs.alpha), scal(&mut r, cs.beta));
    let one = |v: [f64; 2]| load::<T>(cs.t, &enc(cs.t, &[v]))[0];
    let mut em = Em {
        m: cs.m,
        n,
        k: cs.k,
        nnz,
        ptr: em_ptr,
        ind: em_ind,
        val,
        base,
        sa,
        sv,
        b: load::<T>(cs.at, &enc(cs.at, &bvals)),
        ldb,
        sb,
        c: load::<T>(cs.t, &enc(cs.t, &cvals)),
        ldc,
        sc,
        colc: cs.c_col,
        ca: cs.ta == CT,
        cb: cs.tb == CT,
        alpha: one(alpha),
        beta: one(beta),
        bd,
        dirrow,
        ell,
        ta: cs.ta,
        tb: cs.tb,
        b_col: cs.b_col,
        bc,
        device: cs.device,
        segtails: Vec::new(),
    };
    if cs.fmt == Fmt::Csc {
        // cscmm: A^T as CSR.
        (em.m, em.k) = (cs.k, cs.m);
        em.ta = if cs.ta == NONE { TR } else { NONE };
    }
    if !complex(cs.t) {
        (em.ca, em.cb) = (false, false);
    }
    Built { em, a: d, b: db, c: dc, pc, clen, alpha, beta, dense, rows, cols, keep }
}

/// The csrmm algorithm of rocsparse_spmm's alg.
fn csr_alg(alg: u32) -> CsrAlg {
    match alg {
        rocsparse_spmm_alg_csr_nnz_split => CsrAlg::NnzSplit,
        rocsparse_spmm_alg_csr_merge_path => CsrAlg::Merge,
        _ => CsrAlg::RowSplit,
    }
}

fn coo_alg(alg: u32) -> CooAlg {
    match alg {
        rocsparse_spmm_alg_coo_segmented => CooAlg::Segmented,
        rocsparse_spmm_alg_coo_segmented_atomic => CooAlg::SegmentedAtomic,
        _ => CooAlg::Atomic,
    }
}

/// rocSPARSE's buffer size of the case.
fn want_size(cs: &Case, em: &Em<impl Am>) -> usize {
    let (m, n, k, nnz) = (em.m, em.n, em.k, em.nnz);
    let tsz = dsize(cs.t) as i64;
    let size = match cs.fmt {
        Fmt::Csr | Fmt::Csc if m != 0 && n != 0 && k != 0 && em.ta == NONE => match csr_alg(cs.alg) {
            CsrAlg::NnzSplit => {
                let nb = (nnz - 1) / 256 + 1;
                let j = isz(cs.jt);
                j * up256(nb + 1) + j * up256(nb) + tsz * up256(nb * n)
            }
            CsrAlg::Merge => 16 * up256((m + nnz - 1) / 256 + 1),
            CsrAlg::RowSplit => 0,
        },
        Fmt::Coo if m != 0 && n != 0 && k != 0 && coo_alg(cs.alg) == CooAlg::Segmented => {
            let nb = (nnz - 1) / 1024 + 1;
            256 + up256(isz(cs.it) * nb * em.bc) + up256(tsz * nb * n * em.bc)
        }
        _ => 0,
    };
    size as usize
}

/// The emulation of the case.
fn emulate<T: Am>(cs: &Case, em: &mut Em<T>) {
    match cs.fmt {
        Fmt::Csr | Fmt::Csc => em.csrmm(csr_alg(cs.alg)),
        Fmt::Coo => em.coomm(coo_alg(cs.alg)),
        Fmt::Bsr(..) => em.bsrmm(),
        Fmt::Bell(..) => em.bellmm(),
    }
}

/// Whether rocSPARSE computes the case without atomic additions of floating values.
fn deterministic(cs: &Case, em: &Em<impl Am>) -> bool {
    let nn = em.nn();
    match cs.fmt {
        Fmt::Csr | Fmt::Csc | Fmt::Bsr(1, _) => {
            em.ta == NONE
                && match csr_alg(cs.alg) {
                    _ if matches!(cs.fmt, Fmt::Bsr(..)) => true,
                    CsrAlg::RowSplit => true,
                    CsrAlg::NnzSplit => nn,
                    CsrAlg::Merge => false,
                }
        }
        Fmt::Coo => em.ta == NONE && coo_alg(cs.alg) == CooAlg::Segmented,
        _ => true,
    }
}

/// The batches of C the case computes: every one, but none for bellmm's quick return and bsrmm's of an empty
/// A x B.
fn computed(cs: &Case, em: &Em<impl Am>) -> i64 {
    let empty = em.m == 0 || em.n == 0 || em.k == 0;
    match cs.fmt {
        // bellmm's quick return leaves C alone; the others scale every batch of C.
        Fmt::Bell(..) if empty || em.ell == 0 => 0,
        // bsrmm_quickreturn scales C when its A x B size (block rows times n) is not 0, whatever trans_A.
        Fmt::Bsr(..) if empty => {
            if em.m * em.n > 0 {
                em.bc
            } else {
                0
            }
        }
        _ => em.bc,
    }
}

/// The plain product alpha op(A) op(B) + beta C for the batches the case computes, in f64 pairs, with the sum of
/// the terms' magnitudes of each entry (for a tolerance).
fn plain<T: Am>(cs: &Case, bl: &Built<T>, c0: &[T]) -> (Vec<[f64; 2]>, Vec<f64>) {
    let em = &bl.em;
    let (rows, cols, n) = (bl.rows, bl.cols, cs.n);
    let (inner, crows) = if cs.ta == NONE { (cols, rows) } else { (rows, cols) };
    let mut out: Vec<[f64; 2]> = c0.iter().map(|x| x.c2()).collect();
    let mut mag = vec![0.0; out.len()];
    let mul = |a: [f64; 2], b: [f64; 2]| [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]];
    let cj = |a: [f64; 2], c: bool| if c && complex(cs.t) { [a[0], -a[1]] } else { a };
    let abs = |a: [f64; 2]| a[0].abs() + a[1].abs();
    let conj_b = cs.tb == CT;
    let (ba, bb) = (cs.batches.0, cs.batches.1);
    for q in 0..computed(cs, em) {
        let da = &bl.dense[if ba == 1 { 0 } else { q as usize }];
        let opa = |i: i64, l: i64| {
            let v = if cs.ta == NONE { da[(i * cols + l) as usize] } else { da[(l * cols + i) as usize] };
            cj(v.c2(), cs.ta == CT)
        };
        let sbq = if bb == 1 { 0 } else { q * em.sb };
        let opb = |l: i64, j: i64| {
            let (r, c) = if cs.tb == NONE { (l, j) } else { (j, l) };
            let i = if cs.b_col { r + c * em.ldb } else { r * em.ldb + c };
            cj(em.b[(i + sbq) as usize].c2(), conj_b)
        };
        let (alpha, beta) = (em.alpha.c2(), em.beta.c2());
        for i in 0..crows {
            for j in 0..n {
                let (mut s, mut m) = ([0.0, 0.0], 0.0);
                for l in 0..inner {
                    let (a, b) = (opa(i, l), opb(l, j));
                    let p = mul(a, b);
                    s = [s[0] + p[0], s[1] + p[1]];
                    m += abs(a) * abs(b);
                }
                let ci = (em.cix(i, j) + q * em.sc) as usize;
                let x = mul(alpha, s);
                let y = if beta == [0.0, 0.0] { [0.0, 0.0] } else { mul(beta, out[ci]) };
                mag[ci] = abs(alpha) * m + abs(beta) * abs(out[ci]);
                out[ci] = [x[0] + y[0], x[1] + y[1]];
            }
        }
    }
    (out, mag)
}

/// The relative precision of compute type `t`.
fn eps(t: u32) -> f64 {
    match t {
        dt::F32 | dt::C32 => 1e-6,
        dt::I32 => 0.0,
        _ => 1e-15,
    }
}

/// Runs the case (through stream capture and one replay when `capture`) and compares it with the emulation.
fn run_case(h: rocsparse_handle, cs: &Case, capture: bool) {
    match cs.t {
        dt::F32 => go::<f32>(h, cs, capture),
        dt::F64 => go::<f64>(h, cs, capture),
        dt::C32 => go::<C32>(h, cs, capture),
        dt::C64 => go::<C64>(h, cs, capture),
        dt::I32 => go::<i32>(h, cs, capture),
        t => panic!("compute type {t}"),
    }
}

fn set_device_mode(h: rocsparse_handle, on: bool) {
    let mode = if on { rocsparse_pointer_mode_::rocsparse_pointer_mode_device } else { 0 };
    ok!(rocsparse_set_pointer_mode(h, mode));
}

fn go<T: Am>(h: rocsparse_handle, cs: &Case, capture: bool) {
    let mut bl = build::<T>(cs);
    let what = format!("{cs:?}");
    let (pa, pb): (*const c_void, *const c_void);
    let (ha, hb) = (enc(cs.t, &[bl.alpha]), enc(cs.t, &[bl.beta]));
    if cs.device {
        let (da, db) = (dev(&ha), dev(&hb));
        bl.keep.extend([da, db]);
        (pa, pb) = (da, db);
    } else {
        (pa, pb) = (ha.as_ptr().cast(), hb.as_ptr().cast());
    }
    set_device_mode(h, cs.device);
    let call = |stage: u32, size: &mut usize, buf: *mut c_void| unsafe {
        rocsparse_spmm(h, cs.ta, cs.tb, pa, bl.a, bl.b, pb, bl.c, cs.t, cs.alg, stage, size, buf)
    };
    // A captured compute runs on its own stream, which the preprocess (merge path's coordinates, nnz split's row
    // limits) runs on before it: a non-blocking stream does not wait for work on another.
    let captured = capture.then(|| stream(h));
    let mut size = 0usize;
    assert_eq!(call(rocsparse_spmm_stage_buffer_size, &mut size, null_mut()), 0, "{what}: buffer size");
    assert_eq!(size, want_size(cs, &bl.em), "{what}: buffer size");
    let mut bytes = vec![0u8; size.max(1)];
    if cs.junk {
        let (j, nb) = (isz(cs.jt), (bl.em.nnz - 1) / 256 + 1);
        bytes[(j * up256(nb + 1) + j * up256(nb)) as usize..].fill(0x40);
    }
    let guard = [0xa5; 256];
    let end = bytes.len();
    if cs.guard {
        assert_ne!(size, 0, "{what}: no workspace to check");
        bytes.extend_from_slice(&guard);
    }
    let buf = dev(&bytes);
    assert_eq!(call(rocsparse_spmm_stage_preprocess, &mut size, buf), 0, "{what}: preprocess");
    if let Some(s) = captured {
        let e = record(s, &what, || assert_eq!(call(rocsparse_spmm_stage_compute, &mut size, buf), 0, "{what}"));
        replay(e, s);
        finish(h, e, s);
    } else {
        assert_eq!(call(rocsparse_spmm_stage_compute, &mut size, buf), 0, "{what}: compute");
    }
    set_device_mode(h, false);
    let got = load::<T>(cs.t, &cuda::download::<u8>(bl.pc as u64, bl.clen * dsize(cs.t)));
    let c0 = bl.em.c.clone();
    emulate(cs, &mut bl.em);
    let want = &bl.em.c;
    // The emulation against the plain product.
    let (plain, mag) = plain(cs, &bl, &c0);
    for i in 0..want.len() {
        let (w, p) = (want[i].c2(), plain[i]);
        let e = (w[0] - p[0]).abs() + (w[1] - p[1]).abs();
        assert!(e <= 64.0 * eps(cs.t) * mag[i] + 1e-300, "{what}: emulation [{i}] {w:?}, plain {p:?}");
    }
    let bitwise = cs.exact || cs.t == dt::I32 || deterministic(cs, &bl.em);
    for i in 0..want.len() {
        if bitwise {
            assert!(got[i].same(want[i]), "{what}: [{i}] got {:?}, want {:?}", got[i], want[i]);
        } else {
            let (g, w) = (got[i].c2(), want[i].c2());
            let e = (g[0] - w[0]).abs() + (g[1] - w[1]).abs();
            assert!(e <= 64.0 * eps(cs.t) * mag[i] + 1e-300, "{what}: [{i}] got {g:?}, want {w:?}");
        }
    }
    unsafe {
        rocsparse_destroy_spmat_descr(bl.a);
        rocsparse_destroy_dnmat_descr(bl.b);
        rocsparse_destroy_dnmat_descr(bl.c);
    }
    if cs.guard {
        assert_eq!(&cuda::download::<u8>(buf as u64, bytes.len())[end..], &guard, "{what}: workspace guard");
    } else {
        cuda::free(buf as u64);
    }
    for p in bl.keep {
        cuda::free(p as u64);
    }
}

// ---- stream capture (as rocsparse_capture.rs does it) ----

const MEM_ALLOC: i32 = 10;
const MEM_FREE: i32 = 11;
const HOST_NODE: i32 = 3;

fn stream(h: rocsparse_handle) -> *mut c_void {
    let d = driver().unwrap();
    let mut s = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut s, 1) }, CUDA_SUCCESS);
    ok!(rocsparse_set_stream(h, s as hipStream_t));
    s.cast()
}

/// The executable graph of what `f` does on `s`, captured in thread-local mode: no synchronization, allocation,
/// free or host node.
fn record(s: *mut c_void, what: &str, f: impl FnOnce()) -> *mut c_void {
    let d = driver().unwrap();
    let s = s.cast();
    assert_eq!(unsafe { (d.cuStreamBeginCapture_v2)(s, 1) }, CUDA_SUCCESS);
    f();
    let mut g = null_mut();
    assert_eq!(unsafe { (d.cuStreamEndCapture)(s, &mut g) }, CUDA_SUCCESS, "{what}: capture");
    let mut n = 0usize;
    assert_eq!(unsafe { (d.cuGraphGetNodes)(g, null_mut(), &mut n) }, CUDA_SUCCESS);
    let mut nodes = vec![null_mut(); n];
    assert_eq!(unsafe { (d.cuGraphGetNodes)(g, nodes.as_mut_ptr(), &mut n) }, CUDA_SUCCESS);
    for &node in &nodes {
        let mut t = 0;
        assert_eq!(unsafe { (d.cuGraphNodeGetType)(node, &mut t) }, CUDA_SUCCESS);
        assert!(![MEM_ALLOC, MEM_FREE, HOST_NODE].contains(&t), "{what}: a node of type {t}");
    }
    let mut e = null_mut();
    assert_eq!(unsafe { (d.cuGraphInstantiateWithFlags)(&mut e, g, 0) }, CUDA_SUCCESS);
    assert_eq!(unsafe { (d.cuGraphDestroy)(g) }, CUDA_SUCCESS);
    e.cast()
}

fn replay(e: *mut c_void, s: *mut c_void) {
    let d = driver().unwrap();
    unsafe {
        assert_eq!((d.cuGraphLaunch)(e.cast(), s.cast()), CUDA_SUCCESS);
        assert_eq!((d.cuStreamSynchronize)(s.cast()), CUDA_SUCCESS);
    }
}

fn finish(h: rocsparse_handle, e: *mut c_void, s: *mut c_void) {
    let d = driver().unwrap();
    unsafe {
        assert_eq!((d.cuGraphExecDestroy)(e.cast()), CUDA_SUCCESS);
        ok!(rocsparse_set_stream(h, null_mut()));
        assert_eq!((d.cuStreamDestroy_v2)(s.cast()), CUDA_SUCCESS);
    }
}

// ---- the tests ----

/// The capture test holds it exclusively, the others shared: nothing else runs on the device while a stream is
/// captured.
static DEVICE: std::sync::RwLock<()> = std::sync::RwLock::new(());

fn shared() -> std::sync::RwLockReadGuard<'static, ()> {
    DEVICE.read().unwrap_or_else(|e| e.into_inner())
}

/// The algorithms of a format.
fn algs(fmt: Fmt) -> Vec<u32> {
    match fmt {
        Fmt::Csr | Fmt::Csc => vec![
            rocsparse_spmm_alg_default,
            rocsparse_spmm_alg_csr,
            rocsparse_spmm_alg_csr_row_split,
            rocsparse_spmm_alg_csr_nnz_split,
            rocsparse_spmm_alg_csr_merge_path,
        ],
        Fmt::Coo => vec![
            rocsparse_spmm_alg_default,
            rocsparse_spmm_alg_coo_atomic,
            rocsparse_spmm_alg_coo_segmented,
            rocsparse_spmm_alg_coo_segmented_atomic,
        ],
        Fmt::Bsr(..) => vec![rocsparse_spmm_alg_default, rocsparse_spmm_alg_bsr],
        Fmt::Bell(..) => vec![rocsparse_spmm_alg_default, rocsparse_spmm_alg_bell],
    }
}

/// Index types, base, pointer mode and batches, rotated by q.
fn rotate(cs: &mut Case, q: usize) {
    let idx = [(I32, I32), (I64, I32), (I64, I64)][q % 3];
    (cs.it, cs.jt) = idx;
    if matches!(cs.fmt, Fmt::Coo | Fmt::Bell(..)) {
        cs.jt = cs.it;
    }
    cs.base = (q / 3 % 2) as i64;
    cs.device = q / 2 % 2 == 1;
    let batched = !matches!(cs.fmt, Fmt::Bell(..));
    cs.batches = if batched { [(1, 1, 1), (1, 2, 2), (2, 1, 2), (3, 3, 3)][q / 5 % 4] } else { (1, 1, 1) };
    cs.pad = (q % 2) as i64;
    cs.exact = (q / 7).is_multiple_of(2);
}

fn formats() -> Vec<Fmt> {
    vec![
        Fmt::Csr,
        Fmt::Csc,
        Fmt::Coo,
        Fmt::Bsr(1, true),
        Fmt::Bsr(2, true),
        Fmt::Bsr(2, false),
        Fmt::Bsr(3, false),
        Fmt::Bsr(7, true),
        Fmt::Bsr(17, false),
        Fmt::Bsr(40, true),
        Fmt::Bell(2, true),
        Fmt::Bell(5, false),
        Fmt::Bell(33, true),
    ]
}

/// Every format, algorithm, operation on A and B, and precision, with the orders of B and C, index types, base,
/// pointer mode, batches, scalars and sizes rotated.
#[test]
fn every_combination_matches_the_emulation() {
    let _device = shared();
    let Some(h) = setup() else { return };
    let mut q = 0usize;
    let ns = [1, 5, 8, 17, 33, 47, 71, 3];
    for fmt in formats() {
        let blocked = matches!(fmt, Fmt::Bsr(..) | Fmt::Bell(..));
        let bd = match fmt {
            Fmt::Bsr(bd, _) | Fmt::Bell(bd, _) => bd,
            _ => 1,
        };
        let (m, k) = if blocked { ((60 / bd).clamp(2, 7), (50 / bd).clamp(2, 6)) } else { (37, 29) };
        for alg in algs(fmt) {
            for ta in OPS {
                if blocked && bd > 1 && ta != NONE {
                    continue;
                }
                for tb in OPS {
                    // The orders of B and C rotate with the precision: each precision meets each order pair.
                    for (pi, &t) in PRECISIONS.iter().enumerate() {
                        {
                            q += 1;
                            let orders = [(true, true), (false, true), (true, false), (false, false)];
                            let (b_col, c_col) = orders[(pi + q / 8) % 4];
                            let n = if bd >= 17 { ns[q % 3] } else { ns[(q + pi) % ns.len()] };
                            let mut cs = Case::new(fmt, alg, t, m, k, n);
                            (cs.ta, cs.tb, cs.b_col, cs.c_col) = (ta, tb, b_col, c_col);
                            cs.maxlen = if fmt == Fmt::Bell(33, true) { 2 } else { k };
                            cs.seed = q as u64;
                            let scal = [None, Some([0.0, 0.0]), Some([1.0, 0.0])];
                            (cs.alpha, cs.beta) = (scal[q / 11 % 2], scal[q / 3 % 3]);
                            rotate(&mut cs, q);
                            run_case(h, &cs, false);
                        }
                    }
                }
            }
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn mixed_precision_odd_spmm_keeps_the_queried_workspace_bounds() {
    let _device = shared();
    let Some(h) = setup() else { return };
    for algorithm in [rocsparse_spmm_alg_csr_nnz_split, rocsparse_spmm_alg_csr_merge_path] {
        for input in [dt::F16, dt::BF16] {
            let mut cs = Case::new(Fmt::Csr, algorithm, (dt::F32, input), 37, 29, 17);
            cs.b_col = false;
            cs.pad = 7;
            cs.guard = true;
            run_case(h, &cs, false);
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

/// Column counts that select each kernel variant of each algorithm (and its remainders), A x B and A^T B.
#[test]
fn column_counts_select_every_kernel() {
    let _device = shared();
    let Some(h) = setup() else { return };
    let mut ns: Vec<i64> = (1..=80).collect();
    ns.extend([96, 127, 128, 130, 191, 192, 200, 255, 256, 257, 300, 330]);
    let mut q = 0usize;
    for fmt in [Fmt::Csr, Fmt::Coo] {
        for alg in algs(fmt).into_iter().skip(if fmt == Fmt::Csr { 2 } else { 1 }) {
            for &n in &ns {
                for (tb, b_col) in [(NONE, true), (NONE, false)] {
                    q += 1;
                    let t = [(dt::F64, dt::F64), (dt::C32, dt::C32)][q % 2];
                    let mut cs = Case::new(fmt, alg, t, 23, 31, n);
                    (cs.tb, cs.b_col, cs.c_col, cs.seed) = (tb, b_col, q.is_multiple_of(3), 1000 + q as u64);
                    cs.maxlen = 31;
                    cs.exact = q.is_multiple_of(2);
                    cs.pad = (q % 2) as i64;
                    cs.base = (q / 2 % 2) as i64;
                    if n <= 40 && q.is_multiple_of(5) {
                        cs.ta = TR;
                    }
                    run_case(h, &cs, false);
                }
            }
        }
    }
    // BSR's kernels: the small ones' wavefront sizes by the average blocks per row, the others by block size.
    for (bd, maxlen) in [(2, 3), (2, 20), (2, 40), (2, 100), (4, 5), (8, 5), (16, 3), (32, 2), (33, 2), (64, 2)] {
        for (tb, b_col) in [(NONE, true), (NONE, false)] {
            for n in [1, 7, 33, 70] {
                q += 1;
                let mb = if maxlen >= 20 { 3 } else { 5 };
                let kb = if bd == 2 { maxlen.max(4) } else { 6 };
                let mut cs =
                    Case::new(Fmt::Bsr(bd, q.is_multiple_of(2)), rocsparse_spmm_alg_bsr, (dt::F64, dt::F64), mb, kb, n);
                (cs.tb, cs.b_col, cs.seed, cs.maxlen) = (tb, b_col, 5000 + q as u64, -maxlen);
                run_case(h, &cs, false);
            }
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

/// Long rows, many blocks of nonzeros: merge path's rows across blocks, nnz split's and the segmented COO
/// algorithm's block reductions, the segmented atomic one's chunks.
#[test]
fn long_rows_and_many_blocks() {
    let _device = shared();
    let Some(h) = setup() else { return };
    let mut q = 0;
    for fmt in [Fmt::Csr, Fmt::Csc, Fmt::Coo] {
        for alg in algs(fmt).into_iter().skip(if fmt == Fmt::Coo { 1 } else { 2 }) {
            for (n, ta, tb, b_col) in
                [(1, NONE, NONE, true), (3, NONE, TR, true), (9, NONE, NONE, false), (70, TR, NONE, true)]
            {
                q += 1;
                let mut cs = Case::new(fmt, alg, [(dt::F64, dt::F64), (dt::C64, dt::C64)][q % 2], 300, 600, n);
                (cs.ta, cs.tb, cs.b_col, cs.seed, cs.maxlen) = (ta, tb, b_col, 7000 + q as u64, 600);
                cs.exact = q % 2 == 1;
                run_case(h, &cs, false);
            }
        }
    }
    // More than 1024 blocks of 256 nonzeros: nnz split's block reduction in several rounds.
    for (alg, b_col) in [(rocsparse_spmm_alg_csr_nnz_split, true), (rocsparse_spmm_alg_csr_merge_path, false)] {
        let mut cs = Case::new(Fmt::Csr, alg, (dt::F32, dt::F32), 1100, 400, 2);
        (cs.maxlen, cs.b_col, cs.seed) = (-400, b_col, 7900);
        run_case(h, &cs, false);
    }
    ok!(rocsparse_destroy_handle(h));
}

/// Device pointer mode with alpha 0 and beta 1: nnz split leaves C as it is, whatever its buffer holds past the row
/// limits (rocSPARSE 7.2.4's block reduction adds the buffer's tails to C, which its skipped kernels never wrote).
#[test]
fn nnz_split_alpha_0_beta_1_on_the_device_leaves_c() {
    let _device = shared();
    let Some(h) = setup() else { return };
    for (q, (n, batches)) in [(1, (1, 1, 1)), (5, (1, 1, 1)), (9, (2, 2, 2)), (16, (1, 2, 2))].into_iter().enumerate() {
        let mut cs = Case::new(Fmt::Csr, rocsparse_spmm_alg_csr_nnz_split, (dt::F64, dt::F64), 300, 200, n);
        (cs.device, cs.alpha, cs.beta, cs.junk) = (true, Some([0.0, 0.0]), Some([1.0, 0.0]), true);
        (cs.batches, cs.seed, cs.maxlen) = (batches, 9500 + q as u64, 40);
        run_case(h, &cs, false);
    }
    ok!(rocsparse_destroy_handle(h));
}

/// Merge path, nnz split and bsrmm of blocks larger than 1 on batches whose A differ in pattern (row lengths) as
/// well as in values: every batch computed with its own operands, whether A, B or both are batched.
#[test]
fn batches_of_every_algorithm_are_computed() {
    let _device = shared();
    let Some(h) = setup() else { return };
    let mut q = 0;
    let cases = [
        (Fmt::Csr, rocsparse_spmm_alg_csr_nnz_split),
        (Fmt::Csr, rocsparse_spmm_alg_csr_merge_path),
        (Fmt::Csc, rocsparse_spmm_alg_csr_nnz_split),
        (Fmt::Csc, rocsparse_spmm_alg_csr_merge_path),
        (Fmt::Bsr(2, true), rocsparse_spmm_alg_bsr),
        (Fmt::Bsr(5, false), rocsparse_spmm_alg_bsr),
        (Fmt::Bsr(40, true), rocsparse_spmm_alg_bsr),
    ];
    for (fmt, alg) in cases {
        for batches in [(1, 3, 3), (3, 1, 3), (3, 3, 3)] {
            for (tb, b_col) in [(NONE, true), (TR, true), (NONE, false)] {
                q += 1;
                let blocked = matches!(fmt, Fmt::Bsr(..));
                let (m, k, n) = if blocked { (5, 4, 7) } else { (300, 120, [1, 9, 70][q % 3]) };
                let ta = if fmt == Fmt::Csc { TR } else { NONE };
                let mut cs = Case::new(fmt, alg, (dt::F64, dt::F64), m, k, n);
                (cs.ta, cs.tb, cs.b_col, cs.batches, cs.seed) = (ta, tb, b_col, batches, 9600 + q as u64);
                (cs.exact, cs.maxlen) = (true, if blocked { k } else { 30 });
                run_case(h, &cs, false);
            }
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

/// Empty dimensions: C scaled by beta (csrmm, coomm, bsrmm), left alone (bellmm).
#[test]
fn empty_dimensions_scale_c() {
    let _device = shared();
    let Some(h) = setup() else { return };
    let mut q = 0;
    for fmt in [Fmt::Csr, Fmt::Csc, Fmt::Coo, Fmt::Bsr(1, true), Fmt::Bsr(3, true), Fmt::Bell(2, true)] {
        for alg in algs(fmt) {
            for (m, k, n) in [(0, 5, 4), (6, 0, 4), (6, 5, 0), (0, 0, 3)] {
                for ta in [NONE, TR] {
                    if matches!(fmt, Fmt::Bsr(3, _) | Fmt::Bell(..)) && ta != NONE {
                        continue;
                    }
                    q += 1;
                    let mut cs = Case::new(fmt, alg, (dt::F64, dt::F64), m, k, n);
                    (cs.ta, cs.seed, cs.batches) =
                        (ta, 9000 + q, if matches!(fmt, Fmt::Bell(..)) { (1, 1, 1) } else { (1, 1, 2) });
                    cs.device = q % 2 == 0;
                    run_case(h, &cs, false);
                }
            }
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

/// Each algorithm's computation captured in a CUDA graph: no allocation, no synchronization; replayed once it
/// gives the emulation's result.
#[test]
fn compute_is_capturable() {
    let _device = DEVICE.write().unwrap_or_else(|e| e.into_inner());
    let Some(h) = setup() else { return };
    let mut q = 0;
    for fmt in [Fmt::Csr, Fmt::Coo, Fmt::Bsr(2, true), Fmt::Bsr(5, true), Fmt::Bell(3, true)] {
        for alg in algs(fmt) {
            for (ta, b_col) in [(NONE, true), (NONE, false), (TR, true)] {
                if matches!(fmt, Fmt::Bsr(..) | Fmt::Bell(..)) && ta != NONE {
                    continue;
                }
                q += 1;
                let mut cs = Case::new(fmt, alg, (dt::F64, dt::F64), 12, 10, 21);
                (cs.ta, cs.b_col, cs.seed, cs.exact, cs.device) = (ta, b_col, 11000 + q, true, q % 2 == 0);
                cs.maxlen = 6;
                run_case(h, &cs, true);
            }
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

/// rocsparse_spmm's statuses (rocsparse_spmm.cpp and the format routines' checks).
#[test]
fn statuses() {
    let _device = shared();
    let Some(h) = setup() else { return };
    let (one, zero) = (1.0f64, 0.0f64);
    let (p1, p0): (*const c_void, *const c_void) = ((&one as *const f64).cast(), (&zero as *const f64).cast());
    let mut size = 0usize;
    let sz: *mut usize = &mut size;
    let buf = dev(&[0u8; 1 << 16]);
    let f64_ = dt::F64;
    let call = |h, ta, tb, pa, a: &Built<f64>, pb, t, alg, stage, size: *mut usize, buf: *mut c_void| unsafe {
        rocsparse_spmm(h, ta, tb, pa, a.a, a.b, pb, a.c, t, alg, stage, size, buf)
    };
    let (bsize, pre, comp) =
        (rocsparse_spmm_stage_buffer_size, rocsparse_spmm_stage_preprocess, rocsparse_spmm_stage_compute);
    let csr = build::<f64>(&Case::new(Fmt::Csr, 0, (f64_, f64_), 6, 5, 3));
    assert_eq!(call(null_mut(), NONE, NONE, p1, &csr, p0, f64_, 0, comp, sz, buf), rocsparse_status_invalid_handle);
    assert_eq!(call(h, 3, NONE, p1, &csr, p0, f64_, 0, comp, sz, buf), rocsparse_status_invalid_value);
    assert_eq!(call(h, NONE, 114, p1, &csr, p0, f64_, 0, comp, sz, buf), rocsparse_status_invalid_value);
    assert_eq!(
        call(h, NONE, NONE, std::ptr::null(), &csr, p0, f64_, 0, comp, sz, buf),
        rocsparse_status_invalid_pointer
    );
    assert_eq!(
        call(h, NONE, NONE, p1, &csr, std::ptr::null(), f64_, 0, comp, sz, buf),
        rocsparse_status_invalid_pointer
    );
    let s = unsafe { rocsparse_spmm(h, NONE, NONE, p1, null_mut(), csr.b, p0, csr.c, f64_, 0, comp, sz, buf) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    assert_eq!(call(h, NONE, NONE, p1, &csr, p0, dt::F32, 0, comp, sz, buf), rocsparse_status_not_implemented);
    assert_eq!(call(h, NONE, NONE, p1, &csr, p0, f64_, 10, comp, sz, buf), rocsparse_status_invalid_value);
    assert_eq!(call(h, NONE, NONE, p1, &csr, p0, f64_, 0, 0, sz, buf), rocsparse_status_invalid_value);
    assert_eq!(
        call(h, NONE, NONE, p1, &csr, p0, f64_, 0, comp, null_mut(), null_mut()),
        rocsparse_status_invalid_pointer
    );
    assert_eq!(call(h, NONE, NONE, p1, &csr, p0, f64_, 0, bsize, null_mut(), buf), rocsparse_status_invalid_pointer);
    // Algorithms of other formats.
    for alg in [rocsparse_spmm_alg_coo_segmented, rocsparse_spmm_alg_bell, rocsparse_spmm_alg_bsr] {
        assert_eq!(call(h, NONE, NONE, p1, &csr, p0, f64_, alg, bsize, sz, buf), rocsparse_status_invalid_value);
    }
    let coo = build::<f64>(&Case::new(Fmt::Coo, 0, (f64_, f64_), 6, 5, 3));
    for alg in [rocsparse_spmm_alg_csr, rocsparse_spmm_alg_csr_row_split, rocsparse_spmm_alg_bsr] {
        assert_eq!(call(h, NONE, NONE, p1, &coo, p0, f64_, alg, bsize, sz, buf), rocsparse_status_invalid_value);
    }
    let bsr = build::<f64>(&Case::new(Fmt::Bsr(2, true), 0, (f64_, f64_), 3, 3, 3));
    assert_eq!(
        call(h, NONE, NONE, p1, &bsr, p0, f64_, rocsparse_spmm_alg_csr, bsize, sz, buf),
        rocsparse_status_invalid_value
    );
    // BSR's kernels of blocks larger than 1 compute A x B only.
    assert_eq!(call(h, TR, NONE, p1, &bsr, p0, f64_, 0, comp, sz, buf), rocsparse_status_not_implemented);
    let bell = build::<f64>(&Case::new(Fmt::Bell(2, true), 0, (f64_, f64_), 3, 3, 3));
    assert_eq!(
        call(h, NONE, NONE, p1, &bell, p0, f64_, rocsparse_spmm_alg_bsr, bsize, sz, buf),
        rocsparse_status_invalid_value
    );
    assert_eq!(call(h, TR, NONE, p1, &bell, p0, f64_, 0, comp, sz, buf), rocsparse_status_not_implemented);
    // bellmm: one batch, sorted storage, general matrices.
    ok!(rocsparse_dnmat_set_strided_batch(bell.c, 2, 100));
    assert_eq!(call(h, NONE, NONE, p1, &bell, p0, f64_, 0, comp, sz, buf), rocsparse_status_invalid_value);
    ok!(rocsparse_dnmat_set_strided_batch(bell.c, 1, 0));
    let unsorted = rocsparse_storage_mode_::rocsparse_storage_mode_unsorted;
    let attr = rocsparse_spmat_attribute_::rocsparse_spmat_storage_mode;
    ok!(rocsparse_spmat_set_attribute(bell.a, attr, (&unsorted as *const u32).cast(), 4));
    assert_eq!(call(h, NONE, NONE, p1, &bell, p0, f64_, 0, comp, sz, buf), rocsparse_status_requires_sorted_storage);
    // Precisions: (T, A) pairs and index types outside the instantiations.
    let mixed = build::<f64>(&Case::new(Fmt::Csr, 0, (f64_, dt::F32), 6, 5, 3));
    assert_eq!(call(h, NONE, NONE, p1, &mixed, p0, f64_, 0, bsize, sz, buf), rocsparse_status_invalid_value);
    let mut c = Case::new(Fmt::Csr, 0, (f64_, f64_), 6, 5, 3);
    (c.it, c.jt) = (I32, I64);
    let idx = build::<f64>(&c);
    assert_eq!(call(h, NONE, NONE, p1, &idx, p0, f64_, 0, bsize, sz, buf), rocsparse_status_invalid_value);
    // Batch counts that do not pair.
    for a in [&csr, &coo] {
        ok!(rocsparse_dnmat_set_strided_batch(a.b, 2, 100));
        ok!(rocsparse_dnmat_set_strided_batch(a.c, 3, 100));
        assert_eq!(call(h, NONE, NONE, p1, a, p0, f64_, 0, comp, sz, buf), rocsparse_status_invalid_value);
        ok!(rocsparse_dnmat_set_strided_batch(a.b, 1, 0));
        ok!(rocsparse_dnmat_set_strided_batch(a.c, 1, 0));
    }
    // The algorithms that need their buffer.
    for (a, alg) in [
        (&csr, rocsparse_spmm_alg_csr_nnz_split),
        (&csr, rocsparse_spmm_alg_csr_merge_path),
        (&coo, rocsparse_spmm_alg_coo_segmented),
    ] {
        assert_eq!(call(h, NONE, NONE, p1, a, p0, f64_, alg, comp, sz, null_mut()), rocsparse_status_invalid_pointer);
        if a.em.ptr.len() == 7 {
            assert_eq!(
                call(h, NONE, NONE, p1, a, p0, f64_, alg, pre, sz, null_mut()),
                rocsparse_status_invalid_pointer
            );
        }
    }
    // Formats SpMM does not take.
    let mut ell = null_mut();
    let (pi, pv) = (dev(&[0u8; 64]), dev(&[0u8; 64]));
    ok!(rocsparse_create_ell_descr(&mut ell, 4, 4, pi, pv, 1, I32, 0, f64_));
    let s = unsafe { rocsparse_spmm(h, NONE, NONE, p1, ell, csr.b, p0, csr.c, f64_, 0, bsize, sz, buf) };
    assert_eq!(s, rocsparse_status_not_implemented);
    ok!(rocsparse_destroy_handle(h));
}

// ---- grids larger than CUDA's: exact against a plain product ----

/// A product of small integers in double precision (every sum exact, whatever its order) whose operands are too
/// large to emulate lane by lane: A (`m` x `k`, entries (row, column) sorted by row, values per batch), B and C
/// column major (B by rows when `!b_col`), batch counts (A, B, C), alpha 2, beta -1.
struct Big {
    fmt: Fmt,
    alg: u32,
    ta: u32,
    b_col: bool,
    m: i64,
    k: i64,
    n: i64,
    ent: Vec<(i64, i64)>,
    batches: (i64, i64, i64),
}

/// A's value of entry `e` in batch `q`, B's and C's values at `i`: small integers.
fn int_a(e: usize, q: i64) -> f64 {
    ((e as i64 * 7 + q * 3) % 5 - 2) as f64
}
fn int_bc(i: i64, salt: i64) -> f64 {
    ((i * 13 + salt) % 7 - 3) as f64
}

/// Runs `x` and compares C with the plain product, exactly.
fn run_big(h: rocsparse_handle, x: &Big) {
    let what = format!(
        "{:?} alg {} ta {} b_col {} {}x{}x{} nnz {} batches {:?}",
        x.fmt,
        x.alg,
        x.ta,
        x.b_col,
        x.m,
        x.k,
        x.n,
        x.ent.len(),
        x.batches
    );
    let (ba, bb, bc) = x.batches;
    let nnz = x.ent.len() as i64;
    let (crows, inner) = if x.ta == NONE { (x.m, x.k) } else { (x.k, x.m) };
    let f64s = |v: &[f64]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    let vals: Vec<f64> = (0..ba).flat_map(|q| (0..x.ent.len()).map(move |e| int_a(e, q))).collect();
    let pv = dev(&f64s(&vals));
    let mut a = null_mut();
    let f64_ = dt::F64;
    let mut keep = vec![pv];
    match x.fmt {
        Fmt::Coo => {
            let rows: Vec<i64> = x.ent.iter().map(|e| e.0).collect();
            let cols: Vec<i64> = x.ent.iter().map(|e| e.1).collect();
            let (pr, pc) = (dev(&idx_bytes(I32, &rows)), dev(&idx_bytes(I32, &cols)));
            keep.extend([pr, pc]);
            ok!(rocsparse_create_coo_descr(&mut a, x.m, x.k, nnz, pr, pc, pv, I32, 0, f64_));
            if ba > 1 {
                // The same pattern in every batch: indices repeated, values of their own.
                let rr: Vec<i64> = (0..ba).flat_map(|_| rows.iter().copied()).collect();
                let cc: Vec<i64> = (0..ba).flat_map(|_| cols.iter().copied()).collect();
                let (pr, pc) = (dev(&idx_bytes(I32, &rr)), dev(&idx_bytes(I32, &cc)));
                keep.extend([pr, pc]);
                ok!(rocsparse_destroy_spmat_descr(a));
                ok!(rocsparse_create_coo_descr(&mut a, x.m, x.k, nnz, pr, pc, pv, I32, 0, f64_));
                ok!(rocsparse_coo_set_strided_batch(a, ba as i32, nnz));
            }
        }
        _ => {
            let mut ptr = vec![0i64; x.m as usize + 1];
            for e in &x.ent {
                ptr[e.0 as usize + 1] += 1;
            }
            for i in 0..x.m as usize {
                ptr[i + 1] += ptr[i];
            }
            let cols: Vec<i64> = (0..ba).flat_map(|_| x.ent.iter().map(|e| e.1)).collect();
            let (pp, pc) = (dev(&idx_bytes(I32, &ptr)), dev(&idx_bytes(I32, &cols)));
            keep.extend([pp, pc]);
            ok!(rocsparse_create_csr_descr(&mut a, x.m, x.k, nnz, pp, pc, pv, I32, I32, 0, f64_));
            if ba > 1 {
                ok!(rocsparse_csr_set_strided_batch(a, ba as i32, 0, nnz));
            }
        }
    }
    let ldb = if x.b_col { inner } else { x.n };
    let sb = inner * x.n;
    let bv: Vec<f64> = (0..bb * sb).map(|i| int_bc(i, 1)).collect();
    let sc = crows * x.n;
    let c0: Vec<f64> = (0..bc * sc).map(|i| int_bc(i, 4)).collect();
    let (pb, pc) = (dev(&f64s(&bv)), dev(&f64s(&c0)));
    // C is freed by its download.
    keep.push(pb);
    let (mut db, mut dc) = (null_mut(), null_mut());
    let ord = if x.b_col { rocsparse_order_column } else { rocsparse_order_row };
    ok!(rocsparse_create_dnmat_descr(&mut db, inner, x.n, ldb, pb, f64_, ord));
    ok!(rocsparse_create_dnmat_descr(&mut dc, crows, x.n, crows, pc, f64_, rocsparse_order_column));
    if bb > 1 {
        ok!(rocsparse_dnmat_set_strided_batch(db, bb as i32, sb));
    }
    if bc > 1 {
        ok!(rocsparse_dnmat_set_strided_batch(dc, bc as i32, sc));
    }
    set_device_mode(h, false);
    let (alpha, beta) = (2.0f64, -1.0f64);
    let (pa, pbeta): (*const c_void, *const c_void) = ((&raw const alpha).cast(), (&raw const beta).cast());
    let call = |stage: u32, size: &mut usize, buf: *mut c_void| unsafe {
        rocsparse_spmm(h, x.ta, NONE, pa, a, db, pbeta, dc, f64_, x.alg, stage, size, buf)
    };
    let mut size = 0usize;
    assert_eq!(call(rocsparse_spmm_stage_buffer_size, &mut size, null_mut()), 0, "{what}: buffer size");
    let buf = dev(&vec![0u8; size.max(1)]);
    assert_eq!(call(rocsparse_spmm_stage_preprocess, &mut size, buf), 0, "{what}: preprocess");
    assert_eq!(call(rocsparse_spmm_stage_compute, &mut size, buf), 0, "{what}: compute");
    let got: Vec<f64> = cuda::download::<f64>(pc as u64, c0.len());
    // The plain product, in integers.
    let mut want: Vec<i64> = c0.iter().map(|&v| -(v as i64)).collect();
    for q in 0..bc {
        let (qa, qb) = (if ba == 1 { 0 } else { q }, if bb == 1 { 0 } else { q });
        for (e, &(r, c)) in x.ent.iter().enumerate() {
            let av = 2 * int_a(e, qa) as i64;
            let (i, l) = if x.ta == NONE { (r, c) } else { (c, r) };
            for j in 0..x.n {
                let bi = if x.b_col { l + j * ldb } else { l * ldb + j };
                want[(q * sc + i + j * crows) as usize] += av * bv[(qb * sb + bi) as usize] as i64;
            }
        }
    }
    for i in 0..want.len() {
        assert_eq!(got[i], want[i] as f64, "{what}: [{i}]");
    }
    unsafe {
        rocsparse_destroy_spmat_descr(a);
        rocsparse_destroy_dnmat_descr(db);
        rocsparse_destroy_dnmat_descr(dc);
    }
    cuda::free(buf as u64);
    for p in keep {
        cuda::free(p as u64);
    }
}

/// Segmented COO over more than 1024 blocks of 1024 entries (the reduction's loop over the blocks' partial rows),
/// with the other COO algorithms on the same matrix: exact integers, so any order of the sums gives the plain
/// product.
#[test]
fn coo_of_more_than_1024_segments_is_exact() {
    let _device = shared();
    let Some(h) = setup() else { return };
    let mut r = Rng::new(77);
    let (m, k) = (240_000i64, 1000i64);
    let mut ent = Vec::new();
    for i in 0..m {
        // Rows of 0 to 10 entries (about 1.1 million in all), some long ones crossing blocks.
        let len = if i % 50_000 == 7 { 900 } else { (r.next_u64() % 11) as i64 };
        let mut cols: Vec<i64> = (0..len).map(|_| (r.next_u64() % k as u64) as i64).collect();
        cols.sort_unstable();
        cols.dedup();
        ent.extend(cols.into_iter().map(|c| (i, c)));
    }
    assert!((ent.len() as i64 - 1) / 1024 + 1 > 1024, "more than 1024 blocks");
    for alg in
        [rocsparse_spmm_alg_coo_segmented, rocsparse_spmm_alg_coo_segmented_atomic, rocsparse_spmm_alg_coo_atomic]
    {
        for (ta, n) in [(NONE, 9), (TR, 3)] {
            let x = Big { fmt: Fmt::Coo, alg, ta, b_col: true, m, k, n, ent: ent.clone(), batches: (1, 1, 1) };
            run_big(h, &x);
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

/// More than 65535 batches (CUDA's grid limit in y and z, which rocSPARSE's batch dimension exceeds on AMD) for
/// CSR's row split and COO's algorithms, both operations on A and both orders of B, A shared or batched.
#[test]
fn more_than_65535_batches_are_exact() {
    let _device = shared();
    let Some(h) = setup() else { return };
    let (m, k) = (3i64, 4i64);
    let ent = vec![(0, 1), (0, 3), (1, 0), (2, 1), (2, 2), (2, 3)];
    let nb = 70_000i64;
    let csr = [rocsparse_spmm_alg_default, rocsparse_spmm_alg_csr_row_split];
    let coo =
        [rocsparse_spmm_alg_coo_atomic, rocsparse_spmm_alg_coo_segmented, rocsparse_spmm_alg_coo_segmented_atomic];
    for (fmt, algs) in [(Fmt::Csr, &csr[..]), (Fmt::Coo, &coo[..])] {
        for &alg in algs {
            for (ta, b_col, n) in [(NONE, true, 2), (NONE, false, 9), (TR, true, 3)] {
                for batches in [(1, nb, nb), (nb, 1, nb)] {
                    let x = Big { fmt, alg, ta, b_col, m, k, n, ent: ent.clone(), batches };
                    run_big(h, &x);
                }
            }
        }
    }
    ok!(rocsparse_destroy_handle(h));
}
