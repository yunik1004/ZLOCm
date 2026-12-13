//! `cargo xtask gen miopen-asm MIOPEN COMGR` and `cargo xtask gen miopen-gtc MIOPEN`: zlocm-dnn's copies of MIOpen's
//! assembly convolution kernels and of its GTC solvers' config lists, from MIOpen's sources (MIOPEN: a checkout's
//! `projects/miopen` of the rocm-libraries release ROCm 7.2.4's MIOpen is built from).
//!
//! Writes:
//!
//!   crates/zlocm-dnn/asm/gfx950.zst     (miopen-asm) MIOpen's assembly convolution kernels for gfx950, assembled as
//!                                       MIOpen 7.2.4 assembles them at kernel build time, by ROCm 7.2.4's comgr
//!                                       (COMGR: its libamd_comgr.so.3): the GTC implicit GEMMs
//!                                       (`src/kernels/dynamic_igemm/igemm_gtc_xdlops_nhwc_gfx950/{fwd,bwd,wrw}_{fp32,
//!                                       fp16,bf16}/*.s`) and the Winograd RxS V30 shaders
//!                                       (`src/kernels/Conv_Winograd_v30_3_1_{fp32,fp16_dot2}_*.s`). One zstd frame
//!                                       of records sorted by file name: the source's file name (the solution's
//!                                       `kernel_file`), a NUL, the code object's size as 4 little-endian bytes, the
//!                                       code object.
//!   crates/zlocm-dnn/src/conv/gtc_table.rs
//!                                       (miopen-gtc) the performance configs of the GTC NHWC solvers
//!                                       (`Get{Fwd,Bwd,Wrw}XdlopsNHWCConfigList`) and the macro tiles their
//!                                       `HeuristicInit` tries (`tile_list_fp32`, `_fp16`, `_bfp16`), each in source
//!                                       order, from
//!                                       `src/solver/conv/conv_asm_implicit_gemm_gtc_{fwd,bwd,wrw}_nhwc.cpp`.
//!
//! Each kernel source is read as MIOpen's build embeds it (`addkernels`: an `.include` line replaced by the included
//! file, recursively, `IncludeInliner`) and assembled as `comgr::BuildAsm` does (`src/comgr.cpp`): ISA
//! `amdgcn-amd-amdhsa--gfx950:sramecc+:xnack-` (`LcOptionTargetStrings` of the device's target ID), the solution's
//! options without `-mcpu=`, then `-mno-xnack` (`WORKAROUND_ISSUE_3001`) and `--rocm-path=.`
//! (`WORKAROUND_ROCMCOMPILERSUPPORT_ISSUE_67`), assembled to a relocatable and linked to an executable. The options:
//! GTC `-Wa,-defsym,ROCM_METADATA_VERSION=5` (`GenerateClangDefsym`, code object v5); Winograd also
//! `-Wa,-defsym,FORCE_CACHE_BYPASS_ON_STORE=0 -mcumode -mwavefrontsize64` (`KernelBuildParameters` for `GcnAsm`,
//! then `ConvBinWinoRxS::GetSolution`'s).

use crate::util::{die, file_name, files, re, read, root, write};
use std::ffi::{c_char, c_int};
use std::path::{Path, PathBuf};

const ISA: &str = "amdgcn-amd-amdhsa--gfx950:sramecc+:xnack-";
const TAIL: [&str; 2] = ["-mno-xnack", "--rocm-path=."];
const GTC: [&str; 1] = ["-Wa,-defsym,ROCM_METADATA_VERSION=5"];
const WINOGRAD: [&str; 4] = [
    "-Wa,-defsym,ROCM_METADATA_VERSION=5",
    "-Wa,-defsym,FORCE_CACHE_BYPASS_ON_STORE=0",
    "-mcumode",
    "-mwavefrontsize64",
];

