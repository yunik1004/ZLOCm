//! Compiles the kernels. The tests export their symbols (-rdynamic): the SDDMM test links zlocm's rocBLAS in, which
//! the library resolves from the process (src/rocblas.rs).

fn main() {
    zlocm_kernels_build::compile("cu");
    println!("cargo:rustc-link-arg-tests=-rdynamic");
}
