//! The singular value decomposition drivers (gesvd, gesdd, gesvdj, gesvdx and their forms with V not transposed),
//! by cuSOLVER one problem at a time; gesvd in bdsqr's hybrid mode by the bidiagonal reduction and rocSOLVER's
//! hybrid bdsqr.

use super::blk;
use super::common::*;
use super::eig::srange_kind;
use crate::Ctx;
use crate::run::{EIG, HOUSE, Sizes};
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

/// Columns of U (rows of V^H) a cuSOLVER job computes for an m x n (here m: the vectors' length) problem.
fn job_vectors(job: u8, len: i64, k: i64) -> i64 {
    match job {
        b'A' => len,
        b'S' => k,
        _ => 0,
    }
}

/// Device scratch of `svd_one` for an m x n problem with jobs (ju, jv): elements of T. Only a wide A needs any:
/// its conjugate transpose and the transposed problem's vectors.
fn svd_one_size(m: i64, n: i64, ju: u8, jv: u8) -> i64 {
    if m >= n {
        return 0;
    }
    let k = m;
    n * m + n * job_vectors(jv, n, k) + job_vectors(ju, m, k) * m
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
    let ucols2 = job_vectors(jv, n, k);
    let (at, u2) = (tmp, tmp + (m * n) as u64 * e);
    let v2 = u2 + (n * ucols2) as u64 * e;
    lacpy(run, n, m, one::<T>(a), lda, one::<T>(at), n, 2, Ints::null(), 1)?;
    let ldv2 = job_vectors(ju, m, k);
    nvx::gesvd::<T>(run, jv, ju, n, m, at, n, s, u2, n, v2, ldv2.max(1), info)?;
    if ju != b'N' {
        lacpy(run, m, ldv2, one::<T>(v2), ldv2, one::<T>(ut), m, 2, Ints::null(), 1)?;
    }
    if jv != b'N' {
        lacpy(run, ucols2, n, one::<T>(u2), n, one::<T>(vt), ucols2, 2, Ints::null(), 1)?;
    }
    Ok(())
}

/// gesvd and gesdd.
/// gesvd in bdsqr's hybrid mode (`host`), as rocSOLVER without its QR / LQ compression, gesvd and gesdd on a batch,
/// or gesdd under stream capture: A reduced to bidiagonal form (gebd2: upper when m >= n, else lower), Q (m x ucols) and P^H (vrows x n)
/// generated where the jobs want them (into U and V, or into A for overwrite), then bdsqr (rocSOLVER's hybrid one,
/// or the kernel) with V^H's rows and U's columns; e gets the bidiagonal's off-diagonal (zero when it converged). The workspace: tauq, taup and the kernels' max(m, n)
/// elements, bdsqr's 4 min(m, n) reals per problem, and e's min(m, n) reals when e is null.
fn gesvd_hybrid_size<T: Elem>(sz: &mut Sizes, m: i64, n: i64, batch: i64) {
    let k = m.min(n);
    sz.work::<T>(k, batch).work::<T>(k, batch).work::<T>(m.max(n), batch).work::<Re<T>>(4 * k, batch);
    sz.work::<Re<T>>(k, batch);
}

