//! MIOpen's attention patterns: MIOpen 7.2.4's `MHA_Fwd_F8_Pattern` and `MHA_Bwd_F8_Pattern`
//! (`projects/miopen/src/graphapi/find_engine.cpp:189-1035`), whose graphs MIOpen runs as its find 2.0 MHA problems
//! rather than operation by operation. Their tensors map to the problem's arguments as MIOpen's
//! `extractFind20Tensors` maps them: the forward takes the scales and descales as the B operand of their
//! multiplication and Q and K as the first matrix product's A and B (`find_engine.cpp:262-395`), the backward tells
//! each multiplication's and matrix product's operands from the tensor the walk arrived by
//! (`find_engine.cpp:549-930`). The attention scale is the first identity operation's alpha 1, which must have been
//! set as a float (MIOpen's `std::get<float>`).

use super::graph::{Fp, Graph, Op};
use super::pattern::{self, Node, Sign::*};
use crate::entry::R;
use crate::mha::MhaDesc;
use std::collections::BTreeMap;
use zlocm_dnn_sys::miopenPointwiseMode_t::*;
use zlocm_dnn_sys::miopenReduceTensorOp_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorArgumentId_t::*;

const MUL: pattern::Sign = Pw(MIOPEN_POINTWISE_MUL);
const ID: pattern::Sign = Pw(MIOPEN_POINTWISE_IDENTITY);
const SUB: pattern::Sign = Pw(MIOPEN_POINTWISE_SUB);
const EXP: pattern::Sign = Pw(MIOPEN_POINTWISE_EXP);
const MAX: pattern::Sign = Red(MIOPEN_REDUCE_TENSOR_MAX);
const ADD: pattern::Sign = Red(MIOPEN_REDUCE_TENSOR_ADD);

