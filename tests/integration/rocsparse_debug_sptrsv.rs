//! The generic triangular solves (spsv, spsm, spitsv, sptrsv) under zlocm's rocSPARSE debugging and ROCTX
//! switches, as rocSPARSE 7.2.4's source has them: argument checks logged under the function making them with its
//! argument index and condition (stderr), failures traced by each function returning them with
//! `RETURN_IF_ROCSPARSE_ERROR` or a message (stdout), and a ROCTX range (an NVTX range here, through an NVTX 3
//! injection library) for each function with `ROCSPARSE_ROUTINE_TRACE`. The scenarios run in a child process of this
//! test binary (the switches and NVTX are read once per process), each section after a marker on both streams; the
//! test fails when there is no CUDA device.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ffi::c_void;
use std::process::Command;
use std::ptr::{null, null_mut};

/// The variable telling this binary it runs as a child scenario.
const CHILD: &str = "ZLOCM_ROCSPARSE_DEBUG_SPTRSV_CHILD";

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

/// Builds the C library `name` from `source` in the target's temporary directory: its path.
fn library(name: &str, source: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rocsparse_debug_sptrsv");
    std::fs::create_dir_all(&dir).unwrap();
    let (src, lib) = (dir.join(format!("{name}.c")), dir.join(format!("lib{name}.so")));
    std::fs::write(&src, source).unwrap();
    let st = Command::new("cc").args(["-shared", "-fPIC", "-o"]).arg(&lib).arg(&src).status().unwrap();
    assert!(st.success(), "cc failed");
    lib.to_str().unwrap().to_string()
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

/// The section of `text` after the marker `-- name` and before the next marker.
fn section<'a>(text: &'a str, name: &str) -> &'a str {
    let start = text.find(&format!("-- {name}\n")).unwrap_or_else(|| panic!("no section {name} in:\n{text}"));
    let rest = &text[start + name.len() + 4..];
    rest.find("-- ").map_or(rest, |end| &rest[..end])
}

/// The functions tracing failures in a section of stdout, in order.
fn traces(out: &str) -> Vec<&str> {
    out.lines()
        .filter_map(|l| l.split_once("// rocSPARSE.error.trace:   { \"function\": \"").map(|(_, f)| f))
        .map(|f| f.trim_end_matches("\","))
        .collect()
}

/// The messages of the failures traced in a section of stdout, in order.
fn messages(out: &str) -> Vec<&str> {
    out.lines()
        .filter_map(|l| l.split_once("\"msg\"     : \"").map(|(_, m)| m))
        .map(|m| m.trim_end_matches("\" }"))
        .collect()
}

/// The ranges pushed in a section of stderr, in order, without those of the descriptors made for the call.
fn pushes(err: &str) -> Vec<&str> {
    let made = |r: &str| r.starts_with("rocsparse_create_") || r == "rocsparse_spmat_set_attribute";
    err.lines().filter_map(|l| l.strip_prefix("nvtx push ")).filter(|r| !made(r)).collect()
}

/// Both streams' marker for the section `name`.
fn mark(name: &str) {
    println!("-- {name}");
    eprintln!("-- {name}");
}

const N: usize = 4;
const F64: rocsparse_datatype = rocsparse_datatype_::rocsparse_datatype_f64_r;
const I32: rocsparse_indextype = rocsparse_indextype_::rocsparse_indextype_i32;
const I64: rocsparse_indextype = rocsparse_indextype_::rocsparse_indextype_i64;
const OP_N: rocsparse_operation = rocsparse_operation_::rocsparse_operation_none;

/// The diagonal matrix 2 I of order 4: CSR (offsets of type `rt`, indices of `ct`) or COO, 0-based.
fn diag(coo: bool, rt: rocsparse_indextype, ct: rocsparse_indextype) -> rocsparse_spmat_descr {
    let idx = |t: rocsparse_indextype, v: Vec<i64>| -> *mut c_void {
        if t == I32 {
            dev(&v.iter().map(|&x| x as i32).collect::<Vec<_>>()) as *mut c_void
        } else {
            dev(&v) as *mut c_void
        }
    };
    let (n, val) = (N as i64, dev(&[2.0f64; N]) as *mut c_void);
    let col = idx(ct, (0..n).collect());
    let mut d = null_mut();
    if coo {
        let row = idx(rt, (0..n).collect());
        ok!(rocsparse_create_coo_descr(&mut d, n, n, n, row, col, val, rt, 0, F64));
    } else {
        let ptr = idx(rt, (0..=n).collect());
        ok!(rocsparse_create_csr_descr(&mut d, n, n, n, ptr, col, val, rt, ct, 0, F64));
    }
    d
}

