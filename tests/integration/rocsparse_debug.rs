//! zlocm's rocSPARSE debugging and ROCTX switches with rocSPARSE's effects: argument checks logged (the argument
//! descriptor, stderr) and failed entry points traced (stdout) as `rocsparse_argdescr.cpp` and
//! `rocsparse_message.cpp` print them, switches read from the environment, and ROCTX ranges as NVTX ranges through
//! an NVTX 3 injection library. Each scenario runs in a child process of this test binary (the switches and NVTX are
//! read once per process); the test fails when there is no CUDA device.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ffi::{CStr, c_char, c_void};
use std::process::Command;
use std::ptr::{null, null_mut};

unsafe extern "C" {
    fn rocsparse_argdescr_create(argdescr: *mut *mut c_void) -> rocsparse_status;
    fn rocsparse_argdescr_free(argdescr: *mut c_void) -> rocsparse_status;
    fn rocsparse_argdescr_get_msg(argdescr: *const c_void, res: *mut *const c_char) -> rocsparse_status;
    fn rocsparse_argdescr_get_status(argdescr: *const c_void, res: *mut rocsparse_status) -> rocsparse_status;
    fn rocsparse_argdescr_get_index(argdescr: *const c_void, res: *mut i32) -> rocsparse_status;
    fn rocsparse_argdescr_get_name(argdescr: *const c_void, res: *mut *const c_char) -> rocsparse_status;
    fn rocsparse_argdescr_get_function_name(argdescr: *const c_void, res: *mut *const c_char) -> rocsparse_status;
}

/// The variable telling this binary it runs as a child scenario.
const CHILD: &str = "ZLOCM_ROCSPARSE_DEBUG_CHILD";

/// An NVTX 3 injection library printing the ranges it gets on stderr.
const INJECTION: &str = r#"
#include <stdint.h>
#include <stdio.h>
typedef void (*fp)(void);
typedef struct { size_t size; int (*get_module)(int, fp***, unsigned*); } callbacks;
static int push(const char* s) { fprintf(stderr, "nvtx push %s\n", s); fflush(stderr); return 0; }
static int pop(void) { fprintf(stderr, "nvtx pop\n"); fflush(stderr); return 0; }
int InitializeInjectionNvtx2(const void* (*get)(uint32_t)) {
    const callbacks* cb = (const callbacks*)get(1);
    fp** table; unsigned size;
    if (!cb || !cb->get_module(1, &table, &size) || size < 12) return 0;
    *table[9] = (fp)push;
    *table[11] = (fp)pop;
    return 1;
}
"#;

/// HIP's error functions as a preloaded library gives them to the process: a pending `hipErrorOutOfMemory` that
/// `hipGetLastError` reports once (`hip_errors_set` sets the pending error), and the names and descriptions of that
/// and of success.
const HIP_ERRORS: &str = r#"
static int pending = 2;
void hip_errors_set(int e) { pending = e; }
int hipGetLastError(void) { int e = pending; pending = 0; return e; }
const char* hipGetErrorName(int e) { return e == 2 ? "hipErrorOutOfMemory" : "hipSuccess"; }
const char* hipGetErrorString(int e) { return e == 2 ? "out of memory" : "no error"; }
"#;

/// Builds the C library `name` from `source` in the target's temporary directory: its path.
fn library(name: &str, source: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rocsparse_debug");
    std::fs::create_dir_all(&dir).unwrap();
    let (src, lib) = (dir.join(format!("{name}.c")), dir.join(format!("lib{name}.so")));
    std::fs::write(&src, source).unwrap();
    let st = Command::new("cc").args(["-shared", "-fPIC", "-o"]).arg(&lib).arg(&src).status().unwrap();
    assert!(st.success(), "cc failed");
    lib.to_str().unwrap().to_string()
}

/// The NVTX injection library: its path.
fn injection() -> String {
    library("inject", INJECTION)
}

