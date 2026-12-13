//! CUDA 13.1 CUPTI activity records. Keep the parser tied to the SDK whose layouts it uses.

use libloading::Library;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::null_mut;
use std::sync::OnceLock;

pub(super) const RECORD_TOKEN: u64 = 0x5a4c_0000_0000_0000;
const EXTERNAL_KIND: u32 = 5; // CUPTI_EXTERNAL_CORRELATION_KIND_CUSTOM2
const API_VERSION: u32 = 130101;
const BUFFER_SIZE: usize = 512 * 1024;
// SAFETY: the buffer size is a multiple of eight and smaller than isize::MAX.
const BUFFER_LAYOUT: std::alloc::Layout = unsafe { std::alloc::Layout::from_size_align_unchecked(BUFFER_SIZE, 8) };
const ACTIVITIES: [u32; 7] = [4, 39, 10, 1, 2, 22, 36];

type Request = unsafe extern "C" fn(*mut *mut u8, *mut usize, *mut usize);
type Complete = unsafe extern "C" fn(*mut c_void, u32, *mut u8, usize, usize);

macro_rules! table {
    ($($name:ident: fn($($arg:ty),*) -> u32;)*) => {
        #[allow(non_snake_case)]
        struct Cupti {
            $($name: unsafe extern "C" fn($($arg),*) -> u32,)*
            _lib: Library,
        }

        impl Cupti {
            fn load() -> Option<Self> {
                let lib = zlocm_entry::open_nvidia("libcupti.so.13").ok()?;
                // SAFETY: these are CUDA 13.1's CUPTI entry points. Keep the library loaded.
                unsafe {
                    Some(Self {
                        $($name: *lib.get(concat!(stringify!($name), "\0").as_bytes()).ok()?,)*
                        _lib: lib,
                    })
                }
            }
        }
    };
}

table! {
        cuptiGetVersion: fn(*mut u32) -> u32;
        cuptiGetTimestamp: fn(*mut u64) -> u32;
        cuptiActivityRegisterCallbacks: fn(Request, Complete) -> u32;
        cuptiActivityEnable: fn(u32) -> u32;
        cuptiActivityDisable: fn(u32) -> u32;
        cuptiActivityEnableCudaEventDeviceTimestamps: fn(u8) -> u32;
        cuptiActivityFlushAll: fn(u32) -> u32;
        cuptiActivityGetNextRecord: fn(*mut u8, usize, *mut *mut u8) -> u32;
        cuptiActivityGetNumDroppedRecords: fn(*mut c_void, u32, *mut usize) -> u32;
        cuptiActivityPushExternalCorrelationId: fn(u32, u64) -> u32;
        cuptiActivityPopExternalCorrelationId: fn(u32, *mut u64) -> u32;
        cuptiGetGraphNodeId: fn(zlocm_cuda::CUgraphNode, *mut u64) -> u32;
        cuptiGetGraphExecId: fn(zlocm_cuda::CUgraphExec, *mut u32) -> u32;
}

static LIBRARY: OnceLock<Option<Cupti>> = OnceLock::new();
static REGISTERED: OnceLock<bool> = OnceLock::new();

fn library() -> Option<&'static Cupti> {
    LIBRARY.get_or_init(Cupti::load).as_ref()
}

pub(super) fn start() -> bool {
    let Some(c) = library() else { return false };
    if !*REGISTERED.get_or_init(|| {
        let mut version = 0;
        // SAFETY: CUPTI writes the version and keeps callbacks for the process.
        unsafe {
            (c.cuptiGetVersion)(&mut version) == 0
                && version == API_VERSION
                && crate::imp::graph_resources::keep_library_loaded().is_ok()
                && (c.cuptiActivityRegisterCallbacks)(request, complete) == 0
        }
    }) {
        return false;
    }
    // SAFETY: values from CUDA 13.1's cupti_activity.h.
    unsafe { (c.cuptiActivityEnableCudaEventDeviceTimestamps)(1) };
    for (i, activity) in ACTIVITIES.into_iter().enumerate() {
        // SAFETY: valid activity kind.
        if unsafe { (c.cuptiActivityEnable)(activity) } != 0 {
            for &kind in &ACTIVITIES[..i] {
                // SAFETY: registered above.
                unsafe { (c.cuptiActivityDisable)(kind) };
            }
            return false;
        }
    }
    true
}

