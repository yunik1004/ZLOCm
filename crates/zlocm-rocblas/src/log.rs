//! rocBLAS's logging layers (`ROCBLAS_LAYER`, a bit mask read once), as rocBLAS 7.2.4 writes them: trace (1: a
//! line per call, `rocblas_internal_logger::log_trace`), bench (2: a `rocblas-bench` command line, `log_bench`) and
//! profile (4: at exit, each distinct call and how many times it was made, as YAML, `log_profile`). A function's
//! lines list what its `rocblas_<function>_impl` passes the logger ([`SPECS`]), the trace's ending with the handle's
//! atomics mode and the bench's with `--atomics_allowed` (or nothing, after its separator); a call is logged once
//! its handle is known not null and not in a size query, as rocBLAS logs it. The internal layer (8) opens the
//! trace's file as rocBLAS's does; rocBLAS writes there what its Tensile and hipBLASLt backends are given, which
//! zlocm has neither of. Each layer goes to the file its variable names (`ROCBLAS_LOG_TRACE_PATH`,
//! `ROCBLAS_LOG_BENCH_PATH`, `ROCBLAS_LOG_PROFILE_PATH`), else `ROCBLAS_LOG_PATH`'s, else standard error; a file is
//! truncated when first opened and shared by the layers naming it. Values are written as `rocblas_internal_ostream`
//! writes them: numbers as C++ streams do (`%g`), enumerations as rocBLAS's letters and names, scalars by value (read
//! back from the device in device pointer mode), and in the profile as YAML. What zlocm does in rocBLAS's place is
//! no rocBLAS layer's: [`internal`] notes it with `ZLOCM_LOG=trace`.

use crate::entry::{Scalar, Value};
use crate::handle::{Handle, cu_ok, driver};
use std::ffi::c_void;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};
use zlocm_rocblas_sys::rocblas_handle;

const TRACE: u32 = 1;
const BENCH: u32 = 2;
const PROFILE: u32 = 4;
/// `rocblas_layer_mode_log_internal`.
const INTERNAL: u32 = 8;

type Sink = Arc<Mutex<Box<dyn Write + Send>>>;

/// The profile: per call site (a function and which of its profile calls), in the order first made, its distinct
/// lines in the order first made and their counts.
type Profile = Vec<(String, Vec<(String, u64)>)>;

struct Logs {
    mode: u32,
    trace: Option<Sink>,
    bench: Option<Sink>,
    profile: Option<Sink>,
    counts: Mutex<Profile>,
}

/// The stream `var` (else `ROCBLAS_LOG_PATH`) names, else standard error; rocBLAS truncates a file the first time
/// it opens it and aborts when it cannot (`rocblas_internal_ostream(const char*)`).
fn open(var: &str, opened: &mut Vec<(String, Sink)>) -> Sink {
    let path = std::env::var(var).ok().or_else(|| std::env::var("ROCBLAS_LOG_PATH").ok());
    let Some(path) = path else {
        let stderr: Box<dyn Write + Send> = Box::new(std::io::stderr());
        return Arc::new(Mutex::new(stderr));
    };
    if let Some((_, s)) = opened.iter().find(|(p, _)| *p == path) {
        return s.clone();
    }
    let Ok(file) = std::fs::File::create(&path) else {
        eprintln!("Cannot open {path}");
        std::process::abort();
    };
    let file: Box<dyn Write + Send> = Box::new(file);
    let sink = Arc::new(Mutex::new(file));
    opened.push((path, sink.clone()));
    sink
}

unsafe extern "C" {
    fn atexit(f: extern "C" fn()) -> std::ffi::c_int;
}

extern "C" fn at_exit() {
    dump();
}

fn logs() -> Option<&'static Logs> {
    static LOGS: OnceLock<Option<Logs>> = OnceLock::new();
    LOGS.get_or_init(|| {
        let mode = crate::handle::env_number("ROCBLAS_LAYER")? as u32;
        if mode & (TRACE | BENCH | PROFILE | INTERNAL) == 0 {
            return None;
        }
        if mode & PROFILE != 0 {
            // SAFETY: registers a function without arguments to run at exit.
            unsafe { atexit(at_exit) };
        }
        let mut opened = Vec::new();
        Some(Logs {
            mode,
            trace: (mode & (TRACE | INTERNAL) != 0).then(|| open("ROCBLAS_LOG_TRACE_PATH", &mut opened)),
            bench: (mode & BENCH != 0).then(|| open("ROCBLAS_LOG_BENCH_PATH", &mut opened)),
            profile: (mode & PROFILE != 0).then(|| open("ROCBLAS_LOG_PROFILE_PATH", &mut opened)),
            counts: Mutex::new(Vec::new()),
        })
    })
    .as_ref()
}

/// Whether the trace, bench or profile layer logs.
pub fn enabled() -> bool {
    logs().is_some_and(|l| l.mode & (TRACE | BENCH | PROFILE) != 0)
}

fn write(sink: &Option<Sink>, line: &str) {
    if let Some(s) = sink
        && let Ok(mut w) = s.lock()
    {
        let _ = writeln!(w, "{line}");
    }
}

/// A note on what zlocm does in rocBLAS's place, on standard error with `ZLOCM_LOG=trace`; no rocBLAS layer has it.
pub fn internal(message: &str) {
    if zlocm_entry::tracing() {
        eprintln!("zlocm: {message}");
    }
}

/// A trace line of the handle's own (`rocblas_create_handle`, `rocblas_set_pointer_mode`, ...): `line`, then the
/// handle's atomics mode.
pub fn trace(h: &Handle, line: &str) {
    if let Some(l) = logs()
        && l.mode & TRACE != 0
    {
        write(&l.trace, &format!("{line},{}", atomics(h.atomics_mode)));
    }
}

/// Flushes the logs, as `rocblas_shutdown` and `rocblas_abort` flush rocBLAS's log writers.
pub fn flush() {
    let Some(l) = logs() else { return };
    for s in [&l.trace, &l.bench, &l.profile].into_iter().flatten() {
        if let Ok(mut w) = s.lock() {
            let _ = w.flush();
        }
    }
}

/// Writes the profile, as rocBLAS's call sites write theirs when the program exits (the last made first).
fn dump() {
    let Some(l) = logs() else { return };
    if let Some(p) = &l.profile
        && let Ok(mut counts) = l.counts.lock()
        && let Ok(mut w) = p.lock()
    {
        for (_, lines) in std::mem::take(&mut *counts).into_iter().rev() {
            for (line, n) in lines {
                let _ = writeln!(w, "- {{ {line}, call_count: {n} }}");
            }
        }
    }
    flush();
}

/// A value as a C++ stream writes a `double` or `float` by default (`%g`).
pub(crate) fn g(v: f64) -> String {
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
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if (-4..6).contains(&exp) {
        trim(&format!("{v:.*}", (5 - exp) as usize))
    } else {
        format!("{}e{}{:02}", trim(mantissa), if exp < 0 { '-' } else { '+' }, exp.abs())
    }
}

/// `%g`'s fraction without its trailing zeros.
fn trim(s: &str) -> String {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() }
}

/// A `double` as `rocblas_internal_ostream` writes it in YAML: `%.17g` (with `.0` when it has neither a point nor
/// an exponent), `.nan`, `.inf`.
fn yaml_double(v: f64) -> String {
    if v.is_nan() {
        return ".nan".into();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-.inf" } else { ".inf" }.into();
    }
    let out = if v == 0.0 {
        if v.is_sign_negative() { "-0".to_string() } else { "0".to_string() }
    } else {
        let sci = format!("{v:.16e}");
        let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
        let exp: i32 = exp.parse().unwrap_or(0);
        if (-4..17).contains(&exp) {
            trim(&format!("{v:.*}", (16 - exp) as usize))
        } else {
            format!("{}e{}{:02}", trim(mantissa), if exp < 0 { '-' } else { '+' }, exp.abs())
        }
    };
    if out.contains(['.', 'e']) { out } else { format!("{out}.0") }
}

/// `std::quoted`.
fn quoted(s: &str, quote: char) -> String {
    let mut out = String::from(quote);
    for c in s.chars() {
        if c == quote || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push(quote);
    out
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

/// rocBLAS's letter for the operation, fill, diagonal or side argument `name` (`rocblas_transpose_letter` and the
/// others: a space for a value they do not know); `None` for another argument.
fn letter(name: &str, v: u64) -> Option<char> {
    let lower = name.to_ascii_lowercase();
    let pick = |pairs: &[(u64, char)]| pairs.iter().find(|(k, _)| *k == v).map_or(' ', |&(_, c)| c);
    Some(match lower.as_str() {
        n if n.starts_with("trans") => pick(&[(111, 'N'), (112, 'T'), (113, 'C')]),
        "uplo" => pick(&[(121, 'U'), (122, 'L'), (123, 'F')]),
        "diag" => pick(&[(131, 'N'), (132, 'U')]),
        "side" => pick(&[(141, 'L'), (142, 'R'), (143, 'B')]),
        _ => return None,
    })
}

/// `rocblas_datatype_string`.
fn datatype(v: u64) -> &'static str {
    match v {
        150 => "f16_r",
        151 => "f32_r",
        152 => "f64_r",
        153 => "f16_c",
        154 => "f32_c",
        155 => "f64_c",
        160 => "i8_r",
        161 => "u8_r",
        162 => "i_r32",
        163 => "u32_r",
        164 => "i8_c",
        165 => "u8_c",
        166 => "i32_c",
        167 => "u32_c",
        168 => "bf16_r",
        169 => "bf16_c",
        _ => "invalid",
    }
}

/// `rocblas_precision_string` of `kind`'s elements.
fn precision(kind: Scalar) -> &'static str {
    match kind {
        Scalar::F32 => "f32_r",
        Scalar::F64 => "f64_r",
        Scalar::C32 => "f32_c",
        Scalar::C64 => "f64_c",
        Scalar::Half => "f16_r",
        Scalar::Bf16 => "bf16_r",
        Scalar::I32 => "i32_r",
        Scalar::Other => "invalid",
    }
}

/// `rocblas_gemm_flags_to_string`.
fn gemm_flags(v: u64) -> &'static str {
    match v {
        0 => "none",
        2 => "use_cu_efficiency",
        4 => "fp16_alt_impl",
        8 => "check_solution_index",
        16 => "fp16_alt_impl_round",
        32 => "stochastic_rounding",
        _ => "invalid",
    }
}

/// `rocblas_atomics_mode_to_string`.
pub(crate) fn atomics(mode: u32) -> &'static str {
    if mode != 0 { "atomics_allowed" } else { "atomics_not_allowed" }
}

/// A pointer as a C++ stream writes a `void*`.
pub(crate) fn pointer(p: *const c_void) -> String {
    if p.is_null() { "0".into() } else { format!("{p:p}") }
}

/// A logged value, as a C++ stream writes its type outside YAML and inside.
enum Out {
    /// Written as it is in both (numbers, pointers, enumerations' names).
    Raw(String),
    /// A `char`: single-quoted in YAML.
    Char(char),
    /// A string: double-quoted in YAML.
    Str(String),
    /// A `double`: exact in YAML.
    Double(f64),
}

impl Out {
    fn plain(&self) -> String {
        match self {
            Out::Raw(s) | Out::Str(s) => s.clone(),
            Out::Char(c) => c.to_string(),
            Out::Double(v) => g(*v),
        }
    }

    fn yaml(&self) -> String {
        match self {
            Out::Raw(s) => s.clone(),
            Out::Char(c) => quoted(&c.to_string(), '\''),
            Out::Str(s) => quoted(s, '"'),
            Out::Double(v) => yaml_double(*v),
        }
    }
}

/// A scalar read for a log.
#[derive(Clone, Copy)]
struct Number {
    re: f64,
    im: f64,
}

/// What a call's lines are made of.
struct Call<'a> {
    name: &'a str,
    args: &'a [(&'a str, Value)],
    handle: rocblas_handle,
    /// Device pointer mode.
    device: bool,
    /// The `_ex` form, whose scalars rocBLAS writes by `compute_type` (none for bfloat16).
    ex: bool,
    /// rocBLAS copies `alpha` and `beta` to the host before logging, `alpha` as zero when this is false
    /// (`rocblas_copy_alpha_beta_to_host_if_on_device`).
    alpha_read: Option<bool>,
}

