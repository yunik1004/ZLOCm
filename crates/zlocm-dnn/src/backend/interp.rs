//! zlocm's engine for backend graphs: each operation run by itself in the graph's order, virtual tensors in the
//! plan's workspace. Convolutions go to cuDNN's convolutions (`conv::algo`, with zlocm's direct kernels behind them);
//! pointwise operations, reductions, matrix multiplications, random numbers and reshapes are `kernels/graph.cu`.

use super::graph::{Arity, Graph, Op, Seed, Tensor, pointwise_arity};
use crate::conv::algo::{Buffers, Problem};
use crate::conv::desc::ConvDesc;
use crate::entry::{BAD_PARM, R};
use crate::handle::Handle;
use crate::kernels::{MAX_DIMS, TensorInfo, launch, linear};
use crate::tensor::{TensorDesc, type_size};
use std::collections::BTreeMap;
use zlocm_dnn_sys::miopenConvolutionMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_kernels::Kernels;

/// `kernels/graph.cu`.
static GRAPH: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/graph.fatbin")));

/// Where a plan keeps what the graph's operations need besides the program's tensors: each virtual tensor's
/// offset in the workspace, then the convolutions' workspace.
pub struct Layout {
    pub total: usize,
    offsets: BTreeMap<i64, usize>,
    conv_offset: usize,
    conv_size: usize,
}

fn known_type(t: u32) -> bool {
    matches!(
        t,
        miopenHalf
            | miopenFloat
            | miopenInt32
            | miopenInt8
            | miopenBFloat16
            | miopenDouble
            | miopenFloat8_fnuz
            | miopenBFloat8_fnuz
            | miopenInt64
    )
}

/// Whether zlocm's engine runs every operation of `g`.
pub fn supports(g: &Graph) -> bool {
    g.tensors.values().all(|t| known_type(t.dtype) && t.dims.len() <= MAX_DIMS)
        && g.ops.iter().all(|op| op_supported(op))
}

fn op_supported(op: &Op) -> bool {
    match op {
        Op::Conv { conv, x, w, y, .. } => {
            x.dtype == w.dtype
                && x.dtype == y.dtype
                && crate::cudnn::data_type(x.dtype).is_ok()
                && conv.mode != miopenTranspose
                && x.dims.len() == conv.spatial as usize + 2
                && w.dims.len() == x.dims.len()
                && w.dims[1] > 0
                && x.dims[1] % w.dims[1] == 0
        }
        Op::Pointwise { pw, .. } => pointwise_arity(pw.mode).is_some(),
        Op::Matmul { batch, overrides, .. } => *batch == 1 && overrides.iter().all(Option::is_none),
        Op::Reduction { op, .. } => *op <= 7,
        Op::Rng { rng, .. } => rng.dist <= 2,
        Op::Reshape { x, y, .. } => x.elements() == y.elements(),
    }
}

fn desc(t: &Tensor) -> R<TensorDesc> {
    let lens = t.dims.iter().map(|&d| d as usize).collect();
    TensorDesc::make(t.dtype, None, lens, Some(t.strides.iter().map(|&s| s as usize).collect()))
}

/// The convolution problem of a convolution operation (MIOpen's executor: groups from the channels, padding from
/// the leading side).
fn problem(op: &Op) -> R<Option<(Problem, f64, f64)>> {
    let Op::Conv { dir, conv, x, w, y, alpha, beta } = op else { return Ok(None) };
    let ints = |v: &[i64]| v.iter().map(|&i| i32::try_from(i).map_err(|_| BAD_PARM)).collect::<R<Vec<i32>>>();
    let mut c = ConvDesc::new(miopenConvolution, ints(&conv.pre)?, ints(&conv.strides)?, ints(&conv.dilations)?)?;
    c.groups = (x.dims[1] / w.dims[1]) as i32;
    Ok(Some((Problem { dir: *dir, x: desc(x)?, w: desc(w)?, y: desc(y)?, conv: c }, *alpha, *beta)))
}

/// The workspace layout of `g`'s plan on `h`.
pub fn layout(h: &mut Handle, g: &Graph) -> R<Layout> {
    let mut offsets = BTreeMap::new();
    let mut off = 0usize;
    for t in g.tensors.values().filter(|t| t.virt) {
        offsets.insert(t.id, off);
        off += (t.space() * type_size(t.dtype)).next_multiple_of(256);
    }
    let mut conv_size = 0;
    for op in &g.ops {
        if let Some((p, ..)) = problem(op)? {
            conv_size = conv_size.max(p.max_workspace(h));
        }
    }
    Ok(Layout { total: off + conv_size, offsets, conv_offset: off, conv_size })
}

