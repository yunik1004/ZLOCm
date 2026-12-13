//! hipRTC as ROCm 7.2.4's (clr's `hipamd/src/hiprtc/hiprtc.cpp` and `hiprtcInternal.cpp`): programs compiled by
//! ROCm's code object manager with AMD's options, HIP's runtime header (`hiprtc_runtime.h`, from the image's
//! `libhiprtc-builtins.so.7`) included, for the architecture the options name or else the current device's; name
//! expressions resolved by comgr; links through `zlocm_comgr::link::LinkProgram`. Each call holds one lock, as
//! `HIPRTC_INIT_API` does.
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

use std::collections::{BTreeMap, btree_map::Entry};
use std::ffi::{CStr, CString, OsStr, c_char, c_int, c_uint, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use zlocm_comgr::link::LinkProgram;
use zlocm_comgr::{Comgr, DataSet, kind};
use zlocm_rtc_sys::*;

pub use zlocm_entry::FromC;

/// libhiprtc, the library whose return values `Ret` gives.
pub struct Rtc;

// `hiprtcResult` is `c_uint`.
impl zlocm_entry::Ret<Rtc> for hiprtcResult {
    fn unimplemented() -> Self {
        HIPRTC_ERROR_INTERNAL_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != HIPRTC_SUCCESS).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<Rtc> for *const c_char {
    fn unimplemented() -> Self {
        std::ptr::null()
    }
}

/// `g_hiprtcInitlock`, held for each call.
static LOCK: Mutex<()> = Mutex::new(());

/// Runs an implemented entry point under the library's lock.
pub fn call<R: zlocm_entry::Ret<Rtc>>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Rtc, R>(name, || {
        let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        f()
    })
}

/// An entry point zlocm does not implement: logged once. None is left.
#[allow(dead_code)]
pub fn unimplemented<R: zlocm_entry::Ret<Rtc>>(name: &str) -> R {
    zlocm_entry::unimplemented::<Rtc, R>(name)
}

/// HIP's version of the image (`hip_version.h`), which `--hip-version` and the `HIP_VERSION_*` macros pass.
const HIP_VERSION: (u32, u32, u32) = (7, 2, 53211);

/// The directory of this library, where AMD's finds what it loads first (its `$ORIGIN` run path).
fn own_dir() -> Option<String> {
    zlocm_entry::own_path().and_then(|p| p.rsplit_once('/').map(|(d, _)| d.to_string()))
}

/// HIP's runtime header for hipRTC (`__hipRTC_header`, which AMD's libhiprtc embeds and `libhiprtc-builtins.so.7`
/// exports): from the builtins library beside this one, on the loader's path, or ROCm's.
fn builtin_header() -> Result<&'static [u8], String> {
    static H: OnceLock<Result<(libloading::Library, &'static [u8]), String>> = OnceLock::new();
    H.get_or_init(|| {
        let places = own_dir()
            .map(|d| format!("{d}/libhiprtc-builtins.so.7"))
            .into_iter()
            .chain(["libhiprtc-builtins.so.7".to_string(), "/opt/rocm/lib/libhiprtc-builtins.so.7".to_string()]);
        let lib = zlocm_entry::open_first(places).map_err(|e| format!("libhiprtc-builtins.so.7 not found ({e})"))?;
        // SAFETY: the builtins library exports the header as `const char[]` and its size as `unsigned`, which live
        // as long as the library, kept with them. ROCm 7.2.4's size is not 4-byte aligned (at 0x91e62), which AMD's
        // libhiprtc reads as x86 allows.
        let header = unsafe {
            let data = *lib.get::<*const u8>(b"__hipRTC_header\0").map_err(|e| e.to_string())?;
            let size = *lib.get::<*const c_uint>(b"__hipRTC_header_size\0").map_err(|e| e.to_string())?;
            std::slice::from_raw_parts(data, size.read_unaligned() as usize)
        };
        Ok((lib, header))
    })
    .as_ref()
    .map(|(_, h)| *h)
    .map_err(Clone::clone)
}

/// `RTCProgram::findIsa`: the current HIP device's ISA, through the HIP runtime this process uses (the one beside
/// this library, the one loaded, or `libamdhip64.so`), as AMD's loads `libamdhip64.so`. On failure, why is appended
/// to `log` as AMD's says it.
pub fn find_isa(log: &mut Vec<u8>) -> Option<String> {
    const RTLD_LAZY: c_int = 1;
    const RTLD_NOLOAD: c_int = 4;
    let beside = own_dir().map(|d| format!("{d}/libamdhip64.so"));
    let lib = beside
        .iter()
        // SAFETY: loading the HIP runtime runs its initializers, as AMD's hipRTC does.
        .find_map(|p| unsafe { libloading::os::unix::Library::open(Some(p), RTLD_LAZY | RTLD_NOLOAD) }.ok())
        .or_else(|| unsafe {
            // SAFETY: as above.
            libloading::os::unix::Library::open(Some("libamdhip64.so.7"), RTLD_LAZY | RTLD_NOLOAD).ok()
        })
        .or_else(|| unsafe { libloading::os::unix::Library::new("libamdhip64.so").ok() });
    let Some(lib) = lib else {
        log.extend_from_slice(
            b"hip runtime failed to load.\nError: Please provide architecture for which code is to be generated.\n",
        );
        return None;
    };
    type GetDevice = unsafe extern "C" fn(*mut c_int) -> c_uint;
    type GetProps = unsafe extern "C" fn(*mut zlocm_hip_sys::hipDeviceProp_tR0600, c_int) -> c_uint;
    // SAFETY: HIP's functions with these signatures.
    let (get_device, get_props) = unsafe {
        let d = lib.get::<GetDevice>(b"hipGetDevice\0").ok().map(|s| *s);
        let p = lib.get::<GetProps>(b"hipGetDevicePropertiesR0600\0").or_else(|_| lib.get(b"hipGetDeviceProperties\0"));
        (d, p.ok().map(|s| *s))
    };
    let (Some(get_device), Some(get_props)) = (get_device, get_props) else {
        log.extend_from_slice(
            b"ISA cannot be found from hip runtime.\nError: Please provide architecture for which code is to be generated.\n",
        );
        return None;
    };
    let mut device = 0;
    // SAFETY: writes the device.
    if unsafe { get_device(&mut device) } != 0 {
        return None;
    }
    let mut props = zlocm_hip_sys::hipDeviceProp_tR0600::default();
    // SAFETY: writes the properties.
    if unsafe { get_props(&mut props, device) } != 0 {
        return None;
    }
    // SAFETY: a NUL-terminated name within the array.
    let arch = unsafe { CStr::from_ptr(props.gcnArchName.as_ptr()) }.to_string_lossy();
    Some(format!("amdgcn-amd-amdhsa--{arch}"))
}

#[derive(Default)]
enum CompileOutput {
    #[default]
    Empty,
    Executable(Vec<u8>),
    Bitcode(Vec<u8>),
}

/// A program (`RTCCompileProgram`).
struct Program {
    c: &'static Comgr,
    build_log: Vec<u8>,
    output: CompileOutput,
    compile_input: DataSet,
    source_code: String,
    source_name: String,
    mangled_names: BTreeMap<String, CString>,
    // Previously returned name pointers remain valid until the program is destroyed.
    previous_names: Vec<CString>,
    compile_options: Vec<String>,
}

impl Program {
    /// A program with the builtin header and AMD's compile options (the constructor); `None` when comgr or the
    /// header cannot be loaded.
    fn new() -> Option<Program> {
        let c = zlocm_comgr::comgr().map_err(|e| zlocm_entry::warn_once(&e)).ok()?;
        let header = builtin_header().map_err(|e| zlocm_entry::warn_once(&e)).ok()?;
        let compile_input = DataSet::new(c)?;
        if !zlocm_comgr::add_code_obj_data(&compile_input, header, "hiprtc_runtime.h", kind::INCLUDE) {
            return None;
        }
        let (major, minor, patch) = HIP_VERSION;
        let mut compile_options = vec!["-O3".to_string()];
        if !zlocm_comgr::flag_bool("GPU_ENABLE_WGP_MODE", true) {
            compile_options.push("-mcumode".into());
        }
        compile_options.extend([
            format!("--hip-version={major}.{minor}.{patch}"),
            format!("-DHIP_VERSION_MAJOR={major}"),
            format!("-DHIP_VERSION_MINOR={minor}"),
            format!("-DHIP_VERSION_PATCH={patch}"),
            "-Wno-gnu-line-marker".into(),
            "-Wno-missing-prototypes".into(),
        ]);
        zlocm_comgr::append_options("HIPRTC_COMPILE_OPTIONS_APPEND", &mut compile_options);
        Some(Program {
            c,
            build_log: Vec::new(),
            output: CompileOutput::default(),
            compile_input,
            source_code: String::new(),
            source_name: String::new(),
            mangled_names: BTreeMap::new(),
            previous_names: Vec::new(),
            compile_options,
        })
    }

    /// `transformOptions`: `-hip-pch` dropped, `--gpu-architecture=` made `--offload-arch=`, and the ISA from the
    /// first option naming an architecture or else the current device's.
    fn compile_isa(&mut self, options: &mut Vec<String>) -> Option<String> {
        let value = |o: &str| o.split_once('=').map_or(String::new(), |(_, v)| v.to_string());
        for o in options.iter_mut() {
            if o == "-hip-pch" {
                o.clear();
            } else if o.starts_with("--gpu-architecture=") {
                *o = format!("--offload-arch={}", value(o));
            }
        }
        options.retain(|o| !o.is_empty());
        if let Some(o) = options.iter().find(|o| o.contains("--offload-arch=")) {
            return Some(format!("amdgcn-amd-amdhsa--{}", value(o)));
        }
        find_isa(&mut self.build_log)
    }

    /// `compile`.
    fn compile(&mut self, options: &[String], fgpu_rdc: bool) -> bool {
        self.build_log.clear();
        let mut opts = self.compile_options.clone();
        opts.extend_from_slice(options);
        let Some(isa) = self.compile_isa(&mut opts) else { return false };
        if !self.compile_input.remove(kind::SOURCE)
            || !zlocm_comgr::add_code_obj_data(
                &self.compile_input,
                self.source_code.as_bytes(),
                &self.source_name,
                kind::SOURCE,
            )
        {
            return false;
        }
        let output = if fgpu_rdc {
            zlocm_comgr::compile_to_bitcode(&self.compile_input, &isa, &opts, &mut self.build_log)
        } else {
            zlocm_comgr::compile_to_executable(&self.compile_input, &isa, &opts, &[], &mut self.build_log)
        };
        let Some(bytes) = output else { return false };
        if !self.mangled_names.is_empty() {
            let mut names = self.mangled_names.clone();
            if !zlocm_comgr::fill_mangled_names(self.c, &bytes, &mut names, fgpu_rdc) {
                return false;
            }
            for (expression, lowered) in names {
                let symbol = self.mangled_names.get_mut(&expression).unwrap();
                if *symbol != lowered {
                    let previous = std::mem::replace(symbol, lowered);
                    if !previous.as_bytes().is_empty() {
                        self.previous_names.push(previous);
                    }
                }
            }
        }
        self.output = if fgpu_rdc { CompileOutput::Bitcode(bytes) } else { CompileOutput::Executable(bytes) };
        true
    }

    fn executable(&self) -> &[u8] {
        match &self.output {
            CompileOutput::Executable(code) => code,
            _ => &[],
        }
    }

    fn bitcode(&self) -> Option<&[u8]> {
        match &self.output {
            CompileOutput::Bitcode(code) if !code.is_empty() => Some(code),
            _ => None,
        }
    }

    /// `trackMangledName`: the expression recorded and a reference to it appended to the source, which comgr maps
    /// to its symbol after compiling.
    fn track_mangled_name(&mut self, name: &str) -> bool {
        let stripped = strip_named_expression(name);
        if stripped.is_empty() {
            return false;
        }
        let Entry::Vacant(entry) = self.mangled_names.entry(stripped.clone()) else { return true };
        entry.insert(CString::default());
        let n = self.mangled_names.len();
        self.source_code += &format!(
            "\n static __device__ const void* __amdgcn_name_expr_{n}[]= {{\"{stripped}\", (void*)&{stripped}}};\n static auto __amdgcn_name_expr_stub_{n} = __amdgcn_name_expr_{n};\n"
        );
        true
    }
}

/// `stripNamedExpression`: a trailing `)` and what precedes the first `(` dropped, then a leading `&`.
fn strip_named_expression(name: &str) -> String {
    let mut s = name.to_string();
    if s.ends_with(')') {
        s.pop();
        s = s.find('(').map_or(String::new(), |p| s[p..].to_string());
    }
    if s.starts_with('&') {
        s.remove(0);
    }
    s
}

/// The program behind a handle.
///
/// # Safety
/// `p` is null or a handle `hiprtcCreateProgram` made and `hiprtcDestroyProgram` has not freed, used by one call at
/// a time.
unsafe fn program<'a>(p: hiprtcProgram) -> Option<&'a mut Program> {
    // SAFETY: the caller's.
    unsafe { (p as *mut Program).as_mut() }
}

/// A C string argument; `None` for null.
///
/// # Safety
/// `s` is null or a C string.
unsafe fn string(s: *const c_char) -> Option<String> {
    // SAFETY: the caller's.
    unsafe { s.as_ref() }.map(|s| unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned())
}

/// A name made unique by `mkstemp` in the working directory, the file it makes removed (`GenerateUniqueFileName`).
fn unique_name(template: &str) -> String {
    unsafe extern "C" {
        fn mkstemp(template: *mut c_char) -> c_int;
        fn unlink(path: *const c_char) -> c_int;
        fn close(fd: c_int) -> c_int;
    }
    let mut buf = template.as_bytes().to_vec();
    buf.push(0);
    // SAFETY: a writable NUL-terminated template; the file it makes, if any, is closed and removed.
    unsafe {
        let fd = mkstemp(buf.as_mut_ptr().cast());
        unlink(buf.as_ptr().cast());
        if fd >= 0 {
            close(fd);
        }
    }
    buf.pop();
    String::from_utf8_lossy(&buf).into_owned()
}

pub fn hiprtcGetErrorString(x: hiprtcResult) -> *const c_char {
    let s: &'static CStr = match x {
        HIPRTC_SUCCESS => c"HIPRTC_SUCCESS",
        HIPRTC_ERROR_OUT_OF_MEMORY => c"HIPRTC_ERROR_OUT_OF_MEMORY",
        HIPRTC_ERROR_PROGRAM_CREATION_FAILURE => c"HIPRTC_ERROR_PROGRAM_CREATION_FAILURE",
        HIPRTC_ERROR_INVALID_INPUT => c"HIPRTC_ERROR_INVALID_INPUT",
        HIPRTC_ERROR_INVALID_PROGRAM => c"HIPRTC_ERROR_INVALID_PROGRAM",
        HIPRTC_ERROR_INVALID_OPTION => c"HIPRTC_ERROR_INVALID_OPTION",
        HIPRTC_ERROR_COMPILATION => c"HIPRTC_ERROR_COMPILATION",
        HIPRTC_ERROR_BUILTIN_OPERATION_FAILURE => c"HIPRTC_ERROR_BUILTIN_OPERATION_FAILURE",
        HIPRTC_ERROR_NO_NAME_EXPRESSIONS_AFTER_COMPILATION => c"HIPRTC_ERROR_NO_NAME_EXPRESSIONS_AFTER_COMPILATION",
        HIPRTC_ERROR_NO_LOWERED_NAMES_BEFORE_COMPILATION => c"HIPRTC_ERROR_NO_LOWERED_NAMES_BEFORE_COMPILATION",
        HIPRTC_ERROR_NAME_EXPRESSION_NOT_VALID => c"HIPRTC_ERROR_NAME_EXPRESSION_NOT_VALID",
        HIPRTC_ERROR_INTERNAL_ERROR => c"HIPRTC_ERROR_INTERNAL_ERROR",
        HIPRTC_ERROR_LINKING => c"HIPRTC_ERROR_LINKING",
        _ => return std::ptr::null(),
    };
    s.as_ptr()
}

