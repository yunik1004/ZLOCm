//! Execution plans as bytes (`MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION`), in MIOpen 7.2.4's format both ways:
//! the MessagePack of `nlohmann::json` (`ExecutionPlan::getJsonRepresentation`,
//! `projects/miopen/src/graphapi/execution_plan.cpp:32-39`) of an object of `header` (`magic_number`
//! 0xA4C9C1597ED9E1AC, `version` 1), `engine_cfg` (the engine: `executor`, `global_index`, `sm_count`,
//! `engine.cpp:154-163`) and `intermediate_ids` (`execution_plan.hpp:113-150`), members in key order as nlohmann's
//! `std::map` keeps them. The executor is one of MIOpen's two: `GraphExecutorFind20` (`name`, `solution` as the
//! base64 of `miopenSaveSolution`'s bytes, `id_to_argument_map` as `[id, argument]` pairs, `engine.cpp:47-73`) or
//! `ConvBiasResAddActivForwardExecutor` (its tensors as `TensorDescriptor` JSON with `id` and `is_virtual`, its
//! `Convolution`, group count and alphas, `conv_bias_res_add_activ_forward_executor.cpp:116-131`). A plan read is
//! written back as MIOpen writes the plan it read: each member as its type holds it.

use super::graph::{Conv, Tensor};
use crate::entry::R;
use crate::find::{self, Solution};
use crate::miopen_ser::{PLAN_MAGIC, PLAN_VERSION};
use crate::msgpack::{MALFORMED, Reader, Value};
use std::collections::BTreeMap;
use std::rc::Rc;
use zlocm_dnn_sys::miopenConvolutionMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

