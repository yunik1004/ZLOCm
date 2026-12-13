//! The libraries zlocm builds in place of ROCm's, and what building, mounting and checking them needs: each one's
//! soname, crate, export list and the NVIDIA libraries it loads (`LIBS`); the linker version script of an export
//! list; where the host's NVIDIA libraries are (`ZLOCM_NVIDIA_LIBS`, then the CUDA toolkit's); the symbols of a
//! built library that make up its API. Used by zlocm-so's build script (which links each library), zlocm-cli's
//! programs and the tests.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What a library is, which decides which of its symbols make up its API (`symbols`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// libamdhip64: every exported symbol, with its version.
    Hip,
    /// libhipblas: its functions.
    Hipblas,
    /// libhipblaslt: the functions of hipBLASLt's own API (its C functions and hipblaslt_ext's C++ ones, not the
    /// standard library and rocRoller template instances it also exports), and `hipblaslt_internal_ostream`'s
    /// functions, vtable, type information and statics.
    Hipblaslt,
    /// librccl: its functions, not the C++ library's templates it also exports.
    Rccl,
    /// A math library replaced by one over NVIDIA's (hipFFT on cuFFT, MIOpen on cuDNN, ...) or zlocm's own (rocRAND):
    /// its C functions, not the C++ ones of its implementation, each with its version when it has one,
    /// librocrand's `rocrand_h_*` tables, libhiprand's `hiprandStatus` type information and ROCr's debugger rendezvous.
    Math,
    /// librocblas: a math library whose API also has C++ functions, those of `rocblas_internal_` (and the standard
    /// library's instances for its types, `rocblas_internal_ostream`'s).
    Rocblas,
    /// libMIOpen: a math library whose API also has the C++ functions MIOpen's own programs take from it (those
    /// MIOpenDriver leaves undefined), its `MIOPEN_*` data and `sqlite3_api` (`filter_symbols_for`).
    Miopen,
    /// libhipsparselt: a math library whose API also has the C++ functions, vtable, type information and statics of
    /// `hipsparselt_internal_ostream`, `string_to_hipsparselt_*` and `hipsparselt_activation_type_to_string`.
    Hipsparselt,
    /// libamd_smi: amdsmi.h's functions, not the C internals it is built from and also exports (its copy of ROCm SMI,
    /// E-SMI, RAS decoders, a JSON printer).
    AmdSmi,
}

/// A library zlocm builds in place of a ROCm one.
#[derive(Clone, Copy, Debug)]
pub struct Lib {
    /// The real library's soname, which zlocm's build has too.
    pub soname: &'static str,
    /// The crate built into it.
    pub krate: &'static str,
    /// Its export list, relative to the repository (`exports_path`); empty for a math library, whose list is
    /// `crates/CRATE/exports-NAME.txt` (NAME: the soname up to `.so`, without `lib`).
    pub exports: &'static str,
    /// The sonames of the NVIDIA libraries it loads. A math library is put in place of the real one only when every
    /// one of them is found (`missing`); the others always are.
    pub needs: &'static [&'static str],
    pub kind: Kind,
}

impl Kind {
    /// Whether the list of such a library may give symbols versions (`name version`).
    pub fn versioned(self) -> bool {
        matches!(self, Kind::Hip | Kind::Math | Kind::Rocblas | Kind::Miopen | Kind::Hipsparselt | Kind::AmdSmi)
    }
}

