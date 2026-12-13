//! zlocm-dnn (`conv::ck`, `conv::ck_grouped`, `conv::ck_ai`, `ck_select`): MIOpen 7.2.4's composable-kernel
//! convolution solvers on gfx950 and zlocm's port of the instances they select (`kernels/conv_ck.cu`), with MIOpen's
//! model files (`tests/data/miopen/`) as the system database, so that KernelTuningNet and candidate selection pick
//! the instances. The instance lists' applicability and workspaces; each solver run with Immediate, and the
//! 3-dimensional ones with alpha and beta through Find and the convolution calls (Find limited to them), bit for bit
//! against a CPU port of what the selected instance computes (`zlocm_dnn::ck_select`: its blockwise order, split-K
//! batches and how they meet, the Scale and Bilinear operations) and close to the reference convolution.
//! Fails without a CUDA device.

#[path = "common/ck_port.rs"]
mod ck_port;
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

use ck_port::*;
use conv_ref::*;
use conv_solve::*;
use dnn::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::ck_select::Sums;
use zlocm_dnn::*;

/// A handle, the model files the system database's and Find limited to the 3-dimensional grouped solvers, set
/// before the binary's first MIOpen call.
fn ck_handle() -> Option<miopenHandle_t> {
    static ENV: std::sync::Once = std::sync::Once::new();
    ENV.call_once(|| {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/miopen");
        // SAFETY: every test of the binary waits here until the variables are set, before any reads them.
        unsafe {
            std::env::set_var("MIOPEN_SYSTEM_DB_PATH", data);
            std::env::set_var("ZLOCM_ARCH", "gfx950");
            std::env::set_var("MIOPEN_DEBUG_FIND_ONLY_SOLVER", "138;140;141");
        }
    });
    handle()
}

/// The composable-kernel instance lists on NHWC problems: the non-grouped forward (128) and backward-data (129)
/// solvers apply when an instance's vector widths and GEMM blocks fit, and the grouped backward-weights solver's
/// workspace is its two-stage instances' (`conv::ck`).
#[test]
fn ck_instances() {
    let Some(h) = ck_handle() else { return };
    let (f32_, f16_) = (miopenDataType_t::miopenFloat, miopenDataType_t::miopenHalf);
    // Forward: C 32, K 32, 3x3 (K0 = 9 x 32 / 8 = 36, a multiple of the 4-deep block).
    let s = shape(2, 32, 32, 1, &[10, 10], &[3, 3], 1, 1, 1);
    assert_eq!(has(&solutions(h, &s, f16_, true, 0), 128), Some(0));
    assert_eq!(has(&solutions(h, &s, f32_, true, 0), 128), Some(0));
    // C 3: only half's odd-C C-shuffle instances (vector width 1) take it.
    let s = shape(2, 3, 32, 1, &[10, 10], &[3, 3], 1, 1, 1);
    assert_eq!(has(&solutions(h, &s, f16_, true, 0), 128), Some(0));
    assert_eq!(has(&solutions(h, &s, f32_, true, 0), 128), None);
    // Backward data: M = 2 x 8 x 8, N = C = 32, K0 = 9 x 32 / 4.
    let s = shape(2, 32, 32, 1, &[8, 8], &[3, 3], 1, 1, 1);
    assert_eq!(has(&solutions(h, &s, f32_, true, 1), 129), Some(0));
    // M = 1 x 5 x 5 fits no block.
    let s = shape(1, 32, 32, 1, &[5, 5], &[3, 3], 1, 1, 1);
    assert_eq!(has(&solutions(h, &s, f32_, true, 1), 129), None);
    // Depthwise backward weights, 8 groups: the tile merging 8 groups (M 32, N 128 >= 9 x 8) gives the most.
    let s = shape(2, 8, 8, 8, &[6, 6], &[3, 3], 1, 1, 1);
    assert_eq!(has(&solutions(h, &s, f16_, true, 2), 156), Some((4 * 8 * 9 * 8usize).div_ceil(128) * 128));
    // Float has no two-stage instances: the alpha-beta workspace (none, K and C even).
    let s = shape(2, 8, 8, 1, &[6, 6], &[3, 3], 1, 1, 1);
    assert_eq!(has(&solutions(h, &s, f32_, true, 2), 156), Some(0));
    ok(unsafe { miopenDestroy(h) });
}

