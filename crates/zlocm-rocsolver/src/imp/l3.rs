//! The BLAS of rocSOLVER's blocked algorithms (`blk`): its level-3 calls (rocSOLVER calls rocBLAS's gemm, trsm,
//! trmm, symm / hemm and syr2k / her2k on the handle's stream) as cuBLAS's on the call's stream, and the level-2
//! ones and matrix copies as this crate's whole-GPU kernels (`kernels/blk.cu`).
//!
//! A single strided problem calls cuBLAS's plain routine; a batch calls its strided-batched gemm, or its batched
//! gemm and trsm on arrays of pointers built in the workspace (cuBLAS's arrays take no offsets). cuBLAS has no
//! batched trmm, symm / hemm or syr2k / her2k: for a batch they are gemms on copies in the workspace (the
//! triangle, or the full Hermitian matrix of a triangle, as a general matrix), whose sizes `trmm_tmp`, `hemm_tmp`
//! and `her2k_tmp` give.
//!
//! Each call logs itself where rocSOLVER's does ([`crate::logged!`]): the level-3 and level-2 calls as rocBLAS's
//! (rocblasCall_*: `rocblas_NAME_template`, with the shifts of the matrices' `Buf::off`), [`rgemm`] as rocSOLVER's
//! rocsolver_gemm (which calls rocBLAS's gemm), [`larfg`] and [`lacgv`] as rocSOLVER's templates.

use super::common::*;
use crate::log::Ch;
use crate::run::{BLK, Sizes};
use std::ffi::c_void;

/// The cuBLAS operation of a transpose character (b'N', b'T', b'C').
fn cop(t: u8) -> i32 {
    match t {
        b'N' => 0,
        b'T' => 1,
        _ => 2,
    }
}

/// A scalar on the host at cuBLAS's alignment (its complex double is 16-byte aligned; rocBLAS's is 8).
#[repr(C, align(16))]
struct A16<T>(T);

/// A call's BLAS context: its run, batch, and the workspace of the batched calls (three arrays of pointers and the
/// temporary copies).
pub struct Ex<'a> {
    pub run: &'a mut Run,
    pub batch: i64,
    arrs: u64,
    tmp: u64,
    tmp_bytes: usize,
    /// Whether the level-2 calls log as rocBLAS's (false where rocSOLVER runs its own kernels for them).
    pub log: bool,
}

/// Bytes of the temporaries of `batch` problems with `elems` elements of T each: none for one strided problem
/// (`arrays` false), which calls cuBLAS's plain routines.
pub fn tmp_bytes<T>(elems: i64, batch: i64, arrays: bool) -> usize {
    if batch <= 1 && !arrays { 0 } else { (elems.max(0) * batch.max(0)) as usize * size_of::<T>() }
}

impl<'a> Ex<'a> {
    /// Adds the workspace of an `Ex` with `tmp` bytes of temporaries ([`tmp_bytes`]).
    pub fn size(sz: &mut Sizes, batch: i64, tmp: usize) {
        sz.add(3 * 8 * batch.max(0) as usize).add(tmp);
    }

    /// Takes the workspace `size` added.
    pub fn new(run: &'a mut Run, batch: i64, tmp: usize) -> Self {
        let arrs = run.take(3 * 8 * batch.max(0) as usize);
        let t = run.take(tmp);
        Self { run, batch, arrs, tmp: t, tmp_bytes: tmp, log: true }
    }

    /// The device arrays of pointers of the batched calls (`bat::arrays_size` bytes), for `bat`'s routines.
    pub fn arrays(&self) -> u64 {
        self.arrs
    }

    /// Whether the call is one strided problem (cuBLAS's plain routines).
    fn single<T>(&self, bufs: &[&Buf<T>]) -> bool {
        self.batch == 1 && bufs.iter().all(|b| b.arr == 0)
    }

    /// Array of pointers `slot` (0..3) holding each problem's address of `b`.
    fn ptrs<T: Elem>(&self, slot: usize, b: &Buf<T>) -> Result<u64, Status> {
        let out = self.arrs + (slot as u64) * 8 * self.batch as u64;
        let o: Buf<T> = Buf::new(out as *mut c_void, 0);
        let tiles = (self.batch + 255) / 256;
        self.run.launch_grid(&BLK, "mk_ptrs", T::P, tiles, 1, 1, &args![*b, o, self.batch])?;
        Ok(out)
    }

