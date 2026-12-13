//! The incomplete factorizations' (csrilu0, csric0, bsrilu0, bsric0) debugging output as rocSPARSE's source gives
//! it: argument checks logged under the function performing them (a template, `*_impl` or `*_checkarg`, or the C
//! function itself) with its argument index and condition text, failures traced at each `RETURN_IF_ROCSPARSE_ERROR`
//! on the way out (none where the C function returns a check's status itself), and ROCTX ranges nested as its
//! `ROCSPARSE_ROUTINE_TRACE`s nest. Each run is a child process of this test binary (the switches and NVTX are read
//! once per process); the test fails when there is no CUDA device.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ffi::c_void;
use std::process::Command;
use std::ptr::null_mut;

/// The variable telling this binary it runs as the child.
const CHILD: &str = "ZLOCM_ROCSPARSE_DEBUG_PRECOND_CHILD";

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

/// Builds the injection library in the target's temporary directory: its path.
fn injection() -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rocsparse_debug_precond");
    std::fs::create_dir_all(&dir).unwrap();
    let (src, lib) = (dir.join("inject.c"), dir.join("libinject.so"));
    std::fs::write(&src, INJECTION).unwrap();
    let st = Command::new("cc").args(["-shared", "-fPIC", "-o"]).arg(&lib).arg(&src).status().unwrap();
    assert!(st.success(), "cc failed");
    lib.to_str().unwrap().to_string()
}

/// Marks the start of scenario `k` on both streams.
fn mark(k: &str) {
    println!("-- {k}");
    eprintln!("-- {k}");
}

/// The calls of the scenarios, each after its mark, in the child.
#[test]
fn child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    use rocsparse_analysis_policy_::*;
    use rocsparse_solve_policy_::*;
    let h = setup().expect("a device");
    let d = descr(0);
    let mut info = null_mut();
    ok!(rocsparse_create_mat_info(&mut info));
    let p = 0x1000 as *mut f64;
    let pi = 0x1000 as *mut i32;
    let row = dev(&[0i32, 1, 2]);
    let col = dev(&[0i32, 1]);
    let val = dev(&[2.0f64, 4.0]);
    let mut size = 0usize;
    unsafe {
        mark("analysis-nnz");
        let s = rocsparse_dcsrilu0_analysis(h, 2, -1, d, p, pi, pi, info, 0, 0, p.cast());
        assert_eq!(s, rocsparse_status_invalid_size);
        mark("ic0-no-analysis");
        let s = rocsparse_dcsric0(h, 2, 2, d, p, pi, pi, info, rocsparse_solve_policy_auto, p.cast());
        assert_eq!(s, rocsparse_status_invalid_pointer);
        mark("bsrilu0-block-dim");
        let s = rocsparse_dbsrilu0_buffer_size(h, 0, 2, 2, d, p, pi, pi, 0, info, &mut size);
        assert_eq!(s, rocsparse_status_invalid_size);
        mark("bsric0-zero-pivot");
        assert_eq!(rocsparse_bsric0_zero_pivot(h, info, null_mut()), rocsparse_status_invalid_pointer);
        mark("ilu0-tolerance");
        assert_eq!(rocsparse_csrilu0_set_tolerance(h, info, -1.0), rocsparse_status_invalid_value);
        mark("ic0-tolerance");
        assert_eq!(rocsparse_csric0_set_tolerance(h, info, -1.0), rocsparse_status_invalid_value);
        mark("buffer-size");
        ok!(rocsparse_dcsrilu0_buffer_size(h, 2, 2, d, val, row, col, info, &mut size));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        mark("analysis");
        let force = rocsparse_analysis_policy_force;
        ok!(rocsparse_dcsrilu0_analysis(h, 2, 2, d, val, row, col, info, force, rocsparse_solve_policy_auto, buf));
        mark("reuse");
        let reuse = rocsparse_analysis_policy_reuse;
        ok!(rocsparse_dcsric0_analysis(h, 2, 2, d, val, row, col, info, reuse, rocsparse_solve_policy_auto, buf));
        mark("factor");
        ok!(rocsparse_dcsrilu0(h, 2, 2, d, val, row, col, info, rocsparse_solve_policy_auto, buf));
        mark("end");
        ok!(rocsparse_destroy_mat_info(info));
        ok!(rocsparse_destroy_mat_descr(d));
        ok!(rocsparse_destroy_handle(h));
    }
}