fn set_attribute(m: rocsparse_spmat_descr, attribute: rocsparse_spmat_attribute, value: u32) {
    let p = &value as *const u32 as *const c_void;
    ok!(rocsparse_spmat_set_attribute(m, attribute, p, 4));
}

fn vector(x: f64) -> rocsparse_dnvec_descr {
    let mut d = null_mut();
    ok!(rocsparse_create_dnvec_descr(&mut d, N as i64, dev(&[x; N]) as *mut c_void, F64));
    d
}

fn matrix(x: f64, cols: usize) -> rocsparse_dnmat_descr {
    let mut d = null_mut();
    let (p, col) = (dev(&vec![x; N * cols]) as *mut c_void, rocsparse_order_::rocsparse_order_column);
    ok!(rocsparse_create_dnmat_descr(&mut d, N as i64, cols as i64, N as i64, p, F64, col));
    d
}

fn buffer() -> *mut c_void {
    dev(&[0u8; 1 << 16]) as *mut c_void
}

fn sv_in(h: rocsparse_handle, d: rocsparse_sptrsv_descr, input: rocsparse_sptrsv_input, v: u32) -> rocsparse_status {
    unsafe { rocsparse_sptrsv_set_input(h, d, input, &v as *const u32 as *const c_void, 4, null_mut()) }
}

#[test]
fn child_solves() {
    use rocsparse_spitsv_stage_::*;
    use rocsparse_spmat_attribute_::*;
    use rocsparse_spsm_stage_::*;
    use rocsparse_spsv_stage_::*;
    use rocsparse_sptrsv_input_::*;
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let h = setup().expect("a device");
    let one = 1.0f64;
    let al = &one as *const f64 as *const c_void;
    let (x, y) = (vector(1.0), vector(0.0));
    let buf = buffer();
    let mut size = 0usize;
    unsafe {
        mark("spsv_null_x");
        let s = rocsparse_spsv(h, OP_N, al, diag(false, I32, I32), null(), y, F64, 0, 1, &mut size, null_mut());
        assert_eq!(s, rocsparse_status_invalid_pointer);

        mark("spsv_unsorted");
        let a = diag(false, I32, I32);
        set_attribute(a, rocsparse_spmat_storage_mode, rocsparse_storage_mode_::rocsparse_storage_mode_unsorted);
        let s = rocsparse_spsv(h, OP_N, al, a, x, y, F64, 0, rocsparse_spsv_stage_buffer_size, &mut size, null_mut());
        assert_eq!(s, rocsparse_status_requires_sorted_storage);

        mark("spsv_wide");
        let a = diag(false, I32, I64);
        let s = rocsparse_spsv(h, OP_N, al, a, x, y, F64, 0, rocsparse_spsv_stage_buffer_size, &mut size, null_mut());
        assert_eq!(s, rocsparse_status_invalid_value);

        mark("spsv_coo_unanalysed");
        let a = diag(true, I32, I32);
        let s = rocsparse_spsv(h, OP_N, al, a, x, y, F64, 0, rocsparse_spsv_stage_compute, null_mut(), buf);
        assert_eq!(s, rocsparse_status_internal_error);

        let a = diag(false, I32, I32);
        mark("spsv_buffer_size");
        ok!(rocsparse_spsv(h, OP_N, al, a, x, y, F64, 0, rocsparse_spsv_stage_buffer_size, &mut size, null_mut()));
        mark("spsv_preprocess");
        ok!(rocsparse_spsv(h, OP_N, al, a, x, y, F64, 0, rocsparse_spsv_stage_preprocess, null_mut(), buf));
        mark("spsv_compute");
        ok!(rocsparse_spsv(h, OP_N, al, a, x, y, F64, 0, rocsparse_spsv_stage_compute, null_mut(), buf));

        let (b, c) = (matrix(1.0, 2), matrix(0.0, 2));
        mark("spsm_buffer_size");
        let st = rocsparse_spsm_stage_buffer_size;
        ok!(rocsparse_spsm(h, OP_N, OP_N, al, a, b, c, F64, 0, st, &mut size, null_mut()));
        let a = diag(false, I32, I32);
        mark("spsm_preprocess");
        ok!(rocsparse_spsm(h, OP_N, OP_N, al, a, b, c, F64, 0, rocsparse_spsm_stage_preprocess, null_mut(), buf));
        mark("spsm_compute");
        ok!(rocsparse_spsm(h, OP_N, OP_N, al, a, b, c, F64, 0, rocsparse_spsm_stage_compute, null_mut(), buf));

        mark("spitsv_symmetric");
        let a = diag(false, I32, I32);
        set_attribute(a, rocsparse_spmat_matrix_type, rocsparse_matrix_type_::rocsparse_matrix_type_symmetric);
        let mut iters = 4;
        let sp = rocsparse_spitsv_stage_preprocess;
        let s = rocsparse_spitsv(h, &mut iters, null(), null_mut(), OP_N, al, a, x, y, F64, 0, sp, null_mut(), buf);
        assert_eq!(s, rocsparse_status_not_implemented);

        mark("sptrsv_inputs");
        let a = diag(false, I32, I32);
        let mut d = null_mut();
        ok!(rocsparse_create_sptrsv_descr(&mut d));
        for (input, v) in [
            (rocsparse_sptrsv_input_alg, 0),
            (rocsparse_sptrsv_input_operation, OP_N),
            (rocsparse_sptrsv_input_analysis_policy, 0),
            (rocsparse_sptrsv_input_compute_datatype, F64),
            (rocsparse_sptrsv_input_scalar_datatype, F64),
        ] {
            assert_eq!(sv_in(h, d, input, v), 0);
        }
        let s = rocsparse_sptrsv_set_input(h, d, rocsparse_sptrsv_input_scalar_alpha, al, 8, null_mut());
        assert_eq!(s, 0);
        mark("sptrsv_early");
        let s = rocsparse_sptrsv(h, d, a, x, y, 1, 1 << 16, buf, null_mut());
        assert_eq!(s, rocsparse_status_invalid_value);
        mark("sptrsv_analysis");
        ok!(rocsparse_sptrsv(h, d, a, x, y, 0, 1 << 16, buf, null_mut()));
        mark("sptrsv_compute");
        ok!(rocsparse_sptrsv(h, d, a, x, y, 1, 1 << 16, buf, null_mut()));
        mark("sptrsv_set_input");
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_operation, OP_N), rocsparse_status_invalid_value);
        let s = rocsparse_sptrsv_set_input(h, d, rocsparse_sptrsv_input_scalar_datatype, al, 8, null_mut());
        assert_eq!(s, rocsparse_status_invalid_size);
        mark("sptrsv_get_output");
        let mut pos = 0i64;
        let p = &mut pos as *mut i64 as *mut c_void;
        let zp = rocsparse_sptrsv_output_::rocsparse_sptrsv_output_zero_pivot_position;
        ok!(rocsparse_sptrsv_get_output(h, d, zp, p, 8, null_mut()));
        assert_eq!(pos, -1);
        mark("end");
        ok!(rocsparse_destroy_sptrsv_descr(d));
        ok!(rocsparse_destroy_handle(h));
    }
}

