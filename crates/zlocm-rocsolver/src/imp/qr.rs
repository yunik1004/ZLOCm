//! Householder routines: the QR, LQ, QL and RQ factorizations, their orthogonal / unitary factors (org*, ung*) and
//! products (orm*, unm*), least squares (gels), the reductions to bidiagonal (gebd2, gebrd, labrd) and
//! tridiagonal (sytd2, sytrd, latrd) form and of the generalized eigenproblem (sygs2, sygst), and the auxiliaries
//! on reflectors and rotations (larfg, larf, larft, larfb, lacgv, lasr).

use super::blk;
use super::common::*;
use crate::Ctx;
use crate::run::{HOUSE, Sizes, al};
use zlocm_rocsolver_sys::rocblas_handle;

/// A Householder factorization (kind 0 QR, 1 LQ, 2 QL, 3 RQ) of each problem; QR of large problems by cuSOLVER.
pub fn factor<T: Elem>(
    run: &mut Run,
    kind: i32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    batch: i64,
) -> Result<(), Status> {
    if m == 0 || n == 0 || batch == 0 {
        return Ok(());
    }
    if kind == 0 && m.min(n) > SMALL {
        if super::bat::batched(&a, batch) || super::bat::batched(&tau, batch) {
            return super::bat::geqrf(run, m, n, a, lda, tau, batch);
        }
        let inf = info32(run, 1);
        let (pa, pt) = (a.addr(0, size_of::<T>()), tau.addr(0, size_of::<T>()));
        return nvx::geqrf::<T>(run, m, n, pa, lda, pt, inf.addr(0, 4));
    }
    let w = run.work::<T>(m.max(n), batch);
    let _log = super::trace::gexq2::<T>(kind, m, n, a.off, lda, batch);
    run.launch(&HOUSE, "qrfac", T::P, batch, &args![kind, m, n, a, lda, tau, w, batch])
}

/// The workspace of `factor`.
pub fn factor_size<T>(sz: &mut Sizes, kind: i32, m: i64, n: i64, batch: i64) {
    if kind == 0 && m.min(n) > SMALL {
        let mut b = Sizes::default();
        super::bat::geqrf_size::<T>(&mut b, m, n, batch);
        sz.add(b.0.max(al(4)));
    } else {
        sz.work::<T>(m.max(n), batch);
    }
}

fn qrf<T: Elem>(
    handle: rocblas_handle,
    kind: i32,
    blocked: bool,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    batch: i64,
) -> Status {
    crate::ck!(
        handle,
        true,
        m >= 0 && n >= 0 && lda >= m.max(1) && batch >= 0,
        (m * n == 0 || has(&a)) && (m.min(n) == 0 || has(&tau))
    );
    if blocked && kind != 0 {
        let (ws, tmp) = (blk::gexqf_ws(m, n), blk::gexqf_tmp(m, n));
        return blk::call::<T>(handle, batch, a.arr != 0, ws, tmp, |ex, w| blk::gexqf(ex, kind, m, n, a, lda, tau, w));
    }
    let mut sz = Sizes::default();
    factor_size::<T>(&mut sz, kind, m, n, batch);
    let mut run = crate::start!(handle, sz.0);
    st(factor(&mut run, kind, m, n, a, lda, tau, batch))
}

macro_rules! factorization {
    ($($name:ident = $kind:literal $blocked:literal),*) => {$(
        pub fn $name<T: Elem>(_: &Ctx, handle: rocblas_handle, m: i64, n: i64, a: Buf<T>, lda: i64, tau: Buf<T>,
                              batch: i64) -> Status {
            qrf(handle, $kind, $blocked, m, n, a, lda, tau, batch)
        }
    )*};
}
factorization!(
    geqrf = 0 true,
    geqr2 = 0 false,
    geqrf_ptr = 0 true,
    gelqf = 1 true,
    gelq2 = 1 false,
    geqlf = 2 true,
    geql2 = 2 false,
    gerqf = 3 true,
    gerq2 = 3 false
);

