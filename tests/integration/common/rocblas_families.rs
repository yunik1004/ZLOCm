//! The BLAS families of the rocBLAS function tests: each one's problem (sizes, enumerations, operands) and its
//! reference on the CPU, in f64 complex arithmetic (real types are complex values with no imaginary part), and the
//! type combinations of the `_ex` families. Included with `#[path]` beside `rocblas.rs`.
#![allow(dead_code, clippy::needless_range_loop)]

use crate::harness::{Batch, Kind, ONE, Problem, Role, Z, ZERO, z};
use std::collections::BTreeMap;

// rocBLAS's enumerations.
const N: u32 = 111;
const T: u32 = 112;
const C: u32 = 113;
const UPPER: u32 = 121;
const LOWER: u32 = 122;
const NON_UNIT: u32 = 131;
const UNIT: u32 = 132;
const LEFT: u32 = 141;
const RIGHT: u32 = 142;

const DATA: Role = Role::Data;
const HOST: Role = Role::Host;

// ---- vectors and matrices ----

/// Elements of a vector of `n` at increment `inc`.
pub fn vlen(n: i64, inc: i64) -> usize {
    (1 + (n - 1) * inc.abs()) as usize
}

/// The index of element `i` of a vector of `n` at increment `inc` (BLAS's: from the end when negative).
fn vi(n: i64, inc: i64, i: usize) -> usize {
    if inc >= 0 { i * inc as usize } else { (n as usize - 1 - i) * (-inc) as usize }
}

fn getv(v: &[Z], n: i64, inc: i64) -> Vec<Z> {
    (0..n as usize).map(|i| v[vi(n, inc, i)]).collect()
}

fn setv(v: &mut [Z], n: i64, inc: i64, x: &[Z]) {
    for i in 0..n as usize {
        v[vi(n, inc, i)] = x[i];
    }
}

/// A dense matrix, column-major.
#[derive(Clone, Debug)]
struct M {
    r: usize,
    c: usize,
    d: Vec<Z>,
}

impl M {
    fn zeros(r: usize, c: usize) -> M {
        M { r, c, d: vec![ZERO; r * c] }
    }
    fn identity(n: usize) -> M {
        let mut m = M::zeros(n, n);
        for i in 0..n {
            m.set(i, i, ONE);
        }
        m
    }
    fn at(&self, i: usize, j: usize) -> Z {
        self.d[i + j * self.r]
    }
    fn set(&mut self, i: usize, j: usize, v: Z) {
        self.d[i + j * self.r] = v;
    }
    /// The `r` x `c` matrix at leading dimension `ld` of `a`.
    fn load(a: &[Z], r: usize, c: usize, ld: usize) -> M {
        let mut m = M::zeros(r, c);
        for j in 0..c {
            for i in 0..r {
                m.set(i, j, a[i + j * ld]);
            }
        }
        m
    }
    fn store(&self, a: &mut [Z], ld: usize) {
        for j in 0..self.c {
            for i in 0..self.r {
                a[i + j * ld] = self.at(i, j);
            }
        }
    }
    /// op(self) for rocBLAS's operation `t`.
    fn op(&self, t: u32) -> M {
        if t == N {
            return self.clone();
        }
        let mut m = M::zeros(self.c, self.r);
        for j in 0..self.c {
            for i in 0..self.r {
                let v = self.at(i, j);
                m.set(j, i, if t == C { v.conj() } else { v });
            }
        }
        m
    }
    fn mul(&self, o: &M) -> M {
        assert_eq!(self.c, o.r);
        let mut m = M::zeros(self.r, o.c);
        for j in 0..o.c {
            for i in 0..self.r {
                let mut s = ZERO;
                for p in 0..self.c {
                    s = s + self.at(i, p) * o.at(p, j);
                }
                m.set(i, j, s);
            }
        }
        m
    }
    fn scale(&self, a: Z) -> M {
        M { r: self.r, c: self.c, d: self.d.iter().map(|&v| a * v).collect() }
    }
    fn add(&self, o: &M) -> M {
        M { r: self.r, c: self.c, d: self.d.iter().zip(&o.d).map(|(&a, &b)| a + b).collect() }
    }
    /// The inverse, by Gauss-Jordan elimination with partial pivoting.
    fn inv(&self) -> M {
        let n = self.r;
        let (mut a, mut b) = (self.clone(), M::identity(n));
        for col in 0..n {
            let p = (col..n).max_by(|&x, &y| a.at(x, col).abs().total_cmp(&a.at(y, col).abs())).unwrap();
            for j in 0..n {
                let (t, u) = (a.at(col, j), a.at(p, j));
                a.set(col, j, u);
                a.set(p, j, t);
                let (t, u) = (b.at(col, j), b.at(p, j));
                b.set(col, j, u);
                b.set(p, j, t);
            }
            let d = a.at(col, col);
            for j in 0..n {
                a.set(col, j, a.at(col, j) / d);
                b.set(col, j, b.at(col, j) / d);
            }
            for i in 0..n {
                if i != col {
                    let f = a.at(i, col);
                    for j in 0..n {
                        a.set(i, j, a.at(i, j) - f * a.at(col, j));
                        b.set(i, j, b.at(i, j) - f * b.at(col, j));
                    }
                }
            }
        }
        b
    }
    fn col(v: &[Z]) -> M {
        M { r: v.len(), c: 1, d: v.to_vec() }
    }
}

/// Whether (i, j) is in the `uplo` triangle.
fn in_tri(uplo: u32, i: usize, j: usize) -> bool {
    if uplo == UPPER { i <= j } else { i >= j }
}

/// The full matrix of the symmetric (`herm`: Hermitian, its diagonal real) `n` x `n` matrix whose `uplo` triangle
/// `get(i, j)` gives.
fn full_sym(n: usize, uplo: u32, herm: bool, get: impl Fn(usize, usize) -> Z) -> M {
    let mut m = M::zeros(n, n);
    for j in 0..n {
        for i in 0..n {
            let v = if in_tri(uplo, i, j) {
                let v = get(i, j);
                if herm && i == j { v.real() } else { v }
            } else {
                let v = get(j, i);
                if herm { v.conj() } else { v }
            };
            m.set(i, j, v);
        }
    }
    m
}

