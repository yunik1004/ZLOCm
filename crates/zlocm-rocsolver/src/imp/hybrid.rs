//! rocSOLVER's hybrid algorithm mode (`rocsolver_set_alg_mode` with `rocsolver_alg_mode_hybrid`), as rocSOLVER
//! 7.2.4 runs it: sterf's, steqr's and bdsqr's iterations on the host, on the tridiagonal or bidiagonal matrix copied
//! from the device after the stream's work (the stream synchronised), the rotations they produce copied to the
//! device and applied there to the vectors (lasr, with the stream synchronised after each update as rocSOLVER's
//! hybrid bdsqr does), and the results copied back. Ports of rocSOLVER's `run_sterf`, `run_steqr_hybrid` and
//! `bdsqr_single_template` (LAPACK 3.10's dbdsqr).
//!
//! With `ZLOCM_ROCSOLVER_TEST_HOST_PATHS` set to a file path, each host run appends the routine's name (sterf,
//! steqr, bdsqr) to that file: the tests' check that hybrid mode takes the host path.

use super::common::*;
use crate::run::{EIG, HOUSE};
use std::ops::{Add, Div, Mul, Neg, Sub};

/// Appends `what` to the file `ZLOCM_ROCSOLVER_TEST_HOST_PATHS` names, if set.
fn record(what: &str) {
    if let Some(path) = std::env::var_os("ZLOCM_ROCSOLVER_TEST_HOST_PATHS") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{what}");
        }
    }
}

/// The real types the host iterations run in (rocSOLVER's S).
trait Fp:
    Copy
    + PartialOrd
    + Default
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    /// `std::numeric_limits<S>::epsilon()` (rocSOLVER's get_epsilon and host lamch('E')).
    const EPS: Self;
    /// `std::numeric_limits<S>::min()` (get_safemin, lamch('S')).
    const SFMIN: Self;
    fn c(x: f64) -> Self;
    fn f(self) -> f64;
    fn abs(self) -> Self;
    fn sqrt(self) -> Self;
    fn max(self, o: Self) -> Self;
    fn min(self, o: Self) -> Self;
    fn finite(self) -> bool;
}

macro_rules! fp {
    ($t:ty) => {
        impl Fp for $t {
            const EPS: Self = <$t>::EPSILON;
            const SFMIN: Self = <$t>::MIN_POSITIVE;
            fn c(x: f64) -> Self {
                x as $t
            }
            fn f(self) -> f64 {
                self as f64
            }
            fn abs(self) -> Self {
                <$t>::abs(self)
            }
            fn sqrt(self) -> Self {
                <$t>::sqrt(self)
            }
            fn max(self, o: Self) -> Self {
                <$t>::max(self, o)
            }
            fn min(self, o: Self) -> Self {
                <$t>::min(self, o)
            }
            fn finite(self) -> bool {
                <$t>::is_finite(self)
            }
        }
    };
}
fp!(f32);
fp!(f64);

fn zero<R: Fp>() -> R {
    R::c(0.0)
}
fn one<R: Fp>() -> R {
    R::c(1.0)
}

/// Host copies of n reals at a device address.
fn get<R: Fp>(run: &Run, addr: u64, n: usize) -> Result<Vec<R>, Status> {
    let mut v = vec![R::default(); n];
    if n > 0 {
        run.read(v.as_mut_ptr().cast(), addr, n * size_of::<R>())?;
    }
    Ok(v)
}

fn put<R: Fp>(run: &Run, addr: u64, v: &[R]) -> Result<(), Status> {
    if v.is_empty() {
        return Ok(());
    }
    run.write(addr, v.as_ptr().cast(), std::mem::size_of_val(v))
}

fn get_int(run: &Run, info: &Ints, addr: u64) -> Result<i64, Status> {
    let mut v = 0i64;
    run.read((&mut v as *mut i64).cast(), addr, info.elem())?;
    Ok(if info.wide != 0 { v } else { v as i32 as i64 })
}

fn put_int(run: &Run, info: &Ints, addr: u64, v: i64) -> Result<(), Status> {
    super::eig::put_int(run, info, addr, v)
}

/// A one-problem array at a device address.
fn one_buf<T>(addr: u64) -> Buf<T> {
    Buf::new(addr as _, 0)
}

/// sterf's and steqr's scaling bounds: ssfmin = sqrt(sfmin) / eps^2, ssfmax = sqrt(1 / sfmin) / 3.
/// A block of norm above ssfmax or below ssfmin is scaled towards that bound and back, as LAPACK's dlascl does in
/// sterf and steqr (rocSOLVER 7.2.4 multiplies by the inverse factors, away from the bound, which overflows or
/// underflows).
fn ssf<R: Fp>() -> (R, R) {
    let (eps, sfmin) = (R::EPS, R::SFMIN);
    ((sfmin.sqrt()) / (eps * eps), (one::<R>() / sfmin).sqrt() / R::c(3.0))
}

fn find_max<R: Fp>(start: usize, end: usize, d: &[R], e: &[R]) -> R {
    let mut a = d[end].abs();
    for i in start..end {
        a = a.max(d[i].abs().max(e[i].abs()));
    }
    a
}

fn scale<R: Fp>(start: usize, end: usize, d: &mut [R], e: &mut [R], s: R) {
    d[end] = d[end] * s;
    for i in start..end {
        d[i] = d[i] * s;
        e[i] = e[i] * s;
    }
}

/// rocSOLVER's lae2: the eigenvalues (rt1 of larger magnitude) of [a b; b c].
fn lae2<R: Fp>(a: R, b: R, c: R) -> (R, R) {
    let sm = a + c;
    let adf = (a - c).abs();
    let ab = (b + b).abs();
    let rt = if adf > ab {
        let r = ab / adf;
        adf * (one::<R>() + r * r).sqrt()
    } else if adf < ab {
        let r = adf / ab;
        ab * (one::<R>() + r * r).sqrt()
    } else {
        ab * R::c(2.0).sqrt()
    };
    let (acmx, acmn) = if a.abs() > c.abs() { (a, c) } else { (c, a) };
    let half = R::c(0.5);
    if sm < zero() {
        let rt1 = half * (sm - rt);
        (rt1, R::c((acmx.f() / rt1.f()) * acmn.f() - (b.f() / rt1.f()) * b.f()))
    } else if sm > zero() {
        let rt1 = half * (sm + rt);
        (rt1, R::c((acmx.f() / rt1.f()) * acmn.f() - (b.f() / rt1.f()) * b.f()))
    } else {
        (half * rt, -half * rt)
    }
}

