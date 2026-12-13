//! The functions CLR refuses during a stream capture, against a model of CLR's checks (hipamd/src/hip_internal.hpp
//! `CHECK_STREAM_CAPTURE_SUPPORTED`, `CHECK_SUPPORTED_DURING_CAPTURE`, `CHECK_STREAM_CAPTURING`, hip_stream.cpp
//! `StreamCaptureOngoing`, hip_event.cpp `checkEventCaptureRestrictions`): each function with valid arguments under
//! captures in every mode, called from the capturing thread and another, in each of the caller's capture modes; the
//! code it returns, which captures it invalidates, and what ending them returns. Fails without a CUDA device.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::*;
use common::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use zlocm_hip_sys as h;

/// Every test holds it: the captures of one must not meet another's calls.
static LOCK: Mutex<()> = Mutex::new(());

const G: u32 = h::hipStreamCaptureModeGlobal;
const TL: u32 = h::hipStreamCaptureModeThreadLocal;
const R: u32 = h::hipStreamCaptureModeRelaxed;
const UNSUPPORTED: u32 = h::hipErrorStreamCaptureUnsupported;
const IMPLICIT: u32 = h::hipErrorStreamCaptureImplicit;
const INVALIDATED: u32 = h::hipErrorStreamCaptureInvalidated;

/// The thread's capture mode set to `m`; the one before returned.
fn set_mode(m: u32) -> u32 {
    let mut m = m;
    ok!(hipThreadExchangeStreamCaptureMode(&mut m));
    m
}

fn status(s: usize) -> u32 {
    let mut x = 99;
    ok!(hipStreamIsCapturing(s as h::hipStream_t, &mut x));
    x
}

/// Ends the capture of `s`, destroying its graph: what ending returned.
fn end(s: usize) -> u32 {
    let mut g: h::hipGraph_t = null_mut();
    let r = unsafe { hipStreamEndCapture(s as h::hipStream_t, &mut g) };
    if !g.is_null() {
        ok!(hipGraphDestroy(g));
    }
    r
}

type Job = Box<dyn FnOnce() + Send>;

/// A thread running closures one at a time, for captures and calls of another thread than the test's.
struct Worker(Sender<Job>);

impl Worker {
    fn new() -> Worker {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            for job in rx {
                job();
            }
        });
        Worker(tx)
    }

    fn run<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> T {
        let (tx, rx) = channel();
        self.0
            .send(Box::new(move || {
                let _ = tx.send(f());
            }))
            .unwrap();
        rx.recv().expect("the worker's call panicked")
    }
}

/// What the tests' calls work on, made outside any capture: handles as integers.
struct Env {
    /// Device memory, 1 MiB, and a second block.
    dev: usize,
    dev2: usize,
    /// Pageable host memory, 1 MiB.
    host: usize,
    /// 64 x 64 one-byte arrays.
    arr: usize,
    arr2: usize,
    /// Managed memory, 64 KiB.
    managed: usize,
    /// A stream that never captures.
    other: usize,
    /// An event recorded on `other`, complete.
    event: usize,
    /// A mipmapped array of one level.
    mip: usize,
}

const N: usize = 256;

fn env() -> Env {
    let mut dev = null_mut();
    let mut dev2 = null_mut();
    ok!(hipMalloc(&mut dev, 1 << 20));
    ok!(hipMalloc(&mut dev2, 1 << 20));
    ok!(hipMemset(dev, 0, 1 << 20));
    let host = Box::leak(vec![0u8; 1 << 20].into_boxed_slice()).as_mut_ptr() as usize;
    let desc = channel_u8();
    let mut arr = null_mut();
    let mut arr2 = null_mut();
    ok!(hipMallocArray(&mut arr, &desc, 64, 64, 0));
    ok!(hipMallocArray(&mut arr2, &desc, 64, 64, 0));
    let mut managed = null_mut();
    ok!(hipMallocManaged(&mut managed, 1 << 16, h::hipMemAttachGlobal));
    let mut other = null_mut();
    ok!(hipStreamCreateWithFlags(&mut other, h::hipStreamNonBlocking));
    let mut event = null_mut();
    ok!(hipEventCreate(&mut event));
    ok!(hipEventRecord(event, other));
    ok!(hipEventSynchronize(event));
    let mut mip = null_mut();
    ok!(hipMallocMipmappedArray(&mut mip, &desc, h::hipExtent { width: 64, height: 64, depth: 0 }, 1, 0));
    Env {
        dev: dev as usize,
        dev2: dev2 as usize,
        host,
        arr: arr as usize,
        arr2: arr2 as usize,
        managed: managed as usize,
        other: other as usize,
        event: event as usize,
        mip: mip as usize,
    }
}

fn channel_u8() -> h::hipChannelFormatDesc {
    h::hipChannelFormatDesc { x: 8, y: 0, z: 0, w: 0, f: h::hipChannelFormatKindUnsigned }
}

fn p(x: usize) -> *mut c_void {
    x as *mut c_void
}

/// How CLR checks a function during a capture.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Check {
    /// `CHECK_STREAM_CAPTURE_SUPPORTED`: by the caller's mode, its own captures or (global mode) every global one
    /// invalidated, `hipErrorStreamCaptureUnsupported`.
    Supported,
    /// `Supported`, then `!tls.capture_streams_.empty() || !g_captureStreams.empty()` refusing without
    /// invalidating (`hipMallocManaged`, `ihipMemAdvise`).
    SupportedThenAny,
    /// The second half of `SupportedThenAny` alone.
    Any,
    /// `CHECK_SUPPORTED_DURING_CAPTURE`: every capture invalidated, `hipErrorStreamCaptureUnsupported`.
    DuringCapture,
    /// `CHECK_STREAM_CAPTURING`: every capture invalidated, `hipErrorStreamCaptureImplicit`.
    Capturing,
    /// `StreamCaptureOngoing` of a stream not capturing, or `checkEventCaptureRestrictions` of an event not
    /// captured: relaxed callers pass, global ones are refused for any global capture (every global one
    /// invalidated), then any caller for its own (invalidated).
    Ongoing,
    /// `StreamCaptureOngoing` of the capturing stream, or `hipStreamAddCallback` on it: that capture invalidated,
    /// `hipErrorStreamCaptureUnsupported`.
    OnCapturing,
    /// `hipStreamAddCallback` on the null stream: `CHECK_STREAM_CAPTURING` while a blocking stream captures.
    NullCallback,
    /// No check: the null stream's synchronization and query, `hipMemcpyWithStream` on it.
    None,
}