/// The triangular matrix of the `uplo` triangle `get(i, j)` gives (`diag` unit: ones on the diagonal).
fn full_tri(n: usize, uplo: u32, diag: u32, get: impl Fn(usize, usize) -> Z) -> M {
    let mut m = M::zeros(n, n);
    for j in 0..n {
        for i in 0..n {
            if i == j && diag == UNIT {
                m.set(i, j, ONE);
            } else if in_tri(uplo, i, j) {
                m.set(i, j, get(i, j));
            }
        }
    }
    m
}

/// The index of (i, j), in the `uplo` triangle, in packed storage of order `n`.
fn packed(uplo: u32, n: usize, i: usize, j: usize) -> usize {
    if uplo == UPPER { i + j * (j + 1) / 2 } else { i + (2 * n - j - 1) * j / 2 }
}

/// The index of (i, j), in the `uplo` triangle within `k` diagonals, in symmetric band storage at `ld`.
fn sband(uplo: u32, k: usize, ld: usize, i: usize, j: usize) -> usize {
    if uplo == UPPER { k + i - j + j * ld } else { i - j + j * ld }
}

fn within_band(uplo: u32, k: usize, i: usize, j: usize) -> bool {
    in_tri(uplo, i, j) && i.abs_diff(j) <= k
}

/// Makes the diagonal of the `n` x `n` matrix at `ld` (`index` of (i, i)) dominant: solves stay well conditioned.
fn dominant(a: &mut [Z], n: usize, index: impl Fn(usize) -> usize) {
    for i in 0..n {
        let v = a[index(i)];
        a[index(i)] = z(2.5 + v.re.abs(), v.im);
    }
}

// ---- problems ----

