//! `hipLink*` on ROCm 7.2.4's code object manager (zlocm-cli's pinned `COMGR` package, loaded here first so that
//! zlocm-comgr finds it by soname): two SPIR-V modules (`data/spirv/link_first.spv`, whose kernel calls a function of
//! `data/spirv/link_second.spv`, which has a kernel of its own) linked into one executable, both kernels run. Fails
//! when no CUDA device is present or the package cannot be had.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::{
    hipLinkAddData, hipLinkAddFile, hipLinkComplete, hipLinkCreate, hipLinkDestroy, hipModuleGetFunction,
    hipModuleLoadData, hipModuleUnload,
};
use common::*;
use std::ffi::{CString, c_void};
use std::path::Path;
use std::ptr::null_mut;
use zlocm_hip_sys::*;

#[path = "common/require.rs"]
mod require;

const FIRST: &[u8] = include_bytes!("../data/spirv/link_first.spv");

/// ROCm's libamd_comgr.so.3 loaded into the process, as zlocm-comgr then finds it.
fn load_comgr() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rocm-7.2.4");
        std::fs::create_dir_all(&dir).unwrap();
        if let Err(e) = zlocm_cli::rocm_package(&zlocm_cli::COMGR, &dir) {
            require::missing(zlocm_cli::COMGR.what, &e);
        }
        const RTLD_NOW: i32 = 2;
        const RTLD_GLOBAL: i32 = 0x100;
        // SAFETY: ROCm's comgr, never unloaded.
        let lib =
            unsafe { libloading::os::unix::Library::open(Some(dir.join("libamd_comgr.so.3")), RTLD_NOW | RTLD_GLOBAL) };
        std::mem::forget(lib.unwrap_or_else(|e| panic!("libamd_comgr.so.3: {e}")));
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

#[test]
fn spirv_modules_are_all_linked() {
    if !have_device() {
        return;
    }
    load_comgr();
    let mut state: hipLinkState_t = null_mut();
    ok!(hipLinkCreate(0, null_mut(), null_mut(), &mut state));
    let name = CString::new("link_first").unwrap();
    ok!(hipLinkAddData(
        state,
        hipJitInputSpirv,
        FIRST.as_ptr() as *mut c_void,
        FIRST.len(),
        name.as_ptr(),
        0,
        null_mut(),
        null_mut()
    ));
    let second = CString::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/spirv/link_second.spv")).unwrap();
    ok!(hipLinkAddFile(state, hipJitInputSpirv, second.as_ptr(), 0, null_mut(), null_mut()));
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
