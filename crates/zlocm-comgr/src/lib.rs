//! ROCm's code object manager (`libamd_comgr.so.3`, from the ROCm image) loaded at run time, and the steps AMD's
//! runtime takes with it to compile HIP source and link device code: clr's `hipamd/src/hip_comgr_helper.cpp` of
//! ROCm 7.2.4, function for function (`compileToExecutable`, `compileToBitCode`, `linkLLVMBitcode`,
//! `createExecutable`, ...), each the same comgr actions with the same options, logs collected alike. `link` is its
//! `LinkProgram`, which `hipLink*` (libamdhip64) and `hiprtcLink*` (libhiprtc) share; `pch` builds
//! the precompiled headers of `__hipGetPCH`.

pub mod link;
pub mod pch;

use std::collections::BTreeMap;
use std::ffi::{CString, c_char, c_uint};
use std::sync::OnceLock;

/// A comgr handle (`amd_comgr_data_t`, `amd_comgr_data_set_t`, `amd_comgr_action_info_t`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Handle(pub u64);

/// `amd_comgr_status_t`.
pub type Status = c_uint;
pub const STATUS_SUCCESS: Status = 0;

/// `amd_comgr_data_kind_t` (amd_comgr.h).
pub mod kind {
    use std::ffi::c_uint;
    pub const UNDEF: c_uint = 0x0;
    pub const SOURCE: c_uint = 0x1;
    pub const INCLUDE: c_uint = 0x2;
    pub const LOG: c_uint = 0x5;
    pub const BC: c_uint = 0x6;
    pub const RELOCATABLE: c_uint = 0x7;
    pub const EXECUTABLE: c_uint = 0x8;
    pub const BYTES: c_uint = 0x9;
    pub const BC_BUNDLE: c_uint = 0x12;
    pub const AR_BUNDLE: c_uint = 0x13;
    pub const SPIRV: c_uint = 0x15;
}

/// `amd_comgr_action_kind_t` (amd_comgr.h).
pub mod action {
    use std::ffi::c_uint;
    pub const LINK_BC_TO_BC: c_uint = 0x3;
    pub const CODEGEN_BC_TO_RELOCATABLE: c_uint = 0x4;
    pub const LINK_RELOCATABLE_TO_EXECUTABLE: c_uint = 0x7;
    pub const COMPILE_SOURCE_WITH_DEVICE_LIBS_TO_BC: c_uint = 0xC;
    pub const COMPILE_SOURCE_TO_RELOCATABLE: c_uint = 0xD;
    pub const UNBUNDLE: c_uint = 0xF;
    pub const TRANSLATE_SPIRV_TO_BC: c_uint = 0x13;
}

/// `amd_comgr_language_t`: none, and HIP.
pub const LANGUAGE_NONE: c_uint = 0x0;
pub const LANGUAGE_HIP: c_uint = 0x3;

