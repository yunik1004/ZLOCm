//! zlocm-dnn (`backend`): MIOpen's backend (graph) API. Graphs without a MIOpen pattern (convolutions alone, an
//! add and ReLU, attention from basic operations, an FNUZ conversion, the convolution pattern without a bias) have no
//! engines, as in MIOpen. MIOpen's convolution + bias + residual add + ReLU pattern and its 8-bit attention graphs
//! (forward and backward, run as its MHA problems) are planned and executed on every engine their heuristics offer,
//! against CPU references; each plan is also read back from its serialized form and run again into outputs filled
//! with NaNs, its results checked again. Serialized plans are MIOpen's bytes; foreign or corrupt ones are refused
//! with MIOpen's statuses. Attribute rules: types and counts, required attributes, finalizing twice, getting before
//! finalizing, descriptors in the program's memory, descriptors of the wrong type. `MIOPEN_DEBUG_ATTN_NAIVE_FWD` and
//! `_BWD` set false leave the attention graphs of their direction without engines (checked in child runs of this
//! binary, the variables being read once per process). GPU tests return early, passing, without a CUDA device or
//! cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/process.rs"]
mod process;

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

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Plan bytes `b` with the find 2.0 solution they hold (if any) loaded and saved again: what MIOpen writes for a plan
/// it read from them.
fn resaved(b: &[u8]) -> Vec<u8> {
    let key = b"\xa8solution";
    let Some(at) = b.windows(key.len()).position(|w| w == key) else { return b.to_vec() };
    let mut i = at + key.len();
    let n = match b[i] {
        0xd9 => (b[i + 1] as usize, 2),
        0xda => (u16::from_be_bytes([b[i + 1], b[i + 2]]) as usize, 3),
        0xdb => (u32::from_be_bytes([b[i + 1], b[i + 2], b[i + 3], b[i + 4]]) as usize, 5),
        t => ((t & 0x1f) as usize, 1),
    };
    i += n.1;
    let text = &b[i..i + n.0];
    let mut raw = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for &c in text.iter().take_while(|&&c| c != b'=') {
        acc = acc << 6 | B64.iter().position(|&x| x == c).unwrap() as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            raw.push((acc >> bits) as u8);
        }
    }
    let mut sol = null_mut();
    ok(unsafe { miopenLoadSolution(&mut sol, raw.as_ptr().cast(), raw.len()) });
    let mut size = 0usize;
    ok(unsafe { miopenGetSolutionSize(sol, &mut size) });
    let mut again = vec![0u8; size];
    ok(unsafe { miopenSaveSolution(sol, again.as_mut_ptr().cast()) });
    ok(unsafe { miopenDestroySolution(sol) });
    let mut enc = Vec::new();
    for chunk in again.chunks(3) {
        let v = chunk.iter().enumerate().fold(0u32, |a, (k, &x)| a | u32::from(x) << (16 - 8 * k));
        for k in 0..=chunk.len() {
            enc.push(B64[(v >> (18 - 6 * k) & 63) as usize]);
        }
        enc.extend(std::iter::repeat_n(b'=', 3 - chunk.len()));
    }
    assert_eq!(enc.len(), text.len());
    [&b[..i], &enc[..], &b[i + text.len()..]].concat()
}

/// Plans `cfg` on `h` and runs it with the tensors `io` (id, device pointer), the outputs `outs` filled first, then
/// `check`s the outputs; the plan's status when it fails. Then the plan read back from its serialized form, which
/// serializes as MIOpen's (`resaved`), runs the same way into refilled outputs, and they are checked again.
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
    // A find 2.0 executor's solution is the one read, saved again (its tensors in the order MIOpen's map gives after
    // emplacing them as read).
    assert_eq!(plan_bytes(again), resaved(&bytes));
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
    ok(execute_status(h, plan, io));
}

/// `execute`, giving MIOpen's status.
fn execute_status(h: miopenHandle_t, plan: D, io: &[(i64, *mut c_void)]) -> u32 {
    let (s, _, ws) = get::<i64>(plan, MIOPEN_ATTR_EXECUTION_PLAN_WORKSPACE_SIZE, MIOPEN_TYPE_INT64, 1);
    ok(s);
    let wsp = zeros::<u8>(ws[0] as usize + 1);
    // Workspace holds no zeros a run could rely on.
    fill(wsp, ws[0] as usize + 1, 0x3f);
    let pack = create(MIOPEN_BACKEND_VARIANT_PACK_DESCRIPTOR);
    let ids: Vec<i64> = io.iter().map(|p| p.0).collect();
    let ptrs: Vec<*mut c_void> = io.iter().map(|p| p.1).collect();
    set_ok(pack, MIOPEN_ATTR_VARIANT_PACK_UNIQUE_IDS, MIOPEN_TYPE_INT64, &ids);
    set_ok(pack, MIOPEN_ATTR_VARIANT_PACK_DATA_POINTERS, MIOPEN_TYPE_VOID_PTR, &ptrs);
    set_ok(pack, MIOPEN_ATTR_VARIANT_PACK_WORKSPACE, MIOPEN_TYPE_VOID_PTR, &[wsp]);
    ok(finalize(pack));
    let s = unsafe { miopenBackendExecute(h, plan, pack) };
    free(wsp);
    destroy(pack);
    s
}

/// NHWC strides of NCHW dimensions.
fn nhwc(d: &[i64]) -> Vec<i64> {
    vec![d[1] * d[2] * d[3], 1, d[3] * d[1], d[1]]
}

/// NCHW data of dimensions `d` laid out NHWC.
fn to_nhwc(v: &[f32], d: [usize; 4]) -> Vec<f32> {
    let [_, c, h, w] = d;
    let mut out = vec![0f32; v.len()];
    for (i, &x) in v.iter().enumerate() {
        let (b, ch, y, xx) = (i / (c * h * w), (i / (h * w)) % c, (i / w) % h, i % w);
        out[((b * h + y) * w + xx) * c + ch] = x;
    }
    out
}

