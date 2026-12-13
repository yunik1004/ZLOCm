//! MIOpen's driver commands (`MIOPEN_ENABLE_LOGGING_CMD`): the `MIOpenDriver` command line that reproduces a call,
//! printed as `MIOPEN_LOG_DRIVER_CMD` does (`logger.hpp:392`: the prefix, `Command [function] ./bin/MIOpenDriver `
//! and the arguments, `function` the MIOpen function printing it). `cmd` runs the handler `log-functions.txt` names
//! for an entry point with the entry point's arguments by MIOpen's names. A descriptor a command reads that is not a
//! live object prints no command (MIOpen's `deref` would throw out of the logging, before the call's checks).

use crate::activation::Activation;
use crate::conv::desc::ConvDesc;
use crate::ctc::Ctc;
use crate::dropout::Dropout;
use crate::env;
use crate::find::{Container, Problem, Solution};
use crate::fusion::{FusionOp, OpDesc, OperatorArgs, Plan};
use crate::handle::Handle;
use crate::log::{Arg, at as log_at, g};
use crate::lrn::Lrn;
use crate::object::{self, Kind};
use crate::ops_find::Operator;
use crate::pooling::Pooling;
use crate::reduce::Reduce;
use crate::rnn::RnnDesc;
use crate::seqtensor::SeqTensorDesc;
use crate::tensor::TensorDesc;
use std::fmt::{Display, Write as _};
use std::io::Write as _;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::*;

/// The arguments of a call by name.
pub type Args<'a> = [(&'a str, &'a dyn Arg)];

/// A call's arguments, read by name.
#[derive(Clone, Copy)]
pub struct A<'a>(&'a Args<'a>);

impl<'a> A<'a> {
    /// The argument `name`.
    pub fn arg(&self, name: &str) -> Option<&'a dyn Arg> {
        self.0.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
    }
    /// A pointer argument's address (0 for none).
    pub fn ptr(&self, name: &str) -> usize {
        self.arg(name).and_then(|a| a.addr()).unwrap_or(0)
    }
    /// An integer (or enumeration) argument.
    pub fn int(&self, name: &str) -> i64 {
        self.arg(name).and_then(|a| a.int()).unwrap_or(0)
    }
    /// A floating-point argument.
    pub fn float(&self, name: &str) -> f64 {
        self.arg(name).and_then(|a| a.float()).unwrap_or(0.0)
    }
    /// The object of kind `K` a pointer argument addresses, `None` for null or not such an object.
    pub fn obj<K: Kind>(&self, name: &str) -> Option<&'a K> {
        let p = self.ptr(name);
        if p == 0 { None } else { object::get::<K, u8>(p as *mut u8).ok() }
    }
    /// The tensor descriptor argument `name`.
    pub fn tensor(&self, name: &str) -> Option<&'a TensorDesc> {
        self.obj(name)
    }
}

/// The value of type `T` the pointer argument `name` addresses (`*p` as MIOpen reads `alpha` and the like), `None`
/// for null.
pub fn read<T: Copy>(a: A, name: &str) -> Option<T> {
    let p = a.ptr(name);
    // SAFETY: a non-null pointer the program passed for a value of this type, read as MIOpen reads it.
    (p != 0).then(|| unsafe { (p as *const T).read_unaligned() })
}

/// The `i`th of the pointers in the array the pointer argument `name` addresses (`const miopenTensorDescriptor_t*`
/// and the like), null for a null array.
pub fn nth_ptr(a: A, name: &str, i: usize) -> usize {
    let p = a.ptr(name);
    // SAFETY: the program's array of at least `i + 1` pointers, as the call's other arguments say.
    if p == 0 { 0 } else { unsafe { (p as *const usize).add(i).read_unaligned() } }
}

/// The object of kind `K` at address `p`.
pub fn obj_at<'a, K: Kind>(p: usize) -> Option<&'a K> {
    if p == 0 { None } else { object::get::<K, u8>(p as *mut u8).ok() }
}

/// Prints the driver command of handler `handler` for the call with arguments `args`.
pub fn cmd(handler: &str, args: &Args) {
    let a = A(args);
    let _ = match handler {
        "miopenConvolutionForward" => conv_cmd(a, "xDesc", "wDesc", "yDesc", FWD, None, false),
        "miopenConvolutionBackwardData" => conv_cmd(a, "dxDesc", "wDesc", "dyDesc", BWD, None, false),
        "miopenConvolutionBackwardWeights" => conv_cmd(a, "xDesc", "dwDesc", "dyDesc", WRW, None, false),
        "miopenConvolutionForwardImmediate" => conv_cmd(a, "xDesc", "wDesc", "yDesc", FWD, Some(0), false),
        "miopenConvolutionBackwardDataImmediate" => conv_cmd(a, "dxDesc", "wDesc", "dyDesc", BWD, Some(0), false),
        "miopenConvolutionBackwardWeightsImmediate" => conv_cmd(a, "xDesc", "dwDesc", "dyDesc", WRW, Some(0), false),
        "miopenFindConvolutionForwardAlgorithm" => conv_cmd(a, "xDesc", "wDesc", "yDesc", FWD, None, true),
        "miopenFindConvolutionBackwardDataAlgorithm" => conv_cmd(a, "dxDesc", "wDesc", "dyDesc", BWD, None, true),
        "miopenFindConvolutionBackwardWeightsAlgorithm" => conv_cmd(a, "xDesc", "dwDesc", "dyDesc", WRW, None, true),
        "miopenActivationForward" => activ_api(a, &["yDesc", "xDesc"], true),
        "miopenActivationBackward" => activ_api(a, &["yDesc", "dyDesc", "xDesc", "dxDesc"], false),
        "miopenBatchNormForwardInferenceActivation" => bnorm(a, BnDir::Infer),
        "miopenBatchNormForwardTrainingActivation" => bnorm(a, BnDir::Train),
        "miopenBatchNormBackwardActivation" => bnorm(a, BnDir::Bwd),
        "Pooling_logging_cmd" => pooling(a),
        "miopenLRNForward" => lrn(a, &["yDesc", "xDesc"], true),
        "miopenLRNBackward" => lrn(a, &["yDesc", "dyDesc", "xDesc", "dxDesc"], false),
        "miopenSoftmaxForward" => softmax(a, &["xDesc", "yDesc"], "xDesc", None, true),
        "miopenSoftmaxBackward" => softmax(a, &["dyDesc", "dxDesc", "yDesc"], "dxDesc", None, false),
        "miopenSoftmaxForward_V2" => softmax(a, &["xDesc", "yDesc"], "xDesc", Some(()), true),
        "miopenSoftmaxBackward_V2" => softmax(a, &["yDesc", "dyDesc", "dxDesc"], "dxDesc", Some(()), false),
        "miopenOpTensor" => op_tensor(a),
        "miopenSetTensor" => set_tensor(a, 0),
        "miopenScaleTensor" => set_tensor(a, 1),
        "miopenTransformTensor" => transform_tensor(a),
        "miopenReduceTensor" => redux(a),
        "miopenReduceExtremeForward" => reduce_extreme(a),
        "miopenReduceCalculationForward" => reduce_calculation(a),
        "miopenDropoutForward" => dropout(a, "xDesc", true),
        "miopenDropoutBackward" => dropout(a, "dxDesc", false),
        "miopenCTCLoss" => ctc(a),
        "miopenRNNForwardTraining" => rnn_array(a, "xDesc", &["wDesc", "hyDesc"], RnnDir::Train),
        "miopenRNNForwardInference" => rnn_array(a, "xDesc", &[], RnnDir::Infer),
        "miopenRNNBackwardData" => rnn_array(a, "dxDesc", &["wDesc", "cxDesc"], RnnDir::BwdData),
        "miopenRNNBackwardWeights" => rnn_array(a, "xDesc", &["hxDesc", "dwDesc"], RnnDir::BwdWeights),
        "miopenRNNForward" => {
            let infer = a.int("fwdMode") == i64::from(miopenRNNFWDMode_t::miopenRNNInference);
            rnn_seq(a, if infer { RnnDir::Infer } else { RnnDir::Train })
        }
        "miopenRNNBackwardSeqData" => rnn_seq(a, RnnDir::BwdData),
        "miopenRNNBackwardWeightsSeqTensor" => rnn_seq(a, RnnDir::BwdWeights),
        "miopenCatForward" => cat(a),
        "miopenGetitemBackward" => getitem(a),
        "miopenKthvalueForward" => kthvalue(a),
        "miopenPReLUBackward" => prelu(a),
        "miopenRoPEForward" => rope(a, "xDesc"),
        "miopenRoPEBackward" => rope(a, "dyDesc"),
        "miopenLayerNormForward" => norm(a, "LogCmdLayerNorm", "layernorm", "xDesc", None, true),
        "miopenLayerNormBackward" => norm(a, "LogCmdLayerNorm", "layernorm", "dyDesc", None, false),
        "miopenAddLayerNormForward" => norm(a, "LogCmdAddLayerNorm", "addlayernorm", "xDesc", None, true),
        "miopenT5LayerNormForward" => norm(a, "LogCmdT5LayerNorm", "t5layernorm", "xDesc", None, true),
        "miopenT5LayerNormBackward" => norm(a, "LogCmdT5LayerNorm", "t5layernorm", "dyDesc", None, true),
        "miopenGroupNormForward" => norm(a, "LogCmdGroupNorm", "groupnorm", "xDesc", Some(a.int("num_groups")), true),
        "miopenFusedAdam" => adam(a, "paramDesc"),
        "miopenFusedAdamWithOutput" => adam(a, "paramInDesc"),
        "miopenTransformersAdamW" => transformers_adam_w(a, "paramDesc"),
        "miopenTransformersAdamWWithOutput" => transformers_adam_w(a, "paramInDesc"),
        "LogCmdFusion" => fusion(a),
        "miopenConvolutionBiasActivationForward" => conv_bias_activ(a),
        "Problem::LogDriverCommand" => problem_cmd(a),
        "Solution::LogDriverCommand" => solution_cmd(a),
        _ => None,
    };
}

