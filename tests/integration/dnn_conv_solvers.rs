//! zlocm-dnn (`conv::gfx950`, `conv::solve`, `conv::gemm`): MIOpen 7.2.4's convolution solvers on gfx950 and
//! zlocm's ports of their kernels. The solution lists, order, WTI times and workspaces of representative problems
//! against what MIOpen's sources give (cited at each), the GEMM solvers run with Immediate bit for bit against their
//! invokers' steps done here (im2col, the transposes and col2im on the CPU, each GEMM a direct rocBLAS call with
//! MIOpen's arguments), and `fft` bit for bit against a CPU port of its order (the composable-kernel solvers:
//! `dnn_conv_ck.rs`).
//! Fails without a CUDA device.

#[path = "common/conv_ref.rs"]
mod conv_ref;
#[path = "common/conv_solve.rs"]
mod conv_solve;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/rocblas_ref.rs"]
mod rocblas_ref;

use conv_ref::*;
use conv_solve::*;
use dnn::*;
use std::ptr::null_mut;
use zlocm_dnn::*;

/// The CNHW copy of NCHW `v` (`n` images of `c` channels, `[h_n, w_n]`) sampled at `stride` into `[h_c, w_c]`
/// (`transpose_NCHW2CNHW`).
fn to_cnhw(v: &[f32], n: usize, c: usize, nchw: (usize, usize), cnhw: (usize, usize), stride: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(c * n * cnhw.0 * cnhw.1);
    for ci in 0..c {
        for ni in 0..n {
            for hh in 0..cnhw.0 {
                for ww in 0..cnhw.1 {
                    out.push(v[((ni * c + ci) * nchw.0 + hh * stride) * nchw.1 + ww * stride]);
                }
            }
        }
    }
    out
}

/// NCHW `out` (zeros elsewhere) of CNHW `v` written at `stride` (`transpose_CNHW2NCHW`).
fn to_nchw(v: &[f32], n: usize, c: usize, nchw: (usize, usize), cnhw: (usize, usize), stride: usize) -> Vec<f32> {
    let mut out = vec![0.0; n * c * nchw.0 * nchw.1];
    let mut it = v.iter();
    for ci in 0..c {
        for ni in 0..n {
            for hh in 0..cnhw.0 {
                for ww in 0..cnhw.1 {
                    out[((ni * c + ci) * nchw.0 + hh * stride) * nchw.1 + ww * stride] = *it.next().unwrap();
                }
            }
        }
    }
    out
}

/// Col2Im3dU of image columns `col` (`MIOpenCol2Im3d.cpp`): each element sums, in float, the columns holding it,
/// depth, then height, then width ascending; half results above 65504 are 65504.
fn col2im(g: &G, t: T, col: &[f32], dx: &mut [f32]) {
    let (osp, fsp, isp) = (g.osp(), g.fsp(), g.isp());
    for (gid, out) in dx.iter_mut().enumerate().take(g.c * isp) {
        let (ch, pix) = (gid / isp, gid % isp);
        let at = G::split(pix, g.i);
        let im: Vec<usize> = (0..3).map(|d| at[d] + g.pad[d]).collect();
        let (mut lo, mut hi) = ([0usize; 3], [0usize; 3]);
        for d in 0..3 {
            let span = g.dil[d] * (g.f[d] - 1) + 1;
            lo[d] = if im[d] < span { 0 } else { (im[d] - span) / g.st[d] + 1 };
            hi[d] = g.o[d].min(im[d] / g.st[d] + 1);
        }
        let mut tmp = 0f32;
        for cz in lo[0]..hi[0] {
            for cy in lo[1]..hi[1] {
                for cx in lo[2]..hi[2] {
                    let rr = [im[0] - cz * g.st[0], im[1] - cy * g.st[1], im[2] - cx * g.st[2]];
                    if (0..3).all(|d| rr[d].is_multiple_of(g.dil[d])) {
                        let r = ((rr[0] / g.dil[0]) * g.f[1] + rr[1] / g.dil[1]) * g.f[2] + rr[2] / g.dil[2];
                        tmp += col[(ch * fsp + r) * osp + (cz * g.o[1] + cy) * g.o[2] + cx];
                    }
                }
            }
        }
        *out = if t == T::F16 && tmp > 65504.0 { 65504.0 } else { t.round(tmp) };
    }
}

