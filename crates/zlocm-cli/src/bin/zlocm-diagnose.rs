//! Reports ROCm replacements, missing CUDA libraries and the paths mapped by a running process.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use zlocm_cli::{LIBS, lib_of};

const USAGE: &str = "usage: zlocm-diagnose [PID]";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zlocm-diagnose: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let pid = match args.as_slice() {
        [] => None,
        [pid] => Some(pid.parse::<u32>().ok().filter(|&pid| pid != 0).ok_or(USAGE)?),
        _ => return Err(USAGE.into()),
    };
    println!("Host library dependencies");
    let needs: BTreeSet<&str> = LIBS.iter().flat_map(|lib| lib.needs.iter().copied()).collect();
    let files: BTreeMap<_, _> = needs.into_iter().map(|need| (need, zlocm_libs::nvidia_path(need))).collect();
    for (need, file) in &files {
        if let Some(file) = file {
            println!("{need}\t{}", file.display());
        } else {
            println!("{need}\tmissing");
        }
    }
    for var in ["ZLOCM_CUBLAS", "ZLOCM_CUBLASLT", "ZLOCM_NCCL"] {
        if let Some(path) = std::env::var_os(var).filter(|value| !value.is_empty()) {
            match Path::new(&path).canonicalize() {
                Ok(path) => println!("{var}\t{}", path.display()),
                Err(error) => println!("{var}\t{}: {error}", Path::new(&path).display()),
            }
        }
    }
    let keep = std::env::var("ZLOCM_KEEP").unwrap_or_default();
    println!("Replacement library selection");
    for lib in LIBS {
        let missing: Vec<_> = lib.needs.iter().filter(|need| files[**need].is_none()).copied().collect();
        let status = if lib.can_keep() && keep.split_whitespace().any(|soname| soname == lib.soname) {
            "kept by ZLOCM_KEEP".into()
        } else if missing.is_empty() {
            "available".into()
        } else {
            format!("missing {}", missing.join(", "))
        };
        println!("{}\t{status}", lib.soname);
    }
    if let Some(pid) = pid {
        let read = |file: &str| {
            let path = format!("/proc/{pid}/{file}");
            fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
        };
        println!("Mapped libraries of PID {pid}");
        for (name, path, source) in loaded(&read("maps")?, &read("mountinfo")?) {
            println!("{name}\t{path}\t{source}");
        }
    }
    Ok(())
}

fn unescape(path: &str) -> String {
    path.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\")
}

/// Reports the mapped path and its replacement source when the runner mounted the library over ROCm's file.
fn loaded(maps: &str, mountinfo: &str) -> Vec<(String, String, String)> {
    let mounts: BTreeMap<_, _> = mountinfo
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace().skip(3);
            Some((unescape(fields.next()?), unescape(fields.next()?)))
        })
        .map(|(root, dest)| (dest, root))
        .collect();
    let paths: BTreeSet<_> = maps.lines().filter_map(|line| line.find('/').map(|i| &line[i..])).collect();
    let mut mapped = Vec::new();
    for path in paths {
        let mapped_path = unescape(path.strip_suffix(" (deleted)").unwrap_or(path));
        let source = mounts.get(&mapped_path).unwrap_or(&mapped_path);
        let file = Path::new(&mapped_path);
        let Some(name) = file.file_name().and_then(|n| n.to_str()) else { continue };
        if let Some(lib) = lib_of(file) {
            let library = Path::new(source);
            let kind = if library.file_name().is_some_and(|n| n == lib.soname)
                && library.parent().and_then(Path::file_name).is_some_and(|n| n == "zlocm")
            {
                format!("ZLOCm replacement ({source})")
            } else {
                "ROCm library".into()
            };
            mapped.push((lib.soname.into(), path.into(), kind));
        } else if [
            "libcuda",
            "libcublas",
            "libcudnn",
            "libcusparse",
            "libcusolver",
            "libcufft",
            "libnccl",
            "libnvidia-ml",
            "libnvptxcompiler",
        ]
        .iter()
        .any(|prefix| name.starts_with(prefix))
        {
            mapped.push((name.into(), path.into(), "NVIDIA library".into()));
        }
    }
    mapped
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-cli/diagnose.rs"]
mod tests;