/// `cargo xtask gen miopen-asm MIOPEN COMGR`.
pub fn asm(args: &[&str]) {
    let [miopen, comgr] = args else {
        die("gen miopen-asm: give MIOPEN (projects/miopen) and COMGR (libamd_comgr.so.3)")
    };
    let kernels = Path::new(miopen).join("src/kernels");
    let mut jobs: Vec<(PathBuf, Vec<&str>)> = Vec::new();
    let gtc = kernels.join("dynamic_igemm/igemm_gtc_xdlops_nhwc_gfx950");
    for d in ["fwd", "bwd", "wrw"] {
        for t in ["fp32", "fp16", "bf16"] {
            for s in files(&gtc.join(format!("{d}_{t}")), ".s") {
                jobs.push((s, GTC.iter().chain(&TAIL).copied().collect()));
            }
        }
    }
    for t in ["fp32", "fp16_dot2"] {
        let prefix = format!("Conv_Winograd_v30_3_1_{t}_");
        for s in files(&kernels, ".s").into_iter().filter(|s| file_name(s).starts_with(&prefix)) {
            jobs.push((s, WINOGRAD.iter().chain(&TAIL).copied().collect()));
        }
    }
    if jobs.is_empty() {
        die(&format!("no kernels under {}", kernels.display()));
    }
    let comgr = Comgr::open(comgr);
    let mut objects: Vec<(String, Vec<u8>)> = jobs
        .iter()
        .map(|(p, options)| {
            let name = file_name(p).to_string();
            let co = comgr.assemble(&name, &inlined(p), options).unwrap_or_else(|e| die(&e));
            (name, co)
        })
        .collect();
    objects.sort();
    let mut archive = Vec::new();
    for (name, co) in &objects {
        archive.extend_from_slice(name.as_bytes());
        archive.push(0);
        archive.extend_from_slice(&u32::try_from(co.len()).expect("a code object under 4 GiB").to_le_bytes());
        archive.extend_from_slice(co);
    }
    let packed = zstd::encode_all(&archive[..], 19).unwrap_or_else(|e| die(&format!("zstd: {e}")));
    let out = root().join("crates/zlocm-dnn/asm/gfx950.zst");
    std::fs::write(&out, &packed).unwrap_or_else(|e| die(&format!("{}: {e}", out.display())));
    println!("{}: {} kernels, comgr {}, {} bytes", out.display(), objects.len(), comgr.version(), packed.len());
}

/// The source `path` as `IncludeInliner::Process` writes it: its lines joined by newlines, each line whose first word
/// is `.include` (case ignored) replaced by the lines of the quoted file, relative to `path`'s directory.
fn inlined(path: &Path) -> String {
    fn walk(p: &Path, dir: &Path, out: &mut Vec<String>) {
        let text = std::fs::read(p).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())));
        let text = String::from_utf8(text).unwrap_or_else(|_| die(&format!("{}: not UTF-8", p.display())));
        let mut lines: Vec<&str> = text.split('\n').collect();
        // std::getline: a final newline ends the last line rather than starting another.
        if text.ends_with('\n') {
            lines.pop();
        }
        for line in lines {
            let first = line.split_whitespace().next();
            match first {
                Some(w) if w.eq_ignore_ascii_case(".include") => {
                    let after = line.find(w).unwrap() + w.len();
                    let q1 =
                        after + 1 + line[after + 1..].find('"').unwrap_or_else(|| die(&format!("{line}: no quote")));
                    let q2 = q1 + 1 + line[q1 + 1..].find('"').unwrap_or_else(|| die(&format!("{line}: no quote")));
                    walk(&dir.join(&line[q1 + 1..q2]), dir, out);
                }
                _ => out.push(line.to_string()),
            }
        }
    }
    let mut out = Vec::new();
    walk(path, path.parent().expect("a file in a directory"), &mut out);
    out.join("\n")
}

