//! The log entries of rocSOLVER 7.2.4's unblocked templates (geqr2 / gelq2 / geql2 / gerq2, org2r / orgl2 /
//! org2l, orm2r / orml2 / orm2l, gebd2, sytd2 / hetd2, sygs2 / hegs2) and of larft's triangular step, for the
//! routines this crate runs as one fused kernel: each function opens the template's entry and writes, from the
//! host, the entries of every call the template makes (larfg, larf, lacgv, rocBLAS's level-1 / 2 calls and the
//! kernels) with their arguments and shifts, in its order and at its levels, before the caller launches the
//! kernel inside the returned entry. Nothing is computed here.
//!
//! The device-dependent choices (rocSOLVER's small-size kernels) are those of a device with 64-wide wavefronts
//! and 64 KiB of shared memory per block (AMD's Instinct GPUs).

use super::common::*;
use crate::log::{Ch, Scope};

/// Shared memory per block of the device rocSOLVER's choices are made for.
const SHARED: i64 = 65536;
/// Its wavefront.
const WARP: i64 = 64;
/// ideal_sizes.hpp.
const LARF_SSKER_MAX_DIM: i64 = 2048;
const LARF_SSKER_MIN_DIM: i64 = 64;
const LARFT_SWITCHSIZE: i64 = 64;
const TD2_SSKER_MAX_N: i64 = 192;

fn idx(i: i64, j: i64, ld: i64) -> i64 {
    i + j * ld
}

fn side(left: bool) -> Ch {
    Ch(if left { b'L' } else { b'R' })
}

fn fill(upper: bool) -> Ch {
    Ch(if upper { b'U' } else { b'L' })
}

/// The block of rocSOLVER's small-size kernels for `n` elements: 64 to 1024 threads.
fn threads(n: i64) -> i64 {
    (n.max(64) as u64).next_power_of_two().min(1024) as i64
}

/// A kernel's entry (kernel logging only).
fn k(name: &str) {
    drop(crate::logged!(kernel name));
}

/// The entries of one routine's calls, for elements of T, `bc` problems.
struct Tr {
    complex: bool,
    size: i64,
    bc: i64,
}

impl Tr {
    fn of<T: Elem>(bc: i64) -> Tr {
        Tr { complex: T::COMPLEX, size: size_of::<T>() as i64, bc }
    }

    /// rocsolver_lacgv_template.
    fn lacgv(&self, n: i64, sx: i64, incx: i64) {
        let _e = crate::logged!(rocsolver "lacgv", "n:" => n, "shiftX:" => sx, "incx:" => incx, "bc:" => self.bc);
        if n != 0 && self.complex {
            k("conj_in_place<T>");
        }
    }

    /// rocsolver_larfg_template (`beta`: the variant writing beta).
    fn larfg(&self, n: i64, sa: i64, sx: i64, incx: i64, beta: bool) {
        let _e = crate::logged!(rocsolver "larfg", "n:" => n, "shiftA:" => sa, "shiftX:" => sx, "incx:" => incx,
            "bc:" => self.bc);
        if n == 0 {
            return;
        }
        if n == 1 && !self.complex {
            k("reset_batch_info<T>");
            if beta {
                k("(set_diag<T>)");
            }
            return;
        }
        // larfg_run_small (wavefronts of 64)
        k(&format!("(larfg_kernel_small<{}, T>)", threads(n)));
    }