/// Q of a factorization (kind as `orgq`'s kernel: 0 QR, 1 LQ, 2 QL, 3/4 gebrd's Q/P^H, 5/6 sytrd's upper/lower)
/// into A.
fn orgq<T: Elem>(
    handle: rocblas_handle,
    kind: i32,
    blocked: bool,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
) -> Status {
    let sizes = m >= 0
        && n >= 0
        && k >= 0
        && lda >= m.max(1)
        && match kind {
            0 | 2 => n <= m && k <= n,
            1 => m <= n && k <= m,
            3 => n <= m && n >= m.min(k),
            4 => m <= n && m >= n.min(k),
            _ => true,
        };
    let nt = if kind >= 5 { n - 1 } else { k };
    crate::ck!(handle, true, sizes, (m * n == 0 || has(&a)) && (nt <= 0 || has(&tau)));
    if blocked {
        let (ws, tmp) = (blk::org_ws(m, n) + blk::shift_ws(m.min(n)), blk::org_tmp(m, n));
        return blk::call::<T>(handle, 1, false, ws, tmp, |ex, w| match kind {
            0..=2 => blk::orgxx(ex, kind, m, n, k, a, lda, tau, w),
            3 | 4 => blk::orgbr(ex, kind == 3, m, n, k, a, lda, tau, w),
            _ => blk::orgtr(ex, kind == 5, n, a, lda, tau, w),
        });
    }
    let mut sz = Sizes::default();
    sz.work::<T>(m.max(n), 1);
    let mut run = crate::start!(handle, sz.0);
    if m == 0 || n == 0 {
        return st(Ok(()));
    }
    let w = run.work::<T>(m.max(n), 1);
    let _log = super::trace::org2::<T>(kind, m, n, k, a.off, lda, 1);
    st(run.launch(&HOUSE, "orgq", T::P, 1, &args![kind, m, n, k, a, lda, tau, w, 1i64]))
}

macro_rules! generate {
    ($($name:ident = $kind:literal $blocked:literal),*) => {$(
        pub fn $name<T: Elem>(_: &Ctx, handle: rocblas_handle, m: i64, n: i64, k: i64, a: Buf<T>, lda: i64,
                              tau: Buf<T>, _batch: i64) -> Status {
            orgq(handle, $kind, $blocked, m, n, k, a, lda, tau)
        }
    )*};
}
generate!(org2r = 0 false, orgqr = 0 true, orgl2 = 1 false, orglq = 1 true, org2l = 2 false, orgql = 2 true);
pub use {org2l as ung2l, org2r as ung2r, orgl2 as ungl2, orglq as unglq, orgql as ungql, orgqr as ungqr};

pub fn orgbr<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    storev: u32,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    _batch: i64,
) -> Status {
    match storev {
        181 => orgq(handle, 3, true, m, n, k, a, lda, tau),
        182 => orgq(handle, 4, true, m, n, k, a, lda, tau),
        _ => {
            crate::ck!(handle, false, true, true);
            rocblas_status_invalid_value
        }
    }
}
pub use orgbr as ungbr;

pub fn orgtr<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    _batch: i64,
) -> Status {
    match upper(uplo) {
        Some(u) => orgq(handle, if u { 5 } else { 6 }, true, n, n, (n - 1).max(0), a, lda, tau),
        None => {
            crate::ck!(handle, false, true, true);
            rocblas_status_invalid_value
        }
    }
}
pub use orgtr as ungtr;

