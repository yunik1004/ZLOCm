//! rocBLAS's strided-batched banded, packed, dgmm, geam, rotg, rotmg and rotm functions (every batch in one launch of
//! zlocm's generic kernels) against the CPU: larger sizes than the generated tests, negative increments, several
//! batches, every fill, operation and diagonal, geam in place, and rotg and rotmg in device pointer mode against host
//! pointer mode. Double and double complex, compared to a relative 1e-10.
#![allow(clippy::too_many_arguments)]

#[path = "common/cuda.rs"]
mod cuda;

use cuda::{context, download, upload};
use std::ffi::c_void;
use zlocm_rocblas::*;

type H = zlocm_rocblas_sys::rocblas_handle;

const NONE: u32 = 111;
const OPS: [u32; 3] = [111, 112, 113];
const UPLO: [u32; 2] = [121, 122];
const DIAG: [u32; 2] = [131, 132];

/// A complex double, as rocBLAS's `rocblas_double_complex`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
struct Z(f64, f64);

impl Z {
    fn conj(self) -> Z {
        Z(self.0, -self.1)
    }
    fn re(self) -> Z {
        Z(self.0, 0.0)
    }
}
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
impl std::ops::Div for Z {
    type Output = Z;
    fn div(self, o: Z) -> Z {
        let d = o.0 * o.0 + o.1 * o.1;
        Z((self.0 * o.0 + self.1 * o.1) / d, (self.1 * o.0 - self.0 * o.1) / d)
    }
}

/// Values in [-1, 1).
fn data(n: usize, seed: u64) -> Vec<Z> {
    let mut s = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    };
    (0..n).map(|_| Z(next(), next())).collect()
}

fn reals(v: &[Z]) -> Vec<f64> {
    v.iter().map(|z| z.0).collect()
}

fn handle(device: bool) -> H {
    let mut h = std::ptr::null_mut();
    assert_eq!(unsafe { rocblas_create_handle(&mut h) }, 0);
    assert_eq!(unsafe { rocblas_set_pointer_mode(h, u32::from(device)) }, 0);
    h
}

fn destroy(h: H) {
    assert_eq!(unsafe { rocblas_destroy_handle(h) }, 0);
}

/// Asserts `got` is `want` to a relative 1e-10 (of the largest element).
fn close(what: &str, got: &[Z], want: &[Z]) {
    assert_eq!(got.len(), want.len());
    let scale = want.iter().map(|z| z.0.abs().max(z.1.abs())).fold(1.0, f64::max);
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let d = (g.0 - w.0).abs().max((g.1 - w.1).abs());
        assert!(d <= 1e-10 * scale, "{what}: element {i}: {g:?} != {w:?}");
    }
}

/// Element `i` of a vector of `n` elements of increment `inc` (its last first for a negative one).
fn at(n: usize, inc: i64, i: usize) -> usize {
    (if inc < 0 { (n as i64 - 1 - i as i64) * -inc } else { i as i64 * inc }) as usize
}

/// The dense `rows` x `cols` op(M) (column-major) of a dense M (`mrows` x `mcols`).
fn op_of(m: &[Z], mrows: usize, mcols: usize, op: u32) -> (Vec<Z>, usize, usize) {
    if op == NONE {
        return (m.to_vec(), mrows, mcols);
    }
    let mut t = vec![Z::default(); mrows * mcols];
    for i in 0..mrows {
        for j in 0..mcols {
            let v = m[i + j * mrows];
            t[j + i * mcols] = if op == 113 { v.conj() } else { v };
        }
    }
    (t, mcols, mrows)
}

/// y = alpha M x + beta y, M dense rows x cols, x and y strided vectors.
fn gemv(rows: usize, cols: usize, alpha: Z, m: &[Z], x: &[Z], incx: i64, beta: Z, y: &mut [Z], incy: i64) {
    for i in 0..rows {
        let acc = (0..cols).fold(Z::default(), |s, j| s + m[i + j * rows] * x[at(cols, incx, j)]);
        let yi = at(rows, incy, i);
        y[yi] = alpha * acc + if beta == Z::default() { Z::default() } else { beta * y[yi] };
    }
}

/// How a matrix of order n (or m x n) is stored.
#[derive(Clone, Copy)]
enum Store {
    /// A general band, kl and ku.
    Band(usize, usize),
    /// A band triangle of k diagonals (upper).
    Tri(usize, bool),
    /// A packed triangle (upper).
    Packed(bool),
}

