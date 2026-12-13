//! zlocm's triangular solves (csrsv, bsrsv, csrsm, bsrsm, csritsv) under rocSPARSE's debugging and ROCTX switches:
//! argument checks logged by the function of rocSPARSE 7.2.4 that makes them (its argument names, indices and
//! condition text), failures traced by each function with `RETURN_IF_ROCSPARSE_ERROR` up to the C function, and the
//! ROCTX ranges of rocSPARSE's functions nested as it nests them (none for `rocsparse_csrsv_clear`, which has no
//! `ROCSPARSE_ROUTINE_TRACE`). The scenario runs in a child process of this test binary (the switches and NVTX are
//! read once per process); the test passes without checking when there is no CUDA device.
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
const CHILD: &str = "ZLOCM_ROCSPARSE_DEBUG_SOLVE_CHILD";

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

/// Builds the NVTX injection library in the target's temporary directory: its path.
fn injection() -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rocsparse_debug_solve");
    std::fs::create_dir_all(&dir).unwrap();
    let (src, lib) = (dir.join("inject.c"), dir.join("libinject.so"));
    std::fs::write(&src, INJECTION).unwrap();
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

/// Marks the start of step `n` on stdout and stderr.
fn step(n: u32) {
    println!("-- step {n}");
    eprintln!("-- step {n}");
}

const NONE: rocsparse_operation = rocsparse_operation_::rocsparse_operation_none;
const CONJ: rocsparse_operation = rocsparse_operation_::rocsparse_operation_conjugate_transpose;
const ROW: rocsparse_direction = rocsparse_direction_::rocsparse_direction_row;
const REUSE: rocsparse_analysis_policy = rocsparse_analysis_policy_::rocsparse_analysis_policy_reuse;
const AUTO: rocsparse_solve_policy = rocsparse_solve_policy_::rocsparse_solve_policy_auto;

fn mat_info() -> rocsparse_mat_info {
    let mut i = null_mut();
    ok!(rocsparse_create_mat_info(&mut i));
    i
}

