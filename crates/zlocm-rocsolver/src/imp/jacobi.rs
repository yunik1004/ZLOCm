//! rocSOLVER's Jacobi routines on its own kernels (`kernels/jacobi_rocsolver.cuh`): syevj / heevj (its
//! syevj_heevj_template: the single-kernel path up to SYEVJ_BLOCKED_SWITCH = 58, else the blocked sweeps with a
//! host check of the batch's convergence after each), sygvj / hegvj (potrf, sygst, syevj, sygv_update_info, the
//! back-transformation) and gesvdj / gesvdj_notransv (the eigenvectors of -A^H A or -A A^H by syevj, then a QR or LQ
//! factorization of the product with A whose diagonal gives the singular values). Residuals, sweep counts, info,
//! tolerance and sorting are rocSOLVER's.

use super::bat;
use super::common::*;
use crate::Ctx;
use crate::log::{Ch, Raw, Show};
use crate::run::{HOUSE, JACOBI, Sizes};
use zlocm_kernels::Shape;

/// rocSOLVER's SYEVJ_BLOCKED_SWITCH: problems up to this order run in one kernel.
const SWITCH: i64 = 58;
/// BS1 and BS2 of rocSOLVER's ideal_sizes.hpp.
const BS1: u32 = 256;
const BS2: i64 = 32;
/// The most problems one launch covers (CUDA's grid limit in y and z): larger batches run in parts.
const CHUNK: i64 = 65535;

/// rocblas_evect: Some(vectors) for original or none (syevj takes no tridiagonal).
fn evect_of(evect: u32) -> Option<bool> {
    match evect {
        211 => Some(true),
        213 => Some(false),
        _ => None,
    }
}

/// The workspace of [`syevj_run`] (rocsolver_syevj_heevj_getMemorySize for one part of the batch).
pub fn syevj_size<T: Elem>(sz: &mut Sizes, vectors: bool, n: i64, batch: i64) {
    let b = batch.min(CHUNK);
    if n <= 1 || b <= 0 {
        return;
    }
    sz.work::<T>(n * n, b);
    if n <= SWITCH {
        return;
    }
    let blocks = cdiv(n, BS2);
    let half = cdiv(blocks, 2);
    let j = if half == 1 && !vectors { blocks * BS2 * BS2 } else { half * 4 * BS2 * BS2 };
    sz.work::<T>(j, b).work::<Re<T>>(1, b).work::<i32>(half, b).work::<i32>(half, b).add(4 * (b as usize + 1));
}

/// The arrays of one problem set of syevj: A (n x n, `lda`), W, and the per-problem residual, sweep count and info
/// at device addresses (rocSOLVER's contiguous arrays).
#[derive(Clone, Copy)]
pub struct Jac<T: Elem> {
    pub a: Buf<T>,
    pub lda: i64,
    pub w: Buf<Re<T>>,
    pub residual: u64,
    pub n_sweeps: u64,
    pub info: u64,
}

/// Problems `from..` of the batch `b` (elements of `elem` bytes).
fn skip<T>(b: Buf<T>, from: i64, elem: usize) -> Buf<T> {
    if b.p.is_null() || from == 0 {
        return b;
    }
    let bytes = if b.arr != 0 { 8 * from } else { from * b.stride * elem as i64 };
    let mut r = b;
    r.p = (b.p as i64 + bytes) as _;
    r
}

