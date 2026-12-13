//! Eigenproblems: the symmetric tridiagonal routines (sterf, steqr, stedc, stedcj, stedcx, stebz, stein), the
//! bidiagonal SVD ones (bdsqr, bdsvdx), and the drivers of the Hermitian eigenproblem (syev*, heev*) and of the
//! generalized Hermitian-definite one (sygv*, hegv*).

use super::aux::{Alg, hybrid};
use super::blk;
use super::common::*;
use super::hybrid as host;
use super::qr::{itype, sygs2_run};
use super::stedc as dc;
use super::stedcj as dcj;
use super::stedcx as dcx;
use crate::Ctx;
use crate::run::{EIG, Sizes};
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
    let run = crate::start!(handle, 0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n <= 1 || batch == 0 {
            return Ok(());
        }
        if hybrid(handle, Alg::Sterf) {
            return host::sterf::<T>(&run, n, d, e, info, batch);
        }
        dc::sterf::<T>(&run, n, d, e, info, batch)
    })())
}

/// steqr (0), stedc (1) and stedcj (2) as rocSOLVER runs them. steqr: sterf's kernel without vectors, else the
/// steqr kernel (or, in steqr's hybrid mode, the host's run_steqr_hybrid). stedc: sterf without vectors (the host's
/// in sterf's hybrid mode), steqr below [`dc::STEDC_MIN_DC_SIZE`] (hybrid as steqr's), else divide and conquer.
fn tridiag<T: Elem>(
    which: u8,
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
        n >= 0 && (!vectors || ldc >= n),
        (n == 0 || has(&d)) && (n <= 1 || has(&e)) && (!vectors || n == 0 || has(&c)) && has(&info)
    );
    let ev = ev.unwrap_or(0);
    // stedcj: rocSOLVER's divide and conquer for every n > 1, with or without vectors; without them C is not
    // referenced (rocSOLVER's local_gemm multiplies a C given at ldc >= n there, which stedc documents unreferenced)
    if which == 2 {
        let kind = if vectors { ev } else { 0 };
        let mut sz = Sizes::default();
        dcj::stedcj_size::<T>(&mut sz, n, batch);
        let mut run = crate::start!(handle, sz.0);
        return st((|| {
            set_ints(&run, info, 1, 0, batch)?;
            if n == 0 || batch == 0 {
                return Ok(());
            }
            if n == 1 {
                // rocSOLVER's reset_batch_info: C = 1
                return if vectors { dc::ident(&run, 1, c, ldc, batch) } else { Ok(()) };
            }
            dcj::stedcj::<T>(&mut run, kind, n, d, e, c, ldc, info, batch)
        })());
    }
    let divide = which != 0 && vectors && n >= dc::STEDC_MIN_DC_SIZE;
    // steqr without vectors launches sterf's kernel in either mode
    let host = n > 1
        && !divide
        && match (which, vectors) {
            (0, true) | (1, true) => hybrid(handle, Alg::Steqr),
            (1, false) => hybrid(handle, Alg::Sterf),
            _ => false,
        };
    let mut sz = Sizes::default();
    if host {
        sz.work::<Re<T>>(3 * n, batch);
    } else if divide {
        dc::stedc_size::<T>(&mut sz, ev, n, batch);
    } else if vectors {
        dc::steqr_size::<T>(&mut sz, n, batch);
    }
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        if n == 1 {
            // rocSOLVER's reset_batch_info: C = 1
            return if vectors { dc::ident(&run, 1, c, ldc, batch) } else { Ok(()) };
        }
        if !vectors {
            return if host {
                host::sterf::<T>(&run, n, d, e, info, batch)
            } else {
                dc::sterf::<T>(&run, n, d, e, info, batch)
            };
        }
        if host {
            let w = run.work::<Re<T>>(3 * n, batch);
            if ev == 2 {
                dc::ident(&run, n, c, ldc, batch)?;
            }
            return host::steqr::<T>(&run, n, d, e, c, ldc, info, w.addr(0, size_of::<Re<T>>()), batch);
        }
        if divide {
            return dc::stedc::<T>(&mut run, ev, n, d, e, c, ldc, info, batch);
        }
        dc::steqr::<T>(&mut run, ev == 2, n, d, e, c, ldc, info, batch)
    })())
}

macro_rules! tridiag {
    ($($name:ident = $which:literal),*) => {$(
        pub fn $name<T: Elem>(_: &Ctx, handle: rocblas_handle, evect: u32, n: i64, d: Buf<Re<T>>, e: Buf<Re<T>>,
                              c: Buf<T>, ldc: i64, info: Ints, batch: i64) -> Status {
            tridiag::<T>($which, handle, evect, n, d, e, c, ldc, info, batch)
        }
    )*};
}
tridiag!(steqr = 0, stedc = 1, stedcj = 2);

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

