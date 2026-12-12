//! zlocm-dnn (`backend`): MIOpen's backend (graph) API. Graphs built, finalized, planned and executed on every
//! engine their heuristics offer, against CPU references: forward, backward data and backward filter convolutions,
//! a broadcast add and ReLU, MIOpen's convolution + bias + residual add + activation pattern, attention-like matrix
//! products with reductions and a random mask, FNUZ 8-bit conversions, and MIOpen's 8-bit attention graphs (forward
//! and backward, run as its MHA problems). Each plan is also read back from its serialized form and run again into
//! outputs filled with NaNs, its results checked again; foreign or corrupt serialized plans are refused. Attribute
//! rules: types and counts, required attributes, finalizing twice, getting before finalizing, descriptors in the
//! program's memory, descriptors of the wrong type. The translation tables checked against MIOpen's and cuDNN's
//! headers. GPU tests return early, passing, without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;
use zlocm_dnn_sys::miopenBackendAttributeName_t::*;
use zlocm_dnn_sys::miopenBackendAttributeType_t::*;
use zlocm_dnn_sys::miopenBackendDescriptorType_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenPointwiseMode_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

type D = miopenBackendDescriptor_t;

fn create(ty: miopenBackendDescriptorType_t::Type) -> D {
    let mut d = null_mut();
    ok(unsafe { miopenBackendCreateDescriptor(ty, &mut d) });
    d
}

fn set<T>(d: D, name: u32, ty: u32, v: &[T]) -> u32 {
    unsafe { miopenBackendSetAttribute(d, name, ty, v.len() as i64, v.as_ptr() as *mut c_void) }
}

#[track_caller]
fn set_ok<T>(d: D, name: u32, ty: u32, v: &[T]) {
    ok(set(d, name, ty, v));
}

fn finalize(d: D) -> u32 {
    unsafe { miopenBackendFinalize(d) }
}

fn destroy(d: D) {
    ok(unsafe { miopenBackendDestroyDescriptor(d) });
}

/// Gets up to `room` elements of `T`: the status, the count reported, the elements written.
fn get<T: Copy + Default>(d: D, name: u32, ty: u32, room: usize) -> (u32, i64, Vec<T>) {
    let mut v = vec![T::default(); room.max(1)];
    let mut n = -1i64;
    let s = unsafe { miopenBackendGetAttribute(d, name, ty, room as i64, &mut n, v.as_mut_ptr().cast()) };
    v.truncate(room);
    (s, n, v)
}

fn packed(dims: &[i64]) -> Vec<i64> {
    let mut s = vec![1; dims.len()];
    for i in (0..dims.len().saturating_sub(1)).rev() {
        s[i] = s[i + 1] * dims[i + 1];
    }
    s
}

/// A finalized tensor descriptor.
fn tensor_of(id: i64, dtype: u32, dims: &[i64], strides: &[i64], virt: bool) -> D {
    let d = create(MIOPEN_BACKEND_TENSOR_DESCRIPTOR);
    set_ok(d, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, &[id]);
    set_ok(d, MIOPEN_ATTR_TENSOR_DATA_TYPE, MIOPEN_TYPE_DATA_TYPE, &[dtype]);
    set_ok(d, MIOPEN_ATTR_TENSOR_DIMENSIONS, MIOPEN_TYPE_INT64, dims);
    set_ok(d, MIOPEN_ATTR_TENSOR_STRIDES, MIOPEN_TYPE_INT64, strides);
    set_ok(d, MIOPEN_ATTR_TENSOR_IS_VIRTUAL, MIOPEN_TYPE_BOOLEAN, &[virt]);
    ok(finalize(d));
    d
}

fn f32_t(id: i64, dims: &[i64]) -> D {
    tensor_of(id, miopenFloat, dims, &packed(dims), false)
}

fn virt_t(id: i64, dims: &[i64]) -> D {
    tensor_of(id, miopenFloat, dims, &packed(dims), true)
}

fn conv_desc(pad: i64, stride: i64) -> D {
    let c = create(MIOPEN_BACKEND_CONVOLUTION_DESCRIPTOR);
    set_ok(c, MIOPEN_ATTR_CONVOLUTION_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, &[miopenFloat]);
    set_ok(
        c,
        MIOPEN_ATTR_CONVOLUTION_CONV_MODE,
        MIOPEN_TYPE_CONVOLUTION_MODE,
        &[miopenConvolutionMode_t::miopenConvolution],
    );
    set_ok(c, MIOPEN_ATTR_CONVOLUTION_SPATIAL_DIMS, MIOPEN_TYPE_INT64, &[2i64]);
    set_ok(c, MIOPEN_ATTR_CONVOLUTION_DILATIONS, MIOPEN_TYPE_INT64, &[1i64, 1]);
    set_ok(c, MIOPEN_ATTR_CONVOLUTION_FILTER_STRIDES, MIOPEN_TYPE_INT64, &[stride, stride]);
    set_ok(c, MIOPEN_ATTR_CONVOLUTION_PRE_PADDINGS, MIOPEN_TYPE_INT64, &[pad, pad]);
    set_ok(c, MIOPEN_ATTR_CONVOLUTION_POST_PADDINGS, MIOPEN_TYPE_INT64, &[pad, pad]);
    ok(finalize(c));
    c
}

fn conv_fwd(conv: D, x: D, w: D, y: D, alpha: f32, beta: f32) -> D {
    let op = create(MIOPEN_BACKEND_OPERATION_CONVOLUTION_FORWARD_DESCRIPTOR);
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_CONV_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[conv]);
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_X, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_W, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[w]);
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_Y, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[y]);
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_ALPHA, MIOPEN_TYPE_FLOAT, &[alpha]);
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_BETA, MIOPEN_TYPE_FLOAT, &[beta]);
    ok(finalize(op));
    op
}

fn pw_desc(mode: u32) -> D {
    let p = create(MIOPEN_BACKEND_POINTWISE_DESCRIPTOR);
    set_ok(p, MIOPEN_ATTR_POINTWISE_MODE, MIOPEN_TYPE_POINTWISE_MODE, &[mode]);
    set_ok(p, MIOPEN_ATTR_POINTWISE_MATH_PREC, MIOPEN_TYPE_DATA_TYPE, &[miopenFloat]);
    ok(finalize(p));
    p
}

/// A pointwise operation: `ins` are X then B (then T), `y` the output.
fn pw_op(pw: D, ins: &[D], y: D) -> D {
    let op = create(MIOPEN_BACKEND_OPERATION_POINTWISE_DESCRIPTOR);
    set_ok(op, MIOPEN_ATTR_OPERATION_POINTWISE_PW_DESCRIPTOR, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[pw]);
    let names = [
        MIOPEN_ATTR_OPERATION_POINTWISE_XDESC,
        MIOPEN_ATTR_OPERATION_POINTWISE_BDESC,
        MIOPEN_ATTR_OPERATION_POINTWISE_TDESC,
    ];
    for (&n, &t) in names.iter().zip(ins) {
        set_ok(op, n, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[t]);
    }
    set_ok(op, MIOPEN_ATTR_OPERATION_POINTWISE_YDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[y]);
    ok(finalize(op));
    op
}

fn graph(h: miopenHandle_t, ops: &[D]) -> D {
    let g = create(MIOPEN_BACKEND_OPERATIONGRAPH_DESCRIPTOR);
    set_ok(g, MIOPEN_ATTR_OPERATIONGRAPH_HANDLE, MIOPEN_TYPE_HANDLE, &[h]);
    set_ok(g, MIOPEN_ATTR_OPERATIONGRAPH_OPS, MIOPEN_TYPE_BACKEND_DESCRIPTOR, ops);
    ok(finalize(g));
    g
}

/// The heuristics of `g` and the engine configurations it owns.
fn heuristics(g: D) -> (D, Vec<D>) {
    let hr = create(MIOPEN_BACKEND_ENGINEHEUR_DESCRIPTOR);
    set_ok(hr, MIOPEN_ATTR_ENGINEHEUR_OPERATION_GRAPH, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[g]);
    set_ok(
        hr,
        MIOPEN_ATTR_ENGINEHEUR_MODE,
        MIOPEN_TYPE_HEUR_MODE,
        &[miopenBackendHeurMode_t::MIOPEN_HEUR_MODE_INSTANT],
    );
    ok(finalize(hr));
    let (s, n, _) = get::<D>(hr, MIOPEN_ATTR_ENGINEHEUR_RESULTS, MIOPEN_TYPE_BACKEND_DESCRIPTOR, 0);
    ok(s);
    let (s, n2, cfgs) = get::<D>(hr, MIOPEN_ATTR_ENGINEHEUR_RESULTS, MIOPEN_TYPE_BACKEND_DESCRIPTOR, n as usize);
    ok(s);
    assert_eq!(n, n2);
    let (s, _, count) = get::<i64>(g, MIOPEN_ATTR_OPERATIONGRAPH_ENGINE_GLOBAL_COUNT, MIOPEN_TYPE_INT64, 1);
    ok(s);
    assert_eq!(count[0], n, "heuristics list every engine");
    (hr, cfgs)
}

/// An output of a graph: its device memory, its bytes, and the byte to fill it with before a run (one no correct
/// result has: a NaN).
type Out = (*mut c_void, usize, u8);

/// Fills the `bytes` bytes at `p` with `byte`.
fn fill(p: *mut c_void, bytes: usize, byte: u8) {
    let d = zlocm_cuda::driver().unwrap();
    let v = vec![byte; bytes];
    unsafe {
        assert_eq!((d.cuCtxSynchronize)(), 0);
        assert_eq!((d.cuMemcpy)(p as u64, v.as_ptr() as u64, bytes), 0);
    }
}

/// Plans `cfg` on `h` and runs it with the tensors `io` (id, device pointer), the outputs `outs` filled first, then
/// `check`s the outputs; the plan's status when it fails. Then the plan read back from its serialized form, which
/// must serialize the same, runs the same way into refilled outputs, and they are checked again.
fn run(h: miopenHandle_t, cfg: D, io: &[(i64, *mut c_void)], outs: &[Out], check: &mut dyn FnMut()) -> Result<(), u32> {
    let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, &[h]);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_ENGINE_CONFIG, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[cfg]);
    let s = finalize(plan);
    if s != 0 {
        destroy(plan);
        return Err(s);
    }
    for &(p, n, b) in outs {
        fill(p, n, b);
    }
    execute(h, plan, io);
    check();
    let bytes = plan_bytes(plan);
    destroy(plan);
    let again = plan_from(h, &bytes).expect("the serialized plan is read back");
    assert_eq!(plan_bytes(again), bytes);
    for &(p, n, b) in outs {
        fill(p, n, b);
    }
    execute(h, again, io);
    check();
    destroy(again);
    Ok(())
}

