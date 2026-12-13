//! zlocm's hipBLASLt on this machine's cuBLASLt, against products computed on the CPU. Each test fails when there is no CUDA device or no cuBLASLt.

#[path = "common/require.rs"]
mod require;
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
#[path = "common/rocm.rs"]
mod rocm;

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
    // ROCm's own hipBLASLt, whose algorithms zlocm's answers with.
    rocm::blas();
    let mut h = null_mut();
    match unsafe { hipblasLtCreate(&mut h) } {
        HIPBLAS_STATUS_SUCCESS => Some(h),
        s => {
            require::missing(&format!("cuBLASLt (status {s})"), require::TOOLKIT);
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
    // hipBLASLt's own attributes are kept (zlocm's kernel computes them) and read back.
    set_desc(desc, HIPBLASLT_MATMUL_DESC_EPILOGUE, &HIPBLASLT_EPILOGUE_SWISH_EXT);
    set_desc(desc, HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG0_EXT, &1.5f32);
    let mut arg = 0f32;
    ok!(hipblasLtMatmulDescGetAttribute(
        desc,
        HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG0_EXT,
        (&raw mut arg).cast(),
        4,
        &mut written
    ));
    assert_eq!((arg, written), (1.5, 4));
    set_desc(desc, HIPBLASLT_MATMUL_DESC_EPILOGUE, &HIPBLASLT_EPILOGUE_DEFAULT);
    // AMD's FNUZ types are refused (gfx950 has the OCP ones).
    let s = unsafe { hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F_FAST_8F_FNUZ, HIP_R_32F) };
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
    // A negative index is no solution.
    let mut foreign = hipblasLtMatmulAlgo_t::default();
    foreign.data[..4].copy_from_slice(&(-5i32).to_le_bytes());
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
    assert_eq!(s, HIPBLAS_STATUS_INVALID_VALUE, "no solution has a negative index");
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

/// `std::vector<T>`'s layout (libstdc++): storage from `operator new`, left to the process's end here.
#[repr(C)]
struct StdVector<T> {
    begin: *mut T,
    end: *mut T,
    cap: *mut T,
}

impl<T: Copy> StdVector<T> {
    fn new() -> Self {
        Self { begin: null_mut(), end: null_mut(), cap: null_mut() }
    }

    fn items(&self) -> Vec<T> {
        if self.begin.is_null() {
            return Vec::new();
        }
        // SAFETY: the library's elements, begin to end.
        unsafe { std::slice::from_raw_parts(self.begin, self.end.offset_from(self.begin) as usize).to_vec() }
    }
}

unsafe extern "C" {
    #[link_name = "_ZN13hipblaslt_ext11getAllAlgosEPvNS_8GemmTypeE18hipblasOperation_tS2_11hipDataTypeS3_S3_S3_20hipblasComputeType_tRSt6vectorI33_hipblasLtMatmulHeuristicResult_tSaIS6_EE"]
    fn get_all_algos(
        h: hipblasLtHandle_t,
        gemm_type: u32,
        op_a: u32,
        op_b: u32,
        a: u32,
        b: u32,
        c: u32,
        d: u32,
        compute: u32,
        out: *mut StdVector<hipblasLtMatmulHeuristicResult_t>,
    ) -> u32;
    #[link_name = "_ZN13hipblaslt_ext16getIndexFromAlgoER22_hipblasLtMatmulAlgo_t"]
    fn get_index_from_algo(algo: *mut hipblasLtMatmulAlgo_t) -> i32;
    #[link_name = "_ZN13hipblaslt_ext17getAlgosFromIndexEPvRSt6vectorIiSaIiEERS1_I33_hipblasLtMatmulHeuristicResult_tSaIS5_EE"]
    fn get_algos_from_index(
        h: hipblasLtHandle_t,
        index: *mut StdVector<i32>,
        out: *mut StdVector<hipblasLtMatmulHeuristicResult_t>,
    ) -> u32;
    #[link_name = "_ZN13hipblaslt_ext21matmulIsAlgoSupportedEPvP27hipblasLtMatmulDescOpaque_tPKvP29hipblasLtMatrixLayoutOpaque_tS6_S4_S6_S6_R22_hipblasLtMatmulAlgo_tRm"]
    fn matmul_is_algo_supported(
        h: hipblasLtHandle_t,
        desc: hipblasLtMatmulDesc_t,
        alpha: *const c_void,
        a: hipblasLtMatrixLayout_t,
        b: hipblasLtMatrixLayout_t,
        beta: *const c_void,
        c: hipblasLtMatrixLayout_t,
        d: hipblasLtMatrixLayout_t,
        algo: *mut hipblasLtMatmulAlgo_t,
        workspace: *mut usize,
    ) -> u32;
    #[link_name = "_ZN13hipblaslt_ext19isSolutionSupportedEP33_hipblasLtMatmulHeuristicResult_tPvP27hipblasLtMatmulDescOpaque_tPKvP29hipblasLtMatrixLayoutOpaque_tS8_S6_S8_S8_PmPi"]
    fn is_solution_supported(
        result: *mut hipblasLtMatmulHeuristicResult_t,
        h: hipblasLtHandle_t,
        desc: hipblasLtMatmulDesc_t,
        alpha: *const c_void,
        a: hipblasLtMatrixLayout_t,
        b: hipblasLtMatrixLayout_t,
        beta: *const c_void,
        c: hipblasLtMatrixLayout_t,
        d: hipblasLtMatrixLayout_t,
        workspace: *mut usize,
        count: *mut i32,
    ) -> u32;
}

/// hipblaslt_ext's `GemmType::HIPBLASLT_GEMM`.
const GEMM: u32 = 1;

#[test]
fn algorithm_indices_round_trip_as_tunable_op_saves_them() {
    let Some(h) = setup() else { return };
    // TunableOp: every algorithm for the types, named by index; later (another process) the index is the algorithm.
    let mut all = StdVector::new();
    ok!(get_all_algos(
        h,
        GEMM,
        HIPBLAS_OP_T,
        HIPBLAS_OP_N,
        HIP_R_32F,
        HIP_R_32F,
        HIP_R_32F,
        HIP_R_32F,
        HIPBLAS_COMPUTE_32F,
        &mut all
    ));
    let all = all.items();
    assert!(all.len() > 10, "{} algorithms", all.len());
    let mut indices: Vec<i32> =
        all.iter().map(|r| unsafe { get_index_from_algo(&r.algo as *const _ as *mut _) }).collect();
    assert!(indices.iter().all(|&i| i >= 0));
    assert!(all.iter().all(|r| r.algo.max_workspace_bytes == usize::MAX && r.workspaceSize == 0));
    indices.dedup();
    assert_eq!(indices.len(), all.len(), "distinct indices");
    // Another problem type's list.
    let mut again = StdVector::new();
    ok!(get_all_algos(
        h,
        GEMM,
        HIPBLAS_OP_N,
        HIPBLAS_OP_N,
        HIP_R_32F,
        HIP_R_32F,
        HIP_R_32F,
        HIP_R_32F,
        HIPBLAS_COMPUTE_32F,
        &mut again
    ));
    let again: Vec<i32> =
        again.items().iter().map(|r| unsafe { get_index_from_algo(&r.algo as *const _ as *mut _) }).collect();
    assert!(!again.is_empty());
    // The same list every time: the indices are the library's solutions, not a count of algorithms seen.
    let mut same = StdVector::new();
    ok!(get_all_algos(
        h,
        GEMM,
        HIPBLAS_OP_T,
        HIPBLAS_OP_N,
        HIP_R_32F,
        HIP_R_32F,
        HIP_R_32F,
        HIP_R_32F,
        HIPBLAS_COMPUTE_32F,
        &mut same
    ));
    let same: Vec<i32> =
        same.items().iter().map(|r| unsafe { get_index_from_algo(&r.algo as *const _ as *mut _) }).collect();
    assert_eq!(same, indices);

    // C = A^T B for some of them, by index.
    let (m, n, k) = (64usize, 48usize, 40usize);
    let (a, b) = (values_f32(k * m, 5), values_f32(k * n, 6));
    let (da, db) = (upload(&a), upload(&b));
    let mut desc = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    set_desc(desc, HIPBLASLT_MATMUL_DESC_TRANSA, &HIPBLAS_OP_T);
    let (la, lb, lc) = (
        layout(HIP_R_32F, k as u64, m as u64, k as i64),
        layout(HIP_R_32F, k as u64, n as u64, k as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
    );
    let (alpha, beta) = (1.0f32, 0.0f32);
    let ws_size = 1usize << 22;
    let ws = upload(&vec![0u8; ws_size]);
    // A heuristic's algorithm has an index, among getAllAlgos's, which gives it back.
    let mut pref = null_mut();
    ok!(hipblasLtMatmulPreferenceCreate(&mut pref));
    let mut found = [hipblasLtMatmulHeuristicResult_t::default(); 8];
    let mut count = 0;
    ok!(hipblasLtMatmulAlgoGetHeuristic(h, desc, la, lb, lc, lc, pref, 8, found.as_mut_ptr(), &mut count));
    assert!(count > 0);
    let heuristic: Vec<i32> = found[..count as usize]
        .iter()
        .map(|r| {
            let mut algo = r.algo;
            unsafe { get_index_from_algo(&mut algo) }
        })
        .collect();
    assert!(heuristic.iter().all(|i| indices.contains(i)), "{heuristic:?}");
    let mut ran = 0;
    let mut checked_solution = false;
    for &i in heuristic.iter().take(4).chain(indices.iter().step_by(indices.len() / 16 + 1)) {
        let mut both = [i, -3];
        let begin = both.as_mut_ptr();
        let mut want = StdVector { begin, end: unsafe { begin.add(2) }, cap: unsafe { begin.add(2) } };
        let mut out = StdVector::new();
        // -3 names no solution: what hipBLASLt answers for it follows i's algorithm.
        ok!(get_algos_from_index(h, &mut want, &mut out));
        let out = out.items();
        assert!(!out.is_empty());
        let mut algo = out[0].algo;
        assert_eq!(unsafe { get_index_from_algo(&mut algo) }, i);
        let mut need = 0usize;
        let s = unsafe {
            matmul_is_algo_supported(
                h,
                desc,
                (&raw const alpha).cast(),
                la,
                lb,
                (&raw const beta).cast(),
                lc,
                lc,
                &mut algo,
                &mut need,
            )
        };
        if s != HIPBLAS_STATUS_SUCCESS || need > ws_size {
            continue;
        }
        if !checked_solution && i != 0 {
            let mut result = out[0];
            let mut workspace = usize::MAX;
            let mut supported = 2;
            ok!(is_solution_supported(
                &mut result,
                h,
                desc,
                (&raw const alpha).cast(),
                la,
                lb,
                (&raw const beta).cast(),
                lc,
                lc,
                &mut workspace,
                &mut supported,
            ));
            assert_eq!(supported, 3);
            assert_eq!((workspace, result.workspaceSize), (need, need));
            checked_solution = true;
        }
        let dc = upload(&vec![0f32; m * n]);
        ok!(hipblasLtMatmul(
            h,
            desc,
            (&raw const alpha).cast(),
            da as *const c_void,
            la,
            db as *const c_void,
            lb,
            (&raw const beta).cast(),
            dc as *const c_void,
            lc,
            dc as *mut c_void,
            lc,
            &algo,
            ws as *mut c_void,
            ws_size,
            null_mut()
        ));
        let got: Vec<f32> = download(dc, m * n);
        for (q, g) in got.iter().enumerate() {
            let (r, c) = (q % m, q / m);
            let want: f32 = (0..k).map(|p| a[r * k + p] * b[c * k + p]).sum();
            assert!((g - want).abs() < 1e-3, "algorithm {i}: D[{r},{c}] = {g} not {want}");
        }
        ran += 1;
    }
    eprintln!("{} algorithms, {ran} of those tried run the problem", all.len());
    assert!(ran >= heuristic.len().min(4), "the heuristic's algorithms run the problem");
    assert!(checked_solution, "a nonzero solution index was checked");
    for l in [la, lb, lc] {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }
    ok!(hipblasLtMatmulPreferenceDestroy(pref));
    ok!(hipblasLtMatmulDescDestroy(desc));
    ok!(hipblasLtDestroy(h));
}

/// ROCm's own libhipblaslt (`rocm::blas`), opened as zlocm-blas opens it (the same library, loaded once).
fn real() -> &'static libloading::os::unix::Library {
    static LIB: std::sync::OnceLock<libloading::os::unix::Library> = std::sync::OnceLock::new();
    LIB.get_or_init(|| {
        let path = std::env::var("ZLOCM_HIPBLASLT").expect("rocm::blas sets ZLOCM_HIPBLASLT");
        // RTLD_NOW | RTLD_LOCAL | RTLD_DEEPBIND, as zlocm-blas opens it.
        unsafe { libloading::os::unix::Library::open(Some(path), 2 | 8) }.expect("ROCm's libhipblaslt")
    })
}

/// The real library's function `name`, of type `F`.
fn real_fn<F: Copy>(name: &str) -> F {
    let mut z = name.as_bytes().to_vec();
    z.push(0);
    *unsafe { real().get::<F>(&z) }.unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[repr(C)]
struct CxxString {
    p: *mut u8,
    len: usize,
    buf: [u8; 16],
}

/// The text of a `std::string` a function returned.
fn text(s: &CxxString) -> String {
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(s.p, s.len) }).into_owned()
}