/// The comgr functions AMD's runtime calls, with amd_comgr.h's signatures.
pub struct Comgr {
    _lib: libloading::Library,
    create_data: unsafe extern "C" fn(c_uint, *mut Handle) -> Status,
    set_data: unsafe extern "C" fn(Handle, usize, *const c_char) -> Status,
    set_data_name: unsafe extern "C" fn(Handle, *const c_char) -> Status,
    get_data: unsafe extern "C" fn(Handle, *mut usize, *mut c_char) -> Status,
    release_data: unsafe extern "C" fn(Handle) -> Status,
    create_data_set: unsafe extern "C" fn(*mut Handle) -> Status,
    destroy_data_set: unsafe extern "C" fn(Handle) -> Status,
    data_set_add: unsafe extern "C" fn(Handle, Handle) -> Status,
    data_set_remove: unsafe extern "C" fn(Handle, c_uint) -> Status,
    action_data_count: unsafe extern "C" fn(Handle, c_uint, *mut usize) -> Status,
    action_data_get_data: unsafe extern "C" fn(Handle, c_uint, usize, *mut Handle) -> Status,
    create_action_info: unsafe extern "C" fn(*mut Handle) -> Status,
    destroy_action_info: unsafe extern "C" fn(Handle) -> Status,
    set_isa_name: unsafe extern "C" fn(Handle, *const c_char) -> Status,
    set_language: unsafe extern "C" fn(Handle, c_uint) -> Status,
    set_option_list: unsafe extern "C" fn(Handle, *const *const c_char, usize) -> Status,
    set_logging: unsafe extern "C" fn(Handle, bool) -> Status,
    set_bundle_entry_ids: unsafe extern "C" fn(Handle, *const *const c_char, usize) -> Status,
    set_device_lib_linking: unsafe extern "C" fn(Handle, bool) -> Status,
    do_action: unsafe extern "C" fn(c_uint, Handle, Handle, Handle) -> Status,
    populate_name_expression_map: unsafe extern "C" fn(Handle, *mut usize) -> Status,
    map_name_expression_to_symbol_name: unsafe extern "C" fn(Handle, *mut usize, *const c_char, *mut c_char) -> Status,
}

/// The places comgr is looked for: beside the zlocm library calling it (as AMD's libraries find it through their
/// `$ORIGIN` run path: torch bundles its own), then by name on the loader's path, then ROCm's.
fn places() -> Vec<String> {
    let dir = zlocm_entry::own_path().and_then(|p| p.rsplit_once('/').map(|(d, _)| d.to_string()));
    let beside = dir.into_iter().flat_map(|d| [format!("{d}/libamd_comgr.so.3"), format!("{d}/libamd_comgr.so")]);
    beside.chain(["libamd_comgr.so.3".into(), "/opt/rocm/lib/libamd_comgr.so.3".into()]).collect()
}

