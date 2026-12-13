//! rocSOLVER 7.2.4's blocked algorithms (library/src/lapack/roclapack_*.hpp and auxiliary/rocauxiliary_*.hpp),
//! with its block sizes and switch points (include/ideal_sizes.hpp): the same panels, the same level-3 updates in
//! the same order (cuBLAS's gemm, trsm, trmm, hemm and her2k where rocSOLVER calls rocBLAS's, `l3`), and the
//! unblocked pieces as this crate's kernels (one block per problem where rocSOLVER's are, or whole-GPU level-2
//! steps, `l3`'s gemv / ger / scal, where rocSOLVER calls rocBLAS's level 2 on large matrices).
//!
//! Each routine takes its workspace as one array of elements per problem (`ws`, `*_ws` gives its size, carved as
//! the routine says) plus the temporaries of `Ex` (`*_tmp`).
//!
//! Each routine logs itself as its rocSOLVER template (ROCSOLVER_ENTER's name and arguments, the shifts from the
//! matrices' `Buf::off`; the workspace pieces count from 0, as rocSOLVER's separate arrays), its calls as
//! rocSOLVER's (`l3`'s rocBLAS and rocsolver_gemm / trsm entries, the kernels' names), where rocSOLVER logs them.
#![allow(clippy::too_many_arguments)]

use super::common::*;
use super::l3::{self, Ex};
use crate::log::Ch;
use crate::run::{BLK, HOUSE, Sizes, UTIL};
use zlocm_rocsolver_sys::rocblas_handle;

/// Adds the workspace of a routine of this module: `ws` elements of T per problem and an `Ex` with `tmp`
/// elements of temporaries per problem (`arrays`: the call's matrices are arrays of pointers).
pub fn sizes<T>(sz: &mut Sizes, batch: i64, arrays: bool, ws: i64, tmp: i64) {
    sz.work::<T>(ws, batch);
    Ex::size(sz, batch, l3::tmp_bytes::<T>(tmp, batch, arrays));
}

/// Takes the workspace `sizes` added: the `Ex` and the routine's `ws`.
pub fn take<T>(run: &mut Run, batch: i64, arrays: bool, ws: i64, tmp: i64) -> (Ex<'_>, Buf<T>) {
    let w = run.work::<T>(ws, batch);
    (Ex::new(run, batch, l3::tmp_bytes::<T>(tmp, batch, arrays)), w)
}

/// Runs `f` on the handle's stream with the workspace of `sizes`.
pub fn call<T>(
    handle: rocblas_handle,
    batch: i64,
    arrays: bool,
    ws: i64,
    tmp: i64,
    f: impl FnOnce(&mut Ex, Buf<T>) -> Result<(), Status>,
) -> Status {
    let mut sz = Sizes::default();
    sizes::<T>(&mut sz, batch, arrays, ws, tmp);
    let mut run = crate::start!(handle, sz.0);
    let (mut ex, w) = take::<T>(&mut run, batch, arrays, ws, tmp);
    st(f(&mut ex, w))
}

// ideal_sizes.hpp
pub const GEQXF_BLOCKSIZE: i64 = 64;
pub const GEQXF_SWITCHSIZE: i64 = 128;
pub const GQX_BLOCKSIZE: i64 = 64;
pub const GQX_SWITCHSIZE: i64 = 128;
pub const MQX_BLOCKSIZE: i64 = 64;
pub const GEBRD_BLOCKSIZE: i64 = 32;
pub const GEBRD_SWITCHSIZE: i64 = 64;
pub const TRD_BLOCKSIZE: i64 = 64;
pub const TRD_SWITCHSIZE: i64 = 256;
pub const GST_BLOCKSIZE: i64 = 64;
pub const GETRI_TINY_SIZE: i64 = 43;
pub const GETRI_BATCH_TINY_SIZE: i64 = 35;
/// rocSOLVER's small-size getri kernel (getri_run_small) serves up to this order.
pub const GETRI_MAX_COLS: i64 = 64;

/// get_index of lib_host_helpers.hpp: the first interval `dim` is at most, else their count.
fn index(intervals: &[i64], dim: i64) -> usize {
    intervals.iter().position(|&i| dim <= i).unwrap_or(intervals.len())
}

/// trtri's block size (0: rocBLAS's trtri).
pub fn trtri_blk(batched: bool, n: i64) -> i64 {
    if batched { [0, 16, 32, 0][index(&[32, 245, 1009], n)] } else { [0, 0][index(&[0], n)] }
}

/// getri's block size (0: n).
pub fn getri_blk(batched: bool, n: i64) -> i64 {
    if batched { [32, 0, 256][index(&[505, 2049], n)] } else { [0, 256][index(&[1185], n)] }
}

/// Blocks of 256 threads covering `x` elements (grid-stride kernels: at most 4096).
fn tiles(x: i64) -> i64 {
    ((x + 255) / 256).clamp(1, 4096)
}

/// The piece of `ws` (per problem) from element `at`, as an array of its own (offset 0: logged with shift 0, as
/// rocSOLVER's separate workspace arrays are).
fn at<T>(ws: Buf<T>, at: i64) -> Buf<T> {
    let mut w = ws.at(at);
    if w.arr == 0 && !w.p.is_null() {
        w.p = (w.p as usize + (w.off as usize) * size_of::<T>()) as *mut std::ffi::c_void;
        w.off = 0;
    }
    w
}

fn one<T: Elem>() -> T {
    T::mk(1.0, 0.0)
}
fn mone<T: Elem>() -> T {
    T::mk(-1.0, 0.0)
}
fn zero<T: Elem>() -> T {
    T::mk(0.0, 0.0)
}

/// The conjugate transpose character of T.
fn ct<T: Elem>() -> u8 {
    if T::COMPLEX { b'C' } else { b'T' }
}

/// The m x n A := 0.
fn set_zero<T: Elem>(ex: &Ex, m: i64, n: i64, a: Buf<T>, lda: i64) -> Result<(), Status> {
    l3::mset(ex, m, n, a, lda, 0.0, 0.0)
}

// ------------------------------------------------------------------------------------------------------------
// larft / larfb

/// Workspace of `larft`: k elements.
pub fn larft_ws(k: i64) -> i64 {
    k
}

/// F (k x k, ldf) := the triangular factor of the block reflector of the k reflectors in V (of length n), as
/// rocsolver_larft_template: F = V2^H V2 by gemm when n > k, the unit part added (set_triangular), then the
/// triangular recurrence (larft_kernel_forward / _backward, here for every k). ws: `larft_ws`.
pub fn larft<T: Elem>(
    ex: &mut Ex,
    fwd: bool,
    colwise: bool,
    n: i64,
    k: i64,
    v: Buf<T>,
    ldv: i64,
    tau: Buf<T>,
    f: Buf<T>,
    ldf: i64,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "larft", "direct:" => Ch(if fwd { b'F' } else { b'B' }),
        "storev:" => Ch(if colwise { b'C' } else { b'R' }), "n:" => n, "k:" => k, "shiftV:" => v.off, "ldv:" => ldv,
        "ldf:" => ldf, "bc:" => ex.batch);
    if n == 0 || k <= 0 || ex.batch == 0 {
        return Ok(());
    }
    let use_gemm = n > k;
    let (u1, u2) = if use_gemm { (k, n - k) } else { (n, 0) };
    let ctc = b'C';
    if use_gemm {
        match (fwd, colwise) {
            (true, true) => {
                let vv = v.at(u1);
                l3::rgemm(ex, ctc, b'N', k, k, u2, one(), vv, ldv, vv, ldv, zero(), f, ldf)?
            }
            (false, true) => l3::rgemm(ex, ctc, b'N', k, k, u2, one(), v, ldv, v, ldv, zero(), f, ldf)?,
            (true, false) => {
                let vv = v.at(u1 * ldv);
                l3::rgemm(ex, b'N', ctc, k, k, u2, one(), vv, ldv, vv, ldv, zero(), f, ldf)?
            }
            (false, false) => l3::rgemm(ex, b'N', ctc, k, k, u2, one(), v, ldv, v, ldv, zero(), f, ldf)?,
        }
    }
    let b = ex.batch;
    let (fw, cw, add) = (fwd as i32, colwise as i32, use_gemm as i32);
    let tiles = tiles(k * k);
    drop(crate::logged!(kernel "set_triangular"));
    ex.run.launch_grid(&BLK, "larft_settri", T::P, tiles, 1, b, &args![n, k, v, ldv, tau, f, ldf, fw, cw, add, b])?;
    drop(crate::logged!(kernel "set_tau"));
    ex.run.launch_grid(&BLK, "negate", T::P, 1, 1, b, &args![k, tau, b])?;
    // the triangular recurrence (one kernel here), logged as rocSOLVER's
    super::trace::larft_tri::<T>(fwd, colwise, n, k, u1, u2, v.off, ldv, ldf, b);
    let vs = if fwd {
        v
    } else if colwise {
        v.at(u2)
    } else {
        v.at(u2 * ldv)
    };
    ex.run.launch(&BLK, "larft_tri_1", T::P, b, &args![fw, cw, u1, k, vs, ldv, tau, f, ldf, ws, b])?;
    ex.run.launch_grid(&BLK, "negate", T::P, 1, 1, b, &args![k, tau, b])
}

/// Workspace of `larfb` (its tmptr): k x n (left) or m x k.
pub fn larfb_ws(left: bool, m: i64, n: i64, k: i64) -> i64 {
    k * if left { n } else { m }
}

/// Temporaries of `larfb` (a batch's trmms).
pub fn larfb_tmp(left: bool, m: i64, n: i64, k: i64) -> i64 {
    if left { l3::trmm_tmp(true, k, n) } else { l3::trmm_tmp(false, m, k) }
}

/// A := op(H) A (left) or A op(H), H = I - V F V^H the block reflector of `larft` (rocsolver_larfb_template:
/// W = A1, W := V1^H W (trmm), W += V2^H A2 (gemm), W := op(F) W (trmm), A2 -= V2 W (gemm), W := V1 W (trmm),
/// A1 -= W). `tr` b'N', b'T' or b'C'. ws: `larfb_ws`.
pub fn larfb<T: Elem>(
    ex: &mut Ex,
    left: bool,
    tr: u8,
    fwd: bool,
    colwise: bool,
    m: i64,
    n: i64,
    k: i64,
    v: Buf<T>,
    ldv: i64,
    f: Buf<T>,
    ldf: i64,
    a: Buf<T>,
    lda: i64,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "larfb", "side:" => Ch(if left { b'L' } else { b'R' }), "trans:" => Ch(tr),
        "direct:" => Ch(if fwd { b'F' } else { b'B' }), "storev:" => Ch(if colwise { b'C' } else { b'R' }), "m:" => m,
        "n:" => n, "k:" => k, "shiftV:" => v.off, "ldv:" => ldv, "shiftF:" => f.off, "ldf:" => ldf,
        "shiftA:" => a.off, "lda:" => lda, "bc:" => ex.batch);
    if m == 0 || n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let ctc = b'C';
    let transt = if left && tr == b'T' { ctc } else { tr };
    let (order, ldw, trap) = if left { (n, k, m > k) } else { (k, m, n > k) };
    let (a1, a2) = match (left, fwd) {
        (true, true) => (a, a.at(k)),
        (true, false) => (a.at(m - k), a),
        (false, true) => (a, a.at(k * lda)),
        (false, false) => (a.at((n - k) * lda), a),
    };
    let nn = if left { m } else { n };
    let (mut transp, upper_v, v1, v2) = if colwise {
        let tp = if left { ctc } else { b'N' };
        if fwd { (tp, false, v, v.at(k)) } else { (tp, true, v.at(nn - k), v) }
    } else {
        let tp = if left { b'N' } else { ctc };
        if fwd { (tp, true, v, v.at(k * ldv)) } else { (tp, false, v.at((nn - k) * ldv), v) }
    };
    let upper_t = fwd;
    let w = ws;
    l3::mcopy(ex, ldw, order, a1, lda, w, ldw, 0, 0, 0, 0, None)?;
    l3::trmm(ex, left, upper_v, transp, true, ldw, order, one(), v1, ldv, w, ldw)?;
    if trap {
        if left {
            l3::rgemm(ex, transp, b'N', ldw, order, m - k, one(), v2, ldv, a2, lda, one(), w, ldw)?;
        } else {
            l3::rgemm(ex, b'N', transp, ldw, order, n - k, one(), a2, lda, v2, ldv, one(), w, ldw)?;
        }
    }
    l3::trmm(ex, left, upper_t, transt, false, ldw, order, one(), f, ldf, w, ldw)?;
    transp = if transp == b'N' { ctc } else { b'N' };
    if trap {
        if left {
            l3::rgemm(ex, transp, b'N', m - k, order, ldw, mone(), v2, ldv, w, ldw, one(), a2, lda)?;
        } else {
            l3::rgemm(ex, b'N', transp, ldw, n - k, order, mone(), w, ldw, v2, ldv, one(), a2, lda)?;
        }
    }
    l3::trmm(ex, left, upper_v, transp, true, ldw, order, one(), v1, ldv, w, ldw)?;
    l3::madd(ex, ldw, order, -1.0, w, ldw, a1, lda)
}