/// The name rocSOLVER's ROCSOLVER_LAUNCH_KERNEL logs a kernel of `kernels/jacobi.cu` under.
fn rocsolver_kernel(name: &str) -> &'static str {
    match name {
        "jac_small" => "syevj_small_kernel<T>",
        "jac_scalar" => "syev_scalar_case<T>",
        "jac_init" => "syevj_init<T>",
        "jac_diag" => "syevj_diag_kernel<T>",
        "jac_diag_rotate_org_r" => "(syevj_diag_rotate_org<false, T, S>)",
        "jac_diag_rotate_org_l" => "(syevj_diag_rotate_org<true, T, S>)",
        "jac_diag_rotate_r" => "(syevj_diag_rotate<false, T, S>)",
        "jac_diag_rotate_l" => "(syevj_diag_rotate<true, T, S>)",
        "jac_offd_org" => "(syevj_offd_kernel_org<T, S>)",
        "jac_offd" => "(syevj_offd_kernel<T, S>)",
        "jac_offd_rotate_org_r" => "(syevj_offd_rotate_org<false, T, S>)",
        "jac_offd_rotate_org_l" => "(syevj_offd_rotate_org<true, T, S>)",
        "jac_offd_rotate_r" => "(syevj_offd_rotate<false, T, S>)",
        "jac_offd_rotate_l" => "(syevj_offd_rotate<true, T, S>)",
        "jac_cycle_pairs" => "syevj_cycle_pairs<T>",
        "jac_calc_norm" => "syevj_calc_norm<T>",
        "jac_finalize" => "syevj_finalize<T>",
        "jac_gesvdj_finalize" => "gesvdj_finalize<T>",
        "jac_sygv_update_info" => "sygv_update_info",
        _ => "",
    }
}

/// A kernel of `kernels/jacobi.cu` launched (logged as rocSOLVER's in kernel mode).
fn jl(run: &Run, name: &str, p: &str, sh: Shape, args: &[*const std::ffi::c_void]) -> Result<(), Status> {
    let _log = crate::logged!(kernel rocsolver_kernel(name));
    run.launch_shape(&JACOBI, name, p, sh, args)
}

/// rocSOLVER's reset_info launches: each (array, element size) of `batch` elements zeroed.
fn reset(run: &Run, arrays: &[(u64, usize)], batch: i64) -> Result<(), Status> {
    for &(p, size) in arrays {
        let _log = crate::logged!(kernel "reset_info");
        run.zero(p, size * batch as usize)?;
    }
    Ok(())
}

/// The syevj_heevj template's log entry, where a routine calls it.
#[allow(clippy::too_many_arguments)]
fn syevj_log(
    sort: bool,
    vectors: bool,
    up: bool,
    n: i64,
    lda: i64,
    abstol: f64,
    single: bool,
    max_sweeps: i64,
    batch: i64,
) -> crate::log::Scope {
    let tol = Raw(if single { (abstol as f32).show() } else { abstol.show() });
    crate::logged!(rocsolver "syevj_heevj", "esort:" => Ch(if sort { b'A' } else { b'N' }),
        "evect:" => Ch(if vectors { b'V' } else { b'N' }), "uplo:" => Ch(if up { b'U' } else { b'L' }), "n:" => n,
        "shiftA:" => 0, "lda:" => lda, "abstol:" => tol, "max_sweeps:" => max_sweeps, "bc:" => batch)
}

fn shape(grid: (i64, i64, i64), block: (u32, u32, u32), shared: usize) -> Shape {
    Shape { grid: (grid.0 as u32, grid.1 as u32, grid.2 as u32), block, shared: shared as u32 }
}

