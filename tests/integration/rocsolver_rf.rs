//! zlocm's rocSOLVER sparse refactorization (csrrf_*) against CPU references that compute every value by rocSPARSE's
//! sequence of roundings (csrilu0, csric0 with its 64-lane wavefront sums, csrsv for one right-hand side with them,
//! csrsm for several): the factors and solutions must be equal bit for bit, and solve A X = B. Orders up to several
//! thousand rows and long dependency chains exercise the level-ordered parallel kernels; the refactorization and the
//! solve also run captured into a graph. The size queries return rocSOLVER's requests with rocSPARSE's and rocPRIM's
//! buffer sizes for gfx950; rocSPARSE's part of each routine runs on the stream the rfinfo was created with; an
//! analysis without right-hand sides leaves the triangular solves unanalysed. The tests pass, skipped, without a CUDA
//! device.
#![allow(clippy::needless_range_loop, clippy::type_complexity)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/rocblas_mock.rs"]
mod rocblas;
#[path = "common/rocsolver.rs"]
mod rocsolver;

use rocsolver::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};

type H = Handle;
type P = *mut i32;

/// The real precisions with the operations rocSPARSE's kernels round.
trait F: S + PartialEq + std::ops::Add<Output = Self> + std::ops::Sub<Output = Self> {
    fn c(x: f64) -> Self;
    fn fma(a: Self, b: Self, c: Self) -> Self;
    fn neg(self) -> Self;
    fn mul(self, b: Self) -> Self;
    fn div(self, b: Self) -> Self;
    fn sqrt_abs(self) -> Self;
    fn f(self) -> f64;
}
macro_rules! f {
    ($t:ty) => {
        impl F for $t {
            fn c(x: f64) -> Self {
                x as $t
            }
            fn fma(a: Self, b: Self, c: Self) -> Self {
                a.mul_add(b, c)
            }
            fn neg(self) -> Self {
                -self
            }
            fn mul(self, b: Self) -> Self {
                self * b
            }
            fn div(self, b: Self) -> Self {
                self / b
            }
            fn sqrt_abs(self) -> Self {
                self.abs().sqrt()
            }
            fn f(self) -> f64 {
                self as f64
            }
        }
    };
}
f!(f32);
f!(f64);

/// A CSR matrix: 0-based sorted column indices.
#[derive(Clone)]
struct Csr<T> {
    ptr: Vec<i32>,
    ind: Vec<i32>,
    val: Vec<T>,
}

impl<T: F> Csr<T> {
    fn n(&self) -> usize {
        self.ptr.len() - 1
    }
    fn row(&self, r: usize) -> std::ops::Range<usize> {
        self.ptr[r] as usize..self.ptr[r + 1] as usize
    }
    fn find(&self, r: usize, c: usize) -> Option<usize> {
        self.row(r).find(|&k| self.ind[k] as usize == c)
    }
    /// The matrix of pattern `pat` and values `v`.
    fn of(n: usize, pat: &[Vec<bool>], v: impl Fn(usize, usize) -> f64) -> Self {
        let (mut ptr, mut ind, mut val) = (vec![0], vec![], vec![]);
        for i in 0..n {
            for j in 0..n {
                if pat[i][j] {
                    ind.push(j as i32);
                    val.push(T::c(v(i, j)));
                }
            }
            ptr.push(ind.len() as i32);
        }
        Csr { ptr, ind, val }
    }
    /// The transpose (rows ascending in each of its rows) with each entry's position in self.
    fn transpose(&self) -> (Csr<T>, Vec<usize>) {
        let n = self.n();
        let mut ptr = vec![0i32; n + 1];
        for &c in &self.ind {
            ptr[c as usize + 1] += 1;
        }
        for c in 0..n {
            ptr[c + 1] += ptr[c];
        }
        let mut next = ptr.clone();
        let (mut ind, mut val, mut perm) = (vec![0; self.ind.len()], self.val.clone(), vec![0; self.ind.len()]);
        for r in 0..n {
            for k in self.row(r) {
                let c = self.ind[k] as usize;
                let p = next[c] as usize;
                ind[p] = r as i32;
                val[p] = self.val[k];
                perm[p] = k;
                next[c] += 1;
            }
        }
        (Csr { ptr, ind, val }, perm)
    }
    fn dev(&self) -> (Dev<i32>, Dev<i32>, Dev<T>) {
        let nz = self.ind.len().max(1);
        let mut ind = self.ind.clone();
        let mut val = self.val.clone();
        ind.resize(nz, 0);
        val.resize(nz, T::c(0.0));
        (Dev::packed(&self.ptr, self.ptr.len(), 1), Dev::packed(&ind, nz, 1), Dev::packed(&val, nz, 1))
    }
}

/// The sum of 64 lanes' values as rocSPARSE's wfreduce_sum leaves it in the last lane: the upper half's sum plus the
/// lower half's, recursively.
fn wf_sum<T: F>(v: &[T]) -> T {
    if v.len() == 1 { v[0] } else { wf_sum(&v[v.len() / 2..]) + wf_sum(&v[..v.len() / 2]) }
}

/// rocSPARSE's csrilu0 on t in place (rows in order: each depends on earlier ones only).
fn ilu0<T: F>(t: &mut Csr<T>) {
    let n = t.n();
    let diag: Vec<Option<usize>> = (0..n).map(|r| t.find(r, r)).collect();
    for row in 0..n {
        let Some(rd) = diag[row] else { continue };
        for j in t.ptr[row] as usize..rd {
            let col = t.ind[j] as usize;
            let lend = t.ptr[col + 1] as usize;
            let ld = diag[col].unwrap_or(lend - 1);
            let dv = t.val[ld];
            if dv == T::c(0.0) {
                break;
            }
            let lv = t.val[j].div(dv);
            t.val[j] = lv;
            for k in ld + 1..lend {
                if let Some(m) = t.find(row, t.ind[k] as usize).filter(|&m| m > j) {
                    t.val[m] = T::fma(lv.neg(), t.val[k], t.val[m]);
                }
            }
        }
    }
}

/// rocSPARSE's csric0 on t's lower triangle in place, its sums over 64 lanes.
fn ic0<T: F>(t: &mut Csr<T>) {
    let n = t.n();
    let diag: Vec<Option<usize>> = (0..n).map(|r| t.find(r, r)).collect();
    for row in 0..n {
        let Some(rd) = diag[row] else { continue };
        let mut sum = T::c(0.0);
        for j in t.ptr[row] as usize..rd {
            let col = t.ind[j] as usize;
            let lbegin = t.ptr[col] as usize;
            let ld = diag[col].unwrap_or(rd - 1);
            let dv = t.val[ld];
            if dv == T::c(0.0) {
                break;
            }
            let dv = T::c(1.0).div(dv);
            let mut lanes = vec![T::c(0.0); 64];
            for (l, lane) in lanes.iter_mut().enumerate() {
                let mut k = lbegin + l;
                while k < ld {
                    if let Some(m) = t.find(row, t.ind[k] as usize) {
                        *lane = T::fma(t.val[k], t.val[m], *lane);
                    }
                    k += 64;
                }
            }
            let lv = (t.val[j] - wf_sum(&lanes)).mul(dv);
            sum = T::fma(lv, lv, sum);
            t.val[j] = lv;
        }
        t.val[rd] = (t.val[rd] - sum).sqrt_abs();
    }
}