/// Runs scenario `name` in a child with the environment `env`: its stdout and stderr.
fn child(name: &str, env: &[(&str, &str)]) -> (String, String) {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--exact", name, "--nocapture", "--test-threads=1"]).env(CHILD, "1");
    for v in [
        "ROCSPARSE_DEBUG",
        "ROCSPARSE_ROCTX",
        "ROCSPARSE_DEBUG_ARGUMENTS_VERBOSE",
        "ROCSPARSE_DEBUG_KERNEL_LAUNCH",
        "NVTX_INJECTION64_PATH",
    ] {
        c.env_remove(v);
    }
    c.envs(env.iter().copied());
    let out = c.output().unwrap();
    let (o, e) = (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned());
    assert!(out.status.success(), "child {name} failed:\n{o}\n{e}");
    (o, e)
}

/// The argument-error block rocSPARSE prints for `function`'s argument `arg` (index `i`), without file and line.
/// The ranges and diagnostics from the scenario after CUDA initializes.
fn scenario_stderr(stderr: &str) -> &str {
    let (_, scenario) = stderr.split_once("-- scenario starts\n").unwrap();
    scenario.split_once("-- scenario ends\n").unwrap().0
}

fn arg_block(function: &str, arg: &str, i: i32, status: &str, msg: &str) -> Vec<String> {
    vec![
        format!("// rocSPARSE.argument.error: {{ \"function\"  : \"{function}\","),
        format!("//                             \"arg\"       : \"{arg}\","),
        format!("//                             \"arg_index\" : \"{i}\","),
        format!("//                             \"status\"    : \"{status}\","),
        format!("//                             \"msg\"       : \"{msg}\" }}"),
    ]
}

fn has_lines(text: &str, lines: &[String]) {
    for l in lines {
        assert!(text.lines().any(|t| t == l), "missing line {l:?} in:\n{text}");
    }
}

type Size = unsafe extern "C" fn(
    rocsparse_handle,
    rocsparse_gtsv_interleaved_alg,
    i32,
    *const f64,
    *const f64,
    *const f64,
    *const f64,
    i32,
    i32,
    *mut usize,
) -> rocsparse_status;

/// The failing calls of the scenarios: a null handle, a negative size, a failed condition, a null array, a null
/// output.
fn failing_calls(h: rocsparse_handle) {
    let f: Size = rocsparse_dgtsv_interleaved_batch_buffer_size;
    let p = 0x1000 as *const f64;
    let mut size = 0usize;
    unsafe {
        assert_eq!(f(null_mut(), 0, 4, p, p, p, p, 2, 2, &mut size), rocsparse_status_invalid_handle);
        assert_eq!(f(h, 0, -1, p, p, p, p, 2, 2, &mut size), rocsparse_status_invalid_size);
        assert_eq!(f(h, 0, 1, p, p, p, p, 2, 2, &mut size), rocsparse_status_invalid_size);
        assert_eq!(f(h, 0, 4, null(), p, p, p, 2, 2, &mut size), rocsparse_status_invalid_pointer);
        assert_eq!(f(h, 0, 4, p, p, p, p, 2, 2, null_mut()), rocsparse_status_invalid_pointer);
    }
}

#[test]
fn child_debug() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let h = setup().expect("a device");
    eprintln!("-- scenario starts");
    unsafe {
        assert_eq!((rocsparse_state_debug(), rocsparse_state_debug_arguments(), rocsparse_state_roctx()), (1, 1, 1));
        let mut a = null_mut();
        ok!(rocsparse_argdescr_create(&mut a));
        failing_calls(h);
        // The descriptor holds the last refusal.
        let (mut s, mut st, mut i) = (null(), 0, 0);
        ok!(rocsparse_argdescr_get_name(a, &mut s));
        assert_eq!(CStr::from_ptr(s).to_str().unwrap(), "buffer_size");
        ok!(rocsparse_argdescr_get_index(a, &mut i));
        ok!(rocsparse_argdescr_get_status(a, &mut st));
        assert_eq!((i, st), (9, rocsparse_status_invalid_pointer));
        ok!(rocsparse_argdescr_get_msg(a, &mut s));
        assert_eq!(CStr::from_ptr(s).to_str().unwrap(), "pointer is null.");
        ok!(rocsparse_argdescr_get_function_name(a, &mut s));
        assert_eq!(CStr::from_ptr(s).to_str().unwrap(), "gtsv_interleaved_batch_buffer_size_template");
        ok!(rocsparse_argdescr_free(a));
        // Quiet argument checks (not verbose), then none.
        rocsparse_disable_debug_arguments_verbose();
        rocsparse_disable_debug_verbose();
        eprintln!("-- quiet");
        failing_calls(h);
        rocsparse_disable_debug();
        rocsparse_disable_roctx();
        eprintln!("-- off");
        failing_calls(h);
        eprintln!("-- scenario ends");
        ok!(rocsparse_destroy_handle(h));
    }
}

