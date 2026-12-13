//! rocBLAS 7.2.4's argument checks of the BLAS functions of `blas.rs`'s macros, up to their quick return for no
//! work, in rocBLAS's order: the enumerations (`rocblas_status_invalid_value`), then the sizes
//! (`rocblas_status_invalid_size`, before any null pointer is refused), then `rocblas_status_success` for no work
//! (the pointers then unchecked). These are the `rocblas_*_arg_check` functions of `library/src/blas{1,2,3}` and
//! `blas_ex` (and the checks inline in the level-1 `*_impl`s, which refuse no size: a negative `n` or
//! `batch_count` is no work); the null pointers rocBLAS checks after the quick return are `check::pointers`'s,
//! the zero results of empty reductions cuBLAS's. trsm and trtri are not here.

use crate::entry::Value;
use crate::handle::Handle;
use crate::query::{self, Args, Batch};
use zlocm_rocblas_sys::rocblas_status;
use zlocm_rocblas_sys::rocblas_status_::*;

const NONE: i64 = 111;
const TRANSPOSE: i64 = 112;
const CONJUGATE: i64 = 113;
const UPPER: i64 = 121;
const LOWER: i64 = 122;
const NON_UNIT: i64 = 131;
const UNIT: i64 = 132;
const LEFT: i64 = 141;
const RIGHT: i64 = 142;

fn op_ok(t: i64) -> bool {
    matches!(t, NONE | TRANSPOSE | CONJUGATE)
}