/// Runs the finalized plan `plan` on `h` with the tensors `io` (id, device pointer) and a workspace of its size.
fn execute(h: miopenHandle_t, plan: D, io: &[(i64, *mut c_void)]) {
    let (s, _, ws) = get::<i64>(plan, MIOPEN_ATTR_EXECUTION_PLAN_WORKSPACE_SIZE, MIOPEN_TYPE_INT64, 1);
    ok(s);
    let wsp = zeros::<u8>(ws[0] as usize + 1);
    let pack = create(MIOPEN_BACKEND_VARIANT_PACK_DESCRIPTOR);
    let ids: Vec<i64> = io.iter().map(|p| p.0).collect();
    let ptrs: Vec<*mut c_void> = io.iter().map(|p| p.1).collect();
    set_ok(pack, MIOPEN_ATTR_VARIANT_PACK_UNIQUE_IDS, MIOPEN_TYPE_INT64, &ids);
    set_ok(pack, MIOPEN_ATTR_VARIANT_PACK_DATA_POINTERS, MIOPEN_TYPE_VOID_PTR, &ptrs);
    set_ok(pack, MIOPEN_ATTR_VARIANT_PACK_WORKSPACE, MIOPEN_TYPE_VOID_PTR, &[wsp]);
    ok(finalize(pack));
    ok(unsafe { miopenBackendExecute(h, plan, pack) });
    free(wsp);
    destroy(pack);
}

/// Runs `g` on each of its engines, and each engine's plan again as read back from its serialized form, the
/// outputs `outs` filled before each run and `check` reading them after (with the engine's index); returns how many
/// engines ran.
fn every_engine(
    h: miopenHandle_t,
    g: D,
    io: &[(i64, *mut c_void)],
    outs: &[Out],
    mut check: impl FnMut(usize),
) -> usize {
    let (hr, cfgs) = heuristics(g);
    assert!(!cfgs.is_empty(), "the graph has no engine");
    let mut ran = 0;
    for (i, &cfg) in cfgs.iter().enumerate() {
        let (s, _, e) = get::<D>(cfg, MIOPEN_ATTR_ENGINECFG_ENGINE, MIOPEN_TYPE_BACKEND_DESCRIPTOR, 1);
        ok(s);
        let (s, _, idx) = get::<i64>(e[0], MIOPEN_ATTR_ENGINE_GLOBAL_INDEX, MIOPEN_TYPE_INT64, 1);
        ok(s);
        assert_eq!(idx[0], i as i64);
        match run(h, cfg, io, outs, &mut || check(i)) {
            Ok(()) => ran += 1,
            Err(s) => eprintln!("engine {i} of {}: plan refused (status {s})", cfgs.len()),
        }
    }
    destroy(hr);
    assert!(ran > 0, "no engine ran");
    ran
}

/// NCHW convolution with cross-correlation, square padding and stride.
#[allow(clippy::too_many_arguments)]
fn conv_ref(
    x: &[f32],
    w: &[f32],
    n: usize,
    c: usize,
    hw: usize,
    k: usize,
    r: usize,
    pad: usize,
    stride: usize,
) -> Vec<f32> {
    let o = (hw + 2 * pad - r) / stride + 1;
    let mut y = vec![0f32; n * k * o * o];
    for ni in 0..n {
        for ki in 0..k {
            for oy in 0..o {
                for ox in 0..o {
                    let mut acc = 0f64;
                    for ci in 0..c {
                        for ry in 0..r {
                            for rx in 0..r {
                                let iy = (oy * stride + ry) as isize - pad as isize;
                                let ix = (ox * stride + rx) as isize - pad as isize;
                                if iy < 0 || ix < 0 || iy >= hw as isize || ix >= hw as isize {
                                    continue;
                                }
                                let xv = x[((ni * c + ci) * hw + iy as usize) * hw + ix as usize];
                                let wv = w[((ki * c + ci) * r + ry) * r + rx];
                                acc += f64::from(xv) * f64::from(wv);
                            }
                        }
                    }
                    y[((ni * k + ki) * o + oy) * o + ox] = acc as f32;
                }
            }
        }
    }
    y
}

