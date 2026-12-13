//! Factorizations and solves: LU (getf2, getrf, their unpivoted and 64-bit forms, getrs, gesv, getri, laswp),
//! Cholesky (potf2, potrf, potrs, posv, potri, lauum), triangular inverses (trtri), symmetric indefinite (sytf2,
//! sytrf, lasyf) and block tridiagonal (geblttrf_npvt, geblttrs_npvt) ones.

use super::bat;
use super::blk;
use super::common::*;
use crate::Ctx;
use crate::log::Ch;
use crate::run::{FACT, HOUSE, Sizes};
use zlocm_rocsolver_sys::rocblas_handle;

/// LU of each problem: the kernels for small problems; otherwise cuSOLVER's getrf for one strided problem, rocSOLVER's
/// batched blocked algorithm (`bat`) for a batch. Pivots (when `pivot`) are 1-based; info is the first zero pivot.
fn lu<T: Elem>(
    handle: rocblas_handle,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    batch: i64,
    pivot: bool,
) -> Status {
    let k = m.min(n);
    crate::ck!(
        handle,
        true,
        m >= 0 && n >= 0 && lda >= m.max(1) && batch >= 0,
        (m * n == 0 || has(&a)) && (!pivot || k == 0 || has(&ipiv)) && (batch == 0 || has(&info))
    );
    let nvidia = k > SMALL && !bat::batched(&a, batch);
    let mut sz = Sizes::default();
    if nvidia {
        sz.work::<i64>(k, 1).work::<i32>(1, 1);
    } else if k > SMALL {
        bat::getrf_size(&mut sz, batch);
    }
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        {
            // rocSOLVER's getrf resets info itself only on its quick return (getf2 sets it otherwise)
            let _log = (k == 0).then(|| crate::logged!(kernel "reset_info"));
            set_ints(&run, info, 1, 0, batch)?;
        }
        if k == 0 || batch == 0 {
            return Ok(());
        }
        if k <= SMALL {
            let _log = crate::logged!(rocsolver "getf2", "m:" => m, "n:" => n, "shiftA:" => 0, "inca:" => 1,
                "lda:" => lda, "shiftP:" => 0, "bc:" => batch);
            return run.launch(&FACT, "getf2", T::P, batch, &args![m, n, a, lda, ipiv, info, pivot as i32, batch]);
        }
        if !nvidia {
            return bat::getrf(&mut run, m, n, a, lda, ipiv, info, batch, pivot);
        }
        getrf_one(&mut run, m, n, a, lda, ipiv, info, pivot)
    })())
}

/// cuSOLVER's getrf of the one strided problem at `a` (pivots and info copied to the caller's widths).
fn getrf_one<T: Elem>(
    run: &mut Run,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    pivot: bool,
) -> Result<(), Status> {
    let k = m.min(n);
    let piv: Ints = run.work::<i64>(k, 1).cast::<crate::arg::Int>().wide64();
    let inf = info32(run, 1);
    let pp = if pivot { piv.addr(0, 8) } else { 0 };
    nvx::getrf::<T>(run, m, n, a.addr(0, size_of::<T>()), lda, pp, inf.addr(0, 4))?;
    if pivot {
        copy_ints(run, piv, ipiv, k, 0, 1)?;
    }
    copy_ints(run, inf, info, 1, 0, 1)
}

pub fn getrf<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    lu(handle, m, n, a, lda, ipiv, info, batch, true)
}

pub use getrf as getf2;
pub use getrf as getrf_info32;

pub fn getrf_npvt<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    batch: i64,
) -> Status {
    lu(handle, m, n, a, lda, Ints::null(), info, batch, false)
}

pub use getrf_npvt as getf2_npvt;
pub use getrf_npvt as getrf_npvt_info32;