/// rocsolver_syevj_heevj_template: the eigenvalues (ascending when `sort`) and with `vectors` the eigenvectors of
/// each Hermitian A, by rocSOLVER's Jacobi kernels. Takes [`syevj_size`].
pub fn syevj_run<T: Elem>(
    run: &mut Run,
    sort: bool,
    vectors: bool,
    up: bool,
    n: i64,
    x: Jac<T>,
    abstol: f64,
    max_sweeps: i64,
    batch: i64,
) -> Result<(), Status> {
    if batch <= 0 {
        return Ok(());
    }
    let (es, ev, uplo) =
        (if sort { 252i32 } else { 251 }, if vectors { 211i32 } else { 213 }, if up { 121i32 } else { 122 });
    let s = size_of::<Re<T>>();
    if n <= 1 {
        reset(run, &[(x.residual, s), (x.n_sweeps, 4), (x.info, 4)], batch)?;
        if n == 1 {
            let bc = batch as i32;
            let sh = shape(((batch as u64).div_ceil(256) as i64, 1, 1), (256, 1, 1), 0);
            jl(run, "jac_scalar", T::P, sh, &args![ev, x.a, x.w, bc])?;
        }
        return Ok(());
    }
    let b = batch.min(CHUNK);
    let acpy = run.work::<T>(n * n, b).addr(0, size_of::<T>());
    let blocked = n > SWITCH;
    let ws = if blocked {
        let blocks = cdiv(n, BS2);
        let half = cdiv(blocks, 2);
        let j = if half == 1 && !vectors { blocks * BS2 * BS2 } else { half * 4 * BS2 * BS2 };
        let jw = run.work::<T>(j, b).addr(0, size_of::<T>());
        let norms = run.work::<Re<T>>(1, b).addr(0, s);
        let top = run.work::<i32>(half, b).addr(0, 4);
        let bottom = run.work::<i32>(half, b).addr(0, 4);
        let completed = run.take(4 * (b as usize + 1));
        Some((jw, norms, top, bottom, completed))
    } else {
        None
    };
    let eps = if s == 4 { f32::EPSILON as f64 } else { f64::EPSILON };
    let atol = if abstol <= 0.0 { eps } else { abstol };
    let (n32, lda, ms) = (n as i32, x.lda as i32, max_sweeps as i32);
    let mut from = 0;
    while from < batch {
        let bc = (batch - from).min(CHUNK);
        let a = skip(x.a, from, size_of::<T>());
        let w = skip(x.w, from, s);
        let (res, swp, inf) =
            (x.residual + (from as usize * s) as u64, x.n_sweeps + 4 * from as u64, x.info + 4 * from as u64);
        from += bc;
        let Some((jw, norms, top, bottom, completed)) = ws else {
            // the single small-size kernel
            let even = n + n % 2;
            let half = even / 2;
            let ddy = 256.min(half);
            let ddx = (1024 / ddy).min(half);
            let lmem = (s + size_of::<T>()) * ddx as usize + 2 * 4 * half as usize;
            let sh = shape((1, 1, bc), ((ddx * ddy) as u32, 1, 1), lmem);
            jl(run, "jac_small", T::P, sh, &args![es, ev, uplo, n32, a, lda, atol, eps, res, ms, swp, w, inf, acpy])?;
            continue;
        };
        let use_org = n <= 1024;
        let nb = BS2;
        let blocks = cdiv(n, nb);
        let even_blocks = blocks + blocks % 2;
        let half = even_blocks / 2;
        let (ts, tt) = (s, size_of::<T>());
        let lds = 64 * 1024;
        let lmem_init = 2 * ts * BS1 as usize;
        let lmem_dk = (ts + tt + 8) * (nb as usize / 2);
        let lmem_dr = {
            let (a, j) = (tt * (nb * nb) as usize, tt * (nb * nb) as usize);
            if a + j <= lds { a + j } else { a }
        };
        let lmem_ok = {
            let (c, si, j) = (ts * nb as usize, tt * nb as usize, tt * (4 * nb * nb) as usize);
            if c + si + j <= lds { c + si + j } else { c + si }
        };
        let lmem_pairs = if half > BS1 as i64 { 2 * 4 * half as usize } else { 0 };
        let lmem_or = {
            let (a, j) = (tt * (2 * nb * nb) as usize, tt * (4 * nb * nb) as usize);
            if a + j <= lds { a + j } else { a }
        };
        let grid = (1, bc, 1);
        let t1 = (BS1, 1, 1);
        let dk = shape((blocks, 1, bc), (16, 16, 1), lmem_dk);
        let dr = shape((blocks, blocks, bc), (32, 32, 1), lmem_dr);
        let ok = shape((half, 1, bc), (32, 32, 1), lmem_ok);
        let or = if use_org {
            shape((half, 2 * blocks, bc), (64, 16, 1), lmem_or)
        } else {
            shape((half, (blocks / 4).max(1), bc), (32, 32, 1), lmem_or)
        };
        let (bc32, nb32, blocks32, half32) = (bc as i32, nb as i32, blocks as i32, half as i32);
        // Acpy as a batch (problems n^2 apart)
        let ac = Buf::<T>::new(acpy as _, n * n);
        let (yes, no) = (1i32, 0i32);
        run.zero(completed, 4 * (bc as usize + 1))?;
        jl(
            run,
            "jac_init",
            T::P,
            shape(grid, t1, lmem_init),
            &args![ev, uplo, half32, n32, a, lda, atol, res, acpy, norms, top, bottom, completed],
        )?;
        let diag_rotate = |run: &Run, left: bool, skip_b: i32, m: Buf<T>, ld: i32| -> Result<(), Status> {
            let side = if left { "l" } else { "r" };
            if use_org {
                let name = format!("jac_diag_rotate_org_{side}");
                jl(run, &name, T::P, dr, &args![skip_b, n32, m, ld, jw, completed])
            } else {
                let name = format!("jac_diag_rotate_{side}");
                jl(run, &name, T::P, dr, &args![skip_b, nb32, n32, m, ld, jw, completed, bc32])
            }
        };
        let offd = |run: &Run, j: u64| -> Result<(), Status> {
            if use_org {
                jl(run, "jac_offd_org", T::P, ok, &args![blocks32, n32, ac, n32, eps, j, top, bottom, completed])
            } else {
                let a = args![nb32, n32, ac, n32, eps, j, top, bottom, completed, bc32];
                jl(run, "jac_offd", T::P, ok, &a)
            }
        };
        let offd_rotate = |run: &Run, left: bool, skip_b: i32, m: Buf<T>, ld: i32| -> Result<(), Status> {
            let side = if left { "l" } else { "r" };
            if use_org {
                let name = format!("jac_offd_rotate_org_{side}");
                jl(run, &name, T::P, or, &args![skip_b, blocks32, n32, m, ld, jw, top, bottom, completed])
            } else {
                let name = format!("jac_offd_rotate_{side}");
                let a = args![skip_b, nb32, n32, m, ld, jw, top, bottom, completed, bc32];
                jl(run, &name, T::P, or, &a)
            }
        };
        let mut sweeps = 0i64;
        while sweeps < max_sweeps {
            // rocSOLVER reads the number of converged problems back after each sweep
            let mut done = 0i32;
            run.read((&mut done as *mut i32).cast(), completed, 4)?;
            if done as i64 == bc {
                break;
            }
            jl(run, "jac_diag", T::P, dk, &args![n32, ac, n32, eps, jw, completed])?;
            diag_rotate(run, false, yes, ac, n32)?;
            diag_rotate(run, true, yes, ac, n32)?;
            if vectors {
                diag_rotate(run, false, no, a, lda)?;
            }
            if half == 1 {
                offd(run, if vectors { jw } else { 0 })?;
                if vectors {
                    offd_rotate(run, false, no, a, lda)?;
                }
            } else {
                for _ in 0..even_blocks - 1 {
                    offd(run, jw)?;
                    offd_rotate(run, false, yes, ac, n32)?;
                    offd_rotate(run, true, yes, ac, n32)?;
                    if vectors {
                        offd_rotate(run, false, no, a, lda)?;
                    }
                    let sh = shape((1, 1, 1), t1, lmem_pairs);
                    jl(run, "jac_cycle_pairs", "", sh, &args![half32, top, bottom])?;
                }
            }
            sweeps += 1;
            let sw = sweeps as i32;
            let sh = shape(grid, t1, lmem_init);
            jl(run, "jac_calc_norm", T::P, sh, &args![n32, sw, res, acpy, norms, completed])?;
        }
        jl(
            run,
            "jac_finalize",
            T::P,
            shape(grid, t1, 0),
            &args![es, ev, n32, a, lda, res, ms, swp, w, inf, acpy, completed],
        )?;
    }
    Ok(())
}

