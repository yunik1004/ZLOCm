//! MIOpen's logging of API calls (`MIOPEN_ENABLE_LOGGING`): `MIOPEN_LOG_FUNCTION` (`logger.hpp:287-307`) prints the
//! function's `__PRETTY_FUNCTION__` and `{`, one `\tname = value` line per argument (`LogParam`, `logger.hpp:234-269`)
//! and `}`, each line with MIOpen's prefix, to stderr. The entry points call `call` as `log-functions.txt` says
//! (`dnn_entry_points!`), with each argument as an `Arg`: a null pointer prints `nullptr`; a pointer to one of MIOpen's
//! objects prints the object as its `operator<<` does; a pointer to anything else prints what it points at (a scalar's
//! value, a pointer's address, the first element of an array: `LogObjImpl`), `void*` its address; scalars print as
//! `std::ostream` prints them (enumerations as integers, floating point as `%g`, `bool` as 0 or 1).

use crate::env;
use crate::object;
use std::ffi::c_void;
use std::fmt::Write as _;
use std::io::Write as _;
use zlocm_dnn_sys::*;

/// `IsLoggingDebugQuiet` (`logger.cpp:139`): the program quiets MIOpen (`debug::LoggingQuiet`) and
/// `MIOPEN_DEBUG_LOGGING_QUIETING_DISABLE` is not set.
pub fn quiet() -> bool {
    crate::cxx_api::debug_switch("_ZN6miopen5debug12LoggingQuietE")
        && !env::enabled("MIOPEN_DEBUG_LOGGING_QUIETING_DISABLE")
}

/// `IsLoggingFunctionCalls` (`logger.cpp:144`): `MIOPEN_ENABLE_LOGGING`, unless quieted.
pub fn calls() -> bool {
    env::enabled("MIOPEN_ENABLE_LOGGING") && !quiet()
}

/// `IsLoggingCmd` (`logger.cpp:199`): `MIOPEN_ENABLE_LOGGING_CMD`, unless quieted.
pub fn cmds() -> bool {
    env::enabled("MIOPEN_ENABLE_LOGGING_CMD") && !quiet()
}

/// Writes `line` to stderr in one write, as MIOpen's `std::cerr << ss.str()` does.
pub fn emit(line: &str) {
    let _ = std::io::stderr().write_all(line.as_bytes());
}

/// `MIOPEN_LOG(level, msg)` from the MIOpen function `func`.
pub fn at(level: u64, func: &str, msg: &str) {
    if env::logging(level) {
        emit(&format!("{}{} [{func}] {msg}\n", env::prefix(), env::level_name(level)));
    }
}

/// `MIOPEN_LOG_FUNCTION(args...)` of the function whose `__PRETTY_FUNCTION__` is `pretty`.
pub fn call(pretty: &str, args: &[(&str, &dyn Arg)]) {
    emit(&format!("{}{pretty}{{\n", env::prefix()));
    for (name, a) in args {
        let mut s = env::prefix();
        let _ = write!(s, "\t{name} = ");
        a.put(&mut s);
        s.push('\n');
        emit(&s);
    }
    emit(&format!("{}}}\n", env::prefix()));
}

/// An argument as `LogParam` prints it, and its value for the driver commands (`logcmd`).
pub trait Arg {
    /// Appends the value as `LogParam` prints it.
    fn put(&self, s: &mut String);
    /// A pointer's address.
    fn addr(&self) -> Option<usize> {
        None
    }
    /// An integer's (or enumeration's, or `bool`'s) value.
    fn int(&self) -> Option<i64> {
        None
    }
    /// A floating-point value.
    fn float(&self) -> Option<f64> {
        None
    }
}

