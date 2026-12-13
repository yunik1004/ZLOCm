//! MIOpen 7.2.4's solver registry (`projects/miopen/src/solver.cpp:306-760`): each solver's id, name (`SolverDbId`),
//! primitive and convolution algorithm as the shipped library reports them (`solver::Id`), and, for convolution
//! solvers, the directions their `IsApplicable` admits. zlocm's solutions carry these ids: the convolution solvers
//! gfx950's MIOpen applies (`conv::gfx950`), the other operators MIOpen's solver of them.

use crate::conv::algo::Dir;

/// A solver of the registry.
pub struct Entry {
    pub id: u64,
    pub name: &'static str,
    /// MIOpen's `solver::Primitive` (1 convolution, 2 activation, 3 batch normalization, 5 fusion, 10 attention,
    /// 11 softmax, ...).
    pub primitive: u32,
    /// The `miopenConvAlgorithm_t` of a convolution or fusion solver.
    pub algo: Option<u32>,
    /// The convolution directions it solves (`FWD`, `BWD`, `WRW`).
    pub dirs: u8,
}

/// `Entry::dirs`: forward, backward data, backward weights.
pub const FWD: u8 = 1;
pub const BWD: u8 = 2;
pub const WRW: u8 = 4;
const ALL: u8 = FWD | BWD | WRW;

/// MIOpen's `solver::Primitive::Convolution`.
pub const CONVOLUTION: u32 = 1;

const fn e(id: u64, name: &'static str, primitive: u32, algo: Option<u32>, dirs: u8) -> Entry {
    Entry { id, name, primitive, algo, dirs }
}