fn gesvd_hybrid<T: Elem>(
    run: &mut Run,
    host: bool,
    lv: Vect,
    rv: Vect,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    s: Buf<Re<T>>,
    u: Buf<T>,
    ldu: i64,
    v: Buf<T>,
    ldv: i64,
    e: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Result<(), Status> {
    let k = m.min(n);
    let (tauq, taup) = (run.work::<T>(k, batch), run.work::<T>(k, batch));
    let w = run.work::<T>(m.max(n), batch);
    let wk = run.work::<Re<T>>(4 * k, batch);
    let bw = wk.addr(0, size_of::<Re<T>>());
    let ew = run.work::<Re<T>>(k, batch);
    let e = if e.is_null() { ew } else { e };
    run.launch(&HOUSE, "gebd2", T::P, batch, &args![m, n, a, lda, s, e, tauq, taup, w, batch])?;
    let ucols = if lv == Vect::All { m } else { k };
    let vrows = if rv == Vect::All { n } else { k };
    let none = Ints::null();
    // the reflectors copied out before either set of vectors is generated in A
    if matches!(rv, Vect::All | Vect::Singular) {
        lacpy(run, k, n, a, lda, v, ldv, 0, none, batch)?;
        run.launch(&HOUSE, "orgq", T::P, batch, &args![4i32, vrows, n, m, v, ldv, taup, w, batch])?;
    }
    if matches!(lv, Vect::All | Vect::Singular) {
        lacpy(run, m, k, a, lda, u, ldu, 0, none, batch)?;
        run.launch(&HOUSE, "orgq", T::P, batch, &args![3i32, m, ucols, n, u, ldu, tauq, w, batch])?;
    }
    if rv == Vect::Overwrite {
        run.launch(&HOUSE, "orgq", T::P, batch, &args![4i32, k, n, m, a, lda, taup, w, batch])?;
    }
    if lv == Vect::Overwrite {
        run.launch(&HOUSE, "orgq", T::P, batch, &args![3i32, m, k, n, a, lda, tauq, w, batch])?;
    }
    let (vb, ldvb, nv) = match rv {
        Vect::All | Vect::Singular => (v, ldv, n),
        Vect::Overwrite => (a, lda, n),
        Vect::None => (Buf::null(), 1, 0),
    };
    let (ub, ldub, nu) = match lv {
        Vect::All | Vect::Singular => (u, ldu, m),
        Vect::Overwrite => (a, lda, m),
        Vect::None => (Buf::null(), 1, 0),
    };
    if k == 1 || !host {
        // the kernel (one singular value: rocSOLVER's bdsqr runs only its finalisation, on the device)
        let up = (m >= n) as i32;
        let c = Buf::<T>::null();
        let args = args![up, k, nv, nu, 0i64, s, e, vb, ldvb, ub, ldub, c, 1i64, info, wk, batch];
        return run.launch(&EIG, "bdsqr", T::P, batch, &args);
    }
    super::hybrid::bdsqr::<T>(run, m >= n, k, nv, nu, 0, s, e, vb, ldvb, ub, ldub, Buf::null(), 1, info, bw, batch)
}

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
    e: Option<Buf<Re<T>>>,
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
    // gesvd in hybrid mode, and gesdd under stream capture (cuSOLVER's gesvd cannot be captured; rocSOLVER's gesdd
    // can): the bidiagonal reduction and bdsqr (the hybrid one, or the kernel)
    let hybrid = e.is_some() && super::aux::hybrid(handle, super::aux::Alg::Bdsqr);
    // a batch (anything but one strided problem) runs rocSOLVER's steps over the whole batch at once
    let batched = super::bat::batched(&a, batch);
    if hybrid || batched || (e.is_none() && crate::run::capturing(handle)) {
        let mut sz = Sizes::default();
        gesvd_hybrid_size::<T>(&mut sz, m, n, batch);
        let mut run = crate::start!(handle, sz.0);
        let e_given = e.is_some();
        let e = e.unwrap_or(Buf::null());
        return st((|| {
            set_ints(&run, info, 1, 0, batch)?;
            if m == 0 || n == 0 || batch == 0 {
                return Ok(());
            }
            // rocSOLVER's gesvd waits for the device in bdsqr when there is more than one singular value
            if e_given && k > 1 {
                run.no_capture()?;
            }
            gesvd_hybrid(&mut run, hybrid, lv, rv, m, n, a, lda, s, u, ldu, v, ldv, e, info, batch)
        })());
    }
    let ucols = if lv == Vect::All { m } else { k };
    let vrows = if rv == Vect::All { n } else { k };
    // the vectors cuSOLVER computes (only those the jobs ask for), and a wide A's transposed problem
    let (ju, jv) = (job(lv), job(rv));
    let (uc, vr) = (job_vectors(ju, m, k), job_vectors(jv, n, k));
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch).work::<T>(m * uc, 1).work::<T>(vr * n, 1).work::<T>(svd_one_size(m, n, ju, jv), 1);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if m == 0 || n == 0 || batch == 0 {
            return Ok(());
        }
        // rocSOLVER's gesvd (`e` given; not gesdd) waits for the device in bdsqr when there is more than one
        // singular value: under stream capture it fails with the status of its failed HIP call
        if let Some(e) = e
            && k > 1
        {
            run.no_capture()?;
            // rocSOLVER's E: bdsqr's off-diagonal, converged to zero (cuSOLVER keeps it internal)
            if !e.is_null() {
                zero_fill(&run, e.cast::<T>(), k - 1, true, batch)?;
            }
        }
        let inf = info32(&mut run, batch);
        let ut = run.work::<T>(m * uc, 1).addr(0, size_of::<T>());
        let vt = run.work::<T>(vr * n, 1).addr(0, size_of::<T>());
        let tmp = run.work::<T>(svd_one_size(m, n, ju, jv), 1).addr(0, size_of::<T>());
        let (wu, wv) = (matches!(lv, Vect::All | Vect::Singular), matches!(rv, Vect::All | Vect::Singular));
        let sa = stage(&mut run, a, m, n, lda, batch)?;
        let su = if wu { stage(&mut run, u, m, ucols, ldu, batch)? } else { u };
        let sv = if wv { stage(&mut run, v, vrows, n, ldv, batch)? } else { v };
        let (pa, ps) = (run.ptrs(&sa, batch)?, run.rptrs::<T>(&s, batch)?);
        let pu = if wu { run.ptrs(&su, batch)? } else { vec![0; batch as usize] };
        let pv = if wv { run.ptrs(&sv, batch)? } else { vec![0; batch as usize] };
        for j in 0..batch as usize {
            svd_one::<T>(&mut run, m, n, pa[j], lda, ps[j], ju, jv, ut, vt, tmp, inf.addr(j as i64, 4))?;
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
        unstage(&run, sa, a, m, n, lda, batch)?;
        if wu {
            unstage(&run, su, u, m, ucols, ldu, batch)?;
        }
        if wv {
            unstage(&run, sv, v, vrows, n, ldv, batch)?;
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
    e: Buf<Re<T>>,
    _fast_alg: u32,
    info: Ints,
    batch: i64,
) -> Status {
    gesvd_(handle, left, right, m, n, a, lda, s, u, ldu, v, ldv, Some(e), info, batch)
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
    gesvd_(handle, left, right, m, n, a, lda, s, u, ldu, v, ldv, None, info, batch)
}

/// gesvdx as rocsolver_gesvdx_template: the bidiagonal form (gebrd; for a thin matrix, m >= 1.6 n or n >= 1.6 m,
/// after a QR or LQ factorization, of its k x k triangle), the selected singular values and vectors of the
/// bidiagonal matrix (bdsvdx), and U = Q U_B (ormbr, then ormqr for a thin tall A) and V^H = V_B^H P^H (ormbr, then
/// ormlq for a thin wide A), the nsv_max = (index range ? iu - il + 1 : k) columns or rows each.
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
    let nsv_max = if sr == Some(2) { iu - il + 1 } else { k };
    // rocsolver_gesvdx(_notransv)_argCheck's sizes and pointers
    let sizes = !(n < 0 || m < 0 || lda < m || ldu < 1 || ldv < 1 || batch < 0)
        && !(wl && ldu < m)
        && !(wr && ldv < if notransv { n } else { nsv_max })
        && !(sr == Some(1) && (vlf < 0.0 || vlf >= vuf))
        && !(sr == Some(2) && (il < 1 || iu < 0))
        && !(sr == Some(2) && (iu > k || (k > 0 && il > iu)));
    crate::ck!(
        handle,
        ok(lv) && ok(rv) && sr.is_some(),
        sizes,
        !((n != 0 && m != 0 && !has(&a))
            || (nsv_max != 0 && !has(&s))
            || (batch != 0 && (!has(&info) || !has(&nsv)))
            || ((wl || wr) && k != 0 && !has(&ifail))
            || (wl && m != 0 && nsv_max != 0 && !has(&u))
            || (wr && nsv_max != 0 && n != 0 && !has(&v)))
    );
    let row = m >= n;
    let thin = m as f64 >= 1.6 * n as f64 || n as f64 >= 1.6 * m as f64;
    let svect = wl || wr;
    let big = m.max(n).max(nsv_max);
    let ws = blk::gexqf_ws(m, n).max(blk::gebrd_ws(m, n)).max(blk::orm_ws(big, big));
    let tmp = blk::gexqf_tmp(m, n).max(blk::orm_tmp(big, big));
    let arrays = a.arr != 0;
    let mut sz = Sizes::default();
    blk::sizes::<T>(&mut sz, batch, arrays, ws, tmp);
    sz.work::<Re<T>>(k, batch).work::<Re<T>>(k, batch).work::<T>(k, batch).work::<T>(k, batch);
    sz.work::<Re<T>>(2 * k * nsv_max.max(1), batch);
    if thin {
        sz.work::<T>(k, batch).work::<T>(k * k, batch);
    }
    super::eig::bdsvdx_size::<Re<T>>(&mut sz, k, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        set_ints(&run, nsv, 1, 0, batch)?;
        if m == 0 || n == 0 || batch == 0 {
            return Ok(());
        }
        let (mut ex, w) = blk::take::<T>(&mut run, batch, arrays, ws, tmp);
        let ex = &mut ex;
        let (d, e) = (ex.run.work::<Re<T>>(k, batch), ex.run.work::<Re<T>>(k, batch));
        let (tauq, taup) = (ex.run.work::<T>(k, batch), ex.run.work::<T>(k, batch));
        let ldz = 2 * k;
        let z = ex.run.work::<Re<T>>(2 * k * nsv_max.max(1), batch);
        let (tau, tmpt) = if thin {
            (ex.run.work::<T>(k, batch), ex.run.work::<T>(k * k, batch))
        } else {
            (Buf::null(), Buf::null())
        };
        // 1. bidiagonalization
        let uplo_up = if thin {
            blk::gexqf(ex, if row { 0 } else { 1 }, m, n, a, lda, tau, w)?;
            ex.run.launch(&EIG, "gesvdx_tri", T::P, batch, &args![row as i32, k, a, lda, tmpt, batch])?;
            blk::gebrd(ex, k, k, tmpt, k, d, e, tauq, taup, w)?;
            true
        } else {
            blk::gebrd(ex, m, n, a, lda, d, e, tauq, taup, w)?;
            row
        };
        // 2. the bidiagonal problem
        let zb = if svect { z } else { Buf::null() };
        let sr = sr.unwrap_or(0);
        super::eig::bdsvdx_run::<Re<T>>(
            ex.run, uplo_up, svect, sr, k, d, e, vlf, vuf, il, iu, nsv, s, zb, ldz, ifail, info, batch,
        )?;
        let ctr = if T::COMPLEX { b'C' } else { b'T' };
        let copyz = |ex: &mut super::l3::Ex, trans: i32, rows: i64, cols: i64, off: i64, x: Buf<T>, ldx: i64| {
            ex.run.launch(
                &EIG,
                "gesvdx_copyz",
                T::P,
                batch,
                &args![trans, rows, cols, k, nsv_max, off, z, ldz, x, ldx, batch],
            )
        };
        // 3. left vectors: U = Q U_B
        if wl {
            copyz(ex, 0, m, nsv_max, 0, u, ldu)?;
            if thin {
                blk::ormbr(ex, true, true, b'N', k, nsv_max, k, tmpt, k, tauq, u, ldu, w)?;
                if row {
                    blk::ormxx(ex, 0, true, b'N', m, nsv_max, k, a, lda, tau, u, ldu, w)?;
                }
            } else {
                let (mm, kk) = if row { (m, k) } else { (k, n) };
                blk::ormbr(ex, true, true, b'N', mm, nsv_max, kk, a, lda, tauq, u, ldu, w)?;
            }
        }
        // 4. right vectors: V^H = V_B^H P^H (V = P V_B for notransv)
        if wr {
            if notransv {
                copyz(ex, 0, n, nsv_max, k, v, ldv)?;
            } else {
                copyz(ex, 1, nsv_max, n, k, v, ldv)?;
            }
            if thin {
                if notransv {
                    blk::ormbr(ex, false, true, b'N', k, nsv_max, k, tmpt, k, taup, v, ldv, w)?;
                    if !row {
                        blk::ormxx(ex, 1, true, ctr, n, nsv_max, k, a, lda, tau, v, ldv, w)?;
                    }
                } else {
                    blk::ormbr(ex, false, false, ctr, nsv_max, k, k, tmpt, k, taup, v, ldv, w)?;
                    if !row {
                        blk::ormxx(ex, 1, false, b'N', nsv_max, n, k, a, lda, tau, v, ldv, w)?;
                    }
                }
            } else {
                let (nn, kk) = if row { (k, m) } else { (n, k) };
                if notransv {
                    blk::ormbr(ex, false, true, b'N', nn, nsv_max, kk, a, lda, taup, v, ldv, w)?;
                } else {
                    blk::ormbr(ex, false, false, ctr, nsv_max, nn, kk, a, lda, taup, v, ldv, w)?;
                }
            }
        }
        Ok(())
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