/// rocSOLVER's laev2: lae2's eigenvalues and (cs1, sn1), the eigenvector of rt1.
fn laev2<R: Fp>(a: R, b: R, c: R) -> (R, R, R, R) {
    let sm = a + c;
    let df = a - c;
    let adf = df.abs();
    let tb = b + b;
    let ab = tb.abs();
    let rt = if adf > ab {
        let r = ab / adf;
        adf * (one::<R>() + r * r).sqrt()
    } else if adf < ab {
        let r = adf / ab;
        ab * (one::<R>() + r * r).sqrt()
    } else {
        ab * R::c(2.0).sqrt()
    };
    let (t1, t2) = if a.abs() > c.abs() { (a, c) } else { (c, a) };
    let half = R::c(0.5);
    let (sgn1, rt1, rt2) = if sm < zero() {
        let rt1 = half * (sm - rt);
        (-1, rt1, R::c((t1.f() / rt1.f()) * t2.f() - (b.f() / rt1.f()) * b.f()))
    } else if sm > zero() {
        let rt1 = half * (sm + rt);
        (1, rt1, R::c((t1.f() / rt1.f()) * t2.f() - (b.f() / rt1.f()) * b.f()))
    } else {
        (1, half * rt, -half * rt)
    };
    let (temp1, sgn2) = if df >= zero() { (df + rt, 1) } else { (df - rt, -1) };
    let (mut cs1, mut sn1);
    if temp1.abs() > ab {
        let ct = -tb / temp1;
        sn1 = one::<R>() / (one::<R>() + ct * ct).sqrt();
        cs1 = ct * sn1;
    } else if ab == zero() {
        cs1 = one();
        sn1 = zero();
    } else {
        let tn = -temp1 / tb;
        cs1 = one::<R>() / (one::<R>() + tn * tn).sqrt();
        sn1 = tn * cs1;
    }
    if sgn1 == sgn2 {
        let t = cs1;
        cs1 = -sn1;
        sn1 = t;
    }
    (rt1, rt2, cs1, sn1)
}

/// rocSOLVER's device lartg (steqr's): [c s; -s c]^T [f; g] = [r; 0].
fn lartg_steqr<R: Fp>(f: R, g: R) -> (R, R, R) {
    if g == zero() {
        (one(), zero(), f)
    } else if f == zero() {
        (zero(), one(), -g)
    } else {
        let (c, s);
        if g.abs() > f.abs() {
            let t = -f / g;
            s = one::<R>() / (one::<R>() + t * t).sqrt();
            c = s * t;
        } else {
            let t = -g / f;
            c = one::<R>() / (one::<R>() + t * t).sqrt();
            s = c * t;
        }
        (c, s, c * f - s * g)
    }
}

