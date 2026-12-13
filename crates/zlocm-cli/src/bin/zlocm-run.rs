//! zlocm-run: runs a command in a ROCm image with zlocm's libamdhip64, libhipblas, libhipblaslt and librccl mounted
//! over every copy of the real ones (ROCm's, and the ones torch and triton bundle), and its math libraries (MIOpen,
//! hipFFT, hipSPARSE, ...: zlocm_libs::LIBS) over theirs when the NVIDIA libraries they load are found, zlocm's
//! `rocminfo` and `offload-arch` over the image's (which need the HSA runtime and KFD), the host's cuBLAS, cuBLASLt,
//! the NVIDIA math libraries and (when ZLOCM_NCCL names it) NCCL for them to load, nvPTXCompiler made a shared
//! library (when the host's CUDA toolkit has it), ROCm 7.2.4's own librocfft and its kernel cache, librocblas and
//! libhipblaslt (renamed libhipblaslt.rocm) with their gfx950 Tensile libraries at /zlocm/rocm (`ZLOCM_ROCFFT`,
//! `ZLOCM_ROCBLAS`, `ZLOCM_HIPBLASLT`; from ROCm's packages, which the build fetches), which zlocm's run beside them,
//! and the repository's tests/ at /zlocm/tests. zlocm is built first
//! (`cargo build --release`). The image itself is not changed.
//!
//! usage: zlocm-run [-v VOLUME | -e VAR[=VALUE]]... IMAGE COMMAND...   (-v and -e as docker run's)
//!
//! env: ZLOCM_LOG (off | unimplemented | trace), ZLOCM_ARCH, ZLOCM_TRACE, ZLOCM_TENSILE, ZLOCM_DUMP (a host
//! directory), ZLOCM_CACHE (the host directory of compiled kernels, ~/.cache/zlocm by default, or off), ZLOCM_CUBLAS,
//! ZLOCM_CUBLASLT (the host's libcublas and libcublasLt, from /usr/local/cuda/lib64 by default), ZLOCM_NCCL (the
//! host's libnccl.so.2, for librccl: none by default), ZLOCM_NVIDIA_LIBS (colon-separated directories searched for
//! NVIDIA's math libraries before the CUDA toolkit's /usr/local/cuda/lib64: cuDNN's and cuSPARSELt's, which the
//! toolkit does not have), ZLOCM_KEEP (space-separated sonames of math libraries that stay the image's own, e.g.
//! "librocrand.so.1"), ZLOCM_DOCKER_ARGS (more docker run arguments, e.g. "-v /usr/local/cuda:/usr/local/cuda:ro"
//! to run compute-sanitizer from the host's CUDA toolkit)

use std::collections::BTreeSet;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use zlocm_cli::*;

const USAGE: &str = "usage: zlocm-run [-v VOLUME | -e VAR[=VALUE]]... IMAGE COMMAND...";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zlocm-run: {e}");
            ExitCode::FAILURE
        }
    }
}

fn env(var: &str) -> Option<String> {
    std::env::var(var).ok().filter(|v| !v.is_empty())
}

fn canonical(p: &str) -> Result<PathBuf, String> {
    std::fs::canonicalize(p).map_err(|e| format!("{p}: {e}"))
}