/// Solves op(A) X = B with LU factors, for the problems whose `skip` (when given) is 0.
fn lu_solve<T: Elem>(
    run: &mut Run,
    tr: i32,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    b: Buf<T>,
    ldb: i64,
    batch: i64,
) -> Result<(), Status> {
    if n == 0 || nrhs == 0 || batch == 0 {
        return Ok(());
    }
    if n <= SMALL {
        return run.launch(&FACT, "getrs", T::P, batch, &args![tr, n, nrhs, a, lda, ipiv, b, ldb, batch]);
    }
    if bat::batched(&a, batch) || bat::batched(&b, batch) {
        return bat::getrs(run, tr as u8, n, nrhs, a, lda, ipiv, b, ldb, batch);
    }
    let piv: Ints = run.work::<i64>(n, 1).cast::<crate::arg::Int>().wide64();
    let inf = info32(run, 1);
    copy_ints(run, ipiv, piv, n, 0, 1)?;
    let op = match tr as u8 {
        b'N' => 0,
        b'T' => 1,
        _ => 2,
    };
    let (pa, pb) = (a.addr(0, size_of::<T>()), b.addr(0, size_of::<T>()));
    nvx::getrs::<T>(run, op, n, nrhs, pa, lda, piv.addr(0, 8), pb, ldb, inf.addr(0, 4))
}

/// The workspace `lu_solve` takes (the most either path takes, in the order they take it).
fn lu_solve_size(sz: &mut Sizes, n: i64, batch: i64) {
    if n > SMALL {
        sz.add((n * 8 + 3 * 8 * batch) as usize).work::<i32>(1, 1);
    }
}

pub fn getrs<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    op: u32,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    b: Buf<T>,
    ldb: i64,
    batch: i64,
) -> Status {
    let tr = trans::<T>(op);
    crate::ck!(
        handle,
        tr.is_some(),
        n >= 0 && nrhs >= 0 && lda >= n.max(1) && ldb >= n.max(1) && batch >= 0,
        (n == 0 || (has(&a) && has(&ipiv))) && (n * nrhs == 0 || has(&b))
    );
    let mut sz = Sizes::default();
    lu_solve_size(&mut sz, n, batch);
    let mut run = crate::start!(handle, sz.0);
    st(lu_solve(&mut run, tr.unwrap_or(78), n, nrhs, a, lda, ipiv, b, ldb, batch))
}

/// Solves with the LU factors from GETRF_NPVT, applying only the two triangular solves.
pub(crate) fn getrs_npvt<T: Elem>(
    handle: rocblas_handle,
    op: u32,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    batch: i64,
) -> Status {
    let trans = trans::<T>(op);
    let empty = n == 0 || nrhs == 0 || batch == 0;
    crate::ck!(
        handle,
        trans.is_some(),
        n >= 0 && nrhs >= 0 && lda >= n.max(1) && ldb >= n.max(1) && batch >= 0 && batch <= (isize::MAX / 24) as i64,
        (n == 0 || batch == 0 || has(&a)) && (empty || has(&b))
    );
    let mut sz = Sizes::default();
    if n > SMALL && !empty {
        super::l3::Ex::size(&mut sz, batch, 0);
    }
    let mut run = crate::start!(handle, sz.0);
    if empty {
        return rocblas_status_success;
    }
    let t = trans.unwrap() as u8;
    if n <= SMALL {
        return st(lu_solve(&mut run, i32::from(t), n, nrhs, a, lda, Ints::null(), b, ldb, batch));
    }
    let mut ex = super::l3::Ex::new(&mut run, batch, 0);
    let solve = |ex: &mut super::l3::Ex<'_>, upper: bool| {
        super::l3::trsm(ex, true, upper, t, !upper, n, nrhs, T::mk(1.0, 0.0), a, lda, b, ldb)
    };
    let first_upper = t != b'N';
    st(solve(&mut ex, first_upper).and_then(|()| solve(&mut ex, !first_upper)))
}