/// rocSOLVER's run_sterf: the eigenvalues of (d, e) by the root-free QL / QR iteration, ascending; the number of e
/// that did not converge.
fn run_sterf<R: Fp>(d: &mut [R], e: &mut [R]) -> i64 {
    let n = d.len();
    let max_iters = 30 * n;
    let eps = R::EPS;
    let (ssfmin, ssfmax) = ssf::<R>();
    let (mut l1, mut iters) = (0usize, 0usize);
    while l1 < n && iters < max_iters {
        if l1 > 0 {
            e[l1 - 1] = zero();
        }
        let mut m = l1;
        while m + 1 < n {
            if e[m].abs() <= d[m].abs().sqrt() * d[m + 1].abs().sqrt() * eps {
                e[m] = zero();
                break;
            }
            m += 1;
        }
        let (lsv, lendsv) = (l1, m);
        let (mut l, mut lend) = (l1 as isize, m as isize);
        l1 = m + 1;
        if lend == l {
            continue;
        }
        let anorm = find_max(lsv, lendsv, d, e);
        if anorm == zero() {
            continue;
        } else if anorm > ssfmax {
            scale(lsv, lendsv, d, e, ssfmax / anorm);
        } else if anorm < ssfmin {
            scale(lsv, lendsv, d, e, ssfmin / anorm);
        }
        for x in &mut e[lsv..lendsv] {
            *x = *x * *x;
        }
        if d[lend as usize].abs() < d[l as usize].abs() {
            lend = lsv as isize;
            l = lendsv as isize;
        }
        let two = R::c(2.0);
        if lend >= l {
            // QL iteration
            while l <= lend && iters < max_iters {
                let mut m = l;
                while m < lend {
                    let mu = m as usize;
                    if e[mu].abs() <= eps * eps * (d[mu] * d[mu + 1]).abs() {
                        break;
                    }
                    m += 1;
                }
                let (lu, mu) = (l as usize, m as usize);
                if m < lend {
                    e[mu] = zero();
                }
                let mut p = d[lu];
                if m == l {
                    l += 1;
                } else if m == l + 1 {
                    let rte = e[lu].sqrt();
                    let (rt1, rt2) = lae2(d[lu], rte, d[lu + 1]);
                    d[lu] = rt1;
                    d[lu + 1] = rt2;
                    e[lu] = zero();
                    l += 2;
                } else {
                    if iters == max_iters {
                        break;
                    }
                    iters += 1;
                    let rte = e[lu].sqrt();
                    let mut sigma = (d[lu + 1] - p) / (two * rte);
                    let r = (one::<R>() + sigma * sigma).sqrt().abs();
                    let r = if sigma >= zero() { r } else { -r };
                    sigma = p - (rte / (sigma + r));
                    let (mut c, mut s) = (one::<R>(), zero::<R>());
                    let mut gamma = d[mu] - sigma;
                    p = gamma * gamma;
                    for i in (lu..mu).rev() {
                        let bb = e[i];
                        let r = p + bb;
                        if i != mu - 1 {
                            e[i + 1] = s * r;
                        }
                        let oldc = c;
                        c = p / r;
                        s = bb / r;
                        let oldgam = gamma;
                        gamma = c * (d[i] - sigma) - s * oldgam;
                        d[i + 1] = oldgam + (d[i] - gamma);
                        p = if c != zero() { (gamma * gamma) / c } else { oldc * bb };
                    }
                    e[lu] = s * p;
                    d[lu] = sigma + gamma;
                }
            }
        } else {
            // QR iteration
            while l >= lend && iters < max_iters {
                let mut m = l;
                while m > lend {
                    let mu = m as usize;
                    if e[mu - 1].abs() <= eps * eps * (d[mu] * d[mu - 1]).abs() {
                        break;
                    }
                    m -= 1;
                }
                let (lu, mu) = (l as usize, m as usize);
                if m > lend {
                    e[mu - 1] = zero();
                }
                let mut p = d[lu];
                if m == l {
                    l -= 1;
                } else if m == l - 1 {
                    let rte = e[lu - 1].sqrt();
                    let (rt1, rt2) = lae2(d[lu], rte, d[lu - 1]);
                    d[lu] = rt1;
                    d[lu - 1] = rt2;
                    e[lu - 1] = zero();
                    l -= 2;
                } else {
                    if iters == max_iters {
                        break;
                    }
                    iters += 1;
                    let rte = e[lu - 1].sqrt();
                    let mut sigma = (d[lu - 1] - p) / (two * rte);
                    let r = (one::<R>() + sigma * sigma).sqrt().abs();
                    let r = if sigma >= zero() { r } else { -r };
                    sigma = p - (rte / (sigma + r));
                    let (mut c, mut s) = (one::<R>(), zero::<R>());
                    let mut gamma = d[mu] - sigma;
                    p = gamma * gamma;
                    for i in mu..lu {
                        let bb = e[i];
                        let r = p + bb;
                        if i != mu {
                            e[i - 1] = s * r;
                        }
                        let oldc = c;
                        c = p / r;
                        s = bb / r;
                        let oldgam = gamma;
                        gamma = c * (d[i + 1] - sigma) - s * oldgam;
                        d[i] = oldgam + (d[i + 1] - gamma);
                        p = if c != zero() { (gamma * gamma) / c } else { oldc * bb };
                    }
                    e[lu - 1] = s * p;
                    d[lu] = sigma + gamma;
                }
            }
        }
        if anorm > ssfmax {
            scale(lsv, lendsv, d, e, anorm / ssfmax);
        }
        if anorm < ssfmin {
            scale(lsv, lendsv, d, e, anorm / ssfmin);
        }
    }
    let info = e[..n - 1].iter().filter(|&&x| x != zero()).count() as i64;
    for ii in 1..n {
        let l = ii - 1;
        let (mut m, mut p) = (l, d[l]);
        for (j, &x) in d.iter().enumerate().skip(ii) {
            if x < p {
                m = j;
                p = x;
            }
        }
        if m != l {
            d[m] = d[l];
            d[l] = p;
        }
    }
    info
}

/// Each problem's d and e copied to the host, run_sterf on them, and d, e and info (added to) written back.
fn host_sterf<R: Fp>(run: &Run, n: i64, pd: &[u64], pe: &[u64], pi: &[u64], info: &Ints) -> Result<(), Status> {
    let n = n as usize;
    for j in 0..pd.len() {
        let mut d = get::<R>(run, pd[j], n)?;
        let mut e = get::<R>(run, pe[j], n - 1)?;
        let base = get_int(run, info, pi[j])?;
        let inf = run_sterf(&mut d, &mut e);
        put(run, pd[j], &d)?;
        put(run, pe[j], &e)?;
        put_int(run, info, pi[j], base + inf)?;
    }
    Ok(())
}

/// sterf in hybrid mode: rocSOLVER's run_sterf on the host for each problem (info reset to 0 before).
pub fn sterf<T: Elem>(run: &Run, n: i64, d: Buf<Re<T>>, e: Buf<Re<T>>, info: Ints, batch: i64) -> Result<(), Status> {
    if n <= 1 || batch <= 0 {
        return Ok(());
    }
    record("sterf");
    let (pd, pe, pi) = (run.rptrs::<T>(&d, batch)?, run.rptrs::<T>(&e, batch)?, run.iptrs(&info, batch)?);
    if size_of::<Re<T>>() == 4 {
        host_sterf::<f32>(run, n, &pd, &pe, &pi, &info)
    } else {
        host_sterf::<f64>(run, n, &pd, &pe, &pi, &info)
    }
}

/// The device side of a host iteration: its rotations applied with lasr.
struct Rot<'a> {
    run: &'a Run,
    p: &'static str,
    /// Device reals for the rotations, and their size.
    w: u64,
    rsz: usize,
}

impl Rot<'_> {
    /// lasr (variable pivot) with the cosines at w[c..] and sines at w[s..] on the m x n A at `a`: its columns
    /// (left) or rows (right).
    fn lasr(&self, left: bool, fwd: bool, m: i64, n: i64, c: usize, s: usize, a: u64, lda: i64) -> Result<(), Status> {
        if m <= 0 || n <= 0 {
            return Ok(());
        }
        let (cb, sb) = (one_buf::<u8>(self.w + (c * self.rsz) as u64), one_buf::<u8>(self.w + (s * self.rsz) as u64));
        let ab = one_buf::<u8>(a);
        let (l, f) = (left as i32, fwd as i32);
        self.run.launch(&HOUSE, "lasr", self.p, 1, &args![l, 0i32, f, m, n, cb, sb, ab, lda, 1i64])?;
        self.run.sync()
    }
}

