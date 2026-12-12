//! Eigenproblems: the symmetric tridiagonal routines (sterf, steqr, stedc, stedcj, stedcx, stebz, stein), the
//! bidiagonal SVD ones (bdsqr, bdsvdx), and the drivers of the Hermitian eigenproblem (syev*, heev*) and of the
//! generalized Hermitian-definite one (sygv*, hegv*).

use super::common::*;
use super::qr::itype;
use crate::Ctx;
use crate::run::{EIG, HOUSE, Sizes};
use zlocm_rocsolver_sys::rocblas_handle;

/// Bytes of a kernel's 16-byte aligned pieces of `counts` elements of `size` bytes each.
fn carved(pieces: &[(i64, usize)]) -> i64 {
    pieces.iter().map(|&(c, s)| ((c.max(0) as usize * s).div_ceil(16) * 16) as i64).sum()
}

/// Writes v into element j of the integer arrays x.
pub fn put_int(run: &Run, x: &Ints, addr: u64, v: i64) -> Result<(), Status> {
    if addr == 0 {
        return Ok(());
    }
    if x.wide != 0 {
        run.write(addr, (&v as *const i64).cast(), 8)
    } else {
        let v = v as i32;
        run.write(addr, (&v as *const i32).cast(), 4)
    }
}

/// Writes v at the address of a real of precision T.
pub fn put_real<T: Elem>(run: &Run, addr: u64, v: f64) -> Result<(), Status> {
    if addr == 0 {
        return Ok(());
    }
    let r = <Re<T> as Elem>::mk(v, 0.0);
    run.write(addr, (&r as *const Re<T>).cast(), size_of::<Re<T>>())
}

/// rocblas_evect as steqr's kernel's: 0 none, 1 C := C Q, 2 C := Q.
fn evect_kind(evect: u32) -> Option<i32> {
    match evect {
        211 => Some(1),
        212 => Some(2),
        213 => Some(0),
        _ => None,
    }
}

pub fn sterf<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    crate::ck!(handle, true, n >= 0, (n == 0 || has(&d)) && (n <= 1 || has(&e)) && has(&info));
    let mut sz = Sizes::default();
    sz.work::<Re<T>>(3 * n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 {
            return Ok(());
        }
        let w = run.work::<Re<T>>(3 * n, batch);
        run.launch(&EIG, "sterf", T::P, batch, &args![n, d, e, info, w, batch])
    })())
}

pub fn steqr<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    evect: u32,
    n: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Status {
    let ev = evect_kind(evect);
    let vectors = ev.is_some_and(|v| v != 0);
    crate::ck!(
        handle,
        ev.is_some(),
        n >= 0 && (!vectors || ldc >= n.max(1)),
        (n == 0 || has(&d)) && (n <= 1 || has(&e)) && (!vectors || n == 0 || has(&c)) && has(&info)
    );
    let mut sz = Sizes::default();
    sz.work::<Re<T>>(3 * n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 {
            return Ok(());
        }
        let w = run.work::<Re<T>>(3 * n, batch);
        let ev = ev.unwrap_or(0);
        run.launch(&EIG, "steqr", T::P, batch, &args![ev, n, d, e, c, ldc, info, w, batch])
    })())
}
pub use {steqr as stedc, steqr as stedcj};

/// rocblas_erange as the kernels': 0 all, 1 value, 2 index.
fn erange_kind(erange: u32) -> Option<i32> {
    match erange {
        231 => Some(0),
        232 => Some(1),
        233 => Some(2),
        _ => None,
    }
}

/// The size check of a range: (vl, vu) with vl < vu, or 1 <= il <= iu <= n (il = 1, iu = 0 when n = 0).
fn range_ok(kind: Option<i32>, n: i64, vl: f64, vu: f64, il: i64, iu: i64) -> bool {
    match kind {
        Some(1) => vl < vu,
        Some(2) => {
            if n == 0 {
                il == 1 && iu == 0
            } else {
                il >= 1 && il <= iu && iu <= n
            }
        }
        _ => true,
    }
}

