//! Links two SPIR-V modules with COMGR and checks both kernel symbols. The GPU test runs both kernels.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::{
    hipLinkAddData, hipLinkAddFile, hipLinkComplete, hipLinkCreate, hipLinkDestroy, hipModuleGetFunction,
    hipModuleLoadData, hipModuleUnload,
};
use common::*;
use std::ffi::{CString, OsStr, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr::null_mut;
use zlocm_hip_sys::*;

#[path = "../unit/common/bundle.rs"]
mod bundle;
#[path = "common/require.rs"]
mod require;

const FIRST: &[u8] = include_bytes!("../data/spirv/link_first.spv");
const SECOND: &[u8] = include_bytes!("../data/spirv/link_second.spv");
const SECOND_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/spirv/link_second.spv");

/// Loads COMGR by path so zlocm-comgr can find it by SONAME.
fn load_comgr() {
    use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};

    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let path = std::env::var_os("ZLOCM_TEST_COMGR").map(PathBuf::from).unwrap_or_else(|| {
            let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rocm-7.2.4");
            std::fs::create_dir_all(&dir).unwrap();
            if let Err(e) = zlocm_cli::rocm_package(&zlocm_cli::COMGR, &dir) {
                require::missing(zlocm_cli::COMGR.what, &e);
            }
            dir.join("libamd_comgr.so.3")
        });
        // SAFETY: ROCm's comgr, never unloaded.
        let lib = unsafe { Library::open(Some(&path), RTLD_NOW | RTLD_GLOBAL) };
        std::mem::forget(lib.unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    });
}

/// Runs kernel `name` of module `m` on one block of `n` threads writing `out[i]`.
fn run_out(m: hipModule_t, name: &str, n: usize) -> Vec<i32> {
    let mut f: hipFunction_t = null_mut();
    let c = CString::new(name).unwrap();
    ok!(hipModuleGetFunction(&mut f, m, c.as_ptr()));
    let mut out = upload(&vec![-1i32; n]);
    run(f, [1, 1, 1], [n as u32, 1, 1], &mut [arg(&mut out)]);
    download(out, n)
}

fn link_first() -> hipLinkState_t {
    load_comgr();
    let mut state: hipLinkState_t = null_mut();
    ok!(hipLinkCreate(0, null_mut(), null_mut(), &mut state));
    add_first(state, hipJitInputSpirv, hipSuccess);
    state
}

fn add_first(state: hipLinkState_t, input: hipJitInputType, expected: hipError_t) {
    // SAFETY: `state` is live and FIRST and its name remain readable for the call.
    let result = unsafe {
        hipLinkAddData(
            state,
            input,
            FIRST.as_ptr() as *mut c_void,
            FIRST.len(),
            c"link_first".as_ptr(),
            0,
            null_mut(),
            null_mut(),
        )
    };
    assert_eq!(result, expected);
}

fn add_second(state: hipLinkState_t) {
    let second = CString::new(SECOND_PATH).unwrap();
    ok!(hipLinkAddFile(state, hipJitInputSpirv, second.as_ptr(), 0, null_mut(), null_mut()));
}

#[test]
fn spirv_link_can_retry_after_incomplete_or_rejected_input() {
    let plain = bundle::plain(&[("hip-spirv64-amd-amdhsa-unknown-amdgcnspirv", SECOND)]);
    let compressed = bundle::ccob_v3(&plain);
    for input in [SECOND, plain.as_slice(), compressed.as_slice()] {
        check_link_retry(input);
    }
}

fn check_link_retry(second: &[u8]) {
    let state = link_first();
    let (mut code, mut size) = (null_mut(), 0usize);
    // SAFETY: the state and output buffers are live.
    assert_eq!(unsafe { hipLinkComplete(state, &mut code, &mut size) }, hipErrorInvalidConfiguration);
    assert!(code.is_null() && size == 0);
    let mut name = format!("zlocm-link-{}-", std::process::id()).into_bytes();
    name.extend_from_slice(b"\xff.spv");
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(OsStr::from_bytes(&name));
    std::fs::write(&path, second).unwrap();
    let filename = CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: the linker state and the path are live during this call.
    let status = unsafe { hipLinkAddFile(state, hipJitInputSpirv, filename.as_ptr(), 0, null_mut(), null_mut()) };
    std::fs::remove_file(&path).unwrap();
    assert_eq!(status, hipSuccess);

    let check_binary = |code| {
        let (mut module, mut function) = (null_mut(), null_mut());
        ok!(hipModuleLoadData(&mut module, code));
        ok!(hipModuleGetFunction(&mut function, module, c"linked_first".as_ptr()));
        ok!(hipModuleGetFunction(&mut function, module, c"linked_second".as_ptr()));
        ok!(hipModuleUnload(module));
    };
    let check_complete = || {
        let (mut code, mut size) = (null_mut(), 0usize);
        ok!(hipLinkComplete(state, &mut code, &mut size));
        assert!(size > 0);
        check_binary(code);
        code
    };
    let first_binary = check_complete();
    check_complete();
    add_first(state, hipJitInputType::MAX, hipErrorInvalidConfiguration);
    check_complete();
    check_binary(first_binary);
    ok!(hipLinkDestroy(state));
}

#[test]
fn spirv_modules_are_all_linked() {
    if !have_device() {
        return;
    }
    let state = link_first();
    add_second(state);
    let (mut code, mut size) = (null_mut(), 0usize);
    ok!(hipLinkComplete(state, &mut code, &mut size));
    assert!(size > 0);
    let mut m: hipModule_t = null_mut();
    ok!(hipModuleLoadData(&mut m, code));
    let n = 64;
    // The first module's kernel, calling the second module's function.
    assert_eq!(run_out(m, "linked_first", n), (0..n as i32).map(|i| 2 * i + 1).collect::<Vec<_>>());
    // The second module's own kernel.
    assert_eq!(run_out(m, "linked_second", n), (0..n as i32).map(|i| 100 + i).collect::<Vec<_>>());
    ok!(hipModuleUnload(m));
    ok!(hipLinkDestroy(state));
}
