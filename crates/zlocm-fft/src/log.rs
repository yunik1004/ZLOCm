//! rocFFT's logging layers (projects/rocfft/library/src/auxiliary.cpp:84-146 and include/logging.h of ROCm 7.2.4):
//! `rocfft_setup` reads `ROCFFT_LAYER` (a number in C's `strtol` base 0) and opens each enabled layer's file from
//! its `ROCFFT_LOG_*_PATH` (created, truncated, appended to), the layer writing to standard error without one;
//! `rocfft_cleanup` turns the layers off and closes the files.
//!
//! Layers zlocm writes as rocFFT does: trace (1), a line per API call with its arguments, comma separated
//! (`log_trace`), its own and those hipFFT makes, and bench (2), the `rocfft-bench --token` command line of each plan
//! created (`rocfft_bench_command`, plan.cpp:755-804). The other layers (profile 4, plan 8, kernelio 16, rtc 32,
//! tuning 64, graph 128) describe rocFFT's kernel tree: ROCm's own library beside zlocm's (`real`) writes them for
//! the plan it makes of each of zlocm's, and for the executions it runs; without it they open their files and stay
//! empty.

use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

pub const TRACE: u32 = 1;
pub const BENCH: u32 = 2;

static MODE: AtomicU32 = AtomicU32::new(0);

/// Each layer's file, by bit; none writes to standard error.
static FILES: Mutex<[Option<File>; 8]> = Mutex::new([const { None }; 8]);

const PATHS: [&str; 8] = [
    "ROCFFT_LOG_TRACE_PATH",
    "ROCFFT_LOG_BENCH_PATH",
    "ROCFFT_LOG_PROFILE_PATH",
    "ROCFFT_LOG_PLAN_PATH",
    "ROCFFT_LOG_KERNELIO_PATH",
    "ROCFFT_LOG_RTC_PATH",
    "ROCFFT_LOG_TUNING_PATH",
    "ROCFFT_LOG_GRAPH_PATH",
];

/// C's `strtol(s, 0, 0)` as an unsigned layer mask: leading space, a sign, `0x` hexadecimal or `0` octal, digits up
/// to the first other character.
pub fn strtol(s: &str) -> u32 {
    let s = s.trim_start();
    let (negative, s) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let (radix, digits) = if (s.starts_with("0x") || s.starts_with("0X"))
        && s[2..].chars().next().is_some_and(|c| c.is_ascii_hexdigit())
    {
        (16, &s[2..])
    } else if s.starts_with('0') {
        (8, s)
    } else {
        (10, s)
    };
    let mut v: i64 = 0;
    for c in digits.chars() {
        let Some(d) = c.to_digit(radix) else { break };
        v = v.saturating_mul(radix as i64).saturating_add(d as i64);
    }
    (if negative { -v } else { v }) as u32
}

/// `rocfft_setup`'s part: the layers of `ROCFFT_LAYER` on, their files open.
pub fn setup() {
    let Ok(layer) = std::env::var("ROCFFT_LAYER") else { return };
    if layer.is_empty() {
        return;
    }
    let mode = strtol(&layer);
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    // With ROCm's own library beside zlocm's (`real`), its layers but trace and bench are its own, files included.
    let own = if crate::real::lib().is_some() { TRACE | BENCH } else { u32::MAX };
    for (bit, var) in PATHS.iter().enumerate() {
        if mode & own & (1 << bit) == 0 {
            continue;
        }
        if let Some(path) = std::env::var_os(var).filter(|p| !p.is_empty()) {
            // rocFFT's `OPEN`: O_WRONLY | O_CREAT | O_TRUNC | O_APPEND, mode 0644.
            let opened = File::create(&path).and_then(|_| OpenOptions::new().append(true).open(&path));
            if let Ok(f) = opened {
                files[bit] = Some(f);
            }
        }
    }
    MODE.store(mode, Ordering::Relaxed);
}

/// `rocfft_cleanup`'s part: the layers off, their files closed.
pub fn cleanup() {
    MODE.store(0, Ordering::Relaxed);
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.iter_mut().for_each(|f| *f = None);
}

