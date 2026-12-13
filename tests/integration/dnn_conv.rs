//! zlocm-dnn (`conv`): MIOpen convolutions on cuDNN against a CPU reference: forward, backward data and backward
//! weights through Find and algorithms and through solutions and Immediate; 1-, 2- and 3-dimensional, grouped,
//! strided, padded, dilated, transposed with output padding; NHWC strides, a strided filter, half precision, int8;
//! bias forward and backward; descriptors, output shapes, attributes and find modes. Fails without
//! a CUDA device or cuDNN.

#[path = "common/conv_ref.rs"]
mod conv_ref;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use conv_ref::*;
use dnn::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_dnn::*;

fn conv_desc(s: &Shape, mode: u32) -> miopenConvolutionDescriptor_t {
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    let i = |v: &[usize]| v.iter().map(|&x| x as i32).collect::<Vec<_>>();
    let (p, st, d) = (i(&s.pad), i(&s.stride), i(&s.dil));
    ok(unsafe { miopenInitConvolutionNdDescriptor(c, p.len() as i32, p.as_ptr(), st.as_ptr(), d.as_ptr(), mode) });
    ok(unsafe { miopenSetConvolutionGroupCount(c, s.g as i32) });
    c
}

fn workspace(bytes: usize) -> *mut c_void {
    zeros::<u8>(bytes)
}

/// Forward, backward data and backward weights of `s` through Find and the algorithm Find returns.
fn check_find(h: miopenHandle_t, s: &Shape, tol: f32) {
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w, dy) = (data(numel(&xl), 1), data(numel(&wl), 2), data(numel(&yl), 3));
    let (xd, wd, yd) = (f32_tensor(&xl), f32_tensor(&wl), f32_tensor(&yl));
    let c = conv_desc(s, miopenConvolutionMode_t::miopenConvolution);
    let mut dims = [0i32; 8];
    let mut nd = 0;
    ok(unsafe { miopenGetConvolutionNdForwardOutputDim(c, xd, wd, &mut nd, dims.as_mut_ptr()) });
    assert_eq!(dims[..nd as usize].iter().map(|&v| v as usize).collect::<Vec<_>>(), yl);
    let (xp, wp, yp) = (dev(&x), dev(&w), zeros::<f32>(numel(&yl)));
    let (one, zero) = (1f32, 0f32);
    // Forward.
    let mut ws = 0;
    ok(unsafe { miopenConvolutionForwardGetWorkSpaceSize(h, wd, xd, c, yd, &mut ws) });
    let wsp = workspace(ws);
    let mut perf = [miopenConvAlgoPerf_t::default(); 4];
    let mut got = 0;
    ok(unsafe {
        miopenFindConvolutionForwardAlgorithm(
            h,
            xd,
            xp,
            wd,
            wp,
            c,
            yd,
            yp,
            4,
            &mut got,
            perf.as_mut_ptr(),
            wsp,
            ws,
            true,
        )
    });
    assert!(got >= 1);
    let algo = unsafe { perf[0].__bindgen_anon_1.fwd_algo };
    ok(unsafe {
        miopenConvolutionForward(
            h,
            (&one as *const f32).cast(),
            xd,
            xp,
            wd,
            wp,
            c,
            algo,
            (&zero as *const f32).cast(),
            yd,
            yp,
            wsp,
            perf[0].memory,
        )
    });
    close(&peek::<f32>(yp, numel(&yl)), &ref_fwd(s, &x, &w), tol);
    // Backward data, with beta = 1 adding to what dx holds where MIOpen takes it (3 dimensions).
    let dyp = dev(&dy);
    let dx0 = data(numel(&xl), 4);
    let dxp = dev(&dx0);
    ok(unsafe { miopenConvolutionBackwardDataGetWorkSpaceSize(h, yd, wd, c, xd, &mut ws) });
    let wsp2 = workspace(ws);
    ok(unsafe {
        miopenFindConvolutionBackwardDataAlgorithm(
            h,
            yd,
            dyp,
            wd,
            wp,
            c,
            xd,
            dxp,
            4,
            &mut got,
            perf.as_mut_ptr(),
            wsp2,
            ws,
            false,
        )
    });
    let algo = unsafe { perf[0].__bindgen_anon_1.bwd_data_algo };
    ok(unsafe { cuda_copy(dxp, &dx0) });
    let bwd_data = |beta: &f32| unsafe {
        miopenConvolutionBackwardData(
            h,
            (&one as *const f32).cast(),
            yd,
            dyp,
            wd,
            wp,
            c,
            algo,
            (beta as *const f32).cast(),
            xd,
            dxp,
            wsp2,
            perf[0].memory,
        )
    };
    // 2-dimensional convolutions take alpha 1 and beta 0 only (MIOpen's `ValidateAlphaBeta`).
    let two_d = s.input.len() == 2;
    let r = bwd_data(&one);
    let want: Vec<f32> = if two_d {
        assert_eq!(r, miopenStatus_t::miopenStatusNotImplemented);
        ok(bwd_data(&zero));
        ref_bwd_data(s, &dy, &w)
    } else {
        ok(r);
        ref_bwd_data(s, &dy, &w).iter().zip(&dx0).map(|(a, b)| a + b).collect()
    };
    close(&peek::<f32>(dxp, numel(&xl)), &want, tol);
    // Backward weights.
    let dwp = zeros::<f32>(numel(&wl));
    ok(unsafe { miopenConvolutionBackwardWeightsGetWorkSpaceSize(h, yd, xd, c, wd, &mut ws) });
    let wsp3 = workspace(ws);
    ok(unsafe {
        miopenFindConvolutionBackwardWeightsAlgorithm(
            h,
            yd,
            dyp,
            xd,
            xp,
            c,
            wd,
            dwp,
            4,
            &mut got,
            perf.as_mut_ptr(),
            wsp3,
            ws,
            true,
        )
    });
    let algo = unsafe { perf[0].__bindgen_anon_1.bwd_weights_algo };
    ok(unsafe {
        miopenConvolutionBackwardWeights(
            h,
            (&one as *const f32).cast(),
            yd,
            dyp,
            xd,
            xp,
            c,
            algo,
            (&zero as *const f32).cast(),
            wd,
            dwp,
            wsp3,
            perf[0].memory,
        )
    });
    close(&peek::<f32>(dwp, numel(&wl)), &ref_bwd_weights(s, &dy, &x), tol);
    for p in [xp, wp, yp, dyp, dxp, dwp, wsp, wsp2, wsp3] {
        free(p);
    }
    unsafe {
        miopenDestroyConvolutionDescriptor(c);
        for d in [xd, wd, yd] {
            miopenDestroyTensorDescriptor(d);
        }
    }
}