/// gesv and its out-of-place form (B copied to X first, the solution into X).
fn gesv_<T: Elem>(
    handle: rocblas_handle,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    b: Buf<T>,
    ldb: i64,
    x: Option<(Buf<T>, i64)>,
    info: Ints,
    batch: i64,
) -> Status {
    let ldx = x.map_or(n.max(1), |x| x.1);
    crate::ck!(
        handle,
        true,
        n >= 0 && nrhs >= 0 && lda >= n.max(1) && ldb >= n.max(1) && ldx >= n.max(1) && batch >= 0,
        (n == 0 || (has(&a) && has(&ipiv)))
            && (n * nrhs == 0 || has(&b))
            && (batch == 0 || has(&info))
            && x.is_none_or(|x| n * nrhs == 0 || has(&x.0))
    );
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch).work::<T>(n * nrhs, batch);
    // the factorization's workspace (either path's), then the solve's
    let (mut f, mut g) = (Sizes::default(), Sizes::default());
    f.work::<i64>(n, 1).work::<i32>(1, 1);
    bat::getrf_size(&mut g, batch);
    sz.0 += f.0.max(g.0);
    lu_solve_size(&mut sz, n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        let (b, ldb) = match x {
            Some((x, ldx)) => {
                lacpy(&run, n, nrhs, b, ldb, x, ldx, 0, Ints::null(), batch)?;
                (x, ldx)
            }
            None => (b, ldb),
        };
        // the LU factorization (as getrf), info into a copy of 32 bits
        let inf = info32(&mut run, batch);
        let save: Buf<T> = run.work::<T>(n * nrhs, batch);
        set_ints(&run, inf, 1, 0, batch)?;
        if n <= SMALL {
            run.launch(&FACT, "getf2", T::P, batch, &args![n, n, a, lda, ipiv, inf, 1i32, batch])?;
        } else if bat::batched(&a, batch) {
            bat::getrf(&mut run, n, n, a, lda, ipiv, inf, batch, true)?;
        } else {
            getrf_one(&mut run, n, n, a, lda, ipiv, inf, true)?;
        }
        copy_ints(&run, inf, info, 1, 0, batch)?;
        if nrhs == 0 {
            return Ok(());
        }
        // singular problems keep B: saved and restored around the solve
        lacpy(&run, n, nrhs, b, ldb, save, n, 0, inf, batch)?;
        lu_solve(&mut run, b'N' as i32, n, nrhs, a, lda, ipiv, b, ldb, batch)?;
        lacpy(&run, n, nrhs, save, n, b, ldb, 0, inf, batch)
    })())
}

pub fn gesv<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    b: Buf<T>,
    ldb: i64,
    info: Ints,
    batch: i64,
) -> Status {
    gesv_(handle, n, nrhs, a, lda, ipiv, b, ldb, None, info, batch)
}

pub fn gesv_outofplace<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    b: Buf<T>,
    ldb: i64,
    x: Buf<T>,
    ldx: i64,
    info: Ints,
    batch: i64,
) -> Status {
    gesv_(handle, n, nrhs, a, lda, ipiv, b, ldb, Some((x, ldx)), info, batch)
}

/// The inverse from the LU factors (pivots `ipiv`, or none when null) into C (or A).
fn inverse<T: Elem>(
    ctx: &Ctx,
    handle: rocblas_handle,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Option<Ints>,
    c: Option<(Buf<T>, i64)>,
    info: Ints,
    batch: i64,
) -> Status {
    let ldc = c.map_or(n.max(1), |c| c.1);
    crate::ck!(
        handle,
        true,
        n >= 0 && lda >= n.max(1) && ldc >= n.max(1) && batch >= 0,
        (n == 0 || has(&a))
            && ipiv.is_none_or(|p| n == 0 || has(&p))
            && (batch == 0 || has(&info))
            && c.is_none_or(|c| n == 0 || has(&c.0))
    );
    let batched = ctx.form != 0;
    let arrays = a.arr != 0;
    match c {
        Some((cb, ldc)) => blk::call::<T>(handle, batch, arrays, 0, 0, |ex, _| {
            blk::getri_outofplace(ex, n, a, lda, ipiv, cb, ldc, info)
        }),
        None => {
            let (ws, tmp) = (blk::getri_ws(batched, n), blk::getri_tmp(batched, n));
            blk::call::<T>(handle, batch, arrays, ws, tmp, |ex, w| blk::getri(ex, batched, n, a, lda, ipiv, info, w))
        }
    }
}

pub fn getri<T: Elem>(
    ctx: &Ctx,
    handle: rocblas_handle,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    inverse(ctx, handle, n, a, lda, Some(ipiv), None, info, batch)
}

pub fn getri_npvt<T: Elem>(
    ctx: &Ctx,
    handle: rocblas_handle,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    batch: i64,
) -> Status {
    inverse(ctx, handle, n, a, lda, None, None, info, batch)
}

