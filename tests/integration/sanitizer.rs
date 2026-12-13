//! The GPU tests under compute-sanitizer's memcheck, which fails them on any bad memory access or CUDA API error (an
//! error a test expects is usually one zlocm returns itself): the tests of zlocm-hip, zlocm-blas,
//! zlocm-fft, zlocm-rand, zlocm-solver, zlocm-rocblas, zlocm-rocsparse and zlocm-rocsolver, built by a nested
//! `cargo test --no-run` and each binary run under the sanitizer. Not the trap test (it faults the GPU on purpose),
//! not zlocm-hip's `variants` (it runs the others again in other modes), and not the RCCL test: NCCL itself makes
//! CUDA calls that fail by design (probing the driver's entry points). One test thread: under the sanitizer, two
//! threads loading modules at once (cuFFT's lazily loaded kernels and zlocm's own) deadlock inside libcuda and the
//! sanitizer's module hooks, which never happens without it. Fails without an NVIDIA GPU or compute-sanitizer
//! (from the path or /usr/local/cuda/bin).

#[path = "common/process.rs"]
mod process;

use process::*;
use std::process::Command;

const PACKAGES: &[&str] = &[
    "zlocm-hip",
    "zlocm-blas",
    "zlocm-fft",
    "zlocm-rand",
    "zlocm-solver",
    "zlocm-rocblas",
    "zlocm-rocsparse",
    "zlocm-rocsolver",
];

/// The value of `key` in a line of cargo's JSON when it is a string.
fn json_str<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = &line[line.find(&format!("\"{key}\":\""))? + key.len() + 4..];
    Some(&rest[..rest.find('"')?])
}

#[test]
fn gpu_tests_under_compute_sanitizer() {
    let sanitizer =
        find_program(&["compute-sanitizer", "/usr/local/cuda/bin/compute-sanitizer"]).unwrap_or_else(|| {
            panic!("no compute-sanitizer on the path or in /usr/local/cuda/bin: install the CUDA toolkit")
        });
    require_gpu();
    let mut build = cargo();
    build.args(["test", "-q", "--no-run", "--message-format=json"]);
    for p in PACKAGES {
        build.args(["-p", p]);
    }
    let (ok, out) = output("cargo test --no-run", build);
    assert!(ok, "building the tests failed:\n{out}");
    let _gpu = gpu();
    let mut failed = Vec::new();
    for line in out.lines().filter(|l| l.contains("\"reason\":\"compiler-artifact\"")) {
        let (Some(exe), Some(name), Some(manifest)) =
            (json_str(line, "executable"), json_str(line, "name"), json_str(line, "manifest_path"))
        else {
            continue;
        };
        if name == "trap" || name == "variants" {
            continue;
        }
        let dir = std::path::Path::new(manifest).parent().unwrap();
        let mut check = |api_errors: bool, tests: &[&str]| {
            let mut cmd = Command::new(&sanitizer);
            cmd.args([
                "--tool",
                "memcheck",
                "--error-exitcode",
                "1",
                "--require-cuda-init",
                "no",
                "--print-limit",
                "5",
            ]);
            if !api_errors {
                cmd.args(["--report-api-errors", "no"]);
            }
            cmd.arg(exe)
                .args(["--test-threads=1", "-q"])
                .args(tests)
                .env("ZLOCM_CACHE", "off")
                .env("ZLOCM_TEST_MEMCHECK", "1")
                .current_dir(dir);
            let what = format!("{name} ({exe}) under compute-sanitizer {}", tests.join(" "));
            let (ok, out) = output(&what, cmd);
            print!("{out}");
            if !ok {
                failed.push(what);
            }
        };
        // These tests verify the CUDA errors produced by invalidating or ending a capture.
        match (dir.ends_with("zlocm-hip"), name) {
            (true, "capture") => check(false, &[]),
            (true, "ipc") => {
                const STALE: &str = "ipc_open_after_owner_exit_matches_cuda";
                check(true, &["--exact", "--skip", STALE]);
                check(false, &["--exact", STALE]);
            }
            (true, "runtime") => {
                const INVALIDATED: &str = "an_invalidated_capture_ends_too";
                check(true, &["--exact", "--skip", INVALIDATED]);
                check(false, &["--exact", INVALIDATED]);
            }
            (true, "semantics") => {
                // Reset invalidates the allocation, then the test verifies that CUDA refuses to free it.
                const RESET: &str = "device_reset_releases";
                check(true, &["--exact", "--skip", RESET]);
                check(false, &["--exact", RESET]);
            }
            _ => check(true, &[]),
        }
    }
    assert!(failed.is_empty(), "failed (their output above):\n{}", failed.join("\n"));
}