/// C := op(Q) C or C op(Q) (kind as `ormq`'s kernel).
fn ormq<T: Elem>(
    handle: rocblas_handle,
    kind: i32,
    blocked: bool,
    side: u32,
    op: u32,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    c: Buf<T>,
    ldc: i64,
) -> Status {
    let lf = left(side);
    let tr = trans::<T>(op);
    let values = lf.is_some() && tr.is_some() && (if T::COMPLEX { op != 112 } else { op != 113 });
    let nq = if lf.unwrap_or(true) { m } else { n };
    let sizes = m >= 0
        && n >= 0
        && k >= 0
        && ldc >= m.max(1)
        && match kind {
            0 | 2 => k <= nq && lda >= nq.max(1),
            1 => k <= nq && lda >= k.max(1),
            3 => lda >= nq.max(1),
            4 => lda >= nq.min(k).max(1),
            _ => lda >= nq.max(1),
        };
    let nt = match kind {
        3 | 4 => nq.min(k),
        5 | 6 => nq - 1,
        _ => k,
    };
    crate::ck!(handle, values, sizes, (nt <= 0 || (has(&a) && has(&tau))) && (m * n == 0 || has(&c)));
    let (lf, tr) = (lf.unwrap_or(true), tr.unwrap_or(78) as u8);
    if blocked {
        let (ws, tmp) = (blk::orm_ws(m, n), blk::orm_tmp(m, n));
        return blk::call::<T>(handle, 1, false, ws, tmp, |ex, w| match kind {
            0..=2 => blk::ormxx(ex, kind, lf, tr, m, n, k, a, lda, tau, c, ldc, w),
            3 | 4 => blk::ormbr(ex, kind == 3, lf, tr, m, n, k, a, lda, tau, c, ldc, w),
            _ => blk::ormtr(ex, lf, kind == 5, tr, m, n, a, lda, tau, c, ldc, w),
        });
    }
    let mut sz = Sizes::default();
    sz.work::<T>(m.max(n), 1);
    let mut run = crate::start!(handle, sz.0);
    if m == 0 || n == 0 {
        return st(Ok(()));
    }
    let w = run.work::<T>(m.max(n), 1);
    let (l, t) = (lf as i32, tr as i32);
    let _log = super::trace::orm2::<T>(kind, lf, tr, m, n, k, a.off, lda, c.off, ldc, 1);
    st(run.launch(&HOUSE, "ormq", T::P, 1, &args![kind, l, t, m, n, k, a, lda, tau, c, ldc, w, 1i64]))
}

macro_rules! multiply {
    ($($name:ident = $kind:literal $blocked:literal),*) => {$(
        pub fn $name<T: Elem>(_: &Ctx, handle: rocblas_handle, side: u32, op: u32, m: i64, n: i64, k: i64,
                              a: Buf<T>, lda: i64, tau: Buf<T>, c: Buf<T>, ldc: i64, _batch: i64) -> Status {
            ormq(handle, $kind, $blocked, side, op, m, n, k, a, lda, tau, c, ldc)
        }
    )*};
}
multiply!(orm2r = 0 false, ormqr = 0 true, orml2 = 1 false, ormlq = 1 true, orm2l = 2 false, ormql = 2 true);
pub use {orm2l as unm2l, orm2r as unm2r, orml2 as unml2, ormlq as unmlq, ormql as unmql, ormqr as unmqr};

pub fn ormbr<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    storev: u32,
    side: u32,
    op: u32,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    c: Buf<T>,
    ldc: i64,
    _batch: i64,
) -> Status {
    match storev {
        181 => ormq(handle, 3, true, side, op, m, n, k, a, lda, tau, c, ldc),
        182 => ormq(handle, 4, true, side, op, m, n, k, a, lda, tau, c, ldc),
        _ => {
            crate::ck!(handle, false, true, true);
            rocblas_status_invalid_value
        }
    }
}
pub use ormbr as unmbr;

pub fn ormtr<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    side: u32,
    uplo: u32,
    op: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    c: Buf<T>,
    ldc: i64,
    _batch: i64,
) -> Status {
    match upper(uplo) {
        Some(u) => ormq(handle, if u { 5 } else { 6 }, true, side, op, m, n, 0, a, lda, tau, c, ldc),
        None => {
            crate::ck!(handle, false, true, true);
            rocblas_status_invalid_value
        }
    }
}
pub use ormtr as unmtr;

