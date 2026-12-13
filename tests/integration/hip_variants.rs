//! zlocm-hip's kernel tests again in other modes, each a nested `cargo test -p zlocm-hip` with the mode's environment:
//! as gfx1250 (the kernel, feature, runtime and trap tests and the instruction tests), with every function compiled
//! apart by nvPTXCompiler (`ZLOCM_SPLIT_BYTES=0`; fails when the CUDA toolkit has no `libnvptxcompiler_static.a`),
//! with code cut in pieces of 7 lines and with LDS in global memory, on both architectures (`hip_matrix.rs` on gfx950
//! only). One mode at a time: each runs whole test binaries on the GPU.

#[path = "common/process.rs"]
mod process;

use process::*;

/// The instruction tests: one kernel file each, compiled for both architectures.
const ISA: &[&str] = &["valu", "valu12", "convert", "scalar", "memory", "matrix2"];

/// zlocm-hip's tests `tests` (and the instruction tests when `isa`) with `env`.
fn hip_tests(what: &str, env: &[(&str, &str)], tests: &[&str], isa: bool) {
    let mut cmd = cargo();
    cmd.args(["test", "-q", "-p", "zlocm-hip"]).envs(env.iter().copied());
    for t in tests.iter().chain(if isa { ISA } else { &[] }) {
        cmd.args(["--test", t]);
    }
    let _gpu = gpu();
    run(what, cmd);
}

#[test]
fn gfx1250() {
    hip_tests("as gfx1250", &[("ZLOCM_ARCH", "gfx1250")], &["kernels", "features", "runtime", "trap"], true);
}

/// The kernel tests with every function compiled apart by nvPTXCompiler (zlocm-so's `libnvptxcompiler.so`, built
/// here).
#[test]
fn ptxcompiler() {
    let Some(lib) = zlocm_libs::ptxcompiler_static() else {
        panic!("the CUDA toolkit has no lib64/libnvptxcompiler_static.a (set CUDA_HOME to a toolkit that has it)")
    };
    let mut build = cargo();
    build.args(["build", "-q", "-p", "zlocm-so", "--message-format=json"]);
    let (ok, out) = output("building zlocm-so", build);
    assert!(ok, "building zlocm-so failed:\n{out}");
    let so = out
        .lines()
        .filter(|l| l.contains("\"reason\":\"build-script-executed\"") && l.contains("/crates/zlocm-so#"))
        .filter_map(|l| l.split("\"out_dir\":\"").nth(1))
        .map(|r| format!("{}/libnvptxcompiler.so", &r[..r.find('"').unwrap()]))
        .find(|p| std::path::Path::new(p).is_file())
        .unwrap_or_else(|| panic!("zlocm-so made no libnvptxcompiler.so of {}", lib.display()));
    let env = [("ZLOCM_PTXCOMPILER", so.as_str()), ("ZLOCM_SPLIT_BYTES", "0"), ("ZLOCM_CACHE", "off")];
    hip_tests("with nvPTXCompiler", &env, &["kernels", "features"], false);
}

#[test]
fn pieces_of_7_lines() {
    let env = [("ZLOCM_RUN_LINES", "7"), ("ZLOCM_CACHE", "off")];
    hip_tests("in pieces of 7 lines", &env, &["kernels", "features", "matrix"], true);
}

#[test]
fn pieces_of_7_lines_gfx1250() {
    let env = [("ZLOCM_ARCH", "gfx1250"), ("ZLOCM_RUN_LINES", "7"), ("ZLOCM_CACHE", "off")];
    hip_tests("in pieces of 7 lines as gfx1250", &env, &["kernels", "features"], true);
}

#[test]
fn global_lds() {
    hip_tests("with LDS in global memory", &[("ZLOCM_GLOBAL_LDS", "1")], &["kernels", "features", "matrix"], true);
}

#[test]
fn global_lds_gfx1250() {
    let env = [("ZLOCM_ARCH", "gfx1250"), ("ZLOCM_GLOBAL_LDS", "1")];
    hip_tests("with LDS in global memory as gfx1250", &env, &["kernels", "features"], true);
}

#[test]
fn global_lds_pieces_of_7_lines() {
    let env = [("ZLOCM_GLOBAL_LDS", "1"), ("ZLOCM_RUN_LINES", "7"), ("ZLOCM_CACHE", "off")];
    hip_tests("with LDS in global memory in pieces of 7 lines", &env, &["features"], false);
}