/// Workspace (per problem) of a routine built of larft and larfb on blocks of `nb`, and of the unblocked kernels:
/// F (nb x nb) | larft's | larfb's | the kernels' (kw elements).
fn lt_ws(nb: i64, larfb_w: i64, kw: i64) -> i64 {
    nb * nb + larft_ws(nb) + larfb_w + kw
}

/// The pieces of `lt_ws`: F, larft's, larfb's, the kernels'.
fn lt_split<T>(ws: Buf<T>, nb: i64, larfb_w: i64) -> (Buf<T>, Buf<T>, Buf<T>, Buf<T>) {
    let f = at(ws, 0);
    let lt = at(ws, nb * nb);
    let lb = at(ws, nb * nb + nb);
    let kw = at(ws, nb * nb + nb + larfb_w);
    (f, lt, lb, kw)
}

// ------------------------------------------------------------------------------------------------------------
// Householder factorizations: gelqf, geqlf, gerqf (geqrf is cuSOLVER's, `qr::factor`)

/// Workspace of `gexqf`.
pub fn gexqf_ws(m: i64, n: i64) -> i64 {
    lt_ws(GEQXF_BLOCKSIZE, GEQXF_BLOCKSIZE * m.max(n), m.max(n))
}

/// Temporaries of `gexqf`.
pub fn gexqf_tmp(m: i64, n: i64) -> i64 {
    larfb_tmp(true, m, n, GEQXF_BLOCKSIZE).max(larfb_tmp(false, m, n, GEQXF_BLOCKSIZE))
}

/// The unblocked factorization (kind 1 LQ, 2 QL, 3 RQ, 0 QR) of the m x n A, one block per problem.
fn gexq2<T: Elem>(
    ex: &Ex,
    kind: i32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    kw: Buf<T>,
) -> Result<(), Status> {
    let _log = super::trace::gexq2::<T>(kind, m, n, a.off, lda, ex.batch);
    if m <= 0 || n <= 0 {
        return Ok(());
    }
    let b = ex.batch;
    ex.run.launch(&HOUSE, "qrfac", T::P, b, &args![kind, m, n, a, lda, tau, kw, b])
}

