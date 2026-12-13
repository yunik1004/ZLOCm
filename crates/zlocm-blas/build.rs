//! Generates the hipBLAS functions that forward to rocBLAS (`$OUT_DIR/rocblas_forward.rs`, included by
//! `src/hipblas.rs`), as AMD's hipBLAS does (`hipblas.cpp` of ROCm 7.2.4): each hipBLAS function the real library
//! exports, and `src/hipblas.rs` does not write by hand, is paired with the rocBLAS function of its name
//! (`hipblasSgemmStridedBatched_64`: `rocblas_sgemm_strided_batched_64`; `hipblasSetMatrixAsync`:
//! `rocblas_set_matrix_async`), whose parameters are the same in the same order. Enumerations are converted as
//! hipBLAS's `hipblasConvert*` functions do (an unknown value is `HIPBLAS_STATUS_INVALID_ENUM`, a math mode rocBLAS
//! lacks `HIPBLAS_STATUS_NOT_SUPPORTED`), pointers cast, the status converted back; triangular solves and inversions
//! retry once with the device memory rocBLAS asks for, as hipBLAS's `HIPBLAS_DEMAND_ALLOC`.

use std::collections::BTreeMap;
use std::fmt::Write;

/// The functions `src/hipblas.rs` implements by hand: those hipBLAS does not pass straight to rocBLAS.
const BY_HAND: &[&str] = &[
    "hipblasCreate",
    "hipblasSetStream",
    "hipblasGetStream",
    "hipblasGetPointerMode",
    "hipblasGetMathMode",
    "hipblasStatusToString",
    "hipblasHgemmStridedBatched",
    "hipblasSgemmStridedBatched",
    "hipblasDgemmStridedBatched",
    "hipblasCgemmStridedBatched",
    "hipblasZgemmStridedBatched",
];

/// Families written by hand (any precision, batched form or `_64`).
const BY_HAND_PATTERNS: &[&str] =
    &["getrf", "getrs", "geqrf", "gels", "getri", "GemmEx", "GemmBatchedEx", "GemmStridedBatchedEx"];

struct Fn {
    params: Vec<(String, String)>,
}