macro_rules! int_args {
    ($($t:ty),*) => { $(
        impl Arg for $t {
            fn put(&self, s: &mut String) {
                let _ = write!(s, "{self}");
            }
            fn int(&self) -> Option<i64> {
                Some(*self as i64)
            }
        }
        impl Pointee for $t {
            fn put_at(p: *const Self, s: &mut String) {
                // SAFETY: a non-null pointer the caller passed to the API, read as MIOpen's `LogObjImpl` reads it.
                unsafe { p.read_unaligned() }.put(s)
            }
        }
    )* };
}

int_args!(i16, u16, i32, u32, i64, u64, isize, usize);

/// `char`, `signed char` and `unsigned char` print as the character (`operator<<(std::ostream&, char)`).
macro_rules! char_args {
    ($($t:ty),*) => { $(
        impl Arg for $t {
            fn put(&self, s: &mut String) {
                s.push(*self as u8 as char);
            }
            fn int(&self) -> Option<i64> {
                Some(*self as i64)
            }
        }
        impl Pointee for $t {
            fn put_at(p: *const Self, s: &mut String) {
                // SAFETY: as for the integers.
                unsafe { p.read() }.put(s)
            }
        }
    )* };
}

char_args!(i8, u8);

impl Arg for bool {
    fn put(&self, s: &mut String) {
        s.push(if *self { '1' } else { '0' });
    }
    fn int(&self) -> Option<i64> {
        Some(i64::from(*self))
    }
}

impl Pointee for bool {
    fn put_at(p: *const Self, s: &mut String) {
        // SAFETY: as for the integers; any nonzero byte reads as true.
        let b = unsafe { p.cast::<u8>().read() } != 0;
        b.put(s)
    }
}

impl Arg for f32 {
    fn put(&self, s: &mut String) {
        s.push_str(&g(f64::from(*self)));
    }
    fn float(&self) -> Option<f64> {
        Some(f64::from(*self))
    }
}

impl Arg for f64 {
    fn put(&self, s: &mut String) {
        s.push_str(&g(*self));
    }
    fn float(&self) -> Option<f64> {
        Some(*self)
    }
}

impl Pointee for f32 {
    fn put_at(p: *const Self, s: &mut String) {
        // SAFETY: as for the integers.
        unsafe { p.read_unaligned() }.put(s)
    }
}

impl Pointee for f64 {
    fn put_at(p: *const Self, s: &mut String) {
        // SAFETY: as for the integers.
        unsafe { p.read_unaligned() }.put(s)
    }
}

/// `std::ostream`'s default formatting of a floating-point value (`%g`: 6 significant digits, trailing zeros
/// dropped, an exponent below -4 or from 6 in scientific notation with at least two exponent digits).
pub fn g(v: f64) -> String {
    if v.is_nan() {
        return if v.is_sign_negative() { "-nan" } else { "nan" }.into();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf" } else { "inf" }.into();
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let sci = format!("{v:.5e}");
    let (mant, exp) = sci.split_once('e').expect("exponent");
    let exp: i32 = exp.parse().expect("exponent");
    let trim = |s: &str| -> String {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() }
    };
    if !(-4..6).contains(&exp) {
        format!("{}e{}{:02}", trim(mant), if exp < 0 { '-' } else { '+' }, exp.abs())
    } else {
        trim(&format!("{v:.*}", (5 - exp) as usize))
    }
}

/// A type an argument points at, as `LogObjImpl` prints the object a non-null pointer to it addresses.
pub trait Pointee {
    fn put_at(p: *const Self, s: &mut String);
}

impl<T: Pointee> Arg for *const T {
    fn put(&self, s: &mut String) {
        if self.is_null() { s.push_str("nullptr") } else { T::put_at(*self, s) }
    }
    fn addr(&self) -> Option<usize> {
        Some(*self as usize)
    }
}

impl<T: Pointee> Arg for *mut T {
    fn put(&self, s: &mut String) {
        self.cast_const().put(s)
    }
    fn addr(&self) -> Option<usize> {
        Some(*self as usize)
    }
}