/// rocSOLVER's run_steqr_hybrid for one problem: the QL / QR iteration of (d, e) on the host, each step's rotations
/// copied to the device and applied to C's columns there, then the eigenvalues sorted ascending with C's columns
/// swapped alike on the device; the number of e that did not converge.
fn run_steqr<R: Fp>(rot: &Rot, d: &mut [R], e: &mut [R], c: u64, ldc: i64, elem: usize) -> Result<i64, Status> {
    let n = d.len();
    let ni = n as i64;
    let max_iters = 30 * n;
    let eps = R::EPS;
    let (ssfmin, ssfmax) = ssf::<R>();
    let mut work = vec![R::default(); 2 * n];
    let col = |j: usize| c + (j as i64 * ldc) as u64 * elem as u64;
    let (mut l1, mut iters) = (0usize, 0usize);
    let two = R::c(2.0);
    while l1 < n && iters < max_iters {
        if l1 > 0 {
            e[l1 - 1] = zero();
        }
        let mut m = l1;
        while m + 1 < n {
            if e[m].abs() <= d[m].abs().sqrt() * d[m + 1].abs().sqrt() * eps {
                e[m] = zero();
                break;
            }
            m += 1;
        }
        let (lsv, lendsv) = (l1, m);
        let (mut l, mut lend) = (l1 as isize, m as isize);
        l1 = m + 1;
        if d[lend as usize].abs() < d[l as usize].abs() {
            lend = lsv as isize;
            l = lendsv as isize;
        }
        let anorm = find_max(lsv, lendsv, d, e);
        if lend == l {
            continue;
        }
        if anorm == zero() {
            continue;
        } else if anorm > ssfmax {
            scale(lsv, lendsv, d, e, ssfmax / anorm);
        } else if anorm < ssfmin {
            scale(lsv, lendsv, d, e, ssfmin / anorm);
        }
        if lend >= l {
            // QL iteration
            while l <= lend && iters < max_iters {
                let mut m = l;
                while m < lend {
                    let mu = m as usize;
                    if (e[mu] * e[mu]).abs() <= eps * eps * (d[mu] * d[mu + 1]).abs() {
                        break;
                    }
                    m += 1;
                }
                let start = l as usize;
                let (lu, mu) = (l as usize, m as usize);
                if m < lend {
                    e[mu] = zero();
                }
                let mut p = d[lu];
                if m == l {
                    l += 1;
                } else if m == l + 1 {
                    let (rt1, rt2, cs, sn) = laev2(d[lu], e[lu], d[lu + 1]);
                    work[lu] = cs;
                    work[n - 1 + lu] = sn;
                    d[lu] = rt1;
                    d[lu + 1] = rt2;
                    e[lu] = zero();
                    l += 2;
                } else {
                    iters += 1;
                    let mut g = (d[lu + 1] - p) / (two * e[lu]);
                    let r = (one::<R>() + g * g).sqrt().abs();
                    let r = if g >= zero() { r } else { -r };
                    g = d[mu] - p + (e[lu] / (g + r));
                    let (mut cc, mut s) = (one::<R>(), one::<R>());
                    p = zero();
                    for i in (lu..mu).rev() {
                        let f = s * e[i];
                        let b = cc * e[i];
                        let (c2, s2, r) = lartg_steqr(g, f);
                        cc = c2;
                        s = -s2;
                        if i != mu - 1 {
                            e[i + 1] = r;
                        }
                        g = d[i + 1] - p;
                        let r = (d[i] - g) * s + two * cc * b;
                        p = s * r;
                        d[i + 1] = g + p;
                        g = cc * r - b;
                        work[i] = cc;
                        work[n - 1 + i] = -s;
                    }
                    d[lu] = d[lu] - p;
                    e[lu] = g;
                }
                if mu != start {
                    put(rot.run, rot.w, &work)?;
                    let cols = (mu - start + 1) as i64;
                    rot.lasr(false, false, ni, cols, start, n - 1 + start, col(start), ldc)?;
                }
            }
        } else {
            // QR iteration
            while l >= lend && iters < max_iters {
                let mut m = l;
                while m > lend {
                    let mu = m as usize;
                    if (e[mu - 1] * e[mu - 1]).abs() <= eps * eps * (d[mu] * d[mu - 1]).abs() {
                        break;
                    }
                    m -= 1;
                }
                let start = l as usize;
                let (lu, mu) = (l as usize, m as usize);
                if m > lend {
                    e[mu - 1] = zero();
                }
                let mut p = d[lu];
                if m == l {
                    l -= 1;
                } else if m == l - 1 {
                    let (rt1, rt2, cs, sn) = laev2(d[lu - 1], e[lu - 1], d[lu]);
                    work[mu] = cs;
                    work[n - 1 + mu] = sn;
                    d[lu - 1] = rt1;
                    d[lu] = rt2;
                    e[lu - 1] = zero();
                    l -= 2;
                } else {
                    iters += 1;
                    let mut g = (d[lu - 1] - p) / (two * e[lu - 1]);
                    let r = (one::<R>() + g * g).sqrt().abs();
                    let r = if g >= zero() { r } else { -r };
                    g = d[mu] - p + (e[lu - 1] / (g + r));
                    let (mut cc, mut s) = (one::<R>(), one::<R>());
                    p = zero();
                    for i in mu..lu {
                        let f = s * e[i];
                        let b = cc * e[i];
                        let (c2, s2, r) = lartg_steqr(g, f);
                        cc = c2;
                        s = -s2;
                        if i != mu {
                            e[i - 1] = r;
                        }
                        g = d[i] - p;
                        let r = (d[i + 1] - g) * s + two * cc * b;
                        p = s * r;
                        d[i] = g + p;
                        g = cc * r - b;
                        work[i] = cc;
                        work[n - 1 + i] = s;
                    }
                    d[lu] = d[lu] - p;
                    e[lu - 1] = g;
                }
                if mu != start {
                    put(rot.run, rot.w, &work)?;
                    let cols = (start - mu + 1) as i64;
                    rot.lasr(false, true, ni, cols, mu, n - 1 + mu, col(mu), ldc)?;
                }
            }
        }
        // Undone over the block scaled, as LAPACK's steqr does (rocSOLVER 7.2.4's run_steqr_hybrid starts at the
        // last iteration's start).
        if anorm > ssfmax {
            scale(lsv, lendsv, d, e, anorm / ssfmax);
        }
        if anorm < ssfmin {
            scale(lsv, lendsv, d, e, anorm / ssfmin);
        }
    }
    let info = e[..n - 1].iter().filter(|&&x| x != zero()).count() as i64;
    for ii in 1..n {
        let l = ii - 1;
        let (mut m, mut p) = (l, d[l]);
        for (j, &x) in d.iter().enumerate().skip(ii) {
            if x < p {
                m = j;
                p = x;
            }
        }
        if m != l {
            d[m] = d[l];
            d[l] = p;
            let (x, y) = (one_buf::<u8>(col(l)), one_buf::<u8>(col(m)));
            rot.run.launch(&UTIL, "swap", rot.p, 1, &args![ni, x, 1i64, y, 1i64, 1i64])?;
        }
    }
    Ok(info)
}

