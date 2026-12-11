//! `hipLink*`: linking device code into a code object `hipModuleLoadData` loads, as AMD's runtime does, through
//! ROCm's code object manager (`libamd_comgr.so.3`, loaded when a link completes). LLVM bitcode, bundled or not
//! and in archives of bundles, is linked and compiled for the architecture the devices report; relocatable code
//! objects are linked with it into the executable.

use std::ffi::{CStr, CString, c_char, c_uint, c_void};
use std::sync::OnceLock;
use zlocm_hip_sys::*;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Handle(u64);

type Status = c_uint;
const DATA_KIND_LOG: c_uint = 5;
const DATA_KIND_BC: c_uint = 6;
const DATA_KIND_RELOCATABLE: c_uint = 7;
const DATA_KIND_EXECUTABLE: c_uint = 8;
const DATA_KIND_AR_BUNDLE: c_uint = 0x13;
const DATA_KIND_BC_BUNDLE: c_uint = 0x12;
const ACTION_LINK_BC_TO_BC: c_uint = 3;
const ACTION_CODEGEN_BC_TO_RELOCATABLE: c_uint = 4;
const ACTION_LINK_RELOCATABLE_TO_EXECUTABLE: c_uint = 7;

/// The comgr functions a link uses.
struct Comgr {
    _lib: libloading::Library,
    create_data: unsafe extern "C" fn(c_uint, *mut Handle) -> Status,
    set_data: unsafe extern "C" fn(Handle, usize, *const c_char) -> Status,
    set_data_name: unsafe extern "C" fn(Handle, *const c_char) -> Status,
    get_data: unsafe extern "C" fn(Handle, *mut usize, *mut c_char) -> Status,
    release_data: unsafe extern "C" fn(Handle) -> Status,
    create_data_set: unsafe extern "C" fn(*mut Handle) -> Status,
    destroy_data_set: unsafe extern "C" fn(Handle) -> Status,
    data_set_add: unsafe extern "C" fn(Handle, Handle) -> Status,
    data_count: unsafe extern "C" fn(Handle, c_uint, *mut usize) -> Status,
    get_action_data: unsafe extern "C" fn(Handle, c_uint, usize, *mut Handle) -> Status,
    create_action_info: unsafe extern "C" fn(*mut Handle) -> Status,
    destroy_action_info: unsafe extern "C" fn(Handle) -> Status,
    set_isa_name: unsafe extern "C" fn(Handle, *const c_char) -> Status,
    set_option_list: unsafe extern "C" fn(Handle, *const *const c_char, usize) -> Status,
    set_logging: unsafe extern "C" fn(Handle, bool) -> Status,
    do_action: unsafe extern "C" fn(c_uint, Handle, Handle, Handle) -> Status,
}

fn comgr() -> Option<&'static Comgr> {
    static C: OnceLock<Option<Comgr>> = OnceLock::new();
    C.get_or_init(|| {
        // SAFETY: comgr's initializers have no preconditions; the symbols have the signatures of amd_comgr.h.
        unsafe {
            let lib = libloading::Library::new("libamd_comgr.so.3")
                .or_else(|_| libloading::Library::new("/opt/rocm/lib/libamd_comgr.so.3"))
                .map_err(|e| eprintln!("zlocm: hipLink needs ROCm's libamd_comgr.so.3: {e}"))
                .ok()?;
            macro_rules! sym {
                ($n:literal) => {
                    *lib.get(concat!($n, "\0").as_bytes()).ok()?
                };
            }
            Some(Comgr {
                create_data: sym!("amd_comgr_create_data"),
                set_data: sym!("amd_comgr_set_data"),
                set_data_name: sym!("amd_comgr_set_data_name"),
                get_data: sym!("amd_comgr_get_data"),
                release_data: sym!("amd_comgr_release_data"),
                create_data_set: sym!("amd_comgr_create_data_set"),
                destroy_data_set: sym!("amd_comgr_destroy_data_set"),
                data_set_add: sym!("amd_comgr_data_set_add"),
                data_count: sym!("amd_comgr_action_data_count"),
                get_action_data: sym!("amd_comgr_action_data_get_data"),
                create_action_info: sym!("amd_comgr_create_action_info"),
                destroy_action_info: sym!("amd_comgr_destroy_action_info"),
                set_isa_name: sym!("amd_comgr_action_info_set_isa_name"),
                set_option_list: sym!("amd_comgr_action_info_set_option_list"),
                set_logging: sym!("amd_comgr_action_info_set_logging"),
                do_action: sym!("amd_comgr_do_action"),
                _lib: lib,
            })
        }
    })
    .as_ref()
}

