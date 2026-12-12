fn main() {
    zlocm_kernels_build::compile("cu");
    // The callback tests link zlocm's HIP runtime; zlocm-fft finds its hipGetProcAddress among the process's
    // symbols, as in a program linking HIP statically.
    println!("cargo:rustc-link-arg-tests=-Wl,--export-dynamic");
    println!("cargo:rerun-if-changed=hip/callbacks.co");
}