#[test]
fn solves_check_trace_and_range_as_rocsparse() {
    if std::env::var_os(CHILD).is_some() || setup().is_none() {
        return;
    }
    let lib = library("inject", INJECTION);
    let env = [("ROCSPARSE_DEBUG", "1"), ("ROCSPARSE_ROCTX", "1"), ("NVTX_INJECTION64_PATH", lib.as_str())];
    let (out, err) = child("child_solves", &env);
    let s = |name: &str| (section(&out, name), section(&err, name));

    // The C function's own check: logged under it, not traced.
    let (o, e) = s("spsv_null_x");
    has_lines(e, &arg_block("rocsparse_spsv", "x", 4, "invalid pointer", "pointer is null."));
    assert!(traces(o).is_empty(), "{o}");

    // csrsv's template checks the descriptor; each function above traces the failure.
    let (o, e) = s("spsv_unsorted");
    let cond = "failed on condition '(descr->storage_mode != rocsparse_storage_mode_sorted)'";
    has_lines(e, &arg_block("csrsv_buffer_size_template", "descr", 4, "requires sorted storage", cond));
    assert_eq!(traces(o), ["csrsv_buffer_size", "spsv", "rocsparse_spsv"], "{o}");
    assert_eq!(pushes(e), ["rocsparse_spsv", "spsv", "csrsv_buffer_size_template"], "{e}");

    // 32-bit offsets with 64-bit indices: csrsv's find refuses the configuration with its message.
    let (o, _) = s("spsv_wide");
    assert_eq!(traces(o), ["csrsv_buffer_size_find", "csrsv_buffer_size", "spsv", "rocsparse_spsv"], "{o}");
    let msg = "invalid precision configuration: i_type: rocsparse_indextype_i32, j_type: rocsparse_indextype_i64, \
               t_type: rocsparse_datatype_f64_r";
    assert_eq!(messages(o), [msg, "none", "none", "none"], "{o}");

    // A COO solve before its analysis: coosv's message.
    let (o, e) = s("spsv_coo_unanalysed");
    assert_eq!(traces(o), ["coosv_solve_template", "coosv_solve", "spsv", "rocsparse_spsv"], "{o}");
    let msg = "sorted_coo2csr_info is not available, it looks like the analysis phase of this algorithm was not \
               previously executed.";
    assert_eq!(messages(o)[0], msg, "{o}");
    assert_eq!(pushes(e), ["rocsparse_spsv", "spsv", "coosv_solve_template"], "{e}");

    // The ranges of the stages that succeed, nested as rocSPARSE's functions call each other; within
    // trm_analysis, the row map's sort of an identity permutation by level.
    for (name, want) in [
        ("spsv_buffer_size", &["rocsparse_spsv", "spsv", "csrsv_buffer_size_template"][..]),
        (
            "spsv_preprocess",
            &[
                "rocsparse_spsv",
                "spsv",
                "csrsv_analysis_template",
                "trm_analysis",
                IDENTITY_SORT[0],
                IDENTITY_SORT[1],
                IDENTITY_SORT[2],
                IDENTITY_SORT[3],
            ],
        ),
        ("spsv_compute", &["rocsparse_spsv", "spsv", "csrsv_solve_template", "csrsv_solve_dispatch"]),
        ("spsm_buffer_size", &["rocsparse_spsm", "spsm", "csrsm_buffer_size_quickreturn", "csrsm_buffer_size_core"]),
        (
            "spsm_preprocess",
            &[
                "rocsparse_spsm",
                "spsm",
                "csrsm_analysis_quickreturn",
                "csrsm_analysis_core",
                "trm_analysis",
                IDENTITY_SORT[0],
                IDENTITY_SORT[1],
                IDENTITY_SORT[2],
                IDENTITY_SORT[3],
            ],
        ),
        (
            "spsm_compute",
            &[
                "rocsparse_spsm",
                "spsm",
                "spsm_solve_NT_NT",
                "csrsm_solve_quickreturn",
                "csrsm_solve_core",
                "csrsm_solve_dispatch",
            ],
        ),
        (
            "sptrsv_analysis",
            &[
                "rocsparse_sptrsv",
                "sptrsv",
                "csrsv_analysis_template",
                "trm_analysis",
                IDENTITY_SORT[0],
                IDENTITY_SORT[1],
                IDENTITY_SORT[2],
                IDENTITY_SORT[3],
            ],
        ),
        (
            "sptrsv_compute",
            &["rocsparse_sptrsv", "sptrsv", "convert_scalars", "csrsv_solve_template", "csrsv_solve_dispatch"],
        ),
        ("sptrsv_get_output", &["rocsparse_sptrsv_get_output", "csrsv_zero_pivot"]),
    ] {
        let (o, e) = s(name);
        assert_eq!(pushes(e), want, "{name}: {e}");
        assert!(traces(o).is_empty(), "{name}: {o}");
        assert_eq!(e.matches("nvtx push").count(), e.matches("nvtx pop").count(), "{name}: {e}");
    }

    // A symmetric matrix: csritsv's analysis refuses it, each function above traces it.
    let (o, e) = s("spitsv_symmetric");
    let want = [
        "csritsv_info_analysis",
        "csritsv_analysis_template",
        "spitsv_template",
        "spitsv_dynamic_dispatch",
        "rocsparse_spitsv",
    ];
    assert_eq!(traces(o), want, "{o}");
    let ranges = ["rocsparse_spitsv", "spitsv_dynamic_dispatch", "spitsv_template", "csritsv_analysis_template"];
    assert_eq!(pushes(e), [&ranges[..], &["csritsv_info_analysis"]].concat(), "{e}");

    // The computation before the analysis: sptrsv's message.
    let (o, _) = s("sptrsv_early");
    assert_eq!(traces(o), ["sptrsv", "rocsparse_sptrsv"], "{o}");
    let msg = "invalid stage, the stage rocsparse_sptrsv_stage_analysis must be executed before the stage \
               rocsparse_sptrsv_stage_compute";
    assert_eq!(messages(o), [msg, "none"], "{o}");

    // Inputs fixed by a stage, and of the wrong size.
    let (o, e) = s("sptrsv_set_input");
    assert_eq!(traces(o), ["rocsparse_sptrsv_set_input"], "{o}");
    let msg = "rocsparse_sptrsv_set_input cannot modify the descriptor after any of the stages \
               rocsparse_sptrsv_stage was executed";
    assert_eq!(messages(o), [msg], "{o}");
    let cond = "failed on condition 'data_size_in_bytes != sizeof(rocsparse_datatype)'";
    has_lines(e, &arg_block("rocsparse_sptrsv_set_input", "data_size_in_bytes", 4, "invalid size", cond));
}

/// The ranges trm_analysis pushes to sort the rows by level.
const IDENTITY_SORT: [&str; 4] = [
    "create_identity_permutation_template",
    "create_identity_permutation_core",
    "radix_sort_pairs_buffer_size",
    "radix_sort_pairs",
];
