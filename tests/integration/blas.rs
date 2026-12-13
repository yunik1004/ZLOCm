//! zlocm's hipBLAS on zlocm's rocBLAS and rocSOLVER (linked in, found in the global scope), on this machine's
//! GPU, against results computed on the CPU. Each test fails when there is no CUDA device or no cuBLAS.

// hipBLAS finds rocBLAS's and rocSOLVER's functions in the process.
extern crate zlocm_rocsolver;
#[path = "common/rocblas_zlocm.rs"]
mod rocblas;

#[path = "common/require.rs"]
mod require;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_blas::hipblas::*;
use zlocm_blas_sys::hipDataType::*;
use zlocm_blas_sys::hipblasComputeType_t::*;
use zlocm_blas_sys::hipblasDiagType_t::*;
use zlocm_blas_sys::hipblasFillMode_t::*;
use zlocm_blas_sys::hipblasGemmAlgo_t::*;
use zlocm_blas_sys::hipblasOperation_t::*;
use zlocm_blas_sys::hipblasSideMode_t::*;
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_blas_sys::{hipDoubleComplex, hipblasHandle_t};

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/num.rs"]
mod num;

use cuda::*;
use num::*;

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, HIPBLAS_STATUS_SUCCESS, "{}", stringify!($e))
    };
}

/// A hipBLAS handle with the device's primary context current, or `None` (and the reason printed) without a device
/// or cuBLAS.
fn setup() -> Option<hipblasHandle_t> {
    if !context() {
        return None;
    }
    let mut h = null_mut();
    match unsafe { hipblasCreate(&mut h) } {
        HIPBLAS_STATUS_SUCCESS => Some(h),
        s => {
            require::missing(&format!("cuBLAS (status {s})"), require::TOOLKIT);
        }
    }
}

#[test]
fn dgemm_and_zgemm_match_the_cpu() {
    let Some(h) = setup() else { return };
    // Column-major C (m x n) = alpha * A^T B, A k x m.
    let (m, n, k) = (31usize, 17usize, 23usize);
    let (a, b) = (values(k * m, 1), values(k * n, 2));
    let (da, db, dc) = (upload(&a), upload(&b), upload(&vec![0f64; m * n]));
    let (alpha, beta) = (2.0f64, 0.0f64);
    ok!(hipblasDgemm(
        h,
        HIPBLAS_OP_T,
        HIPBLAS_OP_N,
        m as i32,
        n as i32,
        k as i32,
        &alpha,
        da as *const f64,
        k as i32,
        db as *const f64,
        k as i32,
        &beta,
        dc as *mut f64,
        m as i32
    ));
    let got: Vec<f64> = download(dc, m * n);
    for i in 0..m {
        for j in 0..n {
            let want = alpha * (0..k).map(|p| a[i * k + p] * b[j * k + p]).sum::<f64>();
            assert!((got[j * m + i] - want).abs() < 1e-12, "C[{i},{j}] = {} not {want}", got[j * m + i]);
        }
    }
    // Complex: C = A B with A, B 2 x 2, conjugating nothing.
    let z = |x: f64, y: f64| hipDoubleComplex { x, y };
    let (za, zb) =
        ([z(1.0, 2.0), z(3.0, -1.0), z(0.5, 0.0), z(-2.0, 1.0)], [z(1.0, 0.0), z(0.0, 1.0), z(2.0, -1.0), z(1.0, 1.0)]);
    let (one, zero) = (z(1.0, 0.0), z(0.0, 0.0));
    let (da, db, dc) = (upload(&za), upload(&zb), upload(&[zero; 4]));
    ok!(hipblasZgemm(
        h,
        HIPBLAS_OP_N,
        HIPBLAS_OP_N,
        2,
        2,
        2,
        &one,
        da as *const _,
        2,
        db as *const _,
        2,
        &zero,
        dc as *mut _,
        2
    ));
    let got: Vec<hipDoubleComplex> = download(dc, 4);
    let mul = |p: hipDoubleComplex, q: hipDoubleComplex| z(p.x * q.x - p.y * q.y, p.x * q.y + p.y * q.x);
    for i in 0..2 {
        for j in 0..2 {
            let (s, t) = (mul(za[i], zb[2 * j]), mul(za[2 + i], zb[2 * j + 1]));
            assert_eq!(got[2 * j + i], z(s.x + t.x, s.y + t.y), "C[{i},{j}]");
        }
    }
    ok!(hipblasDestroy(h));
}

