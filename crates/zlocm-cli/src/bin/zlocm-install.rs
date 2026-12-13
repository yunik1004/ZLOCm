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
//! usage: zlocm-install [--undo] [--replacement-dir DIR] DIR...
//!        zlocm-install --rocshmem-bitcode DIR

use std::path::PathBuf;
use std::process::ExitCode;
use zlocm_cli::*;

const USAGE: &str = "usage: zlocm-install [--undo] [--replacement-dir DIR] DIR...
       zlocm-install --rocshmem-bitcode DIR";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zlocm-install: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1).peekable();
    if args.next_if(|arg| arg == "--rocshmem-bitcode").is_some() {
        let dir = PathBuf::from(args.next().ok_or(USAGE)?);
        if args.next().is_some() {
            return Err(USAGE.into());
        }
        rocm_rocshmem_device(&dir)?;
        println!("{}", dir.display());
        return Ok(());
    }
    let mut dirs = Vec::new();
    let mut undo = false;
    let mut replacement_dir = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--undo") => undo = true,
            Some("--rocshmem-bitcode") => return Err(USAGE.into()),
            Some("--replacement-dir") => {
                replacement_dir = Some(PathBuf::from(args.next().ok_or("--replacement-dir needs a directory")?));
            }
            _ => dirs.push(PathBuf::from(arg)),
        }
    }
    if dirs.is_empty() {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    if undo {
        for real in install::restore(&dirs)? {
            println!("restored {}", real.display());
        }
        return Ok(());
    }
    let (dir, ptxcompiler) = match replacement_dir {
        Some(dir) => {
            let dir = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
            let ptxcompiler = dir.join("libnvptxcompiler.so");
            (dir, ptxcompiler.is_file().then_some(ptxcompiler))
        }
        None => {
            let built = build()?;
            (built.dir, built.ptxcompiler)
        }
    };
    for real in install::replace(&dirs, |lib| dir.join(lib.soname))? {
        println!("linked {}", real.display());
    }
    if let Some(ptxc) = ptxcompiler {
        println!("{}", ptxc.display());
    }
    Ok(())
}
