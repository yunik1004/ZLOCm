//! zlocm-dnn (`conv::asm`, `conv::wino`, `conv::gtc`, `asm_select`): MIOpen 7.2.4's assembly convolution solvers
//! on gfx950 (Winograd RxS and the GTC NHWC implicit GEMMs), run as MIOpen runs them: the code objects zlocm ships
//! (MIOpen's sources assembled by ROCm 7.2.4's comgr with MIOpen's options, `cargo xtask gen miopen-asm`),
//! loaded and launched through zlocm's HIP runtime (zlocm-hip, linked in, which translates them with zlocm-ptx,
//! MFMA included) with MIOpen's kernel arguments and sizes. Every kernel translates; each solver, run with
//! Immediate, gives the exact convolution rounded to the type on whole-number data (every sum exact in any order,
//! so any difference is an index, padding, layout, transform or conversion error) and the same bits run after run,
//! and on random data agrees with the reference convolution. Fails without a CUDA device (the translation test
//! needs none).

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

use conv_ref::*;
use conv_solve::*;
use dnn::*;
use std::ptr::null_mut;
use zlocm_dnn::*;

/// A handle with the gfx950 profile, set before the binary's first MIOpen call.
fn asm_handle() -> Option<miopenHandle_t> {
    static ENV: std::sync::Once = std::sync::Once::new();
    ENV.call_once(|| {
        // SAFETY: every test of the binary waits here until the variable is set, before any reads it.
        unsafe { std::env::set_var("ZLOCM_ARCH", "gfx950") };
    });
    handle()
}