    /// The temporaries from element `at` (of the batch's region), `per` elements per problem.
    fn tmp<T>(&self, at: i64, per: i64) -> Buf<T> {
        debug_assert!(((at + per * self.batch) as usize) * size_of::<T>() <= self.tmp_bytes, "temporaries overrun");
        Buf::new((self.tmp + at as u64 * size_of::<T>() as u64) as *mut c_void, per)
    }

    /// The device address of the single problem of `b`.
    fn a0<T>(b: &Buf<T>) -> u64 {
        b.addr(0, size_of::<T>())
    }
}

/// C := alpha op(A) op(B) + beta C, C m x n, k the inner dimension (logged as rocBLAS's gemm).
pub fn gemm<T: Elem>(
    ex: &mut Ex,
    ta: u8,
    tb: u8,
    m: i64,
    n: i64,
    k: i64,
    alpha: T,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    beta: T,
    c: Buf<T>,
    ldc: i64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocblas "gemm", "transA:" => Ch(ta), "transB:" => Ch(tb), "m:" => m, "n:" => n,
        "k:" => k, "shiftA:" => a.off, "lda:" => lda, "shiftB:" => b.off, "ldb:" => ldb, "shiftC:" => c.off,
        "ldc:" => ldc, "bc:" => ex.batch);
    gemm_(ex, ta, tb, m, n, k, alpha, a, lda, b, ldb, beta, c, ldc)
}

/// [`gemm`] as rocSOLVER's rocsolver_gemm (logged as it, with the rocBLAS gemm it calls).
pub fn rgemm<T: Elem>(
    ex: &mut Ex,
    ta: u8,
    tb: u8,
    m: i64,
    n: i64,
    k: i64,
    alpha: T,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    beta: T,
    c: Buf<T>,
    ldc: i64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "gemm", "transA:" => Ch(ta), "transB:" => Ch(tb), "m:" => m, "n:" => n,
        "k:" => k, "shiftA:" => a.off, "inca:" => 1, "lda:" => lda, "shiftB:" => b.off, "incb:" => 1, "ldb:" => ldb,
        "shiftC:" => c.off, "incc:" => 1, "ldc:" => ldc, "bc:" => ex.batch);
    if m <= 0 || n <= 0 || k <= 0 || ex.batch <= 0 {
        return Ok(());
    }
    gemm(ex, ta, tb, m, n, k, alpha, a, lda, b, ldb, beta, c, ldc)
}

/// [`gemm`] unlogged (the gemms of the level-3 calls cuBLAS has no batched form of).
fn gemm_<T: Elem>(
    ex: &mut Ex,
    ta: u8,
    tb: u8,
    m: i64,
    n: i64,
    k: i64,
    alpha: T,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    beta: T,
    c: Buf<T>,
    ldc: i64,
) -> Result<(), Status> {
    if m <= 0 || n <= 0 || ex.batch <= 0 {
        return Ok(());
    }
    let (lda, ldb, ldc) = (lda.max(1), ldb.max(1), ldc.max(1));
    let (oa, ob) = (cop(ta), cop(tb));
    let lib = crate::nv::cublas()?;
    let (alpha, beta) = (A16(alpha), A16(beta));
    let (pal, pbe) = (&alpha.0 as *const T, &beta.0 as *const T);
    let batch = ex.batch;
    if ex.single(&[&a, &b, &c]) {
        let (pa, pb, pc) = (Ex::a0(&a), Ex::a0(&b), Ex::a0(&c));
        let name = crate::nv::name::<T>("cublas", "gemm_v2_64", "gemm_v2_64");
        return crate::nv::with(ex.run.stream, |h| {
            crate::nv!(lib, name, h.blas => *mut c_void, oa => i32, ob => i32, m => i64, n => i64, k => i64,
                pal => *const T, pa => u64, lda => i64, pb => u64, ldb => i64, pbe => *const T, pc => u64, ldc => i64);
            Ok(())
        });
    }
    if a.arr == 0 && b.arr == 0 && c.arr == 0 {
        let es = size_of::<T>();
        let (pa, pb, pc) = (a.addr(0, es), b.addr(0, es), c.addr(0, es));
        let (sa, sb, sc) = (a.stride, b.stride, c.stride);
        let name = crate::nv::name::<T>("cublas", "gemmStridedBatched_64", "gemmStridedBatched_64");
        return crate::nv::with(ex.run.stream, |h| {
            crate::nv!(lib, name, h.blas => *mut c_void, oa => i32, ob => i32, m => i64, n => i64, k => i64,
                pal => *const T, pa => u64, lda => i64, sa => i64, pb => u64, ldb => i64, sb => i64, pbe => *const T,
                pc => u64, ldc => i64, sc => i64, batch => i64);
            Ok(())
        });
    }
    let (pa, pb, pc) = (ex.ptrs(0, &a)?, ex.ptrs(1, &b)?, ex.ptrs(2, &c)?);
    let name = crate::nv::name::<T>("cublas", "gemmBatched_64", "gemmBatched_64");
    crate::nv::with(ex.run.stream, |h| {
        crate::nv!(lib, name, h.blas => *mut c_void, oa => i32, ob => i32, m => i64, n => i64, k => i64,
            pal => *const T, pa => u64, lda => i64, pb => u64, ldb => i64, pbe => *const T, pc => u64, ldc => i64,
            batch => i64);
        Ok(())
    })
}

