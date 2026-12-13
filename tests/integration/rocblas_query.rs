//! zlocm's rocBLAS in a device memory size query and its argument checks' order, against rocBLAS 7.2.4's formulas
//! computed here: the reductions' workspace (asum, nrm2, iamax, dot, their batched, strided, `_64` and batched `_ex`
//! forms, the 64-bit API's chunking included), gemv's skinny-matrix workspace, hemv's and symv's, trmv's, tpmv's,
//! tbmv's and trsv's after their argument checks, and nothing for the others (tpsv_strided_batched before its
//! checks); outside a query, an invalid size is refused before a null pointer. Nothing runs on the device (the
//! pointers are never read), but each test needs a CUDA device and cuBLAS for its handle.
#![allow(non_upper_case_globals)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/require.rs"]
mod require;

use std::ptr::{dangling, dangling_mut, null, null_mut};
use std::sync::Mutex;
use zlocm_rocblas::*;
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::{rocblas_double_complex as Z, rocblas_float_complex as C, rocblas_handle, rocblas_status};

const N: u32 = 111;
const T: u32 = 112;
const UPPER: u32 = 121;
const NON_UNIT: u32 = 131;

static SERIAL: Mutex<()> = Mutex::new(());

/// The lock serializing the tests and a new handle, or `None` without a device.
fn setup() -> Option<(std::sync::MutexGuard<'static, ()>, rocblas_handle)> {
    let lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !cuda::context() {
        return None;
    }
    let mut h = null_mut();
    match unsafe { rocblas_create_handle(&mut h) } {
        rocblas_status_success => Some((lock, h)),
        s => require::missing(&format!("cuBLAS (status {s})"), require::TOOLKIT),
    }
}

/// The status of `f` in a size query of its own, and the size the query reports.
fn query(h: rocblas_handle, f: impl FnOnce() -> rocblas_status) -> (rocblas_status, usize) {
    assert_eq!(unsafe { rocblas_start_device_memory_size_query(h) }, rocblas_status_success);
    let s = f();
    let mut size = usize::MAX;
    assert_eq!(unsafe { rocblas_stop_device_memory_size_query(h, &mut size) }, rocblas_status_success);
    (s, size)
}

/// Asserts that `f` reports `bytes` (rocBLAS rounds to 64) in a size query, `size_unchanged` for none.
#[track_caller]
fn reports(h: rocblas_handle, bytes: usize, f: impl FnOnce() -> rocblas_status) {
    let (s, size) = query(h, f);
    let want = bytes.div_ceil(64) * 64;
    assert_eq!(size, want, "reported size");
    let status = if want > 0 { rocblas_status_size_increased } else { rocblas_status_size_unchanged };
    assert_eq!(s, status, "status");
}

const I32_MAX: i64 = i32::MAX as i64;
/// `c_i64_grid_X_chunk` and `c_i64_grid_YZ_chunk` (rocBLAS's int64_helpers.hpp).
const X_CHUNK: i64 = 1 << 28;
const YZ_CHUNK: i64 = 0xfff0;

/// `rocblas_reduction_workspace_size<API_INT, NB, To>(n, incx, incy, batch_count)` (blas1/rocblas_reduction.hpp).
fn reduction(api64: bool, nb: i64, to: i64, n: i64, incx: i64, incy: i64, bc: i64) -> usize {
    let (n, bc) = (n.max(1), bc.max(1));
    let blocks = |n: i64| (n - 1) / nb + 1;
    let small = incx.abs() <= I32_MAX && incy.abs() <= I32_MAX && n <= I32_MAX && bc < YZ_CHUNK;
    let bytes = if !api64 || small {
        to * (blocks(n) + 1) * bc
    } else {
        // Multi-pass: blocks of a chunk of n, and a partial result per chunk.
        let passes = (n - 1) / X_CHUNK + 1;
        let batches = bc.min(YZ_CHUNK);
        to * ((blocks(n.min(X_CHUNK)) + 1) * batches + passes * batches)
    };
    bytes as usize
}

