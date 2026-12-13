use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "zlocm-install-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn replacement(lib: &Lib) -> PathBuf {
    Path::new("/test/zlocm").join(lib.soname)
}

#[test]
fn failure_restores_both_the_current_file_and_earlier_replacements() {
    let temp = Temp::new();
    let dir = &temp.0;
    let paths = [dir.join("libamdhip64.so.7"), dir.join("librccl.so.1")];
    for path in &paths {
        fs::write(path, name(path)).unwrap();
    }
    let roots = std::slice::from_ref(dir);
    let err = replace_with(roots, replacement, |target, link| {
        if link == paths[1] { Err(ErrorKind::PermissionDenied.into()) } else { symlink(target, link) }
    })
    .unwrap_err();
    assert!(err.contains("librccl.so.1"));
    for path in &paths {
        assert_eq!(fs::read_to_string(path).unwrap(), name(path));
        assert!(!dir.join(format!("{}.rocm", name(path))).exists());
    }
    let built = dir.join("zlocm");
    fs::create_dir(&built).unwrap();
    for path in &paths {
        fs::write(built.join(name(path)), b"replacement").unwrap();
    }
    assert_eq!(replace(roots, |lib| built.join(lib.soname)).unwrap(), paths);
    assert!(replace(roots, |lib| built.join(lib.soname)).unwrap().is_empty());
    for path in &paths {
        assert_eq!(fs::read_link(path).unwrap(), built.join(name(path)));
    }
    assert_eq!(restore(roots).unwrap(), paths);
    for path in &paths {
        assert_eq!(fs::read_to_string(path).unwrap(), name(path));
    }
}

#[test]
fn resumes_with_an_intact_backup_and_preserves_conflicting_files() {
    let temp = Temp::new();
    let dir = &temp.0;
    let path = dir.join("libamdhip64.so.7");
    let backup = dir.join("libamdhip64.so.7.rocm");
    fs::write(&backup, "original").unwrap();
    let roots = std::slice::from_ref(dir);
    let built = dir.join("zlocm");
    fs::create_dir(&built).unwrap();
    fs::write(built.join(name(&path)), b"replacement").unwrap();
    assert_eq!(replace(roots, |lib| built.join(lib.soname)).unwrap(), std::slice::from_ref(&path));
    assert_eq!(restore(roots).unwrap(), std::slice::from_ref(&path));
    fs::write(&backup, "existing backup").unwrap();
    assert!(replace(roots, |lib| built.join(lib.soname)).unwrap_err().contains("backup already exists"));
    assert!(restore(roots).unwrap_err().contains("restore would replace a file"));
    assert_eq!(fs::read_to_string(&backup).unwrap(), "existing backup");
    assert_eq!(fs::read_to_string(&path).unwrap(), "original");
}

#[test]
fn failed_restore_rolls_back_installed_and_interrupted_paths() {
    let temp = Temp::new();
    let dir = &temp.0;
    let names = ["libamdhip64.so.7", "libhiprtc.so.7", "librccl.so.1"];
    let originals = names.map(|name| dir.join(name));
    let backups = names.map(|name| dir.join(format!("{name}.rocm")));
    for (backup, name) in backups.iter().zip(names) {
        fs::write(backup, name).unwrap();
    }
    let target = Path::new("../staged/libamdhip64.so.7");
    symlink(target, &originals[0]).unwrap();
    let roots = std::slice::from_ref(dir);
    let error = restore_with(roots, |library| {
        if library.original == originals[2] {
            assert!(originals[..2].iter().all(|path| !path.is_symlink() && path.is_file()));
            Err("injected restore error".into())
        } else {
            library.restore()
        }
    })
    .unwrap_err();
    assert_eq!(error, "injected restore error");
    assert_eq!(fs::read_link(&originals[0]).unwrap(), target);
    for path in &originals[1..] {
        assert_eq!(file_type(path).unwrap(), None);
    }
    for (backup, name) in backups.iter().zip(names) {
        assert_eq!(fs::read_to_string(backup).unwrap(), name);
    }
    assert_eq!(restore(roots).unwrap(), originals);
    for (original, name) in originals.iter().zip(names) {
        assert_eq!(fs::read_to_string(original).unwrap(), name);
    }
}