/// `base64Encode` (`projects/miopen/src/base64.cpp`): the standard alphabet, padded with `=`.
pub fn base64_encode(b: &[u8]) -> String {
    const CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let v =
            (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                s.push(CHARS[(v >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// `GraphExecutorFind20::getJson`: the solution and each graph tensor id's argument; a solution that does not save
/// (one MIOpen loaded with kernels) is `miopenStatusUnknownError`, its "Solution failed to be serialized".
pub fn find20_json(s: &Solution, args: &BTreeMap<i64, u32>) -> R<Value> {
    let pairs = args.iter().map(|(&id, &a)| Value::Array(vec![Value::Int(id.into()), Value::Int(a.into())])).collect();
    let bytes = find::save(s).map_err(|_| miopenStatusUnknownError)?;
    Ok(Value::map(vec![
        ("name", Value::str("GraphExecutorFind20")),
        ("solution", Value::Str(base64_encode(&bytes))),
        ("id_to_argument_map", Value::Array(pairs)),
    ]))
}

/// The operands of `ConvBiasResAddActivForwardExecutor`.
pub struct ConvExecutor {
    pub x: Rc<Tensor>,
    pub w: Rc<Tensor>,
    pub conv: Rc<Conv>,
    pub groups: i32,
    pub z: Rc<Tensor>,
    pub bias: Rc<Tensor>,
    pub y: Rc<Tensor>,
    pub alpha1: f32,
    pub alpha2: f32,
    pub activation_alpha: f32,
}

fn ints<T: Copy + Into<i128>>(v: &[T]) -> Value {
    Value::Array(v.iter().map(|&x| Value::Int(x.into())).collect())
}

/// A graph tensor's JSON (`graphapi::Tensor`'s `to_json`, `graphapi/tensor.cpp:307-312`, over
/// `TensorDescriptor`'s, `tensor.cpp:946-954`): packed when its elements fill its span.
fn tensor_json(t: &Tensor) -> Value {
    let packed = t.elements() == t.space();
    Value::map(vec![
        ("lengths", ints(&t.dims)),
        ("strides", ints(&t.strides)),
        ("packed", Value::Bool(packed)),
        ("type", Value::Int(t.dtype.into())),
        ("id", Value::Int(t.id.into())),
        ("is_virtual", Value::Bool(t.virt)),
    ])
}

/// `Convolution`'s computation type names (`graphapi/convolution.cpp:1029-1039`).
const COMP_TYPES: [(u32, &str); 9] = [
    (miopenHalf, "miopenHalf"),
    (miopenFloat, "miopenFloat"),
    (miopenInt32, "miopenInt32"),
    (miopenInt8, "miopenInt8"),
    (miopenBFloat16, "miopenBFloat16"),
    (miopenDouble, "miopenDouble"),
    (miopenFloat8_fnuz, "miopenFloat8"),
    (miopenBFloat8_fnuz, "miopenBFloat8"),
    (miopenInt64, "miopenInt64"),
];

/// `Convolution`'s mode names (`graphapi/convolution.cpp:1041-1046`).
const MODES: [(u32, &str); 4] = [
    (miopenConvolution, "miopenConvolution"),
    (miopenTranspose, "miopenTranspose"),
    (miopenGroupConv, "miopenGroupConv"),
    (miopenDepthwise, "miopenDepthwise"),
];

/// A graph convolution's JSON (`graphapi/convolution.cpp:1027-1060`); a computation type or mode without a name is
/// MIOpen's map `at` failing.
fn conv_json(c: &Conv) -> R<Value> {
    let name = |table: &[(u32, &'static str)], v: u32| table.iter().find(|e| e.0 == v).map(|e| e.1).ok_or(MALFORMED);
    Ok(Value::map(vec![
        ("spatial_dims", Value::Int(c.spatial.into())),
        ("dilations", ints(&c.dilations)),
        ("filter_dtrides", ints(&c.strides)),
        ("pre_paddings", ints(&c.pre)),
        ("post_paddings", ints(&c.post)),
        ("comp_type", Value::str(name(&COMP_TYPES, c.comp)?)),
        ("mode", Value::str(name(&MODES, c.mode)?)),
    ]))
}

/// `ConvBiasResAddActivForwardExecutor::getJson`.
pub fn conv_executor_json(e: &ConvExecutor) -> R<Value> {
    Ok(Value::map(vec![
        ("name", Value::str("ConvBiasResAddActivForwardExecutor")),
        ("x_tensor", tensor_json(&e.x)),
        ("w_tensor", tensor_json(&e.w)),
        ("convolution", conv_json(&e.conv)?),
        ("group_count", Value::Int(e.groups.into())),
        ("z_tensor", tensor_json(&e.z)),
        ("bias_tensor", tensor_json(&e.bias)),
        ("y_tensor", tensor_json(&e.y)),
        ("alpha1", Value::Float(e.alpha1.into())),
        ("alpha2", Value::Float(e.alpha2.into())),
        ("activation_alpha", Value::Float(e.activation_alpha.into())),
    ]))
}

/// The bytes of a plan whose engine has the executor JSON `executor`, the global index `index` and the SM count
/// `sm`, with the intermediate ids `intermediates`.
pub fn encode(executor: &Value, index: i64, sm: i32, intermediates: &[i64]) -> Vec<u8> {
    let engine = Value::map(vec![
        ("executor", executor.clone()),
        ("global_index", Value::Int(index.into())),
        ("sm_count", Value::Int(sm.into())),
    ]);
    let header =
        Value::map(vec![("magic_number", Value::Int(PLAN_MAGIC.into())), ("version", Value::Int(PLAN_VERSION.into()))]);
    let plan = Value::map(vec![("header", header), ("engine_cfg", engine), ("intermediate_ids", ints(intermediates))]);
    let mut out = Vec::new();
    plan.write_json(&mut out);
    out
}

/// A plan read from bytes: its engine's executor JSON as read, the JSON MIOpen would write for it again (an error for
/// a find 2.0 solution that does not save again), global index and SM count, and the intermediate ids.
pub struct Read {
    pub executor: Value,
    pub repr: R<Value>,
    pub index: i64,
    pub sm: i32,
    pub intermediates: Vec<i64>,
}

/// The plan of the bytes `b` (one MessagePack value, then nothing or the terminating zero `Get` writes). Statuses as
/// MIOpen's: `miopenStatusUnknownError` for what is not MessagePack or lacks a member or has one of another type
/// (nlohmann's exceptions), `miopenStatusInvalidValue` without a header or with another magic number,
/// `miopenStatusVersionMismatch` for another version, `miopenStatusInternalError` for a find 2.0 solution that does
/// not load.
pub fn decode(b: &[u8]) -> R<Read> {
    let mut r = Reader { b, at: 0 };
    let v = r.value(0)?;
    if !matches!(&b[r.at..], [] | [0]) {
        return Err(MALFORMED);
    }
    let header = v.member("header").ok_or(miopenStatusInvalidValue)?;
    let (magic, version) = (header.at("magic_number")?.as_::<u64>()?, header.at("version")?.as_::<u64>()?);
    if magic != PLAN_MAGIC {
        return Err(miopenStatusInvalidValue);
    }
    if version != PLAN_VERSION {
        return Err(miopenStatusVersionMismatch);
    }
    let cfg = v.at("engine_cfg")?;
    let executor = cfg.at("executor")?.clone();
    let repr = canonical(&executor)?;
    let index = cfg.at("global_index")?.as_()?;
    let sm = cfg.at("sm_count")?.as_()?;
    let intermediates = v.at("intermediate_ids")?.array()?.iter().map(Value::as_::<i64>).collect::<R<_>>()?;
    Ok(Read { executor, repr, index, sm, intermediates })
}

/// The executor JSON MIOpen writes for the one it reads from `e` (`Engine`'s `from_json`, `engine.cpp:165-185`, then
/// `getJson`); the inner result is what writing gives, the outer what reading does.
fn canonical(e: &Value) -> R<R<Value>> {
    match e.at("name")?.string()? {
        "GraphExecutorFind20" => {
            let solution = crate::miopen_ser::base64(e.at("solution")?.string()?)
                .and_then(|b| find::load(&b).ok())
                .ok_or(miopenStatusInternalError)?;
            let mut args = BTreeMap::new();
            for pair in e.at("id_to_argument_map")?.array()? {
                let [id, arg] = pair.array()? else { return Err(MALFORMED) };
                args.insert(id.as_()?, arg.as_()?);
            }
            Ok(find20_json(&solution, &args))
        }
        "ConvBiasResAddActivForwardExecutor" => {
            let tensor = |name: &str| -> R<Value> {
                let t = e.at(name)?;
                let f = |k: &str| -> R<Value> {
                    let v: Vec<u64> = t.at(k)?.array()?.iter().map(Value::as_).collect::<R<_>>()?;
                    Ok(Value::Array(v.into_iter().map(|x| Value::Int(x.into())).collect()))
                };
                Ok(Value::map(vec![
                    ("lengths", f("lengths")?),
                    ("strides", f("strides")?),
                    ("packed", Value::Bool(t.at("packed")?.boolean()?)),
                    ("type", Value::Int(t.at("type")?.as_::<i32>()?.into())),
                    ("id", Value::Int(t.at("id")?.as_::<i64>()?.into())),
                    ("is_virtual", Value::Bool(t.at("is_virtual")?.boolean()?)),
                ]))
            };
            let c = e.at("convolution")?;
            let i64s = |k: &str| -> R<Value> {
                let v: Vec<i64> = c.at(k)?.array()?.iter().map(Value::as_).collect::<R<_>>()?;
                Ok(ints(&v))
            };
            let named = |k: &str, table: &[(u32, &str)]| -> R<Value> {
                let s = c.at(k)?.string()?;
                table.iter().find(|e| e.1 == s).map(|_| Value::str(s)).ok_or(MALFORMED)
            };
            let conv = Value::map(vec![
                ("spatial_dims", Value::Int(c.at("spatial_dims")?.as_::<i64>()?.into())),
                ("dilations", i64s("dilations")?),
                ("filter_dtrides", i64s("filter_dtrides")?),
                ("pre_paddings", i64s("pre_paddings")?),
                ("post_paddings", i64s("post_paddings")?),
                ("comp_type", named("comp_type", &COMP_TYPES)?),
                ("mode", named("mode", &MODES)?),
            ]);
            let f32_of = |k: &str| -> R<Value> { Ok(Value::Float(f64::from(e.at(k)?.float()? as f32))) };
            Ok(Ok(Value::map(vec![
                ("name", Value::str("ConvBiasResAddActivForwardExecutor")),
                ("x_tensor", tensor("x_tensor")?),
                ("w_tensor", tensor("w_tensor")?),
                ("convolution", conv),
                ("group_count", Value::Int(e.at("group_count")?.as_::<i32>()?.into())),
                ("z_tensor", tensor("z_tensor")?),
                ("bias_tensor", tensor("bias_tensor")?),
                ("y_tensor", tensor("y_tensor")?),
                ("alpha1", f32_of("alpha1")?),
                ("alpha2", f32_of("alpha2")?),
                ("activation_alpha", f32_of("activation_alpha")?),
            ])))
        }
        // `name2Maker.at`: std::out_of_range.
        _ => Err(MALFORMED),
    }
}