#[test]
fn child_default() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let h = setup().expect("a device");
    eprintln!("-- scenario starts");
    unsafe {
        assert_eq!((rocsparse_state_debug(), rocsparse_state_debug_arguments(), rocsparse_state_roctx()), (0, 0, 0));
        failing_calls(h);
        eprintln!("-- scenario ends");
        ok!(rocsparse_destroy_handle(h));
    }
}

#[test]
fn child_launch() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let h = setup().expect("a device");
    let (m, count) = (4usize, 2usize);
    let v = |x: f64| dev(&vec![x; m * count]);
    let (dl, d, du, x) = (v(1.0), v(4.0), v(1.0), v(1.0));
    let mut size = 0usize;
    let thomas = rocsparse_gtsv_interleaved_alg_::rocsparse_gtsv_interleaved_alg_thomas;
    let (mi, c) = (m as i32, count as i32);
    unsafe {
        ok!(rocsparse_dgtsv_interleaved_batch_buffer_size(h, thomas, mi, dl, d, du, x, c, c, &mut size));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        // The pending HIP error found before the launch.
        let s = rocsparse_dgtsv_interleaved_batch(h, thomas, mi, dl, d, du, x, c, c, buf);
        assert_eq!(s, rocsparse_status_memory_error);
        println!("-- launched");
        // None pending now.
        ok!(rocsparse_dgtsv_interleaved_batch(h, thomas, mi, dl, d, du, x, c, c, buf));
        ok!(rocsparse_destroy_handle(h));
    }
}

#[test]
fn launch_errors_traced_with_hip_codes() {
    if std::env::var_os(CHILD).is_some() || setup().is_none() {
        return;
    }
    let hip = library("hiperrors", HIP_ERRORS);
    let env = [("ROCSPARSE_DEBUG", "1"), ("ROCSPARSE_DEBUG_KERNEL_LAUNCH", "1"), ("LD_PRELOAD", hip.as_str())];
    let (out, _) = child("child_launch", &env);
    let (failed, after) = out.split_once("-- launched").unwrap();
    // rocSPARSE's RETURN_WITH_MESSAGE_IF_HIP_ERROR in the algorithm's template, then each RETURN_IF_ROCSPARSE_ERROR
    // up to the C function.
    let functions: Vec<&str> = failed
        .lines()
        .filter_map(|l| l.split_once("// rocSPARSE.error.trace:   { \"function\": \"").map(|(_, f)| f))
        .collect();
    let want = [
        "gtsv_interleaved_batch_thomas_template\",",
        "gtsv_interleaved_batch_template\",",
        "rocsparse_dgtsv_interleaved_batch\",",
    ];
    assert_eq!(functions, want, "{out}");
    let p = "//                            ";
    has_lines(
        failed,
        &[
            format!("{p}\"status\"  : \"memory error\","),
            format!(
                "{p}\"msg\"     : \"prior to hipLaunchKernelGGL, hip error detected: code '2', name \
                 'hipErrorOutOfMemory', description 'out of memory'\" }}"
            ),
        ],
    );
    assert!(!after.contains("rocSPARSE"), "{after}");
}

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// Sets the error the preloaded HIP library reports next.
fn hip_errors_set(e: i32) {
    // SAFETY: the symbol, looked up in the whole process (RTLD_DEFAULT), is the preloaded library's
    // `void hip_errors_set(int)`.
    unsafe {
        let f = dlsym(null_mut(), c"hip_errors_set".as_ptr());
        assert!(!f.is_null(), "the HIP error library is not preloaded");
        std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32)>(f)(e);
    }
}