fn run() -> Result<(), String> {
    let mut argv = std::env::args().skip(1).peekable();
    let mut args = Vec::new();
    while let Some(flag) = argv.next_if(|a| a == "-v" || a == "-e") {
        let value = argv.next().ok_or(format!("{flag} needs an argument"))?;
        args.extend([flag, value]);
    }
    let image = argv.next().ok_or(USAGE)?;
    let command: Vec<String> = argv.collect();
    let built = build()?;
    let mut mounts: Vec<String> = Vec::new();
    // NVIDIA libraries go to /zlocm/lib under their sonames, each once: libcublas finds libcublasLt beside itself,
    // libcudnn its sub-libraries.
    let mut in_lib = BTreeSet::new();
    let mut nvidia_mount = |mounts: &mut Vec<String>, path: &Path, name: &str| {
        if in_lib.insert(name.to_string()) {
            mounts.extend(["-v".into(), format!("{}:/zlocm/lib/{name}:ro", path.display())]);
        }
    };
    for (var, default) in [
        ("ZLOCM_CUBLAS", "/usr/local/cuda/lib64/libcublas.so.13"),
        ("ZLOCM_CUBLASLT", "/usr/local/cuda/lib64/libcublasLt.so.13"),
    ] {
        let path = canonical(&env(var).unwrap_or(default.into()))?;
        let so = zlocm_libs::soname(&path).ok_or(format!("{}: no soname", path.display()))?;
        nvidia_mount(&mut mounts, &path, &so);
        mounts.extend(["-e".into(), format!("{var}=/zlocm/lib/{so}")]);
    }
    // A math library is replaced when every NVIDIA library it loads is found; the image's own stays otherwise.
    let mut replaced: Vec<&Lib> = always_replaced().collect();
    let keep = env("ZLOCM_KEEP").unwrap_or_default();
    for lib in LIBS.iter().filter(|l| l.is_math() && !keep.split_whitespace().any(|k| k == l.soname)) {
        if let Some(need) = lib.missing() {
            eprintln!("zlocm: {need} not found: {} stays the image's", lib.stem());
            continue;
        }
        for need in lib.needs {
            for (path, name) in zlocm_libs::nvidia_files(need) {
                nvidia_mount(&mut mounts, &path, &name);
            }
        }
        replaced.push(lib);
    }
    mounts.extend(["-e".into(), "ZLOCM_NVIDIA_LIBS=/zlocm/lib".into()]);
    // The image's copies of the replaced libraries and its rocminfo and offload-arch.
    let mut find = vec!["bash".to_string(), "-c".into()];
    find.push(r#"find / -xdev \( "$@" -o -name rocminfo -o -name offload-arch \) -type f 2>/dev/null"#.into());
    find.push("find".into());
    for (i, lib) in replaced.iter().enumerate() {
        if i > 0 {
            find.push("-o".into());
        }
        find.extend(["-name".into(), format!("{}.so*", lib.stem())]);
    }
    let out = Command::new("docker")
        .args(["run", "--rm", "--entrypoint"])
        .args(&find[..1])
        .arg(&image)
        .args(&find[1..])
        .output()
        .map_err(|e| format!("docker: {e}"))?;
    if !out.status.success() && out.stdout.is_empty() {
        return Err(format!("docker run {image}: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let found = String::from_utf8_lossy(&out.stdout).into_owned();
    // zlocm's librocfft, librocblas and libhipblaslt run ROCm 7.2.4's own beside them (the `real.rs` of zlocm-fft,
    // zlocm-rocblas and zlocm-blas): the packages', which the build put in target/zlocm/rocm (`rocm_rocfft`,
    // `rocm_blas`).
    mounts.extend(["-v".into(), format!("{}:/zlocm/rocm:ro", built.rocm.display())]);
    mounts.extend(["-e".into(), "ZLOCM_ROCFFT=/zlocm/rocm/librocfft.so.0".into()]);
    mounts.extend(["-e".into(), "ZLOCM_ROCBLAS=/zlocm/rocm/librocblas.so.5".into()]);
    mounts.extend(["-e".into(), format!("ZLOCM_HIPBLASLT=/zlocm/rocm/{ROCM_HIPBLASLT}")]);
    for real in found.lines() {
        let real = Path::new(real);
        let ours = match name(real) {
            "rocminfo" => built.rocminfo.clone(),
            "offload-arch" => built.offload_arch.clone(),
            _ => match lib_of(real) {
                Some(lib) => built.lib(lib),
                None => continue,
            },
        };
        mounts.extend(["-v".into(), format!("{}:{}:ro", ours.display(), real.display())]);
    }
    let nccl = env("ZLOCM_NCCL");
    if let Some(nccl) = nccl.as_deref() {
        let path = canonical(nccl)?;
        mounts.extend(["-v".into(), format!("{}:/zlocm/lib/libnccl.so.2:ro", path.display())]);
        mounts.extend(["-e".into(), "ZLOCM_NCCL=/zlocm/lib/libnccl.so.2".into()]);
    }
    if let Some(ptxc) = &built.ptxcompiler {
        mounts.extend(["-v".into(), format!("{}:/zlocm/lib/libnvptxcompiler.so:ro", ptxc.display())]);
        mounts.extend(["-e".into(), "ZLOCM_PTXCOMPILER=/zlocm/lib/libnvptxcompiler.so".into()]);
    }
    // Compiled kernels persist between containers. The directory is made here, so it is the user's (the cubins
    // containers write in it are root's).
    let mut cache_args: Vec<String> = Vec::new();
    let cache = env("ZLOCM_CACHE").unwrap_or_else(|| format!("{}/.cache/zlocm", env("HOME").unwrap_or_default()));
    if cache == "off" {
        cache_args.extend(["-e".into(), "ZLOCM_CACHE=off".into()]);
    } else {
        std::fs::create_dir_all(&cache).map_err(|e| format!("{cache}: {e}"))?;
        let cache = canonical(&cache)?;
        cache_args.extend(["-e".into(), "ZLOCM_CACHE=/zlocm/cache".into()]);
        cache_args.extend(["-v".into(), format!("{}:/zlocm/cache", cache.display())]);
    }
    let mut docker = Command::new("docker");
    docker.args(["run", "--rm", "--device", "nvidia.com/gpu=all"]);
    // NCCL can need more shared memory than Docker's 64 MiB even for one rank.
    if nccl.is_some() {
        docker.arg("--shm-size=1g");
    }
    docker.arg("-e").arg(format!("ZLOCM_LOG={}", env("ZLOCM_LOG").unwrap_or("unimplemented".into())));
    docker.args(["-e", "ZLOCM_ARCH", "-e", "ZLOCM_TRACE", "-e", "ZLOCM_TENSILE"]);
    docker.args(env("ZLOCM_DOCKER_ARGS").unwrap_or_default().split_whitespace());
    docker.args(&args);
    docker.arg("-v").arg(format!("{}:/zlocm/tests:ro", root().join("tests").display()));
    docker.args(&cache_args);
    if let Some(dump) = env("ZLOCM_DUMP") {
        docker.args(["-e", "ZLOCM_DUMP=/zlocm/dump", "-v", &format!("{dump}:/zlocm/dump")]);
    }
    docker.args(&mounts).args(["--entrypoint", ""]).arg(&image).args(&command);
    Err(format!("docker: {}", docker.exec()))
}
