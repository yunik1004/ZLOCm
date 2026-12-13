//! rocSOLVER's multi-level logger (rocsolver_logger.hpp / .cpp), configured by rocsolver_log_* and ROCSOLVER_LAYER,
//! ROCSOLVER_LEVELS and ROCSOLVER_LOG_{TRACE,BENCH,PROFILE}_PATH / ROCSOLVER_LOG_PATH.
//!
//! A typed function logs as rocSOLVER's ROCSOLVER_ENTER_TOP does: a rocsolver-bench line with its arguments (bench
//! mode), an ENTER / EXIT trace tree (trace mode). Its level-1 entry is the template the function calls, with the
//! arguments its ROCSOLVER_ENTER names (`logtab`, generated from rocSOLVER's sources). Deeper levels are the internal
//! calls a routine logs with [`logged!`](crate::logged) where rocSOLVER's ROCSOLVER_ENTER, ROCBLAS_ENTER and
//! ROCSOLVER_LAUNCH_KERNEL log them (rocSOLVER's names and arguments): the trace shows them down to the maximum
//! level, the profile nests them under their callers, each timed on the handle's stream by events and waited for at
//! the function's exit (rocSOLVER's asynchronous logger). A routine not instrumented logs its level-1 entry alone.

use crate::Status;
use std::io::Write;
use std::sync::Mutex;
use zlocm_cuda::{CUDA_SUCCESS, CUevent, CUstream, driver};
use zlocm_rocsolver_sys::rocblas_status_::*;
use zlocm_rocsolver_sys::*;

mod logtab;

/// A value of a logged argument list: the function's parameter of that name, or a constant.
#[derive(Clone, Copy, Debug)]
pub enum LogVal {
    P(&'static str),
    C(&'static str),
}

/// A scalar argument of a typed function, as the entry point passes it.
#[derive(Clone, Copy, Debug)]
pub enum Arg {
    Int(i64),
    Real(f64),
    Single(f32),
    Ptr(usize),
}

/// An argument named: (parameter, C type, value).
pub type Named = (&'static str, &'static str, Arg);

/// rocsolver_layer_mode bits.
const TRACE: u32 = 1;
const BENCH: u32 = 2;
const PROFILE: u32 = 4;

/// The ex layer bit of kernel launches (rocblas_layer_mode_ex_log_kernel).
const KERNEL: u32 = 16;

/// A profile entry (rocsolver_profile_entry): its level, calls, total time and nested calls in first-call order.
#[derive(Default)]
struct Prof {
    level: usize,
    calls: u64,
    us: f64,
    nested: Option<Vec<(String, Prof)>>,
}

fn prof_entry<'a>(map: &'a mut Vec<(String, Prof)>, name: &str) -> &'a mut Prof {
    let i = match map.iter().position(|p| p.0 == name) {
        Some(i) => i,
        None => {
            map.push((name.to_string(), Prof::default()));
            map.len() - 1
        }
    };
    &mut map[i].1
}

/// append_profile: each entry indented by its level, with the time of its nested calls, those down to `max_levels`.
fn append_profile(s: &mut String, map: &[(String, Prof)], max_levels: usize) {
    for (name, e) in map {
        let indent = 4 * e.level.saturating_sub(1);
        *s += &format!("{:indent$}{name}: Calls: {}, Total Time: {:.3} ms", "", e.calls, e.us * 1e-3);
        match &e.nested {
            Some(n) => {
                let inner: f64 = n.iter().map(|x| x.1.us).sum();
                *s += &format!(" (in nested functions: {:.3} ms)\n", inner * 1e-3);
                if e.level < max_levels {
                    append_profile(s, n, max_levels);
                }
            }
            None => s.push('\n'),
        }
    }
}

struct Logger {
    layer: u32,
    max_levels: i32,
    trace: Box<dyn Write + Send>,
    bench: Box<dyn Write + Send>,
    profile: Box<dyn Write + Send>,
    /// The profile: the level-1 entries in the order they first ran, their nested calls under them.
    prof: Vec<(String, Prof)>,
}

static LOGGER: Mutex<Option<Logger>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<Logger>> {
    LOGGER.lock().unwrap_or_else(|e| e.into_inner())
}