/// Every kernel of every shipped code object translates to PTX (zlocm-ptx, for sm_86); the instructions the
/// translator lacks are listed otherwise.
#[test]
fn every_kernel_translates() {
    let profile = zlocm_isa::profile("gfx950").unwrap();
    let objects = zlocm_dnn::asm_select::objects();
    assert_eq!(objects.len(), 1058);
    // Translation is slow unoptimized: the objects in a few threads.
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
    let chunk = objects.len().div_ceil(threads);
    let results: Vec<(usize, Vec<String>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = objects
            .chunks(chunk)
            .map(|part| {
                sc.spawn(move || {
                    let (mut count, mut failed) = (0, Vec::new());
                    for (file, co) in part {
                        let image = zlocm_loader::kernel::image(co).unwrap();
                        for k in zlocm_loader::kernel::kernels(co).unwrap() {
                            count += 1;
                            if let Err(e) = zlocm_ptx::translate(&k, &image, profile, 86) {
                                failed.push(format!("{file}: {}: {e}", k.name));
                            }
                        }
                    }
                    (count, failed)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let count: usize = results.iter().map(|r| r.0).sum();
    let failed: Vec<String> = results.into_iter().flat_map(|r| r.1).collect();
    assert_eq!(count, objects.len());
    assert!(failed.is_empty(), "{} of {count} kernels do not translate:\n{}", failed.len(), failed.join("\n"));
}

struct Case {
    s: Shape,
    t: T,
    dir: usize,
    id: u64,
    nhwc: bool,
}

/// The case's x, w and y descriptors, packed NCHW or NHWC.
fn descs(k: &Case) -> [miopenTensorDescriptor_t; 3] {
    let mk = |l: &[usize]| if k.nhwc { strided(k.t.miopen(), l, &nhwc_strides(l)) } else { tensor(k.t.miopen(), l) };
    [mk(&k.s.xl()), mk(&k.s.wl()), mk(&k.s.yl())]
}

/// `v` (NCHW order, lengths `l`) in the case's memory order: NCHW as it is, NHWC permuted (`back`: the reverse).
fn order(k: &Case, l: &[usize], v: &[f32], back: bool) -> Vec<f32> {
    if !k.nhwc {
        return v.to_vec();
    }
    let st = nhwc_strides(l);
    let mut out = vec![0f32; v.len()];
    for i in 0..v.len() {
        // Element i in NCHW order sits at `at` in NHWC memory.
        let (mut rest, mut at) = (i, 0);
        for d in (0..l.len()).rev() {
            at += (rest % l[d]) * st[d];
            rest /= l[d];
        }
        if back {
            out[i] = v[at];
        } else {
            out[at] = v[i];
        }
    }
    out
}

/// The code object file and kernel the case's solver launches; `None` when it does not apply or zlocm runs it
/// elsewhere.
fn kernel_of(h: miopenHandle_t, k: &Case) -> Option<(String, String)> {
    let [xd, wd, yd] = descs(k);
    let c = conv_desc(&k.s);
    match k.dir {
        0 => asm_select::kernel(h, 0, xd, wd, yd, c, k.id),
        1 => asm_select::kernel(h, 1, yd, wd, xd, c, k.id),
        _ => asm_select::kernel(h, 2, yd, wd, xd, c, k.id),
    }
}

/// Runs the case's solver with Immediate on `x`, `w` and `dy` (the direction's inputs) and returns its output.
fn run(h: miopenHandle_t, k: &Case, x: &[f32], w: &[f32], dy: &[f32]) -> Vec<f32> {
    let (s, t, dir, id) = (&k.s, k.t, k.dir, k.id);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let [xd, wd, yd] = descs(k);
    let c = conv_desc(s);
    let mut ws = 0;
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardGetSolutionWorkspaceSize(h, wd, xd, c, yd, id, &mut ws),
            1 => miopenConvolutionBackwardDataGetSolutionWorkspaceSize(h, yd, wd, c, xd, id, &mut ws),
            _ => miopenConvolutionBackwardWeightsGetSolutionWorkspaceSize(h, yd, xd, c, wd, id, &mut ws),
        }
    });
    let wsp = if ws > 0 { zeros::<u8>(ws) } else { null_mut() };
    // The output starts as NaN: every element must be written.
    let nan = |n: usize| vec![f32::NAN; n];
    let (xp, wp, yp) = match dir {
        0 => (t.upload(&order(k, &xl, x, false)), t.upload(&order(k, &wl, w, false)), t.upload(&nan(numel(&yl)))),
        1 => (t.upload(&nan(numel(&xl))), t.upload(&order(k, &wl, w, false)), t.upload(&order(k, &yl, dy, false))),
        _ => (t.upload(&order(k, &xl, x, false)), t.upload(&nan(numel(&wl))), t.upload(&order(k, &yl, dy, false))),
    };
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardImmediate(h, wd, wp, xd, xp, c, yd, yp, wsp, ws, id),
            1 => miopenConvolutionBackwardDataImmediate(h, yd, yp, wd, wp, c, xd, xp, wsp, ws, id),
            _ => miopenConvolutionBackwardWeightsImmediate(h, yd, yp, xd, xp, c, wd, wp, wsp, ws, id),
        }
    });
    let got = match dir {
        0 => order(k, &yl, &t.download(yp, numel(&yl)), true),
        1 => order(k, &xl, &t.download(xp, numel(&xl)), true),
        _ => order(k, &wl, &t.download(wp, numel(&wl)), true),
    };
    for p in [xp, wp, yp] {
        free(p);
    }
    if !wsp.is_null() {
        free(wsp);
    }
    got
}

/// Checks the case: the solver runs an assembly kernel; on whole numbers in [-2, 2] its result is the reference's
/// rounded to the type, bit for bit, twice; on random data it is within `tol` of the reference, and the same bits
/// run after run unless the kernel splits the GEMM's K across workgroups (atomic accumulation, in no fixed order).
fn check(h: miopenHandle_t, k: &Case, tol: f32) {
    let (s, t, dir, id) = (&k.s, k.t, k.dir, k.id);
    let Some((_, name)) = kernel_of(h, k) else {
        panic!("solver {id} {t:?} dir {dir} nhwc {}: no assembly kernel", k.nhwc)
    };
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let whole = |n: usize, seed: u32| -> Vec<f32> {
        num::values_f32(n, seed).into_iter().map(|v| (v * 2.5).round().clamp(-2.0, 2.0)).collect()
    };
    let reference = |x: &[f32], w: &[f32], dy: &[f32]| match dir {
        0 => ref_fwd(s, x, w),
        1 => ref_bwd_data(s, dy, w),
        _ => ref_bwd_weights(s, dy, x),
    };
    let (x, w, dy) = (whole(numel(&xl), 3), whole(numel(&wl), 5), whole(numel(&yl), 7));
    let want: Vec<f32> = reference(&x, &w, &dy).into_iter().map(|v| t.round(v)).collect();
    let bits = |v: &[f32]| v.iter().map(|f| f.to_bits()).collect::<Vec<_>>();
    let launches = asm_select::launches();
    let first = run(h, k, &x, &w, &dy);
    assert!(asm_select::launches() > launches, "{name}: no assembly kernel ran");
    if bits(&first) != bits(&want) {
        let bad = (0..want.len()).find(|&i| first[i].to_bits() != want[i].to_bits()).unwrap();
        panic!("{name} ({t:?}, nhwc {}): element {bad} is {} against {}", k.nhwc, first[bad], want[bad]);
    }
    assert_eq!(bits(&run(h, k, &x, &w, &dy)), bits(&first), "{name}: not deterministic");
    let rnd = |n: usize, seed: u32| num::values_f32(n, seed).into_iter().map(|v| t.round(v)).collect::<Vec<_>>();
    let (x, w, dy) = (rnd(numel(&xl), 11), rnd(numel(&wl), 13), rnd(numel(&yl), 17));
    let got = run(h, k, &x, &w, &dy);
    close(&got, &reference(&x, &w, &dy), tol);
    if !name.ends_with("_gkgs") {
        assert_eq!(bits(&run(h, k, &x, &w, &dy)), bits(&got), "{name}: not deterministic on random data");
    }
}

