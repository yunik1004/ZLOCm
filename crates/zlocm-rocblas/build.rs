fn main() {
    zlocm_kernels_build::compile("kernels");
    // rocBLAS's variadic functions (csrc/variadic.c), bundled into the static library.
    println!("cargo:rerun-if-changed=csrc/variadic.c");
    cc::Build::new().file("csrc/variadic.c").warnings(true).compile("zlocm_rocblas_variadic");
    // rocBLAS's internal C++ templates and its log stream (csrc/internal.cpp, csrc/rocblas_ostream.cpp).
    for f in [
        "internal.cpp",
        "internal.hpp",
        "internal_defs.inc",
        "query.cpp",
        "instances.inc",
        "rocblas_ostream.cpp",
        "rocblas_ostream.hpp",
        "rocblas_types.hpp",
        "trsm_workspace.hpp",
    ] {
        println!("cargo:rerun-if-changed=csrc/{f}");
    }
    println!("cargo:rerun-if-changed=kernels/rot_calc.h");
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .files(["csrc/internal.cpp", "csrc/query.cpp", "csrc/rocblas_ostream.cpp"])
        .flag_if_supported("-fno-gnu-unique") // Match ROCm's weak bindings for inline C++ statics and TLS.
        .flag_if_supported("-Wno-unused-parameter")
        .compile("zlocm_rocblas_internal");
    // The tests link zlocm's HIP runtime, on which ROCm's own librocblas (`real.rs`) runs: its functions among the
    // process's symbols.
    println!("cargo:rustc-link-arg-tests=-rdynamic");
}