/// `MIOPEN_LOG_DRIVER_CMD(args)` from the MIOpen function `func`.
pub fn emit(func: &str, args: &str) {
    crate::log::emit(&format!("{}Command [{func}] ./bin/MIOpenDriver {args}\n", env::prefix()));
}

/// `miopenProblemDirection_t` of a convolution's direction.
pub const FWD: u32 = miopenProblemDirection_t::miopenProblemDirectionForward;
pub const BWD: u32 = miopenProblemDirection_t::miopenProblemDirectionBackward;
pub const WRW: u32 = miopenProblemDirection_t::miopenProblemDirectionBackwardWeights;

/// `LogCmdConvolution` / `LogCmdFindConvolution` (`convolution_api.cpp:483-545`) of the descriptors the arguments
/// `x`, `w` and `y` name.
fn conv_cmd(a: A, x: &str, w: &str, y: &str, dir: u32, solver: Option<u64>, find: bool) -> Option<()> {
    let (x, w, conv, y) = (a.tensor(x)?, a.tensor(w)?, a.obj::<ConvDesc>("convDesc")?, a.tensor(y)?);
    conv_driver(x, w, conv, y, dir, solver, find);
    Some(())
}

/// `LogCmdConvolution` (`find` false) or `LogCmdFindConvolution` of the problem.
pub fn conv_driver(
    x: &TensorDesc,
    w: &TensorDesc,
    conv: &ConvDesc,
    y: &TensorDesc,
    dir: u32,
    solver: Option<u64>,
    find: bool,
) {
    let func = if find { "LogCmdFindConvolution" } else { "LogCmdConvolution" };
    emit(func, &conv_args(x, w, conv, y, dir, solver, true));
}

/// `DriverDataType(prefix, ...)` (`driver_arguments.cpp:43`): the prefix with the driver's type suffix.
pub fn driver_type(prefix: &str, t: &TensorDesc) -> String {
    use miopenDataType_t::*;
    let suffix = match t.dtype {
        miopenHalf => "fp16",
        miopenBFloat16 => "bfp16",
        miopenInt8 => "int8",
        _ => "",
    };
    format!("{prefix}{suffix}")
}

/// `TensorDescriptor::GetLayout_str` (`tensor.cpp:754`): the layout the descriptor was made with, else for 4 and 5
/// dimensions the storage letters ordered by decreasing stride (then length), else `UNKNOWN`.
pub fn layout_str(t: &TensorDesc) -> String {
    use miopenTensorLayout_t::*;
    if let Some(l) = t.layout {
        return match l {
            miopenTensorNCHW => "NCHW",
            miopenTensorNHWC => "NHWC",
            miopenTensorNCHWc4 | miopenTensorNCHWc8 => "NCHWc",
            miopenTensorCHWN => "CHWN",
            miopenTensorCHWNc4 | miopenTensorCHWNc8 => "CHWNc",
            miopenTensorNCDHW => "NCDHW",
            miopenTensorNDHWC => "NDHWC",
            _ => "UNKNOWN",
        }
        .into();
    }
    let storage = match t.lens.len() {
        4 => "NCHW",
        5 => "NCDHW",
        _ => return "UNKNOWN".into(),
    };
    let mut p: Vec<usize> = (0..t.lens.len()).collect();
    p.sort_by(|&a, &b| (t.strides[b], t.lens[b]).cmp(&(t.strides[a], t.lens[a])));
    let mut s: String = p.iter().map(|&i| storage.as_bytes()[i] as char).collect();
    if t.vector > 1 {
        s.push('c');
    }
    s
}

