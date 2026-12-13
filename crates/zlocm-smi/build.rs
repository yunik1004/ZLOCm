//! Builds the pinned AMD SMI AFID decoder alongside the Rust CPER parser.

fn main() {
    let source = "ras-decode";
    println!("cargo:rerun-if-changed={source}");
    cc::Build::new()
        .include(source)
        .std("gnu11")
        .files([
            "ras-decode/aca_decode.c",
            "ras-decode/aca_fields.c",
            "ras-decode/aca_tables.c",
            "ras-decode/boot_decode.c",
            "ras-decode/error_map.c",
            "ras-decode/json_util.c",
            "ras-decode/ras_decode_api.c",
        ])
        .compile("zlocm_amd_ras_decode");
}