/// `rocblas_single_pass_reduction_workspace_size<API_INT, 1024, index_val_t>(n, batch_count)` of iamax over values
/// of `value` bytes: `{int32 or int64 index; value}`, padded.
fn iamax(api64: bool, value: i64, n: i64, bc: i64) -> usize {
    let (n, bc) = (n.max(1), bc.max(1));
    let index = if api64 { 8 } else { 4 };
    let align = index.max(value);
    let to = (index + value + align - 1) / align * align;
    let (n, bc) = if api64 { (n.min(X_CHUNK), bc.min(YZ_CHUNK)) } else { (n, bc) };
    (to * ((n - 1) / 1024 + 2) * bc) as usize
}

/// `rocblas_internal_gemv_kernel_workspace_size<To>` (blas2/rocblas_gemv_kernels.cpp): transposed skinny matrices
/// (n below the type's crossover, m at least 2048 n) take a partial column sum per 1024 rows.
fn gemv(to: i64, crossover: i64, trans: u32, m: i64, n: i64, bc: i64) -> usize {
    if m <= 0 || n <= 0 || bc <= 0 || trans == N || n >= crossover || m < 2048 * n {
        return 0;
    }
    (to * ((m - 1) / 1024 + 1) * n * bc) as usize
}

#[test]
fn reductions_report_rocblas_workspace() {
    let Some((_l, h)) = setup() else { return };
    let (xs, xc, xz) = (dangling::<f32>(), dangling::<C>(), dangling::<Z>());
    let (rs, rd) = (dangling_mut::<f32>(), dangling_mut::<f64>());
    // asum and nrm2: NB 512, the real type.
    reports(h, reduction(false, 512, 4, 1000, 1, 1, 1), || unsafe { rocblas_sasum(h, 1000, xs, 1, rs) });
    reports(h, reduction(false, 512, 4, 70000, 3, 3, 1), || unsafe { rocblas_scnrm2(h, 70000, xc, 3, rs) });
    let arr = dangling::<*const Z>();
    reports(h, reduction(false, 512, 8, 5000, 1, 1, 3), || unsafe { rocblas_dzasum_batched(h, 5000, arr, 1, 3, rd) });
    reports(h, reduction(true, 512, 8, 5000, 2, 2, 9), || unsafe {
        rocblas_dznrm2_strided_batched_64(h, 5000, xz, 2, 10000, 9, rd)
    });
    // The 64-bit API chunks past int32 sizes or 65520 batches.
    let big = 3_000_000_000i64;
    reports(h, reduction(true, 512, 4, big, 1, 1, 1), || unsafe { rocblas_sasum_64(h, big, xs, 1, rs) });
    reports(h, reduction(true, 512, 8, 600, 1, 1, 70000), || unsafe {
        rocblas_dzasum_strided_batched_64(h, 600, xz, 1, 600, 70000, rd)
    });
    // No work: nothing reported.
    reports(h, 0, || unsafe { rocblas_sasum(h, 0, xs, 1, rs) });
    reports(h, 0, || unsafe { rocblas_snrm2(h, 10, xs, -1, rs) });
    reports(h, 0, || unsafe { rocblas_dznrm2_strided_batched(h, 10, xz, 1, 10, 0, rd) });
    // iamax and iamin: NB 1024, an index and a value.
    let ri = dangling_mut::<i32>();
    let ri64 = dangling_mut::<i64>();
    reports(h, iamax(false, 4, 5000, 1), || unsafe { rocblas_isamax(h, 5000, xs, 1, ri) });
    reports(h, iamax(false, 8, 5000, 4), || unsafe { rocblas_izamin_strided_batched(h, 5000, xz, 1, 5000, 4, ri) });
    reports(h, iamax(true, 8, 1 << 30, 1), || unsafe { rocblas_izamax_64(h, 1 << 30, xz, 1, ri64) });
    reports(h, iamax(true, 4, 100, 2), || unsafe { rocblas_icamin_batched_64(h, 100, dangling(), 1, 2, ri64) });
    reports(h, 0, || unsafe { rocblas_isamax(h, 5000, xs, 0, ri) });
}

