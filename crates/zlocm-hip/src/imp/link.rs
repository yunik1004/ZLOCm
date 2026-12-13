//! `hipLink*`: linking device code into a code object `hipModuleLoadData` loads, as AMD's runtime does (clr's
//! `hip_module.cpp` of ROCm 7.2.4), through ROCm's code object manager (`zlocm_comgr::link::LinkProgram`). As in
//! AMD's runtime, the inputs it takes are SPIR-V (`hipJitInputSpirv`, bundled or not): the CUDA-only input types and
//! LLVM bitcode are refused with `hipErrorInvalidValue`, and so are the CUDA-only options; the IR-to-ISA options
//! pass on to the compiler. Every SPIR-V module added is linked in (a deliberate deviation: AMD's keeps the first).

use std::ffi::{CStr, OsStr, c_char, c_uint, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use zlocm_comgr::link::LinkProgram;
use zlocm_hip_sys::*;

/// The ISA of the current device, `amdgcn-amd-amdhsa--<gcnArchName>` (`RTCProgram::findIsa`).
fn find_isa(_log: &mut Vec<u8>) -> Option<String> {
    Some(format!("amdgcn-amd-amdhsa--{}", super::ctx::profile().device.gcn_arch_name))
}

/// The input types `hipLinkAddData` and `hipLinkAddFile` refuse: CUDA's, and LLVM bitcode.
fn refused(t: hipJitInputType) -> bool {
    matches!(
        t,
        hipJitInputCubin
            | hipJitInputPtx
            | hipJitInputFatBinary
            | hipJitInputObject
            | hipJitInputLibrary
            | hipJitInputNvvm
            | hipJitInputLLVMBitcode
            | hipJitInputLLVMBundledBitcode
            | hipJitInputLLVMArchivesOfBundledBitcode
    )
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
    if n != 0 {
        if opts.is_null() || values.is_null() {
            return hipErrorInvalidValue;
        }
        // SAFETY: the caller passes `n` options.
        let options = unsafe { std::slice::from_raw_parts(opts, n as usize) };
        // The CUDA-only options, and the count of options.
        if options.iter().any(|&o| o <= hipJitOptionNumOptions) {
            return hipErrorInvalidValue;
        }
    }
    let Some(link) = LinkProgram::create(find_isa) else { return hipErrorNotSupported };
    // SAFETY: just made; the caller passes `n` options and values.
    if !unsafe { (*link).add_linker_options(n, opts, values) } {
        // SAFETY: just made; AMD's runtime leaks the link here and returns no handle.
        unsafe { LinkProgram::destroy(link.cast()) };
        return hipErrorInvalidConfiguration;
    }
    // SAFETY: `state` is writable.
    unsafe { *state = link.cast() };
    hipSuccess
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
    if data.is_null() || size == 0 {
        return hipErrorInvalidImage;
    }
    if refused(t) {
        return hipErrorInvalidValue;
    }
    // SAFETY: `name` is a C string when not null.
    let name =
        unsafe { name.as_ref() }.map_or(String::new(), |n| unsafe { CStr::from_ptr(n) }.to_string_lossy().into());
    // SAFETY: a handle hipLinkCreate made, used by one call at a time.
    let Some(link) = (unsafe { LinkProgram::valid(state.cast()) }) else { return hipErrorInvalidHandle };
    // SAFETY: `data` holds `size` bytes.
    let bytes = unsafe { std::slice::from_raw_parts(data as *const u8, size) };
    if !link.add_data(bytes, &name, t) {
        return hipErrorInvalidConfiguration;
    }
    hipSuccess
}

pub unsafe fn hipLinkAddFile(
    state: hipLinkState_t,
    t: hipJitInputType,
    path: *const c_char,
    _n: c_uint,
    _opts: *mut hipJitOption,
    _values: *mut *mut c_void,
) -> hipError_t {
    if state.is_null() {
        return hipErrorInvalidHandle;
    }
    if refused(t) || path.is_null() {
        return hipErrorInvalidValue;
    }
    // SAFETY: a handle hipLinkCreate made, used by one call at a time.
    let Some(link) = (unsafe { LinkProgram::valid(state.cast()) }) else { return hipErrorInvalidValue };
    // SAFETY: `path` is a C string.
    let path = Path::new(OsStr::from_bytes(unsafe { CStr::from_ptr(path) }.to_bytes()));
    if !link.add_file(path, t) {
        return hipErrorInvalidConfiguration;
    }
    hipSuccess
}

pub unsafe fn hipLinkComplete(state: hipLinkState_t, out: *mut *mut c_void, size: *mut usize) -> hipError_t {
    if out.is_null() || size.is_null() {
        return hipErrorInvalidValue;
    }
    // SAFETY: a handle hipLinkCreate made, used by one call at a time.
    let Some(link) = (unsafe { LinkProgram::valid(state.cast()) }) else { return hipErrorInvalidValue };
    let Some(code) = link.complete() else {
        if zlocm_entry::tracing() {
            eprintln!("zlocm: hipLinkComplete failed:\n{}", String::from_utf8_lossy(&link.build_log));
        }
        return hipErrorInvalidConfiguration;
    };
    // SAFETY: `out` and `size` are writable; the code stays in the link until hipLinkDestroy.
    unsafe {
        *out = code.as_ptr() as *mut c_void;
        *size = code.len();
    }
    hipSuccess
}

pub unsafe fn hipLinkDestroy(state: hipLinkState_t) -> hipError_t {
    // SAFETY: no reference to the link is alive between calls.
    if unsafe { LinkProgram::destroy(state.cast()) } { hipSuccess } else { hipErrorInvalidValue }
}