    /// rocsolver_larf_template.
    fn larf(&self, left: bool, m: i64, n: i64, sx: i64, incx: i64, sa: i64, lda: i64) {
        let _e = crate::logged!(rocsolver "larf", "side:" => side(left), "m:" => m, "n:" => n, "shiftX:" => sx,
            "incx:" => incx, "shiftA:" => sa, "lda:" => lda, "bc:" => self.bc);
        if n == 0 || m == 0 {
            return;
        }
        let small = |d: i64, l: &str| {
            k(&format!("(larf_{l}_kernel_small<{}, T>)", threads(d)));
        };
        if left && m <= LARF_SSKER_MAX_DIM && n <= LARF_SSKER_MIN_DIM {
            return small(m, "left");
        }
        if !left && m <= LARF_SSKER_MIN_DIM && n <= LARF_SSKER_MAX_DIM {
            return small(n, "right");
        }
        let lds = (if left { m } else { n } + 1024 / WARP) * self.size;
        if lds <= SHARED {
            if left && (n <= 1024 || m >= 2048) {
                return k("(larf_left_kernel<NB>)");
            }
            if !left && (m <= 1024 || n >= 2048) {
                return k("(larf_right_kernel<NB>)");
            }
        }
        let tr = if !left {
            b'N'
        } else if self.complex {
            b'C'
        } else {
            b'T'
        };
        self.gemv(tr, m, n, sa, lda, sx, incx, 0, 1);
        if left {
            self.ger(m, n, sx, incx, 0, 1, sa, lda);
        } else {
            self.ger(m, n, 0, 1, sx, incx, sa, lda);
        }
    }

    fn gemv(&self, tr: u8, m: i64, n: i64, sa: i64, lda: i64, sx: i64, incx: i64, sy: i64, incy: i64) {
        drop(crate::logged!(rocblas "gemv", "trans:" => Ch(tr), "m:" => m, "n:" => n, "shiftA:" => sa, "lda:" => lda,
            "shiftX:" => sx, "incx:" => incx, "shiftY:" => sy, "incy:" => incy, "bc:" => self.bc));
    }

    fn ger(&self, m: i64, n: i64, sx: i64, incx: i64, sy: i64, incy: i64, sa: i64, lda: i64) {
        drop(crate::logged!(rocblas "ger", "m:" => m, "n:" => n, "shiftX:" => sx, "incx:" => incx, "shiftY:" => sy,
            "incy:" => incy, "shiftA:" => sa, "lda:" => lda, "bc:" => self.bc));
    }

    fn scal(&self, n: i64, sx: i64, incx: i64) {
        drop(crate::logged!(rocblas "scal", "n:" => n, "shiftX:" => sx, "incx:" => incx, "bc:" => self.bc));
    }

    fn axpy(&self, n: i64, sx: i64, incx: i64, sy: i64, incy: i64) {
        drop(crate::logged!(rocblas "axpy", "n:" => n, "shiftX:" => sx, "incx:" => incx, "shiftY:" => sy,
            "incy:" => incy, "bc:" => self.bc));
    }

    fn symv(&self, upper: bool, n: i64, sa: i64, lda: i64, sx: i64, incx: i64, sy: i64, incy: i64) {
        drop(crate::logged!(rocblas if self.complex { "hemv" } else { "symv" }, "uplo:" => fill(upper), "n:" => n,
            "shiftA:" => sa, "lda:" => lda, "shiftX:" => sx, "incx:" => incx, "shiftY:" => sy, "incy:" => incy,
            "bc:" => self.bc));
    }

    fn syr2(&self, upper: bool, n: i64, sx: i64, incx: i64, sy: i64, incy: i64, sa: i64, lda: i64) {
        drop(crate::logged!(rocblas if self.complex { "her2" } else { "syr2" }, "uplo:" => fill(upper), "n:" => n,
            "shiftX:" => sx, "incx:" => incx, "shiftY:" => sy, "incy:" => incy, "shiftA:" => sa, "lda:" => lda,
            "bc:" => self.bc));
    }

    fn trmv(&self, tr: u8, m: i64, sa: i64, lda: i64, sx: i64, incx: i64) {
        drop(crate::logged!(rocblas "trmv", "trans:" => Ch(tr), "diag:" => Ch(b'N'), "m:" => m, "shiftA:" => sa,
            "lda:" => lda, "shiftX:" => sx, "incx:" => incx, "bc:" => self.bc));
    }