/// One right-hand side by rocSPARSE's csrsv (64 lanes; lower stops at the diagonal, upper skips what is left of it),
/// rows solved in order (lower) or reverse order (upper).
fn csrsv<T: F>(t: &Csr<T>, x: &mut [T], upper: bool, unit: bool) {
    let n = t.n();
    let rows: Vec<usize> = if upper { (0..n).rev().collect() } else { (0..n).collect() };
    for row in rows {
        let mut lanes = vec![T::c(0.0); 64];
        lanes[0] = x[row];
        let mut diagonal = T::c(1.0);
        for (l, lane) in lanes.iter_mut().enumerate() {
            let mut j = t.ptr[row] as usize + l;
            while j < t.ptr[row + 1] as usize {
                let c = t.ind[j] as usize;
                let mut v = t.val[j];
                if v == T::c(0.0) && c == row && !unit {
                    v = T::c(1.0);
                }
                j += 64;
                if upper && c < row {
                    continue;
                }
                if !upper && c > row {
                    break;
                }
                if c == row {
                    if !unit {
                        diagonal = T::c(1.0).div(v);
                    }
                    if upper {
                        continue;
                    }
                    break;
                }
                *lane = T::fma(v.neg(), x[c], *lane);
            }
        }
        let s = wf_sum(&lanes);
        x[row] = if unit { s } else { s.mul(diagonal) };
    }
}

/// Each column by rocSPARSE's csrsm: the row's entries in order.
fn csrsm<T: F>(t: &Csr<T>, b: &mut [Vec<T>], upper: bool, unit: bool) {
    let n = t.n();
    let rows: Vec<usize> = if upper { (0..n).rev().collect() } else { (0..n).collect() };
    for x in b.iter_mut() {
        for &row in &rows {
            let mut s = x[row];
            let mut diagonal = T::c(1.0);
            for j in t.row(row) {
                let c = t.ind[j] as usize;
                let mut v = t.val[j];
                if v == T::c(0.0) && c == row && !unit {
                    v = T::c(1.0);
                }
                if upper && c < row {
                    continue;
                }
                if !upper && c > row {
                    break;
                }
                if c == row {
                    if !unit {
                        diagonal = T::c(1.0).div(v);
                    }
                    if upper {
                        continue;
                    }
                    break;
                }
                s = T::fma(v.neg(), x[c], s);
            }
            x[row] = if unit { s } else { s.mul(diagonal) };
        }
    }
}

/// rocSOLVER's solve with the factors t: B := P B (Q' B), L, U (L'), then X := Q X.
fn rf_solve<T: F>(t: &Csr<T>, chol: bool, p: &[usize], q: &[usize], b: &[Vec<T>]) -> Vec<Vec<T>> {
    let n = t.n();
    let pv = if chol { q } else { p };
    let mut x: Vec<Vec<T>> = b.iter().map(|c| (0..n).map(|i| c[pv[i]]).collect()).collect();
    let tri = |x: &mut Vec<Vec<T>>, m: &Csr<T>, upper: bool, unit: bool| {
        if x.len() == 1 { csrsv(m, &mut x[0], upper, unit) } else { csrsm(m, x, upper, unit) }
    };
    tri(&mut x, t, false, !chol);
    if chol {
        tri(&mut x, &t.transpose().0, true, false);
    } else {
        tri(&mut x, t, true, false);
    }
    x.iter()
        .map(|c| {
            let mut o = vec![T::c(0.0); n];
            for i in 0..n {
                o[q[i]] = c[i];
            }
            o
        })
        .collect()
}

/// The symbolic LU fill of a pattern with a full diagonal.
fn fill(mut pat: Vec<Vec<bool>>) -> Vec<Vec<bool>> {
    let n = pat.len();
    for k in 0..n {
        let below: Vec<usize> = (k + 1..n).filter(|&i| pat[i][k]).collect();
        let right: Vec<usize> = (k + 1..n).filter(|&j| pat[k][j]).collect();
        for &i in &below {
            for &j in &right {
                pat[i][j] = true;
            }
        }
    }
    pat
}

/// A random permutation.
fn perm(n: usize, rng: &mut Rng) -> Vec<usize> {
    let mut p: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        let j = ((rng.f() + 1.0) / 2.0 * (i + 1) as f64) as usize % (i + 1);
        p.swap(i, j);
    }
    p
}

/// A sparse, diagonally dominant n x n matrix (symmetric: positive definite) with about `per_row` entries a row
/// within distance 12 of the diagonal (bounding the fill), the band next to the diagonal making long dependency
/// chains, and its pattern.
fn sparse(n: usize, per_row: usize, sym: bool, rng: &mut Rng) -> (Vec<Vec<f64>>, Vec<Vec<bool>>) {
    let mut a = vec![vec![0.0; n]; n];
    let mut pat = vec![vec![false; n]; n];
    let mut set = |i: usize, j: usize, v: f64, w: f64| {
        (a[i][j], pat[i][j]) = (v, true);
        (a[j][i], pat[j][i]) = (if sym { v } else { w }, true);
    };
    for i in 0..n {
        for _ in 0..per_row {
            let d = ((rng.f() + 1.0) * 12.0) as usize % 25;
            if i + d >= 12 && i + d - 12 < n && d != 12 {
                set(i, i + d - 12, rng.f(), rng.f());
            }
        }
        if i + 1 < n {
            set(i, i + 1, rng.f() * 0.5, rng.f() * 0.5);
        }
    }
    for i in 0..n {
        let lo = i.saturating_sub(12);
        let s: f64 = (lo..(i + 13).min(n)).map(|j| a[i][j].abs() + a[j][i].abs()).sum();
        a[i][i] = s + 1.0 + rng.f().abs();
        pat[i][i] = true;
    }
    (a, pat)
}

fn bits<T: F>(got: &[T], want: &[T], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(g.f().to_bits() == w.f().to_bits(), "{what}: entry {i}: {g:?} != {w:?}");
    }
}

fn rfinfo(h: H, mode: u32) -> *mut c_void {
    let mut r: *mut c_void = null_mut();
    assert_eq!(rs!("rocsolver_create_rfinfo", (*mut *mut c_void, H); &mut r, h), 0);
    assert_eq!(rs!("rocsolver_set_rfinfo_mode", (*mut c_void, u32); r, mode), 0);
    r
}

/// A problem: A (CSR), T's pattern with zero values, P and Q, right-hand sides, and the reference factors.
struct Problem<T> {
    a: Csr<T>,
    t: Csr<T>,
    p: Vec<usize>,
    q: Vec<usize>,
    /// P A Q' (Q' A Q's lower triangle) on T's pattern, before the factorization.
    t0: Csr<T>,
    want_t: Csr<T>,
}

