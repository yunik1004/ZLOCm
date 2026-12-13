//! What zlocm's programs share: building zlocm's libraries and placing them under their sonames in `target/zlocm`,
//! and finding the copies of ROCm's libraries under a directory.

use std::path::{Path, PathBuf};
use std::process::Command;
pub use zlocm_libs::{Kind, LIBS, Lib, lib_of, root};

pub mod install;

/// zlocm's build: each library of `LIBS` and nvPTXCompiler (when the CUDA toolkit has it) under its soname in
/// `target/zlocm`, and the release builds of `rocminfo` and `offload-arch` (static, `STATIC_TARGET`).
pub struct Built {
    /// `target/zlocm`.
    pub dir: PathBuf,
    /// `target/zlocm/libnvptxcompiler.so`, when the CUDA toolkit has nvPTXCompiler.
    pub ptxcompiler: Option<PathBuf>,
    pub rocminfo: PathBuf,
    pub offload_arch: PathBuf,
    /// `target/zlocm/rocm`: ROCm 7.2.4's own librocfft (`librocfft.so.0`), its kernel cache
    /// (`rocfft/rocfft_kernel_cache.db`) and licence, which zlocm's librocfft runs beside itself (`rocm_rocfft`); and
    /// ROCm 7.2.4's own librocBLAS and libhipBLASLt with their gfx950 Tensile libraries, which zlocm's librocblas and
    /// libhipblaslt run beside themselves (`rocm_blas`).
    pub rocm: PathBuf,
}

impl Built {
    /// zlocm's build of `lib`: `target/zlocm/SONAME`.
    pub fn lib(&self, lib: &Lib) -> PathBuf {
        self.dir.join(lib.soname)
    }
}

/// The cargo to build with: the one running this program (`CARGO`) or the path's.
fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

/// The value of `key` in a line of JSON when it is a string (cargo's messages: no escapes in the values read here).
fn json_str<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = &line[line.find(&format!("\"{key}\":\""))? + key.len() + 4..];
    Some(&rest[..rest.find('"')?])
}