/// The problem of `family`, with `batches` batches.
pub fn problem(family: &str, b: usize) -> Problem {
    let (m, n, k) = (6i64, 5i64, 4i64);
    let mut p;
    match family {
        "axpy" | "axpy_ex" => {
            p = Problem::new(r_axpy);
            p.int("n", n).int("incx", 2).int("incy", -1).scalar("alpha", z(0.75, -0.5));
            p.operand("x", DATA, vlen(n, 2), b, 1).operand("y", DATA, vlen(n, 1), b, 2);
        }
        "copy" | "swap" => {
            p = Problem::new(if family == "copy" { r_copy } else { r_swap });
            p.int("n", n).int("incx", 2).int("incy", -1);
            p.operand("x", DATA, vlen(n, 2), b, 1).operand("y", DATA, vlen(n, 1), b, 2);
        }
        "scal" | "scal_ex" => {
            p = Problem::new(r_scal);
            p.int("n", n).int("incx", 2).scalar("alpha", z(-1.25, 0.5));
            p.operand("x", DATA, vlen(n, 2), b, 1);
        }
        "dot" | "dotc" | "dot_ex" | "dotc_ex" => {
            p = Problem::new(if family.starts_with("dotc") { r_dotc } else { r_dot });
            p.int("n", n).int("incx", 2).int("incy", -1);
            p.operand("x", DATA, vlen(n, 2), b, 1).operand("y", DATA, vlen(n, 1), b, 2);
            p.operand("result", HOST, 1, b, 3);
        }
        "nrm2" | "asum" | "iamax" | "iamin" | "nrm2_ex" => {
            p = Problem::new(match family {
                "asum" => r_asum,
                "iamax" => r_iamax,
                "iamin" => r_iamin,
                _ => r_nrm2,
            });
            p.int("n", n).int("incx", 2);
            p.operand("x", DATA, vlen(n, 2), b, 1).operand("result", HOST, 1, b, 3);
        }
        "rot" | "rot_ex" => {
            p = Problem::new(r_rot);
            p.int("n", n).int("incx", 2).int("incy", -1).scalar("c", z(0.6, 0.)).scalar("s", z(0.8, 0.3));
            p.operand("x", DATA, vlen(n, 2), b, 1).operand("y", DATA, vlen(n, 1), b, 2);
        }
        "rotg" => {
            p = Problem::new(r_rotg);
            for (i, name) in ["a", "b", "c", "s"].iter().enumerate() {
                p.operand(name, HOST, 1, b, 5 + i as u32);
            }
            p.work = 32.;
        }
        "rotm" => {
            p = Problem::new(r_rotm);
            p.int("n", n).int("incx", 2).int("incy", -1);
            p.operand("x", DATA, vlen(n, 2), b, 1).operand("y", DATA, vlen(n, 1), b, 2);
            p.operand("param", HOST, 5, b, 3);
            // Flags -1, 0 and 1 across the batches.
            let flag = std::cell::Cell::new(-2.);
            p.adjust("param", |v| {
                flag.set(if flag.get() >= 1. { -1. } else { flag.get() + 1. });
                v[0] = z(flag.get(), 0.);
            });
        }
        "rotmg" => {
            p = Problem::new(r_rotmg);
            for (i, name) in ["d1", "d2", "x1", "y1"].iter().enumerate() {
                p.operand(name, HOST, 1, b, 5 + i as u32);
            }
            p.adjust("d1", |v| v[0] = z(0.5 + v[0].re.abs(), 0.)).adjust("d2", |v| v[0] = z(0.5 + v[0].re.abs(), 0.));
            p.operand("param", HOST, 5, b, 9);
            p.work = 64.;
        }
        "gemv" => {
            p = Problem::new(r_gemv);
            let lda = m + 1;
            p.int("m", m).int("n", n).int("lda", lda).int("incx", 2).int("incy", -1).en("trans", T).en("transa", T);
            p.scalar("alpha", z(0.75, 0.25)).scalar("beta", z(-0.5, 0.5));
            p.operand("a", DATA, (lda * n) as usize, b, 1);
            p.operand("x", DATA, vlen(m, 2), b, 2).operand("y", DATA, vlen(n, 1), b, 3);
        }
        "gbmv" => {
            p = Problem::new(r_gbmv);
            let (kl, ku) = (2, 1);
            let lda = kl + ku + 2;
            p.int("m", m).int("n", n).int("kl", kl).int("ku", ku).int("lda", lda).int("incx", 2).int("incy", -1);
            p.en("trans", N).en("transa", N).scalar("alpha", z(0.75, 0.25)).scalar("beta", z(-0.5, 0.5));
            p.operand("a", DATA, (lda * n) as usize, b, 1);
            p.operand("x", DATA, vlen(n, 2), b, 2).operand("y", DATA, vlen(m, 1), b, 3);
        }
        "hemv" | "symv" | "hbmv" | "sbmv" | "hpmv" | "spmv" => {
            p = Problem::new(r_symv);
            let kb = 2;
            let lda = if family.ends_with("bmv") { kb + 2 } else { n + 1 };
            p.int("n", n).int("k", kb).int("lda", lda).int("incx", 2).int("incy", -1).en("uplo", LOWER);
            p.en("herm", u32::from(family.starts_with('h'))).en("band", u32::from(family.ends_with("bmv")));
            p.scalar("alpha", z(0.75, 0.25)).scalar("beta", z(-0.5, 0.5));
            if family.ends_with("pmv") {
                p.operand("ap", DATA, (n * (n + 1) / 2) as usize, b, 1);
            } else {
                p.operand("a", DATA, (lda * n) as usize, b, 1);
            }
            p.operand("x", DATA, vlen(n, 2), b, 2).operand("y", DATA, vlen(n, 1), b, 3);
        }
        "ger" | "geru" | "gerc" => {
            p = Problem::new(r_ger);
            let lda = m + 1;
            p.int("m", m).int("n", n).int("lda", lda).int("incx", 2).int("incy", -1);
            p.en("conj", if family == "gerc" { 1 } else { 0 }).scalar("alpha", z(0.75, 0.25));
            p.operand("x", DATA, vlen(m, 2), b, 2).operand("y", DATA, vlen(n, 1), b, 3);
            p.operand("a", DATA, (lda * n) as usize, b, 1);
        }
        "her" | "syr" | "hpr" | "spr" | "her2" | "syr2" | "hpr2" | "spr2" => {
            p = Problem::new(r_syr);
            let lda = n + 1;
            p.int("n", n).int("lda", lda).int("incx", 2).int("incy", -1).en("uplo", UPPER);
            p.en("herm", u32::from(family.starts_with('h'))).en("two", u32::from(family.ends_with('2')));
            p.scalar("alpha", z(0.75, 0.25)).operand("x", DATA, vlen(n, 2), b, 2);
            if family.ends_with('2') {
                p.operand("y", DATA, vlen(n, 1), b, 3);
            }
            if family.contains('p') {
                p.operand("ap", DATA, (n * (n + 1) / 2) as usize, b, 1);
            } else {
                p.operand("a", DATA, (lda * n) as usize, b, 1);
            }
        }
        "trmv" | "trsv" | "tbmv" | "tbsv" | "tpmv" | "tpsv" => {
            p = Problem::new(r_trmv);
            let kb = 2;
            let band = family.starts_with("tb");
            let lda = if band { kb + 2 } else { n + 1 };
            p.int("n", n).int("k", kb).int("lda", lda).int("incx", -2).en("uplo", UPPER);
            p.en("trans", T).en("transa", T).en("diag", NON_UNIT);
            p.en("solve", u32::from(family.ends_with("sv"))).en("band", u32::from(band));
            if family.starts_with("tp") {
                p.operand("ap", DATA, (n * (n + 1) / 2) as usize, b, 1);
                let nn = n as usize;
                p.adjust("ap", |v| dominant(v, nn, |i| packed(UPPER, nn, i, i)));
            } else {
                p.operand("a", DATA, (lda * n) as usize, b, 1);
                let (nn, ld) = (n as usize, lda as usize);
                if band {
                    p.adjust("a", |v| dominant(v, nn, |i| sband(UPPER, kb as usize, ld, i, i)));
                } else {
                    p.adjust("a", |v| dominant(v, nn, |i| i + i * ld));
                }
            }
            p.operand("x", DATA, vlen(n, 2), b, 2);
            p.work = 64.;
        }
        "gemm" | "gemm_ex" => {
            p = Problem::new(r_gemm);
            let (lda, ldb, ldc) = (k + 1, k + 2, m + 1);
            p.int("m", m).int("n", n).int("k", k).int("lda", lda).int("ldb", ldb).int("ldc", ldc).int("ldd", ldc + 1);
            p.en("transa", T).en("transb", N).scalar("alpha", z(0.75, 0.25)).scalar("beta", z(-0.5, 0.5));
            p.operand("a", DATA, (lda * m) as usize, b, 1).operand("b", DATA, (ldb * n) as usize, b, 2);
            p.operand("c", DATA, (ldc * n) as usize, b, 3);
            if family == "gemm_ex" {
                p.operand("d", DATA, ((ldc + 1) * n) as usize, b, 4);
                p.en("algo", 0).int("solution_index", 0).int("flags", 0);
            }
            p.work = 16.;
        }
        "geam" => {
            p = Problem::new(r_geam);
            let (lda, ldb, ldc) = (n + 1, m + 2, m + 1);
            p.int("m", m).int("n", n).int("lda", lda).int("ldb", ldb).int("ldc", ldc);
            p.en("transa", T).en("transb", N).scalar("alpha", z(0.75, 0.25)).scalar("beta", z(-0.5, 0.5));
            p.operand("a", DATA, (lda * m) as usize, b, 1).operand("b", DATA, (ldb * n) as usize, b, 2);
            p.operand("c", DATA, (ldc * n) as usize, b, 3);
        }
        "geam_ex" => {
            p = Problem::new(r_geam_ex);
            let (lda, ldb, ldc) = (k + 1, k + 2, m + 1);
            p.int("m", m).int("n", n).int("k", k).int("lda", lda).int("ldb", ldb).int("ldc", ldc).int("ldd", ldc + 1);
            p.en("transa", T).en("transb", N).en("geam_ex_op", 0);
            p.scalar("alpha", z(0.75, 0.)).scalar("beta", z(-0.5, 0.));
            p.operand("a", DATA, (lda * m) as usize, b, 1).operand("b", DATA, (ldb * n) as usize, b, 2);
            p.operand("c", DATA, (ldc * n) as usize, b, 3).operand("d", DATA, ((ldc + 1) * n) as usize, b, 4);
        }
        "dgmm" => {
            p = Problem::new(r_dgmm);
            let (lda, ldc) = (m + 1, m + 2);
            p.int("m", m).int("n", n).int("lda", lda).int("ldc", ldc).int("incx", 2).en("side", RIGHT);
            p.operand("a", DATA, (lda * n) as usize, b, 1).operand("x", DATA, vlen(n, 2), b, 2);
            p.operand("c", DATA, (ldc * n) as usize, b, 3);
        }
        "symm" | "hemm" => {
            p = Problem::new(r_symm);
            let (lda, ldb, ldc) = (m + 1, m + 2, m + 1);
            p.int("m", m).int("n", n).int("lda", lda).int("ldb", ldb).int("ldc", ldc).en("side", LEFT);
            p.en("uplo", LOWER).en("herm", u32::from(family == "hemm"));
            p.scalar("alpha", z(0.75, 0.25)).scalar("beta", z(-0.5, 0.5));
            p.operand("a", DATA, (lda * m) as usize, b, 1).operand("b", DATA, (ldb * n) as usize, b, 2);
            p.operand("c", DATA, (ldc * n) as usize, b, 3);
        }
        "syrk" | "herk" | "syr2k" | "her2k" | "syrkx" | "herkx" | "syrk_ex" => {
            p = Problem::new(r_syrk);
            let herm = family.starts_with('h');
            // A is n x k (trans N) or k x n.
            let trans = if family == "syrk_ex" {
                N
            } else if herm {
                C
            } else {
                T
            };
            let (lda, ldc) = (if trans == N { n + 1 } else { k + 1 }, n + 2);
            p.int("n", n).int("k", k).int("lda", lda).int("ldb", lda + 1).int("ldc", ldc);
            p.en("uplo", UPPER).en("trans", trans).en("transa", trans).en("herm", u32::from(herm));
            let kx = family.ends_with("kx");
            p.en(
                "kind",
                if family.contains("2k") {
                    2
                } else if kx {
                    1
                } else {
                    0
                },
            );
            p.scalar("alpha", z(0.75, 0.25)).scalar("beta", z(-0.5, 0.5));
            let cols = if trans == N { k } else { n };
            p.operand("a", DATA, (lda * cols) as usize, b, 1).operand("c", DATA, (ldc * n) as usize, b, 3);
            if family.contains("2k") || kx {
                p.operand("b", DATA, ((lda + 1) * cols) as usize, b, 2);
            }
            p.work = 16.;
        }
        "trmm" | "trsm" | "trsm_ex" => {
            p = Problem::new(if family == "trmm" { r_trmm } else { r_trsm });
            let (lda, ldb, ldc) = (n + 1, m + 2, m + 1);
            p.int("m", m).int("n", n).int("lda", lda).int("ldb", ldb).int("ldc", ldc).int("inva_size", 0);
            p.en("side", RIGHT).en("uplo", LOWER).en("transa", T).en("diag", NON_UNIT);
            p.scalar("alpha", z(0.75, 0.25));
            p.operand("a", DATA, (lda * n) as usize, b, 1).operand("b", DATA, (ldb * n) as usize, b, 2);
            let (nn, ld) = (n as usize, lda as usize);
            p.adjust("a", |v| dominant(v, nn, |i| i + i * ld));
            if family == "trmm" {
                p.operand("c", DATA, (ldc * n) as usize, b, 3);
            }
            p.work = 64.;
        }
        "gemmt" => {
            p = Problem::new(r_gemmt);
            let (lda, ldb, ldc) = (k + 1, n + 2, n + 1);
            p.int("n", n).int("k", k).int("lda", lda).int("ldb", ldb).int("ldc", ldc);
            p.en("uplo", LOWER).en("transa", T).en("transb", T);
            p.scalar("alpha", z(0.75, 0.25)).scalar("beta", z(-0.5, 0.5));
            p.operand("a", DATA, (lda * n) as usize, b, 1).operand("b", DATA, (ldb * k) as usize, b, 2);
            p.operand("c", DATA, (ldc * n) as usize, b, 3);
            p.work = 16.;
        }
        "trtri" => {
            p = Problem::new(r_trtri);
            let (lda, ldi) = (n + 1, n + 2);
            p.int("n", n).int("lda", lda).int("ldinva", ldi).en("uplo", UPPER).en("diag", NON_UNIT);
            p.operand("a", DATA, (lda * n) as usize, b, 1).operand("inva", DATA, (ldi * n) as usize, b, 2);
            let (nn, ld) = (n as usize, lda as usize);
            p.adjust("a", |v| dominant(v, nn, |i| i + i * ld));
            p.work = 64.;
        }
        _ => panic!("no family {family}"),
    }
    p
}