/// comgr, loaded on first use; `Err` says why it could not be.
pub fn comgr() -> Result<&'static Comgr, String> {
    static C: OnceLock<Result<Comgr, String>> = OnceLock::new();
    C.get_or_init(|| {
        let lib = zlocm_entry::open_first(places()).map_err(|e| format!("libamd_comgr.so.3 not found ({e})"))?;
        macro_rules! sym {
            ($n:literal) => {
                // SAFETY: the symbol has the signature of amd_comgr.h the field declares.
                *unsafe { lib.get(concat!($n, "\0").as_bytes()) }.map_err(|e| e.to_string())?
            };
        }
        Ok(Comgr {
            create_data: sym!("amd_comgr_create_data"),
            set_data: sym!("amd_comgr_set_data"),
            set_data_name: sym!("amd_comgr_set_data_name"),
            get_data: sym!("amd_comgr_get_data"),
            release_data: sym!("amd_comgr_release_data"),
            create_data_set: sym!("amd_comgr_create_data_set"),
            destroy_data_set: sym!("amd_comgr_destroy_data_set"),
            data_set_add: sym!("amd_comgr_data_set_add"),
            data_set_remove: sym!("amd_comgr_data_set_remove"),
            action_data_count: sym!("amd_comgr_action_data_count"),
            action_data_get_data: sym!("amd_comgr_action_data_get_data"),
            create_action_info: sym!("amd_comgr_create_action_info"),
            destroy_action_info: sym!("amd_comgr_destroy_action_info"),
            set_isa_name: sym!("amd_comgr_action_info_set_isa_name"),
            set_language: sym!("amd_comgr_action_info_set_language"),
            set_option_list: sym!("amd_comgr_action_info_set_option_list"),
            set_logging: sym!("amd_comgr_action_info_set_logging"),
            set_bundle_entry_ids: sym!("amd_comgr_action_info_set_bundle_entry_ids"),
            set_device_lib_linking: sym!("amd_comgr_action_info_set_device_lib_linking"),
            do_action: sym!("amd_comgr_do_action"),
            populate_name_expression_map: sym!("amd_comgr_populate_name_expression_map"),
            map_name_expression_to_symbol_name: sym!("amd_comgr_map_name_expression_to_symbol_name"),
            _lib: lib,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// A data set, destroyed when dropped.
pub struct DataSet {
    c: &'static Comgr,
    pub handle: Handle,
}

impl DataSet {
    /// A new empty set (`amd_comgr_create_data_set`).
    pub fn new(c: &'static Comgr) -> Option<DataSet> {
        let mut handle = Handle::default();
        // SAFETY: writes the handle.
        (unsafe { (c.create_data_set)(&mut handle) } == STATUS_SUCCESS).then_some(DataSet { c, handle })
    }

    /// Removes the data objects of `kind` from the set.
    pub fn remove(&mut self, kind: c_uint) -> bool {
        // SAFETY: the set is live and exclusively borrowed.
        unsafe { (self.c.data_set_remove)(self.handle, kind) == STATUS_SUCCESS }
    }
}

impl Drop for DataSet {
    fn drop(&mut self) {
        // SAFETY: a set this value created, destroyed once.
        unsafe { (self.c.destroy_data_set)(self.handle) };
    }
}

/// An action info, destroyed when dropped.
struct Action {
    c: &'static Comgr,
    handle: Handle,
}

impl Drop for Action {
    fn drop(&mut self) {
        // SAFETY: an action info this value created, destroyed once.
        unsafe { (self.c.destroy_action_info)(self.handle) };
    }
}

/// A data object, released when dropped.
struct Data {
    c: &'static Comgr,
    handle: Handle,
}

impl Data {
    fn new(c: &'static Comgr, kind: c_uint) -> Option<Data> {
        let mut handle = Handle::default();
        // SAFETY: writes the handle.
        (unsafe { (c.create_data)(kind, &mut handle) } == STATUS_SUCCESS).then_some(Data { c, handle })
    }

    fn set(&self, bytes: &[u8]) -> bool {
        // SAFETY: comgr copies the bytes.
        unsafe { (self.c.set_data)(self.handle, bytes.len(), bytes.as_ptr().cast()) == STATUS_SUCCESS }
    }

    /// The contents (`amd_comgr_get_data`, asked for the size first).
    fn bytes(&self) -> Option<Vec<u8>> {
        let mut n = 0;
        // SAFETY: comgr writes the size, then that many bytes into the buffer.
        unsafe {
            if (self.c.get_data)(self.handle, &mut n, std::ptr::null_mut()) != STATUS_SUCCESS {
                return None;
            }
            let mut out = vec![0u8; n];
            if (self.c.get_data)(self.handle, &mut n, out.as_mut_ptr().cast()) != STATUS_SUCCESS {
                return None;
            }
            out.truncate(n);
            Some(out)
        }
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        // SAFETY: data this value holds a reference to, released once.
        unsafe { (self.c.release_data)(self.handle) };
    }
}

/// `addCodeObjData`: `bytes` as a data object of `kind` named `name`, added to `set`.
pub fn add_code_obj_data(set: &DataSet, bytes: &[u8], name: &str, kind: c_uint) -> bool {
    let c = set.c;
    let Some(data) = Data::new(c, kind) else { return false };
    let Ok(name) = CString::new(name) else { return false };
    // SAFETY: comgr copies the name; both handles are live.
    data.set(bytes)
        && unsafe { (c.set_data_name)(data.handle, name.as_ptr()) } == STATUS_SUCCESS
        && unsafe { (c.data_set_add)(set.handle, data.handle) } == STATUS_SUCCESS
}

/// `extractByteCodeBinary`: the first data object of `kind` in `set`.
pub fn extract_byte_code_binary(set: &DataSet, kind: c_uint) -> Option<Vec<u8>> {
    data_at(set, kind, 0)
}

/// The contents of the data object of `kind` at `index` in `set`.
fn data_at(set: &DataSet, kind: c_uint, index: usize) -> Option<Vec<u8>> {
    let mut handle = Handle::default();
    // SAFETY: writes a new reference to the set's data, which `Data` releases.
    if unsafe { (set.c.action_data_get_data)(set.handle, kind, index, &mut handle) } != STATUS_SUCCESS {
        return None;
    }
    Data { c: set.c, handle }.bytes()
}

/// `extractBuildLog`: appends the log `set` holds, if any, to `log`; false when comgr fails.
pub fn extract_build_log(set: &DataSet, log: &mut Vec<u8>) -> bool {
    let mut count = 0;
    // SAFETY: writes the count.
    if unsafe { (set.c.action_data_count)(set.handle, kind::LOG, &mut count) } != STATUS_SUCCESS {
        return false;
    }
    if count > 0 {
        let Some(bytes) = extract_byte_code_binary(set, kind::LOG) else { return false };
        log.extend_from_slice(&bytes);
    }
    true
}

/// `createAction`: an action info for `isa` with `options`, logging on, and `lang` unless none.
fn create_action(c: &'static Comgr, options: &[String], isa: &str, lang: c_uint) -> Option<Action> {
    let mut handle = Handle::default();
    // SAFETY: writes the handle.
    if unsafe { (c.create_action_info)(&mut handle) } != STATUS_SUCCESS {
        return None;
    }
    let action = Action { c, handle };
    let isa = CString::new(isa).ok()?;
    let options: Vec<CString> = options.iter().map(|o| CString::new(o.as_str())).collect::<Result<_, _>>().ok()?;
    let argv: Vec<*const c_char> = options.iter().map(|o| o.as_ptr()).collect();
    // SAFETY: comgr copies the name and the options.
    unsafe {
        if lang != LANGUAGE_NONE && (c.set_language)(handle, lang) != STATUS_SUCCESS {
            return None;
        }
        if (c.set_isa_name)(handle, isa.as_ptr()) != STATUS_SUCCESS
            || (c.set_option_list)(handle, argv.as_ptr(), argv.len()) != STATUS_SUCCESS
            || (c.set_logging)(handle, true) != STATUS_SUCCESS
        {
            return None;
        }
    }
    Some(action)
}

/// Runs the action `step` on `input`, its results in `output`.
fn act(info: &Action, step: c_uint, input: &DataSet, output: &DataSet) -> bool {
    // SAFETY: live handles.
    unsafe { (info.c.do_action)(step, info.handle, input.handle, output.handle) == STATUS_SUCCESS }
}

/// Runs the action `step` on `input` and takes the first data object of `out_kind` it makes, its log appended to
/// `log` (on failure too), as `linkLLVMBitcode`, `convertSPIRVToLLVMBC` and `compileToBitCode` do.
#[allow(clippy::too_many_arguments)]
fn one_step(
    input: &DataSet,
    isa: &str,
    options: &[String],
    lang: c_uint,
    step: c_uint,
    out_kind: c_uint,
    log: &mut Vec<u8>,
    log_on_failure: bool,
) -> Option<Vec<u8>> {
    let c = input.c;
    let info = create_action(c, options, isa, lang)?;
    let output = DataSet::new(c)?;
    if !act(&info, step, input, &output) {
        if log_on_failure {
            extract_build_log(&output, log);
        }
        return None;
    }
    if !extract_build_log(&output, log) {
        return None;
    }
    extract_byte_code_binary(&output, out_kind)
}

/// `compileToExecutable`: HIP source to relocatable code with `compile_options`, then linked to an executable with
/// `link_options`.
pub fn compile_to_executable(
    input: &DataSet,
    isa: &str,
    compile_options: &[String],
    link_options: &[String],
    log: &mut Vec<u8>,
) -> Option<Vec<u8>> {
    let c = input.c;
    let info = create_action(c, compile_options, isa, LANGUAGE_HIP)?;
    let reloc = DataSet::new(c)?;
    let output = DataSet::new(c)?;
    if !act(&info, action::COMPILE_SOURCE_TO_RELOCATABLE, input, &reloc) {
        extract_build_log(&reloc, log);
        return None;
    }
    if !extract_build_log(&reloc, log) {
        return None;
    }
    drop(info);
    let info = create_action(c, link_options, isa, LANGUAGE_HIP)?;
    if !act(&info, action::LINK_RELOCATABLE_TO_EXECUTABLE, &reloc, &output) {
        extract_build_log(&output, log);
        return None;
    }
    if !extract_build_log(&output, log) {
        return None;
    }
    extract_byte_code_binary(&output, kind::EXECUTABLE)
}

/// `compileToBitCode`: HIP source to LLVM bitcode with the device libraries linked in.
pub fn compile_to_bitcode(input: &DataSet, isa: &str, options: &[String], log: &mut Vec<u8>) -> Option<Vec<u8>> {
    let (k, out) = (action::COMPILE_SOURCE_WITH_DEVICE_LIBS_TO_BC, kind::BC);
    one_step(input, isa, options, LANGUAGE_HIP, k, out, log, true)
}

/// `linkLLVMBitcode`: the bitcode of `input` linked into one module. Its log is not collected when it fails.
pub fn link_llvm_bitcode(input: &DataSet, isa: &str, options: &[String], log: &mut Vec<u8>) -> Option<Vec<u8>> {
    one_step(input, isa, options, LANGUAGE_HIP, action::LINK_BC_TO_BC, kind::BC, log, false)
}

/// `convertSPIRVToLLVMBC`: each SPIR-V module of `input` translated to LLVM bitcode, one module each, in order. Its
/// log is not collected when it fails.
pub fn convert_spirv_to_bc(input: &DataSet, isa: &str, options: &[String], log: &mut Vec<u8>) -> Option<Vec<Vec<u8>>> {
    let c = input.c;
    let info = create_action(c, options, isa, LANGUAGE_NONE)?;
    let output = DataSet::new(c)?;
    if !act(&info, action::TRANSLATE_SPIRV_TO_BC, input, &output) || !extract_build_log(&output, log) {
        return None;
    }
    let mut count = 0;
    // SAFETY: writes the count.
    if unsafe { (c.action_data_count)(output.handle, kind::BC, &mut count) } != STATUS_SUCCESS || count == 0 {
        return None;
    }
    (0..count).map(|k| data_at(&output, kind::BC, k)).collect()
}

/// `createExecutable`: the bitcode of `input` compiled with `options` (the device libraries linked in for bitcode
/// from SPIR-V) and linked, without options, to an executable.
pub fn create_executable(
    input: &DataSet,
    isa: &str,
    options: &[String],
    log: &mut Vec<u8>,
    spirv_bc: bool,
) -> Option<Vec<u8>> {
    let c = input.c;
    let info = create_action(c, options, isa, LANGUAGE_NONE)?;
    // SAFETY: a live action info.
    if spirv_bc && unsafe { (c.set_device_lib_linking)(info.handle, true) } != STATUS_SUCCESS {
        return None;
    }
    let reloc = DataSet::new(c)?;
    if !act(&info, action::CODEGEN_BC_TO_RELOCATABLE, input, &reloc) {
        extract_build_log(&reloc, log);
        return None;
    }
    if !extract_build_log(&reloc, log) {
        return None;
    }
    drop(info);
    let info = create_action(c, &[], isa, LANGUAGE_NONE)?;
    let output = DataSet::new(c)?;
    if !act(&info, action::LINK_RELOCATABLE_TO_EXECUTABLE, &reloc, &output) {
        extract_build_log(&output, log);
        return None;
    }
    if !extract_build_log(&output, log) {
        return None;
    }
    extract_byte_code_binary(&output, kind::EXECUTABLE)
}

/// `UnbundleUsingComgr`: the bitcode of a bundle's entry `entry_id` (one entry, as AMD's runtime supports).
pub fn unbundle_using_comgr(
    c: &'static Comgr,
    source: &[u8],
    isa: &str,
    options: &[String],
    log: &mut Vec<u8>,
    entry_id: &str,
) -> Option<Vec<u8>> {
    let input = DataSet::new(c)?;
    if !add_code_obj_data(&input, source, "UnbundleCode.bc", kind::BC_BUNDLE) {
        return None;
    }
    let info = create_action(c, options, isa, LANGUAGE_NONE)?;
    let id = CString::new(entry_id).ok()?;
    let ids = [id.as_ptr()];
    // SAFETY: comgr copies the entry ids.
    if unsafe { (c.set_bundle_entry_ids)(info.handle, ids.as_ptr(), 1) } != STATUS_SUCCESS {
        return None;
    }
    let output = DataSet::new(c)?;
    if !act(&info, action::UNBUNDLE, &input, &output) || !extract_build_log(&output, log) {
        return None;
    }
    extract_byte_code_binary(&output, kind::BC)
}

/// The magic of a clang offload bundle.
const BUNDLE_MAGIC: &[u8] = b"__CLANG_OFFLOAD_BUNDLE__";

/// `CheckIfBundled`: whether `data` starts as a clang offload bundle.
pub fn check_if_bundled(data: &[u8]) -> bool {
    data.starts_with(BUNDLE_MAGIC)
}

/// `fillMangledNames`: each name expression of `names` mapped to the symbol comgr finds for it in the executable or
/// bitcode `data`; false when comgr fails for any.
pub fn fill_mangled_names(
    c: &'static Comgr,
    data: &[u8],
    names: &mut BTreeMap<String, CString>,
    is_bitcode: bool,
) -> bool {
    let Some(object) = Data::new(c, if is_bitcode { kind::BC } else { kind::EXECUTABLE }) else { return false };
    if !object.set(data) {
        return false;
    }
    let mut count = 0;
    // SAFETY: writes the count.
    if unsafe { (c.populate_name_expression_map)(object.handle, &mut count) } != STATUS_SUCCESS {
        return false;
    }
    for (expression, symbol) in names.iter_mut() {
        let Ok(expr) = CString::new(expression.as_str()) else { return false };
        let mut size = 0;
        // SAFETY: comgr writes the size (with the terminator), then the name into a buffer of that size.
        unsafe {
            if (c.map_name_expression_to_symbol_name)(object.handle, &mut size, expr.as_ptr(), std::ptr::null_mut())
                != STATUS_SUCCESS
            {
                return false;
            }
            let mut name = vec![0u8; size];
            if (c.map_name_expression_to_symbol_name)(object.handle, &mut size, expr.as_ptr(), name.as_mut_ptr().cast())
                != STATUS_SUCCESS
            {
                return false;
            }
            let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
            name.truncate(end);
            *symbol = CString::new(name).unwrap_or_default();
        }
    }
    true
}

/// The value of the rocclr flag `name` (an environment variable) as a boolean: `true` or a nonzero number, as
/// rocclr's `Flag::setValue` reads it; `default` when unset.
pub fn flag_bool(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Ok(v) => v == "true" || atoi(&v) != 0,
        Err(_) => default,
    }
}

/// C's `atoi`: the leading decimal integer of `s` after white space, 0 if none.
fn atoi(s: &str) -> i64 {
    let s = s.trim_start();
    let (sign, digits) = match s.as_bytes().first() {
        Some(b'-') => (-1, &s[1..]),
        Some(b'+') => (1, &s[1..]),
        _ => (1, s),
    };
    let end = digits.find(|ch: char| !ch.is_ascii_digit()).unwrap_or(digits.len());
    sign * digits[..end].parse::<i64>().unwrap_or(0)
}

/// `RTCProgram::AppendOptions`: the white-space separated words of the rocclr string flag `name` (an environment
/// variable), appended to `options`.
pub fn append_options(name: &str, options: &mut Vec<String>) {
    if let Ok(v) = std::env::var(name) {
        options.extend(v.split_whitespace().map(str::to_string));
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-comgr/lib.rs"]
mod tests;