/// gels, in place (B) or out of place (B copied to X, solved there).
fn gels_<T: Elem>(
    handle: rocblas_handle,
    op: u32,
    m: i64,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    x: Option<(Buf<T>, i64)>,
    info: Ints,
    batch: i64,
) -> Status {
    let tr = trans::<T>(op);
    let values = tr.is_some() && (if T::COMPLEX { op != 112 } else { op != 113 });
    let rows = if op == 111 { m } else { n };
    let ldx = x.map_or(m.max(n).max(1), |x| x.1);
    crate::ck!(
        handle,
        values,
        m >= 0
            && n >= 0
            && nrhs >= 0
            && lda >= m.max(1)
            && batch >= 0
            && (if x.is_some() { ldb >= rows.max(1) } else { ldb >= m.max(n).max(1) })
            && ldx >= m.max(n).max(1),
        (m * n == 0 || has(&a))
            && (m.max(n) * nrhs == 0 || has(&b))
            && (batch == 0 || has(&info))
            && x.is_none_or(|x| m.max(n) * nrhs == 0 || has(&x.0))
    );
    let mut sz = Sizes::default();
    // the reflectors' products' row of nrhs, then tau
    let wlen = m.max(n).max(nrhs) + m.min(n);
    sz.work::<T>(wlen, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if batch == 0 {
            return Ok(());
        }
        let (b, ldb) = match x {
            Some((x, ldx)) => {
                lacpy(&run, rows, nrhs, b, ldb, x, ldx, 0, Ints::null(), batch)?;
                (x, ldx)
            }
            None => (b, ldb),
        };
        if m == 0 || n == 0 {
            // as LAPACK: the max(m, n) x nrhs solution of an empty system is 0
            for c in 0..nrhs {
                zero_fill(&run, b.at(c * ldb), m.max(n), false, batch)?;
            }
            return Ok(());
        }
        let w = run.work::<T>(wlen, batch);
        let t = tr.unwrap_or(78);
        run.launch(&UTIL, "gels", T::P, batch, &args![t, m, n, nrhs, a, lda, b, ldb, info, w, batch])
    })())
}

pub fn gels<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    op: u32,
    m: i64,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    info: Ints,
    batch: i64,
) -> Status {
    gels_(handle, op, m, n, nrhs, a, lda, b, ldb, None, info, batch)
}

pub fn gels_outofplace<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    op: u32,
    m: i64,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    x: Buf<T>,
    ldx: i64,
    info: Ints,
    batch: i64,
) -> Status {
    gels_(handle, op, m, n, nrhs, a, lda, b, ldb, Some((x, ldx)), info, batch)
}

/// gebrd (`blocked`) or gebd2.
fn bidiag<T: Elem>(
    blocked: bool,
    handle: rocblas_handle,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    tauq: Buf<T>,
    taup: Buf<T>,
    batch: i64,
) -> Status {
    let k = m.min(n);
    crate::ck!(
        handle,
        true,
        m >= 0 && n >= 0 && lda >= m.max(1) && batch >= 0,
        (m * n == 0 || has(&a)) && (k == 0 || (has(&d) && has(&tauq) && has(&taup))) && (k <= 1 || has(&e))
    );
    if blocked {
        let ws = blk::gebrd_ws(m, n);
        let tmp = 0;
        return blk::call::<T>(handle, batch, a.arr != 0, ws, tmp, |ex, w| {
            blk::gebrd(ex, m, n, a, lda, d, e, tauq, taup, w)
        });
    }
    let mut sz = Sizes::default();
    sz.work::<T>(m.max(n), batch);
    let mut run = crate::start!(handle, sz.0);
    if k == 0 || batch == 0 {
        return st(Ok(()));
    }
    let w = run.work::<T>(m.max(n), batch);
    let _log = super::trace::gebd2::<T>(m, n, a.off, lda, batch);
    st(run.launch(&HOUSE, "gebd2", T::P, batch, &args![m, n, a, lda, d, e, tauq, taup, w, batch]))
}

macro_rules! bidiagonal {
    ($($name:ident = $blocked:literal),*) => {$(
        pub fn $name<T: Elem>(_: &Ctx, handle: rocblas_handle, m: i64, n: i64, a: Buf<T>, lda: i64, d: Buf<Re<T>>,
                              e: Buf<Re<T>>, tauq: Buf<T>, taup: Buf<T>, batch: i64) -> Status {
            bidiag($blocked, handle, m, n, a, lda, d, e, tauq, taup, batch)
        }
    )*};
}
bidiagonal!(gebrd = true, gebd2 = false);

