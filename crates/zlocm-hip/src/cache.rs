//! The kernel cache: the cubin CUDA compiled from each PTX module, on disk, so a kernel is compiled once per
//! machine and not once per process. Translated kernels can take ptxas minutes (torch's dtype-casting kernels).
//! Beside them, the relocatable objects nvPTXCompiler made of the functions such kernels share (`crate::ptxc`).
//!
//! `ZLOCM_CACHE`: the directory (`$XDG_CACHE_HOME/zlocm` or `~/.cache/zlocm` by default), or `off`. Entries are
//! named by a hash of the PTX, the target and the driver's (or the compiler's) version, so a changed translation
//! is a new entry; delete the directory to empty it.

use std::path::PathBuf;
use std::sync::OnceLock;

fn dir() -> Option<&'static PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let var = |n| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
        match var("ZLOCM_CACHE") {
            Some(d) if d.as_os_str() == "off" => None,
            Some(d) => Some(d),
            None => var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|h| h.join(".cache"))).map(|d| d.join("zlocm")),
        }
    })
    .as_ref()
}

/// 128-bit FNV-1a: stable across builds and platforms, as a cache key needs.
fn fnv128(parts: &[&[u8]]) -> u128 {
    const PRIME: u128 = 0x0000000001000000000000000000013B;
    let mut h: u128 = 0x6c62272e07bb014262b821756295c58d;
    for p in parts {
        for &b in *p {
            h = (h ^ b as u128).wrapping_mul(PRIME);
        }
        h = (h ^ 0xff).wrapping_mul(PRIME);
    }
    h
}

/// The cache entry of `ptx` compiled for `sm_<sm>` by driver `driver`.
pub fn key(ptx: &str, sm: u32, driver: i32) -> String {
    format!("{:032x}", fnv128(&[ptx.as_bytes(), &sm.to_le_bytes(), &driver.to_le_bytes()]))
}

/// The cache entry of a kernel given only in parts (`Module::parts`), linked for `sm_<sm>` by driver `driver`.
pub fn parts_key(parts: &[String], sm: u32, driver: i32) -> String {
    let mut all: Vec<&[u8]> = parts.iter().map(|p| p.as_bytes()).collect();
    let (sm, driver) = (sm.to_le_bytes(), driver.to_le_bytes());
    all.extend([&sm[..], &driver[..], b"parts"]);
    format!("{:032x}", fnv128(&all))
}

/// The cache entry of function module `ptx` compiled for `sm_<sm>` to an object by nvPTXCompiler `version`.
pub fn object_key(ptx: &str, sm: u32, version: (u32, u32)) -> String {
    let v = [version.0.to_le_bytes(), version.1.to_le_bytes()].concat();
    format!("{:032x}", fnv128(&[ptx.as_bytes(), &sm.to_le_bytes(), &v, b"object"]))
}

pub fn load(key: &str) -> Option<Vec<u8>> {
    load_as(key, "cubin")
}

/// Stores `cubin` under `key`.
pub fn store(key: &str, cubin: &[u8]) {
    store_as(key, "cubin", cubin)
}

pub fn load_object(key: &str) -> Option<Vec<u8>> {
    load_as(key, "o")
}

/// Stores the relocatable object `object` under `key`.
pub fn store_object(key: &str, object: &[u8]) {
    store_as(key, "o", object)
}

fn load_as(key: &str, ext: &str) -> Option<Vec<u8>> {
    std::fs::read(dir()?.join(format!("{key}.{ext}"))).ok()
}

/// Stores `bytes` as `key.ext`, written whole or not at all (a process reading it meanwhile sees no entry).
/// A cache that cannot be written is no cache: nothing is reported.
fn store_as(key: &str, ext: &str, bytes: &[u8]) {
    let Some(dir) = dir() else { return };
    let _ = std::fs::create_dir_all(dir);
    let tmp = dir.join(format!("{key}.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, dir.join(format!("{key}.{ext}"))).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-hip/cache.rs"]
mod tests;