pub fn stedcx<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    evect: u32,
    erange: u32,
    n: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    nev: Ints,
    w: Buf<Re<T>>,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Status {
    let (ev, rk) = (evect_kind(evect), erange_kind(erange));
    let vectors = ev.is_some_and(|v| v != 0);
    crate::ck!(
        handle,
        ev.is_some() && rk.is_some(),
        n >= 0 && (!vectors || ldc >= n.max(1)) && range_ok(rk, n, vl.into(), vu.into(), il, iu),
        (n == 0 || (has(&d) && has(&w)))
            && (n <= 1 || has(&e))
            && (!vectors || n == 0 || has(&c))
            && has(&info)
            && has(&nev)
    );
    let mut sz = Sizes::default();
    sz.work::<Re<T>>(3 * n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        set_ints(&run, nev, 1, 0, batch)?;
        if n == 0 {
            return Ok(());
        }
        let wk = run.work::<Re<T>>(3 * n, batch);
        let (ev, rk) = (ev.unwrap_or(0), rk.unwrap_or(0));
        let (vl, vu): (f64, f64) = (vl.into(), vu.into());
        run.launch(
            &EIG,
            "stedcx",
            T::P,
            batch,
            &args![ev, rk, n, vl, vu, il, iu, d, e, nev, w, c, ldc, info, wk, batch],
        )
    })())
}

pub fn stebz<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    erange: u32,
    eorder: u32,
    n: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    abstol: Re<T>,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    nev: Ints,
    nsplit: Ints,
    w: Buf<Re<T>>,
    iblock: Ints,
    isplit: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    let rk = erange_kind(erange);
    let order = match eorder {
        241 => Some(0),
        242 => Some(1),
        _ => None,
    };
    crate::ck!(
        handle,
        rk.is_some() && order.is_some(),
        n >= 0 && range_ok(rk, n, vl.into(), vu.into(), il, iu),
        (n == 0 || (has(&d) && has(&w) && has(&iblock) && has(&isplit)))
            && (n <= 1 || has(&e))
            && has(&nev)
            && has(&nsplit)
            && has(&info)
    );
    let r = size_of::<Re<T>>();
    let bytes = carved(&[(n, r), (n, r), (n, 8), (n + 1, 8), (n, 8), (n, 8)]);
    let mut sz = Sizes::default();
    sz.work::<u8>(bytes, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        set_ints(&run, nev, 1, 0, batch)?;
        set_ints(&run, nsplit, 1, 0, batch)?;
        if n == 0 {
            return Ok(());
        }
        let wk = run.work::<u8>(bytes, batch);
        let (rk, order) = (rk.unwrap_or(0), order.unwrap_or(0));
        let (vl, vu, abstol): (f64, f64, f64) = (vl.into(), vu.into(), abstol.into());
        run.launch(
            &EIG,
            "stebz",
            T::P,
            batch,
            &args![rk, order, n, vl, vu, il, iu, abstol, d, e, nev, nsplit, w, iblock, isplit, info, wk, batch],
        )
    })())
}

pub fn stein<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    nev: Ints,
    w: Buf<Re<T>>,
    iblock: Ints,
    isplit: Ints,
    z: Buf<T>,
    ldz: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    crate::ck!(
        handle,
        true,
        n >= 0 && ldz >= n.max(1),
        (n == 0 || (has(&d) && has(&w) && has(&iblock) && has(&isplit) && has(&z) && has(&ifail)))
            && (n <= 1 || has(&e))
            && has(&nev)
            && has(&info)
    );
    let mut sz = Sizes::default();
    sz.work::<Re<T>>(7 * n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 {
            return Ok(());
        }
        let wk = run.work::<Re<T>>(7 * n, batch);
        run.launch(&EIG, "stein", T::P, batch, &args![n, d, e, nev, w, iblock, isplit, z, ldz, ifail, info, wk, batch])
    })())
}