pub fn getri_outofplace<T: Elem>(
    ctx: &Ctx,
    handle: rocblas_handle,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Status {
    inverse(ctx, handle, n, a, lda, Some(ipiv), Some((c, ldc)), info, batch)
}

pub fn getri_npvt_outofplace<T: Elem>(
    ctx: &Ctx,
    handle: rocblas_handle,
    n: i64,
    a: Buf<T>,
    lda: i64,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Status {
    inverse(ctx, handle, n, a, lda, None, Some((c, ldc)), info, batch)
}

pub fn laswp<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    a: Buf<T>,
    lda: i64,
    k1: i64,
    k2: i64,
    ipiv: Ints,
    incx: i64,
    batch: i64,
) -> Status {
    crate::ck!(handle, true, n >= 0 && lda >= 1 && incx != 0 && k1 >= 1 && k2 >= k1, (n == 0 || has(&a)) && has(&ipiv));
    let run = crate::start!(handle, 0);
    if n == 0 {
        return st(Ok(()));
    }
    st(run.launch(&HOUSE, "laswp", T::P, batch, &args![n, a, lda, k1, k2, ipiv, incx, batch]))
}

pub fn trtri<T: Elem>(
    ctx: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    diag: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some() && (diag == 131 || diag == 132),
        n >= 0 && lda >= n.max(1) && batch >= 0,
        (n == 0 || has(&a)) && (batch == 0 || has(&info))
    );
    let batched = ctx.form != 0;
    let (ws, tmp) = (blk::trtri_ws(n), blk::trtri_tmp(batched, n));
    let (u, unit) = (up.unwrap_or(true), diag == 132);
    blk::call::<T>(handle, batch, a.arr != 0, ws, tmp, |ex, w| blk::trtri(ex, batched, u, unit, n, a, lda, info, w))
}

/// The workspace [`chol`] and [`chol_solve`] take.
pub fn chol_size(sz: &mut Sizes, batch: i64) {
    sz.work::<u64>(3, batch);
}

/// Cholesky factorization of each problem: kernels for small problems; otherwise cuSOLVER's potrf for one strided
/// problem, rocSOLVER's batched blocked algorithm (`bat`) for a batch.
pub fn chol<T: Elem>(
    run: &mut Run,
    up: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    batch: i64,
) -> Result<(), Status> {
    {
        let _log = crate::logged!(kernel "reset_info");
        set_ints(run, info, 1, 0, batch)?;
    }
    if n == 0 || batch == 0 {
        return Ok(());
    }
    if n <= SMALL {
        let _log = crate::logged!(rocsolver "potf2", "uplo:" => Ch(if up { b'U' } else { b'L' }), "n:" => n,
            "shiftA:" => 0, "lda:" => lda, "bc:" => batch);
        return run.launch(&FACT, "potf2", T::P, batch, &args![up as i32, n, a, lda, info, batch]);
    }
    if bat::batched(&a, batch) {
        return bat::potrf(run, up, n, a, lda, info, batch);
    }
    let inf = run.work::<u64>(3, batch).cast::<crate::arg::Int>();
    nvx::potrf::<T>(run, up, n, a.addr(0, size_of::<T>()), lda, inf.addr(0, 4))?;
    copy_ints(run, inf, info, 1, 0, 1)
}

pub fn potrf<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0 && lda >= n.max(1) && batch >= 0,
        (n == 0 || has(&a)) && (batch == 0 || has(&info))
    );
    let mut sz = Sizes::default();
    chol_size(&mut sz, batch);
    let mut run = crate::start!(handle, sz.0);
    st(chol(&mut run, up.unwrap_or(true), n, a, lda, info, batch))
}

pub use potrf as potf2;
pub use potrf as potrf_info32;

/// Solves A X = B with Cholesky factors.
fn chol_solve<T: Elem>(
    run: &mut Run,
    up: bool,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    batch: i64,
) -> Result<(), Status> {
    if n == 0 || nrhs == 0 || batch == 0 {
        return Ok(());
    }
    if n <= SMALL {
        return run.launch(&FACT, "potrs", T::P, batch, &args![up as i32, n, nrhs, a, lda, b, ldb, batch]);
    }
    if bat::batched(&a, batch) || bat::batched(&b, batch) {
        return bat::potrs(run, up, n, nrhs, a, lda, b, ldb, batch);
    }
    let inf = run.work::<u64>(3, batch).cast::<crate::arg::Int>();
    let (pa, pb) = (a.addr(0, size_of::<T>()), b.addr(0, size_of::<T>()));
    nvx::potrs::<T>(run, up, n, nrhs, pa, lda, pb, ldb, inf.addr(0, 4))
}

