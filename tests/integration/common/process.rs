//! Helpers of the tests that run programs (zlocm-run, nested `cargo test` runs, compute-sanitizer): each program's
//! standard output and error are captured together and printed (shown by the test harness when the test fails); a
//! program that fails fails the test. Included with `#[path = "common/process.rs"]`.
#![allow(dead_code)]

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

/// The repository's directory.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// Serializes the tests of a binary that use the GPU: each runs whole programs on it (torch, nested test runs), which
/// would contend for its memory and starve each other on a GPU other work shares.
static GPU: Mutex<()> = Mutex::new(());

/// Holds the GPU for the calling test (until the guard drops).
pub fn gpu() -> MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs `cmd` with no standard input: its standard output and error together, and whether it succeeded. Prints the
/// time it took.
pub fn output(what: &str, mut cmd: Command) -> (bool, String) {
    let start = Instant::now();
    let (mut r, w) = std::io::pipe().unwrap();
    cmd.stdin(Stdio::null()).stdout(w.try_clone().unwrap()).stderr(w);
    let mut child = cmd.spawn().unwrap_or_else(|e| panic!("{what}: cannot run {:?}: {e}", cmd.get_program()));
    // The writing ends are the child's alone, so the read ends with its output.
    drop(cmd);
    let mut out = Vec::new();
    r.read_to_end(&mut out).unwrap();
    let status = child.wait().unwrap();
    println!("{what}: {status} in {:.1} s", start.elapsed().as_secs_f64());
    (status.success(), String::from_utf8_lossy(&out).into_owned())
}

/// Runs `cmd` (see `output`), printing its output; fails the test when it fails.
#[track_caller]
pub fn run(what: &str, cmd: Command) -> String {
    let (ok, out) = output(what, cmd);
    print!("{out}");
    assert!(ok, "{what} failed (its output above)");
    out
}

/// The cargo running the tests (`CARGO`), for nested runs, from the repository.
pub fn cargo() -> Command {
    let mut cmd = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cmd.current_dir(root());
    cmd
}

/// The first of `names` (commands on the path, or paths) that exists, as a path.
pub fn find_program(names: &[&str]) -> Option<PathBuf> {
    names.iter().find_map(|n| {
        if n.contains('/') {
            return Path::new(n).is_file().then(|| PathBuf::from(n));
        }
        std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(n)).find(|p| p.is_file())
    })
}

/// Fails the test unless this machine has an NVIDIA GPU (`nvidia-smi -L` lists one).
pub fn require_gpu() {
    let ok = Command::new("nvidia-smi").arg("-L").output().is_ok_and(|o| o.status.success() && !o.stdout.is_empty());
    assert!(ok, "no NVIDIA GPU: `nvidia-smi -L` lists none (this test runs on an NVIDIA GPU and its driver)");
}
