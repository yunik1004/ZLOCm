//! rocBLAS's logging layers (`ROCBLAS_LAYER`, a bit mask read once): trace (1: a line per call, its name and
//! arguments, enumerations as rocBLAS's letters and host scalars by value), bench (2: a `rocblas-bench` command line
//! per call, the arguments as `--name value`), profile (4: at exit, or at `rocblas_shutdown`, each distinct call
//! without its pointers and how many times it was made, as YAML) and internal (8: notes on what zlocm does in
//! rocBLAS's place, to the trace's file). Each goes to the file its variable names (`ROCBLAS_LOG_TRACE_PATH`,
//! `ROCBLAS_LOG_BENCH_PATH`, `ROCBLAS_LOG_PROFILE_PATH`), else `ROCBLAS_LOG_PATH`'s, else standard error.

use crate::entry::{Scalar, Value};
use crate::handle::Handle;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

const TRACE: u32 = 1;
const BENCH: u32 = 2;
const PROFILE: u32 = 4;
const INTERNAL: u32 = 8;

type Sink = Mutex<Box<dyn Write + Send>>;

struct Logs {
    mode: u32,
    trace: Option<Sink>,
    bench: Option<Sink>,
    profile: Option<Sink>,
    counts: Mutex<BTreeMap<String, u64>>,
}

fn open(var: &str) -> Sink {
    let path = std::env::var(var).ok().or_else(|| std::env::var("ROCBLAS_LOG_PATH").ok());
    let file = path.and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok());
    Mutex::new(match file {
        Some(f) => Box::new(f),
        None => Box::new(std::io::stderr()),
    })
}

unsafe extern "C" {
    fn atexit(f: extern "C" fn()) -> std::ffi::c_int;
}

extern "C" fn at_exit() {
    flush();
}

fn logs() -> Option<&'static Logs> {
    static LOGS: OnceLock<Option<Logs>> = OnceLock::new();
    LOGS.get_or_init(|| {
        let mode = crate::handle::env_number("ROCBLAS_LAYER")? as u32;
        if mode == 0 {
            return None;
        }
        if mode & PROFILE != 0 {
            // SAFETY: registers a function without arguments to run at exit.
            unsafe { atexit(at_exit) };
        }
        Some(Logs {
            mode,
            trace: (mode & (TRACE | INTERNAL) != 0).then(|| open("ROCBLAS_LOG_TRACE_PATH")),
            bench: (mode & BENCH != 0).then(|| open("ROCBLAS_LOG_BENCH_PATH")),
            profile: (mode & PROFILE != 0).then(|| open("ROCBLAS_LOG_PROFILE_PATH")),
            counts: Mutex::new(BTreeMap::new()),
        })
    })
    .as_ref()
}

/// Whether any layer logs.
pub fn enabled() -> bool {
    logs().is_some()
}

fn write(sink: &Option<Sink>, line: &str) {
    if let Some(s) = sink
        && let Ok(mut w) = s.lock()
    {
        let _ = writeln!(w, "{line}");
    }
}

/// rocBLAS's letter or name for an enumeration argument, by its name.
fn enumeration(name: &str, v: u64) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    Some(if lower.starts_with("trans") {
        match v {
            111 => "N",
            112 => "T",
            113 => "C",
            _ => return None,
        }
    } else if lower == "uplo" {
        match v {
            121 => "U",
            122 => "L",
            123 => "F",
            _ => return None,
        }
    } else if lower == "diag" {
        match v {
            131 => "N",
            132 => "U",
            _ => return None,
        }
    } else if lower == "side" {
        match v {
            141 => "L",
            142 => "R",
            143 => "B",
            _ => return None,
        }
    } else if lower.ends_with("_type") {
        match v {
            150 => "f16_r",
            151 => "f32_r",
            152 => "f64_r",
            153 => "f16_c",
            154 => "f32_c",
            155 => "f64_c",
            160 => "i8_r",
            161 => "u8_r",
            162 => "i32_r",
            163 => "u32_r",
            164 => "i8_c",
            165 => "u8_c",
            166 => "i32_c",
            167 => "u32_c",
            168 => "bf16_r",
            169 => "bf16_c",
            _ => return None,
        }
    } else {
        return None;
    })
}