#[test]
fn child_bsrilu0() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    use rocsparse_analysis_policy_::*;
    use rocsparse_solve_policy_::*;
    let h = setup().expect("a device");
    hip_errors_set(0);
    let d = descr(0);
    let mut info = null_mut();
    let dir = rocsparse_direction_::rocsparse_direction_row;
    // Two diagonal 2 x 2 blocks.
    let (ptr, ind) = (dev(&[0i32, 1, 2]), dev(&[0i32, 1]));
    let val = dev(&[4.0f64, 1.0, 1.0, 4.0, 4.0, 1.0, 1.0, 4.0]);
    let (auto, force) = (rocsparse_solve_policy_auto, rocsparse_analysis_policy_force);
    let mut size = 0usize;
    unsafe {
        ok!(rocsparse_create_mat_info(&mut info));
        ok!(rocsparse_dbsrilu0_buffer_size(h, dir, 2, 2, d, val, ptr, ind, 2, info, &mut size));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        ok!(rocsparse_dbsrilu0_analysis(h, dir, 2, 2, d, val, ptr, ind, 2, info, force, auto, buf));
        println!("-- factor");
        // The pending HIP error found before bsrilu0_launcher's launch.
        hip_errors_set(2);
        let s = rocsparse_dbsrilu0(h, dir, 2, 2, d, val, ptr, ind, 2, info, auto, buf);
        assert_eq!(s, rocsparse_status_memory_error);
        ok!(rocsparse_destroy_mat_info(info));
        ok!(rocsparse_destroy_mat_descr(d));
        ok!(rocsparse_destroy_handle(h));
    }
}

#[test]
fn launcher_errors_thrown_as_rocsparse() {
    if std::env::var_os(CHILD).is_some() || setup().is_none() {
        return;
    }
    let hip = library("hiperrors", HIP_ERRORS);
    let env = [("ROCSPARSE_DEBUG", "1"), ("ROCSPARSE_DEBUG_KERNEL_LAUNCH", "1"), ("LD_PRELOAD", hip.as_str())];
    let (out, _) = child("child_bsrilu0", &env);
    let (before, failed) = out.split_once("-- factor").unwrap();
    assert!(!before.contains("rocSPARSE"), "{before}");
    // bsrilu0_launcher's THROW_IF_HIPLAUNCHKERNELGGL_ERROR, caught by the C function (RETURN_ROCSPARSE_EXCEPTION).
    let functions: Vec<&str> = failed
        .lines()
        .filter_map(|l| l.split_once("// rocSPARSE.error.trace:   { \"function\": \"").map(|(_, f)| f))
        .collect();
    assert_eq!(functions, ["bsrilu0_launcher\",", "rocsparse_dbsrilu0\","], "{out}");
    let p = "//                            ";
    has_lines(
        failed,
        &[
            format!(
                "{p}\"msg\"     : \"prior to hipLaunchKernelGGL, throwing exception due to hip error detected: code \
                 '2', name 'hipErrorOutOfMemory', description 'out of memory'\" }}"
            ),
            format!("{p}\"msg\"     : \"exception detected\" }}"),
        ],
    );
    assert_eq!(failed.matches("\"status\"  : \"memory error\",").count(), 2, "{out}");
}

#[test]
fn child_gtsv() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let h = setup().expect("a device");
    let (m, n) = (4usize, 2usize);
    let v = |x: f64, len: usize| dev(&vec![x; len]);
    let (dl, d, du, b) = (v(1.0, m), v(4.0, m), v(1.0, m), v(1.0, m * n));
    eprintln!("-- scenario starts");
    unsafe {
        // m > 512 without a buffer: refused by gtsv_no_pivot_template.
        let s = rocsparse_dgtsv_no_pivot(h, 600, 1, dl, d, du, b, 600, null_mut());
        assert_eq!(s, rocsparse_status_invalid_pointer);
        eprintln!("-- solve");
        ok!(rocsparse_dgtsv_no_pivot(h, m as i32, n as i32, dl, d, du, b, m as i32, null_mut()));
        eprintln!("-- scenario ends");
        ok!(rocsparse_destroy_handle(h));
    }
}

