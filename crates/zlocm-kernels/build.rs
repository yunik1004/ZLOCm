fn main() {
    zlocm_kernels_build::compile("../../tests/data/cu");
    // The context test links zlocm's HIP runtime and rocBLAS: zlocm-kernels finds hipGetDevice, and rocSOLVER rocBLAS,
    // among the process's symbols.
    println!("cargo:rustc-link-arg-tests=-Wl,--export-dynamic");
}