pub fn enabled(layer: u32) -> bool {
    MODE.load(Ordering::Relaxed) & layer != 0
}

/// Writes `line` to the layer's file, or standard error.
fn write(layer: u32, line: &str) {
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    match &mut files[layer.trailing_zeros() as usize] {
        Some(f) => {
            let _ = f.write_all(line.as_bytes());
        }
        None => {
            let _ = std::io::stderr().lock().write_all(line.as_bytes());
        }
    }
}

/// `log_trace`: the values (the function's name, then each argument's name and value) comma separated.
pub fn trace(values: impl FnOnce() -> Vec<String>) {
    if enabled(TRACE) {
        write(TRACE, &(values().join(",") + "\n"));
    }
}

/// A line of text on the trace layer (rocFFT's failure messages).
pub fn trace_text(text: &str) {
    if enabled(TRACE) {
        write(TRACE, &format!("{text}\n"));
    }
}

/// `log_bench`: a line.
pub fn bench(line: impl FnOnce() -> String) {
    if enabled(BENCH) {
        write(BENCH, &(line() + "\n"));
    }
}

/// A pointer as C++'s `ostream` prints it: `0` for null, else hexadecimal with `0x`.
pub fn ptr<T>(p: *const T) -> String {
    if p.is_null() { "0".into() } else { format!("{:#x}", p as usize) }
}

/// rocFFT's `std::pair<const size_t*, size_t>` output: `[a,b,c]`, `[]` for null.
pub fn array(p: *const usize, n: usize) -> String {
    // SAFETY: the caller's array of `n` values, as rocFFT reads it.
    let values = unsafe { crate::rocfft::slice(p, n) };
    format!("[{}]", values.iter().map(usize::to_string).collect::<Vec<_>>().join(","))
}

/// rocFFT's `double` output: `%.4g`, with `.0` appended when there is no point or exponent.
pub fn double(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x < 0.0 { "-inf" } else { "inf" }.into();
    }
    let mut s = g4(x);
    if !s.contains(['.', 'e', 'E']) {
        s.push_str(".0");
    }
    s
}

/// C's `%.4g`.
fn g4(x: f64) -> String {
    if x == 0.0 {
        return if x.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let sci = format!("{x:.3e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let trim = |s: &str| -> String {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() }
    };
    if !(-4..4).contains(&exp) {
        let mut out = trim(mantissa);
        let _ = write!(out, "e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs());
        out
    } else {
        trim(&format!("{:.*}", (3 - exp) as usize, x))
    }
}

pub fn transform_type(t: u32) -> &'static str {
    ["complex_forward", "complex_inverse", "real_forward", "real_inverse"].get(t as usize).copied().unwrap_or("")
}

pub fn precision(p: u32) -> &'static str {
    ["single", "double", "half"].get(p as usize).copied().unwrap_or("")
}

pub fn placement(p: u32) -> &'static str {
    ["inplace", "notinplace"].get(p as usize).copied().unwrap_or("")
}

pub fn array_type(a: u32) -> &'static str {
    ["complex_interleaved", "complex_planar", "real", "hermitian_interleaved", "hermitian_planar", "unset"]
        .get(a as usize)
        .copied()
        .unwrap_or("")
}

/// The bench token's array type (`fft_params::token`, shared/fft_params.h:1081-1103).
fn token_array(a: u32) -> &'static str {
    ["CI", "CP", "R", "HI", "HP"].get(a as usize).copied().unwrap_or("UN")
}