/// sytrd / hetrd (`blocked`) or sytd2 / hetd2.
fn tridiag<T: Elem>(
    blocked: bool,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    tau: Buf<T>,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0 && lda >= n.max(1) && batch >= 0,
        n == 0 || (has(&a) && has(&d) && (n == 1 || (has(&e) && has(&tau))))
    );
    if blocked {
        let u = up.unwrap_or(true);
        return blk::call::<T>(handle, batch, a.arr != 0, blk::sytrd_ws(n), 0, |ex, w| {
            blk::sytrd(ex, u, n, a, lda, d, e, tau, w)
        });
    }
    let mut sz = Sizes::default();
    sz.work::<T>(2 * n, batch);
    let mut run = crate::start!(handle, sz.0);
    if n == 0 || batch == 0 {
        return st(Ok(()));
    }
    let w = run.work::<T>(2 * n, batch);
    let _log = super::trace::sytd2::<T>(up.unwrap_or(true), n, a.off, lda, batch);
    st(run.launch(&HOUSE, "sytd2", T::P, batch, &args![up.unwrap_or(true) as i32, n, a, lda, d, e, tau, w, batch]))
}

macro_rules! tridiagonal {
    ($($name:ident = $blocked:literal),*) => {$(
        pub fn $name<T: Elem>(_: &Ctx, handle: rocblas_handle, uplo: u32, n: i64, a: Buf<T>, lda: i64,
                              d: Buf<Re<T>>, e: Buf<Re<T>>, tau: Buf<T>, batch: i64) -> Status {
            tridiag($blocked, handle, uplo, n, a, lda, d, e, tau, batch)
        }
    )*};
}
tridiagonal!(sytrd = true, sytd2 = false);
pub use {sytd2 as hetd2, sytrd as hetrd};

/// rocblas_eform as LAPACK's itype (1 A x = l B x, 2 A B x = l x, 3 B A x = l x).
pub fn itype(eform: u32) -> Option<i32> {
    match eform {
        221 => Some(1),
        222 => Some(2),
        223 => Some(3),
        _ => None,
    }
}

/// sygst / hegst (`blocked`) or sygs2 / hegs2.
fn gst<T: Elem>(
    blocked: bool,
    handle: rocblas_handle,
    eform: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    batch: i64,
) -> Status {
    let (it, up) = (itype(eform), upper(uplo));
    crate::ck!(
        handle,
        it.is_some() && up.is_some(),
        n >= 0 && lda >= n.max(1) && ldb >= n.max(1) && batch >= 0,
        n == 0 || (has(&a) && has(&b))
    );
    let (it, up) = (it.unwrap_or(1), up.unwrap_or(true));
    if blocked {
        let (ws, tmp) = (blk::sygst_ws(n), blk::sygst_tmp(n));
        return blk::call::<T>(handle, batch, a.arr != 0, ws, tmp, |ex, w| {
            blk::sygst(ex, it, up, n, a, lda, b, ldb, w)
        });
    }
    let mut sz = Sizes::default();
    sz.work::<T>(n, batch);
    let mut run = crate::start!(handle, sz.0);
    let _log = super::trace::sygs2::<T>(it, up, n, a.off, lda, b.off, ldb, batch);
    st(sygs2_run(&mut run, it, up, n, a, lda, b, ldb, batch))
}

macro_rules! generalized {
    ($($name:ident = $blocked:literal),*) => {$(
        pub fn $name<T: Elem>(_: &Ctx, handle: rocblas_handle, eform: u32, uplo: u32, n: i64, a: Buf<T>, lda: i64,
                              b: Buf<T>, ldb: i64, batch: i64) -> Status {
            gst($blocked, handle, eform, uplo, n, a, lda, b, ldb, batch)
        }
    )*};
}
generalized!(sygst = true, sygs2 = false);
pub use {sygs2 as hegs2, sygst as hegst};