/// rocBLAS's version string, when the loaded rocBLAS has one.
fn rocblas_version() -> String {
    type F = unsafe extern "C" fn(*mut std::ffi::c_char, usize) -> u32;
    let lib = libloading::os::unix::Library::this();
    // SAFETY: rocBLAS's function of that name and signature, given a buffer of its length.
    unsafe {
        let Ok(f) = lib.get::<F>(b"rocblas_get_version_string\0") else { return String::new() };
        let mut buf = [0u8; 256];
        if f(buf.as_mut_ptr().cast(), buf.len()) != rocblas_status_success {
            return String::new();
        }
        std::ffi::CStr::from_bytes_until_nul(&buf).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// open_log_stream: the file the variable (or ROCSOLVER_LOG_PATH) names, headed by the versions, else stderr.
fn stream(var: &str) -> Option<Box<dyn Write + Send>> {
    match std::env::var(var).or_else(|_| std::env::var("ROCSOLVER_LOG_PATH")) {
        Ok(path) => {
            let mut f = std::fs::File::create(path).ok()?;
            let v = crate::imp::aux::VERSION;
            write!(f, "ROCSOLVER LOG FILE\nrocSOLVER Version: {v}\nrocBLAS Version: {}\n", rocblas_version()).ok()?;
            Some(Box::new(f))
        }
        Err(_) => Some(Box::new(std::io::stderr())),
    }
}

/// strtol(value, 0, 0): decimal, 0x hexadecimal or 0 octal.
fn env_num(var: &str) -> Result<Option<i64>, ()> {
    let Ok(v) = std::env::var(var) else { return Ok(None) };
    let v = v.trim();
    let (neg, v) = v.strip_prefix('-').map_or((false, v), |r| (true, r));
    let parsed = if let Some(h) = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        i64::from_str_radix(h, 16)
    } else if v.len() > 1 && v.starts_with('0') {
        i64::from_str_radix(&v[1..], 8)
    } else {
        v.parse()
    };
    parsed.map(|x| Some(if neg { -x } else { x })).map_err(|_| ())
}

pub fn begin() -> Status {
    let mut l = lock();
    if l.is_some() {
        return rocblas_status_internal_error;
    }
    let layer = match env_num("ROCSOLVER_LAYER") {
        Ok(Some(v)) if (0..=u32::MAX as i64).contains(&v) => v as u32,
        Ok(None) => 0,
        _ => return rocblas_status_internal_error,
    };
    let max_levels = match env_num("ROCSOLVER_LEVELS") {
        Ok(Some(v)) if (1..=i32::MAX as i64).contains(&v) => v as i32,
        Ok(None) => 1,
        _ => return rocblas_status_internal_error,
    };
    let (Some(trace), Some(bench), Some(profile)) =
        (stream("ROCSOLVER_LOG_TRACE_PATH"), stream("ROCSOLVER_LOG_BENCH_PATH"), stream("ROCSOLVER_LOG_PROFILE_PATH"))
    else {
        return rocblas_status_internal_error;
    };
    *l = Some(Logger { layer, max_levels, trace, bench, profile, prof: Vec::new() });
    rocblas_status_success
}

/// append_profile and its header, when profiling and there is something to print.
fn write_profile(l: &mut Logger) {
    if l.layer & PROFILE == 0 || l.prof.is_empty() {
        return;
    }
    let mut s = String::new();
    append_profile(&mut s, &l.prof, l.max_levels.max(1) as usize);
    let _ = write!(l.profile, "------- PROFILE -------\n{s}\n");
    let _ = l.profile.flush();
}

pub fn end() -> Status {
    let mut l = lock();
    match l.as_mut() {
        Some(lg) => {
            write_profile(lg);
            *l = None;
            rocblas_status_success
        }
        None => rocblas_status_internal_error,
    }
}

/// Runs f on the active logger: internal_error without one.
fn with(f: impl FnOnce(&mut Logger) -> Status) -> Status {
    match lock().as_mut() {
        Some(l) => f(l),
        None => rocblas_status_internal_error,
    }
}

pub fn set_layer_mode(layer: u32) -> Status {
    with(|l| {
        l.layer = layer;
        rocblas_status_success
    })
}

pub fn set_max_levels(max_levels: i32) -> Status {
    with(|l| {
        if max_levels < 1 {
            return rocblas_status_invalid_value;
        }
        l.max_levels = max_levels;
        rocblas_status_success
    })
}

pub fn restore_defaults() -> Status {
    with(|l| {
        l.layer = 0;
        l.max_levels = 1;
        rocblas_status_success
    })
}

pub fn write_profile_now(clear: bool) -> Status {
    with(|l| {
        write_profile(l);
        if clear && l.layer & PROFILE != 0 {
            l.prof.clear();
        }
        rocblas_status_success
    })
}

/// is_logging_enabled: a logger in trace, bench or profile mode.
pub fn enabled() -> bool {
    lock().as_ref().is_some_and(|l| l.layer & (TRACE | BENCH | PROFILE) != 0)
}

/// fmt's `{}` of a floating-point value: the shortest digits that read back, fixed unless the decimal exponent is
/// below -4 or at least 16, the exponent with a sign and two digits at least.
fn fmt_float(x: f64, single: bool) -> String {
    if !x.is_finite() {
        return if x.is_nan() {
            "nan".into()
        } else if x > 0.0 {
            "inf".into()
        } else {
            "-inf".into()
        };
    }
    let e = if single { format!("{:e}", x as f32) } else { format!("{x:e}") };
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if x == 0.0 || (-4..16).contains(&exp) {
        return if single { format!("{}", x as f32) } else { format!("{x}") };
    }
    let sign = if exp < 0 { '-' } else { '+' };
    format!("{mant}e{sign}{:02}", exp.abs())
}

/// rocsolver_logvalue's printing: rocBLAS's enumerations as rocsolver-bench's letters, numbers as fmt prints them.
fn fmt_arg(ty: &str, a: Arg) -> String {
    let v = match a {
        Arg::Int(v) => v,
        Arg::Real(x) => return fmt_float(x, false),
        Arg::Single(x) => return fmt_float(x as f64, true),
        Arg::Ptr(p) => return format!("{p:#x}"),
    };
    let u = v as u32;
    let c = match ty {
        "rocblas_operation" => match u {
            rocblas_operation_::rocblas_operation_none => 'N',
            rocblas_operation_::rocblas_operation_transpose => 'T',
            rocblas_operation_::rocblas_operation_conjugate_transpose => 'C',
            _ => '\0',
        },
        "rocblas_fill" => match u {
            rocblas_fill_::rocblas_fill_upper => 'U',
            rocblas_fill_::rocblas_fill_lower => 'L',
            rocblas_fill_::rocblas_fill_full => 'F',
            _ => '\0',
        },
        "rocblas_diagonal" => match u {
            rocblas_diagonal_::rocblas_diagonal_unit => 'U',
            rocblas_diagonal_::rocblas_diagonal_non_unit => 'N',
            _ => '\0',
        },
        "rocblas_side" => match u {
            rocblas_side_::rocblas_side_left => 'L',
            rocblas_side_::rocblas_side_right => 'R',
            rocblas_side_::rocblas_side_both => 'B',
            _ => '\0',
        },
        "rocblas_direct" => match u {
            rocblas_direct_::rocblas_forward_direction => 'F',
            rocblas_direct_::rocblas_backward_direction => 'B',
            _ => '\0',
        },
        "rocblas_pivot" => match u {
            rocblas_pivot_::rocblas_pivot_variable => 'V',
            rocblas_pivot_::rocblas_pivot_top => 'T',
            rocblas_pivot_::rocblas_pivot_bottom => 'B',
            _ => '\0',
        },
        "rocblas_storev" => match u {
            rocblas_storev_::rocblas_column_wise => 'C',
            rocblas_storev_::rocblas_row_wise => 'R',
            _ => '\0',
        },
        "rocblas_workmode" => match u {
            rocblas_workmode_::rocblas_outofplace => 'O',
            rocblas_workmode_::rocblas_inplace => 'I',
            _ => '\0',
        },
        "rocblas_svect" => match u {
            rocblas_svect_::rocblas_svect_all => 'A',
            rocblas_svect_::rocblas_svect_singular => 'S',
            rocblas_svect_::rocblas_svect_overwrite => 'O',
            rocblas_svect_::rocblas_svect_none => 'N',
            _ => '\0',
        },
        "rocblas_srange" => match u {
            rocblas_srange_::rocblas_srange_all => 'A',
            rocblas_srange_::rocblas_srange_value => 'V',
            rocblas_srange_::rocblas_srange_index => 'I',
            _ => '\0',
        },
        "rocblas_evect" => match u {
            rocblas_evect_::rocblas_evect_original => 'V',
            rocblas_evect_::rocblas_evect_tridiagonal => 'I',
            rocblas_evect_::rocblas_evect_none => 'N',
            _ => '\0',
        },
        "rocblas_eform" => match u {
            rocblas_eform_::rocblas_eform_ax => '1',
            rocblas_eform_::rocblas_eform_abx => '2',
            rocblas_eform_::rocblas_eform_bax => '3',
            _ => '\0',
        },
        "rocblas_erange" => match u {
            rocblas_erange_::rocblas_erange_all => 'A',
            rocblas_erange_::rocblas_erange_value => 'V',
            rocblas_erange_::rocblas_erange_index => 'I',
            _ => '\0',
        },
        "rocblas_eorder" => match u {
            rocblas_eorder_::rocblas_eorder_blocks => 'B',
            rocblas_eorder_::rocblas_eorder_entire => 'E',
            _ => '\0',
        },
        "rocblas_esort" => match u {
            rocblas_esort_::rocblas_esort_none => 'N',
            rocblas_esort_::rocblas_esort_ascending => 'A',
            _ => '\0',
        },
        _ => return v.to_string(),
    };
    c.to_string()
}

/// The values of a logged argument list, from the call's named arguments.
fn values(list: &'static [(&'static str, LogVal)], args: &[Named]) -> Vec<(&'static str, String)> {
    list.iter()
        .map(|&(key, v)| {
            let s = match v {
                LogVal::C(c) => c.to_string(),
                LogVal::P(p) => match args.iter().find(|a| a.0 == p) {
                    Some(&(_, ty, a)) => fmt_arg(ty, a),
                    None => String::new(),
                },
            };
            (key, s)
        })
        .collect()
}

