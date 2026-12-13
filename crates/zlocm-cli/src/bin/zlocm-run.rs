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
//! toolkit does not have), ZLOCM_KEEP (space-separated sonames of ROCm math libraries or RCCL to retain),
//! ZLOCM_DOCKER_ARGS (more docker run arguments, e.g. "-v /usr/local/cuda:/usr/local/cuda:ro"
//! to run compute-sanitizer from the host's CUDA toolkit)

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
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

/// Finds a split SDK's host RCCL beside its device archives and preserves that DSO for the launch stubs.
fn rccl_original(image: &str, found: &str) -> Result<Option<(PathBuf, PathBuf)>, String> {
    let archive_dirs: BTreeSet<_> = found
        .lines()
        .map(Path::new)
        .filter(|path| name(path).starts_with("rccl_lib_") && name(path).ends_with(".kpack"))
        .filter_map(Path::parent)
        .collect();
    let Some(original) = found.lines().map(Path::new).find(|p| {
        lib_of(p).is_some_and(|lib| lib.kind == Kind::Rccl)
            && p.parent().is_some_and(|parent| {
                archive_dirs.contains(parent.join(".kpack").as_path())
                    || parent.parent().is_some_and(|package| archive_dirs.contains(package.join(".kpack").as_path()))
            })
    }) else {
        return Ok(None);
    };

    // Only the host ELF is copied. Its original RPATH and archive locations still apply beside the bind target.
    const MAX_ELF_BYTES: usize = 64 << 20;
    let out = Command::new("docker")
        .args(["run", "--rm", "--entrypoint", "head", image, "-c", &(MAX_ELF_BYTES + 1).to_string(), "--"])
        .arg(original)
        .output()
        .map_err(|error| format!("reading {}: {error}", original.display()))?;
    if !out.status.success() || !out.stdout.starts_with(b"\x7fELF") || out.stdout.len() > MAX_ELF_BYTES {
        return Err(format!("could not read split RCCL host ELF at {}", original.display()));
    }
    let dir = cache_dir().join("rccl-originals");
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let temp = dir.join(format!(".librccl-{}", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|error| format!("{}: {error}", temp.display()))?;
    let saved = (|| {
        file.write_all(&out.stdout).map_err(|error| format!("{}: {error}", temp.display()))?;
        let host = dir.join(format!("{}.so", sha256(&temp)?));
        fs::rename(&temp, &host).map_err(|error| format!("{}: {error}", host.display()))?;
        Ok((host, original.with_file_name("librccl.so.1.rocm")))
    })();
    if saved.is_err() {
        let _ = fs::remove_file(&temp);
    }
    saved.map(Some)
}

fn mount_torch_rocshmem(mounts: &mut Vec<String>, image: &str, found: &str, stage: &Path) -> Result<(), String> {
    const IMPORT: &str = "libtorch_rocshmem.so";
    const ORIGINAL: &str = "libtorch_rocshmem.rocm.so";
    let (wrapper, original) = (stage.join(IMPORT), stage.join(ORIGINAL));
    let hash_path = stage.join("libtorch_rocshmem.original.sha256");
    let hash = fs::read_to_string(&hash_path).map_err(|error| format!("{}: {error}", hash_path.display()))?;
    let hash = hash.trim();
    if !wrapper.is_file() || !original.is_file() || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{} does not contain a complete PyTorch rocSHMEM staging build", stage.display()));
    }
    let paths: Vec<&str> = found.lines().filter(|path| name(Path::new(path)) == IMPORT).collect();
    if paths.is_empty() {
        return Err("libtorch_rocshmem.so was not found in the PyTorch installation".into());
    }
    let out = Command::new("docker")
        .args(["run", "--rm", "--entrypoint", "sha256sum", image, "--"])
        .args(&paths)
        .output()
        .map_err(|error| format!("checking the PyTorch rocSHMEM library: {error}"))?;
    let listed = String::from_utf8_lossy(&out.stdout);
    let mut matched = false;
    for (sum, path) in listed.lines().filter_map(|line| line.split_once("  ")) {
        if sum == hash && paths.contains(&path) {
            let path = Path::new(path);
            mounts.extend(["-v".into(), format!("{}:{}:ro", wrapper.display(), path.display())]);
            mounts.extend([
                "-v".into(),
                format!("{}:{}:ro", original.display(), path.with_file_name(ORIGINAL).display()),
            ]);
            matched = true;
        }
    }
    if !matched {
        return Err("the PyTorch rocSHMEM library does not match the staged build".into());
    }
    let split = env("ZLOCM_SPLIT_BYTES").unwrap_or_else(|| "0".into());
    mounts.extend(["-e".into(), format!("ZLOCM_SPLIT_BYTES={split}")]);
    Ok(())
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
    for optional in ["libcupti.so.13", "libcufile.so.0"] {
        for (path, name) in zlocm_libs::nvidia_files(optional) {
            nvidia_mount(&mut mounts, &path, &name);
        }
    }
    if let Some(config) = env("CUFILE_ENV_PATH_JSON") {
        let path = canonical(&config)?;
        mounts.extend(["-v".into(), format!("{}:/zlocm/cufile.json:ro", path.display())]);
        mounts.extend(["-e".into(), "CUFILE_ENV_PATH_JSON=/zlocm/cufile.json".into()]);
    }
    if let Some(plugin) = env("ZLOCM_KINETO_PLUGIN") {
        let path = canonical(&plugin)?;
        nvidia_mount(&mut mounts, &path, "libzlocm-kineto.so");
        mounts.extend(["-e".into(), "ZLOCM_KINETO_PLUGIN=/zlocm/lib/libzlocm-kineto.so".into()]);
    }
    if let Some(plugin) = env("ZLOCM_ROCPROFILER_PLUGIN") {
        let path = canonical(&plugin)?;
        nvidia_mount(&mut mounts, &path, "libzlocm-rocprofiler.so");
    }
    if let Some(bitcode) = env("ROCSHMEM_LIB_DIR") {
        let path = canonical(&bitcode)?;
        mounts.extend(["-v".into(), format!("{}:/zlocm/rocshmem:ro", path.display())]);
        mounts.extend(["-e".into(), "ROCSHMEM_LIB_DIR=/zlocm/rocshmem".into()]);
    }
    // A math library is replaced when every NVIDIA library it loads is found; the image's own stays otherwise.
    let keep = env("ZLOCM_KEEP").unwrap_or_default();
    let rccl_backend = args
        .as_chunks::<2>()
        .0
        .iter()
        .rev()
        .filter(|arg| arg[0] == "-e")
        .find_map(|arg| arg[1].strip_prefix("ZLOCM_RCCL_BACKEND="))
        .map(str::to_owned)
        .or_else(|| env("ZLOCM_RCCL_BACKEND"));
    let kept = |lib: &Lib| lib.can_keep() && keep.split_whitespace().any(|name| name == lib.soname);
    let mut replaced: Vec<&Lib> = always_replaced().filter(|lib| !kept(lib)).collect();
    for lib in LIBS.iter().filter(|lib| lib.is_math() && !kept(lib)) {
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
    let replaces_rccl = replaced.iter().any(|lib| lib.kind == Kind::Rccl);
    if replaces_rccl {
        find.extend(["-o".into(), "-name".into(), "rccl_lib_*.kpack".into()]);
    }
    let rocshmem = env("ZLOCM_ROCSHMEM_TORCH_DIR").as_deref().map(canonical).transpose()?;
    if rocshmem.is_some() {
        find.extend(["-o".into(), "-name".into(), "libtorch_rocshmem.so".into()]);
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
    if let Some(stage) = rocshmem {
        mount_torch_rocshmem(&mut mounts, &image, &found, &stage)?;
    }
    // zlocm's librocfft, librocblas and libhipblaslt run ROCm 7.2.4's own beside them (the `real.rs` of zlocm-fft,
    // zlocm-rocblas and zlocm-blas): the packages', which the build put in target/zlocm/rocm (`rocm_rocfft`,
    // `rocm_blas`).
    mounts.extend(["-v".into(), format!("{}:/zlocm/rocm:ro", built.rocm.display())]);
    mounts.extend(["-e".into(), "ZLOCM_ROCFFT=/zlocm/rocm/librocfft.so.0".into()]);
    mounts.extend(["-e".into(), "ZLOCM_ROCBLAS=/zlocm/rocm/librocblas.so.5".into()]);
    mounts.extend(["-e".into(), format!("ZLOCM_HIPBLASLT=/zlocm/rocm/{ROCM_HIPBLASLT}")]);
    if replaces_rccl {
        match rccl_original(&image, &found) {
            Ok(Some((host, original))) => {
                mounts.extend(["-v".into(), format!("{}:{}:ro", host.display(), original.display())]);
                mounts.extend(["-e".into(), format!("ZLOCM_RCCL_ORIGINAL={}", original.display())]);
            }
            Ok(None) => {}
            Err(error) => eprintln!("zlocm: {error}"),
        }
    }
    for real in found.lines().filter(|name| !name.ends_with(".rocm")) {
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
    if rccl_backend.as_deref() == Some("rocm") || LIBS.iter().any(|lib| lib.kind == Kind::Rccl && kept(lib)) {
        // ROCm RCCL otherwise defaults to its own sysfs implementation of AMD SMI.
        let smi = env("RCCL_USE_AMD_SMI_LIB").unwrap_or_else(|| "1".into());
        docker.args(["-e", &format!("RCCL_USE_AMD_SMI_LIB={smi}")]);
    }
    // NCCL can need more shared memory than Docker's 64 MiB even for one rank.
    if nccl.is_some() {
        docker.arg("--shm-size=1g");
    }
    docker.arg("-e").arg(format!("ZLOCM_LOG={}", env("ZLOCM_LOG").unwrap_or("unimplemented".into())));
    docker.args(["-e", "ZLOCM_ARCH", "-e", "ZLOCM_TRACE", "-e", "ZLOCM_TENSILE", "-e", "ZLOCM_RCCL_BACKEND"]);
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