fn host_steqr<T: Elem, R: Fp>(
    run: &Run,
    n: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    w: u64,
    batch: i64,
) -> Result<(), Status> {
    let (pd, pe, pc, pi) =
        (run.rptrs::<T>(&d, batch)?, run.rptrs::<T>(&e, batch)?, run.ptrs(&c, batch)?, run.iptrs(&info, batch)?);
    let rot = Rot { run, p: T::P, w, rsz: size_of::<R>() };
    let nu = n as usize;
    for j in 0..batch as usize {
        let mut dv = get::<R>(run, pd[j], nu)?;
        let mut ev = get::<R>(run, pe[j], nu - 1)?;
        let base = get_int(run, &info, pi[j])?;
        let inf = run_steqr(&rot, &mut dv, &mut ev, pc[j], ldc, size_of::<T>())?;
        put(run, pd[j], &dv)?;
        put(run, pe[j], &ev)?;
        put_int(run, &info, pi[j], base + inf)?;
    }
    Ok(())
}

/// steqr with vectors in hybrid mode: rocSOLVER's run_steqr_hybrid (C already Q or the identity). `w`: device
/// workspace of 2 n reals.
pub fn steqr<T: Elem>(
    run: &Run,
    n: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    w: u64,
    batch: i64,
) -> Result<(), Status> {
    if n <= 1 || batch <= 0 {
        return Ok(());
    }
    record("steqr");
    if size_of::<Re<T>>() == 4 {
        host_steqr::<T, f32>(run, n, d, e, c, ldc, info, w, batch)
    } else {
        host_steqr::<T, f64>(run, n, d, e, c, ldc, info, w, batch)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// bdsqr: LAPACK 3.10's dbdsqr as rocSOLVER's bdsqr_single_template runs it.

fn fsign<R: Fp>(a: R, b: R) -> R {
    if b >= zero() { a.abs() } else { -a.abs() }
}

/// LAPACK 3.10's dlartg (rocSOLVER's host call_lartg): [c s; -s c] [f; g] = [r; 0].
fn lartg<R: Fp>(f: R, g: R) -> (R, R, R) {
    if g == zero() {
        (one(), zero(), f)
    } else if f == zero() {
        (zero(), fsign(one(), g), g.abs())
    } else {
        let d = (f * f + g * g).sqrt();
        let c = f.abs() / d;
        let r = fsign(d, f);
        (c, g / r, r)
    }
}

/// LAPACK's dlas2: (ssmin, ssmax) of [f g; 0 h].
fn las2<R: Fp>(f: R, g: R, h: R) -> (R, R) {
    let (fa, ga, ha) = (f.abs(), g.abs(), h.abs());
    let (fhmn, fhmx) = (fa.min(ha), fa.max(ha));
    let o = one::<R>();
    if fhmn == zero() {
        if fhmx == zero() {
            (zero(), ga)
        } else {
            let a = fhmx.min(ga) / fhmx.max(ga);
            (zero(), fhmx.max(ga) * (o + a * a).sqrt())
        }
    } else if ga < fhmx {
        let as_ = o + fhmn / fhmx;
        let at = (fhmx - fhmn) / fhmx;
        let au = (ga / fhmx) * (ga / fhmx);
        let c = R::c(2.0) / ((as_ * as_ + au).sqrt() + (at * at + au).sqrt());
        (fhmn * c, fhmx / c)
    } else {
        let au = fhmx / ga;
        if au == zero() {
            ((fhmn * fhmx) / ga, ga)
        } else {
            let as_ = o + fhmn / fhmx;
            let at = (fhmx - fhmn) / fhmx;
            let c = o / ((o + (as_ * au) * (as_ * au)).sqrt() + (o + (at * au) * (at * au)).sqrt());
            let s = (fhmn * c) * au;
            (s + s, ga / (c + c))
        }
    }
}

/// LAPACK's dlasv2: (ssmin, ssmax, snr, csr, snl, csl) of [f g; 0 h].
fn lasv2<R: Fp>(f: R, g: R, h: R) -> (R, R, R, R, R, R) {
    let o = one::<R>();
    let (mut ft, mut fa, mut ht, mut ha) = (f, f.abs(), h, h.abs());
    let mut pmax = 1;
    let swap = ha > fa;
    if swap {
        pmax = 3;
        std::mem::swap(&mut ft, &mut ht);
        std::mem::swap(&mut fa, &mut ha);
    }
    let (gt, ga) = (g, g.abs());
    let (mut ssmin, mut ssmax, mut clt, mut crt, mut slt, mut srt) = (zero(), zero(), o, o, zero(), zero());
    if ga == zero() {
        ssmin = ha;
        ssmax = fa;
    } else {
        let mut gasmal = true;
        if ga > fa {
            pmax = 2;
            if fa / ga < R::EPS {
                gasmal = false;
                ssmax = ga;
                ssmin = if ha > o { fa / (ga / ha) } else { (fa / ga) * ha };
                clt = o;
                slt = ht / gt;
                srt = o;
                crt = ft / gt;
            }
        }
        if gasmal {
            let d = fa - ha;
            let mut l = if d == fa { o } else { d / fa };
            let m = gt / ft;
            let mut t = R::c(2.0) - l;
            let mm = m * m;
            let tt = t * t;
            let s = (tt + mm).sqrt();
            let r = if l == zero() { m.abs() } else { (l * l + mm).sqrt() };
            let a = R::c(0.5) * (s + r);
            ssmin = ha / a;
            ssmax = fa * a;
            if mm == zero() {
                t = if l == zero() { fsign(R::c(2.0), ft) * fsign(o, gt) } else { gt / fsign(d, ft) + m / t };
            } else {
                t = (m / (s + t) + m / (r + l)) * (o + a);
            }
            l = (t * t + R::c(4.0)).sqrt();
            crt = R::c(2.0) / l;
            srt = t / l;
            clt = (crt + srt * m) / a;
            slt = (ht / ft) * srt / a;
        }
    }
    let (csl, snl, csr, snr) = if swap { (srt, crt, slt, clt) } else { (clt, slt, crt, srt) };
    let tsign = match pmax {
        1 => fsign(o, csr) * fsign(o, csl) * fsign(o, f),
        2 => fsign(o, snr) * fsign(o, csl) * fsign(o, g),
        _ => fsign(o, snr) * fsign(o, snl) * fsign(o, h),
    };
    ssmax = fsign(ssmax, tsign);
    ssmin = fsign(ssmin, tsign * fsign(o, f) * fsign(o, h));
    (ssmin, ssmax, snr, csr, snl, csl)
}

/// Where a host bdsqr's vectors live on the device: V^H (n x nv), U (nu x n), C (n x nc).
struct Vecs {
    v: u64,
    ldv: i64,
    nv: i64,
    u: u64,
    ldu: i64,
    nu: i64,
    c: u64,
    ldc: i64,
    nc: i64,
    elem: usize,
}

impl Vecs {
    fn row(&self, base: u64, i: usize) -> u64 {
        base + (i * self.elem) as u64
    }
    fn col(&self, base: u64, ld: i64, j: usize) -> u64 {
        base + (j as i64 * ld) as u64 * self.elem as u64
    }
}

/// dbdsqr (relative accuracy) on the host for one problem (d and e indexed from 1 as in LAPACK through `d!` and
/// `e!`), the rotations applied on the device; returns info (0, or the number of e not converged).
fn run_bdsqr<R: Fp>(rot: &Rot, x: &Vecs, lower: bool, d: &mut [R], e: &mut [R]) -> Result<i64, Status> {
    let n = d.len();
    if n == 0 {
        return Ok(0);
    }
    let rotate = x.nv > 0 || x.nu > 0 || x.nc > 0;
    let (eps, unfl) = (R::EPS, R::SFMIN);
    let o = one::<R>();
    let nm1 = n - 1;
    let (nm12, nm13) = (2 * nm1, 3 * nm1);
    // work is 1-based in dbdsqr: work[k - 1] is work(k)
    let mut work = vec![zero::<R>(); 4 * n];
    macro_rules! d {
        ($i:expr) => {
            d[$i - 1]
        };
    }
    macro_rules! e {
        ($i:expr) => {
            e[$i - 1]
        };
    }
    // lasr of the rotations at work(c..), work(s..) (1-based) on V's rows / U's columns / C's rows ll.. (len)
    let apply = |work: &[R], fwd: bool, ll: usize, len: usize, cv: usize, cu: usize| -> Result<(), Status> {
        put(rot.run, rot.w, work)?;
        let len = len as i64;
        if x.nv > 0 {
            rot.lasr(true, fwd, len, x.nv, cv - 1, cv - 1 + nm1, x.row(x.v, ll - 1), x.ldv)?;
        }
        if x.nu > 0 {
            rot.lasr(false, fwd, x.nu, len, cu - 1, cu - 1 + nm1, x.col(x.u, x.ldu, ll - 1), x.ldu)?;
        }
        if x.nc > 0 {
            rot.lasr(true, fwd, len, x.nc, cu - 1, cu - 1 + nm1, x.row(x.c, ll - 1), x.ldc)?;
        }
        Ok(())
    };
    if n > 1 {
        if lower {
            for i in 1..n {
                let (cs, sn, r) = lartg(d!(i), e!(i));
                d!(i) = r;
                e!(i) = sn * d!(i + 1);
                d!(i + 1) = cs * d!(i + 1);
                work[i - 1] = cs;
                work[nm1 + i - 1] = sn;
            }
            if x.nu > 0 || x.nc > 0 {
                put(rot.run, rot.w, &work)?;
                let nn = n as i64;
                if x.nu > 0 {
                    rot.lasr(false, true, x.nu, nn, 0, nm1, x.u, x.ldu)?;
                }
                if x.nc > 0 {
                    rot.lasr(true, true, nn, x.nc, 0, nm1, x.c, x.ldc)?;
                }
            }
        }
        let tol = R::c(10.0).max(R::c(100.0).min(R::c(eps.f().powf(-0.125)))) * eps;
        let maxitr = 6usize;
        let mut sminoa = d!(1).abs();
        if sminoa != zero() {
            let mut mu = sminoa;
            for i in 2..=n {
                mu = d!(i).abs() * (mu / (mu + e!(i - 1).abs()));
                sminoa = sminoa.min(mu);
                if sminoa == zero() {
                    break;
                }
            }
        }
        sminoa = sminoa / R::c((n as f64).sqrt());
        let thresh = (tol * sminoa).max(((unfl * R::c(n as f64)) * R::c(n as f64)) * R::c(maxitr as f64));
        let maxitdivn = maxitr * n;
        let (mut iterdivn, mut iter) = (0usize, -1i64);
        let (mut oldll, mut oldm) = (-1i64, -1i64);
        let mut m = n;
        let mut idir = 0;
        loop {
            // L60
            if m <= 1 {
                break;
            }
            if iter >= n as i64 {
                iter -= n as i64;
                iterdivn += 1;
                if iterdivn >= maxitdivn {
                    // L200: no convergence
                    return Ok(e[..n - 1].iter().filter(|&&v| v != zero()).count() as i64);
                }
            }
            let mut smax = d!(m).abs();
            let mut ll = 0usize;
            let mut split = false;
            for lll in 1..m {
                ll = m - lll;
                let (abss, abse) = (d!(ll).abs(), e!(ll).abs());
                if abse <= thresh {
                    split = true;
                    break;
                }
                smax = smax.max(abss.max(abse));
            }
            if split {
                e!(ll) = zero();
                if ll == m - 1 {
                    m -= 1;
                    continue;
                }
            } else {
                ll = 0;
            }
            ll += 1;
            if ll == m - 1 {
                let (sigmn, sigmx, sinr, cosr, sinl, cosl) = lasv2(d!(m - 1), e!(m - 1), d!(m));
                d!(m - 1) = sigmx;
                e!(m - 1) = zero();
                d!(m) = sigmn;
                if rotate {
                    // one rotation each: V's rows by (cosr, sinr), U's columns and C's rows by (cosl, sinl)
                    let mut w4 = vec![zero::<R>(); 4 * n];
                    w4[0] = cosr;
                    w4[nm1] = sinr;
                    w4[nm12] = cosl;
                    w4[nm13] = sinl;
                    apply(&w4, true, m - 1, 2, 1, nm12 + 1)?;
                }
                m -= 2;
                continue;
            }
            if ll as i64 > oldm || (m as i64) < oldll {
                idir = if d!(ll).abs() >= d!(m).abs() { 1 } else { 2 };
            }
            let mut sminl;
            let mut converged = false;
            if idir == 1 {
                if e!(m - 1).abs() <= tol.abs() * d!(m).abs() {
                    e!(m - 1) = zero();
                    continue;
                }
                let mut mu = d!(ll).abs();
                sminl = mu;
                for lll in ll..m {
                    if e!(lll).abs() <= tol * mu {
                        e!(lll) = zero();
                        converged = true;
                        break;
                    }
                    mu = d!(lll + 1).abs() * (mu / (mu + e!(lll).abs()));
                    sminl = sminl.min(mu);
                }
            } else {
                if e!(ll).abs() <= tol.abs() * d!(ll).abs() {
                    e!(ll) = zero();
                    continue;
                }
                let mut mu = d!(m).abs();
                sminl = mu;
                for lll in (ll..m).rev() {
                    if e!(lll).abs() <= tol * mu {
                        e!(lll) = zero();
                        converged = true;
                        break;
                    }
                    mu = d!(lll).abs() * (mu / (mu + e!(lll).abs()));
                    sminl = sminl.min(mu);
                }
            }
            if converged {
                continue;
            }
            oldll = ll as i64;
            oldm = m as i64;
            let mut shift;
            if R::c(n as f64) * tol * (sminl / smax) <= eps.max(R::c(0.01) * tol) {
                shift = zero();
            } else {
                let sll;
                if idir == 1 {
                    sll = d!(ll).abs();
                    shift = las2(d!(m - 1), e!(m - 1), d!(m)).0;
                } else {
                    sll = d!(m).abs();
                    shift = las2(d!(ll), e!(ll), d!(ll + 1)).0;
                }
                if sll > zero() && (shift / sll) * (shift / sll) < eps {
                    shift = zero();
                }
            }
            iter += (m - ll) as i64;
            let len = m - ll + 1;
            if shift == zero() {
                let (mut cs, mut oldcs, mut oldsn) = (o, o, zero::<R>());
                if idir == 1 {
                    for i in ll..m {
                        let (c1, sn, r) = lartg(d!(i) * cs, e!(i));
                        cs = c1;
                        if i > ll {
                            e!(i - 1) = oldsn * r;
                        }
                        let (c2, s2, r2) = lartg(oldcs * r, d!(i + 1) * sn);
                        oldcs = c2;
                        oldsn = s2;
                        d!(i) = r2;
                        let k = i - ll;
                        work[k] = cs;
                        work[k + nm1] = sn;
                        work[k + nm12] = oldcs;
                        work[k + nm13] = oldsn;
                    }
                    let h = d!(m) * cs;
                    d!(m) = h * oldcs;
                    e!(m - 1) = h * oldsn;
                    if rotate {
                        apply(&work, true, ll, len, 1, nm12 + 1)?;
                    }
                    if e!(m - 1).abs() <= thresh {
                        e!(m - 1) = zero();
                    }
                } else {
                    for i in (ll + 1..=m).rev() {
                        let (c1, sn, r) = lartg(d!(i) * cs, e!(i - 1));
                        cs = c1;
                        if i < m {
                            e!(i) = oldsn * r;
                        }
                        let (c2, s2, r2) = lartg(oldcs * r, d!(i - 1) * sn);
                        oldcs = c2;
                        oldsn = s2;
                        d!(i) = r2;
                        let k = i - ll - 1;
                        work[k] = cs;
                        work[k + nm1] = -sn;
                        work[k + nm12] = oldcs;
                        work[k + nm13] = -oldsn;
                    }
                    let h = d!(ll) * cs;
                    d!(ll) = h * oldcs;
                    e!(ll) = h * oldsn;
                    if rotate {
                        apply(&work, false, ll, len, nm12 + 1, 1)?;
                    }
                    if e!(ll).abs() <= thresh {
                        e!(ll) = zero();
                    }
                }
            } else if idir == 1 {
                let mut f = (d!(ll).abs() - shift) * (fsign(o, d!(ll)) + shift / d!(ll));
                let mut g = e!(ll);
                for i in ll..m {
                    let (cosr, sinr, r) = lartg(f, g);
                    if i > ll {
                        e!(i - 1) = r;
                    }
                    f = cosr * d!(i) + sinr * e!(i);
                    e!(i) = cosr * e!(i) - sinr * d!(i);
                    g = sinr * d!(i + 1);
                    d!(i + 1) = cosr * d!(i + 1);
                    let (cosl, sinl, r) = lartg(f, g);
                    d!(i) = r;
                    f = cosl * e!(i) + sinl * d!(i + 1);
                    d!(i + 1) = cosl * d!(i + 1) - sinl * e!(i);
                    if i < m - 1 {
                        g = sinl * e!(i + 1);
                        e!(i + 1) = cosl * e!(i + 1);
                    }
                    let k = i - ll;
                    work[k] = cosr;
                    work[k + nm1] = sinr;
                    work[k + nm12] = cosl;
                    work[k + nm13] = sinl;
                }
                e!(m - 1) = f;
                if rotate {
                    apply(&work, true, ll, len, 1, nm12 + 1)?;
                }
                if e!(m - 1).abs() <= thresh {
                    e!(m - 1) = zero();
                }
            } else {
                let mut f = (d!(m).abs() - shift) * (fsign(o, d!(m)) + shift / d!(m));
                let mut g = e!(m - 1);
                for i in (ll + 1..=m).rev() {
                    let (cosr, sinr, r) = lartg(f, g);
                    if i < m {
                        e!(i) = r;
                    }
                    f = cosr * d!(i) + sinr * e!(i - 1);
                    e!(i - 1) = cosr * e!(i - 1) - sinr * d!(i);
                    g = sinr * d!(i - 1);
                    d!(i - 1) = cosr * d!(i - 1);
                    let (cosl, sinl, r) = lartg(f, g);
                    d!(i) = r;
                    f = cosl * e!(i - 1) + sinl * d!(i - 1);
                    d!(i - 1) = cosl * d!(i - 1) - sinl * e!(i - 1);
                    if i > ll + 1 {
                        g = sinl * e!(i - 2);
                        e!(i - 2) = cosl * e!(i - 2);
                    }
                    let k = i - ll - 1;
                    work[k] = cosr;
                    work[k + nm1] = -sinr;
                    work[k + nm12] = cosl;
                    work[k + nm13] = -sinl;
                }
                e!(ll) = f;
                if e!(ll).abs() <= thresh {
                    e!(ll) = zero();
                }
                if rotate {
                    apply(&work, false, ll, len, nm12 + 1, 1)?;
                }
            }
        }
    }
    // L160: all converged; the signs are made positive by bdsqr_fin on the device (rocSOLVER scales V^H's rows by
    // -1 on the device here)
    Ok(0)
}

fn host_bdsqr<T: Elem, R: Fp>(
    run: &Run,
    lower: bool,
    n: i64,
    pd: &[u64],
    pe: &[u64],
    vecs: &[Vecs],
    pi: &[u64],
    info: &Ints,
    w: u64,
) -> Result<Vec<bool>, Status> {
    let rot = Rot { run, p: T::P, w, rsz: size_of::<R>() };
    let nu = n as usize;
    let mut done = vec![];
    for j in 0..pd.len() {
        let mut d = get::<R>(run, pd[j], nu)?;
        let mut e = get::<R>(run, pe[j], nu - 1)?;
        // rocSOLVER's bdsqr_init (on the device there): a NaN or an infinity makes every d and e NaN, info n
        if d.iter().chain(e.iter()).any(|v| !v.finite()) {
            let nan = R::c(f64::NAN);
            put(run, pd[j], &vec![nan; nu])?;
            put(run, pe[j], &vec![nan; nu - 1])?;
            put_int(run, info, pi[j], n)?;
            done.push(false);
            continue;
        }
        let inf = run_bdsqr(&rot, &vecs[j], lower, &mut d, &mut e)?;
        if inf == 0 {
            e.iter_mut().for_each(|v| *v = zero());
        }
        put(run, pd[j], &d)?;
        put(run, pe[j], &e)?;
        put_int(run, info, pi[j], inf)?;
        done.push(true);
    }
    Ok(done)
}

/// bdsqr in hybrid mode: rocSOLVER's bdsqr_host_batch_template (dbdsqr on the host, the rotations applied on the
/// device), then its bdsqr_finalize on the device. `w`: device workspace of 4 n reals.
pub fn bdsqr<T: Elem>(
    run: &mut Run,
    upper: bool,
    n: i64,
    nv: i64,
    nu: i64,
    nc: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    v: Buf<T>,
    ldv: i64,
    u: Buf<T>,
    ldu: i64,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    w: u64,
    batch: i64,
) -> Result<(), Status> {
    if n == 0 || batch <= 0 {
        return Ok(());
    }
    record("bdsqr");
    let (pd, pe, pi) = (run.rptrs::<T>(&d, batch)?, run.rptrs::<T>(&e, batch)?, run.iptrs(&info, batch)?);
    let pv = if nv > 0 { run.ptrs(&v, batch)? } else { vec![0; batch as usize] };
    let pu = if nu > 0 { run.ptrs(&u, batch)? } else { vec![0; batch as usize] };
    let pc = if nc > 0 { run.ptrs(&c, batch)? } else { vec![0; batch as usize] };
    let elem = size_of::<T>();
    let vecs: Vec<Vecs> =
        (0..batch as usize).map(|j| Vecs { v: pv[j], ldv, nv, u: pu[j], ldu, nu, c: pc[j], ldc, nc, elem }).collect();
    let done = if size_of::<Re<T>>() == 4 {
        host_bdsqr::<T, f32>(run, !upper, n, &pd, &pe, &vecs, &pi, &info, w)?
    } else {
        host_bdsqr::<T, f64>(run, !upper, n, &pd, &pe, &vecs, &pi, &info, w)?
    };
    for (j, ok) in done.into_iter().enumerate() {
        if !ok {
            continue;
        }
        let (dj, ej) = (one_buf::<u8>(pd[j]), one_buf::<u8>(pe[j]));
        let (vj, uj, cj) = (one_buf::<u8>(pv[j]), one_buf::<u8>(pu[j]), one_buf::<u8>(pc[j]));
        let ij = Ints::ints(pi[j] as _, 0, info.wide != 0);
        run.launch(&EIG, "bdsqr_fin", T::P, 1, &args![n, nv, nu, nc, dj, ej, vj, ldv, uj, ldu, cj, ldc, ij, 1i64])?;
    }
    Ok(())
}