/// The Winograd RxS solvers: `<3,2>` (37) and `<2,3>` (53, grouped forward and backward data, and backward
/// weights) and `ConvBinWinogradRxSf2x3g1` (84, one group), float and half, in each of the shader's modes: stride 1,
/// stride 2, and backward data's stride 2 (`_dilation2`).
#[test]
fn winograd() {
    let Some(h) = asm_handle() else { return };
    let sh = |n, c, k, g, hw: usize, r: usize, p, s| shape(n, c, k, g, &[hw, hw + 1], &[r, r], p, s, 1);
    for t in [T::F32, T::F16] {
        let tol = if t == T::F32 { 1e-4 } else { 2e-2 };
        for (id, g) in [(37, 1), (84, 1), (53, 2)] {
            for dir in [0, 1] {
                for (r, p, s) in [(3, 1, 1), (3, 1, 2), (5, 2, 1), (1, 0, 1)] {
                    check(h, &Case { s: sh(2, 8, 16, g, 9, r, p, s), t, dir, id, nhwc: false }, tol);
                }
            }
        }
        // Backward weights: stride 1.
        for id in [37, 53, 84] {
            for (r, p) in [(3, 1), (2, 0)] {
                check(h, &Case { s: sh(3, 8, 16, 1, 10, r, p, 1), t, dir: 2, id, nhwc: false }, tol);
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The GTC NHWC implicit GEMMs: forward (107), backward data (108) and backward weights (110), float, half and
/// bfloat16, NCHW (transposed through the workspace) and NHWC, over 1x1, 3x3, strided and dilated filters and
/// channels that do not fill a vector, with and without the GEMM's K split across workgroups (atomic accumulation:
/// packed half atomics, or a float buffer cast after); every case runs an assembly kernel.
#[test]
fn gtc() {
    let Some(h) = asm_handle() else { return };
    let sh = |n, c, k, hw: usize, r: usize, p, s, d| shape(n, c, k, 1, &[hw, hw + 1], &[r, r], p, s, d);
    let shapes = [
        sh(2, 16, 32, 9, 3, 1, 1, 1),
        sh(2, 64, 64, 8, 3, 1, 1, 1),
        sh(2, 32, 16, 7, 1, 0, 1, 1),
        sh(2, 16, 32, 9, 3, 1, 2, 1),
        sh(2, 16, 16, 9, 3, 2, 1, 2),
        sh(1, 3, 8, 6, 3, 1, 1, 1),
        sh(2, 3, 5, 6, 3, 1, 1, 1),
    ];
    let mut kinds = std::collections::BTreeSet::new();
    for t in [T::F32, T::F16, T::BF16] {
        let tol = match t {
            T::F32 => 1e-4,
            T::F16 => 2e-2,
            _ => 1e-1,
        };
        for (dir, id) in [(0, 107), (1, 108), (2, 110)] {
            for nhwc in [false, true] {
                for s in &shapes {
                    let k = Case { s: s.clone(), t, dir, id, nhwc };
                    let (_, name) = kernel_of(h, &k).unwrap_or_else(|| panic!("solver {id} {t:?}: no kernel"));
                    check(h, &k, tol);
                    kinds.insert((format!("{t:?}"), dir, name.ends_with("_gkgs")));
                }
            }
        }
    }
    // Each type and direction ran with K split, and forward and backward data without (backward weights splits K
    // whenever it has at most 600 workgroups, as every problem here has).
    for t in ["F32", "F16", "BF16"] {
        for dir in 0..3 {
            assert!(kinds.contains(&(t.to_string(), dir, true)), "{t} dir {dir}: no split kernel ran");
            if dir < 2 {
                assert!(kinds.contains(&(t.to_string(), dir, false)), "{t} dir {dir}: no unsplit kernel ran");
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Every backward-weights kernel of half and bfloat16 MIOpen can launch: the 184 of `WrwXdlopsNHWC`'s config list
/// (`SetParamsForKSplit` names no other), each config forced as a perf-db entry forces it: on whole-number data the exact gradient rounded to the type, bit for bit, and on
/// random data within tolerance, on a 1x1 and a padded 3x3 problem whichever the config is valid on. The kernels
/// are split over a few threads, each with its own handle (CUDA compiles each kernel's PTX on first load).
#[test]
fn gtc_every_wrw_half_kernel() {
    let Some(h) = asm_handle() else { return };
    ok(unsafe { miopenDestroy(h) });
    let mut seen = std::collections::BTreeSet::new();
    let kernels: Vec<(String, T)> = asm_select::gtc_kernels(2)
        .into_iter()
        .filter_map(|(name, prec)| {
            let t = match prec {
                miopenDataType_t::miopenHalf => T::F16,
                miopenDataType_t::miopenBFloat16 => T::BF16,
                _ => return None,
            };
            seen.insert(name.clone()).then_some((name, t))
        })
        .collect();
    assert_eq!(kernels.len(), 184);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    std::thread::scope(|sc| {
        for part in kernels.chunks(kernels.len().div_ceil(threads)) {
            sc.spawn(move || {
                let h = handle_on_device().unwrap();
                for (name, t) in part {
                    wrw_kernel_exact(h, name, *t);
                }
                ok(unsafe { miopenDestroy(h) });
            });
        }
    });
}

/// `gtc_every_wrw_half_kernel`'s check of one kernel.
fn wrw_kernel_exact(h: miopenHandle_t, name: &str, t: T) {
    let sh = |r: usize, p| shape(2, 32, 32, 1, &[5, 6], &[r, r], p, 1, 1);
    let tol = if t == T::F16 { 2e-2 } else { 1e-1 };
    let case = [sh(1, 0), sh(3, 1)].into_iter().map(|s| Case { s, t, dir: 2, id: 110, nhwc: true }).find(|k| {
        let [xd, wd, yd] = descs(k);
        asm_select::gtc_valid(2, yd, wd, xd, conv_desc(&k.s), name)
    });
    let Some(k) = case else { panic!("{name}: valid on no problem of the test") };
    assert!(asm_select::gtc_force(2, Some(name)));
    let (_, got) = kernel_of(h, &k).unwrap_or_else(|| panic!("{name}: no kernel"));
    assert_eq!(got, name);
    let (xl, wl, yl) = (k.s.xl(), k.s.wl(), k.s.yl());
    let whole = |n: usize, seed: u32| -> Vec<f32> {
        num::values_f32(n, seed).into_iter().map(|v| (v * 2.5).round().clamp(-2.0, 2.0)).collect()
    };
    // Whole numbers in [-2, 2] over 60 products: every partial sum exact in half and bfloat16 alike.
    let (x, dy) = (whole(numel(&xl), 3), whole(numel(&yl), 7));
    let want: Vec<f32> = ref_bwd_weights(&k.s, &dy, &x).into_iter().map(|v| t.round(v)).collect();
    let first = run(h, &k, &x, &vec![0.0; numel(&wl)], &dy);
    if let Some(bad) = (0..want.len()).find(|&i| first[i].to_bits() != want[i].to_bits()) {
        panic!("{name}: element {bad} is {} against {}", first[bad], want[bad]);
    }
    let rnd = |n: usize, seed: u32| num::values_f32(n, seed).into_iter().map(|v| t.round(v)).collect::<Vec<_>>();
    let (x, dy) = (rnd(numel(&xl), 11), rnd(numel(&yl), 17));
    close(&run(h, &k, &x, &vec![0.0; numel(&wl)], &dy), &ref_bwd_weights(&k.s, &dy, &x), tol);
    assert!(asm_select::gtc_force(2, None));
}
