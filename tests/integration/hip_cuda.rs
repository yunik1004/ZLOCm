//! zlocm's HIP API on the CUDA driver of this machine. Each test returns early, passing, when no CUDA device is
//! present (`hipGetDeviceCount` reports none), so the suite also runs where there is no NVIDIA GPU.

use amdhip64::*;
use std::ffi::{CStr, c_int, c_void};
use std::ptr::null_mut;
use zlocm_hip_sys::{
    hipDeviceAttributeWarpSize, hipDeviceProp_tR0600, hipErrorInvalidDevice, hipEvent_t, hipMemcpyDefault,
    hipMemoryTypeDevice, hipMemoryTypeHost, hipPointerAttribute_t, hipStream_t, hipSuccess,
};

fn have_device() -> bool {
    let mut n = 0;
    let found = unsafe { hipGetDeviceCount(&mut n) } == hipSuccess && n > 0;
    if !found {
        eprintln!("no CUDA device: skipped");
    }
    found
}

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, hipSuccess, "{}", stringify!($e))
    };
}

#[test]
fn device_reports_the_gfx950_profile() {
    if !have_device() {
        return;
    }
    let mut p = hipDeviceProp_tR0600::default();
    ok!(hipGetDevicePropertiesR0600(&mut p, 0));
    let s = |c: &[std::ffi::c_char]| unsafe { CStr::from_ptr(c.as_ptr()) }.to_str().unwrap().to_owned();
    assert_eq!(s(&p.name), "AMD Instinct MI355X");
    assert_eq!(s(&p.gcnArchName), "gfx950:sramecc+:xnack-");
    assert_eq!((p.warpSize, p.major, p.minor, p.multiProcessorCount), (64, 9, 5, 256));
    assert_eq!(p.sharedMemPerBlock, 160 * 1024, "gfx950's LDS");
    assert!(p.totalGlobalMem > 0, "memory comes from the real device");
    let mut warp = 0;
    ok!(hipDeviceGetAttribute(&mut warp, hipDeviceAttributeWarpSize, 0));
    assert_eq!(warp, 64);
}

#[test]
fn invalid_device_is_refused() {
    if !have_device() {
        return;
    }
    assert_eq!(unsafe { hipSetDevice(1 << 20) }, hipErrorInvalidDevice);
    unsafe { hipGetLastError() };
}

#[test]
fn copy_round_trip_through_device_memory() {
    if !have_device() {
        return;
    }
    let src: Vec<u32> = (0..1 << 16).collect();
    let bytes = src.len() * 4;
    let mut dev: *mut c_void = null_mut();
    ok!(hipMalloc(&mut dev, bytes));
    ok!(hipMemcpy(dev, src.as_ptr().cast(), bytes, hipMemcpyDefault));
    let mut back = vec![0u32; src.len()];
    ok!(hipMemcpy(back.as_mut_ptr().cast(), dev, bytes, hipMemcpyDefault));
    assert_eq!(back, src);
    ok!(hipMemset(dev, 0xab, bytes));
    ok!(hipMemcpyDtoH(back.as_mut_ptr().cast(), dev, bytes));
    assert!(back.iter().all(|&v| v == 0xabab_abab));
    ok!(hipFree(dev));
    ok!(hipFree(null_mut()));
}

#[test]
fn async_copy_on_a_stream_with_timing_events() {
    if !have_device() {
        return;
    }
    let (mut stream, mut start, mut stop): (hipStream_t, hipEvent_t, hipEvent_t) = (null_mut(), null_mut(), null_mut());
    ok!(hipStreamCreateWithFlags(&mut stream, 1));
    ok!(hipEventCreate(&mut start));
    ok!(hipEventCreate(&mut stop));
    let n = 1 << 20;
    let (mut host, mut dev): (*mut c_void, *mut c_void) = (null_mut(), null_mut());
    ok!(hipHostMalloc(&mut host, n, 0));
    ok!(hipMalloc(&mut dev, n));
    unsafe { std::ptr::write_bytes(host.cast::<u8>(), 7, n) };
    ok!(hipEventRecord(start, stream));
    ok!(hipMemcpyAsync(dev, host, n, hipMemcpyDefault, stream));
    // The stream is non-blocking: it does not wait for the null stream, nor the null stream for it.
    ok!(hipStreamSynchronize(stream));
    ok!(hipMemsetAsync(host, 0, n, null_mut()));
    ok!(hipDeviceSynchronize());
    ok!(hipMemcpyAsync(host, dev, n, hipMemcpyDefault, stream));
    ok!(hipEventRecord(stop, stream));
    ok!(hipStreamSynchronize(stream));
    assert_eq!(unsafe { hipStreamQuery(stream) }, hipSuccess);
    assert!(unsafe { std::slice::from_raw_parts(host.cast::<u8>(), n) }.iter().all(|&b| b == 7));
    let mut ms = -1.0;
    ok!(hipEventElapsedTime(&mut ms, start, stop));
    assert!(ms >= 0.0);
    ok!(hipFree(dev));
    ok!(hipHostFree(host));
    ok!(hipEventDestroy(start));
    ok!(hipEventDestroy(stop));
    ok!(hipStreamDestroy(stream));
}

#[test]
fn pointer_attributes_tell_device_from_host() {
    if !have_device() {
        return;
    }
    let (mut dev, mut host): (*mut c_void, *mut c_void) = (null_mut(), null_mut());
    ok!(hipMalloc(&mut dev, 256));
    ok!(hipHostMalloc(&mut host, 256, 0));
    let mut a = hipPointerAttribute_t::default();
    ok!(hipPointerGetAttributes(&mut a, dev));
    assert_eq!((a.type_, a.device), (hipMemoryTypeDevice, 0 as c_int));
    ok!(hipPointerGetAttributes(&mut a, host));
    assert_eq!(a.type_, hipMemoryTypeHost);
    ok!(hipFree(dev));
    ok!(hipHostFree(host));
}