/// B := alpha op(A)^-1 B (left) or alpha B op(A)^-1, B m x n, A triangular (`upper`, `unit` diagonal); logged as
/// rocBLAS's trsm.
pub fn trsm<T: Elem>(
    ex: &mut Ex,
    left: bool,
    upper: bool,
    tr: u8,
    unit: bool,
    m: i64,
    n: i64,
    alpha: T,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
) -> Result<(), Status> {
    let _log = tri_log("trsm", ex, left, upper, tr, unit, m, n, &a, lda, &b, ldb);
    trsm_(ex, left, upper, tr, unit, m, n, alpha, a, lda, b, ldb)
}

/// [`trsm`] as rocSOLVER's rocsolver_trsm_upper / rocsolver_trsm_lower (logged as them).
pub fn rtrsm<T: Elem>(
    ex: &mut Ex,
    left: bool,
    upper: bool,
    tr: u8,
    unit: bool,
    m: i64,
    n: i64,
    alpha: T,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver if upper { "trsm_upper" } else { "trsm_lower" },
        "side:" => Ch(if left { b'L' } else { b'R' }), "trans:" => Ch(tr), "diag:" => Ch(if unit { b'U' } else { b'N' }),
        "m:" => m, "n:" => n, "shiftA:" => a.off, "lda:" => lda, "shiftB:" => b.off, "ldb:" => ldb, "bc:" => ex.batch);
    trsm_(ex, left, upper, tr, unit, m, n, alpha, a, lda, b, ldb)
}

/// [`trsm`] unlogged (inside a call rocSOLVER makes to rocBLAS, which logs only that call).
pub fn trsm_<T: Elem>(
    ex: &mut Ex,
    left: bool,
    upper: bool,
    tr: u8,
    unit: bool,
    m: i64,
    n: i64,
    alpha: T,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
) -> Result<(), Status> {
    if m <= 0 || n <= 0 || ex.batch <= 0 {
        return Ok(());
    }
    let (side, fill, op, diag) = (!left as i32, upper as i32, cop(tr), unit as i32);
    let lib = crate::nv::cublas()?;
    let alpha = A16(alpha);
    let pal = &alpha.0 as *const T;
    let batch = ex.batch;
    let (pa, pb, name) = if ex.single(&[&a, &b]) {
        (Ex::a0(&a), Ex::a0(&b), crate::nv::name::<T>("cublas", "trsm_v2_64", "trsm_v2_64"))
    } else {
        (ex.ptrs(0, &a)?, ex.ptrs(1, &b)?, crate::nv::name::<T>("cublas", "trsmBatched_64", "trsmBatched_64"))
    };
    let single = ex.single(&[&a, &b]);
    crate::nv::with(ex.run.stream, |h| {
        if single {
            crate::nv!(lib, name, h.blas => *mut c_void, side => i32, fill => i32, op => i32, diag => i32, m => i64,
                n => i64, pal => *const T, pa => u64, lda => i64, pb => u64, ldb => i64);
        } else {
            crate::nv!(lib, name, h.blas => *mut c_void, side => i32, fill => i32, op => i32, diag => i32, m => i64,
                n => i64, pal => *const T, pa => u64, lda => i64, pb => u64, ldb => i64, batch => i64);
        }
        Ok(())
    })
}