/// A finalized float tensor descriptor, NHWC when `nhwc_layout`, else packed NCHW.
fn f32_l(id: i64, dims: &[i64], nhwc_layout: bool, virt: bool) -> D {
    let strides = if nhwc_layout { nhwc(dims) } else { packed(dims) };
    tensor_of(id, miopenFloat, dims, &strides, virt)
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

/// The engines `g` has, by its count and its heuristics, which agree.
fn engine_count(g: D) -> usize {
    let (hr, cfgs) = heuristics(g);
    destroy(hr);
    cfgs.len()
}

/// Graphs none of MIOpen's three patterns matches have no engines (MIOpen's `findEngines` returns none,
/// `find_engine.cpp:1038-1057`), and an engine of one cannot be made: convolutions forward, backward data and backward
/// filter alone, a broadcast add and ReLU, attention built from basic operations unlike MIOpen's patterns, an FNUZ
/// conversion, and the convolution + add + add + ReLU pattern where neither addition adds a bias (MIOpen's
/// `isBiasNode`).
#[test]
fn unmatched_graphs_have_no_engines() {
    let Some(h) = handle() else { return };
    let (n, c, hw, k, r) = (2i64, 3i64, 7i64, 4i64, 3i64);
    let x = f32_t(1, &[n, c, hw, hw]);
    let w = f32_t(2, &[k, c, r, r]);
    let y = f32_t(3, &[n, k, hw, hw]);
    let conv = conv_desc(1, 1);
    let mut descs = vec![x, w, y, conv];
    let mut graphs = Vec::new();
    let fwd = conv_fwd(conv, x, w, y, 1.0, 0.0);
    graphs.push(graph(h, &[fwd]));
    descs.push(fwd);
    let attrs = |ty, names: [u32; 6]| {
        let op = create(ty);
        set_ok(op, names[0], MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[conv]);
        set_ok(op, names[1], MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[x]);
        set_ok(op, names[2], MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[w]);
        set_ok(op, names[3], MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[y]);
        set_ok(op, names[4], MIOPEN_TYPE_FLOAT, &[1f32]);
        set_ok(op, names[5], MIOPEN_TYPE_FLOAT, &[0f32]);
        ok(finalize(op));
        op
    };
    for (ty, names) in [
        (
            MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_DATA_DESCRIPTOR,
            [
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_CONV_DESC,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_DX,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_W,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_DY,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_ALPHA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_BETA,
            ],
        ),
        (
            MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_FILTER_DESCRIPTOR,
            [
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_CONV_DESC,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_X,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_DW,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_DY,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_ALPHA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_BETA,
            ],
        ),
    ] {
        let op = attrs(ty, names);
        graphs.push(graph(h, &[op]));
        descs.push(op);
    }

    // A broadcast add and ReLU.
    let dims = [2i64, 3, 4, 5];
    let (xa, ba, ta, ya) = (f32_t(10, &dims), f32_t(11, &[1, 3, 1, 1]), virt_t(12, &dims), f32_t(13, &dims));
    let (add, relu) = (pw_desc(MIOPEN_POINTWISE_ADD), pw_desc(MIOPEN_POINTWISE_RELU_FWD));
    let (op1, op2) = (pw_op(add, &[xa, ba], ta), pw_op(relu, &[ta], ya));
    graphs.push(graph(h, &[op2, op1]));
    descs.extend([xa, ba, ta, ya, add, relu, op1, op2]);

    // Softmax attention from basic operations: S = Q K, M = max S, E = exp(S - M), Z = sum E, P = E / Z, O = P V.
    let (b, sq, dd) = (2i64, 5i64, 4i64);
    let q = f32_t(30, &[b, sq, dd]);
    let kt = f32_t(31, &[b, dd, sq]);
    let v = f32_t(32, &[b, sq, dd]);
    let o = f32_t(33, &[b, sq, dd]);
    let sm = virt_t(40, &[b, sq, sq]);
    let mx = virt_t(41, &[b, sq, 1]);
    let sub = virt_t(42, &[b, sq, sq]);
    let ex = virt_t(43, &[b, sq, sq]);
    let sum = virt_t(44, &[b, sq, 1]);
    let inv = virt_t(45, &[b, sq, 1]);
    let p = virt_t(46, &[b, sq, sq]);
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
    let ops = [
        matmul_op(mm, q, kt, sm),
        reduction_op(rmax, sm, mx),
        pw_op(psub, &[sm, mx], sub),
        pw_op(pexp, &[sub], ex),
        reduction_op(radd, ex, sum),
        pw_op(precip, &[sum], inv),
        pw_op(pmul, &[inv, ex], p),
        matmul_op(mm, p, v, o),
    ];
    graphs.push(graph(h, &ops));
    descs.extend(ops);
    descs.extend([q, kt, v, o, sm, mx, sub, ex, sum, inv, p, mm, rmax, radd, psub, pexp, precip, pmul]);

    // An FNUZ conversion.
    let x8 = tensor_of(60, miopenFloat8_fnuz, &[1, 16], &[16, 1], false);
    let xf = f32_t(61, &[1, 16]);
    let id = pw_desc(MIOPEN_POINTWISE_IDENTITY);
    let op = pw_op(id, &[x8], xf);
    graphs.push(graph(h, &[op]));
    descs.extend([x8, xf, id, op]);

    // Convolution, two full-size additions, ReLU: no bias.
    let ydims = [n, k, hw, hw];
    let (cy, z1, a0, z2, a1, yr) = (
        virt_t(70, &ydims),
        f32_t(71, &ydims),
        virt_t(72, &ydims),
        f32_t(73, &ydims),
        virt_t(74, &ydims),
        f32_t(75, &ydims),
    );
    let c0 = conv_fwd(conv, x, w, cy, 1.0, 0.0);
    let (o1, o2, o3) = (pw_op(add, &[cy, z1], a0), pw_op(add, &[a0, z2], a1), pw_op(relu, &[a1], yr));
    graphs.push(graph(h, &[c0, o1, o2, o3]));
    descs.extend([cy, z1, a0, z2, a1, yr, c0, o1, o2, o3]);

    for &g in &graphs {
        assert_eq!(engine_count(g), 0);
        let e = create(MIOPEN_BACKEND_ENGINE_DESCRIPTOR);
        set_ok(e, MIOPEN_ATTR_ENGINE_OPERATION_GRAPH, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[g]);
        set_ok(e, MIOPEN_ATTR_ENGINE_GLOBAL_INDEX, MIOPEN_TYPE_INT64, &[0i64]);
        assert_eq!(finalize(e), miopenStatusBadParm);
        destroy(e);
        destroy(g);
    }
    descs.sort();
    descs.dedup();
    for d in descs {
        destroy(d);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The bytes MIOpen 7.2.4 writes for a convolution + bias + residual add + ReLU plan, built here as its JSON library
/// builds them: `y = relu(alpha conv(x, w) + z + bias)`.
/// x, w, z and y are NHWC when `nhwc_layout`; the bias is packed.
fn conv_plan_bytes(
    ids: [i64; 5],
    dims: [[i64; 4]; 5],
    nhwc_layout: bool,
    alpha: f32,
    sm: i64,
    intermediates: &[i64],
) -> Vec<u8> {
    let i = |v: &[i64]| J::A(v.iter().map(|&x| J::I(x.into())).collect());
    let tensor = |n: usize| {
        J::O(vec![
            ("lengths", i(&dims[n])),
            ("strides", i(&if nhwc_layout && n != 3 { nhwc(&dims[n]) } else { packed(&dims[n]) })),
            ("packed", J::B(true)),
            ("type", J::I(miopenFloat.into())),
            ("id", J::I(ids[n].into())),
            ("is_virtual", J::B(false)),
        ])
    };
    let executor = J::O(vec![
        ("name", J::S("ConvBiasResAddActivForwardExecutor".into())),
        ("x_tensor", tensor(0)),
        ("w_tensor", tensor(1)),
        (
            "convolution",
            J::O(vec![
                ("spatial_dims", J::I(2)),
                ("dilations", i(&[1, 1])),
                ("filter_dtrides", i(&[1, 1])),
                ("pre_paddings", i(&[1, 1])),
                ("post_paddings", i(&[1, 1])),
                ("comp_type", J::S("miopenFloat".into())),
                ("mode", J::S("miopenConvolution".into())),
            ]),
        ),
        ("group_count", J::I(1)),
        ("z_tensor", tensor(2)),
        ("bias_tensor", tensor(3)),
        ("y_tensor", tensor(4)),
        ("alpha1", J::F(alpha.into())),
        ("alpha2", J::F(1.0)),
        ("activation_alpha", J::F(1.0)),
    ]);
    J::O(vec![
        ("header", J::O(vec![("magic_number", J::I(0xa4c9_c159_7ed9_e1ac)), ("version", J::I(1))])),
        ("engine_cfg", J::O(vec![("executor", executor), ("global_index", J::I(0)), ("sm_count", J::I(sm.into()))])),
        ("intermediate_ids", i(intermediates)),
    ])
    .bytes()
}

/// MIOpen's convolution + bias + residual add + ReLU pattern, the residual addition first or the bias first, NHWC
/// and NCHW: one engine, MIOpen's executor, whose plan serializes to MIOpen's bytes. NHWC runs against a CPU
/// reference; NCHW is refused at execution with `miopenStatusUnsupportedOp`, as in MIOpen on gfx950, where the
/// executor's `miopenConvolutionBiasActivationForward` (`conv_bias_res_add_activ_forward_executor.cpp:92`) has only
/// `ConvCKIgemmFwdBiasResAddActivFused`, NHWC only, for a convolution with z.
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
    let want = to_nhwc(&want, [n, k, hw, hw]);
    let xdims = [n as i64, c as i64, hw as i64, hw as i64];
    let wdims = [k as i64, c as i64, r as i64, r as i64];
    let ydims = [n as i64, k as i64, hw as i64, hw as i64];
    let bdims = [1, k as i64, 1, 1];
    let xp = dev(&to_nhwc(&xv, [n, c, hw, hw]));
    let wp = dev(&to_nhwc(&wv, [k, c, r, r]));
    let zp = dev(&to_nhwc(&zv, [n, k, hw, hw]));
    let bp = dev(&bv);
    for (nl, bias_first) in [(true, false), (true, true), (false, false)] {
        let x = f32_l(20, &xdims, nl, false);
        let w = f32_l(21, &wdims, nl, false);
        let cy = f32_l(22, &ydims, nl, true);
        let z = f32_l(23, &ydims, nl, false);
        let a0 = f32_l(24, &ydims, nl, true);
        let bias = f32_t(25, &bdims);
        let a1 = f32_l(26, &ydims, nl, true);
        let y = f32_l(27, &ydims, nl, false);
        let conv = conv_desc(1, 1);
        // Beta 1 into a virtual output: there is nothing to blend.
        let op0 = conv_fwd(conv, x, w, cy, alpha, 1.0);
        let (add, relu) = (pw_desc(MIOPEN_POINTWISE_ADD), pw_desc(MIOPEN_POINTWISE_RELU_FWD));
        let (first, second) = if bias_first { (bias, z) } else { (z, bias) };
        let op1 = pw_op(add, &[cy, first], a0);
        let op2 = pw_op(add, &[second, a0], a1);
        let op3 = pw_op(relu, &[a1], y);
        let g = graph(h, &[op3, op1, op0, op2]);
        let yp = zeros::<f32>(want.len());
        let io = [(20, xp), (21, wp), (23, zp), (25, bp), (27, yp)];
        if nl {
            assert_eq!(
                every_engine(h, g, &io, &[(yp, want.len() * 4, 0xff)], |_| {
                    close(&peek::<f32>(yp, want.len()), &want, 1e-3);
                }),
                1
            );
        }
        // The plan's bytes are MIOpen's; NCHW plans finalize and serialize but do not run.
        let (hr, cfgs) = heuristics(g);
        assert_eq!(cfgs.len(), 1);
        let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
        set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, &[h]);
        set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_ENGINE_CONFIG, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[cfgs[0]]);
        ok(finalize(plan));
        let dims = [xdims, wdims, ydims, bdims, ydims];
        let want_bytes = conv_plan_bytes([20, 21, 23, 25, 27], dims, nl, alpha, 0, &[]);
        let bytes = plan_bytes(plan);
        assert_eq!(bytes, [want_bytes.as_slice(), &[0]].concat());
        if !nl {
            assert_eq!(execute_status(h, plan, &io), miopenStatusUnsupportedOp);
            let again = plan_from(h, &bytes).unwrap();
            assert_eq!(plan_bytes(again), bytes);
            assert_eq!(execute_status(h, again, &io), miopenStatusUnsupportedOp);
            destroy(again);
        }
        destroy(plan);
        destroy(hr);
        free(yp);
        for d in [g, op0, op1, op2, op3, add, relu, conv, x, w, cy, z, a0, bias, a1, y] {
            destroy(d);
        }
    }
    for p in [xp, wp, zp, bp] {
        free(p);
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

// --- MIOpen's attention graphs ------------------------------------------------------------------------------------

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

/// The scalar tensors of an attention graph, [1, 1, 1, 1]: float, or 64-bit integers for the seed and offset.
fn scalars(g: &mut Builder, names: &[&'static str]) {
    for &n in names {
        let t = if matches!(n, "SEED" | "OFFSET") { miopenInt64 } else { miopenFloat };
        g.tensor(n, t, &[1, 1, 1, 1], false);
    }
}

/// MIOpen's forward attention graph (`MHA_Fwd_F8_Pattern`, which matches the graph's shape whatever its types) of
/// [N, H, S, D] tensors of type `t`, the attention scale the identity's alpha 1.
fn forward_graph(dims: [usize; 4], scale: f32, t: u32) -> Builder {
    let [n, h, s, d] = dims.map(|x| x as i64);
    let (big, sq, row) = ([n, h, s, d], [n, h, s, s], [n, h, s, 1]);
    let mut g = Builder::new();
    for name in ["Q", "K", "V", "O"] {
        g.tensor(name, t, &big, false);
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

/// MIOpen's backward attention graph (`MHA_Bwd_F8_Pattern`): dO of type `tdo`, the other [N, H, S, D] tensors of
/// type `t`. The multiplications by descale O are given as dO's (O, descale O) and the scale as `scale`.
fn backward_graph(dims: [usize; 4], scale: f32, t: u32, tdo: u32) -> Builder {
    let [n, h, s, d] = dims.map(|x| x as i64);
    let (big, sq, row, big_t) = ([n, h, s, d], [n, h, s, s], [n, h, s, 1], [n, h, d, s]);
    let mut g = Builder::new();
    for name in ["Q", "K", "V", "O", "DQ", "DK", "DV"] {
        g.tensor(name, t, &big, false);
    }
    g.tensor("DO", tdo, &big, false);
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

/// The engines of an attention graph: its MHA problem's find 2.0 solutions, one.
fn attention_engines(g: D) {
    let (hr, cfgs) = heuristics(g);
    assert_eq!(cfgs.len(), 1, "MIOpen's attention graphs have their MHA problem's solutions as engines");
    destroy(hr);
}

/// MIOpen's attention graphs: in E4M3 FNUZ (dO E5M2) they have no engine, MIOpen 7.2.4's MHA solvers taking 8-bit
/// tensors only with `USE_ROCBLAS_EX3`, false in its rocBLAS-5 build. In float, each engine (and its plan read back
/// from its serialized form) gives what MIOpen's MHA problem run directly gives, bit for bit: the forward with
/// dropout, then the backward from its O, M and ZInv, whose variant pack may not hold I_PROB.
#[test]
fn attention_graphs() {
    let Some(h) = handle() else { return };
    let dims = [2usize, 2, 24, 8];
    let [n, hh, s, d] = dims;
    let (len, rows) = (n * hh * s * d, n * hh * s);
    let scale = 0.37f32;
    let (g, b) = (
        forward_graph(dims, scale, miopenFloat8_fnuz),
        backward_graph(dims, scale, miopenFloat8_fnuz, miopenBFloat8_fnuz),
    );
    let (gd, bd) = (graph(h, &g.ops), graph(h, &b.ops));
    assert_eq!((engine_count(gd), engine_count(bd)), (0, 0), "8-bit attention graphs");
    destroy(gd);
    destroy(bd);
    g.destroy();
    b.destroy();
    let md = {
        let mut md = null_mut();
        ok(unsafe { miopenCreateMhaDescriptor(&mut md) });
        ok(unsafe { miopenSetMhaDescriptor(md, scale) });
        md
    };
    use miopenTensorArgumentId_t::*;
    // The direct problem of the graph's tensors `names` (graph name, argument id) in `mem`, outputs redirected.
    let direct = |backward: bool,
                  names: &[(&'static str, u32)],
                  mem: &std::collections::HashMap<&str, *mut c_void>,
                  outs: &std::collections::HashMap<&str, *mut c_void>| {
        let shape = |t: &str| -> (miopenDataType_t::Type, Vec<usize>) {
            match t {
                "Q" | "K" | "V" | "O" | "DO" | "DQ" | "DK" | "DV" => (miopenFloat, dims.to_vec()),
                "M" | "Z_INV" | "ZINV" => (miopenFloat, vec![n, hh, s, 1]),
                "SEED" | "OFFSET" => (miopenInt64, vec![1, 1, 1, 1]),
                _ => (miopenFloat, vec![1, 1, 1, 1]),
            }
        };
        let args: Vec<(u32, miopenTensorDescriptor_t, *mut c_void)> = names
            .iter()
            .map(|&(t, id)| {
                let (ty, lens) = shape(t);
                (id, tensor(ty, &lens), *outs.get(t).unwrap_or(&mem[t]))
            })
            .collect();
        let ws = mha_workspace_c(backward, &args).expect("workspace");
        let wsp = zeros::<u8>(ws);
        ok(mha_run_c(h, md, backward, &args, wsp, ws));
        free(wsp);
        for (_, t, _) in args {
            ok(unsafe { miopenDestroyTensorDescriptor(t) });
        }
    };

    // Forward, with dropout.
    let g = forward_graph(dims, scale, miopenFloat);
    let gd = graph(h, &g.ops);
    attention_engines(gd);
    let mut given = vec![("Q", dev(&data(len, 1))), ("K", dev(&data(len, 2))), ("V", dev(&data(len, 3)))];
    for (t, v) in
        [("DSCL_Q", 1.0f32), ("DSCL_K", 1.0), ("DSCL_V", 1.0), ("DSCL_S", 1.0), ("SCL_S", 1.0), ("SCL_O", 1.0)]
    {
        given.push((t, dev(&[v])));
    }
    given.extend([("I_PROB", dev(&[0.25f32])), ("SEED", dev(&[0xAA_FFFF_FFFFi64])), ("OFFSET", dev(&[3i64]))]);
    let (io, mem) = memory(&g, &given, len);
    let fwd_names = [
        ("Q", miopenTensorMhaQ),
        ("K", miopenTensorMhaK),
        ("V", miopenTensorMhaV),
        ("DSCL_Q", miopenTensorMhaDescaleQ),
        ("DSCL_K", miopenTensorMhaDescaleK),
        ("DSCL_V", miopenTensorMhaDescaleV),
        ("DSCL_S", miopenTensorMhaDescaleS),
        ("SCL_S", miopenTensorMhaScaleS),
        ("SCL_O", miopenTensorMhaScaleO),
        ("I_PROB", miopenTensorMhaDropoutProbability),
        ("SEED", miopenTensorMhaDropoutSeed),
        ("OFFSET", miopenTensorMhaDropoutOffset),
        ("O", miopenTensorMhaO),
        ("AMAX_O", miopenTensorMhaAmaxO),
        ("AMAX_S", miopenTensorMhaAmaxS),
        ("M", miopenTensorMhaM),
        ("Z_INV", miopenTensorMhaZInv),
    ];
    let fwd_outs = [("O", len), ("M", rows), ("Z_INV", rows), ("AMAX_S", 1), ("AMAX_O", 1)];
    let want: std::collections::HashMap<&str, *mut c_void> =
        fwd_outs.iter().map(|&(t, l)| (t, zeros::<f32>(l))).collect();
    direct(false, &fwd_names, &mem, &want);
    let outs: Vec<Out> = fwd_outs.iter().map(|&(t, l)| (mem[t], l * 4, 0xff)).collect();
    every_engine(h, gd, &io, &outs, |_| {
        for &(t, l) in &fwd_outs {
            assert_eq!(peek::<u32>(mem[t], l), peek::<u32>(want[t], l), "forward {t}");
        }
    });
    destroy(gd);

    // Backward, from the forward's O, M and ZInv.
    let b = backward_graph(dims, scale, miopenFloat, miopenFloat);
    let bd = graph(h, &b.ops);
    attention_engines(bd);
    let mut given =
        vec![("Q", mem["Q"]), ("K", mem["K"]), ("V", mem["V"]), ("O", want["O"]), ("DO", dev(&data(len, 4)))];
    given.extend([("M", want["M"]), ("ZINV", want["Z_INV"]), ("SEED", mem["SEED"]), ("OFFSET", mem["OFFSET"])]);
    for (t, v) in [
        ("DSCL_Q", 1.0f32),
        ("DSCL_K", 1.0),
        ("DSCL_V", 1.0),
        ("DSCL_S", 1.0),
        ("SCL_S", 1.0),
        ("DSCL_O", 1.0),
        ("DSCL_DO", 1.0),
        ("DSCL_DS", 1.0),
        ("SCL_DS", 1.0),
        ("SCL_DQ", 1.0),
        ("SCL_DK", 1.0),
        ("SCL_DV", 1.0),
        ("I_PROB", 1.0),
        ("PROB", 0.0),
    ] {
        given.push((t, dev(&[v])));
    }
    let (mut bio, bmem) = memory(&b, &given, len);
    let bwd_names = [
        ("Q", miopenTensorMhaQ),
        ("K", miopenTensorMhaK),
        ("V", miopenTensorMhaV),
        ("O", miopenTensorMhaO),
        ("DO", miopenTensorMhaDO),
        ("M", miopenTensorMhaM),
        ("ZINV", miopenTensorMhaZInv),
        ("DSCL_Q", miopenTensorMhaDescaleQ),
        ("DSCL_K", miopenTensorMhaDescaleK),
        ("DSCL_V", miopenTensorMhaDescaleV),
        ("DSCL_S", miopenTensorMhaDescaleS),
        ("DSCL_O", miopenTensorMhaDescaleO),
        ("DSCL_DO", miopenTensorMhaDescaleDO),
        ("DSCL_DS", miopenTensorMhaDescaleDS),
        ("SCL_S", miopenTensorMhaScaleS),
        ("SCL_DS", miopenTensorMhaScaleDS),
        ("SCL_DQ", miopenTensorMhaScaleDQ),
        ("SCL_DK", miopenTensorMhaScaleDK),
        ("SCL_DV", miopenTensorMhaScaleDV),
        ("SEED", miopenTensorMhaDropoutSeed),
        ("OFFSET", miopenTensorMhaDropoutOffset),
        ("PROB", miopenTensorMhaDropoutProbability),
        ("DQ", miopenTensorMhaDQ),
        ("DK", miopenTensorMhaDK),
        ("DV", miopenTensorMhaDV),
        ("AMAX_DQ", miopenTensorMhaAmaxDQ),
        ("AMAX_DK", miopenTensorMhaAmaxDK),
        ("AMAX_DV", miopenTensorMhaAmaxDV),
        ("AMAX_DS", miopenTensorMhaAmaxDS),
    ];
    let bwd_outs =
        [("DQ", len), ("DK", len), ("DV", len), ("AMAX_DQ", 1), ("AMAX_DK", 1), ("AMAX_DV", 1), ("AMAX_DS", 1)];
    let bwant: std::collections::HashMap<&str, *mut c_void> =
        bwd_outs.iter().map(|&(t, l)| (t, zeros::<f32>(l))).collect();
    direct(true, &bwd_names, &bmem, &bwant);
    // MIOpen's backward attention problem has no argument for I_PROB (`find_engine.cpp:549-950` maps PROB only): a
    // variant pack holding it is refused.
    let i_prob = b.tensors["I_PROB"].0;
    let all = bio.clone();
    bio.retain(|t| t.0 != i_prob);
    let outs: Vec<Out> = bwd_outs.iter().map(|&(t, l)| (bmem[t], l * 4, 0xff)).collect();
    every_engine(h, bd, &bio, &outs, |_| {
        for &(t, l) in &bwd_outs {
            assert_eq!(peek::<u32>(bmem[t], l), peek::<u32>(bwant[t], l), "backward {t}");
        }
    });
    let (hr, cfgs) = heuristics(bd);
    let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, &[h]);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_ENGINE_CONFIG, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[cfgs[0]]);
    ok(finalize(plan));
    assert_eq!(execute_status(h, plan, &all), miopenStatusInternalError);
    for d in [plan, hr, bd] {
        destroy(d);
    }

    let mut ptrs: Vec<*mut c_void> =
        mem.values().chain(bmem.values()).chain(want.values()).chain(bwant.values()).copied().collect();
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

/// JSON as MIOpen's JSON library writes it in MessagePack (`nlohmann::json::to_msgpack`): object members in key
/// order, floats as float 32 when that holds them exactly, everything in its shortest form.
#[derive(Clone)]
enum J {
    I(i128),
    F(f64),
    S(String),
    B(bool),
    A(Vec<J>),
    O(Vec<(&'static str, J)>),
}

impl J {
    fn bytes(&self) -> Vec<u8> {
        let mut o = Vec::new();
        self.write(&mut o);
        o
    }

    fn len(o: &mut Vec<u8>, n: usize, fix: u8, max: usize, tags: [u8; 3]) {
        if n < max {
            o.push(fix | n as u8);
        } else if n <= 0xff && tags[0] != 0 {
            o.extend([tags[0], n as u8]);
        } else if n <= 0xffff {
            o.push(tags[1]);
            o.extend((n as u16).to_be_bytes());
        } else {
            o.push(tags[2]);
            o.extend((n as u32).to_be_bytes());
        }
    }

    fn write(&self, o: &mut Vec<u8>) {
        match self {
            J::I(v) => {
                let v = *v;
                if (-32..128).contains(&v) {
                    o.push(v as i8 as u8);
                } else if v > 0 {
                    let (tag, n) = match v {
                        _ if v <= 0xff => (0xcc, 1),
                        _ if v <= 0xffff => (0xcd, 2),
                        _ if v <= 0xffff_ffff => (0xce, 4),
                        _ => (0xcf, 8),
                    };
                    o.push(tag);
                    o.extend(&(v as u64).to_be_bytes()[8 - n..]);
                } else {
                    let (tag, n) = match v {
                        _ if v >= -0x80 => (0xd0, 1),
                        _ if v >= -0x8000 => (0xd1, 2),
                        _ if v >= -0x8000_0000 => (0xd2, 4),
                        _ => (0xd3, 8),
                    };
                    o.push(tag);
                    o.extend(&(v as i64).to_be_bytes()[8 - n..]);
                }
            }
            J::F(v) => {
                if f64::from(*v as f32) == *v {
                    o.push(0xca);
                    o.extend((*v as f32).to_be_bytes());
                } else {
                    o.push(0xcb);
                    o.extend(v.to_be_bytes());
                }
            }
            J::S(v) => {
                J::len(o, v.len(), 0xa0, 32, [0xd9, 0xda, 0xdb]);
                o.extend(v.as_bytes());
            }
            J::B(b) => o.push(if *b { 0xc3 } else { 0xc2 }),
            J::A(v) => {
                J::len(o, v.len(), 0x90, 16, [0, 0xdc, 0xdd]);
                v.iter().for_each(|x| x.write(o));
            }
            J::O(m) => {
                let mut m = m.clone();
                m.sort_by_key(|(k, _)| *k);
                J::len(o, m.len(), 0x80, 16, [0, 0xde, 0xdf]);
                for (k, v) in &m {
                    J::S((*k).into()).write(o);
                    v.write(o);
                }
            }
        }
    }
}

/// Plans of MIOpen's convolution + bias + residual add + ReLU graph (NHWC, which gfx950 runs) through their serialized form, which is MIOpen's:
/// got from one plan (the engine's SM count and the intermediate ids in it), set on another, finalized (with or
/// without a handle, as MIOpen's, the plan then having none) and run, they give the reference results and serialize
/// to the same bytes. Foreign, corrupt and truncated bytes are refused with MIOpen's statuses.
#[test]
fn plan_serialization() {
    let Some(h) = handle() else { return };
    let (n, c, hw, k, r) = (2usize, 3usize, 6usize, 4usize, 3usize);
    let xv = data(n * c * hw * hw, 21);
    let wv = data(k * c * r * r, 22);
    let zv = data(n * k * hw * hw, 23);
    let bv = data(k, 24);
    let conv_y = conv_ref(&xv, &wv, n, c, hw, k, r, 1, 1);
    let want: Vec<f32> = (0..conv_y.len()).map(|i| (conv_y[i] + zv[i] + bv[(i / (hw * hw)) % k]).max(0.0)).collect();
    let want = to_nhwc(&want, [n, k, hw, hw]);
    let xdims = [n as i64, c as i64, hw as i64, hw as i64];
    let wdims = [k as i64, c as i64, r as i64, r as i64];
    let ydims = [n as i64, k as i64, hw as i64, hw as i64];
    let bdims = [1, k as i64, 1, 1];
    let x = f32_l(1, &xdims, true, false);
    let w = f32_l(2, &wdims, true, false);
    let cy = f32_l(3, &ydims, true, true);
    let z = f32_l(4, &ydims, true, false);
    let a0 = f32_l(5, &ydims, true, true);
    let bias = f32_t(6, &bdims);
    let a1 = f32_l(7, &ydims, true, true);
    let y = f32_l(8, &ydims, true, false);
    let conv = conv_desc(1, 1);
    let (add, relu) = (pw_desc(MIOPEN_POINTWISE_ADD), pw_desc(MIOPEN_POINTWISE_RELU_FWD));
    let ops = [
        conv_fwd(conv, x, w, cy, 1.0, 0.0),
        pw_op(add, &[cy, z], a0),
        pw_op(add, &[a0, bias], a1),
        pw_op(relu, &[a1], y),
    ];
    let g = graph(h, &ops);
    // An engine of the graph with an SM count, and its configuration.
    let e = create(MIOPEN_BACKEND_ENGINE_DESCRIPTOR);
    set_ok(e, MIOPEN_ATTR_ENGINE_OPERATION_GRAPH, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[g]);
    set_ok(e, MIOPEN_ATTR_ENGINE_GLOBAL_INDEX, MIOPEN_TYPE_INT64, &[0i64]);
    set_ok(e, MIOPEN_ATTR_ENGINE_SM_COUNT_TARGET, MIOPEN_TYPE_INT32, &[84i32]);
    ok(finalize(e));
    let cfg = create(MIOPEN_BACKEND_ENGINECFG_DESCRIPTOR);
    set_ok(cfg, MIOPEN_ATTR_ENGINECFG_ENGINE, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[e]);
    ok(finalize(cfg));
    let (xp, wp, zp, bp) = (
        dev(&to_nhwc(&xv, [n, c, hw, hw])),
        dev(&to_nhwc(&wv, [k, c, r, r])),
        dev(&to_nhwc(&zv, [n, k, hw, hw])),
        dev(&bv),
    );
    let check_run = |plan: D| {
        let yp = zeros::<f32>(want.len());
        execute(h, plan, &[(1, xp), (2, wp), (4, zp), (6, bp), (8, yp)]);
        close(&peek::<f32>(yp, want.len()), &want, 1e-3);
        free(yp);
    };
    let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, &[h]);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_ENGINE_CONFIG, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[cfg]);
    set_ok(plan, MIOPEN_ATTR_EXECUTION_PLAN_RUN_ONLY_INTERMEDIATE_UIDS, MIOPEN_TYPE_INT64, &[3i64, 5]);
    assert_eq!(
        get::<u8>(plan, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, 8).0,
        miopenStatusNotInitialized
    );
    ok(finalize(plan));
    let bytes = plan_bytes(plan);
    let want_bytes = conv_plan_bytes([1, 2, 4, 6, 8], [xdims, wdims, ydims, bdims, ydims], true, 1.0, 84, &[3, 5]);
    assert_eq!(bytes, [want_bytes.as_slice(), &[0]].concat(), "MIOpen's bytes");
    check_run(plan);
    destroy(plan);

    // The graph's descriptors are no longer needed: the plan holds its own.
    for d in [cfg, e, g] {
        destroy(d);
    }
    for d in ops {
        destroy(d);
    }
    for d in [add, relu, conv, x, w, cy, z, a0, bias, a1, y] {
        destroy(d);
    }
    // Set with and without the terminating zero, with a handle or none.
    for (len, with_handle) in [(bytes.len(), true), (bytes.len() - 1, false)] {
        let again = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
        if with_handle {
            set_ok(again, MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, &[h]);
        }
        set_ok(again, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, &bytes[..len]);
        ok(finalize(again));
        let (s, _, hd) = get::<miopenHandle_t>(again, MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, 1);
        assert_eq!((s, hd[0]), (0, null_mut()), "a plan read from JSON has no handle");
        let (s, _, ws) = get::<i64>(again, MIOPEN_ATTR_EXECUTION_PLAN_WORKSPACE_SIZE, MIOPEN_TYPE_INT64, 1);
        assert_eq!((s, ws[0]), (0, 0));
        let (s, n, ids) =
            get::<i64>(again, MIOPEN_ATTR_EXECUTION_PLAN_RUN_ONLY_INTERMEDIATE_UIDS, MIOPEN_TYPE_INT64, 4);
        assert_eq!((s, n, &ids[..2]), (0, 2, &[3i64, 5][..]));
        assert_eq!(plan_bytes(again), bytes, "the plan serializes as it was read");
        check_run(again);
        assert_eq!(
            set(again, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, &bytes),
            miopenStatusNotInitialized
        );
        destroy(again);
    }
    // A plan whose alpha 2 is written as a double is read, and written as MIOpen writes it: as a float.
    let key = b"\xa6alpha2\xca";
    let at = want_bytes.windows(key.len()).position(|w| w == key).unwrap() + key.len() - 1;
    let mut double = want_bytes[..at].to_vec();
    double.push(0xcb);
    double.extend(1f64.to_be_bytes());
    double.extend(&want_bytes[at + 5..]);
    let p = plan_from(h, &double).unwrap();
    assert_eq!(plan_bytes(p), [want_bytes.as_slice(), &[0]].concat());
    destroy(p);

    // Refusals: the wrong type or no bytes; not MessagePack, truncated or followed by more; no header; another
    // magic number; another version; a header alone.
    let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
    let name = MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION;
    assert_eq!(set(plan, name, MIOPEN_TYPE_INT64, &[1i64]), miopenStatusBadParm);
    assert_eq!(set::<u8>(plan, name, MIOPEN_TYPE_CHAR, &[]), miopenStatusBadParm);
    assert_eq!(finalize(plan), miopenStatusBadParm, "neither an engine configuration nor JSON");
    destroy(plan);
    // 0xc1 is the one tag MessagePack never uses.
    let garbage: Vec<u8> = [0xc1].into_iter().chain(num::xorshift(63, 5).into_iter().map(|v| v as u8)).collect();
    assert_eq!(plan_from(h, &garbage), Err(miopenStatusUnknownError));
    assert_eq!(plan_from(h, &bytes[..bytes.len() / 2]), Err(miopenStatusUnknownError));
    let mut longer = bytes.clone();
    longer.extend([1, 2]);
    assert_eq!(plan_from(h, &longer), Err(miopenStatusUnknownError));
    assert_eq!(plan_from(h, &J::O(vec![]).bytes()), Err(miopenStatusInvalidValue));
    assert_eq!(plan_from(h, &[0x93, 1, 2, 3]), Err(miopenStatusInvalidValue));
    let header = |magic: u64, version: i128| {
        J::O(vec![("header", J::O(vec![("magic_number", J::I(magic.into())), ("version", J::I(version))]))]).bytes()
    };
    assert_eq!(plan_from(h, &header(0xA4C9_C159_7ED9_E1AC, 1)), Err(miopenStatusUnknownError));
    assert_eq!(plan_from(h, &header(0xA4C9_C159_7ED9_E1AC, 2)), Err(miopenStatusVersionMismatch));
    assert_eq!(plan_from(h, &header(u64::from_be_bytes(*b"zlocmPLN"), 1)), Err(miopenStatusInvalidValue));

    for p in [xp, wp, zp, bp] {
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
    // Ragged offsets: MIOpen 7.2.4 implements them neither to set nor to get (graphapi/tensor.cpp:202, :301).
    let ragged = create(MIOPEN_BACKEND_TENSOR_DESCRIPTOR);
    assert_eq!(
        set(t, MIOPEN_ATTR_TENSOR_RAGGED_OFFSET_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[ragged]),
        miopenStatusNotImplemented
    );
    destroy(ragged);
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
    assert_eq!(
        get::<usize>(t, MIOPEN_ATTR_TENSOR_RAGGED_OFFSET_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, 1).0,
        miopenStatusNotImplemented
    );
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

/// In a child run (`ZLOCM_DNN_ATTN_ENGINES` set): prints the engine counts of a forward and a backward attention
/// graph.
#[test]
fn attention_engine_counts() {
    if std::env::var_os("ZLOCM_DNN_ATTN_ENGINES").is_none() {
        return;
    }
    let Some(h) = handle() else { return };
    let dims = [2usize, 2, 24, 8];
    let (f, b) = (forward_graph(dims, 0.5, miopenFloat), backward_graph(dims, 0.5, miopenFloat, miopenFloat));
    let (fd, bd) = (graph(h, &f.ops), graph(h, &b.ops));
    println!("\nengines forward {} backward {}", engine_count(fd), engine_count(bd));
    destroy(fd);
    destroy(bd);
}

/// The attention graphs' engines under MIOpen's MHA solver switches (`mha_solver_forward.cpp:83`,
/// `mha_solver_backward.cpp:96`).
#[test]
fn attention_switches() {
    if handle().is_none() {
        return;
    }
    let counts = |vars: &[(&str, &str)]| {
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args(["attention_engine_counts", "--exact", "--nocapture"]).env("ZLOCM_DNN_ATTN_ENGINES", "1");
        for v in ["MIOPEN_DEBUG_ATTN_NAIVE_FWD", "MIOPEN_DEBUG_ATTN_NAIVE_BWD"] {
            cmd.env_remove(v);
        }
        cmd.envs(vars.iter().copied());
        let out = process::run("attention_engine_counts", cmd);
        out.lines().find_map(|l| l.strip_prefix("engines ").map(str::to_string)).unwrap_or_else(|| panic!("{out}"))
    };
    assert_eq!(counts(&[]), "forward 1 backward 1");
    assert_eq!(counts(&[("MIOPEN_DEBUG_ATTN_NAIVE_FWD", "0")]), "forward 0 backward 1");
    assert_eq!(counts(&[("MIOPEN_DEBUG_ATTN_NAIVE_BWD", "0")]), "forward 1 backward 0");
}