#[test]
fn gemm_ex_strided_batched_in_half_precision_accumulates_in_float() {
    let Some(h) = setup() else { return };
    let (m, n, k, batch) = (16usize, 8usize, 32usize, 2usize);
    // Values are multiples of 1/16 below 2 in magnitude: exact in f16.
    let round = |x: f64| (x * 16.0).round() / 16.0;
    let (a, b): (Vec<f64>, Vec<f64>) = (values(m * k * batch, 3), values(k * n * batch, 4));
    let f16 = |v: &[f64]| v.iter().map(|&x| half(round(x) as f32)).collect::<Vec<u16>>();
    let (ha, hb) = (f16(&a), f16(&b));
    let (da, db, dc) = (upload(&ha), upload(&hb), upload(&vec![0f32; m * n * batch]));
    let (alpha, beta) = (1.0f32, 0.0f32);
    ok!(hipblasGemmStridedBatchedEx(
        h,
        HIPBLAS_OP_N,
        HIPBLAS_OP_N,
        m as i32,
        n as i32,
        k as i32,
        (&raw const alpha).cast(),
        da as *const c_void,
        HIP_R_16F,
        m as i32,
        (m * k) as i64,
        db as *const c_void,
        HIP_R_16F,
        k as i32,
        (k * n) as i64,
        (&raw const beta).cast(),
        dc as *mut c_void,
        HIP_R_32F,
        m as i32,
        (m * n) as i64,
        batch as i32,
        HIPBLAS_COMPUTE_32F,
        HIPBLAS_GEMM_DEFAULT
    ));
    let got: Vec<f32> = download(dc, m * n * batch);
    for q in 0..batch {
        for i in 0..m {
            for j in 0..n {
                let want: f64 = (0..k).map(|p| round(a[q * m * k + p * m + i]) * round(b[q * k * n + j * k + p])).sum();
                let g = got[q * m * n + j * m + i] as f64;
                assert!((g - want).abs() < 1e-4, "C{q}[{i},{j}] = {g} not {want}");
            }
        }
    }
    ok!(hipblasDestroy(h));
}

#[test]
fn trsm_and_batched_lu_solve() {
    let Some(h) = setup() else { return };
    // L X = B with L lower triangular 3 x 3 (unit diagonal not assumed), B 3 x 2.
    let l = [2.0f64, 1.0, -1.0, 0.0, 3.0, 2.0, 0.0, 0.0, 4.0]; // column-major
    let x = [1.0f64, -2.0, 0.5, 3.0, 0.0, -1.0];
    let mut bm = [0f64; 6];
    for j in 0..2 {
        for i in 0..3 {
            bm[j * 3 + i] = (0..3).map(|p| l[p * 3 + i] * x[j * 3 + p]).sum();
        }
    }
    let (dl, db) = (upload(&l), upload(&bm));
    let one = 1.0f64;
    ok!(hipblasDtrsm(
        h,
        HIPBLAS_SIDE_LEFT,
        HIPBLAS_FILL_MODE_LOWER,
        HIPBLAS_OP_N,
        HIPBLAS_DIAG_NON_UNIT,
        3,
        2,
        &one,
        dl as *const f64,
        3,
        db as *mut f64,
        3
    ));
    let got: Vec<f64> = download(db, 6);
    for (g, w) in got.iter().zip(x) {
        assert!((g - w).abs() < 1e-12, "{got:?} not {x:?}");
    }
    // A x = b through getrf and getrs, one matrix in a batch.
    let a = [4.0f32, 2.0, 1.0, 1.0, 5.0, 2.0, 2.0, 1.0, 6.0];
    let want = [1.0f32, -1.0, 2.0];
    let b: Vec<f32> = (0..3).map(|i| (0..3).map(|p| a[p * 3 + i] * want[p]).sum()).collect();
    let (da, dbv) = (upload(&a), upload(&b));
    let (pa, pb) = (upload(&[da]), upload(&[dbv]));
    let (ipiv, info) = (upload(&[0i32; 3]), upload(&[0i32]));
    ok!(hipblasSgetrfBatched(h, 3, pa as *const *mut f32, 3, ipiv as *mut i32, info as *mut i32, 1));
    let mut host_info = 0;
    ok!(hipblasSgetrsBatched(
        h,
        HIPBLAS_OP_N,
        3,
        1,
        pa as *const *mut f32,
        3,
        ipiv as *const i32,
        pb as *const *mut f32,
        3,
        &mut host_info,
        1
    ));
    assert_eq!(host_info, 0);
    assert_eq!(download::<i32>(info, 1), [0]);
    let got: Vec<f32> = download(dbv, 3);
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-5, "{got:?} not {want:?}");
    }
    ok!(hipblasDestroy(h));
}