/// The registry, by id.
pub static REGISTRY: &[Entry] = &[
    e(1, "ConvAsm3x3U", 1, Some(1), FWD | BWD),
    e(2, "ConvAsm1x1U", 1, Some(1), FWD | BWD),
    e(3, "ConvAsm1x1UV2", 1, Some(1), FWD | BWD),
    e(4, "ConvBiasActivAsm1x1U", 5, Some(1), 0),
    e(5, "ConvAsm5x10u2v2f1", 1, Some(1), FWD),
    e(6, "ConvAsm5x10u2v2b1", 1, Some(1), BWD),
    e(7, "ConvAsm7x7c3h224w224k64u2v2p3q3f1", 1, Some(1), FWD),
    e(8, "ConvOclDirectFwd11x11", 1, Some(1), FWD),
    e(9, "ConvOclDirectFwdGen", 1, Some(1), FWD),
    e(11, "ConvOclDirectFwd", 1, Some(1), FWD | BWD),
    e(12, "ConvOclDirectFwdFused", 5, Some(1), 0),
    e(13, "ConvOclDirectFwd1x1", 1, Some(1), FWD | BWD),
    e(14, "ConvBinWinograd3x3U", 1, Some(3), FWD | BWD),
    e(15, "ConvBinWinogradRxS", 1, Some(3), ALL),
    e(16, "ConvAsmBwdWrW3x3", 1, Some(1), WRW),
    e(17, "ConvAsmBwdWrW1x1", 1, Some(1), WRW),
    e(18, "ConvOclBwdWrW2<1>", 1, Some(1), WRW),
    e(19, "ConvOclBwdWrW2<2>", 1, Some(1), WRW),
    e(20, "ConvOclBwdWrW2<4>", 1, Some(1), WRW),
    e(21, "ConvOclBwdWrW2<8>", 1, Some(1), WRW),
    e(22, "ConvOclBwdWrW2<16>", 1, Some(1), WRW),
    e(23, "ConvOclBwdWrW2NonTunable", 1, Some(1), WRW),
    e(24, "ConvOclBwdWrW53", 1, Some(1), WRW),
    e(25, "ConvOclBwdWrW1x1", 1, Some(1), WRW),
    e(26, "ConvHipImplicitGemmV4R1Fwd", 1, Some(5), FWD),
    e(31, "ConvHipImplicitGemmV4R1WrW", 1, Some(5), WRW),
    e(34, "fft", 1, Some(2), FWD | BWD),
    e(35, "ConvWinograd3x3MultipassWrW<3-4>", 1, Some(3), WRW),
    e(37, "ConvBinWinogradRxSf3x2", 1, Some(3), ALL),
    e(38, "ConvWinograd3x3MultipassWrW<3-5>", 1, Some(3), WRW),
    e(39, "ConvWinograd3x3MultipassWrW<3-6>", 1, Some(3), WRW),
    e(40, "ConvWinograd3x3MultipassWrW<3-2>", 1, Some(3), WRW),
    e(41, "ConvWinograd3x3MultipassWrW<3-3>", 1, Some(3), WRW),
    e(42, "ConvWinograd3x3MultipassWrW<7-2>", 1, Some(3), WRW),
    e(43, "ConvWinograd3x3MultipassWrW<7-3>", 1, Some(3), WRW),
    e(44, "ConvWinograd3x3MultipassWrW<7-2-1-1>", 1, Some(3), WRW),
    e(45, "ConvWinograd3x3MultipassWrW<7-3-1-1>", 1, Some(3), WRW),
    e(46, "ConvWinograd3x3MultipassWrW<1-1-7-2>", 1, Some(3), WRW),
    e(47, "ConvWinograd3x3MultipassWrW<1-1-7-3>", 1, Some(3), WRW),
    e(48, "ConvWinograd3x3MultipassWrW<5-3>", 1, Some(3), WRW),
    e(49, "ConvWinograd3x3MultipassWrW<5-4>", 1, Some(3), WRW),
    e(53, "ConvBinWinogradRxSf2x3", 1, Some(3), ALL),
    e(54, "ConvHipImplicitGemmV4R4Fwd", 1, Some(5), FWD),
    e(55, "ConvHipImplicitGemmBwdDataV1R1", 1, Some(5), BWD),
    e(56, "ConvHipImplicitGemmBwdDataV4R1", 1, Some(5), BWD),
    e(57, "ConvHipImplicitGemmBwdDataV1R1Xdlops", 1, Some(5), BWD),
    e(60, "ConvHipImplicitGemmBwdDataV4R1Xdlops", 1, Some(5), BWD),
    e(61, "ConvHipImplicitGemmV4R4WrW", 1, Some(5), WRW),
    e(62, "ConvAsmImplicitGemmV4R1DynamicFwd", 1, Some(5), FWD),
    e(63, "ConvAsmImplicitGemmV4R1DynamicFwd_1x1", 1, Some(5), FWD),
    e(64, "ConvHipImplicitGemmForwardV4R4Xdlops", 1, Some(5), FWD),
    e(65, "ConvAsmImplicitGemmV4R1DynamicBwd", 1, Some(5), BWD),
    e(66, "ConvAsmImplicitGemmV4R1DynamicWrw", 1, Some(5), WRW),
    e(67, "ConvMPBidirectWinograd<2-3>", 1, Some(3), FWD | BWD),
    e(68, "ConvMPBidirectWinograd<3-3>", 1, Some(3), FWD | BWD),
    e(69, "ConvMPBidirectWinograd<4-3>", 1, Some(3), FWD | BWD),
    e(70, "ConvMPBidirectWinograd<5-3>", 1, Some(3), FWD | BWD),
    e(71, "ConvMPBidirectWinograd<6-3>", 1, Some(3), FWD | BWD),
    e(72, "ConvAsmImplicitGemmGTCDynamicWrwXdlops", 1, Some(5), WRW),
    e(73, "ConvHipImplicitGemmWrwV4R4Xdlops", 1, Some(5), WRW),
    e(74, "ConvAsmImplicitGemmGTCDynamicFwdXdlops", 1, Some(5), FWD),
    e(75, "ConvMPBidirectWinograd_xdlops<2-3>", 1, Some(3), FWD | BWD),
    e(76, "ConvMPBidirectWinograd_xdlops<3-3>", 1, Some(3), FWD | BWD),
    e(77, "ConvMPBidirectWinograd_xdlops<4-3>", 1, Some(3), FWD | BWD),
    e(78, "ConvMPBidirectWinograd_xdlops<5-3>", 1, Some(3), FWD | BWD),
    e(79, "ConvMPBidirectWinograd_xdlops<6-3>", 1, Some(3), FWD | BWD),
    e(80, "ConvHipImplicitGemmForwardV4R5Xdlops", 1, Some(5), FWD),
    e(81, "ConvHipImplicitGemmForwardV4R4Xdlops_Padded_Gemm", 1, Some(5), FWD),
    e(82, "ConvAsmImplicitGemmGTCDynamicBwdXdlops", 1, Some(5), BWD),
    e(83, "ConvHipImplicitGemmWrwV4R4Xdlops_Padded_Gemm", 1, Some(5), WRW),
    e(84, "ConvBinWinogradRxSf2x3g1", 1, Some(3), ALL),
    e(85, "ConvDirectNaiveConvFwd", 1, Some(1), FWD),
    e(86, "ConvDirectNaiveConvBwd", 1, Some(1), BWD),
    e(87, "ConvDirectNaiveConvWrw", 1, Some(1), WRW),
    e(88, "GemmFwd1x1_0_1", 1, Some(0), FWD),
    e(89, "GemmFwd1x1_0_1_int8", 1, Some(0), FWD),
    e(90, "GemmFwd1x1_0_2", 1, Some(0), FWD),
    e(91, "GemmFwdRest", 1, Some(0), FWD),
    e(95, "GemmBwd1x1_stride2", 1, Some(0), BWD),
    e(96, "GemmBwd1x1_stride1", 1, Some(0), BWD),
    e(97, "GemmBwdRest", 1, Some(0), BWD),
    e(98, "ConvMlirIgemmFwd", 1, Some(5), FWD),
    e(99, "ConvMlirIgemmBwd", 1, Some(5), BWD),
    e(100, "ConvMlirIgemmWrW", 1, Some(5), WRW),
    e(101, "GemmWrw1x1_stride1", 1, Some(0), WRW),
    e(102, "GemmWrwUniversal", 1, Some(0), WRW),
    e(103, "ConvMlirIgemmFwdXdlops", 1, Some(5), FWD),
    e(104, "ConvMlirIgemmBwdXdlops", 1, Some(5), BWD),
    e(105, "ConvMlirIgemmWrWXdlops", 1, Some(5), WRW),
    e(106, "ActivFwdSolver0", 2, None, 0),
    e(107, "ConvAsmImplicitGemmGTCDynamicFwdXdlopsNHWC", 1, Some(5), FWD),
    e(108, "ConvAsmImplicitGemmGTCDynamicBwdXdlopsNHWC", 1, Some(5), BWD),
    e(109, "ActivFwdSolver1", 2, None, 0),
    e(110, "ConvAsmImplicitGemmGTCDynamicWrwXdlopsNHWC", 1, Some(5), WRW),
    e(111, "ActivBwdSolver0", 2, None, 0),
    e(112, "ActivBwdSolver1", 2, None, 0),
    e(113, "BnFwdTrainingSpatial", 3, None, 0),
    e(114, "ConvCkIgemmFwdV6r1DlopsNchw", 1, Some(5), FWD),
    e(116, "BnFwdTrainingPerActivation", 3, None, 0),
    e(117, "BnBwdTrainingSpatial", 3, None, 0),
    e(119, "BnBwdTrainingPerActivation", 3, None, 0),
    e(120, "BnFwdInference", 3, None, 0),
    e(121, "PoolingForward2d", 6, None, 0),
    e(122, "PoolingForwardNd", 6, None, 0),
    e(123, "TransposedPoolingFwd2d", 6, None, 0),
    e(124, "TransposedPoolingFwdNd", 6, None, 0),
    e(125, "PoolingBackward2d", 6, None, 0),
    e(126, "PoolingBackwardNd", 6, None, 0),
    e(127, "ConvAsmImplicitGemmGTCDynamicFwdDlopsNCHWC", 1, Some(5), FWD),
    e(128, "ConvHipImplicitGemmFwdXdlops", 1, Some(5), FWD),
    e(129, "ConvHipImplicitGemmBwdXdlops", 1, Some(5), BWD),
    e(130, "ConvBinWinogradRxSFused", 5, Some(3), 0),
    e(131, "ConvBinWinogradRxSf2x3g1Fused", 5, Some(3), 0),
    e(132, "BnFwdInferActivationFused", 5, Some(1), 0),
    e(133, "BnFwdTrgActivationFused", 5, Some(1), 0),
    e(134, "BnBwdTrgActivationFused", 5, Some(1), 0),
    e(135, "ConvCKIgemmFwdBiasActivFused", 5, Some(5), 0),
    e(136, "PoolingForwardNaive", 6, None, 0),
    e(137, "ConvHipImplicitGemmGroupFwdXdlops", 1, Some(5), FWD),
    e(138, "ConvHipImplicitGemm3DGroupFwdXdlops", 1, Some(5), FWD),
    e(139, "ConvWinoFuryRxS<2-3>", 1, Some(3), ALL),
    e(140, "ConvHipImplicitGemm3DGroupWrwXdlops", 1, Some(5), WRW),
    e(141, "ConvHipImplicitGemm3DGroupBwdXdlops", 1, Some(5), BWD),
    e(145, "Layernorm2DCKForward", 7, None, 0),
    e(146, "Layernorm4DCKForward", 7, None, 0),
    e(147, "LayernormForward", 7, None, 0),
    e(148, "SumForward", 8, None, 0),
    e(152, "ConvCKIgemmFwdBiasResAddActivFused", 5, Some(5), 0),
    e(153, "ArgmaxForward", 8, None, 0),
    e(154, "GroupNormForward", 7, None, 0),
    e(155, "ConvHipImplicitGemmGroupBwdXdlops", 1, Some(5), BWD),
    e(156, "ConvHipImplicitGemmGroupWrwXdlops", 1, Some(5), WRW),
    e(157, "Softmax", 11, None, 0),
    e(158, "AttnSoftmax", 11, None, 0),
    e(159, "ArgminForward", 8, None, 0),
    e(160, "MaxForward", 8, None, 0),
    e(161, "MinForward", 8, None, 0),
    e(162, "MhaForward", 10, None, 0),
    e(163, "MhaBackward", 10, None, 0),
    e(164, "CatForward", 9, None, 0),
    e(165, "Adam", 12, None, 0),
    e(166, "GetitemBackward", 13, None, 0),
    e(167, "TransformersAdamW", 12, None, 0),
    e(168, "ConvWinoFuryRxSFused<2-3>", 5, Some(3), 0),
    e(169, "RoPEForward", 14, None, 0),
    e(170, "RoPEBackward", 14, None, 0),
    e(171, "MultiWeightsBackward", 15, None, 0),
    e(172, "SingleWeightBackward", 15, None, 0),
    e(173, "KthvalueFwd", 16, None, 0),
    e(174, "GLUForward", 2, None, 0),
    e(175, "GLUBackward", 2, None, 0),
    e(176, "SoftMarginLossForward", 17, None, 0),
    e(177, "SoftMarginLossBackward", 17, None, 0),
    e(178, "MultiMarginLossForward", 18, None, 0),
    e(180, "ConvWinoRageRxS<2-3>", 1, Some(3), ALL),
    e(181, "ConvWinoRageRxSFused<2-3>", 5, Some(3), 0),
    e(182, "ConvCKIgemmGrpFwdBiasActivFused", 5, Some(5), 0),
    e(183, "ConvCKIgemmGrpFwdActivFused", 5, Some(5), 0),
    e(184, "LayernormBackward", 7, None, 0),
];