    fn trsv(&self, upper: bool, tr: u8, m: i64, sa: i64, lda: i64, sx: i64, incx: i64) {
        drop(crate::logged!(rocblas "trsv", "uplo:" => fill(upper), "trans:" => Ch(tr), "diag:" => Ch(b'N'),
            "m:" => m, "shiftA:" => sa, "lda:" => lda, "shiftx:" => sx, "incx:" => incx, "bc:" => self.bc));
    }
}

/// geqr2 (kind 0), gelq2 (1), geql2 (2) or gerq2 (3) of the m x n A at shift `sa`.
pub fn gexq2<T: Elem>(kind: i32, m: i64, n: i64, sa: i64, lda: i64, bc: i64) -> Scope {
    let name = ["geqr2", "gelq2", "geql2", "gerq2"][kind as usize];
    let e = crate::logged!(rocsolver name, "m:" => m, "n:" => n, "shiftA:" => sa, "lda:" => lda, "bc:" => bc);
    if m == 0 || n == 0 || bc == 0 || !crate::log::tracing() {
        return e;
    }
    let t = Tr::of::<T>(bc);
    let c = t.complex;
    let a = |i: i64, j: i64| sa + idx(i, j, lda);
    let dim = m.min(n);
    for j in 0..dim {
        match kind {
            0 => {
                let (mm, nn) = (m - j, n - j);
                if (256 / WARP + mm + nn + 1 + mm * nn) * t.size <= SHARED && nn == mm {
                    k("(geqr2_kernel_small<256, T>)");
                    break;
                }
                t.larfg(m - j, a(j, j), a((j + 1).min(m - 1), j), 1, true);
                if j < n - 1 {
                    if c {
                        t.lacgv(1, j, 1);
                    }
                    t.larf(true, m - j, n - j - 1, a(j, j), 1, a(j, j + 1), lda);
                    if c {
                        t.lacgv(1, j, 1);
                    }
                }
            }
            1 => {
                if c {
                    t.lacgv(n - j, a(j, j), lda);
                }
                t.larfg(n - j, a(j, j), a(j, (j + 1).min(n - 1)), lda, false);
                k("(set_diag<T, rocblas_int>)");
                if j < m - 1 {
                    t.larf(false, m - j - 1, n - j, a(j, j), lda, a(j + 1, j), lda);
                }
                k("(restore_diag<T, rocblas_int>)");
                if c {
                    t.lacgv(n - j, a(j, j), lda);
                }
            }
            2 => {
                t.larfg(m - j, a(m - j - 1, n - j - 1), a(0, n - j - 1), 1, false);
                k("(set_diag<T, rocblas_int>)");
                if c {
                    t.lacgv(1, dim - j - 1, 1);
                }
                t.larf(true, m - j, n - j - 1, a(0, n - j - 1), 1, sa, lda);
                k("(restore_diag<T, rocblas_int>)");
                if c {
                    t.lacgv(1, dim - j - 1, 1);
                }
            }
            _ => {
                if c {
                    t.lacgv(n - j, a(m - j - 1, 0), lda);
                }
                t.larfg(n - j, a(m - j - 1, n - j - 1), a(m - j - 1, 0), lda, false);
                k("(set_diag<T, rocblas_int>)");
                if j < m - 1 {
                    t.larf(false, m - j - 1, n - j, a(m - j - 1, 0), lda, sa, lda);
                }
                k("(restore_diag<T, rocblas_int>)");
                if c {
                    t.lacgv(n - j - 1, a(m - j - 1, 0), lda);
                }
            }
        }
    }
    if kind == 0 {
        k("(restore_diag<T, I>)");
    }
    e
}