/// The table's entry of a typed function: its single precision, 32-bit name's.
fn entry(name: &str) -> Option<&'static logtab::Entry> {
    let base = name.strip_suffix("_64").unwrap_or(name);
    let rest = base.strip_prefix("rocsolver_")?;
    let mut key = String::from("rocsolver_");
    let mut chars = rest.chars();
    key.push(match chars.next()? {
        'd' => 's',
        'z' => 'c',
        c => c,
    });
    key.push_str(chars.as_str());
    logtab::TABLE.binary_search_by(|e| e.0.cmp(&key)).ok().map(|i| &logtab::TABLE[i])
}

/// A function's call in progress, between its ROCSOLVER_ENTER_TOP and its exit.
pub struct Call {
    func: String,
}

/// An entry on the call stack: its name and level, and its events when profiling.
struct Open {
    name: String,
    level: usize,
    start: Option<CUevent>,
}

/// A closed entry: its callers' names, its name and level, its start and stop events.
type Done = (Vec<String>, String, usize, Option<CUevent>, Option<CUevent>);

/// The logging state of the call in progress on this thread (rocSOLVER keeps it per handle; a call runs on its
/// caller's thread).
struct Frame {
    layer: u32,
    max_levels: usize,
    stream: CUstream,
    profile: bool,
    /// The trace lines below the tree's head, in order.
    lines: Vec<String>,
    stack: Vec<Open>,
    /// The entries opened so far.
    pushes: usize,
    /// Closed entries: (callers, name, level, start, stop).
    done: Vec<Done>,
}