/// The solver of id `id`.
pub fn by_id(id: u64) -> Option<&'static Entry> {
    REGISTRY.binary_search_by_key(&id, |e| e.id).ok().map(|i| &REGISTRY[i])
}

/// The solver named `name`.
pub fn by_name(name: &str) -> Option<&'static Entry> {
    REGISTRY.iter().find(|e| e.name == name)
}

/// Ids of MIOpen's solvers of the other operators zlocm finds solutions of.
pub mod ids {
    /// `ActivFwdSolver0`, `ActivBwdSolver0`.
    pub const ACTIVATION_FORWARD: u64 = 106;
    pub const ACTIVATION_BACKWARD: u64 = 111;
    /// `BnFwdTrainingSpatial`, `BnFwdTrainingPerActivation`, `BnBwdTrainingSpatial`, `BnBwdTrainingPerActivation`,
    /// `BnFwdInference`.
    pub const BATCHNORM_TRAINING_SPATIAL: u64 = 113;
    pub const BATCHNORM_TRAINING_PER_ACTIVATION: u64 = 116;
    pub const BATCHNORM_BACKWARD_SPATIAL: u64 = 117;
    pub const BATCHNORM_BACKWARD_PER_ACTIVATION: u64 = 119;
    pub const BATCHNORM_INFERENCE: u64 = 120;
    /// `BnFwdInferActivationFused`, `BnFwdTrgActivationFused`, `BnBwdTrgActivationFused`.
    pub const BN_INFERENCE_ACTIVATION_FUSED: u64 = 132;
    pub const BN_TRAINING_ACTIVATION_FUSED: u64 = 133;
    pub const BN_BACKWARD_ACTIVATION_FUSED: u64 = 134;
    /// `Softmax`, `MhaForward`, `MhaBackward`.
    pub const SOFTMAX: u64 = 157;
    pub const MHA_FORWARD: u64 = 162;
    pub const MHA_BACKWARD: u64 = 163;
    /// A bias alone, which MIOpen 7.2.4 has no solver of (its registry has none of `Primitive::Bias`): an id
    /// outside the registry.
    pub const BIAS: u64 = 3400;
}

/// The bit of `dir` in `Entry::dirs`.
fn bit(dir: Dir) -> u8 {
    1 << dir as u8
}

/// Whether `id` is a convolution solver of `dir` (else MIOpen's `miopenStatusBadParm`,
/// `projects/miopen/src/ocl/convolutionocl.cpp:1044-1055`).
pub fn is_conv_solver(dir: Dir, id: u64) -> bool {
    by_id(id).is_some_and(|e| e.primitive == CONVOLUTION && e.dirs & bit(dir) != 0)
}