/// gelqf (kind 1), geqlf (2) or gerqf (3), as rocsolver_ge{lq,ql,rq}f_template: blocks of 64 (larft + larfb on the
/// rest) while more than 128 rows / columns remain. ws: `gexqf_ws`.
pub fn gexqf<T: Elem>(
    ex: &mut Ex,
    kind: i32,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    ws: Buf<T>,
) -> Result<(), Status> {
    let name = ["geqrf", "gelqf", "geqlf", "gerqf"][kind as usize];
    let _log = crate::logged!(rocsolver name, "m:" => m, "n:" => n, "shiftA:" => a.off, "lda:" => lda,
        "bc:" => ex.batch);
    if m == 0 || n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let nb = GEQXF_BLOCKSIZE;
    let (f, lt, lb, kw) = lt_split(ws, nb, nb * m.max(n));
    if m <= GEQXF_SWITCHSIZE || n <= GEQXF_SWITCHSIZE {
        return gexq2(ex, kind, m, n, a, lda, tau, kw);
    }
    let dim = m.min(n);
    let at2 = |i: i64, j: i64| a.at(i + j * lda);
    match kind {
        1 => {
            let mut j = 0;
            while j < dim - GEQXF_SWITCHSIZE {
                let jb = (dim - j).min(nb);
                gexq2(ex, 1, jb, n - j, at2(j, j), lda, tau.at(j), kw)?;
                if j + jb < m {
                    larft(ex, true, false, n - j, jb, at2(j, j), lda, tau.at(j), f, nb, lt)?;
                    larfb(
                        ex,
                        false,
                        b'N',
                        true,
                        false,
                        m - j - jb,
                        n - j,
                        jb,
                        at2(j, j),
                        lda,
                        f,
                        nb,
                        at2(j + jb, j),
                        lda,
                        lb,
                    )?;
                }
                j += nb;
            }
            if j < dim {
                gexq2(ex, 1, m - j, n - j, at2(j, j), lda, tau.at(j), kw)?;
            }
            Ok(())
        }
        _ => {
            let k = dim;
            let ki = ((k - GEQXF_SWITCHSIZE - 1) / nb) * nb;
            let kk = k.min(ki + nb);
            let mut j = k - kk + ki;
            let (mut mu, mut nu) = (m, n);
            while j >= k - kk {
                let jb = (k - j).min(nb);
                if kind == 2 {
                    let col = n - k + j;
                    gexq2(ex, 2, m - k + j + jb, jb, at2(0, col), lda, tau.at(j), kw)?;
                    if col > 0 {
                        larft(ex, false, true, m - k + j + jb, jb, at2(0, col), lda, tau.at(j), f, nb, lt)?;
                        let tr = b'C';
                        larfb(ex, true, tr, false, true, m - k + j + jb, col, jb, at2(0, col), lda, f, nb, a, lda, lb)?;
                    }
                } else {
                    let row = m - k + j;
                    gexq2(ex, 3, jb, n - k + j + jb, at2(row, 0), lda, tau.at(j), kw)?;
                    if row > 0 {
                        larft(ex, false, false, n - k + j + jb, jb, at2(row, 0), lda, tau.at(j), f, nb, lt)?;
                        larfb(
                            ex,
                            false,
                            b'N',
                            false,
                            false,
                            row,
                            n - k + j + jb,
                            jb,
                            at2(row, 0),
                            lda,
                            f,
                            nb,
                            a,
                            lda,
                            lb,
                        )?;
                    }
                }
                j -= nb;
                mu = m - k + j + jb;
                nu = n - k + j + jb;
            }
            if mu > 0 && nu > 0 {
                gexq2(ex, kind, mu, nu, a, lda, tau, kw)?;
            }
            Ok(())
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
// org / ung: orgqr, orglq, orgql, orgbr, orgtr

/// Workspace of `orgxx` (kind 0 QR, 1 LQ, 2 QL) and of orgbr / orgtr (which add an n x n copy, `shift_ws`).
pub fn org_ws(m: i64, n: i64) -> i64 {
    lt_ws(GQX_BLOCKSIZE, GQX_BLOCKSIZE * m.max(n), m.max(n))
}

/// Temporaries of `orgxx`.
pub fn org_tmp(m: i64, n: i64) -> i64 {
    larfb_tmp(true, m, n, GQX_BLOCKSIZE).max(larfb_tmp(false, m, n, GQX_BLOCKSIZE))
}

/// The unblocked org2r (0), orgl2 (1) or org2l (2), one block per problem.
fn org2<T: Elem>(
    ex: &Ex,
    kind: i32,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    kw: Buf<T>,
) -> Result<(), Status> {
    let _log = super::trace::org2::<T>(kind, m, n, k, a.off, lda, ex.batch);
    if m <= 0 || n <= 0 {
        return Ok(());
    }
    let b = ex.batch;
    ex.run.launch(&HOUSE, "orgq", T::P, b, &args![kind, m, n, k, a, lda, tau, kw, b])
}

/// orgqr (kind 0), orglq (1) or orgql (2) as rocSOLVER's: unblocked up to k = 128, else blocks of 64 from the last
/// (first, for QL), each applied to the columns (rows) after it by larft + larfb and then generated. ws: `org_ws`.
pub fn orgxx<T: Elem>(
    ex: &mut Ex,
    kind: i32,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    ws: Buf<T>,
) -> Result<(), Status> {
    let name = ["orgqr_ungqr", "orglq_unglq", "orgql_ungql"][kind as usize];
    let _log = crate::logged!(rocsolver name, "m:" => m, "n:" => n, "k:" => k, "shiftA:" => a.off, "lda:" => lda,
        "bc:" => ex.batch);
    if m == 0 || n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let jb = GQX_BLOCKSIZE;
    let (f, lt, lb, kw) = lt_split(ws, jb, jb * m.max(n));
    if k <= GQX_SWITCHSIZE {
        return org2(ex, kind, m, n, k, a, lda, tau, kw);
    }
    let at2 = |i: i64, j: i64| a.at(i + j * lda);
    match kind {
        0 => {
            let mut j = ((k - GQX_SWITCHSIZE - 1) / jb) * jb;
            let kk = k.min(j + jb);
            if kk < n {
                set_zero(ex, kk, n - kk, at2(0, kk), lda)?;
                org2(ex, 0, m - kk, n - kk, k - kk, at2(kk, kk), lda, tau.at(kk), kw)?;
            }
            while j >= 0 {
                if j + jb < n {
                    larft(ex, true, true, m - j, jb, at2(j, j), lda, tau.at(j), f, jb, lt)?;
                    larfb(
                        ex,
                        true,
                        b'N',
                        true,
                        true,
                        m - j,
                        n - j - jb,
                        jb,
                        at2(j, j),
                        lda,
                        f,
                        jb,
                        at2(j, j + jb),
                        lda,
                        lb,
                    )?;
                }
                if j > 0 {
                    set_zero(ex, j, jb, at2(0, j), lda)?;
                }
                org2(ex, 0, m - j, jb, jb, at2(j, j), lda, tau.at(j), kw)?;
                j -= jb;
            }
        }
        1 => {
            let mut j = ((k - GQX_SWITCHSIZE - 1) / jb) * jb;
            let kk = k.min(j + jb);
            if kk < m {
                set_zero(ex, m - kk, kk, at2(kk, 0), lda)?;
                org2(ex, 1, m - kk, n - kk, k - kk, at2(kk, kk), lda, tau.at(kk), kw)?;
            }
            while j >= 0 {
                if j + jb < m {
                    larft(ex, true, false, n - j, jb, at2(j, j), lda, tau.at(j), f, jb, lt)?;
                    let tr = b'C';
                    larfb(
                        ex,
                        false,
                        tr,
                        true,
                        false,
                        m - j - jb,
                        n - j,
                        jb,
                        at2(j, j),
                        lda,
                        f,
                        jb,
                        at2(j + jb, j),
                        lda,
                        lb,
                    )?;
                }
                if j > 0 {
                    set_zero(ex, jb, j, at2(j, 0), lda)?;
                }
                org2(ex, 1, jb, n - j, jb, at2(j, j), lda, tau.at(j), kw)?;
                j -= jb;
            }
        }
        _ => {
            let kk = k.min(((k - GQX_SWITCHSIZE + jb - 1) / jb) * jb);
            let mut j = k - kk;
            if kk < m {
                set_zero(ex, kk, n - kk, at2(m - kk, 0), lda)?;
                org2(ex, 2, m - kk, n - kk, k - kk, a, lda, tau, kw)?;
            }
            while j < k {
                let col = n - k + j;
                if col > 0 {
                    larft(ex, false, true, m - k + j + jb, jb, at2(0, col), lda, tau.at(j), f, jb, lt)?;
                    larfb(ex, true, b'N', false, true, m - k + j + jb, col, jb, at2(0, col), lda, f, jb, a, lda, lb)?;
                }
                if j > 0 {
                    set_zero(ex, k - j - jb, jb, at2(m - k + j + jb, col), lda)?;
                }
                org2(ex, 2, m - k + j + jb, jb, jb, at2(0, col), lda, tau.at(j), kw)?;
                j += jb;
            }
        }
    }
    Ok(())
}

/// Workspace of `shift`: an n x n copy.
pub fn shift_ws(n: i64) -> i64 {
    n * n
}

/// The reflectors of A (n x n) shifted (dir 0 right, 1 left, 2 down) with the identity's first (last) row and
/// column, as LAPACK's orgtr / orgbr before generating the factor (rocSOLVER's copyshift_* kernels).
fn shift<T: Elem>(ex: &Ex, dir: i32, n: i64, a: Buf<T>, lda: i64, w: Buf<T>) -> Result<(), Status> {
    if n <= 0 {
        return Ok(());
    }
    l3::mcopy(ex, n, n, a, lda, w, n, 0, 0, 0, 0, None)?;
    let tiles = tiles(n * n);
    ex.run.launch_grid(&BLK, "shift", T::P, tiles, 1, ex.batch, &args![dir, n, a, lda, w, ex.batch])
}

/// orgbr (column-wise: Q, row-wise: P^H) as rocsolver_orgbr_ungbr_template. ws: `org_ws` + `shift_ws(m.min(n))`.
pub fn orgbr<T: Elem>(
    ex: &mut Ex,
    colwise: bool,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "orgbr_ungbr", "storev:" => Ch(if colwise { b'C' } else { b'R' }), "m:" => m,
        "n:" => n, "k:" => k, "shiftA:" => a.off, "lda:" => lda, "bc:" => ex.batch);
    if m == 0 || n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let sw = at(ws, org_ws(m, n));
    if colwise {
        if m >= k {
            orgxx(ex, 0, m, n, k, a, lda, tau, ws)
        } else {
            shift(ex, 0, m, a, lda, sw)?;
            orgxx(ex, 0, m - 1, m - 1, m - 1, a.at(1 + lda), lda, tau, ws)
        }
    } else if n > k {
        orgxx(ex, 1, m, n, k, a, lda, tau, ws)
    } else {
        shift(ex, 2, n, a, lda, sw)?;
        orgxx(ex, 1, n - 1, n - 1, n - 1, a.at(1 + lda), lda, tau, ws)
    }
}

/// orgtr as rocsolver_orgtr_ungtr_template (orgql of the shifted reflectors for upper, orgqr for lower). ws:
/// `org_ws(n, n)` + `shift_ws(n)`.
pub fn orgtr<T: Elem>(
    ex: &mut Ex,
    upper: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "orgtr_ungtr", "uplo:" => Ch(if upper { b'U' } else { b'L' }), "n:" => n,
        "shiftA:" => a.off, "lda:" => lda, "bc:" => ex.batch);
    if n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let sw = at(ws, org_ws(n, n));
    if upper {
        shift(ex, 1, n, a, lda, sw)?;
        orgxx(ex, 2, n - 1, n - 1, n - 1, a, lda, tau, ws)
    } else {
        shift(ex, 0, n, a, lda, sw)?;
        orgxx(ex, 0, n - 1, n - 1, n - 1, a.at(1 + lda), lda, tau, ws)
    }
}

// ------------------------------------------------------------------------------------------------------------
// orm / unm: ormqr, ormlq, ormql, ormbr, ormtr

/// Workspace of `ormxx`, ormbr and ormtr.
pub fn orm_ws(m: i64, n: i64) -> i64 {
    lt_ws(MQX_BLOCKSIZE, MQX_BLOCKSIZE * m.max(n), m.max(n))
}

/// Temporaries of `ormxx`.
pub fn orm_tmp(m: i64, n: i64) -> i64 {
    larfb_tmp(true, m, n, MQX_BLOCKSIZE).max(larfb_tmp(false, m, n, MQX_BLOCKSIZE))
}

/// The unblocked orm2r (0), orml2 (1) or orm2l (2), one block per problem.
fn orm2<T: Elem>(
    ex: &Ex,
    kind: i32,
    left: bool,
    tr: u8,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    c: Buf<T>,
    ldc: i64,
    kw: Buf<T>,
) -> Result<(), Status> {
    let _log = super::trace::orm2::<T>(kind, left, tr, m, n, k, a.off, lda, c.off, ldc, ex.batch);
    if m <= 0 || n <= 0 || k <= 0 {
        return Ok(());
    }
    let b = ex.batch;
    let (l, t) = (left as i32, tr as i32);
    ex.run.launch(&HOUSE, "ormq", T::P, b, &args![kind, l, t, m, n, k, a, lda, tau, c, ldc, kw, b])
}

/// ormqr (kind 0), ormlq (1) or ormql (2) as rocSOLVER's: unblocked up to k = 64, else larft + larfb on blocks of
/// 64 in the order op(Q) needs. `tr` b'N', b'T' or b'C'. ws: `orm_ws`.
pub fn ormxx<T: Elem>(
    ex: &mut Ex,
    kind: i32,
    left: bool,
    tr: u8,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    c: Buf<T>,
    ldc: i64,
    ws: Buf<T>,
) -> Result<(), Status> {
    let name = ["ormqr_unmqr", "ormlq_unmlq", "ormql_unmql"][kind as usize];
    let _log = crate::logged!(rocsolver name, "side:" => Ch(if left { b'L' } else { b'R' }), "trans:" => Ch(tr), "m:" => m, "n:" => n, "k:" => k,
        "shiftA:" => a.off, "lda:" => lda, "shiftC:" => c.off, "ldc:" => ldc, "bc:" => ex.batch);
    if m == 0 || n == 0 || k == 0 || ex.batch == 0 {
        return Ok(());
    }
    let ldw = MQX_BLOCKSIZE;
    let (f, lt, lb, kw) = lt_split(ws, ldw, ldw * m.max(n));
    if k <= ldw {
        return orm2(ex, kind, left, tr, m, n, k, a, lda, tau, c, ldc, kw);
    }
    let transpose = tr != b'N';
    let nq = if left { m } else { n };
    // forward (first block first) or backward
    let forward = match kind {
        0 => left == transpose,
        _ => left != transpose,
    };
    let (start, step) = if forward { (0, 1) } else { ((k - 1) / ldw * ldw, -1) };
    let mut j = 0;
    while j < k {
        let i = start + step * j;
        let ib = ldw.min(k - i);
        match kind {
            0 => {
                let (nrow, ncol, ic, jc) = if left { (m - i, n, i, 0) } else { (m, n - i, 0, i) };
                let ai = a.at(i + i * lda);
                larft(ex, true, true, nq - i, ib, ai, lda, tau.at(i), f, ldw, lt)?;
                larfb(ex, left, tr, true, true, nrow, ncol, ib, ai, lda, f, ldw, c.at(ic + jc * ldc), ldc, lb)?;
            }
            1 => {
                let (nrow, ncol, ic, jc) = if left { (m - i, n, i, 0) } else { (m, n - i, 0, i) };
                let ai = a.at(i + i * lda);
                let trb = if transpose { b'N' } else { ct::<T>() };
                larft(ex, true, false, nq - i, ib, ai, lda, tau.at(i), f, ldw, lt)?;
                larfb(ex, left, trb, true, false, nrow, ncol, ib, ai, lda, f, ldw, c.at(ic + jc * ldc), ldc, lb)?;
            }
            _ => {
                let (nrow, ncol) = if left { (m - k + i + ib, n) } else { (m, n - k + i + ib) };
                let ai = a.at(i * lda);
                larft(ex, false, true, nq - k + i + ib, ib, ai, lda, tau.at(i), f, ldw, lt)?;
                larfb(ex, left, tr, false, true, nrow, ncol, ib, ai, lda, f, ldw, c, ldc, lb)?;
            }
        }
        j += ldw;
    }
    Ok(())
}

/// ormbr as rocsolver_ormbr_unmbr_template. ws: `orm_ws`.
pub fn ormbr<T: Elem>(
    ex: &mut Ex,
    colwise: bool,
    left: bool,
    tr: u8,
    m: i64,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    c: Buf<T>,
    ldc: i64,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "ormbr_unmbr", "storev:" => Ch(if colwise { b'C' } else { b'R' }),
        "side:" => Ch(if left { b'L' } else { b'R' }), "trans:" => Ch(tr), "m:" => m, "n:" => n, "k:" => k, "shiftA:" => a.off, "lda:" => lda,
        "shiftC:" => c.off, "ldc:" => ldc, "bc:" => ex.batch);
    if m == 0 || n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let nq = if left { m } else { n };
    let (rows, cols, rowc, colc) = if left { (m - 1, n, 1, 0) } else { (m, n - 1, 0, 1) };
    let cs = c.at(rowc + colc * ldc);
    if colwise {
        if nq >= k {
            ormxx(ex, 0, left, tr, m, n, k, a, lda, tau, c, ldc, ws)
        } else {
            ormxx(ex, 0, left, tr, rows, cols, nq - 1, a.at(1), lda, tau, cs, ldc, ws)
        }
    } else {
        let trp = if tr == b'N' { ct::<T>() } else { b'N' };
        if nq > k {
            ormxx(ex, 1, left, trp, m, n, k, a, lda, tau, c, ldc, ws)
        } else {
            ormxx(ex, 1, left, trp, rows, cols, nq - 1, a.at(lda), lda, tau, cs, ldc, ws)
        }
    }
}

/// ormtr as rocsolver_ormtr_unmtr_template (ormql for upper, ormqr for lower, on the shifted reflectors). ws:
/// `orm_ws`.
pub fn ormtr<T: Elem>(
    ex: &mut Ex,
    left: bool,
    upper: bool,
    tr: u8,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    tau: Buf<T>,
    c: Buf<T>,
    ldc: i64,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "ormtr_unmtr", "side:" => Ch(if left { b'L' } else { b'R' }), "uplo:" => Ch(if upper { b'U' } else { b'L' }),
        "trans:" => Ch(tr), "m:" => m, "n:" => n, "shiftA:" => a.off, "lda:" => lda, "shiftC:" => c.off,
        "ldc:" => ldc, "bc:" => ex.batch);
    if m == 0 || n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let nq = if left { m } else { n };
    let (rows, cols, rowc, colc) = if left { (m - 1, n, 1, 0) } else { (m, n - 1, 0, 1) };
    if upper {
        ormxx(ex, 2, left, tr, rows, cols, nq - 1, a.at(lda), lda, tau, c, ldc, ws)
    } else {
        ormxx(ex, 0, left, tr, rows, cols, nq - 1, a.at(1), lda, tau, c.at(rowc + colc * ldc), ldc, ws)
    }
}