/// A link in progress: its inputs as comgr data kinds, and once complete the code object.
struct Link {
    inputs: Vec<(c_uint, String, Vec<u8>)>,
    options: Vec<String>,
    output: Vec<u8>,
}

/// The comgr data kind of a HIP JIT input type.
fn kind(t: hipJitInputType) -> Option<c_uint> {
    match t {
        hipJitInputLLVMBitcode => Some(DATA_KIND_BC),
        hipJitInputLLVMBundledBitcode => Some(DATA_KIND_BC_BUNDLE),
        hipJitInputLLVMArchivesOfBundledBitcode => Some(DATA_KIND_AR_BUNDLE),
        hipJitInputObject => Some(DATA_KIND_RELOCATABLE),
        _ => None,
    }
}

/// Extra options for the code generation: a `hipJitOptionIRtoISAOptExt` list (its count in
/// `hipJitOptionIRtoISAOptCountExt`). Other options do not change the result and are ignored.
unsafe fn options(n: c_uint, options: *mut hipJitOption, values: *mut *mut c_void) -> Vec<String> {
    if n == 0 || options.is_null() || values.is_null() {
        return Vec::new();
    }
    // SAFETY: the caller passes `n` options and values.
    let (opts, vals) =
        unsafe { (std::slice::from_raw_parts(options, n as usize), std::slice::from_raw_parts(values, n as usize)) };
    let count = opts.iter().zip(vals).find(|(o, _)| **o == hipJitOptionIRtoISAOptCountExt).map(|(_, v)| *v as usize);
    let Some(list) = opts.iter().zip(vals).find(|(o, _)| **o == hipJitOptionIRtoISAOptExt).map(|(_, v)| *v) else {
        return Vec::new();
    };
    let list = list as *const *const c_char;
    (0..count.unwrap_or(0))
        // SAFETY: the list holds `count` C strings.
        .filter_map(|k| unsafe {
            list.add(k).read().as_ref().map(|p| CStr::from_ptr(p).to_string_lossy().into_owned())
        })
        .collect()
}

pub unsafe fn hipLinkCreate(
    n: c_uint,
    opts: *mut hipJitOption,
    values: *mut *mut c_void,
    state: *mut hipLinkState_t,
) -> hipError_t {
    if state.is_null() {
        return hipErrorInvalidValue;
    }
    // SAFETY: as the caller passes them.
    let options = unsafe { options(n, opts, values) };
    let link = Box::new(Link { inputs: Vec::new(), options, output: Vec::new() });
    // SAFETY: `state` is writable.
    unsafe { *state = Box::into_raw(link) as hipLinkState_t };
    hipSuccess
}