/// rocBLAS's checks of the call `name` (rocBLAS's argument values, enumerations unconverted) to their quick
/// return: `Err` with the status the function returns there, `Ok` to go on. In a device memory size query, the
/// quick return of trmv, tpmv, trsv and tbmv is `rocblas_status_size_unchanged`
/// (`RETURN_ZERO_DEVICE_MEMORY_SIZE_IF_QUERIED`), as their checks precede their report (`query::report`).
pub fn check(h: &Handle, name: &str, args: &[(&str, Value)]) -> Result<(), rocblas_status> {
    let Some(c) = query::parse(name) else { return Ok(()) };
    let a = Args(args);
    let get = |names: &[&str]| a.int(names).unwrap_or(0);
    let (m, n, k, bc) = (get(&["m"]), get(&["n"]), get(&["k"]), a.batch_count());
    let (lda, ldb, ldc) = (get(&["lda"]), get(&["ldb"]), get(&["ldc"]));
    let (incx, incy) = (get(&["incx"]), get(&["incy"]));
    let uplo = || get(&["uplo"]);
    let trans = || get(&["trans", "transA", "transa"]);
    let diag = || get(&["diag"]);
    let side = || get(&["side"]);
    let fill_ok = || matches!(uplo(), UPPER | LOWER);
    let complex = matches!(c.t, b'c' | b'z');
    let null = |p: &str| a.ptr(p).is_some_and(|p| p.is_null());
    let fail = |s| Err(s);
    // The status of a quick return for no work.
    let empty = |no_work: bool, query_zero: bool| {
        if !no_work {
            Ok(())
        } else if query_zero && h.query {
            Err(rocblas_status_size_unchanged)
        } else {
            Err(rocblas_status_success)
        }
    };
    match c.family {
        // Level 1 (blas1/rocblas_*_impl, rocblas_asum_nrm2_arg_check, rocblas_iamax_iamin_arg_check and the _ex
        // templates): a null result is refused first; no work is success.
        "asum" | "nrm2" | "amax" | "amin" => {
            if null("result") || null("results") {
                return fail(rocblas_status_invalid_pointer);
            }
            empty(bc < 0, false)
        }
        "dot" if c.batch != Batch::One => {
            if bc <= 0 {
                return fail(rocblas_status_success);
            }
            if n <= 0 && null("result") {
                return fail(rocblas_status_invalid_pointer);
            }
            Ok(())
        }
        "dot" => {
            if n <= 0 && null("result") {
                return fail(rocblas_status_invalid_pointer);
            }
            Ok(())
        }
        "axpy" | "copy" | "swap" | "rot" | "scal" | "rotg" | "rotmg" => empty(bc < 0, false),
        // Level 2 (blas2/rocblas_*.hpp).
        "gemv" | "gbmv" => {
            if !op_ok(trans()) {
                return fail(rocblas_status_invalid_value);
            }
            let bad = if c.family == "gemv" {
                m < 0 || n < 0 || lda < m || lda < 1 || incx == 0 || incy == 0 || bc < 0
            } else {
                let (kl, ku) = (get(&["kl"]), get(&["ku"]));
                m < 0 || n < 0 || lda < ku + kl + 1 || incx == 0 || incy == 0 || kl < 0 || ku < 0 || bc < 0
            };
            if bad {
                return fail(rocblas_status_invalid_size);
            }
            empty(m == 0 || n == 0 || bc == 0, false)
        }
        "ger" | "geru" | "gerc" => {
            if m < 0 || n < 0 || incx == 0 || incy == 0 || lda < m || lda < 1 || bc < 0 {
                return fail(rocblas_status_invalid_size);
            }
            empty(m == 0 || n == 0 || bc == 0, false)
        }
        "hemv" | "symv" | "hbmv" | "sbmv" | "hpmv" | "spmv" | "her" | "syr" | "her2" | "syr2" | "hpr" | "spr"
        | "hpr2" | "spr2" => {
            if !fill_ok() {
                return fail(rocblas_status_invalid_value);
            }
            let bad = n < 0
                || incx == 0
                || bc < 0
                || match c.family {
                    "hemv" | "symv" => lda < n || lda < 1 || incy == 0,
                    "hbmv" => k < 0 || lda <= k || incy == 0,
                    "sbmv" => k < 0 || lda < k + 1 || lda < 1 || incy == 0,
                    "her" | "syr" => lda < 1 || lda < n,
                    "her2" | "syr2" => lda < 1 || lda < n || incy == 0,
                    "hpmv" | "spmv" | "hpr2" | "spr2" => incy == 0,
                    _ => false,
                };
            if bad {
                return fail(rocblas_status_invalid_size);
            }
            empty(n == 0 || bc == 0, false)
        }
        "trmv" | "trsv" | "tpmv" | "tpsv" | "tbmv" | "tbsv" => {
            if !fill_ok() || !op_ok(trans()) || !matches!(diag(), UNIT | NON_UNIT) {
                return fail(rocblas_status_invalid_value);
            }
            let bad = n < 0
                || incx == 0
                || bc < 0
                || match c.family {
                    "trmv" | "trsv" => lda < n || lda < 1,
                    "tbmv" | "tbsv" => k < 0 || lda < k + 1,
                    _ => false,
                };
            if bad {
                return fail(rocblas_status_invalid_size);
            }
            empty(n == 0 || bc == 0, matches!(c.family, "trmv" | "trsv" | "tpmv" | "tbmv"))
        }
        // Level 3 (blas3/rocblas_*.hpp, blas_ex/rocblas_gemmt.hpp).
        "gemm" | "gemmt" => {
            let (ta, tb) = (get(&["transA", "trans_a"]), get(&["transB", "trans_b"]));
            if !op_ok(ta) || !op_ok(tb) || (c.family == "gemmt" && !fill_ok()) {
                return fail(rocblas_status_invalid_value);
            }
            let m = if c.family == "gemmt" { n } else { m };
            if m < 0 || n < 0 || k < 0 || bc < 0 {
                return fail(rocblas_status_invalid_size);
            }
            let rows_a = if ta == NONE { m } else { k };
            let rows_b = if tb == NONE { k } else { n };
            if rows_a > lda || rows_b > ldb || m > ldc {
                return fail(rocblas_status_invalid_size);
            }
            empty(m == 0 || n == 0 || bc == 0, false)
        }
        "symm" | "hemm" | "trmm" => {
            if !matches!(side(), LEFT | RIGHT) || !fill_ok() {
                return fail(rocblas_status_invalid_value);
            }
            if c.family == "trmm" && (!op_ok(trans()) || !matches!(diag(), UNIT | NON_UNIT)) {
                return fail(rocblas_status_invalid_value);
            }
            let left = side() == LEFT;
            if bc < 0 || m < 0 || n < 0 || ldc < m || ldb < m || (left && lda < m) || (!left && lda < n) {
                return fail(rocblas_status_invalid_size);
            }
            empty(m == 0 || n == 0 || bc == 0, false)
        }
        "syrk" | "herk" | "syr2k" | "her2k" | "syrkx" | "herkx" => {
            if !fill_ok() {
                return fail(rocblas_status_invalid_value);
            }
            let t = trans();
            // herk, her2k, herkx: N or C; complex syrk, syr2k, syrkx: N or T; real ones: N, T or C.
            let ok = if c.family.starts_with('h') {
                matches!(t, NONE | CONJUGATE)
            } else if complex {
                matches!(t, NONE | TRANSPOSE)
            } else {
                op_ok(t)
            };
            if !ok {
                return fail(rocblas_status_invalid_value);
            }
            let rows = if t == NONE { n } else { k };
            let two = !matches!(c.family, "syrk" | "herk");
            if n < 0 || k < 0 || bc < 0 || ldc < n || lda < rows || (two && ldb < rows) {
                return fail(rocblas_status_invalid_size);
            }
            empty(n == 0 || bc == 0, false)
        }
        "dgmm" => {
            if !matches!(side(), LEFT | RIGHT) {
                return fail(rocblas_status_invalid_value);
            }
            if m < 0 || n < 0 || ldc < m || lda < m || bc < 0 {
                return fail(rocblas_status_invalid_size);
            }
            empty(m == 0 || n == 0 || bc == 0, false)
        }
        "geam" => {
            let (ta, tb) = (get(&["transA"]), get(&["transB"]));
            if !op_ok(ta) || !op_ok(tb) {
                return fail(rocblas_status_invalid_value);
            }
            let rows = |t| if t == NONE { m } else { n };
            if bc < 0 || m < 0 || n < 0 || ldc < m || lda < rows(ta) || ldb < rows(tb) {
                return fail(rocblas_status_invalid_size);
            }
            let (pa, pb, pc) = (a.ptr("A"), a.ptr("B"), a.ptr("C"));
            if (pc == pa && (lda != ldc || ta != NONE)) || (pc == pb && (ldb != ldc || tb != NONE)) {
                return fail(rocblas_status_invalid_size);
            }
            empty(m == 0 || n == 0 || bc == 0, false)
        }
        _ => Ok(()),
    }
}
