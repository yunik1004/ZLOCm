//! Factorizations and solves: LU (getf2, getrf, their unpivoted and 64-bit forms, getrs, gesv, getri, laswp),
//! Cholesky (potf2, potrf, potrs, posv, potri, lauum), triangular inverses (trtri), symmetric indefinite (sytf2,
//! sytrf, lasyf) and block tridiagonal (geblttrf_npvt, geblttrs_npvt) ones.

use super::common::*;
use crate::Ctx;
use crate::run::{FACT, HOUSE, Sizes};
use zlocm_rocsolver_sys::rocblas_handle;

/// LU of each problem: the kernels for small problems, cuSOLVER's getrf one problem at a time otherwise. Pivots
/// (when `pivot`) are 1-based; info is the first zero pivot.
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
    let nvidia = k > SMALL;
    let mut sz = Sizes::default();
    if nvidia {
        sz.work::<i64>(k, batch).work::<i32>(1, batch);
    }
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if k == 0 || batch == 0 {
            return Ok(());
        }
        if !nvidia {
            return run.launch(&FACT, "getf2", T::P, batch, &args![m, n, a, lda, ipiv, info, pivot as i32, batch]);
        }
        let piv: Ints = run.work::<i64>(k, batch).cast::<crate::arg::Int>().wide64();
        let inf = info32(&mut run, batch);
        let pa = run.ptrs(&a, batch)?;
        for (j, &p) in pa.iter().enumerate() {
            let pp = if pivot { piv.addr(j as i64, 8) } else { 0 };
            nvx::getrf::<T>(&mut run, m, n, p, lda, pp, inf.addr(j as i64, 4))?;
        }
        if pivot {
            copy_ints(&run, piv, ipiv, k, 0, batch)?;
        }
        copy_ints(&run, inf, info, 1, 0, batch)
    })())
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
    let piv: Ints = run.work::<i64>(n, batch).cast::<crate::arg::Int>().wide64();
    let inf = info32(run, batch);
    copy_ints(run, ipiv, piv, n, 0, batch)?;
    let (pa, pb) = (run.ptrs(&a, batch)?, run.ptrs(&b, batch)?);
    let op = match tr as u8 {
        b'N' => 0,
        b'T' => 1,
        _ => 2,
    };
    for j in 0..batch as usize {
        let (pj, ij) = (piv.addr(j as i64, 8), inf.addr(j as i64, 4));
        nvx::getrs::<T>(run, op, n, nrhs, pa[j], lda, pj, pb[j], ldb, ij)?;
    }
    Ok(())
}

/// The workspace `lu_solve` takes.
fn lu_solve_size(sz: &mut Sizes, n: i64, batch: i64) {
    if n > SMALL {
        sz.work::<i64>(n, batch).work::<i32>(1, batch);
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
    sz.work::<i64>(n, batch).work::<i32>(1, batch).work::<T>(n * nrhs, batch);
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
        let piv: Ints = run.work::<i64>(n, batch).cast::<crate::arg::Int>().wide64();
        let inf = info32(&mut run, batch);
        let save: Buf<T> = run.work::<T>(n * nrhs, batch);
        if n <= SMALL {
            run.launch(&FACT, "getf2", T::P, batch, &args![n, n, a, lda, ipiv, inf, 1i32, batch])?;
        } else {
            let pa = run.ptrs(&a, batch)?;
            for (j, &p) in pa.iter().enumerate() {
                nvx::getrf::<T>(&mut run, n, n, p, lda, piv.addr(j as i64, 8), inf.addr(j as i64, 4))?;
            }
            copy_ints(&run, piv, ipiv, n, 0, batch)?;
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
    let mut sz = Sizes::default();
    sz.work::<T>(n * n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        let w = run.work::<T>(n * n, batch);
        let (cb, ldc) = c.unwrap_or((Buf::null(), lda));
        let p = ipiv.unwrap_or(Ints::null());
        run.launch(&FACT, "getri", T::P, batch, &args![n, a, lda, p, cb, ldc, info, w, batch])
    })())
}

pub fn getri<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    batch: i64,
) -> Status {
    inverse(handle, n, a, lda, Some(ipiv), None, info, batch)
}

pub fn getri_npvt<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    batch: i64,
) -> Status {
    inverse(handle, n, a, lda, None, None, info, batch)
}

