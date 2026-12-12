//! MIOpen's attention graphs: the graphs MIOpen 7.2.4's `MHA_Fwd_F8_Pattern` and `MHA_Bwd_F8_Pattern`
//! (`src/graphapi/find_engine.cpp`) recognize, which MIOpen runs as its find-2.0 MHA problems rather than operation by
//! operation. A graph isomorphic to one of them (the same operations, the same tensors flowing between them, the
//! operands of a multiplication in either order) is run here the same way, by `crate::mha`: its tensors mapped to the
//! problem's arguments as MIOpen maps them, the attention scale the first identity operation's alpha 1. Like MIOpen's
//! patterns, the graph's operations are not run as written: the scaling, dropout and 8-bit rounding are the MHA
//! solver's, and the tensor MIOpen takes as the dropout probability is the one multiplying the dropped scores.

use super::graph::{Graph, Op, Seed, Tensor};
use crate::entry::R;
use crate::handle::Handle;
use crate::mha::{self, Args, MhaDesc};
use crate::tensor::TensorDesc;
use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenPointwiseMode_t::*;
use zlocm_dnn_sys::miopenReduceTensorOp_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorArgumentId_t::*;

/// What an operation is, for matching: its kind and mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sign {
    Conv,
    Matmul,
    Pw(u32),
    Red(u32),
    Rng,
    Reshape,
}

use Sign::*;

/// A pattern's operation: its sign, input names, output name (MIOpen's `PatternGraphGenerator` lines).
type Node = (Sign, &'static [&'static str], &'static str);

const MUL: Sign = Pw(MIOPEN_POINTWISE_MUL);
const ID: Sign = Pw(MIOPEN_POINTWISE_IDENTITY);
const SUB: Sign = Pw(MIOPEN_POINTWISE_SUB);
const EXP: Sign = Pw(MIOPEN_POINTWISE_EXP);
const MAX: Sign = Red(MIOPEN_REDUCE_TENSOR_MAX);
const ADD: Sign = Red(MIOPEN_REDUCE_TENSOR_ADD);

/// `MHA_Fwd_F8_Pattern::getPatternGraph`.
const FORWARD: &[Node] = &[
    (Matmul, &["Q", "K"], "T_BMM_0"),
    (ID, &["T_BMM_0"], "PW_S_0"),
    (MUL, &["PW_S_0", "DSCL_Q"], "PW_S_1"),
    (MUL, &["PW_S_1", "DSCL_K"], "PW_S_2"),
    (MAX, &["PW_S_2"], "M"),
    (SUB, &["PW_S_2", "M"], "T_SUB"),
    (EXP, &["T_SUB"], "T_EXP"),
    (ADD, &["T_EXP"], "T_SUM"),
    (Pw(MIOPEN_POINTWISE_RECIPROCAL), &["T_SUM"], "Z_INV"),
    (MUL, &["Z_INV", "T_EXP"], "T_MUL_0"),
    (MAX, &["T_MUL_0"], "AMAX_S"),
    (Rng, &["SEED", "OFFSET"], "T_RND"),
    (MUL, &["T_RND", "T_MUL_0"], "T_MUL_1"),
    (MUL, &["T_MUL_1", "I_PROB"], "PW_S_3"),
    (MUL, &["PW_S_3", "SCL_S"], "PW_S_4"),
    (Matmul, &["PW_S_4", "V"], "T_BMM_1"),
    (MUL, &["T_BMM_1", "DSCL_S"], "PW_S_5"),
    (MUL, &["PW_S_5", "DSCL_V"], "PW_S_6"),
    (MUL, &["PW_S_6", "SCL_O"], "O"),
    (MAX, &["PW_S_6"], "AMAX_O"),
];

/// The forward's tensors as MIOpen's `extractFind20Tensors` maps them.
const FORWARD_ARGS: &[(&str, u32)] = &[
    ("Q", miopenTensorMhaQ),
    ("K", miopenTensorMhaK),
    ("V", miopenTensorMhaV),
    ("DSCL_Q", miopenTensorMhaDescaleQ),
    ("DSCL_K", miopenTensorMhaDescaleK),
    ("DSCL_S", miopenTensorMhaDescaleS),
    ("DSCL_V", miopenTensorMhaDescaleV),
    ("SCL_S", miopenTensorMhaScaleS),
    ("SCL_O", miopenTensorMhaScaleO),
    ("M", miopenTensorMhaM),
    ("Z_INV", miopenTensorMhaZInv),
    ("AMAX_S", miopenTensorMhaAmaxS),
    ("AMAX_O", miopenTensorMhaAmaxO),
    ("O", miopenTensorMhaO),
    ("SEED", miopenTensorMhaDropoutSeed),
    ("OFFSET", miopenTensorMhaDropoutOffset),
    ("I_PROB", miopenTensorMhaDropoutProbability),
];