/// `ConvArgsForMIOpenDriver` (`driver_arguments.cpp:178`).
pub fn conv_args(
    x: &TensorDesc,
    w: &TensorDesc,
    c: &ConvDesc,
    y: &TensorDesc,
    dir: u32,
    solver: Option<u64>,
    for_driver: bool,
) -> String {
    let mut s = if for_driver { driver_type("conv", x) } else { String::new() };
    let l = |t: &TensorDesc, i: usize| t.lens.get(i).copied().unwrap_or(0);
    let k = if c.mode == miopenConvolutionMode_t::miopenTranspose { l(w, 1) } else { l(w, 0) };
    let (p, u, d) = (&c.pads, &c.strides, &c.dilations);
    let at = |v: &Vec<i32>, i: usize| v.get(i).copied().unwrap_or(0);
    match c.pads.len() {
        2 => {
            let _ = write!(
                s,
                " -n {} -c {} -H {} -W {} -k {k} -y {} -x {} -p {} -q {} -u {} -v {} -l {} -j {}",
                l(x, 0),
                l(x, 1),
                l(x, 2),
                l(x, 3),
                l(w, 2),
                l(w, 3),
                at(p, 0),
                at(p, 1),
                at(u, 0),
                at(u, 1),
                at(d, 0),
                at(d, 1)
            );
            layouts(&mut s, x, w, y, "NCHW");
        }
        3 => {
            let _ = write!(
                s,
                " -n {} -c {} --in_d {} -H {} -W {} -k {k} --fil_d {} -y {} -x {} --pad_d {} -p {} -q {} \
                 --conv_stride_d {} -u {} -v {} --dilation_d {} -l {} -j {} --spatial_dim 3",
                l(x, 0),
                l(x, 1),
                l(x, 2),
                l(x, 3),
                l(x, 4),
                l(w, 2),
                l(w, 3),
                l(w, 4),
                at(p, 0),
                at(p, 1),
                at(p, 2),
                at(u, 0),
                at(u, 1),
                at(u, 2),
                at(d, 0),
                at(d, 1),
                at(d, 2)
            );
            layouts(&mut s, x, w, y, "NCDHW");
        }
        _ => {}
    }
    if for_driver {
        let _ = write!(s, " -m {}", if c.mode == 1 { "trans" } else { "conv" });
    }
    let _ = write!(s, " -g {}", c.groups);
    if for_driver {
        // `ConvDirection`: Fwd 1, Bwd 2, WrW 4.
        let f = match dir {
            BWD => 2,
            WRW => 4,
            _ => 1,
        };
        let _ = write!(s, " -F {f} -t 1");
    }
    if let Some(id) = solver {
        let _ = write!(s, " -S {id}");
    }
    s
}

/// The `--in_layout`, `--fil_layout` and `--out_layout` options of layouts other than `default`.
fn layouts(s: &mut String, x: &TensorDesc, w: &TensorDesc, y: &TensorDesc, default: &str) {
    for (opt, t) in [("in_layout", x), ("fil_layout", w), ("out_layout", y)] {
        let l = layout_str(t);
        if l != default {
            let _ = write!(s, " --{opt} {l}");
        }
    }
}

/// `GetLengths()[i]` of a descriptor, 0 past its dimensions.
fn len(t: &TensorDesc, i: usize) -> usize {
    t.lens.get(i).copied().unwrap_or(0)
}

/// The values joined with `sep`.
fn join<T: Display>(v: &[T], sep: &str) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(sep)
}

/// A `std::vector<size_t>` as the `operator<<` of `kthvalue_api.cpp:31` and `prelu_api.cpp:31` prints it: `{a,b}`.
fn braced(v: &[usize]) -> String {
    format!("{{{}}}", join(v, ","))
}

/// `std::to_string` of a `float` or `double` (`%f`).
fn fixed(v: f64) -> String {
    if v.is_nan() {
        return if v.is_sign_negative() { "-nan" } else { "nan" }.into();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf" } else { "inf" }.into();
    }
    format!("{v:.6}")
}

/// The `n` `int`s the pointer argument `name` addresses, `None` for null.
fn ints(a: A, name: &str, n: usize) -> Option<Vec<i32>> {
    let p = a.ptr(name) as *const i32;
    // SAFETY: the program's array of `n` integers, as the call's other arguments say.
    (!p.is_null()).then(|| (0..n).map(|i| unsafe { p.add(i).read_unaligned() }).collect())
}

/// The tensor descriptors `names`, `None` (MIOpen's `deref` throwing) unless all are live, or (MIOpen returning
/// `miopenStatusNotImplemented` before logging) when one is bfloat16.
fn not_bf16(a: A, names: &[&str]) -> Option<()> {
    for n in names {
        if a.tensor(n)?.dtype == miopenBFloat16 {
            return None;
        }
    }
    Some(())
}

/// `debug::LogCmdActivation` (`activ_api.cpp:76`).
fn activ_driver(x: &TensorDesc, act: &Activation, fwd: bool) {
    let mut s = String::from(if x.dtype == miopenHalf { "activfp16" } else { "activ" });
    let _ = write!(
        s,
        " -n {} -c {} -H {} -W {} -m {} --forw {} -A {} -B {} -G {}",
        len(x, 0),
        len(x, 1),
        len(x, 2),
        len(x, 3),
        act.mode,
        if fwd { 1 } else { 2 },
        g(act.alpha),
        g(act.beta),
        g(act.gamma)
    );
    emit("LogCmdActivation", &s);
}

/// `miopenActivationForward` / `miopenActivationBackward` (`activ_api.cpp:107-170`): no command when one of the
/// `checked` tensors is bfloat16.
fn activ_api(a: A, checked: &[&str], fwd: bool) -> Option<()> {
    not_bf16(a, checked)?;
    activ_driver(a.tensor("xDesc")?, a.obj::<Activation>("activDesc")?, fwd);
    Some(())
}

/// `BatchNormDirection_t`.
#[derive(Clone, Copy, PartialEq)]
enum BnDir {
    Train,
    Infer,
    Bwd,
}

/// `BnDataType` (`driver_arguments.cpp:74`) of x, y, scale, bias and saved mean.
fn bn_type(t: [&TensorDesc; 5], dir: BnDir) -> &'static str {
    let [x, y, s, b, m] = t.map(|t| t.dtype);
    let types = |x2, y2, s2, b2| x == x2 && y == y2 && s == s2 && b == b2 && m == miopenFloat;
    // Mixed precision: backward's dy and bias are float, forward's y and bias are x's type.
    let mixed = |t| if dir == BnDir::Bwd { types(t, miopenFloat, t, miopenFloat) } else { types(t, t, t, t) };
    if types(miopenHalf, miopenHalf, miopenFloat, miopenFloat) {
        "bnormfp16"
    } else if types(miopenBFloat16, miopenBFloat16, miopenFloat, miopenFloat) {
        "bnormbfp16"
    } else if mixed(miopenHalf) {
        "bnormfp16fp32"
    } else if mixed(miopenBFloat16) {
        "bnormbfp16fp32"
    } else {
        "bnorm"
    }
}

/// The part of `BnormArgsForMIOpenDriver` (`driver_arguments.cpp:292`) both callers print: the shape, the
/// activation other than `PASTHRU` and the mode.
fn bn_shape(x: &TensorDesc, act: Option<&Activation>, mode: i64) -> String {
    let mut s = format!(" -n {} -c {}", len(x, 0), len(x, 1));
    if x.lens.len() == 5 {
        let _ = write!(s, " -D {} -H {} -W {}", len(x, 2), len(x, 3), len(x, 4));
    } else {
        let _ = write!(s, " -H {} -W {}", len(x, 2), len(x, 3));
    }
    if let Some(act) = act.filter(|act| act.mode != miopenActivationMode_t::miopenActivationPASTHRU) {
        let _ = write!(s, " -f {} -x {} -y {} -z {}", act.mode, g(act.alpha), g(act.beta), g(act.gamma));
    }
    let _ = write!(s, " -m {mode}");
    s
}