#[test]
fn handles_streams_and_statuses() {
    let Some(h) = setup() else { return };
    let mut s = null_mut();
    ok!(hipblasGetStream(h, &mut s));
    assert!(s.is_null(), "a new handle uses the null stream");
    let mut mode = 9;
    ok!(hipblasGetPointerMode(h, &mut mode));
    assert_eq!(mode, 0, "host pointer mode");
    let bad = unsafe {
        hipblasSgemm(
            h,
            0,
            HIPBLAS_OP_N,
            1,
            1,
            1,
            std::ptr::null(),
            std::ptr::null(),
            1,
            std::ptr::null(),
            1,
            std::ptr::null(),
            null_mut(),
            1,
        )
    };
    assert_eq!(bad, HIPBLAS_STATUS_INVALID_ENUM, "0 is cuBLAS's N, not a hipBLAS operation");
    let name = unsafe { std::ffi::CStr::from_ptr(hipblasStatusToString(HIPBLAS_STATUS_INVALID_ENUM)) };
    assert_eq!(name.to_str().unwrap(), "HIPBLAS_STATUS_INVALID_ENUM");
    ok!(hipblasDestroy(h));
}

/// The column-major product of the n x n matrices `a` and `b`.
fn matmul(a: &[f32], b: &[f32], n: usize) -> Vec<f32> {
    (0..n * n).map(|k| (0..n).map(|p| a[p * n + k % n] * b[k / n * n + p]).sum()).collect()
}

#[test]
fn level1_functions_forward_and_batch() {
    let Some(h) = setup() else { return };
    let x: Vec<f32> = values(12, 1).iter().map(|&v| v as f32).collect();
    let y: Vec<f32> = values(12, 2).iter().map(|&v| v as f32).collect();
    // Unbatched, on cuBLAS's function of the same arguments: y = 2 x + y, the index of |x|'s maximum.
    let (dx, dy) = (upload(&x), upload(&y));
    let two = 2.0f32;
    ok!(hipblasSaxpy(h, 12, &two, dx as *const f32, 1, dy as *mut f32, 1));
    let mut at = 0;
    ok!(hipblasIsamax(h, 12, dx as *const f32, 1, &mut at));
    let got: Vec<f32> = download(dy, 12);
    for i in 0..12 {
        assert!((got[i] - (2.0 * x[i] + y[i])).abs() < 1e-6, "axpy {i}");
    }
    let max = (0..12).max_by(|&a, &b| x[a].abs().total_cmp(&x[b].abs())).unwrap();
    assert_eq!(at as usize, max + 1, "isamax is 1-based");
    // Three batches of 4, strided: y_b = 2 x_b + y_b; dots of pointer-array batches into a result array.
    let (dx, dy) = (upload(&x), upload(&y));
    ok!(hipblasSaxpyStridedBatched(h, 4, &two, dx as *const f32, 1, 4, dy as *mut f32, 1, 4, 3));
    let got: Vec<f32> = download(dy, 12);
    for i in 0..12 {
        assert!((got[i] - (2.0 * x[i] + y[i])).abs() < 1e-6, "strided axpy {i}");
    }
    let (dx, dy) = (upload(&x), upload(&y));
    let xs = upload(&[dx, dx + 16, dx + 32]);
    let ys = upload(&[dy, dy + 16, dy + 32]);
    let mut dots = [0f32; 3];
    ok!(hipblasSdotBatched(h, 4, xs as *const *const f32, 1, ys as *const *const f32, 1, 3, dots.as_mut_ptr()));
    for b in 0..3 {
        let want: f32 = (0..4).map(|i| x[4 * b + i] * y[4 * b + i]).sum();
        assert!((dots[b] - want).abs() < 1e-5, "dot of batch {b}: {} not {want}", dots[b]);
    }
    // Untyped batched operands: norms of the three strided vectors.
    let mut norms = [0f32; 3];
    let p = norms.as_mut_ptr().cast();
    ok!(hipblasNrm2StridedBatchedEx(h, 4, dx as *const c_void, HIP_R_32F, 1, 4, 3, p, HIP_R_32F, HIP_R_32F));
    for b in 0..3 {
        let want = (0..4).map(|i| x[4 * b + i] * x[4 * b + i]).sum::<f32>().sqrt();
        assert!((norms[b] - want).abs() < 1e-5, "norm of batch {b}");
    }
    ok!(hipblasDestroy(h));
}

