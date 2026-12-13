use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    // AMD's device math (zlocm-kernels/cu/amd_math.h); rocRAND's device headers (and the HIP declarations they take)
    // from zlocm-rand's vendored copy. `rnn.cu`, `mha.cu`, `ops_optensor.cu`, `ops_reduce.cu` and `ops_tensor.cu`
    // write every fused multiply-add MIOpen's build forms explicitly, so nvcc forms none of its own there.
    let unfused: &[&str] = &["-fmad=false"];
    zlocm_kernels_build::compile_with_flags(
        "kernels",
        &["../zlocm-kernels/cu", "../zlocm-rand/cu"],
        &[
            ("rnn", unfused),
            ("mha", unfused),
            ("ops_optensor", unfused),
            ("ops_reduce", unfused),
            ("ops_tensor", unfused),
        ],
    );
    fft_cpu();
    // The tests' rocBLAS (zlocm-rocblas) in the global scope, where `rocblas.rs` finds it.
    println!("cargo:rustc-link-arg-tests=-rdynamic");
}

/// The tests' CPU run of `fft` (`tests/integration/cpu/`): each variant of `kernels/conv_fft.cuh` compiled for the
/// CPU without contraction (the source makes AMD's contractions explicit), and the driver, archived as
/// `libzlocm_fft_cpu.a` and linked into the test binaries only.
fn fft_cpu() {
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let cpu = Path::new("../../tests/integration/cpu");
    for f in ["conv_fft_cpu.cpp", "conv_fft_cpu_run.cpp"] {
        println!("cargo:rerun-if-changed={}", cpu.join(f).display());
    }
    for f in ["conv_fft.cuh", "conv_fft_prelude.cuh"] {
        println!("cargo:rerun-if-changed=kernels/{f}");
    }
    println!("cargo:rerun-if-env-changed=CXX");
    let cxx = std::env::var("CXX").unwrap_or_else(|_| "c++".into());
    let compile = |src: &Path, obj: &Path, defs: &[String]| {
        let mut cmd = Command::new(&cxx);
        cmd.args(["-std=c++20", "-O2", "-ffp-contract=off", "-fno-fast-math", "-c", "-I", "kernels"]);
        cmd.args(defs).arg(src).arg("-o").arg(obj);
        let status = cmd.status().unwrap_or_else(|e| panic!("running {cxx}: {e} (set CXX)"));
        assert!(status.success(), "{cxx} failed on {}", src.display());
    };
    let mut objs = vec![out.join("conv_fft_cpu_run.o")];
    let mut variants = Vec::new();
    for img in [7, 14, 27, 28] {
        for dir in ["f", "b"] {
            for choice in [0, if img == 27 { 1 } else { 2 }] {
                let name = format!("{img}_{dir}_c{choice}");
                let mut defs = vec![
                    format!("-DCFF_IMG_SZ_{img}_{img}=1"),
                    format!("-DCFF_IMG_H={img}"),
                    format!("-DCFF_IMG_W={img}"),
                    format!("-DCFF_CGEMM_CHOICE_{choice}=1"),
                    format!("-DCFF_ENTRY=zlocm_fft_cpu_{name}"),
                ];
                if dir == "b" {
                    defs.push("-DCFF_BACKWARD=1".into());
                }
                let obj = out.join(format!("conv_fft_cpu_{name}.o"));
                objs.push(obj.clone());
                variants.push((obj, defs));
            }
        }
    }
    std::thread::scope(|s| {
        s.spawn(|| compile(&cpu.join("conv_fft_cpu_run.cpp"), &objs[0], &[]));
        for (obj, defs) in &variants {
            s.spawn(|| compile(&cpu.join("conv_fft_cpu.cpp"), obj, defs));
        }
    });
    let lib = out.join("libzlocm_fft_cpu.a");
    let _ = std::fs::remove_file(&lib);
    let status = Command::new("ar").arg("crs").arg(&lib).args(&objs).status().expect("running ar");
    assert!(status.success(), "ar failed");
    println!("cargo:rustc-link-arg-tests={}", lib.display());
    println!("cargo:rustc-link-arg-tests=-lstdc++");
}