/// Every `pub fn NAME(params) -> RET;` of a bindgen file.
fn functions(src: &str) -> BTreeMap<String, Fn> {
    let mut out = BTreeMap::new();
    let mut rest = src;
    while let Some(k) = rest.find("pub fn ") {
        rest = &rest[k + 7..];
        let open = rest.find('(').unwrap();
        let name = rest[..open].trim().to_string();
        let mut depth = 0;
        let mut close = 0;
        for (i, c) in rest[open..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let params = split_top(&rest[open + 1..close])
            .into_iter()
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .map(|p| {
                let (n, t) = p.split_once(':').unwrap_or((p.as_str(), ""));
                (n.trim().to_string(), t.split_whitespace().collect::<Vec<_>>().join(" "))
            })
            .collect();
        out.insert(name, Fn { params });
        rest = &rest[close..];
    }
    out
}

/// `s` split at its commas outside brackets.
fn split_top(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth) = (Vec::new(), String::new(), 0);
    for c in s.chars() {
        match c {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    out.push(cur);
    out
}

/// `type` with each of its type names qualified by `module::`.
fn qualify(ty: &str, module: &str) -> String {
    const KEEP: &[&str] =
        &["const", "mut", "f32", "f64", "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "usize", "isize", "bool"];
    let mut out = String::new();
    let b = ty.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < b.len() && ((b[i] as char).is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let word = &ty[start..i];
            let after_path = ty[..start].ends_with("::");
            if !after_path && !KEEP.contains(&word) {
                out.push_str(module);
                out.push_str("::");
            }
            out.push_str(word);
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The rocBLAS name of a hipBLAS function, if rocBLAS has it.
fn rocblas_name(hip: &str, roc: &BTreeMap<String, Fn>) -> Option<String> {
    if hip == "hipblasDestroy" {
        return Some("rocblas_destroy_handle".into());
    }
    let mut n = &hip["hipblas".len()..];
    let s64 = n.ends_with("_64");
    if s64 {
        n = &n[..n.len() - 3];
    }
    let ex = n.ends_with("Ex");
    if ex {
        n = &n[..n.len() - 2];
    }
    let mut batch = "";
    for (a, b) in [("StridedBatched", "_strided_batched"), ("Batched", "_batched")] {
        if let Some(s) = n.strip_suffix(a) {
            n = s;
            batch = b;
            break;
        }
    }
    let tail = format!("{}{batch}{}", if ex { "_ex" } else { "" }, if s64 { "_64" } else { "" });
    let lower = format!("rocblas_{}{tail}", n.to_lowercase());
    let lower_alt =
        format!("rocblas_{}{batch}{}{}", n.to_lowercase(), if ex { "_ex" } else { "" }, if s64 { "_64" } else { "" });
    let mut snake = String::new();
    for (i, c) in n.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            snake.push('_');
        }
        snake.push(c.to_ascii_lowercase());
    }
    let snake = format!("rocblas_{snake}{tail}");
    [lower_alt, lower, snake].into_iter().find(|c| roc.contains_key(c))
}

/// How a hipBLAS argument of type `ty` becomes rocBLAS's.
fn convert(ty: &str, arg: &str) -> String {
    let conv = match ty {
        "hipblasOperation_t::Type" => "operation",
        "hipblasFillMode_t::Type" => "fill",
        "hipblasDiagType_t::Type" => "diagonal",
        "hipblasSideMode_t::Type" => "side",
        "hipDataType::Type" => "datatype",
        "hipblasAtomicsMode_t::Type" => "atomics_mode",
        "hipblasMath_t::Type" => "math_mode",
        "hipblasPointerMode_t::Type" => "pointer_mode",
        _ if ty.starts_with('*') || ty == "hipblasHandle_t" || ty == "hipStream_t" => return format!("{arg}.cast()"),
        _ => return arg.to_string(),
    };
    format!("or_return!(cv::{conv}({arg}))")
}

/// Whether hipBLAS runs a rocBLAS function under `HIPBLAS_DEMAND_ALLOC`: the typed trsm, trsv and trtri.
fn demand_alloc(roc: &str) -> bool {
    let r = roc.trim_end_matches("_64").trim_end_matches("_strided_batched").trim_end_matches("_batched");
    ["trsm", "trsv", "trtri"].iter().any(|f| ["s", "d", "c", "z"].iter().any(|p| r == format!("rocblas_{p}{f}")))
}

fn main() {
    // zlocm's matrix product for what cuBLASLt cannot compute (`src/own.rs`).
    zlocm_kernels_build::compile("kernels");
    // hipBLASLt's logging stream class and hipblaslt_abort, AMD's C++. Built without optimization, so that every
    // inline member and template instance the real library exports is emitted (and exported by the version script).
    println!("cargo:rerun-if-changed=csrc/hipblaslt_ostream.cpp");
    cc::Build::new()
        .cpp(true)
        .file("csrc/hipblaslt_ostream.cpp")
        .flag("-std=c++17")
        .flag("-O0")
        .flag_if_supported("-fno-gnu-unique") // Match ROCm's weak bindings for inline C++ statics.
        .warnings(false)
        .compile("zlocm_hipblaslt_ostream");
    // tests/integration/blas_on_rocblas.rs links zlocm's rocBLAS in, which the library finds in the global scope.
    println!("cargo:rustc-link-arg-tests=-rdynamic");
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let sys = manifest.join("../zlocm-blas-sys");
    let roc_rs = manifest.join("../zlocm-rocblas-sys/src/rocblas.rs");
    for p in [sys.join("src/blas.rs"), sys.join("exports-hipblas.txt"), roc_rs.clone()] {
        println!("cargo:rerun-if-changed={}", p.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
    let hip = functions(&std::fs::read_to_string(sys.join("src/blas.rs")).unwrap());
    let roc = functions(&std::fs::read_to_string(&roc_rs).unwrap());
    let exports = std::fs::read_to_string(sys.join("exports-hipblas.txt")).unwrap();
    let mut out = String::new();
    let mut pairs = String::new();
    for name in exports.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let stem = name.trim_end_matches("_64");
        if BY_HAND.contains(&name) || BY_HAND_PATTERNS.iter().any(|p| stem.contains(p) && !stem.contains("Trsm")) {
            continue;
        }
        let h = hip.get(name).unwrap_or_else(|| panic!("{name}: not declared"));
        let rname = rocblas_name(name, &roc).unwrap_or_else(|| panic!("{name}: no rocBLAS counterpart"));
        let r = &roc[&rname];
        let _ = writeln!(pairs, "    (\"{name}\", \"{rname}\"),");
        assert_eq!(h.params.len(), r.params.len(), "{name} / {rname}: parameters differ");
        let params: Vec<String> =
            h.params.iter().enumerate().map(|(k, (_, t))| format!("p{k}: {}", qualify(t, "hb"))).collect();
        let roc_types: Vec<String> = r.params.iter().map(|(_, t)| qualify(t, "rb")).collect();
        let args: Vec<String> = h.params.iter().enumerate().map(|(k, (_, t))| convert(t, &format!("p{k}"))).collect();
        let _ = writeln!(out, "pub unsafe fn {name}({}) -> hb::hipblasStatus_t::Type {{", params.join(", "));
        let _ = writeln!(
            out,
            "    static F: Sym<unsafe extern \"C\" fn({}) -> rb::rocblas_status> = Sym::new(Lib::Rocblas, c\"{rname}\");",
            roc_types.join(", ")
        );
        let _ = writeln!(out, "    let f = or_return!(F.get());");
        for (k, a) in args.iter().enumerate() {
            let _ = writeln!(out, "    let a{k} = {a};");
        }
        let call: Vec<String> = (0..args.len()).map(|k| format!("a{k}")).collect();
        let call = format!("cv::status(unsafe {{ f({}) }})", call.join(", "));
        if demand_alloc(&rname) {
            let _ = writeln!(out, "    demand_alloc(p0.cast(), || {call})");
        } else {
            let _ = writeln!(out, "    {call}");
        }
        out.push_str("}\n");
    }
    let _ = writeln!(out, "/// Each generated hipBLAS function and the rocBLAS function it calls.");
    let _ = writeln!(out, "pub const FORWARDED: &[(&str, &str)] = &[\n{pairs}];");
    std::fs::write(std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("rocblas_forward.rs"), out)
        .unwrap();
}