#[test]
fn dots_report_rocblas_workspace() {
    let Some((_l, h)) = setup() else { return };
    let (xs, xz) = (dangling::<f32>(), dangling::<Z>());
    // NB 512 times rocblas_dot_WIN<T>() (8 for 2-byte, 4 for 4-byte, 2 for wider elements), To the result type.
    reports(h, reduction(false, 2048, 4, 10000, 1, 1, 1), || unsafe {
        rocblas_sdot(h, 10000, xs, 1, xs, 1, dangling_mut())
    });
    reports(h, reduction(false, 1024, 16, 100000, 1, 2, 7), || unsafe {
        rocblas_zdotc_strided_batched(h, 100000, xz, 1, 100000, xz, 2, 200000, 7, dangling_mut())
    });
    reports(h, reduction(true, 1024, 8, 3000, 1, 1, 2), || unsafe {
        rocblas_cdotu_batched_64(h, 3000, dangling(), 1, dangling(), 1, 2, dangling_mut())
    });
    // hdot: half results; bfdot: float ones.
    reports(h, reduction(false, 4096, 2, 9000, 1, 1, 3), || unsafe {
        rocblas_hdot_batched(h, 9000, dangling(), 1, dangling(), 1, 3, dangling_mut())
    });
    reports(h, reduction(false, 4096, 4, 9000, 1, 1, 2), || unsafe {
        rocblas_bfdot_strided_batched(h, 9000, dangling(), 1, 9000, dangling(), 1, 9000, 2, dangling_mut())
    });
    // dot (unbatched) reports for any increment; nothing for no work.
    reports(h, reduction(false, 2048, 4, 100, 0, 0, 1), || unsafe {
        rocblas_sdot(h, 100, xs, 0, xs, 0, dangling_mut())
    });
    reports(h, 0, || unsafe { rocblas_sdot(h, 0, xs, 1, xs, 1, dangling_mut()) });
    reports(h, 0, || unsafe { rocblas_sdot_batched(h, 10, dangling(), 1, dangling(), 1, 0, dangling_mut()) });
    // The batched _ex forms: NB 512, To the execution type.
    let (f32r, f64r, f64c) = (rocblas_datatype_f32_r, rocblas_datatype_f64_r, rocblas_datatype_f64_c);
    reports(h, reduction(false, 512, 8, 5000, 1, 1, 3), || unsafe {
        rocblas_dot_batched_ex(h, 5000, dangling(), f32r, 1, dangling(), f32r, 1, 3, dangling_mut(), f32r, f64r)
    });
    reports(h, reduction(true, 512, 16, 5000, 1, 1, 70000), || unsafe {
        rocblas_dotc_strided_batched_ex_64(
            h,
            5000,
            dangling(),
            f64c,
            1,
            5000,
            dangling(),
            f64c,
            1,
            5000,
            70000,
            dangling_mut(),
            f64c,
            f64c,
        )
    });
    reports(h, reduction(false, 512, 4, 777, 1, 1, 5), || unsafe {
        rocblas_nrm2_strided_batched_ex(h, 777, dangling(), f32r, 1, 777, 5, dangling_mut(), f32r, f32r)
    });
    reports(h, 0, || unsafe { rocblas_nrm2_batched_ex(h, 777, dangling(), f32r, -1, 5, dangling_mut(), f32r, f32r) });
}