/// The log entry of rocBLAS's trsm or trmm.
fn tri_log<T>(
    name: &str,
    ex: &Ex,
    left: bool,
    upper: bool,
    tr: u8,
    unit: bool,
    m: i64,
    n: i64,
    a: &Buf<T>,
    lda: i64,
    b: &Buf<T>,
    ldb: i64,
) -> crate::log::Scope {
    crate::logged!(rocblas name, "side:" => Ch(if left { b'L' } else { b'R' }),
        "uplo:" => Ch(if upper { b'U' } else { b'L' }), "trans:" => Ch(tr), "diag:" => Ch(if unit { b'U' } else { b'N' }),
        "m:" => m, "n:" => n, "shiftA:" => a.off, "lda:" => lda, "shiftB:" => b.off, "ldb:" => ldb, "bc:" => ex.batch)
}

/// Elements of `trmm`'s temporaries per problem.
pub fn trmm_tmp(left: bool, m: i64, n: i64) -> i64 {
    let ka = if left { m } else { n };
    ka * ka + m * n
}

/// B := alpha op(A) B (left) or alpha B op(A), B m x n, A triangular (`upper`, `unit` diagonal).
pub fn trmm<T: Elem>(
    ex: &mut Ex,
    left: bool,
    upper: bool,
    tr: u8,
    unit: bool,
    m: i64,
    n: i64,
    alpha: T,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
) -> Result<(), Status> {
    let _log = tri_log("trmm", ex, left, upper, tr, unit, m, n, &a, lda, &b, ldb);
    if m <= 0 || n <= 0 || ex.batch <= 0 {
        return Ok(());
    }
    if ex.single(&[&a, &b]) {
        let (side, fill, op, diag) = (!left as i32, upper as i32, cop(tr), unit as i32);
        let lib = crate::nv::cublas()?;
        let alpha = A16(alpha);
        let pal = &alpha.0 as *const T;
        let (pa, pb) = (Ex::a0(&a), Ex::a0(&b));
        let name = crate::nv::name::<T>("cublas", "trmm_v2_64", "trmm_v2_64");
        // in place: cuBLAS's trmm writes C, which may be B
        return crate::nv::with(ex.run.stream, |h| {
            crate::nv!(lib, name, h.blas => *mut c_void, side => i32, fill => i32, op => i32, diag => i32, m => i64,
                n => i64, pal => *const T, pa => u64, lda => i64, pb => u64, ldb => i64, pb => u64, ldb => i64);
            Ok(())
        });
    }
    let ka = if left { m } else { n };
    let ta: Buf<T> = ex.tmp(0, ka * ka);
    let tb: Buf<T> = ex.tmp(ka * ka * ex.batch, m * n);
    mcopy(ex, ka, ka, a, lda, ta, ka, if upper { 1 } else { 2 }, 1, unit as i32, 0, None)?;
    mcopy(ex, m, n, b, ldb, tb, m, 0, 0, 0, 0, None)?;
    let z = T::mk(0.0, 0.0);
    if left {
        gemm_(ex, tr, b'N', m, n, m, alpha, ta, ka, tb, m, z, b, ldb)
    } else {
        gemm_(ex, b'N', tr, m, n, n, alpha, tb, m, ta, ka, z, b, ldb)
    }
}

/// Elements of `hemm`'s temporaries per problem.
pub fn hemm_tmp(left: bool, m: i64, n: i64) -> i64 {
    let ka = if left { m } else { n };
    ka * ka
}