/// rocsolver_stedcx_impl: rocSOLVER's argument checks (C required, and ldc >= n with vectors), then
/// [`dcx::stedcx`].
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
    crate::ck!(
        handle,
        ev.is_some() && rk.is_some(),
        n >= 0 && (ev == Some(0) || ldc >= n) && x_range_ok(rk, n, vl.into(), vu.into(), il, iu),
        (n == 0 || (has(&d) && has(&w) && has(&c))) && (n <= 1 || has(&e)) && has(&info) && has(&nev)
    );
    let arrays = c.arr != 0;
    let mut sz = Sizes::default();
    blk::sizes::<T>(&mut sz, batch, arrays, 0, 0);
    dcx::stedcx_size::<T>(&mut sz, n, batch);
    let mut run = crate::start!(handle, sz.0);
    let (mut ex, _) = blk::take::<T>(&mut run, batch, arrays, 0, 0);
    let (ev, rk) = (ev.unwrap_or(0), rk.unwrap_or(0));
    let (vl, vu): (f64, f64) = (vl.into(), vu.into());
    st(dcx::stedcx::<T>(&mut ex, ev, rk, n, vl, vu, il, iu, d, e, nev, w, c, ldc, info, batch))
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
    let bytes = stebz_bytes::<Re<T>>(n);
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
    let bytes = stein_bytes::<Re<T>>(n);
    let mut sz = Sizes::default();
    sz.work::<u8>(bytes, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 {
            return Ok(());
        }
        let wk = run.work::<u8>(bytes, batch);
        run.launch(&EIG, "stein", T::P, batch, &args![n, d, e, nev, w, iblock, isplit, z, ldz, ifail, info, wk, batch])
    })())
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
    let mut sz = Sizes::default();
    sz.work::<Re<T>>(4 * n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 {
            return Ok(());
        }
        let wk = run.work::<Re<T>>(4 * n, batch);
        let up = up.unwrap_or(true);
        // rocSOLVER's bdsqr waits for the device in its iteration (n > 1): under stream capture it fails with the
        // status of its failed HIP call
        if n > 1 {
            run.no_capture()?;
        }
        if n > 1 && hybrid(handle, Alg::Bdsqr) {
            let w = wk.addr(0, size_of::<Re<T>>());
            return host::bdsqr::<T>(&mut run, up, n, nv, nu, nc, d, e, v, ldv, u, ldu, c, ldc, info, w, batch);
        }
        let up = up as i32;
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
    let vect_ = vect.unwrap_or(false);
    // rocsolver_bdsvdx_argCheck's sizes
    let sizes = n >= 0
        && (if vect_ { ldz >= 2 * n } else { ldz >= 1 })
        && match sr {
            Some(1) => vlf >= 0.0 && vlf < vuf,
            Some(2) => !(iu > n || (n > 0 && il > iu)) && il >= 1 && iu >= 0,
            _ => true,
        };
    crate::ck!(
        handle,
        up.is_some() && sr.is_some() && vect.is_some(),
        sizes,
        (n == 0 || (has(&d) && has(&s)))
            && (n <= 1 || has(&e))
            && has(&nsv)
            && has(&info)
            && (!vect_ || n == 0 || (has(&z) && has(&ifail)))
    );
    let mut sz = Sizes::default();
    bdsvdx_size::<Re<T>>(&mut sz, n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        let (up, sr) = (up.unwrap_or(true), sr.unwrap_or(0));
        let z = if vect_ { z.cast::<Re<T>>() } else { Buf::null() };
        bdsvdx_run::<Re<T>>(&mut run, up, vect_, sr, n, d, e, vlf, vuf, il, iu, nsv, s, z, ldz, ifail, info, batch)
    })())
}

/// The workspace of [`bdsvdx_run`].
pub fn bdsvdx_size<R: Elem>(sz: &mut Sizes, n: i64, batch: i64) {
    let nt = 2 * n;
    let scratch = stebz_bytes::<R>(nt).max(stein_bytes::<R>(nt)).max(8 * nt);
    sz.work::<R>(nt, batch).work::<R>(nt, batch).work::<R>(nt, batch);
    sz.work::<i32>(nt, batch).work::<i32>(nt, batch).work::<i32>(1, batch).work::<u8>(scratch, batch);
}