/// The device address of problem 0's element of a contiguous per-problem array (residual, n_sweeps, info).
fn base<T>(b: &Buf<T>, elem: usize) -> u64 {
    (b.p as i64 + b.off * elem as i64) as u64
}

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
    let (vx, up) = (evect_of(evect), upper(uplo));
    let sort = match esort {
        251 => Some(false),
        252 => Some(true),
        _ => None,
    };
    crate::ck!(
        handle,
        sort.is_some() && vx.is_some() && up.is_some(),
        n >= 0 && lda >= n && max_sweeps > 0 && batch >= 0,
        (n == 0 || (has(&a) && has(&w))) && (batch == 0 || (has(&residual) && has(&n_sweeps) && has(&info)))
    );
    let vx = vx.unwrap_or(false);
    let mut sz = Sizes::default();
    syevj_size::<T>(&mut sz, vx, n, batch);
    let mut run = crate::start!(handle, sz.0);
    let x = Jac {
        a,
        lda,
        w,
        residual: base(&residual, size_of::<Re<T>>()),
        n_sweeps: base(&n_sweeps, 4),
        info: base(&info, 4),
    };
    st(syevj_run(&mut run, sort.unwrap_or(true), vx, up.unwrap_or(true), n, x, abstol.into(), max_sweeps, batch))
}
pub use syevj as heevj;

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
    let (it, vx, up) = (super::qr::itype(eform), evect_of(evect), upper(uplo));
    crate::ck!(
        handle,
        it.is_some() && vx.is_some() && up.is_some(),
        n >= 0 && lda >= n && ldb >= n && max_sweeps > 0 && batch >= 0,
        (n == 0 || (has(&a) && has(&b) && has(&w))) && (batch == 0 || (has(&residual) && has(&n_sweeps) && has(&info)))
    );
    let (it, vx, up) = (it.unwrap_or(1), vx.unwrap_or(false), up.unwrap_or(true));
    let mut sz = Sizes::default();
    if n > 0 {
        sz.work::<i32>(1, batch).work::<T>(n, batch);
        super::fact::chol_size(&mut sz, batch);
        sz.work::<T>(n, batch);
        syevj_size::<T>(&mut sz, vx, n, batch);
        bat::arrays_size(&mut sz, batch);
    }
    let mut run = crate::start!(handle, sz.0);
    let (res, swp, inf) = (base(&residual, size_of::<Re<T>>()), base(&n_sweeps, 4), base(&info, 4));
    st((|| {
        if batch == 0 {
            return Ok(());
        }
        if n == 0 {
            return reset(&run, &[(res, size_of::<Re<T>>()), (swp, 4), (inf, 4)], batch);
        }
        let iinfo = info32(&mut run, batch);
        let tw = run.work::<T>(n, batch);
        let uplo = Ch(if up { b'U' } else { b'L' });
        {
            // potrf's info is the caller's
            let _log = crate::logged!(rocsolver "potrf", "uplo:" => uplo, "n:" => n, "shiftA:" => 0, "lda:" => ldb,
                "bc:" => batch);
            super::fact::chol(&mut run, up, n, b, ldb, info, batch)?;
        }
        {
            let _log = crate::logged!(rocsolver "sygst_hegst", "itype:" => Ch(b'0' + it as u8), "uplo:" => uplo,
                "n:" => n, "shiftA:" => 0, "lda:" => lda, "shiftB:" => 0, "ldb:" => ldb, "bc:" => batch);
            super::qr::sygs2_run(&mut run, it, up, n, a, lda, b, ldb, batch)?;
        }
        let x = Jac { a, lda, w, residual: res, n_sweeps: swp, info: iinfo.addr(0, 4) };
        {
            let single = size_of::<Re<T>>() == 4;
            let _log = syevj_log(true, vx, up, n, lda, abstol.into(), single, max_sweeps, batch);
            syevj_run(&mut run, true, vx, up, n, x, abstol.into(), max_sweeps, batch)?;
        }
        let sh = Shape::linear(batch as u64, 256);
        jl(&run, "jac_sygv_update_info", "", sh, &args![inf, iinfo.addr(0, 4), n as i32, batch as i32])?;
        if !vx {
            return Ok(());
        }
        let arrays = run.take(3 * 8 * batch as usize);
        if it == 3 {
            let t = if up { b'C' } else { b'N' };
            let _log = crate::logged!(rocblas "trmm", "side:" => Ch(b'L'), "uplo:" => uplo, "trans:" => Ch(t),
                "diag:" => Ch(b'N'), "m:" => n, "n:" => n, "shiftA:" => 0, "lda:" => ldb, "shiftB:" => 0, "ldb:" => lda,
                "bc:" => batch);
            let t = t as i32;
            run.launch(&UTIL, "trmm", T::P, batch, &args![up as i32, t, n, n, b, ldb, a, lda, tw, batch])
        } else {
            let t = if up { b'N' } else { b'C' };
            bat::trsm(&mut run, true, up, t, false, n, n, (b, 0, ldb), (a, 0, lda), batch, arrays)
        }
    })())
}
pub use sygvj as hegvj;

