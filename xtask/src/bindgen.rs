//! `cargo xtask bindgen [IMAGE]`: regenerates the declarations of the libraries zlocm replaces from a ROCm image.
//!
//! zlocm-bindgen runs inside the image, where ROCm's headers and libclang are, and writes:
//!   zlocm-hip-sys:       the HIP runtime API with its tracing interface's argument records (src/hip.rs);
//!   zlocm-blas-sys:      hipBLAS's and hipBLASLt's C APIs (src/blas.rs);
//!   zlocm-fft-sys:       hipFFT's, hipFFTW's and rocFFT's C APIs (src/fft.rs);
//!   zlocm-rand-sys:      hipRAND's and rocRAND's C APIs (src/rand.rs);
//!   zlocm-sparse-sys:    hipSPARSE's and hipSPARSELt's C APIs (src/sparse.rs), and cuSPARSELt's (src/cusparselt.rs,
//!                        from the include directory beside a lib directory of ZLOCM_NVIDIA_LIBS holding
//!                        libcusparseLt.so.0) as a table of functions loaded at run time;
//!   zlocm-dnn-sys:       MIOpen's C API with its beta API (src/miopen.rs);
//!   zlocm-solver-sys:    hipSOLVER's C API (src/solver.rs);
//!   zlocm-rocblas-sys:   rocBLAS's C API (src/rocblas.rs);
//!   zlocm-rocsolver-sys: rocSOLVER's C API (src/rocsolver.rs);
//!   zlocm-rocsparse-sys: rocSPARSE's C API (src/rocsparse.rs) and cuSPARSE's, from the host's CUDA toolkit, as a
//!                        table of functions loaded at run time (src/cusparse.rs);
//!   zlocm-hsa-sys:       the HSA runtime's C API with AMD's and the vendor extensions (src/hsa.rs);
//!   zlocm-rtc-sys:       hipRTC's C API (src/hiprtc.rs);
//!   zlocm-smi-sys:       AMD SMI's and ROCm SMI's C APIs (src/smi.rs).
//! The same container dumps the dynamic symbols of the real libraries (nm) and hip_prof_str.h, from which this
//! writes the export lists the drop-in libraries must match:
//!   zlocm-hip-sys:  the real libamdhip64's exports with each symbol's version (exports.txt), and the API ids of
//!                   HIP's tracing interface with their names (api-names.txt: what hipApiName returns);
//!   zlocm-blas-sys: the real libhipblas's functions (exports-hipblas.txt) and the functions of hipBLASLt's own API
//!                   the real libhipblaslt exports (exports-hipblaslt.txt);
//!   each math library of `zlocm_libs::LIBS`: the real library's C functions (crates/CRATE/exports-NAME.txt), each
//!                   with its symbol version when it has one, and the C++ symbols its kind keeps
//!                   (`zlocm_libs::filter_symbols_for`; MIOpen's with those the image's MIOpenDriver takes).

use crate::util::{die, image, owner, re, read, root, run as run_cmd, rustfmt, write};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use zlocm_libs::{Kind, LIBS, filter_symbols_for, nvidia_path};

/// zlocm-bindgen's runs: API, headers (`ROCM` for /opt/rocm), output under crates/.
const APIS: &[(&str, &str, &str)] = &[
    ("hip", "ROCM", "zlocm-hip-sys/src/hip.rs"),
    ("blas", "ROCM", "zlocm-blas-sys/src/blas.rs"),
    ("solver", "ROCM", "zlocm-solver-sys/src/solver.rs"),
    ("fft", "ROCM", "zlocm-fft-sys/src/fft.rs"),
    ("rand", "ROCM", "zlocm-rand-sys/src/rand.rs"),
    ("sparse", "ROCM", "zlocm-sparse-sys/src/sparse.rs"),
    ("cusparselt", "/cusparselt:/cuda/include", "zlocm-sparse-sys/src/cusparselt.rs"),
    ("dnn", "ROCM", "zlocm-dnn-sys/src/miopen.rs"),
    ("rocblas", "ROCM", "zlocm-rocblas-sys/src/rocblas.rs"),
    ("rocsolver", "ROCM", "zlocm-rocsolver-sys/src/rocsolver.rs"),
    ("rocsparse", "ROCM", "zlocm-rocsparse-sys/src/rocsparse.rs"),
    ("cusparse", "/cuda", "zlocm-rocsparse-sys/src/cusparse.rs"),
    ("hsa", "ROCM", "zlocm-hsa-sys/src/hsa.rs"),
    ("rtc", "ROCM", "zlocm-rtc-sys/src/hiprtc.rs"),
    ("smi", "ROCM", "zlocm-smi-sys/src/smi.rs"),
];

/// What runs in the container: zlocm-bindgen for each "API HEADERS OUT" line of $APIS, then, for each library file
/// name argument, its real file's name (/out/LIB.name) and dynamic symbols (/out/LIB.nm).
const SCRIPT: &str = r#"
set -euo pipefail
export BINDGEN_EXTRA_CLANG_ARGS="-resource-dir $(ls -d /opt/rocm/llvm/lib/clang/* | head -1)" LIBCLANG_PATH=/opt/rocm/llvm/lib
while read -r api headers out; do
  [[ -n $api ]] || continue
  [[ $headers == ROCM ]] && headers=/opt/rocm
  /zlocm-bindgen "$api" "$headers" "/crates/$out"