/// rocsolver_bdsvdx_template (n > 0, info zero) on the real bidiagonal (d, e): the eigenvalues of its 2n x 2n
/// Golub-Kahan tridiagonal by rocSOLVER's bisection (stebz: (-vu, -vl] for a value range `sr` 1, else indices
/// il..iu, 1..n for all, ordered by block with vectors and entirely without), with vectors (z non-null) their
/// inverse iteration (stein) and syevx's sort; then S = -eigenvalues (nsv at most n) and z's columns rearranged
/// into U above V.
pub fn bdsvdx_run<R: Elem>(
    run: &mut Run,
    up: bool,
    vect: bool,
    sr: i32,
    n: i64,
    d: Buf<R>,
    e: Buf<R>,
    vl: f64,
    vu: f64,
    il: i64,
    iu: i64,
    nsv: Ints,
    s: Buf<R>,
    z: Buf<R>,
    ldz: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Result<(), Status> {
    let nt = 2 * n;
    let scratch = stebz_bytes::<R>(nt).max(stein_bytes::<R>(nt)).max(8 * nt);
    let (dt, et, stmp) = (run.work::<R>(nt, batch), run.work::<R>(nt, batch), run.work::<R>(nt, batch));
    let (iblock, isplit): (Ints, Ints) = (run.work::<i32>(nt, batch).cast(), run.work::<i32>(nt, batch).cast());
    let nsplit: Ints = run.work::<i32>(1, batch).cast();
    let wk = run.work::<u8>(scratch, batch);
    let rp = R::P;
    run.launch(&EIG, "bdsvdx_tgk", rp, batch, &args![n, d, e, dt, et, batch])?;
    let (rk, order) = (if sr == 1 { 1i32 } else { 2 }, if vect { 0i32 } else { 1 });
    let (vlt, vut) = if sr == 1 { (-vu, -vl) } else { (0.0, 0.0) };
    let (ilt, iut) = if sr == 2 { (il, iu) } else { (1, n) };
    let abstol = 0.0f64;
    run.launch(
        &EIG,
        "stebz",
        rp,
        batch,
        &args![rk, order, nt, vlt, vut, ilt, iut, abstol, dt, et, nsv, nsplit, stmp, iblock, isplit, info, wk, batch],
    )?;
    if vect {
        run.launch(
            &EIG,
            "stein",
            rp,
            batch,
            &args![nt, dt, et, nsv, stmp, iblock, isplit, z, ldz, ifail, info, wk, batch],
        )?;
        run.launch(&EIG, "syevx_sort", rp, batch, &args![nt, nsv, stmp, z, ldz, ifail, info, wk, batch])?;
    }
    let (upper, v) = (up as i32, vect as i32);
    run.launch(&EIG, "bdsvdx_fin", rp, batch, &args![upper, v, n, nsv, s, z, ldz, stmp, batch])
}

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

/// Whether syev (`drv` 0), syevd (1) or syevdj (2) runs its tridiagonal eigensolver on the host: rocSOLVER's syev
/// runs sterf (without vectors) or steqr (with them) in their hybrid modes, syevd sterf without vectors in sterf's
/// hybrid mode, syevdj neither.
pub fn eig_on_host(handle: rocblas_handle, drv: u8, vectors: bool, n: i64) -> bool {
    n > 1
        && match (drv, vectors) {
            (0 | 1, false) => hybrid(handle, Alg::Sterf),
            (0, true) => hybrid(handle, Alg::Steqr),
            _ => false,
        }
}

/// The workspace of [`eig_kernels`] (`e`: whether it needs its own e).
pub fn eig_kernels_size<T: Elem>(sz: &mut Sizes, drv: u8, vx: bool, n: i64, e: bool, arrays: bool, batch: i64) {
    let (ws, tmp) = trd_ws(n);
    blk::sizes::<T>(sz, batch, arrays, ws, tmp);
    sz.work::<T>(3 * n, batch).work::<Re<T>>(3 * n, batch);
    if e {
        sz.work::<Re<T>>(n, batch);
    }
    match drv {
        0 if vx => dc::steqr_size::<T>(sz, n, batch),
        1 => {
            sz.work::<T>(n * n, batch);
            dc::stedc_size::<T>(sz, 2, n, batch);
        }
        2 if !vx || n < SYEVDJ_MIN_DC_SIZE => {
            sz.work::<Re<T>>(1, batch).work::<i32>(1, batch).work::<i32>(1, batch);
            super::jacobi::syevj_size::<T>(sz, vx, n, batch);
        }
        2 => {
            sz.work::<T>(n * n, batch);
            super::stedcj::stedcj_size::<T>(sz, n, batch);
        }
        _ => {}
    }
}

/// rocSOLVER's SYEVDJ_MIN_DC_SIZE: below it, and without vectors, syevdj is syevj.
const SYEVDJ_MIN_DC_SIZE: i64 = 16;

/// The blocked workspace (elements of T per problem, temporaries) of sytrd, orgtr and ormtr of order n.
fn trd_ws(n: i64) -> (i64, i64) {
    let ws = blk::sytrd_ws(n).max(blk::org_ws(n, n) + blk::shift_ws(n)).max(blk::orm_ws(n, n));
    (ws, blk::org_tmp(n, n).max(blk::orm_tmp(n, n)))
}

/// rocsolver_syev_heev_template (`drv` 0) and rocsolver_syevd_heevd_template (1) after the info reset: for n = 1
/// syev_scalar_case; else the tridiagonal reduction (sytrd, blocked as rocSOLVER's), then syev's orgtr and steqr with vectors, sterf
/// without, or syevd's stedc of the tridiagonal into W, ormtr of W and W copied into A with vectors (sterf
/// without vectors in sterf's hybrid mode). sterf and steqr run on the host in their hybrid modes; `drv` 2
/// (syevdj) is orgtr with vectors and the implicit QL kernel. info must be zero.
pub fn eig_kernels<T: Elem>(
    run: &mut Run,
    handle: rocblas_handle,
    drv: u8,
    vx: bool,
    up: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Option<Buf<Re<T>>>,
    info: Ints,
    batch: i64,
) -> Result<(), Status> {
    let (ws, tmp) = trd_ws(n);
    let (mut ex, bw) = blk::take::<T>(run, batch, a.arr != 0, ws, tmp);
    let tau = ex.run.work::<T>(3 * n, batch);
    let w = ex.run.work::<Re<T>>(3 * n, batch);
    let e = match e {
        Some(e) => e,
        None => ex.run.work::<Re<T>>(n, batch),
    };
    if n == 1 {
        return ex.run.launch(&EIG, "syev_scalar", T::P, batch, &args![vx as i32, a, d, batch]);
    }
    if drv == 2 && (!vx || n < SYEVDJ_MIN_DC_SIZE) {
        // syevj (ascending, abstol 0, 20 sweeps), its residual and sweeps in the workspace
        let res = ex.run.work::<Re<T>>(1, batch).addr(0, size_of::<Re<T>>());
        let swp = ex.run.work::<i32>(1, batch).addr(0, 4);
        let iw: Ints = ex.run.work::<i32>(1, batch).cast();
        let x = super::jacobi::Jac { a, lda, w: d, residual: res, n_sweeps: swp, info: iw.addr(0, 4) };
        super::jacobi::syevj_run(ex.run, true, vx, up, n, x, 0.0, 20, batch)?;
        return copy_ints(ex.run, iw, info, 1, 0, batch);
    }
    blk::sytrd(&mut ex, up, n, a, lda, d, e, tau, bw)?;
    let wa = w.addr(0, size_of::<Re<T>>());
    match drv {
        0 if !vx => {
            if hybrid(handle, Alg::Sterf) {
                host::sterf::<T>(ex.run, n, d, e, info, batch)
            } else {
                dc::sterf::<T>(ex.run, n, d, e, info, batch)
            }
        }
        0 => {
            blk::orgtr(&mut ex, up, n, a, lda, tau, bw)?;
            if hybrid(handle, Alg::Steqr) {
                host::steqr::<T>(ex.run, n, d, e, a, lda, info, wa, batch)
            } else {
                dc::steqr::<T>(ex.run, false, n, d, e, a, lda, info, batch)
            }
        }
        1 if !vx && hybrid(handle, Alg::Sterf) => host::sterf::<T>(ex.run, n, d, e, info, batch),
        1 => {
            let wv = ex.run.work::<T>(n * n, batch);
            if n < dc::STEDC_MIN_DC_SIZE && hybrid(handle, Alg::Steqr) {
                dc::ident(ex.run, n, wv, n, batch)?;
                host::steqr::<T>(ex.run, n, d, e, wv, n, info, wa, batch)?;
            } else {
                dc::stedc::<T>(ex.run, 2, n, d, e, wv, n, info, batch)?;
            }
            if !vx {
                return Ok(());
            }
            blk::ormtr(&mut ex, true, up, b'N', n, n, a, lda, tau, wv, n, bw)?;
            lacpy(ex.run, n, n, wv, n, a, lda, 0, Ints::null(), batch)
        }
        _ => {
            // syevdj with vectors from SYEVDJ_MIN_DC_SIZE: stedcj of the tridiagonal into W, ormtr, the copy
            let wv = ex.run.work::<T>(n * n, batch);
            super::stedcj::stedcj::<T>(ex.run, 2, n, d, e, wv, n, info, batch)?;
            blk::ormtr(&mut ex, true, up, b'N', n, n, a, lda, tau, wv, n, bw)?;
            lacpy(ex.run, n, n, wv, n, a, lda, 0, Ints::null(), batch)
        }
    }
}

/// All eigenvalues (ascending, into d) and optionally eigenvectors (into A) of each problem by rocSOLVER's steps
/// ([`eig_kernels`]).
fn eigh<T: Elem>(
    handle: rocblas_handle,
    _form: u8,
    drv: u8,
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
    let mut sz = Sizes::default();
    eig_kernels_size::<T>(&mut sz, drv, vx, n, e.is_none(), a.arr != 0, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        eig_kernels(&mut run, handle, drv, vx, up, n, a, lda, d, e, info, batch)
    })())
}