// ------------------------------------------------------------------------------------------------------------
// gebrd / labrd

/// Workspace of `gebrd`: X (m x 32) | Y (n x 32) | gebd2's (max(m, n)).
pub fn gebrd_ws(m: i64, n: i64) -> i64 {
    GEBRD_BLOCKSIZE * (m + n) + m.max(n)
}

/// labrd as rocsolver_labrd_template (LAPACK's labrd; each step's gemvs over the trailing matrix on the whole GPU).
pub fn labrd<T: Elem>(
    ex: &mut Ex,
    m: i64,
    n: i64,
    k: i64,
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
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "labrd", "m:" => m, "n:" => n, "k:" => k, "shiftA:" => a.off, "lda:" => lda,
        "shiftX:" => x.off, "ldx:" => ldx, "shiftY:" => y.off, "ldy:" => ldy, "bc:" => ex.batch);
    if m == 0 || n == 0 || k == 0 || ex.batch == 0 {
        return Ok(());
    }
    let ex = &*ex;
    let a_ = |i: i64, j: i64| a.at(i + j * lda);
    let x_ = |i: i64, j: i64| x.at(i + j * ldx);
    let y_ = |i: i64, j: i64| y.at(i + j * ldy);
    let cx = T::COMPLEX;
    let b = ex.batch;
    let set_diag = |dd: Buf<Re<T>>, aa: Buf<T>, setone: bool| -> Result<(), Status> {
        let s = setone as i32;
        ex.run.launch_grid(&BLK, "set_diag", T::P, 1, 1, b, &args![dd, aa, s, b])
    };
    if m >= n {
        for j in 0..k {
            l3::gemv(ex, b'N', m - j, j, -1.0, a_(j, 0), lda, 0, y_(j, 0), ldy, cx, 1.0, a_(j, j), 1)?;
            l3::gemv(ex, b'N', m - j, j, -1.0, x_(j, 0), ldx, 0, a_(0, j), 1, false, 1.0, a_(j, j), 1)?;
            l3::larfg(ex, m - j, a_(j, j), a_((j + 1).min(m - 1), j), 1, tauq.at(j))?;
            set_diag(d.at(j), a_(j, j), j < n - 1)?;
            if j < n - 1 {
                l3::gemv(
                    ex,
                    b'C',
                    m - j,
                    n - j - 1,
                    1.0,
                    a_(j, j + 1),
                    lda,
                    0,
                    a_(j, j),
                    1,
                    false,
                    0.0,
                    y_(j + 1, j),
                    1,
                )?;
                l3::gemv(ex, b'C', m - j, j, 1.0, a_(j, 0), lda, 0, a_(j, j), 1, false, 0.0, y_(0, j), 1)?;
                l3::gemv(ex, b'N', n - j - 1, j, -1.0, y_(j + 1, 0), ldy, 0, y_(0, j), 1, false, 1.0, y_(j + 1, j), 1)?;
                l3::gemv(ex, b'C', m - j, j, 1.0, x_(j, 0), ldx, 0, a_(j, j), 1, false, 0.0, y_(0, j), 1)?;
                l3::gemv(ex, b'C', j, n - j - 1, -1.0, a_(0, j + 1), lda, 0, y_(0, j), 1, false, 1.0, y_(j + 1, j), 1)?;
                l3::scal(ex, n - j - 1, 1.0, tauq.at(j), false, y_(j + 1, j), 1)?;
                l3::lacgv(ex, n, a_(j, 0), lda)?;
                l3::gemv(
                    ex,
                    b'N',
                    n - j - 1,
                    j + 1,
                    -1.0,
                    y_(j + 1, 0),
                    ldy,
                    0,
                    a_(j, 0),
                    lda,
                    false,
                    1.0,
                    a_(j, j + 1),
                    lda,
                )?;
                l3::lacgv(ex, j + 1, a_(j, 0), lda)?;
                l3::gemv(
                    ex,
                    b'C',
                    j,
                    n - j - 1,
                    -1.0,
                    a_(0, j + 1),
                    lda,
                    0,
                    x_(j, 0),
                    ldx,
                    cx,
                    1.0,
                    a_(j, j + 1),
                    lda,
                )?;
                l3::larfg(ex, n - j - 1, a_(j, j + 1), a_(j, (j + 2).min(n - 1)), lda, taup.at(j))?;
                set_diag(e.at(j), a_(j, j + 1), true)?;
                l3::gemv(
                    ex,
                    b'N',
                    m - j - 1,
                    n - j - 1,
                    1.0,
                    a_(j + 1, j + 1),
                    lda,
                    0,
                    a_(j, j + 1),
                    lda,
                    false,
                    0.0,
                    x_(j + 1, j),
                    1,
                )?;
                l3::gemv(
                    ex,
                    b'C',
                    n - j - 1,
                    j + 1,
                    1.0,
                    y_(j + 1, 0),
                    ldy,
                    0,
                    a_(j, j + 1),
                    lda,
                    false,
                    0.0,
                    x_(0, j),
                    1,
                )?;
                l3::gemv(
                    ex,
                    b'N',
                    m - j - 1,
                    j + 1,
                    -1.0,
                    a_(j + 1, 0),
                    lda,
                    0,
                    x_(0, j),
                    1,
                    false,
                    1.0,
                    x_(j + 1, j),
                    1,
                )?;
                l3::gemv(
                    ex,
                    b'N',
                    j,
                    n - j - 1,
                    1.0,
                    a_(0, j + 1),
                    lda,
                    0,
                    a_(j, j + 1),
                    lda,
                    false,
                    0.0,
                    x_(0, j),
                    1,
                )?;
                l3::gemv(ex, b'N', m - j - 1, j, -1.0, x_(j + 1, 0), ldx, 0, x_(0, j), 1, false, 1.0, x_(j + 1, j), 1)?;
                l3::scal(ex, m - j - 1, 1.0, taup.at(j), false, x_(j + 1, j), 1)?;
                l3::lacgv(ex, n - j - 1, a_(j, j + 1), lda)?;
            }
        }
    } else {
        for j in 0..k {
            l3::lacgv(ex, n, a_(j, 0), lda)?;
            l3::gemv(ex, b'N', n - j, j, -1.0, y_(j, 0), ldy, 0, a_(j, 0), lda, false, 1.0, a_(j, j), lda)?;
            l3::lacgv(ex, j, a_(j, 0), lda)?;
            l3::gemv(ex, b'C', j, n - j, -1.0, a_(0, j), lda, 0, x_(j, 0), ldx, cx, 1.0, a_(j, j), lda)?;
            l3::larfg(ex, n - j, a_(j, j), a_(j, (j + 1).min(n - 1)), lda, taup.at(j))?;
            set_diag(d.at(j), a_(j, j), j < m - 1)?;
            if j < m - 1 {
                l3::gemv(
                    ex,
                    b'N',
                    m - j - 1,
                    n - j,
                    1.0,
                    a_(j + 1, j),
                    lda,
                    0,
                    a_(j, j),
                    lda,
                    false,
                    0.0,
                    x_(j + 1, j),
                    1,
                )?;
                l3::gemv(ex, b'C', n - j, j, 1.0, y_(j, 0), ldy, 0, a_(j, j), lda, false, 0.0, x_(0, j), 1)?;
                l3::gemv(ex, b'N', m - j - 1, j, -1.0, a_(j + 1, 0), lda, 0, x_(0, j), 1, false, 1.0, x_(j + 1, j), 1)?;
                l3::gemv(ex, b'N', j, n - j, 1.0, a_(0, j), lda, 0, a_(j, j), lda, false, 0.0, x_(0, j), 1)?;
                l3::gemv(ex, b'N', m - j - 1, j, -1.0, x_(j + 1, 0), ldx, 0, x_(0, j), 1, false, 1.0, x_(j + 1, j), 1)?;
                l3::scal(ex, m - j - 1, 1.0, taup.at(j), false, x_(j + 1, j), 1)?;
                l3::lacgv(ex, n - j, a_(j, j), lda)?;
                l3::gemv(ex, b'N', m - j - 1, j, -1.0, a_(j + 1, 0), lda, 0, y_(j, 0), ldy, cx, 1.0, a_(j + 1, j), 1)?;
                l3::gemv(
                    ex,
                    b'N',
                    m - j - 1,
                    j + 1,
                    -1.0,
                    x_(j + 1, 0),
                    ldx,
                    0,
                    a_(0, j),
                    1,
                    false,
                    1.0,
                    a_(j + 1, j),
                    1,
                )?;
                l3::larfg(ex, m - j - 1, a_(j + 1, j), a_((j + 2).min(m - 1), j), 1, tauq.at(j))?;
                set_diag(e.at(j), a_(j + 1, j), true)?;
                l3::gemv(
                    ex,
                    b'C',
                    m - j - 1,
                    n - j - 1,
                    1.0,
                    a_(j + 1, j + 1),
                    lda,
                    0,
                    a_(j + 1, j),
                    1,
                    false,
                    0.0,
                    y_(j + 1, j),
                    1,
                )?;
                l3::gemv(ex, b'C', m - j - 1, j, 1.0, a_(j + 1, 0), lda, 0, a_(j + 1, j), 1, false, 0.0, y_(0, j), 1)?;
                l3::gemv(ex, b'N', n - j - 1, j, -1.0, y_(j + 1, 0), ldy, 0, y_(0, j), 1, false, 1.0, y_(j + 1, j), 1)?;
                l3::gemv(
                    ex,
                    b'C',
                    m - j - 1,
                    j + 1,
                    1.0,
                    x_(j + 1, 0),
                    ldx,
                    0,
                    a_(j + 1, j),
                    1,
                    false,
                    0.0,
                    y_(0, j),
                    1,
                )?;
                l3::gemv(
                    ex,
                    b'C',
                    j + 1,
                    n - j - 1,
                    -1.0,
                    a_(0, j + 1),
                    lda,
                    0,
                    y_(0, j),
                    1,
                    false,
                    1.0,
                    y_(j + 1, j),
                    1,
                )?;
                l3::scal(ex, n - j - 1, 1.0, tauq.at(j), false, y_(j + 1, j), 1)?;
            } else {
                l3::lacgv(ex, n - j, a_(j, j), lda)?;
            }
        }
    }
    Ok(())
}

/// The unblocked gebd2 (one block per problem).
fn gebd2<T: Elem>(
    ex: &Ex,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    tauq: Buf<T>,
    taup: Buf<T>,
    kw: Buf<T>,
) -> Result<(), Status> {
    let _log = super::trace::gebd2::<T>(m, n, a.off, lda, ex.batch);
    if m <= 0 || n <= 0 {
        return Ok(());
    }
    let b = ex.batch;
    ex.run.launch(&HOUSE, "gebd2", T::P, b, &args![m, n, a, lda, d, e, tauq, taup, kw, b])
}