/// `struct Arg` of `kernels/graph.cu`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Arg {
    t: TensorInfo,
    p: u64,
    dtype: i32,
    pad: i32,
}

/// `struct PwParams` of `kernels/graph.cu`.
#[repr(C)]
#[derive(Clone, Copy)]
struct PwParams {
    lower: f64,
    upper: f64,
    slope: f64,
    elu_alpha: f64,
    softplus_beta: f64,
    swish_beta: f64,
    alpha1: f64,
    alpha2: f64,
    mode: i32,
    pad: i32,
}

fn lens(v: &[i64]) -> Vec<usize> {
    v.iter().map(|&d| d as usize).collect()
}

/// `t` at `p` as itself.
fn arg(t: &Tensor, p: u64) -> R<Arg> {
    Ok(Arg { t: TensorInfo::new(&lens(&t.dims), &lens(&t.strides))?, p, dtype: t.dtype as i32, pad: 0 })
}

/// `t` at `p` broadcast to the lengths `to`: stride 0 where `t` has length 1 and `to` more.
fn broadcast(t: &Tensor, p: u64, to: &[i64]) -> R<Arg> {
    if t.dims.len() != to.len() {
        return Err(BAD_PARM);
    }
    let strides: Vec<usize> =
        t.dims.iter().zip(&t.strides).zip(to).map(|((&d, &s), &o)| if d == o { s as usize } else { 0 }).collect();
    Ok(Arg { t: TensorInfo::new(&lens(to), &strides)?, p, dtype: t.dtype as i32, pad: 0 })
}

/// The kernel instance suffix for tensors of these types: double arithmetic when one is double.
fn compute(ts: &[&Tensor]) -> &'static str {
    if ts.iter().any(|t| t.dtype == miopenDouble) { "_d" } else { "_f" }
}