/// The dense matrix (m x n) of the stored triangle or band `s` (of leading dimension `lda`); `herm`: Hermitian,
/// `sym`: symmetric (else triangular: zero outside, `unit` diagonal).
fn dense(s: Store, m: usize, n: usize, a: &[Z], lda: usize, sym: bool, herm: bool, unit: bool) -> Vec<Z> {
    let mut d = vec![Z::default(); m * n];
    let upper = match s {
        Store::Band(..) => false,
        Store::Tri(_, u) | Store::Packed(u) => u,
    };
    for j in 0..n {
        for i in 0..m {
            let stored = |r: usize, c: usize| -> Option<Z> {
                match s {
                    Store::Band(kl, ku) => {
                        (r <= c + kl && c <= r + ku).then(|| a[(ku as i64 + r as i64 - c as i64) as usize + c * lda])
                    }
                    Store::Tri(k, up) => {
                        let ok = if up { r <= c && c - r <= k } else { r >= c && r - c <= k };
                        ok.then(|| a[if up { k + r - c } else { r - c } + c * lda])
                    }
                    Store::Packed(up) => {
                        let ok = if up { r <= c } else { r >= c };
                        ok.then(|| a[if up { r + c * (c + 1) / 2 } else { r + (2 * n - c - 1) * c / 2 }])
                    }
                }
            };
            let in_triangle = if upper { i <= j } else { i >= j };
            d[i + j * m] = if matches!(s, Store::Band(..)) {
                stored(i, j).unwrap_or_default()
            } else if sym {
                let v = if in_triangle { stored(i, j) } else { stored(j, i) }.unwrap_or_default();
                match (herm, i == j, in_triangle) {
                    (true, true, _) => v.re(),
                    (true, false, false) => v.conj(),
                    _ => v,
                }
            } else if i == j && unit {
                Z(1.0, 0.0)
            } else if in_triangle {
                stored(i, j).unwrap_or_default()
            } else {
                Z::default()
            };
        }
    }
    d
}

/// Runs `f` on device copies of `ops`, returning them downloaded (and freed).
fn on_device(ops: &[&[Z]], f: impl FnOnce(&[u64])) -> Vec<Vec<Z>> {
    let ptrs: Vec<u64> = ops.iter().map(|o| upload(o)).collect();
    f(&ptrs);
    ops.iter().zip(&ptrs).map(|(o, &p)| download::<Z>(p, o.len())).collect()
}

fn on_device_f64(ops: &[&[f64]], f: impl FnOnce(&[u64])) -> Vec<Vec<f64>> {
    let ptrs: Vec<u64> = ops.iter().map(|o| upload(o)).collect();
    f(&ptrs);
    ops.iter().zip(&ptrs).map(|(o, &p)| download::<f64>(p, o.len())).collect()
}

fn of_f64(v: &[f64]) -> Vec<Z> {
    v.iter().map(|&x| Z(x, 0.0)).collect()
}

fn sc<T>(v: &T) -> *const T {
    v
}