#[test]
fn child_solve() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let h = setup().expect("a device");
    // A lower triangle [[2, 0], [1, 4]] and a stand-in for arrays the checks refuse before reading.
    let (ptr, ind, val) = (dev(&[0i32, 1, 3]), dev(&[0i32, 0, 1]), dev(&[2.0f64, 1.0, 4.0]));
    let p = 0x1000 as *const f64;
    let pi = 0x1000 as *const i32;
    let d = descr(0);
    let buf = dev(&[0u8; 1 << 16]) as *mut c_void;
    let (one, mut pos, mut size) = (1.0f64, 0i32, 0usize);
    // The objects made before the steps, whose functions have ranges of their own.
    let sym = descr(0);
    ok!(rocsparse_set_mat_type(sym, rocsparse_matrix_type_::rocsparse_matrix_type_symmetric));
    let (y, b) = (dev(&[0.0f64; 2]), dev(&[2.0f64, 5.0]));
    let [i2, i3, i4, i5, i6, i7, i, i11] = std::array::from_fn(|_| mat_info());
    unsafe {
        step(1);
        let s = rocsparse_csrsv_zero_pivot(h, null_mut(), null_mut(), &mut pos);
        assert_eq!(s, rocsparse_status_invalid_pointer);
        step(2);
        assert_eq!(rocsparse_csrsv_clear(h, null_mut(), i2), rocsparse_status_invalid_pointer);
        step(3);
        let s = rocsparse_dcsrsv_buffer_size(h, NONE, 2, 3, sym, val, ptr, ind, i3, &mut size);
        assert_eq!(s, rocsparse_status_not_implemented);
        step(4);
        let s = rocsparse_dcsrsv_solve(h, NONE, 2, 3, &one, d, val, ptr, ind, i4, val, y, AUTO, buf);
        assert_eq!(s, rocsparse_status_invalid_pointer);
        step(5);
        let s = rocsparse_dbsrsv_buffer_size(h, ROW, NONE, 1, 1, d, p, pi, pi, 0, i5, &mut size);
        assert_eq!(s, rocsparse_status_invalid_size);
        step(6);
        let s = rocsparse_dbsrsv_analysis(h, ROW, CONJ, 1, 1, d, p, pi, pi, 2, i6, REUSE, AUTO, buf);
        assert_eq!(s, rocsparse_status_not_implemented);
        step(7);
        let s = rocsparse_dcsrsm_solve(h, NONE, NONE, 2, 1, 3, &one, d, val, ptr, ind, b, 1, i7, AUTO, buf);
        assert_eq!(s, rocsparse_status_invalid_size);
        step(8);
        ok!(rocsparse_dcsrsm_buffer_size(h, NONE, NONE, 2, 1, 3, &one, d, val, ptr, ind, b, 2, i, AUTO, &mut size));
        ok!(rocsparse_dcsrsm_analysis(h, NONE, NONE, 2, 1, 3, &one, d, val, ptr, ind, b, 2, i, REUSE, AUTO, buf));
        ok!(rocsparse_dcsrsm_solve(h, NONE, NONE, 2, 1, 3, &one, d, val, ptr, ind, b, 2, i, AUTO, buf));
        assert_eq!(get(b, 2), [1.0, 1.0]);
        step(9);
        let x = 0x1000 as *mut f64;
        let s = rocsparse_dbsrsm_solve(h, ROW, NONE, NONE, 1, 1, 1, &one, d, p, pi, pi, 2, i, p, 2, x, 1, AUTO, buf);
        assert_eq!(s, rocsparse_status_invalid_size);
        step(10);
        assert_eq!(rocsparse_bsrsm_zero_pivot(h, i, null_mut()), rocsparse_status_invalid_pointer);
        step(11);
        let mut iters = 4;
        let s = rocsparse_dcsritsv_solve_ex(
            h,
            &mut iters,
            0,
            null(),
            null_mut(),
            NONE,
            2,
            3,
            &one,
            d,
            val,
            ptr,
            ind,
            i11,
            val,
            y,
            AUTO,
            buf,
        );
        assert_eq!(s, rocsparse_status_invalid_pointer);
        step(12);
        assert_eq!(rocsparse_csritsv_zero_pivot(h, d, null_mut(), &mut pos), rocsparse_status_invalid_pointer);
        step(13);
        ok!(rocsparse_destroy_handle(h));
    }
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

/// The part of `text` from the marker of step `n` to the next.
fn part(text: &str, n: u32) -> &str {
    let start = text.find(&format!("-- step {n}\n")).unwrap_or_else(|| panic!("no step {n} in:\n{text}"));
    let rest = &text[start..];
    let end = rest.find(&format!("-- step {}\n", n + 1)).unwrap_or(rest.len());
    &rest[..end]
}

/// The functions traced (`rocSPARSE.error.trace`) in `out`, in order.
fn traces(out: &str) -> Vec<&str> {
    out.lines()
        .filter_map(|l| l.split_once("// rocSPARSE.error.trace:   { \"function\": \"").map(|(_, f)| f))
        .map(|f| f.trim_end_matches("\","))
        .collect()
}

/// The ranges pushed in `err`, each as the path of the ranges open then (`a/b/c`); the pops balance the pushes.
fn ranges(err: &str) -> Vec<String> {
    let (mut open, mut paths) = (Vec::new(), Vec::new());
    for l in err.lines() {
        if let Some(name) = l.strip_prefix("nvtx push ") {
            open.push(name);
            paths.push(open.join("/"));
        } else if l == "nvtx pop" {
            assert!(open.pop().is_some(), "unbalanced pop in:\n{err}");
        }
    }
    assert!(open.is_empty(), "unclosed ranges {open:?} in:\n{err}");
    paths
}

