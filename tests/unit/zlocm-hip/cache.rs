//! Unit tests of `zlocm-hip/src/cache.rs`, compiled as its `tests` module (private items in reach).

use super::*;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};

/// The key is the same in every build (FNV-1a, not the standard library's hasher), so a cache outlives rebuilds;
/// and it changes with the PTX, the target and the driver.
#[test]
fn keys_are_stable_and_distinct() {
    assert_eq!(fnv128(&[]), 0x6c62272e07bb014262b821756295c58d);
    assert_eq!(fnv128(&[b"a"]), fnv128(&[b"a"]));
    assert_ne!(fnv128(&[b"ab", b""]), fnv128(&[b"a", b"b"]));
    let k = key(".version 8.0", 86, 13010);
    assert_eq!(k.len(), 32);
    assert_ne!(k, key(".version 8.0 ", 86, 13010));
    assert_ne!(k, key(".version 8.0", 89, 13010));
    assert_ne!(k, key(".version 8.0", 86, 13020));
}

/// A function's object is keyed by its PTX, the target and nvPTXCompiler's version, apart from every cubin's key.
#[test]
fn object_keys_are_distinct() {
    let k = object_key(".version 8.0", 86, (13, 1));
    assert_eq!(k, object_key(".version 8.0", 86, (13, 1)));
    assert_ne!(k, object_key(".version 8.0", 86, (13, 2)));
    assert_ne!(k, object_key(".version 8.0", 89, (13, 1)));
    assert_ne!(k, key(".version 8.0", 86, 13010));
}

#[test]
fn processes_publish_complete_entries_and_ignore_interrupted_writes() {
    const CHILD: &str = "ZLOCM_CACHE_TEST_WRITER";
    let name = format!("{}.cubin", key(".version 8.0", 86, 13010));
    if let Some(dir) = std::env::var_os(CHILD) {
        let dir = Path::new(&dir);
        if std::env::var_os("ZLOCM_CACHE_TEST_INTERRUPT").is_some() {
            let (_, mut file) = temp_entry(dir, &name).unwrap();
            file.write_all(CACHE_MAGIC).unwrap();
            println!("partial entry written");
            std::io::stdin().read_exact(&mut [0]).unwrap();
            return;
        }
        let payload = vec![std::process::id() as u8; 256 * 1024];
        for _ in 0..8 {
            write_entry(dir, &name, &payload).unwrap();
        }
        return;
    }

    let dir = std::env::temp_dir().join(format!("zlocm-cache-tests-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let child = || {
        let mut child = Command::new(std::env::current_exe().unwrap());
        child.args([
            "--exact",
            "cache::tests::processes_publish_complete_entries_and_ignore_interrupted_writes",
            "--nocapture",
        ]);
        child.env(CHILD, &dir);
        child
    };
    let mut interrupted =
        child().env("ZLOCM_CACHE_TEST_INTERRUPT", "1").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let saw_partial =
        BufReader::new(interrupted.stdout.take().unwrap()).lines().any(|line| line.unwrap() == "partial entry written");
    assert!(saw_partial);
    interrupted.kill().unwrap();
    assert!(!interrupted.wait().unwrap().success());
    assert!(read_entry(&dir, &name).is_none());
    let mut one = child().spawn().unwrap();
    let mut two = child().spawn().unwrap();
    assert!(one.wait().unwrap().success());
    assert!(two.wait().unwrap().success());
    let result = read_entry(&dir, &name).unwrap();
    assert!(result == vec![one.id() as u8; 256 * 1024] || result == vec![two.id() as u8; 256 * 1024]);
    let next_driver = format!("{}.cubin", key(".version 8.0", 86, 13020));
    assert!(read_entry(&dir, &next_driver).is_none());
    std::fs::OpenOptions::new().write(true).open(dir.join(&name)).unwrap().set_len(80).unwrap();
    assert!(read_entry(&dir, &name).is_none());
    write_entry(&dir, &name, &result).unwrap();
    assert_eq!(read_entry(&dir, &name).unwrap(), result);
    std::fs::remove_dir_all(dir).unwrap();
}