pub(super) fn flush() -> bool {
    // SAFETY: no force flag. Driver synchronization precedes this call.
    library().is_some_and(|c| unsafe { (c.cuptiActivityFlushAll)(0) } == 0)
}

pub(super) fn stop() {
    if let Some(c) = library() {
        for kind in ACTIVITIES {
            // SAFETY: valid activity kind.
            unsafe { (c.cuptiActivityDisable)(kind) };
        }
    }
}

pub(super) fn clock_offset() -> Option<i128> {
    let c = library()?;
    let mut device_clock = 0;
    let before = super::profiler_ext::now();
    // SAFETY: CUPTI writes one timestamp in the same time domain as its activities.
    let result = unsafe { (c.cuptiGetTimestamp)(&mut device_clock) };
    let after = super::profiler_ext::now();
    (result == 0).then(|| (i128::from(before) + i128::from(after)) / 2 - i128::from(device_clock))
}

pub(super) struct Correlation;

impl Correlation {
    pub(super) fn push(token: u64) -> Option<Self> {
        let c = library()?;
        // SAFETY: records this thread's external region.
        (unsafe { (c.cuptiActivityPushExternalCorrelationId)(EXTERNAL_KIND, token) } == 0).then_some(Self)
    }
}

impl Drop for Correlation {
    fn drop(&mut self) {
        if let Some(c) = library() {
            // SAFETY: matches the scope on this thread.
            unsafe { (c.cuptiActivityPopExternalCorrelationId)(EXTERNAL_KIND, null_mut()) };
        }
    }
}

pub(super) fn graph_node(node: zlocm_cuda::CUgraphNode) -> Option<u64> {
    let c = library()?;
    let mut id = 0;
    // SAFETY: the caller obtained the node from a graph.
    (unsafe { (c.cuptiGetGraphNodeId)(node, &mut id) } == 0).then_some(id)
}

/// Executables retain the local IDs of their top-level nodes under a distinct graph ID.
pub(super) fn executable_node(exec: zlocm_cuda::CUgraphExec, source_node: u64) -> Option<u64> {
    let c = library()?;
    let mut graph = 0;
    // SAFETY: the executable is owned by the caller.
    (unsafe { (c.cuptiGetGraphExecId)(exec, &mut graph) } == 0)
        .then(|| (u64::from(graph) << 32) | (source_node & u64::from(u32::MAX)))
}

unsafe extern "C" fn request(address: *mut *mut u8, size: *mut usize, limit: *mut usize) {
    // SAFETY: CUPTI supplies its output pointers. The matching completion hands this allocation back.
    unsafe {
        let buffer = std::alloc::alloc(BUFFER_LAYOUT);
        address.write(buffer);
        size.write(if buffer.is_null() { 0 } else { BUFFER_SIZE });
        limit.write(0);
    }
}

unsafe extern "C" fn complete(context: *mut c_void, stream: u32, address: *mut u8, _: usize, valid: usize) {
    if address.is_null() {
        return;
    }
    let report = std::panic::catch_unwind(|| {
        let Some(c) = library() else { return };
        let mut next = null_mut();
        let mut records = Vec::new();
        // SAFETY: CUPTI supplied a valid buffer populated with whole activity records.
        while valid != 0 && unsafe { (c.cuptiActivityGetNextRecord)(address, valid, &mut next) } == 0 {
            let base = next.addr().saturating_sub(address.addr());
            if base < valid {
                // SAFETY: next points into the CUPTI buffer, and parse bounds checks its loads.
                if let Some(record) = unsafe { parse(std::slice::from_raw_parts(next, valid - base)) } {
                    records.push(record);
                }
            }
        }
        let mut dropped = 0;
        // SAFETY: context/stream are passed by CUPTI to this callback.
        unsafe { (c.cuptiActivityGetNumDroppedRecords)(context, stream, &mut dropped) };
        super::profiler_ext::accept(records, dropped);
    });
    if report.is_err() {
        super::profiler_ext::accept(Vec::new(), 1);
    }
    // SAFETY: the allocation was handed to CUPTI by request above.
    unsafe { std::alloc::dealloc(address, BUFFER_LAYOUT) };
}