#[test]
fn host_device_copies_without_a_handle() {
    let Some(h) = setup() else { return };
    let x: Vec<f64> = values(8, 3);
    let d = upload(&[0f64; 16]);
    // Every other element of the device vector, back into a dense host one.
    ok!(hipblasSetVector(8, 8, x.as_ptr().cast(), 1, d as *mut c_void, 2));
    let mut back = [0f64; 8];
    ok!(hipblasGetVector(8, 8, d as *const c_void, 2, back.as_mut_ptr().cast(), 1));
    assert_eq!(back[..], x[..]);
    let all: Vec<f64> = download(d, 16);
    assert!(all.iter().skip(1).step_by(2).all(|&v| v == 0.0), "strided writes only");
    ok!(hipblasDestroy(h));
}

#[test]
fn unbatched_lapack_functions_and_their_strided_batches() {
    let Some(h) = setup() else { return };
    let a = [4.0f32, 2.0, 1.0, 1.0, 5.0, 2.0, 2.0, 1.0, 6.0];
    let want = [1.0f32, -1.0, 2.0];
    let b: Vec<f32> = (0..3).map(|i| (0..3).map(|p| a[p * 3 + i] * want[p]).sum()).collect();
    let (da, db) = (upload(&a), upload(&b));
    let (ipiv, info) = (upload(&[0i32; 3]), upload(&[0i32]));
    ok!(hipblasSgetrf(h, 3, da as *mut f32, 3, ipiv as *mut i32, info as *mut i32));
    let mut host_info = 7;
    ok!(hipblasSgetrs(h, HIPBLAS_OP_N, 3, 1, da as *mut f32, 3, ipiv as *const i32, db as *mut f32, 3, &mut host_info));
    assert_eq!((host_info, download::<i32>(info, 1)[0]), (0, 0));
    let got: Vec<f32> = download(db, 3);
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-5, "{got:?} not {want:?}");
    }
    // The matrix and a singular one (a zero column): info per batch.
    let mut two = a.to_vec();
    two.extend([1.0f32, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0]);
    let (da, ipiv, info) = (upload(&two), upload(&[0i32; 6]), upload(&[-1i32; 2]));
    ok!(hipblasSgetrfStridedBatched(h, 3, da as *mut f32, 3, 9, ipiv as *mut i32, 3, info as *mut i32, 2));
    let infos: Vec<i32> = download(info, 2);
    assert_eq!(infos[0], 0, "the first matrix factors");
    assert!(infos[1] > 0, "the second is singular: {infos:?}");
    // QR: |R's diagonal| is the norms of the Gram-Schmidt residuals; R[0][0] = |a's first column|.
    let da = upload(&a);
    let tau = upload(&[0f32; 3]);
    ok!(hipblasSgeqrf(h, 3, 3, da as *mut f32, 3, tau as *mut f32, &mut host_info));
    let qr: Vec<f32> = download(da, 9);
    assert!((qr[0].abs() - (16.0f32 + 4.0 + 1.0).sqrt()).abs() < 1e-5, "R[0][0] = {}", qr[0]);
    ok!(hipblasDestroy(h));
}

