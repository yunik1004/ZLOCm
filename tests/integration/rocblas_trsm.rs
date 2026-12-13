//! zlocm's rocBLAS trsm, trsm_ex and trtri (src/trsm.rs, rocBLAS's algorithms) against f64 references computed here:
//! every side, fill, operation and diagonal, in single, double and their complex types; sizes that take each of
//! rocBLAS's paths (the small kernels, block substitution, inversion by blocks of 128 with a remainder, the special
//! kernel for multiples of 128, trsv for one column) around 32, 64, 128, 129 and 500; strided and pointer-array
//! batches; alpha on the device and alpha zero; the caller's inverse blocks (used, and ignored with
//! `rocblas_status_perf_degraded` when too small); the backup workspace when the handle lacks the optimal one; size
//! queries reporting rocBLAS's workspace formula (`rocblas_internal_trsm_workspace_size`, and its batched instance); the internal template with
//! the caller's workspace and inverse blocks; trtri of orders 5 to 300 (inverse on the triangle, zeros off it). The
//! triangles' unread parts (the other triangle, a unit diagonal, rows past m) hold NaN. Each test returns early,
//! passing, without a CUDA device.
#![allow(clippy::too_many_arguments, improper_ctypes)]

#[path = "common/cuda.rs"]
mod cuda;

use cuda::{context, download, free, upload};
use std::ffi::c_void;
use std::sync::Mutex;
use zlocm_rocblas_sys::rocblas_handle as H;
use zlocm_rocblas_sys::rocblas_status_::*;

const N: u32 = 111;
const T: u32 = 112;
const C: u32 = 113;
const UPPER: u32 = 121;
const LOWER: u32 = 122;
const NONUNIT: u32 = 131;
const UNIT: u32 = 132;
const LEFT: u32 = 141;
const RIGHT: u32 = 142;

static SERIAL: Mutex<()> = Mutex::new(());

unsafe extern "C" {
    // csrc/internal.cpp's: rocBLAS's choices, to check that the sizes below take the paths they are for.
    fn zlocm_rb_trsm_blksize(t: i32, batched: i32, m: i32, n: i32) -> i32;
    fn zlocm_rb_trsm_use_special(
        t: i32,
        batched: i32,
        left: i32,
        trans: i32,
        m: i32,
        n: i32,
        batch: i32,
        s: i32,
    ) -> i32;
    fn zlocm_rb_trsm_use_substitution(left: i32, m: i32, n: i32, batch: i32) -> i32;

    #[link_name = "_Z36rocblas_internal_trsm_workspace_sizeIdE15rocblas_status_13rocblas_side_18rocblas_operation_iiiiPmS3_S3_S3_S3_"]
    fn workspace_size(
        side: u32,
        trans: u32,
        m: i32,
        n: i32,
        batch: i32,
        supplied: i32,
        x: *mut usize,
        xa: *mut usize,
        inv: *mut usize,
        inva: *mut usize,
        backup: *mut usize,
    ) -> u32;
    /// rocBLAS's workspace sizes, the batched formula's (`<128, true, T>`) for `batched`.
    fn zlocm_rb_trsm_sizes(
        t: i32,
        batched: i32,
        left: i32,
        trans: i32,
        m: i32,
        n: i32,
        batch: i32,
        s: i32,
        out: *mut usize,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_trsm_templateIdE15rocblas_status_P15_rocblas_handle13rocblas_side_13rocblas_fill_18rocblas_operation_17rocblas_diagonal_iiPKT_S9_lilPS7_lilibPvSB_SB_SB_S9_ill"]
    fn internal_trsm(
        h: H,
        side: u32,
        uplo: u32,
        trans: u32,
        diag: u32,
        m: i32,
        n: i32,
        alpha: *const f64,
        a: u64,
        oa: i64,
        lda: i32,
        sa: i64,
        b: u64,
        ob: i64,
        ldb: i32,
        sb: i64,
        batch: i32,
        optimal: bool,
        wx: u64,
        wxa: u64,
        winv: u64,
        winva: u64,
        supplied: u64,
        supplied_size: i32,
        oinv: i64,
        sinv: i64,
    ) -> u32;
}

/// A complex value of the references.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cx {
    re: f64,
    im: f64,
}

impl Cx {
    fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    fn add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }
    fn sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }
    fn mul(self, o: Self) -> Self {
        Self::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    fn div(self, o: Self) -> Self {
        let d = o.re * o.re + o.im * o.im;
        Self::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
    fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }
    fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    fn nan(self) -> bool {
        self.re.is_nan() || self.im.is_nan()
    }
}

