//! zlocm-dnn's GEMMs on the process's rocBLAS (`rocblas.rs`): `miopen::CallGemm` and `CallGemmStridedBatched`
//! (`gemm_v2.cpp`), an RNN's input GEMM (`rnnocl.cpp`'s descriptor) and attention's batched GEMM
//! (`mha_common.hpp`), each bit for bit against a direct `rocblas_gemm_ex` / `rocblas_gemm_strided_batched_ex` call
//! with the arguments MIOpen passes. The convolution GEMM solvers are checked the same way in
//! dnn_conv_solvers.rs. Returns early, passing, without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/require.rs"]
mod require;
#[path = "common/rocblas_ref.rs"]
mod rocblas_ref;
#[path = "common/rocm.rs"]
mod rocm;

use dnn::*;
use rocblas_ref::{Rb, Rm, at};
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::cxx_api::{GemmDescriptor, call_gemm, call_gemm_strided_batched};
use zlocm_dnn::miopenTensorArgumentId_t::*;
use zlocm_dnn::*;

/// `count` elements of type `t` (float, half or bfloat16 bits) of non-negative values.
fn upload(t: miopenDataType_t::Type, count: usize, seed: u32) -> *mut c_void {
    let v: Vec<f32> = data(count, seed).into_iter().map(f32::abs).collect();
    match t {
        miopenDataType_t::miopenHalf => dev(&v.iter().map(|&x| num::half(x)).collect::<Vec<u16>>()),
        miopenDataType_t::miopenBFloat16 => dev(&v.iter().map(|&x| num::bf16(x)).collect::<Vec<u16>>()),
        _ => dev(&v),
    }
}

/// The bytes of `count` elements at `p`.
fn bytes(p: *mut c_void, count: usize, size: usize) -> Vec<u8> {
    peek::<u8>(p, count * size)
}

