//! Changes host library links and restores the original files on failure.

use crate::{Lib, always_replaced, name, walk};
use std::collections::BTreeSet;
use std::fs::{self, File, FileType};
use std::io::{self, ErrorKind};
use std::os::fd::AsRawFd;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

struct Library {
    original: PathBuf,
    backup: PathBuf,
    lib: &'static Lib,
}

fn libraries(dirs: &[PathBuf]) -> Result<Vec<Library>, String> {
    let files =
        walk(dirs, &|p, m| (m.is_file() || m.is_symlink()) && always_replaced().any(|lib| lib.matches(name(p))));
    let mut originals = BTreeSet::new();
    for file in files {
        let original = if name(&file).ends_with(".rocm") { file.with_extension("") } else { file };
        let parent = original.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let parent = parent.canonicalize().map_err(|e| format!("{}: {e}", parent.display()))?;
        originals.insert(parent.join(original.file_name().unwrap()));
    }
    Ok(originals
        .into_iter()
        .map(|original| {
            let lib = always_replaced().find(|lib| lib.matches(name(&original))).unwrap();
            let mut backup = original.clone().into_os_string();
            backup.push(".rocm");
            Library { original, backup: backup.into(), lib }
        })
        .collect())
}

/// Serializes changes in each directory, including when two commands use different roots.
fn lock_dirs(libraries: &[Library]) -> Result<Vec<File>, String> {
    let dirs = libraries.iter().map(|lib| lib.original.parent().unwrap()).collect::<BTreeSet<_>>();
    let mut locks = Vec::with_capacity(dirs.len());
    for dir in dirs {
        let file = File::open(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        loop {
            // SAFETY: `file` owns the descriptor and holds the lock until drop.
            if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0 {
                break;
            }
            let error = io::Error::last_os_error();
            if error.kind() != ErrorKind::Interrupted {
                return Err(format!("{}: {error}", dir.display()));
            }
        }
        locks.push(file);
    }
    Ok(locks)
}

fn file_type(path: &Path) -> Result<Option<FileType>, String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata.file_type())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

impl Library {
    /// `Some(true)` for an original moved aside, `Some(false)` when resuming after an interruption.
    fn save(&self) -> Result<Option<bool>, String> {
        let original = file_type(&self.original)?;
        let backup = file_type(&self.backup)?;
        match (original, backup) {
            (Some(original), None) if original.is_file() => {
                fs::rename(&self.original, &self.backup).map_err(|e| format!("{}: {e}", self.original.display()))?;
                Ok(Some(true))
            }
            (None, Some(backup)) if backup.is_file() => Ok(Some(false)),
            (Some(original), Some(backup)) if original.is_symlink() && backup.is_file() => Ok(None),
            (_, None) => Ok(None),
            (_, Some(_)) => Err(format!("{}: backup already exists", self.backup.display())),
        }
    }

    fn restore(&self) -> Result<(), String> {
        if file_type(&self.original)?.is_some_and(|t| !t.is_symlink()) {
            return Err(format!("{}: restore would replace a file", self.original.display()));
        }
        fs::rename(&self.backup, &self.original).map_err(|e| format!("{}: {e}", self.original.display()))
    }
}

/// Replaces libraries in `dirs` and rolls back files changed by a failed install.
pub fn replace(dirs: &[PathBuf], replacement: impl Fn(&Lib) -> PathBuf) -> Result<Vec<PathBuf>, String> {
    replace_with(dirs, replacement, |target, link| {
        if !target.metadata()?.is_file() {
            return Err(ErrorKind::InvalidInput.into());
        }
        symlink(target, link)
    })
}

fn replace_with(
    dirs: &[PathBuf],
    replacement: impl Fn(&Lib) -> PathBuf,
    link: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<Vec<PathBuf>, String> {
    let libraries = libraries(dirs)?;
    let _locks = lock_dirs(&libraries)?;
    let mut linked = Vec::new();
    let result = (|| {
        for library in &libraries {
            let target = replacement(library.lib);
            if target == library.original {
                continue;
            }
            let Some(moved) = library.save()? else { continue };
            if let Err(error) = link(&target, &library.original) {
                let mut error = format!("{} -> {}: {error}", library.original.display(), target.display());
                if moved && let Err(restore) = library.restore() {
                    error.push_str(&format!("\nrollback: {restore}"));
                }
                return Err(error);
            }
            linked.push((library, moved));
        }
        Ok(())
    })();
    if let Err(mut error) = result {
        for (library, moved) in linked.into_iter().rev() {
            let restore = if moved {
                library.restore()
            } else {
                fs::remove_file(&library.original).map_err(|e| format!("{}: {e}", library.original.display()))
            };
            if let Err(restore) = restore {
                error.push_str(&format!("\nrollback: {restore}"));
            }
        }
        return Err(error);
    }
    Ok(linked.into_iter().map(|(lib, _)| lib.original.clone()).collect())
}

/// Restores saved libraries at their original paths.
pub fn restore(dirs: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let libraries = libraries(dirs)?;
    let _locks = lock_dirs(&libraries)?;
    let mut restored = Vec::new();
    for library in libraries {
        if file_type(&library.backup)?.is_some_and(|t| t.is_file()) {
            library.restore()?;
            restored.push(library.original);
        }
    }
    Ok(restored)
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-cli/install.rs"]
mod tests;