/// rocblas_svect of gesvdj: Some((wanted, all)) for all, singular or none.
fn svect(v: u32) -> Option<(bool, bool)> {
    match v {
        191 => Some((true, true)),
        192 => Some((true, false)),
        194 => Some((false, false)),
        _ => None,
    }
}

/// gesvdj (V holds V^H) and gesvdj_notransv (V holds V): rocsolver_gesvdj_template and
/// rocsolver_gesvdj_notransv_template.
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
    let (lv, rv) = (svect(left), svect(right));
    let k = m.min(n);
    let (leftv, left_full) = lv.unwrap_or((false, false));
    let (rightv, right_full) = rv.unwrap_or((false, false));
    let vneed = if notransv || right_full { n } else { k };
    let sizes = m >= 0
        && n >= 0
        && lda >= m
        && max_sweeps > 0
        && ldu >= 1
        && ldv >= 1
        && batch >= 0
        && (!leftv || ldu >= m)
        && (!rightv || ldv >= vneed);
    crate::ck!(
        handle,
        lv.is_some() && rv.is_some(),
        sizes,
        (m * n == 0 || has(&a))
            && (batch == 0 || (has(&residual) && has(&n_sweeps) && has(&info)))
            && (k == 0 || has(&s))
            && (!left_full || m == 0 || has(&u))
            && (!(leftv && !left_full) || k == 0 || has(&u))
            && (!right_full || n == 0 || has(&v))
            && (!(rightv && !right_full) || k == 0 || has(&v))
    );
    let mut sz = Sizes::default();
    if k > 0 {
        bat::arrays_size(&mut sz, batch);
        sz.work::<T>(k * k, batch).work::<T>(m * n, batch).work::<T>(k, batch);
        sz.work::<T>(m.max(n), batch);
        syevj_size::<T>(&mut sz, true, k, batch);
        let (mut q1, mut q2) = (Sizes::default(), Sizes::default());
        bat::geqrf_size::<T>(&mut q1, m, n, batch);
        bat::geqrf_size::<T>(&mut q2, n, m, batch);
        sz.add(q1.0.max(q2.0));
    }
    let mut run = crate::start!(handle, sz.0);
    let (res, swp, inf) = (base(&residual, size_of::<Re<T>>()), base(&n_sweeps, 4), base(&info, 4));
    st((|| {
        if batch == 0 {
            return Ok(());
        }
        if k == 0 {
            return reset(&run, &[(res, size_of::<Re<T>>()), (swp, 4), (inf, 4)], batch);
        }
        let arrays = run.take(3 * 8 * batch as usize);
        let vutmp = run.work::<T>(k * k, batch);
        let work1 = run.work::<T>(m * n, batch);
        let tau = run.work::<T>(k, batch);
        let wq = run.work::<T>(m.max(n), batch);
        let (one, zero, mone) = (T::mk(1.0, 0.0), T::mk(0.0, 0.0), T::mk(-1.0, 0.0));
        let tol: f64 = abstol.into();
        let none = Ints::null();
        // the order of the Gram matrix, the factor (G, U or V) it lands in, and the other factor
        let (g, ldg, h, ldh, rows, cols) = if m >= n {
            let (vg, ldvg) = if notransv && rightv { (v, ldv) } else { (vutmp, n) };
            let (ug, ldug) = if leftv { (u, ldu) } else { (work1, m) };
            (vg, ldvg, ug, ldug, m, n)
        } else {
            let (ug, ldug) = if leftv { (u, ldu) } else { (vutmp, m) };
            let (vg, ldvg) = match (rightv, notransv) {
                (true, _) => (v, ldv),
                (false, true) => (work1, n),
                (false, false) => (work1, m),
            };
            (ug, ldug, vg, ldvg, m, n)
        };
        let _ = (rows, cols);
        let ac = (a, 0, lda);
        if m >= n {
            gemm_(&mut run, b'C', b'N', n, n, m, mone, ac, ac, zero, (g, 0, ldg), batch, arrays)?;
        } else {
            gemm_(&mut run, b'N', b'C', m, m, n, mone, ac, ac, zero, (g, 0, ldg), batch, arrays)?;
        }
        let x = Jac { a: g, lda: ldg, w: s, residual: res, n_sweeps: swp, info: inf };
        {
            let _log = syevj_log(true, true, true, k, ldg, tol, size_of::<Re<T>>() == 4, max_sweeps, batch);
            syevj_run(&mut run, true, true, true, k, x, tol, max_sweeps, batch)?;
        }
        let qr_log = |name: &'static str, r: i64, c: i64| crate::logged!(rocsolver name, "m:" => r, "n:" => c, "shiftA:" => 0, "lda:" => ldh, "bc:" => batch);
        let org_log = |name: &'static str, r: i64, c: i64, kk: i64| {
            crate::logged!(rocsolver name, "m:" => r, "n:" => c, "k:" => kk, "shiftA:" => 0, "lda:" => ldh,
                "bc:" => batch)
        };
        let fin = |run: &Run, r: Buf<T>, ldr: i64, other: Buf<T>, ldo: i64| -> Result<(), Status> {
            let blocks = (k as u64).div_ceil(256);
            let sh = Shape { grid: (blocks as u32, batch.min(CHUNK) as u32, 1), block: (256, 1, 1), shared: 0 };
            let a = args![k as i32, s, r, ldr as i32, other, ldo as i32, batch as i32];
            jl(run, "jac_gesvdj_finalize", T::P, sh, &a)
        };
        if m >= n {
            // U_gemm = A V, its QR, S from R's diagonal, Q
            gemm_(&mut run, b'N', b'N', m, n, n, one, ac, (g, 0, ldg), zero, (h, 0, ldh), batch, arrays)?;
            {
                let _log = qr_log("geqrf", m, n);
                bat::geqrf(&mut run, m, n, h, ldh, tau, batch)?;
            }
            fin(&run, h, ldh, g, ldg)?;
            if leftv {
                let cols = if left_full { m } else { n };
                let _log = org_log("orgqr_ungqr", m, cols, n);
                run.launch(&HOUSE, "orgq", T::P, batch, &args![0i32, m, cols, n, h, ldh, tau, wq, batch])?;
            }
            if rightv && !notransv {
                let _log = crate::logged!(kernel "(copy_trans_mat<T, T>)");
                lacpy(&run, n, n, g, ldg, v, ldv, 2, none, batch)?;
            }
        } else if notransv {
            // V_gemm = A^H U (n x m), its QR
            gemm_(&mut run, b'C', b'N', n, m, m, one, ac, (g, 0, ldg), zero, (h, 0, ldh), batch, arrays)?;
            {
                let _log = qr_log("geqrf", n, m);
                bat::geqrf(&mut run, n, m, h, ldh, tau, batch)?;
            }
            fin(&run, h, ldh, g, ldg)?;
            if rightv {
                let cols = if right_full { n } else { m };
                let _log = org_log("orgqr_ungqr", n, cols, m);
                run.launch(&HOUSE, "orgq", T::P, batch, &args![0i32, n, cols, m, h, ldh, tau, wq, batch])?;
            }
        } else {
            // V_gemm = U^H A (m x n), its LQ
            gemm_(&mut run, b'C', b'N', m, n, m, one, (g, 0, ldg), ac, zero, (h, 0, ldh), batch, arrays)?;
            {
                let _log = qr_log("gelqf", m, n);
                run.launch(&HOUSE, "qrfac", T::P, batch, &args![1i32, m, n, h, ldh, tau, wq, batch])?;
            }
            fin(&run, h, ldh, g, ldg)?;
            if rightv {
                let rows = if right_full { n } else { m };
                let _log = org_log("orglq_unglq", rows, n, m);
                run.launch(&HOUSE, "orgq", T::P, batch, &args![1i32, rows, n, m, h, ldh, tau, wq, batch])?;
            }
        }
        Ok(())
    })())
}

/// [`bat::gemm`] with the run borrowed mutably.
fn gemm_<T: Elem>(
    run: &mut Run,
    ta: u8,
    tb: u8,
    m: i64,
    n: i64,
    k: i64,
    alpha: T,
    a: (Buf<T>, i64, i64),
    b: (Buf<T>, i64, i64),
    beta: T,
    c: (Buf<T>, i64, i64),
    batch: i64,
    arrays: u64,
) -> Result<(), Status> {
    bat::gemm(run, ta, tb, m, n, k, alpha, a, b, beta, c, batch, arrays)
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

/// a / b rounded up, for positive integers.
fn cdiv(a: i64, b: i64) -> i64 {
    (a + b - 1) / b
}
