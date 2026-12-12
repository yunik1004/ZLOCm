//! For build scripts: [`compile`] turns each `.cu` file of a directory into a fat binary in `OUT_DIR`, which the
//! crate embeds (`include_bytes!(concat!(env!("OUT_DIR"), "/NAME.fatbin"))`) and loads with `zlocm_kernels`.
//!
//! nvcc is `$NVCC`, else `nvcc` from the loader's path, else the CUDA toolkit's (`/usr/local/cuda/bin/nvcc`). The fat
//! binary holds machine code for sm_80, sm_86, sm_89, sm_90, sm_100 and sm_120 and PTX of compute_80, which the
//! driver compiles for any newer GPU; nvcc compiles the architectures of a file in parallel (`--threads 0`).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The architectures machine code is built for.
const ARCHES: [&str; 6] = ["80", "86", "89", "90", "100", "120"];

/// The nvcc to run.
fn nvcc() -> PathBuf {
    if let Some(n) = std::env::var_os("NVCC") {
        return n.into();
    }
    let on_path = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join("nvcc"))
        .find(|p| p.is_file());
    on_path.unwrap_or_else(|| "/usr/local/cuda/bin/nvcc".into())
}

/// Compiles every `DIR/*.cu` (`DIR` relative to the crate) into `OUT_DIR/NAME.fatbin`, rebuilding when any file of
/// `DIR` changes (headers among them). The files compile in parallel, and one whose fat binary is newer than it and
/// every other file of `DIR` is not compiled again. Panics, failing the build, when nvcc does.
pub fn compile(dir: impl AsRef<Path>) {
    let dir = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("run from a build script")).join(dir);
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("run from a build script"));
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-env-changed=NVCC");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("a directory entry").path())
        .collect();
    files.sort();
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let headers = files.iter().filter(|f| f.extension().is_none_or(|e| e != "cu")).filter_map(|f| modified(f)).max();
    for file in &files {
        println!("cargo:rerun-if-changed={}", file.display());
    }
    let sources = files.iter().filter(|f| f.extension().is_some_and(|e| e == "cu"));
    std::thread::scope(|s| {
        for source in sources {
            let name = source.file_stem().expect("a file name").to_string_lossy().into_owned();
            let target = out.join(format!("{name}.fatbin"));
            let fresh = match (modified(&target), modified(source)) {
                (Some(t), Some(src)) => t > src && headers.is_none_or(|h| t > h),
                _ => false,
            };
            if fresh {
                continue;
            }
            s.spawn(move || {
                let mut cmd = Command::new(nvcc());
                cmd.args(["-fatbin", "-O3", "-std=c++17", "--expt-relaxed-constexpr", "--threads", "0", "-I"])
                    .arg(source.parent().unwrap());
                for arch in ARCHES {
                    cmd.arg(format!("-gencode=arch=compute_{arch},code=sm_{arch}"));
                }
                cmd.arg("-gencode=arch=compute_80,code=compute_80").arg("-o").arg(&target).arg(source);
                let status = cmd.status().unwrap_or_else(|e| panic!("running {:?}: {e} (set NVCC)", cmd.get_program()));
                if !status.success() {
                    let _ = std::fs::remove_file(&target);
                    panic!("nvcc failed on {}", source.display());
                }
            });
        }
    });
}