/// A function: `prep` makes what it consumes (outside the capture), `call` calls it (writing what it makes into the
/// slots), `clean` releases both after the capture ends; `pass` is its code when CLR lets it run.
struct Case {
    name: &'static str,
    check: Check,
    prep: fn(&Env) -> [usize; 2],
    call: fn(&Env, &mut [usize; 2], usize) -> u32,
    clean: fn(&Env, [usize; 2], u32),
    pass: u32,
}

fn none(_: &Env) -> [usize; 2] {
    [0; 2]
}
fn keep(_: &Env, _: [usize; 2], _: u32) {}
fn free_dev(_: &Env, s: [usize; 2], _: u32) {
    if s[0] != 0 {
        ok!(hipFree(p(s[0])));
    }
}
fn free_host(_: &Env, s: [usize; 2], _: u32) {
    if s[0] != 0 {
        ok!(hipHostFree(p(s[0])));
    }
}
fn free_array(_: &Env, s: [usize; 2], _: u32) {
    if s[0] != 0 {
        ok!(hipArrayDestroy(s[0] as h::hipArray_t));
    }
}
fn free_mip(_: &Env, s: [usize; 2], _: u32) {
    if s[0] != 0 {
        ok!(hipMipmappedArrayDestroy(s[0] as h::hipMipmappedArray_t));
    }
}
fn prep_dev(_: &Env) -> [usize; 2] {
    let mut d = null_mut();
    ok!(hipMalloc(&mut d, N));
    [d as usize, 0]
}
fn prep_host(_: &Env) -> [usize; 2] {
    let mut d = null_mut();
    ok!(hipHostMalloc(&mut d, N, 0));
    [d as usize, 0]
}
fn prep_array(_: &Env) -> [usize; 2] {
    let mut a = null_mut();
    ok!(hipMallocArray(&mut a, &channel_u8(), 64, 64, 0));
    [a as usize, 0]
}
fn prep_mip(_: &Env) -> [usize; 2] {
    let mut m = null_mut();
    ok!(hipMallocMipmappedArray(&mut m, &channel_u8(), h::hipExtent { width: 64, height: 64, depth: 0 }, 1, 0));
    [m as usize, 0]
}
/// A consumed resource (slot 0) is released unless the call released it.
macro_rules! consumed {
    (|$x:ident| $release:expr) => {
        |_, s, code| {
            if code != h::hipSuccess {
                let $x = s[0];
                $release
            }
        }
    };
}
fn desc_1d() -> h::HIP_ARRAY_DESCRIPTOR {
    h::HIP_ARRAY_DESCRIPTOR { Width: 64, Height: 64, Format: h::HIP_AD_FORMAT_UNSIGNED_INT8, NumChannels: 1 }
}
fn desc_3d() -> h::HIP_ARRAY3D_DESCRIPTOR {
    h::HIP_ARRAY3D_DESCRIPTOR {
        Width: 64,
        Height: 64,
        Depth: 0,
        Format: h::HIP_AD_FORMAT_UNSIGNED_INT8,
        NumChannels: 1,
        Flags: 0,
    }
}
fn pitched(x: usize) -> h::hipPitchedPtr {
    h::hipPitchedPtr { ptr: p(x), pitch: 64, xsize: 64, ysize: 4 }
}
fn copy_3d(e: &Env) -> h::hipMemcpy3DParms {
    h::hipMemcpy3DParms {
        srcPtr: pitched(e.dev),
        dstPtr: pitched(e.dev2),
        extent: h::hipExtent { width: 64, height: 4, depth: 1 },
        kind: h::hipMemcpyDeviceToDevice,
        ..Default::default()
    }
}
fn copy_param_2d(e: &Env) -> h::hip_Memcpy2D {
    h::hip_Memcpy2D {
        srcMemoryType: h::hipMemoryTypeDevice,
        srcDevice: p(e.dev),
        srcPitch: 64,
        dstMemoryType: h::hipMemoryTypeDevice,
        dstDevice: p(e.dev2),
        dstPitch: 64,
        WidthInBytes: 64,
        Height: 4,
        ..Default::default()
    }
}
fn drv_3d(e: &Env) -> h::HIP_MEMCPY3D {
    h::HIP_MEMCPY3D {
        srcMemoryType: h::hipMemoryTypeDevice,
        srcDevice: p(e.dev),
        srcPitch: 64,
        srcHeight: 4,
        dstMemoryType: h::hipMemoryTypeDevice,
        dstDevice: p(e.dev2),
        dstPitch: 64,
        dstHeight: 4,
        WidthInBytes: 64,
        Height: 4,
        Depth: 1,
        ..Default::default()
    }
}

unsafe extern "C" fn callback(_: h::hipStream_t, _: h::hipError_t, _: *mut c_void) {}

/// A case with no resources to make (`prep`) and none to release (`clean`) unless given, passing with success.
macro_rules! case {
    ($name:expr, $check:ident, $call:expr) => {
        Case { name: $name, check: Check::$check, prep: none, call: $call, clean: keep, pass: h::hipSuccess }
    };
    ($name:expr, $check:ident, $call:expr, clean: $clean:expr) => {
        Case { name: $name, check: Check::$check, prep: none, call: $call, clean: $clean, pass: h::hipSuccess }
    };
    ($name:expr, $check:ident, prep: $prep:expr, $call:expr, clean: $clean:expr) => {
        Case { name: $name, check: Check::$check, prep: $prep, call: $call, clean: $clean, pass: h::hipSuccess }
    };
}

