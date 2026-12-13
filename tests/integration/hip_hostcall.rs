//! Hostcalls and partial workgroups: the kernels of tests/data/kernels/hostcall.hip (device printf, device malloc and
//! free) and partial.hip (`hipExtModuleLaunchKernel` with grid sizes that are not multiples of the workgroup size),
//! run through zlocm and checked against what AMD's runtime gives.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use common::*;
use std::ffi::{CString, c_char, c_int, c_void};
use std::ptr::null_mut;
use zlocm_hip_sys::*;

fn hostcall() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/hostcall.co") } else { include_bytes!("../data/gfx950/hostcall.co") }
}

fn partial() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/partial.co") } else { include_bytes!("../data/gfx950/partial.co") }
}

unsafe extern "C" {
    fn dup(fd: c_int) -> c_int;
    fn dup2(old: c_int, new: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn fflush(stream: *mut c_void) -> c_int;
    fn mkstemp(template: *mut c_char) -> c_int;
}

/// What `f` writes to the process's standard output (file descriptor 1, through the C library's buffer).
fn stdout_of(f: impl FnOnce()) -> String {
    let mut template = *b"/tmp/zlocm-hostcall-XXXXXX\0";
    // SAFETY: plain file descriptor calls on a temporary file.
    unsafe {
        let fd = mkstemp(template.as_mut_ptr().cast());
        assert!(fd >= 0);
        fflush(null_mut());
        let saved = dup(1);
        dup2(fd, 1);
        f();
        fflush(null_mut());
        dup2(saved, 1);
        close(saved);
        close(fd);
    }
    let path = std::ffi::CStr::from_bytes_until_nul(&template).unwrap().to_str().unwrap().to_string();
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let _ = std::fs::remove_file(path);
    text
}

/// Whether this is the process to run `test` in: one of its own, started here and checked to pass, which runs no
/// other test. Standard output is the process's, and the test harness writes its progress there for tests that end
/// meanwhile, into the middle of a line when the C library's buffer is written out.
fn alone(test: &str) -> bool {
    const CHILD: &str = "ZLOCM_HOSTCALL_TEST_CHILD";
    if std::env::var(CHILD).is_ok_and(|t| t == test) {
        return true;
    }
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args([test, "--exact", "--test-threads=1"]).env(CHILD, test);
    let out = cmd.output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && text.contains("1 passed"), "{test} in a child: {text}");
    false
}

/// What C's printf makes of the kernel's format for work-item `i`.
fn printed(i: i64, s: &str, x: f64) -> String {
    let f = CString::new("%d: [%s] [%8.3f] [%-5d] [%c] [%lx] [%*d] [%e] 100%%\n").unwrap();
    let s = CString::new(s).unwrap();
    let mut buf = vec![0u8; 256];
    unsafe extern "C" {
        fn snprintf(b: *mut c_char, n: usize, f: *const c_char, ...) -> c_int;
    }
    // SAFETY: a format and the arguments it reads.
    let n = unsafe {
        snprintf(
            buf.as_mut_ptr().cast(),
            buf.len(),
            f.as_ptr(),
            i as c_int,
            s.as_ptr(),
            x * i as f64,
            i as c_int,
            (b'a' as i64 + i) as c_int,
            (i as u64) * 0x10001,
            4 as c_int,
            i as c_int,
            x,
        )
    };
    String::from_utf8_lossy(&buf[..n as usize]).into_owned()
}

#[test]
fn printf_goes_through_the_hostcall_buffer() {
    if !have_device() || !alone("printf_goes_through_the_hostcall_buffer") {
        return;
    }
    let f = function_in(hostcall(), "print");
    let s = CString::new("hostcall string").unwrap();
    let mut text = upload(s.as_bytes_with_nul());
    let (mut n, mut x) = (100i32, 1.25f64);
    let out = stdout_of(|| run(f, [2, 1, 1], [64, 1, 1], &mut [arg(&mut n), arg(&mut text), arg(&mut x)]));
    let mut got: Vec<&str> =
        out.lines().filter(|l| l.split_once(": [").is_some_and(|(i, _)| i.parse::<u32>().is_ok())).collect();
    got.sort_by_key(|l| l.split(':').next().unwrap().parse::<i64>().unwrap());
    let want: Vec<String> = (0..100).map(|i| printed(i, "hostcall string", 1.25)).collect();
    assert_eq!(got.len(), 100, "{out}");
    for (g, w) in got.iter().zip(&want) {
        assert_eq!(format!("{g}\n"), *w);
    }
}

#[test]
fn malloc_and_free_on_the_device() {
    if !have_device() {
        return;
    }
    let f = function_in(hostcall(), "allocate");
    // Small blocks come from the heap's slabs, large ones (above 3072 bytes) from the devmem hostcall service.
    for (small, large, groups) in [(48, 8192, 4u32), (16, 4096, 64), (3000, 20000, 2)] {
        let threads = groups as usize * 256;
        let mut out = upload(&vec![0u64; threads]);
        let (mut s, mut l) = (small, large);
        run(f, [groups, 1, 1], [256, 1, 1], &mut [arg(&mut out), arg(&mut s), arg(&mut l)]);
        let got: Vec<u64> = download(out, threads);
        for (i, g) in got.iter().enumerate() {
            let i = i as u64;
            let sum: u64 = (0..small as u64 / 4).map(|k| i + k).sum::<u64>()
                + (0..large as u64 / 4).map(|k| 2 * i + k).sum::<u64>();
            assert_eq!(*g, sum | 3 << 62, "work-item {i}, {small} and {large} bytes");
        }
    }
}

