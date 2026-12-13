//! rocSOLVER's blocked factorizations and solves over a whole batch, as its batched routines run them: each step one
//! launch over every problem (a panel kernel of `kernels/batch.cu`, or a batched cuBLAS call where rocSOLVER calls
//! rocBLAS), with no host loop over the problems and nothing read back on the host, so that a captured stream
//! records them. getrf (getrf_panelLU, trsm, gemm with rocSOLVER's batched block sizes), potrf (potf2 blocks,
//! trsm, syrk / herk), geqrf (geqr2 panels, larft, larfb as three products), getrs (laswp and two trsm) and potrs
//! (two trsm).

use super::common::*;
use crate::log::Ch;
use crate::nv::{self, cublas};
use crate::run::{BATCH, FACT, HOUSE, Sizes};
use std::ffi::c_void;
use zlocm_kernels::Shape;

type P = *mut c_void;

/// A scalar argument of cuBLAS, 16-byte aligned (as its complex double loads need).
#[repr(align(16))]
struct Scalar<T>(T);

/// Whether a problem set runs on the batched path: anything but one strided problem (which NVIDIA's one-problem
/// routines take at its own address).
pub fn batched<T>(a: &Buf<T>, batch: i64) -> bool {
    a.arr != 0 || batch != 1
}

/// Bytes of the arrays of device pointers one cuBLAS batched call takes (three of `batch` pointers).
pub fn arrays_size(sz: &mut Sizes, batch: i64) {
    sz.add(3 * 8 * batch.max(0) as usize);
}

/// Writes the addresses of element `off` of every problem's array of `b` into the device array `out`.
fn ptr_array<T>(run: &Run, b: Buf<T>, off: i64, out: u64, batch: i64) -> Result<(), Status> {
    let esize = size_of::<T>() as i64;
    let blocks = (batch.max(1) as u64).div_ceil(256).min(65535) as u32;
    let shape = Shape { grid: (blocks, 1, 1), block: (256, 1, 1), shared: 0 };
    run.launch_shape(&BATCH, "ptr_array", "", shape, &args![b, off, esize, out, batch])
}

/// cublasOperation_t of a trans character.
fn op(t: u8) -> i32 {
    match t {
        b'N' => 0,
        b'T' => 1,
        _ => 2,
    }
}

/// C := alpha op(A) op(B) + beta C for every problem (C m x n): rocSOLVER's rocsolver_gemm (logged as it, with the
/// rocBLAS gemm it calls) over [`gemm_blas`]. Offsets are elements into each problem's array.
pub fn gemm<T: Elem>(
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
    let _log = crate::logged!(rocsolver "gemm", "transA:" => Ch(ta), "transB:" => Ch(tb), "m:" => m, "n:" => n,
        "k:" => k, "shiftA:" => a.1, "inca:" => 1, "lda:" => a.2, "shiftB:" => b.1, "incb:" => 1, "ldb:" => b.2,
        "shiftC:" => c.1, "incc:" => 1, "ldc:" => c.2, "bc:" => batch);
    if m == 0 || n == 0 || k == 0 || batch == 0 {
        return Ok(());
    }
    gemm_blas(run, ta, tb, m, n, k, alpha, a, b, beta, c, batch, arrays)
}

/// [`gemm`] as rocBLAS's (logged as rocblasCall_gemm), by cuBLAS's gemmBatched; `arrays`: [`arrays_size`] bytes of
/// workspace.
pub fn gemm_blas<T: Elem>(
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
    let _log = crate::logged!(rocblas "gemm", "transA:" => Ch(ta), "transB:" => Ch(tb), "m:" => m, "n:" => n,
        "k:" => k, "shiftA:" => a.1, "lda:" => a.2, "shiftB:" => b.1, "ldb:" => b.2, "shiftC:" => c.1, "ldc:" => c.2,
        "bc:" => batch);
    if m <= 0 || n <= 0 || batch <= 0 {
        return Ok(());
    }
    let (pa, pb, pc) = (arrays, arrays + 8 * batch as u64, arrays + 16 * batch as u64);
    ptr_array(run, a.0, a.1, pa, batch)?;
    ptr_array(run, b.0, b.1, pb, batch)?;
    ptr_array(run, c.0, c.1, pc, batch)?;
    // cuBLAS reads complex double scalars with 16-byte aligned loads
    let (alpha, beta) = (Scalar(alpha), Scalar(beta));
    let (al, be) = (&alpha.0 as *const T as P, &beta.0 as *const T as P);
    nv::with(run.stream, |h| {
        let lib = cublas()?;
        crate::nv!(lib, nv::name::<T>("cublas", "gemmBatched_64", "gemmBatched_64"), h.blas => P, op(ta) => i32,
            op(tb) => i32, m => i64, n => i64, k => i64, al => P, pa as P => P, a.2 => i64, pb as P => P,
            b.2 => i64, be => P, pc as P => P, c.2 => i64, batch => i64);
        Ok(())
    })
}

