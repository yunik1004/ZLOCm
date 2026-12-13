//! zlocm's own hipBLASLt kernel (what cuBLASLt cannot compute as hipBLASLt does) against products computed on the
//! CPU: MX (VEC32_UE8M0) scales, gradient epilogues, 64-bit float and 8-bit integer products, the alpha vector of
//! the device pointer modes, the tensor-core kernel and its speed against cuBLASLt's; with hipBLASLt's checks of
//! preference attributes, scale and pointer modes and epilogue arguments, and `matmulIsTuned` as gfx950's library
//! answers it. Each test fails when there is no CUDA device or no cuBLASLt.

#[path = "common/require.rs"]
mod require;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_blas::hipblaslt::*;
use zlocm_blas_sys::hipDataType::*;
use zlocm_blas_sys::hipblasComputeType_t::*;
use zlocm_blas_sys::hipblasLtEpilogue_t::*;
use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
use zlocm_blas_sys::hipblasLtMatmulMatrixScale_t::*;
use zlocm_blas_sys::hipblasLtMatmulPreferenceAttributes_t::*;
use zlocm_blas_sys::hipblasOperation_t::*;
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_blas_sys::{
    hipDataType, hipblasLtHandle_t, hipblasLtMatmulAlgo_t, hipblasLtMatmulDesc_t, hipblasLtMatmulDescAttributes_t,
    hipblasLtMatrixLayout_t,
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

fn setup() -> Option<hipblasLtHandle_t> {
    if !context() {
        return None;
    }
    // ROCm's own hipBLASLt, whose algorithms zlocm's answers with.
    rocm::blas();
    let mut h = null_mut();
    match unsafe { hipblasLtCreate(&mut h) } {
        HIPBLAS_STATUS_SUCCESS => Some(h),
        s => require::missing(&format!("cuBLASLt (status {s})"), require::TOOLKIT),
    }
}

fn layout(ty: hipDataType::Type, rows: u64, cols: u64, ld: i64) -> hipblasLtMatrixLayout_t {
    let mut l = null_mut();
    ok!(hipblasLtMatrixLayoutCreate(&mut l, ty, rows, cols, ld));
    l
}

fn desc(compute: u32, scale: hipDataType::Type) -> hipblasLtMatmulDesc_t {
    let mut d = null_mut();
    ok!(hipblasLtMatmulDescCreate(&mut d, compute, scale));
    d
}

fn set_desc<T>(desc: hipblasLtMatmulDesc_t, attr: hipblasLtMatmulDescAttributes_t::Type, v: &T) {
    ok!(hipblasLtMatmulDescSetAttribute(desc, attr, (v as *const T).cast(), std::mem::size_of::<T>()));
}

/// zlocm's kernel as an algorithm (its index, `i32::MAX`, as the heuristic returns it).
fn own_algo() -> hipblasLtMatmulAlgo_t {
    let mut a = hipblasLtMatmulAlgo_t { data: [0; 16], max_workspace_bytes: 0 };
    a.data[..4].copy_from_slice(&i32::MAX.to_le_bytes());
    a
}

/// `hipblasLtMatmul` with D in C's place; `algo` None lets the library choose.
#[allow(clippy::too_many_arguments)]
fn matmul(
    h: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    [la, lb, lc]: [hipblasLtMatrixLayout_t; 3],
    alpha: *const c_void,
    beta: *const c_void,
    [a, b, c]: [u64; 3],
    algo: Option<&hipblasLtMatmulAlgo_t>,
) -> u32 {
    unsafe {
        hipblasLtMatmul(
            h,
            desc,
            alpha,
            a as *const c_void,
            la,
            b as *const c_void,
            lb,
            beta,
            c as *const c_void,
            lc,
            c as *mut c_void,
            lc,
            algo.map_or(null(), |a| a as *const _),
            null_mut(),
            0,
            null_mut(),
        )
    }
}

/// Values exact in every float type the tests use: eighths from -1 to 1.
fn eighths(n: usize, seed: u32) -> Vec<f32> {
    values_f32(n, seed).iter().map(|x| (x * 8.0).round() / 8.0).collect()
}

/// alpha op(A) op(B) + beta C on the CPU, column-major with leading dimensions the rows of the stored matrices.
#[allow(clippy::too_many_arguments)]
fn gemm(m: usize, n: usize, k: usize, ta: bool, tb: bool, a: &[f64], b: &[f64], alpha: f64) -> Vec<f64> {
    let at = |i: usize, p: usize| if ta { a[p + i * k] } else { a[i + p * m] };
    let bt = |p: usize, j: usize| if tb { b[j + p * n] } else { b[p + j * k] };
    (0..m * n).map(|q| alpha * (0..k).map(|p| at(q % m, p) * bt(p, q / m)).sum::<f64>()).collect()
}

fn close(got: &[f64], want: &[f64], tol: f64, what: &str) {
    assert_eq!(got.len(), want.len());
    for (q, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() <= tol * (1.0 + w.abs()), "{what} [{q}]: {g} not {w}");
    }
}