impl Call<'_> {
    /// The argument `var` of rocBLAS's code: the argument of that name without case and underscores, or for an
    /// operation the call's first.
    fn arg(&self, var: &str) -> Option<(&str, Value)> {
        let norm = |s: &str| s.to_ascii_lowercase().replace('_', "");
        let found = self.args.iter().find(|(n, _)| norm(n) == norm(var));
        let found = found.or_else(|| {
            var.starts_with("trans").then(|| self.args.iter().find(|(n, _)| n.starts_with("trans"))).flatten()
        });
        found.map(|&(n, v)| (n, v))
    }

    fn uint(&self, var: &str) -> Option<u64> {
        match self.arg(var)?.1 {
            Value::Uint(u) => Some(u),
            Value::Int(i) => u64::try_from(i).ok(),
            _ => None,
        }
    }

    /// The type of what `var` points at: its pointer's, else for a scalar the call's datatype for it.
    fn kind(&self, var: &str) -> Scalar {
        let Some((_, Value::Ptr(_, kind))) = self.arg(var) else { return Scalar::Other };
        if kind != Scalar::Other {
            return kind;
        }
        let t = ["alpha_type", "compute_type", "execution_type"].iter().find_map(|a| self.uint(a));
        match t {
            Some(150) => Scalar::Half,
            Some(151) => Scalar::F32,
            Some(152) => Scalar::F64,
            Some(154) => Scalar::C32,
            Some(155) => Scalar::C64,
            Some(162) => Scalar::I32,
            Some(168) => Scalar::Bf16,
            _ => Scalar::Other,
        }
    }

    /// The scalar `var` points at, `None` when null; read back from the device in device pointer mode as rocBLAS
    /// does (NaN in a capture of the stream, where zlocm does not wait).
    fn number(&self, var: &str) -> Option<Number> {
        let kind = self.kind(var);
        let Some((_, Value::Ptr(p, _))) = self.arg(var) else { return None };
        if p.is_null() {
            return None;
        }
        if var == "alpha" && self.device && self.alpha_read == Some(false) {
            return Some(Number { re: 0.0, im: 0.0 });
        }
        let size = match kind {
            Scalar::Half | Scalar::Bf16 => 2,
            Scalar::F32 | Scalar::I32 => 4,
            Scalar::F64 | Scalar::C32 => 8,
            Scalar::C64 => 16,
            Scalar::Other => return None,
        };
        let mut b = [0u8; 16];
        if self.device {
            if !read_device(self.handle, p, &mut b[..size]) {
                return Some(Number { re: f64::NAN, im: f64::NAN });
            }
        } else {
            // SAFETY: a host scalar of its type, as rocBLAS reads it in host pointer mode.
            unsafe { std::ptr::copy_nonoverlapping(p.cast::<u8>(), b.as_mut_ptr(), size) };
        }
        let f32_at = |o: usize| f64::from(f32::from_ne_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]));
        let f64_at = |o: usize| {
            let mut a = [0u8; 8];
            a.copy_from_slice(&b[o..o + 8]);
            f64::from_ne_bytes(a)
        };
        let (re, im) = match kind {
            Scalar::Half => (f64::from(half(u16::from_ne_bytes([b[0], b[1]]), false)), 0.0),
            Scalar::Bf16 => (f64::from(half(u16::from_ne_bytes([b[0], b[1]]), true)), 0.0),
            Scalar::F32 => (f32_at(0), 0.0),
            Scalar::F64 => (f64_at(0), 0.0),
            Scalar::C32 => (f32_at(0), f32_at(4)),
            Scalar::C64 => (f64_at(0), f64_at(8)),
            Scalar::I32 => (f64::from(i32::from_ne_bytes([b[0], b[1], b[2], b[3]])), 0.0),
            Scalar::Other => return None,
        };
        Some(Number { re, im })
    }

    /// Whether rocBLAS writes `var`'s value (an `_ex` function's compute type it has a case for).
    fn writable(&self, var: &str) -> bool {
        !self.ex || !matches!(self.kind(var), Scalar::Bf16 | Scalar::Other)
    }

    /// `LOG_TRACE_SCALAR_VALUE`: the value, NaN for a null pointer (zero for an integer).
    fn trace_scalar(&self, var: &str) -> String {
        if !self.writable(var) {
            return String::new();
        }
        let kind = self.kind(var);
        let n = self.number(var).unwrap_or(Number { re: f64::NAN, im: f64::NAN });
        match kind {
            Scalar::I32 => format!("{}", if n.re.is_nan() { 0 } else { n.re as i64 }),
            Scalar::C32 | Scalar::C64 => format!("({},{})", g(n.re), g(n.im)),
            _ => g(n.re),
        }
    }

    /// `LOG_BENCH_SCALAR_VALUE`: `--alpha` and the value, `--alphai` and a complex value's nonzero imaginary part.
    fn bench_scalar(&self, var: &str) -> String {
        if !self.writable(var) {
            return String::new();
        }
        let kind = self.kind(var);
        match self.number(var) {
            None if kind == Scalar::I32 => format!("--{var} 0"),
            None => format!("--{var} nan"),
            Some(n) if kind == Scalar::I32 => format!("--{var} {}", n.re as i64),
            Some(n) if n.im != 0.0 => format!("--{var} {} --{var}i {}", g(n.re), g(n.im)),
            Some(n) => format!("--{var} {}", g(n.re)),
        }
    }

    /// `rocblas_internal_value_category`: 0, 1, -1 or 2 (another value).
    fn category(&self, var: &str) -> f64 {
        match self.number(var) {
            None => 0.0,
            Some(n) if n.re == 0.0 && n.im == 0.0 => 0.0,
            Some(n) if n.re == 1.0 && n.im == 0.0 => 1.0,
            Some(n) if n.re == -1.0 && n.im == 0.0 => -1.0,
            Some(_) => 2.0,
        }
    }

    /// The function's name in rocBLAS's form `form` (`p`lain, else its own), with its `_64`.
    fn plain_name(&self) -> String {
        let base = self.name.strip_suffix("_64").unwrap_or(self.name);
        let plain = base.trim_end_matches("_strided_batched").trim_end_matches("_batched");
        self.api(plain)
    }

    /// `ROCBLAS_API_STR`: `_64` after the name of a `_64` function.
    fn api(&self, s: &str) -> String {
        if self.name.ends_with("_64") { format!("{s}_64") } else { s.to_string() }
    }

    /// A token of [`SPECS`].
    fn token(&self, t: &str) -> Out {
        let (head, var) = t.split_at(1);
        match head {
            "!" => Out::Str(match var {
                "p" => self.plain_name(),
                "-" => self.name.trim_start_matches("rocblas_").to_string(),
                _ => self.name.to_string(),
            }),
            "{" => Out::Str(self.api(var)),
            "'" => Out::Raw(var.to_string()),
            "&" => {
                let bench = if self.name.ends_with("_64") { "./rocblas-bench --api 1" } else { "./rocblas-bench" };
                Out::Raw(format!("{bench}{var}"))
            }
            "~" => {
                let base = self.name.trim_start_matches("rocblas_");
                let base = base.strip_suffix("_64").unwrap_or(base);
                Out::Raw(base.get(1..).unwrap_or_default().to_string())
            }
            "^" => Out::Char(
                self.arg(var)
                    .and_then(|(n, v)| match v {
                        Value::Uint(u) => letter(n, u),
                        Value::Int(i) => letter(n, i as u64),
                        _ => None,
                    })
                    .unwrap_or(' '),
            ),
            "#" => Out::Raw(self.trace_scalar(var)),
            "@" => Out::Raw(self.bench_scalar(var)),
            "?" => Out::Double(self.category(var)),
            "%" => Out::Str(precision(self.kind(var)).to_string()),
            "=" => Out::Str(datatype(self.uint(var).unwrap_or(0)).to_string()),
            "*" => Out::Raw(gemm_flags(self.uint(var).unwrap_or(0)).to_string()),
            "+" => {
                let t: Vec<_> = var.split(',').map(|a| datatype(self.uint(a).unwrap_or(0))).collect();
                Out::Raw(match t[..] {
                    [a, x, e] if a == x && x == e => format!("-r {a}"),
                    [a, x, e] => format!("--a_type {a} --b_type {x} --compute_type {e}"),
                    _ => String::new(),
                })
            }
            _ => match self.arg(var).map(|(_, v)| v) {
                Some(Value::Int(i)) => Out::Raw(i.to_string()),
                Some(Value::Uint(u)) => letter(var, u).map_or_else(|| Out::Raw(u.to_string()), Out::Char),
                Some(Value::Float(f)) => Out::Double(f),
                Some(Value::Bool(b)) => Out::Raw(u8::from(b).to_string()),
                Some(Value::Ptr(p, _)) => Out::Raw(pointer(p)),
                None => Out::Raw(String::new()),
            },
        }
    }
}

/// Reads `bytes.len()` bytes at the device address `p` on the handle's stream and waits for them; false in a
/// capture of the stream or when the copy fails.
fn read_device(handle: rocblas_handle, p: *const c_void, bytes: &mut [u8]) -> bool {
    let mut ok = false;
    // SAFETY: the call's handle, which the caller has peeked.
    unsafe {
        Handle::with(handle, |h| {
            if h.capturing() == Ok(false)
                && let Ok(d) = driver()
            {
                ok = cu_ok((d.cuMemcpyDtoHAsync_v2)(bytes.as_mut_ptr().cast(), p as u64, bytes.len(), h.stream))
                    .and_then(|()| cu_ok((d.cuStreamSynchronize)(h.stream)))
                    .is_ok();
            }
            0
        })
    };
    ok
}

/// The form of a [`SPECS`] row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Plain,
    Batched,
    Strided,
}
use Form::{Batched, Plain, Strided};