fn cases() -> Vec<Case> {
    vec![
        // CHECK_STREAM_CAPTURE_SUPPORTED
        case!("hipMalloc", Supported, |_, o, _| unsafe { hipMalloc((&raw mut o[0]).cast(), N) }, clean: free_dev),
        case!(
            "hipHostMalloc",
            Supported,
            |_, o, _| unsafe { hipHostMalloc((&raw mut o[0]).cast(), N, 0) },
            clean: free_host
        ),
        case!(
            "hipMallocHost",
            Supported,
            |_, o, _| unsafe { hipMallocHost((&raw mut o[0]).cast(), N) },
            clean: free_host
        ),
        case!(
            "hipMemAllocHost",
            Supported,
            |_, o, _| unsafe { hipMemAllocHost((&raw mut o[0]).cast(), N) },
            clean: free_host
        ),
        case!(
            "hipHostAlloc",
            Supported,
            |_, o, _| unsafe { hipHostAlloc((&raw mut o[0]).cast(), N, 0) },
            clean: free_host
        ),
        case!(
            "hipFree",
            Supported,
            prep: prep_dev,
            |_, o, _| unsafe { hipFree(p(o[0])) },
            clean: consumed!(|x| ok!(hipFree(p(x))))
        ),
        case!(
            "hipHostFree",
            Supported,
            prep: prep_host,
            |_, o, _| unsafe { hipHostFree(p(o[0])) },
            clean: consumed!(|x| ok!(hipHostFree(p(x))))
        ),
        case!(
            "hipFreeHost",
            Supported,
            prep: prep_host,
            |_, o, _| unsafe { hipFreeHost(p(o[0])) },
            clean: consumed!(|x| ok!(hipHostFree(p(x))))
        ),
        case!(
            "hipMallocPitch",
            Supported,
            |_, o, _| unsafe { hipMallocPitch((&raw mut o[0]).cast(), &mut o[1], 64, 4) },
            clean: free_dev
        ),
        case!(
            "hipMemAllocPitch",
            Supported,
            |_, o, _| unsafe { hipMemAllocPitch((&raw mut o[0]).cast(), &mut o[1], 64, 4, 4) },
            clean: free_dev
        ),
        case!(
            "hipMalloc3D",
            Supported,
            |_, o, _| {
                let mut pp = h::hipPitchedPtr::default();
                let r = unsafe { hipMalloc3D(&mut pp, h::hipExtent { width: 64, height: 4, depth: 2 }) };
                o[0] = pp.ptr as usize;
                r
            },
            clean: free_dev
        ),
        case!(
            "hipArrayCreate",
            Supported,
            |_, o, _| unsafe { hipArrayCreate((&raw mut o[0]).cast(), &desc_1d()) },
            clean: free_array
        ),
        case!(
            "hipMallocArray",
            Supported,
            |_, o, _| unsafe { hipMallocArray((&raw mut o[0]).cast(), &channel_u8(), 64, 64, 0) },
            clean: free_array
        ),
        case!(
            "hipArray3DCreate",
            Supported,
            |_, o, _| unsafe { hipArray3DCreate((&raw mut o[0]).cast(), &desc_3d()) },
            clean: free_array
        ),
        case!(
            "hipMalloc3DArray",
            Supported,
            |_, o, _| unsafe {
                hipMalloc3DArray((&raw mut o[0]).cast(), &channel_u8(), h::hipExtent { width: 64, height: 64, depth: 2 }, 0)
            },
            clean: free_array
        ),
        case!(
            "hipFreeArray",
            Supported,
            prep: prep_array,
            |_, o, _| unsafe { hipFreeArray(o[0] as h::hipArray_t) },
            clean: consumed!(|x| ok!(hipArrayDestroy(x as h::hipArray_t)))
        ),
        case!(
            "hipArrayDestroy",
            Supported,
            prep: prep_array,
            |_, o, _| unsafe { hipArrayDestroy(o[0] as h::hipArray_t) },
            clean: consumed!(|x| ok!(hipArrayDestroy(x as h::hipArray_t)))
        ),
        case!("hipArrayGetInfo", Supported, |e, _, _| unsafe {
            let mut d = h::hipChannelFormatDesc::default();
            let mut x = h::hipExtent::default();
            let mut f = 0;
            hipArrayGetInfo(&mut d, &mut x, &mut f, e.arr as h::hipArray_t)
        }),
        case!("hipArrayGetDescriptor", Supported, |e, _, _| unsafe {
            let mut d = h::HIP_ARRAY_DESCRIPTOR::default();
            hipArrayGetDescriptor(&mut d, e.arr as h::hipArray_t)
        }),
        case!("hipArray3DGetDescriptor", Supported, |e, _, _| unsafe {
            let mut d = h::HIP_ARRAY3D_DESCRIPTOR::default();
            hipArray3DGetDescriptor(&mut d, e.arr as h::hipArray_t)
        }),
        case!(
            "hipHostRegister",
            Supported,
            |e, o, _| {
                let r = unsafe { hipHostRegister(p(e.host + (1 << 19)), 4096, 0) };
                o[0] = usize::from(r == h::hipSuccess);
                r
            },
            clean: |e, o, _| if o[0] != 0 {
                ok!(hipHostUnregister(p(e.host + (1 << 19))))
            }
        ),
        case!(
            "hipHostUnregister",
            Supported,
            prep: |e| {
                ok!(hipHostRegister(p(e.host + (1 << 19)), 4096, 0));
                [0; 2]
            },
            |e, _, _| unsafe { hipHostUnregister(p(e.host + (1 << 19))) },
            clean: |e, _, code| if code != h::hipSuccess {
                ok!(hipHostUnregister(p(e.host + (1 << 19))))
            }
        ),
        case!(
            "hipMipmappedArrayCreate",
            Supported,
            |_, o, _| unsafe {
                let mut d = desc_3d();
                hipMipmappedArrayCreate((&raw mut o[0]).cast(), &mut d, 1)
            },
            clean: free_mip
        ),
        case!(
            "hipMallocMipmappedArray",
            Supported,
            |_, o, _| unsafe {
                hipMallocMipmappedArray(
                    (&raw mut o[0]).cast(),
                    &channel_u8(),
                    h::hipExtent { width: 64, height: 64, depth: 0 },
                    1,
                    0,
                )
            },
            clean: free_mip
        ),
        case!(
            "hipMipmappedArrayDestroy",
            Supported,
            prep: prep_mip,
            |_, o, _| unsafe { hipMipmappedArrayDestroy(o[0] as h::hipMipmappedArray_t) },
            clean: consumed!(|x| ok!(hipMipmappedArrayDestroy(x as h::hipMipmappedArray_t)))
        ),
        case!(
            "hipFreeMipmappedArray",
            Supported,
            prep: prep_mip,
            |_, o, _| unsafe { hipFreeMipmappedArray(o[0] as h::hipMipmappedArray_t) },
            clean: consumed!(|x| ok!(hipMipmappedArrayDestroy(x as h::hipMipmappedArray_t)))
        ),
        case!("hipGetMipmappedArrayLevel", Supported, |e, _, _| unsafe {
            let mut a = null_mut();
            hipGetMipmappedArrayLevel(&mut a, e.mip as h::hipMipmappedArray_const_t, 0)
        }),
        case!("hipMemPrefetchAsync", Supported, |e, _, _| unsafe {
            hipMemPrefetchAsync(p(e.managed), 4096, 0, e.other as h::hipStream_t)
        }),
        case!("hipMemPrefetchAsync_v2", Supported, |e, _, _| unsafe {
            let loc = h::hipMemLocation { type_: h::hipMemLocationTypeDevice, id: 0 };
            hipMemPrefetchAsync_v2(p(e.managed), 4096, loc, 0, e.other as h::hipStream_t)
        }),
        case!(
            "hipModuleUnload",
            Supported,
            prep: |_| {
                let mut m = null_mut();
                ok!(hipModuleLoadData(&mut m, basic().as_ptr().cast()));
                [m as usize, 0]
            },
            |_, o, _| unsafe { hipModuleUnload(o[0] as h::hipModule_t) },
            clean: consumed!(|x| ok!(hipModuleUnload(x as h::hipModule_t)))
        ),
        // CHECK_STREAM_CAPTURE_SUPPORTED, then any capture of the thread or a global one.
        case!(
            "hipMallocManaged",
            SupportedThenAny,
            |_, o, _| unsafe { hipMallocManaged((&raw mut o[0]).cast(), N, h::hipMemAttachGlobal) },
            clean: free_dev
        ),
        case!("hipMemAdvise", SupportedThenAny, |e, _, _| unsafe {
            hipMemAdvise(p(e.managed), 4096, h::hipMemAdviseSetReadMostly, 0)
        }),
        case!("hipMemAdvise_v2", SupportedThenAny, |e, _, _| unsafe {
            let loc = h::hipMemLocation { type_: h::hipMemLocationTypeDevice, id: 0 };
            hipMemAdvise_v2(p(e.managed), 4096, h::hipMemAdviseUnsetReadMostly, loc)
        }),
        // Any capture of the thread or a global one, nothing invalidated.
        case!("hipDeviceSetCacheConfig", Any, |_, _, _| unsafe { hipDeviceSetCacheConfig(h::hipFuncCachePreferNone) }),
        case!("hipDeviceSetSharedMemConfig", Any, |_, _, _| unsafe {
            hipDeviceSetSharedMemConfig(h::hipSharedMemBankSizeFourByte)
        }),
        case!("hipDeviceSetMemPool", Any, |_, _, _| {
            let mut pool = null_mut();
            ok!(hipDeviceGetDefaultMemPool(&mut pool, 0));
            unsafe { hipDeviceSetMemPool(0, pool) }
        }),
        case!(
            "hipMemPoolCreate",
            Any,
            |_, o, _| unsafe {
                let props = h::hipMemPoolProps {
                    allocType: h::hipMemAllocationTypePinned,
                    location: h::hipMemLocation { type_: h::hipMemLocationTypeDevice, id: 0 },
                    ..Default::default()
                };
                hipMemPoolCreate((&raw mut o[0]).cast(), &props)
            },
            clean: |_, o, _| if o[0] != 0 {
                ok!(hipMemPoolDestroy(o[0] as h::hipMemPool_t))
            }
        ),
        case!(
            "hipMemPoolDestroy",
            Any,
            prep: |_| {
                let props = h::hipMemPoolProps {
                    allocType: h::hipMemAllocationTypePinned,
                    location: h::hipMemLocation { type_: h::hipMemLocationTypeDevice, id: 0 },
                    ..Default::default()
                };
                let mut pool = null_mut();
                ok!(hipMemPoolCreate(&mut pool, &props));
                [pool as usize, 0]
            },
            |_, o, _| unsafe { hipMemPoolDestroy(o[0] as h::hipMemPool_t) },
            clean: consumed!(|x| ok!(hipMemPoolDestroy(x as h::hipMemPool_t)))
        ),
        // CHECK_SUPPORTED_DURING_CAPTURE
        case!("hipDeviceSynchronize", DuringCapture, |_, _, _| unsafe { hipDeviceSynchronize() }),
        // CHECK_STREAM_CAPTURING: the synchronous copies and fills.
        case!("hipMemcpy", Capturing, |e, _, _| unsafe {
            hipMemcpy(p(e.dev2), p(e.dev), N, h::hipMemcpyDeviceToDevice)
        }),
        case!("hipMemcpy_spt", Capturing, |e, _, _| unsafe {
            hipMemcpy_spt(p(e.dev2), p(e.dev), N, h::hipMemcpyDeviceToDevice)
        }),
        case!("hipMemcpyHtoD", Capturing, |e, _, _| unsafe { hipMemcpyHtoD(p(e.dev), p(e.host), N) }),
        case!("hipMemcpyDtoH", Capturing, |e, _, _| unsafe { hipMemcpyDtoH(p(e.host), p(e.dev), N) }),
        case!("hipMemcpyDtoD", Capturing, |e, _, _| unsafe { hipMemcpyDtoD(p(e.dev2), p(e.dev), N) }),
        case!("hipMemcpyPeer", Capturing, |e, _, _| unsafe { hipMemcpyPeer(p(e.dev2), 0, p(e.dev), 0, N) }),
        case!("hipMemcpyToSymbol", Capturing, |e, _, _| unsafe {
            hipMemcpyToSymbol(null(), p(e.host), N, 0, h::hipMemcpyHostToDevice)
        }),
        case!("hipMemcpyToSymbol_spt", Capturing, |e, _, _| unsafe {
            hipMemcpyToSymbol_spt(null(), p(e.host), N, 0, h::hipMemcpyHostToDevice)
        }),
        case!("hipMemcpyFromSymbol", Capturing, |e, _, _| unsafe {
            hipMemcpyFromSymbol(p(e.host), null(), N, 0, h::hipMemcpyDeviceToHost)
        }),
        case!("hipMemcpyFromSymbol_spt", Capturing, |e, _, _| unsafe {
            hipMemcpyFromSymbol_spt(p(e.host), null(), N, 0, h::hipMemcpyDeviceToHost)
        }),
        case!("hipMemcpyParam2D", Capturing, |e, _, _| unsafe { hipMemcpyParam2D(&copy_param_2d(e)) }),
        case!("hipMemcpy2D", Capturing, |e, _, _| unsafe {
            hipMemcpy2D(p(e.dev2), 64, p(e.dev), 64, 64, 4, h::hipMemcpyDeviceToDevice)
        }),
        case!("hipMemcpy2D_spt", Capturing, |e, _, _| unsafe {
            hipMemcpy2D_spt(p(e.dev2), 64, p(e.dev), 64, 64, 4, h::hipMemcpyDeviceToDevice)
        }),
        case!("hipMemcpy2DToArray", Capturing, |e, _, _| unsafe {
            hipMemcpy2DToArray(e.arr as h::hipArray_t, 0, 0, p(e.dev), 64, 64, 4, h::hipMemcpyDeviceToDevice)
        }),
        case!("hipMemcpy2DToArray_spt", Capturing, |e, _, _| unsafe {
            hipMemcpy2DToArray_spt(e.arr as h::hipArray_t, 0, 0, p(e.dev), 64, 64, 4, h::hipMemcpyDeviceToDevice)
        }),
        case!("hipMemcpyToArray", Capturing, |e, _, _| unsafe {
            hipMemcpyToArray(e.arr as h::hipArray_t, 0, 0, p(e.host), 64, h::hipMemcpyHostToDevice)
        }),
        case!("hipMemcpyFromArray", Capturing, |e, _, _| unsafe {
            hipMemcpyFromArray(p(e.host), e.arr as h::hipArray_const_t, 0, 0, 64, h::hipMemcpyDeviceToHost)
        }),
        case!("hipMemcpyFromArray_spt", Capturing, |e, _, _| unsafe {
            hipMemcpyFromArray_spt(p(e.host), e.arr as h::hipArray_const_t, 0, 0, 64, h::hipMemcpyDeviceToHost)
        }),
        case!("hipMemcpy2DFromArray", Capturing, |e, _, _| unsafe {
            hipMemcpy2DFromArray(p(e.dev2), 64, e.arr as h::hipArray_const_t, 0, 0, 64, 4, h::hipMemcpyDeviceToDevice)
        }),
        case!("hipMemcpy2DFromArray_spt", Capturing, |e, _, _| unsafe {
            hipMemcpy2DFromArray_spt(
                p(e.dev2),
                64,
                e.arr as h::hipArray_const_t,
                0,
                0,
                64,
                4,
                h::hipMemcpyDeviceToDevice,
            )
        }),
        case!("hipMemcpy2DArrayToArray", Capturing, |e, _, _| unsafe {
            hipMemcpy2DArrayToArray(
                e.arr2 as h::hipArray_t,
                0,
                0,
                e.arr as h::hipArray_const_t,
                0,
                0,
                64,
                4,
                h::hipMemcpyDeviceToDevice,
            )
        }),
        case!("hipMemcpyAtoA", Capturing, |e, _, _| unsafe {
            hipMemcpyAtoA(e.arr2 as h::hipArray_t, 0, e.arr as h::hipArray_t, 0, 64)
        }),
        case!("hipMemcpyDtoA", Capturing, |e, _, _| unsafe { hipMemcpyDtoA(e.arr as h::hipArray_t, 0, p(e.dev), 64) }),
        case!("hipMemcpyHtoA", Capturing, |e, _, _| unsafe { hipMemcpyHtoA(e.arr as h::hipArray_t, 0, p(e.host), 64) }),
        case!("hipMemcpyAtoH", Capturing, |e, _, _| unsafe { hipMemcpyAtoH(p(e.host), e.arr as h::hipArray_t, 0, 64) }),
        case!("hipMemcpy3D", Capturing, |e, _, _| unsafe { hipMemcpy3D(&copy_3d(e)) }),
        case!("hipMemcpy3D_spt", Capturing, |e, _, _| unsafe { hipMemcpy3D_spt(&copy_3d(e)) }),
        case!("hipDrvMemcpy3D", Capturing, |e, _, _| unsafe { hipDrvMemcpy3D(&drv_3d(e)) }),
        case!("hipMemset", Capturing, |e, _, _| unsafe { hipMemset(p(e.dev2), 1, N) }),
        case!("hipMemset_spt", Capturing, |e, _, _| unsafe { hipMemset_spt(p(e.dev2), 1, N) }),
        case!("hipMemsetD8", Capturing, |e, _, _| unsafe { hipMemsetD8(p(e.dev2), 1, N) }),
        case!("hipMemsetD16", Capturing, |e, _, _| unsafe { hipMemsetD16(p(e.dev2), 1, N) }),
        case!("hipMemsetD32", Capturing, |e, _, _| unsafe { hipMemsetD32(p(e.dev2), 1, N) }),
        case!("hipMemset2D", Capturing, |e, _, _| unsafe { hipMemset2D(p(e.dev2), 64, 1, 64, 4) }),
        case!("hipMemset2D_spt", Capturing, |e, _, _| unsafe { hipMemset2D_spt(p(e.dev2), 64, 1, 64, 4) }),
        case!("hipMemsetD2D8", Capturing, |e, _, _| unsafe { hipMemsetD2D8(p(e.dev2), 64, 1, 64, 4) }),
        case!("hipMemsetD2D16", Capturing, |e, _, _| unsafe { hipMemsetD2D16(p(e.dev2), 64, 1, 32, 4) }),
        case!("hipMemsetD2D32", Capturing, |e, _, _| unsafe { hipMemsetD2D32(p(e.dev2), 64, 1, 16, 4) }),
        case!("hipMemset3D", Capturing, |e, _, _| unsafe {
            hipMemset3D(pitched(e.dev2), 1, h::hipExtent { width: 64, height: 4, depth: 1 })
        }),
        case!("hipMemset3D_spt", Capturing, |e, _, _| unsafe {
            hipMemset3D_spt(pitched(e.dev2), 1, h::hipExtent { width: 64, height: 4, depth: 1 })
        }),
        // StreamCaptureOngoing of a stream not capturing, checkEventCaptureRestrictions of an event not captured.
        case!("hipStreamSynchronize(other)", Ongoing, |e, _, _| unsafe {
            hipStreamSynchronize(e.other as h::hipStream_t)
        }),
        case!("hipStreamSynchronize_spt(other)", Ongoing, |e, _, _| unsafe {
            hipStreamSynchronize_spt(e.other as h::hipStream_t)
        }),
        case!("hipStreamQuery(other)", Ongoing, |e, _, _| unsafe { hipStreamQuery(e.other as h::hipStream_t) }),
        case!("hipStreamQuery_spt(other)", Ongoing, |e, _, _| unsafe { hipStreamQuery_spt(e.other as h::hipStream_t) }),
        case!("hipMemcpyWithStream(other)", Ongoing, |e, _, _| unsafe {
            hipMemcpyWithStream(p(e.dev2), p(e.dev), N, h::hipMemcpyDeviceToDevice, e.other as h::hipStream_t)
        }),
        case!("hipStreamSetAttribute(other)", Ongoing, |e, _, _| unsafe {
            let v = h::hipLaunchAttributeValue { priority: 0 };
            hipStreamSetAttribute(e.other as h::hipStream_t, h::hipLaunchAttributePriority, &v)
        }),
        case!("hipEventSynchronize", Ongoing, |e, _, _| unsafe { hipEventSynchronize(e.event as h::hipEvent_t) }),
        case!("hipEventQuery", Ongoing, |e, _, _| unsafe { hipEventQuery(e.event as h::hipEvent_t) }),
        // The same on the capturing stream.
        case!("hipStreamSynchronize(capturing)", OnCapturing, |_, _, a| unsafe {
            hipStreamSynchronize(a as h::hipStream_t)
        }),
        case!("hipStreamQuery(capturing)", OnCapturing, |_, _, a| unsafe { hipStreamQuery(a as h::hipStream_t) }),
        case!("hipMemcpyWithStream(capturing)", OnCapturing, |e, _, a| unsafe {
            hipMemcpyWithStream(p(e.dev2), p(e.dev), N, h::hipMemcpyDeviceToDevice, a as h::hipStream_t)
        }),
        case!("hipStreamSetAttribute(capturing)", OnCapturing, |_, _, a| unsafe {
            let v = h::hipLaunchAttributeValue { priority: 0 };
            hipStreamSetAttribute(a as h::hipStream_t, h::hipLaunchAttributePriority, &v)
        }),
        case!("hipStreamAddCallback(capturing)", OnCapturing, |_, _, a| unsafe {
            hipStreamAddCallback(a as h::hipStream_t, Some(callback), null_mut(), 0)
        }),
        // The null stream.
        case!("hipStreamAddCallback(null)", NullCallback, |_, _, _| unsafe {
            hipStreamAddCallback(null_mut(), Some(callback), null_mut(), 0)
        }),
        case!("hipStreamSynchronize(null)", None, |_, _, _| unsafe { hipStreamSynchronize(null_mut()) }),
        case!("hipStreamQuery(null)", None, |_, _, _| unsafe { hipStreamQuery(null_mut()) }),
        case!("hipMemcpyWithStream(null)", None, |e, _, _| unsafe {
            hipMemcpyWithStream(p(e.dev2), p(e.dev), N, h::hipMemcpyDeviceToDevice, null_mut())
        }),
    ]
}