fn problem<T: F>(n: usize, chol: bool, per_row: usize, rng: &mut Rng) -> Problem<T> {
    // P A Q' (Q' A Q) is the diagonally dominant matrix b: no pivoting needed
    let (b, bpat) = sparse(n, per_row, chol, rng);
    let p = perm(n, rng);
    let q = if chol { p.clone() } else { perm(n, rng) };
    let mut a = vec![vec![0.0; n]; n];
    let mut apat = vec![vec![false; n]; n];
    for i in 0..n {
        for j in 0..n {
            (a[p[i]][q[j]], apat[p[i]][q[j]]) = (b[i][j], bpat[i][j]);
        }
    }
    // T's pattern: the fill of P A Q' (Q' A Q), A's values on it (in Cholesky mode its lower triangle only, as
    // rocSOLVER copies A's lower triangle into T's), factorized
    let tpat = fill(bpat.clone());
    let acsr = Csr::<T>::of(n, &apat, |i, j| a[i][j]);
    let mut want_t = Csr::<T>::of(n, &tpat, |i, j| if bpat[i][j] && (!chol || j <= i) { b[i][j] } else { 0.0 });
    let t0 = want_t.clone();
    if chol {
        ic0(&mut want_t);
    } else {
        ilu0(&mut want_t);
    }
    let t = Csr { val: vec![T::c(7.0); want_t.val.len()], ..want_t.clone() };
    Problem { a: acsr, t, p, q, t0, want_t }
}

/// analysis, refactorization and solve of one problem in mode chol, checked bit for bit, for each nrhs.
fn run<T: F>(h: H, n: usize, chol: bool, per_row: usize, seed: u64) {
    let mut rng = Rng(seed);
    let pr = problem::<T>(n, chol, per_row, &mut rng);
    let (pa, ia, va) = pr.a.dev();
    let (pt, it, vt) = pr.t.dev();
    let pp: Vec<i32> = pr.p.iter().map(|&x| x as i32).collect();
    let qq: Vec<i32> = pr.q.iter().map(|&x| x as i32).collect();
    let (dp, dq) = (Dev::packed(&pp, n, 1), Dev::packed(&qq, n, 1));
    let pre = T::P;
    let (ni, nnz_a, nnz_t) = (n as i32, pr.a.ind.len() as i32, pr.t.ind.len() as i32);
    let r = rfinfo(h, if chol { 272 } else { 271 });
    let what = format!("{pre} n {n} {}", if chol { "Cholesky" } else { "LU" });
    let pivp = if chol { null_mut() } else { dp.ptr() };
    let b0 = Dev::<T>::zeros(n, 1);
    assert_eq!(
        rs!(format!("rocsolver_{pre}csrrf_analysis"), (H, i32, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, P, *mut T, i32, *mut c_void);
        h, ni, 1, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), pivp, dq.ptr(), b0.ptr(), ni, r),
        0
    );
    let st = if chol {
        rs!(format!("rocsolver_{pre}csrrf_refactchol"), (H, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, *mut c_void);
            h, ni, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), dq.ptr(), r)
    } else {
        rs!(format!("rocsolver_{pre}csrrf_refactlu"), (H, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, P, *mut c_void);
            h, ni, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dq.ptr(), r)
    };
    assert_eq!(st, 0, "{what}: refactorization");
    let got_t = vt.get(0)[..pr.t.val.len()].to_vec();
    // Cholesky: only T's lower triangle is factorized; the upper one stays zero
    bits(&got_t, &pr.want_t.val, &format!("{what}: factors"));
    for nrhs in [1usize, 3, 70] {
        let ldb = n + 2;
        let cols: Vec<Vec<T>> = (0..nrhs).map(|_| (0..n).map(|_| T::c(rng.f())).collect()).collect();
        let mut flat = vec![T::c(-9.0); ldb * nrhs];
        for c in 0..nrhs {
            flat[c * ldb..c * ldb + n].copy_from_slice(&cols[c]);
        }
        let b = Dev::packed(&flat, flat.len(), 1);
        assert_eq!(
            rs!(format!("rocsolver_{pre}csrrf_solve"), (H, i32, i32, i32, P, P, *mut T, P, P, *mut T, i32, *mut c_void);
            h, ni, nrhs as i32, nnz_t, pt.ptr(), it.ptr(), vt.ptr(), pivp, dq.ptr(), b.ptr(), ldb as i32, r),
            0
        );
        let got = b.get(0);
        let want = rf_solve(&pr.want_t, chol, &pr.p, &pr.q, &cols);
        for c in 0..nrhs {
            bits(&got[c * ldb..c * ldb + n], &want[c], &format!("{what}: solve nrhs {nrhs} column {c}"));
            assert!(got[c * ldb + n..(c + 1) * ldb].iter().all(|&x| x == T::c(-9.0)), "{what}: padding kept");
            // and it solves A x = b
            let tl = if T::EPS > 1e-10 { 1e-3 } else { 1e-10 };
            for i in 0..n {
                let ax: f64 = pr.a.row(i).map(|k| pr.a.val[k].f() * got[c * ldb + pr.a.ind[k] as usize].f()).sum();
                let scale: f64 = pr.a.row(i).map(|k| pr.a.val[k].f().abs()).sum();
                assert!((ax - cols[c][i].f()).abs() <= tl * scale, "{what}: residual row {i}");
            }
        }
    }
    assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
}

#[test]
fn refactlu_and_solve_are_rocsparses_bit_for_bit() {
    let (_g, h) = setup!();
    fn one<T: F>(h: H) {
        for (n, per_row, seed) in [(1usize, 0usize, 1u64), (5, 2, 2), (40, 3, 3), (300, 4, 4), (3000, 2, 5)] {
            run::<T>(h, n, false, per_row, seed);
        }
    }
    one::<f32>(h);
    one::<f64>(h);
}

#[test]
fn refactchol_and_solve_are_rocsparses_bit_for_bit() {
    let (_g, h) = setup!();
    fn one<T: F>(h: H) {
        for (n, per_row, seed) in [(1usize, 0usize, 11u64), (6, 2, 12), (50, 3, 13), (250, 8, 14), (2500, 2, 15)] {
            run::<T>(h, n, true, per_row, seed);
        }
    }
    one::<f32>(h);
    one::<f64>(h);
}