impl Lib {
    /// The soname up to `.so` (`libhipfft`).
    pub fn stem(&self) -> &'static str {
        self.soname.split(".so").next().unwrap()
    }

    /// The zlocm-so binary target that links this SONAME.
    pub fn build_target(&self) -> &'static str {
        if self.soname == "libhipfftw.so.0" { "libhipfftw_versioned" } else { self.stem() }
    }

    /// Whether the file name `name` is a copy of this library (`libhipfft.so`, `libhipfft.so.0.1.70204`).
    pub fn matches(&self, name: &str) -> bool {
        if self.stem() == "libhipfftw" {
            let Some(suffix) = name.strip_prefix("libhipfftw.so") else { return false };
            let versioned = suffix == ".0" || suffix.starts_with(".0.");
            return versioned == (self.soname == "libhipfftw.so.0");
        }
        name.strip_prefix(self.stem()).is_some_and(|rest| rest.starts_with(".so"))
    }

    /// Its export list, relative to the repository: the real library's symbols (generated from the real library).
    pub fn exports_path(&self) -> String {
        if self.exports.is_empty() {
            format!("crates/{}/exports-{}.txt", self.krate, &self.stem()[3..])
        } else {
            self.exports.to_string()
        }
    }

    /// Whether it is a math library, replaced over NVIDIA's libraries (`needs`) when they are found.
    pub fn is_math(&self) -> bool {
        !self.needs.is_empty()
    }

    /// Whether the runner can leave ROCm's library in place while replacing its runtime dependencies.
    pub fn can_keep(&self) -> bool {
        self.is_math() || self.kind == Kind::Rccl
    }

    /// The first NVIDIA library it loads that `nvidia_path` does not find.
    pub fn missing(&self) -> Option<&'static str> {
        self.needs.iter().copied().find(|n| nvidia_path(n).is_none())
    }

    /// Its export list's symbols with their versions (`name version` lines), skipping `#` comments.
    pub fn exports(&self) -> Vec<(String, Option<String>)> {
        let path = root().join(self.exports_path());
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mut exports = parse_exports(&text);
        // The generated export lists follow the pinned ROCm release. Keep newer entry points apart.
        let compat = match self.soname {
            "libamdhip64.so.7" => include_str!("exports-hip-compat.txt"),
            "libamd_smi.so.26" => include_str!("exports-amdsmi-compat.txt"),
            "libhsa-runtime64.so.1" => include_str!("exports-hsa-compat.txt"),
            "libMIOpen.so.1" => include_str!("exports-miopen-compat.txt"),
            "libhipfftw.so.0" => include_str!("exports-hipfftw-compat.txt"),
            "libhipblas.so.3" => include_str!("exports-hipblas-rocm714.txt"),
            "libhipblaslt.so.1" => {
                concat!(include_str!("exports-hipblaslt-compat.txt"), include_str!("exports-hipblaslt-rocm714.txt"))
            }
            "libhipsparse.so.4" => include_str!("exports-hipsparse-rocm714.txt"),
            "libhipsparselt.so.0" => include_str!("exports-hipsparselt-rocm714.txt"),
            "librocsparse.so.1" => include_str!("exports-rocsparse-rocm714.txt"),
            "librocblas.so.5" => include_str!("exports-rocblas-rocm714.txt"),
            "libhipsolver.so.1" => include_str!("exports-hipsolver-compat.txt"),
            "librocsolver.so.0" => include_str!("exports-rocsolver-compat.txt"),
            "librccl.so.1" => {
                concat!(include_str!("exports-rccl-compat.txt"), include_str!("exports-rccl-device-rocm714.txt"))
            }
            _ => "",
        };
        exports.extend(parse_exports(compat));
        if self.kind == Kind::AmdSmi {
            for (_, version) in &mut exports {
                version.get_or_insert_with(|| "AMDSMI_1".into());
            }
        }
        exports
    }

    /// A linker version script exporting its list's symbols and hiding the rest (`version_script`). libamdhip64's
    /// versions are in version order, as the real library's.
    pub fn version_script(&self) -> String {
        let mut list = self.exports();
        if self.kind == Kind::Hip {
            list.sort_by(|a, b| {
                version_cmp(a.1.as_deref().unwrap_or(""), b.1.as_deref().unwrap_or("")).then(a.0.cmp(&b.0))
            });
        }
        version_script(&list)
    }
}