/// `MHA_Bwd_F8_Pattern::getPatternGraph`.
const BACKWARD: &[Node] = &[
    (Reshape, &["K"], "KT"),
    (Matmul, &["Q", "KT"], "MM0"),
    (ID, &["MM0"], "PWS0"),
    (MUL, &["PWS0", "DSCL_Q"], "PWS1"),
    (MUL, &["PWS1", "DSCL_K"], "PWS2"),
    (SUB, &["PWS2", "M"], "SUB0"),
    (EXP, &["SUB0"], "EXP0"),
    (MUL, &["EXP0", "ZINV"], "MULT0"),
    (Rng, &["SEED", "OFFSET"], "RND"),
    (MUL, &["MULT0", "RND"], "MULT1"),
    (MUL, &["MULT1", "I_PROB"], "PWS3"),
    (MUL, &["PWS3", "SCL_S"], "PWS4"),
    (Reshape, &["PWS4"], "PWS4T"),
    (Matmul, &["PWS4T", "DO"], "MM1"),
    (MUL, &["MM1", "DSCL_S"], "PWS5"),
    (MUL, &["PWS5", "DSCL_DO"], "PWS6"),
    (MAX, &["PWS6"], "AMAX_DV"),
    (MUL, &["PWS6", "SCL_DV"], "DV"),
    (Reshape, &["V"], "VT"),
    (Matmul, &["DO", "VT"], "MM2"),
    (MUL, &["MM2", "DSCL_DO"], "PWS7"),
    (MUL, &["PWS7", "DSCL_V"], "PWS8"),
    (MUL, &["PWS8", "RND"], "PWS9"),
    (MUL, &["PWS9", "PROB"], "PWS10"),
    (MUL, &["DO", "DSCL_DO"], "PWS11"),
    (MUL, &["O", "DSCL_O"], "PWS12"),
    (MUL, &["PWS11", "PWS12"], "MULT2"),
    (MUL, &["MULT2", "PROB"], "PWS13"),
    (ADD, &["PWS13"], "SUM0"),
    (SUB, &["PWS10", "SUM0"], "SUB1"),
    (ID, &["SUB1"], "PWS14"),
    (MUL, &["PWS14", "PWS3"], "MULT3"),
    (MAX, &["MULT3"], "AMAX_DS"),
    (MUL, &["MULT3", "SCL_DS"], "PWS15"),
    (Matmul, &["PWS15", "K"], "MM3"),
    (MUL, &["MM3", "DSCL_DS"], "PWS16"),
    (MUL, &["PWS16", "DSCL_K"], "PWS17"),
    (MAX, &["PWS17"], "AMAX_DQ"),
    (MUL, &["PWS17", "SCL_DQ"], "DQ"),
    (Reshape, &["PWS15"], "PWS15T"),
    (Matmul, &["PWS15T", "Q"], "MM4"),
    (MUL, &["MM4", "DSCL_DS"], "PWS18"),
    (MUL, &["PWS18", "DSCL_Q"], "PWS19"),
    (MAX, &["PWS19"], "AMAX_DK"),
    (MUL, &["PWS19", "SCL_DK"], "DK"),
];