/// The link behind a state handle.
unsafe fn link<'a>(state: hipLinkState_t) -> Option<&'a mut Link> {
    // SAFETY: a handle hipLinkCreate made and hipLinkDestroy has not freed.
    unsafe { (state as *mut Link).as_mut() }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipLinkAddData(
    state: hipLinkState_t,
    t: hipJitInputType,
    data: *mut c_void,
    size: usize,
    name: *const c_char,
    _n: c_uint,
    _opts: *mut hipJitOption,
    _values: *mut *mut c_void,
) -> hipError_t {
    // SAFETY: as the caller passes them.
    let Some(l) = (unsafe { link(state) }) else { return hipErrorInvalidHandle };
    if data.is_null() || size == 0 {
        return hipErrorInvalidValue;
    }
    let Some(k) = kind(t) else { return hipErrorInvalidValue };
    // SAFETY: `data` holds `size` bytes; `name` is a C string when not null.
    let bytes = unsafe { std::slice::from_raw_parts(data as *const u8, size) }.to_vec();
    let name =
        unsafe { name.as_ref() }.map_or(String::new(), |n| unsafe { CStr::from_ptr(n) }.to_string_lossy().into());
    let name = if name.is_empty() { format!("input{}", l.inputs.len()) } else { name };
    l.inputs.push((k, name, bytes));
    hipSuccess
}

pub unsafe fn hipLinkAddFile(
    state: hipLinkState_t,
    t: hipJitInputType,
    path: *const c_char,
    n: c_uint,
    opts: *mut hipJitOption,
    values: *mut *mut c_void,
) -> hipError_t {
    if path.is_null() {
        return hipErrorInvalidValue;
    }
    // SAFETY: `path` is a C string.
    let path = unsafe { CStr::from_ptr(path) }.to_string_lossy().into_owned();
    let Ok(mut bytes) = std::fs::read(&path) else { return hipErrorFileNotFound };
    let name = CString::new(path).unwrap_or_default();
    // SAFETY: as the caller passes them; `bytes` outlives the call.
    unsafe { hipLinkAddData(state, t, bytes.as_mut_ptr() as *mut c_void, bytes.len(), name.as_ptr(), n, opts, values) }
}

pub unsafe fn hipLinkComplete(state: hipLinkState_t, out: *mut *mut c_void, size: *mut usize) -> hipError_t {
    // SAFETY: as the caller passes it.
    let Some(l) = (unsafe { link(state) }) else { return hipErrorInvalidHandle };
    if out.is_null() || size.is_null() || l.inputs.is_empty() {
        return hipErrorInvalidValue;
    }
    let Some(c) = comgr() else { return hipErrorNotSupported };
    let isa = format!("amdgcn-amd-amdhsa--{}", super::ctx::profile().device.gcn_arch_name);
    match run(c, &isa, l) {
        Ok(code) => l.output = code,
        Err(log) => {
            eprintln!("zlocm: hipLinkComplete failed for {isa}:\n{log}");
            return hipErrorInvalidImage;
        }
    }
    // SAFETY: `out` and `size` are writable; the code stays in the link until hipLinkDestroy.
    unsafe {
        *out = l.output.as_mut_ptr() as *mut c_void;
        *size = l.output.len();
    }
    hipSuccess
}

pub unsafe fn hipLinkDestroy(state: hipLinkState_t) -> hipError_t {
    if state.is_null() {
        return hipErrorInvalidHandle;
    }
    // SAFETY: a handle hipLinkCreate made, freed once.
    drop(unsafe { Box::from_raw(state as *mut Link) });
    hipSuccess
}

/// comgr objects of one link, released when it is done.
struct Session<'a> {
    c: &'a Comgr,
    sets: Vec<Handle>,
    data: Vec<Handle>,
    info: Handle,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        // SAFETY: handles this session created, each released once.
        unsafe {
            for d in &self.data {
                (self.c.release_data)(*d);
            }
            for s in &self.sets {
                (self.c.destroy_data_set)(*s);
            }
            (self.c.destroy_action_info)(self.info);
        }
    }
}