/// A pointer as `std::ostream` prints it: hexadecimal with `0x`, `0` when null.
pub fn address(p: usize) -> String {
    if p == 0 { "0".into() } else { format!("{p:#x}") }
}

impl Pointee for c_void {
    fn put_at(p: *const Self, s: &mut String) {
        s.push_str(&address(p as usize));
    }
}

impl<T> Pointee for *mut T {
    fn put_at(p: *const Self, s: &mut String) {
        // SAFETY: as for the integers.
        s.push_str(&address(unsafe { p.read_unaligned() } as usize));
    }
}

impl<T> Pointee for *const T {
    fn put_at(p: *const Self, s: &mut String) {
        // SAFETY: as for the integers.
        s.push_str(&address(unsafe { p.read_unaligned() } as usize));
    }
}

impl<T> Pointee for Option<T> {
    fn put_at(p: *const Self, s: &mut String) {
        // SAFETY: a function pointer, as for the pointers.
        s.push_str(&address(unsafe { p.cast::<usize>().read_unaligned() }));
    }
}

/// `pointer[length]`: an array MIOpen copies into a vector (`logger::CArray`, or a `std::vector` of the
/// arguments), printed as `{ a b }`: empty for a null pointer or a length below 1.
pub struct Array<T>(pub *const T, pub i64);

impl<T: Pointee> Arg for Array<T> {
    fn put(&self, s: &mut String) {
        s.push_str("{ ");
        if !self.0.is_null() {
            for i in 0..self.1.max(0) as usize {
                T::put_at(self.0.wrapping_add(i), s);
                s.push(' ');
            }
        }
        s.push('}');
    }
    fn addr(&self) -> Option<usize> {
        Some(self.0 as usize)
    }
}

/// An opaque MIOpen object (`miopenXxxDescriptor`) printed as its C++ object's `operator<<`: `Kind` is zlocm's
/// object, `put` prints it; a pointer that is not such an object prints nothing.
macro_rules! objects {
    ($($c:ty => $k:ty, |$o:ident, $s:ident, $p:ident| $put:expr;)*) => { $(
        impl Pointee for $c {
            fn put_at(p: *const Self, s: &mut String) {
                if let Ok($o) = object::get::<$k, _>(p.cast_mut()) {
                    let ($s, $p) = (s, p);
                    let _ = $p;
                    $put
                }
            }
        }
    )* };
}

/// `LogRange(os, r, ", ")`.
fn range<T: std::fmt::Display>(s: &mut String, r: &[T]) {
    let v: Vec<String> = r.iter().map(ToString::to_string).collect();
    s.push_str(&v.join(", "));
}

/// `MIOPEN_LOG_ENUM`: the name of `x` among `names` (by value), else `Unknown: x`.
fn log_enum(s: &mut String, x: u32, names: &[(u32, &str)]) {
    match names.iter().find(|(v, _)| *v == x) {
        Some((_, n)) => s.push_str(n),
        None => {
            let _ = write!(s, "Unknown: {x}");
        }
    }
}

/// `TensorDescriptor`'s `operator<<` (`tensor.cpp:921`).
pub fn tensor(s: &mut String, t: &crate::tensor::TensorDesc) {
    s.push('{');
    range(s, &t.lens);
    s.push_str("}, {");
    range(s, &t.strides);
    s.push_str("}, ");
    if t.is_packed() {
        s.push_str("packed, ");
    }
    if let Some(ct) = t.cast {
        s.push_str("cast_type: ");
        s.push_str(match ct {
            miopenDataType_t::miopenFloat8_fnuz => "miopenFloat8_fnuz",
            miopenDataType_t::miopenBFloat8_fnuz => "miopenBFloat8_fnuz",
            _ => "Other",
        });
    }
}