/// The backward's tensors as MIOpen's `extractFind20Tensors` maps them (`I_PROB` is not among them).
const BACKWARD_ARGS: &[(&str, u32)] = &[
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

/// A graph recognized as MIOpen's attention: the MHA problem it runs.
pub struct Attention {
    backward: bool,
    desc: MhaDesc,
    /// Each argument's tensor id and descriptor.
    args: HashMap<u32, (i64, TensorDesc)>,
    pub workspace: usize,
}

fn sign(op: &Op) -> Sign {
    match op {
        Op::Conv { .. } => Conv,
        Op::Pointwise { pw, .. } => Pw(pw.mode),
        Op::Matmul { .. } => Matmul,
        Op::Reduction { op, .. } => Red(*op),
        Op::Rng { .. } => Rng,
        Op::Reshape { .. } => Reshape,
    }
}

/// The tensors an operation reads, in the pattern's order (a pointwise operation's X then B, a random number
/// operation's seed then offset).
fn ins(op: &Op) -> Option<Vec<i64>> {
    match op {
        Op::Rng { seed: Seed::Value(_), .. } => None,
        _ => Some(op.inputs().iter().map(|t| t.id).collect()),
    }
}

/// Name and tensor bindings, one to one.
#[derive(Clone, Default)]
struct Binding {
    by_name: HashMap<&'static str, i64>,
    by_id: HashMap<i64, &'static str>,
}

impl Binding {
    fn bind(&mut self, name: &'static str, id: i64) -> bool {
        match (self.by_name.get(name), self.by_id.get(&id)) {
            (Some(&i), Some(&n)) => i == id && n == name,
            (None, None) => {
                self.by_name.insert(name, id);
                self.by_id.insert(id, name);
                true
            }
            _ => false,
        }
    }
}

/// Assigns the pattern's nodes from `at` on to the unused operations of `ops`, depth first; the bindings and the
/// operation of each node when the whole pattern is placed.
fn place(
    pattern: &[Node],
    at: usize,
    ops: &[(Sign, Vec<i64>, i64)],
    used: &mut [Option<usize>],
    b: &Binding,
    budget: &mut u32,
) -> Option<Binding> {
    let Some(&(sg, names, out)) = pattern.get(at) else { return Some(b.clone()) };
    for (i, (s, inputs, output)) in ops.iter().enumerate() {
        if *s != sg || inputs.len() != names.len() || used.contains(&Some(i)) {
            continue;
        }
        // A multiplication's operands in either order, as given first.
        let orders: Vec<Vec<i64>> = if sg == MUL && inputs.len() == 2 {
            vec![inputs.clone(), vec![inputs[1], inputs[0]]]
        } else {
            vec![inputs.clone()]
        };
        for order in orders {
            *budget = budget.checked_sub(1)?;
            let mut next = b.clone();
            if !(names.iter().zip(&order).all(|(n, &id)| next.bind(n, id)) && next.bind(out, *output)) {
                continue;
            }
            used[at] = Some(i);
            if let Some(done) = place(pattern, at + 1, ops, used, &next, budget) {
                return Some(done);
            }
            used[at] = None;
        }
    }
    None
}

/// The bindings of `pattern`'s names to `g`'s tensors when `g` is isomorphic to it, and the operation of each
/// pattern node.
fn matches(g: &Graph, pattern: &[Node]) -> Option<(Binding, Vec<usize>)> {
    if g.ops.len() != pattern.len() {
        return None;
    }
    let mut ops = Vec::with_capacity(g.ops.len());
    for op in &g.ops {
        let out = op.outputs();
        if out.len() != 1 {
            return None;
        }
        ops.push((sign(op), ins(op)?, out[0].id));
    }
    let mut used = vec![None; pattern.len()];
    let mut budget = 1 << 20;
    let b = place(pattern, 0, &ops, &mut used, &Binding::default(), &mut budget)?;
    Some((b, used.into_iter().map(|u| u.unwrap_or_default()).collect()))
}

fn tensor_desc(t: &Tensor) -> R<TensorDesc> {
    TensorDesc::make(
        t.dtype,
        None,
        t.dims.iter().map(|&d| d as usize).collect(),
        Some(t.strides.iter().map(|&s| s as usize).collect()),
    )
}

/// The attention problem `g` is, when it is one of MIOpen's patterns whose tensors the program gives memory for
/// and an MHA solver takes.
pub fn recognize(g: &Graph) -> Option<Attention> {
    for (backward, pattern, names) in [(false, FORWARD, FORWARD_ARGS), (true, BACKWARD, BACKWARD_ARGS)] {
        let Some((b, nodes)) = matches(g, pattern) else { continue };
        // The attention scale: the first identity operation's alpha 1 (MIOpen's `std::get<float>(getAlpha1())`).
        let id = pattern.iter().position(|n| n.0 == ID)?;
        let Op::Pointwise { alpha1, .. } = &*g.ops[nodes[id]] else { return None };
        let desc = MhaDesc { scale: alpha1.value() as f32 };
        let mut args = HashMap::new();
        for &(name, arg) in names {
            let t = &g.tensors[b.by_name.get(name)?];
            if t.virt {
                return None;
            }
            args.insert(arg, (t.id, tensor_desc(t).ok()?));
        }
        let descs: HashMap<u32, &TensorDesc> = args.iter().map(|(&a, (_, d))| (a, d)).collect();
        if mha::check(backward, &descs).is_err() {
            return None;
        }
        let workspace = mha::workspace(backward, &descs);
        return Some(Attention { backward, desc, args, workspace });
    }
    None
}

impl Attention {
    /// Runs the problem on `h` with the program's tensors at `io` and `ws` bytes of workspace at `ws`.
    pub fn run(&self, h: &Handle, io: &BTreeMap<i64, u64>, ws: *mut c_void, ws_size: usize) -> R {
        let mut args: Args = HashMap::new();
        for (&arg, (id, d)) in &self.args {
            let p = io.get(id).copied().ok_or(miopenStatusBadParm)?;
            args.insert(arg, (Some(d), p as *mut c_void));
        }
        mha::run(h, &self.desc, self.backward, &args, ws, ws_size)
    }
}