pub fn potrs<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0 && nrhs >= 0 && lda >= n.max(1) && ldb >= n.max(1) && batch >= 0,
        (n == 0 || has(&a)) && (n * nrhs == 0 || has(&b))
    );
    let mut sz = Sizes::default();
    chol_size(&mut sz, batch);
    let mut run = crate::start!(handle, sz.0);
    st(chol_solve(&mut run, up.unwrap_or(true), n, nrhs, a, lda, b, ldb, batch))
}

pub fn posv<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    info: Ints,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0 && nrhs >= 0 && lda >= n.max(1) && ldb >= n.max(1) && batch >= 0,
        (n == 0 || has(&a)) && (n * nrhs == 0 || has(&b)) && (batch == 0 || has(&info))
    );
    let mut sz = Sizes::default();
    sz.work::<i32>(1, batch).work::<T>(n * nrhs, batch);
    chol_size(&mut sz, batch);
    chol_size(&mut sz, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        let up = up.unwrap_or(true);
        let inf = info32(&mut run, batch);
        let save = run.work::<T>(n * nrhs, batch);
        chol(&mut run, up, n, a, lda, inf, batch)?;
        copy_ints(&run, inf, info, 1, 0, batch)?;
        if n == 0 || nrhs == 0 || batch == 0 {
            return Ok(());
        }
        lacpy(&run, n, nrhs, b, ldb, save, n, 0, inf, batch)?;
        chol_solve(&mut run, up, n, nrhs, a, lda, b, ldb, batch)?;
        lacpy(&run, n, nrhs, save, n, b, ldb, 0, inf, batch)
    })())
}

pub fn potri<T: Elem>(
    ctx: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0 && lda >= n.max(1) && batch >= 0,
        (n == 0 || has(&a)) && (batch == 0 || has(&info))
    );
    let batched = ctx.form != 0;
    let (ws, tmp) = (blk::potri_ws(n), blk::potri_tmp(batched, n));
    let u = up.unwrap_or(true);
    blk::call::<T>(handle, batch, a.arr != 0, ws, tmp, |ex, w| blk::potri(ex, batched, u, n, a, lda, info, w))
}

pub fn lauum<T: Elem>(_: &Ctx, handle: rocblas_handle, uplo: u32, n: i64, a: Buf<T>, lda: i64, batch: i64) -> Status {
    let up = upper(uplo);
    crate::ck!(handle, up.is_some(), n >= 0 && lda >= n.max(1), n == 0 || has(&a));
    let u = up.unwrap_or(true);
    blk::call::<T>(handle, batch, a.arr != 0, n * n, l3_trmm_tmp(n), |ex, w| blk::lauum(ex, u, n, a, lda, None, w))
}

/// Temporaries of lauum's trmm.
fn l3_trmm_tmp(n: i64) -> i64 {
    super::l3::trmm_tmp(true, n, n)
}

pub fn sytf2<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0 && lda >= n.max(1) && batch >= 0,
        (n == 0 || (has(&a) && has(&ipiv))) && (batch == 0 || has(&info))
    );
    let mut sz = Sizes::default();
    sz.work::<T>(2 * n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        let w = run.work::<T>(2 * n, batch);
        run.launch(&FACT, "sytf2", T::P, batch, &args![up.unwrap_or(true) as i32, n, a, lda, ipiv, info, w, batch])
    })())
}

pub fn sytrf<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0 && lda >= n.max(1) && batch >= 0,
        (n == 0 || (has(&a) && has(&ipiv))) && (batch == 0 || has(&info))
    );
    let u = up.unwrap_or(true);
    blk::call::<T>(handle, batch, a.arr != 0, blk::sytrf_ws(n), 0, |ex, w| blk::sytrf(ex, u, n, a, lda, ipiv, info, w))
}

pub fn lasyf<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    uplo: u32,
    n: i64,
    nb: i64,
    kb: Ints,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    let up = upper(uplo);
    crate::ck!(
        handle,
        up.is_some(),
        n >= 0 && nb >= 0 && lda >= n.max(1),
        has(&kb) && has(&info) && (n == 0 || (has(&a) && has(&ipiv)))
    );
    let mut sz = Sizes::default();
    sz.work::<T>(n * nb.max(1), batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        if n == 0 {
            set_ints(&run, kb, 1, 0, batch)?;
            return set_ints(&run, info, 1, 0, batch);
        }
        let w = run.work::<T>(n * nb.max(1), batch);
        let u = up.unwrap_or(true) as i32;
        run.launch(&FACT, "lasyf", T::P, batch, &args![u, n, nb, kb, a, lda, ipiv, info, w, batch])
    })())
}