/// `ConvolutionDescriptor`'s `operator<<` (`convolution.cpp:471`).
pub fn conv(s: &mut String, c: &crate::conv::desc::ConvDesc) {
    use miopenConvolutionMode_t::*;
    let _ = write!(s, "conv{}d, ", c.pads.len());
    log_enum(s, c.mode, &[(miopenConvolution, "miopenConvolution"), (miopenTranspose, "miopenTranspose")]);
    s.push_str(", ");
    log_enum(s, c.padding_mode, &[(0, "miopenPaddingDefault"), (1, "miopenPaddingSame"), (2, "miopenPaddingValid")]);
    s.push_str(", {");
    range(s, &c.pads);
    s.push_str("}, {");
    range(s, &c.strides);
    s.push_str("}, {");
    range(s, &c.dilations);
    s.push_str("}, ");
    if c.groups > 1 {
        let _ = write!(s, "{}, ", c.groups);
    }
    if c.mode == miopenTranspose {
        s.push('{');
        range(s, &c.trans_pads);
        s.push_str("}, ");
    }
}

const ACTIVATION_MODES: &[(u32, &str)] = &[
    (0, "miopenActivationPASTHRU"),
    (1, "miopenActivationLOGISTIC"),
    (2, "miopenActivationTANH"),
    (3, "miopenActivationRELU"),
    (4, "miopenActivationSOFTRELU"),
    (5, "miopenActivationABS"),
    (6, "miopenActivationPOWER"),
    (7, "miopenActivationCLIPPEDRELU"),
    (8, "miopenActivationLEAKYRELU"),
    (9, "miopenActivationELU"),
    (10, "miopenActivationCLAMP"),
];

const FUSION_OPS: &[(u32, &str)] = &[
    (0, "miopenFusionOpConvForward"),
    (1, "miopenFusionOpActivForward"),
    (2, "miopenFusionOpBatchNormInference"),
    (3, "miopenFusionOpBiasForward"),
    (4, "miopenFusionOpBatchNormFwdTrain"),
    (5, "miopenFusionOpBatchNormBwdTrain"),
    (6, "miopenFusionOpActivBackward"),
];

/// `miopenFusionOp_t` of an operator (`FusionOpDescriptor::kind`); the residual add of
/// `miopenConvolutionBiasActivationForward` has none a program can see.
pub fn fusion_kind(op: &crate::fusion::FusionOp) -> u32 {
    use crate::fusion::FusionOp::*;
    match op {
        ConvForward { .. } => 0,
        ActivForward { .. } => 1,
        BnInference { .. } => 2,
        BiasForward { .. } => 3,
        BnForward { .. } => 4,
        BnBackward { .. } => 5,
        ActivBackward { .. } => 6,
        ScaleAdd { .. } => 7,
    }
}

/// `miopenSeqTensorDescriptor`'s `ToString` (`seq_tensor.cpp:462`) of zlocm's descriptor, with the dimension
/// order, padding and sequence lengths MIOpen's `makeSeqTensorDescriptor` (`rnn.cpp:1103`) gives.
fn seq_tensor(s: &mut String, t: &crate::seqtensor::SeqTensorDesc) {
    use miopenRNNBaseLayout_t::*;
    s.push('{');
    let order = match t.layout {
        miopenRNNDataBatchMajorPadded => Some(("0, 1, 2", true)),
        miopenRNNDataSeqMajorNotPadded => Some(("1, 0, 2", false)),
        miopenRNNDataSeqMajorPadded => Some(("1, 0, 2", true)),
        _ => None,
    };
    if let Some((order, padded)) = order {
        let _ = write!(s, "lens{{{}, {}, {} }}, layout{{{order} }}", t.batch, t.max_seq, t.vector);
        if padded {
            s.push_str(", padded_seq_layout");
        }
        s.push_str(", padding{0, 0, 0 }");
        if !t.seq_lens.is_empty() {
            s.push_str(", sequence_len[");
            range(s, &t.seq_lens);
            s.push_str(" ]");
        }
        let all_max = t.seq_lens.iter().all(|&l| l as usize == t.max_seq);
        if all_max || !padded {
            s.push_str(", packed");
        }
    }
    s.push('}');
}