/// The bytes of b_bdsvd's workspace (s, Q, P, G, perm) plus `extra` elements of T.
fn bdsvd_bytes<T: Elem>(n: i64, extra: i64) -> i64 {
    let r = size_of::<Re<T>>();
    carved(&[(n, r), (n * n, r), (n * n, r), (n * n, r), (n, 8), (extra, size_of::<T>())])
}

pub fn bdsqr<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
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
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0
            && nv >= 0
            && nu >= 0
            && nc >= 0
            && ldu >= nu.max(1)
            && (nv == 0 || ldv >= n.max(1))
            && (nc == 0 || ldc >= n.max(1)),
        (n == 0 || has(&d))
            && (n <= 1 || has(&e))
            && (n * nv == 0 || has(&v))
            && (n * nu == 0 || has(&u))
            && (n * nc == 0 || has(&c))
            && has(&info)
    );
    let bytes = bdsvd_bytes::<T>(n, nv.max(nu).max(nc) * n);
    let mut sz = Sizes::default();
    sz.work::<u8>(bytes, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 {
            return Ok(());
        }
        let wk = run.work::<u8>(bytes, batch);
        let up = up.unwrap_or(true) as i32;
        run.launch(&EIG, "bdsqr", T::P, batch, &args![up, n, nv, nu, nc, d, e, v, ldv, u, ldu, c, ldc, info, wk, batch])
    })())
}

pub fn bdsvdx<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    svect: u32,
    srange: u32,
    n: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    nsv: Ints,
    s: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    let sr = srange_kind(srange);
    let vect = match svect {
        192 => Some(true),
        194 => Some(false),
        _ => None,
    };
    let (vlf, vuf): (f64, f64) = (vl.into(), vu.into());
    let range = match sr {
        Some(1) => vlf >= 0.0 && vlf < vuf,
        _ => range_ok(sr, n, 0.0, 0.0, il, iu),
    };
    let vect_ = vect.unwrap_or(false);
    crate::ck!(
        handle,
        up.is_some() && sr.is_some() && vect.is_some(),
        n >= 0 && range && (!vect_ || ldz >= (2 * n).max(1)),
        (n == 0 || (has(&d) && has(&s)))
            && (n <= 1 || has(&e))
            && (!vect_ || n == 0 || (has(&z) && has(&ifail)))
            && has(&nsv)
            && has(&info)
    );
    let bytes = bdsvd_bytes::<T>(n, 0);
    let mut sz = Sizes::default();
    sz.work::<u8>(bytes, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        set_ints(&run, nsv, 1, 0, batch)?;
        if n == 0 {
            return Ok(());
        }
        let wk = run.work::<u8>(bytes, batch);
        let (up, v, sr) = (up.unwrap_or(true) as i32, vect_ as i32, sr.unwrap_or(0));
        let z = if vect_ { z } else { Buf::null() };
        run.launch(
            &EIG,
            "bdsvdx",
            T::P,
            batch,
            &args![up, v, sr, n, vlf, vuf, il, iu, d, e, nsv, s, z, ldz, ifail, info, wk, batch],
        )
    })())
}

