//! The singular value decomposition drivers (gesvd, gesdd, gesvdj, gesvdx and their forms with V not transposed),
//! by cuSOLVER one problem at a time.

use super::common::*;
use super::eig::{put_int, put_real, srange_kind};
use crate::Ctx;
use crate::run::{EIG, Sizes};
use zlocm_rocsolver_sys::rocblas_handle;

/// Which singular vectors a driver computes: rocblas_svect all, singular, overwrite or none.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Vect {
    All,
    Singular,
    Overwrite,
    None,
}

fn vect(v: u32) -> Option<Vect> {
    match v {
        191 => Some(Vect::All),
        192 => Some(Vect::Singular),
        193 => Some(Vect::Overwrite),
        194 => Some(Vect::None),
        _ => None,
    }
}

/// cuSOLVER's job of a Vect.
fn job(v: Vect) -> u8 {
    match v {
        Vect::All => b'A',
        Vect::None => b'N',
        _ => b'S',
    }
}

/// A one-problem matrix at a device address.
fn one<T: Elem>(addr: u64) -> Buf<T> {
    Buf::new(addr as _, 0)
}

/// Device scratch of `svd_one` for an m x n problem: elements of T.
fn svd_one_size(m: i64, n: i64) -> i64 {
    let big = m.max(n);
    m * n + 2 * big * big
}

/// The SVD of the m x n A at `a` (destroyed): s, the left vectors into `ut` (m x m for job 'A', m x k for 'S',
/// leading dimension m) and the right ones conjugate-transposed into `vt` (n x n for 'A' with leading dimension n,
/// k x n for 'S' with leading dimension k). `tmp`: `svd_one_size` elements. A wide A goes through its conjugate
/// transpose (cuSOLVER needs m >= n).
fn svd_one<T: Elem>(
    run: &mut Run,
    m: i64,
    n: i64,
    a: u64,
    lda: i64,
    s: u64,
    ju: u8,
    jv: u8,
    ut: u64,
    vt: u64,
    tmp: u64,
    info: u64,
) -> Result<(), Status> {
    let k = m.min(n);
    let ldvt = if jv == b'A' { n } else { k };
    if m >= n {
        return nvx::gesvd::<T>(run, ju, jv, m, n, a, lda, s, ut, m, vt, ldvt.max(1), info);
    }
    let e = size_of::<T>() as u64;
    let big = m.max(n) as u64;
    let (at, u2, v2) = (tmp, tmp + (m * n) as u64 * e, tmp + (m * n) as u64 * e + big * big * e);
    lacpy(run, n, m, one::<T>(a), lda, one::<T>(at), n, 2, Ints::null(), 1)?;
    let ldv2 = if ju == b'A' { m } else { k };
    nvx::gesvd::<T>(run, jv, ju, n, m, at, n, s, u2, n, v2, ldv2.max(1), info)?;
    if ju != b'N' {
        let ucols = if ju == b'A' { m } else { k };
        lacpy(run, m, ucols, one::<T>(v2), ldv2, one::<T>(ut), m, 2, Ints::null(), 1)?;
    }
    if jv != b'N' {
        let vrows = if jv == b'A' { n } else { k };
        lacpy(run, vrows, n, one::<T>(u2), n, one::<T>(vt), vrows, 2, Ints::null(), 1)?;
    }
    Ok(())
}