/// A problem to run: shape, data type, NHWC (else NCHW), direction (0 forward, 1 backward data, 2 backward
/// weights), solver, alpha and beta.
struct Case {
    s: Shape,
    t: T,
    nhwc: bool,
    dir: usize,
    id: u64,
    alpha: f32,
    beta: f32,
}

/// Runs the case and compares the result with the CPU port's bits for the instance the solver selects, and with the
/// reference convolution (`alpha · result + beta · old`); returns the selection.
fn check(h: miopenHandle_t, k: &Case) -> Sums {
    let (s, t, dir, id) = (&k.s, k.t, k.dir, k.id);
    let g = G::of(s);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let rnd = |n: usize, seed: u32| {
        let v = num::values_f32(n, seed);
        // int8: -1, 0 or 1, so that the sums stay within int8 and the reference applies.
        if t == T::I8 {
            v.into_iter().map(|x| x.round()).collect()
        } else {
            v.into_iter().map(|x| t.round(x)).collect::<Vec<_>>()
        }
    };
    let (x, w, dy) = (rnd(numel(&xl), 3 + dir as u32), rnd(numel(&wl), 5), rnd(numel(&yl), 11));
    let st = |l: &[usize]| {
        if k.nhwc { nhwc_strides(l) } else { (0..l.len()).map(|d| l[d + 1..].iter().product()).collect() }
    };
    let (xs, wst, ys) = (st(&xl), st(&wl), st(&yl));
    let (xd, wd, yd) = (strided(t.miopen(), &xl, &xs), strided(t.miopen(), &wl, &wst), strided(t.miopen(), &yl, &ys));
    let c = conv_desc(s);
    let (al, be) = (f64::from(k.alpha), f64::from(k.beta));
    let sums = match dir {
        0 => zlocm_dnn::ck_select::sums(0, xd, wd, yd, c, id, al, be),
        1 => zlocm_dnn::ck_select::sums(1, yd, wd, xd, c, id, al, be),
        _ => zlocm_dnn::ck_select::sums(2, yd, wd, xd, c, id, al, be),
    }
    .unwrap_or_else(|| panic!("solver {id} {t:?} {dir}: no instance"));
    let mut ws = 0;
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardGetSolutionWorkspaceSize(h, wd, xd, c, yd, id, &mut ws),
            1 => miopenConvolutionBackwardDataGetSolutionWorkspaceSize(h, yd, wd, c, xd, id, &mut ws),
            _ => miopenConvolutionBackwardWeightsGetSolutionWorkspaceSize(h, yd, xd, c, wd, id, &mut ws),
        }
    });
    let wsp = if ws > 0 { zeros::<u8>(ws) } else { null_mut() };
    let out_l = [&yl, &xl, &wl][dir];
    let old = rnd(numel(out_l), 17);
    let up = |v: &[f32], l: &[usize], strides: &[usize]| t.upload(&relayout(v, l, strides, true));
    let (xp, wp, yp) = (up(&x, &xl, &xs), up(&w, &wl, &wst), up(&dy, &yl, &ys));
    let (xp, wp, yp) = match dir {
        0 => (xp, wp, {
            free(yp);
            up(&old, &yl, &ys)
        }),
        1 => (
            {
                free(xp);
                up(&old, &xl, &xs)
            },
            wp,
            yp,
        ),
        _ => (
            xp,
            {
                free(wp);
                up(&old, &wl, &wst)
            },
            yp,
        ),
    };
    if k.alpha == 1.0 && k.beta == 0.0 {
        ok(unsafe {
            match dir {
                0 => miopenConvolutionForwardImmediate(h, wd, wp, xd, xp, c, yd, yp, wsp, ws, id),
                1 => miopenConvolutionBackwardDataImmediate(h, yd, yp, wd, wp, c, xd, xp, wsp, ws, id),
                _ => miopenConvolutionBackwardWeightsImmediate(h, yd, yp, xd, xp, c, wd, wp, wsp, ws, id),
            }
        });
    } else {
        // Find (its own output buffer) registers the solver's invoker; the call then runs it with alpha and beta.
        let scratch = zeros::<u8>(numel(out_l) * 4);
        let (a, b) = (&k.alpha as *const f32 as *const c_void, &k.beta as *const f32 as *const c_void);
        match dir {
            0 => {
                let algo = find_fwd(h, xd, xp, wd, wp, c, yd, scratch, wsp, ws);
                ok(unsafe { miopenConvolutionForward(h, a, xd, xp, wd, wp, c, algo, b, yd, yp, wsp, ws) });
            }
            1 => {
                let algo = find_bwd_data(h, yd, yp, wd, wp, c, xd, scratch, wsp, ws);
                ok(unsafe { miopenConvolutionBackwardData(h, a, yd, yp, wd, wp, c, algo, b, xd, xp, wsp, ws) });
            }
            _ => {
                let algo = find_bwd_weights(h, yd, yp, xd, xp, c, wd, scratch, wsp, ws);
                ok(unsafe { miopenConvolutionBackwardWeights(h, a, yd, yp, xd, xp, c, algo, b, wd, wp, wsp, ws) });
            }
        }
        free(scratch);
    }
    let e = Epi {
        case: if k.alpha == 1.0 && k.beta == 0.0 {
            0
        } else if k.beta == 0.0 {
            1
        } else {
            2
        },
        alpha: k.alpha,
        beta: k.beta,
        early: dir == 0 && t == T::BF16 && k.beta == 0.0 && k.alpha != 1.0,
    };
    let (got, want) = match dir {
        0 => (relayout(&t.download(yp, dy.len()), &yl, &ys, false), cpu_fwd(&g, t, &sums, e, &x, &w, &old)),
        1 => (relayout(&t.download(xp, x.len()), &xl, &xs, false), cpu_bwd(&g, t, &sums, e, &w, &dy, &old)),
        _ => (relayout(&t.download(wp, w.len()), &wl, &wst, false), cpu_wrw(&g, t, &sums, e, &x, &dy, &old)),
    };
    let bits = |v: &[f32]| v.iter().map(|f| f.to_bits()).collect::<Vec<_>>();
    if bits(&got) != bits(&want) {
        let bad = (0..got.len()).find(|&i| got[i].to_bits() != want[i].to_bits()).unwrap();
        panic!(
            "solver {id} {t:?} {dir} {sums:?}: GPU and the CPU port differ at {bad}: {} against {}",
            got[bad], want[bad]
        );
    }
    let reference = [ref_fwd(s, &x, &w), ref_bwd_data(s, &dy, &w), ref_bwd_weights(s, &dy, &x)][dir].clone();
    let reference: Vec<f32> = reference.iter().zip(&old).map(|(r, d)| k.alpha * r + k.beta * d).collect();
    // int8 with alpha or beta: the conversion truncates (by less than 1).
    let tol = match t {
        T::F32 => 1e-4,
        T::I8 if e.case == 0 => 0.0,
        T::I8 => 0.999,
        _ => 2e-2,
    };
    close(&got, &reference, tol);
    for p in [xp, wp, yp] {
        free(p);
    }
    if !wsp.is_null() {
        free(wsp);
    }
    sums
}