#[test]
fn gbmv_sbmv_spmv_hbmv_hpmv() {
    if !context() {
        return;
    }
    let h = handle(false);
    let batch = 3;
    // dgbmv: every operation, a band wider than tall, negative x increment.
    let (m, n, kl, ku, lda, incx, incy) = (70usize, 50usize, 3usize, 5usize, 11usize, -2i64, 3i64);
    for &op in &OPS {
        let (rows, cols) = if op == NONE { (m, n) } else { (n, m) };
        let (lx, ly) = (cols * 2, rows * 3);
        let a = reals(&data(lda * n * batch, 1));
        let x = reals(&data(lx * batch, 2));
        let y = reals(&data(ly * batch, 3));
        let (alpha, beta) = (0.7f64, -1.3f64);
        let out = on_device_f64(&[&a, &x, &y], |p| {
            let s = unsafe {
                rocblas_dgbmv_strided_batched(
                    h,
                    op,
                    m as i32,
                    n as i32,
                    kl as i32,
                    ku as i32,
                    sc(&alpha),
                    p[0] as _,
                    lda as i32,
                    (lda * n) as i64,
                    p[1] as _,
                    incx as i32,
                    lx as i64,
                    sc(&beta),
                    p[2] as _,
                    incy as i32,
                    ly as i64,
                    batch as i32,
                )
            };
            assert_eq!(s, 0);
        });
        let mut want = of_f64(&y);
        for b in 0..batch {
            let d = dense(Store::Band(kl, ku), m, n, &of_f64(&a[b * lda * n..]), lda, false, false, false);
            let (d, r, c) = op_of(&d, m, n, op);
            let xb = of_f64(&x[b * lx..(b + 1) * lx]);
            gemv(r, c, Z(alpha, 0.0), &d, &xb, incx, Z(beta, 0.0), &mut want[b * ly..(b + 1) * ly], incy);
        }
        close(&format!("dgbmv op {op}"), &of_f64(&out[2]), &want);
    }
    // zhbmv, zhpmv, dsbmv, dspmv: both triangles.
    let (n, k, lda, incx, incy) = (60usize, 4usize, 6usize, -1i64, 2i64);
    let (lx, ly) = (n, 2 * n);
    let (alpha, beta) = (Z(0.5, -0.25), Z(-1.0, 0.5));
    for &uplo in &UPLO {
        let up = uplo == 121;
        for (packed, complex) in [(false, true), (true, true), (false, false), (true, false)] {
            let alen = if packed { n * (n + 1) / 2 } else { lda * n };
            let (mut a, mut x, mut y) = (data(alen * batch, 4), data(lx * batch, 5), data(ly * batch, 6));
            let (al, be) = if complex { (alpha, beta) } else { (alpha.re(), beta.re()) };
            if !complex {
                for v in [&mut a, &mut x, &mut y] {
                    v.iter_mut().for_each(|z| z.1 = 0.0);
                }
            }
            let (sa, sx, sy) = (alen as i64, lx as i64, ly as i64);
            let (ni, ki, ld, bc, ix, iy) = (n as i32, k as i32, lda as i32, batch as i32, incx as i32, incy as i32);
            let got = if complex {
                on_device(&[&a, &x, &y], |p| {
                    let (pa, px, py) = (p[0] as *mut c_void, p[1] as *mut c_void, p[2] as *mut c_void);
                    let (sal, sbe) = (sc(&al).cast(), sc(&be).cast());
                    let s = unsafe {
                        if packed {
                            rocblas_zhpmv_strided_batched(
                                h,
                                uplo,
                                ni,
                                sal,
                                pa.cast(),
                                sa,
                                px.cast(),
                                ix,
                                sx,
                                sbe,
                                py.cast(),
                                iy,
                                sy,
                                bc,
                            )
                        } else {
                            rocblas_zhbmv_strided_batched(
                                h,
                                uplo,
                                ni,
                                ki,
                                sal,
                                pa.cast(),
                                ld,
                                sa,
                                px.cast(),
                                ix,
                                sx,
                                sbe,
                                py.cast(),
                                iy,
                                sy,
                                bc,
                            )
                        }
                    };
                    assert_eq!(s, 0);
                })
                .swap_remove(2)
            } else {
                let out = on_device_f64(&[&reals(&a), &reals(&x), &reals(&y)], |p| {
                    let s = unsafe {
                        if packed {
                            rocblas_dspmv_strided_batched(
                                h,
                                uplo,
                                ni,
                                sc(&al.0),
                                p[0] as _,
                                sa,
                                p[1] as _,
                                ix,
                                sx,
                                sc(&be.0),
                                p[2] as _,
                                iy,
                                sy,
                                bc,
                            )
                        } else {
                            rocblas_dsbmv_strided_batched(
                                h,
                                uplo,
                                ni,
                                ki,
                                sc(&al.0),
                                p[0] as _,
                                ld,
                                sa,
                                p[1] as _,
                                ix,
                                sx,
                                sc(&be.0),
                                p[2] as _,
                                iy,
                                sy,
                                bc,
                            )
                        }
                    };
                    assert_eq!(s, 0);
                });
                of_f64(&out[2])
            };
            let mut want = y.clone();
            for b in 0..batch {
                let st = if packed { Store::Packed(up) } else { Store::Tri(k, up) };
                let d = dense(st, n, n, &a[b * alen..], lda, true, complex, false);
                gemv(n, n, al, &d, &x[b * lx..(b + 1) * lx], incx, be, &mut want[b * ly..(b + 1) * ly], incy);
            }
            close(&format!("packed {packed} complex {complex} uplo {uplo}"), &got, &want);
        }
    }
    destroy(h);
}