pub unsafe fn hiprtcVersion(major: *mut c_int, minor: *mut c_int) -> hiprtcResult {
    if major.is_null() || minor.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: both writable. AMD's reports 9.0.
    unsafe {
        *major = 9;
        *minor = 0;
    }
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcCreateProgram(
    prog: *mut hiprtcProgram,
    src: *const c_char,
    name: *const c_char,
    num_headers: c_int,
    headers: *const *const c_char,
    header_names: *const *const c_char,
) -> hiprtcResult {
    if prog.is_null() {
        return HIPRTC_ERROR_INVALID_PROGRAM;
    }
    if num_headers < 0 || (num_headers != 0 && (headers.is_null() || header_names.is_null())) {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    let Some(mut p) = Program::new() else { return HIPRTC_ERROR_PROGRAM_CREATION_FAILURE };
    // SAFETY: C strings when not null.
    let name = unsafe { string(name) }.unwrap_or_default();
    let name = if name.is_empty() { unique_name("CompileSourceXXXXXX") } else { name };
    // `addSource`: a source and a name, neither empty.
    let Some(source) = (unsafe { string(src) }).filter(|s| !s.is_empty()) else { return HIPRTC_ERROR_INVALID_INPUT };
    p.source_code += &source;
    p.source_name = name;
    for k in 0..num_headers as usize {
        // SAFETY: the caller passes `num_headers` C strings in each array.
        let (header, header_name) = unsafe { (string(*headers.add(k)), string(*header_names.add(k))) };
        let (Some(header), Some(header_name)) = (header, header_name) else { return HIPRTC_ERROR_INVALID_INPUT };
        if header.is_empty()
            || header_name.is_empty()
            || !zlocm_comgr::add_code_obj_data(&p.compile_input, header.as_bytes(), &header_name, kind::INCLUDE)
        {
            return HIPRTC_ERROR_INVALID_INPUT;
        }
    }
    // SAFETY: `prog` is writable.
    unsafe { *prog = Box::into_raw(Box::new(p)) as hiprtcProgram };
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcCompileProgram(prog: hiprtcProgram, n: c_int, options: *const *const c_char) -> hiprtcResult {
    // SAFETY: the caller's handle.
    let Some(p) = (unsafe { program(prog) }) else { return HIPRTC_ERROR_INVALID_PROGRAM };
    if n < 0 || (n > 0 && options.is_null()) {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    let mut fgpu_rdc = false;
    let mut no_builtin_header = false;
    let mut opts = Vec::new();
    for k in 0..n as usize {
        // SAFETY: the caller passes `n` C strings.
        let Some(o) = (unsafe { string(*options.add(k)) }) else { return HIPRTC_ERROR_INVALID_INPUT };
        if o == "-fgpu-rdc" {
            fgpu_rdc = true;
        }
        if o == "--hiprtc-no-builtin-header" {
            no_builtin_header = true;
        } else {
            opts.push(o);
        }
    }
    let mut compile_options = Vec::new();
    if !no_builtin_header {
        compile_options.extend(["-D__HIPCC_RTC__", "-nogpuinc", "-include", "hiprtc_runtime.h"].map(String::from));
    }
    compile_options.extend(opts);
    if !p.compile(&compile_options, fgpu_rdc) {
        return HIPRTC_ERROR_COMPILATION;
    }
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcAddNameExpression(prog: hiprtcProgram, name_expression: *const c_char) -> hiprtcResult {
    // SAFETY: a C string when not null.
    let Some(name) = (unsafe { string(name_expression) }) else { return HIPRTC_ERROR_INVALID_INPUT };
    // SAFETY: the caller's handle.
    let Some(p) = (unsafe { program(prog) }) else { return HIPRTC_ERROR_INVALID_PROGRAM };
    if !p.track_mangled_name(&name) {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcGetLoweredName(
    prog: hiprtcProgram,
    name_expression: *const c_char,
    lowered: *mut *const c_char,
) -> hiprtcResult {
    // SAFETY: a C string when not null.
    let Some(name) = (unsafe { string(name_expression) }) else { return HIPRTC_ERROR_INVALID_INPUT };
    if lowered.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: the caller's handle.
    let Some(p) = (unsafe { program(prog) }) else { return HIPRTC_ERROR_INVALID_PROGRAM };
    match p.mangled_names.get(&strip_named_expression(&name)) {
        Some(symbol) if !symbol.is_empty() => {
            // SAFETY: `lowered` is writable; the name lives as long as the program.
            unsafe { *lowered = symbol.as_ptr() };
            HIPRTC_SUCCESS
        }
        _ => HIPRTC_ERROR_NAME_EXPRESSION_NOT_VALID,
    }
}

pub unsafe fn hiprtcDestroyProgram(prog: *mut hiprtcProgram) -> hiprtcResult {
    if prog.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: `prog` holds a handle hiprtcCreateProgram made (or null), freed once.
    let p = unsafe { *prog };
    if !p.is_null() {
        drop(unsafe { Box::from_raw(p as *mut Program) });
    }
    HIPRTC_SUCCESS
}

/// Copies `bytes` to `dst` (`::memcpy`).
///
/// # Safety
/// `dst` has room for `bytes`.
unsafe fn copy_out(bytes: &[u8], dst: *mut c_char) {
    // SAFETY: the caller's.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst.cast(), bytes.len()) };
}

pub unsafe fn hiprtcGetCodeSize(prog: hiprtcProgram, size: *mut usize) -> hiprtcResult {
    if size.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: the caller's handle.
    let Some(p) = (unsafe { program(prog) }) else { return HIPRTC_ERROR_INVALID_PROGRAM };
    // SAFETY: `size` is writable.
    unsafe { *size = p.executable().len() };
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcGetCode(prog: hiprtcProgram, code: *mut c_char) -> hiprtcResult {
    if code.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: the caller's handle.
    let Some(p) = (unsafe { program(prog) }) else { return HIPRTC_ERROR_INVALID_PROGRAM };
    // SAFETY: the caller sized `code` by hiprtcGetCodeSize.
    unsafe { copy_out(p.executable(), code) };
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcGetProgramLog(prog: hiprtcProgram, log: *mut c_char) -> hiprtcResult {
    if log.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: the caller's handle.
    let Some(p) = (unsafe { program(prog) }) else { return HIPRTC_ERROR_INVALID_PROGRAM };
    // SAFETY: the caller sized `log` by hiprtcGetProgramLogSize.
    unsafe { copy_out(&p.build_log, log) };
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcGetProgramLogSize(prog: hiprtcProgram, size: *mut usize) -> hiprtcResult {
    if size.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: the caller's handle.
    let Some(p) = (unsafe { program(prog) }) else { return HIPRTC_ERROR_INVALID_PROGRAM };
    // SAFETY: `size` is writable.
    unsafe { *size = p.build_log.len() };
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcGetBitcode(prog: hiprtcProgram, bitcode: *mut c_char) -> hiprtcResult {
    if bitcode.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: the caller's handle.
    let Some(p) = (unsafe { program(prog) }) else { return HIPRTC_ERROR_INVALID_PROGRAM };
    let Some(bytes) = p.bitcode() else { return HIPRTC_ERROR_INVALID_PROGRAM };
    // SAFETY: the caller sized `bitcode` by hiprtcGetBitcodeSize.
    unsafe { copy_out(bytes, bitcode) };
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcGetBitcodeSize(prog: hiprtcProgram, size: *mut usize) -> hiprtcResult {
    if size.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: the caller's handle.
    let Some(p) = (unsafe { program(prog) }) else { return HIPRTC_ERROR_INVALID_PROGRAM };
    let Some(bytes) = p.bitcode() else { return HIPRTC_ERROR_INVALID_PROGRAM };
    // SAFETY: `size` is writable.
    unsafe { *size = bytes.len() };
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcLinkCreate(
    n: c_uint,
    options: *mut hipJitOption,
    values: *mut *mut c_void,
    state: *mut hiprtcLinkState,
) -> hiprtcResult {
    if state.is_null() || (n != 0 && (options.is_null() || values.is_null())) {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    let Some(link) = LinkProgram::create(find_isa) else { return HIPRTC_ERROR_PROGRAM_CREATION_FAILURE };
    // SAFETY: just made; the caller passes `n` options and values.
    if !unsafe { (*link).add_linker_options(n, options, values) } {
        // SAFETY: just made; AMD's leaks it here and returns no handle.
        unsafe { LinkProgram::destroy(link.cast()) };
        return HIPRTC_ERROR_INVALID_OPTION;
    }
    // SAFETY: `state` is writable.
    unsafe { *state = link.cast() };
    HIPRTC_SUCCESS
}

/// The input types hipRTC's links refuse: CUDA's, and SPIR-V.
fn refused(t: hipJitInputType) -> bool {
    matches!(
        t,
        hipJitInputCubin
            | hipJitInputPtx
            | hipJitInputFatBinary
            | hipJitInputObject
            | hipJitInputLibrary
            | hipJitInputNvvm
            | hipJitInputSpirv
    )
}

pub unsafe fn hiprtcLinkAddFile(
    state: hiprtcLinkState,
    t: hipJitInputType,
    path: *const c_char,
    _n: c_uint,
    _options: *mut hipJitOption,
    _values: *mut *mut c_void,
) -> hiprtcResult {
    if state.is_null() || path.is_null() || refused(t) {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: a handle hiprtcLinkCreate made, used by one call at a time.
    let Some(link) = (unsafe { LinkProgram::valid(state.cast()) }) else { return HIPRTC_ERROR_INVALID_INPUT };
    // SAFETY: `path` is a non-null C string.
    let path = Path::new(OsStr::from_bytes(unsafe { CStr::from_ptr(path) }.to_bytes()));
    if !link.add_file(path, t) {
        return HIPRTC_ERROR_PROGRAM_CREATION_FAILURE;
    }
    HIPRTC_SUCCESS
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hiprtcLinkAddData(
    state: hiprtcLinkState,
    t: hipJitInputType,
    image: *mut c_void,
    size: usize,
    name: *const c_char,
    _n: c_uint,
    _options: *mut hipJitOption,
    _values: *mut *mut c_void,
) -> hiprtcResult {
    if image.is_null() || size == 0 || refused(t) {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: a C string when not null.
    let name = unsafe { string(name) }.unwrap_or_default();
    // SAFETY: a handle hiprtcLinkCreate made, used by one call at a time.
    let Some(link) = (unsafe { LinkProgram::valid(state.cast()) }) else { return HIPRTC_ERROR_INVALID_INPUT };
    // SAFETY: `image` holds `size` bytes.
    let bytes = unsafe { std::slice::from_raw_parts(image as *const u8, size) };
    if !link.add_data(bytes, &name, t) {
        return HIPRTC_ERROR_PROGRAM_CREATION_FAILURE;
    }
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcLinkComplete(state: hiprtcLinkState, out: *mut *mut c_void, size: *mut usize) -> hiprtcResult {
    if out.is_null() || size.is_null() {
        return HIPRTC_ERROR_INVALID_INPUT;
    }
    // SAFETY: a handle hiprtcLinkCreate made, used by one call at a time.
    let Some(link) = (unsafe { LinkProgram::valid(state.cast()) }) else { return HIPRTC_ERROR_INVALID_INPUT };
    let Some(code) = link.complete() else {
        if zlocm_entry::tracing() {
            eprintln!("zlocm: hiprtcLinkComplete failed:\n{}", String::from_utf8_lossy(&link.build_log));
        }
        return HIPRTC_ERROR_LINKING;
    };
    // SAFETY: both writable; the code stays in the link until hiprtcLinkDestroy.
    unsafe {
        *out = code.as_ptr() as *mut c_void;
        *size = code.len();
    }
    HIPRTC_SUCCESS
}

pub unsafe fn hiprtcLinkDestroy(state: hiprtcLinkState) -> hiprtcResult {
    // SAFETY: no reference to the link is alive between calls.
    if unsafe { LinkProgram::destroy(state.cast()) } { HIPRTC_SUCCESS } else { HIPRTC_ERROR_INVALID_INPUT }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-rtc/hiprtc.rs"]
mod tests;