macro_rules! syev {
    ($($name:ident = $drv:literal),*) => {$(
        pub fn $name<T: Elem>(c: &Ctx, handle: rocblas_handle, evect: u32, uplo: u32, n: i64, a: Buf<T>, lda: i64,
                              d: Buf<Re<T>>, e: Buf<Re<T>>, info: Ints, batch: i64) -> Status {
            eigh(handle, c.form, $drv, evect, uplo, n, a, lda, d, Some(e), info, batch)
        }
    )*};
}
syev!(syev = 0, syevd = 1);
pub use {syev as heev, syevd as heevd};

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
    eigh(handle, c.form, 2, evect, uplo, n, a, lda, d, None, info, batch)
}
pub use syevdj as heevdj;

/// The selected eigenpairs by rocSOLVER's syevdx steps: nev on the device, or for the `_inplace` form on the host
/// (`h_nev`) with the vectors in A.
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
    // rocSOLVER's syevdx steps, all on the device (sytrd; with vectors from SYEVDX_MIN_DC_SIZE on stedcx and ormtr,
    // otherwise stebz with abstol 0, and with vectors stein, ormtr and the sort); the `_inplace` form puts the
    // vectors into A and copies nev to the host
    let zero = <Re<T> as Elem>::mk(0.0, 0.0);
    // the `_inplace` form's workspace holds the device nev and the copy of A whether or not h_nev is given (a size
    // query passes none), as rocSOLVER's `_inplace` getMemorySize sizes them
    let (nevs, h_nev) = match nev {
        Ok(v) => (v, None),
        Err(h) => (Ints::null(), Some(h)),
    };
    let inplace = h_nev.is_some() && vectors;
    let (z, ldz) = if inplace { (a, lda) } else { z.unwrap_or((Buf::null(), 1)) };
    let x =
        Evx { vectors, inplace, dc: true, up: up.unwrap_or(true), rk: rk.unwrap_or(0), vl, vu, il, iu, abstol: zero };
    syevx_run(handle, &x, n, a, lda, nevs, w, z, ldz, None, info, h_nev, batch)
}