/// C := alpha A B + beta C (left) or alpha B A + beta C, A Hermitian (symmetric for real T) of its `upper` or
/// lower triangle, C m x n.
pub fn hemm<T: Elem>(
    ex: &mut Ex,
    left: bool,
    upper: bool,
    m: i64,
    n: i64,
    alpha: T,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    beta: T,
    c: Buf<T>,
    ldc: i64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocblas if T::COMPLEX { "hemm" } else { "symm" },
        "side:" => Ch(if left { b'L' } else { b'R' }), "uplo:" => Ch(if upper { b'U' } else { b'L' }), "m:" => m,
        "n:" => n, "shiftA:" => a.off, "lda:" => lda, "shiftB:" => b.off, "ldb:" => ldb, "shiftC:" => c.off,
        "ldc:" => ldc, "bc:" => ex.batch);
    if m <= 0 || n <= 0 || ex.batch <= 0 {
        return Ok(());
    }
    if ex.single(&[&a, &b, &c]) {
        let (side, fill) = (!left as i32, upper as i32);
        let lib = crate::nv::cublas()?;
        let (alpha, beta) = (A16(alpha), A16(beta));
        let (pal, pbe) = (&alpha.0 as *const T, &beta.0 as *const T);
        let (pa, pb, pc) = (Ex::a0(&a), Ex::a0(&b), Ex::a0(&c));
        let name = crate::nv::name::<T>("cublas", "symm_v2_64", "hemm_v2_64");
        return crate::nv::with(ex.run.stream, |h| {
            crate::nv!(lib, name, h.blas => *mut c_void, side => i32, fill => i32, m => i64, n => i64,
                pal => *const T, pa => u64, lda => i64, pb => u64, ldb => i64, pbe => *const T, pc => u64, ldc => i64);
            Ok(())
        });
    }
    let ka = if left { m } else { n };
    let ta: Buf<T> = ex.tmp(0, ka * ka);
    mcopy(ex, ka, ka, a, lda, ta, ka, if upper { 1 } else { 2 }, 2, if T::COMPLEX { 2 } else { 0 }, 0, None)?;
    if left {
        gemm_(ex, b'N', b'N', m, n, m, alpha, ta, ka, b, ldb, beta, c, ldc)
    } else {
        gemm_(ex, b'N', b'N', m, n, n, alpha, b, ldb, ta, ka, beta, c, ldc)
    }
}

/// Elements of `her2k`'s temporaries per problem.
pub fn her2k_tmp(n: i64) -> i64 {
    n * n
}

/// C := alpha op(A) op(B)^H + conj(alpha) op(B) op(A)^H + beta C on the `upper` or lower triangle of the n x n C
/// (op none, or the conjugate transpose when `tr` is not b'N'; transposes for real T), k the inner dimension.
pub fn her2k<T: Elem>(
    ex: &mut Ex,
    upper: bool,
    tr: u8,
    n: i64,
    k: i64,
    alpha: T,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    beta: f64,
    c: Buf<T>,
    ldc: i64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocblas if T::COMPLEX { "her2k" } else { "syr2k" },
        "uplo:" => Ch(if upper { b'U' } else { b'L' }), "trans:" => Ch(tr), "n:" => n, "k:" => k, "shiftA:" => a.off,
        "lda:" => lda, "shiftB:" => b.off, "ldb:" => ldb, "shiftC:" => c.off, "ldc:" => ldc, "bc:" => ex.batch);
    if n <= 0 || ex.batch <= 0 {
        return Ok(());
    }
    let ct = if T::COMPLEX { b'C' } else { b'T' };
    let trans = tr != b'N';
    if ex.single(&[&a, &b, &c]) {
        let (fill, op) = (upper as i32, if trans { cop(ct) } else { 0 });
        let lib = crate::nv::cublas()?;
        let alpha = A16(alpha);
        let pal = &alpha.0 as *const T;
        let (beta_t, beta_r) = (A16(T::mk(beta, 0.0)), A16(<Re<T> as Elem>::mk(beta, 0.0)));
        let pbe: *const c_void =
            if T::COMPLEX { (&beta_r.0 as *const Re<T>).cast() } else { (&beta_t.0 as *const T).cast() };
        let (pa, pb, pc) = (Ex::a0(&a), Ex::a0(&b), Ex::a0(&c));
        let name = crate::nv::name::<T>("cublas", "syr2k_v2_64", "her2k_v2_64");
        return crate::nv::with(ex.run.stream, |h| {
            crate::nv!(lib, name, h.blas => *mut c_void, fill => i32, op => i32, n => i64, k => i64,
                pal => *const T, pa => u64, lda => i64, pb => u64, ldb => i64, pbe => *const c_void, pc => u64,
                ldc => i64);
            Ok(())
        });
    }
    let tc: Buf<T> = ex.tmp(0, n * n);
    mcopy(ex, n, n, c, ldc, tc, n, 0, 0, 0, 0, None)?;
    let calpha = T::mk(alpha.re(), -alpha.im());
    let (one, bt) = (T::mk(1.0, 0.0), T::mk(beta, 0.0));
    if trans {
        gemm_(ex, ct, b'N', n, n, k, alpha, a, lda, b, ldb, bt, tc, n)?;
        gemm_(ex, ct, b'N', n, n, k, calpha, b, ldb, a, lda, one, tc, n)?;
    } else {
        gemm_(ex, b'N', ct, n, n, k, alpha, a, lda, b, ldb, bt, tc, n)?;
        gemm_(ex, b'N', ct, n, n, k, calpha, b, ldb, a, lda, one, tc, n)?;
    }
    mcopy(ex, n, n, tc, n, c, ldc, if upper { 1 } else { 2 }, 0, if T::COMPLEX { 2 } else { 0 }, 0, None)
}