/// B := op(A)^-1 B (left) or B op(A)^-1, A triangular, B m x n, for every problem, by cuBLAS's trsmBatched (logged
/// as rocSOLVER's rocsolver_trsm_lower / rocsolver_trsm_upper).
pub fn trsm<T: Elem>(
    run: &mut Run,
    left: bool,
    upper: bool,
    trans: u8,
    unit: bool,
    m: i64,
    n: i64,
    a: (Buf<T>, i64, i64),
    b: (Buf<T>, i64, i64),
    batch: i64,
    arrays: u64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver if upper { "trsm_upper" } else { "trsm_lower" },
        "side:" => Ch(if left { b'L' } else { b'R' }), "trans:" => Ch(trans), "diag:" => Ch(if unit { b'U' } else { b'N' }),
        "m:" => m, "n:" => n, "shiftA:" => a.1, "lda:" => a.2, "shiftB:" => b.1, "ldb:" => b.2, "bc:" => batch);
    if m <= 0 || n <= 0 || batch <= 0 {
        return Ok(());
    }
    let (pa, pb) = (arrays, arrays + 8 * batch as u64);
    ptr_array(run, a.0, a.1, pa, batch)?;
    ptr_array(run, b.0, b.1, pb, batch)?;
    let one = Scalar(T::mk(1.0, 0.0));
    let al = &one.0 as *const T as P;
    nv::with(run.stream, |h| {
        let lib = cublas()?;
        crate::nv!(lib, nv::name::<T>("cublas", "trsmBatched_64", "trsmBatched_64"), h.blas => P,
            (!left) as i32 => i32, upper as i32 => i32, op(trans) => i32, unit as i32 => i32, m => i64, n => i64,
            al => P, pa as P => P, a.2 => i64, pb as P => P, b.2 => i64, batch => i64);
        Ok(())
    })
}

/// The column-major offset of element (i, j).
fn at(i: i64, j: i64, ld: i64) -> i64 {
    i + j * ld
}

/// rocSOLVER's getrf block size for batched problems (getrf_get_blksize<true>): 0 unblocked, negative a whole-panel
/// factorization without pivoting.
pub fn getrf_blk<T: Elem>(dim: i64, pivot: bool) -> i64 {
    const RI: [i64; 9] = [40, 42, 46, 49, 52, 58, 112, 800, 1024];
    const RB: [i64; 10] = [0, 32, 0, 16, 0, 32, 1, 32, 64, 160];
    const RNI: [i64; 6] = [40, 168, 448, 512, 896, 1408];
    const RNB: [i64; 7] = [0, -24, -32, -64, 32, 96, 512];
    const CI: [i64; 10] = [23, 28, 30, 32, 40, 48, 56, 64, 768, 1024];
    const CB: [i64; 11] = [0, 16, 0, 1, 24, 16, 24, 16, 48, 64, 160];
    const CNI: [i64; 5] = [20, 32, 42, 512, 1408];
    const CNB: [i64; 6] = [0, -16, -32, -48, 64, 128];
    let (iv, bs): (&[i64], &[i64]) = match (T::COMPLEX, pivot) {
        (false, true) => (&RI, &RB),
        (false, false) => (&RNI, &RNB),
        (true, true) => (&CI, &CB),
        (true, false) => (&CNI, &CNB),
    };
    let idx = iv.iter().position(|&x| dim <= x).unwrap_or(iv.len());
    let blk = bs[idx];
    if blk == 1 || blk == -1 { blk * dim } else { blk }
}

/// The workspace of [`getrf`].
pub fn getrf_size(sz: &mut Sizes, batch: i64) {
    arrays_size(sz, batch);
}

/// LU of every problem (info set to 0 by the caller): rocSOLVER's getrf_template for batched problems.
pub fn getrf<T: Elem>(
    run: &mut Run,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    batch: i64,
    pivot: bool,
) -> Result<(), Status> {
    if m.min(n) == 0 || batch == 0 {
        return Ok(());
    }
    let arrays = run.take(3 * 8 * batch as usize);
    getrf_on(run, arrays, m, n, a, lda, ipiv, info, batch, pivot)
}