fn case(s: Shape, t: T, nhwc: bool, dir: usize, id: u64) -> Case {
    Case { s, t, nhwc, dir, id, alpha: 1.0, beta: 0.0 }
}

/// The non-grouped forward (128: float's and bfloat16's first fitting v2r3 instance; half's odd-C C-shuffle
/// instance padding K to its block; int8's v2r3 instance) and backward data (129, a 1x1 stride-2 filter leaving
/// positions no tap reaches).
#[test]
fn non_grouped() {
    let Some(h) = ck_handle() else { return };
    let s = shape(2, 32, 32, 1, &[10, 10], &[3, 3], 1, 1, 1);
    for t in [T::F32, T::BF16] {
        check(h, &case(s.clone(), t, true, 0, 128));
    }
    // int8: channels a multiple of 16, K = 9 x 64 / 16 a multiple of the 4-deep block.
    check(h, &case(shape(2, 64, 32, 1, &[6, 6], &[3, 3], 1, 1, 1), T::I8, true, 0, 128));
    check(h, &case(shape(2, 3, 32, 1, &[9, 8], &[3, 3], 1, 1, 1), T::F16, true, 0, 128));
    check(h, &case(shape(2, 16, 64, 1, &[9, 9], &[1, 1], 0, 2, 1), T::F16, true, 0, 128));
    check(h, &case(shape(2, 32, 32, 1, &[8, 8], &[3, 3], 1, 1, 1), T::F32, true, 1, 129));
    check(h, &case(shape(8, 32, 64, 1, &[8, 8], &[1, 1], 0, 2, 1), T::F16, true, 1, 129));
    ok(unsafe { miopenDestroy(h) });
}