/// An element type: its conversions, tolerance and functions.
trait Elem: Copy + Default + std::fmt::Debug + 'static {
    const COMPLEX: bool;
    const TOL: f64;
    fn of(c: Cx) -> Self;
    fn cx(self) -> Cx;
    unsafe fn trsm_strided(
        h: H,
        s: u32,
        u: u32,
        t: u32,
        d: u32,
        m: i32,
        n: i32,
        alpha: *const Self,
        a: u64,
        lda: i32,
        sa: i64,
        b: u64,
        ldb: i32,
        sb: i64,
        batch: i32,
    ) -> u32;
    unsafe fn trsm_batched(
        h: H,
        s: u32,
        u: u32,
        t: u32,
        d: u32,
        m: i32,
        n: i32,
        alpha: *const Self,
        a: u64,
        lda: i32,
        b: u64,
        ldb: i32,
        batch: i32,
    ) -> u32;
    unsafe fn trsm_64(
        h: H,
        s: u32,
        u: u32,
        t: u32,
        d: u32,
        m: i64,
        n: i64,
        alpha: *const Self,
        a: u64,
        lda: i64,
        b: u64,
        ldb: i64,
    ) -> u32;
    unsafe fn trtri_strided(
        h: H,
        u: u32,
        d: u32,
        n: i32,
        a: u64,
        lda: i32,
        sa: i64,
        inv: u64,
        ldi: i32,
        si: i64,
        batch: i32,
    ) -> u32;
    unsafe fn trtri_batched(h: H, u: u32, d: u32, n: i32, a: u64, lda: i32, inv: u64, ldi: i32, batch: i32) -> u32;
    unsafe fn trtri(h: H, u: u32, d: u32, n: i32, a: u64, lda: i32, inv: u64, ldi: i32) -> u32;
}

macro_rules! elem {
    ($T:ty, $complex:expr, $tol:expr, |$c:ident| $of:expr, |$v:ident| $to:expr,
     $sb:ident, $b:ident, $s64:ident, $ts:ident, $tb:ident, $t:ident) => {
        impl Elem for $T {
            const COMPLEX: bool = $complex;
            const TOL: f64 = $tol;
            fn of($c: Cx) -> Self {
                $of
            }
            fn cx(self) -> Cx {
                let $v = self;
                $to
            }
            unsafe fn trsm_strided(
                h: H,
                s: u32,
                u: u32,
                t: u32,
                d: u32,
                m: i32,
                n: i32,
                alpha: *const Self,
                a: u64,
                lda: i32,
                sa: i64,
                b: u64,
                ldb: i32,
                sb: i64,
                batch: i32,
            ) -> u32 {
                unsafe {
                    zlocm_rocblas::$sb(
                        h,
                        s,
                        u,
                        t,
                        d,
                        m,
                        n,
                        alpha.cast(),
                        a as *const _,
                        lda,
                        sa,
                        b as *mut _,
                        ldb,
                        sb,
                        batch,
                    )
                }
            }
            unsafe fn trsm_batched(
                h: H,
                s: u32,
                u: u32,
                t: u32,
                d: u32,
                m: i32,
                n: i32,
                alpha: *const Self,
                a: u64,
                lda: i32,
                b: u64,
                ldb: i32,
                batch: i32,
            ) -> u32 {
                unsafe {
                    zlocm_rocblas::$b(h, s, u, t, d, m, n, alpha.cast(), a as *const _, lda, b as *const _, ldb, batch)
                }
            }
            unsafe fn trsm_64(
                h: H,
                s: u32,
                u: u32,
                t: u32,
                d: u32,
                m: i64,
                n: i64,
                alpha: *const Self,
                a: u64,
                lda: i64,
                b: u64,
                ldb: i64,
            ) -> u32 {
                unsafe { zlocm_rocblas::$s64(h, s, u, t, d, m, n, alpha.cast(), a as *const _, lda, b as *mut _, ldb) }
            }
            unsafe fn trtri_strided(
                h: H,
                u: u32,
                d: u32,
                n: i32,
                a: u64,
                lda: i32,
                sa: i64,
                inv: u64,
                ldi: i32,
                si: i64,
                batch: i32,
            ) -> u32 {
                unsafe { zlocm_rocblas::$ts(h, u, d, n, a as *const _, lda, sa, inv as *mut _, ldi, si, batch) }
            }
            unsafe fn trtri_batched(
                h: H,
                u: u32,
                d: u32,
                n: i32,
                a: u64,
                lda: i32,
                inv: u64,
                ldi: i32,
                batch: i32,
            ) -> u32 {
                unsafe { zlocm_rocblas::$tb(h, u, d, n, a as *const _, lda, inv as *const _, ldi, batch) }
            }
            unsafe fn trtri(h: H, u: u32, d: u32, n: i32, a: u64, lda: i32, inv: u64, ldi: i32) -> u32 {
                unsafe { zlocm_rocblas::$t(h, u, d, n, a as *const _, lda, inv as *mut _, ldi) }
            }
        }
    };
}

elem!(
    f32,
    false,
    2e-4,
    |c| c.re as f32,
    |v| Cx::new(f64::from(v), 0.0),
    rocblas_strsm_strided_batched,
    rocblas_strsm_batched,
    rocblas_strsm_64,
    rocblas_strtri_strided_batched,
    rocblas_strtri_batched,
    rocblas_strtri
);
elem!(
    f64,
    false,
    1e-11,
    |c| c.re,
    |v| Cx::new(v, 0.0),
    rocblas_dtrsm_strided_batched,
    rocblas_dtrsm_batched,
    rocblas_dtrsm_64,
    rocblas_dtrtri_strided_batched,
    rocblas_dtrtri_batched,
    rocblas_dtrtri
);
elem!(
    [f32; 2],
    true,
    2e-4,
    |c| [c.re as f32, c.im as f32],
    |v| Cx::new(f64::from(v[0]), f64::from(v[1])),
    rocblas_ctrsm_strided_batched,
    rocblas_ctrsm_batched,
    rocblas_ctrsm_64,
    rocblas_ctrtri_strided_batched,
    rocblas_ctrtri_batched,
    rocblas_ctrtri
);
elem!(
    [f64; 2],
    true,
    1e-11,
    |c| [c.re, c.im],
    |v| Cx::new(v[0], v[1]),
    rocblas_ztrsm_strided_batched,
    rocblas_ztrsm_batched,
    rocblas_ztrsm_64,
    rocblas_ztrtri_strided_batched,
    rocblas_ztrtri_batched,
    rocblas_ztrtri
);