#[test]
fn the_rfinfo_state_and_arguments_are_checked_as_rocsolver_does() {
    let (_g, h) = setup!();
    let mut rng = Rng(21);
    let pr = problem::<f64>(10, false, 2, &mut rng);
    let (pa, ia, va) = pr.a.dev();
    let (pt, it, vt) = pr.t.dev();
    let pp: Vec<i32> = pr.p.iter().map(|&x| x as i32).collect();
    let dp = Dev::packed(&pp, 10, 1);
    let b = Dev::<f64>::zeros(10, 1);
    let (nnz_a, nnz_t) = (pr.a.ind.len() as i32, pr.t.ind.len() as i32);
    type R = *mut f64;
    let refact = |n: i32, r: *mut c_void| {
        rs!("rocsolver_dcsrrf_refactlu", (H, i32, i32, P, P, R, i32, P, P, R, P, P, *mut c_void);
            h, n, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dp.ptr(), r)
    };
    let solve = |n: i32, r: *mut c_void| {
        rs!("rocsolver_dcsrrf_solve", (H, i32, i32, i32, P, P, R, P, P, R, i32, *mut c_void);
            h, n, 1, nnz_t, pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dp.ptr(), b.ptr(), 10, r)
    };
    let analysis = |n: i32, r: *mut c_void| {
        rs!("rocsolver_dcsrrf_analysis", (H, i32, i32, i32, P, P, R, i32, P, P, R, P, P, R, i32, *mut c_void);
            h, n, 1, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dp.ptr(), b.ptr(), 10, r)
    };
    let r = rfinfo(h, 271);
    // before any analysis: internal_error (n = 0 returns first)
    assert_eq!((refact(10, r), solve(10, r), refact(0, r), solve(0, r)), (6, 6, 0, 0));
    // an analysis of order 0 records nothing
    assert_eq!(analysis(0, r), 0);
    assert_eq!(refact(10, r), 6);
    assert_eq!(analysis(10, r), 0);
    assert_eq!((refact(10, r), solve(10, r)), (0, 0));
    // the mode changed since: the refactorization fails, the solve too
    assert_eq!(rs!("rocsolver_set_rfinfo_mode", (*mut c_void, u32); r, 272), 0);
    assert_eq!((refact(10, r), solve(10, r)), (6, 6));
    // sizes, then pointers
    assert_eq!(
        rs!("rocsolver_dcsrrf_solve", (H, i32, i32, i32, P, P, R, P, P, R, i32, *mut c_void);
        h, 10, 1, nnz_t, pt.ptr(), it.ptr(), vt.ptr(), null_mut(), dp.ptr(), b.ptr(), 9, r),
        4
    );
    assert_eq!(
        rs!("rocsolver_dcsrrf_solve", (H, i32, i32, i32, P, P, R, P, P, R, i32, *mut c_void);
        h, 10, 1, nnz_t, pt.ptr(), it.ptr(), vt.ptr(), null_mut(), null_mut(), b.ptr(), 10, r),
        3
    );
    // Cholesky mode needs no P
    assert_eq!(
        rs!("rocsolver_dcsrrf_solve", (H, i32, i32, i32, P, P, R, P, P, R, i32, *mut c_void);
        h, 10, 1, nnz_t, pt.ptr(), it.ptr(), vt.ptr(), null_mut(), dp.ptr(), b.ptr(), 10, r),
        6
    );
    assert_eq!(
        rs!("rocsolver_dcsrrf_analysis", (H, i32, i32, i32, P, P, R, i32, P, P, R, P, P, R, i32, *mut c_void);
        h, 10, 1, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), null_mut(), null_mut(), b.ptr(), 10, r),
        3
    );
    assert_eq!(
        rs!("rocsolver_dcsrrf_analysis", (H, i32, i32, i32, P, P, R, i32, P, P, R, P, P, R, i32, *mut c_void);
        h, 10, 1, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), null_mut(), dp.ptr(), b.ptr(), 10, null_mut()),
        3
    );
    assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
}

#[test]
fn splitlu_and_sumlu_follow_rocsolvers_layout_on_both_paths() {
    let (_g, h) = setup!();
    type R = *mut f64;
    let mut rng = Rng(31);
    for n in [3usize, 64, 65, 400] {
        let (a, pat) = sparse(n, 3, false, &mut rng);
        let t = Csr::<f64>::of(n, &pat, |i, j| a[i][j]);
        let (pt, it, vt) = t.dev();
        let nnz = t.ind.len();
        let nl = (0..n).map(|i| (0..i).filter(|&j| pat[i][j]).count() + 1).sum::<usize>();
        let nu = nnz + n - nl;
        let (pl, il, vl) = (Dev::<i32>::zeros(n + 1, 1), Dev::<i32>::zeros(nl, 1), Dev::<f64>::zeros(nl, 1));
        let (pu, iu, vu) = (Dev::<i32>::zeros(n + 1, 1), Dev::<i32>::zeros(nu, 1), Dev::<f64>::zeros(nu, 1));
        assert_eq!(
            rs!("rocsolver_dcsrrf_splitlu", (H, i32, i32, P, P, R, P, P, R, P, P, R);
            h, n as i32, nnz as i32, pt.ptr(), it.ptr(), vt.ptr(), pl.ptr(), il.ptr(), vl.ptr(), pu.ptr(), iu.ptr(), vu.ptr()),
            0
        );
        let lpat: Vec<Vec<bool>> = (0..n).map(|i| (0..n).map(|j| j == i || (j < i && pat[i][j])).collect()).collect();
        let upat: Vec<Vec<bool>> = (0..n).map(|i| (0..n).map(|j| j >= i && pat[i][j]).collect()).collect();
        let wl = Csr::<f64>::of(n, &lpat, |i, j| if i == j { 1.0 } else { a[i][j] });
        let wu = Csr::<f64>::of(n, &upat, |i, j| a[i][j]);
        assert_eq!((pl.get(0), il.get(0)), (wl.ptr.clone(), wl.ind.clone()), "splitlu L n {n}");
        assert_eq!((pu.get(0), iu.get(0)), (wu.ptr.clone(), wu.ind.clone()), "splitlu U n {n}");
        bits(&vl.get(0), &wl.val, "splitlu L values");
        bits(&vu.get(0), &wu.val, "splitlu U values");
        // and back
        let (pt2, it2, vt2) = (Dev::<i32>::zeros(n + 1, 1), Dev::<i32>::zeros(nnz, 1), Dev::<f64>::zeros(nnz, 1));
        assert_eq!(
            rs!("rocsolver_dcsrrf_sumlu", (H, i32, i32, P, P, R, i32, P, P, R, P, P, R);
            h, n as i32, nl as i32, pl.ptr(), il.ptr(), vl.ptr(), nu as i32, pu.ptr(), iu.ptr(), vu.ptr(), pt2.ptr(), it2.ptr(), vt2.ptr()),
            0
        );
        assert_eq!((pt2.get(0), it2.get(0)), (t.ptr.clone(), t.ind.clone()), "sumlu n {n}");
        bits(&vt2.get(0), &t.val, "sumlu values");
    }
    // the zero matrix: L = I, U empty; and back, T's row pointers zero
    let n = 5;
    let pt = Dev::packed(&[0i32; 6], 6, 1);
    let (pl, il, vl) = (Dev::<i32>::zeros(n + 1, 1), Dev::<i32>::zeros(n, 1), Dev::<f64>::zeros(n, 1));
    let pu = Dev::packed(&[9i32; 6], 6, 1);
    assert_eq!(
        rs!("rocsolver_dcsrrf_splitlu", (H, i32, i32, P, P, R, P, P, R, P, P, R);
        h, 5, 0, pt.ptr(), null_mut(), null_mut(), pl.ptr(), il.ptr(), vl.ptr(), pu.ptr(), null_mut(), null_mut()),
        0
    );
    assert_eq!(
        (pl.get(0), il.get(0), vl.get(0), pu.get(0)),
        (vec![0, 1, 2, 3, 4, 5], vec![0, 1, 2, 3, 4], vec![1.0; 5], vec![0; 6])
    );
    let pt2 = Dev::packed(&[9i32; 6], 6, 1);
    assert_eq!(
        rs!("rocsolver_dcsrrf_sumlu", (H, i32, i32, P, P, R, i32, P, P, R, P, P, R);
        h, 5, 5, pl.ptr(), il.ptr(), vl.ptr(), 0, pu.ptr(), null_mut(), null_mut(), pt2.ptr(), null_mut(), null_mut()),
        0
    );
    assert_eq!(pt2.get(0), vec![0; 6]);
}

