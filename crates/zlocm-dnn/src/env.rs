//! MIOpen's environment variables as `miopen::env` reads them (`projects/miopen/src/include/miopen/env.hpp`): each
//! read once, at its first use, and kept for the process; booleans are `0`/`1` or, case-insensitively,
//! `disable(d)`/`no`/`off`/`false` and `enable(d)`/`yes`/`on`/`true` (any other value is an error MIOpen throws,
//! here the variable counts as unset and the error is printed); numbers as `strtoull` with base 0.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Clone)]
enum Value {
    Unset,
    Bool(bool),
    Num(u64),
    Str(String),
}

fn cache() -> &'static Mutex<HashMap<&'static str, Value>> {
    static C: OnceLock<Mutex<HashMap<&'static str, Value>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

fn read(name: &'static str, parse: impl FnOnce(String) -> Value) -> Value {
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    c.entry(name).or_insert_with(|| std::env::var(name).map_or(Value::Unset, parse)).clone()
}

/// `strtoull(s, nullptr, 0)`: a decimal, `0x` hexadecimal or `0` octal prefix, digits up to the first other
/// character, 0 when there are none.
pub fn strtoull(s: &str) -> u64 {
    let s = s.trim_start();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (radix, digits) = if let Some(r) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        (16, r)
    } else if s.starts_with('0') {
        (8, s)
    } else {
        (10, s)
    };
    let mut v: u64 = 0;
    for ch in digits.chars() {
        let Some(d) = ch.to_digit(radix) else { break };
        v = match v.checked_mul(u64::from(radix)).and_then(|v| v.checked_add(u64::from(d))) {
            Some(v) => v,
            None => return u64::MAX,
        };
    }
    if neg { v.wrapping_neg() } else { v }
}

/// A boolean variable's value, `None` when unset (`env::value_or`'s fallback).
pub fn bool_value(name: &'static str) -> Option<bool> {
    let v = read(name, |s| match s.as_str() {
        "0" => Value::Bool(false),
        "1" => Value::Bool(true),
        _ => match s.to_ascii_lowercase().as_str() {
            "disable" | "disabled" | "no" | "off" | "false" => Value::Bool(false),
            "enable" | "enabled" | "yes" | "on" | "true" => Value::Bool(true),
            l => {
                eprintln!("MIOpen(HIP): Error: Invalid value for env variable (value='{l}') ({name})");
                Value::Unset
            }
        },
    });
    match v {
        Value::Bool(b) => Some(b),
        _ => None,
    }
}

/// `env::enabled`: set to a true value.
pub fn enabled(name: &'static str) -> bool {
    bool_value(name) == Some(true)
}

/// `env::disabled`: set to a false value.
pub fn disabled(name: &'static str) -> bool {
    bool_value(name) == Some(false)
}

/// A string variable's value (`env::value` of a `MIOPEN_DECLARE_ENV_VAR_STR`), `None` when unset.
pub fn string(name: &'static str) -> Option<String> {
    match read(name, Value::Str) {
        Value::Str(s) => Some(s),
        _ => None,
    }
}

/// A numeric variable's value, `None` when unset.
pub fn num(name: &'static str) -> Option<u64> {
    match read(name, |s| Value::Num(strtoull(&s))) {
        Value::Num(n) => Some(n),
        _ => None,
    }
}

/// MIOpen's logging levels (`logger.hpp:191-202`).
pub mod level {
    pub const DEFAULT: u64 = 0;
    pub const ERROR: u64 = 3;
    pub const WARNING: u64 = 4;
    pub const INFO: u64 = 5;
    pub const INFO2: u64 = 6;
}

/// `miopen::IsLogging` of a release build (`logger.cpp`): `MIOPEN_LOG_LEVEL` when set to other than 0, else
/// warnings and above; while the program quiets MIOpen (`debug::LoggingQuiet`, unless
/// `MIOPEN_DEBUG_LOGGING_QUIETING_DISABLE` or `disable_quieting`), errors and above at most.
pub fn logging_level(level: u64, disable_quieting: bool) -> bool {
    let mut l = num("MIOPEN_LOG_LEVEL").unwrap_or(level::DEFAULT);
    if !disable_quieting
        && crate::cxx_api::debug_switch("_ZN6miopen5debug12LoggingQuietE")
        && !enabled("MIOPEN_DEBUG_LOGGING_QUIETING_DISABLE")
        && (l > level::ERROR || l == level::DEFAULT)
    {
        l = level::ERROR;
    }
    if l != level::DEFAULT { l >= level } else { level::WARNING >= level }
}