/// A capture in the scenario: its mode, whether the worker began it, whether its stream is a blocking one.
#[derive(Clone, Copy, Debug)]
struct Cap {
    mode: u32,
    worker: bool,
    blocking: bool,
}

/// Captures (the first on stream A, the second on stream B), and the caller: the worker or the test's thread, in
/// a capture mode.
#[derive(Clone, Debug)]
struct Scenario {
    caps: Vec<Cap>,
    worker_calls: bool,
    mode: u32,
}

fn scenarios() -> Vec<Scenario> {
    let mut all = Vec::new();
    for a in [G, TL, R] {
        for mode in [G, TL, R] {
            for worker_calls in [false, true] {
                let caps = vec![Cap { mode: a, worker: false, blocking: false }];
                all.push(Scenario { caps, worker_calls, mode });
            }
            // A global capture of the worker besides.
            let caps =
                vec![Cap { mode: a, worker: false, blocking: false }, Cap { mode: G, worker: true, blocking: false }];
            all.push(Scenario { caps, worker_calls: false, mode });
            // A thread-local one of the worker, the worker calling.
            let caps =
                vec![Cap { mode: a, worker: false, blocking: false }, Cap { mode: TL, worker: true, blocking: false }];
            all.push(Scenario { caps, worker_calls: true, mode });
        }
        for mode in [G, R] {
            let caps = vec![Cap { mode: a, worker: false, blocking: true }];
            all.push(Scenario { caps, worker_calls: false, mode });
        }
    }
    all
}