done <<< "$APIS"
cp /opt/rocm/include/hip/amd_detail/hip_prof_str.h /out/
for so in "$@"; do
  lib=$(readlink -f "/opt/rocm/lib/$so")
  basename "$lib" > "/out/$so.name"
  nm -D --defined-only --with-symbol-versions "$lib" > "/out/$so.nm"
done
nm -D --with-symbol-versions /opt/rocm/bin/MIOpenDriver > /out/MIOpenDriver.nm
"#;

pub fn run(args: &[&str]) {
    let image = image(args);
    let root = root();
    run_cmd(
        Command::new(std::env::var("CARGO").unwrap_or("cargo".into()))
            .args(["build", "--release", "-q", "-p", "zlocm-bindgen", "--manifest-path"])
            .arg(root.join("Cargo.toml")),
    );
    let lt = nvidia_path("libcusparseLt.so.0")
        .and_then(|p| p.parent()?.parent().map(|d| d.join("include")))
        .filter(|d| d.join("cusparseLt.h").exists())
        .unwrap_or_else(|| die("bindgen: cusparseLt.h not found (set ZLOCM_NVIDIA_LIBS)"));
    let cuda = std::env::var("CUDA_HOME").unwrap_or("/usr/local/cuda".into());
    let out = root.join("target/xtask/bindgen");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap_or_else(|e| die(&format!("{}: {e}", out.display())));

    // The libraries whose export lists are generated (all but librccl's), and their files in /opt/rocm/lib.
    let libs: Vec<_> = LIBS.iter().filter(|l| l.kind != Kind::Rccl && l.build_target() == l.stem()).collect();
    let file = |l: &zlocm_libs::Lib| format!("{}.so", l.stem());
    let apis: String = APIS.iter().map(|(a, h, o)| format!("{a} {h} {o}\n")).collect();
    let mount = |host: &Path, guest: &str| format!("{}:{guest}", host.display());
    run_cmd(
        Command::new("docker")
            .args(["run", "--rm", "--user", &owner(), "-e", &format!("APIS={apis}"), "--entrypoint", "bash"])
            .args(["-v", &format!("{}:/zlocm-bindgen:ro", root.join("target/release/zlocm-bindgen").display())])
            .args(["-v", &mount(&root.join("crates"), "/crates")])
            .args(["-v", &mount(&out, "/out")])
            .args(["-v", &format!("{cuda}/include:/cuda/include:ro")])
            .args(["-v", &mount(&lt.canonicalize().unwrap_or(lt.clone()), "/cusparselt:ro")])
            .args([&image, "-c", SCRIPT, "bash"])
            .args(libs.iter().map(|l| file(l))),
    );

    let crates = root.join("crates");
    let real = |f: &str| read(out.join(format!("{f}.name"))).trim().to_string();
    let list = |path: PathBuf, header: String, syms: Vec<String>| {
        write(path, &syms.iter().fold(header + "\n", |s, l| s + l + "\n"));
    };
    let nm = |f: &str| read(out.join(format!("{f}.nm")));
    let id = re(r"^  HIP_API_ID_([A-Za-z0-9_]*) = ([0-9]+),$");
    let names = read(out.join("hip_prof_str.h"))
        .lines()
        .filter_map(|l| id.captures(l).map(|m| (m[2].to_string(), m[1].to_string())))
        .filter(|(_, n)| !["FIRST", "LAST", "NONE"].contains(&n.as_str()))
        .map(|(i, n)| format!("{i} {n}"))
        .collect();
    list(
        crates.join("zlocm-hip-sys/api-names.txt"),
        "# HIP API id, name: hip_api_id_t of hip_prof_str.h (generated by `cargo xtask bindgen`)".into(),
        names,
    );
    // The symbols of MIOpen its driver program takes, names without versions: what it leaves undefined, and the data
    // it copies into itself (copy relocations: defined there, B or D, with libMIOpen's version), such as
    // `miopen::debug::LoggingQuiet`.
    let driver: HashSet<String> = read(out.join("MIOpenDriver.nm"))
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let (ty, sym) = match w.as_slice() {
                [ty, sym] => (*ty, *sym),
                [_, ty, sym] => (*ty, *sym),
                _ => return None,
            };
            let (name, version) = sym.split_once('@').unwrap_or((sym, ""));
            let copied = ["B", "D"].contains(&ty) && version.trim_start_matches('@').starts_with("MIOPEN");
            (ty == "U" || copied).then(|| name.to_string())
        })
        .collect();
    for l in &libs {
        let f = file(l);
        let what = match l.kind {
            Kind::Hip => "exported symbol, version",
            Kind::Hipblas => "exported function",
            Kind::Hipblaslt => "exported function of the hipBLASLt API",
            Kind::AmdSmi => "exported function of the AMD SMI API",
            _ => "exported C function",
        };
        list(
            root.join(l.exports_path()),
            format!("# {}: {what} (generated by `cargo xtask bindgen`)", real(&f)),
            filter_symbols_for(&nm(&f), l.kind, &driver),
        );
    }
    rustfmt(&APIS.iter().map(|(_, _, o)| crates.join(o)).collect::<Vec<_>>(), &[]);
}