/// Copies each problem's nev to the host array `h_nev` (none when null), waiting for the stream.
fn read_nev(run: &Run, nev: Ints, h_nev: *mut i32, batch: i64) -> Result<(), Status> {
    if h_nev.is_null() {
        return Ok(());
    }
    for (j, &p) in run.iptrs(&nev, batch)?.iter().enumerate() {
        let mut v = 0i32;
        run.read((&raw mut v).cast(), p, 4)?;
        // SAFETY: the caller's host array of `batch` integers.
        unsafe { *h_nev.add(j) = v };
    }
    Ok(())
}

/// rocSOLVER's size check of syevx's and sygvx's range: vl < vu, or il >= 1, iu >= 0, iu <= n and il <= iu when
/// n > 0.
fn x_range_ok(kind: Option<i32>, n: i64, vl: f64, vu: f64, il: i64, iu: i64) -> bool {
    match kind {
        Some(1) => vl < vu,
        Some(2) => il >= 1 && iu >= 0 && iu <= n && (n == 0 || il <= iu),
        _ => true,
    }
}

/// The parameters of `evx`.
struct Evx<R> {
    vectors: bool,
    /// The `_inplace` forms: the vectors go into A (z), the reduced A copied to a workspace for ormtr first.
    inplace: bool,
    /// syevdx's eigensolver: stedcx with vectors from SYEVDX_MIN_DC_SIZE on (stebz and stein otherwise).
    dc: bool,
    up: bool,
    rk: i32,
    vl: R,
    vu: R,
    il: i64,
    iu: i64,
    abstol: R,
}

impl<R> Evx<R> {
    /// Whether the eigenpairs of order n come from stedcx (rocSOLVER's syevdx with vectors from
    /// SYEVDX_MIN_DC_SIZE on).
    fn divide(&self, n: i64) -> bool {
        self.dc && self.vectors && n >= dcx::SYEVDX_MIN_DC_SIZE
    }
}

/// The bytes of stebz's kernel workspace.
fn stebz_bytes<R>(n: i64) -> i64 {
    let r = size_of::<R>();
    carved(&[(n, r), (n, r), (4 * n, r), (n, r), (n, r), (4 * n, 8), (n, 8), (n, 8), (n, 8), (n, 8), (n, 8)])
}

/// The bytes of stein's kernel workspace.
fn stein_bytes<R>(n: i64) -> i64 {
    carved(&[(5 * n, size_of::<R>()), (n, 8)])
}

/// The workspace of `evx`.
fn evx_size<T: Elem>(sz: &mut Sizes, inplace: bool, divide: bool, n: i64, arrays: bool, batch: i64) {
    let (ws, tmp) = trd_ws(n);
    blk::sizes::<T>(sz, batch, arrays, ws, tmp);
    let scratch = stebz_bytes::<Re<T>>(n).max(stein_bytes::<Re<T>>(n)).max(8 * n);
    sz.work::<T>(3 * n, batch).work::<Re<T>>(n, batch).work::<Re<T>>(n, batch);
    sz.work::<i32>(n, batch).work::<i32>(n, batch).work::<i32>(1, batch).work::<i32>(1, batch);
    sz.work::<u8>(scratch, batch);
    if inplace {
        sz.work::<T>(n * n, batch);
    }
    if divide {
        dcx::stedcx_size::<T>(sz, n, batch);
    }
}