#[test]
fn tbmv_tbsv_tpmv_tpsv() {
    if !context() {
        return;
    }
    let h = handle(false);
    let (n, k, lda, incx, batch) = (40usize, 3usize, 5usize, -2i64, 2usize);
    let lx = 2 * n;
    for packed in [false, true] {
        for &uplo in &UPLO {
            for &op in &OPS {
                for &diag in &DIAG {
                    let up = uplo == 121;
                    let alen = if packed { n * (n + 1) / 2 } else { lda * n };
                    // A diagonal of modulus near 4 keeps the solves well conditioned.
                    let mut a = data(alen * batch, 7);
                    let st = if packed { Store::Packed(up) } else { Store::Tri(k, up) };
                    for b in 0..batch {
                        for i in 0..n {
                            let di = match st {
                                Store::Packed(true) => i + i * (i + 1) / 2,
                                Store::Packed(false) => i + (2 * n - i - 1) * i / 2,
                                _ => (if up { k } else { 0 }) + i * lda,
                            };
                            a[b * alen + di] = a[b * alen + di] + Z(4.0, 0.0);
                        }
                    }
                    let x = data(lx * batch, 8);
                    for solve in [false, true] {
                        let out = on_device(&[&a, &x], |p| {
                            let (pa, px) = (p[0] as *mut c_void, p[1] as *mut c_void);
                            let (ni, ki, ld, ix, sa, sx, bc) =
                                (n as i32, k as i32, lda as i32, incx as i32, alen as i64, lx as i64, batch as i32);
                            let s = unsafe {
                                match (packed, solve) {
                                    (false, false) => rocblas_ztbmv_strided_batched(
                                        h,
                                        uplo,
                                        op,
                                        diag,
                                        ni,
                                        ki,
                                        pa.cast(),
                                        ld,
                                        sa,
                                        px.cast(),
                                        ix,
                                        sx,
                                        bc,
                                    ),
                                    (false, true) => rocblas_ztbsv_strided_batched(
                                        h,
                                        uplo,
                                        op,
                                        diag,
                                        ni,
                                        ki,
                                        pa.cast(),
                                        ld,
                                        sa,
                                        px.cast(),
                                        ix,
                                        sx,
                                        bc,
                                    ),
                                    (true, false) => rocblas_ztpmv_strided_batched(
                                        h,
                                        uplo,
                                        op,
                                        diag,
                                        ni,
                                        pa.cast(),
                                        sa,
                                        px.cast(),
                                        ix,
                                        sx,
                                        bc,
                                    ),
                                    (true, true) => rocblas_ztpsv_strided_batched(
                                        h,
                                        uplo,
                                        op,
                                        diag,
                                        ni,
                                        pa.cast(),
                                        sa,
                                        px.cast(),
                                        ix,
                                        sx,
                                        bc,
                                    ),
                                }
                            };
                            assert_eq!(s, 0);
                        });
                        let what = format!("packed {packed} solve {solve} uplo {uplo} op {op} diag {diag}");
                        for b in 0..batch {
                            let d = dense(st, n, n, &a[b * alen..], lda, false, false, diag == 132);
                            let (d, _, _) = op_of(&d, n, n, op);
                            let (xin, got) = (&x[b * lx..(b + 1) * lx], &out[1][b * lx..(b + 1) * lx]);
                            if solve {
                                // op(A) got = x.
                                let mut back = vec![Z::default(); lx];
                                gemv(n, n, Z(1.0, 0.0), &d, got, incx, Z::default(), &mut back, incx);
                                let idx: Vec<usize> = (0..n).map(|i| at(n, incx, i)).collect();
                                let pick = |v: &[Z]| idx.iter().map(|&i| v[i]).collect::<Vec<Z>>();
                                close(&what, &pick(&back), &pick(xin));
                            } else {
                                let mut want = xin.to_vec();
                                gemv(n, n, Z(1.0, 0.0), &d, xin, incx, Z::default(), &mut want, incx);
                                close(&what, got, &want);
                            }
                        }
                    }
                }
            }
        }
    }
    destroy(h);
}