impl Session<'_> {
    fn set(&mut self) -> Result<Handle, String> {
        let mut s = Handle::default();
        // SAFETY: writes the handle.
        check(unsafe { (self.c.create_data_set)(&mut s) }, "data set")?;
        self.sets.push(s);
        Ok(s)
    }

    fn add(&mut self, set: Handle, kind: c_uint, name: &str, bytes: &[u8]) -> Result<(), String> {
        let mut d = Handle::default();
        let name = CString::new(name).map_err(|e| e.to_string())?;
        // SAFETY: comgr copies the bytes and the name.
        unsafe {
            check((self.c.create_data)(kind, &mut d), "data")?;
            self.data.push(d);
            check((self.c.set_data)(d, bytes.len(), bytes.as_ptr() as *const c_char), "set data")?;
            check((self.c.set_data_name)(d, name.as_ptr()), "data name")?;
            check((self.c.data_set_add)(set, d), "data set add")
        }
    }

    /// The contents of the `index`th data object of `kind` in `set`.
    fn get(&mut self, set: Handle, kind: c_uint, index: usize) -> Result<Vec<u8>, String> {
        let mut d = Handle::default();
        // SAFETY: comgr fills the handle and then the buffer of the size it reports.
        unsafe {
            check((self.c.get_action_data)(set, kind, index, &mut d), "action data")?;
            self.data.push(d);
            let mut n = 0;
            check((self.c.get_data)(d, &mut n, std::ptr::null_mut()), "data size")?;
            let mut out = vec![0u8; n];
            check((self.c.get_data)(d, &mut n, out.as_mut_ptr() as *mut c_char), "data")?;
            Ok(out)
        }
    }

    fn count(&self, set: Handle, kind: c_uint) -> usize {
        let mut n = 0;
        // SAFETY: writes the count.
        unsafe { (self.c.data_count)(set, kind, &mut n) };
        n
    }

    /// Runs `action` on `input` into a new set; on failure, its log.
    fn act(&mut self, action: c_uint, input: Handle) -> Result<Handle, String> {
        let out = self.set()?;
        // SAFETY: handles of this session.
        let status = unsafe { (self.c.do_action)(action, self.info, input, out) };
        if status != 0 {
            let log = (0..self.count(out, DATA_KIND_LOG))
                .filter_map(|k| self.get(out, DATA_KIND_LOG, k).ok())
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .collect::<Vec<_>>()
                .join("\n");
            return Err(format!("comgr action {action} failed ({status})\n{log}"));
        }
        Ok(out)
    }
}

fn check(status: Status, what: &str) -> Result<(), String> {
    if status == 0 { Ok(()) } else { Err(format!("comgr {what}: status {status}")) }
}

/// The executable code object of the link's inputs, for `isa`.
fn run(c: &Comgr, isa: &str, l: &Link) -> Result<Vec<u8>, String> {
    let mut info = Handle::default();
    // SAFETY: writes the handle.
    check(unsafe { (c.create_action_info)(&mut info) }, "action info")?;
    let mut s = Session { c, sets: Vec::new(), data: Vec::new(), info };
    let isa_c = CString::new(isa).map_err(|e| e.to_string())?;
    let opts: Vec<CString> = ["-O3"]
        .iter()
        .map(|o| o.to_string())
        .chain(l.options.iter().cloned())
        .filter_map(|o| CString::new(o).ok())
        .collect();
    let ptrs: Vec<*const c_char> = opts.iter().map(|o| o.as_ptr()).collect();
    // SAFETY: comgr copies the name and the options.
    unsafe {
        check((c.set_isa_name)(info, isa_c.as_ptr()), "isa name")?;
        check((c.set_option_list)(info, ptrs.as_ptr(), ptrs.len()), "options")?;
        check((c.set_logging)(info, true), "logging")?;
    }
    let objects = s.set()?;
    let bitcode = s.set()?;
    for (k, name, bytes) in &l.inputs {
        let set = if *k == DATA_KIND_RELOCATABLE { objects } else { bitcode };
        s.add(set, *k, name, bytes)?;
    }
    if s.count(bitcode, DATA_KIND_BC) + s.count(bitcode, DATA_KIND_BC_BUNDLE) + s.count(bitcode, DATA_KIND_AR_BUNDLE)
        > 0
    {
        let linked = s.act(ACTION_LINK_BC_TO_BC, bitcode)?;
        let reloc = s.act(ACTION_CODEGEN_BC_TO_RELOCATABLE, linked)?;
        for k in 0..s.count(reloc, DATA_KIND_RELOCATABLE) {
            let bytes = s.get(reloc, DATA_KIND_RELOCATABLE, k)?;
            s.add(objects, DATA_KIND_RELOCATABLE, &format!("codegen{k}.o"), &bytes)?;
        }
    }
    let exe = s.act(ACTION_LINK_RELOCATABLE_TO_EXECUTABLE, objects)?;
    s.get(exe, DATA_KIND_EXECUTABLE, 0)
}