/// The output of GEMM solver `id` as its invoker computes it (`gemm.cpp`, `gemm_bwd.cpp`, `gemm_wrw.cpp`): im2col,
/// the transposes, col2im and zeroing here, each GEMM a direct rocBLAS call with the descriptor
/// `CreateGemm*Descriptor*` gives (FP16 alternate implementation off forward, on backward: the attribute's default).
fn rocblas_model(g: &G, t: T, id: u64, x: &[f32], w: &[f32], dy: &[f32]) -> Vec<f32> {
    use rocblas_ref::{ALT_IMPL, Rb, Rm, at};
    let rb = Rb::new();
    let es = Rb::size(t.miopen());
    let (n, c, k, gc) = (g.n, g.c, g.k, g.g);
    let (isp, osp, fsp) = (g.isp(), g.osp(), g.fsp());
    let fwd = matches!(id, 88..=91);
    let flags = if t == T::F16 && !fwd { ALT_IMPL } else { 0 };
    let rm = |trans, mnk, ld, beta| Rm { dtype: t.miopen(), trans, mnk, ld, ab: (1.0, beta), flags };
    let im2col = |img: usize| -> Vec<f32> {
        let mut col = Vec::with_capacity(c * fsp * osp);
        for ci in 0..c {
            for r in 0..fsp {
                for pix in 0..osp {
                    col.push(g.im2col(x, img, ci, r, pix));
                }
            }
        }
        col
    };
    let (xp, wp, yp) = (t.upload(x), t.upload(w), t.upload(dy));
    let groups = |m: usize, nn: usize, kk: usize| (m * kk, kk * nn, m * nn);
    let out = match id {
        88 if gc == 1 => {
            let out = t.upload(&vec![0.0; n * k * osp]);
            rb.gemm_sb(rm((false, false), (k, isp, c), (c, isp, isp), 0.0), n, (0, c * isp, k * isp), wp, xp, out);
            let v = t.download(out, n * k * osp);
            free(out);
            v
        }
        96 if gc == 1 => {
            let out = t.upload(&vec![0.0; n * c * isp]);
            rb.gemm_sb(rm((true, false), (c, isp, k), (c, isp, isp), 0.0), n, (0, k * isp, c * isp), wp, yp, out);
            let v = t.download(out, n * c * isp);
            free(out);
            v
        }
        88 | 91 => {
            let out = t.upload(&vec![0.0; n * k * osp]);
            for img in 0..n {
                let (b, col) = if id == 88 {
                    (at(xp, img * c * isp, es), None)
                } else {
                    let p = t.upload(&im2col(img));
                    (p, Some(p))
                };
                let (m, nn, kk) = (k / gc, osp, c / gc * fsp);
                let (o, gm) = (at(out, img * k * osp, es), rm((false, false), (m, nn, kk), (kk, nn, nn), 0.0));
                if gc > 1 {
                    rb.gemm_sb(gm, gc, groups(m, nn, kk), wp, b, o)
                } else {
                    rb.gemm(gm, wp, b, o)
                }
                if let Some(p) = col {
                    free(p);
                }
            }
            let v = t.download(out, n * k * osp);
            free(out);
            v
        }
        90 => {
            let (ih, iw, oh, ow) = (g.i[1], g.i[2], g.o[1], g.o[2]);
            let xt = t.upload(&to_cnhw(x, n, c, (ih, iw), (oh, ow), g.st[1]));
            let yt = t.upload(&vec![0.0; k * n * osp]);
            rb.gemm(rm((false, false), (k, n * osp, c), (c, n * osp, n * osp), 0.0), wp, xt, yt);
            let v = to_nchw(&t.download(yt, k * n * osp), n, k, (oh, ow), (oh, ow), 1);
            free(xt);
            free(yt);
            v
        }
        95 => {
            let (ih, iw, oh, ow) = (g.i[1], g.i[2], g.o[1], g.o[2]);
            let yt = t.upload(&to_cnhw(dy, n, k, (oh, ow), (oh, ow), 1));
            let xt = t.upload(&vec![0.0; c * n * osp]);
            rb.gemm(rm((true, false), (c, n * osp, k), (c, n * osp, n * osp), 0.0), wp, yt, xt);
            let v = to_nchw(&t.download(xt, c * n * osp), n, c, (ih, iw), (oh, ow), g.st[1]);
            free(xt);
            free(yt);
            v
        }
        96 => {
            let out = t.upload(&vec![0.0; n * c * isp]);
            let (m, nn, kk) = (c / gc, isp, k / gc);
            for img in 0..n {
                let gm = rm((true, false), (m, nn, kk), (m, nn, nn), 0.0);
                let (b, o) = (at(yp, img * k * osp, es), at(out, img * c * isp, es));
                rb.gemm_sb(gm, gc, groups(m, nn, kk), wp, b, o);
            }
            let v = t.download(out, n * c * isp);
            free(out);
            v
        }
        97 => {
            let mut dx = vec![0.0; n * c * isp];
            let colp = t.upload(&vec![0.0; c * fsp * osp]);
            let (m, nn, kk) = (c / gc * fsp, osp, k / gc);
            for img in 0..n {
                let gm = rm((true, false), (m, nn, kk), (m, nn, nn), 0.0);
                let b = at(yp, img * k * osp, es);
                if gc > 1 {
                    rb.gemm_sb(gm, gc, groups(m, nn, kk), wp, b, colp)
                } else {
                    rb.gemm(gm, wp, b, colp)
                }
                col2im(g, t, &t.download(colp, c * fsp * osp), &mut dx[img * c * isp..(img + 1) * c * isp]);
            }
            free(colp);
            dx
        }
        _ => {
            let out = t.upload(&vec![0.0; k * (c / gc) * fsp]);
            let (m, nn, kk) = (k / gc, c / gc * fsp, osp);
            let gm = rm((false, true), (m, nn, kk), (kk, kk, nn), 1.0);
            for img in 0..n {
                let (a, col) = (at(yp, img * k * osp, es), (id == 102).then(|| t.upload(&im2col(img))));
                let b = col.unwrap_or_else(|| at(xp, img * c * isp, es));
                if gc > 1 {
                    rb.gemm_sb(gm, gc, groups(m, nn, kk), a, b, out)
                } else {
                    rb.gemm(gm, a, b, out)
                }
                if let Some(p) = col {
                    free(p);
                }
            }
            let v = t.download(out, k * (c / gc) * fsp);
            free(out);
            v
        }
    };
    for p in [xp, wp, yp] {
        free(p);
    }
    out
}