/// CLR's answer: the code (`None`: the function runs) and which captures end up invalidated.
fn clr(check: Check, sc: &Scenario) -> (Option<u32>, Vec<bool>) {
    let n = sc.caps.len();
    let mut inv = vec![false; n];
    let own: Vec<usize> = (0..n).filter(|&i| sc.caps[i].worker == sc.worker_calls && sc.caps[i].mode != R).collect();
    let global: Vec<usize> = (0..n).filter(|&i| sc.caps[i].mode == G).collect();
    let mut refuse = |set: &[usize], code: u32| {
        for &i in set {
            inv[i] = true;
        }
        Some(code)
    };
    let all: Vec<usize> = (0..n).collect();
    let supported = |refuse: &mut dyn FnMut(&[usize], u32) -> Option<u32>| match sc.mode {
        TL if !own.is_empty() => refuse(&own, UNSUPPORTED),
        G if !own.is_empty() => refuse(&own, UNSUPPORTED),
        G if !global.is_empty() => refuse(&global, UNSUPPORTED),
        _ => None,
    };
    let code = match check {
        Check::Supported => supported(&mut refuse),
        Check::SupportedThenAny => {
            supported(&mut refuse).or_else(|| (!own.is_empty() || !global.is_empty()).then_some(UNSUPPORTED))
        }
        Check::Any => (!own.is_empty() || !global.is_empty()).then_some(UNSUPPORTED),
        Check::DuringCapture => refuse(&all, UNSUPPORTED),
        Check::Capturing => refuse(&all, IMPLICIT),
        Check::Ongoing => match sc.mode {
            R => None,
            G if !global.is_empty() => refuse(&global, UNSUPPORTED),
            _ if !own.is_empty() => refuse(&own, UNSUPPORTED),
            _ => None,
        },
        Check::OnCapturing => refuse(&[0], UNSUPPORTED),
        Check::NullCallback if sc.caps.iter().any(|c| c.blocking) => refuse(&all, IMPLICIT),
        Check::NullCallback | Check::None => None,
    };
    (code, inv)
}

