//! Links each binary target as a shared library: for each library of zlocm_libs::LIBS, `-shared` with the real
//! library's soname and a version script exporting exactly its export list (with the real library's symbol versions
//! when the list has them; libamdhip64's in version order), and libstdc++ when its code uses it. libhipsparse has a
//! RUNPATH of `$ORIGIN`, where it loads librocsparse from when the process has none. librccl also needs
//! librocm_smi64.so, found beside it ($ORIGIN, the directory of the link or mount it is loaded by) or on the
//! loader's path, as RCCL does: libtorch_hip calls rsmi_init and has it only through RCCL; a stub of that name,
//! built here, is linked against for the entry and never shipped. `OUT_DIR/libnvptxcompiler.so` is the CUDA toolkit's
//! nvPTXCompiler static library made shared (none when the toolkit has none; `zlocm_cli::build` places it in
//! target/zlocm).

use std::path::Path;
use std::process::Command;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let out = Path::new(&out);
    let root = zlocm_libs::root();
    for lib in zlocm_libs::LIBS {
        let list = root.join(lib.exports_path());
        println!("cargo:rerun-if-changed={}", list.display());
        let map = out.join(format!("{}.map", lib.stem()));
        std::fs::write(&map, lib.version_script()).unwrap();
        let bin = lib.stem();
        let arg = |a: &str| println!("cargo:rustc-link-arg-bin={bin}={a}");
        arg("-shared");
        arg(&format!("-Wl,-soname,{}", lib.soname));
        arg(&format!("-Wl,--version-script={}", map.display()));
        // Every export asked for, so that the linker takes it from the archive that defines it even when nothing
        // else refers to it (native static libraries' functions, such as zlocm-rocblas's C ones).
        let externs = out.join(format!("{}.externs.ld", lib.stem()));
        let names: Vec<String> = lib.exports().into_iter().map(|(n, _)| n).collect();
        std::fs::write(&externs, format!("EXTERN({})\n", names.join(" "))).unwrap();
        arg(&externs.display().to_string());
        // The C++ runtime, needed when the crate has C++ sources (zlocm-rocblas's): only then is it recorded.
        arg("-Wl,--push-state,--as-needed");
        arg("-lstdc++");
        arg("-Wl,--pop-state");
        if lib.soname == "libhipsparse.so.4" {
            // hipSPARSE loads librocsparse.so.1 when the process has none (zlocm-sparse's rocsparse.rs): beside it
            // first, as zlocm's build and ROCm's directory have them.
            arg("-Wl,-rpath,$ORIGIN");
        }
        if lib.soname == "librccl.so.1" {
            let stub = out.join("rccl-stub");
            std::fs::create_dir_all(&stub).unwrap();
            let src = stub.join("stub.c");
            std::fs::write(&src, "void zlocm_rocm_smi_stub(void) {}\n").unwrap();
            let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
            let status = Command::new(&cc)
                .args(["-shared", "-o"])
                .arg(stub.join("librocm_smi64.so"))
                .arg("-Wl,-soname,librocm_smi64.so")
                .arg(&src)
                .status()
                .unwrap_or_else(|e| panic!("{cc}: {e}"));
            assert!(status.success(), "building the librocm_smi64.so stub failed");
            arg("-Wl,-rpath,$ORIGIN");
            arg("-Wl,--no-as-needed");
            arg(&format!("-L{}", stub.display()));
            arg("-lrocm_smi64");
            arg("-Wl,--as-needed");
        }
    }
    println!("cargo:rerun-if-env-changed=CUDA_HOME");
    println!("cargo:rerun-if-env-changed=CXX");
    let ptxc = out.join("libnvptxcompiler.so");
    let _ = std::fs::remove_file(&ptxc);
    if let Some(lib) = zlocm_libs::ptxcompiler_static() {
        println!("cargo:rerun-if-changed={}", lib.display());
        // The C++ driver links the toolkit's C++ library as its build expects, with libstdc++ and libgcc inside.
        let cxx = std::env::var("CXX").unwrap_or_else(|_| "c++".into());
        let status = Command::new(&cxx)
            .args(["-shared", "-o"])
            .arg(&ptxc)
            .arg("-Wl,-soname,libnvptxcompiler.so")
            .arg("-Wl,--whole-archive")
            .arg(&lib)
            .args(["-Wl,--no-whole-archive", "-static-libstdc++", "-static-libgcc", "-lpthread", "-ldl", "-lm"])
            .status()
            .unwrap_or_else(|e| panic!("{cxx}: {e}"));
        assert!(status.success(), "linking {} into libnvptxcompiler.so failed", lib.display());
    }
}