/// rocblas_srange as the kernels': 0 all, 1 value [vl, vu), 2 index.
pub fn srange_kind(srange: u32) -> Option<i32> {
    match srange {
        261 => Some(0),
        262 => Some(1),
        263 => Some(2),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Drivers of the Hermitian eigenproblem.

/// `evect` of a driver: Some(vectors) for original or none.
fn vectors(evect: u32) -> Option<bool> {
    match evect {
        211 => Some(true),
        213 => Some(false),
        _ => None,
    }
}

/// All eigenvalues (ascending, into d) and optionally eigenvectors (into A) of each problem: kernels (tridiagonal
/// reduction, Q, implicit QL) for small problems; cuSOLVER otherwise, its batched syev when the batch is
/// contiguous (strided with lda = n, strides n^2 and n). Without vectors only A's `uplo` triangle changes, as in
/// LAPACK: cuSOLVER then works on a contiguous copy.
fn eigh<T: Elem>(
    handle: rocblas_handle,
    form: u8,
    evect: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Option<Buf<Re<T>>>,
    info: Ints,
    batch: i64,
) -> Status {
    let (vx, up) = (vectors(evect), upper(uplo));
    crate::ck!(
        handle,
        vx.is_some() && up.is_some(),
        n >= 0 && lda >= n.max(1) && batch >= 0,
        (n == 0 || (has(&a) && has(&d))) && e.is_none_or(|e| n <= 1 || has(&e)) && (batch == 0 || has(&info))
    );
    let (vx, up) = (vx.unwrap_or(false), up.unwrap_or(true));
    let small = n <= SMALL;
    let contiguous = form == 2 && lda == n && a.stride == n * n && d.stride == n;
    // cuSOLVER without vectors destroys all of A: it gets a copy
    let copy = !vx && !(small && !contiguous);
    let mut sz = Sizes::default();
    if copy {
        sz.work::<T>(n * n, batch);
    }
    if small && !contiguous {
        sz.work::<T>(3 * n, batch).work::<Re<T>>(3 * n, batch);
        if e.is_none() {
            sz.work::<Re<T>>(n, batch);
        }
    } else {
        sz.work::<i32>(1, batch);
    }
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        if small && !contiguous {
            let tau = run.work::<T>(3 * n, batch);
            let w = run.work::<Re<T>>(3 * n, batch);
            let e = match e {
                Some(e) => e,
                None => run.work::<Re<T>>(n, batch),
            };
            run.launch(&HOUSE, "sytd2", T::P, batch, &args![up as i32, n, a, lda, d, e, tau, tau.at(n), batch])?;
            if vx {
                let kind = if up { 5i32 } else { 6 };
                let k = n - 1;
                run.launch(&HOUSE, "orgq", T::P, batch, &args![kind, n, n, k, a, lda, tau, tau.at(n), batch])?;
            }
            let ev = vx as i32;
            return run.launch(&EIG, "steqr", T::P, batch, &args![ev, n, d, e, a, lda, info, w, batch]);
        }
        let (a, lda) = if copy {
            let w = run.work::<T>(n * n, batch);
            lacpy(&run, n, n, a, lda, w, n, 0, Ints::null(), batch)?;
            (w, n)
        } else {
            (a, lda)
        };
        let inf = info32(&mut run, batch);
        if contiguous || (copy && (d.stride == n || batch == 1)) {
            let (pa, pd) = (a.addr(0, size_of::<T>()), d.addr(0, size_of::<Re<T>>()));
            let pi = inf.addr(0, 4);
            if nvx::syev_batched::<T>(&mut run, vx, up, n, pa, pd, pi, batch).is_ok() {
                return copy_ints(&run, inf, info, 1, 0, batch);
            }
        }
        let (pa, pd) = (run.ptrs(&a, batch)?, run.rptrs::<T>(&d, batch)?);
        for j in 0..batch as usize {
            nvx::syevd::<T>(&mut run, vx, up, n, pa[j], lda, pd[j], inf.addr(j as i64, 4))?;
        }
        copy_ints(&run, inf, info, 1, 0, batch)
    })())
}

pub fn syevd<T: Elem>(
    c: &Ctx,
    handle: rocblas_handle,
    evect: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    eigh(handle, c.form, evect, uplo, n, a, lda, d, Some(e), info, batch)
}
pub use {syevd as syev, syevd as heev, syevd as heevd};

pub fn syevdj<T: Elem>(
    c: &Ctx,
    handle: rocblas_handle,
    evect: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    eigh(handle, c.form, evect, uplo, n, a, lda, d, None, info, batch)
}
pub use syevdj as heevdj;