/// `miopen::CallGemm` and `CallGemmStridedBatched` with row-major descriptors (offsets, transposes, a nonzero beta,
/// deterministic) equal the `rocblas_gemm_ex` / `rocblas_gemm_strided_batched_ex` calls `gemm_v2.cpp` makes of them.
#[test]
fn call_gemm_matches_rocblas() {
    let Some(h) = handle() else { return };
    let rb = Rb::new();
    for t in [miopenDataType_t::miopenFloat, miopenDataType_t::miopenHalf, miopenDataType_t::miopenBFloat16] {
        let size = Rb::size(t);
        let (m, n, k, batch) = (37, 29, 45, 3);
        let (lda, ldb, ldc) = (m + 3, k + 1, n + 2);
        let (sa, sb, sc) = (k * lda, n * ldb, m * ldc);
        let (oa, ob, oc) = (5, 7, 2);
        let (a, b) = (upload(t, oa + batch * sa, 1), upload(t, ob + batch * sb, 2));
        let c0 = upload(t, oc + batch * sc, 3);
        let c0_host = bytes(c0, oc + batch * sc, size);
        for batched in [false, true] {
            // C = 1.5 * A^T * B^T + 0.5 * C, row-major.
            let mut g = GemmDescriptor::new(
                false,
                (true, true),
                (m, n, k),
                (lda, ldb, ldc),
                batch,
                (sa, sb, sc),
                (1.5, 0.5),
                t,
                true,
            );
            g.gfx90a_alt_impl = false;
            let (c, want) = (dev(&c0_host), dev(&c0_host));
            let s = unsafe {
                if batched {
                    call_gemm_strided_batched(h, g, a, oa, b, ob, c, oc, 1)
                } else {
                    call_gemm(h, g, a, oa, b, ob, c, oc, 1)
                }
            };
            ok(s);
            let rm =
                Rm { dtype: t, trans: (true, true), mnk: (m, n, k), ld: (lda, ldb, ldc), ab: (1.5, 0.5), flags: 0 };
            rb.atomics(0);
            let (pa, pb, pc) = (at(a, oa, size), at(b, ob, size), at(want, oc, size));
            if batched {
                rb.gemm_sb(rm, batch, (sa, sb, sc), pa, pb, pc)
            } else {
                rb.gemm(rm, pa, pb, pc)
            }
            rb.atomics(1);
            let count = oc + batch * sc;
            assert_eq!(bytes(c, count, size), bytes(want, count, size), "type {t}, batched {batched}");
            free(c);
            free(want);
        }
        for p in [a, b, c0] {
            free(p);
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// An RNN (ReLU, one layer, no bias, one step, no initial state) on non-negative data: y is its input GEMM, which
/// `rnnocl.cpp` makes with `GemmDescriptor{false, false, true, batch, hidden, input, input, input, hidden, 1, 0, 0,
/// 0, 1, 1, float, false}` into the zeroed reserve space; it equals that call on rocBLAS.
#[test]
fn rnn_gemm_matches_rocblas() {
    let Some(h) = handle() else { return };
    let (batch, input, hidden) = (6, 19, 23);
    let mut d = null_mut();
    ok(unsafe { miopenCreateRNNDescriptor(&mut d) });
    ok(unsafe {
        miopenSetRNNDescriptor_V2(
            d,
            hidden as i32,
            1,
            null_mut(),
            miopenRNNInputMode_t::miopenRNNlinear,
            miopenRNNDirectionMode_t::miopenRNNunidirection,
            miopenRNNMode_t::miopenRNNRELU,
            miopenRNNBiasMode_t::miopenRNNNoBias,
            miopenRNNAlgo_t::miopenRNNdefault,
            miopenDataType_t::miopenFloat,
        )
    });
    let (xd, yd) = (f32_tensor(&[batch, input]), f32_tensor(&[batch, hidden]));
    let hd = f32_tensor(&[1, batch, hidden]);
    let mut wsize = 0;
    ok(unsafe { miopenGetRNNParamsSize(h, d, xd, &mut wsize, miopenDataType_t::miopenFloat) });
    let mut ws_size = 0;
    ok(unsafe { miopenGetRNNWorkspaceSize(h, d, 1, &xd, &mut ws_size) });
    let ws = zeros::<u8>(ws_size);
    let (x, w) =
        (upload(miopenDataType_t::miopenFloat, batch * input, 4), upload(miopenDataType_t::miopenFloat, wsize / 4, 5));
    let y = zeros::<f32>(batch * hidden);
    ok(unsafe {
        miopenRNNForwardInference(
            h,
            d,
            1,
            &xd,
            x,
            hd,
            null_mut(),
            hd,
            null_mut(),
            hd,
            w,
            &yd,
            y,
            hd,
            null_mut(),
            hd,
            null_mut(),
            ws,
            ws_size,
        )
    });
    let rb = Rb::new();
    let want = zeros::<f32>(batch * hidden);
    let rm = Rm {
        dtype: miopenDataType_t::miopenFloat,
        trans: (false, true),
        mnk: (batch, hidden, input),
        ld: (input, input, hidden),
        ab: (1.0, 1.0),
        flags: 0,
    };
    rb.gemm(rm, x, w, want);
    assert_eq!(bytes(y, batch * hidden, 4), bytes(want, batch * hidden, 4));
    for p in [ws, x, w, y, want] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Attention's forward with unit scales and no dropout: O is its second GEMM, softmax(S) * V
/// (`mha_solver_forward.cpp`: `gemm(false, false, S, D, S, S, D, D, N * H, S * S, S * D, S * D, 1, ...)`, atomics
/// off), on the softmax the workspace holds after the softmax part (`mha_common.hpp`); it equals that call on rocBLAS.
#[test]
fn mha_gemm_matches_rocblas() {
    let Some(h) = handle() else { return };
    let (n, hh, s, dd) = (2, 3, 17, 24);
    let rows = n * hh * s;
    let shape = [n, hh, s, dd];
    let f = miopenDataType_t::miopenFloat;
    let mut args: Vec<(u32, miopenTensorDescriptor_t, *mut c_void)> = vec![];
    let mut add = |id: u32, t: miopenDataType_t::Type, lens: &[usize], p: *mut c_void| {
        args.push((id, tensor(t, lens), p));
        p
    };
    let q = add(miopenTensorMhaQ, f, &shape, upload(f, rows * dd, 6));
    let _k = add(miopenTensorMhaK, f, &shape, upload(f, rows * dd, 7));
    let v = add(miopenTensorMhaV, f, &shape, upload(f, rows * dd, 8));
    for id in [
        miopenTensorMhaDescaleQ,
        miopenTensorMhaDescaleK,
        miopenTensorMhaDescaleV,
        miopenTensorMhaDescaleS,
        miopenTensorMhaScaleS,
        miopenTensorMhaScaleO,
    ] {
        add(id, f, &[1, 1, 1, 1], dev(&[1.0f32]));
    }
    add(miopenTensorMhaDropoutProbability, f, &[1, 1, 1, 1], dev(&[0.0f32]));
    for id in [miopenTensorMhaDropoutSeed, miopenTensorMhaDropoutOffset] {
        add(id, miopenDataType_t::miopenInt64, &[1, 1, 1, 1], dev(&[0u64]));
    }
    let o = add(miopenTensorMhaO, f, &shape, zeros::<f32>(rows * dd));
    for id in [miopenTensorMhaAmaxO, miopenTensorMhaAmaxS] {
        add(id, f, &[1, 1, 1, 1], zeros::<f32>(1));
    }
    for id in [miopenTensorMhaM, miopenTensorMhaZInv] {
        add(id, f, &[n, hh, s, 1], zeros::<f32>(rows));
    }
    let _ = q;
    let mut desc = null_mut();
    ok(unsafe { miopenCreateMhaDescriptor(&mut desc) });
    ok(unsafe { miopenSetMhaDescriptor(desc, 1.0 / (dd as f32).sqrt()) });
    let ws_size = mha_workspace_c(false, &args).expect("workspace");
    let ws = zeros::<u8>(ws_size);
    ok(mha_run_c(h, desc, false, &args, ws, ws_size));
    // The softmax part follows the [rows, max(S, D)] float part, at 256-byte alignment.
    let sws = at(ws, (rows * s.max(dd) * 4).div_ceil(256) * 256, 1);
    let rb = Rb::new();
    let want = zeros::<f32>(rows * dd);
    let rm = Rm { dtype: f, trans: (false, false), mnk: (s, dd, s), ld: (s, dd, dd), ab: (1.0, 0.0), flags: 0 };
    rb.atomics(0);
    rb.gemm_sb(rm, n * hh, (s * s, s * dd, s * dd), sws, v, want);
    rb.atomics(1);
    assert_eq!(bytes(o, rows * dd, 4), bytes(want, rows * dd, 4));
    for (_, d, p) in args {
        unsafe { miopenDestroyTensorDescriptor(d) };
        free(p);
    }
    free(ws);
    free(want);
    ok(unsafe { miopenDestroy(h) });
}

/// hipBLASLt's matmul as `gemm_v2.cpp`'s `miopen_hipblasLt_gemm` makes it of a column-major problem (MIOpen's
/// row-major descriptor with A and B swapped): layouts of type `t`, batch attributes when `batch` > 1, float compute
/// and scale, the transposes, the default epilogue, no workspace, the first heuristic solution.
#[allow(clippy::too_many_arguments)]
fn lt_ref(
    t: zlocm_blas_sys::hipDataType::Type,
    (ta, tb): (bool, bool),
    (m, n, k): (usize, usize, usize),
    (lda, ldb, ldc): (usize, usize, usize),
    batch: usize,
    (sa, sb, sc): (usize, usize, usize),
    (alpha, beta): (f32, f32),
    (a, b, c): (*const c_void, *const c_void, *mut c_void),
) {
    use zlocm_blas::hipblaslt::*;
    use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
    use zlocm_blas_sys::hipblasLtMatrixLayoutAttribute_t::*;
    let mut h = null_mut();
    unsafe {
        assert_eq!(hipblasLtCreate(&mut h), 0);
        let mut l = [null_mut(); 4];
        let (ra, ca) = if ta { (k, m) } else { (m, k) };
        let (rb, cb) = if tb { (n, k) } else { (k, n) };
        for (i, (r, cc, ld)) in [(ra, ca, lda), (rb, cb, ldb), (m, n, ldc), (m, n, ldc)].into_iter().enumerate() {
            assert_eq!(hipblasLtMatrixLayoutCreate(&mut l[i], t, r as u64, cc as u64, ld as i64), 0);
            if batch > 1 {
                let (count, stride) = (batch as i32, [sa, sb, sc, sc][i] as i64);
                let cnt = (&raw const count).cast();
                assert_eq!(hipblasLtMatrixLayoutSetAttribute(l[i], HIPBLASLT_MATRIX_LAYOUT_BATCH_COUNT, cnt, 4), 0);
                let st = (&raw const stride).cast();
                assert_eq!(
                    hipblasLtMatrixLayoutSetAttribute(l[i], HIPBLASLT_MATRIX_LAYOUT_STRIDED_BATCH_OFFSET, st, 8),
                    0
                );
            }
        }
        let mut d = null_mut();
        assert_eq!(hipblasLtMatmulDescCreate(&mut d, 2, 0), 0);
        let (opa, opb, epi) = (if ta { 112i32 } else { 111 }, if tb { 112i32 } else { 111 }, 1i32);
        assert_eq!(hipblasLtMatmulDescSetAttribute(d, HIPBLASLT_MATMUL_DESC_TRANSA, (&raw const opa).cast(), 4), 0);
        assert_eq!(hipblasLtMatmulDescSetAttribute(d, HIPBLASLT_MATMUL_DESC_TRANSB, (&raw const opb).cast(), 4), 0);
        assert_eq!(hipblasLtMatmulDescSetAttribute(d, HIPBLASLT_MATMUL_DESC_EPILOGUE, (&raw const epi).cast(), 4), 0);
        let mut p = null_mut();
        assert_eq!(hipblasLtMatmulPreferenceCreate(&mut p), 0);
        let ws = 0usize;
        assert_eq!(hipblasLtMatmulPreferenceSetAttribute(p, 1, (&raw const ws).cast(), 8), 0);
        let mut res: zlocm_blas_sys::hipblasLtMatmulHeuristicResult_t = Default::default();
        let mut got = 0;
        assert_eq!(hipblasLtMatmulAlgoGetHeuristic(h, d, l[0], l[1], l[2], l[3], p, 1, &mut res, &mut got), 0);
        assert_eq!(got, 1);
        let ab = ((&raw const alpha).cast(), (&raw const beta).cast());
        let s =
            hipblasLtMatmul(h, d, ab.0, a, l[0], b, l[1], ab.1, c, l[2], c, l[3], &res.algo, null_mut(), 0, null_mut());
        assert_eq!(s, 0);
        for x in l {
            hipblasLtMatrixLayoutDestroy(x);
        }
        hipblasLtMatmulDescDestroy(d);
        hipblasLtMatmulPreferenceDestroy(p);
        hipblasLtDestroy(h);
    }
}

/// `miopen::CallGemm` and `CallGemmStridedBatched` with the hipBLASLt backend (ROCm 7.2.4's libMIOpen is built with
/// `MIOPEN_USE_HIPBLASLT`) equal the hipBLASLt matmul `gemm_v2.cpp` makes (`CallGemm` without the batch attributes).
#[test]
fn call_gemm_hipblaslt() {
    use zlocm_blas_sys::hipDataType::*;

    // Set up ROCm's library before its first use, in a process of this test's own.
    const LT_CHILD: &str = "ZLOCM_DNN_HIPBLASLT_CHILD";
    if std::env::var_os(LT_CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["call_gemm_hipblaslt", "--exact"])
            .env(LT_CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success(), "MIOpen hipBLASLt GEMM check failed: {status}");
        return;
    }
    let Some(h) = handle() else { return };
    rocm::blas();
    for (t, lt) in [(miopenDataType_t::miopenFloat, HIP_R_32F), (miopenDataType_t::miopenHalf, HIP_R_16F)] {
        let size = Rb::size(t);
        let (m, n, k, batch) = (21, 17, 13, 2);
        let (lda, ldb, ldc) = (k + 2, n + 1, n + 3);
        let (sa, sb, sc) = (m * lda, k * ldb, m * ldc);
        let (oa, ob, oc) = (3, 1, 4);
        let (a, b) = (upload(t, oa + batch * sa, 5), upload(t, ob + batch * sb, 6));
        let c0 = upload(t, oc + batch * sc, 7);
        let count = oc + batch * sc;
        let c0_host = bytes(c0, count, size);
        for batched in [false, true] {
            // Row-major C = 0.75 A B + 0.25 C.
            let g = GemmDescriptor::new(
                false,
                (false, false),
                (m, n, k),
                (lda, ldb, ldc),
                batch,
                (sa, sb, sc),
                (0.75, 0.25),
                t,
                false,
            );
            let (c, want) = (dev(&c0_host), dev(&c0_host));
            ok(unsafe {
                if batched {
                    call_gemm_strided_batched(h, g, a, oa, b, ob, c, oc, 2)
                } else {
                    call_gemm(h, g, a, oa, b, ob, c, oc, 2)
                }
            });
            // Column-major: A and B swapped, m and n swapped; the strides swapped in the batched call.
            let (strides, nb) = if batched { ((sb, sa, sc), batch) } else { ((sa, sb, sc), 1) };
            let ptrs = (at(b, ob, size).cast_const(), at(a, oa, size).cast_const(), at(want, oc, size));
            lt_ref(lt, (false, false), (n, m, k), (ldb, lda, ldc), nb, strides, (0.75, 0.25), ptrs);
            assert_eq!(bytes(c, count, size), bytes(want, count, size), "type {t}, batched {batched}");
            free(c);
            free(want);
        }
        for p in [a, b, c0] {
            free(p);
        }
    }
    ok(unsafe { miopenDestroy(h) });
}