/// The 2-dimensional grouped solvers (137, 155, 156) on the instances KernelTuningNet picks: V3 and 16 x 16 MFMA
/// forward instances, backward data's phases (strided, dilated, a 1x1 stride 2), backward weights split K ways
/// (one-stage partial sums added in the data type; two-stage ones in float), NCHW and NHWC.
#[test]
fn grouped_2d() {
    let Some(h) = ck_handle() else { return };
    let mut seen = Vec::new();
    for (s, t, nhwc, dir) in [
        (shape(2, 64, 64, 1, &[14, 14], &[3, 3], 1, 1, 1), T::F16, true, 0),
        (shape(4, 16, 32, 1, &[7, 7], &[1, 1], 0, 1, 1), T::F32, true, 0),
        (shape(4, 32, 32, 32, &[8, 8], &[3, 3], 1, 1, 1), T::BF16, true, 0),
        (shape(2, 6, 10, 2, &[7, 6], &[3, 2], 1, 2, 2), T::F32, false, 0),
        (shape(2, 64, 64, 1, &[14, 14], &[3, 3], 1, 1, 1), T::F16, true, 1),
        (shape(2, 6, 4, 2, &[7, 7], &[3, 3], 1, 2, 1), T::F32, true, 1),
        (shape(2, 4, 6, 2, &[7, 6], &[3, 3], 2, 2, 2), T::F16, false, 1),
        (shape(1, 4, 4, 1, &[5, 5], &[1, 1], 0, 2, 1), T::BF16, true, 1),
        (shape(2, 8, 8, 1, &[8, 8], &[1, 1], 0, 1, 1), T::F32, true, 2),
        (shape(3, 6, 10, 2, &[6, 7], &[3, 3], 1, 1, 1), T::F32, true, 2),
        (shape(2, 6, 10, 2, &[7, 7], &[3, 3], 1, 2, 1), T::F16, true, 2),
        (shape(16, 32, 32, 32, &[8, 8], &[3, 3], 1, 1, 1), T::F16, true, 2),
        (shape(2, 8, 4, 2, &[6, 6], &[3, 3], 1, 2, 1), T::BF16, false, 2),
    ] {
        let id = [137, 155, 156][dir];
        seen.push(check(h, &case(s, t, nhwc, dir, id)));
    }
    assert!(seen.iter().any(|s| s.id.is_some_and(|i| i.contains("_V3<")) && s.mg == 4), "{seen:?}");
    assert!(seen.iter().any(|s| s.kb > 2 && s.store == 1), "{seen:?}");
    assert!(seen.iter().any(|s| s.kb > 2 && s.store == 2 && s.id.is_some_and(|i| i.contains("TwoStage"))), "{seen:?}");
    ok(unsafe { miopenDestroy(h) });
}

