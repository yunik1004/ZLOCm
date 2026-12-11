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
use zlocm_cuda::{CUDA_SUCCESS, driver};

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, HIPBLAS_STATUS_SUCCESS, "{}", stringify!($e))
    };
}

/// A hipBLASLt handle with the device's primary context current, or `None` (and the reason printed) without a
/// device or cuBLASLt.
fn setup() -> Option<hipblasLtHandle_t> {
    let Ok(d) = driver() else {
        eprintln!("no CUDA driver: skipped");
        return None;
    };
    let (mut n, mut ctx) = (0, null_mut());
    unsafe {
        if (d.cuInit)(0) != CUDA_SUCCESS || (d.cuDeviceGetCount)(&mut n) != CUDA_SUCCESS || n == 0 {
            eprintln!("no CUDA device: skipped");
            return None;
        }
        assert_eq!((d.cuDevicePrimaryCtxRetain)(&mut ctx, 0), CUDA_SUCCESS);
        assert_eq!((d.cuCtxSetCurrent)(ctx), CUDA_SUCCESS);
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

/// Device memory holding `data`.
fn upload<T: Copy>(data: &[T]) -> u64 {
    let d = driver().unwrap();
    let bytes = std::mem::size_of_val(data).max(1);
    let mut p = 0;
    unsafe {
        assert_eq!((d.cuMemAlloc_v2)(&mut p, bytes), CUDA_SUCCESS);
        assert_eq!((d.cuMemcpy)(p, data.as_ptr() as u64, bytes), CUDA_SUCCESS);
    }
    p
}

fn download<T: Copy + Default>(p: u64, n: usize) -> Vec<T> {
    let d = driver().unwrap();
    let mut out = vec![T::default(); n];
    unsafe {
        assert_eq!((d.cuCtxSynchronize)(), CUDA_SUCCESS);
        assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, p, std::mem::size_of_val(out.as_slice())), CUDA_SUCCESS);
        assert_eq!((d.cuMemFree_v2)(p), CUDA_SUCCESS);
    }
    out
}

fn bf16(x: f32) -> u16 {
    let b = x.to_bits();
    ((b + 0x7FFF + ((b >> 16) & 1)) >> 16) as u16
}

fn from_bf16(x: u16) -> f32 {
    f32::from_bits((x as u32) << 16)
}

/// Values in [-1, 1) from a small LCG, the same on every run.
fn values(n: usize, seed: u32) -> Vec<f32> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (s >> 8) as f32 / (1 << 23) as f32 - 1.0
        })
        .collect()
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
    let (a, b, c) = (values(k * m, 1), values(k * n, 2), values(m * n, 3));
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
    let (a, b, bias) = (round(values(m * k * batch, 4)), round(values(k * n * batch, 5)), round(values(m, 6)));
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
    let a = values(m * n, 7);
    let b = values(m * n, 8);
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
    let x: Vec<f32> = values(m * n, 9).iter().map(|v| v * 4.0).collect();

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

    let gamma = values(n, 10);
    let beta = values(n, 11);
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
    assert_eq!(unsafe { (driver().unwrap().cuMemFree_v2)(pin) }, CUDA_SUCCESS);
}

/// The half nearest a small float that has an exact half.
fn half(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = (b >> 16) & 0x8000;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    (sign | ((exp as u32) << 10) | ((b >> 13) & 0x3ff)) as u16
}