/// The type combinations of the `_ex` families (by operand, "exec" the execution or compute type); one empty one for
/// the others, whose types are their functions'.
pub fn combos(family: &str) -> Vec<BTreeMap<String, Kind>> {
    use Kind::*;
    let k = |c: char| match c {
        'h' => F16,
        'b' => Bf16,
        's' => F32,
        'd' => F64,
        'c' => C32,
        'z' => C64,
        'i' => I8,
        'I' => I32,
        _ => unreachable!(),
    };
    // Each combination: the letters of `names`' types.
    let make = |names: &[&str], letters: &[&str]| -> Vec<BTreeMap<String, Kind>> {
        letters.iter().map(|l| names.iter().zip(l.chars()).map(|(n, c)| (n.to_string(), k(c))).collect()).collect()
    };
    match family {
        "axpy_ex" => make(
            &["alpha", "x", "y", "exec"],
            &["hhhs", "shhs", "bbbs", "sbbs", "hhhh", "ssss", "dddd", "cccc", "zzzz"],
        ),
        "scal_ex" => make(
            &["alpha", "x", "exec"],
            &["hhs", "shs", "hhh", "bbs", "sbs", "sss", "ddd", "ccc", "zzz", "scc", "dzz"],
        ),
        "rot_ex" => make(
            &["x", "y", "cs", "c", "s", "exec"],
            &["bbbbbs", "hhhhhs", "ssssss", "dddddd", "cccccc", "ccsssc", "zzzzzz", "zzdddz"],
        )
        .into_iter()
        .map(|mut m| {
            // rot_ex's c and s are of cs's type; the execution type of the complex-and-real ones is complex.
            let cs = m["cs"];
            m.insert("c".into(), cs);
            m.insert("s".into(), cs);
            m
        })
        .collect(),
        "dot_ex" | "dotc_ex" => {
            make(&["x", "y", "result", "exec"], &["hhhh", "bbbs", "hhhs", "ssss", "dddd", "cccc", "zzzz", "ssdd"])
        }
        "nrm2_ex" => make(&["x", "result", "exec"], &["hhs", "bbs", "sss", "ddd", "css", "zdd"]),
        "gemm_ex" => make(
            &["a", "b", "c", "d", "exec", "alpha", "beta"],
            &[
                "ddddddd", "sssssss", "hhhhhhh", "hhhhsss", "hhsssss", "bbbbsss", "bbsssss", "iiIIIII", "ccccccc",
                "zzzzzzz",
            ],
        ),
        "geam_ex" => make(&["a", "b", "c", "d", "exec", "alpha", "beta"], &["hhhhhhh", "sssssss", "ddddddd"]),
        "syrk_ex" => {
            make(&["a", "c", "exec", "alpha", "beta"], &["bbsss", "bssss", "hhsss", "hssss", "ssddd", "sdddd"])
        }
        "trsm_ex" => make(&["a", "b", "exec", "alpha"], &["ssss", "dddd", "cccc", "zzzz"]),
        _ => vec![BTreeMap::new()],
    }
}