/// `logging_level` with quieting.
pub fn logging(level: u64) -> bool {
    logging_level(level, false)
}

/// `miopen::LoggingPrefix`: `MIOpen(HIP): `, after the host name and thread id with `MIOPEN_ENABLE_LOGGING_MPMT`,
/// with the milliseconds since the previous message (`MIOPEN_ENABLE_LOGGING_ELAPSED_TIME`) and the local date and
/// time (`MIOPEN_ENABLE_LOGGING_DATE_TIME`).
pub fn prefix() -> String {
    let mut s = String::new();
    if enabled("MIOPEN_ENABLE_LOGGING_MPMT") {
        s += &format!("{} {} ", hostname(), thread_id());
    }
    s += "MIOpen(HIP)";
    if enabled("MIOPEN_ENABLE_LOGGING_ELAPSED_TIME") {
        static PREV: Mutex<Option<std::time::Instant>> = Mutex::new(None);
        let now = std::time::Instant::now();
        let mut p = PREV.lock().unwrap_or_else(|e| e.into_inner());
        let d = p.map_or(0.0, |p| (now - p).as_secs_f32() * 1000.0);
        *p = Some(now);
        s += &format!("{d:8.3}");
    }
    if enabled("MIOPEN_ENABLE_LOGGING_DATE_TIME") {
        s += &format!(" ({})", date_time_ms());
    }
    s + ": "
}

/// `MIOPEN_LOG(level, msg)` in MIOpen's function `func` (`logger.hpp:340`): when `IsLogging(level)`, the prefix,
/// the level's name, `[func]` and the message, in one write to stderr.
pub fn log_from(level: u64, func: &str, msg: impl FnOnce() -> String) {
    if logging(level) {
        crate::log::emit(&format!("{}{} [{func}] {}\n", prefix(), level_name(level), msg()));
    }
}

/// `LoggingLevelToCString`.
pub fn level_name(level: u64) -> &'static str {
    match level {
        0 => "Default",
        1 => "Quiet",
        2 => "Fatal",
        3 => "Error",
        4 => "Warning",
        5 => "Info",
        6 => "Info2",
        7 => "Trace",
        _ => "<Unknown>",
    }
}

unsafe extern "C" {
    fn gethostname(name: *mut std::ffi::c_char, len: usize) -> std::ffi::c_int;
    fn localtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm;
}

#[repr(C)]
#[derive(Default)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    year: i32,
    wday: i32,
    yday: i32,
    isdst: i32,
    gmtoff: i64,
    zone: usize,
}

/// `sysinfo::GetSystemHostname`: the host's name, `unknown host` when it cannot be read.
pub fn hostname() -> String {
    let mut buf = [0 as std::ffi::c_char; 256];
    // SAFETY: a buffer of its length.
    if unsafe { gethostname(buf.as_mut_ptr(), buf.len()) } == 0 {
        // SAFETY: gethostname wrote a string within the buffer (its last byte is still 0).
        return unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned();
    }
    "unknown host".into()
}

fn thread_id() -> i64 {
    unsafe extern "C" {
        fn gettid() -> i32;
    }
    // SAFETY: no arguments.
    i64::from(unsafe { gettid() })
}

fn date_time_ms() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let t = now.as_secs() as i64;
    let mut tm = Tm::default();
    // SAFETY: valid pointers to a time and a `struct tm`.
    if unsafe { localtime_r(&t, &mut tm) }.is_null() {
        return String::new();
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        tm.year + 1900,
        tm.mon + 1,
        tm.mday,
        tm.hour,
        tm.min,
        tm.sec,
        now.subsec_millis()
    )
}
