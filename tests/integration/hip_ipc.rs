//! Memory and event IPC between processes on the same GPU. Importers release live handles before the owner exits.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::{
    hipEventCreateWithFlags, hipEventDestroy, hipEventRecord, hipFree, hipIpcCloseMemHandle, hipIpcGetEventHandle,
    hipIpcGetMemHandle, hipIpcOpenEventHandle, hipIpcOpenMemHandle, hipMemcpy, hipMemsetAsync,
    hipStreamCreateWithFlags, hipStreamDestroy, hipStreamSynchronize, hipStreamWaitEvent,
};
use common::{have_device, upload};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::ptr::null_mut;
use zlocm_hip_sys::*;

const ROLE: &str = "ZLOCM_TEST_IPC_ROLE";
const ORIGINAL: u32 = 0x1234_5678;
const MODIFIED: u32 = 0xa5a5_a5a5;

fn child(role: &str) -> Command {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["ipc_child", "--exact", "--nocapture", "--test-threads=1"]).env(ROLE, role);
    cmd
}

fn export() -> (*mut std::ffi::c_void, hipEvent_t, [u8; 128]) {
    let p = upload(&[ORIGINAL]);
    let mut stream = null_mut();
    let mut event = null_mut();
    ok!(hipStreamCreateWithFlags(&mut stream, hipStreamNonBlocking));
    ok!(hipEventCreateWithFlags(&mut event, hipEventInterprocess | hipEventDisableTiming));
    ok!(hipEventRecord(event, stream));
    let mut memory_handle = hipIpcMemHandle_t::default();
    let mut event_handle = hipIpcEventHandle_t::default();
    ok!(hipIpcGetMemHandle(&mut memory_handle, p));
    ok!(hipIpcGetEventHandle(&mut event_handle, event));
    ok!(hipStreamDestroy(stream));
    let mut handles = [0; 128];
    for (dst, src) in handles.iter_mut().zip(memory_handle.reserved.into_iter().chain(event_handle.reserved)) {
        *dst = src as u8;
    }
    (p, event, handles)
}

#[test]
fn another_process_waits_for_the_ipc_event_and_updates_shared_memory() {
    if !have_device() {
        return;
    }
    let (data, event, handles) = export();
    let mut process =
        child("import").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    process.stdin.take().unwrap().write_all(&handles).unwrap();
    let output = process.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mut value = 0u32;
    ok!(hipMemcpy((&raw mut value).cast(), data, size_of::<u32>(), hipMemcpyDeviceToHost));
    assert_eq!(value, MODIFIED);
    ok!(hipEventDestroy(event));
    ok!(hipFree(data));
}

/// Compares fresh opens after the owner exits. A successful open does not guarantee that an imported resource
/// can still be used, so the test closes such a handle without performing an operation on it.
#[test]
fn ipc_open_after_owner_exit_matches_cuda() {
    if !have_device() {
        return;
    }
    let output = child("export").output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{stdout}{}", String::from_utf8_lossy(&output.stderr));
    let (_, encoded) = stdout.split_once("ZLOCM_IPC:").expect("the child exported handles");
    let hex = encoded.lines().next().unwrap();
    assert_eq!(hex.len(), 256);
    let values: [u8; 128] = std::array::from_fn(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap());
    let d = zlocm_cuda::driver().unwrap();
    let memory_bytes: [u8; 64] = values[..64].try_into().unwrap();
    let event_bytes: [u8; 64] = values[64..].try_into().unwrap();
    let mut data = null_mut();
    let mut event = null_mut();
    let memory_handle = hipIpcMemHandle_t { reserved: memory_bytes.map(|byte| byte as i8) };
    let event_handle = hipIpcEventHandle_t { reserved: event_bytes.map(|byte| byte as i8) };
    let hip_mem = unsafe { hipIpcOpenMemHandle(&mut data, memory_handle, hipIpcMemLazyEnablePeerAccess) };
    if hip_mem == hipSuccess {
        ok!(hipIpcCloseMemHandle(data));
    }
    let hip_event = unsafe { hipIpcOpenEventHandle(&mut event, event_handle) };
    if hip_event == hipSuccess {
        ok!(hipEventDestroy(event));
    }

    let (mut cuda_data, mut cuda_marker) = (0, null_mut());
    let cuda_mem =
        unsafe { (d.cuIpcOpenMemHandle_v2)(&mut cuda_data, zlocm_cuda::IpcHandle { reserved: memory_bytes }, 1) };
    if cuda_mem == zlocm_cuda::CUDA_SUCCESS {
        assert_eq!(unsafe { (d.cuIpcCloseMemHandle)(cuda_data) }, zlocm_cuda::CUDA_SUCCESS);
    }
    let cuda_event =
        unsafe { (d.cuIpcOpenEventHandle)(&mut cuda_marker, zlocm_cuda::IpcHandle { reserved: event_bytes }) };
    if cuda_event == zlocm_cuda::CUDA_SUCCESS {
        assert_eq!(unsafe { (d.cuEventDestroy_v2)(cuda_marker) }, zlocm_cuda::CUDA_SUCCESS);
    }
    assert_eq!((hip_mem, hip_event), (cuda_mem as hipError_t, cuda_event as hipError_t));
}

#[test]
fn ipc_child() {
    let Ok(role) = std::env::var(ROLE) else { return };
    assert!(have_device());
    if role == "export" {
        let (_, _, handles) = export();
        print!("ZLOCM_IPC:");
        for byte in handles {
            print!("{byte:02x}");
        }
        println!();
        return;
    }
    assert_eq!(role, "import");
    let mut data = [0u8; 128];
    std::io::stdin().read_exact(&mut data).unwrap();
    let mem = hipIpcMemHandle_t { reserved: std::array::from_fn(|i| data[i] as i8) };
    let marker = hipIpcEventHandle_t { reserved: std::array::from_fn(|i| data[64 + i] as i8) };
    let (mut p, mut duplicate, mut event, mut stream) = (null_mut(), null_mut(), null_mut(), null_mut());
    ok!(hipIpcOpenMemHandle(&mut p, mem, hipIpcMemLazyEnablePeerAccess));
    ok!(hipIpcOpenMemHandle(&mut duplicate, mem, hipIpcMemLazyEnablePeerAccess));
    assert_eq!(p, duplicate);
    ok!(hipIpcCloseMemHandle(duplicate));
    ok!(hipIpcOpenEventHandle(&mut event, marker));
    ok!(hipStreamCreateWithFlags(&mut stream, hipStreamNonBlocking));
    ok!(hipStreamWaitEvent(stream, event, 0));
    ok!(hipStreamSynchronize(stream));
    let mut result = 0u32;
    ok!(hipMemcpy((&raw mut result).cast(), p, size_of::<u32>(), hipMemcpyDeviceToHost));
    assert_eq!(result, ORIGINAL);
    ok!(hipMemsetAsync(p, 0xa5, size_of::<u32>(), stream));
    ok!(hipStreamSynchronize(stream));
    ok!(hipStreamDestroy(stream));
    ok!(hipEventDestroy(event));
    ok!(hipIpcCloseMemHandle(p));
}