unsafe extern "C" {
    #[link_name = "_ZN13hipblaslt_ext21getKernelNameFromAlgoB5cxx11EPvR22_hipblasLtMatmulAlgo_t"]
    fn kernel_name(out: *mut CxxString, h: hipblasLtHandle_t, algo: *mut hipblasLtMatmulAlgo_t) -> *mut CxxString;
}

/// hipBLASLt's algorithms are ROCm's own library's, on gfx950: the heuristic's, `getAllAlgos`'s and the workspace
/// sizes are what the real library answers for the same objects, and the names are Tensile's kernels'.
#[test]
fn algorithms_are_the_real_librarys() {
    let Some(h) = setup() else { return };
    type Create = unsafe extern "C" fn(*mut *mut c_void) -> u32;
    type DescCreate = unsafe extern "C" fn(*mut *mut c_void, u32, u32) -> u32;
    type Set = unsafe extern "C" fn(*mut c_void, u32, *const c_void, usize) -> u32;
    type LayoutCreate = unsafe extern "C" fn(*mut *mut c_void, u32, u64, u64, i64) -> u32;
    type Heuristic = unsafe extern "C" fn(
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
        i32,
        *mut hipblasLtMatmulHeuristicResult_t,
        *mut i32,
    ) -> u32;
    let (rcreate, rdesc, rset, rlayout, rpref, rheur) = (
        real_fn::<Create>("hipblasLtCreate"),
        real_fn::<DescCreate>("hipblasLtMatmulDescCreate"),
        real_fn::<Set>("hipblasLtMatmulDescSetAttribute"),
        real_fn::<LayoutCreate>("hipblasLtMatrixLayoutCreate"),
        real_fn::<Create>("hipblasLtMatmulPreferenceCreate"),
        real_fn::<Heuristic>("hipblasLtMatmulAlgoGetHeuristic"),
    );
    let rpref_set = real_fn::<Set>("hipblasLtMatmulPreferenceSetAttribute");
    let mut rh = null_mut();
    assert_eq!(unsafe { rcreate(&mut rh) }, 0);
    let workspace: u64 = 32 << 20;
    // f16 and bf16 (single compute), A transposed or not, and an fp8 product with a half D.
    for (ty, d_ty, ta, (m, n, k)) in [
        (HIP_R_16F, HIP_R_16F, HIPBLAS_OP_N, (1024u64, 512u64, 256u64)),
        (HIP_R_16BF, HIP_R_16BF, HIPBLAS_OP_T, (4096, 4096, 4096)),
        (HIP_R_16F, HIP_R_16F, HIPBLAS_OP_T, (77, 1, 3000)),
        (HIP_R_8F_E4M3, HIP_R_16F, HIPBLAS_OP_T, (256, 256, 256)),
    ] {
        let (ar, ac) = if ta == HIPBLAS_OP_N { (m, k) } else { (k, m) };
        let mut desc = null_mut();
        ok!(hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
        set_desc(desc, HIPBLASLT_MATMUL_DESC_TRANSA, &ta);
        let (la, lb, lc) = (layout(ty, ar, ac, ar as i64), layout(ty, k, n, k as i64), layout(d_ty, m, n, m as i64));
        let mut pref = null_mut();
        ok!(hipblasLtMatmulPreferenceCreate(&mut pref));
        ok!(hipblasLtMatmulPreferenceSetAttribute(
            pref,
            HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES,
            (&raw const workspace).cast(),
            8
        ));
        let mut found = [hipblasLtMatmulHeuristicResult_t::default(); 8];
        let mut count = 0;
        ok!(hipblasLtMatmulAlgoGetHeuristic(h, desc, la, lb, lc, lc, pref, 8, found.as_mut_ptr(), &mut count));
        // The same objects in the real library.
        let (mut rd, mut ra, mut rb, mut rc, mut rp) = (null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
        unsafe {
            assert_eq!(rdesc(&mut rd, HIPBLAS_COMPUTE_32F, HIP_R_32F), 0);
            assert_eq!(rset(rd, HIPBLASLT_MATMUL_DESC_TRANSA, (&raw const ta).cast(), 4), 0);
            assert_eq!(rlayout(&mut ra, ty, ar, ac, ar as i64), 0);
            assert_eq!(rlayout(&mut rb, ty, k, n, k as i64), 0);
            assert_eq!(rlayout(&mut rc, d_ty, m, n, m as i64), 0);
            assert_eq!(rpref(&mut rp), 0);
            assert_eq!(rpref_set(rp, HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES, (&raw const workspace).cast(), 8), 0);
        }
        let mut want = [hipblasLtMatmulHeuristicResult_t::default(); 8];
        let mut wcount = 0;
        assert_eq!(unsafe { rheur(rh, rd, ra, rb, rc, rc, rp, 8, want.as_mut_ptr(), &mut wcount) }, 0);
        assert!(count > 0, "{ty} {m}x{n}x{k}: no algorithm");
        assert_eq!(count, wcount, "{ty} {m}x{n}x{k}");
        for (g, w) in found[..count as usize].iter().zip(&want) {
            let mut algo = g.algo;
            let i = unsafe { get_index_from_algo(&mut algo) };
            assert_eq!(g.algo.data, w.algo.data, "{ty} {m}x{n}x{k}: algorithm {i}");
            assert_eq!(g.workspaceSize, w.workspaceSize, "{ty} {m}x{n}x{k}: algorithm {i}");
            let mut name = std::mem::MaybeUninit::<CxxString>::uninit();
            unsafe { kernel_name(name.as_mut_ptr(), h, &mut algo) };
            let name = text(unsafe { name.assume_init_ref() });
            assert!(name.starts_with("Cijk_"), "{ty} {m}x{n}x{k}: algorithm {i}: {name}");
        }
        let mut algo = found[0].algo;
        eprintln!("{ty} {m}x{n}x{k}: {count} algorithms, first {}", unsafe { get_index_from_algo(&mut algo) });
        for l in [la, lb, lc] {
            ok!(hipblasLtMatrixLayoutDestroy(l));
        }
        ok!(hipblasLtMatmulPreferenceDestroy(pref));
        ok!(hipblasLtMatmulDescDestroy(desc));
    }
    // getAllAlgos: the real library's list.
    type AllAlgos = unsafe extern "C" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        u32,
        u32,
        u32,
        u32,
        *mut StdVector<hipblasLtMatmulHeuristicResult_t>,
    ) -> u32;
    let rall = real_fn::<AllAlgos>(
        "_ZN13hipblaslt_ext11getAllAlgosEPvNS_8GemmTypeE18hipblasOperation_tS2_11hipDataTypeS3_S3_S3_20hipblasComputeType_tRSt6vectorI33_hipblasLtMatmulHeuristicResult_tSaIS6_EE",
    );
    let (mut got, mut want) = (StdVector::new(), StdVector::new());
    let t = HIP_R_16BF;
    ok!(get_all_algos(h, GEMM, HIPBLAS_OP_N, HIPBLAS_OP_T, t, t, t, t, HIPBLAS_COMPUTE_32F, &mut got));
    assert_eq!(unsafe { rall(rh, GEMM, HIPBLAS_OP_N, HIPBLAS_OP_T, t, t, t, t, HIPBLAS_COMPUTE_32F, &mut want) }, 0);
    let (got, want) = (got.items(), want.items());
    assert!(got.len() > 10);
    assert_eq!(got.len(), want.len());
    assert!(got.iter().zip(&want).all(|(g, w)| g.algo.data == w.algo.data));
    ok!(hipblasLtDestroy(h));
}

unsafe extern "C" {
    #[link_name = "_ZN26hipblaslt_internal_ostreamC1EPKc"]
    fn ostream_open(this: *mut c_void, filename: *const std::ffi::c_char);
    #[link_name = "_ZN26hipblaslt_internal_ostream5flushEv"]
    fn ostream_flush(this: *mut c_void);
    #[link_name = "_ZN26hipblaslt_internal_ostreamD1Ev"]
    fn ostream_drop(this: *mut c_void);
    #[link_name = "_ZN26hipblaslt_internal_ostream7yaml_onERSo"]
    fn ostream_yaml_on(os: *mut c_void) -> *mut c_void;
    #[link_name = "_ZN26hipblaslt_internal_ostream13clear_workersEv"]
    fn ostream_clear_workers();
    /// `std::ostream::write`.
    #[link_name = "_ZNSo5writeEPKcl"]
    fn std_ostream_write(os: *mut c_void, s: *const u8, n: isize) -> *mut c_void;
}

#[test]
fn logging_stream_writes_its_buffer_to_its_file() {
    // Host only: hipBLASLt's class, its buffer (an ostringstream after the vtable pointer) written by a worker thread
    // on flush, the file truncated on opening.
    let path = std::env::temp_dir().join(format!("zlocm-hipblaslt-ostream-{}", std::process::id()));
    std::fs::write(&path, "old").unwrap();
    let name = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
    let mut storage = vec![0u64; 128];
    let this: *mut c_void = storage.as_mut_ptr().cast();
    unsafe {
        ostream_open(this, name.as_ptr());
        let os = this.byte_add(8);
        assert_eq!(ostream_yaml_on(os), os);
        std_ostream_write(os, b"rocblaslt: 1\n".as_ptr(), 13);
        ostream_flush(this);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "rocblaslt: 1\n", "written on flush");
        std_ostream_write(os, b"2\n".as_ptr(), 2);
        ostream_drop(this);
        ostream_clear_workers();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "rocblaslt: 1\n2\n", "and on destruction");
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn version_and_revision_are_rocm_7_2_4s() {
    let Some(h) = setup() else { return };
    let mut v = 0;
    ok!(hipblasLtGetVersion(h, Some(&mut v)));
    assert_eq!(v, 100_202);
    let mut rev = [0 as std::ffi::c_char; 128];
    ok!(hipblasLtGetGitRevision(h, rev.as_mut_ptr()));
    assert_eq!(unsafe { std::ffi::CStr::from_ptr(rev.as_ptr()) }, c"dabb6df2b9");
    assert_eq!(unsafe { hipblasLtGetGitRevision(null_mut(), rev.as_mut_ptr()) }, HIPBLAS_STATUS_NOT_INITIALIZED);
    assert_eq!(unsafe { hipblasLtGetVersion(null_mut(), Some(&mut v)) }, HIPBLAS_STATUS_NOT_INITIALIZED);
    ok!(hipblasLtDestroy(h));
}

/// `D = act(alpha A B + beta C + bias)` on the CPU, column-major, A m x k, B k x n.
#[allow(clippy::too_many_arguments)]
fn reference(
    m: usize,
    n: usize,
    k: usize,
    a: &[f32],
    b: &[f32],
    c: &[f32],
    alpha: f32,
    beta: f32,
    bias: &[f32],
    act: impl Fn(f32) -> f32,
) -> (Vec<f32>, Vec<f32>) {
    let pre: Vec<f32> = (0..m * n)
        .map(|q| {
            let (i, j) = (q % m, q / m);
            let dot: f32 = (0..k).map(|p| a[i + p * m] * b[p + j * k]).sum();
            alpha * dot + beta * c[q] + bias.get(i).copied().unwrap_or(0.0)
        })
        .collect();
    (pre.iter().map(|&x| act(x)).collect(), pre)
}

fn close(got: &[f32], want: &[f32], tol: f32, what: &str) {
    for (q, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() <= tol * (1.0 + w.abs()), "{what} [{q}]: {g} not {w}");
    }
}

