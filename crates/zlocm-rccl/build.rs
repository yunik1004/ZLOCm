use std::fmt::Write;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=csrc/host_compat.cpp");
    cc::Build::new().cpp(true).std("c++17").file("csrc/host_compat.cpp").compile("zlocm_rccl_host");

    let list = "../zlocm-libs/src/exports-rccl-device-rocm714.txt";
    println!("cargo:rerun-if-changed={list}");
    let text = std::fs::read_to_string(list).expect("read RCCL device stub list");
    let mut stubs = String::from("device_stubs! {\n");
    for (index, name) in text.lines().filter(|line| line.starts_with("_Z")).enumerate() {
        writeln!(stubs, "    stub_{index}, {name:?}, c{name:?};").unwrap();
    }
    stubs.push_str("}\n");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("device_stubs.rs"), stubs).expect("write RCCL device stubs");
}