/// Asserts `text` has `block`, its lines in a row once the file and line lines are left out.
fn has_block(text: &str, block: &[String]) {
    let skipped = |l: &&str| l.contains("\"file\"      :") || l.contains("\"line\"      :");
    let lines: Vec<&str> = text.lines().filter(|l| !skipped(l)).collect();
    let found = lines.windows(block.len()).any(|w| w.iter().zip(block).all(|(a, b)| a == b));
    assert!(found, "missing block {block:#?} in:\n{text}");
}

#[test]
fn solves_check_trace_and_nest_ranges_as_rocsparse() {
    if std::env::var_os(CHILD).is_some() || setup().is_none() {
        return;
    }
    let lib = injection();
    let env = [("ROCSPARSE_DEBUG", "1"), ("ROCSPARSE_ROCTX", "1"), ("NVTX_INJECTION64_PATH", lib.as_str())];
    let (out, err) = child("child_solve", &env);
    let (ptr_null, size_neg) = ("pointer is null.", "invalid size");
    let cond = |c: &str| format!("failed on condition '{c}'");
    let (inv_p, ni) = ("invalid pointer", "not implemented");
    // Step: the argument block (function, arg, index, status, message), the traces, the ranges.
    type Want<'a> = (u32, (&'a str, &'a str, i32, &'a str, String), Vec<&'a str>, Vec<&'a str>);
    let wants: Vec<Want> = vec![
        // A Traced C function (its checks its own; no automatic trace).
        (
            1,
            ("rocsparse_csrsv_zero_pivot", "info", 1, inv_p, ptr_null.into()),
            vec![],
            vec!["rocsparse_csrsv_zero_pivot"],
        ),
        // A Plain one: no range.
        (2, ("rocsparse_csrsv_clear", "descr", 1, inv_p, ptr_null.into()), vec![], vec![]),
        // Wrappers: the template's checks, the C function's trace.
        (
            3,
            (
                "csrsv_buffer_size_template",
                "descr",
                4,
                ni,
                cond(
                    "(descr->type != rocsparse_matrix_type_general && descr->type != rocsparse_matrix_type_triangular)",
                ),
            ),
            vec!["rocsparse_dcsrsv_buffer_size"],
            vec!["rocsparse_dcsrsv_buffer_size", "rocsparse_dcsrsv_buffer_size/csrsv_buffer_size_template"],
        ),
        (
            5,
            ("bsrsv_buffer_size_impl", "block_dim", 9, size_neg, cond("(block_dim <= 0)")),
            vec!["rocsparse_dbsrsv_buffer_size"],
            vec!["rocsparse_dbsrsv_buffer_size", "rocsparse_dbsrsv_buffer_size/bsrsv_buffer_size_impl"],
        ),
        (
            6,
            (
                "bsrsv_analysis_template",
                "trans",
                2,
                ni,
                cond("(trans != rocsparse_operation_none && trans != rocsparse_operation_transpose)"),
            ),
            vec!["rocsparse_dbsrsv_analysis"],
            vec!["rocsparse_dbsrsv_analysis", "rocsparse_dbsrsv_analysis/bsrsv_analysis_template"],
        ),
        // A check in a nested `*_checkarg`, traced by the `*_impl` that called it.
        (
            7,
            ("csrsm_solve_checkarg", "ldb", 12, size_neg, cond("(trans_B == rocsparse_operation_none && ldb < m)")),
            vec!["csrsm_solve_impl", "rocsparse_dcsrsm_solve"],
            vec![
                "rocsparse_dcsrsm_solve",
                "rocsparse_dcsrsm_solve/csrsm_solve_impl",
                "rocsparse_dcsrsm_solve/csrsm_solve_impl/csrsm_solve_checkarg",
            ],
        ),
        (
            9,
            (
                "bsrsm_solve_checkarg",
                "ldx",
                17,
                size_neg,
                cond("((trans_X == rocsparse_operation_none) && (ldx < mb * block_dim))"),
            ),
            vec!["bsrsm_solve_impl", "rocsparse_dbsrsm_solve"],
            vec![
                "rocsparse_dbsrsm_solve",
                "rocsparse_dbsrsm_solve/bsrsm_solve_impl",
                "rocsparse_dbsrsm_solve/bsrsm_solve_impl/bsrsm_solve_checkarg",
                "rocsparse_dbsrsm_solve/bsrsm_solve_impl/bsrsm_solve_checkarg/bsrsm_solve_quickreturn",
            ],
        ),
        (
            10,
            ("rocsparse_bsrsm_zero_pivot", "position", 2, inv_p, ptr_null.into()),
            vec![],
            vec!["rocsparse_bsrsm_zero_pivot"],
        ),
        (
            11,
            ("csritsv_solve_ex_impl", "info", 13, inv_p, cond("(m > 0 && info->csritsv_info == nullptr)")),
            vec!["rocsparse_dcsritsv_solve_ex"],
            vec!["rocsparse_dcsritsv_solve_ex", "rocsparse_dcsritsv_solve_ex/csritsv_solve_ex_impl"],
        ),
        (
            12,
            ("rocsparse_csritsv_zero_pivot", "info", 2, inv_p, ptr_null.into()),
            vec![],
            vec!["rocsparse_csritsv_zero_pivot"],
        ),
    ];
    for (n, (f, arg, i, status, msg), traced, nested) in wants {
        let (o, e) = (part(&out, n), part(&err, n));
        has_block(e, &arg_block(f, arg, i, status, &msg));
        assert_eq!(e.matches("rocSPARSE.argument.error").count(), 1, "step {n}:\n{e}");
        assert_eq!(traces(o), traced, "step {n}:\n{o}");
        assert_eq!(ranges(e), nested, "step {n}:\n{e}");
    }
    // A failure in the dispatch, traced by each function up to the C one.
    let (o, e) = (part(&out, 4), part(&err, 4));
    assert!(!e.contains("rocSPARSE.argument.error"), "{e}");
    assert_eq!(traces(o), ["csrsv_solve_dispatch", "csrsv_solve_template", "rocsparse_dcsrsv_solve"], "{o}");
    let s = "rocsparse_dcsrsv_solve";
    let want =
        [s.to_string(), format!("{s}/csrsv_solve_template"), format!("{s}/csrsv_solve_template/csrsv_solve_dispatch")];
    assert_eq!(ranges(e), want, "{e}");
    // csrsm with one right-hand side runs csrsv's templates within its core.
    let (o, e) = (part(&out, 8), part(&err, 8));
    assert!(traces(o).is_empty() && !e.contains("rocSPARSE.argument.error"), "{o}\n{e}");
    let mut want = Vec::new();
    for (stage, inner) in [
        ("buffer_size", "csrsv_buffer_size_template/radix_sort_pairs_buffer_size"),
        ("analysis", "csrsv_analysis_template/trm_analysis"),
        ("solve", "csrsv_solve_template/csrsv_solve_dispatch"),
    ] {
        let (c, i) = (format!("rocsparse_dcsrsm_{stage}"), format!("csrsm_{stage}_impl"));
        want.push(c.clone());
        want.push(format!("{c}/{i}"));
        want.push(format!("{c}/{i}/csrsm_{stage}_checkarg"));
        want.push(format!("{c}/{i}/csrsm_{stage}_checkarg/csrsm_{stage}_quickreturn"));
        want.push(format!("{c}/{i}/csrsm_{stage}_core"));
        let mut path = format!("{c}/{i}/csrsm_{stage}_core");
        for r in inner.split('/') {
            path = format!("{path}/{r}");
            want.push(path.clone());
        }
        // Within trm_analysis, the row map's sort of an identity permutation by level.
        if stage == "analysis" {
            let leaves = ["create_identity_permutation_template/create_identity_permutation_core"];
            for leaf in leaves.into_iter().chain(["radix_sort_pairs_buffer_size", "radix_sort_pairs"]) {
                let mut p = path.clone();
                for r in leaf.split('/') {
                    p = format!("{p}/{r}");
                    want.push(p.clone());
                }
            }
        }
    }
    assert_eq!(ranges(e), want, "{e}");
}