pub fn syevj<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    esort: u32,
    evect: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    abstol: Re<T>,
    residual: Buf<Re<T>>,
    max_sweeps: i64,
    n_sweeps: Ints,
    w: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    let (vx, up) = (vectors(evect), upper(uplo));
    let sort = match esort {
        251 => Some(false),
        252 => Some(true),
        _ => None,
    };
    crate::ck!(
        handle,
        vx.is_some() && up.is_some() && sort.is_some(),
        n >= 0 && lda >= n.max(1) && max_sweeps > 0 && batch >= 0,
        (n == 0 || (has(&a) && has(&w))) && (batch == 0 || (has(&residual) && has(&n_sweeps) && has(&info)))
    );
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        set_ints(&run, n_sweeps, 1, 0, batch)?;
        if batch == 0 {
            return Ok(());
        }
        let pr = run.rptrs::<T>(&residual, batch)?;
        if n == 0 {
            for &p in &pr {
                put_real::<T>(&run, p, 0.0)?;
            }
            return Ok(());
        }
        let inf = info32(&mut run, batch);
        let (pa, pw, ps) = (run.ptrs(&a, batch)?, run.rptrs::<T>(&w, batch)?, run.iptrs(&n_sweeps, batch)?);
        let (vx, up, sort) = (vx.unwrap_or(false), up.unwrap_or(true), sort.unwrap_or(true));
        let tol: f64 = abstol.into();
        for j in 0..batch as usize {
            let r = nvx::syevj::<T>(
                &mut run,
                vx,
                up,
                n,
                pa[j],
                lda,
                pw[j],
                inf.addr(j as i64, 4),
                tol,
                max_sweeps as i32,
                sort,
            )?;
            put_real::<T>(&run, pr[j], r.residual)?;
            put_int(&run, &n_sweeps, ps[j], r.sweeps as i64)?;
        }
        copy_ints(&run, inf, info, 1, 0, batch)?;
        // cuSOLVER's info n + 1 (not converged) is rocSOLVER's 1
        fix_info(&run, info, batch, |x| if x > n { 1 } else { x })
    })())
}
pub use syevj as heevj;

/// Maps each problem's info through f (cuSOLVER's Jacobi codes to rocSOLVER's).
fn fix_info(run: &Run, info: Ints, batch: i64, f: impl Fn(i64) -> i64) -> Result<(), Status> {
    let pi = run.iptrs(&info, batch)?;
    for &p in &pi {
        let mut v = [0u8; 8];
        run.read(v.as_mut_ptr().cast(), p, info.elem())?;
        let x = if info.wide != 0 {
            i64::from_le_bytes(v)
        } else {
            i64::from(i32::from_le_bytes([v[0], v[1], v[2], v[3]]))
        };
        if f(x) != x {
            put_int(run, &info, p, f(x))?;
        }
    }
    Ok(())
}