/// org2r (kind 0), orgl2 (1) or org2l (2) of the m x n A at shift `sa`, k reflectors.
pub fn org2<T: Elem>(kind: i32, m: i64, n: i64, kk: i64, sa: i64, lda: i64, bc: i64) -> Scope {
    let name = ["org2r_ung2r", "orgl2_ungl2", "org2l_ung2l"][kind as usize];
    let e = crate::logged!(rocsolver name, "m:" => m, "n:" => n, "k:" => kk, "shiftA:" => sa, "lda:" => lda,
        "bc:" => bc);
    if m == 0 || n == 0 || bc == 0 || !crate::log::tracing() {
        return e;
    }
    let t = Tr::of::<T>(bc);
    let c = t.complex;
    let a = |i: i64, j: i64| sa + idx(i, j, lda);
    match kind {
        0 => {
            k("org2r_init_ident<T>");
            for j in (0..kk).rev() {
                if j < n - 1 {
                    t.larf(true, m - j, n - j - 1, a(j, j), 1, a(j, j + 1), lda);
                }
                k("subtract_tau<T>");
                if j < m - 1 {
                    t.scal(m - j - 1, a(j + 1, j), 1);
                }
            }
            if kk > 0 {
                k("restau<T>");
            }
        }
        1 => {
            k("orgl2_init_ident<T>");
            for j in (0..kk).rev() {
                if c {
                    t.lacgv(1, j, 1);
                    t.lacgv(n - j - 1, a(j, j + 1), lda);
                }
                if j < m - 1 {
                    t.larf(false, m - j - 1, n - j, a(j, j), lda, a(j + 1, j), lda);
                }
                k("subtract_tau<T>");
                if c {
                    t.lacgv(1, j, 1);
                }
                if j < n - 1 {
                    t.scal(n - j - 1, a(j, j + 1), lda);
                }
                if c {
                    t.lacgv(n - j - 1, a(j, j + 1), lda);
                }
            }
            k("restau<T>");
        }
        _ => {
            k("org2l_init_ident<T>");
            for j in 0..kk {
                let jj = n - kk + j;
                t.larf(true, m - n + jj + 1, jj, a(0, jj), 1, sa, lda);
                k("subtract_tau<T>");
                t.scal(m - n + jj, a(0, jj), 1);
            }
            k("restau<T>");
        }
    }
    e
}

/// orm2r (kind 0), orml2 (1) or orm2l (2): C (m x n, at shift `sc`) times op(Q) of k reflectors in A.
pub fn orm2<T: Elem>(
    kind: i32,
    left: bool,
    tr: u8,
    m: i64,
    n: i64,
    kk: i64,
    sa: i64,
    lda: i64,
    sc: i64,
    ldc: i64,
    bc: i64,
) -> Scope {
    let name = ["orm2r_unm2r", "orml2_unml2", "orm2l_unm2l"][kind as usize];
    let e = crate::logged!(rocsolver name, "side:" => side(left), "trans:" => Ch(tr), "m:" => m, "n:" => n,
        "k:" => kk, "shiftA:" => sa, "lda:" => lda, "shiftC:" => sc, "ldc:" => ldc, "bc:" => bc);
    if m == 0 || n == 0 || kk == 0 || bc == 0 || !crate::log::tracing() {
        return e;
    }
    let t = Tr::of::<T>(bc);
    let c = t.complex;
    let a = |i: i64, j: i64| sa + idx(i, j, lda);
    let transpose = tr != b'N';
    let nq = if left { m } else { n };
    // QR: forward (first reflector first) when left == transpose; LQ and QL the other way
    let forward = if kind == 0 { left == transpose } else { left != transpose };
    let (start, step) = if forward { (-1, 1) } else { (kk, -1) };
    let conj_tau = if kind == 1 { !transpose } else { transpose };
    if c && conj_tau {
        t.lacgv(kk, 0, 1);
    }
    for j in 1..=kk {
        let i = start + step * j;
        match kind {
            0 | 1 => {
                let (nrow, ncol, ic, jc) = if left { (m - i, n, i, 0) } else { (m, n - i, 0, i) };
                if kind == 1 && c && i < nq - 1 {
                    t.lacgv(nq - i - 1, a(i, i + 1), lda);
                }
                k("(set_diag<T, rocblas_int>)");
                let incv = if kind == 1 { lda } else { 1 };
                t.larf(left, nrow, ncol, a(i, i), incv, sc + idx(ic, jc, ldc), ldc);
                k("(restore_diag<T, rocblas_int>)");
                if kind == 1 && c && i < nq - 1 {
                    t.lacgv(nq - i - 1, a(i, i + 1), lda);
                }
            }
            _ => {
                let (nrow, ncol) = if left { (m - kk + i + 1, n) } else { (m, n - kk + i + 1) };
                k("(set_diag<T, rocblas_int>)");
                t.larf(left, nrow, ncol, a(0, i), 1, sc, ldc);
                k("(restore_diag<T, rocblas_int>)");
            }
        }
    }
    if c && conj_tau {
        t.lacgv(kk, 0, 1);
    }
    e
}