#[test]
fn triangular_inverses() {
    let Some(h) = setup() else { return };
    let l = [2.0f32, 1.0, -1.0, 0.0, 3.0, 2.0, 0.0, 0.0, 4.0];
    let (da, dinv) = (upload(&l), upload(&[9f32; 9]));
    ok!(hipblasStrtri(h, HIPBLAS_FILL_MODE_LOWER, HIPBLAS_DIAG_NON_UNIT, 3, da as *const f32, 3, dinv as *mut f32, 3));
    let inv: Vec<f32> = download(dinv, 9);
    let eye = matmul(&l, &inv, 3);
    for (k, v) in eye.iter().enumerate() {
        assert!((v - if k % 4 == 0 { 1.0 } else { 0.0 }).abs() < 1e-6, "L L^-1 = {eye:?}");
    }
    // A batch of two through pointer arrays.
    let (a2, i2) = (upload(&[l, l].concat()), upload(&[0f32; 18]));
    let (pa, pi) = (upload(&[a2, a2 + 36]), upload(&[i2, i2 + 36]));
    let (lower, non_unit) = (HIPBLAS_FILL_MODE_LOWER, HIPBLAS_DIAG_NON_UNIT);
    ok!(hipblasStrtriBatched(h, lower, non_unit, 3, pa as *const *const f32, 3, pi as *mut *mut f32, 3, 2));
    let both: Vec<f32> = download(i2, 18);
    assert_eq!(both[..9], inv[..], "the batch's first inverse");
    assert_eq!(both[9..], inv[..], "and its second");
    ok!(hipblasDestroy(h));
}

#[test]
fn half_dots_untyped_trsm_spr_and_math_modes() {
    let Some(h) = setup() else { return };
    // Half: 1, 2, 3, 0.5 . 2, 2, -1, 2 = 2 + 4 - 3 + 1 = 4; then y = 0.5 x + y.
    let (x, y) = ([0x3C00u16, 0x4000, 0x4200, 0x3800], [0x4000u16, 0x4000, 0xBC00, 0x4000]);
    let (dx, dy) = (upload(&x), upload(&y));
    let mut r = 0u16;
    ok!(hipblasHdot(h, 4, dx as *const u16, 1, dy as *const u16, 1, &mut r));
    assert_eq!(r, 0x4400, "4.0 in half");
    let half = 0x3800u16;
    ok!(hipblasHaxpy(h, 4, &half, dx as *const u16, 1, dy as *mut u16, 1));
    // 2.5, 3, 0.5, 2.25
    assert_eq!(download::<u16>(dy, 4), [0x4100, 0x4200, 0x3800, 0x4080]);
    // trsm through its untyped form: L X = B for the same L as above, X = I.
    let l = [2.0f32, 1.0, -1.0, 0.0, 3.0, 2.0, 0.0, 0.0, 4.0];
    let (dl, db) = (upload(&l), upload(&l));
    let one = 1.0f32;
    ok!(hipblasTrsmEx(
        h,
        HIPBLAS_SIDE_LEFT,
        HIPBLAS_FILL_MODE_LOWER,
        HIPBLAS_OP_N,
        HIPBLAS_DIAG_NON_UNIT,
        3,
        3,
        (&one as *const f32).cast(),
        dl as *mut c_void,
        3,
        db as *mut c_void,
        3,
        std::ptr::null(),
        0,
        HIP_R_32F
    ));
    let x: Vec<f32> = download(db, 9);
    for (k, v) in x.iter().enumerate() {
        assert!((v - if k % 4 == 0 { 1.0 } else { 0.0 }).abs() < 1e-6, "L^-1 L = {x:?}");
    }
    // Complex symmetric packed rank-1 update: AP (upper, 2 x 2: a00, a01, a11) += alpha x x^T.
    let c = |x: f64, y: f64| hipDoubleComplex { x, y };
    let ap = [c(1.0, 0.0), c(2.0, 1.0), c(3.0, -1.0)];
    let xs = [c(1.0, 1.0), c(0.0, 2.0)];
    let alpha = c(1.0, 0.0);
    let (dap, dxs) = (upload(&ap), upload(&xs));
    ok!(hipblasZspr(h, HIPBLAS_FILL_MODE_UPPER, 2, &alpha, dxs as *const _, 1, dap as *mut _));
    let got: Vec<hipDoubleComplex> = download(dap, 3);
    // x0 x0 = 2i, x0 x1 = -2 + 2i, x1 x1 = -4 (no conjugate).
    let want = [(1.0, 2.0), (0.0, 3.0), (-1.0, -1.0)];
    for (g, w) in got.iter().zip(want) {
        assert!((g.x - w.0).abs() < 1e-12 && (g.y - w.1).abs() < 1e-12, "{:?} not {w:?}", (g.x, g.y));
    }
    // rocBLAS's math modes only (hipblasGetRocblasMathMode): cuBLAS's are refused.
    use zlocm_blas_sys::hipblasMath_t::*;
    let mut m = 9;
    assert_eq!(unsafe { hipblasSetMathMode(h, HIPBLAS_PEDANTIC_MATH) }, HIPBLAS_STATUS_NOT_SUPPORTED);
    ok!(hipblasSetMathMode(h, HIPBLAS_DEFAULT_MATH));
    ok!(hipblasGetMathMode(h, &mut m));
    assert_eq!(m, HIPBLAS_DEFAULT_MATH);
    ok!(hipblasDestroy(h));
}