#[test]
fn level2_report_rocblas_workspace() {
    let Some((_l, h)) = setup() else { return };
    let (one_s, one_d) = (&1f32 as *const f32, &1f64 as *const f64);
    let (a, x, y) = (dangling::<f32>(), dangling::<f32>(), dangling_mut::<f32>());
    // gemv: transposed skinny matrices only, always reported (size_unchanged for none).
    let m = 1 << 20;
    reports(h, gemv(4, 256, T, m, 4, 1), || unsafe {
        rocblas_sgemv(h, T, m as i32, 4, one_s, a, m as i32, x, 1, one_s, y, 1)
    });
    reports(h, 0, || unsafe { rocblas_sgemv(h, N, m as i32, 4, one_s, a, m as i32, x, 1, one_s, y, 1) });
    reports(h, gemv(16, 16, T, 100000, 8, 3), || unsafe {
        rocblas_zgemv_strided_batched(
            h,
            T,
            100000,
            8,
            dangling(),
            dangling(),
            100000,
            0,
            dangling(),
            1,
            0,
            dangling(),
            dangling_mut(),
            1,
            0,
            3,
        )
    });
    // The mixed forms take float's workspace; the 64-bit one a complex double more past int32 sizes.
    reports(h, gemv(4, 256, T, 60000, 2, 2), || unsafe {
        rocblas_hshgemv_batched(h, T, 60000, 2, one_s, dangling(), 60000, dangling(), 1, one_s, dangling(), 1, 2)
    });
    let big = 3_000_000_000i64;
    reports(h, gemv(8, 128, T, I32_MAX, 1, 1) + 16, || unsafe {
        rocblas_dgemv_64(h, T, big, 1, one_d, dangling(), big, dangling(), 1, one_d, dangling_mut(), 1)
    });
    // gemv reports before its argument checks: an invalid size is reported like any.
    reports(h, 0, || unsafe { rocblas_sgemv(h, N, -1, 4, one_s, a, 1, x, 1, one_s, y, 1) });

    // hemv and symv: a partial sum per 64 rows and column, after their argument checks.
    let hemv = |t: usize, n: usize, bc: usize| t * ((n - 1) / 64 + 1) * n * bc;
    reports(h, hemv(8, 100, 1), || unsafe {
        rocblas_chemv(h, UPPER, 100, dangling(), dangling(), 100, dangling(), 1, dangling(), dangling_mut(), 1)
    });
    reports(h, hemv(8, 300, 5), || unsafe {
        rocblas_dsymv_strided_batched(h, UPPER, 300, one_d, null(), 300, 0, null(), 1, 0, one_d, null_mut(), 1, 0, 5)
    });
    let (s, size) = query(h, || unsafe { rocblas_ssymv(h, UPPER, 0, one_s, a, 1, x, 1, one_s, y, 1) });
    assert_eq!((s, size), (rocblas_status_success, 0), "symv of no work");
    let (s, _) = query(h, || unsafe { rocblas_ssymv(h, UPPER, 10, one_s, a, 9, x, 1, one_s, y, 1) });
    assert_eq!(s, rocblas_status_invalid_size, "symv's lda");
    let (s, _) = query(h, || unsafe { rocblas_ssymv(h, 7, 10, one_s, a, 10, x, 1, one_s, y, 1) });
    assert_eq!(s, rocblas_status_invalid_value, "symv's uplo");

    // trmv, tpmv: a copy of x; trsv: an int per batch; all before the pointer checks.
    reports(h, 8 * 100 * 3, || unsafe {
        rocblas_dtrmv_strided_batched(h, UPPER, N, NON_UNIT, 100, null(), 100, 0, null_mut(), 1, 100, 3)
    });
    reports(h, 16 * 50, || unsafe { rocblas_ztpmv(h, UPPER, T, NON_UNIT, 50, null(), null_mut(), 1) });
    reports(h, 4 * 6, || unsafe { rocblas_strsv_batched(h, UPPER, N, NON_UNIT, 10, null(), 10, null(), 1, 6) });
    reports(h, 0, || unsafe { rocblas_dtrmv(h, UPPER, N, NON_UNIT, 0, null(), 1, null_mut(), 1) });
    let (s, _) = query(h, || unsafe { rocblas_dtrmv(h, UPPER, N, NON_UNIT, 10, null(), 5, null_mut(), 1) });
    assert_eq!(s, rocblas_status_invalid_size, "trmv's lda");
    // tbmv: a copy of x (and of the batches' pointers), after the check of A and x.
    reports(h, 8 * 40 * 3 + 64, || unsafe {
        rocblas_dtbmv_batched(h, UPPER, N, NON_UNIT, 40, 2, dangling(), 3, dangling(), 1, 3)
    });
    let (s, _) = query(h, || unsafe { rocblas_dtbmv(h, UPPER, N, NON_UNIT, 40, 2, null(), 3, null_mut(), 1) });
    assert_eq!(s, rocblas_status_invalid_pointer, "tbmv's A");
    // tpsv_strided_batched answers as tpsv and tpsv_batched, before its checks: nothing runs, nothing is refused.
    reports(h, 0, || unsafe {
        rocblas_dtpsv_strided_batched(h, UPPER, N, NON_UNIT, 0, null(), 0, null_mut(), 1, 0, 1)
    });
    reports(h, 0, || unsafe {
        rocblas_dtpsv_strided_batched(h, UPPER, N, NON_UNIT, -1, null(), 0, null_mut(), 1, 0, 1)
    });
    reports(h, 0, || unsafe {
        rocblas_stpsv_strided_batched_64(h, UPPER, N, NON_UNIT, 10, null(), 55, null_mut(), 1, 10, 2)
    });
    reports(h, 0, || unsafe { rocblas_dtpsv_batched(h, UPPER, N, NON_UNIT, 10, null(), null(), 1, 2) });
}

