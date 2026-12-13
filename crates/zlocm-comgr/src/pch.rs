//! The precompiled HIP headers `__hipGetPCH` gives: AMD's libamdhip64 embeds two, built when ROCm is built by clr's
//! `hipamd/src/hip_embed_pch.sh` (`generate_pch`) from `hip/hip_runtime.h` and `hip/hip_fp16.h`, one for wave32
//! devices (compiled for gfx1030) and one for wave64 (clang's default device). zlocm builds the same on first use,
//! with the same two commands of the ROCm image's clang against the image's headers (`$ROCM_PATH`, `/opt/rocm` by
//! default), and keeps it for the life of the process.

use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// The macros `hip_embed_pch.sh` appends to the preprocessed headers (`create_hip_macro_file`).
const MACROS: &str = r#"#define __device__ __attribute__((device))
#define __host__ __attribute__((host))
#define __global__ __attribute__((global))
#define __constant__ __attribute__((constant))
#define __shared__ __attribute__((shared))

#define launch_bounds_impl0(requiredMaxThreadsPerBlock)                                            \
    __attribute__((amdgpu_flat_work_group_size(1, requiredMaxThreadsPerBlock)))
#define launch_bounds_impl1(requiredMaxThreadsPerBlock, minBlocksPerMultiprocessor)                \
    __attribute__((amdgpu_flat_work_group_size(1, requiredMaxThreadsPerBlock),                     \
                   amdgpu_waves_per_eu(minBlocksPerMultiprocessor)))
#define select_impl_(_1, _2, impl_, ...) impl_
#define __launch_bounds__(...)                                                                     \
    select_impl_(__VA_ARGS__, launch_bounds_impl1, launch_bounds_impl0)(__VA_ARGS__)

"#;

/// The precompiled headers for wave64 devices (`wave64`) or wave32 ones; `None` when the image's clang cannot
/// build them (the reason logged once).
pub fn pch(wave64: bool) -> Option<&'static [u8]> {
    static WAVE32: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    static WAVE64: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    let cell = if wave64 { &WAVE64 } else { &WAVE32 };
    cell.get_or_init(|| build(wave64).map_err(|e| zlocm_entry::warn_once(&format!("__hipGetPCH: {e}"))).ok()).as_deref()
}

/// Runs `generate_pch`'s two commands for one wave size.
fn build(wave64: bool) -> Result<Vec<u8>, String> {
    let rocm = std::env::var("ROCM_PATH").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| "/opt/rocm".into());
    let clang = format!("{rocm}/llvm/bin/clang");
    let include = format!("{rocm}/include");
    let dir = std::env::temp_dir().join(format!("hip_pch.{}.{}", std::process::id(), if wave64 { 64 } else { 32 }));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let result = (|| {
        let header = dir.join("hip_pch.h");
        std::fs::write(&header, "#include \"hip/hip_runtime.h\"\n#include \"hip/hip_fp16.h\"\n")
            .map_err(|e| e.to_string())?;
        let mut pre = Command::new(&clang);
        pre.args(["-O3", &format!("--hip-path={rocm}"), "-std=c++17", "-nogpulib"]).args([
            "-isystem",
            &include,
            "-isystem",
            &include,
            "-isystem",
            &include,
            "--cuda-device-only",
        ]);
        if !wave64 {
            pre.arg("--cuda-gpu-arch=gfx1030");
        }
        let out = pre.args(["-x", "hip"]).arg(&header).arg("-E").stderr(Stdio::piped()).output();
        let out = out.map_err(|e| format!("{clang}: {e}"))?;
        if !out.status.success() {
            return Err(format!("{clang} -E failed: {}", String::from_utf8_lossy(&out.stderr)));
        }
        let mut cui = out.stdout;
        cui.extend_from_slice(MACROS.as_bytes());
        let cui_path = dir.join("pch.cui");
        std::fs::write(&cui_path, &cui).map_err(|e| e.to_string())?;
        let pch_path = dir.join("hip.pch");
        let status = Command::new(&clang)
            .args(["-cc1", "-O3", "-emit-pch", "-triple", "amdgcn-amd-amdhsa", "-aux-triple"])
            .args(["x86_64-unknown-linux-gnu", "-fcuda-is-device", "-std=c++17", "-fgnuc-version=4.2.1", "-o"])
            .arg(&pch_path)
            .args(["-x", "hip-cpp-output", "-"])
            .stdin(std::fs::File::open(&cui_path).map_err(|e| e.to_string())?)
            .output()
            .map_err(|e| format!("{clang}: {e}"))?;
        if !status.status.success() {
            return Err(format!("{clang} -emit-pch failed: {}", String::from_utf8_lossy(&status.stderr)));
        }
        std::fs::read(&pch_path).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}
