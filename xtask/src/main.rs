//! zlocm's code generators and development helpers, run as `cargo xtask COMMAND` (the alias of .cargo/config.toml).
//! Generated files are never edited by hand: rerunning their generator reproduces them byte for byte.

mod bindgen;
mod hip;
mod hipsolver;
mod isa;
mod miopen;
mod rocblas;
mod rocblas_tests;
mod rocsolver_log;
mod util;

const USAGE: &str = "usage: cargo xtask COMMAND [ARGS]

  bindgen [IMAGE]           the -sys declarations and export lists, from a ROCm image (bindgen and nm run inside it)
  gen-isa [IMAGE]           zlocm-isa's opcode tables and tests/data/<arch>/{opcodes,forms}.txt, from the image's
                            llvm-mc
  gen hipsolver             tests/integration/common/solver_api.rs
  gen miopen-asm MIOPEN COMGR
                            crates/zlocm-dnn/asm/gfx950.zst: MIOpen's assembly convolution kernels for gfx950, from
                            MIOpen's sources (MIOPEN: a checkout's projects/miopen) and ROCm 7.2.4's libamd_comgr.so.3
  gen miopen-gtc MIOPEN     crates/zlocm-dnn/src/conv/gtc_table.rs: MIOpen's GTC NHWC solvers' config lists
  gen rocblas [CUBLAS_API_H]
                            crates/zlocm-rocblas/src/forward.rs
  gen rocblas-tests         tests/integration/rocblas_blas.rs
  gen rocsolver-log SRC     crates/zlocm-rocsolver/src/log/logtab.rs, from rocSOLVER's sources (SRC: a checkout's
                            rocsolver/library/src)
  sig NAME..                the generated signatures of HIP functions
  implement NAME..          adds HIP functions to the implemented list of zlocm-hip's hip_entry_points!

IMAGE defaults to $ZLOCM_IMAGE.";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    match args.first().map(String::as_str) {
        Some("bindgen") => bindgen::run(&rest),
        Some("gen-isa") => isa::run(&rest),
        Some("gen") => match rest.first() {
            Some(&"hipsolver") => hipsolver::run(&rest[1..]),
            Some(&"miopen-asm") => miopen::asm(&rest[1..]),
            Some(&"miopen-gtc") => miopen::gtc(&rest[1..]),
            Some(&"rocblas") => rocblas::run(&rest[1..]),
            Some(&"rocblas-tests") => rocblas_tests::run(&rest[1..]),
            Some(&"rocsolver-log") => rocsolver_log::run(&rest[1..]),
            _ => util::die(&format!(
                "gen: give one of hipsolver, miopen-asm, miopen-gtc, rocblas, rocblas-tests, rocsolver-log\n{USAGE}"
            )),
        },
        Some("sig") => hip::sig(&rest),
        Some("implement") => hip::implement(&rest),
        Some("help" | "-h" | "--help") => println!("{USAGE}"),
        _ => util::die(USAGE),
    }
}
