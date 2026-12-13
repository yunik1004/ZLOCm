//! Public ABI of the ROCm 7.14.1 HIP chunk profiler.
#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::{
    hipFree, hipGraphDestroy, hipGraphExecDestroy, hipGraphInstantiate, hipGraphLaunch, hipMalloc, hipMemcpyAsync,
    hipModuleLaunchKernel, hipStreamBeginCapture, hipStreamCreateWithFlags, hipStreamDestroy, hipStreamEndCapture,
};
use common::{arg, function, have_device, lanes};
use std::ffi::{CStr, c_char};
use std::ptr::null_mut;
use zlocm_hip_sys::*;

#[repr(C)]
struct Gpu {
    flags: u64,
    begin: u64,
    end: u64,
    detail: u64,
    count: u32,
    reserved: u32,
    next: *const Gpu,
    words: [u64; 5],
    padding: [u8; 40],
}

#[repr(C)]
struct Row {
    name: *const c_char,
    flags: u64,
    id: u64,
    start: u64,
    end: u64,
    stream: hipStream_t,
    tail: *const Gpu,
    memory1: usize,
    memory2: usize,
    size: u64,
    chunk_id: u32,
    padding: [u8; 44],
    gpu: Gpu,
}

unsafe extern "C" {
    fn hipProfilerEnableExt(first: *mut u64, state: u64) -> hipError_t;
    fn hipProfilerDisableExt(end: *mut u64) -> hipError_t;
    fn hipProfilerGetRecordsExt(
        table: *mut *const *const Row,
        count: *mut usize,
        capacity: *mut usize,
        total: *mut usize,
    ) -> hipError_t;
}

fn name(record: &Row) -> &str {
    // SAFETY: the ABI promises a static NUL-terminated API name.
    unsafe { CStr::from_ptr(record.name) }.to_str().unwrap()
}

#[test]
fn records_native_work_and_preserves_session_ids() {
    if !have_device() {
        return;
    }
    let f = function("add_one");
    let mut a = null_mut();
    let mut b = null_mut();
    let mut stream = null_mut();
    ok!(hipStreamCreateWithFlags(&mut stream, hipStreamNonBlocking));
    let (mut first, mut nested) = (u64::MAX, u64::MAX);
    let status = unsafe { hipProfilerEnableExt(&mut first, 0) };
    if status == hipErrorNotSupported {
        assert!(std::env::var_os("ZLOCM_TEST_REQUIRE_CUPTI").is_none(), "CUPTI is required for this run");
        eprintln!("CUPTI 13.1 profiler unavailable");
        return;
    }
    assert_eq!(status, hipSuccess);
    ok!(hipMalloc(&mut a, 256));
    ok!(hipProfilerEnableExt(&mut nested, u64::MAX));
    assert_eq!(nested, first + 1);
    ok!(hipMalloc(&mut b, 256));
    let host = [2f32; 64];
    ok!(hipMemcpyAsync(a, host.as_ptr().cast(), 256, hipMemcpyHostToDevice, stream));
    let mut n = 64i32;
    let args = [arg(&mut b), arg(&mut a), arg(&mut n)];
    let block = lanes() as u32;
    let grids = 64 / block;
    let launch = || unsafe {
        hipModuleLaunchKernel(f, grids, 1, 1, block, 1, 1, 0, stream, args.as_ptr().cast_mut(), null_mut())
    };
    assert_eq!(launch(), hipSuccess);
    let mut half = 0;
    ok!(hipProfilerDisableExt(&mut half));
    assert!(half > nested);

    let (mut graph, mut execution) = (null_mut(), null_mut());
    ok!(hipStreamBeginCapture(stream, hipStreamCaptureModeThreadLocal));
    assert_eq!(launch(), hipSuccess);
    ok!(hipMemcpyAsync(a, b, 256, hipMemcpyDeviceToDevice, stream));
    ok!(hipStreamEndCapture(stream, &mut graph));
    ok!(hipGraphInstantiate(&mut execution, graph, null_mut(), null_mut(), 0));
    ok!(hipGraphLaunch(execution, stream));
    ok!(hipGraphLaunch(execution, stream));
    let mut end = 0;
    ok!(hipProfilerDisableExt(&mut end));
    assert!(end > half);

    let (mut chunks, mut count, mut capacity, mut total) = (std::ptr::null(), 0, 0, 0);
    ok!(hipProfilerGetRecordsExt(&mut chunks, &mut count, &mut capacity, &mut total));
    assert_eq!((count, capacity, total as u64), (1, 10_000, end));
    assert_eq!((size_of::<Row>(), size_of::<Gpu>()), (256, 128));
    // SAFETY: the chunk remains live, and the profiler publishes total initialized entries.
    let rows = unsafe { std::slice::from_raw_parts(*chunks, total) };
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row.chunk_id, i as u32);
        assert!(row.id != 0 && 1_600_000_000_000_000_000 < row.start && row.start <= row.end);
    }
    assert_eq!(name(&rows[first as usize]), "hipMalloc");
    assert_eq!((rows[first as usize].memory1, rows[first as usize].size), (a as usize, 256));
    let copy = rows.iter().find(|r| name(r) == "hipMemcpyAsync" && r.flags != 0 && r.gpu.flags & 8 == 0).unwrap();
    assert_eq!(
        (copy.memory1, copy.memory2, copy.size, copy.gpu.detail),
        (a as usize, host.as_ptr() as usize, 256, 256)
    );
    assert_eq!((copy.gpu.words[0], copy.gpu.words[1]), (host.as_ptr() as u64, a as u64));
    assert_eq!(copy.stream, stream);
    let kernel = rows.iter().find(|r| name(r) == "hipModuleLaunchKernel" && r.flags != 0).unwrap();
    assert_eq!(kernel.gpu.count, 1);
    assert_eq!(kernel.gpu.words[0], u64::from(grids) | (1 << 32));
    assert_eq!(kernel.gpu.words[1], 1 | (u64::from(block) << 32));
    assert!(kernel.gpu.words[3] != 0 && kernel.gpu.words[4] == 32);
    let replays: Vec<_> = rows.iter().filter(|r| name(r) == "hipGraphLaunch").collect();
    assert_eq!(replays.len(), 2);
    for replay in replays {
        assert_eq!(replay.memory1, execution as usize);
        assert_eq!(replay.gpu.count, 2);
        // SAFETY: a second activity is owned by the record.
        let second = unsafe { replay.gpu.next.as_ref() }.unwrap();
        for op in [&replay.gpu, second] {
            assert!(op.flags & 8 != 0 && op.end >= op.begin && op.begin >= replay.start);
        }
        assert_eq!((replay.gpu.flags & 7, second.flags & 7), (0, 1));
        assert_eq!((second.words[0], second.words[1]), (b as u64, a as u64));
        assert!(replay.gpu.words[3] != 0 && replay.gpu.words[4] == 32);
    }
    ok!(hipGraphExecDestroy(execution));
    ok!(hipGraphDestroy(graph));
    ok!(hipStreamDestroy(stream));
    ok!(hipFree(a));
    ok!(hipFree(b));
}