#[test]
fn refactorization_and_solve_capture_into_a_graph() {
    let (_g, h) = setup!();
    let d = driver().unwrap();
    let mut s = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut s, 1) }, CUDA_SUCCESS);
    assert_eq!(unsafe { rocblas::rocblas_set_stream(h, s) }, 0);
    let mut rng = Rng(41);
    let n = 200;
    let pr = problem::<f64>(n, false, 3, &mut rng);
    let (pa, ia, va) = pr.a.dev();
    let (pt, it, vt) = pr.t.dev();
    let pp: Vec<i32> = pr.p.iter().map(|&x| x as i32).collect();
    let qq: Vec<i32> = pr.q.iter().map(|&x| x as i32).collect();
    let (dp, dq) = (Dev::packed(&pp, n, 1), Dev::packed(&qq, n, 1));
    let col: Vec<f64> = (0..n).map(|_| rng.f()).collect();
    let b = Dev::packed(&col, n, 1);
    let (ni, nnz_a, nnz_t) = (n as i32, pr.a.ind.len() as i32, pr.t.ind.len() as i32);
    type R = *mut f64;
    let r = rfinfo(h, 271);
    assert_eq!(
        rs!("rocsolver_dcsrrf_analysis", (H, i32, i32, i32, P, P, R, i32, P, P, R, P, P, R, i32, *mut c_void);
        h, ni, 1, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dq.ptr(), b.ptr(), ni, r),
        0
    );
    assert_eq!(unsafe { (d.cuStreamSynchronize)(s) }, CUDA_SUCCESS);
    assert_eq!(unsafe { (d.cuStreamBeginCapture_v2)(s, 1) }, CUDA_SUCCESS);
    let st = [
        rs!("rocsolver_dcsrrf_refactlu", (H, i32, i32, P, P, R, i32, P, P, R, P, P, *mut c_void);
            h, ni, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dq.ptr(), r),
        rs!("rocsolver_dcsrrf_solve", (H, i32, i32, i32, P, P, R, P, P, R, i32, *mut c_void);
            h, ni, 1, nnz_t, pt.ptr(), it.ptr(), vt.ptr(), dp.ptr(), dq.ptr(), b.ptr(), ni, r),
    ];
    let mut graph = null_mut();
    assert_eq!(unsafe { (d.cuStreamEndCapture)(s, &mut graph) }, CUDA_SUCCESS, "the capture stays valid");
    assert_eq!(st, [0, 0]);
    let (mut exec, mut other) = (null_mut(), null_mut());
    unsafe {
        assert_eq!((d.cuGraphInstantiateWithFlags)(&mut exec, graph, 0), CUDA_SUCCESS);
        assert_eq!((d.cuStreamCreate)(&mut other, 1), CUDA_SUCCESS);
    }
    for (scale, stream) in [(1.0, s), (2.0, other), (-0.5, s)] {
        let rhs: Vec<f64> = col.iter().map(|v| scale * v).collect();
        unsafe {
            assert_eq!(rocblas::rocblas_set_stream(h, stream), 0);
            assert_eq!(
                (d.cuMemcpyHtoDAsync_v2)(b.ptr() as u64, rhs.as_ptr().cast(), size_of_val(rhs.as_slice()), stream),
                CUDA_SUCCESS
            );
            assert_eq!((d.cuGraphLaunch)(exec, stream), CUDA_SUCCESS);
            assert_eq!((d.cuStreamSynchronize)(stream), CUDA_SUCCESS);
        }
        bits(&vt.get(0), &pr.want_t.val, "captured refactlu");
        bits(&b.get(0), &rf_solve(&pr.want_t, false, &pr.p, &pr.q, &[rhs])[0], "captured solve");
    }
    unsafe {
        assert_eq!((d.cuGraphExecDestroy)(exec), CUDA_SUCCESS);
        assert_eq!((d.cuGraphDestroy)(graph), CUDA_SUCCESS);
        assert_eq!(rocblas::rocblas_set_stream(h, null_mut()), 0);
        assert_eq!((d.cuStreamDestroy_v2)(s), CUDA_SUCCESS);
        assert_eq!((d.cuStreamDestroy_v2)(other), CUDA_SUCCESS);
    }
    assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
}

// ---------------------------------------------------------------------------------------------------------------
// Workspace: what rocSOLVER's *_getMemorySize request (refact/rocrefact_csrrf_*.hpp), with rocSPARSE 7.2.4's and
// rocPRIM's buffer sizes on gfx950, written from their sources: rocSPARSE's
// level2/rocsparse_csrsv_buffer_size_impl.cpp:99-131 (csrsv; csrilu0's and csric0's are its non-transposed one),
// level3/rocsparse_csrsm_buffer_size_impl.cpp:212-290 (csrsm, column-major B); rocPRIM's
// device/device_radix_sort.hpp:552-685 with device_merge_sort.hpp:405-434 and
// detail/config/device_radix_sort_onesweep.hpp:6207-6220 (radix_sort_pairs<int, int>), device_scan.hpp:60-125 with
// detail/lookback_scan_state.hpp:272-283 (inclusive_scan of ints), detail/temp_storage.hpp (layouts, at least 4
// bytes) and detail/ordered_block_id.hpp:221-300 (a 4-byte atomic block id on gfx950).

fn up(x: usize, a: usize) -> usize {
    x.div_ceil(a) * a
}

/// rocprim::radix_sort_pairs<int, int> (double buffers) of len items on bits [0, bits): within one block of 256 x 4
/// items, align_size(1) = 256; up to 2^20 items the merge sort's partitions, 4-byte offsets of the 128 x 8-item
/// merge-path blocks plus one, past its odd-even limit 2^17 + 70000 (4 bytes, the minimum, below); else onesweep:
/// 8-byte digit offsets (256 for each 8-bit place, and 256 more), 256 4-byte lookback states per 1024 x 16 items,
/// the block id.
fn rsort(len: usize, bits: u32) -> usize {
    if len <= 1024 {
        256
    } else if len <= 1 << 20 {
        if len > (1 << 17) + 70000 { 4 * (len.div_ceil(1024) + 1) } else { 4 }
    } else {
        8 * 256 * (bits as usize).div_ceil(8) + 8 * 256 + 4 * 256 * len.div_ceil(16384) + 4
    }
}

/// rocprim::inclusive_scan of n ints: the lookback states (8 bytes for 64 padding entries and each 256 x 16-item
/// block), the block id.
fn scan(n: usize) -> usize {
    8 * (64 + n.div_ceil(4096)) + 4
}

fn bits_of(m: usize) -> u32 {
    usize::BITS - m.leading_zeros()
}