/// The selected eigenpairs by cuSOLVER's syevdx: nev (device integers, or the host `h_nev`), W, and the vectors
/// copied from A into Z (or left in A when Z is none).
fn eighx<T: Elem>(
    handle: rocblas_handle,
    evect: u32,
    erange: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    nev: Result<Ints, *mut i32>,
    w: Buf<Re<T>>,
    z: Option<(Buf<T>, i64)>,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    let (vx, up, rk) = (vectors(evect), upper(uplo), erange_kind(erange));
    let vectors = vx.unwrap_or(false);
    let ldz = z.map_or(n.max(1), |z| z.1);
    crate::ck!(
        handle,
        vx.is_some() && up.is_some() && rk.is_some(),
        n >= 0
            && lda >= n.max(1)
            && batch >= 0
            && (!vectors || ldz >= n.max(1))
            && range_ok(rk, n, vl.into(), vu.into(), il, iu),
        (n == 0 || (has(&a) && has(&w)))
            && (batch == 0 || has(&info))
            && (nev.is_ok_and(|v| batch == 0 || has(&v)) || nev.is_err_and(|p| !p.is_null()))
            && z.is_none_or(|z| !vectors || n == 0 || has(&z.0))
            && (!vectors || n == 0 || ifail.is_null() || has(&ifail))
    );
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if let Ok(nev) = nev {
            set_ints(&run, nev, 1, 0, batch)?;
        }
        if vectors {
            set_ints(&run, ifail, n, 0, batch)?;
        }
        if n == 0 || batch == 0 {
            if let Err(h) = nev {
                // SAFETY: the caller's host pointer, checked.
                unsafe { *h = 0 };
            }
            return Ok(());
        }
        let inf = info32(&mut run, batch);
        let (pa, pw) = (run.ptrs(&a, batch)?, run.rptrs::<T>(&w, batch)?);
        let pn = match nev {
            Ok(v) => run.iptrs(&v, batch)?,
            Err(_) => vec![0; batch as usize],
        };
        let pz = match z {
            Some((z, _)) if vectors => run.ptrs(&z, batch)?,
            _ => vec![0; batch as usize],
        };
        let up = up.unwrap_or(true);
        for j in 0..batch as usize {
            let mut meig = 0i32;
            nvx::syevdx::<T>(
                &mut run,
                vectors,
                erange,
                up,
                n,
                pa[j],
                lda,
                vl,
                vu,
                il,
                iu,
                &mut meig,
                pw[j],
                inf.addr(j as i64, 4),
            )?;
            run.sync()?;
            match nev {
                Ok(v) => put_int(&run, &v, pn[j], meig as i64)?,
                // SAFETY: the caller's host pointer, checked.
                Err(h) => unsafe { *h = meig },
            }
            if pz[j] != 0 && meig > 0 {
                let (src, dst) = (Buf::<T>::new(pa[j] as _, 0), Buf::<T>::new(pz[j] as _, 0));
                lacpy(&run, n, meig as i64, src, lda, dst, ldz, 0, Ints::null(), 1)?;
            }
        }
        copy_ints(&run, inf, info, 1, 0, batch)
    })())
}

pub fn syevx<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    evect: u32,
    erange: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    _abstol: Re<T>,
    nev: Ints,
    w: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    eighx(handle, evect, erange, uplo, n, a, lda, vl, vu, il, iu, Ok(nev), w, Some((z, ldz)), ifail, info, batch)
}
pub use syevx as heevx;

pub fn syevdx<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    evect: u32,
    erange: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    nev: Ints,
    w: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    info: Ints,
    batch: i64,
) -> Status {
    let none = Ints::null();
    eighx(handle, evect, erange, uplo, n, a, lda, vl, vu, il, iu, Ok(nev), w, Some((z, ldz)), none, info, batch)
}
pub use syevdx as heevdx;

pub fn syevdx_inplace<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    evect: u32,
    erange: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    _abstol: Re<T>,
    h_nev: Ints,
    w: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    let h = h_nev.p as *mut i32;
    eighx(handle, evect, erange, uplo, n, a, lda, vl, vu, il, iu, Err(h), w, None, Ints::null(), info, batch)
}
pub use syevdx_inplace as heevdx_inplace;

// ---------------------------------------------------------------------------------------------------------------
// Drivers of the generalized eigenproblem, by cuSOLVER one problem at a time.

/// The checks the generalized drivers share; Some((itype, vectors, upper)).
fn gen_args(eform: u32, evect: u32, uplo: u32) -> Option<(i32, bool, bool)> {
    Some((itype(eform)?, vectors(evect)?, upper(uplo)?))
}

fn geig<T: Elem>(
    handle: rocblas_handle,
    eform: u32,
    evect: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    d: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    let g = gen_args(eform, evect, uplo);
    crate::ck!(
        handle,
        g.is_some(),
        n >= 0 && lda >= n.max(1) && ldb >= n.max(1) && batch >= 0,
        (n == 0 || (has(&a) && has(&b) && has(&d))) && (batch == 0 || has(&info))
    );
    let (it, vx, up) = g.unwrap_or((1, false, true));
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        let inf = info32(&mut run, batch);
        let (pa, pb, pd) = (run.ptrs(&a, batch)?, run.ptrs(&b, batch)?, run.rptrs::<T>(&d, batch)?);
        for j in 0..batch as usize {
            nvx::sygvd::<T>(&mut run, it, vx, up, n, pa[j], lda, pb[j], ldb, pd[j], inf.addr(j as i64, 4))?;
        }
        copy_ints(&run, inf, info, 1, 0, batch)
    })())
}