/// gesvd and gesdd.
fn gesvd_<T: Elem>(
    handle: rocblas_handle,
    left: u32,
    right: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    info: Ints,
    batch: i64,
) -> Status {
    let (lv, rv) = (vect(left), vect(right));
    let values = lv.is_some() && rv.is_some() && !(lv == Some(Vect::Overwrite) && rv == Some(Vect::Overwrite));
    let (lv, rv) = (lv.unwrap_or(Vect::None), rv.unwrap_or(Vect::None));
    let k = m.min(n);
    let sizes = m >= 0
        && n >= 0
        && lda >= m.max(1)
        && batch >= 0
        && (!matches!(lv, Vect::All | Vect::Singular) || ldu >= m.max(1))
        && match rv {
            Vect::All => ldv >= n.max(1),
            Vect::Singular => ldv >= k.max(1),
            _ => true,
        };
    crate::ck!(
        handle,
        values,
        sizes,
        (m * n == 0 || (has(&a) && has(&s)))
            && (batch == 0 || has(&info))
            && (!matches!(lv, Vect::All | Vect::Singular) || m * n == 0 || has(&u))
            && (!matches!(rv, Vect::All | Vect::Singular) || m * n == 0 || has(&v))
    );
    let ucols = if lv == Vect::All { m } else { k };
    let vrows = if rv == Vect::All { n } else { k };
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch).work::<T>(m * m, 1).work::<T>(n * n, 1).work::<T>(svd_one_size(m, n), 1);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if m == 0 || n == 0 || batch == 0 {
            return Ok(());
        }
        let inf = info32(&mut run, batch);
        let ut = run.work::<T>(m * m, 1).addr(0, size_of::<T>());
        let vt = run.work::<T>(n * n, 1).addr(0, size_of::<T>());
        let tmp = run.work::<T>(svd_one_size(m, n), 1).addr(0, size_of::<T>());
        let (pa, ps) = (run.ptrs(&a, batch)?, run.rptrs::<T>(&s, batch)?);
        let pu = if matches!(lv, Vect::All | Vect::Singular) { run.ptrs(&u, batch)? } else { vec![0; batch as usize] };
        let pv = if matches!(rv, Vect::All | Vect::Singular) { run.ptrs(&v, batch)? } else { vec![0; batch as usize] };
        for j in 0..batch as usize {
            svd_one::<T>(&mut run, m, n, pa[j], lda, ps[j], job(lv), job(rv), ut, vt, tmp, inf.addr(j as i64, 4))?;
            match lv {
                Vect::All | Vect::Singular => {
                    lacpy(&run, m, ucols, one::<T>(ut), m, one::<T>(pu[j]), ldu, 0, Ints::null(), 1)?
                }
                Vect::Overwrite => lacpy(&run, m, k, one::<T>(ut), m, one::<T>(pa[j]), lda, 0, Ints::null(), 1)?,
                Vect::None => {}
            }
            match rv {
                Vect::All | Vect::Singular => {
                    lacpy(&run, vrows, n, one::<T>(vt), vrows, one::<T>(pv[j]), ldv, 0, Ints::null(), 1)?
                }
                Vect::Overwrite => lacpy(&run, k, n, one::<T>(vt), k, one::<T>(pa[j]), lda, 0, Ints::null(), 1)?,
                Vect::None => {}
            }
        }
        copy_ints(&run, inf, info, 1, 0, batch)
    })())
}

pub fn gesvd<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    left: u32,
    right: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    _e: Buf<Re<T>>,
    _fast_alg: u32,
    info: Ints,
    batch: i64,
) -> Status {
    gesvd_(handle, left, right, m, n, a, lda, s, u, ldu, v, ldv, info, batch)
}

pub fn gesdd<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    left: u32,
    right: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    info: Ints,
    batch: i64,
) -> Status {
    if left == 193 || right == 193 {
        crate::ck!(handle, false, true, true);
    }
    gesvd_(handle, left, right, m, n, a, lda, s, u, ldu, v, ldv, info, batch)
}