pub(super) enum Record {
    Correlation(u32, u64),
    Activity(Activity),
}

#[derive(Default)]
pub(super) struct Activity {
    pub correlation: u32,
    pub op: u8,
    pub direction: u8,
    pub start: u64,
    pub end: u64,
    pub device: u32,
    pub stream: u32,
    pub bytes: u64,
    pub dims: [u32; 6],
    pub name: Option<std::ffi::CString>,
    pub node: u64,
}

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_ne_bytes(data[offset..offset + 4].try_into().unwrap())
}

fn u64_at(data: &[u8], offset: usize) -> u64 {
    u64::from_ne_bytes(data[offset..offset + 8].try_into().unwrap())
}

unsafe fn parse(data: &[u8]) -> Option<Record> {
    if data.len() < 4 {
        return None;
    }
    let activity = match u32_at(data, 0) {
        39 if data.len() >= 24 && u32_at(data, 4) == EXTERNAL_KIND => {
            let token = u64_at(data, 8);
            return ((token & 0xffff_0000_0000_0000) == RECORD_TOKEN)
                .then(|| Record::Correlation(u32_at(data, 16), token));
        }
        10 if data.len() >= 224 => {
            let name = u64_at(data, 104) as *const c_char;
            // SAFETY: CUPTI supplies a NUL-terminated name valid during the buffer callback.
            let name = (!name.is_null()).then(|| unsafe { CStr::from_ptr(name) }.to_owned());
            Activity {
                correlation: u32_at(data, 92),
                start: u64_at(data, 16),
                end: u64_at(data, 24),
                device: u32_at(data, 40),
                stream: u32_at(data, 48),
                dims: std::array::from_fn(|i| u32_at(data, 52 + i * 4)),
                node: u64_at(data, 144),
                name,
                ..Default::default()
            }
        }
        1 | 2 if data.len() >= 88 => Activity {
            correlation: u32_at(data, 44),
            op: 1,
            direction: if u32_at(data, 0) == 2 { 12 } else { cuda_copy_kind(data[4]) },
            bytes: u64_at(data, 8),
            start: u64_at(data, 16),
            end: u64_at(data, 24),
            device: u32_at(data, 32),
            stream: u32_at(data, 40),
            node: u64_at(data, 64),
            ..Default::default()
        },
        22 if data.len() >= 96 => Activity {
            correlation: u32_at(data, 60),
            op: 1,
            direction: 7,
            bytes: u64_at(data, 8),
            start: u64_at(data, 16),
            end: u64_at(data, 24),
            device: u32_at(data, 32),
            stream: u32_at(data, 40),
            node: u64_at(data, 72),
            ..Default::default()
        },
        36 if data.len() >= 56 => {
            let timestamp = u64_at(data, 40);
            Activity {
                correlation: u32_at(data, 4),
                op: 2,
                start: timestamp,
                end: timestamp,
                device: u32_at(data, 24),
                stream: u32_at(data, 12),
                ..Default::default()
            }
        }
        _ => return None,
    };
    Some(Record::Activity(activity))
}

fn cuda_copy_kind(kind: u8) -> u8 {
    match kind {
        1 => 1,      // host to device
        2 => 4,      // device to host
        3 => 3,      // host to array
        4 => 6,      // array to host
        5 => 9,      // array to array
        6 => 11,     // array to device
        7 => 10,     // device to array
        8 | 10 => 7, // device to device or peer
        _ => 0,
    }
}