/// `rocfft_bench_command` (projects/rocfft/library/src/plan.cpp:755-804, `fft_params::token` of
/// shared/fft_params.h:1024-1201): the plan's parameters slowest first. As rocFFT's, each field's bricks past the
/// first `fields` (the count of fields) keep `fft_brick`'s defaults: empty coordinates on device 0.
pub fn bench_command(plan: &crate::transform::Plan) -> String {
    let d = &plan.desc;
    let sizes = |v: &mut String, values: &mut dyn Iterator<Item = usize>| {
        values.for_each(|x| {
            let _ = write!(v, "_{x}");
        })
    };
    let mut t = String::from("rocfft-bench --token ");
    t += &format!("{}_len", transform_type(plan.kind));
    sizes(&mut t, &mut plan.lengths.iter().rev().copied());
    t += &format!("_{}_", precision(plan.precision));
    t += if plan.placement == 0 { "ip_" } else { "op_" };
    let _ = write!(t, "batch_{}", plan.batch);
    let fields = |t: &mut String, tag: &str, fields: &[crate::transform::Field]| {
        for f in fields {
            *t += tag;
            for (i, b) in f.bricks.iter().enumerate() {
                *t += "_brick_lower";
                if i < fields.len() {
                    sizes(t, &mut b.lower.iter().rev().copied());
                    *t += "_upper";
                    sizes(t, &mut b.upper.iter().rev().copied());
                    *t += "_stride";
                    sizes(t, &mut b.stride.iter().rev().copied());
                    let _ = write!(t, "_dev_{}", b.device);
                } else {
                    *t += "_upper_stride_dev_0";
                }
            }
        }
    };
    if d.in_fields.is_empty() {
        t += "_istride";
        sizes(&mut t, &mut d.in_strides.iter().rev().copied());
        let _ = write!(t, "_{}", token_array(d.in_array));
    } else {
        fields(&mut t, "_ifield", &d.in_fields);
    }
    if d.out_fields.is_empty() {
        t += "_ostride";
        sizes(&mut t, &mut d.out_strides.iter().rev().copied());
        let _ = write!(t, "_{}", token_array(d.out_array));
    } else {
        fields(&mut t, "_ofield", &d.out_fields);
    }
    if d.in_fields.is_empty() {
        let _ = write!(t, "_idist_{}", d.in_dist);
    }
    if d.out_fields.is_empty() {
        let _ = write!(t, "_odist_{}", d.out_dist);
    }
    if d.in_fields.is_empty() {
        t += "_ioffset";
        sizes(&mut t, &mut d.in_offset.iter().copied());
    }
    if d.out_fields.is_empty() {
        t += "_ooffset";
        sizes(&mut t, &mut d.out_offset.iter().copied());
    }
    if d.scale != 1.0 {
        t += "_scale";
    }
    t
}

/// rocFFT's trace lines of its API calls, by the function's arguments (zlocm's rocFFT entry points, and its hipFFT's
/// calls into rocFFT's model where hipFFT calls rocFFT's API).
pub mod calls {
    use super::{array, array_type, double, placement, precision, ptr, trace, transform_type};
    use std::ffi::c_void;

    type P = *const c_void;

    fn line(name: &str, pairs: Vec<(&str, String)>) -> Vec<String> {
        std::iter::once(name.to_string()).chain(pairs.into_iter().flat_map(|(n, v)| [n.to_string(), v])).collect()
    }