/// The value of a half or bfloat16.
pub(crate) fn half(bits: u16, bf16: bool) -> f32 {
    if bf16 {
        return f32::from_bits(u32::from(bits) << 16);
    }
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (e, m) = (i32::from((bits >> 10) & 0x1f), f32::from(bits & 0x3ff));
    sign * match e {
        0 => m * 2f32.powi(-24),
        31 if m == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15),
    }
}

/// A host scalar's value, read through `p`.
///
/// # Safety
/// `p` points at a `kind` on the host.
unsafe fn scalar(p: *const std::ffi::c_void, kind: Scalar) -> Option<String> {
    // SAFETY: the caller's.
    unsafe {
        Some(match kind {
            Scalar::F32 => format!("{}", *p.cast::<f32>()),
            Scalar::F64 => format!("{}", *p.cast::<f64>()),
            Scalar::C32 => format!("({},{})", *p.cast::<f32>(), *p.cast::<f32>().add(1)),
            Scalar::C64 => format!("({},{})", *p.cast::<f64>(), *p.cast::<f64>().add(1)),
            Scalar::Half => format!("{}", half(*p.cast::<u16>(), false)),
            Scalar::Bf16 => format!("{}", half(*p.cast::<u16>(), true)),
            Scalar::I32 => format!("{}", *p.cast::<i32>()),
            Scalar::Other => return None,
        })
    }
}

/// An argument as the logs show it.
fn show(name: &str, v: Value, host_scalars: bool) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::Uint(u) => enumeration(name, u).map_or_else(|| u.to_string(), str::to_string),
        Value::Float(f) => f.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Ptr(p, kind) => {
            let scalar_arg = matches!(name, "alpha" | "beta");
            if scalar_arg && host_scalars && !p.is_null() {
                // SAFETY: rocBLAS's scalars are host values in host pointer mode.
                if let Some(s) = unsafe { scalar(p, kind) } {
                    return s;
                }
            }
            format!("{p:p}")
        }
    }
}

/// Logs a call of `name` with `args`.
pub fn call(name: &str, args: &[(&str, Value)]) {
    let Some(l) = logs() else { return };
    // Host scalars are read in host pointer mode, the default.
    let host = args
        .iter()
        .find(|(n, _)| *n == "handle")
        .and_then(|(_, v)| match v {
            // SAFETY: the caller's handle, as the call itself takes it.
            Value::Ptr(p, _) => unsafe { Handle::of(p.cast_mut().cast()) }.ok().map(|h| h.pointer_mode == 0),
            _ => None,
        })
        .unwrap_or(true);
    let shown: Vec<(&str, String)> =
        args.iter().filter(|(n, _)| *n != "handle").map(|&(n, v)| (n, show(n, v, host))).collect();
    if l.mode & TRACE != 0 {
        let mut line = name.to_string();
        for (_, v) in &shown {
            let _ = write!(line, ",{v}");
        }
        write(&l.trace, &line);
    }
    if l.mode & BENCH != 0 {
        let mut line = format!("./rocblas-bench -f {}", name.trim_start_matches("rocblas_"));
        for (n, v) in &shown {
            let _ = write!(line, " --{n} {v}");
        }
        write(&l.bench, &line);
    }
    if l.mode & PROFILE != 0 {
        let mut key = format!("rocblas_function: \"{name}\"");
        for ((n, v), (_, raw)) in shown.iter().zip(args.iter().filter(|(n, _)| *n != "handle")) {
            if !matches!(raw, Value::Ptr(..)) || matches!(*n, "alpha" | "beta") && !v.starts_with("0x") {
                let _ = write!(key, ", {n}: {v}");
            }
        }
        if let Ok(mut c) = l.counts.lock() {
            *c.entry(key).or_default() += 1;
        }
    }
}

/// An internal note (layer 8): what zlocm did in rocBLAS's place.
pub fn internal(message: &str) {
    if let Some(l) = logs()
        && l.mode & INTERNAL != 0
    {
        write(&l.trace, message);
    }
}

/// Writes the profile and flushes every log.
pub fn flush() {
    let Some(l) = logs() else { return };
    if let Some(p) = &l.profile
        && let Ok(mut counts) = l.counts.lock()
        && let Ok(mut w) = p.lock()
    {
        for (key, n) in std::mem::take(&mut *counts) {
            let _ = writeln!(w, "- {{ {key}, call_count: {n} }}");
        }
    }
    for s in [&l.trace, &l.bench, &l.profile].into_iter().flatten() {
        if let Ok(mut w) = s.lock() {
            let _ = w.flush();
        }
    }
}