// ------------------------------------------------------------------------------------------------------------
// Level 2 and copies (kernels/blk.cu)

/// Blocks of 256 threads for `n` elements, at most 4096.
fn tiles(n: i64) -> i64 {
    ((n + 255) / 256).clamp(1, 4096)
}

/// B := op(A) on `region` of the m x n B, as blk.cu's mcopy (region 0 all, 1 upper, 2 lower, 3 / 4 strictly;
/// outside 0 kept, 1 zero, 2 / 3 mirrored; diag 1 unit, 2 real; op 0 / 1 / 2; mask: (info, 1 where info is 0 or 2
/// where it is not)).
pub fn mcopy<T: Elem>(
    ex: &Ex,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    region: i32,
    outside: i32,
    diag: i32,
    op: i32,
    mask: Option<(Ints, i32)>,
) -> Result<(), Status> {
    if m <= 0 || n <= 0 {
        return Ok(());
    }
    let (info, mk) = mask.unwrap_or((Ints::null(), 0));
    ex.run.launch_grid(
        &BLK,
        "mcopy",
        T::P,
        tiles(m * n),
        1,
        ex.batch,
        &args![m, n, a, lda, b, ldb, region, outside, diag, op, info, mk, ex.batch],
    )
}

/// The m x n A := `v` off the diagonal and `d` on it.
pub fn mset<T: Elem>(ex: &Ex, m: i64, n: i64, a: Buf<T>, lda: i64, v: f64, d: f64) -> Result<(), Status> {
    if m <= 0 || n <= 0 {
        return Ok(());
    }
    ex.run.launch_grid(
        &BLK,
        "mset",
        T::P,
        tiles(m * n),
        1,
        ex.batch,
        &args![m, n, a, lda, v, 0.0f64, d, 0.0f64, ex.batch],
    )
}

/// B += alpha A, both m x n.
pub fn madd<T: Elem>(
    ex: &Ex,
    m: i64,
    n: i64,
    alpha: f64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
) -> Result<(), Status> {
    if m <= 0 || n <= 0 {
        return Ok(());
    }
    ex.run.launch_grid(
        &BLK,
        "madd",
        T::P,
        tiles(m * n),
        1,
        ex.batch,
        &args![m, n, alpha, 0.0f64, a, lda, b, ldb, ex.batch],
    )
}

/// y := alpha op(A) x + beta y (A m x n; `tr` b'N', b'T' or b'C'; x conjugated when `conjx`); `mode` 1 / 2: A is
/// the Hermitian (symmetric) matrix of its lower / upper triangle (op ignored). y is not read when beta is 0.
pub fn gemv<T: Elem>(
    ex: &Ex,
    tr: u8,
    m: i64,
    n: i64,
    alpha: f64,
    a: Buf<T>,
    lda: i64,
    mode: i32,
    x: Buf<T>,
    incx: i64,
    conjx: bool,
    beta: f64,
    y: Buf<T>,
    incy: i64,
) -> Result<(), Status> {
    let _log = if !ex.log {
        crate::log::Scope::none()
    } else if mode != 0 {
        crate::logged!(rocblas if T::COMPLEX { "hemv" } else { "symv" }, "uplo:" => Ch(if mode == 2 { b'U' } else { b'L' }),
            "n:" => m, "shiftA:" => a.off, "lda:" => lda, "shiftX:" => x.off, "incx:" => incx, "shiftY:" => y.off,
            "incy:" => incy, "bc:" => ex.batch)
    } else {
        crate::logged!(rocblas "gemv", "trans:" => Ch(tr), "m:" => m, "n:" => n, "shiftA:" => a.off, "lda:" => lda,
            "shiftX:" => x.off, "incx:" => incx, "shiftY:" => y.off, "incy:" => incy, "bc:" => ex.batch)
    };
    let cx = conjx as i32;
    if tr == b'N' || mode != 0 {
        if m <= 0 {
            return Ok(());
        }
        let t = ((m + 15) / 16).clamp(1, 4096);
        ex.run.launch_grid(
            &BLK,
            "gemv_n",
            T::P,
            t,
            1,
            ex.batch,
            &args![m, n.max(0), alpha, 0.0f64, a, lda, mode, x, incx, cx, beta, 0.0f64, y, incy, ex.batch],
        )
    } else {
        if n <= 0 {
            return Ok(());
        }
        let cj = (tr == b'C') as i32;
        ex.run.launch_grid(
            &BLK,
            "gemv_t",
            T::P,
            n.min(65535),
            1,
            ex.batch,
            &args![cj, m.max(0), n, alpha, 0.0f64, a, lda, x, incx, cx, beta, 0.0f64, y, incy, ex.batch],
        )
    }
}