#[test]
fn spr_spr2_hpr_hpr2() {
    if !context() {
        return;
    }
    let h = handle(false);
    let (n, incx, incy, batch) = (33usize, -1i64, 2i64, 3usize);
    let (lx, ly, alen) = (n, 2 * n, n * (n + 1) / 2);
    let alpha = Z(0.75, -0.5);
    for &uplo in &UPLO {
        let up = uplo == 121;
        for (fam, herm, two) in
            [("zhpr", true, false), ("zhpr2", true, true), ("zspr", false, false), ("dspr2", false, true)]
        {
            let real = fam.starts_with('d');
            let mut a = data(alen * batch, 9);
            let mut x = data(lx * batch, 10);
            let mut y = data(ly * batch, 11);
            let al = if fam == "zhpr" || real { alpha.re() } else { alpha };
            if real {
                for v in [&mut a, &mut x, &mut y] {
                    v.iter_mut().for_each(|z| z.1 = 0.0);
                }
            }
            let (ni, ix, iy, sa, sx, sy, bc) =
                (n as i32, incx as i32, incy as i32, alen as i64, lx as i64, ly as i64, batch as i32);
            let got = if real {
                let out = on_device_f64(&[&reals(&a), &reals(&x), &reals(&y)], |p| {
                    let s = unsafe {
                        rocblas_dspr2_strided_batched(
                            h,
                            uplo,
                            ni,
                            sc(&al.0),
                            p[1] as _,
                            ix,
                            sx,
                            p[2] as _,
                            iy,
                            sy,
                            p[0] as _,
                            sa,
                            bc,
                        )
                    };
                    assert_eq!(s, 0);
                });
                of_f64(&out[0])
            } else {
                on_device(&[&a, &x, &y], |p| {
                    let (pa, px, py) = (p[0] as *mut c_void, p[1] as *mut c_void, p[2] as *mut c_void);
                    let s = unsafe {
                        match (herm, two) {
                            (true, false) => rocblas_zhpr_strided_batched(
                                h,
                                uplo,
                                ni,
                                sc(&al.0),
                                px.cast(),
                                ix,
                                sx,
                                pa.cast(),
                                sa,
                                bc,
                            ),
                            (true, true) => rocblas_zhpr2_strided_batched(
                                h,
                                uplo,
                                ni,
                                sc(&al).cast(),
                                px.cast(),
                                ix,
                                sx,
                                py.cast(),
                                iy,
                                sy,
                                pa.cast(),
                                sa,
                                bc,
                            ),
                            _ => rocblas_zspr_strided_batched(
                                h,
                                uplo,
                                ni,
                                sc(&al).cast(),
                                px.cast(),
                                ix,
                                sx,
                                pa.cast(),
                                sa,
                                bc,
                            ),
                        }
                    };
                    assert_eq!(s, 0);
                })
                .swap_remove(0)
            };
            let mut want = a.clone();
            for b in 0..batch {
                let (xb, yb) = (&x[b * lx..(b + 1) * lx], &y[b * ly..(b + 1) * ly]);
                for j in 0..n {
                    for i in 0..n {
                        if up && i > j || !up && i < j {
                            continue;
                        }
                        let p = b * alen + if up { i + j * (j + 1) / 2 } else { i + (2 * n - j - 1) * j / 2 };
                        let (xi, xj) = (xb[at(n, incx, i)], xb[at(n, incx, j)]);
                        let (yi, yj) = (yb[at(n, incy, i)], yb[at(n, incy, j)]);
                        let u = match (herm, two) {
                            (true, false) => al * xi * xj.conj(),
                            (true, true) => al * xi * yj.conj() + al.conj() * yi * xj.conj(),
                            (false, false) => al * xi * xj,
                            (false, true) => al * xi * yj + al * yi * xj,
                        };
                        let old = if herm && i == j { want[p].re() } else { want[p] };
                        want[p] = old + u;
                        if herm && i == j && !two {
                            want[p] = want[p].re();
                        }
                    }
                }
            }
            close(&format!("{fam} uplo {uplo}"), &got, &want);
        }
    }
    destroy(h);
}

