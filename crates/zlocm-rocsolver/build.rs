fn main() {
    zlocm_kernels_build::compile("kernels");
    // The tests define a stand-in for rocBLAS's handle functions, which the library resolves from the process.
    println!("cargo:rustc-link-arg-tests=-rdynamic");
}