#[test]
fn gtsv_checks_and_ranges_as_rocsparse() {
    if std::env::var_os(CHILD).is_some() || setup().is_none() {
        return;
    }
    let lib = injection();
    let env = [("ROCSPARSE_DEBUG", "1"), ("ROCSPARSE_ROCTX", "1"), ("NVTX_INJECTION64_PATH", lib.as_str())];
    let (_, err) = child("child_gtsv", &env);
    let err = scenario_stderr(&err);
    let (refused, solved) = err.split_once("-- solve\n").unwrap();
    let msg = "failed on condition '(m > 512 && temp_buffer == nullptr)'";
    has_lines(refused, &arg_block("gtsv_no_pivot_template", "temp_buffer", 8, "invalid pointer", msg));
    let pushes: Vec<&str> = solved.lines().filter_map(|l| l.strip_prefix("nvtx push ")).collect();
    let want = ["rocsparse_dgtsv_no_pivot", "gtsv_no_pivot_template", "gtsv_no_pivot_small_template"];
    assert_eq!(&pushes[..3], want, "{solved}");
    assert_eq!(err.matches("nvtx push").count(), err.matches("nvtx pop").count());
}

#[test]
fn debug_switches_log_and_trace_as_rocsparse() {
    if std::env::var_os(CHILD).is_some() || setup().is_none() {
        return;
    }
    let lib = injection();
    let env = [("ROCSPARSE_DEBUG", "1"), ("ROCSPARSE_ROCTX", "1"), ("NVTX_INJECTION64_PATH", lib.as_str())];
    let (out, err) = child("child_debug", &env);
    let err = scenario_stderr(&err);
    let (loud, rest) = err.split_once("-- quiet\n").unwrap();
    let (quiet, off) = rest.split_once("-- off\n").unwrap();
    // The checks are the template's, as rocSPARSE's source words them; the failures traced by the C function.
    let (f, t) = ("rocsparse_dgtsv_interleaved_batch_buffer_size", "gtsv_interleaved_batch_buffer_size_template");
    for (arg, i, status, msg) in [
        ("handle", 0, "invalid handle", "handle is null."),
        ("m", 2, "invalid size", "size is negative."),
        ("m", 2, "invalid size", "failed on condition '(m <= 1)'"),
        ("dl", 3, "invalid pointer", "array pointer is dl null with ('batch_count = 2' > 0)"),
        ("buffer_size", 9, "invalid pointer", "pointer is null."),
    ] {
        has_lines(loud, &arg_block(t, arg, i, status, msg));
    }
    // A range per entry point (argdescr's and the switches' included) with the template's nested in it, balanced.
    let lines: Vec<&str> = loud.lines().collect();
    let pushes = lines.windows(2).filter(|w| w[0] == format!("nvtx push {f}") && w[1] == format!("nvtx push {t}"));
    assert_eq!(pushes.count(), 5, "{loud}");
    assert_eq!(err.matches("nvtx push").count(), err.matches("nvtx pop").count());
    assert!(!quiet.contains("rocSPARSE.argument.error") && quiet.contains("nvtx push"), "{quiet}");
    assert!(!off.contains("rocSPARSE") && !off.contains("nvtx"), "{off}");
    // Failed entry points traced on stdout while verbose: the five, before verbosity went off.
    // (The harness's "test child_debug ... " may lead the first line.)
    let traces: Vec<&str> = out.lines().filter(|l| l.contains("// rocSPARSE.error.trace:")).collect();
    assert_eq!(traces.len(), 5, "{out}");
    assert!(traces.iter().all(|l| l.ends_with(&format!("{{ \"function\": \"{f}\","))));
    has_lines(
        &out,
        &[
            "//                            \"status\"  : \"invalid handle\",".to_string(),
            "//                            \"msg\"     : \"none\" }".to_string(),
        ],
    );

    let (out, err) = child("child_default", &[("NVTX_INJECTION64_PATH", lib.as_str())]);
    let err = scenario_stderr(&err);
    assert!(!out.contains("rocSPARSE") && !err.contains("rocSPARSE") && !err.contains("nvtx"), "{out}\n{err}");
}
