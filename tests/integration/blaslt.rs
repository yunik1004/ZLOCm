//! zlocm's hipBLASLt on this machine's cuBLASLt, against products computed on the CPU. Each test returns early,
//! passing, when there is no CUDA device or no cuBLASLt.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_blas::hipblaslt::*;
use zlocm_blas_sys::hipDataType::*;
use zlocm_blas_sys::hipblasComputeType_t::*;
use zlocm_blas_sys::hipblasLtEpilogue_t::*;
use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
use zlocm_blas_sys::hipblasLtMatmulPreferenceAttributes_t::*;
use zlocm_blas_sys::hipblasLtMatrixLayoutAttribute_t::*;
use zlocm_blas_sys::hipblasOperation_t::*;
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_blas_sys::{
    hipDataType, hipblasLtHandle_t, hipblasLtMatmulAlgo_t, hipblasLtMatmulDesc_t, hipblasLtMatmulDescAttributes_t,
    hipblasLtMatmulHeuristicResult_t, hipblasLtMatrixLayout_t,
};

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

/// A hipBLASLt handle with the device's primary context current, or `None` (and the reason printed) without a
/// device or cuBLASLt.
fn setup() -> Option<hipblasLtHandle_t> {
    if !context() {
        return None;
    }
    let mut h = null_mut();
    match unsafe { hipblasLtCreate(&mut h) } {
        HIPBLAS_STATUS_SUCCESS => Some(h),
        s => {
            eprintln!("no cuBLASLt (status {s}): skipped");
            None
        }
    }
}

fn layout(ty: hipDataType::Type, rows: u64, cols: u64, ld: i64) -> hipblasLtMatrixLayout_t {
    let mut l = null_mut();
    ok!(hipblasLtMatrixLayoutCreate(&mut l, ty, rows, cols, ld));
    l
}

fn set_desc<T>(desc: hipblasLtMatmulDesc_t, attr: hipblasLtMatmulDescAttributes_t::Type, v: &T) {
    ok!(hipblasLtMatmulDescSetAttribute(desc, attr, (v as *const T).cast(), std::mem::size_of::<T>()));
}

/// The best algorithm for the problem and runs it: `D = alpha * op(A) op(B) + beta * C`, D in C's place.
#[allow(clippy::too_many_arguments)]
fn run(
    h: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    (a, la): (u64, hipblasLtMatrixLayout_t),
    (b, lb): (u64, hipblasLtMatrixLayout_t),
    (c, lc): (u64, hipblasLtMatrixLayout_t),
    alpha: f32,
    beta: f32,
) {
    let mut pref = null_mut();
    ok!(hipblasLtMatmulPreferenceCreate(&mut pref));
    let workspace_size: u64 = 1 << 22;
    ok!(hipblasLtMatmulPreferenceSetAttribute(
        pref,
        HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES,
        (&raw const workspace_size).cast(),
        8
    ));
    let mut found = [hipblasLtMatmulHeuristicResult_t::default(); 4];
    let mut n = 0;
    ok!(hipblasLtMatmulAlgoGetHeuristic(h, desc, la, lb, lc, lc, pref, 4, found.as_mut_ptr(), &mut n));
    assert!(n >= 1, "cuBLASLt found an algorithm");
    assert!(found[0].workspaceSize <= workspace_size as usize);
    let ws = upload(&vec![0u8; workspace_size as usize]);
    let (pa, pb, pc) = (a as *const c_void, b as *const c_void, c as *mut c_void);
    ok!(hipblasLtMatmul(
        h,
        desc,
        (&raw const alpha).cast(),
        pa,
        la,
        pb,
        lb,
        (&raw const beta).cast(),
        pc,
        lc,
        pc,
        lc,
        &found[0].algo,
        ws as *mut c_void,
        workspace_size as usize,
        null_mut()
    ));
    let _ = download::<u8>(ws, 0);
    ok!(hipblasLtMatmulPreferenceDestroy(pref));
}