/// rocSOLVER's syevx on each problem (n > 0): A to tridiagonal form (sytrd), the eigenvalues by bisection with
/// abstol (stebz; ordered by block when vectors are wanted, entirely otherwise), and with vectors their inverse
/// iteration (stein), Q applied to the h_nev = (index range ? iu - il + 1 : n) first columns of Z (ormtr) and the
/// eigenpairs sorted ascending with ifail renumbered. With `x.dc` (syevdx) and vectors from SYEVDX_MIN_DC_SIZE on,
/// the eigenpairs of the tridiagonal come from stedcx (evect tridiagonal, into Z) instead, then ormtr. Returns the
/// per-problem info (stedcx's or stein's with vectors, stebz's otherwise) in the workspace.
fn evx<T: Elem>(
    run: &mut Run,
    x: &Evx<Re<T>>,
    n: i64,
    a: Buf<T>,
    lda: i64,
    nev: Ints,
    w: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    ifail: Ints,
    batch: i64,
) -> Result<Ints, Status> {
    let scratch = stebz_bytes::<Re<T>>(n).max(stein_bytes::<Re<T>>(n)).max(8 * n);
    let (ws, tmp) = trd_ws(n);
    let (mut ex, bw) = blk::take::<T>(run, batch, a.arr != 0, ws, tmp);
    let run = &mut *ex.run;
    let tau = run.work::<T>(3 * n, batch);
    let (d, e) = (run.work::<Re<T>>(n, batch), run.work::<Re<T>>(n, batch));
    let (iblock, isplit): (Ints, Ints) = (run.work::<i32>(n, batch).cast(), run.work::<i32>(n, batch).cast());
    let (nsplit, iinfo): (Ints, Ints) = (run.work::<i32>(1, batch).cast(), run.work::<i32>(1, batch).cast());
    let wk = run.work::<u8>(scratch, batch);
    blk::sytrd(&mut ex, x.up, n, a, lda, d, e, tau, bw)?;
    let run = &mut *ex.run;
    let (a, lda) = if x.inplace {
        let c = run.work::<T>(n * n, batch);
        lacpy(run, n, n, a, lda, c, n, 0, Ints::null(), batch)?;
        (c, n)
    } else {
        (a, lda)
    };
    let order = if x.vectors { 0i32 } else { 1 };
    let (vl, vu, abstol): (f64, f64, f64) = (x.vl.into(), x.vu.into(), x.abstol.into());
    let (rk, il, iu) = (x.rk, x.il, x.iu);
    if x.divide(n) {
        // syevdx's divide and conquer: the tridiagonal's selected eigenpairs into Z (stedcx with evect
        // tridiagonal), then Q applied to its h_nev first columns
        dcx::stedcx::<T>(&mut ex, 2, rk, n, vl, vu, il, iu, d, e, nev, w, z, ldz, iinfo, batch)?;
        let hn = if rk == 2 { iu - il + 1 } else { n };
        blk::ormtr(&mut ex, true, x.up, b'N', n, hn, a, lda, tau, z, ldz, bw)?;
        return Ok(iinfo);
    }
    run.launch(
        &EIG,
        "stebz",
        <Re<T> as Elem>::P,
        batch,
        &args![rk, order, n, vl, vu, il, iu, abstol, d, e, nev, nsplit, w, iblock, isplit, iinfo, wk, batch],
    )?;
    if x.vectors {
        run.launch(
            &EIG,
            "stein",
            T::P,
            batch,
            &args![n, d, e, nev, w, iblock, isplit, z, ldz, ifail, iinfo, wk, batch],
        )?;
        let hn = if rk == 2 { iu - il + 1 } else { n };
        blk::ormtr(&mut ex, true, x.up, b'N', n, hn, a, lda, tau, z, ldz, bw)?;
        ex.run.launch(&EIG, "syevx_sort", T::P, batch, &args![n, nev, w, z, ldz, ifail, iinfo, wk, batch])?;
    }
    Ok(iinfo)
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
    abstol: Re<T>,
    nev: Ints,
    w: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    let (vx, up, rk) = (vectors(evect), upper(uplo), erange_kind(erange));
    let vectors = vx.unwrap_or(false);
    crate::ck!(
        handle,
        vx.is_some() && up.is_some() && rk.is_some(),
        n >= 0 && lda >= n && (!vectors || ldz >= n) && batch >= 0 && x_range_ok(rk, n, vl.into(), vu.into(), il, iu),
        (n == 0 || (has(&a) && has(&w)))
            && (batch == 0 || (has(&nev) && has(&info)))
            && (!vectors || n == 0 || (has(&z) && has(&ifail)))
    );
    let x =
        Evx { vectors, inplace: false, dc: false, up: up.unwrap_or(true), rk: rk.unwrap_or(0), vl, vu, il, iu, abstol };
    syevx_run(handle, &x, n, a, lda, nev, w, z, ldz, Some(ifail), info, None, batch)
}