#[test]
fn ext_epilogues_arguments_and_input_types_match_the_cpu() {
    let Some(h) = setup() else { return };
    let (m, n, k) = (70usize, 33usize, 45usize);
    let (a, b, c) = (values_f32(m * k, 21), values_f32(k * n, 22), values_f32(m * n, 23));
    let bias = values_f32(m, 24);
    let (alpha, beta) = (1.25f32, -0.5f32);
    let (la, lb, lc) = (
        layout(HIP_R_32F, m as u64, k as u64, m as i64),
        layout(HIP_R_32F, k as u64, n as u64, k as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
    );
    let (da, db, dbias) = (upload(&a), upload(&b), upload(&bias));
    let run = |desc| {
        let dd = upload(&c);
        let mut found = [hipblasLtMatmulHeuristicResult_t::default(); 2];
        let (mut pref, mut count) = (null_mut(), 0);
        ok!(hipblasLtMatmulPreferenceCreate(&mut pref));
        ok!(hipblasLtMatmulAlgoGetHeuristic(h, desc, la, lb, lc, lc, pref, 2, found.as_mut_ptr(), &mut count));
        // hipBLASLt's algorithm when its library has one (zlocm's kernel computes the epilogue), else none: zlocm
        // computes the product all the same.
        let algo = if count > 0 { &raw const found[0].algo } else { null() };
        ok!(hipblasLtMatmul(
            h,
            desc,
            (&raw const alpha).cast(),
            da as *const c_void,
            la,
            db as *const c_void,
            lb,
            (&raw const beta).cast(),
            dd as *const c_void,
            lc,
            dd as *mut c_void,
            lc,
            algo,
            null_mut(),
            0,
            null_mut()
        ));
        ok!(hipblasLtMatmulPreferenceDestroy(pref));
        download::<f32>(dd, m * n)
    };
    // Swish (x sigmoid(x)) after the bias.
    let mut desc = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    set_desc(desc, HIPBLASLT_MATMUL_DESC_EPILOGUE, &HIPBLASLT_EPILOGUE_SWISH_BIAS_EXT);
    set_desc(desc, HIPBLASLT_MATMUL_DESC_BIAS_POINTER, &dbias);
    let mut back = 0u32;
    ok!(hipblasLtMatmulDescGetAttribute(desc, HIPBLASLT_MATMUL_DESC_EPILOGUE, (&raw mut back).cast(), 4, null_mut()));
    assert_eq!(back, HIPBLASLT_EPILOGUE_SWISH_BIAS_EXT);
    let (want, _) = reference(m, n, k, &a, &b, &c, alpha, beta, &bias, |x| x / (1.0 + (-x).exp()));
    close(&run(desc), &want, 1e-4, "swish");
    // Clamp to the activation's arguments, the value before it in aux.
    let mut clamped = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut clamped, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    let aux = upload(&vec![0f32; m * n]);
    set_desc(clamped, HIPBLASLT_MATMUL_DESC_EPILOGUE, &HIPBLASLT_EPILOGUE_CLAMP_AUX_EXT);
    set_desc(clamped, HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG0_EXT, &-0.5f32);
    set_desc(clamped, HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG1_EXT, &0.75f32);
    set_desc(clamped, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_POINTER, &aux);
    set_desc(clamped, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_LD, &(m as i64));
    // copyMatmul keeps all of it.
    let mut copy = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut copy, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    ok!(copy_matmul(clamped, copy));
    let (want, pre) = reference(m, n, k, &a, &b, &c, alpha, beta, &[], |x| x.clamp(-0.5, 0.75));
    close(&run(copy), &want, 1e-4, "clamp");
    close(&download::<f32>(aux, m * n), &pre, 1e-4, "aux");
    // A and B rounded to half before the product.
    let mut halves = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut halves, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    set_desc(halves, HIPBLASLT_MATMUL_DESC_COMPUTE_INPUT_TYPE_A_EXT, &HIP_R_16F);
    set_desc(halves, HIPBLASLT_MATMUL_DESC_COMPUTE_INPUT_TYPE_B_EXT, &HIP_R_16F);
    // To nearest half (ties to even), for values of half's normal range.
    let to_half = |x: f32| {
        let b = x.to_bits();
        f32::from_bits((b + 0xfff + ((b >> 13) & 1)) & !0x1fff)
    };
    let round = |v: &[f32]| v.iter().map(|&x| to_half(x)).collect::<Vec<f32>>();
    let (want, _) = reference(m, n, k, &round(&a), &round(&b), &c, alpha, beta, &[], |x| x);
    close(&run(halves), &want, 1e-4, "half inputs");
    for d in [desc, clamped, copy, halves] {
        ok!(hipblasLtMatmulDescDestroy(d));
    }
    for l in [la, lb, lc] {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }
    ok!(hipblasLtDestroy(h));
}

unsafe extern "C" {
    #[link_name = "_ZN13hipblaslt_ext10copyMatmulEP27hipblasLtMatmulDescOpaque_tS1_"]
    fn copy_matmul(src: hipblasLtMatmulDesc_t, dst: hipblasLtMatmulDesc_t) -> u32;
}

unsafe extern "C" {
    #[link_name = "_ZN13hipblaslt_ext11GroupedGemmC1EPv18hipblasOperation_tS2_11hipDataTypeS3_S3_S3_20hipblasComputeType_t"]
    fn grouped_new(
        this: *mut c_void,
        h: hipblasLtHandle_t,
        op_a: u32,
        op_b: u32,
        a: u32,
        b: u32,
        c: u32,
        d: u32,
        compute: u32,
    );
    #[link_name = "_ZN13hipblaslt_ext11GroupedGemm10setProblemERSt6vectorIlSaIlEES4_S4_S4_RS1_INS_12GemmEpilogueESaIS5_EERS1_INS_10GemmInputsESaIS9_EE"]
    fn grouped_set(
        this: *mut c_void,
        m: *mut StdVector<i64>,
        n: *mut StdVector<i64>,
        k: *mut StdVector<i64>,
        batch: *mut StdVector<i64>,
        epilogues: *mut StdVector<*mut c_void>,
        inputs: *mut StdVector<*mut c_void>,
    ) -> u32;
    #[link_name = "_ZN13hipblaslt_ext11GroupedGemm37getDefaultValueForDeviceUserArgumentsEPv"]
    fn grouped_defaults(this: *mut c_void, out: *mut c_void) -> u32;
    #[link_name = "_ZN13hipblaslt_ext11GroupedGemm3runEPvP12ihipStream_t"]
    fn grouped_run(this: *mut c_void, args: *mut c_void, stream: *mut c_void) -> u32;
    #[link_name = "_ZN13hipblaslt_ext12GemmEpilogueC1Ev"]
    fn epilogue_new(this: *mut *mut c_void);
    #[link_name = "_ZN13hipblaslt_ext12GemmEpilogue7setModeE19hipblasLtEpilogue_t"]
    fn epilogue_mode(this: *mut *mut c_void, mode: u32);
    #[link_name = "_ZN13hipblaslt_ext12GemmEpilogue7setAct0Ef"]
    fn epilogue_act0(this: *mut *mut c_void, v: f32);
    #[link_name = "_ZN13hipblaslt_ext12GemmEpilogue7setAct1Ef"]
    fn epilogue_act1(this: *mut *mut c_void, v: f32);
    #[link_name = "_ZN13hipblaslt_ext10GemmInputsC1Ev"]
    fn inputs_new(this: *mut *mut c_void);
    #[link_name = "_ZN13hipblaslt_ext10GemmInputs4setAEPKv"]
    fn inputs_a(this: *mut *mut c_void, p: *const c_void);
    #[link_name = "_ZN13hipblaslt_ext10GemmInputs4setBEPKv"]
    fn inputs_b(this: *mut *mut c_void, p: *const c_void);
    #[link_name = "_ZN13hipblaslt_ext10GemmInputs4setCEPKv"]
    fn inputs_c(this: *mut *mut c_void, p: *const c_void);
    #[link_name = "_ZN13hipblaslt_ext10GemmInputs4setDEPKv"]
    fn inputs_d(this: *mut *mut c_void, p: *const c_void);
    #[link_name = "_ZN13hipblaslt_ext10GemmInputs8setAlphaEPKv"]
    fn inputs_alpha(this: *mut *mut c_void, p: *const c_void);
    #[link_name = "_ZN13hipblaslt_ext10GemmInputs7setBetaEPKv"]
    fn inputs_beta(this: *mut *mut c_void, p: *const c_void);
}

/// A `std::vector` over a Rust slice the test keeps alive.
fn std_vec<T: Copy>(v: &mut [T]) -> StdVector<T> {
    let begin = v.as_mut_ptr();
    let end = unsafe { begin.add(v.len()) };
    StdVector { begin, end, cap: end }
}

#[test]
fn grouped_gemm_reads_its_arguments_on_the_device() {
    let Some(h) = setup() else { return };
    // Two clamped products whose sizes, data and alpha come from device memory, changed there after
    // getDefaultValueForDeviceUserArguments.
    let (ms, ns, ks) = ([16i64, 40], [24i64, 8], [8i64, 32]);
    let mats: Vec<[Vec<f32>; 3]> = (0..2)
        .map(|g| {
            let (m, n, k) = (ms[g] as usize, ns[g] as usize, ks[g] as usize);
            [values_f32(m * k, 30 + g as u32), values_f32(k * n, 40 + g as u32), values_f32(m * n, 50 + g as u32)]
        })
        .collect();
    let dev: Vec<[u64; 4]> =
        mats.iter().map(|[a, b, c]| [upload(a), upload(b), upload(c), upload(&vec![0f32; c.len()])]).collect();
    let (alpha, beta) = (1.5f32, 0.25f32);
    let mut epilogues = [null_mut::<c_void>(); 2];
    let mut inputs = [null_mut::<c_void>(); 2];
    let mut this = [0u64; 10];
    let this: *mut c_void = this.as_mut_ptr().cast();
    unsafe {
        for g in 0..2 {
            epilogue_new(&mut epilogues[g]);
            epilogue_mode(&mut epilogues[g], HIPBLASLT_EPILOGUE_CLAMP_EXT);
            epilogue_act0(&mut epilogues[g], -1.0);
            epilogue_act1(&mut epilogues[g], 2.0);
            inputs_new(&mut inputs[g]);
            let [a, b, c, d] = dev[g];
            inputs_a(&mut inputs[g], a as *const c_void);
            inputs_b(&mut inputs[g], b as *const c_void);
            inputs_c(&mut inputs[g], c as *const c_void);
            inputs_d(&mut inputs[g], d as *const c_void);
            inputs_alpha(&mut inputs[g], (&raw const alpha).cast());
            inputs_beta(&mut inputs[g], (&raw const beta).cast());
        }
        grouped_new(
            this,
            h,
            HIPBLAS_OP_N,
            HIPBLAS_OP_N,
            HIP_R_32F,
            HIP_R_32F,
            HIP_R_32F,
            HIP_R_32F,
            HIPBLAS_COMPUTE_32F,
        );
        let (mut m, mut n, mut k, mut batch) = (ms, ns, ks, [1i64; 2]);
        let s = grouped_set(
            this,
            &mut std_vec(&mut m),
            &mut std_vec(&mut n),
            &mut std_vec(&mut k),
            &mut std_vec(&mut batch),
            &mut std_vec(&mut epilogues),
            &mut std_vec(&mut inputs),
        );
        assert_eq!(s, HIPBLAS_STATUS_SUCCESS);
        let mut args = [0u8; 196 * 2];
        assert_eq!(grouped_defaults(this, args.as_mut_ptr().cast()), HIPBLAS_STATUS_SUCCESS);
        // m, k and A's leading dimension of the second; its activation is TensileLite's Clamp (12).
        let word = |at: usize| u32::from_le_bytes(args[at..at + 4].try_into().unwrap());
        assert_eq!((word(196), word(196 + 12), word(196 + 64)), (40, 32, 40));
        assert_eq!(word(196 + 192), 12);
        // The second's alpha, -1, written on the device after the copy: the run reads it there.
        let dargs = upload(&args);
        let minus = (-1.0f32).to_le_bytes();
        let d = zlocm_cuda::driver().unwrap();
        assert_eq!((d.cuMemcpy)(dargs + 196 + 80, minus.as_ptr() as u64, 4), 0);
        assert_eq!(grouped_run(this, dargs as *mut c_void, null_mut()), HIPBLAS_STATUS_SUCCESS);
    }
    for g in 0..2 {
        let (m, n, k) = (ms[g] as usize, ns[g] as usize, ks[g] as usize);
        let [a, b, c] = &mats[g];
        let alpha = if g == 1 { -1.0 } else { alpha };
        let (want, _) = reference(m, n, k, a, b, c, alpha, beta, &[], |x| x.clamp(-1.0, 2.0));
        close(&download::<f32>(dev[g][3], m * n), &want, 1e-4, &format!("problem {g}"));
    }
    ok!(hipblasLtDestroy(h));
}

#[test]
fn fp8_with_outer_vector_scales_matches_the_cpu() {
    let Some(h) = setup() else { return };
    use zlocm_blas_sys::hipblasLtMatmulMatrixScale_t::*;
    // E4M3 values exact in the format: quarters from -2 to 2.
    let (m, n, k) = (20usize, 12usize, 24usize);
    let q = |v: Vec<f32>| v.iter().map(|x| (x * 8.0).round() / 4.0).collect::<Vec<f32>>();
    let (a, b) = (q(values_f32(m * k, 60)), q(values_f32(k * n, 61)));
    let e4m3 = |x: f32| -> u8 {
        if x == 0.0 {
            return 0;
        }
        let (s, v) = (u8::from(x < 0.0) << 7, x.abs());
        let e = v.log2().floor() as i32;
        let mant = ((v / 2f32.powi(e) - 1.0) * 8.0).round() as u8;
        s | (((e + 7) as u8) << 3) | mant
    };
    let (da, db) = (
        upload(&a.iter().map(|&x| e4m3(x)).collect::<Vec<u8>>()),
        upload(&b.iter().map(|&x| e4m3(x)).collect::<Vec<u8>>()),
    );
    let scale_a: Vec<f32> = (0..m).map(|i| 0.5 + i as f32 / 8.0).collect();
    // rocBLASLt takes both scales as vectors or neither ("Scale A and Scale B must be both scalar, vector or block").
    let (dsa, dsb) = (upload(&scale_a), upload(&vec![2.0f32; n]));
    let mut desc = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut desc, HIPBLAS_COMPUTE_32F, HIP_R_32F));
    set_desc(desc, HIPBLASLT_MATMUL_DESC_A_SCALE_MODE, &HIPBLASLT_MATMUL_MATRIX_SCALE_OUTER_VEC_32F);
    set_desc(desc, HIPBLASLT_MATMUL_DESC_B_SCALE_MODE, &HIPBLASLT_MATMUL_MATRIX_SCALE_OUTER_VEC_32F);
    set_desc(desc, HIPBLASLT_MATMUL_DESC_A_SCALE_POINTER, &dsa);
    set_desc(desc, HIPBLASLT_MATMUL_DESC_B_SCALE_POINTER, &dsb);
    let (la, lb, lc) = (
        layout(HIP_R_8F_E4M3, m as u64, k as u64, m as i64),
        layout(HIP_R_8F_E4M3, k as u64, n as u64, k as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
    );
    let dd = upload(&vec![0f32; m * n]);
    let (alpha, beta) = (1.0f32, 0.0f32);
    ok!(hipblasLtMatmul(
        h,
        desc,
        (&raw const alpha).cast(),
        da as *const c_void,
        la,
        db as *const c_void,
        lb,
        (&raw const beta).cast(),
        dd as *const c_void,
        lc,
        dd as *mut c_void,
        lc,
        null(),
        null_mut(),
        0,
        null_mut()
    ));
    let (want, _) = reference(m, n, k, &a, &b, &vec![0.0; m * n], 1.0, 0.0, &[], |x| x);
    let want: Vec<f32> = want.iter().enumerate().map(|(q, w)| w * scale_a[q % m] * 2.0).collect();
    close(&download::<f32>(dd, m * n), &want, 1e-5, "fp8");
    ok!(hipblasLtMatmulDescDestroy(desc));
    for l in [la, lb, lc] {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }
    ok!(hipblasLtDestroy(h));
}