/// Every library zlocm builds: libamdhip64, libhipblas, libhipblaslt, librccl and libhiprtc, which always replace the
/// real ones, then the math libraries, which replace the real ones when the NVIDIA libraries they load are found, then
/// libhsa-runtime64, libamd_smi and librocm_smi64, which always replace the real ones.
pub const LIBS: &[Lib] = &[
    lib("libamdhip64.so.7", "zlocm-hip", "crates/zlocm-hip-sys/exports.txt", &[], Kind::Hip),
    lib("libhipblas.so.3", "zlocm-blas", "crates/zlocm-blas-sys/exports-hipblas.txt", &[], Kind::Hipblas),
    lib("libhipblaslt.so.1", "zlocm-blas", "crates/zlocm-blas-sys/exports-hipblaslt.txt", &[], Kind::Hipblaslt),
    lib("librccl.so.1", "zlocm-rccl", "crates/zlocm-rccl/exports-rccl.txt", &[], Kind::Rccl),
    lib("libhiprtc.so.7", "zlocm-rtc", "crates/zlocm-rtc/exports-hiprtc.txt", &[], Kind::Math),
    math("libhipfft.so.0", "zlocm-fft", &["libcufft.so.12"]),
    math("libhipfftw.so", "zlocm-fft", &["libcufft.so.12"]),
    math("libhipfftw.so.0", "zlocm-fft", &["libcufft.so.12"]),
    math("librocfft.so.0", "zlocm-fft", &["libcufft.so.12"]),
    math("libhiprand.so.1", "zlocm-rand", &[]),
    math("librocrand.so.1", "zlocm-rand", &[]),
    math("libhipsparse.so.4", "zlocm-sparse", &["libcusparse.so.12"]),
    Lib {
        soname: "libhipsparselt.so.0",
        krate: "zlocm-sparselt",
        exports: "",
        needs: &["libcusparseLt.so.0"],
        kind: Kind::Hipsparselt,
    },
    Lib {
        soname: "librocblas.so.5",
        krate: "zlocm-rocblas",
        exports: "",
        needs: &["libcublas.so.13", "libcublasLt.so.13"],
        kind: Kind::Rocblas,
    },
    math("libhipsolver.so.1", "zlocm-solver", SOLVER),
    math("librocsolver.so.0", "zlocm-rocsolver", SOLVER),
    math("librocsparse.so.1", "zlocm-rocsparse", &["libcusparse.so.12"]),
    Lib { soname: "libMIOpen.so.1", krate: "zlocm-dnn", exports: "", needs: &["libcudnn.so.9"], kind: Kind::Miopen },
    // libhsa-runtime64 over zlocm's libamdhip64, which it loads: nothing of NVIDIA's of its own, always in place.
    lib("libhsa-runtime64.so.1", "zlocm-hsa", "crates/zlocm-hsa/exports-hsa-runtime64.txt", &[], Kind::Math),
    // AMD SMI and ROCm SMI over NVML, which is part of the driver: always in place.
    lib("libamd_smi.so.26", "zlocm-smi", "crates/zlocm-smi/exports-amd_smi.txt", &[], Kind::AmdSmi),
    lib("librocm_smi64.so.1", "zlocm-smi", "crates/zlocm-smi/exports-rocm_smi64.txt", &[], Kind::Math),
];

/// What cuSOLVER and zlocm's solvers load.
const SOLVER: &[&str] =
    &["libcusolver.so.12", "libcublas.so.13", "libcublasLt.so.13", "libcusparse.so.12", "libnvJitLink.so.13"];

const fn lib(
    soname: &'static str,
    krate: &'static str,
    exports: &'static str,
    needs: &'static [&'static str],
    kind: Kind,
) -> Lib {
    Lib { soname, krate, exports, needs, kind }
}

/// A math library of `Kind::Math` (its export list by `exports_path`).
const fn math(soname: &'static str, krate: &'static str, needs: &'static [&'static str]) -> Lib {
    Lib { soname, krate, exports: "", needs, kind: Kind::Math }
}

/// The library the file `path` is a copy of (by its file name).
pub fn lib_of(path: &Path) -> Option<&'static Lib> {
    let name = path.file_name()?.to_str()?;
    LIBS.iter().find(|l| l.matches(name))
}

/// The repository's directory.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// The lines of an export list, with one optional symbol version per line.
pub fn parse_exports(text: &str) -> Vec<(String, Option<String>)> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let mut w = l.split_whitespace();
            (w.next().unwrap().to_string(), w.next().map(str::to_string))
        })
        .collect()
}

/// A linker version script exporting `list`'s symbols and hiding the rest. Symbols with a version (`name version`)
/// go in that version: one node per version, in order of first appearance, each inheriting the previous (MIOpen's
/// functions are all MIOPEN_HIP_1). Symbols without one in a list that has versions go in the first version: a
/// script cannot mix the unnamed node with named ones, and a program's unversioned reference binds to the default
/// version (libMIOpen's `MIOPEN_*` variables and `sqlite3_api` are unversioned in MIOpen's library).
pub fn version_script(list: &[(String, Option<String>)]) -> String {
    let mut out = String::new();
    if let Some(first) = list.iter().find_map(|(_, v)| v.as_deref()) {
        fn version<'a>(v: &'a Option<String>, first: &'a str) -> &'a str {
            v.as_deref().unwrap_or(first)
        }
        let mut order: Vec<&str> = Vec::new();
        for (_, v) in list {
            let v = version(v, first);
            if !order.contains(&v) {
                order.push(v);
            }
        }
        for (i, v) in order.iter().enumerate() {
            out += &format!("{v} {{\n  global:\n");
            for (name, _) in list.iter().filter(|(_, sv)| version(sv, first) == *v) {
                out += &format!("    {name};\n");
            }
            if i == 0 { out += "  local: *;\n};\n" } else { out += &format!("}} {};\n", order[i - 1]) }
        }
        return out;
    }
    out += "{\n  global:\n";
    for (name, _) in list {
        out += &format!("    {name};\n");
    }
    out += "  local: *;\n};\n";
    out
}