/// gesvdj, with V holding V^H (`notransv` false) or V.
fn gesvdj_<T: Elem>(
    handle: rocblas_handle,
    left: u32,
    right: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    abstol: Re<T>,
    residual: Buf<Re<T>>,
    max_sweeps: i64,
    n_sweeps: Ints,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    info: Ints,
    batch: i64,
    notransv: bool,
) -> Status {
    let (lv, rv) = (vect(left), vect(right));
    let values = lv.is_some_and(|x| x != Vect::Overwrite) && rv.is_some_and(|x| x != Vect::Overwrite);
    let (lv, rv) = (lv.unwrap_or(Vect::None), rv.unwrap_or(Vect::None));
    let k = m.min(n);
    let vneed = match (rv, notransv) {
        (Vect::None, _) => 1,
        (_, true) => n,
        (Vect::All, false) => n,
        _ => k,
    };
    let sizes = m >= 0
        && n >= 0
        && lda >= m.max(1)
        && max_sweeps > 0
        && batch >= 0
        && (lv == Vect::None || ldu >= m.max(1))
        && ldv >= vneed.max(1);
    crate::ck!(
        handle,
        values,
        sizes,
        (m * n == 0 || (has(&a) && has(&s)))
            && (batch == 0 || (has(&info) && has(&residual) && has(&n_sweeps)))
            && (lv == Vect::None || m * n == 0 || has(&u))
            && (rv == Vect::None || m * n == 0 || has(&v))
    );
    let econ = lv != Vect::All && rv != Vect::All;
    let (uc, vc) = if econ { (k, k) } else { (m, n) };
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch).work::<T>(m * uc, 1).work::<T>(n * vc, 1);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        set_ints(&run, n_sweeps, 1, 0, batch)?;
        if batch == 0 {
            return Ok(());
        }
        let pr = run.rptrs::<T>(&residual, batch)?;
        if m == 0 || n == 0 {
            for &p in &pr {
                put_real::<T>(&run, p, 0.0)?;
            }
            return Ok(());
        }
        let inf = info32(&mut run, batch);
        let ut = run.work::<T>(m * uc, 1).addr(0, size_of::<T>());
        let vt = run.work::<T>(n * vc, 1).addr(0, size_of::<T>());
        let (pa, ps, pw) = (run.ptrs(&a, batch)?, run.rptrs::<T>(&s, batch)?, run.iptrs(&n_sweeps, batch)?);
        let pu = if lv != Vect::None { run.ptrs(&u, batch)? } else { vec![0; batch as usize] };
        let pv = if rv != Vect::None { run.ptrs(&v, batch)? } else { vec![0; batch as usize] };
        let tol: f64 = abstol.into();
        let ucols = if lv == Vect::All { m } else { k };
        let vcols = if rv == Vect::All { n } else { k };
        for j in 0..batch as usize {
            let r = nvx::gesvdj::<T>(
                &mut run,
                econ,
                m,
                n,
                pa[j],
                lda,
                ps[j],
                ut,
                m,
                vt,
                n,
                inf.addr(j as i64, 4),
                tol,
                max_sweeps as i32,
            )?;
            put_real::<T>(&run, pr[j], r.residual)?;
            put_int(&run, &n_sweeps, pw[j], r.sweeps as i64)?;
            if lv != Vect::None {
                lacpy(&run, m, ucols, one::<T>(ut), m, one::<T>(pu[j]), ldu, 0, Ints::null(), 1)?;
            }
            if rv != Vect::None {
                if notransv {
                    lacpy(&run, n, vcols, one::<T>(vt), n, one::<T>(pv[j]), ldv, 0, Ints::null(), 1)?;
                } else {
                    lacpy(&run, vcols, n, one::<T>(vt), n, one::<T>(pv[j]), ldv, 2, Ints::null(), 1)?;
                }
            }
        }
        copy_ints(&run, inf, info, 1, 0, batch)?;
        // cuSOLVER's min(m, n) + 1 (not converged) is rocSOLVER's 1
        let pi = run.iptrs(&info, batch)?;
        for &p in &pi {
            let mut b = [0u8; 8];
            run.read(b.as_mut_ptr().cast(), p, info.elem())?;
            let x = if info.wide != 0 {
                i64::from_le_bytes(b)
            } else {
                i64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            };
            if x > k {
                put_int(&run, &info, p, 1)?;
            }
        }
        Ok(())
    })())
}

pub fn gesvdj<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    left: u32,
    right: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    abstol: Re<T>,
    residual: Buf<Re<T>>,
    max_sweeps: i64,
    n_sweeps: Ints,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    info: Ints,
    batch: i64,
) -> Status {
    gesvdj_(
        handle, left, right, m, n, a, lda, abstol, residual, max_sweeps, n_sweeps, s, u, ldu, v, ldv, info, batch,
        false,
    )
}