/// amd_comgr.h's handles and the functions used, from the library.
struct Comgr {
    lib: libloading::Library,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Handle(u64);

const DATA_KIND_SOURCE: c_int = 1;
const DATA_KIND_LOG: c_int = 5;
const DATA_KIND_EXECUTABLE: c_int = 8;
const ACTION_ASSEMBLE_SOURCE_TO_RELOCATABLE: c_int = 8;
const ACTION_LINK_RELOCATABLE_TO_EXECUTABLE: c_int = 7;

impl Comgr {
    fn open(path: &str) -> Comgr {
        // SAFETY: ROCm's comgr, whose initializers only set up LLVM.
        let lib = unsafe { libloading::Library::new(path) }.unwrap_or_else(|e| die(&format!("{path}: {e}")));
        Comgr { lib }
    }

    /// The function `name` of the library, of type `F` (amd_comgr.h's signature).
    fn f<F: Copy>(&self, name: &str) -> F {
        // SAFETY: the caller names the function's amd_comgr.h signature as F.
        unsafe { *self.lib.get::<F>(name.as_bytes()).unwrap_or_else(|e| die(&format!("comgr {name}: {e}"))) }
    }

    fn version(&self) -> String {
        let (mut major, mut minor) = (0usize, 0usize);
        // SAFETY: two writable sizes.
        unsafe {
            self.f::<unsafe extern "C" fn(*mut usize, *mut usize)>("amd_comgr_get_version")(&mut major, &mut minor)
        };
        format!("{major}.{minor}")
    }

    fn check(&self, status: c_int, what: &str) -> Result<(), String> {
        if status == 0 { Ok(()) } else { Err(format!("comgr {what}: status {status}")) }
    }

    fn create(&self, name: &str) -> Handle {
        let mut h = Handle::default();
        // SAFETY: a create function taking only its output handle.
        let s = unsafe { self.f::<unsafe extern "C" fn(*mut Handle) -> c_int>(name)(&mut h) };
        self.check(s, name).unwrap_or_else(|e| die(&e));
        h
    }

    /// The first data of `kind` in the data set, if any.
    fn data(&self, set: Handle, kind: c_int) -> Option<Vec<u8>> {
        type Count = unsafe extern "C" fn(Handle, c_int, *mut usize) -> c_int;
        type Get = unsafe extern "C" fn(Handle, c_int, usize, *mut Handle) -> c_int;
        type Bytes = unsafe extern "C" fn(Handle, *mut usize, *mut c_char) -> c_int;
        type Release = unsafe extern "C" fn(Handle) -> c_int;
        let mut n = 0;
        // SAFETY: a data set of comgr's and writable outputs; the buffer holds the size comgr gave.
        unsafe {
            if self.f::<Count>("amd_comgr_action_data_count")(set, kind, &mut n) != 0 || n < 1 {
                return None;
            }
            let mut d = Handle::default();
            if self.f::<Get>("amd_comgr_action_data_get_data")(set, kind, 0, &mut d) != 0 {
                return None;
            }
            let mut size = 0;
            self.f::<Bytes>("amd_comgr_get_data")(d, &mut size, std::ptr::null_mut());
            let mut buf = vec![0u8; size];
            self.f::<Bytes>("amd_comgr_get_data")(d, &mut size, buf.as_mut_ptr().cast());
            self.f::<Release>("amd_comgr_release_data")(d);
            Some(buf)
        }
    }

