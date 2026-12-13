//! HIP's tracing interface as roctracer uses it (`hipRegisterTracerCallback`): API calls report their id, arguments
//! and both phases with the tracer's correlation id; kernel dispatches, copies, fills and markers commit to a record
//! and deliver it, timed on the host's `CLOCK_BOOTTIME`, with the correlation id of the call that enqueued them.
//! One test: the tracer is the process's.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use common::*;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;
use std::sync::Mutex;
use zlocm_hip_sys::*;

unsafe extern "C" {
    fn hipRegisterTracerCallback(function: *const c_void);
}

/// CLR's `hip_api_trace_data_t`.
#[repr(C)]
struct TraceData {
    api_data: hip_api_data_t,
    phase_enter_timestamp: u64,
    phase_data: u64,
    phase_enter: Option<unsafe extern "C" fn(u32, *mut TraceData)>,
    phase_exit: Option<unsafe extern "C" fn(u32, *mut TraceData)>,
}

/// `activity_record_t`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Record {
    domain: u32,
    kind: u32,
    op: u32,
    correlation_id: u64,
    begin_ns: u64,
    end_ns: u64,
    device_id: c_int,
    queue_id: u64,
    detail: usize,
}

#[derive(Debug, PartialEq)]
enum Event {
    Enter { id: u32, correlation: u64, size: usize },
    Exit { id: u32, correlation: u64 },
    Commit { op: u32 },
    Op { op: u32, kind: u32, correlation: u64, bytes: usize, name: Option<String> },
}

static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static NEXT: Mutex<u64> = Mutex::new(100);
static TIMES: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());

unsafe extern "C" fn enter(id: u32, data: *mut TraceData) {
    let d = unsafe { &*data };
    let size = if id == HIP_API_ID_hipMalloc { unsafe { d.api_data.args.hipMalloc.size } } else { 0 };
    EVENTS.lock().unwrap().push(Event::Enter { id, correlation: d.api_data.correlation_id, size });
}

unsafe extern "C" fn exit(id: u32, data: *mut TraceData) {
    let correlation = unsafe { (*data).api_data.correlation_id };
    EVENTS.lock().unwrap().push(Event::Exit { id, correlation });
}

/// roctracer's `TracerCallback`, following the calls this test makes.
unsafe extern "C" fn report(domain: u32, op: u32, data: *mut c_void) -> c_int {
    const HIP_OPS: u32 = 2;
    const HIP_API: u32 = 3;
    let traced = [
        HIP_API_ID_hipMalloc,
        HIP_API_ID_hipMemcpy,
        HIP_API_ID_hipModuleLaunchKernel,
        HIP_API_ID_hipMemsetAsync,
        HIP_API_ID_hipEventRecord,
    ];
    match domain {
        HIP_API if traced.contains(&op) => {
            let d = unsafe { &mut *data.cast::<TraceData>() };
            let mut next = NEXT.lock().unwrap();
            *next += 1;
            d.api_data.correlation_id = *next;
            d.phase_enter = Some(enter);
            d.phase_exit = Some(exit);
            0
        }
        HIP_OPS if data.is_null() => 0,
        HIP_OPS if data as usize == 1 => {
            EVENTS.lock().unwrap().push(Event::Commit { op });
            0
        }
        HIP_OPS => {
            let r = unsafe { *data.cast::<Record>() };
            assert_eq!(r.domain, HIP_OPS);
            assert_eq!(r.op, op);
            let name = (op == 0).then(|| unsafe { CStr::from_ptr(r.detail as *const c_char) }.to_string_lossy().into());
            let bytes = if op == 1 { r.detail } else { 0 };
            assert_eq!(r.device_id, 1);
            TIMES.lock().unwrap().push((r.begin_ns, r.end_ns));
            EVENTS.lock().unwrap().push(Event::Op { op, kind: r.kind, correlation: r.correlation_id, bytes, name });
            0
        }
        _ => -1,
    }
}