#[test]
fn malloc_heap_limit() {
    if !have_device() {
        return;
    }
    let mut v = 0usize;
    ok!(amdhip64::hipDeviceGetLimit(&mut v, hipLimitMallocHeapSize));
    assert_eq!(v, 8 << 20);
    let mut p = 0usize;
    assert_eq!(unsafe { amdhip64::hipDeviceGetLimit(&mut p, hipLimitPrintfFifoSize) }, hipErrorUnsupportedLimit);
    assert_eq!(unsafe { amdhip64::hipDeviceSetLimit(hipLimitMallocHeapSize, usize::MAX) }, hipErrorInvalidValue);
    let mut max = 0usize;
    ok!(amdhip64::hipDeviceGetLimit(&mut max, hipExtLimitScratchMax));
    let mut cur = 0usize;
    ok!(amdhip64::hipDeviceGetLimit(&mut cur, hipExtLimitScratchCurrent));
    assert!(cur <= max && max > 0);
}

/// `hipExtModuleLaunchKernel` of `sizes` over `global` work-items in workgroups of `local`: per work-item its
/// workgroup's sizes, local linear id, lane and the workgroup counts.
fn sizes(global: [u32; 2], local: [u32; 2]) -> (hipError_t, Vec<u32>) {
    let f = function_in(partial(), "sizes");
    let n = (global[0] * global[1]) as usize;
    let mut out = upload(&vec![u32::MAX; 4 * n]);
    let (mut width, mut lx, mut ly) = (global[0], local[0].min(global[0]), local[1].min(global[1]));
    let mut args = [arg(&mut out), arg(&mut width), arg(&mut lx), arg(&mut ly)];
    let r = unsafe {
        amdhip64::hipExtModuleLaunchKernel(
            f,
            global[0],
            global[1],
            1,
            local[0],
            local[1],
            1,
            0,
            null_mut(),
            args.as_mut_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
        )
    };
    ok!(hipDeviceSynchronize());
    (r, download(out, 4 * n))
}

#[test]
fn partial_workgroups() {
    if !have_device() {
        return;
    }
    for (global, local) in
        [([100u32, 1u32], [64u32, 1u32]), ([70, 5], [32, 4]), ([10, 3], [64, 1]), ([130, 1], [128, 1])]
    {
        let (r, got) = sizes(global, local);
        assert_eq!(r, hipSuccess);
        // A workgroup larger than the grid is cut to it.
        let local = [local[0].min(global[0]), local[1].min(global[1])];
        let groups = [global[0].div_ceil(local[0]), global[1].div_ceil(local[1])];
        for y in 0..global[1] {
            for x in 0..global[0] {
                let i = (y * global[0] + x) as usize;
                let (gx, gy) = (x / local[0], y / local[1]);
                let wx = local[0].min(global[0] - gx * local[0]);
                let wy = local[1].min(global[1] - gy * local[1]);
                let id = x % local[0] + (y % local[1]) * wx;
                let lane = id % lanes() as u32;
                let want = [wx, wy, id, lane | groups[0] << 8 | groups[1] << 16];
                assert_eq!(got[4 * i..4 * i + 4], want, "global {global:?} local {local:?} at ({x}, {y})");
            }
        }
    }
}

#[test]
fn uniform_kernels_refuse_partial_workgroups() {
    if !have_device() {
        return;
    }
    let f = function("add_one");
    let mut n = 100i32;
    let (mut a, mut b) = (upload(&[0f32; 128]), upload(&[0f32; 128]));
    let mut args = [arg(&mut a), arg(&mut b), arg(&mut n)];
    let launch = |global: u32, args: &mut [*mut c_void]| unsafe {
        amdhip64::hipExtModuleLaunchKernel(
            f,
            global,
            1,
            1,
            64,
            1,
            1,
            0,
            null_mut(),
            args.as_mut_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
        )
    };
    assert_eq!(launch(100, &mut args), hipErrorInvalidValue);
    assert_eq!(launch(128, &mut args), hipSuccess);
    assert_eq!(launch(0, &mut args), hipErrorInvalidConfiguration);
    ok!(hipDeviceSynchronize());
}

fn clock() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/clock.co") } else { include_bytes!("../data/gfx950/clock.co") }
}

/// clock64() counts at clockInstructionRate and wall_clock64() at the wall clock rate, so over the same stretch their
/// counts are in the ratio of the two rates (loosely: the SM clock CUDA reports is its highest).
#[test]
fn clock_rates() {
    if !have_device() {
        return;
    }
    let mut prop: hipDeviceProp_tR0600 = unsafe { std::mem::zeroed() };
    ok!(amdhip64::hipGetDevicePropertiesR0600(&mut prop, 0));
    let mut wall = 0;
    ok!(amdhip64::hipDeviceGetAttribute(&mut wall, hipDeviceAttributeWallClockRate, 0));
    assert_eq!((prop.clockInstructionRate, wall), (1_000_000, 100_000));
    let f = function_in(clock(), "clocks");
    let mut out = upload(&[0u64; 3]);
    let mut spins = 2_000_000i32;
    run(f, [1, 1, 1], [64, 1, 1], &mut [arg(&mut out), arg(&mut spins)]);
    let got: Vec<u64> = download(out, 3);
    let ratio = got[0] as f64 / got[1] as f64;
    let want = prop.clockInstructionRate as f64 / wall as f64;
    assert!(got[1] > 1000 && (0.4..1.6).contains(&(ratio / want)), "clock {} wall {} ratio {ratio}", got[0], got[1]);
}