/// What one call did: its code, the captures' statuses after it, and what ending them returned.
#[derive(Debug, PartialEq)]
struct Outcome {
    code: u32,
    statuses: Vec<u32>,
    ends: Vec<u32>,
}

/// Runs `case` in `sc` on streams `a` and `b` (blocking `ab` in place of `a` when the scenario says so).
fn run(case: &Case, sc: &Scenario, e: &'static Env, w: &Worker, streams: [usize; 3]) -> Outcome {
    let [a, ab, b] = streams;
    let s: Vec<usize> = sc
        .caps
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if i == 1 {
                b
            } else if c.blocking {
                ab
            } else {
                a
            }
        })
        .collect();
    let mut slots = (case.prep)(e);
    for (c, &st) in sc.caps.iter().zip(&s) {
        let mode = c.mode;
        if c.worker {
            w.run(move || ok!(hipStreamBeginCapture(st as h::hipStream_t, mode)));
        } else {
            ok!(hipStreamBeginCapture(st as h::hipStream_t, mode));
        }
    }
    let (call, mode, a0) = (case.call, sc.mode, s[0]);
    let code = if sc.worker_calls {
        let (code, out) = w.run(move || {
            let old = set_mode(mode);
            let code = call(e, &mut slots, a0);
            set_mode(old);
            (code, slots)
        });
        slots = out;
        code
    } else {
        let old = set_mode(mode);
        let code = call(e, &mut slots, a0);
        set_mode(old);
        code
    };
    let statuses = s.iter().map(|&st| status(st)).collect();
    let mut ends = Vec::new();
    for (c, &st) in sc.caps.iter().zip(&s) {
        ends.push(if c.worker { w.run(move || end(st)) } else { end(st) });
    }
    // Work a call left on the streams ends before its resources go.
    ok!(hipStreamSynchronize(e.other as h::hipStream_t));
    ok!(hipDeviceSynchronize());
    (case.clean)(e, slots, code);
    Outcome { code, statuses, ends }
}

