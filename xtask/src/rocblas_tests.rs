//! `cargo xtask gen rocblas-tests`: the rocBLAS function tests, one per exported BLAS function of zlocm-rocblas.
//!
//! Reads rocBLAS's declarations (crates/zlocm-rocblas-sys/src/rocblas.rs) and the export list, names each BLAS
//! function's family (`rocblas_cgemv_strided_batched_64`: gemv, strided batched, `_64`) and writes
//! tests/integration/rocblas_blas.rs: per function, a test running its family's problem
//! (tests/integration/common/rocblas_families.rs) through the harness (common/rocblas.rs), its arguments taken from
//! the problem by parameter name (sizes, enumerations, `_ex` types, operands as pointers, arrays of pointers or
//! strided); and tests/integration/rocblas_capture.rs: per batched function (arrays of pointers), the same test
//! captured into a graph and replayed. It prints the exported functions it leaves to the hand-written tests
//! (tests/integration/rocblas.rs).

use crate::util::{die, exports, re, read, root, rustfmt, write};
use std::collections::HashMap;

const FAMILIES: &[&str] = &[
    "axpy", "copy", "swap", "scal", "dotu", "dotc", "dot", "nrm2", "asum", "amax", "amin", "rotmg", "rotm", "rotg",
    "rot", "gemv", "gbmv", "hemv", "symv", "hbmv", "sbmv", "hpmv", "spmv", "geru", "gerc", "ger", "her2", "her",
    "syr2", "syr", "hpr2", "hpr", "spr2", "spr", "trmv", "trsv", "tbmv", "tbsv", "tpmv", "tpsv", "gemmt", "gemm",
    "geam", "dgmm", "symm", "hemm", "syrkx", "syrk", "herkx", "herk", "syr2k", "her2k", "trmm", "trsm", "trtri",
];
const PREFIXES: &[&str] =
    &["s", "d", "c", "z", "h", "cs", "zd", "sc", "dz", "is", "id", "ic", "iz", "hsh", "hss", "tst", "tss", "bf"];
const EX: &[&str] = &["axpy", "dot", "dotc", "nrm2", "rot", "scal", "gemm", "geam", "syrk", "trsm"];
const ENUMS: &[&str] = &[
    "rocblas_operation",
    "rocblas_fill",
    "rocblas_diagonal",
    "rocblas_side",
    "rocblas_gemm_algo",
    "rocblas_geam_ex_operation",
];
const INTS: &[&str] = &["rocblas_int", "i64", "i32", "u32"];
/// Families whose packed matrix is AP in some declarations, A in others.
const PACKED: &[&str] = &["spmv", "hpmv", "tpmv", "tpsv", "spr", "spr2", "hpr", "hpr2"];

fn alias(f: &str) -> &str {
    match f {
        "dotu" => "dot",
        "amax" => "iamax",
        "amin" => "iamin",
        _ => f,
    }
}

/// (family, variant, wide) of `name`, or None.
fn family(name: &str) -> Option<(String, &'static str, bool)> {
    let mut base = &name["rocblas_".len()..];
    let wide = base.ends_with("_64");
    if wide {
        base = &base[..base.len() - 3];
    }
    let m = re(r"^(\w+?)(_strided_batched|_batched)?(_ex)?$").captures(base)?;
    let core = &m[1];
    let variant = match m.get(2).map(|g| g.as_str()) {
        Some("_strided_batched") => "Strided",
        Some(_) => "Batched",
        None => "Plain",
    };
    if m.get(3).is_some() {
        return EX.contains(&core).then(|| (format!("{core}_ex"), variant, wide));
    }
    let mut families = FAMILIES.to_vec();
    families.sort_by_key(|f| std::cmp::Reverse(f.len()));
    families
        .iter()
        .find(|f| core.ends_with(**f) && PREFIXES.contains(&&core[..core.len() - f.len()]))
        .map(|f| (alias(f).to_string(), variant, wide))
}

/// The type `t` without its pointers, and their number.
fn depth(t: &str) -> (String, usize) {
    let strip = re(r"^\*(const|mut)\s+");
    let (mut t, mut d) = (t.to_string(), 0);
    while t.starts_with('*') {
        t = strip.replace(&t, "").into_owned();
        d += 1;
    }
    (t, d)
}