objects! {
    miopenTensorDescriptor => crate::tensor::TensorDesc, |o, s, _p| tensor(s, o);
    miopenConvolutionDescriptor => crate::conv::desc::ConvDesc, |o, s, _p| conv(s, o);
    miopenHandle => crate::handle::Handle, |o, s, _p| {
        let _ = write!(s, "stream: {}, device_id: {}", address(o.stream as usize), o.logged_device());
    };
    miopenActivationDescriptor => crate::activation::Activation, |o, s, _p| {
        log_enum(s, o.mode, ACTIVATION_MODES);
        s.push_str(", ");
        range(s, &[g(o.alpha), g(o.beta), g(o.gamma)]);
        s.push_str(", ");
    };
    miopenLRNDescriptor => crate::lrn::Lrn, |o, s, _p| {
        log_enum(s, o.mode, &[(0, "miopenLRNWithinChannel"), (1, "miopenLRNCrossChannel")]);
        let _ = write!(s, ", {}, ", o.n);
        range(s, &[g(o.alpha), g(o.beta), g(o.k)]);
        s.push_str(", ");
    };
    miopenPoolingDescriptor => crate::pooling::Pooling, |o, s, _p| {
        log_enum(s, o.mode, &[(0, "miopenPoolingMax"), (1, "miopenPoolingAverage")]);
        s.push_str(", ");
        range(s, &o.window);
        s.push_str(", ");
        range(s, &o.pads);
        s.push_str(", ");
        range(s, &o.strides);
        s.push_str(", ");
    };
    // `DropoutDescriptor::dataType_` is always `miopenFloat` (`dropout.cpp:42`).
    miopenDropoutDescriptor => crate::dropout::Dropout, |_o, s, _p| s.push_str("1, ");
    miopenCTCLossDescriptor => crate::ctc::Ctc, |o, s, _p| {
        let _ = write!(s, "{}, ", o.dtype);
    };
    // hsize, layers, hidden tensors per layer, workspace scale (`rnn.cpp:282-366`), modes, the dropout descriptor.
    miopenRNNDescriptor => crate::rnn::RnnDesc, |o, s, _p| {
        let scale = match o.gates {
            4 => 6,
            3 => 4,
            _ => 1,
        };
        let _ = write!(
            s,
            "{}, {}, {}, {scale}, {}, {}, {}, {}, {}, {}, ",
            o.hsize,
            o.layers,
            o.gates,
            o.mode,
            o.dir,
            o.algo,
            o.input_mode,
            o.bias,
            address(o.dropout as usize)
        );
    };
    miopenReduceTensorDescriptor => crate::reduce::Reduce, |o, s, _p| {
        let _ = write!(
            s,
            "ReduceTensor Descriptor : \nReduction Operation Type : {}\nReduction CompType : {}\n\
             NanPropagation Option : {}\nIndices Option : {}\n",
            o.op, o.comp, o.nan, o.indices
        );
    };
    miopenSeqTensorDescriptor => crate::seqtensor::SeqTensorDesc, |o, s, _p| seq_tensor(s, o);
    miopenMhaDescriptor => crate::mha::MhaDesc, |o, s, _p| {
        let _ = write!(s, "mha,scale{},", g(f64::from(o.scale)));
    };
    miopenSoftmaxDescriptor => crate::softmax::Softmax, |o, s, _p| {
        let _ = write!(
            s,
            "softmax,alpha{},beta{},algorithm{},mode{},",
            g(f64::from(o.alpha)),
            g(f64::from(o.beta)),
            o.algorithm,
            o.mode
        );
    };
    miopenFusionPlanDescriptor => crate::fusion::Plan, |_o, _s, _p| {};
    miopenOperatorArgs => crate::fusion::OperatorArgs, |_o, _s, _p| {};
    miopenFusionOpDescriptor => crate::fusion::OpDesc, |o, s, _p| log_enum(s, fusion_kind(&o.op), FUSION_OPS);
    // `Problem`'s, `Solution`'s `operator<<` print the object's address.
    miopenProblem => crate::find::Container, |_o, s, p| s.push_str(&address(p as usize));
    miopenSolution => crate::find::Solution, |_o, s, p| s.push_str(&address(p as usize));
    miopenFindOptions => crate::find::FindOptions, |o, s, _p| {
        let order = match o.order {
            miopenFindResultsOrder_t::miopenFindResultsOrderByTime => "by time",
            miopenFindResultsOrder_t::miopenFindResultsOrderByWorkspaceSize => "by workspace size",
            _ => "",
        };
        let _ = write!(
            s,
            "options(exhaustive search: {}, results order: {order}, workspace limit: {})",
            if o.tuning { " true" } else { "false" },
            o.workspace_limit
        );
    };
}