/// Values in [-1, 1) from `seed`.
fn data(n: usize, seed: u64) -> Vec<f64> {
    let mut s = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    (0..n)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f64 / (1u64 << 52) as f64 - 1.0
        })
        .collect()
}

/// A random complex (real for real types) value from two of `data`'s.
fn value<E: Elem>(d: &[f64], i: usize) -> Cx {
    Cx::new(d[2 * i], if E::COMPLEX { d[2 * i + 1] } else { 0.0 })
}

/// A k x k triangle (leading dimension ld) well conditioned: its diagonal 1 + |u|, the rest u / 2k; NaN where it is
/// not read (the other triangle, a unit diagonal, rows past k). Returns the stored matrix and the triangle as read
/// (dense, leading dimension k).
fn triangle<E: Elem>(k: usize, ld: usize, upper: bool, unit: bool, seed: u64) -> (Vec<Cx>, Vec<Cx>) {
    let d = data(2 * ld * k, seed);
    let nan = Cx::new(f64::NAN, f64::NAN);
    let mut stored = vec![nan; ld * k];
    let mut dense = vec![Cx::default(); k * k];
    for j in 0..k {
        for i in 0..k {
            let u = value::<E>(&d, i + j * ld);
            if i == j {
                let v = Cx::new(1.0 + u.re.abs(), if E::COMPLEX { 0.3 * u.im } else { 0.0 });
                dense[i + j * k] = if unit { Cx::new(1.0, 0.0) } else { v };
                stored[i + j * ld] = if unit { nan } else { v };
            } else if upper == (i < j) {
                let v = Cx::new(u.re / (2 * k) as f64, u.im / (2 * k) as f64);
                dense[i + j * k] = v;
                stored[i + j * ld] = v;
            }
        }
    }
    (stored, dense)
}

/// op(T) of a dense k x k matrix.
fn op(t: &[Cx], k: usize, trans: u32) -> Vec<Cx> {
    let mut o = vec![Cx::default(); k * k];
    for j in 0..k {
        for i in 0..k {
            o[i + j * k] = match trans {
                N => t[i + j * k],
                T => t[j + i * k],
                _ => t[j + i * k].conj(),
            };
        }
    }
    o
}

/// x = M^-1 b, M k x k triangular (lower or upper).
fn solve(mat: &[Cx], k: usize, lower: bool, b: &mut [Cx]) {
    if lower {
        for i in 0..k {
            let mut s = b[i];
            for j in 0..i {
                s = s.sub(mat[i + j * k].mul(b[j]));
            }
            b[i] = s.div(mat[i + i * k]);
        }
    } else {
        for i in (0..k).rev() {
            let mut s = b[i];
            for j in i + 1..k {
                s = s.sub(mat[i + j * k].mul(b[j]));
            }
            b[i] = s.div(mat[i + i * k]);
        }
    }
}

/// The reference: alpha op(T)^-1 B (left) or alpha B op(T)^-1, B m x n (leading dimension ldb, its rows past m kept).
fn reference(
    t: &[Cx],
    side: u32,
    upper: bool,
    trans: u32,
    m: usize,
    n: usize,
    alpha: Cx,
    b: &[Cx],
    ldb: usize,
) -> Vec<Cx> {
    let k = if side == LEFT { m } else { n };
    let o = op(t, k, trans);
    // op(T) is lower when T is lower and not transposed, or upper and transposed.
    let lower = upper == (trans != N);
    let mut x = b.to_vec();
    if side == LEFT {
        for j in 0..n {
            let mut col: Vec<Cx> = (0..m).map(|i| alpha.mul(b[i + j * ldb])).collect();
            solve(&o, k, lower, &mut col);
            x[j * ldb..j * ldb + m].copy_from_slice(&col);
        }
    } else {
        // X op(T) = alpha B: op(T)^T X^T = alpha B^T, row by row.
        let ot: Vec<Cx> = (0..k * k).map(|i| o[(i / k) + (i % k) * k]).collect();
        for i in 0..m {
            let mut row: Vec<Cx> = (0..n).map(|j| alpha.mul(b[i + j * ldb])).collect();
            solve(&ot, k, !lower, &mut row);
            for (j, v) in row.into_iter().enumerate() {
                x[i + j * ldb] = v;
            }
        }
    }
    x
}

/// Asserts `got` (m x n of leading dimension ld) is `want` to the type's tolerance (relative to the largest value),
/// rows past m untouched (NaN).
#[track_caller]
fn close<E: Elem>(got: &[E], want: &[Cx], m: usize, ld: usize, tol: f64, what: &str) {
    let scale = want.iter().filter(|v| !v.nan()).fold(1f64, |s, v| s.max(v.abs()));
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let g = g.cx();
        if i % ld >= m {
            assert!(g.nan(), "{what}: element {i} past the rows changed: {g:?}");
            continue;
        }
        assert!(g.sub(*w).abs() <= tol * scale, "{what}: element {i} ({}, {}): {g:?} != {w:?}", i % ld, i / ld);
    }
}