thread_local! {
    static FRAME: std::cell::RefCell<Option<Frame>> = const { std::cell::RefCell::new(None) };
}

fn handle_stream(args: &[Named]) -> CUstream {
    let Some(&(_, _, Arg::Ptr(h))) = args.iter().find(|a| a.0 == "handle") else { return std::ptr::null_mut() };
    let Ok(rb) = crate::rocblas::rocblas() else { return std::ptr::null_mut() };
    let mut s = std::ptr::null_mut();
    // SAFETY: rocBLAS's function on the caller's handle.
    if h == 0 || unsafe { (rb.rocblas_get_stream)(h as rocblas_handle, &mut s) } != rocblas_status_success {
        return std::ptr::null_mut();
    }
    s
}

fn event(stream: CUstream) -> Option<CUevent> {
    let d = driver().ok()?;
    let mut e = std::ptr::null_mut();
    // SAFETY: a new event recorded on the caller's stream.
    unsafe {
        if (d.cuEventCreate)(&mut e, 0) != CUDA_SUCCESS {
            return None;
        }
        if (d.cuEventRecord)(e, stream) != CUDA_SUCCESS {
            (d.cuEventDestroy_v2)(e);
            return None;
        }
    }
    Some(e)
}

impl Frame {
    /// log_enter: an entry pushed, its trace line written when its level is shown.
    fn push(&mut self, name: String, pairs: &str) {
        let level = self.stack.len() + 1;
        if self.layer & TRACE != 0 && level <= self.max_levels {
            let indent = 4 * (level - 1);
            let args = if pairs.is_empty() { String::new() } else { format!(" ({pairs})") };
            self.lines.push(format!("{:indent$}{name}{args}\n", ""));
        }
        let start = if self.profile { event(self.stream) } else { None };
        self.pushes += 1;
        self.stack.push(Open { name, level, start });
    }

