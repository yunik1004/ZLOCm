//! The built libraries (`zlocm_cli::build`: target/zlocm/SONAME) export exactly their lists' symbols, each with its
//! soname: libamdhip64.so.7 the real library's symbols, each with the real version (zlocm-hip-sys/exports.txt),
//! except the two __gnu_*_ieee helpers left out on purpose (zlocm-hip/src/extra.rs); libhipblas.so.3 and
//! libhipblaslt.so.1 the real ones' functions (hipBLASLt: those of its own API), from zlocm-blas-sys; librccl.so.1
//! RCCL's functions (zlocm-rccl/exports-rccl.txt); each math library its list's functions, with their versions when
//! the list has them (libMIOpen.so.1's unversioned ones in its first version). libnvptxcompiler.so, when the CUDA
//! toolkit has nvPTXCompiler, exports nvPTXCompilerCreate.

use std::process::Command;

fn check_rccl_in_split_rocm_sdk(dir: &std::path::Path) {
    let script = r#"
import ctypes
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

stage = Path(sys.argv[1]).resolve()
with TemporaryDirectory() as root:
    root = Path(root)
    libraries = root / '_rocm_sdk_libraries' / 'lib'
    core = root / '_rocm_sdk_core' / 'lib'
    libraries.mkdir(parents=True)
    core.mkdir(parents=True)
    rccl = libraries / 'librccl.so.1'
    rccl.symlink_to(stage / rccl.name)
    smi = core / 'librocm_smi64.so.1'
    smi.symlink_to(stage / smi.name)
    assert ctypes.CDLL(str(rccl)).rsmi_init
    assert str(stage / smi.name) in Path('/proc/self/maps').read_text()
"#;
    let out = Command::new("python3")
        .args(["-c", script])
        .arg(dir)
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("LD_PRELOAD")
        .output()
        .expect("python3 is needed for the RCCL load test");
    assert!(out.status.success(), "RCCL load from split SDK: {}", String::from_utf8_lossy(&out.stderr));
}

/// The symbols `path` exports, `name version` where it has a version and `versions` holds, sorted.
fn exported(path: &std::path::Path, versions: bool) -> Vec<String> {
    let out = Command::new("nm").args(["-D", "--defined-only", "--with-symbol-versions"]).arg(path).output();
    let out = out.unwrap_or_else(|e| panic!("nm: {e} (binutils)"));
    assert!(out.status.success(), "nm {}: {}", path.display(), String::from_utf8_lossy(&out.stderr));
    let mut syms: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() != 3 || w[1] == "A" {
                return None;
            }
            Some(match w[2].split_once('@') {
                Some((n, v)) if versions => format!("{n} {}", v.trim_start_matches('@')),
                Some((n, _)) => n.to_string(),
                None => w[2].to_string(),
            })
        })
        .collect();
    syms.sort();
    syms
}

#[test]
fn exports() {
    let built = zlocm_cli::build().unwrap_or_else(|e| panic!("building zlocm failed:\n{e}"));
    let mut bad = Vec::new();
    for lib in zlocm_libs::LIBS {
        let path = built.lib(lib);
        let list = lib.exports();
        // A symbol without a version in a list with versions takes the list's first (`zlocm_libs::version_script`).
        let first = list.iter().find_map(|(_, v)| v.clone());
        let versions = first.is_some();
        let mut want: Vec<String> =
            list.iter().map(|(n, v)| v.as_ref().or(first.as_ref()).map_or(n.clone(), |v| format!("{n} {v}"))).collect();
        want.sort();
        let have = exported(&path, versions);
        let missing: Vec<&String> = want.iter().filter(|s| have.binary_search(s).is_err()).collect();
        let extra: Vec<&String> = have.iter().filter(|s| want.binary_search(s).is_err()).collect();
        if !missing.is_empty() || !extra.is_empty() {
            bad.push(format!("{}: missing {missing:?}, extra {extra:?}", lib.soname));
        }
        let soname = zlocm_libs::soname(&path);
        if soname.as_deref() != Some(lib.soname) {
            bad.push(format!("{}: soname {soname:?}", path.display()));
        }
        if missing.is_empty() && extra.is_empty() {
            println!("exports ok: {} symbols, soname {}", want.len(), lib.soname);
        }
    }
    if let Some(ptxc) = &built.ptxcompiler {
        let have = exported(ptxc, false);
        if !have.iter().any(|s| s == "nvPTXCompilerCreate") {
            bad.push(format!("{}: no nvPTXCompilerCreate", ptxc.display()));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    check_rccl_in_split_rocm_sdk(&built.dir);
}