/// syevx's steps ([`evx`]) for checked arguments; `ifail` None takes workspace for it, `h_nev` Some (the `_inplace`
/// forms; null in a size query) takes it for the device nev, copied to the host array.
fn syevx_run<T: Elem>(
    handle: rocblas_handle,
    x: &Evx<Re<T>>,
    n: i64,
    a: Buf<T>,
    lda: i64,
    nev: Ints,
    w: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    ifail: Option<Ints>,
    info: Ints,
    h_nev: Option<*mut i32>,
    batch: i64,
) -> Status {
    let mut sz = Sizes::default();
    if h_nev.is_some() {
        sz.work::<i32>(1, batch);
    }
    if ifail.is_none() {
        sz.work::<i32>(n, batch);
    }
    evx_size::<T>(&mut sz, x.inplace, x.divide(n), n, a.arr != 0, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        let nev = if h_nev.is_none() { nev } else { run.work::<i32>(1, batch).cast() };
        (|| {
            set_ints(&run, info, 1, 0, batch)?;
            if n == 0 || batch == 0 {
                return set_ints(&run, nev, 1, 0, batch);
            }
            let ifail = match ifail {
                Some(f) => f,
                None => run.work::<i32>(n, batch).cast(),
            };
            let iinfo = evx(&mut run, x, n, a, lda, nev, w, z, ldz, ifail, batch)?;
            copy_ints(&run, iinfo, info, 1, 0, batch)
        })()?;
        read_nev(&run, nev, h_nev.unwrap_or(std::ptr::null_mut()), batch)
    })())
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

/// sygv (`drv` 0), sygvd (1) and sygvdj (2): rocSOLVER's steps (potrf, sygst, syev's, syevd's or syevdj's steps by
/// [`eig_kernels`], the infos merged (potrf's failure as n + its info), then the vectors back-transformed).
fn geig<T: Elem>(
    handle: rocblas_handle,
    drv: u8,
    eform: u32,
    evect: u32,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    d: Buf<Re<T>>,
    e: Option<Buf<Re<T>>>,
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
    let e = e.filter(|e| !e.is_null());
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch);
    // syev's info, trmm's column, potrf's, sygs2's workspace, the eigensolver's
    sz.work::<i32>(1, batch).work::<T>(n, batch);
    crate::imp::fact::chol_size(&mut sz, batch);
    sz.work::<T>(n, batch);
    eig_kernels_size::<T>(&mut sz, drv, vx, n, e.is_none(), a.arr != 0, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        let inf = info32(&mut run, batch);
        let iinfo = info32(&mut run, batch);
        let tw = run.work::<T>(n, batch);
        set_ints(&run, iinfo, 1, 0, batch)?;
        crate::imp::fact::chol(&mut run, up, n, b, ldb, inf, batch)?;
        sygs2_run(&mut run, it, up, n, a, lda, b, ldb, batch)?;
        eig_kernels(&mut run, handle, drv, vx, up, n, a, lda, d, e, iinfo, batch)?;
        run.launch(&EIG, "gvx_info", "", batch, &args![n, inf, iinfo, Ints::null(), batch])?;
        copy_ints(&run, inf, info, 1, 0, batch)?;
        if vx {
            if it == 3 {
                let t = if up { b'C' } else { b'N' } as i32;
                run.launch(&UTIL, "trmm", T::P, batch, &args![up as i32, t, n, n, b, ldb, a, lda, tw, batch])?;
            } else {
                let t = if up { b'N' } else { b'C' } as i32;
                run.launch(&UTIL, "trsm", T::P, batch, &args![up as i32, t, 0i32, n, n, b, ldb, a, lda, batch])?;
            }
        }
        Ok(())
    })())
}

macro_rules! sygv {
    ($($name:ident = $drv:literal),*) => {$(
        pub fn $name<T: Elem>(_: &Ctx, handle: rocblas_handle, eform: u32, evect: u32, uplo: u32, n: i64, a: Buf<T>,
                              lda: i64, b: Buf<T>, ldb: i64, d: Buf<Re<T>>, e: Buf<Re<T>>, info: Ints, batch: i64)
                              -> Status {
            geig(handle, $drv, eform, evect, uplo, n, a, lda, b, ldb, d, Some(e), info, batch)
        }
    )*};
}
sygv!(sygv = 0, sygvd = 1);
pub use {sygv as hegv, sygvd as hegvd};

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
    geig(handle, 2, eform, evect, uplo, n, a, lda, b, ldb, d, None, info, batch)
}
pub use sygvdj as hegvdj;