/// gebrd as rocsolver_gebrd_template: gebd2 when m or n is at most 64, else labrd on blocks of 32 with two gemms
/// on the trailing matrix, gebd2 on the last part. ws: `gebrd_ws`.
pub fn gebrd<T: Elem>(
    ex: &mut Ex,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    tauq: Buf<T>,
    taup: Buf<T>,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "gebrd", "m:" => m, "n:" => n, "shiftA:" => a.off, "lda:" => lda,
        "bc:" => ex.batch);
    if m == 0 || n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let (nb, kmin) = (GEBRD_BLOCKSIZE, GEBRD_SWITCHSIZE);
    let (x, y, kw) = (at(ws, 0), at(ws, nb * m), at(ws, nb * (m + n)));
    let (ldx, ldy) = (m, n);
    let dim = m.min(n);
    if m <= kmin || n <= kmin {
        return gebd2(ex, m, n, a, lda, d, e, tauq, taup, kw);
    }
    let a_ = |i: i64, j: i64| a.at(i + j * lda);
    let mut j = 0;
    while j < dim - kmin {
        let jb = (dim - j).min(nb);
        labrd(ex, m - j, n - j, jb, a_(j, j), lda, d.at(j), e.at(j), tauq.at(j), taup.at(j), x, ldx, y, ldy)?;
        let ctc = b'C';
        let (mr, nr) = (m - j - jb, n - j - jb);
        l3::rgemm(
            ex,
            b'N',
            ctc,
            mr,
            nr,
            jb,
            mone(),
            a_(j + jb, j),
            lda,
            y.at(jb),
            ldy,
            one(),
            a_(j + jb, j + jb),
            lda,
        )?;
        l3::rgemm(
            ex,
            b'N',
            b'N',
            mr,
            nr,
            jb,
            mone(),
            x.at(jb),
            ldx,
            a_(j, j + jb),
            lda,
            one(),
            a_(j + jb, j + jb),
            lda,
        )?;
        let b = ex.batch;
        let tiles = tiles(jb);
        let (dj, ej) = (d.at(j), e.at(j));
        let ad = a_(j, j);
        let ae = if m >= n { a_(j, j + 1) } else { a_(j + 1, j) };
        ex.run.launch_grid(&BLK, "restore_diag", T::P, tiles, 1, b, &args![jb, dj, ad, lda, b])?;
        ex.run.launch_grid(&BLK, "restore_diag", T::P, tiles, 1, b, &args![jb, ej, ae, lda, b])?;
        j += nb;
    }
    if j < dim {
        gebd2(ex, m - j, n - j, a_(j, j), lda, d.at(j), e.at(j), tauq.at(j), taup.at(j), kw)?;
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------------------
// sytrd / latrd

/// Workspace of `sytrd`: the copy of the other triangle (n x n) | W (n x 64) | sytd2's (2 n).
pub fn sytrd_ws(n: i64) -> i64 {
    n * n + n * TRD_BLOCKSIZE + 2 * n
}

/// latrd's k steps (LAPACK's latrd) on the n x n A: `full` as sytrd's (A holds the whole Hermitian matrix, the
/// products with it are gemvs of its conjugate transpose, rocSOLVER's latrd_*_computeW_gemvt), else of its
/// `upper` / lower triangle (hemv, the public latrd). Logged as rocSOLVER's: sytrd's level-2 steps are its kernels
/// (not logged), the public latrd's rocBLAS's.
pub fn latrd<T: Elem>(
    ex: &mut Ex,
    upper: bool,
    full: bool,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    e: Buf<Re<T>>,
    tau: Buf<T>,
    w: Buf<T>,
    ldw: i64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "latrd", "uplo:" => Ch(if upper { b'U' } else { b'L' }), "n:" => n, "k:" => k,
        "shiftA:" => a.off, "lda:" => lda, "shiftW:" => w.off, "ldw:" => ldw, "bc:" => ex.batch);
    if n == 0 || k == 0 || ex.batch == 0 {
        return Ok(());
    }
    let log = ex.log;
    ex.log = !full;
    let r = latrd_(ex, upper, full, n, k, a, lda, e, tau, w, ldw);
    ex.log = log;
    r
}

fn latrd_<T: Elem>(
    ex: &Ex,
    upper: bool,
    full: bool,
    n: i64,
    k: i64,
    a: Buf<T>,
    lda: i64,
    e: Buf<Re<T>>,
    tau: Buf<T>,
    w: Buf<T>,
    ldw: i64,
) -> Result<(), Status> {
    let b = ex.batch;
    let a_ = |i: i64, j: i64| a.at(i + j * lda);
    let w_ = |i: i64, j: i64| w.at(i + j * ldw);
    let cx = T::COMPLEX;
    let real = |p: Buf<T>| -> Result<(), Status> {
        if cx { ex.run.launch_grid(&BLK, "real_part", T::P, 1, 1, b, &args![p, b]) } else { Ok(()) }
    };
    let take_beta = |p: Buf<T>, ee: Buf<Re<T>>| ex.run.launch_grid(&BLK, "take_beta", T::P, 1, 1, b, &args![p, ee, b]);
    let dsa = |len: i64, v: Buf<T>, ww: Buf<T>, t: Buf<T>| -> Result<(), Status> {
        if len <= 0 {
            return Ok(());
        }
        ex.run.launch(&BLK, "dot_scale_axpy_1", T::P, b, &args![len, v, ww, t, b])
    };
    // y := H(r0.., r0..) v over `len` rows / columns from r0
    let hv = |r0: i64, len: i64, v: Buf<T>, y: Buf<T>| -> Result<(), Status> {
        if full {
            l3::gemv(ex, ct::<T>(), len, len, 1.0, a_(r0, r0), lda, 0, v, 1, false, 0.0, y, 1)
        } else {
            let mode = if upper { 2 } else { 1 };
            l3::gemv(ex, b'N', len, len, 1.0, a_(r0, r0), lda, mode, v, 1, false, 0.0, y, 1)
        }
    };
    if !upper {
        for j in 0..k {
            real(a_(j, j))?;
            l3::lacgv_log(ex, j, w_(j, 0), ldw);
            l3::gemv(ex, b'N', n - j, j, -1.0, a_(j, 0), lda, 0, w_(j, 0), ldw, cx, 1.0, a_(j, j), 1)?;
            l3::lacgv_log(ex, j, w_(j, 0), ldw);
            l3::lacgv_log(ex, j, a_(j, 0), lda);
            l3::gemv(ex, b'N', n - j, j, -1.0, w_(j, 0), ldw, 0, a_(j, 0), lda, cx, 1.0, a_(j, j), 1)?;
            l3::lacgv_log(ex, j, a_(j, 0), lda);
            real(a_(j, j))?;
            if j < n - 1 {
                l3::larfg(ex, n - j - 1, a_(j + 1, j), a_((j + 2).min(n - 1), j), 1, tau.at(j))?;
                take_beta(a_(j + 1, j), e.at(j))?;
                let (len, v, wc) = (n - j - 1, a_(j + 1, j), w_(j + 1, j));
                hv(j + 1, len, v, wc)?;
                l3::gemv(ex, b'C', len, j, 1.0, w_(j + 1, 0), ldw, 0, v, 1, false, 0.0, w_(0, j), 1)?;
                l3::gemv(ex, b'N', len, j, -1.0, a_(j + 1, 0), lda, 0, w_(0, j), 1, false, 1.0, wc, 1)?;
                l3::gemv(ex, b'C', len, j, 1.0, a_(j + 1, 0), lda, 0, v, 1, false, 0.0, w_(0, j), 1)?;
                l3::gemv(ex, b'N', len, j, -1.0, w_(j + 1, 0), ldw, 0, w_(0, j), 1, false, 1.0, wc, 1)?;
                l3::scal(ex, len, 1.0, tau.at(j), false, wc, 1)?;
                dsa(len, v, wc, tau.at(j))?;
            }
        }
    } else {
        let mut i = n - 1;
        while i >= n - k {
            let iw = i - n + k;
            if i < n - 1 {
                real(a_(i, i))?;
            }
            {
                l3::lacgv_log(ex, n - 1 - i, w_(i, iw + 1), ldw);
                l3::gemv(
                    ex,
                    b'N',
                    i + 1,
                    n - 1 - i,
                    -1.0,
                    a_(0, i + 1),
                    lda,
                    0,
                    w_(i, iw + 1),
                    ldw,
                    cx,
                    1.0,
                    a_(0, i),
                    1,
                )?;
                l3::lacgv_log(ex, n - 1 - i, w_(i, iw + 1), ldw);
                l3::lacgv_log(ex, n - 1 - i, a_(i, i + 1), lda);
                l3::gemv(
                    ex,
                    b'N',
                    i + 1,
                    n - 1 - i,
                    -1.0,
                    w_(0, iw + 1),
                    ldw,
                    0,
                    a_(i, i + 1),
                    lda,
                    cx,
                    1.0,
                    a_(0, i),
                    1,
                )?;
                l3::lacgv_log(ex, n - 1 - i, a_(i, i + 1), lda);
            }
            if i < n - 1 {
                real(a_(i, i))?;
            }
            if i > 0 {
                l3::larfg(ex, i, a_(i - 1, i), a_(0, i), 1, tau.at(i - 1))?;
                take_beta(a_(i - 1, i), e.at(i - 1))?;
                let (v, wc) = (a_(0, i), w_(0, iw));
                hv(0, i, v, wc)?;
                let t = w_(i + 1, iw);
                l3::gemv(ex, b'C', i, n - 1 - i, 1.0, w_(0, iw + 1), ldw, 0, v, 1, false, 0.0, t, 1)?;
                l3::gemv(ex, b'N', i, n - 1 - i, -1.0, a_(0, i + 1), lda, 0, t, 1, false, 1.0, wc, 1)?;
                l3::gemv(ex, b'C', i, n - 1 - i, 1.0, a_(0, i + 1), lda, 0, v, 1, false, 0.0, t, 1)?;
                l3::gemv(ex, b'N', i, n - 1 - i, -1.0, w_(0, iw + 1), ldw, 0, t, 1, false, 1.0, wc, 1)?;
                l3::scal(ex, i, 1.0, tau.at(i - 1), false, wc, 1)?;
                dsa(i, v, wc, tau.at(i - 1))?;
            }
            i -= 1;
        }
    }
    Ok(())
}

/// The unblocked sytd2 / hetd2 (one block per problem; work 2 n).
fn sytd2<T: Elem>(
    ex: &Ex,
    upper: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    tau: Buf<T>,
    kw: Buf<T>,
) -> Result<(), Status> {
    let _log = super::trace::sytd2::<T>(upper, n, a.off, lda, ex.batch);
    if n <= 0 {
        return Ok(());
    }
    let b = ex.batch;
    ex.run.launch(&HOUSE, "sytd2", T::P, b, &args![upper as i32, n, a, lda, d, e, tau, kw, b])
}