/// Compares version names as `sort -V` does: runs of digits by value, the rest by bytes.
pub fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(s: &str) -> Vec<(bool, &str)> {
        let mut out = Vec::new();
        let mut start = 0;
        let b = s.as_bytes();
        for i in 1..=b.len() {
            if i == b.len() || b[i].is_ascii_digit() != b[start].is_ascii_digit() {
                out.push((b[start].is_ascii_digit(), &s[start..i]));
                start = i;
            }
        }
        out
    }
    let (ca, cb) = (chunks(a), chunks(b));
    for (x, y) in ca.iter().zip(&cb) {
        let o = match (x.0, y.0) {
            (true, true) => {
                let (x, y) = (x.1.trim_start_matches('0'), y.1.trim_start_matches('0'));
                x.len().cmp(&y.len()).then(x.cmp(y))
            }
            _ => x.1.cmp(y.1),
        };
        if o.is_ne() {
            return o;
        }
    }
    ca.len().cmp(&cb.len())
}

/// The directories searched for NVIDIA's libraries: `ZLOCM_NVIDIA_LIBS`'s (colon-separated), then the CUDA
/// toolkit's `/usr/local/cuda/lib64`.
pub fn nvidia_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var("ZLOCM_NVIDIA_LIBS")
        .unwrap_or_default()
        .split(':')
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .collect();
    dirs.push("/usr/local/cuda/lib64".into());
    dirs
}

/// The host's NVIDIA library `soname` (libcudnn.so.9), resolved, from the first of `nvidia_dirs` that has it.
pub fn nvidia_path(soname: &str) -> Option<PathBuf> {
    nvidia_dirs().iter().map(|d| d.join(soname)).find(|p| p.exists()).and_then(|p| p.canonicalize().ok())
}

/// The files to mount for the NVIDIA library `soname`, as (resolved path, name): it, and the libraries of its
/// directory it loads by the same stem and version (libcudnn.so.9: libcudnn_ops.so.9 and the others;
/// libcublas.so.13: libcublasLt.so.13). Nothing when it is not found.
pub fn nvidia_files(soname: &str) -> Vec<(PathBuf, String)> {
    let Some(dir) = nvidia_dirs().into_iter().find(|d| d.join(soname).exists()) else { return Vec::new() };
    let (stem, version) = soname.split_once(".so").unwrap();
    let mut out: Vec<(PathBuf, String)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let rest = name.strip_prefix(stem)?;
            if !rest.ends_with(&format!(".so{version}")) {
                return None;
            }
            Some((e.path().canonicalize().ok()?, name))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// CUDA's nvPTXCompiler as the toolkit ships it, a static library (`$CUDA_HOME/lib64`, CUDA_HOME /usr/local/cuda by
/// default), when the toolkit has it: zlocm-so links it into `libnvptxcompiler.so` for zlocm-hip to load.
pub fn ptxcompiler_static() -> Option<PathBuf> {
    let home = std::env::var("CUDA_HOME").unwrap_or_else(|_| "/usr/local/cuda".into());
    Some(Path::new(&home).join("lib64/libnvptxcompiler_static.a")).filter(|p| p.is_file())
}

/// The soname of the shared library `path` (readelf's).
pub fn soname(path: &Path) -> Option<String> {
    let out = Command::new("readelf").arg("-d").arg(path).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.contains("(SONAME)"))?;
    Some(line.split('[').nth(1)?.trim_end_matches(']').to_string())
}

/// The symbols of the library `path` that make up its API as a library of `kind` (`filter_symbols` of nm's).
pub fn symbols(path: &Path, kind: Kind) -> Vec<String> {
    filter_symbols(&dynamic_exports(path), kind)
}

/// Dynamic symbols a replacement can resolve, including unversioned references to a default-versioned symbol.
pub fn linkable_symbols(path: &Path, kind: Kind) -> Vec<String> {
    let exports = dynamic_exports(path);
    let mut symbols = filter_symbols(&exports, kind);
    if kind.versioned() {
        let defaults: String = exports
            .lines()
            .filter_map(|line| line.split_once("@@"))
            .map(|(name, _)| {
                let mut line = name.to_owned();
                line.push('\n');
                line
            })
            .collect();
        symbols.extend(filter_symbols(&defaults, kind));
    }
    symbols
}