/// sygvdx and sygvdx_inplace: rocSOLVER's steps, syevdx's as [`eighx`].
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
    _ifail: Ints,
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
    // rocSOLVER's sygvdx steps, all on the device (potrf, sygst, syevdx's, the back-transformation); the
    // `_inplace` form puts the vectors into A and copies nev to the host
    let zero = <Re<T> as Elem>::mk(0.0, 0.0);
    // the `_inplace` form's workspace holds the device nev and the copy of A whether or not h_nev is given (a size
    // query passes none), as rocSOLVER's `_inplace` getMemorySize sizes them
    let (nevs, h_nev) = match nev {
        Ok(v) => (v, None),
        Err(h) => (Ints::null(), Some(h)),
    };
    let inplace = h_nev.is_some() && vectors;
    let (z, ldz) = if inplace { (a, lda) } else { z.unwrap_or((Buf::null(), 1)) };
    let x = Evx { vectors, inplace, dc: true, up, rk: rk.unwrap_or(0), vl, vu, il, iu, abstol: zero };
    sygvx_run(handle, it, &x, n, a, lda, b, ldb, nevs, w, z, ldz, None, info, h_nev, batch)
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
    abstol: Re<T>,
    nev: Ints,
    w: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    ifail: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    let (g, rk) = (gen_args(eform, evect, uplo), erange_kind(erange));
    let (it, vectors, up) = g.unwrap_or((1, false, true));
    crate::ck!(
        handle,
        g.is_some() && rk.is_some(),
        n >= 0
            && lda >= n
            && ldb >= n
            && (!vectors || ldz >= n)
            && batch >= 0
            && x_range_ok(rk, n, vl.into(), vu.into(), il, iu),
        (n == 0 || (has(&a) && has(&b) && has(&w)))
            && (batch == 0 || (has(&nev) && has(&info)))
            && (!vectors || n == 0 || (has(&z) && has(&ifail)))
    );
    let x = Evx { vectors, inplace: false, dc: false, up, rk: rk.unwrap_or(0), vl, vu, il, iu, abstol };
    sygvx_run(handle, it, &x, n, a, lda, b, ldb, nev, w, z, ldz, Some(ifail), info, None, batch)
}

/// sygvx's steps for checked arguments; `ifail` None and `h_nev` as [`syevx_run`]'s.
fn sygvx_run<T: Elem>(
    handle: rocblas_handle,
    it: i32,
    x: &Evx<Re<T>>,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    nev: Ints,
    w: Buf<Re<T>>,
    z: Buf<T>,
    ldz: i64,
    ifail: Option<Ints>,
    info: Ints,
    h_nev: Option<*mut i32>,
    batch: i64,
) -> Status {
    let (vectors, up, rk, il, iu) = (x.vectors, x.up, x.rk, x.il, x.iu);
    let mut sz = Sizes::default();
    if h_nev.is_some() {
        sz.work::<i32>(1, batch);
    }
    if ifail.is_none() {
        sz.work::<i32>(n, batch);
    }
    // potrf's info, trmm's column, cuSOLVER potrf's info, sygs2's workspace
    sz.work::<i32>(1, batch).work::<T>(n, batch);
    crate::imp::fact::chol_size(&mut sz, batch);
    sz.work::<T>(n, batch);
    evx_size::<T>(&mut sz, x.inplace, x.divide(n), n, a.arr != 0, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        let nev = if h_nev.is_none() { nev } else { run.work::<i32>(1, batch).cast() };
        (|| {
            set_ints(&run, info, 1, 0, batch)?;
            if n == 0 || batch == 0 {
                return set_ints(&run, nev, 1, 0, batch);
            }
            // rocSOLVER's sygvx: potrf, sygst, syevx, the infos merged, then the back-transformation of h_nev vectors
            let ifail = match ifail {
                Some(f) => f,
                None => run.work::<i32>(n, batch).cast(),
            };
            let pinfo = info32(&mut run, batch);
            let tw = run.work::<T>(n, batch);
            crate::imp::fact::chol(&mut run, up, n, b, ldb, pinfo, batch)?;
            sygs2_run(&mut run, it, up, n, a, lda, b, ldb, batch)?;
            let iinfo = evx(&mut run, x, n, a, lda, nev, w, z, ldz, ifail, batch)?;
            run.launch(&EIG, "gvx_info", "", batch, &args![n, pinfo, iinfo, nev, batch])?;
            copy_ints(&run, pinfo, info, 1, 0, batch)?;
            if vectors {
                let hn = if rk == 2 { iu - il + 1 } else { n };
                if it == 3 {
                    let t = if up { b'C' } else { b'N' } as i32;
                    run.launch(&UTIL, "trmm", T::P, batch, &args![up as i32, t, n, hn, b, ldb, z, ldz, tw, batch])?;
                } else {
                    let t = if up { b'N' } else { b'C' } as i32;
                    run.launch(&UTIL, "trsm", T::P, batch, &args![up as i32, t, 0i32, n, hn, b, ldb, z, ldz, batch])?;
                }
            }
            Ok(())
        })()?;
        read_nev(&run, nev, h_nev.unwrap_or(std::ptr::null_mut()), batch)
    })())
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
