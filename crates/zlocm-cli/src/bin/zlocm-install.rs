//! zlocm-install: puts zlocm in place of ROCm's runtime on this machine, without Docker: every libamdhip64,
//! libhipblas, libhipblaslt and librccl file under each DIR (a Python environment with ROCm's torch, /opt/rocm, ...)
//! is moved aside to <file>.rocm and replaced by a link to zlocm's build of it (`target/zlocm/SONAME`, built first). A
//! link, not LD_LIBRARY_PATH or LD_PRELOAD: torch finds its own copies through its RPATH ($ORIGIN) before either, and
//! links to one file make the loader load it once. --undo puts the moved files back. Afterwards, run programs as
//! usual; to let zlocm compile kernels in parts, also
//!   export ZLOCM_PTXCOMPILER=<the path this program prints last>
//! cuBLAS and cuBLASLt are found in /usr/local/cuda/lib64 or the loader's path (ZLOCM_CUBLAS / ZLOCM_CUBLASLT
//! override them); NCCL, for librccl, in the environment's nvidia-nccl wheel (pip install nvidia-nccl-cu13) or the
//! loader's path (ZLOCM_NCCL overrides it). zlocm's librocfft, librocblas and libhipblaslt run ROCm 7.2.4's own beside
//! them, which the build fetches from ROCm's packages (pinned by checksum, cached) into target/zlocm/rocm; without
//! them the install fails.
//!
//! usage: zlocm-install [--undo] DIR...

use std::path::PathBuf;
use std::process::ExitCode;
use zlocm_cli::*;

const USAGE: &str = "usage: zlocm-install [--undo] DIR...";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zlocm-install: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Whether the file name is a copy of a library zlocm always replaces.
fn replaced(name: &str) -> bool {
    always_replaced().any(|l| l.matches(name))
}

fn run() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let undo = args.first().is_some_and(|a| a == "--undo");
    if undo {
        args.remove(0);
    }
    if args.is_empty() {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    let dirs: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    if undo {
        let moved = walk(&dirs, &|p, m| m.is_file() && name(p).ends_with(".rocm") && replaced(name(p)));
        for moved in moved {
            let real = moved.with_extension("");
            std::fs::rename(&moved, &real).map_err(|e| format!("{}: {e}", moved.display()))?;
            println!("restored {}", real.display());
        }
        return Ok(());
    }
    let built = build()?;
    let reals = walk(&dirs, &|p, m| m.is_file() && !name(p).ends_with(".rocm") && replaced(name(p)));
    for real in reals {
        let lib = lib_of(&real).unwrap();
        let mut moved = real.clone().into_os_string();
        moved.push(".rocm");
        std::fs::rename(&real, &moved).map_err(|e| format!("{}: {e}", real.display()))?;
        std::os::unix::fs::symlink(built.lib(lib), &real).map_err(|e| format!("{}: {e}", real.display()))?;
        println!("linked {}", real.display());
    }
    if let Some(ptxc) = built.ptxcompiler {
        println!("{}", ptxc.display());
    }
    Ok(())
}