    pub fn setup() {
        trace(|| vec!["rocfft_setup".into()]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn plan_create(
        plan: P,
        place: u32,
        kind: u32,
        prec: u32,
        dimensions: usize,
        lengths: *const usize,
        batch: usize,
        description: P,
    ) {
        trace(|| {
            let lengths = if dimensions <= 3 { array(lengths, dimensions) } else { "[]".into() };
            line(
                "rocfft_plan_create",
                vec![
                    ("plan", ptr(plan)),
                    ("placement", placement(place).into()),
                    ("transform_type", transform_type(kind).into()),
                    ("precision", precision(prec).into()),
                    ("dimensions", dimensions.to_string()),
                    ("lengths", lengths),
                    ("number_of_transforms", batch.to_string()),
                    ("description", ptr(description)),
                ],
            )
        });
    }

    pub fn plan_destroy(plan: P) {
        trace(|| line("rocfft_plan_destroy", vec![("plan", ptr(plan))]));
    }

    pub fn work_buffer_size(plan: P, size: *const usize, value: usize) {
        trace(|| {
            let pairs = vec![("plan", ptr(plan)), ("size_in_bytes ptr", ptr(size)), ("val", value.to_string())];
            line("rocfft_plan_get_work_buffer_size", pairs)
        });
    }

    pub fn execute(plan: P, input: P, output: P, info: P) {
        trace(|| {
            let pairs =
                vec![("plan", ptr(plan)), ("in_buffer", ptr(input)), ("out_buffer", ptr(output)), ("info", ptr(info))];
            line("rocfft_execute", pairs)
        });
    }

    pub fn description_create(d: P) {
        trace(|| line("rocfft_plan_description_create", vec![("description", ptr(d))]));
    }

    pub fn description_destroy(d: P) {
        trace(|| line("rocfft_plan_description_destroy", vec![("description", ptr(d))]));
    }

    pub fn scale_factor(d: P, scale: f64) {
        trace(|| {
            line("rocfft_plan_description_set_scale_factor", vec![("description", ptr(d)), ("scale", double(scale))])
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn data_layout(
        d: P,
        in_array: u32,
        out_array: u32,
        in_offsets: *const usize,
        out_offsets: *const usize,
        in_strides_size: usize,
        in_strides: *const usize,
        in_distance: usize,
        out_strides_size: usize,
        out_strides: *const usize,
        out_distance: usize,
    ) {
        trace(|| {
            let offsets = |a: u32| if crate::transform::is_planar(a) { 2 } else { 1 };
            line(
                "rocfft_plan_description_set_data_layout",
                vec![
                    ("description", ptr(d)),
                    ("in_array_type", array_type(in_array).into()),
                    ("out_array_type", array_type(out_array).into()),
                    ("in_offsets", array(in_offsets, offsets(in_array))),
                    ("out_offsets", array(out_offsets, offsets(out_array))),
                    ("in_strides", array(in_strides, in_strides_size)),
                    ("in_distance", in_distance.to_string()),
                    ("out_strides", array(out_strides, out_strides_size)),
                    ("out_distance", out_distance.to_string()),
                ],
            )
        });
    }

    pub fn set_comm(d: P, comm_type: u32, handle: P) {
        trace(|| {
            let pairs =
                vec![("description", ptr(d)), ("comm_type", comm_type.to_string()), ("comm_handle", ptr(handle))];
            line("rocfft_plan_description_set_comm", pairs)
        });
    }

    pub fn add_field(input: bool, d: P, f: P) {
        let name = if input { "rocfft_plan_description_add_infield" } else { "rocfft_plan_description_add_outfield" };
        trace(|| line(name, vec![("description", ptr(d)), ("field", ptr(f))]));
    }

    pub fn field_create(f: P) {
        trace(|| line("rocfft_field_create", vec![("field", ptr(f))]));
    }

    pub fn field_destroy(f: P) {
        trace(|| line("rocfft_field_destroy", vec![("field", ptr(f))]));
    }

    pub fn add_brick(f: P, b: P) {
        trace(|| line("rocfft_field_add_brick", vec![("field", ptr(f)), ("brick", ptr(b))]));
    }

    pub fn brick_create(b: P, lower: *const usize, upper: *const usize, stride: *const usize, dim: usize, device: i32) {
        trace(|| {
            line(
                "rocfft_brick_create",
                vec![
                    ("brick", ptr(b)),
                    ("field_lower", array(lower, dim)),
                    ("field_upper", array(upper, dim)),
                    ("brick_stride", array(stride, dim)),
                    ("dim", dim.to_string()),
                    ("deviceID", device.to_string()),
                ],
            )
        });
    }

    pub fn brick_destroy(b: P) {
        trace(|| line("rocfft_brick_destroy", vec![("brick", ptr(b))]));
    }

    pub fn info_create(i: P) {
        trace(|| line("rocfft_execution_info_create", vec![("info", ptr(i))]));
    }

    pub fn info_destroy(i: P) {
        trace(|| line("rocfft_execution_info_destroy", vec![("info", ptr(i))]));
    }

    pub fn work_buffer(i: P, w: P, bytes: usize) {
        trace(|| {
            let pairs = vec![("info", ptr(i)), ("work_buffer", ptr(w)), ("size_in_bytes", bytes.to_string())];
            line("rocfft_execution_info_set_work_buffer", pairs)
        });
    }

    pub fn stream(i: P, s: P) {
        trace(|| line("rocfft_execution_info_set_stream", vec![("info", ptr(i)), ("stream", ptr(s))]));
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-fft/log.rs"]
mod tests;