#[test]
fn every_export_is_forwarded_or_written_by_hand() {
    // Host only: the generated functions call rocBLAS functions zlocm's rocBLAS exports.
    let roc: std::collections::BTreeSet<&str> =
        include_str!("../../crates/zlocm-rocblas/exports-rocblas.txt").lines().map(str::trim).collect();
    for (hip, r) in FORWARDED {
        assert!(roc.contains(r), "{hip}: {r} is not a rocBLAS export");
    }
    let exports = include_str!("../../crates/zlocm-blas-sys/exports-hipblas.txt");
    let all = exports.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).count();
    // Written by hand: 6 handle and status functions, 5 32-bit strided GEMMs, 12 GEMMs with types, 52 LAPACK ones.
    assert_eq!(FORWARDED.len() + 6 + 5 + 12 + 52, all);
}

#[test]
fn gemm_ex_takes_hipblas_combinations_only() {
    let Some(h) = setup() else { return };
    // int8 products into int32: A^T B, as rocBLAS computes them.
    let (m, n, k) = (5usize, 3usize, 7usize);
    let a: Vec<i8> = (0..k * m).map(|i| ((i * 37) % 23) as i8 - 11).collect();
    let b: Vec<i8> = (0..k * n).map(|i| ((i * 13) % 19) as i8 - 9).collect();
    let (da, db, dc) = (upload(&a), upload(&b), upload(&vec![0i32; m * n]));
    let (alpha, beta) = (1i32, 0i32);
    let gemm = |ta, at: u32, ct: u32, compute: u32| unsafe {
        hipblasGemmEx(
            h,
            ta,
            HIPBLAS_OP_N,
            m as i32,
            n as i32,
            k as i32,
            (&raw const alpha).cast(),
            da as *const c_void,
            at,
            k as i32,
            db as *const c_void,
            at,
            k as i32,
            (&raw const beta).cast(),
            dc as *mut c_void,
            ct,
            m as i32,
            compute,
            HIPBLAS_GEMM_DEFAULT,
        )
    };
    assert_eq!(gemm(HIPBLAS_OP_T, HIP_R_8I, HIP_R_32I, HIPBLAS_COMPUTE_32I), HIPBLAS_STATUS_SUCCESS);
    let got: Vec<i32> = download(dc, m * n);
    for i in 0..m {
        for j in 0..n {
            let want: i32 = (0..k).map(|p| i32::from(a[i * k + p]) * i32::from(b[j * k + p])).sum();
            assert_eq!(got[j * m + i], want, "C[{i},{j}]");
        }
    }
    // hipBLAS on rocBLAS has no TF32 or reduced-precision compute, no FNUZ types, and one algorithm.
    assert_eq!(gemm(HIPBLAS_OP_T, HIP_R_32F, HIP_R_32F, HIPBLAS_COMPUTE_32F_FAST_TF32), HIPBLAS_STATUS_NOT_SUPPORTED);
    assert_eq!(gemm(HIPBLAS_OP_T, HIP_R_32F, HIP_R_32F, HIPBLAS_COMPUTE_32F_FAST_16F), HIPBLAS_STATUS_NOT_SUPPORTED);
    let fnuz = zlocm_blas_sys::hipDataType::HIP_R_8F_E4M3_FNUZ;
    assert_eq!(gemm(HIPBLAS_OP_T, fnuz, HIP_R_32F, HIPBLAS_COMPUTE_32F), HIPBLAS_STATUS_NOT_SUPPORTED);
    assert_eq!(gemm(0, HIP_R_8I, HIP_R_32I, HIPBLAS_COMPUTE_32I), HIPBLAS_STATUS_INVALID_ENUM);
    // Strides of INT_MAX or more are refused by the 32-bit strided GEMM before rocBLAS sees them.
    let one = 1.0f32;
    let s = unsafe {
        hipblasSgemmStridedBatched(
            h,
            HIPBLAS_OP_N,
            HIPBLAS_OP_N,
            1,
            1,
            1,
            &one,
            da as *const f32,
            1,
            i64::from(i32::MAX),
            da as *const f32,
            1,
            1,
            &one,
            dc as *mut f32,
            1,
            1,
            1,
        )
    };
    assert_eq!(s, HIPBLAS_STATUS_INVALID_VALUE);
    ok!(hipblasDestroy(h));
}