#[test]
fn sgemm_with_transposed_a_matches_the_cpu() {
    let Some(h) = setup() else { return };
    // Column-major: A is k x m (used transposed), B k x n, C m x n.
    let (m, n, k) = (67usize, 45usize, 33usize);
    let (a, b, c) = (values_f32(k * m, 1), values_f32(k * n, 2), values_f32(m * n, 3));
    let (alpha, beta) = (1.5f32, 0.5f32);
    let mut desc = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    set_desc(desc, HIPBLASLT_MATMUL_DESC_TRANSA, &HIPBLAS_OP_T);
    let (la, lb, lc) = (
        layout(HIP_R_32F, k as u64, m as u64, k as i64),
        layout(HIP_R_32F, k as u64, n as u64, k as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
    );
    let dc = upload(&c);
    run(h, desc, (upload(&a), la), (upload(&b), lb), (dc, lc), alpha, beta);
    let got: Vec<f32> = download(dc, m * n);
    for i in 0..m {
        for j in 0..n {
            let dot: f32 = (0..k).map(|p| a[i * k + p] * b[j * k + p]).sum();
            let want = alpha * dot + beta * c[j * m + i];
            assert!((got[j * m + i] - want).abs() < 1e-4, "D[{i},{j}] = {} not {want}", got[j * m + i]);
        }
    }
    for l in [la, lb, lc] {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }
    ok!(hipblasLtMatmulDescDestroy(desc));
    ok!(hipblasLtDestroy(h));
}

#[test]
fn bf16_strided_batch_with_bias_matches_the_cpu() {
    let Some(h) = setup() else { return };
    let (m, n, k, batch) = (40usize, 24usize, 32usize, 3usize);
    let round = |v: Vec<f32>| v.into_iter().map(bf16).collect::<Vec<_>>();
    let (a, b, bias) =
        (round(values_f32(m * k * batch, 4)), round(values_f32(k * n * batch, 5)), round(values_f32(m, 6)));
    let mut desc = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    let dbias = upload(&bias);
    set_desc(desc, HIPBLASLT_MATMUL_DESC_EPILOGUE, &HIPBLASLT_EPILOGUE_BIAS);
    set_desc(desc, HIPBLASLT_MATMUL_DESC_BIAS_POINTER, &dbias);
    set_desc(desc, HIPBLASLT_MATMUL_DESC_BIAS_DATA_TYPE, &HIP_R_16BF);
    let batched = |rows: usize, cols: usize| {
        let l = layout(HIP_R_16BF, rows as u64, cols as u64, rows as i64);
        let (count, stride) = (batch as i32, (rows * cols) as i64);
        ok!(hipblasLtMatrixLayoutSetAttribute(l, HIPBLASLT_MATRIX_LAYOUT_BATCH_COUNT, (&raw const count).cast(), 4));
        ok!(hipblasLtMatrixLayoutSetAttribute(
            l,
            HIPBLASLT_MATRIX_LAYOUT_STRIDED_BATCH_OFFSET,
            (&raw const stride).cast(),
            8
        ));
        l
    };
    let (la, lb, lc) = (batched(m, k), batched(k, n), batched(m, n));
    let dc = upload(&vec![0u16; m * n * batch]);
    run(h, desc, (upload(&a), la), (upload(&b), lb), (dc, lc), 1.0, 0.0);
    let got: Vec<u16> = download(dc, m * n * batch);
    for q in 0..batch {
        for i in 0..m {
            for j in 0..n {
                let dot: f32 =
                    (0..k).map(|p| from_bf16(a[q * m * k + p * m + i]) * from_bf16(b[q * k * n + j * k + p])).sum();
                let want = dot + from_bf16(bias[i]);
                let g = from_bf16(got[q * m * n + j * m + i]);
                assert!((g - want).abs() <= 0.02 * want.abs().max(1.0), "D{q}[{i},{j}] = {g} not {want}");
            }
        }
    }
    ok!(hipblasLtDestroy(h));
}

#[test]
fn attributes_read_back_in_hipblaslt_values() {
    let Some(h) = setup() else { return };
    let mut desc = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    set_desc(desc, HIPBLASLT_MATMUL_DESC_TRANSB, &HIPBLAS_OP_T);
    let (mut v, mut written) = (0u32, 0usize);
    ok!(hipblasLtMatmulDescGetAttribute(desc, HIPBLASLT_MATMUL_DESC_TRANSB, (&raw mut v).cast(), 4, &mut written));
    assert_eq!((v, written), (HIPBLAS_OP_T, 4));
    let l = layout(HIP_R_16F, 8, 4, 8);
    ok!(hipblasLtMatrixLayoutGetAttribute(l, HIPBLASLT_MATRIX_LAYOUT_TYPE, (&raw mut v).cast(), 4, &mut written));
    assert_eq!(v, HIP_R_16F);
    let mut rows = 0u64;
    ok!(hipblasLtMatrixLayoutGetAttribute(l, HIPBLASLT_MATRIX_LAYOUT_ROWS, (&raw mut rows).cast(), 8, &mut written));
    assert_eq!(rows, 8);
    // What cuBLASLt cannot do is refused, not misread.
    let swish = HIPBLASLT_EPILOGUE_SWISH_EXT;
    let s =
        unsafe { hipblasLtMatmulDescSetAttribute(desc, HIPBLASLT_MATMUL_DESC_EPILOGUE, (&raw const swish).cast(), 4) };
    assert_eq!(s, HIPBLAS_STATUS_NOT_SUPPORTED);
    let s = unsafe { hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F_FAST_8F_FNUZ, HIP_R_32F) };
    assert_eq!(s, HIPBLAS_STATUS_NOT_SUPPORTED);
    let a = 1.0f32;
    let s = unsafe {
        hipblasLtMatmulDescSetAttribute(desc, HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG0_EXT, (&raw const a).cast(), 4)
    };
    assert_eq!(s, HIPBLAS_STATUS_NOT_SUPPORTED);
    // What hipBLASLt does not know either is an invalid value, as hipBLASLt answers.
    let v = 0u32;
    let s = unsafe { hipblasLtMatmulDescSetAttribute(desc, 9999, (&raw const v).cast(), 4) };
    assert_eq!(s, HIPBLAS_STATUS_INVALID_VALUE);
    let s = unsafe { hipblasLtMatrixLayoutSetAttribute(l, 9999, (&raw const v).cast(), 4) };
    assert_eq!(s, HIPBLAS_STATUS_INVALID_VALUE);
    let mut other = null_mut();
    let s = unsafe { hipblasLtMatmulDescCreate(&mut other, 12345, HIP_R_32F) };
    assert_eq!(s, HIPBLAS_STATUS_INVALID_VALUE);
    let mut fnuz = null_mut();
    let s = unsafe { hipblasLtMatrixLayoutCreate(&mut fnuz, HIP_R_8F_E4M3_FNUZ, 8, 8, 8) };
    assert_eq!(s, HIPBLAS_STATUS_NOT_SUPPORTED);
    let foreign = hipblasLtMatmulAlgo_t::default();
    let s = unsafe {
        hipblasLtMatmul(
            h,
            desc,
            null(),
            null(),
            l,
            null(),
            l,
            null(),
            null(),
            l,
            null_mut(),
            l,
            &foreign,
            null_mut(),
            0,
            null_mut(),
        )
    };
    assert_eq!(s, HIPBLAS_STATUS_INVALID_VALUE, "an algorithm no heuristic of zlocm's returned");
    ok!(hipblasLtDestroy(h));
}

