//! zlocm-check-compat: checks that zlocm can stand in for the ROCm libraries under each DIR (a Python environment
//! with ROCm's torch, /opt/rocm, ...): for every libamdhip64, libhipblas, libhipblaslt and librccl there, zlocm's
//! build of the same soname (built first) exports every symbol the real one does (libamdhip64: with the same symbol
//! version; libhipblaslt and librccl: their own functions); where zlocm-install linked zlocm in, the library it moved
//! aside. Prints what is missing and fails if anything is.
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
    let mut failed = false;
    let found = walk(&dirs, &|p, _| !name(p).ends_with(".rocm") && lib_of(p).is_some_and(|lib| all || !lib.is_math()));
    for mut real in found {
        // A link zlocm-install made: the real library is beside it, moved aside.
        if real.is_symlink() {
            let mut moved = real.clone().into_os_string();
            moved.push(".rocm");
            if !Path::new(&moved).is_file() {
                continue;
            }
            real = moved.into();
        }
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