fn dynamic_exports(path: &Path) -> String {
    let out = Command::new("nm")
        .args(["-D", "--defined-only", "--with-symbol-versions"])
        .arg(path)
        .output()
        .unwrap_or_else(|e| panic!("nm: {e}"));
    assert!(out.status.success(), "nm {}: {}", path.display(), String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The symbols that make up a library's API as a library of `kind` (`Kind`), from `nm -D --defined-only
/// --with-symbol-versions LIB`'s output, sorted: `name version` for libamdhip64's and a math library's symbols with
/// a version, `name` otherwise.
pub fn filter_symbols(nm_output: &str, kind: Kind) -> Vec<String> {
    filter_symbols_for(nm_output, kind, &std::collections::HashSet::new())
}

/// `filter_symbols`, where a libMIOpen's API also has the symbols in `consumer_undefined` (those MIOpenDriver, its
/// benchmark program, takes from it: the ones it leaves undefined and the data it copy-relocates into itself, names
/// without versions): of types T, W, i, V, B or D, its C functions, those of `consumer_undefined`, its `MIOPEN_*`
/// data (V) and `sqlite3_api`.
pub fn filter_symbols_for(
    nm_output: &str,
    kind: Kind,
    consumer_undefined: &std::collections::HashSet<String>,
) -> Vec<String> {
    let mut syms: Vec<String> = nm_output
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let (ty, sym) = (*w.get(1)?, *w.get(2)?);
            let (name, version) = match sym.split_once('@') {
                Some((n, v)) => (n, v.trim_start_matches('@')),
                None => (sym, ""),
            };
            let keep = match kind {
                Kind::Hip => ty != "A",
                Kind::Hipblas => ty.contains(['T', 'W', 'i']),
                Kind::Hipblaslt => {
                    (ty.contains(['T', 'W', 'i']) && (name.starts_with("hipblas") || name.contains("13hipblaslt_ext")))
                        || (ty.contains(['T', 'W', 'i', 'V', 'R', 'D'])
                            && name.contains("26hipblaslt_internal_ostream"))
                }
                Kind::Hipsparselt => {
                    (ty.contains(['T', 'W', 'i']) && !name.starts_with("_Z"))
                        || (ty.contains(['T', 'W', 'i', 'V', 'R', 'D'])
                            && [
                                "hipsparselt_internal_ostream",
                                "string_to_hipsparselt_",
                                "hipsparselt_activation_type_to_string",
                            ]
                            .iter()
                            .any(|p| name.contains(p)))
                }
                Kind::Rccl => {
                    ty == "T"
                        || (ty == "D"
                            && name.starts_with("_Z")
                            && (name.contains("ncclDevKernel_Generic_") || name.contains("ncclSymkDevKernel_")))
                }
                Kind::AmdSmi => {
                    ty.contains(['T', 'W', 'i'])
                        && (name.starts_with("amdsmi_")
                            || (version == "AMDSMI_1" && matches!(name, "rsmi_init" | "rsmi_is_P2P_accessible")))
                }
                // librocrand's API also has its host tables (`rocrand_h_*`: direction vectors, the MT19937 jump
                // table), read-only data; libhiprand's has the type information of `hiprandStatus`, whose values
                // hipRAND throws.
                Kind::Math => {
                    (ty.contains(['T', 'W', 'i']) && !name.starts_with("_Z"))
                        || (ty == "R" && name.starts_with("rocrand_h_"))
                        || (ty.contains(['V', 'R']) && ["_ZTI13hiprandStatus", "_ZTS13hiprandStatus"].contains(&name))
                        || (ty.contains(['B', 'D']) && name == "_amdgpu_r_debug")
                }
                Kind::Miopen => {
                    ty.contains(['T', 'W', 'i', 'V', 'B', 'D'])
                        && ((!name.starts_with("_Z") && ty.contains(['T', 'W', 'i']))
                            || consumer_undefined.contains(name)
                            || (ty == "V" && name.starts_with("MIOPEN_"))
                            || name == "sqlite3_api")
                }
                Kind::Rocblas => {
                    ty.contains(['T', 'W', 'i']) && (!name.starts_with("_Z") || name.contains("rocblas_internal_"))
                }
            };
            let versioned = kind.versioned() && !version.is_empty();
            keep.then(|| if versioned { format!("{name} {version}") } else { name.to_string() })
        })
        .collect();
    syms.sort();
    syms.dedup();
    syms
}