/// `debug::LogCmdBNorm` (`batch_norm_api.cpp:54`) as `miopenBatchNormForwardInferenceActivation`,
/// `miopenBatchNormForwardTrainingActivation` and `miopenBatchNormBackwardActivation` call it
/// (`batch_norm_api.cpp:335`, `495`, `622`), with `BnormArgsForMIOpenDriver` and `BnDriverInfo`
/// (`driver_arguments.cpp:152`).
fn bnorm(a: A, dir: BnDir) -> Option<()> {
    let (y, mean, running, saved) = match dir {
        BnDir::Infer => ("yDesc", "estMeanDesc", ["", ""], ["estMeanDesc", "estimatedVariance"]),
        BnDir::Train => (
            "yDesc",
            "savedMeanDesc",
            ["resultRunningMean", "resultRunningVariance"],
            ["resultSaveMean", "resultSaveInvVariance"],
        ),
        BnDir::Bwd => ("dyDesc", "savedMeanDesc", ["", ""], ["savedMean", "savedInvVariance"]),
    };
    let t = [a.tensor("xDesc")?, a.tensor(y)?, a.tensor("scaleDesc")?, a.tensor("biasDesc")?, a.tensor(mean)?];
    let act = match a.ptr("activDesc") {
        0 => None,
        _ => Some(a.obj::<Activation>("activDesc")?),
    };
    let x = t[0];
    let mut s = bn_type(t, dir).to_string();
    s += &bn_shape(x, act, a.int("bn_mode"));
    s += match dir {
        BnDir::Bwd => " --forw 0 -b 1",
        BnDir::Infer => " --forw 2 -b 0",
        BnDir::Train => " --forw 1 -b 0",
    };
    let both = |[p, q]: [&str; 2]| !p.is_empty() && a.ptr(p) != 0 && a.ptr(q) != 0;
    if both(running) {
        s += " -r 1";
    }
    if both(saved) {
        s += " -s 1";
    }
    let _ = write!(s, " --layout {}", layout_str(x));
    emit("LogCmdBNorm", &s);
    Some(())
}

/// `GetDataType` (`datatype.hpp:39`).
fn data_type_name(t: u32) -> &'static str {
    match t {
        miopenFloat => "float",
        miopenHalf => "half",
        miopenBFloat16 => "bfloat16",
        miopenInt8 => "int8_t",
        miopenInt32 => "int",
        miopenDouble => "double",
        miopenFloat8_fnuz => "float8_fnuz",
        miopenBFloat8_fnuz => "bfloat8_fnuz",
        miopenInt64 => "int64",
        _ => "",
    }
}

/// `Pooling_logging_cmd` (`pooling_api.cpp:38`) of `xDesc`, forward for `miopenPoolingForward` (the call without
/// `dyDesc`, `pooling_api.cpp:327`) and backward for `miopenPoolingBackward` (`pooling_api.cpp:359`).
fn pooling(a: A) -> Option<()> {
    const F: &str = "Pooling_logging_cmd";
    let fwd = a.arg("dyDesc").is_none();
    let x = a.tensor("xDesc")?;
    let mut s = String::from(match x.dtype {
        miopenHalf => "poolfp16",
        miopenFloat => "pool",
        t => {
            let msg = format!(
                "Pooing cmd args logging is not implemented properly for {} data type. Check the \
                 ./bin/MIOpenDriver --help for the correct base argument.",
                data_type_name(t)
            );
            log_at(env::level::WARNING, F, &msg);
            "???"
        }
    });
    let p = a.obj::<Pooling>("poolDesc")?;
    let _ = write!(s, " -M {} --input {},{}", p.index_mode, join(&x.lens, "x"), join(&x.strides, "x"));
    let at = |v: &Vec<i32>, i: usize| v.get(i).copied().unwrap_or(0);
    let d5 = x.lens.len() == 5;
    let o = usize::from(d5);
    if d5 {
        let _ = write!(s, " -Z {}", at(&p.window, 0));
    }
    let _ = write!(s, " -y {} -x {}", at(&p.window, o), at(&p.window, o + 1));
    if d5 {
        let _ = write!(s, " -o {}", at(&p.pads, 0));
    }
    let _ = write!(s, " -p {} -q {}", at(&p.pads, o), at(&p.pads, o + 1));
    if d5 {
        let _ = write!(s, " -s {}", at(&p.strides, 0));
    }
    let mode = match p.mode {
        0 => "max",
        1 => "avg",
        _ => "avg_in",
    };
    let _ = write!(
        s,
        " -v {} -u {} -m {mode} -F {} -t 1",
        at(&p.strides, o),
        at(&p.strides, o + 1),
        if fwd { 1 } else { 0 }
    );
    emit(F, &s);
    Some(())
}

/// `LogCmdLRN` (`lrn_api.cpp:84`) of `xDesc`, after the bfloat16 checks of `miopenLRNForward` and
/// `miopenLRNBackward` (`lrn_api.cpp:124`, `170`).
fn lrn(a: A, checked: &[&str], fwd: bool) -> Option<()> {
    not_bf16(a, checked)?;
    let x = a.tensor("xDesc")?;
    let l = a.obj::<Lrn>("lrnDesc")?;
    let mut s = String::from(match x.dtype {
        miopenFloat => "lrn",
        miopenHalf => "lrnfp16",
        _ => "",
    });
    let _ = write!(
        s,
        " -A {} -B {} -F {} -H {} -K {} -N {} -W {} -c {} -m {} -n {}",
        g(l.alpha),
        g(l.beta),
        if fwd { 1 } else { 2 },
        len(x, 2),
        g(l.k),
        l.n,
        len(x, 3),
        len(x, 1),
        l.mode,
        len(x, 0)
    );
    emit("LogCmdLRN", &s);
    Some(())
}

/// `LogCmdSoftmax` (`softmax_api.cpp:32`) of tensor `t`, after the bfloat16 checks of the `checked` tensors
/// (`softmax_api.cpp:59-160`); the calls without `algorithm` and `mode` (`v2` none) log `MIOPEN_SOFTMAX_ACCURATE`
/// and `MIOPEN_SOFTMAX_MODE_CHANNEL`.
fn softmax(a: A, checked: &[&str], t: &str, v2: Option<()>, fwd: bool) -> Option<()> {
    not_bf16(a, checked)?;
    let x = a.tensor(t)?;
    let (algo, mode) = match v2 {
        Some(()) => (a.int("algorithm"), a.int("mode")),
        None => (
            i64::from(miopenSoftmaxAlgorithm_t::MIOPEN_SOFTMAX_ACCURATE),
            i64::from(miopenSoftmaxMode_t::MIOPEN_SOFTMAX_MODE_CHANNEL),
        ),
    };
    let scalar = |n: &str, none: &str| read::<f32>(a, n).map_or(none.into(), |v| fixed(f64::from(v)));
    let mut s = String::from(if x.dtype == miopenHalf { "softmaxfp16" } else { "softmax" });
    let _ = write!(
        s,
        " -n {} -c {} -H {} -W {} -F {} -a {algo} -m {mode} -A {} -B {}",
        len(x, 0),
        len(x, 1),
        len(x, 2),
        len(x, 3),
        if fwd { 1 } else { 2 },
        scalar("alpha", "1"),
        scalar("beta", "0")
    );
    emit("LogCmdSoftmax", &s);
    Some(())
}