/// [`getrf`] with its [`arrays_size`] bytes of workspace given (`arrays`). The logged shifts count from the array
/// `a` is part of (its `Buf::off`).
pub fn getrf_on<T: Elem>(
    run: &mut Run,
    arrays: u64,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    ipiv: Ints,
    info: Ints,
    batch: i64,
    pivot: bool,
) -> Result<(), Status> {
    let dim = m.min(n);
    if dim == 0 || batch == 0 {
        return Ok(());
    }
    // the level-3 calls take `a` from its array's start, at the shifts rocSOLVER logs
    let base = a.off;
    let a0 = a.at(-base);
    let at = |i: i64, j: i64, ld: i64| base + at(i, j, ld);
    let blk = getrf_blk::<T>(dim, pivot);
    let getf2 = |rows: i64, cols: i64, j: i64| {
        crate::logged!(rocsolver "getf2", "m:" => rows, "n:" => cols, "shiftA:" => at(j, j, lda), "inca:" => 1,
            "lda:" => lda, "shiftP:" => j, "bc:" => batch)
    };
    if blk == 0 {
        let _log = getf2(m, n, 0);
        return run.launch(&FACT, "getf2", T::P, batch, &args![m, n, a, lda, ipiv, info, pivot as i32, batch]);
    }
    let (panel, blk) = if blk < 0 { (true, -blk) } else { (false, blk) };
    let mut j = 0;
    while j < dim {
        let jb = (dim - j).min(blk);
        let rows = if pivot || panel { m - j } else { jb };
        let pv = pivot as i32;
        {
            // rocSOLVER's getrf_panelLU (not logged): getf2 on the panel, then its interchanges applied to the other
            // columns, one kernel (its inner blocking is the kernel's)
            let _log = getf2(rows, jb, j);
            run.launch(&BATCH, "getrf_panel", T::P, batch, &args![rows, n, jb, j, a, lda, ipiv, info, pv, batch])?;
        }
        if pivot {
            drop(crate::logged!(kernel "getrf_row_permutate<T>"));
        }
        if !(pivot || panel) {
            // the rows below the diagonal block
            trsm(
                run,
                false,
                true,
                b'N',
                false,
                m - j - jb,
                jb,
                (a0, at(j, j, lda), lda),
                (a0, at(j + jb, j, lda), lda),
                batch,
                arrays,
            )?;
        }
        let next = j + jb;
        if next < n {
            trsm(
                run,
                true,
                false,
                b'N',
                true,
                jb,
                n - next,
                (a0, at(j, j, lda), lda),
                (a0, at(j, next, lda), lda),
                batch,
                arrays,
            )?;
            if next < m {
                let (mone, one) = (T::mk(-1.0, 0.0), T::mk(1.0, 0.0));
                let (x, y, z) =
                    ((a0, at(next, j, lda), lda), (a0, at(j, next, lda), lda), (a0, at(next, next, lda), lda));
                gemm(run, b'N', b'N', m - next, n - next, jb, mone, x, y, one, z, batch, arrays)?;
            }
        }
        j += blk;
    }
    Ok(())
}

/// rocSOLVER's potrf block size (POTRF_BLOCKSIZE: by the element's size), also its unblocked switch size.
fn potrf_blk<T>() -> i64 {
    match size_of::<T>() {
        4 => 180,
        8 => 127,
        _ => 90,
    }
}

/// The workspace of [`potrf`].
pub fn potrf_size(sz: &mut Sizes, batch: i64) {
    arrays_size(sz, batch);
}