/// A function's rocBLAS logging: its family (`rocblas_<family>_impl`, an `_ex` function by its whole name), form,
/// and the trace, bench and profile calls of its implementation, each its arguments joined by `|`:
/// - `!` the function's name (`!p` its plain form's, `!-` without `rocblas_`), `{name` rocBLAS's name `name` with
///   the function's `_64`, `~` the name without `rocblas_`, its precision and `_64` (`rocblas_ger_fn_name`);
/// - `'text` the text, `&text` `ROCBLAS_API_BENCH` (`./rocblas-bench`, with `--api 1` for a `_64` function) and
///   the text;
/// - `$arg` the argument as its type writes (an enumeration its letter, a pointer its address), `^arg` its letter,
///   `=arg` its datatype's name, `*arg` its GEMM flags' name, `%arg` the precision of what it points at;
/// - `#arg` the scalar it points at (`LOG_TRACE_SCALAR_VALUE`), `@arg` the same as a bench option
///   (`LOG_BENCH_SCALAR_VALUE`), `?arg` its value category;
/// - `+a,x,e` `rocblas_internal_log_bench_ex_precisions` of the three datatypes.
///
/// A profile call is the function's name, then pairs of a key and a value. Generated from rocBLAS 7.2.4's
/// `blas1`, `blas2`, `blas3` and `blas_ex` implementations; the names of their variables are the header's but for
/// `trsv`'s `B` (`x`), `spr2`'s `stride_AP` and `trtri`'s `bsa` and `bsinvA` (`stride_A`, `stride_invA`).
type Spec = (&'static str, Form, &'static [&'static str], &'static [&'static str], &'static [&'static str]);

/// The row of the function `name`: its form's suffix and `_64` taken off, then a precision of up to three letters
/// (`isamax`'s after its `i`); `dotc` and `dotu` are `dot`'s, `geru` and `gerc` `ger`'s.
fn spec(name: &str) -> Option<&'static Spec> {
    let rest = name.strip_prefix("rocblas_")?;
    let rest = rest.strip_suffix("_64").unwrap_or(rest);
    let find = |family: &str, form: Form| SPECS.iter().find(|s| s.0 == family && s.1 == form);
    if rest.ends_with("_ex") {
        return find(&rest.replacen("dotc", "dot", 1), Plain);
    }
    let (rest, form) = if let Some(r) = rest.strip_suffix("_strided_batched") {
        (r, Strided)
    } else if let Some(r) = rest.strip_suffix("_batched") {
        (r, Batched)
    } else {
        (rest, Plain)
    };
    let alias = |f: &str| match f {
        "dotc" | "dotu" => "dot".to_string(),
        "geru" | "gerc" => "ger".to_string(),
        f => f.to_string(),
    };
    (0..=3)
        .filter_map(|n| rest.get(n..))
        .find_map(|f| find(&alias(f), form))
        .or_else(|| rest.strip_prefix('i').and_then(|r| r.get(1..)).and_then(|r| find(&format!("i{r}"), form)))
}

/// The `_ex` functions whose implementation logs its trace (the first with `alpha`'s value, the second without),
/// bench and profile (the second in device mode, when it has two) by the handle's pointer mode.
const BY_POINTER_MODE: &[&str] = &[
    "axpy_ex",
    "axpy_batched_ex",
    "axpy_strided_batched_ex",
    "scal_ex",
    "scal_batched_ex",
    "scal_strided_batched_ex",
    "geam_ex",
];

/// The families whose implementation copies `alpha` and `beta` to the host before logging.
const COPIES_SCALARS: &[&str] = &[
    "gemm",
    "trmm",
    "syr2k",
    "syrkx",
    "her2k",
    "herkx",
    "gemm_ex",
    "gemm_batched_ex",
    "gemm_strided_batched_ex",
    "syrk_ex",
];

/// Logs a call of `name` with `args` (by the header's names) as rocBLAS's implementation of it does: nothing for a
/// function rocBLAS does not log there, a null handle or a size query.
pub fn call(name: &str, args: &[(&str, Value)]) {
    let Some(l) = logs() else { return };
    if l.mode & (TRACE | BENCH | PROFILE) == 0 {
        return;
    }
    let Some(&(family, form, traces, benches, profiles)) = spec(name) else { return };
    let Some(&(_, Value::Ptr(handle, _))) = args.iter().find(|(n, _)| *n == "handle") else { return };
    let handle: rocblas_handle = handle.cast_mut().cast();
    // SAFETY: the caller's handle, as the call itself takes it.
    let Ok(h) = (unsafe { Handle::peek(handle) }) else { return };
    if h.query {
        return;
    }
    let (device, atomics_mode) = (h.pointer_mode != 0, h.atomics_mode);
    let mut c = Call { name, args, handle, device, ex: family.ends_with("_ex"), alpha_read: None };
    if COPIES_SCALARS.contains(&family) {
        let nonzero = |v: &str| c.uint(v).is_none_or(|k| k != 0);
        c.alpha_read = Some(if family == "trmm" { nonzero("m") && nonzero("n") } else { nonzero("k") });
    }
    let split = BY_POINTER_MODE.contains(&family);
    let pick = |lines: &'static [&'static str], device_line: bool| -> Vec<&'static str> {
        if split {
            let i = usize::from(device_line && device);
            lines.get(i.min(lines.len().saturating_sub(1))).into_iter().copied().collect()
        } else {
            lines.to_vec()
        }
    };
    if l.mode & TRACE != 0 {
        for spec in pick(traces, true) {
            let mut line: Vec<String> = spec.split('|').map(|t| c.token(t).plain()).collect();
            line.push(atomics(atomics_mode).to_string());
            write(&l.trace, &line.join(","));
        }
    }
    if l.mode & BENCH != 0 && !(split && device) {
        let mut chosen = benches.to_vec();
        if family == "gemv" && form != Plain && benches.len() == 2 {
            let mixed = matches!(c.kind("A"), Scalar::Half | Scalar::Bf16);
            chosen = vec![benches[usize::from(!mixed)]];
        }
        for spec in chosen {
            let mut line: Vec<String> = spec.split('|').map(|t| c.token(t).plain()).collect();
            line.push(if atomics_mode != 0 { "--atomics_allowed" } else { "" }.to_string());
            write(&l.bench, &line.join(" "));
        }
    }
    if l.mode & PROFILE != 0 {
        for (site, spec) in pick(profiles, true).into_iter().enumerate() {
            let mut tokens = spec.split('|');
            let func = tokens.next().map(|t| c.token(t).yaml()).unwrap_or_default();
            let mut line = format!("rocblas_function: {func}, atomics_mode: {}", atomics(atomics_mode));
            let rest: Vec<&str> = tokens.collect();
            for pair in rest.chunks(2) {
                if let [k, v] = pair {
                    line.push_str(&format!(", {}: {}", c.token(k).plain(), c.token(v).yaml()));
                }
            }
            let site = format!("{name}#{site}#{}", usize::from(split && device));
            if let Ok(mut counts) = l.counts.lock() {
                let at = match counts.iter().position(|(s, _)| *s == site) {
                    Some(at) => at,
                    None => {
                        counts.push((site, Vec::new()));
                        counts.len() - 1
                    }
                };
                let lines = &mut counts[at].1;
                match lines.iter_mut().find(|(k, _)| *k == line) {
                    Some((_, n)) => *n += 1,
                    None => lines.push((line, 1)),
                }
            }
        }
    }
}

#[rustfmt::skip]
const SPECS: &[Spec] = &[
    ("asum", Batched, &["!|$n|$x|$incx|$batch_count"], &["& -f asum_batched -r|%x|'-n|$n|'--incx|$incx|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'batch_count|$batch_count"]),
    ("asum", Plain, &["!|$n|$x|$incx"], &["& -f asum -r|%x|'-n|$n|'--incx|$incx"], &["!|'N|$n|'incx|$incx"]),
    ("asum", Strided, &["!|$n|$x|$incx|$stridex|$batch_count"], &["& -f asum_strided_batched -r|%x|'-n|$n|'--incx|$incx|'--stride_x|$stridex|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stridex|'batch_count|$batch_count"]),
    ("axpy", Batched, &["!|$n|#alpha|$x|$incx|$y|$incy|$batch_count"], &["& -f axpy_batched -r|%alpha|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy|'--batch|$batch_count"], &["!|'N|$n|'incx|$incx|'incy|$incy|'batch|$batch_count"]),
    ("axpy", Plain, &["!|$n|#alpha|$x|$incx|$y|$incy"], &["& -f axpy -r|%alpha|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy"], &["!|'N|$n|'incx|$incx|'incy|$incy"]),
    ("axpy", Strided, &["!|$n|#alpha|$x|$incx|$stridex|$y|$incy|$stridey|$batch_count"], &["& -f axpy_strided_batched -r|%alpha|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--incy|$incy|'--stride_y|$stridey|'--batch|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'batch|$batch_count"]),
    ("copy", Batched, &["!|$n|$x|$incx|$y|$incy|$batch_count"], &["& -f copy_batched -r|%x|'-n|$n|'--incx|$incx|'--incy|$incy|'batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("copy", Plain, &["!|$n|$x|$incx|$y|$incy"], &["& -f copy -r|%x|'-n|$n|'--incx|$incx|'--incy|$incy"], &["!|'N|$n|'incx|$incx|'incy|$incy"]),
    ("copy", Strided, &["!|$n|$x|$incx|$stridex|$y|$incy|$stridey|$batch_count"], &["& -f copy_strided_batched -r|%x|'-n|$n|'--incx|$incx|'--stride_x|$stridex|'--incy|$incy|'--stride_y|$stridey|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'batch_count|$batch_count"]),
    ("dot", Batched, &["!|$n|$x|$incx|$y|$incy|$batch_count"], &["& -f dot_batched -r|%x|'-n|$n|'--incx|$incx|'--incy|$incy|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("dot", Plain, &["!|$n|$x|$incx|$y|$incy"], &["& -f dot -r|%x|'-n|$n|'--incx|$incx|'--incy|$incy"], &["!|'N|$n|'incx|$incx|'incy|$incy"]),
    ("dot", Strided, &["!|$n|$x|$incx|$stridex|$y|$incy|$stridey|$batch_count"], &["& -f dot_strided_batched -r|%x|'-n|$n|'--incx|$incx|'--stride_x|$stridex|'--incy|$incy|'--stride_y|$stridey|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'batch_count|$batch_count"]),
    ("iamax", Batched, &["!|$n|$x|$incx|$batch_count"], &["& -f iamax_batched|'-r|%x|'-n|$n|'--incx|$incx|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'batch_count|$batch_count"]),
    ("iamax", Plain, &["!|$n|$x|$incx"], &["& -f iamax|'-r|%x|'-n|$n|'--incx|$incx"], &["!|'N|$n|'incx|$incx"]),
    ("iamax", Strided, &["!|$n|$x|$incx|$stridex|$batch_count"], &["& -f iamax_strided_batched|'-r|%x|'-n|$n|'--incx|$incx|'stride_x|$stridex|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stridex|'batch_count|$batch_count"]),
    ("iamin", Batched, &["!|$n|$x|$incx|$batch_count"], &["& -f iamin_batched|'-r|%x|'-n|$n|'--incx|$incx|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'batch_count|$batch_count"]),
    ("iamin", Plain, &["!|$n|$x|$incx"], &["& -f iamin|'-r|%x|'-n|$n|'--incx|$incx"], &["!|'N|$n|'incx|$incx"]),
    ("iamin", Strided, &["!|$n|$x|$incx|$stridex|$batch_count"], &["& -f iamin_strided_batched|'-r|%x|'-n|$n|'--incx|$incx|'stride_x|$stridex|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stridex|'batch_count|$batch_count"]),
    ("nrm2", Batched, &["!|$n|$x|$incx|$batch_count"], &["& -f nrm2_batched|'-r|%x|'-n|$n|'--incx|$incx|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'batch_count|$batch_count"]),
    ("nrm2", Plain, &["!|$n|$x|$incx"], &["& -f nrm2|'-r|%x|'-n|$n|'--incx|$incx"], &["!|'N|$n|'incx|$incx"]),
    ("nrm2", Strided, &["!|$n|$x|$incx|$stridex|$batch_count"], &["& -f nrm2_strided_batched|'-r|%x|'-n|$n|'--incx|$incx|'--stride_x|$stridex|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stridex|'batch_count|$batch_count"]),
    ("rot", Batched, &["!|$n|$x|$incx|$y|$incy|$c|$s|$batch_count"], &["&-f rot_batched --a_type|%x|'--b_type|%c|'--c_type|%s|'-n|$n|'--incx|$incx|'--incy|$incy|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("rot", Plain, &["!|$n|$x|$incx|$y|$incy|$c|$s"], &["&-f rot --a_type|%x|'--b_type|%c|'--c_type|%s|'-n|$n|'--incx|$incx|'--incy|$incy"], &["!|'N|$n|'incx|$incx|'incy|$incy"]),
    ("rot", Strided, &["!|$n|$x|$incx|$stride_x|$y|$incy|$stride_y|$c|$s|$batch_count"], &["&-f rot_strided_batched --a_type|%x|'--b_type|%c|'--c_type|%s|'-n|$n|'--incx|$incx|'--stride_x|$stride_x|'--incy|$incy|'--stride_y|$stride_y|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stride_x|'incy|$incy|'stride_y|$stride_y|'batch_count|$batch_count"]),
    ("rotg", Batched, &["!|$a|$b|$c|$s|$batch_count"], &["& -f rotg_batched --a_type|%a|'--b_type|%c|'--batch_count|$batch_count"], &["!|'batch_count|$batch_count"]),
    ("rotg", Plain, &["!|$a|$b|$c|$s"], &["& -f rotg --a_type|%a|'--b_type|%c"], &["!"]),
    ("rotg", Strided, &["!|$a|$stride_a|$b|$stride_b|$c|$stride_c|$s|$stride_s|$batch_count"], &["& -f rotg_strided_batched --a_type|%a|'--b_type|%c|'--stride_a|$stride_a|'--stride_b|$stride_b|'--stride_c|$stride_c|'--stride_d|$stride_s|'--batch_count|$batch_count"], &["!|'stride_a|$stride_a|'stride_b|$stride_b|'stride_c|$stride_c|'stride_d|$stride_s|'batch_count|$batch_count"]),
    ("rotm", Batched, &["!|$n|$x|$incx|$y|$incy|$param|$batch_count"], &["& -f rotm_batched -r|%x|'-n|$n|'--incx|$incx|'--incy|$incy|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("rotm", Plain, &["!|$n|$x|$incx|$y|$incy|$param"], &["& -f rotm -r|%x|'-n|$n|'--incx|$incx|'--incy|$incy"], &["!|'N|$n|'incx|$incx|'incy|$incy"]),
    ("rotm", Strided, &["!|$n|$x|$incx|$stride_x|$y|$incy|$stride_y|$param|$batch_count"], &["& -f rotm_strided_batched -r|%x|'-n|$n|'--incx|$incx|'--stride_x|$stride_x|'--incy|$incy|'--stride_y|$stride_y|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stride_x|'incy|$incy|'stride_y|$stride_y|'batch_count|$batch_count"]),
    ("rotmg", Batched, &["!|$d1|$d2|$x1|$y1|$param|$batch_count"], &["& -f rotmg_batched -r|%d1|'--batch_count|$batch_count"], &["!|'batch_count|$batch_count"]),
    ("rotmg", Plain, &["!|$d1|$d2|$x1|$y1|$param"], &["& -f rotmg -r|%d1"], &["!"]),
    ("rotmg", Strided, &["!|$d1|$stride_d1|$d2|$stride_d2|$x1|$stride_x1|$y1|$stride_y1|$param|$stride_param|$batch_count"], &["& -f rotmg_strided_batched -r|%d1|'--batch_count|$batch_count|'--stride_a|$stride_d1|'--stride_b|$stride_d2|'--stride_c|$stride_param|'--stride_x|$stride_x1|'--stride_y|$stride_y1"], &["!|'stride_a|$stride_d1|'stride_b|$stride_d2|'stride_c|$stride_param|'stride_x|$stride_x1|'stride_y|$stride_y1|'batch_count|$batch_count"]),
    ("scal", Batched, &["!|$n|#alpha|$x|$incx|$batch_count"], &["& -f scal_batched --a_type|%x|'--b_type|%alpha|'-n|$n|@alpha|'--incx|$incx|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'batch_count|$batch_count"]),
    ("scal", Plain, &["!|$n|#alpha|$x|$incx"], &["& -f scal --a_type|%x|'--b_type|%alpha|'-n|$n|@alpha|'--incx|$incx"], &["!|'N|$n|'incx|$incx"]),
    ("scal", Strided, &["!|$n|#alpha|$x|$incx|$stridex|$batch_count"], &["& -f scal_strided_batched --a_type|%x|'--b_type|%alpha|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stridex|'batch_count|$batch_count"]),
    ("swap", Batched, &["!|$n|$x|$incx|$y|$incy|$batch_count"], &["& -f swap_batched -r|%x|'-n|$n|'--incx|$incx|'--incy|$incy|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("swap", Plain, &["!|$n|$x|$incx|$y|$incy"], &["& -f swap -r|%x|'-n|$n|'--incx|$incx|'--incy|$incy"], &["!|'N|$n|'incx|$incx|'incy|$incy"]),
    ("swap", Strided, &["!|$n|$x|$incx|$stridex|$y|$incy|$stridey|$batch_count"], &["& -f swap_strided_batched -r|%x|'-n|$n|'--incx|$incx|'--incy|$incy|'--stride_x|$stridex|'--stride_y|$stridey|'--batch_count|$batch_count"], &["!|'N|$n|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'batch_count|$batch_count"]),
    ("gbmv", Batched, &["!|$transA|$m|$n|$kl|$ku|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy|$batch_count"], &["& -f gbmv_batched -r|%alpha|'--transposeA|^transA|'-m|$m|'-n|$n|'--kl|$kl|'--ku|$ku|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy|'--batch_count|$batch_count"], &["!|'transA|^transA|'M|$m|'N|$n|'kl|$kl|'ku|$ku|'lda|$lda|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("gbmv", Plain, &["!|$transA|$m|$n|$kl|$ku|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy"], &["& -f gbmv -r|%alpha|'--transposeA|^transA|'-m|$m|'-n|$n|'--kl|$kl|'--ku|$ku|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy"], &["!|'transA|^transA|'M|$m|'N|$n|'kl|$kl|'ku|$ku|'lda|$lda|'incx|$incx|'incy|$incy"]),
    ("gbmv", Strided, &["!|$transA|$m|$n|$kl|$ku|#alpha|$A|$lda|$stride_A|$x|$incx|$stride_x|#beta|$y|$incy|$stride_y|$batch_count"], &["& -f gbmv_strided_batched -r|%alpha|'--transposeA|^transA|'-m|$m|'-n|$n|'--kl|$kl|'--ku|$ku|@alpha|'--lda|$lda|'--stride_a|$stride_A|'--incx|$incx|'--stride_x|$stride_x|@beta|'--incy|$incy|'--stride_y|$stride_y|'--batch_count|$batch_count"], &["!|'transA|^transA|'M|$m|'N|$n|'kl|$kl|'ku|$ku|'lda|$lda|'stride_a|$stride_A|'incx|$incx|'stride_x|$stride_x|'incy|$incy|'stride_y|$stride_y|'batch_count|$batch_count"]),
    ("gemv", Batched, &["!|$transA|$m|$n|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy|$batch_count"], &["& -f gemv_batched --a_type|%A|'--c_type|%y|'--compute_type|%alpha|'--transposeA|^transA|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy|'--batch_count|$batch_count", "& -f gemv_batched -r|%A|'--transposeA|^transA|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy|'--batch_count|$batch_count"], &["!|'transA|^transA|'M|$m|'N|$n|'lda|$lda|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("gemv", Plain, &["!|$transA|$m|$n|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy"], &["& -f gemv -r|%alpha|'--transposeA|^transA|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy"], &["!|'transA|^transA|'M|$m|'N|$n|'lda|$lda|'incx|$incx|'incy|$incy"]),
    ("gemv", Strided, &["!|$transA|$m|$n|#alpha|$A|$lda|$strideA|$x|$incx|$stridex|#beta|$y|$incy|$stridey|$batch_count"], &["& -f gemv_strided_batched --a_type|%A|'--c_type|%y|'--compute_type|%alpha|'--transposeA|^transA|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--stride_a|$strideA|'--incx|$incx|'--stride_x|$stridex|@beta|'--incy|$incy|'--stride_y|$stridey|'--batch_count|$batch_count", "& -f gemv_strided_batched -r|%A|'--transposeA|^transA|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--stride_a|$strideA|'--incx|$incx|'--stride_x|$stridex|@beta|'--incy|$incy|'--stride_y|$stridey|'--batch_count|$batch_count"], &["!|'transA|^transA|'M|$m|'N|$n|'lda|$lda|'stride_a|$strideA|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'batch_count|$batch_count"]),
    ("ger", Batched, &["!|$m|$n|#alpha|$x|$incx|$y|$incy|$A|$lda|$batch_count"], &["& -f|~|'-r|%alpha|'-m|$m|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy|'--lda|$lda|'--batch_count|$batch_count"], &["!|'M|$m|'N|$n|'incx|$incx|'incy|$incy|'lda|$lda|'batch_count|$batch_count"]),
    ("ger", Plain, &["!|$m|$n|#alpha|$x|$incx|$y|$incy|$A|$lda"], &["& -f|~|'-r|%alpha|'-m|$m|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy|'--lda|$lda"], &["!|'M|$m|'N|$n|'incx|$incx|'incy|$incy|'lda|$lda"]),
    ("ger", Strided, &["!|$m|$n|#alpha|$x|$incx|$stridex|$y|$incy|$stridey|$A|$lda|$strideA|$batch_count"], &["& -f|~|'-r|%alpha|'-m|$m|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--incy|$incy|'--stride_y|$stridey|'--lda|$lda|'--stride_a|$strideA|'--batch_count|$batch_count"], &["!|'M|$m|'N|$n|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'lda|$lda|'stride_a|$strideA|'batch_count|$batch_count"]),
    ("hbmv", Batched, &["!|$uplo|$n|$k|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy|$batch_count"], &["& -f hbmv_batched -r|%alpha|'--uplo|^uplo|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'K|$k|'lda|$lda|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("hbmv", Plain, &["!|$uplo|$n|$k|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy"], &["& -f hbmv -r|%alpha|'--uplo|^uplo|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy"], &["!|'uplo|^uplo|'N|$n|'K|$k|'lda|$lda|'incx|$incx|'incy|$incy"]),
    ("hbmv", Strided, &["!|$uplo|$n|$k|#alpha|$A|$lda|$stride_A|$x|$incx|$stride_x|#beta|$y|$incy|$stride_y|$batch_count"], &["& -f hbmv_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$stride_A|'--incx|$incx|'--stride_x|$stride_x|@beta|'--incy|$incy|'--stride_y|$stride_y|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'k|$k|'lda|$lda|'stride_a|$stride_A|'incx|$incx|'stride_x|$stride_x|'incy|$incy|'stride_y|$stride_y|'batch_count|$batch_count"]),
    ("hemv", Batched, &["!|$uplo|$n|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy|$batch_count"], &["& -f hemv_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'lda|$lda|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("hemv", Plain, &["!|$uplo|$n|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy"], &["& -f hemv -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy"], &["!|'uplo|^uplo|'N|$n|'lda|$lda|'incx|$incx|'incy|$incy"]),
    ("hemv", Strided, &["!|$uplo|$n|#alpha|$A|$lda|$stride_A|$x|$incx|$stride_x|#beta|$y|$incy|$stride_y|$batch_count"], &["& -f hemv_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--lda|$lda|'--stride_a|$stride_A|'--incx|$incx|'--stride_x|$stride_x|@beta|'--incy|$incy|'--stride_y|$stride_y|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'lda|$lda|'stride_a|$stride_A|'incx|$incx|'stride_x|$stride_x|'incy|$incy|'stride_y|$stride_y|'batch_count|$batch_count"]),
    ("her2", Batched, &["!|$uplo|$n|#alpha|'0|$x|$incx|$y|$incy|$A|$lda"], &["& -f her2_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy|'--lda|$lda|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy|'lda|$lda|'batch_count|$batch_count"]),
    ("her2", Plain, &["!|$uplo|$n|#alpha|$x|$incx|$y|$incy|$A|$lda"], &["& -f her2 -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy|'--lda|$lda"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy|'lda|$lda"]),
    ("her2", Strided, &["!|$uplo|$n|#alpha|$x|$incx|$stridex|$y|$incy|$stridey|$A|$lda|$strideA|$batch_count"], &["& -f her2_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--incy|$incy|'--stride_y|$stridey|'--lda|$lda|'--stride_a|$strideA|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'lda|$lda|'stride_a|$strideA|'batch_count|$batch_count"]),
    ("her", Batched, &["!|$uplo|$n|#alpha|'0|$x|$incx|$A|$lda", "!|$uplo|$n|#alpha|$x|$incx|$A|$lda|$batch_count"], &["& -f her_batched -r|%x|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--lda|$lda|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'lda|$lda|'batch_count|$batch_count"]),
    ("her", Plain, &["!|$uplo|$n|#alpha|$x|$incx|$A|$lda"], &["& -f her -r|%x|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--lda|$lda"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'lda|$lda"]),
    ("her", Strided, &["!|$uplo|$n|#alpha|$x|$incx|$stridex|$A|$lda|$strideA|$batch_count"], &["& -f her_strided_batched -r|%x|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--lda|$lda|'--stride_a|$strideA|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'stride_x|$stridex|'lda|$lda|'stride_a|$strideA|'batch_count|$batch_count"]),
    ("hpmv", Batched, &["!|$uplo|$n|#alpha|$AP|$x|$incx|#beta|$y|$incy|$batch_count"], &["& -f hpmv_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|@beta|'--incy|$incy|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("hpmv", Plain, &["!|$uplo|$n|#alpha|$AP|$x|$incx|#beta|$y|$incy"], &["& -f hpmv -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|@beta|'--incy|$incy"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy"]),
    ("hpmv", Strided, &["!|$uplo|$n|#alpha|$AP|$stride_A|$x|$incx|$stride_x|#beta|$y|$incy|$stride_y|$batch_count"], &["& -f hpmv_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--stride_a|$stride_A|'--incx|$incx|'--stride_x|$stride_x|@beta|'--incy|$incy|'--stride_y|$stride_y|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'stride_a|$stride_A|'incx|$incx|'stride_x|$stride_x|'incy|$incy|'stride_y|$stride_y|'batch_count|$batch_count"]),
    ("hpr2", Batched, &["!|$uplo|$n|#alpha|'0|$x|$incx|$y|$incy|$AP"], &["& -f hpr2_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("hpr2", Plain, &["!|$uplo|$n|#alpha|$x|$incx|$y|$incy|$AP"], &["& -f hpr2 -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy"]),
    ("hpr2", Strided, &["!|$uplo|$n|#alpha|$x|$incx|$stridex|$y|$incy|$stridey|$AP|$batch_count"], &["& -f hpr2_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--incy|$incy|'--stride_y|$stridey|'--stride_a|$strideA|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'stride_a|$strideA|'batch_count|$batch_count"]),
    ("hpr", Batched, &["!|$uplo|$n|#alpha|'0|$x|$incx|$AP"], &["& -f hpr_batched -r|%x|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'batch_count|$batch_count"]),
    ("hpr", Plain, &["!|$uplo|$n|#alpha|$x|$incx|$AP"], &["& -f hpr -r|%x|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx"], &["!|'uplo|^uplo|'N|$n|'incx|$incx"]),
    ("hpr", Strided, &["!|$uplo|$n|#alpha|$x|$incx|$stridex|$AP|$batch_count"], &["& -f hpr_strided_batched -r|%x|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--stride_a|$strideA|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'stride_x|$stridex|'stride_a|$strideA|'batch_count|$batch_count"]),
    ("sbmv", Batched, &["!|$uplo|$n|$k|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy|$batch_count"], &["& -f sbmv_batched -r|%x|'--uplo|^uplo|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'K|$k|'lda|$lda|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("sbmv", Plain, &["!|$uplo|$n|$k|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy"], &["& -f sbmv -r|%x|'--uplo|^uplo|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy"], &["!|'uplo|^uplo|'N|$n|'K|$k|'lda|$lda|'incx|$incx|'incy|$incy"]),
    ("sbmv", Strided, &["!|$uplo|$n|$k|#alpha|$A|$lda|$strideA|$x|$incx|$stridex|#beta|$y|$incy|$stridey|$batch_count"], &["& -f sbmv_strided_batched -r|%x|'--uplo|^uplo|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$strideA|'--incx|$incx|'--stride_x|$stridex|@beta|'--incy|$incy|'--stride_y|$stridey|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'K|$k|'lda|$lda|'stride_a|$strideA|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'batch_count|$batch_count"]),
    ("spmv", Batched, &["!|$uplo|$n|#alpha|$A|$x|$incx|#beta|$y|$incy|$batch_count"], &["& -f spmv_batched -r|%x|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|@beta|'--incy|$incy|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("spmv", Plain, &["!|$uplo|$n|#alpha|$A|$x|$incx|#beta|$y|$incy"], &["& -f spmv -r|%x|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|@beta|'--incy|$incy"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy"]),
    ("spmv", Strided, &["!|$uplo|$n|#alpha|$A|$strideA|$x|$incx|$stridex|#beta|$y|$incy|$stridey|$batch_count"], &["& -f spmv_strided_batched -r|%x|'--uplo|^uplo|'-n|$n|@alpha|'--stride_a|$strideA|'--incx|$incx|'--stride_x|$stridex|@beta|'--incy|$incy|'--stride_y|$stridey|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'stride_a|$strideA|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'batch_count|$batch_count"]),
    ("spr2", Batched, &["!|$uplo|$n|#alpha|'0|$x|$incx|$y|$incy|$AP"], &["& -f spr2_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("spr2", Plain, &["!|$uplo|$n|#alpha|$x|$incx|$y|$incy|$AP"], &["& -f spr2 -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy"]),
    ("spr2", Strided, &["!|$uplo|$n|#alpha|$x|$incx|$stride_x|$y|$incy|$stride_y|$AP|$stride_A|$batch_count"], &["& -f spr2_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--incy|$incy|'--stride_x|$stride_x|'--stride_y|$stride_y|'--stride_a|$stride_A|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy|'stride_x|$stride_x|'stride_y|$stride_y|'stride_a|$stride_A|'batch_count|$batch_count"]),
    ("spr", Batched, &["!|$uplo|$n|#alpha|'0|$x|$incx|$AP"], &["& -f spr_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'batch_count|$batch_count"]),
    ("spr", Plain, &["!|$uplo|$n|#alpha|$x|$incx|$AP"], &["& -f spr -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx"], &["!|'uplo|^uplo|'N|$n|'incx|$incx"]),
    ("spr", Strided, &["!|$uplo|$n|#alpha|$x|$incx|$stridex|$AP|$strideA|$batch_count"], &["& -f spr_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--stride_a|$strideA|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'stride_x|$stridex|'stride_a|$strideA|'batch_count|$batch_count"]),
    ("symv", Batched, &["!|$uplo|$n|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy|$batch_count"], &["& -f symv_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'lda|$lda|'incx|$incx|'incy|$incy|'batch_count|$batch_count"]),
    ("symv", Plain, &["!|$uplo|$n|#alpha|$A|$lda|$x|$incx|#beta|$y|$incy"], &["& -f symv -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|@beta|'--incy|$incy"], &["!|'uplo|^uplo|'N|$n|'lda|$lda|'incx|$incx|'incy|$incy"]),
    ("symv", Strided, &["!|$uplo|$n|#alpha|$A|$lda|$strideA|$x|$incx|$stridex|#beta|$y|$incy|$stridey|$batch_count"], &["& -f symv_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--lda|$lda|'--stride_a|$strideA|'--incx|$incx|'--stride_x|$stridex|@beta|'--incy|$incy|'--stride_y|$stridey|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'lda|$lda|'stride_a|$strideA|'incx|$incx|'stride_x|$stridex|'incy|$incy|'stride_y|$stridey|'batch_count|$batch_count"]),
    ("syr2", Batched, &["!|$uplo|$n|#alpha|'0|$x|$incx|$y|$incy|$A|$lda"], &["& -f syr2_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|'--incy|$incy|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy|'lda|$lda|'batch_count|$batch_count"]),
    ("syr2", Plain, &["!|$uplo|$n|#alpha|$x|$incx|$y|$incy|$A|$lda"], &["& -f syr2 -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|'--incy|$incy"], &["!|'uplo|^uplo|'N|$n|'lda|$lda|'incx|$incx|'incy|$incy"]),
    ("syr2", Strided, &["!|$uplo|$n|#alpha|$x|$incx|$stride_x|$y|$incy|$stride_y|$A|$lda|$strideA|$batch_count"], &["& -f syr2_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--lda|$lda|'--incx|$incx|'--incy|$incy|'--stride_x|$stride_x|'--stride_y|$stride_y|'--stride_a|$strideA|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'incy|$incy|'lda|$lda|'stride_x|$stride_x|'stride_y|$stride_y|'stride_a|$strideA|'batch_count|$batch_count"]),
    ("syr", Batched, &["!|$uplo|$n|#alpha|$x|$incx|$A|$lda"], &["& -f syr_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--lda|$lda|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'lda|$lda|'batch_count|$batch_count"]),
    ("syr", Plain, &["!|$uplo|$n|#alpha|$x|$incx|$A|$lda"], &["& -f syr -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--lda|$lda"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'lda|$lda"]),
    ("syr", Strided, &["!|$uplo|$n|#alpha|$x|$incx|$A|$lda|$batch_count"], &["& -f syr_strided_batched -r|%alpha|'--uplo|^uplo|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--lda|$lda|'--stride_a|$strideA|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'N|$n|'incx|$incx|'stride_x|$stridex|'lda|$lda|'stride_a|$strideA|'batch_count|$batch_count"]),
    ("tbmv", Batched, &["!|$uplo|$transA|$diag|$n|$k|$A|$lda|$x|$incx|$batch_count"], &["& -f tbmv_batched -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'-k|$k|'--lda|$lda|'--incx|$incx|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'k|$k|'lda|$lda|'incx|$incx|'batch_count|$batch_count"]),
    ("tbmv", Plain, &["!|$uplo|$transA|$diag|$n|$k|$A|$lda|$x|$incx"], &["& -f tbmv -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'-k|$k|'--lda|$lda|'--incx|$incx"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'k|$k|'lda|$lda|'incx|$incx"]),
    ("tbmv", Strided, &["!|$uplo|$transA|$diag|$n|$k|$A|$lda|$stride_A|$x|$incx|$stride_x|$batch_count"], &["& -f tbmv_strided_batched -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'-k|$k|'--lda|$lda|'--stride_a|$stride_A|'--incx|$incx|'--stride_x|$stride_x|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'k|$k|'lda|$lda|'stride_a|$stride_A|'incx|$incx|'stride_x|$stride_x|'batch_count|$batch_count"]),
    ("tbsv", Batched, &["!|$uplo|$transA|$diag|$n|$k|$A|$lda|$x|$incx|$batch_count"], &["& -f tbsv_batched -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'-k|$k|'--lda|$lda|'--incx|$incx|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'K|$k|'lda|$lda|'incx|$incx|'batch_count|$batch_count"]),
    ("tbsv", Plain, &["!|$uplo|$transA|$diag|$n|$k|$A|$lda|$x|$incx"], &["& -f tbsv -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'-k|$k|'--lda|$lda|'--incx|$incx"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'K|$k|'lda|$lda|'incx|$incx"]),
    ("tbsv", Strided, &["!|$uplo|$transA|$diag|$n|$k|$A|$lda|$stride_A|$x|$incx|$stride_x|$batch_count"], &["& -f tbsv_strided_batched -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'-k|$k|'--lda|$lda|'--stride_a|$stride_A|'--incx|$incx|'--stride_x|$stride_x|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'K|$k|'lda|$lda|'stride_a|$stride_A|'incx|$incx|'stride_x|$stride_x|'batch_count|$batch_count"]),
    ("tpmv", Batched, &["!|$uplo|$transa|$diag|$n|$a|$x|$incx|$batch_count"], &["& -f tpmv_batched -r|%a|'--uplo|^uplo|'--transposeA|^transa|'--diag|^diag|'-n|$n|'--incx|$incx|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transa|'diag|^diag|'N|$n|'incx|$incx|'batch_count|$batch_count"]),
    ("tpmv", Plain, &["!|$uplo|$transA|$diag|$n|$A|$x|$incx"], &["& -f tpmv -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'--incx|$incx"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'incx|$incx"]),
    ("tpmv", Strided, &["!|$uplo|$transa|$diag|$n|$a|$x|$incx|$stridea|$incx|$stridex|$batch_count"], &["& -f tpmv_strided_batched -r|%a|'--uplo|^uplo|'--transposeA|^transa|'--diag|^diag|'-n|$n|'--stride_a|$stridea|'--incx|$incx|'--stride_x|$stridex|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transa|'diag|^diag|'N|$n|'stride_a|$stridea|'incx|$incx|'stride_x|$stridex|'batch_count|$batch_count"]),
    ("tpsv", Batched, &["!|$uplo|$transA|$diag|$n|$AP|$x|$incx|$batch_count"], &["& -f tpsv_batched -r|%AP|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'--incx|$incx|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'incx|$incx|'batch_count|$batch_count"]),
    ("tpsv", Plain, &["!|$uplo|$transA|$diag|$n|$AP|$x|$incx"], &["& -f tpsv -r|%AP|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'--incx|$incx"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'incx|$incx"]),
    ("tpsv", Strided, &["!|$uplo|$transA|$diag|$n|$AP|$stride_A|$x|$incx|$stride_x|$batch_count"], &["& -f tpsv_strided_batched -r|%AP|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'--stride_a|$stride_A|'--incx|$incx|'--stride_x|$stride_x|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'stride_a|$stride_A|'incx|$incx|'stride_x|$stride_x|'batch_count|$batch_count"]),
    ("trmv", Batched, &["!|$uplo|$transa|$diag|$n|$a|$lda|$x|$incx|$batch_count"], &["& -f trmv_batched -r|%a|'--uplo|^uplo|'--transposeA|^transa|'--diag|^diag|'-n|$n|'--lda|$lda|'--incx|$incx|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transa|'diag|^diag|'N|$n|'lda|$lda|'incx|$incx|'batch_count|$batch_count"]),
    ("trmv", Plain, &["!|$uplo|$transA|$diag|$n|$A|$lda|$x|$incx"], &["& -f trmv -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'--lda|$lda|'--incx|$incx"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'lda|$lda|'incx|$incx"]),
    ("trmv", Strided, &["!|$uplo|$transa|$diag|$n|$a|$lda|$x|$incx|$stridea|$incx|$stridex|$batch_count"], &["& -f trmv_strided_batched -r|%a|'--uplo|^uplo|'--transposeA|^transa|'--diag|^diag|'-n|$n|'--lda|$lda|'--stride_a|$stridea|'--incx|$incx|'--stride_x|$stridex|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transa|'diag|^diag|'N|$n|'lda|$lda|'stride_a|$stridea|'incx|$incx|'stride_x|$stridex|'batch_count|$batch_count"]),
    ("trsv", Batched, &["!|$uplo|$transA|$diag|$n|$A|$lda|$x|$incx|$batch_count"], &["& -f trsv_batched -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'--lda|$lda|'--incx|$incx|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'lda|$lda|'incx|$incx|'batch_count|$batch_count"]),
    ("trsv", Plain, &["!|$uplo|$transA|$diag|$n|$A|$lda|$x|$incx"], &["& -f trsv -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'--lda|$lda|'--incx|$incx"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'lda|$lda|'incx|$incx"]),
    ("trsv", Strided, &["!|$uplo|$transA|$diag|$n|$A|$lda|$stride_A|$x|$incx|$stride_x|$batch_count"], &["& -f trsv_strided_batched -r|%A|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-n|$n|'--lda|$lda|'--stride_a|$stride_A|'--incx|$incx|'--stride_x|$stride_x|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'diag|^diag|'N|$n|'lda|$lda|'stride_a|$stride_A|'incx|$incx|'stride_x|$stride_x|'batch_count|$batch_count"]),
    ("dgmm", Batched, &["!|$side|$m|$n|$A|$lda|$x|$incx|$C|$ldc|$batch_count"], &["& -f dgmm_batched -r|%A|'--side|^side|'-m|$m|'-n|$n|'--lda|$lda|'--incx|$incx|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'side|^side|'M|$m|'N|$n|'lda|$lda|'incx|$incx|'ldc|$ldc|'--batch_count|$batch_count"]),
    ("dgmm", Plain, &["!|$side|$m|$n|$A|$lda|$x|$incx|$C|$ldc"], &["& -f dgmm -r|%A|'--side|^side|'-m|$m|'-n|$n|'--lda|$lda|'--incx|$incx|'--ldc|$ldc"], &["!|'side|^side|'M|$m|'N|$n|'lda|$lda|'incx|$incx|'ldc|$ldc"]),
    ("dgmm", Strided, &["!|$side|$m|$n|$A|$lda|$stride_a|$x|$incx|$stride_x|$C|$ldc|$stride_c|$batch_count"], &["& -f dgmm_strided_batched -r|%A|'--side|^side|'-m|$m|'-n|$n|'--lda|$lda|'--stride_a|$stride_a|'--incx|$incx|'--stride_x|$stride_x|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'side|^side|'M|$m|'N|$n|'lda|$lda|'--stride_a|$stride_a|'incx|$incx|'--stride_x|$stride_x|'ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"]),
    ("geam", Batched, &["!|$transA|$transB|$m|$n|#alpha|$A|$lda|#beta|$B|$ldb|$C|$ldc|$batch_count"], &["& -f geam_batched -r|%alpha|'--transposeA|^transA|'--transposeB|^transB|'-m|$m|'-n|$n|@alpha|'--lda|$lda|@beta|'--ldb|$ldb|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'transA|^transA|'transB|^transB|'M|$m|'N|$n|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'--batch_count|$batch_count"]),
    ("geam", Plain, &["!|$transA|$transB|$m|$n|#alpha|$A|$lda|#beta|$B|$ldb|$C|$ldc"], &["& -f geam -r|%alpha|'--transposeA|^transA|'--transposeB|^transB|'-m|$m|'-n|$n|@alpha|'--lda|$lda|@beta|'--ldb|$ldb|'--ldc|$ldc"], &["!|'transA|^transA|'transB|^transB|'M|$m|'N|$n|'lda|$lda|'ldb|$ldb|'ldc|$ldc"]),
    ("geam", Strided, &["!|$transA|$transB|$m|$n|#alpha|$A|$lda|$stride_a|#beta|$B|$ldb|$stride_b|$C|$ldc|$stride_c|$batch_count"], &["& -f geam_strided_batched -r|%alpha|'--transposeA|^transA|'--transposeB|^transB|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--stride_a|$stride_a|@beta|'--ldb|$ldb|'--stride_b|$stride_b|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'transA|^transA|'transB|^transB|'M|$m|'N|$n|'lda|$lda|'--stride_a|$stride_a|'ldb|$ldb|'--stride_b|$stride_b|'ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"]),
    ("gemm", Batched, &["!|$trans_a|$trans_b|$m|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc|$batch_count"], &["& -f gemm_batched -r|%alpha|'--transposeA|^trans_a|'--transposeB|^trans_b|'-m|$m|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'transA|^trans_a|'transB|^trans_b|'M|$m|'N|$n|'K|$k|'alpha|?alpha|'lda|$lda|'ldb|$ldb|'beta|?beta|'ldc|$ldc|'batch_count|$batch_count"]),
    ("gemm", Plain, &["!|$trans_a|$trans_b|$m|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc"], &["& -f gemm -r|%alpha|'--transposeA|^trans_a|'--transposeB|^trans_b|'-m|$m|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc"], &["!|'transA|^trans_a|'transB|^trans_b|'M|$m|'N|$n|'K|$k|'alpha|?alpha|'lda|$lda|'ldb|$ldb|'beta|?beta|'ldc|$ldc"]),
    ("gemm", Strided, &["!|$trans_a|$trans_b|$m|$n|$k|#alpha|$A|$lda|$stride_a|$B|$ldb|$stride_b|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f gemm_strided_batched -r|%alpha|'--transposeA|^trans_a|'--transposeB|^trans_b|'-m|$m|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$stride_a|'--ldb|$ldb|'--stride_b|$stride_b|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'transA|^trans_a|'transB|^trans_b|'M|$m|'N|$n|'K|$k|'alpha|?alpha|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'beta|?beta|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("hemm", Batched, &["!|$side|$uplo|$m|$n|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc|$batch_count"], &["& -f hemm_batched -r|%alpha|'--side|^side|'--uplo|^uplo|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'side|^side|'uplo|^uplo|'M|$m|'N|$n|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'batch_count|$batch_count"]),
    ("hemm", Plain, &["!|$side|$uplo|$m|$n|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc"], &["& -f hemm -r|%alpha|'--side|^side|'--uplo|^uplo|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc"], &["!|'side|^side|'uplo|^uplo|'M|$m|'N|$n|'lda|$lda|'ldb|$ldb|'ldc|$ldc"]),
    ("hemm", Strided, &["!|$side|$uplo|$m|$n|#alpha|$A|$lda|$stride_a|$B|$ldb|$stride_b|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f hemm_strided_batched -r|%alpha|'--side|^side|'--uplo|^uplo|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--stride_a|$stride_a|'--ldb|$ldb|'--stride_b|$stride_b|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'side|^side|'uplo|^uplo|'M|$m|'N|$n|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("her2k", Batched, &["!|$uplo|$trans|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc|$batch_count"], &["& -f her2k_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'trans|^transA|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'batch_count|$batch_count"]),
    ("her2k", Plain, &["!|$uplo|$trans|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc"], &["& -f her2k -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc"], &["!|'uplo|^uplo|'trans|^transA|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc"]),
    ("her2k", Strided, &["!|$uplo|$trans|$n|$k|#alpha|$A|$lda|$stride_a|$B|$ldb|$stride_b|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f her2k_strided_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$stride_a|'--ldb|$ldb|'--stride_b|$stride_b|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'trans|^transA|'N|$n|'K|$k|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("herk", Batched, &["!|$uplo|$transA|$n|$k|#alpha|$A|$lda|#beta|$C|$ldc|$batch_count"], &["& -f herk_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'N|$n|'K|$k|'lda|$lda|'ldc|$ldc|'batch_count|$batch_count"]),
    ("herk", Plain, &["!|$uplo|$transA|$n|$k|#alpha|$A|$lda|#beta|$C|$ldc"], &["& -f herk -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|@beta|'--ldc|$ldc"], &["!|'uplo|^uplo|'transA|^transA|'N|$n|'K|$k|'lda|$lda|'ldc|$ldc"]),
    ("herk", Strided, &["!|$uplo|$transA|$n|$k|#alpha|$A|$lda|$stride_a|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f herk_strided_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$stride_a|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'N|$n|'K|$k|'lda|$lda|'stride_a|$stride_a|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("herkx", Batched, &["!|$uplo|$trans|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc|$batch_count"], &["& -f herkx_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'trans|^transA|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'batch_count|$batch_count"]),
    ("herkx", Plain, &["!|$uplo|$trans|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc"], &["& -f herkx -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc"], &["!|'uplo|^uplo|'trans|^transA|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc"]),
    ("herkx", Strided, &["!|$uplo|$trans|$n|$k|#alpha|$A|$lda|$stride_a|$B|$ldb|$stride_b|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f herkx_strided_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$stride_a|'--ldb|$ldb|'--stride_b|$stride_b|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'trans|^transA|'N|$n|'K|$k|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("symm", Batched, &["!|$side|$uplo|$m|$n|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc|$batch_count"], &["& -f symm_batched -r|%alpha|'--side|^side|'--uplo|^uplo|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'side|^side|'uplo|^uplo|'M|$m|'N|$n|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'batch_count|$batch_count"]),
    ("symm", Plain, &["!|$side|$uplo|$m|$n|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc"], &["& -f symm -r|%alpha|'--side|^side|'--uplo|^uplo|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc"], &["!|'side|^side|'uplo|^uplo|'M|$m|'N|$n|'lda|$lda|'ldb|$ldb|'ldc|$ldc"]),
    ("symm", Strided, &["!|$side|$uplo|$m|$n|#alpha|$A|$lda|$stride_a|$B|$ldb|$stride_b|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f symm_strided_batched -r|%alpha|'--side|^side|'--uplo|^uplo|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--stride_a|$stride_a|'--ldb|$ldb|'--stride_b|$stride_b|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'side|^side|'uplo|^uplo|'M|$m|'N|$n|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("syr2k", Batched, &["!|$uplo|$transA|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc|$batch_count"], &["& -f syr2k_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'batch_count|$batch_count"]),
    ("syr2k", Plain, &["!|$uplo|$transA|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc"], &["& -f syr2k -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc"], &["!|'uplo|^uplo|'transA|^transA|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc"]),
    ("syr2k", Strided, &["!|$uplo|$transA|$n|$k|#alpha|$A|$lda|$stride_a|$B|$ldb|$stride_b|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f syr2k_strided_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$stride_a|'--ldb|$ldb|'--stride_b|$stride_b|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'N|$n|'K|$k|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("syrk", Batched, &["!|$uplo|$transA|$n|$k|#alpha|$A|$lda|#beta|$C|$ldc|$batch_count"], &["& -f syrk_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'N|$n|'K|$k|'lda|$lda|'ldc|$ldc|'batch_count|$batch_count"]),
    ("syrk", Plain, &["!|$uplo|$transA|$n|$k|#alpha|$A|$lda|#beta|$C|$ldc"], &["& -f syrk -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|@beta|'--ldc|$ldc"], &["!|'uplo|^uplo|'transA|^transA|'N|$n|'K|$k|'lda|$lda|'ldc|$ldc"]),
    ("syrk", Strided, &["!|$uplo|$transA|$n|$k|#alpha|$A|$lda|$stride_a|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f syrk_strided_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$stride_a|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'N|$n|'K|$k|'lda|$lda|'stride_a|$stride_a|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("syrkx", Batched, &["!|$uplo|$trans|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc|$batch_count"], &["& -f syrkx_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^trans|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^trans|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'batch_count|$batch_count"]),
    ("syrkx", Plain, &["!|$uplo|$trans|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc"], &["& -f syrkx -r|%alpha|'--uplo|^uplo|'--transposeA|^trans|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc"], &["!|'uplo|^uplo|'transA|^trans|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc"]),
    ("syrkx", Strided, &["!|$uplo|$trans|$n|$k|#alpha|$A|$lda|$stride_a|$B|$ldb|$stride_b|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f syrkx_strided_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^trans|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$stride_a|'--ldb|$ldb|'--stride_b|$stride_b|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^trans|'N|$n|'K|$k|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("trmm", Batched, &["!|$side|$uplo|$transa|$diag|$m|$n|#alpha|$a|$lda|$b|$ldb|$c|$ldc|$batch_count"], &["& -f trmm_batched -r|%alpha|'--side|^side|'--uplo|^uplo|'--transposeA|^transa|'--diag|^diag|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--ldb|$ldb|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'side|^side|'uplo|^uplo|'transa|^transa|'diag|^diag|'m|$m|'n|$n|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'batch_count|$batch_count"]),
    ("trmm", Plain, &["!|$side|$uplo|$transa|$diag|$m|$n|#alpha|$a|$lda|$b|$ldb|$c|$ldc"], &["& -f trmm -r|%alpha|'--side|^side|'--uplo|^uplo|'--transposeA|^transa|'--diag|^diag|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--ldb|$ldb|'--ldc|$ldc"], &["!|'side|^side|'uplo|^uplo|'transa|^transa|'diag|^diag|'m|$m|'n|$n|'lda|$lda|'ldb|$ldb|'ldc|$ldc"]),
    ("trmm", Strided, &["!|$side|$uplo|$transa|$diag|$m|$n|#alpha|$a|$lda|$stride_a|$b|$ldb|$stride_b|$c|$ldc|$stride_c|$batch_count"], &["& -f trmm_strided_batched -r|%alpha|'--side|^side|'--uplo|^uplo|'--transposeA|^transa|'--diag|^diag|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--stride_a|$stride_a|'--ldb|$ldb|'--stride_b|$stride_b|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'side|^side|'uplo|^uplo|'transa|^transa|'diag|^diag|'m|$m|'n|$n|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("trsm", Batched, &["!|$side|$uplo|$transA|$diag|$m|$n|#alpha|$A|$lda|$B|$ldb|$batch_count"], &["& -f trsm_batched -r|%alpha|'--side|^side|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--ldb|$ldb|'--batch_count|$batch_count"], &["!|'side|^side|'uplo|^uplo|'transA|^transA|'diag|^diag|'m|$m|'n|$n|'lda|$lda|'ldb|$ldb|'batch_count|$batch_count"]),
    ("trsm", Plain, &["!|$side|$uplo|$transA|$diag|$m|$n|#alpha|$A|$lda|$B|$ldb"], &["& -f trsm -r|%alpha|'--side|^side|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--ldb|$ldb"], &["!|'side|^side|'uplo|^uplo|'transA|^transA|'diag|^diag|'m|$m|'n|$n|'lda|$lda|'ldb|$ldb"]),
    ("trsm", Strided, &["!|$side|$uplo|$transA|$diag|$m|$n|#alpha|$A|$lda|$stride_A|$B|$ldb|$stride_B|$batch_count"], &["& -f trsm_strided_batched -r|%alpha|'--side|^side|'--uplo|^uplo|'--transposeA|^transA|'--diag|^diag|'-m|$m|'-n|$n|@alpha|'--lda|$lda|'--stride_a|$stride_A|'--ldb|$ldb|'--stride_b|$stride_B|'--batch_count|$batch_count"], &["!|'side|^side|'uplo|^uplo|'transA|^transA|'diag|^diag|'m|$m|'n|$n|'lda|$lda|'stride_A|$stride_A|'ldb|$ldb|'stride_B|$stride_B|'batch_count|$batch_count"]),
    ("trtri", Plain, &["!|$uplo|$diag|$n|$A|$lda|$invA|$ldinvA"], &[], &["!|'uplo|^uplo|'diag|^diag|'N|$n|'lda|$lda|'ldinvA|$ldinvA"]),
    ("trtri", Batched, &["!|$uplo|$diag|$n|$A|$lda|$invA|$ldinvA|$batch_count"], &[], &["!|'uplo|^uplo|'diag|^diag|'N|$n|'lda|$lda|'ldinvA|$ldinvA|'batch_count|$batch_count"]),
    ("trtri", Strided, &["!|$uplo|$diag|$n|$A|$lda|$stride_A|$invA|$ldinvA|$stride_invA|$batch_count"], &[], &["!|'uplo|^uplo|'diag|^diag|'N|$n|'lda|$lda|'bsa|$stride_A|'ldinvA|$ldinvA|'bsinvA|$stride_invA|'batch_count|$batch_count"]),
    ("axpy_batched_ex", Plain, &["{rocblas_axpy_batched_ex|$n|#alpha|=alpha_type|$x|=x_type|$incx|$y|=y_type|$incy|$batch_count|=execution_type", "{rocblas_axpy_batched_ex|$n|=alpha_type|$x|=x_type|$incx|$y|=y_type|$incy|$batch_count|=execution_type"], &["& -f axpy_batched_ex|'-n|$n|@alpha|'--a_type|=alpha_type|'--b_type|=x_type|'--incx|$incx|'--c_type|=y_type|'--incy|$incy|'--batch_count|$batch_count|'--compute_type|=execution_type"], &["{rocblas_axpy_batched_ex|'N|$n|'a_type|=alpha_type|'b_type|=x_type|'incx|$incx|'c_type|=y_type|'incy|$incy|'batch_count|$batch_count|'compute_type|=execution_type"]),
    ("axpy_ex", Plain, &["{rocblas_axpy_ex|$n|#alpha|=alpha_type|$x|=x_type|$incx|$y|=y_type|$incy|=execution_type", "{rocblas_axpy_ex|$n|=alpha_type|$x|=x_type|$incx|$y|=y_type|$incy|=execution_type"], &["& -f axpy_ex|'-n|$n|@alpha|'--a_type|=alpha_type|'--b_type|=x_type|'--incx|$incx|'--c_type|=y_type|'--incy|$incy|'--compute_type|=execution_type"], &["{rocblas_axpy_ex|'N|$n|'a_type|=alpha_type|'b_type|=x_type|'incx|$incx|'c_type|=y_type|'incy|$incy|'compute_type|=execution_type"]),
    ("axpy_strided_batched_ex", Plain, &["{rocblas_axpy_strided_batched_ex|$n|#alpha|=alpha_type|$x|=x_type|$incx|$stridex|$y|=y_type|$incy|$stridey|$batch_count|=execution_type", "{rocblas_axpy_strided_batched_ex|$n|=alpha_type|$x|=x_type|$incx|$y|=y_type|$incy|$batch_count|=execution_type"], &["& -f axpy_strided_batched_ex|'-n|$n|@alpha|'--a_type|=alpha_type|'--b_type|=x_type|'--incx|$incx|'--stride_x|$stridex|'--c_type|=y_type|'--incy|$incy|'--stride_y|$stridey|'--batch_count|$batch_count|'--compute_type|=execution_type"], &["{rocblas_axpy_strided_batched_ex|'N|$n|'a_type|=alpha_type|'b_type|=x_type|'incx|$incx|'stride_x|$stridex|'c_type|=y_type|'incy|$incy|'stride_y|$stridey|'batch_count|$batch_count|'compute_type|=execution_type"]),
    ("dot_batched_ex", Plain, &["!|$n|$x|=x_type|$incx|$y|=y_type|$incy|$batch_count|=result_type|=execution_type"], &["& -f|!-|'-n|$n|'--a_type|=x_type|'--incx|$incx|'--b_type|=y_type|'--incy|$incy|'--batch_count|$batch_count|'--c_type|=result_type|'--compute_type|=execution_type"], &["!|'N|$n|'a_type|=x_type|'incx|$incx|'b_type|=y_type|'incy|$incy|'batch_count|$batch_count|'c_type|=result_type|'compute_type|=execution_type"]),
    ("dot_ex", Plain, &["!|$n|$x|=x_type|$incx|$y|=y_type|$incy|=result_type|=execution_type"], &["& -f|!-|'-n|$n|'--a_type|=x_type|'--incx|$incx|'--b_type|=y_type|'--incy|$incy|'--c_type|=result_type|'--compute_type|=execution_type"], &["!|'N|$n|'a_type|=x_type|'incx|$incx|'b_type|=y_type|'incy|$incy|'c_type|=result_type|'compute_type|=execution_type"]),
    ("dot_strided_batched_ex", Plain, &["!|$n|$x|=x_type|$incx|$stride_x|$y|=y_type|$incy|$stride_y|$batch_count|=result_type|=execution_type"], &["& -f|!-|'-n|$n|'--a_type|=x_type|'--incx|$incx|'--stride_x|$stride_x|'--b_type|=y_type|'--incy|$incy|'--stride_y|$stride_y|'--batch_count|$batch_count|'--c_type|=result_type|'--compute_type|=execution_type"], &["!|'N|$n|'a_type|=x_type|'incx|$incx|'stride_x|$stride_x|'b_type|=y_type|'incy|$incy|'stride_y|$stride_y|'batch_count|$batch_count|'c_type|=result_type|'compute_type|=execution_type"]),
    ("geam_ex", Plain, &["'rocblas_geam_ex|$transA|$transB|$m|$n|$k|#alpha|$A|=a_type|$lda|$B|=b_type|$ldb|#beta|$C|=c_type|$ldc|$D|=d_type|$ldd|=compute_type|$geam_ex_op", "'rocblas_geam_ex|$transA|$transB|$m|$n|$k|$A|=a_type|$lda|$B|=b_type|$ldb|$C|=c_type|$ldc|$D|=d_type|$ldd|=compute_type|$geam_ex_op"], &["'./rocblas-bench -f geam_ex|'--transposeA|^trans_a|'--transposeB|^trans_b|'-m|$m|'-n|$n|'-k|$k|@alpha|'--a_type|=a_type|'--lda|$lda|'--b_type|=b_type|'--ldb|$ldb|@beta|'--c_type|=c_type|'--ldc|$ldc|'--d_type|=d_type|'--ldd|$ldd|'--compute_type|=compute_type|'--geam_ex_op|$geam_ex_op"], &["'rocblas_geam_ex|'a_type|=a_type|'b_type|=b_type|'c_type|=c_type|'d_type|=d_type|'compute_type|=compute_type|'transA|^trans_a|'transB|^trans_b|'M|$m|'N|$n|'K|$k|'alpha|?alpha|'lda|$lda|'ldb|$ldb|'beta|?beta|'ldc|$ldc|'ldd|$ldd|'geam_ex_op|$geam_ex_op", "'rocblas_geam_ex|'a_type|=a_type|'b_type|=b_type|'c_type|=c_type|'d_type|=d_type|'compute_type|=compute_type|'transA|^trans_a|'transB|^trans_b|'M|$m|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'ldd|$ldd|'geam_ex_op|$geam_ex_op"]),
    ("gemm_batched_ex", Plain, &["{rocblas_gemm_batched_ex|$trans_a|$trans_b|$m|$n|$k|#alpha|$a|=a_type|$lda|$b|=b_type|$ldb|#beta|$c|=c_type|$ldc|$d|=d_type|$ldd|$batch_count|=compute_type|$algo|$solution_index|*flags"], &["& -f gemm_batched_ex|'--transposeA|^trans_a|'--transposeB|^trans_b|'-m|$m|'-n|$n|'-k|$k|@alpha|'--a_type|=a_type|'--lda|$lda|'--b_type|=b_type|'--ldb|$ldb|@beta|'--c_type|=c_type|'--ldc|$ldc|'--d_type|=d_type|'--ldd|$ldd|'--batch_count|$batch_count|'--compute_type|=compute_type|'--algo|$algo|'--solution_index|$solution_index|'--flags|$flags"], &["{rocblas_gemm_batched_ex|'a_type|=a_type|'b_type|=b_type|'c_type|=c_type|'d_type|=d_type|'compute_type|=compute_type|'transA|^trans_a|'transB|^trans_b|'M|$m|'N|$n|'K|$k|'alpha|?alpha|'lda|$lda|'ldb|$ldb|'beta|?beta|'ldc|$ldc|'ldd|$ldd|'batch_count|$batch_count|'algo|$algo|'solution_index|$solution_index|'flags|*flags"]),
    ("gemm_ex", Plain, &["{rocblas_gemm_ex|$trans_a|$trans_b|$m|$n|$k|#alpha|$a|=a_type|$lda|$b|=b_type|$ldb|#beta|$c|=c_type|$ldc|$d|=d_type|$ldd|=compute_type|$algo|$solution_index|*flags"], &["& -f gemm_ex|'--transposeA|^trans_a|'--transposeB|^trans_b|'-m|$m|'-n|$n|'-k|$k|@alpha|'--a_type|=a_type|'--lda|$lda|'--b_type|=b_type|'--ldb|$ldb|@beta|'--c_type|=c_type|'--ldc|$ldc|'--d_type|=d_type|'--ldd|$ldd|'--compute_type|=compute_type|'--algo|$algo|'--solution_index|$solution_index|'--flags|$flags"], &["{rocblas_gemm_ex|'a_type|=a_type|'b_type|=b_type|'c_type|=c_type|'d_type|=d_type|'compute_type|=compute_type|'transA|^trans_a|'transB|^trans_b|'M|$m|'N|$n|'K|$k|'alpha|?alpha|'lda|$lda|'ldb|$ldb|'beta|?beta|'ldc|$ldc|'ldd|$ldd|'algo|$algo|'solution_index|$solution_index|'flags|*flags"]),
    ("gemm_strided_batched_ex", Plain, &["{rocblas_gemm_strided_batched_ex|$trans_a|$trans_b|$m|$n|$k|#alpha|$a|=a_type|$lda|$stride_a|$b|=b_type|$ldb|$stride_b|#beta|$c|=c_type|$ldc|$stride_c|$d|=d_type|$ldd|$stride_d|$batch_count|=compute_type|$algo|$solution_index|*flags"], &["& -f gemm_strided_batched_ex|'--transposeA|^trans_a|'--transposeB|^trans_b|'-m|$m|'-n|$n|'-k|$k|@alpha|'--a_type|=a_type|'--lda|$lda|'--stride_a|$stride_a|'--b_type|=b_type|'--ldb|$ldb|'--stride_b|$stride_b|@beta|'--c_type|=c_type|'--ldc|$ldc|'--stride_c|$stride_c|'--d_type|=d_type|'--ldd|$ldd|'--stride_d|$stride_d|'--batch_count|$batch_count|'--compute_type|=compute_type|'--algo|$algo|'--solution_index|$solution_index|'--flags|$flags"], &["{rocblas_gemm_strided_batched_ex|'a_type|=a_type|'b_type|=b_type|'c_type|=c_type|'d_type|=d_type|'compute_type|=compute_type|'transA|^trans_a|'transB|^trans_b|'M|$m|'N|$n|'K|$k|'alpha|?alpha|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'beta|?beta|'ldc|$ldc|'stride_c|$stride_c|'ldd|$ldd|'stride_d|$stride_d|'batch_count|$batch_count|'algo|$algo|'solution_index|$solution_index|'flags|*flags"]),
    ("gemmt", Batched, &["!|$uplo|$transA|$transB|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc|$batch_count"], &["& -f gemmt_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'--transposeB|^transB|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'transA|^transA|'--transposeB|^transB|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc|'batch_count|$batch_count"]),
    ("gemmt", Plain, &["!|$uplo|$transA|$transB|$n|$k|#alpha|$A|$lda|$B|$ldb|#beta|$C|$ldc"], &["'ROCBLAS_API_BENCH -f gemmt -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'--transposeB|^transB|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--ldb|$ldb|@beta|'--ldc|$ldc"], &["!|'uplo|^uplo|'--transposeA|^transA|'--transposeB|^transB|'N|$n|'K|$k|'lda|$lda|'ldb|$ldb|'ldc|$ldc"]),
    ("gemmt", Strided, &["!|$uplo|$transA|$transB|$n|$k|#alpha|$A|$lda|$stride_a|$B|$ldb|$stride_b|#beta|$C|$ldc|$stride_c|$batch_count"], &["& -f gemmt_strided_batched -r|%alpha|'--uplo|^uplo|'--transposeA|^transA|'--transposeB|^transB|'-n|$n|'-k|$k|@alpha|'--lda|$lda|'--stride_a|$stride_a|'--ldb|$ldb|'--stride_b|$stride_b|@beta|'--ldc|$ldc|'--stride_c|$stride_c|'--batch_count|$batch_count"], &["!|'uplo|^uplo|'--transposeA|^transA|'--transposeB|^transB|'N|$n|'K|$k|'lda|$lda|'stride_a|$stride_a|'ldb|$ldb|'stride_b|$stride_b|'ldc|$ldc|'stride_c|$stride_c|'batch_count|$batch_count"]),
    ("nrm2_batched_ex", Plain, &["{nrm2_batched_ex|$n|$x|=x_type|$incx|=result_type|$batch_count|=execution_type"], &["& -f nrm2_batched_ex|'-n|$n|'--incx|$incx|'--batch_count|$batch_count|+x_type,result_type,execution_type"], &["{nrm2_batched_ex|'N|$n|'a_type|=x_type|'incx|$incx|'b_type|=result_type|'batch_count|$batch_count|'compute_type|=execution_type"]),
    ("nrm2_ex", Plain, &["{nrm2_ex|$n|$x|=x_type|$incx|=result_type|=execution_type"], &["& -f nrm2_ex|'-n|$n|'--incx|$incx|+x_type,result_type,execution_type"], &["{nrm2_ex|'N|$n|'a_type|=x_type|'incx|$incx|'b_type|=result_type|'compute_type|=execution_type"]),
    ("nrm2_strided_batched_ex", Plain, &["{nrm2_strided_batched_ex|$n|$x|=x_type|$incx|$stride_x|=result_type|$batch_count|=execution_type"], &["& -f nrm2_strided_batched_ex|'-n|$n|'--incx|$incx|'--stride_x|$stride_x|'--batch_count|$batch_count|+x_type,result_type,execution_type"], &["{nrm2_strided_batched_ex|'N|$n|'a_type|=x_type|'incx|$incx|'stride_x|$stride_x|'b_type|=result_type|'batch_count|$batch_count|'compute_type|=execution_type"]),
    ("rot_batched_ex", Plain, &["{rocblas_rot_batched_ex|$n|$x|=x_type|$incx|$y|=y_type|$incy|$c|$s|=cs_type|$batch_count|=execution_type"], &["&-f rot_batched_ex --a_type|=x_type|'--b_type|=y_type|'--c_type|=cs_type|'--compute_type|=execution_type|'-n|$n|'--incx|$incx|'--incy|$incy|'--batch_count|$batch_count"], &["{rocblas_rot_batched_ex|'N|$n|'a_type|=x_type|'incx|$incx|'b_type|=y_type|'incy|$incy|'c_type|=cs_type|'batch_count|$batch_count|'compute_type|=execution_type"]),
    ("rot_ex", Plain, &["{rocblas_rot_ex|$n|$x|=x_type|$incx|$y|=y_type|$incy|$c|$s|=cs_type|=execution_type"], &["&-f rot_ex --a_type|=x_type|'--b_type|=y_type|'--c_type|=cs_type|'--compute_type|=execution_type|'-n|$n|'--incx|$incx|'--incy|$incy"], &["{rocblas_rot_ex|'N|$n|'a_type|=x_type|'incx|$incx|'b_type|=y_type|'incy|$incy|'c_type|=cs_type|'compute_type|=execution_type"]),
    ("rot_strided_batched_ex", Plain, &["{rocblas_rot_strided_batched_ex|$n|$x|=x_type|$incx|$stride_x|$y|=y_type|$incy|$stride_y|$c|$s|=cs_type|$batch_count|=execution_type"], &["&-f rot_strided_batched_ex --a_type|=x_type|'--b_type|=y_type|'--c_type|=cs_type|'--compute_type|=execution_type|'-n|$n|'--incx|$incx|'--stride_x|$stride_x|'--incy|$incy|'--stride_y|$stride_y|'--batch_count|$batch_count"], &["{rocblas_rot_strided_batched_ex|'N|$n|'a_type|=x_type|'incx|$incx|'stride_x|$stride_x|'b_type|=y_type|'incy|$incy|'stride_y|$stride_y|'c_type|=cs_type|'batch_count|$batch_count|'compute_type|=execution_type"]),
    ("scal_batched_ex", Plain, &["{rocblas_scal_batched_ex|$n|#alpha|=alpha_type|$x|=x_type|$incx|$batch_count|=execution_type", "{rocblas_scal_batched_ex|$n|=alpha_type|$x|=x_type|$incx|$batch_count|=execution_type"], &["& -f scal_batched_ex|'-n|$n|@alpha|'--incx|$incx|'--batch_count|$batch_count|+alpha_type,x_type,execution_type"], &["{rocblas_scal_batched_ex|'N|$n|'a_type|=alpha_type|'b_type|=x_type|'incx|$incx|'batch_count|$batch_count|'compute_type|=execution_type"]),
    ("scal_ex", Plain, &["{rocblas_scal_ex|$n|#alpha|=alpha_type|$x|=x_type|$incx|=execution_type", "{rocblas_scal_ex|$n|=alpha_type|$x|=x_type|$incx|=execution_type"], &["& -f scal_ex|'-n|$n|@alpha|'--incx|$incx|+alpha_type,x_type,execution_type"], &["{rocblas_scal_ex|'N|$n|'a_type|=alpha_type|'b_type|=x_type|'incx|$incx|'compute_type|=execution_type"]),
    ("scal_strided_batched_ex", Plain, &["{rocblas_scal_strided_batched_ex|$n|#alpha|=alpha_type|$x|=x_type|$incx|$stridex|$batch_count|=execution_type", "{rocblas_scal_strided_batched_ex|$n|=alpha_type|$x|=x_type|$incx|$stridex|$batch_count|=execution_type"], &["& -f scal_strided_batched_ex|'-n|$n|@alpha|'--incx|$incx|'--stride_x|$stridex|'--batch_count|$batch_count|+alpha_type,x_type,execution_type"], &["{rocblas_scal_strided_batched_ex|'N|$n|'a_type|=alpha_type|'b_type|=x_type|'incx|$incx|'stride_x|$stridex|'batch_count|$batch_count|'compute_type|=execution_type"]),
    ("syrk_ex", Plain, &["{rocblas_syrk_ex|$uplo|$transA|$n|$k|#alpha|$A|=a_type|$lda|#beta|$C|=c_type|$ldc|=execution_type"], &["& -f syrk_ex|'--uplo|^uplo|'--transposeA|^transA|'-n|$n|'-k|$k|@alpha|'--a_type|=a_type|'--lda|$lda|@beta|'--c_type|=c_type|'--ldc|$ldc|'--compute_type|=execution_type"], &["{rocblas_syrk_ex|'a_type|=a_type|'c_type|=c_type|'compute_type|=execution_type|'transA|^transA|'N|$n|'K|$k|'alpha|?alpha|'lda|$lda|'beta|?beta|'ldc|$ldc"]),
];