#[test]
fn dgmm_geam() {
    if !context() {
        return;
    }
    let h = handle(false);
    let (m, n, lda, ldc, batch) = (37usize, 45usize, 40usize, 41usize, 3usize);
    // zdgmm, both sides, a negative increment.
    for side in [141u32, 142] {
        let kx = if side == 141 { m } else { n };
        let (incx, lx) = (-2i64, 2 * kx);
        let a = data(lda * n * batch, 12);
        let x = data(lx * batch, 13);
        let c = data(ldc * n * batch, 14);
        let out = on_device(&[&a, &x, &c], |p| {
            let s = unsafe {
                rocblas_zdgmm_strided_batched(
                    h,
                    side,
                    m as i32,
                    n as i32,
                    p[0] as _,
                    lda as i32,
                    (lda * n) as i64,
                    p[1] as _,
                    incx as i32,
                    lx as i64,
                    p[2] as _,
                    ldc as i32,
                    (ldc * n) as i64,
                    batch as i32,
                )
            };
            assert_eq!(s, 0);
        });
        let mut want = c.clone();
        for b in 0..batch {
            for j in 0..n {
                for i in 0..m {
                    let xi = x[b * lx + at(kx, incx, if side == 141 { i } else { j })];
                    want[b * ldc * n + i + j * ldc] = a[b * lda * n + i + j * lda] * xi;
                }
            }
        }
        close(&format!("zdgmm side {side}"), &out[2], &want);
    }
    // zgeam: every pair of operations, then in place (C is A, C is B), with zero scalars.
    let ld = 50usize;
    let size = ld * ld;
    let cases: Vec<(u32, u32, Z, Z, u8)> = OPS
        .iter()
        .flat_map(|&ta| OPS.iter().map(move |&tb| (ta, tb, Z(0.5, 0.25), Z(-1.5, 1.0), 0)))
        .chain([
            (NONE, 113, Z(0.5, 0.25), Z(-1.5, 1.0), 1),
            (NONE, 112, Z(0.0, 0.0), Z(-1.5, 1.0), 1),
            (113, NONE, Z(0.5, 0.25), Z(-1.5, 1.0), 2),
            (112, NONE, Z(0.5, 0.25), Z(0.0, 0.0), 2),
            (NONE, NONE, Z(0.5, 0.25), Z(0.0, 0.0), 0),
            (112, NONE, Z(0.0, 0.0), Z(0.0, 0.0), 0),
        ])
        .collect();
    for (ta, tb, alpha, beta, inplace) in cases {
        let a = data(size * batch, 15);
        let b = data(size * batch, 16);
        let c = data(size * batch, 17);
        let out = on_device(&[&a, &b, &c], |p| {
            let (pa, pb) = match inplace {
                1 => (p[2], p[1]),
                2 => (p[0], p[2]),
                _ => (p[0], p[1]),
            };
            let (l, s) = (ld as i32, size as i64);
            let st = unsafe {
                rocblas_zgeam_strided_batched(
                    h,
                    ta,
                    tb,
                    m as i32,
                    n as i32,
                    sc(&alpha).cast(),
                    pa as _,
                    l,
                    s,
                    sc(&beta).cast(),
                    pb as _,
                    l,
                    s,
                    p[2] as _,
                    l,
                    s,
                    batch as i32,
                )
            };
            assert_eq!(st, 0);
        });
        let (ea, eb) = match inplace {
            1 => (&c, &b),
            2 => (&a, &c),
            _ => (&a, &b),
        };
        let mut want = c.clone();
        for bi in 0..batch {
            let (oa, _, _) = op_of(&ea[bi * size..(bi + 1) * size], ld, ld, ta);
            let (ob, _, _) = op_of(&eb[bi * size..(bi + 1) * size], ld, ld, tb);
            for j in 0..n {
                for i in 0..m {
                    want[bi * size + i + j * ld] = alpha * oa[i + j * ld] + beta * ob[i + j * ld];
                }
            }
        }
        close(&format!("zgeam {ta} {tb} inplace {inplace} alpha {alpha:?} beta {beta:?}"), &out[2], &want);
    }
    destroy(h);
}

