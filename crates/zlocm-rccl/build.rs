use std::fmt::Write;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=csrc/host_compat.cpp");
    cc::Build::new().cpp(true).std("c++17").file("csrc/host_compat.cpp").compile("zlocm_rccl_host");

    let list = "../zlocm-libs/src/exports-rccl-device-rocm714.txt";
    println!("cargo:rerun-if-changed={list}");
    let text = std::fs::read_to_string(list).expect("read RCCL device stub list");
    let mut stubs = String::from("device_stubs! {\n");
    for (index, name) in text.lines().filter(|line| line.contains("__device_stub__")).enumerate() {
        let tail = name.split_once("__device_stub__").unwrap().1;
        let length = name[2..].split_once("__device_stub__").unwrap().0.parse::<usize>().unwrap();
        let token = format!("_Z{}{tail}", length - "__device_stub__".len());
        assert!(text.lines().any(|line| line == token));
        writeln!(stubs, "    stub_{index}, token_{index}, {name:?}, {token:?};").unwrap();
    }
    stubs.push_str("}\n");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("device_stubs.rs"), stubs).expect("write RCCL device stubs");
}