/// The reduction of the generalized eigenproblem to standard form with B's Cholesky factor.
pub fn sygs2_run<T: Elem>(
    run: &mut Run,
    it: i32,
    up: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    batch: i64,
) -> Result<(), Status> {
    if n == 0 || batch == 0 {
        return Ok(());
    }
    let w = run.work::<T>(n, batch);
    run.launch(&HOUSE, "sygs2", T::P, batch, &args![it, up as i32, n, a, lda, b, ldb, w, batch])
}

pub fn labrd<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    m: i64,
    n: i64,
    nb: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    tauq: Buf<T>,
    taup: Buf<T>,
    x: Buf<T>,
    ldx: i64,
    y: Buf<T>,
    ldy: i64,
    batch: i64,
) -> Status {
    crate::ck!(
        handle,
        true,
        m >= 0 && n >= 0 && nb >= 0 && nb <= m.min(n) && lda >= m.max(1) && ldx >= m.max(1) && ldy >= n.max(1),
        (m * n == 0 || has(&a))
            && (nb == 0 || (has(&d) && has(&e) && has(&tauq) && has(&taup)))
            && (m * nb == 0 || has(&x))
            && (n * nb == 0 || has(&y))
    );
    blk::call::<T>(handle, batch, a.arr != 0, 0, 0, |ex, _| {
        blk::labrd(ex, m, n, nb, a, lda, d, e, tauq, taup, x, ldx, y, ldy)
    })
}

pub fn latrd<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    e: Buf<Re<T>>,
    tau: Buf<T>,
    w: Buf<T>,
    ldw: i64,
    batch: i64,
) -> Status {
    latrd_form(handle, uplo, false, n, k, a, lda, e, tau, w, ldw, batch)
}

pub(crate) fn latrd_form<T: Elem>(
    handle: rocblas_handle,
    uplo: u32,
    full: bool,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    e: Buf<Re<T>>,
    tau: Buf<T>,
    w: Buf<T>,
    ldw: i64,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0 && k >= 0 && k <= n && lda >= n.max(1) && ldw >= n.max(1),
        n == 0 || (has(&a) && (k == 0 || (has(&e) && has(&tau) && has(&w))))
    );
    let u = up.unwrap_or(true);
    blk::call::<T>(handle, batch, a.arr != 0, 0, 0, |ex, _| blk::latrd(ex, u, full, n, k, a, lda, e, tau, w, ldw))
}

pub fn larfg<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    alpha: Buf<T>,
    x: Buf<T>,
    incx: i64,
    tau: Buf<T>,
    batch: i64,
) -> Status {
    crate::ck!(handle, true, n >= 0 && incx >= 1, n == 0 || (has(&alpha) && has(&tau) && (n == 1 || has(&x))));
    let run = crate::start!(handle, 0);
    if n == 0 {
        return st(Ok(()));
    }
    st(run.launch(&HOUSE, "larfg", T::P, batch, &args![n, alpha, x, incx, tau, batch]))
}

pub fn larf<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    side: u32,
    m: i64,
    n: i64,
    x: Buf<T>,
    incx: i64,
    tau: Buf<T>,
    a: Buf<T>,
    lda: i64,
    batch: i64,
) -> Status {
    let lf = left(side);
    crate::ck!(
        handle,
        lf.is_some(),
        m >= 0 && n >= 0 && incx != 0 && lda >= m.max(1),
        m * n == 0 || (has(&x) && has(&tau) && has(&a))
    );
    let lf = lf.unwrap_or(true);
    let wn = if lf { n } else { m };
    let mut sz = Sizes::default();
    sz.work::<T>(wn, batch);
    let mut run = crate::start!(handle, sz.0);
    if m == 0 || n == 0 {
        return st(Ok(()));
    }
    let w = run.work::<T>(wn, batch);
    st(run.launch(&HOUSE, "larf", T::P, batch, &args![lf as i32, m, n, x, incx, tau, a, lda, w, batch]))
}

