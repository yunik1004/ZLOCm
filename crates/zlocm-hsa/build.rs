fn main() {
    // The tests link zlocm's HIP runtime; zlocm-hsa finds its functions among the process's symbols, as in a
    // program linking HIP statically.
    println!("cargo:rustc-link-arg-tests=-Wl,--export-dynamic");
}