#[test]
fn others_report_nothing_before_their_checks() {
    let Some((_l, h)) = setup() else { return };
    let one = &1f64 as *const f64;
    // RETURN_ZERO_DEVICE_MEMORY_SIZE_IF_QUERIED first: invalid enumerations and sizes are not checked.
    reports(h, 0, || unsafe { rocblas_dgemm(h, 7, N, -1, 4, 4, one, null(), 1, null(), 1, one, null_mut(), 1) });
    reports(h, 0, || unsafe { rocblas_daxpy(h, 1000, one, dangling(), 1, dangling_mut(), 1) });
    reports(h, 0, || unsafe { rocblas_dger(h, 100, 100, one, null(), 1, null(), 1, null_mut(), 100) });
    // syrk and herk take their GEMM-only algorithm (and its workspace) on gfx942 and gfx90a only.
    reports(h, 0, || unsafe {
        rocblas_dsyrk(h, UPPER, N, 1000, 1000, one, dangling(), 1000, one, dangling_mut(), 1000)
    });
    reports(h, 0, || unsafe {
        rocblas_zherk_batched(h, UPPER, N, 1000, 1000, one, dangling(), 1000, one, dangling(), 1000, 2)
    });
}

#[test]
fn sizes_are_checked_before_pointers() {
    let Some((_l, h)) = setup() else { return };
    let one = &1f64 as *const f64;
    let size = rocblas_status_invalid_size;
    let s = unsafe { rocblas_dgemm(h, N, N, -1, 4, 4, null(), null(), 1, null(), 4, null(), null_mut(), 1) };
    assert_eq!(s, size, "gemm m");
    let s = unsafe { rocblas_dgemm(h, T, N, 4, 4, 4, null(), null(), 3, null(), 4, null(), null_mut(), 4) };
    assert_eq!(s, size, "gemm lda");
    let s = unsafe { rocblas_dgemv(h, N, 4, 4, null(), null(), 4, null(), 0, null(), null_mut(), 1) };
    assert_eq!(s, size, "gemv incx");
    let s = unsafe { rocblas_dger_strided_batched(h, 4, 4, null(), null(), 1, 0, null(), 1, 0, null_mut(), 4, 0, -1) };
    assert_eq!(s, size, "ger batch_count");
    let s = unsafe { rocblas_dtrsv(h, UPPER, N, NON_UNIT, 4, null(), 3, null_mut(), 1) };
    assert_eq!(s, size, "trsv lda");
    let s = unsafe { rocblas_dtbmv(h, UPPER, N, NON_UNIT, 4, 3, null(), 3, null_mut(), 1) };
    assert_eq!(s, size, "tbmv lda < k + 1");
    let s = unsafe { rocblas_dsyrk(h, UPPER, T, 4, 5, null(), null(), 4, null(), null_mut(), 4) };
    assert_eq!(s, size, "syrk lda < k");
    let s = unsafe { rocblas_dsyr2k(h, UPPER, N, 4, 5, null(), null(), 4, null(), 3, null(), null_mut(), 4) };
    assert_eq!(s, size, "syr2k ldb");
    let s = unsafe { rocblas_dgeam(h, N, N, 4, 4, null(), null(), 4, null(), null(), 4, null_mut(), 3) };
    assert_eq!(s, size, "geam ldc");
    let s = unsafe { rocblas_ddgmm(h, 141, 4, 4, null(), 3, null(), 1, null_mut(), 4) };
    assert_eq!(s, size, "dgmm lda");
    let s = unsafe { rocblas_dsbmv(h, UPPER, 4, 2, null(), null(), 2, null(), 1, null(), null_mut(), 1) };
    assert_eq!(s, size, "sbmv lda");
    let s = unsafe { rocblas_dtrmm(h, 141, UPPER, N, NON_UNIT, 4, 4, null(), null(), 3, null(), 4, null_mut(), 4) };
    assert_eq!(s, size, "trmm lda");
    // geam in place needs C's leading dimension and no transpose.
    let c = dangling_mut::<f64>();
    let s = unsafe { rocblas_dgeam(h, T, N, 4, 4, one, c.cast_const(), 4, one, dangling(), 4, c, 4) };
    assert_eq!(s, size, "geam C == A transposed");
    // Invalid enumerations of the families cuBLAS accepts them for.
    let s = unsafe { rocblas_zherk(h, UPPER, T, 4, 4, null(), null(), 4, null(), null_mut(), 4) };
    assert_eq!(s, rocblas_status_invalid_value, "herk transposed");
    let s = unsafe { rocblas_zsyrk(h, UPPER, 113, 4, 4, null(), null(), 4, null(), null_mut(), 4) };
    assert_eq!(s, rocblas_status_invalid_value, "complex syrk conjugated");
    // No work is success before the pointers.
    let s = unsafe { rocblas_dgemv(h, N, 0, 4, null(), null(), 1, null(), 1, null(), null_mut(), 1) };
    assert_eq!(s, rocblas_status_success, "gemv of no rows");
    // Level 1 refuses no size: a negative batch_count is no work.
    let s = unsafe { rocblas_daxpy_batched(h, 4, null(), null(), 1, null(), 1, -1) };
    assert_eq!(s, rocblas_status_success, "axpy_batched");
    let s = unsafe { rocblas_dscal_strided_batched(h, 4, null(), null_mut(), 1, 4, -2) };
    assert_eq!(s, rocblas_status_success, "scal_strided_batched");
    // ... but a reduction's null result is refused first.
    let s = unsafe { rocblas_dasum_batched(h, 4, null(), 1, -1, null_mut()) };
    assert_eq!(s, rocblas_status_invalid_pointer, "asum_batched result");
    let s = unsafe { rocblas_ddot(h, 0, null(), 1, null(), 1, null_mut()) };
    assert_eq!(s, rocblas_status_invalid_pointer, "dot result");
    let s = unsafe { rocblas_ddot_batched(h, 4, null(), 1, null(), 1, -1, null_mut()) };
    assert_eq!(s, rocblas_status_success, "dot_batched: no batches before the result");
}