/// Cholesky factorization of every problem (info set to 0 by the caller): rocSOLVER's potrf_template.
pub fn potrf<T: Elem>(
    run: &mut Run,
    up: bool,
    n: i64,
    a: Buf<T>,
    lda: i64,
    info: Ints,
    batch: i64,
) -> Result<(), Status> {
    if n == 0 || batch == 0 {
        return Ok(());
    }
    let arrays = run.take(3 * 8 * batch as usize);
    let nb = potrf_blk::<T>();
    let uplo = Ch(if up { b'U' } else { b'L' });
    let potf2 = |jb: i64, j: i64| {
        crate::logged!(rocsolver "potf2", "uplo:" => uplo, "n:" => jb, "shiftA:" => at(j, j, lda), "lda:" => lda,
            "bc:" => batch)
    };
    if n <= nb {
        let _log = potf2(n, 0);
        return run.launch(&FACT, "potf2", T::P, batch, &args![up as i32, n, a, lda, info, batch]);
    }
    let u = up as i32;
    // potf2 of the diagonal block with its info checked after (and reset before, but for the last), one kernel
    // (logged as rocSOLVER's steps)
    let block = |run: &Run, jb: i64, j: i64, last: bool| {
        if !last {
            drop(crate::logged!(kernel "reset_info"));
        }
        {
            let _log = potf2(jb, j);
            run.launch(&BATCH, "potrf_block", T::P, batch, &args![u, jb, j, a, lda, info, batch])?;
        }
        drop(crate::logged!(kernel "(chk_positive<I, INFO, U>)"));
        Ok::<(), Status>(())
    };
    let mut j = 0;
    while j < n - nb {
        let jb = (n - j).min(nb);
        block(run, jb, j, false)?;
        if j + jb < n {
            let r = n - j - jb;
            let d = (a, at(j, j, lda), lda);
            let (panel, tr) = if up {
                let p = (a, at(j, j + jb, lda), lda);
                trsm(run, true, true, b'C', false, jb, r, d, p, batch, arrays)?;
                (p, b'C')
            } else {
                let p = (a, at(j + jb, j, lda), lda);
                trsm(run, false, false, b'C', false, r, jb, d, p, batch, arrays)?;
                (p, b'N')
            };
            herk(run, up, tr, r, jb, panel, (a, at(j + jb, j + jb, lda), lda), batch)?;
        }
        j += nb;
    }
    // the last block
    block(run, n - j, j, true)
}

/// C := C - op(A) op(A)^H on C's `up` triangle (n x n, A n x k for 'N', k x n for 'C').
fn herk<T: Elem>(
    run: &Run,
    up: bool,
    trans: u8,
    n: i64,
    k: i64,
    a: (Buf<T>, i64, i64),
    c: (Buf<T>, i64, i64),
    batch: i64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocblas if T::COMPLEX { "herk" } else { "syrk" }, "uplo:" => Ch(if up { b'U' } else { b'L' }),
        "trans:" => Ch(trans), "n:" => n, "k:" => k, "shiftA:" => a.1, "lda:" => a.2, "shiftC:" => c.1, "ldc:" => c.2,
        "bc:" => batch);
    let tiles = ((n + 15) / 16) as u32;
    let shape = Shape { grid: (tiles, tiles, batch.min(65535) as u32), block: (16, 16, 1), shared: 0 };
    let (ab, cb) = (a.0.at(a.1), c.0.at(c.1));
    let args = args![up as i32, trans as i32, n, k, -1.0f64, ab, a.2, cb, c.2, batch];
    run.launch_shape(&BATCH, "herk", T::P, shape, &args)
}

/// rocSOLVER's geqrf block size and unblocked switch size.
const GEQRF_NB: i64 = 64;
const GEQRF_SWITCH: i64 = 128;

/// The workspace of [`geqrf`].
pub fn geqrf_size<T>(sz: &mut Sizes, m: i64, n: i64, batch: i64) {
    arrays_size(sz, batch);
    sz.work::<T>(m.max(n), batch);
    if m > GEQRF_SWITCH && n > GEQRF_SWITCH {
        let nb = GEQRF_NB;
        sz.work::<T>(nb * nb, batch).work::<T>(m * nb, batch).work::<T>(nb * n, batch).work::<T>(nb * n, batch);
    }
}

