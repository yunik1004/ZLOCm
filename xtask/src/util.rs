//! What the commands share: paths, files, regular expressions, an insertion-ordered map, rustfmt and docker.

use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// Prints `msg` and exits with status 1.
pub fn die(msg: &str) -> ! {
    eprintln!("xtask: {msg}");
    std::process::exit(1)
}

/// The repository's root directory.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask lies in the repository").to_path_buf()
}

pub fn read(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    std::fs::read_to_string(path).unwrap_or_else(|e| die(&format!("{}: {e}", path.display())))
}

pub fn write(path: impl AsRef<Path>, text: &str) {
    let path = path.as_ref();
    std::fs::write(path, text).unwrap_or_else(|e| die(&format!("{}: {e}", path.display())))
}

/// The regular expression `pattern` (a constant of the program: one that does not compile is a bug), compiled once.
pub fn re(pattern: &str) -> Regex {
    static CACHE: Mutex<Option<HashMap<String, Regex>>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .get_or_insert_with(HashMap::new)
        .entry(pattern.to_string())
        .or_insert_with(|| Regex::new(pattern).unwrap_or_else(|e| panic!("{pattern}: {e}")))
        .clone()
}

/// The files of `dir` ending in `ext` (".rs"), sorted by name; none when `dir` does not exist.
pub fn files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(ext)))
        .collect();
    out.sort();
    out
}

/// The name of the file `path`.
pub fn file_name(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

/// The symbols of an export list (crates/CRATE/exports-NAME.txt): its lines, trimmed, but empty and `#` ones.
pub fn exports(path: impl AsRef<Path>) -> Vec<String> {
    read(path).lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| l.trim().to_string()).collect()
}

/// Whitespace runs as one space, the ends trimmed.
pub fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Formats `files` with rustfmt (the repository's rustfmt.toml), edition 2024, and `extra` arguments.
pub fn rustfmt(files: &[PathBuf], extra: &[&str]) {
    let status = Command::new("rustfmt")
        .args(["--edition", "2024"])
        .args(extra)
        .args(files)
        .status()
        .unwrap_or_else(|e| die(&format!("rustfmt: {e}")));
    if !status.success() {
        die("rustfmt failed");
    }
}

/// The ROCm image: the argument, or $ZLOCM_IMAGE.
pub fn image(args: &[&str]) -> String {
    match args.first() {
        Some(i) => i.to_string(),
        None => std::env::var("ZLOCM_IMAGE")
            .ok()
            .filter(|i| !i.is_empty())
            .unwrap_or_else(|| die("give a ROCm image as the argument or in ZLOCM_IMAGE")),
    }
}

/// `uid:gid` of this process, for files a container writes into the repository.
pub fn owner() -> String {
    let id = |flag: &str| {
        let out = Command::new("id").arg(flag).output().unwrap_or_else(|e| die(&format!("id: {e}")));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    format!("{}:{}", id("-u"), id("-g"))
}

/// Runs `cmd`, dying when it cannot start or fails.
pub fn run(cmd: &mut Command) {
    let status = cmd.status().unwrap_or_else(|e| die(&format!("{cmd:?}: {e}")));
    if !status.success() {
        die(&format!("{:?} failed ({status})", cmd.get_program()));
    }
}

/// A map that keeps the order its keys were first inserted in (a Python dict): inserting a key again replaces its
/// value in place.
#[derive(Debug, Clone)]
pub struct OrdMap<K, V> {
    entries: Vec<(K, V)>,
    index: HashMap<K, usize>,
}

impl<K: std::hash::Hash + Eq + Clone, V> Default for OrdMap<K, V> {
    fn default() -> Self {
        OrdMap { entries: Vec::new(), index: HashMap::new() }
    }
}

impl<K: std::hash::Hash + Eq + Clone, V> OrdMap<K, V> {
    pub fn insert(&mut self, k: K, v: V) {
        match self.index.get(&k) {
            Some(&i) => self.entries[i].1 = v,
            None => {
                self.index.insert(k.clone(), self.entries.len());
                self.entries.push((k, v));
            }
        }
    }

    /// Inserts `v` only when `k` is not there yet.
    pub fn set_default(&mut self, k: K, v: V) {
        if !self.index.contains_key(&k) {
            self.insert(k, v);
        }
    }

    pub fn get<Q: std::hash::Hash + Eq + ?Sized>(&self, k: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
    {
        self.index.get(k).map(|&i| &self.entries[i].1)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.iter().map(|(k, _)| k)
    }
}