/// geblttrf_npvt in both layouts.
fn blttrf<T: Elem>(
    handle: rocblas_handle,
    nb: i64,
    nblocks: i64,
    a: Buf<T>,
    inca: i64,
    lda: i64,
    b: Buf<T>,
    incb: i64,
    ldb: i64,
    c: Buf<T>,
    incc: i64,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Status {
    crate::ck!(
        handle,
        true,
        nb >= 0
            && nblocks >= 0
            && batch >= 0
            && inca >= 1
            && incb >= 1
            && incc >= 1
            && lda >= inca * nb
            && ldb >= incb * nb
            && ldc >= incc * nb,
        (nb * nblocks == 0 || (has(&a) && has(&b) && has(&c))) && (batch == 0 || has(&info))
    );
    let arrays = a.arr != 0;
    blk::call::<T>(handle, batch, arrays, blk::geblt_ws(nb), 0, |ex, w| {
        blk::geblttrf(ex, nb, nblocks, (a, inca, lda), (b, incb, ldb), (c, incc, ldc), info, w)
    })
}

pub fn geblttrf_npvt<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    nb: i64,
    nblocks: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Status {
    blttrf(handle, nb, nblocks, a, 1, lda, b, 1, ldb, c, 1, ldc, info, batch)
}

pub fn geblttrf_npvt_interleaved<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    nb: i64,
    nblocks: i64,
    a: Buf<T>,
    inca: i64,
    lda: i64,
    b: Buf<T>,
    incb: i64,
    ldb: i64,
    c: Buf<T>,
    incc: i64,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Status {
    blttrf(handle, nb, nblocks, a, inca, lda, b, incb, ldb, c, incc, ldc, info, batch)
}

/// geblttrs_npvt in both layouts.
fn blttrs<T: Elem>(
    handle: rocblas_handle,
    nb: i64,
    nblocks: i64,
    nrhs: i64,
    a: Buf<T>,
    inca: i64,
    lda: i64,
    b: Buf<T>,
    incb: i64,
    ldb: i64,
    c: Buf<T>,
    incc: i64,
    ldc: i64,
    x: Buf<T>,
    incx: i64,
    ldx: i64,
    batch: i64,
) -> Status {
    crate::ck!(
        handle,
        true,
        nb >= 0
            && nblocks >= 0
            && nrhs >= 0
            && batch >= 0
            && inca >= 1
            && incb >= 1
            && incc >= 1
            && incx >= 1
            && lda >= inca * nb
            && ldb >= incb * nb
            && ldc >= incc * nb
            && ldx >= incx * nb,
        (nb * nblocks == 0 || (has(&a) && has(&b) && has(&c))) && (nb * nblocks * nrhs == 0 || has(&x))
    );
    let arrays = a.arr != 0;
    blk::call::<T>(handle, batch, arrays, 0, 0, |ex, _| {
        blk::geblttrs(ex, nb, nblocks, nrhs, (a, inca, lda), (b, incb, ldb), (c, incc, ldc), (x, incx, ldx))
    })
}

pub fn geblttrs_npvt<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    nb: i64,
    nblocks: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    c: Buf<T>,
    ldc: i64,
    x: Buf<T>,
    ldx: i64,
    batch: i64,
) -> Status {
    blttrs(handle, nb, nblocks, nrhs, a, 1, lda, b, 1, ldb, c, 1, ldc, x, 1, ldx, batch)
}

pub fn geblttrs_npvt_interleaved<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    nb: i64,
    nblocks: i64,
    nrhs: i64,
    a: Buf<T>,
    inca: i64,
    lda: i64,
    b: Buf<T>,
    incb: i64,
    ldb: i64,
    c: Buf<T>,
    incc: i64,
    ldc: i64,
    x: Buf<T>,
    incx: i64,
    ldx: i64,
    batch: i64,
) -> Status {
    blttrs(handle, nb, nblocks, nrhs, a, inca, lda, b, incb, ldb, c, incc, ldc, x, incx, ldx, batch)
}