/// Runs `g`'s operations on `h`: the program's tensors at `io`, the workspace at `ws` laid out as `l`.
pub fn run(h: &mut Handle, g: &Graph, l: &Layout, io: &BTreeMap<i64, u64>, ws: u64) -> R {
    let ptr = |t: &Tensor| -> R<u64> {
        if t.virt {
            l.offsets.get(&t.id).map(|&o| ws + o as u64).ok_or(miopenStatusInternalError)
        } else {
            io.get(&t.id).copied().ok_or(BAD_PARM)
        }
    };
    for op in &g.ops {
        match &**op {
            Op::Conv { x, w, y, .. } => {
                let Some((p, alpha, beta)) = problem(op)? else { continue };
                let b =
                    Buffers { x: ptr(x)?, w: ptr(w)?, y: ptr(y)?, ws: ws + l.conv_offset as u64, ws_size: l.conv_size };
                let algos = p.candidates(h, None, l.conv_size);
                p.run(h, &algos, b, alpha, beta)?;
            }
            Op::Pointwise { pw, x, b, t, y, dx, dy, alpha1, alpha2, .. } => {
                let arity = pointwise_arity(pw.mode).ok_or(miopenStatusNotImplemented)?;
                let (out, ins, a1, a2) = match arity {
                    Arity::Backward => (dx, [y, dy, &None], 1.0, 1.0),
                    _ => (y, [x, b, t], alpha1.value(), alpha2.value()),
                };
                let out = out.as_ref().ok_or(BAD_PARM)?;
                let mut args = [Arg::default(); 3];
                let mut all = vec![&**out];
                for (a, t) in args.iter_mut().zip(ins) {
                    if let Some(t) = t {
                        *a = broadcast(t, ptr(t)?, &out.dims)?;
                        all.push(t);
                    }
                }
                let params = PwParams {
                    lower: pw.relu_lower.value(),
                    upper: pw.relu_upper.value(),
                    slope: pw.relu_slope.value(),
                    elu_alpha: pw.elu_alpha.value(),
                    softplus_beta: pw.softplus_beta.value(),
                    swish_beta: pw.swish_beta.value(),
                    alpha1: a1,
                    alpha2: a2,
                    mode: pw.mode as i32,
                    pad: 0,
                };
                let o = arg(out, ptr(out)?)?;
                let name = format!("pointwise{}", compute(&all));
                // SAFETY: each tensor's memory is the program's or the workspace's, of its shape.
                unsafe {
                    launch(
                        &GRAPH,
                        h,
                        &name,
                        linear(o.t.numel()),
                        &zlocm_kernels::args![o, args[0], args[1], args[2], params],
                    )
                }?;
            }
            Op::Reduction { op: red, x, y, .. } => {
                let xb_strides: Vec<usize> = x
                    .dims
                    .iter()
                    .zip(&x.strides)
                    .zip(&y.dims)
                    .map(|((&d, &s), &o)| if d == o { s as usize } else { 0 })
                    .collect();
                let xr_lens: Vec<usize> =
                    x.dims.iter().zip(&y.dims).map(|(&d, &o)| if o == 1 { d as usize } else { 1 }).collect();
                let xb = TensorInfo::new(&lens(&y.dims), &xb_strides)?;
                let xr = TensorInfo::new(&xr_lens, &lens(&x.strides))?;
                let (ya, xa) = (arg(y, ptr(y)?)?, arg(x, ptr(x)?)?);
                let name = format!("reduce{}", compute(&[x, y]));
                let red = *red as i32;
                // SAFETY: as above.
                unsafe { launch(&GRAPH, h, &name, linear(ya.t.numel()), &zlocm_kernels::args![ya, xa, xb, xr, red]) }?;
            }
            Op::Matmul { a, b, c, transposed_b, .. } => {
                let (ra, rb, rc) = (a.dims.len(), b.dims.len(), c.dims.len());
                let (m, n, k) = (c.dims[rc - 2], c.dims[rc - 1], a.dims[ra - 1]);
                let (a_m, a_k) = (a.strides[ra - 2], a.strides[ra - 1]);
                let (b_k, b_n) = if *transposed_b {
                    (b.strides[rb - 1], b.strides[rb - 2])
                } else {
                    (b.strides[rb - 2], b.strides[rb - 1])
                };
                let (c_m, c_n) = (c.strides[rc - 2], c.strides[rc - 1]);
                let batch_lens = lens(&c.dims[..rc - 2]);
                // The batch strides of an operand, aligned to c's batch dimensions from the right.
                let batch = |t: &Tensor| -> R<TensorInfo> {
                    let r = t.dims.len();
                    let strides: Vec<usize> = (0..rc - 2)
                        .map(|i| {
                            (i + r)
                                .checked_sub(rc)
                                .filter(|&j| j < r - 2 && t.dims[j] == c.dims[i])
                                .map_or(0, |j| t.strides[j] as usize)
                        })
                        .collect();
                    TensorInfo::new(&batch_lens, &strides)
                };
                let (cb, ab, bb) = (batch(c)?, batch(a)?, batch(b)?);
                let (ca, aa, ba) = (arg(c, ptr(c)?)?, arg(a, ptr(a)?)?, arg(b, ptr(b)?)?);
                let name = format!("matmul{}", compute(&[a, b, c]));
                let total = cb.numel() * (m * n) as u64;
                // SAFETY: as above.
                unsafe {
                    launch(
                        &GRAPH,
                        h,
                        &name,
                        linear(total),
                        &zlocm_kernels::args![ca, aa, ba, cb, ab, bb, m, n, k, a_m, a_k, b_k, b_n, c_m, c_n],
                    )
                }?;
            }
            Op::Rng { rng, y, seed, offset } => {
                let (seed_arg, seed_value) = match seed {
                    Seed::Value(v) => (Arg::default(), *v),
                    Seed::Tensor(t) => (arg(t, ptr(t)?)?, 0),
                };
                let (p0, p1) = match rng.dist {
                    0 => (rng.prob, 0.0),
                    1 => (rng.min, rng.max),
                    _ => (rng.mean, rng.stdev),
                };
                let (ya, oa) = (arg(y, ptr(y)?)?, arg(offset, ptr(offset)?)?);
                let dist = rng.dist as i32;
                let name = format!("rng{}", compute(&[y]));
                // SAFETY: as above.
                unsafe {
                    launch(
                        &GRAPH,
                        h,
                        &name,
                        linear(ya.t.numel()),
                        &zlocm_kernels::args![ya, seed_arg, seed_value, oa, dist, p0, p1],
                    )
                }?;
            }
            Op::Reshape { x, y, transpose } => {
                let mut xa = arg(x, ptr(x)?)?;
                if *transpose {
                    let r = x.dims.len();
                    xa.t.lens.swap(r - 2, r - 1);
                    xa.t.strides.swap(r - 2, r - 1);
                }
                let ya = arg(y, ptr(y)?)?;
                let name = format!("copy{}", compute(&[x, y]));
                // SAFETY: as above.
                unsafe { launch(&GRAPH, h, &name, linear(ya.t.numel()), &zlocm_kernels::args![ya, xa]) }?;
            }
        }
    }
    Ok(())
}