    /// log_exit: the innermost entry popped, kept for the profile.
    fn pop(&mut self) {
        let Some(o) = self.stack.pop() else { return };
        if self.profile {
            let stop = event(self.stream);
            let callers = self.stack.iter().map(|c| c.name.clone()).collect();
            self.done.push((callers, o.name, o.level, o.start, stop));
        }
    }
}

/// log_enter_top_level of typed function `name`: its bench line, and its level-1 template entry opened; None
/// without a logger in trace, bench or profile mode.
pub fn enter(name: &str, args: &[Named]) -> Option<Call> {
    let mut l = lock();
    let l = l.as_mut()?;
    if l.layer & (TRACE | BENCH | PROFILE) == 0 {
        return None;
    }
    let e = entry(name);
    let precision = name.strip_prefix("rocsolver_").and_then(|r| r.chars().next()).unwrap_or('?');
    let bench = e.map_or_else(|| name.trim_start_matches("rocsolver_")[1..].to_string(), |e| e.1.to_string());
    let func = format!("rocsolver_{precision}{bench}");
    if l.layer & BENCH != 0 {
        let a = e.map(|e| values(e.2, args)).unwrap_or_default();
        let a: Vec<String> = a.into_iter().map(|(k, v)| format!("{k} {v}")).collect();
        let _ = writeln!(l.bench, "./rocsolver-bench -f {bench} -r {precision} {}", a.join(" "));
        let _ = l.bench.flush();
    }
    let stream = handle_stream(args);
    let profile = l.layer & PROFILE != 0 && !crate::run::capturing_stream(stream);
    let mut f = Frame {
        layer: l.layer,
        max_levels: l.max_levels.max(1) as usize,
        stream,
        profile,
        lines: Vec::new(),
        stack: Vec::new(),
        pushes: 0,
        done: Vec::new(),
    };
    if let Some((t, list)) = e.and_then(|e| e.3) {
        let pairs: Vec<String> = values(list, args).into_iter().map(|(k, v)| format!("{k} {v}")).collect();
        f.push(format!("rocsolver_{t}_template"), &pairs.join(", "));
    }
    FRAME.with(|fr| *fr.borrow_mut() = Some(f));
    Some(Call { func })
}

/// The exit of a call: the trace tree written (its entries when the template ran: the call succeeded and was no
/// workspace query), the entries' times added to the profile once the stream reaches them.
pub fn exit(c: Call, ran: bool) {
    let Some(mut f) = FRAME.with(|fr| fr.borrow_mut().take()) else { return };
    while !f.stack.is_empty() {
        f.pop();
    }
    let d = driver().ok();
    let mut timed = Vec::new();
    for (callers, name, level, start, stop) in f.done.drain(..) {
        let mut us = 0.0;
        if let (Some(d), Some(a), Some(b)) = (d, start, stop) {
            // SAFETY: events recorded on the call's stream (rocSOLVER waits for it to time its entries).
            unsafe {
                let mut ms = 0f32;
                if (d.cuEventSynchronize)(b) == CUDA_SUCCESS && (d.cuEventElapsedTime)(&mut ms, a, b) == CUDA_SUCCESS {
                    us = ms as f64 * 1e3;
                }
            }
        }
        for e in [start, stop].into_iter().flatten() {
            if let Some(d) = d {
                // SAFETY: an event made above, destroyed once.
                unsafe { (d.cuEventDestroy_v2)(e) };
            }
        }
        timed.push((callers, name, level, us));
    }
    let mut l = lock();
    let Some(l) = l.as_mut() else { return };
    if l.layer & TRACE != 0 {
        let mut s = format!("------- ENTER {} trace tree -------\n", c.func);
        if ran {
            s += &f.lines.concat();
        }
        s += &format!("------- EXIT {} trace tree -------\n\n", c.func);
        let _ = l.trace.write_all(s.as_bytes());
        let _ = l.trace.flush();
    }
    if l.layer & PROFILE != 0 && ran {
        for (callers, name, level, us) in timed {
            let mut map = &mut l.prof;
            for c in &callers {
                map = prof_entry(map, c).nested.get_or_insert_with(Vec::new);
            }
            let e = prof_entry(map, &name);
            e.level = level;
            e.calls += 1;
            e.us += us;
        }
    }
}

