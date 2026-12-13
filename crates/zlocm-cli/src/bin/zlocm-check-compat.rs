//! zlocm-check-compat: checks that zlocm can stand in for the ROCm libraries under each DIR (a Python environment
//! with ROCm's torch, /opt/rocm, ...): for every libamdhip64, libhipblas, libhipblaslt and librccl there, zlocm's
//! build of the same soname (built first) exports every symbol the real one does (libamdhip64: with the same symbol
//! version; libhipblaslt and librccl: their own functions). Checks saved originals even if installation stopped
//! before linking the replacements. Prints missing symbols and exits with an error when a check fails.
//!
//! usage: zlocm-check-compat [--all] [--replacement-dir DIR] DIR...

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use zlocm_cli::*;

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("zlocm-check-compat: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, String> {
    let mut args = std::env::args_os().skip(1);
    let mut dirs = Vec::new();
    let mut replacement_dir = None;
    let mut all = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--all") => all = true,
            Some("--replacement-dir") => {
                replacement_dir = Some(PathBuf::from(args.next().ok_or("--replacement-dir needs a directory")?));
            }
            _ => dirs.push(PathBuf::from(arg)),
        }
    }
    if dirs.is_empty() {
        return Err("usage: zlocm-check-compat [--all] [--replacement-dir DIR] DIR...".into());
    }
    let replacement_dir = match replacement_dir {
        Some(dir) => dir,
        None => build()?.dir,
    };
    // The symbols of a library that zlocm must export too: those of its API, but zlocm leaves libamdhip64's
    // __gnu_*_ieee out (see zlocm-hip/src/extra.rs).
    let needed = |p: &Path, kind: Kind| -> BTreeSet<String> {
        zlocm_libs::symbols(p, kind).into_iter().filter(|s| !s.starts_with("__gnu_")).collect()
    };
    // The candidate list contains saved ROCm libraries separately from the replacement links.
    let originals: Vec<_> = host_library_files(&dirs, all)
        .into_iter()
        .filter(|path| !path.is_symlink() || name(path).ends_with(".rocm") && path.is_file())
        .collect();
    if originals.is_empty() {
        return Err("no ROCm library files found in the supplied paths".into());
    }
    let mut failed = false;
    for real in originals {
        let lib = lib_of(&real).unwrap();
        let ours = replacement_dir.join(lib.soname);
        let soname = zlocm_libs::soname(&real).unwrap_or_default();
        if soname != lib.soname {
            println!("{}: soname {soname}, zlocm builds {}", real.display(), lib.soname);
            failed = true;
            continue;
        }
        if zlocm_libs::soname(&ours).as_deref() != Some(lib.soname) {
            eprintln!("{}: expected replacement SONAME {}", ours.display(), lib.soname);
            failed = true;
            continue;
        }
        let theirs = needed(&real, lib.kind);
        let ours: BTreeSet<String> = zlocm_libs::linkable_symbols(&ours, lib.kind).into_iter().collect();
        let missing: Vec<&String> = theirs.difference(&ours).collect();
        if missing.is_empty() {
            println!("{} ({soname}): ok, {} symbols", real.display(), theirs.len());
        } else {
            println!("{} ({soname}): {} symbols missing:", real.display(), missing.len());
            for m in missing {
                println!("  {m}");
            }
            failed = true;
        }
    }
    Ok(!failed)
}