// ---- references ----

fn r_axpy(b: &mut Batch) {
    let (n, ix, iy) = (b.i("n"), b.i("incx"), b.i("incy"));
    let (a, x) = (b.s("alpha"), getv(&b.v["x"], n, ix));
    let mut yv = b.get("y");
    let y = getv(&yv, n, iy);
    setv(&mut yv, n, iy, &(0..n as usize).map(|i| a * x[i] + y[i]).collect::<Vec<_>>());
    b.set("y", yv);
}

fn r_copy(b: &mut Batch) {
    let (n, ix, iy) = (b.i("n"), b.i("incx"), b.i("incy"));
    let x = getv(&b.v["x"], n, ix);
    let mut yv = b.get("y");
    setv(&mut yv, n, iy, &x);
    b.set("y", yv);
}

fn r_swap(b: &mut Batch) {
    let (n, ix, iy) = (b.i("n"), b.i("incx"), b.i("incy"));
    let (mut xv, mut yv) = (b.get("x"), b.get("y"));
    let (x, y) = (getv(&xv, n, ix), getv(&yv, n, iy));
    setv(&mut xv, n, ix, &y);
    setv(&mut yv, n, iy, &x);
    b.set("x", xv);
    b.set("y", yv);
}

fn r_scal(b: &mut Batch) {
    let (n, ix, a) = (b.i("n"), b.i("incx"), b.s("alpha"));
    let mut xv = b.get("x");
    let x = getv(&xv, n, ix);
    setv(&mut xv, n, ix, &x.iter().map(|&v| a * v).collect::<Vec<_>>());
    b.set("x", xv);
}

fn dot(b: &mut Batch, conj: bool) {
    let n = b.i("n");
    let (x, y) = (getv(&b.v["x"], n, b.i("incx")), getv(&b.v["y"], n, b.i("incy")));
    let s = (0..n as usize).fold(ZERO, |s, i| s + if conj { x[i].conj() } else { x[i] } * y[i]);
    b.set("result", vec![s]);
}

fn r_dot(b: &mut Batch) {
    dot(b, false);
}

fn r_dotc(b: &mut Batch) {
    dot(b, true);
}

fn r_nrm2(b: &mut Batch) {
    let x = getv(&b.v["x"], b.i("n"), b.i("incx"));
    b.set("result", vec![z(x.iter().map(|v| v.abs() * v.abs()).sum::<f64>().sqrt(), 0.)]);
}

fn r_asum(b: &mut Batch) {
    let x = getv(&b.v["x"], b.i("n"), b.i("incx"));
    b.set("result", vec![z(x.iter().map(|v| v.abs1()).sum(), 0.)]);
}

fn extreme(b: &mut Batch, max: bool) {
    let x = getv(&b.v["x"], b.i("n"), b.i("incx"));
    let mut best = 0;
    for i in 1..x.len() {
        let (v, w) = (x[i].abs1(), x[best].abs1());
        if (max && v > w) || (!max && v < w) {
            best = i;
        }
    }
    b.set("result", vec![z(best as f64 + 1., 0.)]);
}

fn r_iamax(b: &mut Batch) {
    extreme(b, true);
}

fn r_iamin(b: &mut Batch) {
    extreme(b, false);
}

fn r_rot(b: &mut Batch) {
    let (n, ix, iy) = (b.i("n"), b.i("incx"), b.i("incy"));
    let (c, s) = (b.s("c"), b.s("s"));
    let (mut xv, mut yv) = (b.get("x"), b.get("y"));
    let (x, y) = (getv(&xv, n, ix), getv(&yv, n, iy));
    let nx: Vec<Z> = (0..n as usize).map(|i| c * x[i] + s * y[i]).collect();
    let ny: Vec<Z> = (0..n as usize).map(|i| c * y[i] - s.conj() * x[i]).collect();
    setv(&mut xv, n, ix, &nx);
    setv(&mut yv, n, iy, &ny);
    b.set("x", xv);
    b.set("y", yv);
}

fn r_rotg(b: &mut Batch) {
    let (a, bb) = (b.s("a"), b.s("b"));
    // Real types hold no imaginary parts.
    let complex = a.im != 0. || bb.im != 0.;
    if !complex {
        let (a, bv) = (a.re, bb.re);
        let roe = if a.abs() > bv.abs() { a } else { bv };
        let scale = a.abs() + bv.abs();
        let (c, s, r, zz) = if scale == 0. {
            (1., 0., 0., 0.)
        } else {
            let r = scale * ((a / scale).powi(2) + (bv / scale).powi(2)).sqrt() * roe.signum();
            let (c, s) = (a / r, bv / r);
            let zz = if a.abs() > bv.abs() {
                s
            } else if c != 0. {
                1. / c
            } else {
                1.
            };
            (c, s, r, zz)
        };
        b.set("a", vec![z(r, 0.)]);
        b.set("b", vec![z(zz, 0.)]);
        b.set("c", vec![z(c, 0.)]);
        b.set("s", vec![z(s, 0.)]);
    } else if a.abs() == 0. {
        b.set("c", vec![ZERO]);
        b.set("s", vec![ONE]);
        b.set("a", vec![bb]);
    } else {
        let scale = a.abs() + bb.abs();
        let norm = scale * ((a.abs() / scale).powi(2) + (bb.abs() / scale).powi(2)).sqrt();
        let alpha = a.scale(1. / a.abs());
        b.set("c", vec![z(a.abs() / norm, 0.)]);
        b.set("s", vec![(alpha * bb.conj()).scale(1. / norm)]);
        b.set("a", vec![alpha.scale(norm)]);
    }
}

