//! Installs and restores a versioned HIP library in a fresh Python environment.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Temp(PathBuf);

impl Temp {
    fn new(case: &str) -> Self {
        let path = std::env::temp_dir().join(format!("zlocm-cli-install-{}-{case}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(command: &mut Command) -> String {
    let out = command.output().unwrap();
    assert!(
        out.status.success(),
        "{command:?}: {}\n{}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn library(root: &Path, target: &Path, version: u32, abi: &str) {
    let source = format!("int hipRuntimeGetVersion(int *out) {{ *out = {version}; return 0; }}\n");
    let versions = format!("{abi} {{ global: hipRuntimeGetVersion; local: *; }};\n");
    compile_hip_library(root, target, &source, (!abi.is_empty()).then_some(versions.as_str()));
}

fn compile_hip_library(root: &Path, target: &Path, source: &str, versions: Option<&str>) {
    let code = root.join("shim.c");
    fs::write(&code, source).unwrap();
    let mut compiler = Command::new("cc");
    compiler.args(["-shared", "-fPIC", "-Wl,-soname,libamdhip64.so.7"]);
    if let Some(versions) = versions {
        let map = root.join("exports.map");
        fs::write(&map, versions).unwrap();
        compiler.arg(format!("-Wl,--version-script={}", map.display()));
    }
    run(compiler.arg(code).arg("-o").arg(target));
}

#[test]
fn compatibility_check_requires_versioned_half_conversion_symbols() {
    let root = Temp::new("half-conversions");
    let reference = root.0.join("libamdhip64.so.7");
    let staged = root.0.join("zlocm");
    fs::create_dir(&staged).unwrap();
    let replacement = staged.join("libamdhip64.so.7");
    let source = "unsigned short __gnu_f2h_ieee(float x) { return 0; }
                  float __gnu_h2f_ieee(unsigned short x) { return 0; }";
    let versions = "hip_4.2 { global: __gnu_f2h_ieee; __gnu_h2f_ieee; local: *; };";
    compile_hip_library(&root.0, &reference, source, Some(versions));
    compile_hip_library(&root.0, &replacement, source, None);

    let check = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_zlocm-check-compat"));
        command.arg("--replacement-dir").arg(&staged).arg(&reference);
        command
    };
    let result = check().output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    let report = String::from_utf8(result.stdout).unwrap();
    assert!(report.contains("__gnu_f2h_ieee hip_4.2"));
    assert!(report.contains("__gnu_h2f_ieee hip_4.2"));

    compile_hip_library(&root.0, &replacement, source, Some(versions));
    assert!(run(&mut check()).contains("ok, 2 symbols"));
}

#[test]
fn installed_library_loads_with_the_original_abi_and_undo_restores_it() {
    let root = Temp::new("venv");
    let env = root.0.join("env");
    run(Command::new("python3").args(["-m", "venv", "--without-pip"]).arg(&env));
    let original = env.join("lib/libamdhip64.so.7");
    let staged = root.0.join("zlocm");
    fs::create_dir(&staged).unwrap();
    let replacement = staged.join("libamdhip64.so.7");
    library(&root.0, &original, 702, "hip_7.2");
    library(&root.0, &replacement, 703, "hip_7.1");
    let check = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_zlocm-check-compat"));
        command.arg("--replacement-dir").arg(&staged).arg(&env);
        command
    };
    let wrong = check().output().unwrap();
    assert!(!wrong.status.success());
    assert!(String::from_utf8_lossy(&wrong.stdout).contains("hipRuntimeGetVersion hip_7.2"));
    library(&root.0, &replacement, 703, "hip_7.2");
    let install = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_zlocm-install"));
        command.arg("--replacement-dir").arg(&staged).arg(&env);
        command
    };
    // The first replacement succeeds before the second one encounters a missing staged library.
    let rccl = env.join("lib/librccl.so.1");
    fs::write(&rccl, b"original librccl").unwrap();
    let failed = install().output().unwrap();
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("librccl.so.1"));
    assert!(!original.is_symlink());
    assert!(!original.with_extension("7.rocm").exists());
    assert_eq!(fs::read(&rccl).unwrap(), b"original librccl");
    fs::remove_file(rccl).unwrap();
    let check_process = |expected: u32, expected_path: &Path, backend: &str| {
        let mut process = Command::new(env.join("bin/python"))
            .arg("-c")
            .arg(concat!(
                "import ctypes, sys; lib = ctypes.CDLL(sys.argv[1]); value = ctypes.c_int(); ",
                "assert lib.hipRuntimeGetVersion(ctypes.byref(value)) == 0; ",
                "assert value.value == int(sys.argv[2]); print(value.value, flush=True); sys.stdin.read()"
            ))
            .arg(&original)
            .arg(expected.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::{BufRead, BufReader};
        let mut value = String::new();
        BufReader::new(process.stdout.take().unwrap()).read_line(&mut value).unwrap();
        let report = Command::new(env!("CARGO_BIN_EXE_zlocm-diagnose")).arg(process.id().to_string()).output();
        drop(process.stdin.take());
        assert!(process.wait().unwrap().success());
        assert_eq!(value.trim(), expected.to_string());
        let report = report.unwrap();
        assert!(report.status.success(), "{}", String::from_utf8_lossy(&report.stderr));
        assert!(
            String::from_utf8_lossy(&report.stdout)
                .contains(&format!("libamdhip64.so.7\t{}\t{backend}", expected_path.display()))
        );
    };
    assert!(run(&mut check()).contains("ok, 1 symbols"));
    check_process(702, &original, "ROCm library");
    run(&mut install());
    assert!(run(&mut check()).contains("ok, 1 symbols"));
    check_process(703, &replacement, "ZLOCm replacement");
    let undo = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_zlocm-install"));
        command.arg("--undo").arg(&env);
        command
    };
    let conflict = env.join("lib/librccl.so.1");
    let saved = env.join("lib/librccl.so.1.rocm");
    fs::write(&saved, b"original librccl").unwrap();
    fs::write(&conflict, b"new librccl").unwrap();
    let failed_undo = undo().output().unwrap();
    assert!(!failed_undo.status.success());
    assert!(String::from_utf8_lossy(&failed_undo.stderr).contains("restore would replace a file"));
    assert_eq!(fs::read_link(&original).unwrap(), replacement);
    assert_eq!(fs::read(&conflict).unwrap(), b"new librccl");
    assert_eq!(fs::read(&saved).unwrap(), b"original librccl");
    fs::remove_file(&conflict).unwrap();
    run(&mut undo());
    assert_eq!(fs::read(&conflict).unwrap(), b"original librccl");
    fs::remove_file(conflict).unwrap();
    check_process(702, &original, "ROCm library");