/// The 3-dimensional grouped solvers (138, 141, 140): candidate selection's picks (split-K up to 128 in backward
/// weights), the forward solver's fixed choice for half, the first valid instance where the explicit GEMM's
/// candidates stop the model.
#[test]
fn grouped_3d() {
    let Some(h) = ck_handle() else { return };
    let mut seen = Vec::new();
    for (s, t, nhwc, dir) in [
        (shape(1, 4, 6, 1, &[3, 4, 5], &[2, 2, 3], 1, 1, 1), T::F16, true, 0),
        (shape(2, 16, 32, 1, &[3, 6, 6], &[3, 3, 3], 1, 1, 1), T::F16, true, 0),
        (shape(2, 32, 32, 1, &[3, 6, 6], &[3, 3, 3], 1, 1, 1), T::F32, false, 0),
        (shape(1, 4, 6, 1, &[3, 4, 5], &[2, 2, 3], 1, 1, 1), T::F32, true, 1),
        (shape(2, 16, 32, 1, &[3, 5, 5], &[1, 1, 1], 0, 1, 1), T::F16, true, 1),
        (shape(1, 4, 6, 1, &[3, 4, 5], &[2, 2, 3], 1, 1, 1), T::F32, false, 2),
        (shape(4, 3, 16, 1, &[3, 8, 8], &[3, 3, 3], 1, 1, 1), T::F32, true, 2),
        (shape(4, 3, 16, 1, &[3, 8, 8], &[3, 3, 3], 1, 1, 1), T::BF16, true, 2),
        (shape(2, 8, 8, 1, &[3, 6, 6], &[1, 1, 1], 0, 1, 1), T::F16, true, 2),
    ] {
        let id = [138, 141, 140][dir];
        seen.push(check(h, &case(s, t, nhwc, dir, id)));
    }
    assert!(seen[1].id.is_some_and(|i| i.contains("<64, 16, 16, 128, Default")), "{:?}", seen[1]);
    assert!(seen.iter().any(|s| s.kb >= 32), "{seen:?}");
    ok(unsafe { miopenDestroy(h) });
}

/// int8 forward (137, 138; the first valid instance, as int8 takes no model): int32 sums, the low byte stored.
#[test]
fn int8() {
    let Some(h) = ck_handle() else { return };
    check(h, &case(shape(2, 8, 16, 1, &[7, 7], &[3, 3], 1, 1, 1), T::I8, true, 0, 137));
    check(h, &case(shape(2, 16, 16, 2, &[5, 6], &[1, 1], 0, 1, 1), T::I8, true, 0, 137));
    check(h, &case(shape(1, 8, 8, 1, &[3, 4, 5], &[2, 2, 3], 1, 1, 1), T::I8, true, 0, 138));
    ok(unsafe { miopenDestroy(h) });
}

/// Alpha and beta on the 3-dimensional solvers (CK's Scale and Bilinear lists): forward in every type (bfloat16's
/// Scale on the float sum), backward data in the float types, backward weights in float and half (a float
/// workspace, then the operation; bfloat16 has no such instances).
#[test]
fn alpha_beta_3d() {
    let Some(h) = ck_handle() else { return };
    let s = shape(2, 8, 8, 1, &[3, 4, 5], &[2, 2, 3], 1, 1, 1);
    for (alpha, beta) in [(0.75f32, 0.0f32), (0.5, -1.25)] {
        for t in [T::F32, T::F16, T::BF16, T::I8] {
            let alpha = if t == T::I8 { alpha * 2.0 } else { alpha };
            check(h, &Case { alpha, beta, ..case(s.clone(), t, true, 0, 138) });
        }
        for t in [T::F32, T::F16, T::BF16] {
            check(h, &Case { alpha, beta, ..case(s.clone(), t, true, 1, 141) });
        }
        for t in [T::F32, T::F16] {
            check(h, &Case { alpha, beta, ..case(s.clone(), t, true, 2, 140) });
        }
    }
    ok(unsafe { miopenDestroy(h) });
}