fn r_rotm(b: &mut Batch) {
    let (n, ix, iy) = (b.i("n"), b.i("incx"), b.i("incy"));
    let p: Vec<f64> = b.v["param"].iter().map(|v| v.re).collect();
    let (h11, h21, h12, h22) = match p[0] as i32 {
        -1 => (p[1], p[2], p[3], p[4]),
        0 => (1., p[2], p[3], 1.),
        1 => (p[1], -1., 1., p[4]),
        _ => return,
    };
    let (mut xv, mut yv) = (b.get("x"), b.get("y"));
    let (x, y) = (getv(&xv, n, ix), getv(&yv, n, iy));
    let nx: Vec<Z> = (0..n as usize).map(|i| x[i].scale(h11) + y[i].scale(h12)).collect();
    let ny: Vec<Z> = (0..n as usize).map(|i| x[i].scale(h21) + y[i].scale(h22)).collect();
    setv(&mut xv, n, ix, &nx);
    setv(&mut yv, n, iy, &ny);
    b.set("x", xv);
    b.set("y", yv);
}

/// Reference BLAS's drotmg.
fn r_rotmg(b: &mut Batch) {
    let (mut d1, mut d2, mut x1, y1) = (b.s("d1").re, b.s("d2").re, b.s("x1").re, b.s("y1").re);
    let mut param: Vec<f64> = b.v["param"].iter().map(|v| v.re).collect();
    let (gam, gamsq, rgamsq) = (4096f64, 4096f64 * 4096., 1. / (4096f64 * 4096.));
    let (mut h11, mut h12, mut h21, mut h22) = (0., 0., 0., 0.);
    let flag: f64;
    'done: {
        if d1 < 0. {
            flag = -1.;
            d1 = 0.;
            d2 = 0.;
            x1 = 0.;
            break 'done;
        }
        let p2 = d2 * y1;
        if p2 == 0. {
            param[0] = -2.;
            b.set("param", param.iter().map(|&v| z(v, 0.)).collect());
            return;
        }
        let p1 = d1 * x1;
        let (q2, q1) = (p2 * y1, p1 * x1);
        let mut f;
        if q1.abs() > q2.abs() {
            h21 = -y1 / x1;
            h12 = p2 / p1;
            let u = 1. - h12 * h21;
            if u > 0. {
                f = 0.;
                d1 /= u;
                d2 /= u;
                x1 *= u;
            } else {
                flag = -1.;
                (h11, h12, h21, h22, d1, d2, x1) = (0., 0., 0., 0., 0., 0., 0.);
                break 'done;
            }
        } else if q2 < 0. {
            flag = -1.;
            (h11, h12, h21, h22, d1, d2, x1) = (0., 0., 0., 0., 0., 0., 0.);
            break 'done;
        } else {
            f = 1.;
            h11 = p1 / p2;
            h22 = x1 / y1;
            let u = 1. + h11 * h22;
            let temp = d2 / u;
            d2 = d1 / u;
            d1 = temp;
            x1 = y1 * u;
        }
        if d1 != 0. {
            while d1 <= rgamsq || d1 >= gamsq {
                if f == 0. {
                    h11 = 1.;
                    h22 = 1.;
                    f = -1.;
                } else if f == 1. {
                    h21 = -1.;
                    h12 = 1.;
                    f = -1.;
                }
                if d1 <= rgamsq {
                    d1 *= gam * gam;
                    x1 /= gam;
                    h11 /= gam;
                    h12 /= gam;
                } else {
                    d1 /= gam * gam;
                    x1 *= gam;
                    h11 *= gam;
                    h12 *= gam;
                }
            }
        }
        if d2 != 0. {
            while d2.abs() <= rgamsq || d2.abs() >= gamsq {
                if f == 0. {
                    h11 = 1.;
                    h22 = 1.;
                    f = -1.;
                } else if f == 1. {
                    h21 = -1.;
                    h12 = 1.;
                    f = -1.;
                }
                if d2.abs() <= rgamsq {
                    d2 *= gam * gam;
                    h21 /= gam;
                    h22 /= gam;
                } else {
                    d2 /= gam * gam;
                    h21 *= gam;
                    h22 *= gam;
                }
            }
        }
        flag = f;
    }
    if flag < 0. {
        param[1..5].copy_from_slice(&[h11, h21, h12, h22]);
    } else if flag == 0. {
        param[2] = h21;
        param[3] = h12;
    } else {
        param[1] = h11;
        param[4] = h22;
    }
    param[0] = flag;
    b.set("param", param.iter().map(|&v| z(v, 0.)).collect());
    b.set("d1", vec![z(d1, 0.)]);
    b.set("d2", vec![z(d2, 0.)]);
    b.set("x1", vec![z(x1, 0.)]);
}

/// y = alpha op(A) x + beta y for the dense `a`.
fn matvec(b: &mut Batch, a: &M, trans: u32, xlen: i64, ylen: i64) {
    let x = M::col(&getv(&b.v["x"], xlen, b.i("incx")));
    let (alpha, beta, iy) = (b.s("alpha"), b.s("beta"), b.i("incy"));
    let mut yv = b.get("y");
    let y = M::col(&getv(&yv, ylen, iy));
    let r = a.op(trans).mul(&x).scale(alpha).add(&y.scale(beta));
    setv(&mut yv, ylen, iy, &r.d);
    b.set("y", yv);
}

fn r_gemv(b: &mut Batch) {
    let (m, n, lda, t) = (b.u("m"), b.u("n"), b.u("lda"), b.e("trans"));
    let a = M::load(&b.v["a"], m, n, lda);
    let (xl, yl) = if t == N { (n, m) } else { (m, n) };
    matvec(b, &a, t, xl as i64, yl as i64);
}

fn r_gbmv(b: &mut Batch) {
    let (m, n, kl, ku, lda, t) = (b.u("m"), b.u("n"), b.u("kl"), b.u("ku"), b.u("lda"), b.e("trans"));
    let band = &b.v["a"];
    let mut a = M::zeros(m, n);
    for j in 0..n {
        for i in j.saturating_sub(ku)..(j + kl + 1).min(m) {
            a.set(i, j, band[ku + i - j + j * lda]);
        }
    }
    let a = a;
    let (xl, yl) = if t == N { (n, m) } else { (m, n) };
    matvec(b, &a, t, xl as i64, yl as i64);
}

