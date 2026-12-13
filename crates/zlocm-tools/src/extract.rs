//! Deduplicates extracted code objects and indexes the files published to disk.

use crate::{Res, input, threads};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
struct Found {
    index: Vec<(String, &'static str, String)>,
    machs: BTreeMap<u8, usize>,
    skipped_inputs: Vec<String>,
    write_errors: Vec<String>,
}

impl Found {
    fn read(&mut self, out: &Path, path: &Path) {
        let objects = match input::read_objects(path, None) {
            Ok(objects) => objects,
            Err(error) => {
                self.skipped_inputs.push(error);
                return;
            }
        };
        for object in objects {
            *self.machs.entry(object.mach).or_default() += 1;
            let Some(profile) = object.profile() else { continue };
            let mut hasher = DefaultHasher::new();
            object.data.hash(&mut hasher);
            let hash = format!("{:016x}", hasher.finish());
            let file = out.join(profile.name).join(format!("{hash}.co"));
            match publish_object(&file, &object.data) {
                Ok(()) => self.index.push((hash, profile.name, path.display().to_string())),
                Err(error) => self.write_errors.push(format!("{}: {error}", file.display())),
            }
        }
    }

    fn merge(&mut self, other: Self) {
        self.index.extend(other.index);
        self.skipped_inputs.extend(other.skipped_inputs);
        self.write_errors.extend(other.write_errors);
        for (mach, count) in other.machs {
            *self.machs.entry(mach).or_default() += count;
        }
    }
}

/// Writes a complete temporary file beside its destination before publishing it.
fn write_atomic(path: &Path, data: &[u8], replace: bool) -> io::Result<()> {
    static SERIAL: AtomicUsize = AtomicUsize::new(0);
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let (temp, mut file) = loop {
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        let temp = dir.join(format!(".extract-{}-{serial}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => break (temp, file),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let written = file.write_all(data);
    drop(file);
    let result = written.and_then(|()| if replace { fs::rename(&temp, path) } else { fs::hard_link(&temp, path) });
    if !replace || result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn verify_object(path: &Path, expected: &[u8]) -> io::Result<()> {
    let mismatch = || io::Error::new(ErrorKind::InvalidData, "existing code object differs from the input");
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() || metadata.len() != expected.len() as u64 {
        return Err(mismatch());
    }
    let mut file = File::open(path)?;
    let mut buffer = [0u8; 8192];
    for chunk in expected.chunks(buffer.len()) {
        let buffer = &mut buffer[..chunk.len()];
        file.read_exact(buffer)?;
        if buffer != chunk {
            return Err(mismatch());
        }
    }
    Ok(())
}

fn publish_object(path: &Path, data: &[u8]) -> io::Result<()> {
    match verify_object(path, data) {
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        result => return result,
    }
    match write_atomic(path, data, false) {
        Err(error) if error.kind() == ErrorKind::AlreadyExists => verify_object(path, data),
        result => result,
    }
}

pub fn extract(out: &Path, list: &Path) -> Res {
    let paths: Vec<PathBuf> = fs::read_to_string(list)?.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    fs::create_dir_all(out)?;
    let next = AtomicUsize::new(0);
    let mut found = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads().max(1).min(paths.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut found = Found::default();
                    while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
                        found.read(out, path);
                    }
                    found
                })
            })
            .collect();
        let mut found = Found::default();
        for worker in workers {
            found.merge(worker.join().unwrap());
        }
        found
    });

    for error in found.skipped_inputs {
        eprintln!("skipped {error}");
    }
    for error in &found.write_errors {
        eprintln!("could not save {error}");
    }
    let write_report = |name: &str, bytes: &[u8]| {
        let path = out.join(name);
        write_atomic(&path, bytes, true).map_err(|e| format!("{}: {e}", path.display()))
    };
    found.index.sort();
    let mut index = Vec::new();
    for (hash, arch, source) in &found.index {
        writeln!(index, "{hash}\t{arch}\t{source}")?;
    }
    write_report("index.tsv", &index)?;
    let mut machs = Vec::new();
    for (mach, count) in &found.machs {
        writeln!(machs, "0x{mach:02x}\t{count}")?;
    }
    write_report("machs.tsv", &machs)?;

    let unique: BTreeSet<_> = found.index.iter().map(|(hash, arch, _)| (arch, hash)).collect();
    eprintln!("{} files, {} code objects of known archs ({} unique)", paths.len(), found.index.len(), unique.len());
    match found.write_errors.len() {
        0 => Ok(()),
        1 => Err("failed to save one code object".into()),
        count => Err(format!("failed to save {count} code objects").into()),
    }
}