/// The lock serializing the tests and a new handle, or `None` without a device.
fn setup() -> Option<(std::sync::MutexGuard<'static, ()>, H)> {
    let lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !context() {
        return None;
    }
    let mut h = std::ptr::null_mut();
    assert_eq!(unsafe { zlocm_rocblas::rocblas_create_handle(&mut h) }, 0);
    Some((lock, h))
}

fn destroy(h: H) {
    assert_eq!(unsafe { zlocm_rocblas::rocblas_destroy_handle(h) }, 0);
}

/// A trsm problem: its operands on the host (stored A, A's triangle as read, B) for each batch.
struct Problem {
    side: u32,
    uplo: u32,
    trans: u32,
    diag: u32,
    m: usize,
    n: usize,
    lda: usize,
    ldb: usize,
    a: Vec<Vec<Cx>>,
    t: Vec<Vec<Cx>>,
    b: Vec<Vec<Cx>>,
}

impl Problem {
    fn new<E: Elem>(side: u32, uplo: u32, trans: u32, diag: u32, m: usize, n: usize, batch: usize, seed: u64) -> Self {
        let k = if side == LEFT { m } else { n };
        let (lda, ldb) = (k + 3, m + 2);
        let (mut a, mut t, mut b) = (vec![], vec![], vec![]);
        for i in 0..batch as u64 {
            let (s, d) = triangle::<E>(k, lda, uplo == UPPER, diag == UNIT, seed * 31 + i);
            a.push(s);
            t.push(d);
            let d = data(2 * ldb * n, seed * 37 + i + 1000);
            b.push(
                (0..ldb * n)
                    .map(|j| if j % ldb < m { value::<E>(&d, j) } else { Cx::new(f64::NAN, f64::NAN) })
                    .collect(),
            );
        }
        Problem { side, uplo, trans, diag, m, n, lda, ldb, a, t, b }
    }

    fn want(&self, alpha: Cx) -> Vec<Vec<Cx>> {
        (0..self.b.len())
            .map(|i| {
                reference(
                    &self.t[i],
                    self.side,
                    self.uplo == UPPER,
                    self.trans,
                    self.m,
                    self.n,
                    alpha,
                    &self.b[i],
                    self.ldb,
                )
            })
            .collect()
    }