fn f64s(v: &[f32]) -> Vec<f64> {
    v.iter().map(|&x| f64::from(x)).collect()
}

/// An E4M3 byte of a value exact in the format.
fn e4m3(x: f32) -> u8 {
    if x == 0.0 {
        return 0;
    }
    let (s, v) = (u8::from(x < 0.0) << 7, x.abs());
    let e = v.log2().floor() as i32;
    if e < -6 {
        return s | (v * 512.0).round() as u8;
    }
    s | (((e + 7) as u8) << 3) | ((v / 2f32.powi(e) - 1.0) * 8.0).round() as u8
}

#[test]
fn preference_attributes_are_checked_as_rocblaslts() {
    let Some(h) = setup() else { return };
    let mut pref = null_mut();
    ok!(hipblasLtMatmulPreferenceCreate(&mut pref));
    // Any search mode is kept, as rocBLASLt's preference keeps it.
    let mode = 7u32;
    ok!(hipblasLtMatmulPreferenceSetAttribute(pref, HIPBLASLT_MATMUL_PREF_SEARCH_MODE, (&raw const mode).cast(), 4));
    let (mut back, mut n) = (0u32, 0usize);
    ok!(hipblasLtMatmulPreferenceGetAttribute(
        pref,
        HIPBLASLT_MATMUL_PREF_SEARCH_MODE,
        (&raw mut back).cast(),
        4,
        &mut n
    ));
    assert_eq!((back, n), (7, 4));
    let ws = 12345u64;
    ok!(hipblasLtMatmulPreferenceSetAttribute(
        pref,
        HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES,
        (&raw const ws).cast(),
        8
    ));
    let mut got = 0u64;
    ok!(hipblasLtMatmulPreferenceGetAttribute(
        pref,
        HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES,
        (&raw mut got).cast(),
        8,
        &mut n
    ));
    assert_eq!((got, n), (12345, 8));
    let invalid = |s| assert_eq!(s, HIPBLAS_STATUS_INVALID_VALUE);
    unsafe {
        invalid(hipblasLtMatmulPreferenceSetAttribute(pref, 99, (&raw const ws).cast(), 8));
        invalid(hipblasLtMatmulPreferenceSetAttribute(
            pref,
            HIPBLASLT_MATMUL_PREF_SEARCH_MODE,
            (&raw const mode).cast(),
            0,
        ));
        invalid(hipblasLtMatmulPreferenceSetAttribute(pref, HIPBLASLT_MATMUL_PREF_SEARCH_MODE, null(), 4));
        invalid(hipblasLtMatmulPreferenceSetAttribute(
            null_mut(),
            HIPBLASLT_MATMUL_PREF_SEARCH_MODE,
            (&raw const mode).cast(),
            4,
        ));
        invalid(hipblasLtMatmulPreferenceGetAttribute(pref, 99, (&raw mut got).cast(), 8, &mut n));
        invalid(hipblasLtMatmulPreferenceGetAttribute(
            pref,
            HIPBLASLT_MATMUL_PREF_SEARCH_MODE,
            (&raw mut back).cast(),
            0,
            &mut n,
        ));
    }
    ok!(hipblasLtMatmulPreferenceDestroy(pref));
    ok!(hipblasLtDestroy(h));
}