    // An unversioned consumer can also resolve a default-versioned symbol from the replacement.
    library(&root.0, &original, 702, "");
    assert!(run(&mut check()).contains("ok, 1 symbols"));
    run(&mut install());
    check_process(703, &replacement, "ZLOCm replacement");
}

#[test]
fn interrupted_install_can_be_checked_and_recovered_by_library_path() {
    let root = Temp::new("interrupted");
    let original = root.0.join("libamdhip64.so.7");
    let saved = root.0.join("libamdhip64.so.7.rocm");
    let staged = Temp::new("staged");
    let replacement = staged.0.join("libamdhip64.so.7");
    library(&root.0, &original, 702, "hip_7.2");
    library(&root.0, &replacement, 703, "hip_7.1");
    let original_contents = fs::read(&original).unwrap();
    fs::rename(&original, &saved).unwrap();

    let check = |input: &Path| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_zlocm-check-compat"));
        command.arg("--replacement-dir").arg(&staged.0).arg(input);
        command
    };
    let empty = check(&root.0.join("missing")).output().unwrap();
    assert!(!empty.status.success());
    assert!(String::from_utf8_lossy(&empty.stderr).contains("no ROCm library files found"));
    for input in [&root.0, &original, &saved] {
        let result = check(input).output().unwrap();
        assert!(!result.status.success(), "false success for {}", input.display());
        assert!(String::from_utf8_lossy(&result.stdout).contains("hipRuntimeGetVersion hip_7.2"));
    }
    library(&root.0, &replacement, 703, "hip_7.2");
    assert_eq!(run(&mut check(&original)).matches("ok, 1 symbols").count(), 1);
    run(Command::new(env!("CARGO_BIN_EXE_zlocm-install")).arg("--replacement-dir").arg(&staged.0).arg(&original));
    assert_eq!(fs::read_link(&original).unwrap(), replacement);
    assert_eq!(run(&mut check(&root.0)).matches("ok, 1 symbols").count(), 1);

    fs::remove_file(&original).unwrap();
    run(Command::new(env!("CARGO_BIN_EXE_zlocm-install")).arg("--undo").arg(&original));
    assert_eq!(fs::read(&original).unwrap(), original_contents);
    assert!(!saved.exists());
}