/// The part of `text` after the mark of scenario `k`, up to the next mark.
fn part<'a>(text: &'a str, k: &str) -> &'a str {
    let rest = text.split_once(&format!("-- {k}\n")).unwrap_or_else(|| panic!("no {k} in:\n{text}")).1;
    rest.split("\n-- ").next().unwrap()
}

/// The NVTX ranges of `err`: `+name` per push, `-` per pop.
fn ranges(err: &str) -> Vec<String> {
    err.lines()
        .filter_map(|l| match l.strip_prefix("nvtx push ") {
            Some(n) => Some(format!("+{n}")),
            None => (l == "nvtx pop").then(|| "-".to_string()),
        })
        .collect()
}

/// `names` entered and left, each inside the one before.
fn nested(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| format!("+{n}")).chain(names.iter().map(|_| "-".to_string())).collect()
}

/// The functions of the error traces of `out`, in order.
fn traces(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.split_once("// rocSPARSE.error.trace:   { \"function\": \"").map(|(_, f)| f))
        .map(|f| f.trim_end_matches("\",").to_string())
        .collect()
}

/// Whether `err` holds rocSPARSE's argument-error block (without file and line) for `function`'s argument `arg`.
fn has_block(err: &str, function: &str, arg: &str, i: i32, status: &str, msg: &str) {
    for l in [
        format!("// rocSPARSE.argument.error: {{ \"function\"  : \"{function}\","),
        format!("//                             \"arg\"       : \"{arg}\","),
        format!("//                             \"arg_index\" : \"{i}\","),
        format!("//                             \"status\"    : \"{status}\","),
        format!("//                             \"msg\"       : \"{msg}\" }}"),
    ] {
        assert!(err.lines().any(|t| t == l), "missing line {l:?} in:\n{err}");
    }
}