/// `MHA_Fwd_F8_Pattern::getPatternGraph`.
const FORWARD: &[Node] = &[
    (Matmul, &["Q", "K"], "T_BMM_0", false),
    (ID, &["T_BMM_0"], "PW_S_0", false),
    (MUL, &["PW_S_0", "DSCL_Q"], "PW_S_1", false),
    (MUL, &["PW_S_1", "DSCL_K"], "PW_S_2", false),
    (MAX, &["PW_S_2"], "M", false),
    (SUB, &["PW_S_2", "M"], "T_SUB", false),
    (EXP, &["T_SUB"], "T_EXP", false),
    (ADD, &["T_EXP"], "T_SUM", false),
    (Pw(MIOPEN_POINTWISE_RECIPROCAL), &["T_SUM"], "Z_INV", false),
    (MUL, &["Z_INV", "T_EXP"], "T_MUL_0", true),
    (MAX, &["T_MUL_0"], "AMAX_S", false),
    (Rng, &["SEED", "OFFSET"], "T_RND", false),
    (MUL, &["T_RND", "T_MUL_0"], "T_MUL_1", true),
    (MUL, &["T_MUL_1", "I_PROB"], "PW_S_3", false),
    (MUL, &["PW_S_3", "SCL_S"], "PW_S_4", false),
    (Matmul, &["PW_S_4", "V"], "T_BMM_1", false),
    (MUL, &["T_BMM_1", "DSCL_S"], "PW_S_5", false),
    (MUL, &["PW_S_5", "DSCL_V"], "PW_S_6", false),
    (MUL, &["PW_S_6", "SCL_O"], "O", false),
    (MAX, &["PW_S_6"], "AMAX_O", false),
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
    (Reshape, &["K"], "KT", false),
    (Matmul, &["Q", "KT"], "MM0", true),
    (ID, &["MM0"], "PWS0", false),
    (MUL, &["PWS0", "DSCL_Q"], "PWS1", true),
    (MUL, &["PWS1", "DSCL_K"], "PWS2", true),
    (SUB, &["PWS2", "M"], "SUB0", false),
    (EXP, &["SUB0"], "EXP0", false),
    (MUL, &["EXP0", "ZINV"], "MULT0", true),
    (Rng, &["SEED", "OFFSET"], "RND", false),
    (MUL, &["MULT0", "RND"], "MULT1", true),
    (MUL, &["MULT1", "I_PROB"], "PWS3", true),
    (MUL, &["PWS3", "SCL_S"], "PWS4", true),
    (Reshape, &["PWS4"], "PWS4T", false),
    (Matmul, &["PWS4T", "DO"], "MM1", true),
    (MUL, &["MM1", "DSCL_S"], "PWS5", true),
    (MUL, &["PWS5", "DSCL_DO"], "PWS6", true),
    (MAX, &["PWS6"], "AMAX_DV", false),
    (MUL, &["PWS6", "SCL_DV"], "DV", true),
    (Reshape, &["V"], "VT", false),
    (Matmul, &["DO", "VT"], "MM2", true),
    (MUL, &["MM2", "DSCL_DO"], "PWS7", true),
    (MUL, &["PWS7", "DSCL_V"], "PWS8", true),
    (MUL, &["PWS8", "RND"], "PWS9", true),
    (MUL, &["PWS9", "PROB"], "PWS10", true),
    (MUL, &["DO", "DSCL_DO"], "PWS11", true),
    (MUL, &["O", "DSCL_O"], "PWS12", true),
    (MUL, &["PWS11", "PWS12"], "MULT2", true),
    (MUL, &["MULT2", "PROB"], "PWS13", true),
    (ADD, &["PWS13"], "SUM0", false),
    (SUB, &["PWS10", "SUM0"], "SUB1", false),
    (ID, &["SUB1"], "PWS14", false),
    (MUL, &["PWS14", "PWS3"], "MULT3", true),
    (MAX, &["MULT3"], "AMAX_DS", false),
    (MUL, &["MULT3", "SCL_DS"], "PWS15", true),
    (Matmul, &["PWS15", "K"], "MM3", true),
    (MUL, &["MM3", "DSCL_DS"], "PWS16", true),
    (MUL, &["PWS16", "DSCL_K"], "PWS17", true),
    (MAX, &["PWS17"], "AMAX_DQ", false),
    (MUL, &["PWS17", "SCL_DQ"], "DQ", true),
    (Reshape, &["PWS15"], "PWS15T", false),
    (Matmul, &["PWS15T", "Q"], "MM4", true),
    (MUL, &["MM4", "DSCL_DS"], "PWS18", true),
    (MUL, &["PWS18", "DSCL_Q"], "PWS19", true),
    (MAX, &["PWS19"], "AMAX_DK", false),
    (MUL, &["PWS19", "SCL_DK"], "DK", true),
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

/// The pattern `g` is isomorphic to, by MIOpen's test, among the attention patterns: whether it is the backward one.
pub fn which(g: &Graph) -> Option<bool> {
    [(false, FORWARD), (true, BACKWARD)].into_iter().find(|(_, p)| pattern::isomorphic(g, p)).map(|(b, _)| b)
}

/// The MHA problem of the attention graph `g` (`which` says it is the backward one or not): its descriptor and each
/// graph tensor id's argument. `miopenStatusInternalError` for a graph MIOpen's test takes for the pattern whose
/// tensors do not bind to the pattern's as its walk requires (MIOpen goes on with whatever its walk finds,
/// following pointers in an order of its hash tables); `miopenStatusUnknownError` for an attention scale set as a
/// double.
pub fn attention(g: &Graph, backward: bool) -> R<(MhaDesc, BTreeMap<i64, u32>)> {
    let (pat, names) = if backward { (BACKWARD, BACKWARD_ARGS) } else { (FORWARD, FORWARD_ARGS) };
    let (b, nodes) = pattern::bind(g, pat).ok_or(miopenStatusInternalError)?;
    let id = pat.iter().position(|n| n.0 == ID).ok_or(miopenStatusInternalError)?;
    let Op::Pointwise { alpha1, .. } = &*g.ops[nodes[id]] else { return Err(miopenStatusInternalError) };
    let Fp::F32(scale) = *alpha1 else { return Err(miopenStatusUnknownError) };
    let mut args = BTreeMap::new();
    for &(name, arg) in names {
        let id = *b.get(name).ok_or(miopenStatusInternalError)?;
        args.entry(id).or_insert(arg);
    }
    Ok((MhaDesc { scale }, args))
}