pub fn sygvd<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    eform: u32,
    evect: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    d: Buf<Re<T>>,
    _e: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    geig(handle, eform, evect, uplo, n, a, lda, b, ldb, d, info, batch)
}
pub use {sygvd as sygv, sygvd as hegv, sygvd as hegvd};

pub fn sygvdj<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    eform: u32,
    evect: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    d: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    geig(handle, eform, evect, uplo, n, a, lda, b, ldb, d, info, batch)
}
pub use sygvdj as hegvdj;

pub fn sygvj<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    eform: u32,
    evect: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    abstol: Re<T>,
    residual: Buf<Re<T>>,
    max_sweeps: i64,
    n_sweeps: Ints,
    w: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    let g = gen_args(eform, evect, uplo);
    crate::ck!(
        handle,
        g.is_some(),
        n >= 0 && lda >= n.max(1) && ldb >= n.max(1) && max_sweeps > 0 && batch >= 0,
        (n == 0 || (has(&a) && has(&b) && has(&w))) && (batch == 0 || (has(&info) && has(&residual) && has(&n_sweeps)))
    );
    let (it, vx, up) = g.unwrap_or((1, false, true));
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        set_ints(&run, n_sweeps, 1, 0, batch)?;
        if batch == 0 {
            return Ok(());
        }
        let pr = run.rptrs::<T>(&residual, batch)?;
        if n == 0 {
            for &p in &pr {
                put_real::<T>(&run, p, 0.0)?;
            }
            return Ok(());
        }
        let inf = info32(&mut run, batch);
        let (pa, pb, pw) = (run.ptrs(&a, batch)?, run.ptrs(&b, batch)?, run.rptrs::<T>(&w, batch)?);
        let ps = run.iptrs(&n_sweeps, batch)?;
        let tol: f64 = abstol.into();
        for j in 0..batch as usize {
            let r = nvx::sygvj::<T>(
                &mut run,
                it,
                vx,
                up,
                n,
                pa[j],
                lda,
                pb[j],
                ldb,
                pw[j],
                inf.addr(j as i64, 4),
                tol,
                max_sweeps as i32,
            )?;
            put_real::<T>(&run, pr[j], r.residual)?;
            put_int(&run, &n_sweeps, ps[j], r.sweeps as i64)?;
        }
        copy_ints(&run, inf, info, 1, 0, batch)?;
        // cuSOLVER's n + 1 (Jacobi not converged) is rocSOLVER's 1, its i <= n (B's minor of order i not positive
        // definite) rocSOLVER's n + i
        fix_info(&run, info, batch, |x| {
            if x == n + 1 {
                1
            } else if x >= 1 && x <= n {
                n + x
            } else {
                x
            }
        })
    })())
}
pub use sygvj as hegvj;