/// `LogCmdTensorOp` (`tensor_api.cpp:326`) of tensor `t`: `abg` the `-A -B -G` values of `miopenOpTensor` and
/// `miopenTransformTensor`, `tail` the `-o` option.
fn tensor_op(t: &TensorDesc, abg: Option<[f32; 3]>, tail: &str) {
    let mut s = String::from(if t.dtype == miopenHalf { "tensoropfp16" } else { "tensorop" });
    if let Some([x, y, z]) = abg {
        let _ = write!(s, " -A {} -B {} -G {}", fixed(x.into()), fixed(y.into()), fixed(z.into()));
    }
    let _ = write!(s, " -n {} -c {} -H {} -W {}{tail}", len(t, 0), len(t, 1), len(t, 2), len(t, 3));
    emit("LogCmdTensorOp", &s);
}

/// `miopenOpTensor`'s `LogCmdTensorOp` (`tensor_api.cpp:381`); a null scale prints nothing (MIOpen reads it).
fn op_tensor(a: A) -> Option<()> {
    let t = a.tensor("aDesc")?;
    let abg = [read::<f32>(a, "alpha1")?, read::<f32>(a, "alpha2")?, read::<f32>(a, "beta")?];
    tensor_op(t, Some(abg), &format!(" -o {}", a.int("tensorOp") + 2));
    Some(())
}

/// `miopenSetTensor` (`o` 0) and `miopenScaleTensor` (`o` 1) `LogCmdTensorOp` (`tensor_api.cpp:406`, `418`).
fn set_tensor(a: A, o: u32) -> Option<()> {
    let t = a.tensor("yDesc")?;
    let v = read::<f32>(a, "alpha")?;
    tensor_op(t, None, &format!(" -o {o} -v {}", fixed(v.into())));
    Some(())
}

/// `miopenTransformTensor`'s `LogCmdTensorOp` (`tensor_api.cpp:434`): alpha, beta and 0 with `miopenTensorOpAdd`.
fn transform_tensor(a: A) -> Option<()> {
    let t = a.tensor("xDesc")?;
    let abg = [read::<f32>(a, "alpha")?, read::<f32>(a, "beta")?, 0.0];
    tensor_op(t, Some(abg), " -o 2");
    Some(())
}

/// `LogCmdRedux` (`reducetensor_api.cpp:33`) as `miopenReduceTensor` calls it (`reducetensor_api.cpp:207`).
fn redux(a: A) -> Option<()> {
    let r = a.obj::<Reduce>("reduceTensorDesc")?;
    let (x, c) = (a.tensor("aDesc")?, a.tensor("cDesc")?);
    let (alpha, beta) = (read::<f32>(a, "alpha")?, read::<f32>(a, "beta")?);
    let mut s = String::from(match x.dtype {
        miopenHalf => "reducefp16",
        miopenFloat => "reducefp",
        miopenInt32 => "reduceint",
        miopenInt8 => "reduceint8",
        miopenBFloat16 => "reducebfp16",
        miopenDouble => "reducefp64",
        miopenFloat8_fnuz => "reducefp8",
        miopenBFloat8_fnuz => "reducebfp8",
        _ => "reduce",
    });
    let dims: Vec<usize> = c.lens.iter().enumerate().filter(|&(_, &l)| l == 1).map(|(i, _)| i).collect();
    let _ = write!(
        s,
        " -A {} -B {} -C {} -D {} -I {} -N {} -O {} -R {}",
        g(alpha.into()),
        g(beta.into()),
        r.comp,
        join(&x.lens, ","),
        r.indices,
        r.nan,
        r.op,
        join(&dims, ",")
    );
    emit("LogCmdRedux", &s);
    Some(())
}

/// `LogCmdReduceExtreme` (`reduceextreme_api.cpp:33`), forward for both calls (`reduceextreme_api.cpp:94`, `110`).
fn reduce_extreme(a: A) -> Option<()> {
    let x = a.tensor("xDesc")?;
    let mut s = String::from(match x.dtype {
        miopenHalf => "reduceextremefp16",
        miopenFloat => "reduceextremefp32",
        miopenBFloat16 => "reduceextremebfp16",
        _ => "",
    });
    let _ = write!(s, " -input {} -F 1 -R {} -O {}", join(&x.lens, "x"), a.int("dim"), a.int("reduceExtremeOp"));
    emit("LogCmdReduceExtreme", &s);
    Some(())
}

/// `LogCmdReduceCalculation` (`reducecalculation_api.cpp:33`) as `miopenReduceCalculationForward` calls it
/// (`reducecalculation_api.cpp:111`).
fn reduce_calculation(a: A) -> Option<()> {
    let x = a.tensor("xDesc")?;
    let mut s = String::from(match x.dtype {
        miopenHalf => "reducecalculationfp16",
        miopenFloat => "reducecalculationfp32",
        miopenBFloat16 => "reducecalculationbfp16",
        _ => "",
    });
    let (nan, dim, op) = (a.int("nanPropagation"), a.int("dim"), a.int("reduceCalculationOp"));
    let _ = write!(s, " -F 1 -n {nan} -R {dim} -O {op}");
    emit("LogCmdReduceCalculation", &s);
    Some(())
}

/// The `-l`/`-m` (or `-L`/`-M`) halves of a dropout seed.
fn seed_halves(seed: u64) -> (u64, u64) {
    (seed & 0xFFFF_FFFF, (seed >> 32) & 0xFFFF_FFFF)
}

/// `LogCmdDropout` (`dropout_api.cpp:148`) of tensor `t` (`xDesc` forward, `dxDesc` backward:
/// `dropout_api.cpp:185`, `214`).
fn dropout(a: A, t: &str, fwd: bool) -> Option<()> {
    let d = a.obj::<Dropout>("dropoutDesc")?;
    let x = a.tensor(t)?;
    let mut s = String::from(match x.dtype {
        miopenFloat => "dropout",
        miopenHalf => "dropoutfp16",
        _ => "",
    });
    let (lo, hi) = seed_halves(d.seed);
    let _ = write!(
        s,
        " -F {} -d {} -e {} -l {lo} -m {hi} -p {}",
        if fwd { 1 } else { 2 },
        x.lens.len(),
        i32::from(d.use_mask),
        fixed(d.dropout.into())
    );
    emit("LogCmdDropout", &s);
    Some(())
}

/// The command `miopenCTCLoss` writes itself (`ctc_api.cpp:136`), after its bfloat16 check.
fn ctc(a: A) -> Option<()> {
    not_bf16(a, &["probsDesc", "gradientsDesc"])?;
    let p = a.tensor("probsDesc")?;
    let c = a.obj::<Ctc>("ctcLossDesc")?;
    let batch = len(p, 1);
    let mut s = format!(
        " ctc  -a {} -b {} -c {} -m {} -n {batch}",
        a.int("algo"),
        c.blank,
        len(p, 2).wrapping_sub(1),
        i32::from(c.apply_softmax)
    );
    if let Some(l) = ints(a, "labelLengths", batch) {
        let _ = write!(s, " -l {}", join(&l, ","));
    }
    if let Some(l) = ints(a, "inputLengths", batch) {
        let _ = write!(s, " -k {}", join(&l, ","));
    }
    emit("miopenCTCLoss", &s);
    Some(())
}