/// rocSPARSE's csrsv buffer size (m > 0).
fn sv(e: usize, trans: bool, m: usize, nnz: usize) -> usize {
    let s = 256 + 3 * up(4 * m, 256) + rsort(m, bits_of(m));
    if trans { s.max(rsort(nnz, bits_of(m)) + up(4 * nnz, 256) + up(e.max(4) * nnz, 256)) } else { s }
}

/// rocSPARSE's csrsm buffer size (m, nrhs > 0).
fn sm(e: usize, trans: bool, m: usize, nrhs: usize, nnz: usize) -> usize {
    if nrhs == 1 {
        return sv(e, trans, m, nnz) + up(e * m, 256);
    }
    let mut bd = 512;
    while nrhs <= bd && bd > 32 {
        bd >>= 1;
    }
    bd <<= 1;
    let mut s = 256 + up(4 * m * ((nrhs - 1) / bd + 1), 256) + 2 * up(4 * m, 256) + rsort(m, bits_of(m));
    s += up(e * m * nrhs, 256);
    if trans {
        s += rsort(nnz, bits_of(m)) + up(4 * nnz, 256) + up(e.max(4) * nnz, 256);
    }
    s
}

/// rocSOLVER's requests [analysis, refactlu/refactchol, solve] for T's arrays `given` or null (rocSPARSE's buffer
/// size functions then refuse and rocSOLVER keeps 0). The solve's two sizes are one request, each rounded to 64 bytes
/// as rocBLAS sums them (the mock rocBLAS adds no rounding of its own).
fn want_sizes(e: usize, chol: bool, n: usize, nrhs: usize, nnz: usize, given: bool) -> [usize; 3] {
    if n == 0 {
        return [0; 3];
    }
    let fact = if given { sv(e, false, n, nnz) } else { 0 };
    let solves = if given && nrhs > 0 { sm(e, chol, n, nrhs, nnz).max(sm(e, false, n, nrhs, nnz)) } else { 0 };
    let solve = if nrhs == 0 { 0 } else { up(solves, 64) + up(e * n * nrhs, 64) };
    [fact.max(solves), fact.max(4 * n), solve]
}

/// The size queries [analysis, refactorization, solve] of rfinfo r with T's arrays at a dummy address (a size query
/// reads nothing) or null: (status, size).
fn queried<T: F>(h: H, r: *mut c_void, chol: bool, n: i32, nrhs: i32, nnz: i32, given: bool) -> [(u32, usize); 3] {
    let (p, v) = if given { (0x100usize as P, 0x100usize as *mut T) } else { (null_mut(), null_mut()) };
    let pre = T::P;
    let q = |f: &dyn Fn() -> u32| {
        rocblas::size_query(h, true);
        let s = f();
        (s, rocblas::size_query(h, false))
    };
    [
        q(&|| {
            rs!(format!("rocsolver_{pre}csrrf_analysis"), (H, i32, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, P, *mut T, i32, *mut c_void);
                h, n, nrhs, nnz, p, p, v, nnz, p, p, v, p, p, v, n, r)
        }),
        q(&|| {
            if chol {
                rs!(format!("rocsolver_{pre}csrrf_refactchol"), (H, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, *mut c_void);
                    h, n, nnz, p, p, v, nnz, p, p, v, p, r)
            } else {
                rs!(format!("rocsolver_{pre}csrrf_refactlu"), (H, i32, i32, P, P, *mut T, i32, P, P, *mut T, P, P, *mut c_void);
                    h, n, nnz, p, p, v, nnz, p, p, v, p, p, r)
            }
        }),
        q(&|| {
            rs!(format!("rocsolver_{pre}csrrf_solve"), (H, i32, i32, i32, P, P, *mut T, P, P, *mut T, i32, *mut c_void);
                h, n, nrhs, nnz, p, p, v, p, p, v, n, r)
        }),
    ]
}

fn splitlu_size<T: F>(h: H, n: i32, nnz: i32) -> (u32, usize) {
    let (p, v) = (0x100usize as P, 0x100usize as *mut T);
    rocblas::size_query(h, true);
    let s = rs!(format!("rocsolver_{}csrrf_splitlu", T::P), (H, i32, i32, P, P, *mut T, P, P, *mut T, P, P, *mut T);
        h, n, nnz, p, p, v, p, p, v, p, p, v);
    (s, rocblas::size_query(h, false))
}

/// The status of a size query that requested `size` bytes of a fresh query: size_increased, or size_unchanged for 0.
fn grew(size: usize) -> u32 {
    if size > 0 { 9 } else { 10 }
}

#[test]
fn size_queries_return_rocsolvers_requests_with_rocsparses_buffer_sizes() {
    let (_g, h) = setup!();
    let default_block_id = std::env::var_os("ROCPRIM_USE_ATOMIC_BLOCK_ID").is_none();
    fn all<T: F>(h: H, check_onesweep: bool) {
        let e = size_of::<T>();
        for chol in [false, true] {
            let r = rfinfo(h, if chol { 272 } else { 271 });
            let cases = [
                (0usize, 1usize, 0usize),
                (1, 1, 1),
                (10, 0, 30),
                (10, 1, 30),
                (10, 3, 30),
                (10, 70, 30),
                (10, 600, 30),
                (10, 1100, 30),
                (1000, 1, 3000),
                (1025, 2, 5000),
                (5000, 64, 2000),
                (300000, 1, 900000),
                (300000, 5, 1100000),
                (2000000, 2, 6000000),
            ];
            for (n, nrhs, nnz) in cases {
                if n > 1 << 20 && !check_onesweep {
                    continue;
                }
                for given in [true, false] {
                    let got = queried::<T>(h, r, chol, n as i32, nrhs as i32, nnz as i32, given);
                    let want = want_sizes(e, chol, n, nrhs, nnz, given);
                    let what = format!("{} chol {chol} n {n} nrhs {nrhs} nnz {nnz} given {given}", T::P);
                    assert_eq!(got.map(|g| g.1), want, "{what}");
                    assert_eq!(got.map(|g| g.0), want.map(grew), "{what}: statuses");
                }
                let want = if n == 0 || nnz == 0 { 0 } else { scan(n) + 8 * n };
                assert_eq!(splitlu_size::<T>(h, n as i32, nnz as i32), (grew(want), want), "splitlu n {n} nnz {nnz}");
            }
            assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
        }
    }
    all::<f32>(h, default_block_id);
    all::<f64>(h, default_block_id);

    // worked values (double, n 10, 30 entries): csrsv 256 + 3 x 256 (three arrays of 10 ints) + 256 (one-block sort)
    // = 1280; csrsm of one column adds a 256-byte column; of three, 256 + 256 (flags) + 2 x 256 + 256 (sort) + 256
    // (B's transpose) = 1536, transposed 768 more (sort 256, indices 256, values 256)
    let r = rfinfo(h, 271);
    assert_eq!(queried::<f64>(h, r, false, 10, 1, 30, true).map(|g| g.1), [1536, 1280, 1536 + 128]);
    assert_eq!(queried::<f64>(h, r, false, 10, 0, 30, true).map(|g| g.1), [1280, 1280, 0]);
    // rocSPARSE refuses null arrays: only refactlu's n ints and the solve's permuted values remain
    assert_eq!(queried::<f64>(h, r, false, 10, 1, 30, false).map(|g| g.1), [0, 40, 128]);
    // 300000 rows: three arrays of 1200128 bytes, the merge sort's 294 partitions
    assert_eq!(queried::<f64>(h, r, false, 300000, 0, 900000, true)[1].1, 256 + 3 * 1200128 + 4 * 294);
    if default_block_id {
        // 2000000 rows, 21 bits: onesweep's 3 x 256 + 256 offsets, 123 x 256 lookback states, the block id
        assert_eq!(queried::<f64>(h, r, false, 2000000, 0, 6000000, true)[1].1, 256 + 24000000 + 8192 + 125952 + 4);
    }
    assert_eq!(splitlu_size::<f64>(h, 10, 30), (9, 8 * 65 + 4 + 80));
    assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
    let r = rfinfo(h, 272);
    assert_eq!(queried::<f64>(h, r, true, 10, 3, 30, true).map(|g| g.1), [2304, 1280, 2304 + 256]);
    assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
    // sumlu needs none: size_unchanged
    rocblas::size_query(h, true);
    let x = 0x100usize as P;
    let st = rs!("rocsolver_dcsrrf_sumlu", (H, i32, i32, P, P, *mut f64, i32, P, P, *mut f64, P, P, *mut f64);
        h, 10, 20, x, x, x.cast(), 20, x, x, x.cast(), x, x, x.cast());
    assert_eq!((st, rocblas::size_query(h, false)), (10, 0));
    // a null rfinfo: rocSOLVER's query reads it for n > 0 (a fault), here invalid_pointer; n = 0 needs none
    let null = null_mut();
    assert_eq!(queried::<f64>(h, null, false, 10, 1, 30, true).map(|g| g.0), [3, 3, 3]);
    assert_eq!(queried::<f64>(h, null, false, 0, 1, 0, true), [(10, 0); 3]);
}