fn r_symv(b: &mut Batch) {
    let (n, uplo) = (b.u("n"), b.e("uplo"));
    let herm = b.e("herm") == 1;
    let a = if let Some(ap) = b.v.get("ap") {
        full_sym(n, uplo, herm, |i, j| ap[packed(uplo, n, i, j)])
    } else if b.e("band") == 1 {
        let (k, ld, s) = (b.u("k"), b.u("lda"), &b.v["a"]);
        full_sym(n, uplo, herm, |i, j| if i.abs_diff(j) <= k { s[sband(uplo, k, ld, i, j)] } else { ZERO })
    } else {
        let (ld, s) = (b.u("lda"), &b.v["a"]);
        full_sym(n, uplo, herm, |i, j| s[i + j * ld])
    };
    matvec(b, &a, N, n as i64, n as i64);
}

fn r_ger(b: &mut Batch) {
    let (m, n, lda) = (b.u("m"), b.u("n"), b.u("lda"));
    let (x, y) = (getv(&b.v["x"], m as i64, b.i("incx")), getv(&b.v["y"], n as i64, b.i("incy")));
    let (alpha, conj) = (b.s("alpha"), b.e("conj") == 1);
    let mut a = b.get("a");
    for j in 0..n {
        for i in 0..m {
            let yj = if conj { y[j].conj() } else { y[j] };
            a[i + j * lda] = a[i + j * lda] + alpha * x[i] * yj;
        }
    }
    b.set("a", a);
}

fn r_syr(b: &mut Batch) {
    let (n, uplo) = (b.u("n"), b.e("uplo"));
    let (herm, two) = (b.e("herm") == 1, b.e("two") == 1);
    let x = getv(&b.v["x"], n as i64, b.i("incx"));
    let y = if two { getv(&b.v["y"], n as i64, b.i("incy")) } else { vec![] };
    let alpha = b.s("alpha");
    let cj = |v: Z| if herm { v.conj() } else { v };
    let update = |i: usize, j: usize| {
        if two {
            alpha * x[i] * cj(y[j]) + (if herm { alpha.conj() } else { alpha }) * y[i] * cj(x[j])
        } else {
            alpha * x[i] * cj(x[j])
        }
    };
    let name = if b.v.contains_key("ap") { "ap" } else { "a" };
    let mut a = b.get(name);
    for j in 0..n {
        for i in 0..n {
            if !in_tri(uplo, i, j) {
                continue;
            }
            let idx = if name == "ap" { packed(uplo, n, i, j) } else { i + j * b.u("lda") };
            let mut v = a[idx] + update(i, j);
            if herm && i == j {
                v = v.real();
            }
            a[idx] = v;
        }
    }
    b.set(name, a);
}

fn r_trmv(b: &mut Batch) {
    let (n, uplo, t, diag) = (b.u("n"), b.e("uplo"), b.e("trans"), b.e("diag"));
    let a = if let Some(ap) = b.v.get("ap") {
        full_tri(n, uplo, diag, |i, j| ap[packed(uplo, n, i, j)])
    } else if b.e("band") == 1 {
        let (k, ld, s) = (b.u("k"), b.u("lda"), &b.v["a"]);
        full_tri(n, uplo, diag, |i, j| if within_band(uplo, k, i, j) { s[sband(uplo, k, ld, i, j)] } else { ZERO })
    } else {
        let (ld, s) = (b.u("lda"), &b.v["a"]);
        full_tri(n, uplo, diag, |i, j| s[i + j * ld])
    };
    let a = a.op(t);
    let a = if b.e("solve") == 1 { a.inv() } else { a };
    let ix = b.i("incx");
    let mut xv = b.get("x");
    let x = M::col(&getv(&xv, n as i64, ix));
    setv(&mut xv, n as i64, ix, &a.mul(&x).d);
    b.set("x", xv);
}

fn r_gemm(b: &mut Batch) {
    let (m, n, k) = (b.u("m"), b.u("n"), b.u("k"));
    let (ta, tb) = (b.e("transa"), b.e("transb"));
    let (ar, ac) = if ta == N { (m, k) } else { (k, m) };
    let (br, bc) = if tb == N { (k, n) } else { (n, k) };
    let a = M::load(&b.v["a"], ar, ac, b.u("lda")).op(ta);
    let bm = M::load(&b.v["b"], br, bc, b.u("ldb")).op(tb);
    let c = M::load(&b.v["c"], m, n, b.u("ldc"));
    let r = a.mul(&bm).scale(b.s("alpha")).add(&c.scale(b.s("beta")));
    if b.v.contains_key("d") {
        let mut d = b.get("d");
        r.store(&mut d, b.u("ldd"));
        b.set("d", d);
    } else {
        let mut cv = b.get("c");
        r.store(&mut cv, b.u("ldc"));
        b.set("c", cv);
    }
}

fn r_geam(b: &mut Batch) {
    let (m, n) = (b.u("m"), b.u("n"));
    let (ta, tb) = (b.e("transa"), b.e("transb"));
    let a = M::load(&b.v["a"], if ta == N { m } else { n }, if ta == N { n } else { m }, b.u("lda")).op(ta);
    let bm = M::load(&b.v["b"], if tb == N { m } else { n }, if tb == N { n } else { m }, b.u("ldb")).op(tb);
    let r = a.scale(b.s("alpha")).add(&bm.scale(b.s("beta")));
    let mut c = b.get("c");
    r.store(&mut c, b.u("ldc"));
    b.set("c", c);
}