const CALLBACK_TEST: &str = "ZLOCM_TEST_PROFILER_CALLBACK";
static CALLBACK_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static CALLBACK_REQUIRED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

unsafe extern "C" fn check_slab(rows: *const Row, count: u32, slab: u32, cookie: *mut std::ffi::c_void) {
    // SAFETY: rows and count belong to this callback, cookie points to a process-lifetime atomic.
    let (rows, seen) = unsafe {
        (std::slice::from_raw_parts(rows, count as usize), &*cookie.cast::<std::sync::atomic::AtomicUsize>())
    };
    let valid = match slab {
        0 => count == 10_000 && rows.last().unwrap().chunk_id == 9_999,
        1 => count == 1 && rows[0].chunk_id == 10_000,
        _ => false,
    };
    if !valid || rows.iter().any(|r| r.end < r.start || r.id == 0 || name(r) != "hipGetErrorName") {
        std::process::abort();
    }
    seen.fetch_add(count as usize, std::sync::atomic::Ordering::Release);
}

extern "C" fn check_final_slab() {
    use std::sync::atomic::Ordering;
    if CALLBACK_REQUIRED.load(Ordering::Acquire) && CALLBACK_COUNT.load(Ordering::Acquire) != 10_001 {
        std::process::abort();
    }
}

#[test]
fn streams_completed_slabs_and_flushes_the_tail_at_exit() {
    if std::env::var_os(CALLBACK_TEST).is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "streams_completed_slabs_and_flushes_the_tail_at_exit", "--nocapture"])
            .env(CALLBACK_TEST, "1")
            .output()
            .unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        return;
    }

    unsafe extern "C" {
        fn hipProfilerRegisterChunkCallbackExt(
            callback: Option<unsafe extern "C" fn(*const Row, u32, u32, *mut std::ffi::c_void)>,
            cookie: *mut std::ffi::c_void,
        ) -> hipError_t;
        fn atexit(callback: extern "C" fn()) -> i32;
    }
    use std::sync::atomic::Ordering;
    let cookie = (&raw const CALLBACK_COUNT).cast_mut().cast::<std::ffi::c_void>();
    ok!(hipProfilerRegisterChunkCallbackExt(Some(check_slab), cookie));
    // Register the exit assertion before enablement. The profiler's later handler runs first.
    // SAFETY: the function and its atomics have process lifetime.
    assert_eq!(unsafe { atexit(check_final_slab) }, 0);
    let status = unsafe { hipProfilerEnableExt(null_mut(), 0) };
    if status == hipErrorNotSupported {
        assert!(std::env::var_os("ZLOCM_TEST_REQUIRE_CUPTI").is_none());
        return;
    }
    assert_eq!(status, hipSuccess);
    CALLBACK_REQUIRED.store(true, Ordering::Release);
    for _ in 0..10_001 {
        // SAFETY: this call accepts a HIP error enum constant and returns a static C string.
        assert!(!unsafe { amdhip64::hipGetErrorName(hipSuccess) }.is_null());
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while CALLBACK_COUNT.load(Ordering::Acquire) == 0 {
        assert!(std::time::Instant::now() < deadline, "the full slab must be delivered while profiling is active");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(CALLBACK_COUNT.load(Ordering::Acquire), 10_000);
    ok!(hipProfilerDisableExt(null_mut()));
    assert_eq!(CALLBACK_COUNT.load(Ordering::Acquire), 10_000);
}