// ---------------------------------------------------------------------------------------------------------------
// Streams and the nrhs = 0 analysis

/// The device arrays of a problem and the calls on it.
struct Calls<'a> {
    h: H,
    pr: &'a Problem<f64>,
    a: (Dev<i32>, Dev<i32>, Dev<f64>),
    t: (Dev<i32>, Dev<i32>, Dev<f64>),
    p: Dev<i32>,
    q: Dev<i32>,
}

impl<'a> Calls<'a> {
    fn new(h: H, pr: &'a Problem<f64>) -> Self {
        let n = pr.p.len();
        let pp: Vec<i32> = pr.p.iter().map(|&x| x as i32).collect();
        let qq: Vec<i32> = pr.q.iter().map(|&x| x as i32).collect();
        Calls { h, pr, a: pr.a.dev(), t: pr.t.dev(), p: Dev::packed(&pp, n, 1), q: Dev::packed(&qq, n, 1) }
    }
    fn n(&self) -> i32 {
        self.pr.p.len() as i32
    }
    fn analysis(&self, nrhs: i32, b: *mut f64, r: *mut c_void) -> u32 {
        let (n, nnz_a, nnz_t) = (self.n(), self.pr.a.ind.len() as i32, self.pr.t.ind.len() as i32);
        let ((pa, ia, va), (pt, it, vt)) = (&self.a, &self.t);
        rs!("rocsolver_dcsrrf_analysis", (H, i32, i32, i32, P, P, *mut f64, i32, P, P, *mut f64, P, P, *mut f64, i32, *mut c_void);
            self.h, n, nrhs, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), self.p.ptr(), self.q.ptr(), b, n, r)
    }
    fn refact(&self, chol: bool, r: *mut c_void) -> u32 {
        let (n, nnz_a, nnz_t) = (self.n(), self.pr.a.ind.len() as i32, self.pr.t.ind.len() as i32);
        let ((pa, ia, va), (pt, it, vt)) = (&self.a, &self.t);
        if chol {
            rs!("rocsolver_dcsrrf_refactchol", (H, i32, i32, P, P, *mut f64, i32, P, P, *mut f64, P, *mut c_void);
                self.h, n, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), self.q.ptr(), r)
        } else {
            rs!("rocsolver_dcsrrf_refactlu", (H, i32, i32, P, P, *mut f64, i32, P, P, *mut f64, P, P, *mut c_void);
                self.h, n, nnz_a, pa.ptr(), ia.ptr(), va.ptr(), nnz_t, pt.ptr(), it.ptr(), vt.ptr(), self.p.ptr(), self.q.ptr(), r)
        }
    }
    fn solve(&self, nrhs: i32, b: &Dev<f64>, r: *mut c_void) -> u32 {
        let (n, nnz_t) = (self.n(), self.pr.t.ind.len() as i32);
        let (pt, it, vt) = &self.t;
        rs!("rocsolver_dcsrrf_solve", (H, i32, i32, i32, P, P, *mut f64, P, P, *mut f64, i32, *mut c_void);
            self.h, n, nrhs, nnz_t, pt.ptr(), it.ptr(), vt.ptr(), self.p.ptr(), self.q.ptr(), b.ptr(), n, r)
    }
}

/// Random right-hand sides, column-major n x nrhs (leading dimension n), and as columns.
fn rhs(n: usize, nrhs: usize, rng: &mut Rng) -> (Dev<f64>, Vec<Vec<f64>>) {
    let cols: Vec<Vec<f64>> = (0..nrhs).map(|_| (0..n).map(|_| rng.f()).collect()).collect();
    (Dev::packed(&cols.concat(), n * nrhs, 1), cols)
}

/// Each column gathered by `p`: x[i] = b[p[i]].
fn gathered(cols: &[Vec<f64>], p: &[usize]) -> Vec<f64> {
    cols.iter().flat_map(|c| p.iter().map(|&i| c[i]).collect::<Vec<_>>()).collect()
}

/// Begins a relaxed capture of stream s.
fn begin(s: zlocm_cuda::CUstream) {
    assert_eq!(unsafe { (driver().unwrap().cuStreamBeginCapture_v2)(s, 2) }, CUDA_SUCCESS);
}

/// Ends the capture of stream s, its graph.
fn end(s: zlocm_cuda::CUstream) -> zlocm_cuda::CUgraph {
    let mut g = null_mut();
    assert_eq!(unsafe { (driver().unwrap().cuStreamEndCapture)(s, &mut g) }, CUDA_SUCCESS);
    g
}

/// Runs graph g on stream s and waits; destroys it.
fn launch(g: zlocm_cuda::CUgraph, s: zlocm_cuda::CUstream) {
    let d = driver().unwrap();
    let mut exec = null_mut();
    unsafe {
        assert_eq!((d.cuGraphInstantiateWithFlags)(&mut exec, g, 0), CUDA_SUCCESS);
        assert_eq!((d.cuGraphLaunch)(exec, s), CUDA_SUCCESS);
        assert_eq!((d.cuStreamSynchronize)(s), CUDA_SUCCESS);
        assert_eq!((d.cuGraphExecDestroy)(exec), CUDA_SUCCESS);
        assert_eq!((d.cuGraphDestroy)(g), CUDA_SUCCESS);
    }
}

