fn main() {
    zlocm_kernels_build::compile("kernels");
    // hipSPARSELt's C++ exports (hipsparselt_internal_ostream, hipsparselt_abort, the string conversions), C++ as
    // ROCm's are, bundled into the static library.
    println!("cargo:rerun-if-changed=csrc/hipsparselt_ostream.cpp");
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .flag_if_supported("-fno-gnu-unique") // Match ROCm's weak bindings for inline C++ statics and TLS.
        .file("csrc/hipsparselt_ostream.cpp")
        .warnings(true)
        .compile("zlocm_hipsparselt_ostream");
    println!("cargo:rustc-link-lib=stdc++");
}