/// `RNNDir_t`.
#[derive(Clone, Copy, PartialEq)]
enum RnnDir {
    Infer,
    Train,
    BwdData,
    BwdWeights,
}

/// The options of both `LogCmdRNN`s after the shape: `-c` for forward, `-F`, `-t 1 -w 1` and the dropout between
/// layers when its rate is above 0 (none for a descriptor without one: MIOpen's default has rate 0).
fn rnn_tail(r: &RnnDesc, dir: RnnDir) -> Option<String> {
    let mut s = String::new();
    match dir {
        RnnDir::Infer => s += " -c 1 -F 1",
        RnnDir::Train => s += " -c 0 -F 1",
        RnnDir::BwdData => s += " -F 2",
        RnnDir::BwdWeights => s += " -F 4",
    }
    s += " -t 1 -w 1";
    if !r.dropout.is_null() {
        let d = obj_at::<Dropout>(r.dropout as usize)?;
        if d.dropout > 0.0 {
            let (lo, hi) = seed_halves(d.seed);
            let _ = write!(s, " -U 1 -P {} -L {lo} -M {hi}", fixed(d.dropout.into()));
        }
    }
    Some(s)
}

/// `-m`'s name of an RNN mode.
fn rnn_mode(r: &RnnDesc) -> &'static str {
    use miopenRNNMode_t::*;
    match r.mode {
        miopenRNNRELU => "relu",
        miopenRNNTANH => "tanh",
        miopenLSTM => "lstm",
        miopenGRU => "gru",
        _ => "<UNKNOWN>",
    }
}

/// `-b`, `-m`, `-p` and `-r` of an RNN descriptor.
fn rnn_flags(r: &RnnDesc) -> String {
    format!(
        " -b {} -m {} -p {} -r {}",
        u8::from(r.bias != miopenRNNBiasMode_t::miopenRNNNoBias),
        rnn_mode(r),
        u8::from(r.input_mode != miopenRNNInputMode_t::miopenRNNlinear),
        u8::from(r.dir != miopenRNNDirectionMode_t::miopenRNNunidirection)
    )
}

/// Prints an RNN command as both `LogCmdRNN`s do: to stdout (`std::cout`), then as the driver command.
fn rnn_emit(s: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{s}");
    let _ = out.flush();
    emit("LogCmdRNN", s);
}

/// `LogCmdRNN` of an array of `sequenceLen` descriptors (`rnn_api.cpp:524`, nothing when `sequenceLen` is not
/// positive) as the calls with tensor arrays make it (`rnn_api.cpp:918`, `1008`, `1083`, `1145`), after their
/// bfloat16 checks of the `checked` tensors.
fn rnn_array(a: A, xs: &str, checked: &[&str], dir: RnnDir) -> Option<()> {
    not_bf16(a, checked)?;
    let n = usize::try_from(a.int("sequenceLen")).ok().filter(|&n| n > 0)?;
    let r = a.obj::<RnnDesc>("rnnDesc")?;
    let x = |i: usize| obj_at::<TensorDesc>(nth_ptr(a, xs, i));
    let (x0, xl) = (x(0)?, x(n - 1)?);
    let batch = if len(x0, 0) == len(xl, 0) {
        len(x0, 0).to_string()
    } else {
        join(&(0..n).map(|i| Some(len(x(i)?, 0))).collect::<Option<Vec<_>>>()?, ",")
    };
    let mut s = String::from(match x0.dtype {
        miopenFloat => "rnn",
        miopenHalf => "rnnfp16",
        _ => "",
    });
    let _ = write!(s, " -n {batch} -W {} -H {} -l {}{}", len(x0, 1), r.hsize, r.layers, rnn_flags(r));
    let padded = u8::from(r.padding != miopenRNNPaddingMode_t::miopenRNNIONotPadded);
    let _ = write!(s, " -q {padded} -k {n}");
    s += &rnn_tail(r, dir)?;
    rnn_emit(&s);
    Some(())
}

/// `LogCmdRNN` of a sequence tensor `xDesc` (`rnn_api.cpp:589`) as `miopenRNNForward`, `miopenRNNBackwardSeqData`
/// and `miopenRNNBackwardWeightsSeqTensor` make it (`rnn_api.cpp:712`, `787`, `848`), nothing for a bfloat16 RNN.
fn rnn_seq(a: A, dir: RnnDir) -> Option<()> {
    use miopenRNNBaseLayout_t::*;
    let r = a.obj::<RnnDesc>("rnnDesc")?;
    if r.dtype == miopenBFloat16 {
        return None;
    }
    let x = a.obj::<SeqTensorDesc>("xDesc")?;
    let layout = match x.layout {
        miopenRNNDataSeqMajorNotPadded => 1,
        miopenRNNDataSeqMajorPadded => 2,
        miopenRNNDataBatchMajorPadded => 3,
        _ => 0,
    };
    let mut s = String::from(match x.dtype {
        miopenFloat => "rnn_seq",
        miopenHalf => "rnn_seqfp16",
        _ => "",
    });
    let _ = write!(
        s,
        " -n {} -W {} -H {} -l {}{} -k {} -K {} -a {} -I {layout}",
        x.batch,
        x.vector,
        r.hsize,
        r.layers,
        rnn_flags(r),
        x.max_seq,
        join(&x.seq_lens, ","),
        u8::from(r.algo != miopenRNNAlgo_t::miopenRNNdefault)
    );
    s += &rnn_tail(r, dir)?;
    rnn_emit(&s);
    Some(())
}

/// `LogCmdCat` (`cat_api.cpp:32`): one command per input, forward (`cat_api.cpp:80`).
fn cat(a: A) -> Option<()> {
    for i in 0..usize::try_from(a.int("xCount")).unwrap_or(0) {
        let x = obj_at::<TensorDesc>(nth_ptr(a, "xDescs", i))?;
        let mut s = String::from(match x.dtype {
            miopenHalf => "catfp16",
            miopenFloat => "catfp32",
            miopenBFloat16 => "catf16",
            _ => "",
        });
        let _ = write!(s, " -dims {} -F 1", join(&x.lens, ","));
        emit("LogCmdCat", &s);
    }
    Some(())
}

/// The values with a comma after each but the next to last, as `LogCmdGetitem` joins them.
fn getitem_join<T: Display>(v: &[T]) -> String {
    let mut s = String::new();
    for (i, x) in v.iter().enumerate() {
        let _ = write!(s, "{x}");
        if i != v.len().wrapping_sub(2) {
            s.push(',');
        }
    }
    s
}