#[test]
fn rocsparses_work_runs_on_the_stream_the_rfinfo_was_created_with() {
    let (_g, h) = setup!();
    let d = driver().unwrap();
    let (mut s1, mut s2) = (null_mut(), null_mut());
    unsafe {
        assert_eq!((d.cuStreamCreate)(&mut s1, 1), CUDA_SUCCESS);
        assert_eq!((d.cuStreamCreate)(&mut s2, 1), CUDA_SUCCESS);
    }
    // the rfinfo made while the handle's stream is s1; the calls on s2
    assert_eq!(unsafe { rocblas::rocblas_set_stream(h, s1) }, 0);
    let r = rfinfo(h, 271);
    assert_eq!(unsafe { rocblas::rocblas_set_stream(h, s2) }, 0);
    let mut rng = Rng(51);
    let n = 60;
    let pr = problem::<f64>(n, false, 3, &mut rng);
    let c = Calls::new(h, &pr);
    let (b, cols) = rhs(n, 1, &mut rng);

    // the analysis is rocSPARSE's only: its host round trips fail under s1's capture, s2's does not concern it
    begin(s1);
    assert_eq!(c.analysis(1, b.ptr(), r), 6, "analysis with the rfinfo's stream captured");
    unsafe { (d.cuGraphDestroy)(end(s1)) };
    begin(s2);
    assert_eq!(c.analysis(1, b.ptr(), r), 0, "analysis with the handle's stream captured");
    unsafe { (d.cuGraphDestroy)(end(s2)) };

    // refactlu: P A Q onto T on s2, now; csrilu0 on s1, held in its capture until the graph runs
    begin(s1);
    assert_eq!(c.refact(false, r), 0);
    let g = end(s1);
    assert_eq!(unsafe { (d.cuStreamSynchronize)(s2) }, CUDA_SUCCESS);
    bits(&c.t.2.get(0)[..pr.t.val.len()], &pr.t0.val, "T after rocSOLVER's part (s2)");
    launch(g, s1);
    bits(&c.t.2.get(0)[..pr.t.val.len()], &pr.want_t.val, "T after rocSPARSE's part (s1)");

    // solve: B gathered by P and scattered by Q on s2; the triangular solves on s1, in place, when the graph runs
    begin(s1);
    assert_eq!(c.solve(1, &b, r), 0);
    let g = end(s1);
    assert_eq!(unsafe { (d.cuStreamSynchronize)(s2) }, CUDA_SUCCESS);
    let mut b1 = vec![0.0; n];
    for (i, x) in gathered(&cols, &pr.p).into_iter().enumerate() {
        b1[pr.q[i]] = x;
    }
    bits(&b.get(0), &b1, "B after rocSOLVER's part (s2)");
    launch(g, s1);
    csrsv(&pr.want_t, &mut b1, false, true);
    csrsv(&pr.want_t, &mut b1, true, false);
    bits(&b.get(0), &b1, "B after rocSPARSE's part (s1)");

    // the rocSPARSE part follows the rfinfo, not the handle: with both on s1 the solve is rocSOLVER's
    assert_eq!(unsafe { rocblas::rocblas_set_stream(h, s1) }, 0);
    let (b, cols) = rhs(n, 1, &mut rng);
    assert_eq!(c.solve(1, &b, r), 0);
    bits(&b.get(0), &rf_solve(&pr.want_t, false, &pr.p, &pr.q, &cols)[0], "solve on one stream");
    unsafe {
        assert_eq!(rocblas::rocblas_set_stream(h, null_mut()), 0);
        assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
        assert_eq!((d.cuStreamDestroy_v2)(s1), CUDA_SUCCESS);
        assert_eq!((d.cuStreamDestroy_v2)(s2), CUDA_SUCCESS);
    }
}

#[test]
fn an_analysis_without_right_hand_sides_leaves_the_solves_unanalysed() {
    let (_g, h) = setup!();
    let mut rng = Rng(61);
    let n = 40;
    // LU: the refactorization works; a solve finds no analysis of L: B is left gathered by P, invalid_pointer
    let pr = problem::<f64>(n, false, 3, &mut rng);
    let c = Calls::new(h, &pr);
    let r = rfinfo(h, 271);
    assert_eq!(c.analysis(0, null_mut(), r), 0);
    assert_eq!(c.refact(false, r), 0);
    bits(&c.t.2.get(0)[..pr.t.val.len()], &pr.want_t.val, "refactlu after an nrhs = 0 analysis");
    for nrhs in [1, 3] {
        let (b, cols) = rhs(n, nrhs, &mut rng);
        assert_eq!(c.solve(nrhs as i32, &b, r), 3, "solve of {nrhs} without the solves' analysis");
        bits(&b.get(0), &gathered(&cols, &pr.p), "B gathered only");
    }
    // an analysis with right-hand sides adds them; a later nrhs = 0 analysis keeps them
    let (b, _) = rhs(n, 1, &mut rng);
    assert_eq!(c.analysis(1, b.ptr(), r), 0);
    assert_eq!(c.analysis(0, null_mut(), r), 0);
    assert_eq!(c.refact(false, r), 0);
    for nrhs in [1, 3] {
        let (b, cols) = rhs(n, nrhs, &mut rng);
        assert_eq!(c.solve(nrhs as i32, &b, r), 0);
        let want = rf_solve(&pr.want_t, false, &pr.p, &pr.q, &cols);
        bits(&b.get(0), &want.concat(), &format!("solve of {nrhs} on kept analyses"));
    }
    assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);

    // Cholesky after an LU analysis with right-hand sides: the solve with L (infoL's no-operation lower slot) is
    // kept, the one with L' (infoU's transposed slot) never made: B is left as L^-1 Q' B, invalid_pointer
    let pr = problem::<f64>(n, true, 3, &mut rng);
    let c = Calls::new(h, &pr);
    let r = rfinfo(h, 271);
    let (b, _) = rhs(n, 1, &mut rng);
    assert_eq!(c.analysis(1, b.ptr(), r), 0);
    assert_eq!(rs!("rocsolver_set_rfinfo_mode", (*mut c_void, u32); r, 272), 0);
    assert_eq!(c.analysis(0, null_mut(), r), 0);
    assert_eq!(c.refact(true, r), 0);
    bits(&c.t.2.get(0)[..pr.t.val.len()], &pr.want_t.val, "refactchol after an nrhs = 0 analysis");
    let (b, cols) = rhs(n, 1, &mut rng);
    assert_eq!(c.solve(1, &b, r), 3);
    let mut want = gathered(&cols, &pr.q);
    csrsv(&pr.want_t, &mut want, false, false);
    bits(&b.get(0), &want, "B after the solve with L");
    // a Cholesky analysis with right-hand sides makes L'
    assert_eq!(c.analysis(1, b.ptr(), r), 0);
    let (b, cols) = rhs(n, 1, &mut rng);
    assert_eq!(c.solve(1, &b, r), 0);
    bits(&b.get(0), &rf_solve(&pr.want_t, true, &pr.p, &pr.q, &cols)[0], "Cholesky solve");
    assert_eq!(rs!("rocsolver_destroy_rfinfo", (*mut c_void); r), 0);
}