/// QR factorization of every problem: rocSOLVER's geqrf_template (geqr2 panels of 64 columns, the block reflector
/// T by larft and its application C := (I - V T^H V^H) C as V^H C, T^H W and C - V W).
pub fn geqrf<T: Elem>(
    run: &mut Run,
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
    let arrays = run.take(3 * 8 * batch as usize);
    let w = run.work::<T>(m.max(n), batch);
    let qr2 = |run: &Run, j: i64, rows: i64, cols: i64| {
        let _log = super::trace::gexq2::<T>(0, rows, cols, at(j, j, lda), lda, batch);
        let (aj, tj) = (a.at(at(j, j, lda)), tau.at(j));
        run.launch(&HOUSE, "qrfac", T::P, batch, &args![0i32, rows, cols, aj, lda, tj, w, batch])
    };
    if m <= GEQRF_SWITCH || n <= GEQRF_SWITCH {
        return qr2(run, 0, m, n);
    }
    let nb = GEQRF_NB;
    let tw = run.work::<T>(nb * nb, batch);
    let vw = run.work::<T>(m * nb, batch);
    let (w1, w2) = (run.work::<T>(nb * n, batch), run.work::<T>(nb * n, batch));
    run.zero(tw.addr(0, size_of::<T>()), (nb * nb * batch) as usize * size_of::<T>())?;
    let dim = m.min(n);
    let (one, zero, mone) = (T::mk(1.0, 0.0), T::mk(0.0, 0.0), T::mk(-1.0, 0.0));
    let mut j = 0;
    while j < dim - GEQRF_SWITCH {
        let jb = (dim - j).min(nb);
        qr2(run, j, m - j, jb)?;
        if j + jb < n {
            let (rows, cols) = (m - j, n - j - jb);
            let (aj, tj) = (a.at(at(j, j, lda)), tau.at(j));
            {
                let _log = crate::logged!(rocsolver "larft", "direct:" => Ch(b'F'), "storev:" => Ch(b'C'),
                    "n:" => rows, "k:" => jb, "shiftV:" => at(j, j, lda), "ldv:" => lda, "ldf:" => nb, "bc:" => batch);
                run.launch(&HOUSE, "larft", T::P, batch, &args![1i32, 1i32, rows, jb, aj, lda, tj, tw, nb, batch])?;
            }
            // larfb (its steps zlocm's: V^H C, T^H W and C - V W)
            let _log = crate::logged!(rocsolver "larfb", "side:" => Ch(b'L'), "trans:" => Ch(b'C'),
                "direct:" => Ch(b'F'), "storev:" => Ch(b'C'), "m:" => rows, "n:" => cols, "k:" => jb,
                "shiftV:" => at(j, j, lda), "ldv:" => lda, "shiftF:" => 0, "ldf:" => nb,
                "shiftA:" => at(j, j + jb, lda), "lda:" => lda, "bc:" => batch);
            run.launch(&BATCH, "unit_lower", T::P, batch, &args![rows, jb, aj, lda, vw, m, batch])?;
            let c = (a, at(j, j + jb, lda), lda);
            gemm_blas(run, b'C', b'N', jb, cols, rows, one, (vw, 0, m), c, zero, (w1, 0, nb), batch, arrays)?;
            let (t, w1b, w2b) = ((tw, 0, nb), (w1, 0, nb), (w2, 0, nb));
            gemm_blas(run, b'C', b'N', jb, cols, jb, one, t, w1b, zero, w2b, batch, arrays)?;
            gemm_blas(run, b'N', b'N', rows, cols, jb, mone, (vw, 0, m), w2b, one, c, batch, arrays)?;
        }
        j += nb;
    }
    if j < dim {
        qr2(run, j, m - j, n - j)?;
    }
    Ok(())
}

/// The workspace of [`getrs`] and [`potrs`].
pub fn solve_size(sz: &mut Sizes, batch: i64) {
    arrays_size(sz, batch);
}

/// Solves op(A) X = B with getrf's factors for every problem: rocSOLVER's getrs (laswp, then two trsm; the
/// transposed systems the trsm first and laswp backwards).
pub fn getrs<T: Elem>(
    run: &mut Run,
    tr: u8,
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
    let arrays = run.take(3 * 8 * batch as usize);
    let (aa, bb) = ((a, 0, lda), (b, 0, ldb));
    let laswp = |incp: i64| {
        crate::logged!(rocsolver "laswp", "n:" => nrhs, "shiftA:" => 0, "inca:" => 1, "lda:" => ldb, "k1:" => 1,
            "k2:" => n, "shiftP:" => 0, "incp:" => incp, "bc:" => batch)
    };
    if tr == b'N' {
        {
            let _log = laswp(1);
            run.launch(&HOUSE, "laswp", T::P, batch, &args![nrhs, b, ldb, 1i64, n, ipiv, 1i64, batch])?;
        }
        trsm(run, true, false, b'N', true, n, nrhs, aa, bb, batch, arrays)?;
        trsm(run, true, true, b'N', false, n, nrhs, aa, bb, batch, arrays)
    } else {
        trsm(run, true, true, tr, false, n, nrhs, aa, bb, batch, arrays)?;
        trsm(run, true, false, tr, true, n, nrhs, aa, bb, batch, arrays)?;
        let _log = laswp(-1);
        run.launch(&HOUSE, "laswp", T::P, batch, &args![nrhs, b, ldb, 1i64, n, ipiv, -1i64, batch])
    }
}

/// Solves A X = B with potrf's factor for every problem: rocSOLVER's potrs (two trsm).
pub fn potrs<T: Elem>(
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
    let arrays = run.take(3 * 8 * batch as usize);
    let (aa, bb) = ((a, 0, lda), (b, 0, ldb));
    let (first, second) = if up { (b'C', b'N') } else { (b'N', b'C') };
    trsm(run, true, up, first, false, n, nrhs, aa, bb, batch, arrays)?;
    trsm(run, true, up, second, false, n, nrhs, aa, bb, batch, arrays)
}
