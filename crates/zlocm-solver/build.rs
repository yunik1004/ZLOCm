//! The tests run hipSOLVER on zlocm's rocBLAS and rocSOLVER linked into the test binary, which the library resolves
//! from the process: the binary exports its symbols (-rdynamic), and `keep_rocsolver.rs` references every rocSOLVER
//! export so that the linker keeps it (included by tests/integration/common/solver_links.rs).

use std::fmt::Write;

fn main() {
    println!("cargo:rustc-link-arg-tests=-rdynamic");
    let list = "../zlocm-rocsolver/exports-rocsolver.txt";
    println!("cargo:rerun-if-changed={list}");
    let names: Vec<String> = std::fs::read_to_string(list)
        .expect("zlocm-rocsolver's export list")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect();
    let mut out = String::from("unsafe extern \"C\" {\n");
    for n in &names {
        writeln!(out, "    #[allow(clashing_extern_declarations)]\n    safe fn {n}();").unwrap();
    }
    writeln!(
        out,
        "}}\n\n/// Every rocSOLVER export, referenced.\n#[used]\npub static KEEP_ROCSOLVER: Keep<{}> = Keep([",
        names.len()
    )
    .unwrap();
    for n in &names {
        writeln!(out, "    {n} as *const (),").unwrap();
    }
    out.push_str("]);\n");
    let path = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("keep_rocsolver.rs");
    std::fs::write(path, out).unwrap();
}
