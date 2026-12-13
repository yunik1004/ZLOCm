//! MIOpen's numerics checks (`MIOPEN_CHECK_NUMERICS`, `check_numerics.cpp`): the inputs and outputs of the
//! operations that check them are scanned for zeros, NaNs and infinities (`checkNumericsImpl`), the bits of the
//! variable saying what follows: 0x01 logs every check (Info), 0x02 logs an abnormal one (Warning), 0x04 fails the
//! call with `miopenStatusInternalError`, 0x08 aborts, 0x10 adds the statistics. Convolutions that find an abnormal
//! tensor write their tensors to `MIOPEN_DUMP_TENSOR_PATH` (`convolutionocl.cpp:631`). The scan reads the
//! tensor's elements by its strides, on the host, and the statistics' minimum and maximum are the elements': MIOpen's
//! kernel reads the first `GetElementSize` elements of memory whatever the strides, and starts the minimum and
//! maximum from 0 (`check_numerics.cpp:48`, 76; ARCHITECTURE.md, MIOpen's deviations).

use crate::entry::R;
use crate::env;
use crate::handle::Handle;
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

const INFO: u64 = 0x01;
const WARN: u64 = 0x02;
const THROW: u64 = 0x04;
const ABORT: u64 = 0x08;
const STATS: u64 = 0x10;

fn mode() -> u64 {
    env::num("MIOPEN_CHECK_NUMERICS").unwrap_or(0)
}

/// `CheckNumericsEnabled()` (`check_numerics.cpp:38`): any bit set.
pub fn enabled() -> bool {
    mode() != 0
}

/// One element as float, by MIOpen's types (`GetKernelName`); `None` for the types MIOpen has no kernel for.
fn decode(t: u32) -> Option<fn(&[u8]) -> f32> {
    Some(match t {
        miopenFloat => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        miopenHalf => |b| crate::optensor::half_to_f32(u16::from_le_bytes([b[0], b[1]])),
        miopenBFloat16 => |b| f32::from_bits(u32::from(u16::from_le_bytes([b[0], b[1]])) << 16),
        miopenFloat8_fnuz => |b| fnuz(b[0], 3, 8),
        miopenBFloat8_fnuz => |b| fnuz(b[0], 2, 16),
        _ => return None,
    })
}

/// An 8-bit FNUZ float (`hip_f8`): sign, exponent of bias `bias`, `mant` mantissa bits; 0x80 is NaN, no infinities.
fn fnuz(b: u8, mant: u32, bias: i32) -> f32 {
    if b == 0x80 {
        return f32::NAN;
    }
    let sign = if b & 0x80 != 0 { -1.0 } else { 1.0 };
    let e = i32::from((b & 0x7f) >> mant);
    let m = f32::from(b & ((1 << mant) - 1) as u8);
    let scale = (1u32 << mant) as f32;
    sign * if e == 0 { m / scale * 2f32.powi(1 - bias) } else { (1.0 + m / scale) * 2f32.powi(e - bias) }
}

/// `checkNumericsInput` / `checkNumericsOutput` (`check_numerics.cpp:159-170`) of the tensor `t` at `p`: whether it
/// holds a NaN or an infinity. An output is read once the stream's work is done (`handle.Finish()`).
pub fn check(h: &Handle, t: &TensorDesc, p: u64, input: bool) -> R<bool> {
    let mode = mode();
    let Some(decode) = decode(t.dtype) else { return Ok(false) };
    let n = t.elements();
    let size = crate::tensor::type_size(t.dtype);
    // The tensor's elements by its strides, from the memory they span.
    let span = if n == 0 { 0 } else { t.lens.iter().zip(&t.strides).map(|(&l, &s)| (l - 1) * s).sum::<usize>() + 1 };
    let mut bytes = vec![0u8; span * size];
    if p != 0 && n > 0 {
        h.download(&mut bytes, p)?;
    }
    let mut at = vec![0usize];
    for (&l, &s) in t.lens.iter().zip(&t.strides) {
        at = at.iter().flat_map(|&o| (0..l).map(move |i| o + i * s)).collect();
    }
    let (mut zero, mut nan, mut inf) = (false, false, false);
    let (mut sum, mut abs_sum) = (0f32, 0f32);
    let (mut min, mut max) = if n == 0 { (0f32, 0f32) } else { (f32::INFINITY, f32::NEG_INFINITY) };
    for &o in at.iter().take(n) {
        let v = decode(&bytes[o * size..(o + 1) * size]);
        sum += v;
        abs_sum += v.abs();
        min = min.min(v);
        max = max.max(v);
        zero |= v.abs() <= 0.0;
        nan |= v.is_nan();
        inf |= v.is_infinite();
    }
    let abnormal = nan || inf;
    if mode & INFO != 0 || (mode & WARN != 0 && abnormal) {
        let level = if abnormal { env::level::WARNING } else { env::level::INFO };
        env::log_from(level, "checkNumericsImpl", || {
            let mut d = String::new();
            crate::log::tensor(&mut d, t);
            format!(
                "{} ptr={} zeros={} nans={} infs={}  {{{d}}}",
                if input { "INPUT " } else { "OUTPUT" },
                crate::log::address(p as usize),
                i32::from(zero),
                i32::from(nan),
                i32::from(inf)
            )
        });
        if mode & STATS != 0 {
            let g = crate::log::g;
            let n = n as f32;
            env::log_from(level, "checkNumericsImpl", || {
                format!(
                    "Stats: mean={} absmean={} min={} max={}",
                    g(f64::from(sum / n)),
                    g(f64::from(abs_sum / n)),
                    g(f64::from(min)),
                    g(f64::from(max))
                )
            });
        }
    }
    if abnormal {
        if mode & THROW != 0 {
            let what = if input { "INPUT" } else { "OUTPUT" };
            return Err(crate::errors::throw(
                miopenStatusInternalError,
                "check_numerics.cpp",
                if input { 139 } else { 144 },
                &format!("abnormal checkNumerics result detected on {what}"),
            ));
        }
        if mode & ABORT != 0 {
            std::process::abort();
        }
    }
    Ok(abnormal)
}