#[test]
fn scale_and_pointer_modes_and_epilogue_arguments_are_checked_as_rocblaslts() {
    let Some(h) = setup() else { return };
    let mut d = null_mut();
    // Alpha and beta are 32-bit or 64-bit floats or 32-bit integers.
    assert_eq!(
        unsafe { hipblasLtMatmulDescCreate(&mut d, HIPBLAS_COMPUTE_16F, HIP_R_16F) },
        HIPBLAS_STATUS_INVALID_VALUE
    );
    let d = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
    for mode in [
        HIPBLASLT_MATMUL_MATRIX_SCALE_VEC16_UE4M3,
        HIPBLASLT_MATMUL_MATRIX_SCALE_VEC128_32F,
        HIPBLASLT_MATMUL_MATRIX_SCALE_BLK128x128_32F,
    ] {
        let s = unsafe {
            hipblasLtMatmulDescSetAttribute(d, HIPBLASLT_MATMUL_DESC_A_SCALE_MODE, (&raw const mode).cast(), 4)
        };
        assert_eq!(s, HIPBLAS_STATUS_INVALID_VALUE, "scale mode {mode}");
    }
    set_desc(d, HIPBLASLT_MATMUL_DESC_B_SCALE_MODE, &HIPBLASLT_MATMUL_MATRIX_SCALE_VEC32_UE8M0);
    // Any pointer mode is kept.
    set_desc(d, HIPBLASLT_MATMUL_DESC_POINTER_MODE, &9u32);
    let mut back = 0u32;
    ok!(hipblasLtMatmulDescGetAttribute(d, HIPBLASLT_MATMUL_DESC_POINTER_MODE, (&raw mut back).cast(), 4, null_mut()));
    assert_eq!(back, 9);
    ok!(hipblasLtMatmulDescDestroy(d));

    let (m, n, k) = (8usize, 8usize, 8usize);
    let ls = [
        layout(HIP_R_32F, m as u64, k as u64, m as i64),
        layout(HIP_R_32F, k as u64, n as u64, k as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
    ];
    let data = [upload(&vec![0f32; m * k]), upload(&vec![0f32; k * n]), upload(&vec![0f32; m * n])];
    let (alpha, beta) = (1f32, 0f32);
    let (pa, pb) = ((&raw const alpha).cast(), (&raw const beta).cast());
    // A vector scale for A and a scalar one for B: "Scale A and Scale B must be both scalar, vector or block".
    let mixed = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
    let scales = upload(&[1f32; 8]);
    set_desc(mixed, HIPBLASLT_MATMUL_DESC_A_SCALE_MODE, &HIPBLASLT_MATMUL_MATRIX_SCALE_OUTER_VEC_32F);
    set_desc(mixed, HIPBLASLT_MATMUL_DESC_A_SCALE_POINTER, &scales);
    set_desc(mixed, HIPBLASLT_MATMUL_DESC_B_SCALE_POINTER, &scales);
    assert_eq!(matmul(h, mixed, ls, pa, pb, data, None), HIPBLAS_STATUS_INVALID_VALUE);
    // A bias epilogue without a bias, an aux one without E or with E's leading dimension and batch stride unset.
    let no_bias = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
    set_desc(no_bias, HIPBLASLT_MATMUL_DESC_EPILOGUE, &HIPBLASLT_EPILOGUE_RELU_BIAS);
    assert_eq!(matmul(h, no_bias, ls, pa, pb, data, None), HIPBLAS_STATUS_INVALID_VALUE);
    let aux = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
    set_desc(aux, HIPBLASLT_MATMUL_DESC_EPILOGUE, &HIPBLASLT_EPILOGUE_GELU_AUX);
    assert_eq!(matmul(h, aux, ls, pa, pb, data, None), HIPBLAS_STATUS_INVALID_VALUE);
    let e = upload(&vec![0f32; m * n]);
    set_desc(aux, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_POINTER, &e);
    assert_eq!(matmul(h, aux, ls, pa, pb, data, None), HIPBLAS_STATUS_INVALID_VALUE);
    set_desc(aux, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_LD, &(m as i64));
    assert_eq!(matmul(h, aux, ls, pa, pb, data, None), HIPBLAS_STATUS_SUCCESS);
    for d in [mixed, no_bias, aux] {
        ok!(hipblasLtMatmulDescDestroy(d));
    }
    for p in data.into_iter().chain([scales, e]) {
        free(p);
    }
    for l in ls {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }
    ok!(hipblasLtDestroy(h));
}

#[test]
fn mx_blocks_of_32_scale_fp8_as_hipblaslt_lays_them_out() {
    let Some(h) = setup() else { return };
    // A transposed (K contiguous) and B not: both scales are R x K/32 with the blocks contiguous.
    let (m, n, k) = (24usize, 16usize, 64usize);
    let blocks = k / 32;
    let (a, b) = (eighths(k * m, 1), eighths(k * n, 2));
    let sa: Vec<u8> = (0..m * blocks).map(|x| 124 + (x % 7) as u8).collect();
    let sb: Vec<u8> = (0..n * blocks).map(|x| 125 + (x % 5) as u8).collect();
    let pow = |e: u8| 2f64.powi(i32::from(e) - 127);
    // A[i, p] at p + i K, scale (i, p / 32) at i blocks + p / 32; B[p, j] at p + j K likewise.
    let want: Vec<f64> = (0..m * n)
        .map(|q| {
            let (i, j) = (q % m, q / m);
            (0..k)
                .map(|p| {
                    f64::from(a[p + i * k])
                        * pow(sa[i * blocks + p / 32])
                        * f64::from(b[p + j * k])
                        * pow(sb[j * blocks + p / 32])
                })
                .sum()
        })
        .collect();
    let d = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
    set_desc(d, HIPBLASLT_MATMUL_DESC_TRANSA, &HIPBLAS_OP_T);
    let (dsa, dsb) = (upload(&sa), upload(&sb));
    for (mode, ptr) in [
        (HIPBLASLT_MATMUL_DESC_A_SCALE_MODE, HIPBLASLT_MATMUL_DESC_A_SCALE_POINTER),
        (HIPBLASLT_MATMUL_DESC_B_SCALE_MODE, HIPBLASLT_MATMUL_DESC_B_SCALE_POINTER),
    ] {
        set_desc(d, mode, &HIPBLASLT_MATMUL_MATRIX_SCALE_VEC32_UE8M0);
        set_desc(d, ptr, if mode == HIPBLASLT_MATMUL_DESC_A_SCALE_MODE { &dsa } else { &dsb });
    }
    let ls = [
        layout(HIP_R_8F_E4M3, k as u64, m as u64, k as i64),
        layout(HIP_R_8F_E4M3, k as u64, n as u64, k as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
    ];
    let to8 = |v: &[f32]| upload(&v.iter().map(|&x| e4m3(x)).collect::<Vec<u8>>());
    let data = [to8(&a), to8(&b), upload(&vec![0f32; m * n])];
    let (alpha, beta) = (1f32, 0f32);
    assert_eq!(
        matmul(h, d, ls, (&raw const alpha).cast(), (&raw const beta).cast(), data, None),
        HIPBLAS_STATUS_SUCCESS
    );
    close(&f64s(&download::<f32>(data[2], m * n)), &want, 1e-6, "mx");
    free(data[0]);
    free(data[1]);
    ok!(hipblasLtMatmulDescDestroy(d));
    for l in ls {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }
    ok!(hipblasLtDestroy(h));
}

/// hipBLASLt's `_dgelu` (clients/common/include/testing_matmul.hpp).
fn dgelu(x: f64) -> f64 {
    let (k0, k1, k2, k3) = (0.0535161, 0.398942, 0.0356774, 0.797885);
    let p3 = x * x * x;
    let (x1, xx) = (k0 * p3 + k1 * x, k2 * p3 + k3 * x);
    let x2 = 4.0 / ((-xx).exp() + xx.exp()).powi(2);
    0.5 * xx.tanh() + x1 * x2 + 0.5
}

#[test]
fn gradient_epilogues_match_the_cpu() {
    let Some(h) = setup() else { return };
    let (m, n, k) = (40usize, 24usize, 36usize);
    let (a, b, c, e) = (eighths(m * k, 3), eighths(k * n, 4), eighths(m * n, 5), eighths(m * n, 6));
    let (alpha, beta) = (1.5f32, 0.5f32);
    let ls = [
        layout(HIP_R_32F, m as u64, k as u64, m as i64),
        layout(HIP_R_32F, k as u64, n as u64, k as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
    ];
    let prod: Vec<f64> = gemm(m, n, k, false, false, &f64s(&a), &f64s(&b), f64::from(alpha))
        .iter()
        .zip(&c)
        .map(|(p, &c)| p + f64::from(beta) * f64::from(c))
        .collect();
    let row_sums = |v: &[f64], rows: usize, cols: usize| {
        (0..rows).map(|i| (0..cols).map(|j| v[i + j * rows]).sum()).collect::<Vec<f64>>()
    };
    let de = upload(&e);
    let own = own_algo();
    for (mode, len) in [
        (HIPBLASLT_EPILOGUE_DGELU, 0),
        (HIPBLASLT_EPILOGUE_DGELU_BGRAD, m),
        (HIPBLASLT_EPILOGUE_BGRADA, m),
        (HIPBLASLT_EPILOGUE_BGRADB, n),
    ] {
        let d = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
        set_desc(d, HIPBLASLT_MATMUL_DESC_EPILOGUE, &mode);
        set_desc(d, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_POINTER, &de);
        set_desc(d, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_LD, &(m as i64));
        let bias = upload(&vec![0f32; m.max(n)]);
        set_desc(d, HIPBLASLT_MATMUL_DESC_BIAS_POINTER, &bias);
        let data = [upload(&a), upload(&b), upload(&c)];
        let s = matmul(h, d, ls, (&raw const alpha).cast(), (&raw const beta).cast(), data, Some(&own));
        assert_eq!(s, HIPBLAS_STATUS_SUCCESS, "epilogue {mode}");
        let got = f64s(&download::<f32>(data[2], m * n));
        let want: Vec<f64> = if mode == HIPBLASLT_EPILOGUE_DGELU || mode == HIPBLASLT_EPILOGUE_DGELU_BGRAD {
            prod.iter().zip(&e).map(|(p, &e)| dgelu(f64::from(e)) * p).collect()
        } else {
            prod.clone()
        };
        close(&got, &want, 1e-5, &format!("D of epilogue {mode}"));
        let sums = match mode {
            HIPBLASLT_EPILOGUE_DGELU_BGRAD => row_sums(&want, m, n),
            HIPBLASLT_EPILOGUE_BGRADA => row_sums(&f64s(&a), m, k),
            // B's columns: B^T's rows.
            _ => (0..n).map(|j| (0..k).map(|p| f64::from(b[p + j * k])).sum()).collect(),
        };
        let got_bias = f64s(&download::<f32>(bias, m.max(n)));
        close(&got_bias[..len], &sums[..len], 1e-5, &format!("bias of epilogue {mode}"));
        free(data[0]);
        free(data[1]);
        ok!(hipblasLtMatmulDescDestroy(d));
    }
    free(de);
    for l in ls {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }
    ok!(hipblasLtDestroy(h));
}

#[test]
fn f64_int8_and_device_alpha_vectors_match_the_cpu() {
    let Some(h) = setup() else { return };
    let (m, n, k) = (33usize, 17usize, 29usize);
    let own = own_algo();
    // 64-bit floats, B transposed.
    let (a, b, c) = (values(m * k, 7), values(n * k, 8), values(m * n, 9));
    let d = desc(HIPBLAS_COMPUTE_64F, HIP_R_64F);
    set_desc(d, HIPBLASLT_MATMUL_DESC_TRANSB, &HIPBLAS_OP_T);
    let ls = [
        layout(HIP_R_64F, m as u64, k as u64, m as i64),
        layout(HIP_R_64F, n as u64, k as u64, n as i64),
        layout(HIP_R_64F, m as u64, n as u64, m as i64),
    ];
    let (alpha, beta) = (0.75f64, -1.25f64);
    let data = [upload(&a), upload(&b), upload(&c)];
    assert_eq!(
        matmul(h, d, ls, (&raw const alpha).cast(), (&raw const beta).cast(), data, Some(&own)),
        HIPBLAS_STATUS_SUCCESS
    );
    let want: Vec<f64> = gemm(m, n, k, false, true, &a, &b, alpha).iter().zip(&c).map(|(p, c)| p + beta * c).collect();
    close(&download::<f64>(data[2], m * n), &want, 1e-12, "f64");
    free(data[0]);
    free(data[1]);
    ok!(hipblasLtMatmulDescDestroy(d));
    for l in ls {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }

    // 8-bit integers into 32-bit ones, alpha and beta 32-bit integers.
    let ints = |n, seed| xorshift(n, seed).iter().map(|x| (x % 255) as i32 - 127).collect::<Vec<i32>>();
    let (a, b, c) = (ints(m * k, 10), ints(k * n, 11), ints(m * n, 12));
    let d = desc(HIPBLAS_COMPUTE_32I, HIP_R_32I);
    let ls = [
        layout(HIP_R_8I, m as u64, k as u64, m as i64),
        layout(HIP_R_8I, k as u64, n as u64, k as i64),
        layout(HIP_R_32I, m as u64, n as u64, m as i64),
    ];
    let (alpha, beta) = (2i32, -3i32);
    let i8s = |v: &[i32]| upload(&v.iter().map(|&x| x as i8).collect::<Vec<i8>>());
    let data = [i8s(&a), i8s(&b), upload(&c)];
    assert_eq!(
        matmul(h, d, ls, (&raw const alpha).cast(), (&raw const beta).cast(), data, Some(&own)),
        HIPBLAS_STATUS_SUCCESS
    );
    let to = |v: &[i32]| v.iter().map(|&x| f64::from(x)).collect::<Vec<f64>>();
    let want: Vec<f64> = gemm(m, n, k, false, false, &to(&a), &to(&b), f64::from(alpha))
        .iter()
        .zip(&c)
        .map(|(p, &c)| p + f64::from(beta * c))
        .collect();
    close(&to(&download::<i32>(data[2], m * n)), &want, 0.0, "int8");
    free(data[0]);
    free(data[1]);
    ok!(hipblasLtMatmulDescDestroy(d));
    for l in ls {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }

    // Pointer mode device: hipBLASLt takes alpha as a vector of M on the device, beta from the host.
    let (a, b, c) = (eighths(m * k, 13), eighths(k * n, 14), eighths(m * n, 15));
    let alpha_vec: Vec<f32> = (0..m).map(|i| 0.5 + i as f32 / 4.0).collect();
    let d = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
    set_desc(d, HIPBLASLT_MATMUL_DESC_POINTER_MODE, &1u32);
    let ls = [
        layout(HIP_R_32F, m as u64, k as u64, m as i64),
        layout(HIP_R_32F, k as u64, n as u64, k as i64),
        layout(HIP_R_32F, m as u64, n as u64, m as i64),
    ];
    let dalpha = upload(&alpha_vec);
    let beta = 0.25f32;
    let data = [upload(&a), upload(&b), upload(&c)];
    assert_eq!(matmul(h, d, ls, dalpha as *const c_void, (&raw const beta).cast(), data, None), HIPBLAS_STATUS_SUCCESS);
    let want: Vec<f64> = gemm(m, n, k, false, false, &f64s(&a), &f64s(&b), 1.0)
        .iter()
        .enumerate()
        .map(|(q, p)| f64::from(alpha_vec[q % m]) * p + 0.25 * f64::from(c[q]))
        .collect();
    close(&f64s(&download::<f32>(data[2], m * n)), &want, 1e-6, "alpha vector");
    for p in [data[0], data[1], dalpha] {
        free(p);
    }
    ok!(hipblasLtMatmulDescDestroy(d));
    for l in ls {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }
    ok!(hipblasLtDestroy(h));
}

#[test]
fn tensor_core_kernel_matches_the_cpu_and_keeps_up_with_cublaslt() {
    let Some(h) = setup() else { return };
    let own = own_algo();
    // f16 and bf16, every transpose; D in floats, exact. Sizes of multiples of 8 take the fast path (cp.async and
    // ldmatrix), the others the general one; neither a multiple of the tiles, K not one of 32.
    let cases = [(HIP_R_16F, half as fn(f32) -> u16), (HIP_R_16BF, bf16 as fn(f32) -> u16)];
    for ((ty, enc), (m, n, k)) in
        cases.into_iter().flat_map(|c| [(c, (300usize, 260usize, 200usize)), (c, (296, 264, 200))])
    {
        for (ta, tb) in [(false, false), (true, false), (false, true), (true, true)] {
            let (a, b) = (eighths(m * k, 16), eighths(k * n, 17));
            let d = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
            set_desc(d, HIPBLASLT_MATMUL_DESC_TRANSA, &if ta { HIPBLAS_OP_T } else { HIPBLAS_OP_N });
            set_desc(d, HIPBLASLT_MATMUL_DESC_TRANSB, &if tb { HIPBLAS_OP_T } else { HIPBLAS_OP_N });
            let la =
                if ta { layout(ty, k as u64, m as u64, k as i64) } else { layout(ty, m as u64, k as u64, m as i64) };
            let lb =
                if tb { layout(ty, n as u64, k as u64, n as i64) } else { layout(ty, k as u64, n as u64, k as i64) };
            let ls = [la, lb, layout(HIP_R_32F, m as u64, n as u64, m as i64)];
            let up = |v: &[f32]| upload(&v.iter().map(|&x| enc(x)).collect::<Vec<u16>>());
            let data = [up(&a), up(&b), upload(&vec![0f32; m * n])];
            let (alpha, beta) = (1f32, 0f32);
            assert_eq!(
                matmul(h, d, ls, (&raw const alpha).cast(), (&raw const beta).cast(), data, Some(&own)),
                HIPBLAS_STATUS_SUCCESS
            );
            // The stored matrices: a is the op(A) values laid out as A is stored.
            let want = gemm(m, n, k, ta, tb, &f64s(&a), &f64s(&b), 1.0);
            close(
                &f64s(&download::<f32>(data[2], m * n)),
                &want,
                0.0,
                &format!("type {ty} {m}x{n}x{k} transposes {ta} {tb}"),
            );
            free(data[0]);
            free(data[1]);
            ok!(hipblasLtMatmulDescDestroy(d));
            for l in ls {
                ok!(hipblasLtMatrixLayoutDestroy(l));
            }
        }
    }

    // 4096^3 in f16 (f32 accumulation): the kernel's time against cuBLASLt's own choice.
    let s = 4096usize;
    let d = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
    let ls = [
        layout(HIP_R_16F, s as u64, s as u64, s as i64),
        layout(HIP_R_16F, s as u64, s as u64, s as i64),
        layout(HIP_R_16F, s as u64, s as u64, s as i64),
    ];
    let v: Vec<u16> = eighths(s * s, 18).iter().map(|&x| half(x)).collect();
    let data = [upload(&v), upload(&v), upload(&v)];
    let (alpha, beta) = (1f32, 0f32);
    let time = |algo: Option<&hipblasLtMatmulAlgo_t>| {
        let go = || {
            assert_eq!(
                matmul(h, d, ls, (&raw const alpha).cast(), (&raw const beta).cast(), data, algo),
                HIPBLAS_STATUS_SUCCESS
            )
        };
        go();
        let _ = download::<u8>(upload(&[0u8]), 1);
        let t = std::time::Instant::now();
        for _ in 0..10 {
            go();
        }
        let _ = download::<u8>(upload(&[0u8]), 1);
        t.elapsed().as_secs_f64() / 10.0
    };
    let (theirs, ours) = (time(None), time(Some(&own)));
    let tflops = |t: f64| 2.0 * (s as f64).powi(3) / t / 1e12;
    eprintln!(
        "4096^3 f16: cuBLASLt {:.1} TFLOP/s, zlocm's kernel {:.1} TFLOP/s ({:.2}x)",
        tflops(theirs),
        tflops(ours),
        ours / theirs
    );
    assert!(ours < 2.5 * theirs, "zlocm's kernel takes {ours:.4} s, cuBLASLt {theirs:.4} s");
    for p in data {
        free(p);
    }
    ok!(hipblasLtMatmulDescDestroy(d));
    for l in ls {
        ok!(hipblasLtMatrixLayoutDestroy(l));
    }
    ok!(hipblasLtDestroy(h));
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

/// `matmulIsTuned` is ROCm's hipBLASLt's answer on gfx950 (`rocblaslt_matmul_is_tuned`: 1 when TensileLite's best
/// solution for the problem, with alpha 1, beta 0 and 32 MiB of workspace, comes from an Equality table).
#[test]
fn matmul_is_tuned_answers_as_gfx950s_library() {
    let Some(h) = setup() else { return };
    let mut properties = Default::default();
    assert_eq!(unsafe { amdhip64::hipGetDevicePropertiesR0600(&mut properties, 0) }, 0);
    let cus = properties.multiProcessorCount;
    assert!(cus > 0);
    // When the table uses XCCG=-1, WorkgroupMappingXCCCheck requires the reported CU count to be a
    // multiple of the selected solution's XCC group count.
    let xcc = |groups| i32::from(cus % groups == 0);
    let is_tuned = |k: u64, lda: i64, epilogue: u32, set: &dyn Fn(hipblasLtMatmulDesc_t)| {
        let d = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
        set_desc(d, HIPBLASLT_MATMUL_DESC_TRANSA, &HIPBLAS_OP_T);
        set_desc(d, HIPBLASLT_MATMUL_DESC_EPILOGUE, &epilogue);
        set(d);
        let (la, lb, lc) = (
            layout(HIP_R_16F, k, 4096, lda),
            layout(HIP_R_16F, k, 4096, k as i64),
            layout(HIP_R_16F, 4096, 4096, 4096),
        );
        let r = unsafe { matmul_is_tuned(h, d, la, lb, lc, lc) };
        ok!(hipblasLtMatmulDescDestroy(d));
        for l in [la, lb, lc] {
            ok!(hipblasLtMatrixLayoutDestroy(l));
        }
        r
    };
    // The gfx950 tables have exact TN f16 4096 x 4096 solutions at K 8192 without activation (478703)
    // and at K 2048 with either default or ReLU epilogue (477819).
    let tuned = |k: u64, epilogue: u32| is_tuned(k, k as i64, epilogue, &|_| {});
    assert_eq!(tuned(8192, HIPBLASLT_EPILOGUE_DEFAULT), xcc(2));
    assert_eq!(tuned(8192, HIPBLASLT_EPILOGUE_RELU), 0);
    assert_eq!(tuned(2048, HIPBLASLT_EPILOGUE_RELU), xcc(16));
    assert_eq!(tuned(2048, HIPBLASLT_EPILOGUE_DEFAULT), xcc(16));
    assert_eq!(tuned(4096, HIPBLASLT_EPILOGUE_DEFAULT), 0);
    // The K 8192 solution loads A at offsets below 2^32 bytes: 256 columns of A's (BufferLoadOffsetLimitCheck).
    let lda = 1 << 23;
    assert_eq!(is_tuned(8192, lda - 8, HIPBLASLT_EPILOGUE_DEFAULT, &|_| {}), xcc(2));
    assert_eq!(is_tuned(8192, lda, HIPBLASLT_EPILOGUE_DEFAULT, &|_| {}), 0);
    // It does not output AmaxD (AmaxDCheck). Pointers are only tested for null.
    let amax = |d| set_desc(d, HIPBLASLT_MATMUL_DESC_AMAX_D_POINTER, &(0x1000usize as *const c_void));
    assert_eq!(is_tuned(8192, 8192, HIPBLASLT_EPILOGUE_DEFAULT, &amax), 0);
    // The exact NN f16 20 x 4096 solution is for K 1 (476384).
    let nn = |k: u64| {
        let d = desc(HIPBLAS_COMPUTE_32F, HIP_R_32F);
        let (la, lb, lc) =
            (layout(HIP_R_16F, 20, k, 20), layout(HIP_R_16F, k, 4096, k as i64), layout(HIP_R_16F, 20, 4096, 20));
        let r = unsafe { matmul_is_tuned(h, d, la, lb, lc, lc) };
        ok!(hipblasLtMatmulDescDestroy(d));
        for l in [la, lb, lc] {
            ok!(hipblasLtMatrixLayoutDestroy(l));
        }
        r
    };
    assert_eq!((nn(1), nn(2)), (xcc(8), 0));
    assert_eq!(unsafe { matmul_is_tuned(h, null_mut(), null_mut(), null_mut(), null_mut(), null_mut()) }, -1);
    ok!(hipblasLtDestroy(h));
}