/// gebd2 of the m x n A at shift `sa`.
pub fn gebd2<T: Elem>(m: i64, n: i64, sa: i64, lda: i64, bc: i64) -> Scope {
    let e = crate::logged!(rocsolver "gebd2", "m:" => m, "n:" => n, "shiftA:" => sa, "lda:" => lda, "bc:" => bc);
    if m == 0 || n == 0 || bc == 0 || !crate::log::tracing() {
        return e;
    }
    let t = Tr::of::<T>(bc);
    let c = t.complex;
    let a = |i: i64, j: i64| sa + idx(i, j, lda);
    if m >= n {
        for j in 0..n {
            t.larfg(m - j, a(j, j), a((j + 1).min(m - 1), j), 1, false);
            k("(set_diag<T, rocblas_int>)");
            if j < n - 1 {
                if c {
                    t.lacgv(1, j, 1);
                }
                t.larf(true, m - j, n - j - 1, a(j, j), 1, a(j, j + 1), lda);
                if c {
                    t.lacgv(1, j, 1);
                }
            }
            k("(restore_diag<T, rocblas_int>)");
            if j < n - 1 {
                if c {
                    t.lacgv(n - j - 1, a(j, j + 1), lda);
                }
                t.larfg(n - j - 1, a(j, j + 1), a(j, (j + 2).min(n - 1)), lda, false);
                k("(set_diag<T, rocblas_int>)");
                t.larf(false, m - j - 1, n - j - 1, a(j, j + 1), lda, a(j + 1, j + 1), lda);
                if c {
                    t.lacgv(n - j - 1, a(j, j + 1), lda);
                }
                k("(restore_diag<T, rocblas_int>)");
            } else {
                k("reset_batch_info<T>");
            }
        }
    } else {
        for j in 0..m {
            if c {
                t.lacgv(n - j, a(j, j), lda);
            }
            t.larfg(n - j, a(j, j), a(j, (j + 1).min(n - 1)), lda, false);
            k("(set_diag<T, rocblas_int>)");
            if j < m - 1 {
                t.larf(false, m - j - 1, n - j, a(j, j), lda, a(j + 1, j), lda);
            }
            if c {
                t.lacgv(n - j, a(j, j), lda);
            }
            k("(restore_diag<T, rocblas_int>)");
            if j < m - 1 {
                t.larfg(m - j - 1, a(j + 1, j), a((j + 2).min(m - 1), j), 1, false);
                k("(set_diag<T, rocblas_int>)");
                if c {
                    t.lacgv(1, j, 1);
                }
                t.larf(true, m - j - 1, n - j - 1, a(j + 1, j), 1, a(j + 1, j + 1), lda);
                if c {
                    t.lacgv(1, j, 1);
                }
                k("(restore_diag<T, rocblas_int>)");
            } else {
                k("reset_batch_info<T>");
            }
        }
    }
    e
}