    fn what(&self, form: &str) -> String {
        let name = |v, names: &[(u32, &'static str)]| names.iter().find(|(c, _)| *c == v).unwrap().1;
        format!(
            "{form} {} {} {} {} m {} n {}",
            name(self.side, &[(LEFT, "left"), (RIGHT, "right")]),
            name(self.uplo, &[(UPPER, "upper"), (LOWER, "lower")]),
            name(self.trans, &[(N, "N"), (T, "T"), (C, "C")]),
            name(self.diag, &[(UNIT, "unit"), (NONUNIT, "non-unit")]),
            self.m,
            self.n
        )
    }
}

fn to<E: Elem>(v: &[Cx]) -> Vec<E> {
    v.iter().map(|&c| E::of(c)).collect()
}

/// Solves the problem's strided batches (alpha on the host, or the device) and checks them.
fn run_strided<E: Elem>(h: H, p: &Problem, alpha: Cx, device_alpha: bool) {
    let (sa, sb) = (p.a[0].len() + 7, p.b[0].len() + 5);
    let batch = p.a.len();
    let mut a = vec![E::default(); sa * batch];
    let mut b = vec![E::default(); sb * batch];
    for i in 0..batch {
        a[i * sa..i * sa + p.a[i].len()].copy_from_slice(&to::<E>(&p.a[i]));
        b[i * sb..i * sb + p.b[i].len()].copy_from_slice(&to::<E>(&p.b[i]));
    }
    let (da, db) = (upload(&a), upload(&b));
    let al = E::of(alpha);
    // A real type takes alpha's real part.
    let alpha = al.cx();
    let dal = device_alpha.then(|| upload(std::slice::from_ref(&al)));
    unsafe { zlocm_rocblas::rocblas_set_pointer_mode(h, u32::from(device_alpha)) };
    let ap = dal.map_or(&al as *const E, |p| p as *const E);
    let s = unsafe {
        E::trsm_strided(
            h,
            p.side,
            p.uplo,
            p.trans,
            p.diag,
            p.m as i32,
            p.n as i32,
            ap,
            da,
            p.lda as i32,
            sa as i64,
            db,
            p.ldb as i32,
            sb as i64,
            batch as i32,
        )
    };
    unsafe { zlocm_rocblas::rocblas_set_pointer_mode(h, 0) };
    let what = p.what("strided");
    assert_eq!(s, 0, "{what}");
    let got: Vec<E> = download(db, sb * batch);
    for (i, want) in p.want(alpha).iter().enumerate() {
        close(&got[i * sb..i * sb + want.len()], want, p.m, p.ldb, E::TOL, &format!("{what} batch {i}"));
    }
    free(da);
    if let Some(p) = dal {
        free(p);
    }
}

/// Solves the problem's batches given as arrays of pointers and checks them.
fn run_batched<E: Elem>(h: H, p: &Problem, alpha: Cx) {
    let a: Vec<u64> = p.a.iter().map(|m| upload(&to::<E>(m))).collect();
    let b: Vec<u64> = p.b.iter().map(|m| upload(&to::<E>(m))).collect();
    let (pa, pb) = (upload(&a), upload(&b));
    let al = E::of(alpha);
    // A real type takes alpha's real part.
    let alpha = al.cx();
    let s = unsafe {
        E::trsm_batched(
            h,
            p.side,
            p.uplo,
            p.trans,
            p.diag,
            p.m as i32,
            p.n as i32,
            &al,
            pa,
            p.lda as i32,
            pb,
            p.ldb as i32,
            a.len() as i32,
        )
    };
    let what = p.what("batched");
    assert_eq!(s, 0, "{what}");
    for (i, want) in p.want(alpha).iter().enumerate() {
        let got: Vec<E> = download(b[i], want.len());
        close(&got, want, p.m, p.ldb, E::TOL, &format!("{what} batch {i}"));
        free(a[i]);
    }
    free(pa);
    free(pb);
}

/// The sizes of the solves, by the path rocBLAS takes for them (left or right side).
const SIZES: [(&str, usize, usize); 9] = [
    ("small (k <= 32)", 20, 30),
    ("small (m, n <= 64)", 50, 60),
    ("small (m, n <= 64)", 64, 33),
    ("substitution (left) / inversion (right)", 129, 40),
    ("inversion (left) / substitution-free right", 40, 129),
    ("special (k a multiple of 128)", 256, 200),
    ("special (right)", 100, 256),
    ("inversion, k 500", 500, 40),
    ("trsv (n 1, left) / small (right)", 70, 1),
];

/// The paths rocBLAS takes for the sizes above: each is taken.
#[test]
fn paths() {
    let k = |left: bool, m: i32, n: i32| if left { m } else { n };
    let small = |m: i32, n: i32, left| k(left, m, n) <= 32 || (m <= 64 && n <= 64);
    let sub = |m: i32, n: i32, left: bool| unsafe {
        zlocm_rb_trsm_use_substitution(i32::from(left), m, n, 2) != 0
            && zlocm_rb_trsm_blksize(3, 0, if left { m } else { n }, if left { n } else { m }) != 0
    };
    let special =
        |m: i32, n: i32, left: bool| unsafe { zlocm_rb_trsm_use_special(3, 0, i32::from(left), 0, m, n, 2, 0) != 0 };
    let (mut took_small, mut took_sub, mut took_inv, mut took_special) = (false, false, false, false);
    for (_, m, n) in SIZES {
        for left in [true, false] {
            let (m, n) = (m as i32, n as i32);
            if left && n == 1 {
                continue;
            }
            if small(m, n, left) {
                took_small = true;
            } else if sub(m, n, left) {
                took_sub = true;
            } else if special(m, n, left) {
                took_special = true;
            } else {
                took_inv = true;
            }
        }
    }
    assert!(took_small && took_sub && took_inv && took_special);
    assert!(sub(129, 40, true), "129 x 40 on the left: block substitution");
    assert!(special(256, 200, true) && special(100, 256, false), "the special kernel");
    assert!(!small(500, 40, true) && !sub(500, 40, true) && !special(500, 40, true), "500: inversion");
}

/// Every side, fill, operation and diagonal of double trsm at every size, strided; pointer arrays at some.
#[test]
fn double() {
    let Some((_lock, h)) = setup() else { return };
    let mut seed = 1;
    for (_, m, n) in SIZES {
        for side in [LEFT, RIGHT] {
            for uplo in [UPPER, LOWER] {
                for trans in [N, T] {
                    for diag in [NONUNIT, UNIT] {
                        seed += 1;
                        let p = Problem::new::<f64>(side, uplo, trans, diag, m, n, 2, seed);
                        run_strided::<f64>(h, &p, Cx::new(0.75, 0.0), false);
                        if matches!((m, n), (64, 33) | (129, 40) | (256, 200)) {
                            run_batched::<f64>(h, &p, Cx::new(-1.5, 0.0));
                        }
                    }
                }
            }
        }
    }
    destroy(h);
}

/// Single and single complex (conjugate transposes too) at some sizes of each path, double complex at the small
/// kernels' (the other paths' GEMMs give cuBLAS a double complex host scalar `generic::cublas_gemm` does not align
/// to 16 bytes, which its loads need); alpha on the device for conjugate transposes.
#[test]
fn other_types() {
    let Some((_lock, h)) = setup() else { return };
    let mut seed = 500;
    for (i, (_, m, n)) in [SIZES[0], SIZES[2], SIZES[3], SIZES[4], SIZES[6]].into_iter().enumerate() {
        for side in [LEFT, RIGHT] {
            for uplo in [UPPER, LOWER] {
                for diag in [NONUNIT, UNIT] {
                    seed += 1;
                    let alpha = Cx::new(0.75, 0.25);
                    run_strided::<f32>(h, &Problem::new::<f32>(side, uplo, T, diag, m, n, 2, seed), alpha, false);
                    for trans in [N, T, C] {
                        let p = Problem::new::<[f32; 2]>(side, uplo, trans, diag, m, n, 2, seed);
                        run_strided::<[f32; 2]>(h, &p, alpha, trans == C);
                        if trans == C {
                            run_batched::<[f32; 2]>(h, &p, alpha);
                        }
                        if i < 2 {
                            let p = Problem::new::<[f64; 2]>(side, uplo, trans, diag, m, n, 2, seed);
                            run_strided::<[f64; 2]>(h, &p, alpha, trans == C);
                            run_batched::<[f64; 2]>(h, &p, alpha);
                        }
                    }
                }
            }
        }
    }
    destroy(h);
}

/// alpha zero zeroes B (its rows past m untouched); the 64-bit API solves as the 32-bit one.
#[test]
fn alpha_zero_and_64() {
    let Some((_lock, h)) = setup() else { return };
    let p = Problem::new::<f64>(LEFT, LOWER, N, NONUNIT, 300, 140, 1, 7);
    run_strided::<f64>(h, &p, Cx::default(), false);
    run_strided::<f64>(h, &p, Cx::default(), true);
    let (da, db) = (upload(&to::<f64>(&p.a[0])), upload(&to::<f64>(&p.b[0])));
    let alpha = 2.0f64;
    let s = unsafe { f64::trsm_64(h, LEFT, LOWER, N, NONUNIT, 300, 140, &alpha, da, p.lda as i64, db, p.ldb as i64) };
    assert_eq!(s, 0);
    let got: Vec<f64> = download(db, p.b[0].len());
    close(&got, &p.want(Cx::new(2.0, 0.0))[0], 300, p.ldb, f64::TOL, "trsm_64");
    free(da);
    destroy(h);
}

/// The inverses of A's diagonal blocks of 128 (the last one smaller), as trsm_ex takes them: block j at
/// j 128 x 128, leading dimension 128, the other triangle zero.
fn inverse_blocks(t: &[Cx], k: usize, upper: bool) -> Vec<f64> {
    let mut inv = vec![0f64; 128 * k];
    for j0 in (0..k).step_by(128) {
        let jb = (k - j0).min(128);
        for c in 0..jb {
            // Column c of the block's inverse: the block solved against e_c.
            let block: Vec<Cx> = (0..jb * jb).map(|i| t[(j0 + i % jb) + (j0 + i / jb) * k]).collect();
            let mut e = vec![Cx::default(); jb];
            e[c] = Cx::new(1.0, 0.0);
            solve(&block, jb, !upper, &mut e);
            for r in 0..jb {
                inv[j0 * 128 + r + c * 128] = e[r].re;
            }
        }
    }
    inv
}

/// trsm_ex with the caller's inverse blocks: used (wrong ones give a wrong result), ignored when too small
/// (`rocblas_status_perf_degraded`, the right result).
#[test]
fn supplied_inverse() {
    let Some((_lock, h)) = setup() else { return };
    use zlocm_rocblas_sys::rocblas_datatype_::rocblas_datatype_f64_r as F64;
    for (side, uplo, trans, m, n) in
        [(LEFT, LOWER, N, 300, 200), (RIGHT, UPPER, T, 100, 256), (LEFT, UPPER, T, 256, 200)]
    {
        let p = Problem::new::<f64>(side, uplo, trans, NONUNIT, m, n, 1, 11);
        let k = if side == LEFT { m } else { n };
        let good = inverse_blocks(&p.t[0], k, uplo == UPPER);
        let want = &p.want(Cx::new(0.5, 0.0))[0];
        let alpha = 0.5f64;
        let call = |inv: &[f64], size: i32| {
            let (da, db, di) = (upload(&to::<f64>(&p.a[0])), upload(&to::<f64>(&p.b[0])), upload(inv));
            let s = unsafe {
                zlocm_rocblas::rocblas_trsm_ex(
                    h,
                    side,
                    uplo,
                    trans,
                    NONUNIT,
                    m as i32,
                    n as i32,
                    (&alpha as *const f64).cast(),
                    da as *const c_void,
                    p.lda as i32,
                    db as *mut c_void,
                    p.ldb as i32,
                    di as *const c_void,
                    size,
                    F64,
                )
            };
            free(da);
            free(di);
            (s, download::<f64>(db, p.b[0].len()))
        };
        let what = p.what("trsm_ex");
        let (s, got) = call(&good, 128 * k as i32);
        assert_eq!(s, 0, "{what}");
        close(&got, want, m, p.ldb, f64::TOL, &what);
        let (s, got) = call(&vec![0.0; 128 * k], 128 * k as i32);
        assert_eq!(s, 0, "{what}: zero inverse blocks");
        let wrong = got.iter().zip(want).any(|(g, w)| !w.nan() && (g - w.re).abs() > 1e-3);
        assert!(wrong, "{what}: the inverse blocks given are used");
        let (s, got) = call(&vec![0.0; 128 * k], 128 * k as i32 - 1);
        assert_eq!(s, rocblas_status_perf_degraded, "{what}: too small, ignored");
        close(&got, want, m, p.ldb, f64::TOL, &format!("{what}: too small"));
    }
    destroy(h);
}

/// The size query reports rocBLAS's workspace (rocblas_internal_trsm_workspace_size, each part rounded to 64
/// bytes); without the optimal workspace the backup's serves, `rocblas_status_perf_degraded`.
#[test]
fn workspace() {
    let Some((_lock, h)) = setup() else { return };
    let formula = |batched: bool, side: u32, m: i32, n: i32, batch: i32| {
        let mut w = [0usize; 5];
        let s = if batched {
            unsafe { zlocm_rb_trsm_sizes(3, 1, i32::from(side == LEFT), 0, m, n, batch, 0, w.as_mut_ptr()) }
        } else {
            let [x, xa, inv, inva, backup] = &mut w;
            unsafe { workspace_size(side, N, m, n, batch, 0, x, xa, inv, inva, backup) }
        };
        (s, w)
    };
    let query = |f: &dyn Fn() -> u32| {
        assert_eq!(unsafe { zlocm_rocblas::rocblas_start_device_memory_size_query(h) }, 0);
        let s = f();
        let mut size = 0usize;
        assert_eq!(unsafe { zlocm_rocblas::rocblas_stop_device_memory_size_query(h, &mut size) }, 0);
        (s, size)
    };
    let round = |w: &[usize]| w.iter().map(|s| s.div_ceil(64) * 64).sum::<usize>();
    // By hand: 500 x 40 on the left, double: X m n, invA 128 k.
    assert_eq!(formula(false, LEFT, 500, 40, 1), (0, [500 * 40 * 8, 0, 128 * 500 * 8, 0, 500 * 40 * 8]));
    let alpha = 1.0f64;
    // Never read in a size query.
    let one = std::ptr::dangling::<f64>();
    for (side, m, n) in [(LEFT, 500, 40), (RIGHT, 40, 129), (LEFT, 256, 200), (RIGHT, 100, 256), (LEFT, 20, 30)] {
        for batch in [1, 3] {
            let (st, w) = formula(false, side, m, n, batch);
            let (s, size) = query(&|| unsafe {
                zlocm_rocblas::rocblas_dtrsm_strided_batched(
                    h,
                    side,
                    LOWER,
                    N,
                    NONUNIT,
                    m,
                    n,
                    &alpha,
                    one,
                    m.max(n),
                    0,
                    one.cast_mut(),
                    m,
                    0,
                    batch,
                )
            });
            let want = if st == 0 { round(&w[..4]) } else { 0 };
            assert_eq!(size, want, "strided {side} {m} {n} {batch}");
            assert_eq!(s, if want > 0 { rocblas_status_size_increased } else { rocblas_status_size_unchanged });
            let (st, w) = formula(true, side, m, n, batch);
            let (_, size) = query(&|| unsafe {
                zlocm_rocblas::rocblas_dtrsm_batched(
                    h,
                    side,
                    LOWER,
                    N,
                    NONUNIT,
                    m,
                    n,
                    &alpha,
                    one.cast(),
                    m.max(n),
                    one.cast(),
                    m,
                    batch,
                )
            });
            assert_eq!(size, if st == 0 { round(&w[..4]) } else { 0 }, "batched {side} {m} {n} {batch}");
        }
    }
    // The backup (the special kernel's, for k a multiple of 128): the handle's memory holds invA and the backup X,
    // not the optimal X. The backup X is also trtri's temporary, (k / 128) 64 x 64 blocks (rocBLAS's 128 elements
    // fall short of it).
    for (side, uplo, m, n) in [(RIGHT, LOWER, 100, 256), (LEFT, UPPER, 256, 200), (RIGHT, UPPER, 300, 128)] {
        let (_, w) = formula(false, side, m, n, 1);
        let k = if side == LEFT { m } else { n } as usize;
        let size = round(&[w[4].max(k / 128 * 64 * 64 * 8), w[1], w[2], w[3]]);
        assert!(size < round(&w[..4]));
        assert_eq!(unsafe { zlocm_rocblas::rocblas_set_device_memory_size(h, size) }, 0);
        let p = Problem::new::<f64>(side, uplo, N, NONUNIT, m as usize, n as usize, 1, 21);
        let (da, db) = (upload(&to::<f64>(&p.a[0])), upload(&to::<f64>(&p.b[0])));
        let s = unsafe {
            f64::trsm_strided(h, side, uplo, N, NONUNIT, m, n, &alpha, da, p.lda as i32, 0, db, p.ldb as i32, 0, 1)
        };
        let what = p.what("backup workspace");
        assert_eq!(s, rocblas_status_perf_degraded, "{what}");
        let got: Vec<f64> = download(db, p.b[0].len());
        close(&got, &p.want(Cx::new(1.0, 0.0))[0], p.m, p.ldb, f64::TOL, &what);
        free(da);
    }
    destroy(h);
}

/// The internal template with the caller's workspace (rocBLAS's sizes) and inverse blocks, as rocSOLVER calls it.
#[test]
fn internal_template() {
    let Some((_lock, h)) = setup() else { return };
    for (side, uplo, m, n, supplied) in
        [(LEFT, LOWER, 300, 200, false), (LEFT, LOWER, 300, 200, true), (RIGHT, UPPER, 100, 256, true)]
    {
        let p = Problem::new::<f64>(side, uplo, N, NONUNIT, m, n, 2, 41);
        let k = if side == LEFT { m } else { n };
        let (sa, sb) = (p.a[0].len() as i64, p.b[0].len() as i64);
        let a: Vec<f64> = p.a.iter().flat_map(|v| to::<f64>(v)).collect();
        let b: Vec<f64> = p.b.iter().flat_map(|v| to::<f64>(v)).collect();
        let inv: Vec<f64> = p.t.iter().flat_map(|t| inverse_blocks(t, k, uplo == UPPER)).collect();
        let mut w = [0usize; 5];
        let [x, xa, wi, wia, backup] = &mut w;
        let size = if supplied { 128 * k as i32 } else { 0 };
        assert_eq!(unsafe { workspace_size(side, N, m as i32, n as i32, 2, size, x, xa, wi, wia, backup) }, 0);
        let (da, db, di) = (upload(&a), upload(&b), upload(&inv));
        let (wx, winv) = (upload(&vec![0u8; w[0]]), upload(&vec![0u8; w[2].max(1)]));
        let alpha = 0.5f64;
        let s = unsafe {
            internal_trsm(
                h,
                side,
                uplo,
                N,
                NONUNIT,
                m as i32,
                n as i32,
                &alpha,
                da,
                0,
                p.lda as i32,
                sa,
                db,
                0,
                p.ldb as i32,
                sb,
                2,
                true,
                wx,
                0,
                winv,
                0,
                if supplied { di } else { 0 },
                size,
                0,
                128 * k as i64,
            )
        };
        let what = p.what(if supplied { "internal, inverse blocks given" } else { "internal" });
        assert_eq!(s, 0, "{what}");
        let got: Vec<f64> = download(db, b.len());
        for (i, want) in p.want(Cx::new(0.5, 0.0)).iter().enumerate() {
            close(&got[i * sb as usize..(i + 1) * sb as usize], want, m, p.ldb, f64::TOL, &format!("{what} batch {i}"));
        }
        for d in [da, di, wx, winv] {
            free(d);
        }
    }
    destroy(h);
}

/// trtri: the inverse on the triangle (A A^-1 = I there) and zeros off it, plain, strided and pointer-array batches.
fn check_trtri<E: Elem>(h: H, n: usize, uplo: u32, diag: u32, seed: u64) {
    let upper = uplo == UPPER;
    let (lda, ldi) = (n + 1, n + 2);
    let batch = 2;
    let (stored, dense): (Vec<_>, Vec<_>) =
        (0..batch).map(|i| triangle::<E>(n, lda, upper, diag == UNIT, seed + i)).unzip();
    let check = |inv: &[E], b: usize, form: &str| {
        let what = format!(
            "{form} trtri n {n} {} {}",
            if upper { "upper" } else { "lower" },
            if diag == UNIT { "unit" } else { "non-unit" }
        );
        let t = &dense[b];
        let mut worst = 0f64;
        for j in 0..n {
            for i in 0..n {
                let v = inv[i + j * ldi].cx();
                if upper != (i <= j) && i != j {
                    assert_eq!(v, Cx::default(), "{what} batch {b}: ({i}, {j}) off the triangle");
                    continue;
                }
                // (T T^-1)(i, j) over the triangle.
                let mut s = Cx::default();
                for l in 0..n {
                    s = s.add(t[i + l * n].mul(inv[l + j * ldi].cx()));
                }
                let e = if i == j { Cx::new(1.0, 0.0) } else { Cx::default() };
                worst = worst.max(s.sub(e).abs());
            }
        }
        assert!(worst <= E::TOL * 10.0, "{what} batch {b}: |A A^-1 - I| {worst}");
    };
    let blank = vec![E::of(Cx::new(f64::NAN, 0.0)); ldi * n];
    // Plain.
    let (da, di) = (upload(&to::<E>(&stored[0])), upload(&blank));
    assert_eq!(unsafe { E::trtri(h, uplo, diag, n as i32, da, lda as i32, di, ldi as i32) }, 0);
    check(&download::<E>(di, ldi * n), 0, "plain");
    free(da);
    // Strided.
    let (sa, si) = (lda * n + 3, ldi * n + 5);
    let mut a = vec![E::default(); sa * batch as usize];
    for (i, s) in stored.iter().enumerate() {
        a[i * sa..i * sa + s.len()].copy_from_slice(&to::<E>(s));
    }
    let (da, di) = (upload(&a), upload(&vec![E::of(Cx::new(f64::NAN, 0.0)); si * batch as usize]));
    let s =
        unsafe { E::trtri_strided(h, uplo, diag, n as i32, da, lda as i32, sa as i64, di, ldi as i32, si as i64, 2) };
    assert_eq!(s, 0);
    let inv: Vec<E> = download(di, si * batch as usize);
    for b in 0..batch as usize {
        check(&inv[b * si..], b, "strided");
    }
    free(da);
    // Pointer arrays.
    let a: Vec<u64> = stored.iter().map(|s| upload(&to::<E>(s))).collect();
    let inv: Vec<u64> = (0..batch).map(|_| upload(&blank)).collect();
    let (pa, pi) = (upload(&a), upload(&inv));
    assert_eq!(unsafe { E::trtri_batched(h, uplo, diag, n as i32, pa, lda as i32, pi, ldi as i32, 2) }, 0);
    for b in 0..batch as usize {
        check(&download::<E>(inv[b], ldi * n), b, "batched");
        free(a[b]);
    }
    free(pa);
    free(pi);
}

#[test]
fn trtri() {
    let Some((_lock, h)) = setup() else { return };
    let mut seed = 900;
    for n in [5, 16, 17, 32, 33, 64, 100, 129, 300] {
        for uplo in [UPPER, LOWER] {
            for diag in [NONUNIT, UNIT] {
                seed += 3;
                check_trtri::<f64>(h, n, uplo, diag, seed);
                if matches!(n, 17 | 100) {
                    check_trtri::<[f64; 2]>(h, n, uplo, diag, seed);
                    check_trtri::<f32>(h, n, uplo, diag, seed);
                }
            }
        }
    }
    destroy(h);
}