/// `LogCmdGetitem` (`getitem_api.cpp:32`) as `miopenGetitemBackward` calls it (`getitem_api.cpp:174`).
fn getitem(a: A) -> Option<()> {
    let dy = a.tensor("dyDesc")?;
    let mut s = String::from(match dy.dtype {
        miopenHalf => "getitemfp16",
        miopenFloat => "getitemfp32",
        miopenBFloat16 => "getitemf16",
        _ => "",
    });
    let _ = write!(s, " -doutput {}", getitem_join(&dy.lens));
    for i in 0..a.int("indexCount") as u32 as usize {
        let t = obj_at::<TensorDesc>(nth_ptr(a, "indexDescs", i))?;
        let _ = write!(s, " -index{} {}", i + 1, getitem_join(&t.lens));
    }
    let _ = write!(s, " -dx {}", getitem_join(&a.tensor("dxDesc")?.lens));
    let dims = ints(a, "dims", a.int("dimCount") as u32 as usize).unwrap_or_default();
    let slices = ints(a, "slices", a.int("sliceCount") as u32 as usize).unwrap_or_default();
    let _ = write!(
        s,
        " -dims{} -slice{} -offset{} -F 1",
        getitem_join(&dims),
        getitem_join(&slices),
        a.int("offset") as u32
    );
    emit("LogCmdGetitem", &s);
    Some(())
}

/// The `MIOPEN_LOG_FUNCTION` inside a `LogCmd` function, of its function `pretty` and the arguments `names`.
fn log_function(a: A, pretty: &str, names: &[&str]) -> Option<()> {
    if crate::log::calls() {
        let args = names.iter().map(|n| Some((*n, a.arg(n)?))).collect::<Option<Vec<_>>>()?;
        crate::log::call(pretty, &args);
    }
    Some(())
}

/// `LogCmdKthvalue` (`kthvalue_api.cpp:43`) as `miopenKthvalueForward` calls it (`kthvalue_api.cpp:87`), with the
/// function-call log it makes.
fn kthvalue(a: A) -> Option<()> {
    let x = a.tensor("inputDesc")?;
    let mut s = String::from(match x.dtype {
        miopenHalf => "kthvaluefp16",
        miopenFloat => "kthvaluefp32",
        miopenBFloat16 => "kthvaluebfp16",
        _ => "",
    });
    log_function(a, "void LogCmdKthvalue(const miopenTensorDescriptor_t, bool)", &["inputDesc"])?;
    let _ = write!(s, " -n {} -T {} -Si {} -F 1", len(x, 0), braced(&x.lens), braced(&x.strides));
    emit("LogCmdKthvalue", &s);
    Some(())
}

/// `LogCmdPReLU` (`prelu_api.cpp:44`) as `miopenPReLUBackward` calls it (`prelu_api.cpp:117`), with the
/// function-call log it makes.
fn prelu(a: A) -> Option<()> {
    let x = a.tensor("inputDesc")?;
    let mut s = String::from(match x.dtype {
        miopenHalf => "prelufp16",
        miopenFloat => "prelufp32",
        miopenBFloat16 => "prelubfp16",
        _ => "",
    });
    let pretty = "void LogCmdPReLU(const miopenTensorDescriptor_t, const miopenTensorDescriptor_t, bool)";
    log_function(a, pretty, &["inputDesc", "weightDesc"])?;
    let w = a.tensor("weightDesc")?;
    let _ = write!(s, " --input {} --weight {} -F 2", braced(&x.lens), braced(&w.lens));
    emit("LogCmdPReLU", &s);
    Some(())
}

/// `LogCmdRoPE` (`rope_api.cpp:33`) of tensor `t`, forward for both calls (`rope_api.cpp:81`, `109`).
fn rope(a: A, t: &str) -> Option<()> {
    let x = a.tensor(t)?;
    let mut s = String::from(match x.dtype {
        miopenHalf => "ropefp16",
        miopenFloat => "ropefp32",
        miopenBFloat16 => "ropebfp16",
        _ => "",
    });
    let _ = write!(s, " -input {} -F 1", join(&x.lens, "x"));
    emit("LogCmdRoPE", &s);
    Some(())
}

/// `LogCmdLayerNorm`, `LogCmdAddLayerNorm`, `LogCmdT5LayerNorm` and `LogCmdGroupNorm` (`layernorm_api.cpp:34`,
/// `addlayernorm_api.cpp:34`, `t5layernorm_api.cpp:34`, `groupnorm_api.cpp:32`; `groups` the group norm's) of
/// tensor `t`, as the calls make them (`layernorm_api.cpp:113`, `220`; `addlayernorm_api.cpp:117`;
/// `t5layernorm_api.cpp:94`, `169`; `groupnorm_api.cpp:120`).
fn norm(a: A, func: &str, prefix: &str, t: &str, groups: Option<i64>, fwd: bool) -> Option<()> {
    let x = a.tensor(t)?;
    let suffix = match x.dtype {
        miopenHalf => "fp16",
        miopenFloat => "fp32",
        miopenBFloat16 => "bfp16",
        miopenDouble if groups.is_some() => "fp64",
        _ => "",
    };
    let mut s = if suffix.is_empty() { String::new() } else { format!("{prefix}{suffix}") };
    let _ = write!(s, " -n {} -c {}", len(x, 0), len(x, 1));
    match x.lens.len() {
        5 => {
            let _ = write!(s, " -D {} -H {} -W {}", len(x, 2), len(x, 3), len(x, 4));
        }
        4 => {
            let _ = write!(s, " -H {} -W {}", len(x, 2), len(x, 3));
        }
        3 => {
            let _ = write!(s, " -W {}", len(x, 2));
        }
        _ => {}
    }
    let (f, mode) = (if fwd { 1 } else { 2 }, a.int("mode"));
    match groups {
        Some(g) => {
            let _ = write!(s, " -g {} -m {mode} -F {f}", g as u64);
        }
        None => {
            let _ = write!(s, " -F {f} -m {mode}");
        }
    }
    emit(func, &s);
    Some(())
}

/// The lengths of a parameter tensor joined with `x`, as the Adam commands print them.
fn param_dims(p: &TensorDesc) -> String {
    join(&p.lens, "x")
}

/// `-l -1 -2 -e -W` of the Adam commands.
fn adam_scalars(a: A) -> String {
    let f = |n: &str| g(a.float(n));
    let (lr, b1, b2, eps, wd) = (f("lr"), f("beta1"), f("beta2"), f("eps"), f("weight_decay"));
    format!(" -l {lr} -1 {b1} -2 {b2} -e {eps} -W {wd}")
}

/// Whether the call is mixed precision: it has a grad scale or found-inf descriptor.
fn is_amp(a: A) -> bool {
    a.ptr("foundInfDesc") != 0 || a.ptr("gradScaleDesc") != 0
}

/// `LogCmdAdam` (`adam_api.cpp:32`) of parameter tensor `t` (`adam_api.cpp:138`, `263`).
fn adam(a: A, t: &str) -> Option<()> {
    let p = a.tensor(t)?;
    let mut s = String::from(if is_amp(a) { "ampadam" } else { "adam" });
    if a.int("adamw") != 0 {
        s.push('w');
    }
    if p.dtype == miopenHalf {
        s += "fp16";
    }
    let flag = |n: &str| u8::from(a.int(n) != 0);
    let _ = write!(s, " -d {}{} -a {} -m {}", param_dims(p), adam_scalars(a), flag("amsgrad"), flag("maximize"));
    emit("LogCmdAdam", &s);
    Some(())
}