pub fn getri_outofplace<T: Elem>(
    _: &Ctx,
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
    inverse(handle, n, a, lda, Some(ipiv), Some((c, ldc)), info, batch)
}

pub fn getri_npvt_outofplace<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    a: Buf<T>,
    lda: i64,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Status {
    inverse(handle, n, a, lda, None, Some((c, ldc)), info, batch)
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
    _: &Ctx,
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
    let mut sz = Sizes::default();
    sz.work::<T>(n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        let w = run.work::<T>(n, batch);
        let (u, unit) = (up.unwrap_or(true) as i32, (diag == 132) as i32);
        run.launch(&FACT, "trtri", T::P, batch, &args![u, unit, n, a, lda, info, w, batch])
    })())
}

/// Cholesky factorization of each problem: kernels for small problems, cuSOLVER's potrf otherwise.
fn chol<T: Elem>(run: &mut Run, up: bool, n: i64, a: Buf<T>, lda: i64, info: Ints, batch: i64) -> Result<(), Status> {
    set_ints(run, info, 1, 0, batch)?;
    if n == 0 || batch == 0 {
        return Ok(());
    }
    if n <= SMALL {
        return run.launch(&FACT, "potf2", T::P, batch, &args![up as i32, n, a, lda, info, batch]);
    }
    let inf = info32(run, batch);
    let pa = run.ptrs(&a, batch)?;
    for (j, &p) in pa.iter().enumerate() {
        nvx::potrf::<T>(run, up, n, p, lda, inf.addr(j as i64, 4))?;
    }
    copy_ints(run, inf, info, 1, 0, batch)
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
    sz.work::<i32>(1, batch);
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
    let inf = info32(run, batch);
    let (pa, pb) = (run.ptrs(&a, batch)?, run.ptrs(&b, batch)?);
    for j in 0..batch as usize {
        nvx::potrs::<T>(run, up, n, nrhs, pa[j], lda, pb[j], ldb, inf.addr(j as i64, 4))?;
    }
    Ok(())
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
    sz.work::<i32>(1, batch);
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
    sz.work::<i32>(1, batch).work::<T>(n * nrhs, batch).work::<i32>(1, batch).work::<i32>(1, batch);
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
    sz.work::<T>(n * n, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if n == 0 || batch == 0 {
            return Ok(());
        }
        let w = run.work::<T>(n * n, batch);
        run.launch(&FACT, "potri", T::P, batch, &args![up.unwrap_or(true) as i32, n, a, lda, info, w, batch])
    })())
}

pub fn lauum<T: Elem>(_: &Ctx, handle: rocblas_handle, uplo: u32, n: i64, a: Buf<T>, lda: i64, batch: i64) -> Status {
    let up = upper(uplo);
    crate::ck!(handle, up.is_some(), n >= 0 && lda >= n.max(1), n == 0 || has(&a));
    let mut sz = Sizes::default();
    sz.work::<T>(n * n, batch);
    let mut run = crate::start!(handle, sz.0);
    if n == 0 {
        return st(Ok(()));
    }
    let w = run.work::<T>(n * n, batch);
    st(run.launch(&FACT, "lauum", T::P, batch, &args![up.unwrap_or(true) as i32, n, a, lda, w, batch]))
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

pub use sytrf as sytf2;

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
    let mut sz = Sizes::default();
    sz.work::<T>(2 * nb * nb, batch);
    let mut run = crate::start!(handle, sz.0);
    st((|| {
        set_ints(&run, info, 1, 0, batch)?;
        if nb == 0 || nblocks == 0 || batch == 0 {
            return Ok(());
        }
        let w = run.work::<T>(2 * nb * nb, batch);
        run.launch(
            &FACT,
            "geblttrf",
            T::P,
            batch,
            &args![nb, nblocks, a, inca, lda, b, incb, ldb, c, incc, ldc, info, w, batch],
        )
    })())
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
    let mut sz = Sizes::default();
    sz.work::<T>(nb * nb + nb * nrhs, batch);
    let mut run = crate::start!(handle, sz.0);
    if nb == 0 || nblocks == 0 || nrhs == 0 || batch == 0 {
        return st(Ok(()));
    }
    let w = run.work::<T>(nb * nb + nb * nrhs, batch);
    st(run.launch(
        &FACT,
        "geblttrs",
        T::P,
        batch,
        &args![nb, nblocks, nrhs, a, inca, lda, b, incb, ldb, c, incc, ldc, x, incx, ldx, w, batch],
    ))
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