/// sytrd / hetrd as rocsolver_sytrd_hetrd_template: sytd2 up to n = 256, else the other triangle saved, A made
/// whole (its conjugate transpose), latrd on blocks of 64 with two gemms on the trailing (leading) matrix, sytd2
/// on the rest, D and E from A (set_tridiag), the other triangle restored. ws: `sytrd_ws`.
pub fn sytrd<T: Elem>(
    ex: &mut Ex,
    upper: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    tau: Buf<T>,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "sytrd_hetrd", "uplo:" => Ch(if upper { b'U' } else { b'L' }), "n:" => n, "shiftA:" => a.off, "lda:" => lda,
        "bc:" => ex.batch);
    if n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let (k, kk) = (TRD_BLOCKSIZE, TRD_SWITCHSIZE);
    let (acpy, w, kw) = (at(ws, 0), at(ws, n * n), at(ws, n * n + n * k));
    if n <= kk {
        return sytd2(ex, upper, n, a, lda, d, e, tau, kw);
    }
    let ldw = n;
    let other = if upper { 4 } else { 3 };
    l3::mcopy(ex, n, n, a, lda, acpy, n, other, 0, 0, 0, None)?;
    l3::mcopy(ex, n, n, a, lda, a, lda, other, 0, 0, 2, None)?;
    let a_ = |i: i64, j: i64| a.at(i + j * lda);
    let ctc = b'C';
    if !upper {
        let mut j = 0;
        while j < n - kk {
            latrd(ex, false, true, n - j, k, a_(j, j), lda, e.at(j), tau.at(j), w, ldw)?;
            let r = n - j - k;
            l3::rgemm(ex, b'N', ctc, r, r, k, mone(), a_(j + k, j), lda, w.at(k), ldw, one(), a_(j + k, j + k), lda)?;
            l3::rgemm(ex, b'N', ctc, r, r, k, mone(), w.at(k), ldw, a_(j + k, j), lda, one(), a_(j + k, j + k), lda)?;
            j += k;
        }
        sytd2(ex, false, n - j, a_(j, j), lda, d.at(j), e.at(j), tau.at(j), kw)?;
    } else {
        let mut j = n - k;
        let upkk = n - ((n - kk + k - 1) / k) * k;
        while j >= upkk {
            latrd(ex, true, true, j + k, k, a, lda, e, tau, w, ldw)?;
            l3::rgemm(ex, b'N', ctc, j, j, k, mone(), a_(0, j), lda, w, ldw, one(), a, lda)?;
            l3::rgemm(ex, b'N', ctc, j, j, k, mone(), w, ldw, a_(0, j), lda, one(), a, lda)?;
            j -= k;
        }
        sytd2(ex, true, upkk, a, lda, d, e, tau, kw)?;
    }
    let b = ex.batch;
    let tiles = tiles(n);
    ex.run.launch_grid(&BLK, "set_tridiag", T::P, tiles, 1, b, &args![upper as i32, n, a, lda, d, e, b])?;
    l3::mcopy(ex, n, n, acpy, n, a, lda, other, 0, 0, 0, None)
}

// ------------------------------------------------------------------------------------------------------------
// sygst

/// Workspace of `sygst`: sygs2's (n).
pub fn sygst_ws(n: i64) -> i64 {
    n
}

/// Temporaries of `sygst`.
pub fn sygst_tmp(n: i64) -> i64 {
    let nb = GST_BLOCKSIZE;
    l3::trmm_tmp(true, n, nb).max(l3::trmm_tmp(false, nb, n)).max(l3::hemm_tmp(true, nb, n)).max(l3::her2k_tmp(n))
}

/// The unblocked sygs2 / hegs2 (one block per problem; work n).
fn sygs2<T: Elem>(
    ex: &Ex,
    it: i32,
    upper: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    bb: Buf<T>,
    ldb: i64,
    kw: Buf<T>,
) -> Result<(), Status> {
    let _log = super::trace::sygs2::<T>(it, upper, n, a.off, lda, bb.off, ldb, ex.batch);
    if n <= 0 {
        return Ok(());
    }
    let b = ex.batch;
    ex.run.launch(&HOUSE, "sygs2", T::P, b, &args![it, upper as i32, n, a, lda, bb, ldb, kw, b])
}