pub fn larft<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    direct: u32,
    storev: u32,
    n: i64,
    k: i64,
    v: Buf<T>,
    ldv: i64,
    tau: Buf<T>,
    t: Buf<T>,
    ldt: i64,
    batch: i64,
) -> Status {
    let values = (direct == 171 || direct == 172) && (storev == 181 || storev == 182);
    let colwise = storev == 181;
    crate::ck!(
        handle,
        values,
        n >= 0 && k >= 1 && ldt >= k && (if colwise { ldv >= n.max(1) } else { ldv >= k }),
        n == 0 || (has(&v) && has(&tau) && has(&t))
    );
    let fwd = direct == 171;
    blk::call::<T>(handle, batch, v.arr != 0, blk::larft_ws(k), 0, |ex, ws| {
        blk::larft(ex, fwd, colwise, n, k, v, ldv, tau, t, ldt, ws)
    })
}

pub fn larfb<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    side: u32,
    op: u32,
    direct: u32,
    storev: u32,
    m: i64,
    n: i64,
    k: i64,
    v: Buf<T>,
    ldv: i64,
    t: Buf<T>,
    ldt: i64,
    a: Buf<T>,
    lda: i64,
    batch: i64,
) -> Status {
    let lf = left(side);
    let tr = trans::<T>(op);
    let values = lf.is_some()
        && tr.is_some()
        && (!T::COMPLEX || op != 112)
        && (direct == 171 || direct == 172)
        && (storev == 181 || storev == 182);
    let colwise = storev == 181;
    let nq = if lf.unwrap_or(true) { m } else { n };
    crate::ck!(
        handle,
        values,
        m >= 0
            && n >= 0
            && k >= 1
            && ldt >= k
            && lda >= m.max(1)
            && (if colwise { ldv >= nq.max(1) } else { ldv >= k }),
        m * n == 0 || (has(&v) && has(&t) && has(&a))
    );
    let (l, fwd, tt) = (lf.unwrap_or(true), direct == 171, tr.unwrap_or(78) as u8);
    let (ws, tmp) = (blk::larfb_ws(l, m, n, k), blk::larfb_tmp(l, m, n, k));
    blk::call::<T>(handle, batch, a.arr != 0 || v.arr != 0, ws, tmp, |ex, w| {
        blk::larfb(ex, l, tt, fwd, colwise, m, n, k, v, ldv, t, ldt, a, lda, w)
    })
}

pub fn lacgv<T: Elem>(_: &Ctx, handle: rocblas_handle, n: i64, x: Buf<T>, incx: i64, batch: i64) -> Status {
    crate::ck!(handle, true, n >= 0 && incx != 0, n == 0 || has(&x));
    let run = crate::start!(handle, 0);
    if n == 0 {
        return st(Ok(()));
    }
    st(run.launch(&HOUSE, "lacgv", T::P, batch, &args![n, x, incx, batch]))
}

pub fn lasr<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    side: u32,
    pivot: u32,
    direct: u32,
    m: i64,
    n: i64,
    c: Buf<Re<T>>,
    s: Buf<Re<T>>,
    a: Buf<T>,
    lda: i64,
    batch: i64,
) -> Status {
    let lf = left(side);
    let pv = match pivot {
        281 => Some(0),
        282 => Some(1),
        283 => Some(2),
        _ => None,
    };
    crate::ck!(
        handle,
        lf.is_some() && pv.is_some() && (direct == 171 || direct == 172),
        m >= 0 && n >= 0 && lda >= m.max(1),
        m * n == 0 || (has(&a) && ((if lf.unwrap_or(true) { m } else { n }) <= 1 || (has(&c) && has(&s))))
    );
    let run = crate::start!(handle, 0);
    if m == 0 || n == 0 {
        return st(Ok(()));
    }
    let (l, p, f) = (lf.unwrap_or(true) as i32, pv.unwrap_or(0), (direct == 171) as i32);
    st(run.launch(&HOUSE, "lasr", T::P, batch, &args![l, p, f, m, n, c, s, a, lda, batch]))
}