#[test]
fn matrix_transform_adds_a_transposed_matrix() {
    let Some(h) = setup() else { return };
    let (m, n) = (24usize, 40usize);
    let a = values_f32(m * n, 7);
    let b = values_f32(m * n, 8);
    // C = 2 A^T + 0.5 B, A stored n x m.
    let mut desc = null_mut();
    ok!(hipblasLtMatrixTransformDescCreate(&mut desc, HIP_R_32F));
    let t = HIPBLAS_OP_T;
    let attr = zlocm_blas_sys::hipblasLtMatrixTransformDescAttributes_t::HIPBLASLT_MATRIX_TRANSFORM_DESC_TRANSA;
    ok!(hipblasLtMatrixTransformDescSetAttribute(desc, attr, (&raw const t).cast(), 4));
    let (mut got, mut written) = (0u32, 0usize);
    ok!(hipblasLtMatrixTransformDescGetAttribute(desc, attr, (&raw mut got).cast(), 4, &mut written));
    assert_eq!(got, HIPBLAS_OP_T);
    let (pa, pb, pc) = (upload(&a), upload(&b), upload(&vec![0f32; m * n]));
    let (la, lb, lc) = (
        layout(HIP_R_32F, n as u64, m as u64, n as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
    );
    let (alpha, beta) = (2f32, 0.5f32);
    ok!(hipblasLtMatrixTransform(
        h,
        desc,
        (&raw const alpha).cast(),
        pa as *const c_void,
        la,
        (&raw const beta).cast(),
        pb as *const c_void,
        lb,
        pc as *mut c_void,
        lc,
        null_mut()
    ));
    let c: Vec<f32> = download(pc, m * n);
    for i in 0..m {
        for j in 0..n {
            let want = alpha * a[j + i * n] + beta * b[i + j * m];
            assert!((c[i + j * m] - want).abs() < 1e-5, "C[{i},{j}] = {}, want {want}", c[i + j * m]);
        }
    }
    ok!(hipblasLtMatrixTransformDescDestroy(desc));
}

#[test]
fn extension_softmax_layer_norm_and_amax() {
    let Some(_) = setup() else { return };
    let (m, n) = (5usize, 200usize);
    let x: Vec<f32> = values_f32(m * n, 9).iter().map(|v| v * 4.0).collect();

    let (pin, pout) = (upload(&x), upload(&vec![0f32; m * n]));
    ok!(hipblasltExtSoftmax(HIP_R_32F, m as u32, n as u32, 1, pout as *mut c_void, pin as *mut c_void, null_mut()));
    let got: Vec<f32> = download(pout, m * n);
    for r in 0..m {
        let row = &x[r * n..][..n];
        let max = row.iter().fold(f32::MIN, |a, &b| a.max(b));
        let sum: f32 = row.iter().map(|v| (v - max).exp()).sum();
        for j in 0..n {
            let want = (row[j] - max).exp() / sum;
            assert!((got[r * n + j] - want).abs() < 1e-6 + 1e-4 * want, "softmax[{r},{j}]");
        }
    }
    assert_eq!(
        unsafe { hipblasltExtSoftmax(HIP_R_32F, 1, 300, 1, null_mut(), null_mut(), null_mut()) },
        HIPBLAS_STATUS_INVALID_VALUE
    );

    let gamma = values_f32(n, 10);
    let beta = values_f32(n, 11);
    let (pout, pmean, pinv, pg, pb) =
        (upload(&vec![0f32; m * n]), upload(&vec![0f32; m]), upload(&vec![0f32; m]), upload(&gamma), upload(&beta));
    let eps = 1e-5f32;
    ok!(hipblasltExtLayerNorm(
        HIP_R_32F,
        pout as *mut c_void,
        pmean as *mut c_void,
        pinv as *mut c_void,
        pin as *mut c_void,
        m as u32,
        n as u32,
        eps,
        pg as *mut c_void,
        pb as *mut c_void,
        null_mut()
    ));
    let (got, mean, inv): (Vec<f32>, Vec<f32>, Vec<f32>) =
        (download(pout, m * n), download(pmean, m), download(pinv, m));
    for r in 0..m {
        let row = &x[r * n..][..n];
        let mu = row.iter().sum::<f32>() / n as f32;
        let var = row.iter().map(|v| (v - mu) * (v - mu)).sum::<f32>() / n as f32;
        let iv = 1.0 / (var + eps).sqrt();
        assert!((mean[r] - mu).abs() < 1e-4 && (inv[r] - iv).abs() < 1e-4 * iv, "row {r} statistics");
        for j in 0..n {
            let want = (row[j] - mu) * iv * gamma[j] + beta[j];
            assert!((got[r * n + j] - want).abs() < 1e-4, "layer norm[{r},{j}]");
        }
    }

    let pmax = upload(&[0f32]);
    ok!(hipblasltExtAMax(
        HIP_R_32F,
        HIP_R_32F,
        pmax as *mut c_void,
        pin as *mut c_void,
        m as u32,
        n as u32,
        null_mut()
    ));
    let want = x.iter().fold(0f32, |a, &b| a.max(b.abs()));
    assert_eq!(download::<f32>(pmax, 1)[0], want);
    // Halves in, a half out.
    let halves: Vec<u16> = [0.5f32, -3.0, 2.0, 1.0].iter().map(|&v| half(v)).collect();
    let (ph, pmax) = (upload(&halves), upload(&[0u16]));
    ok!(hipblasltExtAMax(HIP_R_16F, HIP_R_16F, pmax as *mut c_void, ph as *mut c_void, 2, 2, null_mut()));
    assert_eq!(download::<u16>(pmax, 1)[0], half(3.0));
    free(pin);
}

unsafe extern "C" {
    #[link_name = "_ZN13hipblaslt_ext13matmulIsTunedEPvP27hipblasLtMatmulDescOpaque_tP29hipblasLtMatrixLayoutOpaque_tS4_S4_S4_"]
    fn matmul_is_tuned(
        h: hipblasLtHandle_t,
        desc: hipblasLtMatmulDesc_t,
        a: hipblasLtMatrixLayout_t,
        b: hipblasLtMatrixLayout_t,
        c: hipblasLtMatrixLayout_t,
        d: hipblasLtMatrixLayout_t,
    ) -> i32;
}

/// The tile and split-K TensileLite's model takes for `got` of `p`, if any gives it: what makes the problem read
/// from the descriptors (sizes, batch, element bytes) the one described.
fn modelled(p: &zlocm_blas::perf::Problem, got: &zlocm_blas::perf::Perf) -> Option<((f64, f64), u32)> {
    use zlocm_blas::perf::{model, tile};
    (1..=634)
        .filter_map(tile)
        .flat_map(|t| (1..=64).map(move |gsu| (t, gsu)))
        .find(|&(t, gsu)| model(p, t, f64::from(gsu), 256.0) == *got)
}

#[test]
fn benchmark_values_model_the_problem_and_tuning_is_per_size() {
    let Some(h) = setup() else { return };
    use zlocm_blas::perf::{Problem, measure};
    // f32 with A transposed (k x m): K is A's rows.
    let (m, n, k) = (300u64, 200u64, 128u64);
    let mut desc = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    set_desc(desc, HIPBLASLT_MATMUL_DESC_TRANSA, &HIPBLAS_OP_T);
    let (la, lb, lc) =
        (layout(HIP_R_32F, k, m, k as i64), layout(HIP_R_32F, k, n, k as i64), layout(HIP_R_32F, m, n, m as i64));
    let got = measure(h, desc, [la, lb, lc, lc], None, 1 << 22, 256).expect("measured");
    let p = Problem { m: 300.0, n: 200.0, k: 128.0, batch: 1.0, bytes: [4.0; 4] };
    let ((mt0, mt1), gsu) = modelled(&p, &got).expect("the model of the problem");
    assert_eq!(got.cus, 256);
    assert!(got.total_granularity > 0.0 && got.total_granularity <= 1.0);
    eprintln!("f32: tile {mt0}x{mt1}, split-K {gsu}: {got:?}");
    // matmulIsTuned: no size is tuned in cuBLASLt; -1 for a missing argument.
    assert_eq!(unsafe { matmul_is_tuned(h, desc, la, lb, lc, lc) }, 0);
    assert_eq!(unsafe { matmul_is_tuned(h, desc, la, null_mut(), lc, lc) }, -1);
    ok!(hipblasLtMatmulDescDestroy(desc));

    // bf16, 3 in a batch.
    let mut desc = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    let batched = |rows: u64, cols: u64| {
        let l = layout(HIP_R_16BF, rows, cols, rows as i64);
        let (count, stride) = (3i32, (rows * cols) as i64);
        ok!(hipblasLtMatrixLayoutSetAttribute(l, HIPBLASLT_MATRIX_LAYOUT_BATCH_COUNT, (&raw const count).cast(), 4));
        ok!(hipblasLtMatrixLayoutSetAttribute(
            l,
            HIPBLASLT_MATRIX_LAYOUT_STRIDED_BATCH_OFFSET,
            (&raw const stride).cast(),
            8
        ));
        l
    };
    let (la, lb, lc) = (batched(96, 40), batched(40, 72), batched(96, 72));
    let got = measure(h, desc, [la, lb, lc, lc], None, 1 << 22, 256).expect("measured");
    let p = Problem { m: 96.0, n: 72.0, k: 40.0, batch: 3.0, bytes: [2.0; 4] };
    assert!(modelled(&p, &got).is_some(), "the model of the batched problem: {got:?}");
    ok!(hipblasLtMatmulDescDestroy(desc));
    ok!(hipblasLtDestroy(h));
}