#[test]
fn conv_forward_graph() {
    let Some(h) = handle() else { return };
    let (n, c, hw, k, r) = (2usize, 3usize, 7usize, 4usize, 3usize);
    let o = hw;
    let xv = data(n * c * hw * hw, 1);
    let wv = data(k * c * r * r, 2);
    let want = conv_ref(&xv, &wv, n, c, hw, k, r, 1, 1);
    let x = f32_t(1, &[n as i64, c as i64, hw as i64, hw as i64]);
    let w = f32_t(2, &[k as i64, c as i64, r as i64, r as i64]);
    let y = f32_t(3, &[n as i64, k as i64, o as i64, o as i64]);
    let conv = conv_desc(1, 1);
    let op = conv_fwd(conv, x, w, y, 1.0, 0.0);
    let g = graph(h, &[op]);
    let (xp, wp, yp) = (dev(&xv), dev(&wv), zeros::<f32>(want.len()));
    let ran = every_engine(h, g, &[(1, xp), (2, wp), (3, yp)], &[(yp, want.len() * 4, 0xff)], |i| {
        let got: Vec<f32> = peek(yp, want.len());
        close(&got, &want, 1e-3);
        eprintln!("engine {i}: ok");
    });
    eprintln!("{ran} engines ran");
    for p in [xp, wp, yp] {
        free(p);
    }
    for d in [g, op, conv, x, w, y] {
        destroy(d);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The backward convolutions of `conv_ref`'s: from `dy` and `w` the input gradient, from `dy` and `x` the filter
/// gradient.
#[allow(clippy::too_many_arguments)]
fn conv_bwd_ref(
    x: &[f32],
    w: &[f32],
    dy: &[f32],
    n: usize,
    c: usize,
    hw: usize,
    k: usize,
    r: usize,
    pad: usize,
    stride: usize,
) -> (Vec<f32>, Vec<f32>) {
    let o = (hw + 2 * pad - r) / stride + 1;
    let (mut dx, mut dw) = (vec![0f64; x.len()], vec![0f64; w.len()]);
    for ni in 0..n {
        for ki in 0..k {
            for oy in 0..o {
                for ox in 0..o {
                    let g = f64::from(dy[((ni * k + ki) * o + oy) * o + ox]);
                    for ci in 0..c {
                        for ry in 0..r {
                            for rx in 0..r {
                                let iy = (oy * stride + ry) as isize - pad as isize;
                                let ix = (ox * stride + rx) as isize - pad as isize;
                                if iy < 0 || ix < 0 || iy >= hw as isize || ix >= hw as isize {
                                    continue;
                                }
                                let xi = ((ni * c + ci) * hw + iy as usize) * hw + ix as usize;
                                let wi = ((ki * c + ci) * r + ry) * r + rx;
                                dx[xi] += g * f64::from(w[wi]);
                                dw[wi] += g * f64::from(x[xi]);
                            }
                        }
                    }
                }
            }
        }
    }
    (dx.into_iter().map(|v| v as f32).collect(), dw.into_iter().map(|v| v as f32).collect())
}

/// Backward data and backward filter convolution graphs, stride 2, on every engine.
#[test]
fn conv_backward_graphs() {
    let Some(h) = handle() else { return };
    let (n, c, hw, k, r, pad, stride) = (2usize, 3usize, 9usize, 4usize, 3usize, 1usize, 2usize);
    let o = (hw + 2 * pad - r) / stride + 1;
    let xv = data(n * c * hw * hw, 12);
    let wv = data(k * c * r * r, 13);
    let dyv = data(n * k * o * o, 14);
    let (want_dx, want_dw) = conv_bwd_ref(&xv, &wv, &dyv, n, c, hw, k, r, pad, stride);
    let x = f32_t(1, &[n as i64, c as i64, hw as i64, hw as i64]);
    let w = f32_t(2, &[k as i64, c as i64, r as i64, r as i64]);
    let dy = f32_t(3, &[n as i64, k as i64, o as i64, o as i64]);
    let conv = conv_desc(pad as i64, stride as i64);
    let attrs = |ty, names: [u32; 6]| {
        let op = create(ty);
        set_ok(op, names[0], MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[conv]);
        set_ok(op, names[1], MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
        set_ok(op, names[2], MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[w]);
        set_ok(op, names[3], MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[dy]);
        set_ok(op, names[4], MIOPEN_TYPE_FLOAT, &[1f32]);
        set_ok(op, names[5], MIOPEN_TYPE_FLOAT, &[0f32]);
        ok(finalize(op));
        op
    };
    let bwd_data = attrs(
        MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_DATA_DESCRIPTOR,
        [
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_CONV_DESC,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_DX,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_W,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_DY,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_ALPHA,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_BETA,
        ],
    );
    let bwd_filter = attrs(
        MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_FILTER_DESCRIPTOR,
        [
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_CONV_DESC,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_X,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_DW,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_DY,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_ALPHA,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_BETA,
        ],
    );
    let (xp, wp, dyp) = (dev(&xv), dev(&wv), dev(&dyv));
    let gd = graph(h, &[bwd_data]);
    let dxp = zeros::<f32>(xv.len());
    every_engine(h, gd, &[(1, dxp), (2, wp), (3, dyp)], &[(dxp, xv.len() * 4, 0xff)], |_| {
        close(&peek::<f32>(dxp, xv.len()), &want_dx, 1e-3);
    });
    let gf = graph(h, &[bwd_filter]);
    let dwp = zeros::<f32>(wv.len());
    every_engine(h, gf, &[(1, xp), (2, dwp), (3, dyp)], &[(dwp, wv.len() * 4, 0xff)], |_| {
        close(&peek::<f32>(dwp, wv.len()), &want_dw, 1e-3);
    });
    for p in [xp, wp, dyp, dxp, dwp] {
        free(p);
    }
    for d in [gd, gf, bwd_data, bwd_filter, conv, x, w, dy] {
        destroy(d);
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn pointwise_add_relu_graph() {
    let Some(h) = handle() else { return };
    let dims = [2i64, 3, 4, 5];
    let bdims = [1i64, 3, 1, 1];
    let count = 2 * 3 * 4 * 5;
    let xv = data(count, 3);
    let bv = data(3, 4);
    let want: Vec<f32> = (0..count).map(|i| (xv[i] + bv[(i / 20) % 3]).max(0.0)).collect();
    let x = f32_t(10, &dims);
    let b = f32_t(11, &bdims);
    let t = virt_t(12, &dims);
    let y = f32_t(13, &dims);
    let (add, relu) = (pw_desc(MIOPEN_POINTWISE_ADD), pw_desc(MIOPEN_POINTWISE_RELU_FWD));
    let op1 = pw_op(add, &[x, b], t);
    let op2 = pw_op(relu, &[t], y);
    // The operations in the reverse of their order: the graph orders them.
    let g = graph(h, &[op2, op1]);
    let (xp, bp, yp) = (dev(&xv), dev(&bv), zeros::<f32>(count));
    every_engine(h, g, &[(10, xp), (11, bp), (13, yp)], &[(yp, count * 4, 0xff)], |_| {
        close(&peek::<f32>(yp, count), &want, 1e-6);
    });
    for p in [xp, bp, yp] {
        free(p);
    }
    for d in [g, op1, op2, add, relu, x, b, t, y] {
        destroy(d);
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn conv_bias_resadd_relu_graph() {
    let Some(h) = handle() else { return };
    let (n, c, hw, k, r) = (1usize, 4usize, 6usize, 8usize, 3usize);
    let xv = data(n * c * hw * hw, 5);
    let wv = data(k * c * r * r, 6);
    let zv = data(n * k * hw * hw, 7);
    let bv = data(k, 8);
    let alpha = 0.5f32;
    let conv_y = conv_ref(&xv, &wv, n, c, hw, k, r, 1, 1);
    let plane = hw * hw;
    let want: Vec<f32> =
        (0..conv_y.len()).map(|i| (alpha * conv_y[i] + zv[i] + bv[(i / plane) % k]).max(0.0)).collect();
    let ydims = [n as i64, k as i64, hw as i64, hw as i64];
    let x = f32_t(20, &[n as i64, c as i64, hw as i64, hw as i64]);
    let w = f32_t(21, &[k as i64, c as i64, r as i64, r as i64]);
    let cy = virt_t(22, &ydims);
    let z = f32_t(23, &ydims);
    let a0 = virt_t(24, &ydims);
    let bias = f32_t(25, &[1, k as i64, 1, 1]);
    let a1 = virt_t(26, &ydims);
    let y = f32_t(27, &ydims);
    let conv = conv_desc(1, 1);
    let op0 = conv_fwd(conv, x, w, cy, alpha, 0.0);
    let (add, relu) = (pw_desc(MIOPEN_POINTWISE_ADD), pw_desc(MIOPEN_POINTWISE_RELU_FWD));
    let op1 = pw_op(add, &[cy, z], a0);
    let op2 = pw_op(add, &[a0, bias], a1);
    let op3 = pw_op(relu, &[a1], y);
    let g = graph(h, &[op0, op1, op2, op3]);
    let (xp, wp, zp, bp, yp) = (dev(&xv), dev(&wv), dev(&zv), dev(&bv), zeros::<f32>(want.len()));
    let io = [(20, xp), (21, wp), (23, zp), (25, bp), (27, yp)];
    every_engine(h, g, &io, &[(yp, want.len() * 4, 0xff)], |_| {
        close(&peek::<f32>(yp, want.len()), &want, 1e-3);
    });
    for p in [xp, wp, zp, bp, yp] {
        free(p);
    }
    for d in [g, op0, op1, op2, op3, add, relu, conv, x, w, cy, z, a0, bias, a1, y] {
        destroy(d);
    }
    ok(unsafe { miopenDestroy(h) });
}

fn matmul_op(mm: D, a: D, b: D, c: D) -> D {
    let op = create(MIOPEN_BACKEND_OPERATION_MATMUL_DESCRIPTOR);
    set_ok(op, MIOPEN_ATTR_OPERATION_MATMUL_ADESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[a]);
    set_ok(op, MIOPEN_ATTR_OPERATION_MATMUL_BDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[b]);
    set_ok(op, MIOPEN_ATTR_OPERATION_MATMUL_CDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[c]);
    set_ok(op, MIOPEN_ATTR_OPERATION_MATMUL_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[mm]);
    ok(finalize(op));
    op
}

fn reduction_op(red: D, x: D, y: D) -> D {
    let op = create(MIOPEN_BACKEND_OPERATION_REDUCTION_DESCRIPTOR);
    set_ok(op, MIOPEN_ATTR_OPERATION_REDUCTION_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[red]);
    set_ok(op, MIOPEN_ATTR_OPERATION_REDUCTION_XDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
    set_ok(op, MIOPEN_ATTR_OPERATION_REDUCTION_YDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[y]);
    ok(finalize(op));
    op
}

fn reduction(op: u32) -> D {
    let r = create(MIOPEN_BACKEND_REDUCTION_DESCRIPTOR);
    set_ok(r, MIOPEN_ATTR_REDUCTION_OPERATOR, MIOPEN_TYPE_REDUCTION_OPERATOR_TYPE, &[op]);
    set_ok(r, MIOPEN_ATTR_REDUCTION_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, &[miopenFloat]);
    ok(finalize(r));
    r
}

/// Softmax attention as MIOpen's forward pattern builds it from basic operations: S = Q K^T (K given as [.., S, D],
/// the transposed case), M = max S, E = exp(S - M), Z = sum E, P = E / Z (reciprocal and multiply), a Bernoulli
/// mask of probability 1 multiplied in, O = P V.
#[test]
fn attention_graph() {
    let Some(h) = handle() else { return };
    let (b, s, d) = (2usize, 5usize, 4usize);
    let qv = data(b * s * d, 9);
    let kv = data(b * s * d, 10);
    let vv = data(b * s * d, 11);
    let mut want = vec![0f32; b * s * d];
    for bi in 0..b {
        for i in 0..s {
            let sc: Vec<f64> = (0..s)
                .map(|j| {
                    (0..d).map(|e| f64::from(qv[(bi * s + i) * d + e]) * f64::from(kv[(bi * s + j) * d + e])).sum()
                })
                .collect();
            let m = sc.iter().cloned().fold(f64::MIN, f64::max);
            let ex: Vec<f64> = sc.iter().map(|v| (v - m).exp()).collect();
            let z: f64 = ex.iter().sum();
            for e in 0..d {
                want[(bi * s + i) * d + e] =
                    (0..s).map(|j| ex[j] / z * f64::from(vv[(bi * s + j) * d + e])).sum::<f64>() as f32;
            }
        }
    }
    let (bs, ss, ds) = (b as i64, s as i64, d as i64);
    let q = f32_t(30, &[bs, ss, ds]);
    let k = f32_t(31, &[bs, ss, ds]);
    let v = f32_t(32, &[bs, ss, ds]);
    let o = f32_t(33, &[bs, ss, ds]);
    let sm = virt_t(40, &[bs, ss, ss]);
    let mx = virt_t(41, &[bs, ss, 1]);
    let sub = virt_t(42, &[bs, ss, ss]);
    let ex = virt_t(43, &[bs, ss, ss]);
    let sum = virt_t(44, &[bs, ss, 1]);
    let inv = virt_t(45, &[bs, ss, 1]);
    let p = virt_t(46, &[bs, ss, ss]);
    let mask = virt_t(47, &[bs, ss, ss]);
    let pm = virt_t(48, &[bs, ss, ss]);
    let seed = tensor_of(50, miopenInt64, &[1, 1, 1], &[1, 1, 1], false);
    let offset = tensor_of(51, miopenInt64, &[1, 1, 1], &[1, 1, 1], false);

    let mm = create(MIOPEN_BACKEND_MATMUL_DESCRIPTOR);
    set_ok(mm, MIOPEN_ATTR_MATMUL_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, &[miopenFloat]);
    ok(finalize(mm));
    let (rmax, radd) = (reduction(miopenReduceTensorOp_t::MIOPEN_REDUCE_TENSOR_MAX), reduction(0));
    let (psub, pexp, precip, pmul) = (
        pw_desc(MIOPEN_POINTWISE_SUB),
        pw_desc(MIOPEN_POINTWISE_EXP),
        pw_desc(MIOPEN_POINTWISE_RECIPROCAL),
        pw_desc(MIOPEN_POINTWISE_MUL),
    );
    let rng = create(MIOPEN_BACKEND_RNG_DESCRIPTOR);
    set_ok(
        rng,
        MIOPEN_ATTR_RNG_DISTRIBUTION,
        MIOPEN_TYPE_RNG_DISTRIBUTION,
        &[miopenRngDistribution_t::MIOPEN_RNG_DISTRIBUTION_BERNOULLI],
    );
    set_ok(rng, MIOPEN_ATTR_RNG_BERNOULLI_DIST_PROBABILITY, MIOPEN_TYPE_DOUBLE, &[1.0f64]);
    ok(finalize(rng));
    let rop = create(MIOPEN_BACKEND_OPERATION_RNG_DESCRIPTOR);
    set_ok(rop, MIOPEN_ATTR_OPERATION_RNG_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[rng]);
    set_ok(rop, MIOPEN_ATTR_OPERATION_RNG_YDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[mask]);
    set_ok(rop, MIOPEN_ATTR_OPERATION_RNG_SEED, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[seed]);
    set_ok(rop, MIOPEN_ATTR_OPERATION_RNG_OFFSET_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[offset]);
    ok(finalize(rop));

    let ops = [
        matmul_op(mm, q, k, sm),
        reduction_op(rmax, sm, mx),
        pw_op(psub, &[sm, mx], sub),
        pw_op(pexp, &[sub], ex),
        reduction_op(radd, ex, sum),
        pw_op(precip, &[sum], inv),
        pw_op(pmul, &[inv, ex], p),
        rop,
        pw_op(pmul, &[mask, p], pm),
        matmul_op(mm, pm, v, o),
    ];
    let g = graph(h, &ops);
    let (qp, kp, vp, op) = (dev(&qv), dev(&kv), dev(&vv), zeros::<f32>(want.len()));
    let (sp, offp) = (dev(&[7i64]), dev(&[3i64]));
    let io = [(30, qp), (31, kp), (32, vp), (33, op), (50, sp), (51, offp)];
    every_engine(h, g, &io, &[(op, want.len() * 4, 0xff)], |_| {
        close(&peek::<f32>(op, want.len()), &want, 1e-4);
    });
    for ptr in [qp, kp, vp, op, sp, offp] {
        free(ptr);
    }
    destroy(g);
    for d in ops {
        if d != rop {
            destroy(d);
        }
    }
    for d in [rop, rng, mm, rmax, radd, psub, pexp, precip, pmul, q, k, v, o, sm, mx, sub, ex, sum, inv, p, mask, pm] {
        destroy(d);
    }
    for d in [seed, offset] {
        destroy(d);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// AMD's FNUZ 8-bit floats, which cuDNN lacks, through zlocm's engine: every E4M3 FNUZ byte read as float, and the
/// floats written back as the same bytes.
#[test]
fn fnuz_identity_graph() {
    let Some(h) = handle() else { return };
    let bytes: Vec<u8> = (0..=255u8).filter(|&b| b != 0x80).collect();
    let n = bytes.len() as i64;
    let want: Vec<f32> = bytes.iter().map(|&b| num::minifloat(u64::from(b), 8, 3, 8) as f32).collect();
    let x8 = tensor_of(60, miopenFloat8_fnuz, &[1, n], &[n, 1], false);
    let xf = f32_t(61, &[1, n]);
    let y8 = tensor_of(62, miopenFloat8_fnuz, &[1, n], &[n, 1], false);
    let id = pw_desc(MIOPEN_POINTWISE_IDENTITY);
    let op1 = pw_op(id, &[x8], xf);
    let g1 = graph(h, &[op1]);
    let (bp, fp) = (dev(&bytes), zeros::<f32>(bytes.len()));
    every_engine(h, g1, &[(60, bp), (61, fp)], &[(fp, bytes.len() * 4, 0xff)], |_| {
        assert_eq!(peek::<f32>(fp, bytes.len()), want);
    });
    let op2 = pw_op(id, &[xf], y8);
    let g2 = graph(h, &[op2]);
    let yp = zeros::<u8>(bytes.len());
    // 0x80 is FNUZ's NaN, which no float converts to.
    every_engine(h, g2, &[(61, fp), (62, yp)], &[(yp, bytes.len(), 0x80)], |_| {
        assert_eq!(peek::<u8>(yp, bytes.len()), bytes);
    });
    for p in [bp, fp, yp] {
        free(p);
    }
    for d in [g1, g2, op1, op2, id, x8, xf, y8] {
        destroy(d);
    }
    ok(unsafe { miopenDestroy(h) });
}

// --- MIOpen's 8-bit attention graphs ------------------------------------------------------------------------------

/// The FNUZ 8-bit float `b`: E4M3 (`bf8` false) or E5M2; 0x80 is NaN.
fn fnuz(b: u8, bf8: bool) -> f32 {
    if b == 0x80 {
        return f32::NAN;
    }
    if bf8 { num::minifloat(u64::from(b), 8, 2, 16) as f32 } else { num::minifloat(u64::from(b), 8, 3, 8) as f32 }
}

/// `v` as MIOpen's kernels convert it (`hip_f8` with clipping): to the nearest FNUZ value, ties to the even
/// encoding, past the largest to the largest, infinities and NaN to NaN.
fn to_fnuz(v: f32, bf8: bool) -> u8 {
    if !v.is_finite() {
        return 0x80;
    }
    let mut best = 0u8;
    for b in (0..=255u8).filter(|&b| b != 0x80) {
        let (e, eb) = ((fnuz(b, bf8) - v).abs(), (fnuz(best, bf8) - v).abs());
        if e < eb || (e == eb && b % 2 == 0 && best % 2 == 1) {
            best = b;
        }
    }
    best
}

/// `v` rounded to E4M3 FNUZ.
fn q8(v: f64) -> f64 {
    f64::from(fnuz(to_fnuz(v as f32, false), false))
}

/// Asserts each 8-bit `got` is `want` rounded, or its neighbour (the GPU's float sums round on either side of a
/// boundary the reference's do not), within `slack` more.
#[track_caller]
fn close8(got: &[u8], want: &[f64], slack: f64) {
    assert_eq!(got.len(), want.len());
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        let step = (w.abs() / 8.0).max(2f64.powi(-10));
        let gv = f64::from(fnuz(g, false));
        assert!((gv - w).abs() <= step * 1.001 + slack, "element {i}: got {gv} ({g:#04x}), want {w}");
    }
}

/// A graph under construction: named tensors (ids in order of creation) and the operations' descriptors.
struct Builder {
    tensors: std::collections::HashMap<&'static str, (i64, D)>,
    ops: Vec<D>,
    others: Vec<D>,
}

impl Builder {
    fn new() -> Self {
        Builder { tensors: Default::default(), ops: vec![], others: vec![] }
    }

    fn tensor(&mut self, name: &'static str, dtype: u32, dims: &[i64], virt: bool) {
        let id = 100 + self.tensors.len() as i64;
        self.tensors.insert(name, (id, tensor_of(id, dtype, dims, &packed(dims), virt)));
    }

    /// A virtual float tensor.
    fn virt(&mut self, name: &'static str, dims: &[i64]) {
        self.tensor(name, miopenFloat, dims, true);
    }

    fn d(&self, name: &str) -> D {
        self.tensors[name].1
    }

    fn pw(&mut self, mode: u32, ins: &[&str], out: &str, alpha1: Option<f32>) {
        let pw = pw_desc(mode);
        let op = create(MIOPEN_BACKEND_OPERATION_POINTWISE_DESCRIPTOR);
        set_ok(op, MIOPEN_ATTR_OPERATION_POINTWISE_PW_DESCRIPTOR, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[pw]);
        let names = [MIOPEN_ATTR_OPERATION_POINTWISE_XDESC, MIOPEN_ATTR_OPERATION_POINTWISE_BDESC];
        for (&n, t) in names.iter().zip(ins) {
            set_ok(op, n, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[self.d(t)]);
        }
        set_ok(op, MIOPEN_ATTR_OPERATION_POINTWISE_YDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[self.d(out)]);
        if let Some(a) = alpha1 {
            set_ok(op, MIOPEN_ATTR_OPERATION_POINTWISE_ALPHA1, MIOPEN_TYPE_FLOAT, &[a]);
        }
        ok(finalize(op));
        self.ops.push(op);
        self.others.push(pw);
    }

    fn mul(&mut self, a: &str, b: &str, out: &str) {
        self.pw(MIOPEN_POINTWISE_MUL, &[a, b], out, None);
    }

    fn matmul(&mut self, a: &str, b: &str, c: &str) {
        let mm = create(MIOPEN_BACKEND_MATMUL_DESCRIPTOR);
        set_ok(mm, MIOPEN_ATTR_MATMUL_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, &[miopenFloat]);
        ok(finalize(mm));
        self.ops.push(matmul_op(mm, self.d(a), self.d(b), self.d(c)));
        self.others.push(mm);
    }

    fn reduce(&mut self, op: u32, x: &str, y: &str) {
        let r = reduction(op);
        self.ops.push(reduction_op(r, self.d(x), self.d(y)));
        self.others.push(r);
    }

    fn rng(&mut self, seed: &str, offset: &str, y: &str) {
        let rng = create(MIOPEN_BACKEND_RNG_DESCRIPTOR);
        set_ok(
            rng,
            MIOPEN_ATTR_RNG_DISTRIBUTION,
            MIOPEN_TYPE_RNG_DISTRIBUTION,
            &[miopenRngDistribution_t::MIOPEN_RNG_DISTRIBUTION_BERNOULLI],
        );
        set_ok(rng, MIOPEN_ATTR_RNG_BERNOULLI_DIST_PROBABILITY, MIOPEN_TYPE_DOUBLE, &[0.5f64]);
        ok(finalize(rng));
        let op = create(MIOPEN_BACKEND_OPERATION_RNG_DESCRIPTOR);
        set_ok(op, MIOPEN_ATTR_OPERATION_RNG_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[rng]);
        set_ok(op, MIOPEN_ATTR_OPERATION_RNG_YDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[self.d(y)]);
        set_ok(op, MIOPEN_ATTR_OPERATION_RNG_SEED, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[self.d(seed)]);
        set_ok(op, MIOPEN_ATTR_OPERATION_RNG_OFFSET_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[self.d(offset)]);
        ok(finalize(op));
        self.ops.push(op);
        self.others.push(rng);
    }

    fn reshape(&mut self, x: &str, y: &str) {
        let op = create(MIOPEN_BACKEND_OPERATION_RESHAPE_DESCRIPTOR);
        set_ok(op, MIOPEN_ATTR_OPERATION_RESHAPE_XDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[self.d(x)]);
        set_ok(op, MIOPEN_ATTR_OPERATION_RESHAPE_YDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[self.d(y)]);
        ok(finalize(op));
        self.ops.push(op);
    }

    fn destroy(self) {
        for d in self.ops.into_iter().chain(self.others).chain(self.tensors.into_values().map(|t| t.1)) {
            destroy(d);
        }
    }
}

/// An attention problem in E4M3 FNUZ: [N, H, S, D] Q, K, V as bytes, the attention scale, the scales.
struct Att {
    dims: [usize; 4],
    scale: f32,
    q: Vec<u8>,
    k: Vec<u8>,
    v: Vec<u8>,
    /// Descale Q, K, V, S; scale S, O.
    fwd: [f32; 6],
}

/// What MIOpen's forward computes: O before rounding (scaled), M, ZInv, the amaxes of S and O.
struct AttOut {
    o: Vec<f64>,
    m: Vec<f32>,
    z: Vec<f32>,
    amax_s: f32,
    amax_o: f32,
}

fn dec(v: &[u8], bf8: bool) -> Vec<f64> {
    v.iter().map(|&b| f64::from(fnuz(b, bf8))).collect()
}

impl Att {
    fn new(dims: [usize; 4], seed: u32) -> Self {
        let len = dims.iter().product();
        let bytes = |s| data(len, s).iter().map(|&x| to_fnuz(x * 4.0, false)).collect();
        Att {
            dims,
            scale: 1.0 / (dims[3] as f32).sqrt(),
            q: bytes(seed),
            k: bytes(seed + 1),
            v: bytes(seed + 2),
            fwd: [0.25, 0.25, 0.25, 1.0 / 128.0, 128.0, 16.0],
        }
    }

    /// MIOpen's forward (`MhaForward`, no dropout): `QxK = scale Q K^T`; per row `x = QxK dQ dK`, `M = max x`,
    /// `ZInv = 1 / sum exp(x - M)`, `P = exp(x - M) ZInv`, `AmaxS = max P`, `S = fp8(P sS)`; `r = S V dS dV`,
    /// `AmaxO = max |r|`, `O = fp8(r sO)`.
    fn forward(&self) -> AttOut {
        let [n, h, s, d] = self.dims;
        let (q, k, v) = (dec(&self.q, false), dec(&self.k, false), dec(&self.v, false));
        let [dq, dk, dv, ds, ss, so] = self.fwd.map(f64::from);
        let mut out = AttOut { o: vec![0.0; n * h * s * d], m: vec![], z: vec![], amax_s: 0.0, amax_o: 0.0 };
        for b in 0..n * h {
            let base = b * s * d;
            for i in 0..s {
                let x: Vec<f64> = (0..s)
                    .map(|j| {
                        let qk: f64 = (0..d).map(|e| q[base + i * d + e] * k[base + j * d + e]).sum();
                        qk * f64::from(self.scale) * dq * dk
                    })
                    .collect();
                let m = x.iter().cloned().fold(f64::MIN, f64::max);
                let z = 1.0 / x.iter().map(|x| (x - m).exp()).sum::<f64>();
                out.m.push(m as f32);
                out.z.push(z as f32);
                let p: Vec<f64> = x.iter().map(|x| (x - m).exp() * z).collect();
                out.amax_s = out.amax_s.max(p.iter().cloned().fold(0.0, f64::max) as f32);
                for e in 0..d {
                    let r = (0..s).map(|j| q8(p[j] * ss) * v[base + j * d + e]).sum::<f64>() * ds * dv;
                    out.amax_o = out.amax_o.max(r.abs() as f32);
                    out.o[base + i * d + e] = r * so;
                }
            }
        }
        out
    }
}

/// The scales of the backward: descale O, dO, dS; scale dS, dQ, dK, dV.
const BWD: [f32; 7] = [1.0 / 16.0, 0.25, 1.0 / 64.0, 64.0, 16.0, 16.0, 16.0];

/// MIOpen's backward (`MhaBackward`, no dropout) from O, dO (bf8), M and ZInv: dQ, dK, dV before rounding (scaled),
/// and the amaxes of dQ, dK, dV, dS. `P = exp(QxK dQ dK - M) ZInv` with `QxK = scale Q K^T`; per row
/// `t = sum dO O ddO dO_`, `g = (dO V^T ddO dV - t) scale P`, `AmaxDS = max |g|`, `dS = fp8(g sdS)`;
/// `rQ = dS K ddS dK`, `rK = dS^T Q ddS dQ`, `rV = (P sS)^T dO dS ddO`, each one's amax and `fp8(r s)`.
#[allow(clippy::type_complexity)]
fn att_backward(a: &Att, o: &[u8], d_o: &[u8], m: &[f32], z: &[f32]) -> ([Vec<f64>; 3], [f32; 4]) {
    let [n, h, s, d] = a.dims;
    let (q, k, v, o, d_o) = (dec(&a.q, false), dec(&a.k, false), dec(&a.v, false), dec(o, false), dec(d_o, true));
    let [dq_, dk_, dv_, ds_, ss, _] = a.fwd.map(f64::from);
    let [do_, ddo, dds, sds, sdq, sdk, sdv] = BWD.map(f64::from);
    let scale = f64::from(a.scale);
    let mut r = [vec![0.0; q.len()], vec![0.0; q.len()], vec![0.0; q.len()]];
    let mut amax = [0f32; 4];
    for b in 0..n * h {
        let base = b * s * d;
        let mut ds8 = vec![0.0; s * s];
        let mut ps = vec![0.0; s * s];
        for i in 0..s {
            let row = b * s + i;
            let t: f64 = (0..d).map(|e| d_o[base + i * d + e] * o[base + i * d + e]).sum::<f64>() * ddo * do_;
            for j in 0..s {
                let qk: f64 = (0..d).map(|e| q[base + i * d + e] * k[base + j * d + e]).sum::<f64>() * scale;
                let p = (qk * dq_ * dk_ - f64::from(m[row])).exp() * f64::from(z[row]);
                ps[i * s + j] = p * ss;
                let dov: f64 = (0..d).map(|e| d_o[base + i * d + e] * v[base + j * d + e]).sum();
                let g = (dov * ddo * dv_ - t) * scale * p;
                amax[3] = amax[3].max(g.abs() as f32);
                ds8[i * s + j] = q8(g * sds);
            }
        }
        for i in 0..s {
            for e in 0..d {
                let rq: f64 = (0..s).map(|j| ds8[i * s + j] * k[base + j * d + e]).sum::<f64>() * dds * dk_;
                let rk: f64 = (0..s).map(|j| ds8[j * s + i] * q[base + j * d + e]).sum::<f64>() * dds * dq_;
                let rv: f64 = (0..s).map(|j| ps[j * s + i] * d_o[base + j * d + e]).sum::<f64>() * ds_ * ddo;
                for (x, (val, sc)) in [(rq, sdq), (rk, sdk), (rv, sdv)].into_iter().enumerate() {
                    amax[x] = amax[x].max(val.abs() as f32);
                    r[x][base + i * d + e] = val * sc;
                }
            }
        }
    }
    (r, amax)
}

/// The scalar tensors of an attention graph, [1, 1, 1, 1]: float, or 64-bit integers for the seed and offset.
fn scalars(g: &mut Builder, names: &[&'static str]) {
    for &n in names {
        let t = if matches!(n, "SEED" | "OFFSET") { miopenInt64 } else { miopenFloat };
        g.tensor(n, t, &[1, 1, 1, 1], false);
    }
}

/// MIOpen's forward 8-bit attention graph (`MHA_Fwd_F8_Pattern`) of [N, H, S, D] tensors, the attention scale the
/// identity's alpha 1.
fn forward_graph(dims: [usize; 4], scale: f32) -> Builder {
    let [n, h, s, d] = dims.map(|x| x as i64);
    let (big, sq, row) = ([n, h, s, d], [n, h, s, s], [n, h, s, 1]);
    let mut g = Builder::new();
    for t in ["Q", "K", "V", "O"] {
        g.tensor(t, miopenFloat8_fnuz, &big, false);
    }
    for t in ["M", "Z_INV"] {
        g.tensor(t, miopenFloat, &row, false);
    }
    scalars(
        &mut g,
        &["DSCL_Q", "DSCL_K", "DSCL_V", "DSCL_S", "SCL_S", "SCL_O", "AMAX_S", "AMAX_O", "SEED", "OFFSET", "I_PROB"],
    );
    for t in ["T_BMM_0", "PW_S_0", "PW_S_1", "PW_S_2", "T_SUB", "T_EXP", "T_MUL_0", "T_RND", "T_MUL_1", "PW_S_3"] {
        g.virt(t, &sq);
    }
    g.virt("PW_S_4", &sq);
    g.virt("T_SUM", &row);
    for t in ["T_BMM_1", "PW_S_5", "PW_S_6"] {
        g.virt(t, &big);
    }
    g.matmul("Q", "K", "T_BMM_0");
    g.pw(MIOPEN_POINTWISE_IDENTITY, &["T_BMM_0"], "PW_S_0", Some(scale));
    g.mul("PW_S_0", "DSCL_Q", "PW_S_1");
    g.mul("PW_S_1", "DSCL_K", "PW_S_2");
    g.reduce(miopenReduceTensorOp_t::MIOPEN_REDUCE_TENSOR_MAX, "PW_S_2", "M");
    g.pw(MIOPEN_POINTWISE_SUB, &["PW_S_2", "M"], "T_SUB", None);
    g.pw(MIOPEN_POINTWISE_EXP, &["T_SUB"], "T_EXP", None);
    g.reduce(miopenReduceTensorOp_t::MIOPEN_REDUCE_TENSOR_ADD, "T_EXP", "T_SUM");
    g.pw(MIOPEN_POINTWISE_RECIPROCAL, &["T_SUM"], "Z_INV", None);
    g.mul("Z_INV", "T_EXP", "T_MUL_0");
    g.reduce(miopenReduceTensorOp_t::MIOPEN_REDUCE_TENSOR_MAX, "T_MUL_0", "AMAX_S");
    g.rng("SEED", "OFFSET", "T_RND");
    g.mul("T_RND", "T_MUL_0", "T_MUL_1");
    g.mul("T_MUL_1", "I_PROB", "PW_S_3");
    g.mul("PW_S_3", "SCL_S", "PW_S_4");
    g.matmul("PW_S_4", "V", "T_BMM_1");
    g.mul("T_BMM_1", "DSCL_S", "PW_S_5");
    g.mul("PW_S_5", "DSCL_V", "PW_S_6");
    g.mul("PW_S_6", "SCL_O", "O");
    g.reduce(miopenReduceTensorOp_t::MIOPEN_REDUCE_TENSOR_MAX, "PW_S_6", "AMAX_O");
    g
}

/// MIOpen's backward 8-bit attention graph (`MHA_Bwd_F8_Pattern`): dO in E5M2 FNUZ, the other [N, H, S, D] tensors
/// E4M3 FNUZ. The multiplications by descale O are given as dO's (O, descale O) and the scale as `scale`.
fn backward_graph(dims: [usize; 4], scale: f32) -> Builder {
    let [n, h, s, d] = dims.map(|x| x as i64);
    let (big, sq, row, big_t) = ([n, h, s, d], [n, h, s, s], [n, h, s, 1], [n, h, d, s]);
    let mut g = Builder::new();
    for t in ["Q", "K", "V", "O", "DQ", "DK", "DV"] {
        g.tensor(t, miopenFloat8_fnuz, &big, false);
    }
    g.tensor("DO", miopenBFloat8_fnuz, &big, false);
    for t in ["M", "ZINV"] {
        g.tensor(t, miopenFloat, &row, false);
    }
    scalars(
        &mut g,
        &[
            "DSCL_Q", "DSCL_K", "DSCL_V", "DSCL_S", "DSCL_O", "DSCL_DO", "DSCL_DS", "SCL_S", "SCL_DS", "SCL_DQ",
            "SCL_DK", "SCL_DV", "AMAX_DQ", "AMAX_DK", "AMAX_DV", "AMAX_DS", "SEED", "OFFSET", "I_PROB", "PROB",
        ],
    );
    for t in ["KT", "VT"] {
        g.virt(t, &big_t);
    }
    for t in [
        "MM0", "PWS0", "PWS1", "PWS2", "SUB0", "EXP0", "MULT0", "RND", "MULT1", "PWS3", "PWS4", "PWS4T", "MM2", "PWS7",
        "PWS8", "PWS9", "PWS10", "SUB1", "PWS14", "MULT3", "PWS15", "PWS15T",
    ] {
        g.virt(t, &sq);
    }
    for t in
        ["MM1", "PWS5", "PWS6", "PWS11", "PWS12", "MULT2", "PWS13", "MM3", "PWS16", "PWS17", "MM4", "PWS18", "PWS19"]
    {
        g.virt(t, &big);
    }
    g.virt("SUM0", &row);
    let max = miopenReduceTensorOp_t::MIOPEN_REDUCE_TENSOR_MAX;
    g.reshape("K", "KT");
    g.matmul("Q", "KT", "MM0");
    g.pw(MIOPEN_POINTWISE_IDENTITY, &["MM0"], "PWS0", Some(scale));
    g.mul("PWS0", "DSCL_Q", "PWS1");
    g.mul("PWS1", "DSCL_K", "PWS2");
    g.pw(MIOPEN_POINTWISE_SUB, &["PWS2", "M"], "SUB0", None);
    g.pw(MIOPEN_POINTWISE_EXP, &["SUB0"], "EXP0", None);
    g.mul("EXP0", "ZINV", "MULT0");
    g.rng("SEED", "OFFSET", "RND");
    g.mul("MULT0", "RND", "MULT1");
    g.mul("MULT1", "I_PROB", "PWS3");
    g.mul("PWS3", "SCL_S", "PWS4");
    g.reshape("PWS4", "PWS4T");
    g.matmul("PWS4T", "DO", "MM1");
    g.mul("MM1", "DSCL_S", "PWS5");
    g.mul("PWS5", "DSCL_DO", "PWS6");
    g.reduce(max, "PWS6", "AMAX_DV");
    g.mul("PWS6", "SCL_DV", "DV");
    g.reshape("V", "VT");
    g.matmul("DO", "VT", "MM2");
    g.mul("MM2", "DSCL_DO", "PWS7");
    g.mul("PWS7", "DSCL_V", "PWS8");
    g.mul("PWS8", "RND", "PWS9");
    g.mul("PWS9", "PROB", "PWS10");
    g.mul("DO", "DSCL_DO", "PWS11");
    g.mul("O", "DSCL_O", "PWS12");
    g.mul("PWS11", "PWS12", "MULT2");
    g.mul("MULT2", "PROB", "PWS13");
    g.reduce(miopenReduceTensorOp_t::MIOPEN_REDUCE_TENSOR_ADD, "PWS13", "SUM0");
    g.pw(MIOPEN_POINTWISE_SUB, &["PWS10", "SUM0"], "SUB1", None);
    g.pw(MIOPEN_POINTWISE_IDENTITY, &["SUB1"], "PWS14", Some(scale));
    g.mul("PWS14", "PWS3", "MULT3");
    g.reduce(max, "MULT3", "AMAX_DS");
    g.mul("MULT3", "SCL_DS", "PWS15");
    g.matmul("PWS15", "K", "MM3");
    g.mul("MM3", "DSCL_DS", "PWS16");
    g.mul("PWS16", "DSCL_K", "PWS17");
    g.reduce(max, "PWS17", "AMAX_DQ");
    g.mul("PWS17", "SCL_DQ", "DQ");
    g.reshape("PWS15", "PWS15T");
    g.matmul("PWS15T", "Q", "MM4");
    g.mul("MM4", "DSCL_DS", "PWS18");
    g.mul("PWS18", "DSCL_Q", "PWS19");
    g.reduce(max, "PWS19", "AMAX_DK");
    g.mul("PWS19", "SCL_DK", "DK");
    g
}

/// Device memory for the program's tensors of `g`: `given` uploaded, the rest zeroed (`len` elements of 4 bytes
/// at most); (id, pointer) of each, and the pointers by name.
fn memory(
    g: &Builder,
    given: &[(&'static str, *mut c_void)],
    len: usize,
) -> (Vec<(i64, *mut c_void)>, std::collections::HashMap<&'static str, *mut c_void>) {
    let mut by_name: std::collections::HashMap<&'static str, *mut c_void> = given.iter().copied().collect();
    let mut names: Vec<&'static str> = g.tensors.keys().copied().collect();
    names.sort();
    let mut io = vec![];
    for n in names {
        let (id, d) = g.tensors[n];
        let (s, _, virt) = get::<bool>(d, MIOPEN_ATTR_TENSOR_IS_VIRTUAL, MIOPEN_TYPE_BOOLEAN, 1);
        ok(s);
        if virt[0] {
            continue;
        }
        let p = *by_name.entry(n).or_insert_with(|| zeros::<f32>(len));
        io.push((id, p));
    }
    (io, by_name)
}

/// The engines of an attention graph: zlocm's alone, which runs MIOpen's MHA problem.
fn attention_engines(g: D) {
    let (hr, cfgs) = heuristics(g);
    assert_eq!(cfgs.len(), 1, "MIOpen's attention graphs have their MHA problem's engine only");
    destroy(hr);
}

/// MIOpen's 8-bit attention graphs, forward then backward, against a CPU model of its MHA solvers' rounding: the
/// forward's O and the backward's dQ, dK, dV in E4M3 FNUZ (dO E5M2), the amaxes, M and ZInv; each plan read back
/// from its serialized form gives the same. Then a forward with dropout matches MIOpen's MHA problem run directly.
#[test]
fn attention_fp8_graphs() {
    let Some(h) = handle() else { return };
    let dims = [2usize, 2, 24, 8];
    let [n, hh, s, d] = dims;
    let (len, rows) = (n * hh * s * d, n * hh * s);
    let a = Att::new(dims, 41);
    let want = a.forward();

    // Forward.
    let g = forward_graph(dims, a.scale);
    let gd = graph(h, &g.ops);
    attention_engines(gd);
    let [dq, dk, dv, ds, ss, so] = a.fwd;
    let mut given = vec![("Q", dev(&a.q)), ("K", dev(&a.k)), ("V", dev(&a.v))];
    for (t, v) in [("DSCL_Q", dq), ("DSCL_K", dk), ("DSCL_V", dv), ("DSCL_S", ds), ("SCL_S", ss), ("SCL_O", so)] {
        given.push((t, dev(&[v])));
    }
    given.extend([("I_PROB", dev(&[0f32])), ("SEED", dev(&[5i64])), ("OFFSET", dev(&[0i64]))]);
    let (io, mem) = memory(&g, &given, len);
    let outs = [
        (mem["O"], len, 0x80),
        (mem["M"], rows * 4, 0xff),
        (mem["Z_INV"], rows * 4, 0xff),
        // Large finite values: the amaxes are zeroed before they are taken.
        (mem["AMAX_S"], 4, 0x7f),
        (mem["AMAX_O"], 4, 0x7f),
    ];
    every_engine(h, gd, &io, &outs, |_| {
        close8(&peek::<u8>(mem["O"], len), &want.o, 0.0);
        close(&peek::<f32>(mem["M"], rows), &want.m, 1e-5);
        close(&peek::<f32>(mem["Z_INV"], rows), &want.z, 1e-5);
        close(&peek::<f32>(mem["AMAX_S"], 1), &[want.amax_s], 1e-5);
        close(&peek::<f32>(mem["AMAX_O"], 1), &[want.amax_o], 1e-4);
    });
    let (o, m, z) = (peek::<u8>(mem["O"], len), peek::<f32>(mem["M"], rows), peek::<f32>(mem["Z_INV"], rows));
    destroy(gd);

    // Backward, from the forward's O, M and ZInv.
    let d_o: Vec<u8> = data(len, 77).iter().map(|&x| to_fnuz(x * 4.0, true)).collect();
    let (want_d, want_amax) = att_backward(&a, &o, &d_o, &m, &z);
    let b = backward_graph(dims, a.scale);
    let bd = graph(h, &b.ops);
    attention_engines(bd);
    let [do_, ddo, dds, sds, sdq, sdk, sdv] = BWD;
    let mut given = vec![("Q", mem["Q"]), ("K", mem["K"]), ("V", mem["V"]), ("O", mem["O"]), ("DO", dev(&d_o))];
    given.extend([("M", mem["M"]), ("ZINV", mem["Z_INV"]), ("SEED", mem["SEED"]), ("OFFSET", mem["OFFSET"])]);
    for (t, v) in [
        ("DSCL_Q", dq),
        ("DSCL_K", dk),
        ("DSCL_V", dv),
        ("DSCL_S", ds),
        ("SCL_S", ss),
        ("DSCL_O", do_),
        ("DSCL_DO", ddo),
        ("DSCL_DS", dds),
        ("SCL_DS", sds),
        ("SCL_DQ", sdq),
        ("SCL_DK", sdk),
        ("SCL_DV", sdv),
        ("I_PROB", 1.0),
        ("PROB", 0.0),
    ] {
        given.push((t, dev(&[v])));
    }
    let (bio, bmem) = memory(&b, &given, len);
    let mut outs: Vec<Out> = ["DQ", "DK", "DV"].iter().map(|t| (bmem[t], len, 0x80)).collect();
    outs.extend(["AMAX_DQ", "AMAX_DK", "AMAX_DV", "AMAX_DS"].iter().map(|t| (bmem[t], 4, 0x7f)));
    every_engine(h, bd, &bio, &outs, |_| {
        for (t, w) in ["DQ", "DK", "DV"].iter().zip(&want_d) {
            let max = w.iter().fold(0f64, |m, x| m.max(x.abs()));
            close8(&peek::<u8>(bmem[t], len), w, 0.02 * max);
        }
        for (t, &w) in ["AMAX_DQ", "AMAX_DK", "AMAX_DV", "AMAX_DS"].iter().zip(&want_amax) {
            close(&peek::<f32>(bmem[t], 1), &[w], 0.02 * w.max(1e-3));
        }
    });
    destroy(bd);

    // Dropout: the graph drops what MIOpen's MHA problem with the same seed, offset and probability drops.
    let gd = graph(h, &g.ops);
    for (t, v) in [("SEED", 0xAA_FFFF_FFFFi64), ("OFFSET", 3)] {
        fill(mem[t], 8, 0);
        let p = dev(&[v]);
        let d = zlocm_cuda::driver().unwrap();
        unsafe { assert_eq!((d.cuMemcpy)(mem[t] as u64, p as u64, 8), 0) };
        free(p);
    }
    let prob = 0.25f32;
    fill(mem["I_PROB"], 4, 0);
    let pp = dev(&[prob]);
    unsafe { assert_eq!((zlocm_cuda::driver().unwrap().cuMemcpy)(mem["I_PROB"] as u64, pp as u64, 4), 0) };
    free(pp);
    let o_direct = zeros::<u8>(len);
    let ids = [
        (miopenTensorArgumentId_t::miopenTensorMhaQ, "Q"),
        (miopenTensorArgumentId_t::miopenTensorMhaK, "K"),
        (miopenTensorArgumentId_t::miopenTensorMhaV, "V"),
        (miopenTensorArgumentId_t::miopenTensorMhaDescaleQ, "DSCL_Q"),
        (miopenTensorArgumentId_t::miopenTensorMhaDescaleK, "DSCL_K"),
        (miopenTensorArgumentId_t::miopenTensorMhaDescaleV, "DSCL_V"),
        (miopenTensorArgumentId_t::miopenTensorMhaDescaleS, "DSCL_S"),
        (miopenTensorArgumentId_t::miopenTensorMhaScaleS, "SCL_S"),
        (miopenTensorArgumentId_t::miopenTensorMhaScaleO, "SCL_O"),
        (miopenTensorArgumentId_t::miopenTensorMhaDropoutProbability, "I_PROB"),
        (miopenTensorArgumentId_t::miopenTensorMhaDropoutSeed, "SEED"),
        (miopenTensorArgumentId_t::miopenTensorMhaDropoutOffset, "OFFSET"),
        (miopenTensorArgumentId_t::miopenTensorMhaO, "O"),
        (miopenTensorArgumentId_t::miopenTensorMhaAmaxO, "AMAX_O"),
        (miopenTensorArgumentId_t::miopenTensorMhaAmaxS, "AMAX_S"),
        (miopenTensorArgumentId_t::miopenTensorMhaM, "M"),
        (miopenTensorArgumentId_t::miopenTensorMhaZInv, "Z_INV"),
    ];
    let shape = |t: &str| -> (miopenDataType_t::Type, Vec<usize>) {
        match t {
            "Q" | "K" | "V" | "O" => (miopenFloat8_fnuz, dims.to_vec()),
            "M" | "Z_INV" => (miopenFloat, vec![n, hh, s, 1]),
            "SEED" | "OFFSET" => (miopenInt64, vec![1, 1, 1, 1]),
            _ => (miopenFloat, vec![1, 1, 1, 1]),
        }
    };
    let (m2, z2) = (zeros::<f32>(rows), zeros::<f32>(rows));
    let (as2, ao2) = (zeros::<f32>(1), zeros::<f32>(1));
    let args: Vec<(u32, miopenTensorDescriptor_t, *mut c_void)> = ids
        .iter()
        .map(|&(id, t)| {
            let (ty, lens) = shape(t);
            let p = match t {
                "O" => o_direct,
                "M" => m2,
                "Z_INV" => z2,
                "AMAX_S" => as2,
                "AMAX_O" => ao2,
                _ => mem[t],
            };
            (id, tensor(ty, &lens), p)
        })
        .collect();
    let md = {
        let mut md = null_mut();
        ok(unsafe { miopenCreateMhaDescriptor(&mut md) });
        ok(unsafe { miopenSetMhaDescriptor(md, a.scale) });
        md
    };
    let ws = mha_workspace_c(false, &args).expect("workspace");
    let wsp = zeros::<u8>(ws);
    ok(mha_run_c(h, md, false, &args, wsp, ws));
    let direct = peek::<u8>(o_direct, len);
    let dropped = peek::<u8>(o_direct, len) != o;
    assert!(dropped, "dropout changes O");
    let outs = [(mem["O"], len, 0x80), (mem["AMAX_O"], 4, 0x7f)];
    every_engine(h, gd, &io, &outs, |_| {
        assert_eq!(peek::<u8>(mem["O"], len), direct);
        assert_eq!(peek::<f32>(mem["M"], rows), peek::<f32>(m2, rows));
        assert_eq!(peek::<f32>(mem["AMAX_O"], 1), peek::<f32>(ao2, 1));
    });
    free(wsp);
    for (_, t, _) in args {
        ok(unsafe { miopenDestroyTensorDescriptor(t) });
    }
    destroy(gd);
    let mut ptrs: Vec<*mut c_void> = mem.values().copied().collect();
    ptrs.extend(bmem.iter().filter(|(k, _)| !mem.contains_key(*k) || mem[*k] != bmem[*k]).map(|(_, &p)| p));
    ptrs.extend([o_direct, m2, z2, as2, ao2]);
    ptrs.sort();
    ptrs.dedup();
    for p in ptrs {
        free(p);
    }
    g.destroy();
    b.destroy();
    ok(unsafe { miopenDestroy(h) });
}

/// The serialized plan of `plan` (`MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION`): the count MIOpen reports
/// (the bytes and a terminating zero) first, then the bytes.
fn plan_bytes(plan: D) -> Vec<u8> {
    let (s, n, first) = get::<u8>(plan, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, 1);
    ok(s);
    assert!(n > 1);
    let (s, n2, bytes) = get::<u8>(plan, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, n as usize);
    ok(s);
    assert_eq!((n2, bytes[0], bytes[n as usize - 1]), (n, first[0], 0));
    bytes
}

/// A new plan on `h` from serialized bytes, finalized: its status when setting or finalizing fails.
fn plan_from(h: miopenHandle_t, bytes: &[u8]) -> Result<D, u32> {
    let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, &[h]);
    let s = set(plan, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, bytes);
    let s = if s == 0 { finalize(plan) } else { s };
    if s != 0 {
        destroy(plan);
        return Err(s);
    }
    Ok(plan)
}

/// A MessagePack map of string keys (fewer than 16) to encoded values.
fn msgpack_map(members: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0x80 | members.len() as u8];
    for (k, v) in members {
        out.push(0xa0 | k.len() as u8);
        out.extend(k.as_bytes());
        out.extend(v);
    }
    out
}

fn msgpack_u64(v: u64) -> Vec<u8> {
    let mut out = vec![0xcf];
    out.extend(v.to_be_bytes());
    out
}

/// Plans of a convolution graph, on a cuDNN engine and on zlocm's, through their serialized form: got from one
/// plan, set on another with only a handle, finalized and run, they give the reference results and serialize to
/// the same bytes. Foreign, corrupt and truncated bytes are refused with MIOpen's statuses.
#[test]
fn plan_serialization() {
    let Some(h) = handle() else { return };
    let (n, c, hw, k, r) = (2usize, 3usize, 6usize, 4usize, 3usize);
    let xv = data(n * c * hw * hw, 21);
    let wv = data(k * c * r * r, 22);
    let want = conv_ref(&xv, &wv, n, c, hw, k, r, 1, 1);
    let x = f32_t(1, &[n as i64, c as i64, hw as i64, hw as i64]);
    let w = f32_t(2, &[k as i64, c as i64, r as i64, r as i64]);
    let y = f32_t(3, &[n as i64, k as i64, hw as i64, hw as i64]);
    let conv = conv_desc(1, 1);
    let op = conv_fwd(conv, x, w, y, 1.0, 0.0);
    let g = graph(h, &[op]);
    let (hr, cfgs) = heuristics(g);
    assert!(cfgs.len() >= 2, "a cuDNN engine and zlocm's");
    let (xp, wp) = (dev(&xv), dev(&wv));
    // Runs a plan into a new output and checks it.
    let check_run = |plan: D| {
        let yp = zeros::<f32>(want.len());
        execute(h, plan, &[(1, xp), (2, wp), (3, yp)]);
        close(&peek::<f32>(yp, want.len()), &want, 1e-3);
        free(yp);
    };
    let mut saved = Vec::new();
    // The first engine is cuDNN's best, the last zlocm's.
    for cfg in [cfgs[0], cfgs[cfgs.len() - 1]] {
        let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
        set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, &[h]);
        set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_ENGINE_CONFIG, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[cfg]);
        set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_RUN_ONLY_INTERMEDIATE_UIDS, MIOPEN_TYPE_INT64, &[3i64]);
        assert_eq!(
            get::<u8>(plan, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, 8).0,
            miopenStatusNotInitialized
        );
        ok(finalize(plan));
        let bytes = plan_bytes(plan);
        let (s, _, ws) = get::<i64>(plan, MIOPEN_ATTR_EXECUTION_PLAN_WORKSPACE_SIZE, MIOPEN_TYPE_INT64, 1);
        ok(s);
        destroy(plan);

        // Set with and without the terminating zero.
        for len in [bytes.len(), bytes.len() - 1] {
            let again = plan_from(h, &bytes[..len]).unwrap();
            let (s, _, ws2) = get::<i64>(again, MIOPEN_ATTR_EXECUTION_PLAN_WORKSPACE_SIZE, MIOPEN_TYPE_INT64, 1);
            assert_eq!((s, ws2[0]), (0, ws[0]));
            let (s, _, ids) =
                get::<i64>(again, MIOPEN_ATTR_EXECUTION_PLAN_RUN_ONLY_INTERMEDIATE_UIDS, MIOPEN_TYPE_INT64, 4);
            assert_eq!((s, ids[0]), (0, 3));
            assert_eq!(plan_bytes(again), bytes, "the plan serializes as it was read");
            check_run(again);
            destroy(again);
        }
        saved.push(bytes);
    }
    assert_ne!(saved[0], saved[1], "the engines differ");

    // The graph's descriptors are no longer needed: the plan holds its own.
    let bytes = saved[1].clone();
    destroy(hr);
    for d in [g, op, conv, x, w, y] {
        destroy(d);
    }
    let again = plan_from(h, &bytes).unwrap();
    check_run(again);
    destroy(again);

    // A serialized plan needs a handle to be finalized here; set on a finalized plan, it is refused.
    let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, &bytes);
    assert_eq!(finalize(plan), miopenStatusBadParm);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, &[h]);
    ok(finalize(plan));
    assert_eq!(
        set(plan, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, &bytes),
        miopenStatusNotInitialized
    );
    destroy(plan);

    // Refusals: the wrong type or no bytes; not MessagePack, truncated or followed by more; no header; another
    // magic number (MIOpen's); another version; a header alone.
    let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
    let name = MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION;
    assert_eq!(set(plan, name, MIOPEN_TYPE_INT64, &[1i64]), miopenStatusBadParm);
    assert_eq!(set::<u8>(plan, name, MIOPEN_TYPE_CHAR, &[]), miopenStatusBadParm);
    destroy(plan);
    // 0xc1 is the one tag MessagePack never uses.
    let garbage: Vec<u8> = [0xc1].into_iter().chain(num::xorshift(63, 5).into_iter().map(|v| v as u8)).collect();
    assert_eq!(plan_from(h, &garbage), Err(miopenStatusUnknownError));
    assert_eq!(plan_from(h, &bytes[..bytes.len() / 2]), Err(miopenStatusUnknownError));
    let mut longer = bytes.clone();
    longer.extend([1, 2]);
    assert_eq!(plan_from(h, &longer), Err(miopenStatusUnknownError));
    assert_eq!(plan_from(h, &msgpack_map(&[])), Err(miopenStatusInvalidValue));
    assert_eq!(plan_from(h, &[0x93, 1, 2, 3]), Err(miopenStatusInvalidValue));
    let header = |magic: u64, version: u64| {
        msgpack_map(&[(
            "header",
            msgpack_map(&[("magic_number", msgpack_u64(magic)), ("version", msgpack_u64(version))]),
        )])
    };
    // MIOpen's magic number is read (`dnn_miopen_formats.rs`): a header alone lacks the rest.
    assert_eq!(plan_from(h, &header(0xA4C9_C159_7ED9_E1AC, 1)), Err(miopenStatusUnknownError));
    let zlocm_magic = u64::from_be_bytes(*b"zlocmPLN");
    assert_eq!(plan_from(h, &header(zlocm_magic, 2)), Err(miopenStatusVersionMismatch));
    assert_eq!(plan_from(h, &header(zlocm_magic, 1)), Err(miopenStatusUnknownError));

    for p in [xp, wp] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn attribute_rules() {
    // Creating: types MIOpen does not make, a null output.
    let mut d = null_mut();
    assert_eq!(
        unsafe { miopenBackendCreateDescriptor(MIOPEN_BACKEND_OPERATION_CONCAT_DESCRIPTOR, &mut d) },
        miopenStatusUnsupportedOp
    );
    assert_eq!(
        unsafe { miopenBackendCreateDescriptor(MIOPEN_BACKEND_TENSOR_DESCRIPTOR, null_mut()) },
        miopenStatusBadParm
    );

    let t = create(MIOPEN_BACKEND_TENSOR_DESCRIPTOR);
    // Wrong type, wrong count, null elements, unknown attribute, MIOpen's unimplemented ones.
    assert_eq!(set(t, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_FLOAT, &[1f32]), miopenStatusBadParm);
    assert_eq!(set(t, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, &[1i64, 2]), miopenStatusBadParm);
    assert_eq!(
        unsafe { miopenBackendSetAttribute(t, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, 1, null_mut()) },
        miopenStatusBadParm
    );
    assert_eq!(set(t, MIOPEN_ATTR_CONVOLUTION_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, &[miopenFloat]), miopenStatusBadParm);
    assert_eq!(set(t, MIOPEN_ATTR_TENSOR_BYTE_ALIGNMENT, MIOPEN_TYPE_INT64, &[16i64]), miopenStatusNotImplemented);
    assert_eq!(set(t, MIOPEN_ATTR_TENSOR_DIMENSIONS, MIOPEN_TYPE_INT64, &[2i64, 0]), miopenStatusBadParm);
    // Getting before finalizing.
    assert_eq!(get::<i64>(t, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, 1).0, miopenStatusNotInitialized);
    set_ok(t, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, &[7i64]);
    set_ok(t, MIOPEN_ATTR_TENSOR_DATA_TYPE, MIOPEN_TYPE_DATA_TYPE, &[miopenHalf]);
    set_ok(t, MIOPEN_ATTR_TENSOR_DIMENSIONS, MIOPEN_TYPE_INT64, &[2i64, 3, 4, 5]);
    // A required attribute unset.
    assert_eq!(finalize(t), miopenStatusBadParm);
    set_ok(t, MIOPEN_ATTR_TENSOR_STRIDES, MIOPEN_TYPE_INT64, &[60i64, 20, 5]);
    assert_eq!(finalize(t), miopenStatusBadParm, "dimensions and strides differ in number");
    set_ok(t, MIOPEN_ATTR_TENSOR_STRIDES, MIOPEN_TYPE_INT64, &[60i64, 20, 5, 1]);
    ok(finalize(t));
    // Finalizing twice, setting after finalizing.
    assert_eq!(finalize(t), miopenStatusNotInitialized);
    assert_eq!(set(t, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, &[8i64]), miopenStatusNotInitialized);
    // Getting: the count of all, the first that fit; a single value asked for alone.
    let (s, n, v) = get::<i64>(t, MIOPEN_ATTR_TENSOR_DIMENSIONS, MIOPEN_TYPE_INT64, 2);
    ok(s);
    assert_eq!((n, v), (4, vec![2, 3]));
    let (s, n, _) = get::<i64>(t, MIOPEN_ATTR_TENSOR_STRIDES, MIOPEN_TYPE_INT64, 0);
    assert_eq!((s, n), (0, 4));
    assert_eq!(get::<i64>(t, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, 2).0, miopenStatusBadParm);
    assert_eq!(get::<i64>(t, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT32, 1).0, miopenStatusBadParm);
    let (s, _, dt) = get::<u32>(t, MIOPEN_ATTR_TENSOR_DATA_TYPE, MIOPEN_TYPE_DATA_TYPE, 1);
    assert_eq!((s, dt[0]), (0, miopenHalf));
    let (s, _, virt) = get::<u8>(t, MIOPEN_ATTR_TENSOR_IS_VIRTUAL, MIOPEN_TYPE_BOOLEAN, 1);
    assert_eq!((s, virt[0]), (0, 0));
    let mut count = 0i64;
    assert_eq!(
        unsafe {
            miopenBackendGetAttribute(t, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, 1, &mut count, null_mut())
        },
        miopenStatusBadParm
    );

    // A convolution operation: alpha and beta are required at finalizing, descriptors of the right type at setting.
    let conv = conv_desc(0, 1);
    let (s, n, pads) = get::<i64>(conv, MIOPEN_ATTR_CONVOLUTION_PRE_PADDINGS, MIOPEN_TYPE_INT64, 2);
    assert_eq!((s, n, pads), (0, 2, vec![0, 0]));
    let x = f32_t(1, &[1, 1, 4, 4]);
    let op = create(MIOPEN_BACKEND_OPERATION_CONVOLUTION_FORWARD_DESCRIPTOR);
    assert_eq!(
        set(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_X, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[conv]),
        miopenStatusUnknownError
    );
    assert_eq!(
        set(
            op,
            MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_X,
            MIOPEN_TYPE_BACKEND_DESCRIPTOR,
            &[null_mut::<miopenBackendDescriptor>()]
        ),
        miopenStatusBadParm
    );
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_CONV_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[conv]);
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_X, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_W, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
    assert_eq!(finalize(op), miopenStatusBadParm, "no Y");
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_Y, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
    assert_eq!(finalize(op), miopenStatusNotInitialized, "no alpha and beta");
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_ALPHA, MIOPEN_TYPE_DOUBLE, &[2.0f64]);
    set_ok(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_BETA, MIOPEN_TYPE_FLOAT, &[0.5f32]);
    ok(finalize(op));
    assert_eq!(finalize(op), miopenStatusBadParm, "MIOpen's convolution operations refuse a second finalize so");
    let (s, _, a) = get::<f32>(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_ALPHA, MIOPEN_TYPE_FLOAT, 1);
    assert_eq!((s, a[0]), (0, 2.0));
    let (s, _, b) = get::<f64>(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_BETA, MIOPEN_TYPE_DOUBLE, 1);
    assert_eq!((s, b[0]), (0, 0.5));
    let (s, _, xd) = get::<D>(op, MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_X, MIOPEN_TYPE_BACKEND_DESCRIPTOR, 1);
    assert_eq!((s, xd[0]), (0, x));

    // Pointwise parameters come back in the type they were set with.
    let pw = create(MIOPEN_BACKEND_POINTWISE_DESCRIPTOR);
    set_ok(pw, MIOPEN_ATTR_POINTWISE_MODE, MIOPEN_TYPE_POINTWISE_MODE, &[MIOPEN_POINTWISE_RELU_FWD]);
    assert_eq!(finalize(pw), miopenStatusBadParm, "no math precision");
    set_ok(pw, MIOPEN_ATTR_POINTWISE_MATH_PREC, MIOPEN_TYPE_DATA_TYPE, &[miopenFloat]);
    set_ok(pw, MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP, MIOPEN_TYPE_DOUBLE, &[0.25f64]);
    ok(finalize(pw));
    let (s, _, lo) = get::<f64>(pw, MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP, MIOPEN_TYPE_DOUBLE, 1);
    assert_eq!((s, lo[0]), (0, 0.25));
    assert_eq!(get::<f32>(pw, MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP, MIOPEN_TYPE_FLOAT, 1).0, miopenStatusUnknownError);
    let (s, _, hi) = get::<f32>(pw, MIOPEN_ATTR_POINTWISE_RELU_UPPER_CLIP, MIOPEN_TYPE_FLOAT, 1);
    assert_eq!((s, hi[0]), (0, f32::MAX));
    // A unary mode refuses a second input.
    let pop = create(MIOPEN_BACKEND_OPERATION_POINTWISE_DESCRIPTOR);
    set_ok(pop, MIOPEN_ATTR_OPERATION_POINTWISE_PW_DESCRIPTOR, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[pw]);
    set_ok(pop, MIOPEN_ATTR_OPERATION_POINTWISE_XDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
    set_ok(pop, MIOPEN_ATTR_OPERATION_POINTWISE_BDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
    set_ok(pop, MIOPEN_ATTR_OPERATION_POINTWISE_YDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
    assert_eq!(finalize(pop), miopenStatusBadParm);
    // Unfinalized descriptors are refused where MIOpen requires finalized ones.
    let raw = create(MIOPEN_BACKEND_TENSOR_DESCRIPTOR);
    assert_eq!(
        set(pop, MIOPEN_ATTR_OPERATION_POINTWISE_TDESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[raw]),
        miopenStatusBadParm
    );
    // A graph needs a handle and operations; the operations must be finalized.
    let g = create(MIOPEN_BACKEND_OPERATIONGRAPH_DESCRIPTOR);
    assert_eq!(set(g, MIOPEN_ATTR_OPERATIONGRAPH_OPS, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[pop]), miopenStatusBadParm);
    assert_eq!(set(g, MIOPEN_ATTR_OPERATIONGRAPH_OPS, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[op, op]), miopenStatusBadParm);
    assert_eq!(finalize(g), miopenStatusBadParm);
    assert_eq!(
        get::<i64>(g, MIOPEN_ATTR_OPERATIONGRAPH_ENGINE_GLOBAL_COUNT, MIOPEN_TYPE_INT64, 1).0,
        miopenStatusNotInitialized
    );
    // An engine of an unfinalized graph.
    let e = create(MIOPEN_BACKEND_ENGINE_DESCRIPTOR);
    assert_eq!(set(e, MIOPEN_ATTR_ENGINE_OPERATION_GRAPH, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[g]), miopenStatusBadParm);
    assert_eq!(set(e, MIOPEN_ATTR_ENGINE_GLOBAL_INDEX, MIOPEN_TYPE_INT64, &[-1i64]), miopenStatusInternalError);
    assert_eq!(finalize(e), miopenStatusNotInitialized);
    // Variant packs: ids and pointers once each, the workspace not among them.
    let pack = create(MIOPEN_BACKEND_VARIANT_PACK_DESCRIPTOR);
    assert_eq!(set(pack, MIOPEN_ATTR_VARIANT_PACK_UNIQUE_IDS, MIOPEN_TYPE_INT64, &[1i64, 1]), miopenStatusBadParm);
    let (p1, p2) = (16usize as *mut c_void, 32usize as *mut c_void);
    set_ok(pack, MIOPEN_ATTR_VARIANT_PACK_UNIQUE_IDS, MIOPEN_TYPE_INT64, &[1i64, 2]);
    set_ok(pack, MIOPEN_ATTR_VARIANT_PACK_DATA_POINTERS, MIOPEN_TYPE_VOID_PTR, &[p1, p2]);
    set_ok(pack, MIOPEN_ATTR_VARIANT_PACK_WORKSPACE, MIOPEN_TYPE_VOID_PTR, &[p2]);
    assert_eq!(finalize(pack), miopenStatusBadParm);
    assert_eq!(
        set(pack, MIOPEN_ATTR_VARIANT_PACK_INTERMEDIATES, MIOPEN_TYPE_VOID_PTR, &[p1]),
        miopenStatusNotImplemented
    );
    // Executing what is not a plan.
    assert_eq!(unsafe { miopenBackendExecute(null_mut(), t, pack) }, miopenStatusBadParm);

    for d in [t, conv, x, op, pw, pop, raw, g, e, pack] {
        destroy(d);
    }
    ok(unsafe { miopenBackendDestroyDescriptor(null_mut()) });
}

/// Descriptors in the program's memory (`miopenBackendInitialize`): too small, misaligned, of a type MIOpen does
/// not make, or null are refused; one that fits works as a created one.
#[test]
fn initialize_in_place() {
    let mut mem = vec![0u64; 128];
    let p = mem.as_mut_ptr().cast::<miopenBackendDescriptor>();
    let size = mem.len() * 8;
    assert_eq!(unsafe { miopenBackendInitialize(p, MIOPEN_BACKEND_TENSOR_DESCRIPTOR, 8) }, miopenStatusBadParm);
    let off = unsafe { p.cast::<u8>().add(1) }.cast();
    assert_eq!(
        unsafe { miopenBackendInitialize(off, MIOPEN_BACKEND_TENSOR_DESCRIPTOR, size - 1) },
        miopenStatusBadParm
    );
    assert_eq!(
        unsafe { miopenBackendInitialize(p, MIOPEN_BACKEND_OPERATION_SIGNAL_DESCRIPTOR, size) },
        miopenStatusUnsupportedOp
    );
    assert_eq!(
        unsafe { miopenBackendInitialize(null_mut(), MIOPEN_BACKEND_TENSOR_DESCRIPTOR, size) },
        miopenStatusBadParm
    );
    ok(unsafe { miopenBackendInitialize(p, MIOPEN_BACKEND_TENSOR_DESCRIPTOR, size) });
    set_ok(p, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, &[5i64]);
    set_ok(p, MIOPEN_ATTR_TENSOR_DATA_TYPE, MIOPEN_TYPE_DATA_TYPE, &[miopenFloat]);
    set_ok(p, MIOPEN_ATTR_TENSOR_DIMENSIONS, MIOPEN_TYPE_INT64, &[3i64]);
    set_ok(p, MIOPEN_ATTR_TENSOR_STRIDES, MIOPEN_TYPE_INT64, &[1i64]);
    ok(finalize(p));
    let (s, _, id) = get::<i64>(p, MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, 1);
    assert_eq!((s, id[0]), (0, 5));
    // Ending it leaves the memory to the program.
    destroy(p);
    assert_eq!(finalize(p), miopenStatusBadParm, "an ended descriptor is no descriptor");
    drop(mem);
}

/// The pairs of `src/backend/names.rs` against MIOpen's generated bindings and cuDNN's `cudnn_graph_v9.h` (found
/// from `ZLOCM_NVIDIA_LIBS`, `.../lib` beside `.../include`): every MIOpen name exists, every cuDNN name has the
/// value given, and the names agree past their prefixes outside the renamed tables.
#[test]
fn translation_tables_match_headers() {
    let root = env!("CARGO_MANIFEST_DIR");
    let names = std::fs::read_to_string(format!("{root}/src/backend/names.rs")).unwrap();
    let miopen = std::fs::read_to_string(format!("{root}/../zlocm-dnn-sys/src/miopen.rs")).unwrap();
    let Some(header) = std::env::var("ZLOCM_NVIDIA_LIBS")
        .ok()
        .and_then(|l| std::fs::read_to_string(std::path::Path::new(&l).join("../include/cudnn_graph_v9.h")).ok())
    else {
        eprintln!("no cudnn_graph_v9.h beside ZLOCM_NVIDIA_LIBS: skipped");
        return;
    };
    // `NAME [CUDNN_DEPRECATED_ENUM] = value` anywhere in the header, NAME not part of a longer name.
    let cudnn_value = |name: &str| -> Option<u32> {
        header.match_indices(name).find_map(|(i, _)| {
            let before = header[..i].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            let rest = header[i + name.len()..].trim_start();
            let rest = rest.strip_prefix("CUDNN_DEPRECATED_ENUM").unwrap_or(rest).trim_start();
            let v = rest.strip_prefix('=')?.trim_start();
            if before {
                return None;
            }
            v.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
        })
    };
    let miopen_has = |name: &str| miopen.contains(&format!("pub const {name}: Type = "));
    let mut pairs = 0;
    for table in names.split("table! {").skip(1) {
        let renamed = table.contains("/// Renamed");
        let flat: String = table.split_whitespace().collect::<Vec<_>>().join(" ");
        for entry in flat.split(',') {
            let Some((m, c)) = entry.split_once("=>") else { continue };
            let m = m.trim().rsplit(' ').next().unwrap();
            let (c, v) = c.split_once('=').unwrap();
            let (c, v) = (c.trim(), v.trim().parse::<u32>().unwrap());
            assert!(miopen_has(m), "{m} is not a MIOpen value");
            assert_eq!(cudnn_value(c), Some(v), "{c}");
            if !renamed {
                assert_eq!(m.strip_prefix("MIOPEN_"), c.strip_prefix("CUDNN_"), "{m} => {c}");
            }
            pairs += 1;
        }
    }
    // cuDNN values MIOpen has no counterpart of: `pub const CUDNN_X: u32 = value;`.
    for l in names.lines() {
        if let Some(rest) = l.trim().strip_prefix("pub const CUDNN_") {
            let (name, v) = rest.split_once(": u32 = ").unwrap();
            let v: u32 = v.trim_end_matches(';').parse().unwrap();
            assert_eq!(cudnn_value(&format!("CUDNN_{name}")), Some(v), "CUDNN_{name}");
            pairs += 1;
        }
    }
    assert!(pairs > 200, "{pairs} pairs read");
}