/// Runs solver `id` of direction `dir` with Immediate on the problem and compares the output with `rocblas_model`'s
/// bits;
/// also checks the solver is among the problem's solutions with the workspace `want_ws`.
fn check_gemm(h: miopenHandle_t, s: &Shape, t: T, dir: usize, id: u64, want_ws: usize) {
    let g = G::of(s);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let rnd = |n: usize, seed: u32| num::values_f32(n, seed).into_iter().map(|v| t.round(v)).collect::<Vec<_>>();
    let (x, w, dy) = (rnd(numel(&xl), 1 + dir as u32), rnd(numel(&wl), 7), rnd(numel(&yl), 13));
    let (xd, wd, yd) = (tensor(t.miopen(), &xl), tensor(t.miopen(), &wl), tensor(t.miopen(), &yl));
    let c = conv_desc(s);
    let mut ws = usize::MAX;
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardGetSolutionWorkspaceSize(h, wd, xd, c, yd, id, &mut ws),
            1 => miopenConvolutionBackwardDataGetSolutionWorkspaceSize(h, yd, wd, c, xd, id, &mut ws),
            _ => miopenConvolutionBackwardWeightsGetSolutionWorkspaceSize(h, yd, xd, c, wd, id, &mut ws),
        }
    });
    assert_eq!(ws, want_ws, "workspace of solver {id}");
    let (xp, wp, yp) = (t.upload(&x), t.upload(&w), t.upload(&dy));
    let wsp = if ws > 0 { zeros::<u8>(ws) } else { null_mut() };
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardImmediate(h, wd, wp, xd, xp, c, yd, yp, wsp, ws, id),
            1 => miopenConvolutionBackwardDataImmediate(h, yd, yp, wd, wp, c, xd, xp, wsp, ws, id),
            _ => miopenConvolutionBackwardWeightsImmediate(h, yd, yp, xd, xp, c, wd, wp, wsp, ws, id),
        }
    });
    let got = match dir {
        0 => t.download(yp, dy.len()),
        1 => t.download(xp, x.len()),
        _ => t.download(wp, w.len()),
    };
    let want = rocblas_model(&g, t, id, &x, &w, &dy);
    let bits = |v: &[f32]| v.iter().map(|f| f.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&got), bits(&want), "solver {id}");
    close(&got, &[ref_fwd(s, &x, &w), ref_bwd_data(s, &dy, &w), ref_bwd_weights(s, &dy, &x)][dir], 2e-2);
    for p in [xp, wp, yp] {
        free(p);
    }
    if !wsp.is_null() {
        free(wsp);
    }
}