fn expected(case: &Case, sc: &Scenario) -> Outcome {
    let (code, inv) = clr(case.check, sc);
    Outcome {
        code: code.unwrap_or(case.pass),
        statuses: inv
            .iter()
            .map(|&i| if i { h::hipStreamCaptureStatusInvalidated } else { h::hipStreamCaptureStatusActive })
            .collect(),
        ends: inv.iter().map(|&i| if i { INVALIDATED } else { h::hipSuccess }).collect(),
    }
}

fn mode_name(m: u32) -> &'static str {
    ["global", "thread-local", "relaxed"][m as usize]
}

fn describe(sc: &Scenario) -> String {
    let caps: Vec<String> = sc
        .caps
        .iter()
        .map(|c| {
            format!(
                "{} {}{}",
                if c.worker { "worker" } else { "test" },
                mode_name(c.mode),
                if c.blocking { " blocking" } else { "" }
            )
        })
        .collect();
    format!(
        "captures [{}], {} calls in {} mode",
        caps.join(", "),
        if sc.worker_calls { "worker" } else { "test" },
        mode_name(sc.mode)
    )
}

/// Every function in every scenario answers as CLR's: the same code, the same captures invalidated, and ending
/// each capture returning `hipErrorStreamCaptureInvalidated` exactly for those.
#[test]
fn every_capture_check_as_clr() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(have_device());
    let e: &'static Env = Box::leak(Box::new(env()));
    let w = Worker::new();
    let mut streams = [0usize; 3];
    for (i, s) in streams.iter_mut().enumerate() {
        let mut st = null_mut();
        ok!(hipStreamCreateWithFlags(&mut st, if i == 1 { h::hipStreamDefault } else { h::hipStreamNonBlocking }));
        *s = st as usize;
    }
    let mut wrong = Vec::new();
    for case in cases() {
        let mut n = 0;
        for sc in scenarios() {
            // CUDA refuses its legacy stream while a blocking stream captures (and invalidates the capture), where
            // CLR synchronizes, queries or copies on its null stream: a difference zlocm does not remove.
            if case.check == Check::None && sc.caps.iter().any(|c| c.blocking) {
                continue;
            }
            let want = expected(&case, &sc);
            let got = run(&case, &sc, e, &w, streams);
            if got != want {
                // The first difference of each function, and how many scenarios differ.
                if n == 0 {
                    wrong.push(format!("{}: {}: CLR {:?}, zlocm {:?}", case.name, describe(&sc), want, got));
                }
                n += 1;
            }
        }
        if n > 1 {
            wrong.push(format!("{}: {} scenarios in all", case.name, n));
        }
    }
    assert!(wrong.is_empty(), "{} differences:\n{}", wrong.len(), wrong.join("\n"));
}

/// A capture with nothing of its own: stream and the capture begun on it in `mode`.
fn begin(mode: u32) -> usize {
    let mut s = null_mut();
    ok!(hipStreamCreateWithFlags(&mut s, h::hipStreamNonBlocking));
    ok!(hipStreamBeginCapture(s, mode));
    s as usize
}

fn destroy(s: usize) {
    ok!(hipStreamDestroy(s as h::hipStream_t));
}

/// As CLR's `hipStreamBeginCaptureToGraph`: edge data is `hipErrorNotSupported` before any other argument is looked
/// at, then a null graph and dependencies without a count (or a count without them) `hipErrorInvalidValue`.
#[test]
fn capture_to_graph_checks_as_clr() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(have_device());
    let mut graph = null_mut();
    ok!(hipGraphCreate(&mut graph, 0));
    let mut node = null_mut();
    ok!(hipGraphAddEmptyNode(&mut node, graph, null(), 0));
    let edge = h::hipGraphEdgeData::default();
    let mut s = null_mut();
    ok!(hipStreamCreateWithFlags(&mut s, h::hipStreamNonBlocking));
    let c = |s, g, n: *const h::hipGraphNode_t, d: *const h::hipGraphEdgeData, k| unsafe {
        hipStreamBeginCaptureToGraph(s, g, n, d, k, G)
    };
    assert_eq!(c(null_mut(), null_mut(), null(), &edge, 0), h::hipErrorNotSupported);
    assert_eq!(c(s, graph, &node, &edge, 1), h::hipErrorNotSupported);
    assert_eq!(c(s, null_mut(), null(), null(), 0), h::hipErrorInvalidValue);
    assert_eq!(c(s, graph, null(), null(), 1), h::hipErrorInvalidValue);
    assert_eq!(c(s, graph, &node, null(), 0), h::hipErrorInvalidValue);
    assert_eq!(c(null_mut(), graph, null(), null(), 0), UNSUPPORTED);
    // Captured into the graph after its node.
    let mut d = null_mut();
    ok!(hipMalloc(&mut d, N));
    ok!(hipStreamBeginCaptureToGraph(s, graph, &node, null(), 1, G));
    ok!(hipMemsetAsync(d, 0, N, s));
    let mut out = null_mut();
    ok!(hipStreamEndCapture(s, &mut out));
    assert_eq!(out, graph);
    let mut count = 0;
    ok!(hipGraphGetNodes(graph, null_mut(), &mut count));
    assert_eq!(count, 2);
    ok!(hipGraphDestroy(graph));
    // Recorded: a global capture refuses an allocation.
    ok!(hipGraphCreate(&mut graph, 0));
    ok!(hipStreamBeginCaptureToGraph(s, graph, null(), null(), 0, G));
    let mut q = null_mut();
    assert_eq!(unsafe { hipMalloc(&mut q, 16) }, UNSUPPORTED);
    // Ending the invalidated capture releases its graph, as CLR's (`ReleaseCaptureGraph`).
    assert_eq!(end(s as usize), INVALIDATED);
    ok!(hipFree(d));
    ok!(hipStreamDestroy(s));
}