unsafe fn cuda_copy(p: *mut c_void, v: &[f32]) -> u32 {
    let d = zlocm_cuda::driver().unwrap();
    unsafe { (d.cuMemcpy)(p as u64, v.as_ptr() as u64, size_of_val(v)) as u32 }
}

#[allow(clippy::too_many_arguments)]
fn shape2(
    n: usize,
    c: usize,
    k: usize,
    g: usize,
    hw: [usize; 2],
    r: [usize; 2],
    p: usize,
    s: usize,
    d: usize,
) -> Shape {
    Shape { n, c, k, g, input: hw.to_vec(), kernel: r.to_vec(), pad: vec![p; 2], stride: vec![s; 2], dil: vec![d; 2] }
}

#[test]
fn find_and_run_2d() {
    let Some(h) = handle() else { return };
    check_find(h, &shape2(2, 3, 4, 1, [7, 6], [3, 3], 1, 1, 1), 1e-4);
    check_find(h, &shape2(2, 6, 4, 2, [9, 8], [3, 2], 2, 2, 2), 1e-4);
    // Depthwise.
    check_find(h, &shape2(1, 4, 8, 4, [5, 5], [3, 3], 1, 1, 1), 1e-4);
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn find_and_run_1d_3d() {
    let Some(h) = handle() else { return };
    let s1 =
        Shape { n: 2, c: 3, k: 5, g: 1, input: vec![11], kernel: vec![3], pad: vec![1], stride: vec![2], dil: vec![1] };
    check_find(h, &s1, 1e-4);
    let s3 = Shape {
        n: 1,
        c: 2,
        k: 4,
        g: 2,
        input: vec![4, 5, 6],
        kernel: vec![2, 3, 3],
        pad: vec![1, 0, 1],
        stride: vec![1, 2, 1],
        dil: vec![1, 1, 2],
    };
    check_find(h, &s3, 1e-4);
    ok(unsafe { miopenDestroy(h) });
}

/// Each solution of each direction run with Immediate, the direct kernels' last.
#[test]
fn solutions_and_immediate() {
    let Some(h) = handle() else { return };
    let s = shape2(2, 4, 6, 2, [6, 7], [3, 3], 1, 1, 1);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w, dy) = (data(numel(&xl), 5), data(numel(&wl), 6), data(numel(&yl), 7));
    let (xd, wd, yd) = (f32_tensor(&xl), f32_tensor(&wl), f32_tensor(&yl));
    let c = conv_desc(&s, 0);
    let (xp, wp, dyp) = (dev(&x), dev(&w), dev(&dy));
    let (yp, dxp, dwp) = (zeros::<f32>(numel(&yl)), zeros::<f32>(numel(&xl)), zeros::<f32>(numel(&wl)));
    let want = (ref_fwd(&s, &x, &w), ref_bwd_data(&s, &dy, &w), ref_bwd_weights(&s, &dy, &x));
    for dir in 0..3 {
        let mut count = 0;
        ok(unsafe {
            match dir {
                0 => miopenConvolutionForwardGetSolutionCount(h, wd, xd, c, yd, &mut count),
                1 => miopenConvolutionBackwardDataGetSolutionCount(h, yd, wd, c, xd, &mut count),
                _ => miopenConvolutionBackwardWeightsGetSolutionCount(h, yd, xd, c, wd, &mut count),
            }
        });
        assert!(count >= 2, "cuDNN's and the direct kernels'");
        let mut sols = vec![miopenConvSolution_t::default(); count];
        let mut got = 0;
        ok(unsafe {
            match dir {
                0 => miopenConvolutionForwardGetSolution(h, wd, xd, c, yd, count, &mut got, sols.as_mut_ptr()),
                1 => miopenConvolutionBackwardDataGetSolution(h, yd, wd, c, xd, count, &mut got, sols.as_mut_ptr()),
                _ => miopenConvolutionBackwardWeightsGetSolution(h, yd, xd, c, wd, count, &mut got, sols.as_mut_ptr()),
            }
        });
        assert_eq!(got, count);
        assert_eq!(sols[count - 1].workspace_size, 0);
        for sol in &sols {
            let mut ws = usize::MAX;
            let id = sol.solution_id;
            ok(unsafe {
                match dir {
                    0 => miopenConvolutionForwardGetSolutionWorkspaceSize(h, wd, xd, c, yd, id, &mut ws),
                    1 => miopenConvolutionBackwardDataGetSolutionWorkspaceSize(h, yd, wd, c, xd, id, &mut ws),
                    _ => miopenConvolutionBackwardWeightsGetSolutionWorkspaceSize(h, yd, xd, c, wd, id, &mut ws),
                }
            });
            assert_eq!(ws, sol.workspace_size);
            ok(unsafe {
                match dir {
                    0 => miopenConvolutionForwardCompileSolution(h, wd, xd, c, yd, id),
                    1 => miopenConvolutionBackwardDataCompileSolution(h, yd, wd, c, xd, id),
                    _ => miopenConvolutionBackwardWeightsCompileSolution(h, yd, xd, c, wd, id),
                }
            });
            let wsp = workspace(ws);
            ok(unsafe {
                match dir {
                    0 => miopenConvolutionForwardImmediate(h, wd, wp, xd, xp, c, yd, yp, wsp, ws, id),
                    1 => miopenConvolutionBackwardDataImmediate(h, yd, dyp, wd, wp, c, xd, dxp, wsp, ws, id),
                    _ => miopenConvolutionBackwardWeightsImmediate(h, yd, dyp, xd, xp, c, wd, dwp, wsp, ws, id),
                }
            });
            let (got, want) = match dir {
                0 => (peek::<f32>(yp, numel(&yl)), &want.0),
                1 => (peek::<f32>(dxp, numel(&xl)), &want.1),
                _ => (peek::<f32>(dwp, numel(&wl)), &want.2),
            };
            close(&got, want, 1e-4);
            free(wsp);
        }
        // MIOpen 7.2.4's solver ids: the naive direct solver of the direction (zlocm's direct kernels), last.
        assert_eq!(sols[count - 1].solution_id, [85, 86, 87][dir]);
        // A solver of another direction (the naive direct ones), of another primitive (Softmax), no solver (10,
        // unused) or a direct solver gfx950's MIOpen does not apply (ConvOclDirectFwdGen, ConvAsm5x10u2v2b1,
        // ConvOclBwdWrW1x1: `conv_ocl_dir2Dfwdgen.cpp` and the like take gfx8 and gfx90x only) is refused, as MIOpen.
        for other in [[87u64, 85, 86][dir], 157, 10, [9u64, 6, 25][dir]] {
            let mut ws = 0;
            let r = unsafe {
                match dir {
                    0 => miopenConvolutionForwardGetSolutionWorkspaceSize(h, wd, xd, c, yd, other, &mut ws),
                    1 => miopenConvolutionBackwardDataGetSolutionWorkspaceSize(h, yd, wd, c, xd, other, &mut ws),
                    _ => miopenConvolutionBackwardWeightsGetSolutionWorkspaceSize(h, yd, xd, c, wd, other, &mut ws),
                }
            };
            assert_eq!(r, 3, "solver {other}");
        }
    }
    for p in [xp, wp, dyp, yp, dxp, dwp] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The solutions of a float NCHW problem without a find-db record, as MIOpen's WTI fallback ranks them on gfx950
/// (`GetSolutionsFallback`): the GEMM solver of the direction, the composable-kernel grouped solver (WTI 0.02) and the
/// naive one (WTI 0.01), by 10 / WTI ms; with the deterministic attribute the CK solvers do not apply.
#[test]
fn deterministic_solutions() {
    let Some(h) = handle() else { return };
    let s = shape2(3, 5, 7, 1, [9, 11], [3, 3], 1, 1, 1);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (xd, wd, yd) = (f32_tensor(&xl), f32_tensor(&wl), f32_tensor(&yl));
    let c = conv_desc(&s, 0);
    let ids = |dir: u32| {
        let mut sols = vec![miopenConvSolution_t::default(); 32];
        let mut got = 0;
        ok(unsafe {
            match dir {
                1 => miopenConvolutionBackwardDataGetSolution(h, yd, wd, c, xd, 32, &mut got, sols.as_mut_ptr()),
                _ => miopenConvolutionBackwardWeightsGetSolution(h, yd, xd, c, wd, 32, &mut got, sols.as_mut_ptr()),
            }
        });
        sols[..got].iter().map(|s| (s.solution_id, s.time)).collect::<Vec<_>>()
    };
    // GemmBwdRest's WTI (`gemm_bwd.cpp:107-155`): 3 GEMM runs (0.9 * 0.9) and 3 col2im (0.4 * 0.8);
    // GemmWrwUniversal's (`gemm_wrw.cpp:102-145`): 0.7, 3 runs, 3 im2col.
    let (bwd, wrw) =
        ((0.9f64 * 0.9 * 1.0 * (0.4 * 0.8)) as f32, (0.7 * (0.9f64 * 0.9) * 1.0 * 1.0 * (0.4 * 0.8)) as f32);
    assert_eq!(ids(1), [(97, 10.0 / bwd), (155, 500.0), (86, 1000.0)]);
    assert_eq!(ids(2), [(102, 10.0 / wrw), (156, 500.0), (87, 1000.0)]);
    let det_attr = miopenConvolutionAttrib_t::MIOPEN_CONVOLUTION_ATTRIB_DETERMINISTIC;
    ok(unsafe { miopenSetConvolutionAttribute(c, det_attr, 1) });
    assert_eq!(ids(1), [(97, 10.0 / bwd), (86, 1000.0)]);
    assert_eq!(ids(2), [(102, 10.0 / wrw), (87, 1000.0)]);
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn transposed() {
    let Some(h) = handle() else { return };
    // The reference's x (MIOpen's output y) [N, 6, 9, 8]; filter [K = 4 (MIOpen's input channels), 3, 3, 3].
    let s = shape2(2, 6, 4, 2, [9, 8], [3, 3], 1, 2, 1);
    let (big, wl, small) = (s.xl(), s.wl(), s.yl());
    let c = conv_desc(&s, miopenConvolutionMode_t::miopenTranspose);
    // Output padding makes (in - 1) * 2 + 3 - 2 + adj = 9 and 8 from 5 x 4: adj 0, 1.
    ok(unsafe { miopenSetTransposeConvOutputPadding(c, 0, 1) });
    let (ind, wd) = (f32_tensor(&small), f32_tensor(&wl));
    let mut dims = [0i32; 4];
    ok(unsafe {
        miopenGetConvolutionForwardOutputDim(c, ind, wd, &mut dims[0], &mut dims[1], &mut dims[2], &mut dims[3])
    });
    assert_eq!(dims.iter().map(|&v| v as usize).collect::<Vec<_>>(), big);
    let outd = f32_tensor(&big);
    let (inp, w, g) = (data(numel(&small), 11), data(numel(&wl), 12), data(numel(&big), 13));
    let (ip, wp, gp) = (dev(&inp), dev(&w), dev(&g));
    let op = zeros::<f32>(numel(&big));
    let (one, zero) = (1f32, 0f32);
    let (a, b) = ab(&one, &zero);
    let mut ws = 0;
    ok(unsafe { miopenConvolutionForwardGetWorkSpaceSize(h, wd, ind, c, outd, &mut ws) });
    let wsp = workspace(ws);
    let algo = find_fwd(h, ind, ip, wd, wp, c, outd, op, wsp, ws);
    ok(unsafe { miopenConvolutionForward(h, a, ind, ip, wd, wp, c, algo, b, outd, op, wsp, ws) });
    close(&peek::<f32>(op, numel(&big)), &ref_bwd_data(&s, &inp, &w), 1e-4);
    free(wsp);
    // Backward data: from the gradient of the output (big) to the input's (small).
    let dip = zeros::<f32>(numel(&small));
    ok(unsafe { miopenConvolutionBackwardDataGetWorkSpaceSize(h, outd, wd, c, ind, &mut ws) });
    let wsp = workspace(ws);
    let algo = find_bwd_data(h, outd, gp, wd, wp, c, ind, dip, wsp, ws);
    ok(unsafe { miopenConvolutionBackwardData(h, a, outd, gp, wd, wp, c, algo, b, ind, dip, wsp, ws) });
    close(&peek::<f32>(dip, numel(&small)), &ref_fwd(&s, &g, &w), 1e-4);
    free(wsp);
    // Backward weights.
    let dwp = zeros::<f32>(numel(&wl));
    ok(unsafe { miopenConvolutionBackwardWeightsGetWorkSpaceSize(h, outd, ind, c, wd, &mut ws) });
    let wsp = workspace(ws);
    let algo = find_bwd_weights(h, outd, gp, ind, ip, c, wd, dwp, wsp, ws);
    ok(unsafe { miopenConvolutionBackwardWeights(h, a, outd, gp, ind, ip, c, algo, b, wd, dwp, wsp, ws) });
    close(&peek::<f32>(dwp, numel(&wl)), &ref_bwd_weights(&s, &inp, &g), 1e-4);
    // Solutions of the transposed forward are backward-data solutions, run with Immediate.
    let mut count = 0;
    ok(unsafe { miopenConvolutionForwardGetSolutionCount(h, wd, ind, c, outd, &mut count) });
    let mut sols = vec![miopenConvSolution_t::default(); count];
    ok(unsafe { miopenConvolutionForwardGetSolution(h, wd, ind, c, outd, count, &mut count, sols.as_mut_ptr()) });
    let wsp2 = workspace(sols[0].workspace_size);
    ok(unsafe {
        miopenConvolutionForwardImmediate(
            h,
            wd,
            wp,
            ind,
            ip,
            c,
            outd,
            op,
            wsp2,
            sols[0].workspace_size,
            sols[0].solution_id,
        )
    });
    close(&peek::<f32>(op, numel(&big)), &ref_bwd_data(&s, &inp, &w), 1e-4);
    for p in [ip, wp, gp, op, dip, dwp, wsp, wsp2] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// NHWC strides for x and y and a filter with strides cuDNN cannot take (copied through the workspace).
#[test]
fn layouts() {
    let Some(h) = handle() else { return };
    let s = shape2(2, 4, 3, 1, [5, 6], [3, 3], 1, 1, 1);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w) = (data(numel(&xl), 21), data(numel(&wl), 22));
    let nhwc = |l: &[usize]| vec![l[1] * l[2] * l[3], 1, l[3] * l[1], l[1]];
    let to_nhwc = |v: &[f32], l: &[usize]| {
        let mut o = vec![0f32; v.len()];
        for n in 0..l[0] {
            for c in 0..l[1] {
                for i in 0..l[2] * l[3] {
                    o[(n * l[2] * l[3] + i) * l[1] + c] = v[(n * l[1] + c) * l[2] * l[3] + i];
                }
            }
        }
        o
    };
    let xd = strided(miopenDataType_t::miopenFloat, &xl, &nhwc(&xl));
    let yd = strided(miopenDataType_t::miopenFloat, &yl, &nhwc(&yl));
    // A filter padded in its last dimension (strides [C*3*4, 3*4, 4, 1], NCHW) with NHWC data: no solver of
    // gfx950's MIOpen takes mixed layouts (the naive ones want all NCHW or all NHWC).
    let wstr = vec![wl[1] * 12, 12, 4, 1];
    let wd = strided(miopenDataType_t::miopenFloat, &wl, &wstr);
    let c = conv_desc(&s, 0);
    let mut count = 0;
    let r = unsafe { miopenConvolutionForwardGetSolutionCount(h, wd, xd, c, yd, &mut count) };
    assert_eq!(r, miopenStatus_t::miopenStatusNotImplemented);
    let wd = strided(miopenDataType_t::miopenFloat, &wl, &nhwc(&wl));
    let (xp, wp, yp) = (dev(&to_nhwc(&x, &xl)), dev(&to_nhwc(&w, &wl)), zeros::<f32>(numel(&yl)));
    let mut ws = 0;
    ok(unsafe { miopenConvolutionForwardGetWorkSpaceSize(h, wd, xd, c, yd, &mut ws) });
    let wsp = workspace(ws + 4096);
    let (one, zero) = (1f32, 0f32);
    let (a, b) = ab(&one, &zero);
    let algo = find_fwd(h, xd, xp, wd, wp, c, yd, yp, wsp, ws + 4096);
    ok(unsafe { miopenConvolutionForward(h, a, xd, xp, wd, wp, c, algo, b, yd, yp, wsp, ws + 4096) });
    close(&peek::<f32>(yp, numel(&yl)), &to_nhwc(&ref_fwd(&s, &x, &w), &yl), 1e-4);
    for p in [xp, wp, yp, wsp] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn half_and_int8() {
    let Some(h) = handle() else { return };
    let s = shape2(2, 8, 8, 1, [6, 6], [3, 3], 1, 1, 1);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w) = (data(numel(&xl), 31), data(numel(&wl), 32));
    let xh: Vec<u16> = x.iter().map(|&v| num::half(v)).collect();
    let wh: Vec<u16> = w.iter().map(|&v| num::half(v)).collect();
    let xr: Vec<f32> = xh.iter().map(|&v| num::from_f16(v)).collect();
    let wr: Vec<f32> = wh.iter().map(|&v| num::from_f16(v)).collect();
    let t = miopenDataType_t::miopenHalf;
    let (xd, wd, yd) = (tensor(t, &xl), tensor(t, &wl), tensor(t, &yl));
    let c = conv_desc(&s, 0);
    let (xp, wp, yp) = (dev(&xh), dev(&wh), zeros::<u16>(numel(&yl)));
    let mut ws = 0;
    ok(unsafe { miopenConvolutionForwardGetWorkSpaceSize(h, wd, xd, c, yd, &mut ws) });
    let wsp = workspace(ws);
    let (one, zero) = (1f32, 0f32);
    let (a, b) = ab(&one, &zero);
    let algo = find_fwd(h, xd, xp, wd, wp, c, yd, yp, wsp, ws);
    ok(unsafe { miopenConvolutionForward(h, a, xd, xp, wd, wp, c, algo, b, yd, yp, wsp, ws) });
    let got: Vec<f32> = peek::<u16>(yp, numel(&yl)).iter().map(|&v| num::from_f16(v)).collect();
    close(&got, &ref_fwd(&s, &xr, &wr), 2e-2);
    // int8 data and filter, int32 output.
    let xi: Vec<i8> = (0..numel(&xl)).map(|i| ((i * 7) % 13) as i8 - 6).collect();
    let wi: Vec<i8> = (0..numel(&wl)).map(|i| ((i * 5) % 11) as i8 - 5).collect();
    let xd8 = tensor(miopenDataType_t::miopenInt8, &xl);
    let wd8 = tensor(miopenDataType_t::miopenInt8, &wl);
    let yd32 = tensor(miopenDataType_t::miopenInt32, &yl);
    let (xp8, wp8, yp32) = (dev(&xi), dev(&wi), zeros::<i32>(numel(&yl)));
    ok(unsafe { miopenConvolutionForwardGetWorkSpaceSize(h, wd8, xd8, c, yd32, &mut ws) });
    let wsp8 = workspace(ws);
    let algo = find_fwd(h, xd8, xp8, wd8, wp8, c, yd32, yp32, wsp8, ws);
    ok(unsafe { miopenConvolutionForward(h, a, xd8, xp8, wd8, wp8, c, algo, b, yd32, yp32, wsp8, ws) });
    let want = ref_fwd(
        &s,
        &xi.iter().map(|&v| v as f32).collect::<Vec<_>>(),
        &wi.iter().map(|&v| v as f32).collect::<Vec<_>>(),
    );
    let got: Vec<f32> = peek::<i32>(yp32, numel(&yl)).iter().map(|&v| v as f32).collect();
    close(&got, &want, 0.0);
    for p in [xp, wp, yp, wsp, xp8, wp8, yp32, wsp8] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn bias() {
    let Some(h) = handle() else { return };
    let yl = [2, 3, 4, 5];
    let y = data(numel(&yl), 41);
    let b = data(3, 42);
    let (yd, bd) = (f32_tensor(&yl), f32_tensor(&[1, 3, 1, 1]));
    let (yp, bp) = (dev(&y), dev(&b));
    let (one, zero) = (1f32, 0f32);
    let (a, z) = ab(&one, &zero);
    ok(unsafe { miopenConvolutionForwardBias(h, a, bd, bp, z, yd, yp) });
    let want: Vec<f32> = y.iter().enumerate().map(|(i, v)| v + b[(i / 20) % 3]).collect();
    close(&peek::<f32>(yp, y.len()), &want, 1e-6);
    let dbp = zeros::<f32>(3);
    ok(unsafe { miopenConvolutionBackwardBias(h, a, yd, yp, z, bd, dbp) });
    let mut db = [0f32; 3];
    for (i, v) in want.iter().enumerate() {
        db[(i / 20) % 3] += v;
    }
    close(&peek::<f32>(dbp, 3), &db, 1e-5);
    for p in [yp, bp, dbp] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn descriptors() {
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    ok(unsafe { miopenInitConvolutionDescriptor(c, miopenConvolutionMode_t::miopenGroupConv, 1, 2, 3, 4, 5, 6) });
    let (mut m, mut ph, mut pw, mut sh, mut sw, mut dh, mut dw) = (9, 0, 0, 0, 0, 0, 0);
    ok(unsafe { miopenGetConvolutionDescriptor(c, &mut m, &mut ph, &mut pw, &mut sh, &mut sw, &mut dh, &mut dw) });
    assert_eq!((m, ph, pw, sh, sw, dh, dw), (0, 1, 2, 3, 4, 5, 6), "group mode is plain convolution");
    let mut sd = 0;
    ok(unsafe { miopenGetConvolutionSpatialDim(c, &mut sd) });
    assert_eq!(sd, 2);
    let (mut p, mut s, mut d) = ([0; 2], [0; 2], [0; 2]);
    ok(unsafe {
        miopenGetConvolutionNdDescriptor(c, 2, &mut sd, p.as_mut_ptr(), s.as_mut_ptr(), d.as_mut_ptr(), &mut m)
    });
    assert_eq!((p, s, d), ([1, 2], [3, 4], [5, 6]));
    assert_eq!(
        unsafe {
            miopenGetConvolutionNdDescriptor(c, 3, &mut sd, p.as_mut_ptr(), s.as_mut_ptr(), d.as_mut_ptr(), &mut m)
        },
        7
    );
    ok(unsafe { miopenSetConvolutionGroupCount(c, 3) });
    let mut g = 0;
    ok(unsafe { miopenGetConvolutionGroupCount(c, &mut g) });
    assert_eq!(g, 3);
    // Find modes: 1..=7 but 4; the hidden setter takes any value.
    let mut f = 0;
    ok(unsafe { miopenGetConvolutionFindMode(c, &mut f) });
    assert_eq!(f, 5);
    ok(unsafe { miopenSetConvolutionFindMode(c, 1) });
    assert_eq!(unsafe { miopenSetConvolutionFindMode(c, 4) }, 3);
    let mut hf = 0;
    ok(unsafe { miopenHiddenGetConvolutionFindMode(c, &mut hf) });
    assert_eq!(hf, 1);
    ok(unsafe { miopenHiddenSetConvolutionFindMode(c, 2) });
    ok(unsafe { miopenGetConvolutionFindMode(c, &mut f) });
    assert_eq!(f, 2);
    // Attributes.
    use miopenConvolutionAttrib_t::*;
    let mut v = 9;
    ok(unsafe { miopenGetConvolutionAttribute(c, MIOPEN_CONVOLUTION_ATTRIB_FP16_ALT_IMPL, &mut v) });
    assert_eq!(v, -1);
    ok(unsafe { miopenSetConvolutionAttribute(c, MIOPEN_CONVOLUTION_ATTRIB_DETERMINISTIC, 1) });
    ok(unsafe { miopenGetConvolutionAttribute(c, MIOPEN_CONVOLUTION_ATTRIB_DETERMINISTIC, &mut v) });
    assert_eq!(v, 1);
    assert_eq!(unsafe { miopenSetConvolutionAttribute(c, MIOPEN_CONVOLUTION_ATTRIB_DETERMINISTIC, 2) }, 3);
    ok(unsafe { miopenGetConvolutionAttribute(c, MIOPEN_CONVOLUTION_ATTRIB_FP8_ROUNDING_MODE, &mut v) });
    assert_eq!(v, 1);
    assert_eq!(unsafe { miopenGetConvolutionAttribute(c, 7, &mut v) }, 3);
    // Transposed output padding: N-d form, wrong dimension count.
    let adj = [1, 1];
    ok(unsafe { miopenSetTransposeConvNdOutputPadding(c, 2, adj.as_ptr()) });
    assert_eq!(unsafe { miopenSetTransposeConvNdOutputPadding(c, 3, adj.as_ptr()) }, 7);
    // Bad values.
    assert_eq!(unsafe { miopenInitConvolutionDescriptor(c, 0, -1, 0, 1, 1, 1, 1) }, 3);
    assert_eq!(unsafe { miopenInitConvolutionDescriptor(c, 9, 0, 0, 1, 1, 1, 1) }, 3);
    // The composable-kernel backward-weights workspace: none by default for float, 4 bytes a filter element when
    // scaling.
    let (xd, yd, wd) = (f32_tensor(&[1, 4, 5, 5]), f32_tensor(&[1, 6, 5, 5]), f32_tensor(&[4, 6, 3, 3]));
    ok(unsafe { miopenInitConvolutionDescriptor(c, 0, 1, 1, 1, 1, 1, 1) });
    let mut size = 7;
    ok(unsafe { miopenConvolutionABBackwardWeightsGetWorkSpaceSize(0, xd, yd, wd, c, &mut size) });
    assert_eq!(size, 0);
    ok(unsafe { miopenConvolutionABBackwardWeightsGetWorkSpaceSize(1, xd, yd, wd, c, &mut size) });
    assert_eq!(size, 4 * 4 * 6 * 9);
    let _ = null::<u8>();
    ok(unsafe { miopenDestroyConvolutionDescriptor(c) });
}

/// The legacy and immediate calls' tensor checks, MIOpen's `ValidateTensors` (`convolutionocl.cpp:698-772`): null
/// buffers, x and y of different types (but an int8 x), the stride left of C not a multiple of the group count
/// (`miopenStatusBadParm`), and grouped problems in a layout other than NCHW, NHWC, NCDHW or NDHWC
/// (`miopenStatusInternalError`), each before an invoker or solver is looked up.
#[test]
fn validate_tensors_as_miopen() {
    let Some(h) = handle() else { return };
    use miopenDataType_t::*;
    const BAD_PARM: u32 = 3;
    const INTERNAL: u32 = 5;
    let s = |g| shape2(1, 4, 2, g, [4, 4], [1, 1], 0, 1, 1);
    let buf = zeros::<f32>(4096);
    let (wp, ws) = (buf, null_mut());
    let fwd = |c, xd, wd, yd, xp: *mut c_void, yp| unsafe {
        miopenConvolutionForward(h, null(), xd, xp, wd, wp, c, 0, null(), yd, yp, ws, 0)
    };
    let imm = |c, xd, wd, yd, xp: *mut c_void, yp| unsafe {
        miopenConvolutionForwardImmediate(h, wd, wp, xd, xp, c, yd, yp, ws, 0, 1)
    };
    let c1 = conv_desc(&s(1), 0);
    let (xd, wd) = (tensor(miopenFloat, &[1, 4, 4, 4]), tensor(miopenFloat, &[2, 4, 1, 1]));
    let (yf, yh) = (tensor(miopenFloat, &[1, 2, 4, 4]), tensor(miopenHalf, &[1, 2, 4, 4]));
    for call in [&fwd as &dyn Fn(_, _, _, _, _, _) -> u32, &imm] {
        assert_eq!(call(c1, xd, wd, yf, null_mut(), buf), BAD_PARM, "null x");
        assert_eq!(call(c1, xd, wd, yh, buf, buf), BAD_PARM, "x float, y half");
    }
    // Two groups: N's stride 65 (NCHW) is not a multiple of 2; W's stride 5 (NHWC) neither.
    let c2 = conv_desc(&s(2), 0);
    let w2 = tensor(miopenFloat, &[2, 2, 1, 1]);
    let x_odd = strided(miopenFloat, &[1, 4, 4, 4], &[65, 16, 4, 1]);
    let nhwc_odd = strided(miopenFloat, &[1, 4, 4, 4], &[81, 1, 20, 5]);
    for call in [&fwd as &dyn Fn(_, _, _, _, _, _) -> u32, &imm] {
        assert_eq!(call(c2, x_odd, w2, yf, buf, buf), BAD_PARM, "NCHW N stride");
        assert_eq!(call(c2, nhwc_odd, w2, yf, buf, buf), BAD_PARM, "NHWC W stride");
    }
    // One spatial dimension, two groups: no layout MIOpen knows.
    let mut c1d = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c1d) });
    let (p, st, d) = ([0], [1], [1]);
    ok(unsafe { miopenInitConvolutionNdDescriptor(c1d, 1, p.as_ptr(), st.as_ptr(), d.as_ptr(), 0) });
    ok(unsafe { miopenSetConvolutionGroupCount(c1d, 2) });
    let (x3, w3, y3) =
        (tensor(miopenFloat, &[1, 4, 8]), tensor(miopenFloat, &[2, 2, 1]), tensor(miopenFloat, &[1, 2, 8]));
    assert_eq!(fwd(c1d, x3, w3, y3, buf, buf), INTERNAL);
    assert_eq!(imm(c1d, x3, w3, y3, buf, buf), INTERNAL);
    free(buf);
}