/// The GEMM solvers on rocBLAS, bit for bit against direct rocBLAS calls, with MIOpen's workspaces (`GemmFwdRest::GetWorkspaceSize`,
/// `gemm.cpp:820-859`: C/g x filter x output pixels x g elements; `GemmFwd1x1_0_2`, `gemm.cpp:185-222`: x and y
/// transposed; `GemmBwdRest`, `gemm_bwd.cpp:542-582`; `GemmBwd1x1_stride2`, `gemm_bwd.cpp:157-195`;
/// `GemmWrwUniversal`, `gemm_wrw.cpp:302-335`).
#[test]
fn gemm_solvers_bitwise() {
    let Some(h) = handle() else { return };
    for t in [T::F32, T::F16] {
        let es = if t == T::F32 { 4 } else { 2 };
        // GemmFwdRest (91), grouped, padded, strided, dilated; 1x1 (88); 1x1 stride 2 (90).
        let s = shape(2, 4, 6, 2, &[7, 6], &[3, 2], 1, 2, 2);
        check_gemm(h, &s, t, 0, 91, 2 * 3 * 2 * numel(&s.out()) * 2 * es);
        check_gemm(h, &shape(3, 5, 4, 1, &[4, 5], &[1, 1], 0, 1, 1), t, 0, 88, 0);
        let s = shape(2, 3, 4, 1, &[5, 6], &[1, 1], 0, 2, 1);
        check_gemm(h, &s, t, 0, 90, (2 * 3 * 9 + 2 * 4 * 9) * es);
        // GemmBwdRest (97) with overlapping, strided and dilated taps; 3 dimensions; 1x1 stride 1 (96), stride 2 (95).
        let s = shape(2, 4, 6, 2, &[7, 6], &[3, 3], 2, 2, 2);
        check_gemm(h, &s, t, 1, 97, 2 * 9 * numel(&s.out()) * 2 * es);
        let s = shape(1, 2, 3, 1, &[3, 4, 5], &[2, 2, 3], 1, 1, 1);
        check_gemm(h, &s, t, 1, 97, 2 * 12 * numel(&s.out()) * es);
        check_gemm(h, &shape(2, 5, 3, 1, &[4, 4], &[1, 1], 0, 1, 1), t, 1, 96, 0);
        let s = shape(2, 3, 4, 1, &[5, 6], &[1, 1], 0, 2, 1);
        check_gemm(h, &s, t, 1, 95, (2 * 3 * 9 + 2 * 4 * 9) * es);
        // GemmWrwUniversal (102), GemmWrw1x1_stride1 (101).
        let s = shape(3, 4, 6, 2, &[6, 7], &[3, 3], 1, 1, 1);
        check_gemm(h, &s, t, 2, 102, es * 2 * numel(&s.out()) * 9 * 2);
        check_gemm(h, &shape(3, 4, 5, 1, &[3, 4], &[1, 1], 0, 1, 1), t, 2, 101, 0);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Runs GEMM solver `id` with Immediate on the int8 problem `s` into output type `ty` (float or int32) and compares
/// the output with the exact integer convolution's bits (rocBLAS's int8 GEMMs sum in int32, so every summation
/// order gives them; the float output is each sum rounded once); checks the solver's workspace `want_ws`.
fn check_gemm_int8(h: miopenHandle_t, s: &Shape, ty: miopenDataType_t::Type, id: u64, want_ws: usize) {
    use miopenDataType_t::*;
    let g = G::of(s);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let i8s = |n: usize, seed: u32| -> Vec<i8> {
        num::values_f32(n, seed).into_iter().map(|v| (v * 127.0).round().clamp(-128.0, 127.0) as i8).collect()
    };
    let (x, w) = (i8s(numel(&xl), 3), i8s(numel(&wl), 5));
    let (xd, wd, yd) = (tensor(miopenInt8, &xl), tensor(miopenInt8, &wl), tensor(ty, &yl));
    let c = conv_desc(s);
    let mut ws = usize::MAX;
    ok(unsafe { miopenConvolutionForwardGetSolutionWorkspaceSize(h, wd, xd, c, yd, id, &mut ws) });
    assert_eq!(ws, want_ws, "workspace of solver {id}");
    let (xp, wp, yp) = (dev(&x), dev(&w), zeros::<u32>(numel(&yl)));
    let guard = [0xa7u8; 256];
    let wsp = if ws > 0 {
        let mut storage = vec![0; ws];
        storage.extend_from_slice(&guard);
        dev(&storage)
    } else {
        null_mut()
    };
    ok(unsafe { miopenConvolutionForwardImmediate(h, wd, wp, xd, xp, c, yd, yp, wsp, ws, id) });
    let got = peek::<u32>(yp, numel(&yl));
    let xf: Vec<f32> = x.iter().map(|&v| f32::from(v)).collect();
    let (cg, kg, fsp, osp) = (g.c / g.g, g.k / g.g, g.fsp(), g.osp());
    let mut want = Vec::with_capacity(got.len());
    for n in 0..g.n {
        for k in 0..g.k {
            for pix in 0..osp {
                let mut acc = 0i32;
                for ci in 0..cg {
                    for r in 0..fsp {
                        let xv = g.im2col(&xf, n, k / kg * cg + ci, r, pix) as i32;
                        acc += xv * i32::from(w[(k * cg + ci) * fsp + r]);
                    }
                }
                want.push(if ty == miopenFloat { (acc as f32).to_bits() } else { acc as u32 });
            }
        }
    }
    assert_eq!(got, want, "solver {id}, output type {ty}");
    for p in [xp, wp, yp] {
        free(p);
    }
    if !wsp.is_null() {
        assert_eq!(peek::<u8>(rocblas_ref::at(wsp, ws, 1), guard.len()), guard, "solver {id} workspace guard");
        free(wsp);
    }
    for d in [xd, wd, yd] {
        ok(unsafe { miopenDestroyTensorDescriptor(d) });
    }
    ok(unsafe { miopenDestroyConvolutionDescriptor(c) });
}

/// The int8 forward GEMM solvers on rocBLAS (int8 in, int32 compute and output, then MIOpen's cast into a float
/// output), with MIOpen's workspaces: `GemmFwd1x1_0_1_int8` (89, `gemm.cpp:449-486`: C x output pixels bytes),
/// `GemmFwd1x1_0_2` (90, `gemm.cpp:185-222`: the input transposed twice and the int32 output, at a whole int32
/// element), `GemmFwdRest` (91,
/// `gemm.cpp:820-859`: twice the columns), grouped and not.
#[test]
fn gemm_int8_bitwise() {
    use miopenDataType_t::*;
    let Some(h) = handle() else { return };
    for ty in [miopenFloat, miopenInt32] {
        check_gemm_int8(h, &shape(3, 5, 4, 1, &[4, 5], &[1, 1], 0, 1, 1), ty, 89, 5 * 20);
        let s = shape(2, 3, 4, 1, &[5, 6], &[1, 1], 0, 2, 1);
        check_gemm_int8(h, &s, ty, 90, 2 * 2 * 3 * 9 + 2 * 4 * 9 * 4);
        let s = shape(2, 4, 6, 2, &[5, 6], &[1, 1], 0, 2, 1);
        check_gemm_int8(h, &s, ty, 90, 2 * 2 * 4 * 9 + 2 * 6 * 9 * 4);
        // N C pixels odd (27): the int32 output starts at the next whole element past the doubled input (MIOpen's
        // overlaps its last 2 bytes), the workspace 2 bytes more than MIOpen's.
        let s = shape(1, 3, 4, 1, &[5, 6], &[1, 1], 0, 2, 1);
        check_gemm_int8(h, &s, ty, 90, (2 * 3 * 9usize).next_multiple_of(4) + 4 * 9 * 4);
        let s = shape(2, 3, 4, 1, &[6, 5], &[3, 3], 1, 1, 1);
        check_gemm_int8(h, &s, ty, 91, 2 * 3 * 9 * numel(&s.out()));
        let s = shape(2, 4, 6, 2, &[7, 6], &[3, 2], 1, 2, 2);
        check_gemm_int8(h, &s, ty, 91, 2 * 2 * 6 * numel(&s.out()) * 2);
        // 1x1 stride 1 grouped: GemmFwd1x1_0_1_int8 takes one group only, so GemmFwdRest.
        let s = shape(2, 4, 6, 2, &[3, 4], &[1, 1], 0, 1, 1);
        check_gemm_int8(h, &s, ty, 91, 2 * 2 * numel(&s.out()) * 2);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// `MultiBufferWorkspaceTraits` (`buffer_info.cpp:151-170`): sizes padded to 256 bytes.
fn mb(sizes: &[usize]) -> usize {
    sizes.iter().map(|s| s.div_ceil(256) * 256).sum()
}

/// The WTI fallback's lists without TunaNet's model files (the test binary's system database has none): dynamic
/// applicable solvers with a WTI, by 10 / WTI ms (`convolutionocl.cpp:966-1006`).
#[test]
fn fallback_lists() {
    let Some(h) = handle() else { return };
    let (f32_, f16_) = (miopenDataType_t::miopenFloat, miopenDataType_t::miopenHalf);
    // Float NCHW 3x3: GemmFwdRest (WTI 0.9^2 runs x 0.4 x 0.8 im2col), CK grouped forward (0.02, workspace for the
    // NCHW <-> NHWC transposes), naive (0.01).
    let s = shape(2, 8, 16, 1, &[10, 10], &[3, 3], 1, 1, 1);
    let gemm = (0.9f64 * 0.9 * 1.0 * (0.4 * 0.8)) as f32;
    let ck_ws = mb(&[2 * 8 * 100 * 4, 16 * 8 * 9 * 4, 2 * 16 * 100 * 4]);
    assert_eq!(
        solutions(h, &s, f32_, false, 0),
        [(91, 10.0 / gemm, 8 * 9 * 100 * 4), (137, 500.0, ck_ws), (85, 1000.0, 0)]
    );
    // Half NHWC: no GEMM (default layout only); CK's grouped forward, no workspace (no non-grouped instance has a
    // 16-wide N block); naive.
    assert_eq!(solutions(h, &s, f16_, true, 0), [(137, 500.0, 0), (85, 1000.0, 0)]);
    // Half NHWC backward weights: CK's two-stage instances' float result, K x C x 3 x 3 x 4 bytes in 128.
    let s = shape(2, 8, 7, 1, &[6, 6], &[3, 3], 1, 1, 1);
    assert_eq!(
        solutions(h, &s, f16_, true, 2),
        [(156, 500.0, (7 * 8 * 9 * 4usize).div_ceil(128) * 128), (87, 1000.0, 0)]
    );
    // 3-D float NCDHW backward data: GemmBwdRest, CK 3-D grouped backward, naive.
    let s = shape(1, 4, 4, 1, &[4, 4, 4], &[3, 3, 3], 1, 1, 1);
    let gemm = (0.9f64 * 1.0 * 0.4) as f32;
    let ck_ws = mb(&[4 * 64 * 4, 4 * 4 * 27 * 4, 4 * 64 * 4]);
    assert_eq!(
        solutions(h, &s, f32_, false, 1),
        [(97, 10.0 / gemm, 4 * 27 * 64 * 4), (141, 500.0, ck_ws), (86, 1000.0, 0)]
    );
    ok(unsafe { miopenDestroy(h) });
}

/// Solver `id`'s workspace for the float or half NCHW problem of direction `dir`, `None` when MIOpen refuses the id
/// (`GetSolutionWorkspaceSize` checks `IsApplicable`, `convolutionocl.cpp:1034-1056`).
fn solver_ws(h: miopenHandle_t, s: &Shape, t: miopenDataType_t::Type, dir: usize, id: u64) -> Option<usize> {
    let (xd, wd, yd) = (tensor(t, &s.xl()), tensor(t, &s.wl()), tensor(t, &s.yl()));
    let c = conv_desc(s);
    let mut ws = 0;
    let r = unsafe {
        match dir {
            0 => miopenConvolutionForwardGetSolutionWorkspaceSize(h, wd, xd, c, yd, id, &mut ws),
            1 => miopenConvolutionBackwardDataGetSolutionWorkspaceSize(h, yd, wd, c, xd, id, &mut ws),
            _ => miopenConvolutionBackwardWeightsGetSolutionWorkspaceSize(h, yd, xd, c, wd, id, &mut ws),
        }
    };
    (r == 0).then_some(ws)
}

/// The assembly Winograd, GTC and FFT solvers' applicability and workspaces on gfx950.
#[test]
fn winograd_gtc_fft() {
    let Some(h) = handle() else { return };
    let (f32_, f16_) = (miopenDataType_t::miopenFloat, miopenDataType_t::miopenHalf);
    let s = shape(2, 8, 16, 1, &[10, 10], &[3, 3], 1, 1, 1);
    // ConvBinWinoRxS<3,2> and ConvBinWinogradRxSf2x3g1 take one-group float NCHW; <2,3> leaves it to the latter
    // (`conv_winoRxS.cpp:762-780`, `:1150-1156`). No workspace.
    assert_eq!(solver_ws(h, &s, f32_, 0, 37), Some(0));
    assert_eq!(solver_ws(h, &s, f32_, 0, 53), None);
    assert_eq!(solver_ws(h, &s, f32_, 0, 84), Some(0));
    assert_eq!(solver_ws(h, &s, f32_, 2, 53), Some(0));
    // GTC forward on NCHW: x, w and y transposed to NHWC (`conv_asm_implicit_gemm_gtc_fwd_nhwc.cpp:822-876`).
    assert_eq!(solver_ws(h, &s, f32_, 0, 107), Some(mb(&[2 * 8 * 100 * 4, 16 * 8 * 9 * 4, 2 * 16 * 100 * 4])));
    // Half adds the float buffer the kernels accumulate in (N * C * Hi * Wi floats backward).
    let half_bwd = mb(&[2 * 8 * 100 * 2, 16 * 8 * 9 * 2, 2 * 16 * 100 * 2, 2 * 8 * 100 * 4]);
    assert_eq!(solver_ws(h, &s, f16_, 1, 108), Some(half_bwd));
    // Stride 2 backward weights: no Winograd (`:741-743`); GTC takes it.
    let s2 = shape(2, 8, 16, 1, &[10, 10], &[3, 3], 1, 2, 1);
    assert_eq!(solver_ws(h, &s2, f32_, 2, 37), None);
    assert!(solver_ws(h, &s2, f32_, 2, 110).is_some());
    // Groups: <2,3> applies, f2x3g1 and GTC (`WORKAROUND_ISSUE_1979`) do not.
    let g = shape(2, 8, 16, 2, &[10, 10], &[3, 3], 1, 1, 1);
    assert_eq!(solver_ws(h, &g, f32_, 0, 53), Some(0));
    assert_eq!(solver_ws(h, &g, f32_, 0, 84), None);
    assert_eq!(solver_ws(h, &g, f32_, 0, 107), None);
    // A tiny tensor (6x6, N and C at most 4): no Winograd (`WORKAROUND_ISSUE_2492_TINY_TENSOR`, `:715-724`); GTC
    // with every transpose trivial (one channel, one output) needs no workspace.
    let tiny = shape(1, 1, 1, 1, &[6, 6], &[3, 3], 0, 1, 1);
    assert_eq!(solver_ws(h, &tiny, f32_, 0, 37), None);
    assert_eq!(solver_ws(h, &tiny, f32_, 0, 107), Some(0));
    // Dilation: no Winograd; GTC forward refuses C <= 4 with a dilated filter height (`WORKAROUND_ISSUE_2624`).
    let d = shape(2, 4, 16, 1, &[10, 10], &[3, 3], 2, 1, 2);
    assert_eq!(solver_ws(h, &d, f32_, 0, 37), None);
    assert_eq!(solver_ws(h, &d, f32_, 0, 107), None);
    // GTC backward weights' launch bound (`conv_asm_implicit_gemm_gtc_wrw_nhwc.cpp:341-443`, `:919-930`): K 16384
    // and C 4096 over 65x65 filters give 64 x 135200 blocks of 256 threads at occupancy 2 in float, above 2^32; in
    // half 64 x 67600 blocks at occupancy 1 stay under.
    let big = shape(1, 4096, 16384, 1, &[65, 65], &[65, 65], 0, 1, 1);
    assert_eq!(solver_ws(h, &big, f32_, 2, 110), None);
    assert!(solver_ws(h, &big, f16_, 2, 110).is_some());
    // fft: float 7x7 images, 5x5 filters, pad 2; the workspace 4 * 2 * 2 * tile * temp with tile 12 * 7 and temp
    // max((C*N + 64) + (K*C + 64), N*K + 64) (`fft.cpp:113-203`, `convolution_fft.hpp:33-53`).
    let f = shape(4, 4, 4, 1, &[7, 7], &[5, 5], 2, 1, 1);
    assert_eq!(solver_ws(h, &f, f32_, 0, 34), Some(16 * 84 * 160));
    assert_eq!(solver_ws(h, &f, f32_, 1, 34), Some(16 * 84 * 160));
    assert_eq!(solver_ws(h, &f, f32_, 2, 34), None);
    assert_eq!(solver_ws(h, &shape(4, 4, 4, 1, &[8, 8], &[5, 5], 2, 1, 1), f32_, 0, 34), None);
    ok(unsafe { miopenDestroy(h) });
}

/// `ConvBinWinogradRxSf2x3g1`'s WTI from MIOpen's shader model (`conv_winoRxS.cpp:440-654`) over the device's compute
/// units (`MIOPEN_DEVICE_CU` unset: its multiprocessors) ranks it first for a large float 3x3 problem;
/// ConvBinWinoRxS<3,2> and GTC, which have no WTI, are not in the fallback's list.
#[test]
fn winograd_wti() {
    let Some(h) = handle() else { return };
    let s = shape(64, 256, 256, 1, &[28, 28], &[3, 3], 1, 1, 1);
    // K tiles 256/32 = 8, NHW tiles 64 * 14 * 14 / 32 = 392: 3136 works over the compute units; one filter pass,
    // 256 channel phases. Cycles (23652 + (648 + 308*256 + 2039) * works per CU) / 1e6; ideal direct cycles
    // C*N*K/1e6 * (3*28)^2 / (CUs * 64).
    let cus = cuda::multiprocessors();
    let per_cu = 3136usize.div_ceil(cus) as f64;
    let cycles = (23652.0 + (648.0 + 308.0 * 256.0 + 2039.0) * per_cu) / 1e6;
    let ideal = (256.0 * 64.0 * 256.0) / 1e6 * (84.0f64 * 84.0) / (cus as f64 * 64.0);
    let wti = (ideal / cycles) as f32;
    let v = solutions(h, &s, miopenDataType_t::miopenFloat, false, 0);
    let ids: Vec<u64> = v.iter().map(|s| s.0).collect();
    assert_eq!(ids, [84, 91, 137, 85]);
    assert!((v[0].1 - 10.0 / wti).abs() <= 1e-5 * v[0].1, "{} against {}", v[0].1, 10.0 / wti);
    assert_eq!(v[0].2, 0);
    ok(unsafe { miopenDestroy(h) });
}

/// Runs `fft` (34) with Immediate in direction `dir` (0 forward, 1 backward data) and returns the output.
fn run_fft(h: miopenHandle_t, s: &Shape, dir: usize, x: &[f32], w: &[f32], dy: &[f32]) -> Vec<f32> {
    let t = miopenDataType_t::miopenFloat;
    let (xd, wd, yd) = (tensor(t, &s.xl()), tensor(t, &s.wl()), tensor(t, &s.yl()));
    let c = conv_desc(s);
    let ws = solver_ws(h, s, t, dir, 34).expect("fft applies");
    let (xp, wp, yp, wsp) = (dev(x), dev(w), dev(dy), zeros::<u8>(ws));
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardImmediate(h, wd, wp, xd, xp, c, yd, yp, wsp, ws, 34),
            _ => miopenConvolutionBackwardDataImmediate(h, yd, yp, wd, wp, c, xd, xp, wsp, ws, 34),
        }
    });
    let out = if dir == 0 { peek::<f32>(yp, dy.len()) } else { peek::<f32>(xp, x.len()) };
    for p in [xp, wp, yp, wsp] {
        free(p);
    }
    out
}

unsafe extern "C" {
    /// `fft` on the CPU (`tests/integration/cpu/`): the GPU kernels' source compiled for the CPU, run as
    /// `fft::GetSolution` launches it.
    fn zlocm_fft_cpu(
        backward: i32,
        n: i32,
        c: i32,
        k: i32,
        img: i32,
        x: *const f32,
        w: *const f32,
        dy: *const f32,
        out: *mut f32,
    ) -> i32;
}

/// `fft` on zlocm's port of `MIOpenConvFFT.cl`, forward and backward data, for each image size and both complex
/// GEMM variants (`cgemm_choice` 0 below 16 batch): bit for bit the CPU's run of the same kernels, whose arithmetic
/// rounds as AMD's build of the OpenCL (`kernels/conv_fft_prelude.cuh`), and the convolution to FFT accuracy.
#[test]
fn fft_port() {
    let Some(h) = handle() else { return };
    for img in [7, 14, 27, 28] {
        for (n, c, k) in [(4, 16, 16), (16, 16, 16)] {
            let s = shape(n, c, k, 1, &[img, img], &[5, 5], 2, 1, 1);
            let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
            let (x, w, dy) = (data(numel(&xl), 3), data(numel(&wl), 4), data(numel(&yl), 5));
            for dir in [0, 1] {
                let got = run_fft(h, &s, dir, &x, &w, &dy);
                let mut cpu = vec![0f32; got.len()];
                let [ni, ci, ki, img_i] = [n, c, k, img].map(|v| v as i32);
                // SAFETY: the tensors are the problem's packed NCHW buffers; `cpu` is the output's size.
                let r = unsafe {
                    zlocm_fft_cpu(dir as i32, ni, ci, ki, img_i, x.as_ptr(), w.as_ptr(), dy.as_ptr(), cpu.as_mut_ptr())
                };
                let what = format!("{img}x{img} N {n} C {c} K {k} direction {dir}");
                assert_eq!(r, 0, "{what}");
                let bits = |v: &[f32]| v.iter().map(|f| f.to_bits()).collect::<Vec<_>>();
                assert!(bits(&got) == bits(&cpu), "{what}: GPU and CPU differ");
                let want = if dir == 0 { ref_fwd(&s, &x, &w) } else { ref_bwd_data(&s, &dy, &w) };
                close(&got, &want, 1e-4 * (c.max(k) * 25) as f32);
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The 7x7 backward-data FFT addresses each transposed filter separately. The 27x27 GEMM includes its channel tail.
#[test]
fn fft_backward_data_partial_filter_tiles() {
    let Some(h) = handle() else { return };
    for (img, n, c, k) in [(7, 2, 8, 8), (7, 4, 4, 20), (27, 16, 16, 24)] {
        let s = shape(n, c, k, 1, &[img; 2], &[5, 5], 2, 1, 1);
        let w = data(numel(&s.wl()), 4);
        let dy = data(numel(&s.yl()), 5);
        let dx = vec![0.0; numel(&s.xl())];
        let got = run_fft(h, &s, 1, &dx, &w, &dy);
        // The batched dispatch exercises the solver selection. Each sample's convolution is independent.
        let want = ref_bwd_data(&Shape { n: 1, ..s }, &dy, &w);
        close(&got[..want.len()], &want, 1e-4 * (k * 25) as f32);
    }
    ok(unsafe { miopenDestroy(h) });
}