    /// `comgr::BuildAsm`: `text` named `name` assembled with `options`, then linked to an executable.
    fn assemble(&self, name: &str, text: &str, options: &[&str]) -> Result<Vec<u8>, String> {
        type CreateData = unsafe extern "C" fn(c_int, *mut Handle) -> c_int;
        type SetData = unsafe extern "C" fn(Handle, usize, *const c_char) -> c_int;
        type SetName = unsafe extern "C" fn(Handle, *const c_char) -> c_int;
        type Add = unsafe extern "C" fn(Handle, Handle) -> c_int;
        type SetIsa = unsafe extern "C" fn(Handle, *const c_char) -> c_int;
        type SetLogging = unsafe extern "C" fn(Handle, bool) -> c_int;
        type SetOptions = unsafe extern "C" fn(Handle, *const *const c_char, usize) -> c_int;
        type Act = unsafe extern "C" fn(c_int, Handle, Handle, Handle) -> c_int;
        type Destroy = unsafe extern "C" fn(Handle) -> c_int;
        let cstr = |s: &str| std::ffi::CString::new(s).unwrap_or_else(|_| die(&format!("{s}: a NUL")));
        let (cname, isa) = (cstr(name), cstr(ISA));
        let opts: Vec<std::ffi::CString> = options.iter().map(|o| cstr(o)).collect();
        let ptrs: Vec<*const c_char> = opts.iter().map(|o| o.as_ptr()).collect();
        let mut src = Handle::default();
        // SAFETY: amd_comgr.h's functions with handles comgr made, and buffers alive for each call.
        unsafe {
            self.check(self.f::<CreateData>("amd_comgr_create_data")(DATA_KIND_SOURCE, &mut src), "create_data")?;
            let s = self.f::<SetData>("amd_comgr_set_data")(src, text.len(), text.as_ptr().cast());
            self.check(s, "set_data")?;
            self.check(self.f::<SetName>("amd_comgr_set_data_name")(src, cname.as_ptr()), "set_data_name")?;
            let inputs = self.create("amd_comgr_create_data_set");
            self.check(self.f::<Add>("amd_comgr_data_set_add")(inputs, src), "data_set_add")?;
            let action = self.create("amd_comgr_create_action_info");
            self.check(self.f::<SetIsa>("amd_comgr_action_info_set_isa_name")(action, isa.as_ptr()), "isa")?;
            self.check(self.f::<SetLogging>("amd_comgr_action_info_set_logging")(action, true), "logging")?;
            let set_options = self.f::<SetOptions>("amd_comgr_action_info_set_option_list");
            self.check(set_options(action, ptrs.as_ptr(), ptrs.len()), "options")?;
            let reloc = self.create("amd_comgr_create_data_set");
            let exe = self.create("amd_comgr_create_data_set");
            let act = self.f::<Act>("amd_comgr_do_action");
            let built = self
                .check(act(ACTION_ASSEMBLE_SOURCE_TO_RELOCATABLE, action, inputs, reloc), "assemble")
                .and_then(|()| self.check(set_options(action, std::ptr::null(), 0), "options"))
                .and_then(|()| self.check(act(ACTION_LINK_RELOCATABLE_TO_EXECUTABLE, action, reloc, exe), "link"));
            let out = match built {
                Err(e) => {
                    let log = self.data(reloc, DATA_KIND_LOG).unwrap_or_default();
                    Err(format!("{name}: {e}: {}", String::from_utf8_lossy(&log)))
                }
                Ok(()) => self.data(exe, DATA_KIND_EXECUTABLE).ok_or_else(|| format!("{name}: no executable")),
            };
            for set in [inputs, reloc, exe] {
                self.f::<Destroy>("amd_comgr_destroy_data_set")(set);
            }
            self.f::<Destroy>("amd_comgr_destroy_action_info")(action);
            self.f::<Destroy>("amd_comgr_release_data")(src);
            out
        }
    }
}

/// `cargo xtask gen miopen-gtc MIOPEN`.
pub fn gtc(args: &[&str]) {
    let [miopen] = args else { die("gen miopen-gtc: give MIOPEN (projects/miopen)") };
    let config = re(concat!(
        r#"\{\s*"(fwd|bwd|wrw)",\s*"nhwc",\s*(\w+),((?:\s*\d+\s*,){17})\s*\{([^}]*)\},\s*\{([^}]*)\},"#,
        r#"\s*\{([^}]*)\},\s*\{([^}]*)\}\s*\}"#
    ));
    let tile = re(r"make_tuple\((\d+),\s*(\d+),\s*(\d+)\)");
    let mut out = vec![
        "//! Generated from MIOpen's GTC NHWC solvers by `cargo xtask gen miopen-gtc`; do not edit.".to_string(),
        "//! Each direction's performance configs in `Get*XdlopsNHWCConfigList` order and the macro tiles".to_string(),
        "//! `HeuristicInit` tries per type (`tile_list_*`), from `src/solver/conv/conv_asm_implicit_gemm_gtc_*_nhwc.cpp`."
            .to_string(),
        String::new(),
        "use super::gtc::Cfg;".to_string(),
        "use zlocm_dnn_sys::miopenDataType_t::*;".to_string(),
        String::new(),
    ];
    for d in ["fwd", "bwd", "wrw"] {
        let text = read(Path::new(miopen).join(format!("src/solver/conv/conv_asm_implicit_gemm_gtc_{d}_nhwc.cpp")));
        let cap = format!("{}{}", d[..1].to_uppercase(), &d[1..]);
        let list = body(&text, &format!("Get{cap}XdlopsNHWCConfigList()"));
        let mut rows = Vec::new();
        for m in config.captures_iter(list) {
            if &m[1] != d || !matches!(&m[2], "miopenFloat" | "miopenHalf" | "miopenBFloat16") {
                die(&format!("{d}: a config of {} {}", &m[1], &m[2]));
            }
            rows.push(format!(
                "    Cfg::new({}, {:?}, {:?}, {:?}, {:?}, {:?}),",
                &m[2],
                ints(&m[3]),
                ints(&m[4]),
                ints(&m[5]),
                ints(&m[6]),
                ints(&m[7])
            ));
        }
        if rows.is_empty() || list.matches("{\"").count() != rows.len() {
            die(&format!("{d}: {} configs read of {}", rows.len(), list.matches("{\"").count()));
        }
        out.push("#[rustfmt::skip]".to_string());
        out.push(format!("pub(super) static {}: [Cfg; {}] = [", d.to_uppercase(), rows.len()));
        out.extend(rows);
        out.push("];".to_string());
        out.push(String::new());
        let heur = body(&text, "XdlopsNHWC::HeuristicInit(");
        for (t, name) in [("fp32", "FP32"), ("fp16", "FP16"), ("bfp16", "BF16")] {
            let from = &heur[heur.find(&format!("tile_list_{t} =")).unwrap_or_else(|| die(&format!("{d}: {t}")))..];
            let list = &from[..from.find("};").unwrap_or_else(|| die(&format!("{d}: {t} unclosed")))];
            let tiles: Vec<String> =
                tile.captures_iter(list).map(|m| format!("({}, {}, {})", &m[1], &m[2], &m[3])).collect();
            if tiles.is_empty() {
                die(&format!("{d}: no {t} tiles"));
            }
            out.push("#[rustfmt::skip]".to_string());
            out.push(format!(
                "pub(super) static {}_TILES_{name}: [(usize, usize, usize); {}] = [",
                d.to_uppercase(),
                tiles.len()
            ));
            out.push(format!("    {},", tiles.join(", ")));
            out.push("];".to_string());
            out.push(String::new());
        }
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    let path = root().join("crates/zlocm-dnn/src/conv/gtc_table.rs");
    write(&path, &(out.join("\n") + "\n"));
    println!("{}", path.display());
}

/// The braced block opening after the first `start` in `text`.
fn body<'a>(text: &'a str, start: &str) -> &'a str {
    let at = text.find(start).unwrap_or_else(|| die(&format!("no {start}")));
    let i = at + text[at..].find('{').unwrap_or_else(|| die(&format!("no block after {start}")));
    let mut depth = 0i32;
    for (j, c) in text[i..].char_indices() {
        depth += match c {
            '{' => 1,
            '}' => -1,
            _ => 0,
        };
        if depth == 0 {
            return &text[i..i + j + 1];
        }
    }
    die(&format!("{start}: unclosed"))
}

/// The integers of a comma- or space-separated list.
fn ints(s: &str) -> Vec<i64> {
    s.replace(',', " ")
        .split_whitespace()
        .map(|x| x.parse().unwrap_or_else(|_| die(&format!("{x}: not a number"))))
        .collect()
}