#[test]
fn factorizations_log_trace_and_nest_as_rocsparse() {
    if std::env::var_os(CHILD).is_some() || setup().is_none() {
        return;
    }
    let lib = injection();
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--exact", "child", "--nocapture", "--test-threads=1"]).env(CHILD, "1");
    c.env_remove("ROCSPARSE_DEBUG_ARGUMENTS_VERBOSE").env_remove("ROCSPARSE_DEBUG_KERNEL_LAUNCH");
    c.envs([("ROCSPARSE_DEBUG", "1"), ("ROCSPARSE_ROCTX", "1"), ("NVTX_INJECTION64_PATH", lib.as_str())]);
    let o = c.output().unwrap();
    let (out, err) = (String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(o.status.success(), "child failed:\n{out}\n{err}");

    // A Wrapper whose impl calls its checkarg: the check logged there, traced by the impl and the C function.
    let (k, f) = ("analysis-nnz", "rocsparse_dcsrilu0_analysis");
    has_block(part(&err, k), "csrilu0_analysis_checkarg", "nnz", 2, "invalid size", "size is negative.");
    assert_eq!(traces(part(&out, k)), ["csrilu0_analysis_impl", f]);
    assert_eq!(ranges(part(&err, k)), nested(&[f, "csrilu0_analysis_impl", "csrilu0_analysis_checkarg"]));

    let (k, f) = ("ic0-no-analysis", "rocsparse_dcsric0");
    let msg = "failed on condition '((m > 0) && (trm_info == nullptr))'";
    has_block(part(&err, k), "csric0_template", "info", 7, "invalid pointer", msg);
    assert_eq!(traces(part(&out, k)), [f]);
    assert_eq!(ranges(part(&err, k)), nested(&[f, "csric0_template"]));

    let (k, f) = ("bsrilu0-block-dim", "rocsparse_dbsrilu0_buffer_size");
    let msg = "failed on condition '(block_dim == 0)'";
    has_block(part(&err, k), "bsrilu0_buffer_size_impl", "block_dim", 8, "invalid size", msg);
    assert_eq!(traces(part(&out, k)), [f]);
    assert_eq!(ranges(part(&err, k)), nested(&[f, "bsrilu0_buffer_size_impl"]));

    // Traced C functions checking themselves: logged under their own name, not traced.
    let (k, f) = ("bsric0-zero-pivot", "rocsparse_bsric0_zero_pivot");
    has_block(part(&err, k), f, "position", 2, "invalid pointer", "pointer is null.");
    assert!(traces(part(&out, k)).is_empty(), "{out}");
    assert_eq!(ranges(part(&err, k)), nested(&[f]));

    let (k, f) = ("ilu0-tolerance", "rocsparse_csrilu0_set_tolerance");
    has_block(part(&err, k), f, "tol", 2, "invalid value", "failed on condition '(tol < 0)'");
    assert!(traces(part(&out, k)).is_empty(), "{out}");

    // csric0's tolerance checks are plain ifs: nothing logged.
    let k = "ic0-tolerance";
    assert!(!part(&err, k).contains("rocSPARSE") && traces(part(&out, k)).is_empty(), "{err}");
    assert_eq!(ranges(part(&err, k)), nested(&["rocsparse_csric0_set_tolerance"]));

    // Successful calls: the ranges rocSPARSE's path pushes.
    let f = "rocsparse_dcsrilu0_buffer_size";
    let mut want = vec![format!("+{f}"), "+csrilu0_buffer_size_impl".to_string()];
    want.extend(nested(&["csrilu0_buffer_size_checkarg", "csrilu0_buffer_size_quickreturn"]));
    want.extend(nested(&["csrilu0_buffer_size_core", "csrsv_buffer_size_template", "radix_sort_pairs_buffer_size"]));
    want.extend(["-".to_string(), "-".to_string()]);
    assert_eq!(ranges(part(&err, "buffer-size")), want);

    let f = "rocsparse_dcsrilu0_analysis";
    let mut want = vec![format!("+{f}"), "+csrilu0_analysis_impl".to_string()];
    want.extend(nested(&["csrilu0_analysis_checkarg", "csrilu0_analysis_quickreturn"]));
    // Within trm_analysis, the row map's sort of an identity permutation by level.
    want.extend(["+csrilu0_analysis_core".to_string(), "+trm_analysis".to_string()]);
    want.extend(nested(&["create_identity_permutation_template", "create_identity_permutation_core"]));
    want.extend(nested(&["radix_sort_pairs_buffer_size"]));
    want.extend(nested(&["radix_sort_pairs"]));
    want.extend(["-", "-", "-", "-"].map(String::from));
    assert_eq!(ranges(part(&err, "analysis")), want);

    // Reusing csrilu0's analysis makes none.
    let f = "rocsparse_dcsric0_analysis";
    assert_eq!(ranges(part(&err, "reuse")), nested(&[f, "csric0_analysis_template"]));

    let f = "rocsparse_dcsrilu0";
    let mut want = vec![format!("+{f}"), "+csrilu0_template".to_string()];
    want.extend(nested(&["csrilu0_checkarg", "csrilu0_quickreturn"]));
    want.extend(nested(&["csrilu0_core", "csrilu0_dispatch"]));
    want.extend(["-".to_string(), "-".to_string()]);
    assert_eq!(ranges(part(&err, "factor")), want);
    // The successful calls traced nothing: only the four failures' traces.
    assert_eq!(traces(&out).len(), 4, "{out}");
}
