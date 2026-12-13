//! The kernel cache: the cubin CUDA compiled from each PTX module, on disk, so a kernel is compiled once per
//! machine and not once per process. Translated kernels can take ptxas minutes (torch's dtype-casting kernels).
//! Beside them, the relocatable objects nvPTXCompiler made of the functions such kernels share (`crate::ptxc`).
//!
//! `ZLOCM_CACHE`: the directory (`$XDG_CACHE_HOME/zlocm` or `~/.cache/zlocm` by default), or `off`. Entries are
//! named by a hash of the PTX, the target and the driver's (or the compiler's) version, so a changed translation
//! is a new entry; delete the directory to empty it.

use object::{Object, ObjectSection, ObjectSegment};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

const CACHE_MAGIC: &[u8] = b"ZLOCM-CACHE\x01";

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
    read_entry(dir()?, &format!("{key}.{ext}"))
}

fn read_entry(dir: &Path, name: &str) -> Option<Vec<u8>> {
    let mut data = std::fs::read(dir.join(name)).ok()?;
    if let Some(entry) = data.strip_prefix(CACHE_MAGIC) {
        let (hash, bytes) = entry.split_first_chunk::<16>()?;
        if fnv128(&[bytes]).to_le_bytes() != *hash {
            return None;
        }
        data.drain(..CACHE_MAGIC.len() + hash.len());
        return Some(data);
    }
    // Older caches store the CUDA ELF object without the cache header.
    let elf = object::File::parse(data.as_slice()).ok()?;
    (elf.format() == object::BinaryFormat::Elf
        && elf.sections().all(|section| section.data().is_ok())
        && elf.segments().all(|segment| segment.data().is_ok()))
    .then_some(data)
}

/// Publishes a complete entry in one rename. Cache failures are treated as misses.
fn store_as(key: &str, ext: &str, bytes: &[u8]) {
    let Some(dir) = dir() else { return };
    let _ = write_entry(dir, &format!("{key}.{ext}"), bytes);
}

fn temp_entry(dir: &Path, name: &str) -> io::Result<(PathBuf, File)> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    std::fs::create_dir_all(dir)?;
    loop {
        let serial = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("{name}.{}.{serial}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

fn write_entry(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let (tmp, mut file) = temp_entry(dir, name)?;
    let result = file
        .write_all(CACHE_MAGIC)
        .and_then(|()| file.write_all(&fnv128(&[bytes]).to_le_bytes()))
        .and_then(|()| file.write_all(bytes));
    drop(file);
    let result = result.and_then(|()| std::fs::rename(&tmp, dir.join(name)));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-hip/cache.rs"]
mod tests;