/// sygvx, sygvdx and sygvdx_inplace by cuSOLVER's sygvdx.
fn geigx<T: Elem>(
    handle: rocblas_handle,
    eform: u32,
    evect: u32,
    erange: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    nev: Result<Ints, *mut i32>,
    w: Buf<Re<T>>,
    z: Option<(Buf<T>, i64)>,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    let (g, rk) = (gen_args(eform, evect, uplo), erange_kind(erange));
    let (it, vectors, up) = g.unwrap_or((1, false, true));
    let ldz = z.map_or(n.max(1), |z| z.1);
    crate::ck!(
        handle,
        g.is_some() && rk.is_some(),
        n >= 0
            && lda >= n.max(1)
            && ldb >= n.max(1)
            && batch >= 0
            && (!vectors || ldz >= n.max(1))
            && range_ok(rk, n, vl.into(), vu.into(), il, iu),
        (n == 0 || (has(&a) && has(&b) && has(&w)))
            && (batch == 0 || has(&info))
            && (nev.is_ok_and(|v| batch == 0 || has(&v)) || nev.is_err_and(|p| !p.is_null()))
            && z.is_none_or(|z| !vectors || n == 0 || has(&z.0))
    );
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if let Ok(nev) = nev {
            set_ints(&run, nev, 1, 0, batch)?;
        }
        if vectors {
            set_ints(&run, ifail, n, 0, batch)?;
        }
        if n == 0 || batch == 0 {
            if let Err(h) = nev {
                // SAFETY: the caller's host pointer, checked.
                unsafe { *h = 0 };
            }
            return Ok(());
        }
        let inf = info32(&mut run, batch);
        let (pa, pb, pw) = (run.ptrs(&a, batch)?, run.ptrs(&b, batch)?, run.rptrs::<T>(&w, batch)?);
        let pn = match nev {
            Ok(v) => run.iptrs(&v, batch)?,
            Err(_) => vec![0; batch as usize],
        };
        let pz = match z {
            Some((z, _)) if vectors => run.ptrs(&z, batch)?,
            _ => vec![0; batch as usize],
        };
        for j in 0..batch as usize {
            let mut meig = 0i32;
            nvx::sygvdx::<T>(
                &mut run,
                it,
                vectors,
                erange,
                up,
                n,
                pa[j],
                lda,
                pb[j],
                ldb,
                vl,
                vu,
                il,
                iu,
                &mut meig,
                pw[j],
                inf.addr(j as i64, 4),
            )?;
            run.sync()?;
            match nev {
                Ok(v) => put_int(&run, &v, pn[j], meig as i64)?,
                // SAFETY: the caller's host pointer, checked.
                Err(h) => unsafe { *h = meig },
            }
            if pz[j] != 0 && meig > 0 {
                let (src, dst) = (Buf::<T>::new(pa[j] as _, 0), Buf::<T>::new(pz[j] as _, 0));
                lacpy(&run, n, meig as i64, src, lda, dst, ldz, 0, Ints::null(), 1)?;
            }
        }
        copy_ints(&run, inf, info, 1, 0, batch)
    })())
}

pub fn sygvx<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    eform: u32,
    evect: u32,
    erange: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    _abstol: Re<T>,
    nev: Ints,
    w: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    geigx(
        handle,
        eform,
        evect,
        erange,
        uplo,
        n,
        a,
        lda,
        b,
        ldb,
        vl,
        vu,
        il,
        iu,
        Ok(nev),
        w,
        Some((z, ldz)),
        ifail,
        info,
        batch,
    )
}
pub use sygvx as hegvx;

pub fn sygvdx<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    eform: u32,
    evect: u32,
    erange: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    nev: Ints,
    w: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    info: Ints,
    batch: i64,
) -> Status {
    geigx(
        handle,
        eform,
        evect,
        erange,
        uplo,
        n,
        a,
        lda,
        b,
        ldb,
        vl,
        vu,
        il,
        iu,
        Ok(nev),
        w,
        Some((z, ldz)),
        Ints::null(),
        info,
        batch,
    )
}
pub use sygvdx as hegvdx;

pub fn sygvdx_inplace<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    eform: u32,
    evect: u32,
    erange: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    vl: Re<T>,
    vu: Re<T>,
    il: i64,
    iu: i64,
    _abstol: Re<T>,
    h_nev: Ints,
    w: Buf<Re<T>>,
    info: Ints,
    batch: i64,
) -> Status {
    let h = h_nev.p as *mut i32;
    geigx(
        handle,
        eform,
        evect,
        erange,
        uplo,
        n,
        a,
        lda,
        b,
        ldb,
        vl,
        vu,
        il,
        iu,
        Err(h),
        w,
        None,
        Ints::null(),
        info,
        batch,
    )
}
pub use sygvdx_inplace as hegvdx_inplace;