/// Builds zlocm's libraries (zlocm-so) and programs (zlocm-cli) with `cargo build --release`, and places each
/// library under its soname in `target/zlocm` (a copy, replaced only when the build changed). Fails with cargo's
/// output.
pub fn build() -> Result<Built, String> {
    let out = cargo()
        .args(["build", "--release", "-q", "--message-format=json", "-p", "zlocm-so", "-p", "zlocm-cli"])
        .current_dir(root())
        .output()
        .map_err(|e| format!("cargo: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        let errors: Vec<&str> = stdout.lines().filter_map(|l| json_str(l, "rendered")).collect();
        return Err(format!(
            "cargo build --release -p zlocm-so -p zlocm-cli failed:\n{}{}",
            errors.join("\n").replace("\\n", "\n"),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    // Each binary target's file, by name.
    let exe = |name: &str| -> Result<PathBuf, String> {
        stdout
            .lines()
            .filter(|l| l.contains("\"reason\":\"compiler-artifact\""))
            .find(|l| json_str(l, "name") == Some(name) && json_str(l, "executable").is_some())
            .and_then(|l| json_str(l, "executable"))
            .map(PathBuf::from)
            .ok_or_else(|| format!("cargo built no {name}"))
    };
    let hip = exe("libamdhip64")?;
    let dir = hip.parent().and_then(Path::parent).ok_or("no target directory")?.join("zlocm");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for lib in LIBS {
        place(&exe(lib.build_target())?, &dir.join(lib.soname))?;
    }
    // zlocm-so's build script links nvPTXCompiler in its output directory.
    let ptxcompiler = match stdout
        .lines()
        .filter(|l| l.contains("\"reason\":\"build-script-executed\"") && l.contains("/crates/zlocm-so#"))
        .find_map(|l| json_str(l, "out_dir"))
        .map(|d| Path::new(d).join("libnvptxcompiler.so"))
    {
        Some(from) if from.is_file() => {
            let to = dir.join("libnvptxcompiler.so");
            place(&from, &to)?;
            Some(to)
        }
        _ => None,
    };
    let (rocminfo, offload_arch) = build_static()?;
    let rocm = dir.join("rocm");
    rocm_rocfft(&rocm)?;
    rocm_blas(&rocm)?;
    Ok(Built { dir, ptxcompiler, rocminfo, offload_arch, rocm })
}

/// A ROCm package zlocm takes files from: downloaded once into zlocm's cache and checked against pinned
/// SHA-256s.
pub struct Package {
    /// What it is, for messages.
    pub what: &'static str,
    /// The package's URL in AMD's repository.
    pub deb: &'static str,
    /// The package's SHA-256.
    pub sha256: &'static str,
    /// Its size, for messages.
    pub size: &'static str,
    /// The environment variable naming a local copy of the package.
    pub env: &'static str,
    /// Why zlocm needs it, for messages.
    pub why: &'static str,
    /// The files taken from it (in the package, their place in the cache and in the destination, their SHA-256 or
    /// "" for a licence or directory). A package path with a `*` in its file name takes every file of that directory it matches
    /// (`*` any characters), into the directory its place names; the package's own SHA-256 stands for them.
    pub files: &'static [(&'static str, &'static str, &'static str)],
}

/// ROCm 7.2.4's rocFFT package (MIT): zlocm's librocfft runs this librocfft beside its own plans (zlocm-fft's
/// `real.rs`), so that half precision, layouts cuFFT cannot address, callbacks, work buffer sizes and the kernel
/// logging layers are rocFFT's own. Its files go to `target/zlocm/rocm`.
pub const ROCFFT: Package = Package {
    what: "ROCm 7.2.4's librocfft",
    deb: "https://repo.radeon.com/rocm/apt/7.2.4/pool/main/r/rocfft/rocfft_1.0.36.70204-93~24.04_amd64.deb",
    sha256: "f152a7dd1b4e5e0d29677c9c2cdcae82c742f9b9f991d9caedbcca03bd14016d",
    size: "100 MB",
    env: "ZLOCM_ROCFFT_DEB",
    why: "zlocm's librocfft makes its plans with it",
    files: &[
        (
            "opt/rocm-7.2.4/lib/librocfft.so.0.1.70204",
            "librocfft.so.0",
            "192c839a9a1b6b964f77691aae4d56ad9a067bf5576e84f4a6594488c4520121",
        ),
        (
            "opt/rocm-7.2.4/lib/rocfft/rocfft_kernel_cache.db",
            "rocfft/rocfft_kernel_cache.db",
            "86205c15f136529b1b6b348130b08acd1f7ae1a4759dfa123b3fe9f4bcc0cfbd",
        ),
        ("opt/rocm-7.2.4/share/doc/rocfft/LICENSE.md", "LICENSE.md", ""),
    ],
};

/// ROCm 7.2.4's code object manager package (NCSA): libamd_comgr.so.3, which zlocm's libhiprtc compiles with. The
/// ROCm container has its own; zlocm-fft's host tests take this one, for the kernels ROCm's librocfft compiles.
pub const COMGR: Package = Package {
    what: "ROCm 7.2.4's libamd_comgr",
    deb: "https://repo.radeon.com/rocm/apt/7.2.4/pool/main/c/comgr/comgr_3.0.0.70204-93~24.04_amd64.deb",
    sha256: "02951341120d23ebf34b066a84ab172e4813cba4a601f910545c6658989bee87",
    size: "58 MB",
    env: "ZLOCM_COMGR_DEB",
    why: "zlocm's libhiprtc compiles the kernels ROCm's librocfft builds with it",
    files: &[
        (
            "opt/rocm-7.2.4/lib/libamd_comgr.so.3.0.0",
            "libamd_comgr.so.3",
            "f893a0e750947d11c5ee8d77c7ae6de80d5c04b4f4c31ba3ff4d2df6de4bff79",
        ),
        ("opt/rocm-7.2.4/share/doc/amd_comgr/LICENSE.txt", "LICENSE-comgr.txt", ""),
    ],
};

/// ROCm 7.2.4's HIP runtime package (MIT), for libhiprtc-builtins.so.7: the HIP headers zlocm's libhiprtc compiles
/// with. As `COMGR`, for zlocm-fft's host tests.
pub const HIP_RUNTIME: Package = Package {
    what: "ROCm 7.2.4's libhiprtc-builtins",
    deb: "https://repo.radeon.com/rocm/apt/7.2.4/pool/main/h/hip-runtime-amd/hip-runtime-amd_7.2.53211.70204-93~24.04_amd64.deb",
    sha256: "70961d0f79708148a54f23bdde2ebab5c389d5ab4373170d8df94f3e54d87a0b",
    size: "13 MB",
    env: "ZLOCM_HIP_RUNTIME_DEB",
    why: "zlocm's libhiprtc compiles the kernels ROCm's librocfft builds with its headers",
    files: &[
        (
            "opt/rocm-7.2.4/lib/libhiprtc-builtins.so.7.2.70204",
            "libhiprtc-builtins.so.7",
            "628951d9b5e45de16098b3515757dfcd18ade7db20f75173399fb3a4bb08685d",
        ),
        ("opt/rocm-7.2.4/share/doc/hip/LICENSE.md", "LICENSE-hip.md", ""),
    ],
};

/// ROCm 7.2.4's rocBLAS package (MIT): zlocm's librocblas runs this librocblas beside itself (zlocm-rocblas's
/// `real.rs`), for Tensile's solution indices and selection and, with `ZLOCM_TENSILE=1`, its GEMMs on Tensile's
/// own gfx950 kernels (translated). Its gfx950 Tensile libraries (code objects and solution tables) and the
/// architecture-independent fallback tables are taken; 7.2.4 has none for gfx1250.
pub const ROCBLAS: Package = Package {
    what: "ROCm 7.2.4's librocblas",
    deb: "https://repo.radeon.com/rocm/apt/7.2.4/pool/main/r/rocblas/rocblas_5.2.0.70204-93~24.04_amd64.deb",
    sha256: "7e935af7eedd834da9f227ac1a3f2086d1190e6f1f697ab76a38d8e707f0d95b",
    size: "165 MB",
    env: "ZLOCM_ROCBLAS_DEB",
    why: "zlocm's librocblas takes Tensile's solutions from it",
    files: &[
        (
            "opt/rocm-7.2.4/lib/librocblas.so.5.2.70204",
            "amd/librocblas.so.5.2.70204",
            "3f0e5b227d6cf340ac94b08c3061429064f58e18ef62c883bbb543248e1e814b",
        ),
        ("opt/rocm-7.2.4/lib/rocblas/library/*gfx950*", "rocblas/library/", ""),
        ("opt/rocm-7.2.4/lib/rocblas/library/*fallback.dat", "rocblas/library/", ""),
        ("opt/rocm-7.2.4/share/doc/rocblas/LICENSE.md", "LICENSE-rocblas.md", ""),
    ],
};

/// ROCm 7.2.4's hipBLASLt package (MIT): zlocm's libhipblaslt runs this libhipblaslt beside itself (zlocm-blas's
/// `real.rs`), for TensileLite's heuristics, solution indices and tuning answers and, with `ZLOCM_TENSILE=1`, its
/// products on its own gfx950 kernels (translated); ROCm's librocblas uses it too. Its librocroller and gfx950
/// libraries are taken (7.2.4 has none for gfx1250).
pub const HIPBLASLT: Package = Package {
    what: "ROCm 7.2.4's libhipblaslt",
    deb: "https://repo.radeon.com/rocm/apt/7.2.4/pool/main/h/hipblaslt/hipblaslt_1.2.2.70204-93~24.04_amd64.deb",
    sha256: "b080afa232f83b54033fa2214c7ead64c5dfc956537818c32366c72f99d735fc",
    size: "1.6 GB",
    env: "ZLOCM_HIPBLASLT_DEB",
    why: "zlocm's libhipblaslt and librocblas take TensileLite's solutions from it",
    files: &[
        (
            "opt/rocm-7.2.4/lib/libhipblaslt.so.1.2.70204",
            "amd/libhipblaslt.so.1.2.70204",
            "4c89a592944beafe388d21cd491c654820baba3d0c12d35fb8fe7020722bb950",
        ),
        (
            "opt/rocm-7.2.4/lib/librocroller.so.1.0.0",
            "librocroller.so.1",
            "cbbd056b2ebb0581a1ded7af6f798767716ff5b6af0eac30bf714975a77151bf",
        ),
        ("opt/rocm-7.2.4/lib/hipblaslt/library/*gfx950*", "hipblaslt/library/", ""),
        // Which library file holds each solution index (TensileLite's `initLibraryMapping`).
        (
            "opt/rocm-7.2.4/lib/hipblaslt/library/TensileLiteLibrary_lazy_Mapping.dat",
            "hipblaslt/library/TensileLiteLibrary_lazy_Mapping.dat",
            "e05883c9f7403bdeba1fdce2c25cf67ba80953a34de620de4a7803017c644a81",
        ),
        ("opt/rocm-7.2.4/share/doc/hipblaslt/LICENSE.md", "LICENSE-hipblaslt.md", ""),
    ],
};

/// ROCm 7.2.4's ROCTracer package (MIT), for libroctx64.so.4, which ROCm's libhipblaslt needs.
pub const ROCTRACER: Package = Package {
    what: "ROCm 7.2.4's libroctx64",
    deb: "https://repo.radeon.com/rocm/apt/7.2.4/pool/main/r/roctracer/roctracer_4.1.70204.70204-93~24.04_amd64.deb",
    sha256: "cd4dd25b7776cad6024569a12752b5cd555f343b91e656327bcdf7462ee86ad0",
    size: "1 MB",
    env: "ZLOCM_ROCTRACER_DEB",
    why: "ROCm's libhipblaslt, which zlocm's libhipblaslt and librocblas run, needs it",
    files: &[
        (
            "opt/rocm-7.2.4/lib/libroctx64.so.4.1.70204",
            "libroctx64.so.4",
            "22bbc6946fdf5d7d8b1755cbd738c42a63f3795d18ac3ed1285b09cc772dee17",
        ),
        ("opt/rocm-7.2.4/share/doc/roctracer/LICENSE.md", "LICENSE-roctracer.md", ""),
    ],
};

/// ROCm 7.14.1's rocSHMEM 3.5.0 bitcode for the architectures ZLOCm translates.
const ROCSHMEM_DEVICE: Package = Package {
    what: "ROCm 7.14.1's rocSHMEM device library",
    deb: "https://repo.amd.com/rocm/packages-multi-arch/ubuntu2404/pool/main/amdrocm-rocshmem7.14_7.14.1-0_amd64.deb",
    sha256: "7d1bdd0cf6a3658eef6a0dd6b37f018266343dda427f564dfb027387943a1078",
    size: "36 MB",
    env: "ZLOCM_ROCSHMEM_DEB",
    why: "Triton links its rocSHMEM device calls with this bitcode",
    files: &[
        (
            "opt/rocm/core-7.14/lib/librocshmem_device_gfx950.bc",
            "librocshmem_device_gfx950.bc",
            "62a08a30bf8ebc06a55d2a752f48c69ab72f18ca0de10a3fea49493b58a03617",
        ),
        (
            "opt/rocm/core-7.14/lib/librocshmem_device_gfx1250.bc",
            "librocshmem_device_gfx1250.bc",
            "8c814124977c14ae78c824513d30fea95e816d4838135c96727e92130581deb3",
        ),
        (
            "opt/rocm/core-7.14/share/doc/rocshmem/LICENSE.md",
            "LICENSE-rocshmem.md",
            "166c8f4d2e509031b8ddb52f7b015155799e32a6cf7fab22f01bf20fc9ee53eb",
        ),
    ],
};

/// The name ROCm's libhipblaslt goes by beside zlocm's (`rocm_blas`): its soname, and the library ROCm's librocblas
/// needs, so that neither takes zlocm's libhipblaslt.so.1 for it. As long as `libhipblaslt.so.1`, which it
/// replaces in place.
pub const ROCM_HIPBLASLT: &str = "libhipblaslt.rocm";

/// Puts ROCm 7.2.4's librocblas and libhipblaslt in `to` with what they need (`ROCBLAS`, `HIPBLASLT`, `ROCTRACER`
/// and `COMGR`, as `rocm_package` does): `librocblas.so.5`, `libhipblaslt.rocm` (`ROCM_HIPBLASLT`: the package's
/// libhipblaslt.so.1 with that soname, and ROCm's librocblas needing it by that name), `librocroller.so.1`,
/// `libroctx64.so.4`, `libamd_comgr.so.3`, and their gfx950 Tensile libraries in `rocblas/library` and
/// `hipblaslt/library`, where each library looks beside itself. Fails, saying how to fix it, when a package cannot be
/// had.
pub fn rocm_blas(to: &Path) -> Result<(), String> {
    for pkg in [&ROCBLAS, &HIPBLASLT, &ROCTRACER, &COMGR] {
        rocm_package(pkg, to)?;
    }
    let rename = |from: &str, dest: &str| -> Result<(), String> {
        let (src, dest) = (to.join(from), to.join(dest));
        let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        if modified(&dest).is_some_and(|t| Some(t) >= modified(&src)) {
            return Ok(());
        }
        let mut bytes = std::fs::read(&src).map_err(|e| format!("{}: {e}", src.display()))?;
        if !rename_needed(&mut bytes, "libhipblaslt.so.1", ROCM_HIPBLASLT) {
            return Err(format!("{}: no libhipblaslt.so.1 in its dynamic strings", src.display()));
        }
        let tmp = dest.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(&tmp, &bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &dest).map_err(|e| format!("{}: {e}", dest.display()))
    };
    rename("amd/librocblas.so.5.2.70204", "librocblas.so.5")?;
    rename("amd/libhipblaslt.so.1.2.70204", ROCM_HIPBLASLT)
}

/// Replaces the string `from` by `to` (of its length) in the dynamic string table of the ELF file `bytes` (its
/// soname or a needed library's name); whether it was there.
pub fn rename_needed(bytes: &mut [u8], from: &str, to: &str) -> bool {
    assert_eq!(from.len(), to.len());
    let u16_at = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let u32_at = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64_at = |b: &[u8], o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) as usize;
    if bytes.len() < 64 || &bytes[..5] != b"\x7fELF\x02" {
        return false;
    }
    let (shoff, shentsize, shnum) = (u64_at(bytes, 0x28), u16_at(bytes, 0x3a), u16_at(bytes, 0x3c));
    // SHT_DYNSYM's sh_link is the dynamic string table.
    let section = |i: usize| shoff + i * shentsize;
    let Some(dynsym) = (0..shnum).find(|&i| u32_at(bytes, section(i) + 4) == 11) else { return false };
    let strtab = section(u32_at(bytes, section(dynsym) + 40) as usize);
    let (off, size) = (u64_at(bytes, strtab + 24), u64_at(bytes, strtab + 32));
    let mut found = false;
    let mut needle = from.as_bytes().to_vec();
    needle.push(0);
    let table = &mut bytes[off..off + size];
    let mut i = 0;
    while i + needle.len() <= table.len() {
        // A whole string: at the table's start or after a NUL.
        if (i == 0 || table[i - 1] == 0) && table[i..i + needle.len()] == needle[..] {
            table[i..i + from.len()].copy_from_slice(to.as_bytes());
            found = true;
        }
        i += 1;
    }
    found
}

/// ROCm 7.2.4's composable_kernel development package (MIT), for its headers: zlocm-dnn's tests compile
/// composable_kernel's own code for the instances zlocm's port of MIOpen's CK solvers mirrors (with `COMGR` and
/// `HIP_RUNTIME`), to run it against the port.
pub const CK: Package = Package {
    what: "ROCm 7.2.4's composable_kernel headers",
    deb: "https://repo.radeon.com/rocm/apt/7.2.4/pool/main/c/composablekernel-dev/composablekernel-dev_1.2.0.70204-93~24.04_amd64.deb",
    sha256: "31867490b4e68f0c5378bfc5ff8b437d73842a9d901d70227aa2e0f28e75ed14",
    size: "1.1 GB",
    env: "ZLOCM_CK_DEB",
    why: "zlocm-dnn's tests run composable_kernel's convolution instances against zlocm's port of them",
    files: &[
        ("opt/rocm-7.2.4/include/ck", "ck/include/ck", ""),
        ("opt/rocm-7.2.4/include/ck_tile", "ck/include/ck_tile", ""),
        ("opt/rocm-7.2.4/share/doc/composablekernel/LICENSE", "ck/LICENSE", ""),
    ],
};

/// zlocm's cache directory: `ZLOCM_CACHE`, else `$XDG_CACHE_HOME/zlocm`, else `~/.cache/zlocm` (the target
/// directory's `zlocm-cache` when the cache is off).
pub fn cache_dir() -> PathBuf {
    let env = |v: &str| std::env::var(v).ok().filter(|v| !v.is_empty());
    match env("ZLOCM_CACHE") {
        Some(c) if c == "off" => root().join("target").join("zlocm-cache"),
        Some(c) => PathBuf::from(c),
        None => env("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env("HOME").unwrap_or_default()).join(".cache"))
            .join("zlocm"),
    }
}

/// The SHA-256 of a file, by `sha256sum`.
pub fn sha256(p: &Path) -> Result<String, String> {
    let out = Command::new("sha256sum").arg(p).output().map_err(|e| format!("sha256sum: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    match text.split_whitespace().next() {
        Some(h) if out.status.success() => Ok(h.to_string()),
        _ => Err(format!("sha256sum {}: {}", p.display(), String::from_utf8_lossy(&out.stderr))),
    }
}

/// Runs `cmd`, failing with what it wrote.
fn run(cmd: &mut Command) -> Result<(), String> {
    let out = cmd.output().map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
    if out.status.success() {
        return Ok(());
    }
    Err(format!("{cmd:?} failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
}

/// Puts ROCm 7.2.4's librocfft, its kernel cache and licence (`ROCFFT`) in `to`, as `rocm_package` does. Fails,
/// saying how to fix it, when the package cannot be had: zlocm's librocfft does not run without it.
pub fn rocm_rocfft(to: &Path) -> Result<(), String> {
    rocm_package(&ROCFFT, to)
}

/// Stages the pinned rocSHMEM device libraries for PyTorch's Triton integration.
pub fn rocm_rocshmem_device(to: &Path) -> Result<(), String> {
    for (_, name, expected) in ROCSHMEM_DEVICE.files {
        let dest = to.join(name);
        match std::fs::symlink_metadata(&dest) {
            Ok(_) if sha256(&dest).ok().as_deref() == Some(expected) => {}
            Ok(_) => return Err(format!("{} already exists with different contents", dest.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", dest.display())),
        }
    }
    rocm_package_in(&ROCSHMEM_DEVICE, to, &cache_dir().join("rocm-7.14.1"))
}

/// Puts `pkg`'s files in `to`: from zlocm's cache directory (`cache_dir()/rocm-7.2.4`), where the package (its URL,
/// or the file its environment variable names) is downloaded and unpacked once, each file checked against its
/// pinned SHA-256. The files are hard links to the cache's (copies across file systems), a directory a symbolic
/// link to the cache's. Fails, saying how to fix it, when the package cannot be had.
pub fn rocm_package(pkg: &Package, to: &Path) -> Result<(), String> {
    rocm_package_in(pkg, to, &cache_dir().join("rocm-7.2.4"))
}

fn rocm_package_in(pkg: &Package, to: &Path, cache: &Path) -> Result<(), String> {
    let Package { what, deb: url, sha256: sum, size, env, why: need, files } = *pkg;
    let why = |e: String| {
        format!(
            "{what} is needed ({need}) and could not be put in place: {e}\nIt comes from {url} (SHA-256 {sum}); \
             without network access, download it elsewhere and name it in {env}."
        )
    };
    let name = url.rsplit('/').next().unwrap_or(url);
    let stem = name.split('_').next().unwrap_or(name);
    let done = cache.join(format!(".{stem}-unpacked"));
    // Unpacked already: the marker holds the package's SHA-256 and every file (every directory of matches) is there.
    let present = files.iter().all(|(from, name, _)| match glob_of(from) {
        Some(_) => std::fs::read_dir(cache.join(name)).is_ok_and(|mut d| d.next().is_some()),
        None => cache.join(name).exists(),
    });
    if std::fs::read_to_string(&done).ok().as_deref() != Some(sum) || !present {
        std::fs::create_dir_all(cache).map_err(|e| why(format!("{}: {e}", cache.display())))?;
        let deb = match std::env::var_os(env).filter(|d| !d.is_empty()) {
            Some(d) => PathBuf::from(d),
            None => {
                let deb = cache.join(format!("{stem}.deb"));
                if !deb.is_file() || sha256(&deb).ok().as_deref() != Some(sum) {
                    let partial = cache.join(format!("{stem}.deb.partial"));
                    eprintln!("zlocm: downloading {what} ({size}) from {url}");
                    run(Command::new("curl").args(["-fsSL", "--retry", "3", "-o"]).arg(&partial).arg(url))
                        .map_err(why)?;
                    std::fs::rename(&partial, &deb).map_err(|e| why(format!("{}: {e}", deb.display())))?;
                }
                deb
            }
        };
        let got = sha256(&deb).map_err(why)?;
        if got != sum {
            return Err(why(format!("{} has SHA-256 {got}", deb.display())));
        }
        let unpack = cache.join(format!("unpack-{stem}"));
        let _ = std::fs::remove_dir_all(&unpack);
        std::fs::create_dir_all(&unpack).map_err(|e| why(format!("{}: {e}", unpack.display())))?;
        let deb = std::fs::canonicalize(&deb).map_err(|e| why(format!("{}: {e}", deb.display())))?;
        let members = Command::new("ar").arg("t").arg(&deb).output().map_err(|e| why(format!("ar: {e}")))?;
        let members = String::from_utf8_lossy(&members.stdout);
        let data = members.lines().find(|m| m.starts_with("data.tar")).ok_or_else(|| why("no data.tar".into()))?;
        run(Command::new("ar").arg("x").arg(&deb).arg(data).current_dir(&unpack)).map_err(why)?;
        let wanted: Vec<String> = files.iter().map(|f| format!("./{}", f.0)).collect();
        let mut tar = Command::new("tar");
        tar.args(["xf", data]);
        if files.iter().any(|f| glob_of(f.0).is_some()) {
            tar.arg("--wildcards");
        }
        run(tar.args(&wanted).current_dir(&unpack)).map_err(why)?;
        for (from, name, sum) in files {
            if let Some((dir, pattern)) = glob_of(from) {
                let dest = cache.join(name);
                std::fs::create_dir_all(&dest).map_err(|e| why(format!("{}: {e}", dest.display())))?;
                let entries = std::fs::read_dir(unpack.join(dir)).map_err(|e| why(format!("{dir}: {e}")))?;
                for e in entries.flatten().filter(|e| matches_glob(pattern, &e.file_name().to_string_lossy())) {
                    let to = dest.join(e.file_name());
                    std::fs::rename(e.path(), &to).map_err(|e| why(format!("{}: {e}", to.display())))?;
                }
                continue;
            }
            let src = unpack.join(from);
            if !sum.is_empty() {
                let got = sha256(&src).map_err(why)?;
                if got != *sum {
                    return Err(why(format!("{from} has SHA-256 {got}, not {sum}")));
                }
            }
            let dest = cache.join(name);
            std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| why(e.to_string()))?;
            if dest.is_dir() {
                // An earlier unpacking's, unfinished.
                let _ = std::fs::remove_dir_all(&dest);
            }
            std::fs::rename(&src, &dest).map_err(|e| why(format!("{}: {e}", dest.display())))?;
        }
        let _ = std::fs::remove_dir_all(&unpack);
        // The unpacked files are what is kept; a downloaded package goes.
        let _ = std::fs::remove_file(cache.join(format!("{stem}.deb")));
        std::fs::write(&done, sum).map_err(|e| why(format!("{}: {e}", done.display())))?;
    }
    let mut placed: Vec<String> = Vec::new();
    for (from, name, _) in files {
        match glob_of(from) {
            Some((_, pattern)) => {
                let dir = std::fs::read_dir(cache.join(name)).map_err(|e| why(format!("{name}: {e}")))?;
                let mut matched: Vec<String> = dir
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|f| matches_glob(pattern, f))
                    .map(|f| format!("{name}{f}"))
                    .collect();
                matched.sort();
                placed.extend(matched);
            }
            None => placed.push(name.to_string()),
        }
    }
    for name in &placed {
        let (src, dest) = (cache.join(name), to.join(name));
        if src.is_dir() {
            if std::fs::read_link(&dest).ok().as_deref() != Some(&src) {
                std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| why(e.to_string()))?;
                let _ = std::fs::remove_file(&dest);
                std::os::unix::fs::symlink(&src, &dest).map_err(|e| why(format!("{}: {e}", dest.display())))?;
            }
            continue;
        }
        if dest.is_file()
            && std::fs::metadata(&dest).map(|m| m.len()).ok() == std::fs::metadata(&src).map(|m| m.len()).ok()
        {
            continue;
        }
        std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| why(e.to_string()))?;
        let _ = std::fs::remove_file(&dest);
        if std::fs::hard_link(&src, &dest).is_err() {
            place(&src, &dest).map_err(why)?;
        }
    }
    Ok(())
}

/// The directory and file name pattern of a package path whose file name has a `*`.
fn glob_of(from: &str) -> Option<(&str, &str)> {
    let (dir, file) = from.rsplit_once('/')?;
    file.contains('*').then_some((dir, file))
}

/// Whether `name` matches `pattern`, in which `*` stands for any characters.
fn matches_glob(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, rest)) => {
            let Some(tail) = name.strip_prefix(head) else { return false };
            (0..=tail.len()).any(|i| tail.is_char_boundary(i) && matches_glob(rest, &tail[i..]))
        }
    }
}