/// `LogCmdTransformersAdamW` (`transformers_adam_w_api.cpp:32`) of parameter tensor `t`
/// (`transformers_adam_w_api.cpp:124`, `234`).
fn transformers_adam_w(a: A, t: &str) -> Option<()> {
    let p = a.tensor(t)?;
    let mut s = String::from(if is_amp(a) { "transformersampadamw" } else { "transformersadamw" });
    if p.dtype == miopenHalf {
        s += "fp16";
    }
    let c = u8::from(a.int("correct_bias") != 0);
    let _ = write!(s, " -d {}{} -c {c}", param_dims(p), adam_scalars(a));
    emit("LogCmdTransformersAdamW", &s);
    Some(())
}

/// `GetFusionMode` (`driver_arguments.cpp:345`) of a plan's operators (`miopenFusionOp_t`), -1 for none.
fn fusion_mode(kinds: &[u32]) -> i32 {
    match kinds {
        [0, 3, 2, 1] => 0,
        [0, 2, 1] => 1,
        [2, 1] => 2,
        [0, 2] => 3,
        [0, 3, 1] => 4,
        [0, 1] => 5,
        [0, 3] => 6,
        _ => -1,
    }
}

/// `debug::LogCmdFusion` (`fusion.cpp:418`) at the start of `FusionPlanDescriptor::Execute`, which
/// `miopenExecuteFusionPlan_v2` reaches (`fused_api.cpp:428`) when its workspace is consistent and the handle,
/// plan, descriptors and arguments are live; with `LogCmdConvolutionFusion` (`fusion.cpp:337`) and
/// `LogCmdBnormFusion` (`fusion.cpp:376`).
fn fusion(a: A) -> Option<()> {
    if a.ptr("workspace") == 0 && a.int("workspaceSize") != 0 {
        return None;
    }
    a.obj::<Handle>("handle")?;
    a.obj::<OperatorArgs>("args")?;
    a.tensor("inputDesc")?;
    a.tensor("outputDesc")?;
    plan_cmd(a.obj::<Plan>("fusePlanDesc")?)
}

/// `debug::LogCmdFusion` of plan `p`.
fn plan_cmd(p: &Plan) -> Option<()> {
    let ops = p.ops.iter().map(|&o| obj_at::<OpDesc>(o as usize)).collect::<Option<Vec<_>>>()?;
    let kinds: Vec<u32> = ops.iter().map(|o| crate::log::fusion_kind(&o.op)).collect();
    let mode = fusion_mode(&kinds);
    let unknown = format!("Unknown fusion plan : {mode}");
    match (mode, &ops[..]) {
        (-1, _) => {
            log_at(env::level::ERROR, "GetFusionMode", &unknown);
            log_at(env::level::ERROR, "LogCmdFusion", &unknown);
        }
        (2, [bn, ..]) => {
            let FusionOp::BnInference { mode: bn_mode, .. } = &bn.op else { return None };
            let mut s = String::from(if p.input.dtype == miopenBFloat16 { "CBAInferfp16" } else { "CBAInfer" });
            let _ = write!(s, " -J 2{}", bn_shape(&p.input, None, i64::from(*bn_mode)));
            emit("LogCmdFusion", &s);
        }
        (_, [conv, ..]) => {
            let FusionOp::ConvForward { conv, w } = &conv.op else { return None };
            let prefix = match mode {
                4 => "CBAInfer",
                5 => "CAInfer",
                _ => {
                    log_at(env::level::ERROR, "LogCmdConvolutionFusion", &unknown);
                    ""
                }
            };
            let mut s = driver_type(prefix, &p.input);
            let _ = write!(s, " -J {mode}");
            s += &conv_args(&p.input, w, conv, &p.output, FWD, None, false);
            emit("LogCmdFusion", &s);
        }
        _ => {}
    }
    Some(())
}

/// The `LogCmdFusion` of `miopenConvolutionBiasActivationForward` (`fused_api.cpp:483`): `ConvBiasActivFusion`
/// (`fusion.cpp:56`) executes a plan of convolution, scale-add, bias and activation once its handle and descriptors
/// are live, its activation is RELU and the plan compiles; that plan has no fusion mode, so the command is
/// `GetFusionMode`'s and `LogCmdFusion`'s "Unknown fusion plan : -1" errors.
fn conv_bias_activ(a: A) -> Option<()> {
    a.obj::<Handle>("handle")?;
    let (x, w, conv) = (a.tensor("xDesc")?, a.tensor("wDesc")?, a.obj::<ConvDesc>("conv_desc")?);
    let (z, bias) = (a.tensor("zDesc")?, a.tensor("biasDesc")?);
    let act = a.obj::<Activation>("activationDesc")?;
    a.tensor("yDesc")?;
    if act.mode != miopenActivationMode_t::miopenActivationRELU {
        return None;
    }
    let mut p = Plan::new(x.clone());
    p.algo = u32::try_from(a.int("algo")).ok();
    p.add(FusionOp::ConvForward { conv: conv.clone(), w: w.clone() }).ok()?;
    p.add(FusionOp::ScaleAdd { z: z.clone() }).ok()?;
    p.add(FusionOp::BiasForward { bias: bias.clone() }).ok()?;
    p.add(FusionOp::ActivForward { mode: act.mode }).ok()?;
    p.compile().ok()?;
    plan_cmd(&p)
}

/// `Problem::LogDriverCommand` (`problem.cpp:722`) of a problem: a convolution's `LogCmdFindConvolution` with
/// solver 0, an activation's `LogCmdActivation`, nothing for other operators and fused problems.
fn problem_driver(p: &Problem) -> Option<()> {
    use miopenTensorArgumentId_t::*;
    match &p.op {
        Operator::Conv(c) => {
            let (x, w) = (p.tensors.get(&miopenTensorConvolutionX)?, p.tensors.get(&miopenTensorConvolutionW)?);
            let y = p.tensors.get(&miopenTensorConvolutionY)?;
            conv_driver(x, w, c, y, p.dir, Some(0), true);
        }
        Operator::Activation(act) => {
            activ_driver(p.tensors.get(&miopenTensorActivationX)?, act, p.dir == FWD);
        }
        _ => {}
    }
    Some(())
}

/// `miopenFindSolutions`' `LogDriverCommand` of its problem (`find2_0_commons.cpp:287`).
fn problem_cmd(a: A) -> Option<()> {
    a.obj::<Handle>("handle")?;
    match a.obj::<Container>("problem")? {
        Container::Single(p) => problem_driver(p),
        Container::Fused(_) => Some(()),
    }
}

/// `miopenRunSolution`'s `Solution::LogDriverCommand` (`solution.cpp:103`, called at `find2_0_commons.cpp:411`):
/// a convolution's `LogCmdConvolution` with the solution's solver, an activation's problem command, nothing else.
fn solution_cmd(a: A) -> Option<()> {
    use miopenTensorArgumentId_t::*;
    a.obj::<Handle>("handle")?;
    let sol = a.obj::<Solution>("solution")?;
    let Container::Single(p) = &sol.problem else { return Some(()) };
    match &p.op {
        Operator::Conv(c) => {
            let (x, w) = (p.tensors.get(&miopenTensorConvolutionX)?, p.tensors.get(&miopenTensorConvolutionW)?);
            let y = p.tensors.get(&miopenTensorConvolutionY)?;
            conv_driver(x, w, c, y, p.dir, Some(sol.solver), false);
            Some(())
        }
        Operator::Activation(_) => problem_driver(p),
        _ => Some(()),
    }
}