/// A += alpha s x op(y)^T, A m x n (s: the first element of a device array, or 1 when null; conjugated when
/// `sconj`; op conjugates y when `conjy`).
pub fn ger<T: Elem>(
    ex: &Ex,
    m: i64,
    n: i64,
    alpha: f64,
    s: Buf<T>,
    sconj: bool,
    x: Buf<T>,
    incx: i64,
    y: Buf<T>,
    incy: i64,
    conjy: bool,
    a: Buf<T>,
    lda: i64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocblas "ger", "m:" => m, "n:" => n, "shiftX:" => x.off, "incx:" => incx,
        "shiftY:" => y.off, "incy:" => incy, "shiftA:" => a.off, "lda:" => lda, "bc:" => ex.batch);
    if m <= 0 || n <= 0 {
        return Ok(());
    }
    let (sc, cy) = (sconj as i32, conjy as i32);
    ex.run.launch_grid(
        &BLK,
        "ger",
        T::P,
        tiles(m).min(64),
        n.min(65535),
        ex.batch,
        &args![m, n, alpha, 0.0f64, s, sc, x, incx, y, incy, cy, a, lda, ex.batch],
    )
}

/// x := alpha s x (s as `ger`'s).
pub fn scal<T: Elem>(ex: &Ex, n: i64, alpha: f64, s: Buf<T>, sconj: bool, x: Buf<T>, incx: i64) -> Result<(), Status> {
    let _log = if ex.log {
        crate::logged!(rocblas "scal", "n:" => n, "shiftX:" => x.off, "incx:" => incx, "bc:" => ex.batch)
    } else {
        crate::log::Scope::none()
    };
    if n <= 0 {
        return Ok(());
    }
    let sc = sconj as i32;
    ex.run.launch_grid(&BLK, "scal", T::P, tiles(n), 1, ex.batch, &args![n, alpha, 0.0f64, s, sc, x, incx, ex.batch])
}

/// The log entry of rocSOLVER's lacgv where this crate conjugates inside another call (complex T only).
pub fn lacgv_log<T: Elem>(ex: &Ex, n: i64, x: Buf<T>, incx: i64) {
    if T::COMPLEX && ex.log {
        drop(crate::logged!(rocsolver "lacgv", "n:" => n, "shiftX:" => x.off, "incx:" => incx, "bc:" => ex.batch));
    }
}

/// x := conj(x) (lacgv), nothing for a real T.
pub fn lacgv<T: Elem>(ex: &Ex, n: i64, x: Buf<T>, incx: i64) -> Result<(), Status> {
    if !T::COMPLEX {
        return Ok(());
    }
    let _log = crate::logged!(rocsolver "lacgv", "n:" => n, "shiftX:" => x.off, "incx:" => incx, "bc:" => ex.batch);
    if n <= 0 {
        return Ok(());
    }
    ex.run.launch_grid(&BLK, "conjv", T::P, tiles(n), 1, ex.batch, &args![n, x, incx, ex.batch])
}

/// rocSOLVER's larfg: the reflector of (alpha; x), x of n - 1 elements; alpha becomes beta.
pub fn larfg<T: Elem>(ex: &Ex, n: i64, alpha: Buf<T>, x: Buf<T>, incx: i64, tau: Buf<T>) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "larfg", "n:" => n, "shiftA:" => alpha.off, "shiftX:" => x.off,
        "incx:" => incx, "bc:" => ex.batch);
    if n <= 0 {
        return Ok(());
    }
    ex.run.launch(&crate::run::HOUSE, "larfg", T::P, ex.batch, &args![n, alpha, x, incx.max(1), tau, ex.batch])
}
