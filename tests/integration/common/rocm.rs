// ROCm 7.2.4's own libraries for the host tests of the zlocm libraries that run them beside themselves. librocfft for
// zlocm-fft's host tests, which zlocm-fft makes every plan with: the pinned package's
// library (zlocm-cli's `ROCFFT`, downloaded into zlocm's cache once) in `CARGO_TARGET_TMPDIR/rocm-7.2.4`, named by
// ZLOCM_ROCFFT. Its RUNPATH ($ORIGIN) finds the libamdhip64.so.7 and libhiprtc.so.7 it needs beside it: stubs built
// here with the C compiler that define only their sonames (and libamdhip64's symbol versions), so its HIP and hipRTC
// calls bind to zlocm-hip and zlocm-rtc, linked into the test (build.rs exports their symbols). zlocm-rtc compiles
// the kernels rocFFT's cache lacks with ROCm 7.2.4's libamd_comgr.so.3 and libhiprtc-builtins.so.7 (zlocm-cli's
// `COMGR` and `HIP_RUNTIME`), loaded here first. librocblas and libhipblaslt (renamed libhipblaslt.rocm) with their
// gfx950 Tensile libraries for zlocm-rocblas's and zlocm-blas's (`blas`, zlocm-cli's `rocm_blas`), named by
// ZLOCM_ROCBLAS and ZLOCM_HIPBLASLT, on the same stub libamdhip64 (zlocm-hip linked into the test). Loaded with
// `#[path = "common/rocm.rs"] mod rocm;` by a test that also loads `require`.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// The symbol versions of ROCm's libamdhip64.so.7 that librocfft, librocblas and libhipblaslt need.
const HIP_MAP: &str = "hip_4.2 { global: zlocm_stub_hip_4_2; local: *; };\nhip_4.3 { global: zlocm_stub_hip_4_3; } \
                       hip_4.2;\nhip_5.1 { global: zlocm_stub_hip_5_1; } hip_4.3;\nhip_6.0 { global: \
                       zlocm_stub_hip_6_0; } hip_5.1;\n";
const HIP_C: &str = "void zlocm_stub_hip_4_2(void) {}\nvoid zlocm_stub_hip_4_3(void) {}\nvoid zlocm_stub_hip_5_1(void) {}\n\
                     void zlocm_stub_hip_6_0(void) {}\n";

/// Builds `soname` in `dir` from `source` (and a version script), unless built from the same.
fn stub(dir: &Path, soname: &str, source: &str, map: Option<&str>) {
    let out = dir.join(soname);
    let src = dir.join(format!("{soname}.c"));
    let same = std::fs::read_to_string(&src).is_ok_and(|s| s == format!("{source}/* {map:?} */\n"));
    if out.is_file() && same {
        return;
    }
    std::fs::write(&src, format!("{source}/* {map:?} */\n")).unwrap();
    let partial = dir.join(format!("{soname}.partial"));
    let mut cc = std::process::Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()));
    cc.args(["-shared", "-fPIC", "-o"]).arg(&partial).arg(format!("-Wl,-soname,{soname}")).arg(&src);
    if let Some(map) = map {
        let file = dir.join(format!("{soname}.map"));
        std::fs::write(&file, map).unwrap();
        cc.arg(format!("-Wl,--version-script={}", file.display()));
    }
    match cc.status() {
        Ok(s) if s.success() => std::fs::rename(&partial, &out).unwrap(),
        r => crate::require::missing(&format!("a C compiler to build {soname} ({r:?})"), "cc on PATH, or CC"),
    }
}

/// ROCm's librocfft set up for this process (ZLOCM_ROCFFT), on zlocm's HIP runtime and hipRTC linked in; its path.
pub fn rocfft() -> PathBuf {
    static ONCE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        // zlocm-hip and zlocm-rtc linked in, their functions among the process's symbols.
        std::hint::black_box(amdhip64::hipInit as *const () as usize);
        std::hint::black_box(zlocm_rtc::hiprtcVersion as *const () as usize);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rocm-7.2.4");
        std::fs::create_dir_all(&dir).unwrap();
        for pkg in [&zlocm_cli::ROCFFT, &zlocm_cli::COMGR, &zlocm_cli::HIP_RUNTIME] {
            if let Err(e) = zlocm_cli::rocm_package(pkg, &dir) {
                crate::require::missing(pkg.what, &e);
            }
        }
        // zlocm-rtc finds these by soname once loaded.
        for name in ["libamd_comgr.so.3", "libhiprtc-builtins.so.7"] {
            const RTLD_NOW: i32 = 2;
            const RTLD_GLOBAL: i32 = 0x100;
            // SAFETY: ROCm's libraries, never unloaded.
            let lib = unsafe { libloading::os::unix::Library::open(Some(dir.join(name)), RTLD_NOW | RTLD_GLOBAL) };
            std::mem::forget(lib.unwrap_or_else(|e| panic!("{name}: {e}")));
        }
        stub(&dir, "libamdhip64.so.7", HIP_C, Some(HIP_MAP));
        stub(&dir, "libhiprtc.so.7", "", None);
        let lib = dir.join("librocfft.so.0");
        // SAFETY: set before zlocm-fft first reads it, the test's other threads waiting here.
        unsafe { std::env::set_var("ZLOCM_ROCFFT", &lib) };
        lib
    })
    .clone()
}

/// ROCm's librocblas and libhipblaslt set up for this process (ZLOCM_ROCBLAS, ZLOCM_HIPBLASLT), on zlocm's HIP
/// runtime linked in; their directory.
pub fn blas() -> PathBuf {
    static ONCE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        // zlocm-hip linked in, its functions among the process's symbols.
        std::hint::black_box(amdhip64::hipInit as *const () as usize);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rocm-7.2.4");
        std::fs::create_dir_all(&dir).unwrap();
        if let Err(e) = zlocm_cli::rocm_blas(&dir) {
            crate::require::missing("ROCm 7.2.4's rocBLAS and hipBLASLt packages", &e);
        }
        stub(&dir, "libamdhip64.so.7", HIP_C, Some(HIP_MAP));
        // SAFETY: set before zlocm-rocblas and zlocm-blas first read them, the test's other threads waiting here.
        unsafe {
            std::env::set_var("ZLOCM_ROCBLAS", dir.join("librocblas.so.5"));
            std::env::set_var("ZLOCM_HIPBLASLT", dir.join(zlocm_cli::ROCM_HIPBLASLT));
        }
        dir
    })
    .clone()
}