/// sytd2 / hetd2 of the n x n A at shift `sa`.
pub fn sytd2<T: Elem>(upper: bool, n: i64, sa: i64, lda: i64, bc: i64) -> Scope {
    let e = crate::logged!(rocsolver "sytd2_hetd2", "uplo:" => fill(upper), "n:" => n, "shiftA:" => sa,
        "lda:" => lda, "bc:" => bc);
    if n == 0 || bc == 0 || !crate::log::tracing() {
        return e;
    }
    let t = Tr::of::<T>(bc);
    let a = |i: i64, j: i64| sa + idx(i, j, lda);
    let fits = |nn: i64| (256 / WARP + 2 * nn + 1 + nn * nn) * t.size <= SHARED && nn <= TD2_SSKER_MAX_N;
    if !upper {
        for j in 0..n - 1 {
            if fits(n - j) {
                k("(sytd2_lower_kernel_small<256, T>)");
                break;
            }
            t.larfg(n - 1 - j, a(j + 1, j), a((j + 2).min(n - 1), j), 1, true);
            t.symv(false, n - 1 - j, a(j + 1, j + 1), lda, a(j + 1, j), 1, j, 1);
            k("(latrd_dot_scale_axpy<64, T>)");
            t.syr2(false, n - 1 - j, a(j + 1, j), 1, j, 1, a(j + 1, j + 1), lda);
            k("set_tau<T>");
        }
    } else {
        for j in (1..n).rev() {
            if fits(j + 1) {
                k("(sytd2_upper_kernel_small<256, T>)");
                break;
            }
            t.larfg(j, a(j - 1, j), a(0, j), 1, true);
            t.symv(true, j, sa, lda, a(0, j), 1, 0, 1);
            k("(latrd_dot_scale_axpy<64, T>)");
            t.syr2(true, j, a(0, j), 1, 0, 1, sa, lda);
            k("set_tau<T>");
        }
    }
    k("set_tridiag<T>");
    e
}

/// sygs2 / hegs2 (itype `it`) of the n x n A at shift `sa` with B at `sb`.
pub fn sygs2<T: Elem>(it: i32, upper: bool, n: i64, sa: i64, lda: i64, sb: i64, ldb: i64, bc: i64) -> Scope {
    let e = crate::logged!(rocsolver "sygs2_hegs2", "itype:" => it, "uplo:" => fill(upper), "n:" => n,
        "shiftA:" => sa, "lda:" => lda, "shiftB:" => sb, "ldb:" => ldb, "bc:" => bc);
    if n == 0 || bc == 0 || !crate::log::tracing() {
        return e;
    }
    let t = Tr::of::<T>(bc);
    let c = t.complex;
    let a = |i: i64, j: i64| sa + idx(i, j, lda);
    let b = |i: i64, j: i64| sb + idx(i, j, ldb);
    for kk in 0..n {
        let r = n - kk - 1;
        if it == 1 {
            k("sygs2_set_diag1");
            if kk >= n - 1 {
                continue;
            }
            if upper {
                t.scal(r, a(kk, kk + 1), lda);
                if c {
                    t.lacgv(r, a(kk, kk + 1), lda);
                    t.lacgv(r, b(kk, kk + 1), ldb);
                }
                t.axpy(r, b(kk, kk + 1), ldb, a(kk, kk + 1), lda);
                t.syr2(true, r, a(kk, kk + 1), lda, b(kk, kk + 1), ldb, a(kk + 1, kk + 1), lda);
                t.axpy(r, b(kk, kk + 1), ldb, a(kk, kk + 1), lda);
                if c {
                    t.lacgv(r, b(kk, kk + 1), ldb);
                }
                t.trsv(true, b'C', r, b(kk + 1, kk + 1), ldb, a(kk, kk + 1), lda);
                if c {
                    t.lacgv(r, a(kk, kk + 1), lda);
                }
            } else {
                t.scal(r, a(kk + 1, kk), 1);
                t.axpy(r, b(kk + 1, kk), 1, a(kk + 1, kk), 1);
                t.syr2(false, r, a(kk + 1, kk), 1, b(kk + 1, kk), 1, a(kk + 1, kk + 1), lda);
                t.axpy(r, b(kk + 1, kk), 1, a(kk + 1, kk), 1);
                t.trsv(false, b'N', r, b(kk + 1, kk + 1), ldb, a(kk + 1, kk), 1);
            }
        } else {
            k("sygs2_set_diag2");
            if upper {
                t.trmv(b'N', kk, sb, ldb, a(0, kk), 1);
                t.axpy(kk, b(0, kk), 1, a(0, kk), 1);
                t.syr2(true, kk, a(0, kk), 1, b(0, kk), 1, sa, lda);
                t.axpy(kk, b(0, kk), 1, a(0, kk), 1);
                t.scal(kk, a(0, kk), 1);
            } else {
                if c {
                    t.lacgv(kk, a(kk, 0), lda);
                }
                t.trmv(b'C', kk, sb, ldb, a(kk, 0), lda);
                if c {
                    t.lacgv(kk, b(kk, 0), ldb);
                }
                t.axpy(kk, b(kk, 0), ldb, a(kk, 0), lda);
                t.syr2(false, kk, a(kk, 0), lda, b(kk, 0), ldb, sa, lda);
                t.axpy(kk, b(kk, 0), ldb, a(kk, 0), lda);
                if c {
                    t.lacgv(kk, b(kk, 0), ldb);
                }
                t.scal(kk, a(kk, 0), lda);
                if c {
                    t.lacgv(kk, a(kk, 0), lda);
                }
            }
            k("sygs2_set_diag3");
        }
    }
    e
}