pub fn gesvdj_notransv<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    left: u32,
    right: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    abstol: Re<T>,
    residual: Buf<Re<T>>,
    max_sweeps: i64,
    n_sweeps: Ints,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    info: Ints,
    batch: i64,
) -> Status {
    gesvdj_(
        handle, left, right, m, n, a, lda, abstol, residual, max_sweeps, n_sweeps, s, u, ldu, v, ldv, info, batch, true,
    )
}

/// gesvdx: the full SVD, then the selected triplets (singular values in [vl, vu) or the il-th to iu-th largest).
fn gesvdx_<T: Elem>(
    handle: rocblas_handle,
    left: u32,
    right: u32,
    srange: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    nsv: Ints,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
    notransv: bool,
) -> Status {
    let (lv, rv, sr) = (vect(left), vect(right), srange_kind(srange));
    let ok = |x: Option<Vect>| matches!(x, Some(Vect::Singular | Vect::None));
    let (wl, wr) = (lv == Some(Vect::Singular), rv == Some(Vect::Singular));
    let k = m.min(n);
    let (vlf, vuf): (f64, f64) = (vl.into(), vu.into());
    let range = match sr {
        Some(1) => vlf >= 0.0 && vlf < vuf,
        Some(2) => {
            if k == 0 {
                il == 1 && iu == 0
            } else {
                il >= 1 && il <= iu && iu <= k
            }
        }
        _ => true,
    };
    let sizes = m >= 0
        && n >= 0
        && lda >= m.max(1)
        && batch >= 0
        && range
        && (!wl || ldu >= m.max(1))
        && (!wr || ldv >= if notransv { n.max(1) } else { k.max(1) });
    crate::ck!(
        handle,
        ok(lv) && ok(rv) && sr.is_some(),
        sizes,
        (m * n == 0 || (has(&a) && has(&s) && has(&ifail)))
            && (batch == 0 || (has(&info) && has(&nsv)))
            && (!wl || m * n == 0 || has(&u))
            && (!wr || m * n == 0 || has(&v))
    );
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch).work::<Re<T>>(k, batch).work::<T>(m * k, batch).work::<T>(k * n, batch);
    sz.work::<T>(svd_one_size(m, n), 1);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        set_ints(&run, nsv, 1, 0, batch)?;
        if m == 0 || n == 0 || batch == 0 {
            return Ok(());
        }
        let inf = info32(&mut run, batch);
        let sf = run.work::<Re<T>>(k, batch);
        let uf = run.work::<T>(m * k, batch);
        let vf = run.work::<T>(k * n, batch);
        let tmp = run.work::<T>(svd_one_size(m, n), 1).addr(0, size_of::<T>());
        let pa = run.ptrs(&a, batch)?;
        let (e, r) = (size_of::<T>(), size_of::<Re<T>>());
        let (ju, jv) = (if wl { b'S' } else { b'N' }, if wr { b'S' } else { b'N' });
        for (j, &p) in pa.iter().enumerate() {
            let j = j as i64;
            svd_one::<T>(
                &mut run,
                m,
                n,
                p,
                lda,
                sf.addr(j, r),
                ju,
                jv,
                uf.addr(j, e),
                vf.addr(j, e),
                tmp,
                inf.addr(j, 4),
            )?;
        }
        let (u, v) = (if wl { u } else { Buf::null() }, if wr { v } else { Buf::null() });
        let srk = sr.unwrap_or(0);
        run.launch(
            &EIG,
            "svdselect",
            T::P,
            batch,
            &args![srk, m, n, k, vlf, vuf, il, iu, sf, uf, vf, nsv, s, u, ldu, v, ldv, notransv as i32, ifail, batch],
        )?;
        copy_ints(&run, inf, info, 1, 0, batch)
    })())
}

pub fn gesvdx<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    left: u32,
    right: u32,
    srange: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    nsv: Ints,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    gesvdx_(
        handle, left, right, srange, m, n, a, lda, vl, vu, il, iu, nsv, s, u, ldu, v, ldv, ifail, info, batch, false,
    )
}

pub fn gesvdx_notransv<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    left: u32,
    right: u32,
    srange: u32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    nsv: Ints,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    gesvdx_(handle, left, right, srange, m, n, a, lda, vl, vu, il, iu, nsv, s, u, ldu, v, ldv, ifail, info, batch, true)
}