impl Pointee for miopenBackendDescriptor {
    fn put_at(p: *const Self, s: &mut String) {
        s.push_str(&address(p as usize));
    }
}

/// `miopenConvAlgoPerf_t`'s `operator<<` prints nothing (`convolution_api.cpp:48`).
impl Pointee for miopenConvAlgoPerf_t {
    fn put_at(_: *const Self, _: &mut String) {}
}

/// `miopenConvSolution_t`'s `operator<<` (`fusion.cpp:913`), the solver's name as `solver::Id::ToString`.
impl Pointee for miopenConvSolution_t {
    fn put_at(p: *const Self, s: &mut String) {
        // SAFETY: as for the integers.
        let c = unsafe { p.read_unaligned() };
        let name = crate::solvers::by_id(c.solution_id)
            .map_or_else(|| format!("INVALID_SOLVER_ID_{}", c.solution_id), |e| e.name.to_string());
        let _ = write!(
            s,
            "id: {}, algo: {}, time: {}, ws: {}, name: {name}",
            c.solution_id,
            c.algorithm,
            g(f64::from(c.time)),
            c.workspace_size
        );
    }
}

/// `miopenTensorArgument_t`'s `operator<<` (`find2_0_commons.cpp:309`).
impl Pointee for miopenTensorArgument_t {
    fn put_at(p: *const Self, s: &mut String) {
        use miopenTensorArgumentId_t::*;
        // SAFETY: as for the integers.
        let t = unsafe { p.read_unaligned() };
        s.push_str(match t.id {
            miopenTensorConvolutionW => "ConvW",
            miopenTensorConvolutionX => "ConvX",
            miopenTensorConvolutionY => "ConvY",
            miopenTensorActivationX => "ActivX",
            miopenTensorActivationDX => "ActivDX",
            miopenTensorActivationY => "ActivY",
            miopenTensorActivationDY => "ActivDY",
            miopenTensorBias => "Bias",
            miopenTensorBiasX => "BiasX",
            miopenTensorBiasY => "BiasY",
            miopenTensorMhaK => "MhaK",
            miopenTensorMhaQ => "MhaQ",
            miopenTensorMhaV => "MhaV",
            miopenTensorMhaDescaleK => "MhaDescaleK",
            miopenTensorMhaDescaleQ => "DescaleQ",
            miopenTensorMhaDescaleV => "DescaleV",
            miopenTensorMhaDescaleS => "MhaDescaleS",
            miopenTensorMhaScaleS => "MhaScaleS",
            miopenTensorMhaScaleO => "MhaScaleO",
            miopenTensorMhaDropoutProbability => "MhaDropoutProbability",
            miopenTensorMhaDropoutSeed => "MhaDropoutSeed",
            miopenTensorMhaDropoutOffset => "MhaDropoutOffset",
            miopenTensorMhaO => "MhaO",
            miopenTensorMhaAmaxO => "MhaAmaxO",
            miopenTensorMhaAmaxS => "MhaAmaxS",
            miopenTensorMhaM => "MhaM",
            miopenTensorMhaZInv => "MhaZInv",
            miopenTensorMhaDO => "miopenTensorMhaDO",
            miopenTensorMhaDescaleO => "miopenTensorMhaDescaleO",
            miopenTensorMhaDescaleDO => "miopenTensorMhaDescaleDO",
            miopenTensorMhaDescaleDS => "miopenTensorMhaDescaleDS",
            miopenTensorMhaScaleDS => "miopenTensorMhaScaleDS",
            miopenTensorMhaScaleDQ => "miopenTensorMhaScaleDQ",
            miopenTensorMhaScaleDK => "miopenTensorMhaScaleDK",
            miopenTensorMhaScaleDV => "miopenTensorMhaScaleDV",
            miopenTensorMhaDQ => "miopenTensorMhaDQ",
            miopenTensorMhaDK => "miopenTensorMhaDK",
            miopenTensorMhaDV => "miopenTensorMhaDV",
            miopenTensorMhaAmaxDQ => "miopenTensorMhaAmaxDQ",
            miopenTensorMhaAmaxDK => "miopenTensorMhaAmaxDK",
            miopenTensorMhaAmaxDV => "miopenTensorMhaAmaxDV",
            miopenTensorMhaAmaxDS => "miopenTensorMhaAmaxDS",
            miopenTensorMhaBias => "miopenTensorMhaBias",
            miopenTensorMhaMask => "miopenTensorMhaMask",
            miopenTensorSoftmaxX => "SoftmaxX",
            miopenTensorSoftmaxY => "SoftmaxY",
            miopenTensorSoftmaxDX => "SoftmaxDX",
            miopenTensorSoftmaxDY => "SoftmaxDY",
            miopenTensorArgumentIsScalar => "ScalarArgument",
            miopenTensorBatchnormX => "miopenTensorBatchnormX",
            miopenTensorBatchnormY => "miopenTensorBatchnormY",
            miopenTensorBatchnormRunningMean => "miopenTensorBatchnormRunningMean",
            miopenTensorBatchnormRunningVariance => "miopenTensorBatchnormRunningVariance",
            miopenTensorBatchnormSavedMean => "miopenTensorBatchnormSavedMean",
            miopenTensorBatchnormSavedVariance => "miopenTensorBatchnormSavedVariance",
            miopenTensorBatchnormScale => "miopenTensorBatchnormScale",
            miopenTensorBatchnormScaleDiff => "miopenTensorBatchnormScaleDiff",
            miopenTensorBatchnormEstimatedMean => "miopenTensorBatchnormEstimatedMean",
            miopenTensorBatchnormEstimatedVariance => "miopenTensorBatchnormEstimatedVariance",
            miopenTensorBatchnormBias => "miopenTensorBatchnormBias",
            miopenTensorBatchnormBiasDiff => "miopenTensorBatchnormBiasDiff",
            miopenTensorBatchnormDX => "miopenTensorBatchnormDX",
            miopenTensorBatchnormDY => "miopenTensorBatchnormDY",
            miopenScalarBatchnormEpsilon => "miopenScalarBatchnormEpsilon",
            miopenScalarBatchnormExpAvgFactor => "miopenScalarBatchnormExpAvgFactor",
            miopenTensorArgumentIdInvalid => "Invalid",
            _ => "",
        });
        s.push_str(": ");
        if t.descriptor.is_null() {
            s.push_str("NULL");
        } else {
            // SAFETY: the program's descriptor pointer, read as MIOpen's `deref` reads it.
            s.push_str(&address(unsafe { t.descriptor.read_unaligned() } as usize));
        }
        let _ = write!(s, " -> {},", address(t.buffer as usize));
    }
}