/// Whether a call on this thread is being logged (its internal calls' entries are written).
pub fn tracing() -> bool {
    FRAME.with(|f| f.borrow().is_some())
}

/// Where an internal call logs, as rocSOLVER's macros: ROCSOLVER_ENTER (`rocsolver_NAME_template`), ROCBLAS_ENTER
/// (`rocblas_NAME_template`) or ROCSOLVER_LAUNCH_KERNEL (the kernel's name, logged in kernel mode only).
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Rocsolver,
    Rocblas,
    Kernel,
}

/// An internal call's entry, open until dropped ([`logged!`](crate::logged)).
pub struct Scope(bool);

impl Scope {
    /// No entry.
    pub fn none() -> Scope {
        Scope(false)
    }

    /// Opens the entry when a call on this thread is being logged (`pairs`, the arguments' text, made only then). The
    /// call's own level-1 template opened again at level 1 is that entry; a kernel without a name is not logged.
    pub fn enter(kind: Kind, name: &str, pairs: impl FnOnce() -> Vec<(&'static str, String)>) -> Scope {
        FRAME.with(|fr| {
            let mut fr = fr.borrow_mut();
            let Some(f) = fr.as_mut() else { return Scope(false) };
            if kind == Kind::Kernel && (f.layer & KERNEL == 0 || name.is_empty()) {
                return Scope(false);
            }
            let full = match kind {
                Kind::Rocsolver => format!("rocsolver_{name}_template"),
                Kind::Rocblas => format!("rocblas_{name}_template"),
                Kind::Kernel => name.to_string(),
            };
            if f.stack.len() == 1 && f.pushes == 1 && f.stack[0].name == full {
                return Scope(false);
            }
            let p: Vec<String> = pairs().into_iter().map(|(k, v)| format!("{k} {v}")).collect();
            f.push(full, &p.join(", "));
            Scope(true)
        })
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if self.0 {
            FRAME.with(|fr| {
                if let Some(f) = fr.borrow_mut().as_mut() {
                    f.pop();
                }
            });
        }
    }
}

/// A value of an internal call's logged argument, printed as rocsolver_logvalue prints it.
pub trait Show {
    fn show(&self) -> String;
}
macro_rules! show_int {
    ($($t:ty),*) => {$(
        impl Show for $t {
            fn show(&self) -> String {
                self.to_string()
            }
        }
    )*};
}
show_int!(i32, i64, u32, usize, char);
impl Show for f64 {
    fn show(&self) -> String {
        fmt_float(*self, false)
    }
}
impl Show for f32 {
    fn show(&self) -> String {
        fmt_float(*self as f64, true)
    }
}
/// A value already printed.
pub struct Raw(pub String);
impl Show for Raw {
    fn show(&self) -> String {
        self.0.clone()
    }
}
impl Show for bool {
    fn show(&self) -> String {
        if *self { "1" } else { "0" }.to_string()
    }
}

/// An enumeration's letter (rocblas_operation 'N', rocblas_fill 'U', ...), as rocsolver_logvalue prints it.
pub struct Ch(pub u8);
impl Show for Ch {
    fn show(&self) -> String {
        (self.0 as char).to_string()
    }
}

/// `logged!(rocsolver "name", "key:" => value, ...)` (or `rocblas`, or `kernel "name"`): the internal call's log
/// entry where rocSOLVER logs it, open until the returned guard drops; nothing without a logged call in progress.
#[macro_export]
macro_rules! logged {
    (rocsolver $name:expr $(, $k:literal => $v:expr)* $(,)?) => {
        $crate::log::Scope::enter($crate::log::Kind::Rocsolver, $name, || vec![$(($k, $crate::log::Show::show(&$v))),*])
    };
    (rocblas $name:expr $(, $k:literal => $v:expr)* $(,)?) => {
        $crate::log::Scope::enter($crate::log::Kind::Rocblas, $name, || vec![$(($k, $crate::log::Show::show(&$v))),*])
    };
    (kernel $name:expr) => {
        $crate::log::Scope::enter($crate::log::Kind::Kernel, $name, Vec::new)
    };
}