#[test]
fn rotg_rotmg_rotm_device() {
    if !context() {
        return;
    }
    let batch = 9usize;
    let stride = 3usize;
    // rotg and rotmg in device pointer mode (one launch) as in host pointer mode (rocBLAS computes them on the host).
    let scal = |seed| -> Vec<f64> {
        let mut v = reals(&data(batch * stride, seed));
        v[0] = 0.0; // a zero a (rotg's first case)
        v
    };
    let (a, b, c, s) = (scal(20), scal(21), vec![0.0; batch * stride], scal(22));
    let mut host = [a.clone(), b.clone(), c.clone(), s.clone()];
    let hh = handle(false);
    let sd = stride as i64;
    let st = unsafe {
        rocblas_drotg_strided_batched(
            hh,
            host[0].as_mut_ptr(),
            sd,
            host[1].as_mut_ptr(),
            sd,
            host[2].as_mut_ptr(),
            sd,
            host[3].as_mut_ptr(),
            sd,
            batch as i32,
        )
    };
    assert_eq!(st, 0);
    let hd = handle(true);
    let out = on_device_f64(&[&a, &b, &c, &s], |p| {
        let st = unsafe {
            rocblas_drotg_strided_batched(hd, p[0] as _, sd, p[1] as _, sd, p[2] as _, sd, p[3] as _, sd, batch as i32)
        };
        assert_eq!(st, 0);
    });
    for (i, (g, w)) in out.iter().zip(&host).enumerate() {
        close(&format!("drotg operand {i}"), &of_f64(g), &of_f64(w));
    }
    // rotmg: d1 and d2 positive.
    let pos = |seed| scal(seed).iter().map(|v| v.abs() + 0.5).collect::<Vec<f64>>();
    let (d1, d2, x1, y1) = (pos(23), pos(24), scal(25), scal(26));
    let ps = 5usize;
    let param = vec![0.0; batch * ps];
    let mut host = [d1.clone(), d2.clone(), x1.clone(), y1.clone(), param.clone()];
    let st = unsafe {
        let [h0, h1, h2, h3, h4] = &mut host;
        rocblas_drotmg_strided_batched(
            hh,
            h0.as_mut_ptr(),
            sd,
            h1.as_mut_ptr(),
            sd,
            h2.as_mut_ptr(),
            sd,
            h3.as_ptr(),
            sd,
            h4.as_mut_ptr(),
            ps as i64,
            batch as i32,
        )
    };
    assert_eq!(st, 0);
    let out = on_device_f64(&[&d1, &d2, &x1, &y1, &param], |p| {
        let st = unsafe {
            rocblas_drotmg_strided_batched(
                hd,
                p[0] as _,
                sd,
                p[1] as _,
                sd,
                p[2] as _,
                sd,
                p[3] as _,
                sd,
                p[4] as _,
                ps as i64,
                batch as i32,
            )
        };
        assert_eq!(st, 0);
    });
    for (i, (g, w)) in out.iter().zip(&host).enumerate() {
        close(&format!("drotmg operand {i}"), &of_f64(g), &of_f64(w));
    }
    // rotm in device pointer mode: every flag, negative increments.
    let (n, incx, incy) = (300usize, -2i64, 3i64);
    let (lx, ly) = (2 * n, 3 * n);
    let x = reals(&data(lx * batch, 27));
    let y = reals(&data(ly * batch, 28));
    let mut param = reals(&data(batch * ps, 29));
    for b in 0..batch {
        param[b * ps] = [-1.0, 0.0, 1.0, -2.0][b % 4];
    }
    let out = on_device_f64(&[&x, &y, &param], |p| {
        let st = unsafe {
            rocblas_drotm_strided_batched(
                hd,
                n as i32,
                p[0] as _,
                incx as i32,
                lx as i64,
                p[1] as _,
                incy as i32,
                ly as i64,
                p[2] as _,
                ps as i64,
                batch as i32,
            )
        };
        assert_eq!(st, 0);
    });
    let (mut wx, mut wy) = (x.clone(), y.clone());
    for b in 0..batch {
        let p = &param[b * ps..(b + 1) * ps];
        let (h11, h21, h12, h22) = match p[0] {
            -1.0 => (p[1], p[2], p[3], p[4]),
            0.0 => (1.0, p[2], p[3], 1.0),
            1.0 => (p[1], -1.0, 1.0, p[4]),
            _ => continue,
        };
        for i in 0..n {
            let (xi, yi) = (b * lx + at(n, incx, i), b * ly + at(n, incy, i));
            let (w, z) = (x[xi], y[yi]);
            wx[xi] = w * h11 + z * h12;
            wy[yi] = w * h21 + z * h22;
        }
    }
    close("drotm x", &of_f64(&out[0]), &of_f64(&wx));
    close("drotm y", &of_f64(&out[1]), &of_f64(&wy));
    destroy(hh);
    destroy(hd);
}