/// A convolution's checks (`ConvForwardCheckNumerics`, `ConvBwdCheckNumerics`, `ConvWrwCheckNumerics`,
/// `convolutionocl.cpp:670`, `1158`, `1365`): the inputs, `run`, the output; when any is abnormal and
/// `MIOPEN_DUMP_TENSOR_PATH` is set, each tensor to `<path>_<name>.bin`. `tensors` are the inputs then the output,
/// each with its dump name; `beta_input` checks the output as an input first.
pub fn conv(
    h: &mut Handle,
    tensors: [(&TensorDesc, u64, &str); 3],
    beta_input: bool,
    run: impl FnOnce(&mut Handle) -> R,
) -> R {
    if !enabled() {
        return run(h);
    }
    let mut flag = check(h, tensors[0].0, tensors[0].1, true)?;
    flag |= check(h, tensors[1].0, tensors[1].1, true)?;
    if beta_input {
        flag |= check(h, tensors[2].0, tensors[2].1, true)?;
    }
    run(h)?;
    flag |= check(h, tensors[2].0, tensors[2].1, false)?;
    if let Some(path) = env::string("MIOPEN_DUMP_TENSOR_PATH").filter(|p| flag && !p.is_empty()) {
        for (t, p, name) in tensors {
            dump(h, t, p, &format!("{path}_{name}.bin"));
        }
    }
    Ok(())
}

/// `DumpTensorToFileFromDevice` (`convolutionocl.cpp:631`): the tensor's `GetNumBytes` bytes to `file` (relative to
/// the current directory), errors logged.
fn dump(h: &Handle, t: &TensorDesc, p: u64, file: &str) {
    if p == 0 {
        env::log_from(env::level::ERROR, "DumpTensorToFileFromDevice", || {
            "Dereferencing nullptr when trying to dump tensor from gpu".into()
        });
        return;
    }
    let path = std::path::Path::new(file);
    let path = if path.parent().is_some_and(|d| !d.as_os_str().is_empty()) {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let quoted = format!("{:?}", path.display().to_string());
    if !path.parent().is_some_and(std::path::Path::is_dir) {
        env::log_from(env::level::ERROR, "DumpTensorToFileFromDevice", || {
            format!("Directory does not exists : {quoted}")
        });
        return;
    }
    let f = "DumpTensorToFileFromDevice";
    let mut bytes = vec![0u8; t.bytes()];
    env::log_from(env::level::INFO2, f, || "Start bringing tensor from device to host".into());
    let read = h.download(&mut bytes, p);
    env::log_from(env::level::INFO2, f, || "Done bringing tensor from device to host".into());
    if read.is_err() || std::fs::write(&path, &bytes).is_err() {
        env::log_from(env::level::ERROR, "DumpTensorToFileFromDevice", || format!("Cannot write to file : {quoted}"));
        return;
    }
    env::log_from(env::level::INFO, "DumpTensorToFileFromDevice", || format!("Dumping tensor to file : {quoted}"));
}

/// The checks of the operations other than convolutions (pooling, batch normalization, dropout): `inputs`, `run`,
/// then `outputs`; a null pointer is not checked.
pub fn around(
    h: &mut Handle,
    inputs: &[(&TensorDesc, u64)],
    outputs: &[(&TensorDesc, u64)],
    run: impl FnOnce(&mut Handle) -> R,
) -> R {
    if !enabled() {
        return run(h);
    }
    for &(t, p) in inputs.iter().filter(|i| i.1 != 0) {
        check(h, t, p, true)?;
    }
    run(h)?;
    for &(t, p) in outputs.iter().filter(|o| o.1 != 0) {
        check(h, t, p, false)?;
    }
    Ok(())
}