/// As CLR's `hipMallocManaged`: the mode-dependent check first (a global capture of the thread invalidated and
/// refused even for a size of 0), then a null output, a size of 0 or flags other than exactly `hipMemAttachGlobal`
/// or `hipMemAttachHost` invalid, then any capture of the thread or a global one refused without invalidating it.
#[test]
fn managed_allocation_checks_as_clr() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(have_device());
    let mut p = null_mut();
    for (size, flags) in [(0, h::hipMemAttachGlobal), (N, 0), (N, 3), (N, 4), (N, h::hipMemAttachGlobal | 2)] {
        assert_eq!(unsafe { hipMallocManaged(&mut p, size, flags) }, h::hipErrorInvalidValue, "{size} {flags}");
    }
    assert_eq!(unsafe { hipMallocManaged(null_mut(), N, h::hipMemAttachGlobal) }, h::hipErrorInvalidValue);
    for flags in [h::hipMemAttachGlobal, h::hipMemAttachHost] {
        ok!(hipMallocManaged(&mut p, N, flags));
        ok!(hipFree(p));
    }
    // Global mode: invalidated before the arguments are looked at.
    let s = begin(G);
    assert_eq!(unsafe { hipMallocManaged(&mut p, 0, 0) }, UNSUPPORTED);
    assert_eq!(status(s), h::hipStreamCaptureStatusInvalidated);
    assert_eq!(end(s), INVALIDATED);
    // Relaxed mode: the arguments, then the capture refuses, and lasts.
    ok!(hipStreamBeginCapture(s as h::hipStream_t, G));
    let old = set_mode(R);
    assert_eq!(unsafe { hipMallocManaged(&mut p, 0, h::hipMemAttachGlobal) }, h::hipErrorInvalidValue);
    assert_eq!(unsafe { hipMallocManaged(&mut p, N, 0) }, h::hipErrorInvalidValue);
    assert_eq!(unsafe { hipMallocManaged(&mut p, N, h::hipMemAttachGlobal) }, UNSUPPORTED);
    assert_eq!(unsafe { hipMemAdvise(null(), 4096, h::hipMemAdviseSetReadMostly, 0) }, h::hipErrorInvalidValue);
    set_mode(old);
    assert_eq!(status(s), h::hipStreamCaptureStatusActive);
    assert_eq!(end(s), h::hipSuccess);
    destroy(s);
}

/// An invalidated capture refuses work on its stream (`hipErrorStreamCaptureInvalidated`, as CLR's
/// `STREAM_CAPTURE`) and reports itself invalidated until it ends.
#[test]
fn an_invalidated_capture_refuses_work() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(have_device());
    let mut d = null_mut();
    ok!(hipMalloc(&mut d, N));
    let s = begin(TL);
    assert_eq!(unsafe { hipMemset(d, 0, N) }, IMPLICIT);
    assert_eq!(unsafe { hipMemsetAsync(d, 0, N, s as h::hipStream_t) }, INVALIDATED);
    let (mut st, mut id) = (0, 0);
    ok!(hipStreamGetCaptureInfo(s as h::hipStream_t, &mut st, &mut id));
    assert_eq!(st, h::hipStreamCaptureStatusInvalidated);
    assert_eq!(end(s), INVALIDATED);
    // Ended, nothing refuses.
    ok!(hipMemset(d, 0, N));
    ok!(hipFree(d));
    destroy(s);
}

/// As CLR's `checkEventCaptureRestrictions`: an event recorded in a capture that lasts is `hipErrorCapturedEvent`
/// to a query or synchronization, in any mode, and invalidates the capture.
#[test]
fn a_captured_event_is_refused() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(have_device());
    let mut e = null_mut();
    ok!(hipEventCreate(&mut e));
    for (mode, sync) in [(R, false), (R, true), (G, false)] {
        let s = begin(mode);
        ok!(hipEventRecord(e, s as h::hipStream_t));
        let old = set_mode(R);
        let r = unsafe { if sync { hipEventSynchronize(e) } else { hipEventQuery(e) } };
        set_mode(old);
        assert_eq!(r, h::hipErrorCapturedEvent);
        assert_eq!(status(s), h::hipStreamCaptureStatusInvalidated);
        assert_eq!(end(s), INVALIDATED);
        destroy(s);
    }
    assert_eq!(unsafe { hipEventQuery(null_mut()) }, h::hipErrorInvalidHandle);
    assert_eq!(unsafe { hipEventSynchronize(null_mut()) }, h::hipErrorInvalidHandle);
    ok!(hipEventDestroy(e));
}

/// As CLR's: during a capture the argument checks before the capture check still come first (a null module, array
/// descriptor or array output), and `hipLibraryUnload` is not refused.
#[test]
fn argument_checks_before_the_capture_check() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(have_device());
    let s = begin(G);
    let desc = channel_u8();
    let mut a = null_mut();
    assert_eq!(unsafe { hipModuleUnload(null_mut()) }, h::hipErrorInvalidResourceHandle);
    assert_eq!(unsafe { hipArrayCreate(&mut a, null()) }, h::hipErrorInvalidValue);
    assert_eq!(unsafe { hipMallocArray(null_mut(), &desc, 64, 64, 0) }, h::hipErrorInvalidValue);
    assert_eq!(unsafe { hipMallocArray(&mut a, null(), 64, 64, 0) }, h::hipErrorInvalidValue);
    let extent = h::hipExtent { width: 64, height: 64, depth: 1 };
    assert_eq!(unsafe { hipMalloc3DArray(null_mut(), &desc, extent, 0) }, h::hipErrorInvalidValue);
    let mut m = null_mut();
    assert_eq!(unsafe { hipMallocMipmappedArray(&mut m, null(), extent, 1, 0) }, h::hipErrorInvalidValue);
    assert_eq!(
        unsafe { hipStreamAddCallback(s as h::hipStream_t, Some(callback), null_mut(), 1) },
        h::hipErrorInvalidValue
    );
    assert_eq!(status(s), h::hipStreamCaptureStatusActive);
    // hipArray3DCreate checks the capture first.
    assert_eq!(unsafe { hipArray3DCreate(&mut a, null()) }, UNSUPPORTED);
    assert_eq!(end(s), INVALIDATED);
    destroy(s);

    let mut library = null_mut();
    let path = std::env::temp_dir().join(format!("zlocm-capture-{}.co", std::process::id()));
    std::fs::write(&path, basic()).unwrap();
    let c = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
    ok!(hipLibraryLoadFromFile(&mut library, c.as_ptr(), null_mut(), null_mut(), 0, null_mut(), null_mut(), 0));
    let s = begin(G);
    ok!(hipLibraryUnload(library));
    assert_eq!(status(s), h::hipStreamCaptureStatusActive);
    assert_eq!(end(s), h::hipSuccess);
    destroy(s);
    let _ = std::fs::remove_file(path);
}

/// As CLR's: a capture begun again on its stream is `hipErrorIllegalState` and goes on.
#[test]
fn beginning_twice_is_illegal() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(have_device());
    let s = begin(G);
    assert_eq!(unsafe { hipStreamBeginCapture(s as h::hipStream_t, G) }, h::hipErrorIllegalState);
    assert_eq!(status(s), h::hipStreamCaptureStatusActive);
    assert_eq!(end(s), h::hipSuccess);
    destroy(s);
}