/// larft's triangular step (after its gemm and set_triangular / set_tau kernels): rocSOLVER's one-block kernel
/// up to 64 reflectors, else its gemv / trmv recurrence; then set_tau. `u1` and `u2` as larft's u1_n / u2_n, V at
/// shift `sv`, F at shift 0.
pub fn larft_tri<T: Elem>(
    fwd: bool,
    colwise: bool,
    n: i64,
    kk: i64,
    u1: i64,
    u2: i64,
    sv: i64,
    ldv: i64,
    ldf: i64,
    bc: i64,
) {
    if !crate::log::tracing() {
        return;
    }
    let t = Tr::of::<T>(bc);
    let c = t.complex;
    let v = |i: i64, j: i64| sv + idx(i, j, ldv);
    if kk <= LARFT_SWITCHSIZE && (kk + 1) * kk * t.size <= SHARED {
        k(if fwd { "larft_kernel_forward" } else { "larft_kernel_backward" });
    } else if fwd {
        for i in 1..kk {
            if colwise {
                t.gemv(b'C', u1 - 1 - i, i, v(i + 1, 0), ldv, v(i + 1, i), 1, idx(0, i, ldf), 1);
            } else {
                if c {
                    t.lacgv(n - i - 1, v(i, i + 1), ldv);
                }
                t.gemv(b'N', i, u1 - 1 - i, v(0, i + 1), ldv, v(i, i + 1), ldv, idx(0, i, ldf), 1);
                if c {
                    t.lacgv(n - i - 1, v(i, i + 1), ldv);
                }
            }
            t.trmv(b'N', i, 0, ldf, idx(0, i, ldf), 1);
        }
    } else {
        for i in (0..kk - 1).rev() {
            if colwise {
                t.gemv(b'C', u1 - kk + i, kk - i - 1, v(u2, i + 1), ldv, v(u2, i), 1, idx(i + 1, i, ldf), 1);
            } else {
                if c {
                    t.lacgv(n - kk + i, v(i, 0), ldv);
                }
                t.gemv(b'N', kk - i - 1, u1 - kk + i, v(i + 1, u2), ldv, v(i, u2), ldv, idx(i + 1, i, ldf), 1);
                if c {
                    t.lacgv(n - kk + i, v(i, 0), ldv);
                }
            }
            t.trmv(b'N', kk - i - 1, idx(i + 1, i + 1, ldf), ldf, idx(i + 1, i, ldf), 1);
        }
    }
    k("set_tau");
}
