fn main() {
    zlocm_kernels_build::compile("kernels");
    // rocBLAS's variadic functions (csrc/variadic.c), bundled into the static library.
    println!("cargo:rerun-if-changed=csrc/variadic.c");
    cc::Build::new().file("csrc/variadic.c").warnings(true).compile("zlocm_rocblas_variadic");
}