/// The target `rocminfo` and `offload-arch` are built for: linked statically, they run in any image, whatever its C
/// library (a glibc build needs the build machine's glibc or newer).
pub const STATIC_TARGET: &str = "x86_64-unknown-linux-musl";

/// Builds `rocminfo` and `offload-arch` for `STATIC_TARGET` (release): their files.
fn build_static() -> Result<(PathBuf, PathBuf), String> {
    let out = cargo()
        .args(["build", "--release", "-q", "--message-format=json", "--target", STATIC_TARGET, "-p", "zlocm-cli"])
        .args(["--bin", "rocminfo", "--bin", "offload-arch"])
        .current_dir(root())
        .output()
        .map_err(|e| format!("cargo: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        let errors: Vec<&str> = stdout.lines().filter_map(|l| json_str(l, "rendered")).collect();
        return Err(format!(
            "cargo build --target {STATIC_TARGET} of rocminfo and offload-arch failed (the target is installed by \
             `rustup target add {STATIC_TARGET}`):\n{}{}",
            errors.join("\n").replace("\\n", "\n"),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let exe = |name: &str| -> Result<PathBuf, String> {
        stdout
            .lines()
            .filter(|l| l.contains("\"reason\":\"compiler-artifact\""))
            .find(|l| json_str(l, "name") == Some(name) && json_str(l, "executable").is_some())
            .and_then(|l| json_str(l, "executable"))
            .map(PathBuf::from)
            .ok_or_else(|| format!("cargo built no {name} for {STATIC_TARGET}"))
    };
    Ok((exe("rocminfo")?, exe("offload-arch")?))
}

/// Copies `from` to `to` unless `to` is as new: through a temporary file renamed over it, so that a process or
/// container that has the old file keeps it whole.
fn place(from: &Path, to: &Path) -> Result<(), String> {
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if modified(to).is_some_and(|t| Some(t) >= modified(from)) {
        return Ok(());
    }
    let tmp = to.with_extension(format!("tmp{}", std::process::id()));
    std::fs::copy(from, &tmp).map_err(|e| format!("{} to {}: {e}", from.display(), tmp.display()))?;
    std::fs::rename(&tmp, to).map_err(|e| format!("{}: {e}", to.display()))
}

/// The libraries zlocm always replaces: libamdhip64, libhipblas, libhipblaslt, librccl and libhiprtc (the math
/// libraries are replaced when their NVIDIA libraries are found).
pub fn always_replaced() -> impl Iterator<Item = &'static Lib> {
    LIBS.iter().filter(|l| !l.is_math())
}

fn rocm_backup(path: &Path) -> PathBuf {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".rocm");
    backup.into()
}

/// Finds ROCm libraries and their backups, including the sibling backup of an explicit library path.
pub fn host_library_files(roots: &[PathBuf], all: bool) -> Vec<PathBuf> {
    let eligible = |path: &Path| lib_of(path).is_some_and(|lib| all || !lib.is_math());
    let mut search = roots.to_vec();
    search.extend(
        roots
            .iter()
            .filter(|path| !name(path).ends_with(".rocm") && eligible(path))
            .map(|path| rocm_backup(path))
            .filter(|path| path.symlink_metadata().is_ok_and(|meta| !meta.is_dir())),
    );
    let mut files = walk(&search, &|path, meta| (meta.is_file() || meta.is_symlink()) && eligible(path));
    files.dedup();
    files
}

/// Every file under each of `dirs` (not following links) for which `keep` holds, links included (`keep` sees their
/// metadata, not their target's).
pub fn walk(dirs: &[PathBuf], keep: &dyn Fn(&Path, &std::fs::Metadata) -> bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = dirs.to_vec();
    while let Some(p) = stack.pop() {
        let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
        if meta.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        } else if keep(&p, &meta) {
            out.push(p);
        }
    }
    out.sort();
    out
}

/// The file name of `p`, as text.
pub fn name(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).unwrap_or("")
}