/// sygst / hegst as rocsolver_sygst_hegst_template: sygs2 up to n = 64, else blocks of 64 (sygs2 on the diagonal
/// block; trsm, hemm, her2k, hemm, trsm, or trmm, hemm, her2k, hemm, trmm off it). ws: `sygst_ws`.
pub fn sygst<T: Elem>(
    ex: &mut Ex,
    it: i32,
    upper: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    bm: Buf<T>,
    ldb: i64,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "sygst_hegst", "itype:" => it, "uplo:" => Ch(if upper { b'U' } else { b'L' }), "n:" => n, "shiftA:" => a.off,
        "lda:" => lda, "shiftB:" => bm.off, "ldb:" => ldb, "bc:" => ex.batch);
    if n == 0 || ex.batch == 0 {
        return Ok(());
    }
    let nb = GST_BLOCKSIZE;
    if n <= nb {
        return sygs2(ex, it, upper, n, a, lda, bm, ldb, ws);
    }
    let a_ = |i: i64, j: i64| a.at(i + j * lda);
    let b_ = |i: i64, j: i64| bm.at(i + j * ldb);
    let (half, mhalf) = (T::mk(0.5, 0.0), T::mk(-0.5, 0.0));
    let ctc = b'C';
    let mut k = 0;
    while k < n {
        let kb = (n - k).min(nb);
        let r = n - k - kb;
        if it == 1 {
            sygs2(ex, it, upper, kb, a_(k, k), lda, b_(k, k), ldb, ws)?;
            if r > 0 {
                if upper {
                    l3::rtrsm(ex, true, true, ctc, false, kb, r, one(), b_(k, k), ldb, a_(k, k + kb), lda)?;
                    l3::hemm(
                        ex,
                        true,
                        true,
                        kb,
                        r,
                        mhalf,
                        a_(k, k),
                        lda,
                        b_(k, k + kb),
                        ldb,
                        one(),
                        a_(k, k + kb),
                        lda,
                    )?;
                    l3::her2k(
                        ex,
                        true,
                        ctc,
                        r,
                        kb,
                        mone(),
                        a_(k, k + kb),
                        lda,
                        b_(k, k + kb),
                        ldb,
                        1.0,
                        a_(k + kb, k + kb),
                        lda,
                    )?;
                    l3::hemm(
                        ex,
                        true,
                        true,
                        kb,
                        r,
                        mhalf,
                        a_(k, k),
                        lda,
                        b_(k, k + kb),
                        ldb,
                        one(),
                        a_(k, k + kb),
                        lda,
                    )?;
                    l3::rtrsm(ex, false, true, b'N', false, kb, r, one(), b_(k + kb, k + kb), ldb, a_(k, k + kb), lda)?;
                } else {
                    l3::rtrsm(ex, false, false, ctc, false, r, kb, one(), b_(k, k), ldb, a_(k + kb, k), lda)?;
                    l3::hemm(
                        ex,
                        false,
                        false,
                        r,
                        kb,
                        mhalf,
                        a_(k, k),
                        lda,
                        b_(k + kb, k),
                        ldb,
                        one(),
                        a_(k + kb, k),
                        lda,
                    )?;
                    l3::her2k(
                        ex,
                        false,
                        b'N',
                        r,
                        kb,
                        mone(),
                        a_(k + kb, k),
                        lda,
                        b_(k + kb, k),
                        ldb,
                        1.0,
                        a_(k + kb, k + kb),
                        lda,
                    )?;
                    l3::hemm(
                        ex,
                        false,
                        false,
                        r,
                        kb,
                        mhalf,
                        a_(k, k),
                        lda,
                        b_(k + kb, k),
                        ldb,
                        one(),
                        a_(k + kb, k),
                        lda,
                    )?;
                    l3::rtrsm(ex, true, false, b'N', false, r, kb, one(), b_(k + kb, k + kb), ldb, a_(k + kb, k), lda)?;
                }
            }
        } else {
            if upper {
                l3::trmm(ex, true, true, b'N', false, k, kb, one(), bm, ldb, a_(0, k), lda)?;
                l3::hemm(ex, false, true, k, kb, half, a_(k, k), lda, b_(0, k), ldb, one(), a_(0, k), lda)?;
                l3::her2k(ex, true, b'N', k, kb, one(), a_(0, k), lda, b_(0, k), ldb, 1.0, a, lda)?;
                l3::hemm(ex, false, true, k, kb, half, a_(k, k), lda, b_(0, k), ldb, one(), a_(0, k), lda)?;
                l3::trmm(ex, false, true, ctc, false, k, kb, one(), b_(k, k), ldb, a_(0, k), lda)?;
            } else {
                l3::trmm(ex, false, false, b'N', false, kb, k, one(), bm, ldb, a_(k, 0), lda)?;
                l3::hemm(ex, true, false, kb, k, half, a_(k, k), lda, b_(k, 0), ldb, one(), a_(k, 0), lda)?;
                l3::her2k(ex, false, ctc, k, kb, one(), a_(k, 0), lda, b_(k, 0), ldb, 1.0, a, lda)?;
                l3::hemm(ex, true, false, kb, k, half, a_(k, k), lda, b_(k, 0), ldb, one(), a_(k, 0), lda)?;
                l3::trmm(ex, true, false, ctc, false, kb, k, one(), b_(k, k), ldb, a_(k, 0), lda)?;
            }
            sygs2(ex, it, upper, kb, a_(k, k), lda, b_(k, k), ldb, ws)?;
        }
        k += kb;
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------------------
// trtri, getri, potri, lauum

/// Workspace of `trtri`: the copy (n x n) | trti2's (n).
pub fn trtri_ws(n: i64) -> i64 {
    n * n + n
}

/// Temporaries of `trtri` (and of getri's trtri).
pub fn trtri_tmp(batched: bool, n: i64) -> i64 {
    if trtri_blk(batched, n) == 0 { 0 } else { l3::trmm_tmp(true, n, 32) }
}

/// trtri as rocsolver_trtri_template: info := the first zero on the diagonal; rocBLAS's trtri (block size 0:
/// here the triangle solved against the identity by trsm, into the copy, then copied where info is 0) or blocks of
/// 16 / 32 (batches of 33 to 1009) of trmm + trsm + trti2, with the matrices of singular problems restored. ws:
/// `trtri_ws`.
pub fn trtri<T: Elem>(
    ex: &mut Ex,
    batched: bool,
    upper: bool,
    unit: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    ws: Buf<T>,
) -> Result<(), Status> {
    let (up, dg) = (Ch(if upper { b'U' } else { b'L' }), Ch(if unit { b'U' } else { b'N' }));
    let _log = crate::logged!(rocsolver "trtri", "uplo:" => up, "diag:" => dg, "n:" => n, "shiftA:" => a.off,
        "lda:" => lda, "bc:" => ex.batch);
    let b = ex.batch;
    if b == 0 {
        return Ok(());
    }
    {
        let _k = crate::logged!(kernel "reset_info");
        set_ints(ex.run, info, 1, 0, b)?;
    }
    if n == 0 {
        return Ok(());
    }
    let (cp, tw) = (at(ws, 0), at(ws, n * n));
    if !unit {
        let _k = crate::logged!(kernel "check_singularity<T>");
        ex.run.launch(&UTIL, "zero_diag", T::P, b, &args![n, a, lda, info, b])?;
    }
    let blk = trtri_blk(batched, n);
    let tri = if upper { 1 } else { 2 };
    if blk == 0 {
        {
            let _t = crate::logged!(rocblas "trtri", "uplo:" => up, "diag:" => dg, "n:" => n, "shiftA:" => a.off,
                "lda:" => lda, "shiftC:" => cp.off, "ldc:" => n, "bc:" => b);
            l3::mset(ex, n, n, cp, n, 0.0, 1.0)?;
            l3::trsm_(ex, true, upper, b'N', unit, n, n, one(), a, lda, cp, n)?;
        }
        let region = if unit { tri + 2 } else { tri };
        let _k = crate::logged!(kernel "(copy_mat<T>)");
        return l3::mcopy(ex, n, n, cp, n, a, lda, region, 0, 0, 0, Some((info, 1)));
    }
    if !unit {
        let _k = crate::logged!(kernel "(copy_mat<T>)");
        l3::mcopy(ex, n, n, a, lda, cp, n, 0, 0, 0, 0, None)?;
    }
    let a_ = |i: i64, j: i64| a.at(i + j * lda);
    let trti2 = |ex: &Ex, jb: i64, p: Buf<T>| {
        let _k = crate::logged!(kernel "(trti2_kernel_small<DIM, T>)");
        ex.run.launch(&BLK, "trti2_1", T::P, b, &args![upper as i32, unit as i32, jb, p, lda, tw, b])
    };
    if upper {
        let mut j = 0;
        while j < n {
            let jb = (n - j).min(blk);
            l3::trmm(ex, true, true, b'N', unit, j, jb, one(), a, lda, a_(0, j), lda)?;
            l3::trsm(ex, false, true, b'N', unit, j, jb, mone(), a_(j, j), lda, a_(0, j), lda)?;
            trti2(ex, jb, a_(j, j))?;
            j += blk;
        }
    } else {
        let nn = ((n - 1) / blk) * blk + 1;
        let mut j = nn - 1;
        while j >= 0 {
            let jb = (n - j).min(blk);
            let r = n - j - jb;
            l3::trmm(ex, true, false, b'N', unit, r, jb, one(), a_(j + jb, j + jb), lda, a_(j + jb, j), lda)?;
            l3::trsm(ex, false, false, b'N', unit, r, jb, mone(), a_(j, j), lda, a_(j + jb, j), lda)?;
            trti2(ex, jb, a_(j, j))?;
            j -= blk;
        }
    }
    if !unit {
        let _k = crate::logged!(kernel "(copy_mat<T>)");
        l3::mcopy(ex, n, n, cp, n, a, lda, 0, 0, 0, 0, Some((info, 2)))?;
    }
    Ok(())
}

/// Whether getri takes rocSOLVER's small-size kernel alone (getri_kernel_small with `complete`: info, U^-1 and the
/// inverse in one kernel).
pub fn getri_tiny(batched: bool, n: i64) -> bool {
    n <= if batched { GETRI_BATCH_TINY_SIZE } else { GETRI_TINY_SIZE }
}

/// Workspace of `getri`: trtri's | W (n x block); none for `getri_tiny`, trtri's up to 64.
pub fn getri_ws(batched: bool, n: i64) -> i64 {
    if getri_tiny(batched, n) {
        return 0;
    }
    if n <= GETRI_MAX_COLS {
        return trtri_ws(n);
    }
    let blk = match getri_blk(batched, n) {
        0 => n,
        b => b,
    };
    trtri_ws(n) + n * blk
}

/// Temporaries of `getri`.
pub fn getri_tmp(batched: bool, n: i64) -> i64 {
    if getri_tiny(batched, n) { 0 } else { trtri_tmp(batched, n) }
}

/// getri as rocsolver_getri_template: up to `getri_tiny` rocSOLVER's small kernel alone; else trtri of U, then up
/// to n = 64 the small kernel for the rest (inv(A) from inv(U) and L, the column interchanges); else from the
/// last block of columns to the first (getri's block size): its strictly lower part of L into W (zeroed in A),
/// A(:, j:) -= A(:, j+jb:) W (gemm), A(:, j:) := A(:, j:) W^-1 (trsm), then the column interchanges. ws:
/// `getri_ws`.
pub fn getri<T: Elem>(
    ex: &mut Ex,
    batched: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Option<Ints>,
    info: Ints,
    ws: Buf<T>,
) -> Result<(), Status> {
    let shift_p = ipiv.map_or(0, |p| p.off);
    let _log = crate::logged!(rocsolver "getri", "n:" => n, "shiftA:" => a.off, "lda:" => lda, "shiftP:" => shift_p,
        "bc:" => ex.batch);
    let b = ex.batch;
    if b == 0 {
        return Ok(());
    }
    if n == 0 {
        let _k = crate::logged!(kernel "reset_info");
        return set_ints(ex.run, info, 1, 0, b);
    }
    let p = ipiv.unwrap_or(Ints::null());
    let small = |ex: &Ex, complete: bool| {
        let _k = crate::logged!(kernel "(getri_kernel_small<DIM, T>)");
        ex.run.launch(&BLK, "getri_small_1", T::P, b, &args![n, a, lda, p, info, complete as i32, b])
    };
    if getri_tiny(batched, n) {
        return small(ex, true);
    }
    trtri(ex, batched, true, false, n, a, lda, info, ws)?;
    if n <= GETRI_MAX_COLS {
        return small(ex, false);
    }
    let w = at(ws, trtri_ws(n));
    let blk = match getri_blk(batched, n) {
        0 => n,
        b => b,
    };
    let ldw = n;
    let nn = ((n - 1) / blk) * blk + 1;
    let mut j = nn - 1;
    while j >= 0 {
        let jb = (n - j).min(blk);
        let tiles = tiles((n - j) * jb);
        {
            let _k = crate::logged!(kernel "getri_kernel_large1<T>");
            ex.run.launch_grid(&BLK, "getri_take", T::P, tiles, 1, b, &args![n, j, jb, a, lda, info, w, b])?;
        }
        if j + jb < n {
            let (aj, ajb) = (a.at(j * lda), a.at((j + jb) * lda));
            l3::rgemm(ex, b'N', b'N', n, jb, n - j - jb, mone(), ajb, lda, w.at(j + jb), ldw, one(), aj, lda)?;
        }
        l3::trsm(ex, false, false, b'N', true, n, jb, one(), w.at(j), ldw, a.at(j * lda), lda)?;
        j -= blk;
    }
    if let Some(p) = ipiv {
        let _k = crate::logged!(kernel "getri_kernel_large2<T>");
        ex.run.launch(&BLK, "getri_pivot_1", T::P, b, &args![n, a, lda, p, info, b])?;
    }
    Ok(())
}

/// getri_outofplace as rocsolver_getri_outofplace_template: info := the first zero on U's
/// diagonal, C := I, then getrs: C := P C (laswp, when pivoted), L^-1 C and U^-1 C (trsm).
pub fn getri_outofplace<T: Elem>(
    ex: &mut Ex,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Option<Ints>,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
) -> Result<(), Status> {
    let b = ex.batch;
    let shift_p = ipiv.map_or(0, |p| p.off);
    let _log = crate::logged!(rocsolver "getri_outofplace", "n:" => n, "shiftA:" => a.off, "lda:" => lda,
        "shiftP:" => shift_p, "shiftC:" => c.off, "ldc:" => ldc, "bc:" => b);
    if b == 0 {
        return Ok(());
    }
    if n == 0 {
        let _k = crate::logged!(kernel "reset_info");
        return set_ints(ex.run, info, 1, 0, b);
    }
    {
        let _k = crate::logged!(kernel "check_singularity<T>");
        set_ints(ex.run, info, 1, 0, b)?;
        ex.run.launch(&UTIL, "zero_diag", T::P, b, &args![n, a, lda, info, b])?;
    }
    {
        let _k = crate::logged!(kernel "init_ident<T>");
        l3::mset(ex, n, n, c, ldc, 0.0, 1.0)?;
    }
    let _g = crate::logged!(rocsolver "getrs", "trans:" => Ch(b'N'), "n:" => n, "nrhs:" => n, "shiftA:" => a.off,
        "inca:" => 1, "lda:" => lda, "shiftB:" => c.off, "incb:" => 1, "ldb:" => ldc, "bc:" => b);
    if let Some(p) = ipiv {
        let _l = crate::logged!(rocsolver "laswp", "n:" => n, "shiftA:" => c.off, "inca:" => 1, "lda:" => ldc,
            "k1:" => 1, "k2:" => n, "shiftP:" => shift_p, "incp:" => 1, "bc:" => b);
        ex.run.launch(&HOUSE, "laswp", T::P, b, &args![n, c, ldc, 1i64, n, p, 1i64, b])?;
    }
    l3::rtrsm(ex, true, false, b'N', true, n, n, one(), a, lda, c, ldc)?;
    l3::rtrsm(ex, true, true, b'N', false, n, n, one(), a, lda, c, ldc)
}

/// Workspace of `potri` and `lauum`: trtri's | the n x n product.
pub fn potri_ws(n: i64) -> i64 {
    trtri_ws(n) + n * n
}

/// Temporaries of `potri` and `lauum`.
pub fn potri_tmp(batched: bool, n: i64) -> i64 {
    trtri_tmp(batched, n).max(l3::trmm_tmp(true, n, n))
}

/// lauum as rocsolver_lauum_template: the triangle copied into a zeroed n x n W, W := W U^H (upper) or L^H W by
/// trmm, the triangle copied back (where info is 0 when given).
pub fn lauum<T: Elem>(
    ex: &mut Ex,
    upper: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Option<Ints>,
    w: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "lauum", "uplo:" => Ch(if upper { b'U' } else { b'L' }), "n:" => n, "shiftA:" => a.off, "lda:" => lda,
        "strideA:" => a.stride, "bc:" => ex.batch);
    if n == 0 || ex.batch == 0 {
        return Ok(());
    }
    lauum_(ex, upper, n, a, lda, info, w)
}

/// lauum's steps (potri's, which rocSOLVER makes without calling lauum).
fn lauum_<T: Elem>(
    ex: &mut Ex,
    upper: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Option<Ints>,
    w: Buf<T>,
) -> Result<(), Status> {
    let tri = if upper { 1 } else { 2 };
    {
        let _k = crate::logged!(kernel "(copy_mat<T>)");
        l3::mcopy(ex, n, n, a, lda, w, n, tri, 1, 0, 0, None)?;
    }
    l3::trmm(ex, !upper, upper, b'C', false, n, n, one(), a, lda, w, n)?;
    let _k = crate::logged!(kernel "(copy_mat<T>)");
    l3::mcopy(ex, n, n, w, n, a, lda, tri, 0, 0, 0, info.map(|i| (i, 1)))
}

/// potri as rocsolver_potri_template: trtri, then lauum's product (copied back where info is 0). ws: `potri_ws`.
pub fn potri<T: Elem>(
    ex: &mut Ex,
    batched: bool,
    upper: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "potri", "uplo:" => Ch(if upper { b'U' } else { b'L' }), "n:" => n, "shiftA:" => a.off, "lda:" => lda,
        "bc:" => ex.batch);
    let b = ex.batch;
    if b == 0 {
        return Ok(());
    }
    if n == 0 {
        let _k = crate::logged!(kernel "reset_info");
        return set_ints(ex.run, info, 1, 0, b);
    }
    trtri(ex, batched, upper, false, n, a, lda, info, ws)?;
    lauum_(ex, upper, n, a, lda, Some(info), at(ws, trtri_ws(n)))
}

// ------------------------------------------------------------------------------------------------------------
// sytrf

/// Workspace of `sytrf`: W (n x 64).
pub fn sytrf_ws(n: i64) -> i64 {
    n * 64
}

/// sytrf as rocSOLVER's sytrf kernels: one block per problem, lasyf on blocks of 64 while at least 128 columns
/// remain, then sytf2. ws: `sytrf_ws`.
pub fn sytrf<T: Elem>(
    ex: &mut Ex,
    upper: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    ws: Buf<T>,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "sytrf", "uplo:" => Ch(if upper { b'U' } else { b'L' }), "n:" => n, "shiftA:" => a.off, "lda:" => lda,
        "bc:" => ex.batch);
    let b = ex.batch;
    if b == 0 {
        return Ok(());
    }
    if n == 0 {
        let _k = crate::logged!(kernel "reset_info");
        return set_ints(ex.run, info, 1, 0, b);
    }
    let _k = crate::logged!(kernel if upper { "sytrf_kernel_upper<T>" } else { "sytrf_kernel_lower<T>" });
    ex.run.launch(&BLK, "sytrf_1", T::P, b, &args![upper as i32, n, a, lda, ipiv, info, ws, b])
}

// ------------------------------------------------------------------------------------------------------------
// geblttrf_npvt / geblttrs_npvt