fn boottime() -> u64 {
    unsafe extern "C" {
        fn clock_gettime(clock: c_int, ts: *mut [i64; 2]) -> c_int;
    }
    let mut ts = [0i64; 2];
    unsafe { clock_gettime(7, &mut ts) };
    ts[0] as u64 * 1_000_000_000 + ts[1] as u64
}

#[test]
fn api_calls_and_operations_reach_the_tracer() {
    if !have_device() {
        return;
    }
    let f = function("add_one");
    ok!(hipDeviceSynchronize());
    let start = boottime();
    unsafe { hipRegisterTracerCallback(report as *const c_void) };
    let mut p = null_mut();
    ok!(hipMalloc(&mut p, 512));
    let host = [1f32; 128];
    ok!(hipMemcpy(p, host.as_ptr().cast(), 512, hipMemcpyHostToDevice));
    let mut n = 128i32;
    let mut a = p;
    let mut b = p;
    let mut args = [arg(&mut a), arg(&mut b), arg(&mut n)];
    ok!(hipModuleLaunchKernel(f, 2, 1, 1, 64, 1, 1, 0, null_mut(), args.as_mut_ptr(), null_mut()));
    ok!(hipMemsetAsync(p, 0, 256, null_mut()));
    let mut event = null_mut();
    ok!(hipEventCreate(&mut event));
    ok!(hipEventRecord(event, null_mut()));
    ok!(hipDeviceSynchronize());
    unsafe { hipRegisterTracerCallback(std::ptr::null()) };
    // Not traced once unregistered.
    ok!(hipMemsetAsync(p, 0, 256, null_mut()));
    ok!(hipDeviceSynchronize());
    let end = boottime();
    ok!(hipEventDestroy(event));
    ok!(hipFree(p));

    let events = std::mem::take(&mut *EVENTS.lock().unwrap());
    let kernel = unsafe { CStr::from_ptr(amdhip64::hipKernelNameRef(f)) }.to_string_lossy().into_owned();
    use Event::*;
    // Records arrive as their operations complete, on another thread: compare the calls and commitments in order,
    // and the records as a set.
    let (records, calls): (Vec<_>, Vec<_>) = events.into_iter().partition(|e| matches!(e, Op { .. }));
    assert_eq!(
        calls,
        [
            Enter { id: HIP_API_ID_hipMalloc, correlation: 101, size: 512 },
            Exit { id: HIP_API_ID_hipMalloc, correlation: 101 },
            Enter { id: HIP_API_ID_hipMemcpy, correlation: 102, size: 0 },
            Commit { op: 1 },
            Exit { id: HIP_API_ID_hipMemcpy, correlation: 102 },
            Enter { id: HIP_API_ID_hipModuleLaunchKernel, correlation: 103, size: 0 },
            Commit { op: 0 },
            Exit { id: HIP_API_ID_hipModuleLaunchKernel, correlation: 103 },
            Enter { id: HIP_API_ID_hipMemsetAsync, correlation: 104, size: 0 },
            Commit { op: 1 },
            Exit { id: HIP_API_ID_hipMemsetAsync, correlation: 104 },
            Enter { id: HIP_API_ID_hipEventRecord, correlation: 105, size: 0 },
            Commit { op: 2 },
            Exit { id: HIP_API_ID_hipEventRecord, correlation: 105 },
        ]
    );
    let expected = [
        Op { op: 1, kind: 0x11F4, correlation: 102, bytes: 512, name: None },
        Op { op: 0, kind: 0x11F0, correlation: 103, bytes: 0, name: Some(kernel) },
        Op { op: 1, kind: 0x1207, correlation: 104, bytes: 256, name: None },
        Op { op: 2, kind: 0x11FE, correlation: 105, bytes: 0, name: None },
    ];
    assert_eq!(records.len(), expected.len(), "{records:?}");
    assert!(expected.iter().all(|e| records.contains(e)), "{records:?}");
    for (b, e) in TIMES.lock().unwrap().iter() {
        assert!(start <= *b && b <= e && *e <= end, "{start} {b} {e} {end}");
    }
}