fn r_geam_ex(b: &mut Batch) {
    let (m, n, k) = (b.u("m"), b.u("n"), b.u("k"));
    let (ta, tb) = (b.e("transa"), b.e("transb"));
    let a = M::load(&b.v["a"], if ta == N { m } else { k }, if ta == N { k } else { m }, b.u("lda")).op(ta);
    let bm = M::load(&b.v["b"], if tb == N { k } else { n }, if tb == N { n } else { k }, b.u("ldb")).op(tb);
    let c = M::load(&b.v["c"], m, n, b.u("ldc"));
    let (alpha, beta) = (b.s("alpha").re, b.s("beta").re);
    let min_plus = b.e("geam_ex_op") == 0;
    let mut r = M::zeros(m, n);
    for j in 0..n {
        for i in 0..m {
            let mut acc = beta * c.at(i, j).re;
            for p in 0..k {
                let (x, y) = (a.at(i, p).re, bm.at(p, j).re);
                if min_plus {
                    acc = acc.min(alpha * x + alpha * y);
                } else {
                    acc += (alpha * x).min(alpha * y);
                }
            }
            r.set(i, j, z(acc, 0.));
        }
    }
    let mut d = b.get("d");
    r.store(&mut d, b.u("ldd"));
    b.set("d", d);
}

fn r_dgmm(b: &mut Batch) {
    let (m, n) = (b.u("m"), b.u("n"));
    let side = b.e("side");
    let x = getv(&b.v["x"], if side == LEFT { m as i64 } else { n as i64 }, b.i("incx"));
    let (a, lda, ldc) = (b.get("a"), b.u("lda"), b.u("ldc"));
    let mut c = b.get("c");
    for j in 0..n {
        for i in 0..m {
            c[i + j * ldc] = a[i + j * lda] * if side == LEFT { x[i] } else { x[j] };
        }
    }
    b.set("c", c);
}

fn r_symm(b: &mut Batch) {
    let (m, n, side, uplo) = (b.u("m"), b.u("n"), b.e("side"), b.e("uplo"));
    let herm = b.e("herm") == 1;
    let na = if side == LEFT { m } else { n };
    let (s, lda) = (&b.v["a"], b.u("lda"));
    let a = full_sym(na, uplo, herm, |i, j| s[i + j * lda]);
    let bm = M::load(&b.v["b"], m, n, b.u("ldb"));
    let c = M::load(&b.v["c"], m, n, b.u("ldc"));
    let prod = if side == LEFT { a.mul(&bm) } else { bm.mul(&a) };
    let r = prod.scale(b.s("alpha")).add(&c.scale(b.s("beta")));
    let mut cv = b.get("c");
    r.store(&mut cv, b.u("ldc"));
    b.set("c", cv);
}

fn r_syrk(b: &mut Batch) {
    let (n, k, uplo, t) = (b.u("n"), b.u("k"), b.e("uplo"), b.e("trans"));
    let herm = b.e("herm") == 1;
    let kind = b.e("kind");
    let (r, c) = if t == N { (n, k) } else { (k, n) };
    let a = M::load(&b.v["a"], r, c, b.u("lda")).op(t);
    let bm = if kind > 0 { M::load(&b.v["b"], r, c, b.u("ldb")).op(t) } else { a.clone() };
    let tt = if herm { C } else { T };
    let (alpha, beta) = (b.s("alpha"), b.s("beta"));
    let mut prod = a.mul(&bm.op(tt)).scale(alpha);
    if kind == 2 {
        let other = bm.mul(&a.op(tt)).scale(if herm { alpha.conj() } else { alpha });
        prod = prod.add(&other);
    }
    let ldc = b.u("ldc");
    let mut cv = b.get("c");
    for j in 0..n {
        for i in 0..n {
            if in_tri(uplo, i, j) {
                let mut v = prod.at(i, j) + beta * cv[i + j * ldc];
                if herm && i == j {
                    v = v.real();
                }
                cv[i + j * ldc] = v;
            }
        }
    }
    b.set("c", cv);
}

/// The triangular matrix A of trmm and trsm, op applied.
fn tri_a(b: &Batch) -> M {
    let (side, uplo, t, diag) = (b.e("side"), b.e("uplo"), b.e("transa"), b.e("diag"));
    let na = if side == LEFT { b.u("m") } else { b.u("n") };
    let (s, lda) = (&b.v["a"], b.u("lda"));
    full_tri(na, uplo, diag, |i, j| s[i + j * lda]).op(t)
}

fn r_trmm(b: &mut Batch) {
    let (m, n, side) = (b.u("m"), b.u("n"), b.e("side"));
    let a = tri_a(b);
    let bm = M::load(&b.v["b"], m, n, b.u("ldb"));
    let r = if side == LEFT { a.mul(&bm) } else { bm.mul(&a) }.scale(b.s("alpha"));
    let mut c = b.get("c");
    r.store(&mut c, b.u("ldc"));
    b.set("c", c);
}

fn r_trsm(b: &mut Batch) {
    let (m, n, side) = (b.u("m"), b.u("n"), b.e("side"));
    let inv = tri_a(b).inv();
    let bm = M::load(&b.v["b"], m, n, b.u("ldb"));
    let r = if side == LEFT { inv.mul(&bm) } else { bm.mul(&inv) }.scale(b.s("alpha"));
    let mut bv = b.get("b");
    r.store(&mut bv, b.u("ldb"));
    b.set("b", bv);
}

fn r_gemmt(b: &mut Batch) {
    let (n, k, uplo) = (b.u("n"), b.u("k"), b.e("uplo"));
    let (ta, tb) = (b.e("transa"), b.e("transb"));
    let a = M::load(&b.v["a"], if ta == N { n } else { k }, if ta == N { k } else { n }, b.u("lda")).op(ta);
    let bm = M::load(&b.v["b"], if tb == N { k } else { n }, if tb == N { n } else { k }, b.u("ldb")).op(tb);
    let ldc = b.u("ldc");
    let prod = a.mul(&bm).scale(b.s("alpha"));
    let beta = b.s("beta");
    let mut c = b.get("c");
    for j in 0..n {
        for i in 0..n {
            if in_tri(uplo, i, j) {
                c[i + j * ldc] = prod.at(i, j) + beta * c[i + j * ldc];
            }
        }
    }
    b.set("c", c);
}

fn r_trtri(b: &mut Batch) {
    let (n, uplo, diag) = (b.u("n"), b.e("uplo"), b.e("diag"));
    let (s, lda, ldi) = (&b.v["a"], b.u("lda"), b.u("ldinva"));
    let inv = full_tri(n, uplo, diag, |i, j| s[i + j * lda]).inv();
    let mut out = b.get("inva");
    for j in 0..n {
        for i in 0..n {
            out[i + j * ldi] = if in_tri(uplo, i, j) { inv.at(i, j) } else { ZERO };
        }
    }
    b.set("inva", out);
}