/// Workspace of geblttrf / geblttrs: a block's copy for the getf2 of rows `inc` apart (nb x nb) | getrf's info of
/// a block (two elements).
pub fn geblt_ws(nb: i64) -> i64 {
    nb * nb + 2
}

/// A block (with rows `inc` apart) of an array (Buf, inc, ld).
type Blk<T> = (Buf<T>, i64, i64);

/// The block from element (i, j) of `x`.
fn blk_at<T>(x: Blk<T>, i: i64, j: i64) -> Blk<T> {
    (x.0.at(i * x.1 + j * x.2), x.1, x.2)
}

/// C := C - A B as rocsolver_gemm (rocBLAS's gemm when the rows are contiguous, else its gemm kernel).
fn blt_gemm<T: Elem>(ex: &mut Ex, m: i64, n: i64, k: i64, a: Blk<T>, bm: Blk<T>, c: Blk<T>) -> Result<(), Status> {
    if a.1 == 1 && bm.1 == 1 && c.1 == 1 {
        return l3::rgemm(ex, b'N', b'N', m, n, k, mone(), a.0, a.2, bm.0, bm.2, one(), c.0, c.2);
    }
    let b = ex.batch;
    let _log = crate::logged!(rocsolver "gemm", "transA:" => Ch(b'N'), "transB:" => Ch(b'N'), "m:" => m, "n:" => n,
        "k:" => k, "shiftA:" => a.0.off, "inca:" => a.1, "lda:" => a.2, "shiftB:" => bm.0.off, "incb:" => bm.1,
        "ldb:" => bm.2, "shiftC:" => c.0.off, "incc:" => c.1, "ldc:" => c.2, "bc:" => b);
    if m <= 0 || n <= 0 || k <= 0 || b == 0 {
        return Ok(());
    }
    let _k = crate::logged!(kernel "(gemm_kernel<T>)");
    let tiles = tiles(m * n);
    ex.run.launch_grid(
        &BLK,
        "blt_gemm",
        T::P,
        tiles,
        1,
        b,
        &args![m, n, k, a.0, a.1, a.2, bm.0, bm.1, bm.2, c.0, c.1, c.2, b],
    )
}

/// B := A^-1 B (left) or B A^-1, A triangular, as rocsolver_trsm_upper / _lower (cuBLAS's trsm when the rows are
/// contiguous, else a kernel: one thread per column / row of B).
fn blt_trsm<T: Elem>(
    ex: &mut Ex,
    left: bool,
    upper: bool,
    unit: bool,
    m: i64,
    n: i64,
    a: Blk<T>,
    bm: Blk<T>,
) -> Result<(), Status> {
    if a.1 == 1 && bm.1 == 1 {
        return l3::rtrsm(ex, left, upper, b'N', unit, m, n, one(), a.0, a.2, bm.0, bm.2);
    }
    let b = ex.batch;
    let _log = crate::logged!(rocsolver if upper { "trsm_upper" } else { "trsm_lower" },
        "side:" => Ch(if left { b'L' } else { b'R' }), "trans:" => Ch(b'N'), "diag:" => Ch(if unit { b'U' } else { b'N' }),
        "m:" => m, "n:" => n, "shiftA:" => a.0.off, "lda:" => a.2, "shiftB:" => bm.0.off, "ldb:" => bm.2, "bc:" => b);
    if m <= 0 || n <= 0 || b == 0 {
        return Ok(());
    }
    let tiles = tiles(if left { n } else { m });
    let (l, u, d) = (left as i32, upper as i32, unit as i32);
    ex.run.launch_grid(&BLK, "blt_trsm", T::P, tiles, 1, b, &args![l, u, d, m, n, a.0, a.1, a.2, bm.0, bm.1, bm.2, b])
}

/// X := (L U)^-1 X with the unpivoted LU factors of the nb x nb B, as rocsolver_getrs_template without pivots
/// (trsm_lower, trsm_upper).
fn blt_getrs<T: Elem>(ex: &mut Ex, nb: i64, nrhs: i64, bm: Blk<T>, x: Blk<T>) -> Result<(), Status> {
    let b = ex.batch;
    let _log = crate::logged!(rocsolver "getrs", "trans:" => Ch(b'N'), "n:" => nb, "nrhs:" => nrhs,
        "shiftA:" => bm.0.off, "inca:" => bm.1, "lda:" => bm.2, "shiftB:" => x.0.off, "incb:" => x.1, "ldb:" => x.2,
        "bc:" => b);
    if nb == 0 || nrhs == 0 || b == 0 {
        return Ok(());
    }
    blt_trsm(ex, true, false, true, nb, nrhs, bm, x)?;
    blt_trsm(ex, true, true, false, nb, nrhs, bm, x)
}

/// The unpivoted LU of the nb x nb block B, as rocsolver_getrf_template: `bat`'s batched blocked getrf when its
/// rows are contiguous, else the same blocks (rocSOLVER's batched block sizes) with rows `inc` apart: getf2 of each
/// panel (one block per problem), trsm_upper / trsm_lower and gemm kernels. `info`: its first zero pivot.
fn blt_getrf<T: Elem>(ex: &mut Ex, nb: i64, bm: Blk<T>, info: Ints, ws: Buf<T>) -> Result<(), Status> {
    let b = ex.batch;
    let _log = crate::logged!(rocsolver "getrf", "m:" => nb, "n:" => nb, "shiftA:" => bm.0.off, "inca:" => bm.1,
        "lda:" => bm.2, "shiftP:" => 0, "bc:" => b);
    {
        let _k = crate::logged!(kernel "reset_info");
        set_ints(ex.run, info, 1, 0, b)?;
    }
    if bm.1 == 1 {
        let arrays = ex.arrays();
        return super::bat::getrf_on(ex.run, arrays, nb, nb, bm.0, bm.2, Ints::null(), info, b, false);
    }
    let getf2 = |ex: &Ex, rows: i64, cols: i64, j: i64| {
        let p = blk_at(bm, j, j);
        let _log = crate::logged!(rocsolver "getf2", "m:" => rows, "n:" => cols, "shiftA:" => p.0.off,
            "inca:" => p.1, "lda:" => p.2, "shiftP:" => j, "bc:" => b);
        ex.run.launch(&BLK, "blt_getf2_1", T::P, b, &args![rows, cols, p.0, p.1, p.2, info, j, ws, b])
    };
    let blk = super::bat::getrf_blk::<T>(nb, false);
    if blk == 0 {
        return getf2(ex, nb, nb, 0);
    }
    let (panel, blk) = if blk < 0 { (true, -blk) } else { (false, blk) };
    let mut j = 0;
    while j < nb {
        let jb = (nb - j).min(blk);
        if panel {
            getf2(ex, nb - j, jb, j)?;
        } else {
            getf2(ex, jb, jb, j)?;
            blt_trsm(ex, false, true, false, nb - j - jb, jb, blk_at(bm, j, j), blk_at(bm, j + jb, j))?;
        }
        let next = j + jb;
        if next < nb {
            blt_trsm(ex, true, false, true, jb, nb - next, blk_at(bm, j, j), blk_at(bm, j, next))?;
            let (x, y, z) = (blk_at(bm, next, j), blk_at(bm, j, next), blk_at(bm, next, next));
            blt_gemm(ex, nb - next, nb - next, jb, x, y, z)?;
        }
        j += blk;
    }
    Ok(())
}

/// geblttrf_npvt as rocsolver_geblttrf_npvt_template: getrf of B_0, then for each block row: C_k := B_k^-1 C_k
/// (getrs), B_k+1 -= A_k C_k (gemm), getrf of B_k+1 (its info offset by its rows, geblttrf_update_info). ws:
/// `geblt_ws(nb)`.
pub fn geblttrf<T: Elem>(
    ex: &mut Ex,
    nb: i64,
    nblocks: i64,
    a: Blk<T>,
    bm: Blk<T>,
    c: Blk<T>,
    info: Ints,
    ws: Buf<T>,
) -> Result<(), Status> {
    let b = ex.batch;
    let _log = crate::logged!(rocsolver "geblttrf_npvt", "nb:" => nb, "nblocks:" => nblocks, "shiftA:" => a.0.off,
        "inca:" => a.1, "lda:" => a.2, "shiftB:" => bm.0.off, "incb:" => bm.1, "ldb:" => bm.2, "shiftC:" => c.0.off,
        "incc:" => c.1, "ldc:" => c.2, "bc:" => b);
    set_ints(ex.run, info, 1, 0, b)?;
    if nb == 0 || nblocks == 0 || b == 0 {
        return Ok(());
    }
    // the info of the later blocks' getrf (32-bit integers in the last two elements of each problem's ws)
    let wi = at(ws, geblt_ws(nb) - 2);
    let iinfo = Ints::ints(wi.p, ws.stride * size_of::<T>() as i64 / 4, false);
    let blk = |x: Blk<T>, k: i64| (x.0.at(k * x.2 * nb), x.1, x.2);
    blt_getrf(ex, nb, bm, info, ws)?;
    for k in 0..nblocks - 1 {
        let ck = blk(c, k);
        blt_getrs(ex, nb, nb, blk(bm, k), ck)?;
        blt_gemm(ex, nb, nb, nb, blk(a, k), ck, blk(bm, k + 1))?;
        blt_getrf(ex, nb, blk(bm, k + 1), iinfo, ws)?;
        let _k = crate::logged!(kernel "geblttrf_update_info");
        let blocks = (b + 255) / 256;
        ex.run.launch_grid(&BLK, "blt_update_info", T::P, blocks, 1, 1, &args![info, iinfo, (k + 1) * nb, b])?;
    }
    Ok(())
}

/// geblttrs_npvt as rocsolver_geblttrs_npvt_template: forward (X_k -= A_k-1 X_k-1, X_k := B_k^-1 X_k), then
/// backward (X_k -= C_k X_k+1).
pub fn geblttrs<T: Elem>(
    ex: &mut Ex,
    nb: i64,
    nblocks: i64,
    nrhs: i64,
    a: Blk<T>,
    bm: Blk<T>,
    c: Blk<T>,
    x: Blk<T>,
) -> Result<(), Status> {
    let b = ex.batch;
    let _log = crate::logged!(rocsolver "geblttrs_npvt", "nb:" => nb, "nblocks:" => nblocks, "nrhs:" => nrhs,
        "shiftA:" => a.0.off, "inca:" => a.1, "lda:" => a.2, "shiftB:" => bm.0.off, "incb:" => bm.1, "ldb:" => bm.2,
        "shiftC:" => c.0.off, "incc:" => c.1, "ldc:" => c.2, "shiftX:" => x.0.off, "incx:" => x.1, "ldx:" => x.2,
        "bc:" => b);
    if nb == 0 || nblocks == 0 || nrhs == 0 || b == 0 {
        return Ok(());
    }
    let blk = |y: Blk<T>, k: i64| (y.0.at(k * y.2 * nb), y.1, y.2);
    let xb = |k: i64| (x.0.at(k * x.2 * nrhs), x.1, x.2);
    for k in 0..nblocks {
        if k > 0 {
            blt_gemm(ex, nb, nrhs, nb, blk(a, k - 1), xb(k - 1), xb(k))?;
        }
        blt_getrs(ex, nb, nrhs, blk(bm, k), xb(k))?;
    }
    let mut k = nblocks - 2;
    while k >= 0 {
        blt_gemm(ex, nb, nrhs, nb, blk(c, k), xb(k + 1), xb(k))?;
        k -= 1;
    }
    Ok(())
}