#[test]
fn lapack_argument_checks_and_least_squares() {
    let Some(h) = setup() else { return };
    let mut info = 7;
    let (da, db) = (upload(&[2.0f64, 0.0, 0.0, 4.0]), upload(&[2.0f64, 8.0]));
    let ipiv = upload(&[1i32, 2]);
    let null = std::ptr::null_mut();
    // No info: INVALID_VALUE; a bad operation is -1 there, then hipBLAS's conversion refuses it.
    let getrs = |t, info: *mut i32| unsafe {
        hipblasDgetrs(h, t, 2, 1, da as *mut f64, 2, ipiv as *const i32, db as *mut f64, 2, info)
    };
    assert_eq!(getrs(HIPBLAS_OP_N, null), HIPBLAS_STATUS_INVALID_VALUE);
    assert_eq!(getrs(0, &mut info), HIPBLAS_STATUS_INVALID_ENUM);
    assert_eq!(info, -1);
    // lda < n is -5.
    assert_eq!(
        unsafe {
            hipblasDgetrs(h, HIPBLAS_OP_N, 2, 1, da as *mut f64, 1, ipiv as *const i32, db as *mut f64, 2, &mut info)
        },
        HIPBLAS_STATUS_INVALID_VALUE
    );
    assert_eq!(info, -5);
    // Least squares of an overdetermined system: [1 0; 0 1; 1 1] x = [1, 2, 4]: x = (4/3, 7/3).
    let a = [1.0f64, 0.0, 1.0, 0.0, 1.0, 1.0];
    let (da, db, dinfo) = (upload(&a), upload(&[1.0f64, 2.0, 4.0]), upload(&[9i32]));
    ok!(hipblasDgels(h, HIPBLAS_OP_N, 3, 2, 1, da as *mut f64, 3, db as *mut f64, 3, &mut info, dinfo as *mut i32));
    assert_eq!((info, download::<i32>(dinfo, 1)[0]), (0, 0));
    let x: Vec<f64> = download(db, 2);
    assert!((x[0] - 4.0 / 3.0).abs() < 1e-12 && (x[1] - 7.0 / 3.0).abs() < 1e-12, "{x:?}");
    // Inverses out of place, after LU: inv([2 1; 1 1]) = [1 -1; -1 2].
    let (da, dc) = (upload(&[2.0f64, 1.0, 1.0, 1.0]), upload(&[0f64; 4]));
    let (pa, pc, ipiv, dinfo) = (upload(&[da]), upload(&[dc]), upload(&[0i32; 2]), upload(&[9i32]));
    ok!(hipblasDgetrfBatched(h, 2, pa as *const *mut f64, 2, ipiv as *mut i32, dinfo as *mut i32, 1));
    ok!(hipblasDgetriBatched(
        h,
        2,
        pa as *const *mut f64,
        2,
        ipiv as *mut i32,
        pc as *const *mut f64,
        2,
        dinfo as *mut i32,
        1
    ));
    let inv: Vec<f64> = download(dc, 4);
    for (g, w) in inv.iter().zip([1.0, -1.0, -1.0, 2.0]) {
        assert!((g - w).abs() < 1e-12, "{inv:?}");
    }
    ok!(hipblasDestroy(h));
}