fn argument(fam: &str, variant: &str, n: &str, t: &str) -> String {
    let mut ln = n.to_lowercase();
    if ln == "results" {
        ln = "result".into();
    }
    if PACKED.contains(&fam) {
        ln = re(r"^(stride_?)?a$").replace(&ln, "${1}ap").into_owned();
    }
    if ENUMS.contains(&t) {
        return format!("p.e(\"{ln}\")");
    }
    if t == "rocblas_stride" {
        if ln == "stride_inva" && fam == "trsm_ex" {
            return "0".into();
        }
        return format!("p.stride(\"{}\")", re(r"^stride_?").replace(&ln, ""));
    }
    if t == "rocblas_datatype" {
        let key = &ln[..ln.len().saturating_sub("_type".len())];
        let key = match key {
            "execution" | "compute" => "exec",
            "results" => "result",
            k => k,
        };
        return format!("p.dtype(\"{key}\")");
    }
    if INTS.contains(&t) {
        return format!("p.int(\"{ln}\")");
    }
    let (base, d) = depth(t);
    if base == "c_void" {
        if ln == "inva" {
            return "p.null()".into();
        }
        let arrays = match fam {
            "gemm_ex" => "abcd",
            "trsm_ex" => "ab",
            _ => "xy",
        };
        if variant == "Batched" && ln.len() == 1 && arrays.contains(ln.as_str()) {
            return format!("p.varray(\"{ln}\")");
        }
        return format!("p.vptr(\"{ln}\")");
    }
    let rust = if base == "rocblas_int" { "i32" } else { &base };
    match d {
        1 => format!("p.ptr::<{rust}>(\"{ln}\")"),
        2 => format!("p.array::<{rust}>(\"{ln}\").cast()"),
        _ => die(&format!("{n}: {t}")),
    }
}

pub fn run(_args: &[&str]) {
    let root = root();
    let bindings = read(root.join("crates/zlocm-rocblas-sys/src/rocblas.rs"));
    let mut exports = exports(root.join("crates/zlocm-rocblas/exports-rocblas.txt"));
    exports.sort();

    let mut decls: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for m in re(r"(?s)pub fn (rocblas_\w+)\((.*?)\)\s*(?:->\s*([^;]+))?;").captures_iter(&bindings) {
        let mut params = Vec::new();
        for p in m[2].split(',') {
            let p = crate::util::squeeze(p);
            if let Some((n, t)) = p.split_once(':') {
                params.push((n.trim().to_string(), t.trim().replace("::std::os::raw::", "")));
            }
        }
        decls.insert(m[1].to_string(), params);
    }

    let (mut tests, mut captured, mut left) = (Vec::new(), Vec::new(), Vec::new());
    for name in &exports {
        let params = decls.get(name).filter(|p| !p.is_empty());
        let fam = params.filter(|p| p[0].1 == "rocblas_handle").and_then(|_| family(name));
        let (Some(params), Some((f, variant, wide))) = (params, fam) else {
            left.push(name.clone());
            continue;
        };
        let args: Vec<String> = std::iter::once("p.h".to_string())
            .chain(params[1..].iter().map(|(n, t)| argument(&f, variant, n, t)))
            .collect();
        let (short, args) = (&name["rocblas_".len()..], args.join(", "));
        let test = |run: &str| {
            format!(
                "#[test]\nfn {short}() {{\n    {run}(\"{f}\", Variant::{variant}, {wide}, |p| unsafe {{ zlocm_rocblas::{name}({args}) }});\n}}\n"
            )
        };
        tests.push(test("run"));
        if variant == "Batched" {
            captured.push(test("run_captured"));
        }
    }

    let head = "// Generated by `cargo xtask gen rocblas-tests` from rocBLAS's declarations and zlocm-rocblas's export list. \
                Do not edit.\n";
    let harness = "#![allow(clippy::unnecessary_cast)]\n\n\
                   #[path = \"common/rocblas.rs\"]\nmod harness;\n#[path = \"common/rocblas_families.rs\"]\nmod families;\n\n";
    let blas = root.join("tests/integration/rocblas_blas.rs");
    write(
        &blas,
        &format!(
            "{head}\
             //! Every BLAS function of zlocm's rocBLAS on this machine's cuBLAS against the CPU: each runs its family's problem\n\
             //! (common/rocblas_families.rs) through the harness (common/rocblas.rs). Each test fails without a CUDA device\n\
             //! or cuBLAS.\n\
             {harness}use harness::{{Variant, run}};\nuse zlocm_rocblas_sys::*;\n\n{}",
            tests.join("\n")
        ),
    );
    let capture = root.join("tests/integration/rocblas_capture.rs");
    write(
        &capture,
        &format!(
            "{head}\
             //! Every batched BLAS function of zlocm's rocBLAS (arrays of pointers) captured into a graph on the handle's stream\n\
             //! in device pointer mode, then replayed, against the CPU: the harness of `rocblas_blas.rs` (common/rocblas.rs).\n\
             //! Each test fails without a CUDA device or cuBLAS.\n\
             {harness}use harness::{{Variant, run_captured}};\nuse zlocm_rocblas_sys::*;\n\n{}",
            captured.join("\n")
        ),
    );
    rustfmt(&[blas, capture], &[]);
    println!("{} tests, {} captured; left to the hand-written tests:", tests.len(), captured.len());
    for n in left {
        println!("  {n}");
    }
}
