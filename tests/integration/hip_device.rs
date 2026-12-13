//! What devices report: the real GPU with `ZLOCM_ARCH` unset (except what AMD kernel code depends on), the
//! architecture's whole profile with it set. zlocm reads `ZLOCM_ARCH` once a process, so each test runs itself again
//! in a child process with the variable it needs; the child checks, the parent passes when the child does.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::*;
use common::have_device;
use std::ffi::{CStr, c_char, c_int};
use zlocm_cuda::attr;
use zlocm_hip_sys::{
    hipDeviceAttribute_t, hipDeviceAttributeMaxSharedMemoryPerBlock,
    hipDeviceAttributeMaxSharedMemoryPerMultiprocessor, hipDeviceAttributeMultiprocessorCount,
    hipDeviceAttributeNumberOfXccs, hipDeviceAttributePhysicalMultiProcessorCount,
    hipDeviceAttributeSharedMemPerBlockOptin, hipDeviceAttributeWarpSize, hipDeviceProp_tR0600,
};

/// Marks the child process and names the test it runs.
const CHILD: &str = "ZLOCM_DEVICE_TEST_CHILD";

/// True in the child, which runs `test` with `ZLOCM_ARCH` as `arch` (unset for None); in the parent, runs the child
/// and returns false once it passed.
fn in_child(test: &str, arch: Option<&str>) -> bool {
    if std::env::var(CHILD).is_ok_and(|t| t == test) {
        return true;
    }
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args([test, "--exact", "--nocapture", "--test-threads=1"]).env(CHILD, test);
    match arch {
        Some(a) => cmd.env("ZLOCM_ARCH", a),
        None => cmd.env_remove("ZLOCM_ARCH"),
    };
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{test} in a child: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    false
}

fn text(c: &[c_char]) -> String {
    unsafe { CStr::from_ptr(c.as_ptr()) }.to_str().unwrap().to_owned()
}

fn props() -> hipDeviceProp_tR0600 {
    let mut p = hipDeviceProp_tR0600::default();
    ok!(hipGetDevicePropertiesR0600(&mut p, 0));
    p
}

fn attribute(a: hipDeviceAttribute_t) -> c_int {
    let mut v = 0;
    ok!(hipDeviceGetAttribute(&mut v, a, 0));
    v
}

fn name() -> String {
    let mut buf = [0 as c_char; 256];
    ok!(hipDeviceGetName(buf.as_mut_ptr(), buf.len() as c_int, 0));
    text(&buf)
}

/// A CUDA attribute of device 0.
fn cuda(a: c_int) -> c_int {
    let d = zlocm_cuda::driver().unwrap();
    let mut v = 0;
    assert_eq!(unsafe { (d.cuDeviceGetAttribute)(&mut v, a, 0) }, 0);
    v
}

#[test]
fn without_zlocm_arch_the_device_is_the_real_gpu() {
    if !in_child("without_zlocm_arch_the_device_is_the_real_gpu", None) || !have_device() {
        return;
    }
    let d = zlocm_cuda::driver().unwrap();
    let mut buf = [0 as c_char; 256];
    assert_eq!(unsafe { (d.cuDeviceGetName)(buf.as_mut_ptr(), 256, 0) }, 0);
    let real = text(&buf);
    let p = props();
    assert_eq!(text(&p.name), real);
    assert_eq!(name(), real);
    let sms = cuda(attr::MULTIPROCESSOR_COUNT);
    assert_eq!(p.multiProcessorCount, sms);
    assert_eq!(attribute(hipDeviceAttributeMultiprocessorCount), sms);
    assert_eq!(attribute(hipDeviceAttributePhysicalMultiProcessorCount), sms);
    // LDS stays the kernel architecture's: gfx950's kernels are sized to it and programs check them against it.
    assert_eq!((p.sharedMemPerBlock, p.sharedMemPerBlockOptin), (160 * 1024, 160 * 1024));
    assert_eq!(attribute(hipDeviceAttributeMaxSharedMemoryPerBlock), 160 * 1024);
    assert_eq!(attribute(hipDeviceAttributeSharedMemPerBlockOptin), 160 * 1024);
    assert_eq!(attribute(hipDeviceAttributeMaxSharedMemoryPerMultiprocessor), 160 * 1024);
    assert_eq!(p.sharedMemPerMultiprocessor, 160 * 1024);
    assert_eq!(p.maxThreadsPerMultiProcessor, cuda(attr::MAX_THREADS_PER_MULTIPROCESSOR));
    assert_eq!(p.maxBlocksPerMultiProcessor, cuda(attr::MAX_BLOCKS_PER_MULTIPROCESSOR));
    assert_eq!(p.regsPerBlock, cuda(attr::MAX_REGISTERS_PER_BLOCK));
    assert_eq!(p.regsPerMultiprocessor, cuda(attr::MAX_REGISTERS_PER_MULTIPROCESSOR));
    assert_eq!(p.maxThreadsPerBlock, cuda(attr::MAX_THREADS_PER_BLOCK));
    assert_eq!(p.maxGridSize[1], cuda(attr::MAX_GRID_DIM_Y));
    assert_eq!(p.l2CacheSize, cuda(attr::L2_CACHE_SIZE));
    // What AMD kernel code depends on: gfx950's.
    assert_eq!(text(&p.gcnArchName), "gfx950:sramecc+:xnack-");
    assert_eq!((p.warpSize, p.major, p.minor), (64, 9, 5));
    assert_eq!(attribute(hipDeviceAttributeWarpSize), 64);
}

#[test]
fn zlocm_arch_gfx950_reports_the_mi355x_profile() {
    if !in_child("zlocm_arch_gfx950_reports_the_mi355x_profile", Some("gfx950")) || !have_device() {
        return;
    }
    let p = props();
    assert_eq!(text(&p.name), "AMD Instinct MI355X");
    assert_eq!(name(), "AMD Instinct MI355X");
    assert_eq!(text(&p.gcnArchName), "gfx950:sramecc+:xnack-");
    assert_eq!((p.warpSize, p.major, p.minor, p.multiProcessorCount), (64, 9, 5, 256));
    assert_eq!(p.sharedMemPerBlock, 160 * 1024, "gfx950's LDS");
    assert_eq!(p.maxThreadsPerMultiProcessor, 2048);
    assert_eq!(p.regsPerBlock, 512 * 4 * 64);
    assert!(p.totalGlobalMem > 0, "memory comes from the real device");
    assert_eq!(attribute(hipDeviceAttributeWarpSize), 64);
    assert_eq!(attribute(hipDeviceAttributeNumberOfXccs), 8);
}

#[test]
fn zlocm_arch_gfx1250_reports_the_mi455x_profile() {
    if !in_child("zlocm_arch_gfx1250_reports_the_mi455x_profile", Some("gfx1250")) || !have_device() {
        return;
    }
    let p = props();
    assert_eq!(text(&p.name), "AMD Instinct MI455X");
    assert_eq!(name(), "AMD Instinct MI455X");
    assert_eq!(text(&p.gcnArchName), "gfx1250");
    assert_eq!((p.warpSize, p.major, p.minor), (32, 12, 5));
    assert_eq!(p.sharedMemPerBlock, 320 * 1024, "gfx1250's LDS");
    assert_eq!(attribute(hipDeviceAttributeWarpSize), 32);
}
