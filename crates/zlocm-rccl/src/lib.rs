//! Drop-in `librccl.so.1` over NVIDIA's NCCL. RCCL is NCCL's API for HIP: the same functions, values and
//! structures (RCCL 2.27's `ncclConfig_t` is NCCL 2.27's, which later NCCLs take by its `size` and `version`), with
//! `hipStream_t` for `cudaStream_t`. Under zlocm a HIP stream is a CUDA stream, device pointers are CUDA's and a
//! HIP device is the CUDA device of the same number, in its primary context, so most functions are NCCL's, called
//! with the same arguments (`forward!`). Those NCCL lacks, or has only in late versions, are made of NCCL's
//! (all-to-all, gather and scatter of grouped sends and receives, all-reduce with bias as NCCL's all-reduce and a
//! kernel adding the bias, `bias`); RCCL's own that RCCL 2.27 no longer runs (MSCCL's entry points, the tuning
//! query `rcclGetAlgoInfo`) do what its release build does.
//!
//! NCCL is loaded on first use: from `ZLOCM_NCCL`, else from the NVIDIA wheel beside the Python package this
//! library was loaded from (`site-packages/nvidia/nccl/lib`, for torch's `torch/lib/librccl.so`: `pip install
//! nvidia-nccl-cu13`), else `libnccl.so.2` from the loader's path. Each function NCCL lacks is reported once
//! (`ZLOCM_LOG`, as in libamdhip64) and returns `ncclInvalidUsage`.
#![allow(non_snake_case, non_camel_case_types, clippy::missing_safety_doc)]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::{Mutex, OnceLock};

pub mod arch;
pub mod bias;
mod device_stubs;
pub mod fp8;

pub type ncclResult_t = c_int;
pub type ncclComm_t = *mut c_void;
/// `hipStream_t`, which is a `cudaStream_t` under zlocm.
pub type Stream = *mut c_void;

/// `ncclUniqueId`, which the communicator constructors take by value.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UniqueId {
    pub internal: [c_char; 128],
}

/// The native multicast address handle passed by value to `ncclGetMultimemDevicePointer`.
#[repr(C)]
pub struct MultimemHandle {
    base: *mut c_void,
}

/// `ncclResult_t` values. RCCL's end at `IN_PROGRESS` (`src/nccl.h.in` of RCCL 2.27.7).
pub mod result {
    pub const SUCCESS: i32 = 0;
    pub const UNHANDLED_CUDA_ERROR: i32 = 1;
    pub const SYSTEM_ERROR: i32 = 2;
    pub const INTERNAL_ERROR: i32 = 3;
    pub const INVALID_ARGUMENT: i32 = 4;
    pub const INVALID_USAGE: i32 = 5;
    pub const REMOTE_ERROR: i32 = 6;
    pub const IN_PROGRESS: i32 = 7;
    /// NCCL's `ncclTimeout` (NCCL 2.28 and later), which RCCL does not have.
    pub const NCCL_TIMEOUT: i32 = 8;
}

/// The version RCCL 2.27.7 reports (`NCCL_VERSION_CODE`, `makefiles/version.mk`): 2.27.7.
pub const RCCL_VERSION_CODE: c_int = 22707;

/// RCCL's result for NCCL's `r`. NCCL's `ncclTimeout` is a connection to a peer that gave up, which RCCL reports as
/// `ncclRemoteError` (`ncclSocketConnect` after its retries, `src/misc/socket.cc:585`); anything else past RCCL's
/// codes is an internal error.
pub fn from_nccl(r: ncclResult_t) -> ncclResult_t {
    match r {
        result::SUCCESS..=result::IN_PROGRESS => r,
        result::NCCL_TIMEOUT => result::REMOTE_ERROR,
        _ => result::INTERNAL_ERROR,
    }
}

/// Bytes of an element of `ncclDataType_t` `t` (int8, uint8, int32, uint32, int64, uint64, float16, float32,
/// float64, bfloat16, float8 e4m3, float8 e5m2), None for other values.
pub fn element_bytes(t: c_int) -> Option<usize> {
    match t {
        0 | 1 | 10 | 11 => Some(1),
        6 | 9 => Some(2),
        2 | 3 | 7 => Some(4),
        4 | 5 | 8 => Some(8),
        _ => None,
    }
}

/// librccl, the library whose return values its `zlocm_entry::Ret` gives.
struct Rccl;

impl zlocm_entry::Ret<Rccl> for ncclResult_t {
    fn unimplemented() -> Self {
        result::INVALID_USAGE
    }
    fn panicked() -> Self {
        result::INTERNAL_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != result::SUCCESS).then_some(i64::from(*self))
    }
}

/// Runs an entry point, panics turned into `ncclInternalError` instead of unwinding into C.
fn call(name: &str, f: impl FnOnce() -> ncclResult_t) -> ncclResult_t {
    zlocm_entry::call::<Rccl, _>(name, f)
}

fn use_rocm() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("ZLOCM_RCCL_BACKEND").is_ok_and(|backend| backend == "rocm"))
}

fn rocm_symbol(slot: &OnceLock<Option<usize>>, name: &[u8]) -> Option<usize> {
    *slot.get_or_init(|| {
        let original = device_stubs::original().map_err(str::to_owned).and_then(|library| {
            // SAFETY: call sites name functions from the ROCm RCCL ABI.
            unsafe { library.get::<unsafe extern "C" fn()>(name) }.map(|f| *f as usize).map_err(|e| e.to_string())
        });
        original.inspect_err(|error| zlocm_entry::warn_once(&format!("librccl: {error}"))).ok()
    })
}

fn prepare_rocm_smi() -> ncclResult_t {
    static PREPARED: Mutex<bool> = Mutex::new(false);
    let mut prepared = PREPARED.lock().unwrap();
    if *prepared {
        return result::SUCCESS;
    }
    let status = (|| {
        type Version = unsafe extern "C" fn(*mut c_int) -> ncclResult_t;
        type Init = unsafe extern "C" fn(*mut ncclComm_t, c_int, *const c_int) -> ncclResult_t;
        type Destroy = unsafe extern "C" fn(ncclComm_t) -> ncclResult_t;
        let Ok(library) = device_stubs::original() else { return result::INVALID_USAGE };
        // SAFETY: these public functions use the standard RCCL communicator ABI.
        let (Ok(version), Ok(init), Ok(destroy)) = (unsafe {
            (
                library.get::<Version>(b"ncclGetVersion\0"),
                library.get::<Init>(b"ncclCommInitAll\0"),
                library.get::<Destroy>(b"ncclCommDestroy\0"),
            )
        }) else {
            return result::INVALID_USAGE;
        };
        let mut version_code = 0;
        // SAFETY: the version query writes one integer.
        let status = unsafe { version(&mut version_code) };
        if status != result::SUCCESS || version_code != 23004 {
            return status;
        }
        // RCCL 2.30.4 can publish its AMD SMI initialization flag before filling the function table.
        // Initialize it with a single rank on a thread outside any caller's RCCL group.
        std::thread::Builder::new()
            .name("zlocm-rccl-init".into())
            .spawn(move || {
                let mut comm = std::ptr::null_mut();
                // SAFETY: one communicator output and the default device list for a single rank.
                let status = unsafe { init(&mut comm, 1, std::ptr::null()) };
                if status != result::SUCCESS {
                    return status;
                }
                // SAFETY: init returned a live communicator owned by this thread.
                unsafe { destroy(comm) }
            })
            .map_or(result::SYSTEM_ERROR, |thread| thread.join().unwrap_or(result::INTERNAL_ERROR))
    })();
    *prepared = status == result::SUCCESS;
    status
}

macro_rules! rocm_call {
    (init $name:ident($($arg:expr),* $(,)?)) => {
        if use_rocm() {
            let status = prepare_rocm_smi();
            if status != result::SUCCESS {
                return status;
            }
        }
        rocm_call!($name($($arg),*));
    };
    ($name:ident($($arg:expr),* $(,)?)) => {
        rocm_call!(@symbol concat!(stringify!($name), "\0").as_bytes(), $($arg),*)
    };
    (@symbol $name:expr, $($arg:expr),*) => {
        if use_rocm() {
            static FUNCTION: OnceLock<Option<usize>> = OnceLock::new();
            let Some(pointer) = rocm_symbol(&FUNCTION, $name) else {
                return result::INVALID_USAGE;
            };
            // SAFETY: the corresponding RCCL declaration gives the argument and result types.
            let f: unsafe extern "C" fn($(rocm_call!(@type $arg)),*) -> ncclResult_t =
                unsafe { std::mem::transmute(pointer) };
            return unsafe { f($($arg),*) };
        }
    };
    (@type $arg:expr) => { _ };
}

/// NCCL, loaded once; `Err` says why it could not be.
fn nccl() -> Result<&'static libloading::Library, &'static str> {
    static NCCL: OnceLock<Result<libloading::Library, String>> = OnceLock::new();
    NCCL.get_or_init(open).as_ref().map_err(String::as_str)
}

/// RCCL's own settings (`RCCL_PARAM`, `src/include/param.h:34`: read from `RCCL_<name>`, and
/// `RCCL_LATENCY_PROFILER`, `src/misc/latency_profiler/CollTraceFunc.cc:12-24`), each choosing among RCCL's
/// algorithms, transports or diagnostics (MSCCL, MSCCL++, the pivot all-to-all, AMD NICs, ROCm SMI, its kernel
/// collective trace and latency profiler), which NCCL does not have. Those with an NCCL equivalent are `mapped`.
pub const RCCL_SETTINGS: [&str; 45] = [
    "AINIC_ROCE",
    "ALL_TO_ALL_PIVOT_ENABLE",
    "CHANNEL_TUNING_ENABLE",
    "CTS_INLINE_DATA",
    "CTS_OFFLOAD_ENABLED",
    "DIRECT_ALLGATHER_THRESHOLD",
    "DISABLE_RAIL_TREES",
    "DISABLE_REDUCE_COPY_PIPELINING",
    "ENABLE_CONTEXT_TRACKING",
    "ENABLE_INTRANET",
    "ENABLE_PROXY_TRACE",
    "ENABLE_SIGNALHANDLER",
    "FORCE_ENABLE_DMABUF",
    "FORCE_ENABLE_GDRDMA",
    "GDR_FLUSH_GPU_MEM_NO_RELAXED_ORDERING",
    "GFX9_CHEAP_FENCE_OFF",
    "IB_QPS_PER_P2P",
    "INJECT_FAULTS",
    "INTRANET_THRESHOLD",
    "KERNEL_COLL_TRACE_ENABLE",
    "KERNEL_COLL_TRACE_THREAD_ENABLE",
    "LATENCY_PROFILER",
    "MODEL_MATCHING_DISABLE",
    "MODEL_REVERSAL_DISABLE",
    "MSCCL_ENABLE",
    "MSCCL_ENABLE_SINGLE_PROCESS",
    "MSCCL_FORCE_ENABLE",
    "MSCCL_FORCE_FULLOPS",
    "MSCCLPP_ENABLE",
    "MSCCLPP_FORCE_ENABLE",
    "MSCCLPP_THRESHOLD",
    "MSCCL_WORK_FIFO_DEPTH",
    "NET_CONTIGUOUS_MEM",
    "NET_HDP_FLUSH",
    "OUTPUT_TREES",
    "P2P_BATCH_ENABLE",
    "P2P_BATCH_THRESHOLD",
    "P2P_NET_DISABLE",
    "P2P_NET_THRESHOLD",
    "PIPELINE_ALL_DATA_TYPES",
    "PIVOT_ALLTOALL_ENABLE",
    "SOCKET_LINGER",
    "SOCKET_REUSEADDR",
    "STACK_SIZE_OVERRIDE",
    "USE_ROCM_SMI_LIB",
];

/// NCCL settings whose RCCL default differs from NCCL's, with RCCL's: on ROCm RCCL does not use the cuMem
/// (virtual memory) API (`NCCL_CUMEM_ENABLE` 0, `src/misc/rocmwrap.cc:39`; NCCL's -2 detects it), so
/// `ncclMemAlloc` is a plain device allocation and windows register nothing.
pub const RCCL_DEFAULTS: [(&str, &str); 1] = [("NCCL_CUMEM_ENABLE", "0")];

/// The NCCL settings that do what RCCL's `RCCL_*` settings in `env` do, for those NCCL has:
/// - `RCCL_LL128_FORCE_ENABLE` (`src/init.cc:1475`, LL128 where RCCL would not enable it) is NCCL's protocol list
///   with LL128 named (`NCCL_PROTO`, which enables it on any platform);
/// - `RCCL_LOG_ROCTX` (`src/misc/roctx.cc:106-140`, RCCL's ranges for profilers, off by default) is NCCL's NVTX
///   ranges, which NCCL marks unless `NCCL_NVTX_DISABLE`: off unless it is set to a number other than 0.
///
/// A setting the program gave NCCL itself is kept.
pub fn mapped(env: impl Iterator<Item = (String, String)>) -> Vec<(&'static str, String)> {
    let env: std::collections::HashMap<String, String> = env.collect();
    let on = |name: &str| env.get(name).and_then(|v| v.trim().parse::<i64>().ok()).is_some_and(|v| v != 0);
    let mut out = Vec::new();
    if on("RCCL_LL128_FORCE_ENABLE") {
        out.push(("NCCL_PROTO", "LL,LL128,Simple".to_string()));
    }
    out.push(("NCCL_NVTX_DISABLE", if on("RCCL_LOG_ROCTX") { "0" } else { "1" }.to_string()));
    out.retain(|(name, _)| !env.contains_key(*name));
    out
}

/// The `RCCL_*` settings of `env` that have an effect only in RCCL.
pub fn rccl_only_settings(env: impl Iterator<Item = (String, String)>) -> Vec<String> {
    env.filter_map(|(k, _)| k.strip_prefix("RCCL_").filter(|n| RCCL_SETTINGS.contains(n)).map(|_| k.clone())).collect()
}

/// Gives NCCL RCCL's defaults where they differ and the NCCL settings of the program's `RCCL_*` ones (`mapped`),
/// unless the program set them, and reports, once, `RCCL_*` settings that change nothing under NCCL.
fn settings() {
    let defaults = RCCL_DEFAULTS.iter().map(|(n, v)| (*n, v.to_string()));
    for (name, value) in defaults.chain(mapped(std::env::vars())) {
        if std::env::var_os(name).is_none() {
            // SAFETY: done once, before NCCL is loaded and reads its environment, from the thread that loads it.
            unsafe { std::env::set_var(name, value) };
        }
    }
    let ignored = rccl_only_settings(std::env::vars());
    if !ignored.is_empty() {
        zlocm_entry::warn_once(&format!(
            "librccl: {} choose RCCL's own algorithms or transports, which NCCL does not have: no effect",
            ignored.join(", ")
        ));
    }
}

fn open() -> Result<libloading::Library, String> {
    settings();
    let named = std::env::var("ZLOCM_NCCL").ok().filter(|p| !p.is_empty());
    // The directory this library was loaded from: torch's `torch/lib`, for its `librccl.so`.
    let beside = zlocm_entry::own_path().and_then(|p| Some(p.rsplit_once('/')?.0.to_string()));
    let wheel = beside.map(|dir| format!("{dir}/../../nvidia/nccl/lib/libnccl.so.2"));
    zlocm_entry::open_first(named.into_iter().chain(wheel).chain(["libnccl.so.2".to_string()])).map_err(|e| {
        format!("NCCL not found ({e}): install it (pip install nvidia-nccl-cu13) or name libnccl.so.2 in ZLOCM_NCCL")
    })
}

/// NCCL's function `name` (NUL-terminated), resolved once into `slot`; None when NCCL or the function is missing,
/// which is reported once.
fn symbol(slot: &OnceLock<Option<usize>>, name: &CStr) -> Option<usize> {
    if use_rocm() {
        return rocm_symbol(slot, name.to_bytes_with_nul());
    }
    *slot.get_or_init(|| {
        let lib = match nccl() {
            Ok(lib) => lib,
            Err(e) => {
                zlocm_entry::warn_once(&format!("librccl: {e}"));
                return None;
            }
        };
        // SAFETY: the address is only called through the type of the function's declaration in nccl.h.
        match unsafe { lib.get::<unsafe extern "C" fn()>(name.to_bytes_with_nul()) } {
            Ok(f) => Some(*f as usize),
            Err(_) => {
                zlocm_entry::warn_once(&format!(
                    "librccl: this NCCL has no {}: a newer one does",
                    name.to_string_lossy()
                ));
                None
            }
        }
    })
}

/// Entry points that are NCCL's function of the same name, with the same arguments.
macro_rules! forward {
    ($( $name:ident ( $($arg:ident : $ty:ty),* $(,)? ) $(@ $c:ident)? $(=> $mode:ident)?; )*) => {$(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> ncclResult_t {
            static F: OnceLock<Option<usize>> = OnceLock::new();
            call(stringify!($name), || {
                rocm_call!($($mode)? $name($($arg),*));
                $( bias::note_comm($c); )?
                let Some(f) = symbol(&F, &CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()).unwrap())
                else {
                    return result::INVALID_USAGE;
                };
                // SAFETY: `f` is NCCL's function of this name, whose parameters these are (nccl.h); the arguments
                // are the caller's, as RCCL's API takes them.
                let f: unsafe extern "C" fn($($ty),*) -> ncclResult_t = unsafe { std::mem::transmute(f) };
                from_nccl(unsafe { f($($arg),*) })
            })
        }
    )*};
}

/// NCCL's function `$name`, called as `$local` by the entry point of that name here, which does more.
macro_rules! internal {
    ($( $local:ident = $name:ident ( $($arg:ident : $ty:ty),* $(,)? ); )*) => {$(
        #[allow(clippy::too_many_arguments)]
        unsafe fn $local($($arg: $ty),*) -> ncclResult_t {
            static F: OnceLock<Option<usize>> = OnceLock::new();
            let Some(f) = symbol(&F, &CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()).unwrap())
            else {
                return result::INVALID_USAGE;
            };
            // SAFETY: `f` is NCCL's function of this name, whose parameters these are (nccl.h).
            let f: unsafe extern "C" fn($($ty),*) -> ncclResult_t = unsafe { std::mem::transmute(f) };
            from_nccl(unsafe { f($($arg),*) })
        }
    )*};
}

internal! {
    nccl_all_reduce = ncclAllReduce(sendbuff: *const c_void, recvbuff: *mut c_void, count: usize, datatype: c_int,
        op: c_int, comm: ncclComm_t, stream: Stream);
    nccl_reduce = ncclReduce(sendbuff: *const c_void, recvbuff: *mut c_void, count: usize, datatype: c_int, op: c_int,
        root: c_int, comm: ncclComm_t, stream: Stream);
    nccl_reduce_scatter = ncclReduceScatter(sendbuff: *const c_void, recvbuff: *mut c_void, recvcount: usize,
        datatype: c_int, op: c_int, comm: ncclComm_t, stream: Stream);
    nccl_red_op_create = ncclRedOpCreatePreMulSum(op: *mut c_int, scalar: *mut c_void, datatype: c_int,
        residence: c_int, comm: ncclComm_t);
    nccl_red_op_destroy = ncclRedOpDestroy(op: c_int, comm: ncclComm_t);
}

forward! {
    ncclGetUniqueId(id: *mut c_void);
    ncclCommInitRank(comm: *mut ncclComm_t, nranks: c_int, id: UniqueId, rank: c_int) => init;
    ncclCommInitRankConfig(comm: *mut ncclComm_t, nranks: c_int, id: UniqueId, rank: c_int, config: *mut c_void) => init;
    ncclCommInitAll(comms: *mut ncclComm_t, ndev: c_int, devices: *const c_int) => init;
    ncclCommSplit(comm: ncclComm_t, color: c_int, key: c_int, newcomm: *mut ncclComm_t, config: *mut c_void);
    ncclCommCount(comm: ncclComm_t, count: *mut c_int);
    ncclCommCuDevice(comm: ncclComm_t, device: *mut c_int);
    ncclCommUserRank(comm: ncclComm_t, rank: *mut c_int);
    ncclCommRegister(comm: ncclComm_t, buff: *mut c_void, size: usize, handle: *mut *mut c_void);
    ncclCommDeregister(comm: ncclComm_t, handle: *mut c_void);
    ncclCommGetUniqueId(comm: ncclComm_t, id: *mut UniqueId);
    ncclCommGrow(comm: ncclComm_t, nranks: c_int, id: *const UniqueId, rank: c_int, newcomm: *mut ncclComm_t,
        config: *mut c_void);
    ncclCommSuspend(comm: ncclComm_t, flags: c_int);
    ncclCommResume(comm: ncclComm_t);
    ncclCommMemStats(comm: ncclComm_t, stat: c_int, value: *mut u64);
    ncclWinGetUserPtr(comm: ncclComm_t, window: *mut c_void, ptr: *mut *mut c_void);
    ncclGetLsaDevicePointer(window: *mut c_void, offset: usize, rank: c_int, ptr: *mut *mut c_void);
    ncclGetLsaMultimemDevicePointer(window: *mut c_void, offset: usize, ptr: *mut *mut c_void);
    ncclGetMultimemDevicePointer(window: *mut c_void, offset: usize, handle: MultimemHandle, ptr: *mut *mut c_void);
    ncclGetPeerDevicePointer(window: *mut c_void, offset: usize, peer: c_int, ptr: *mut *mut c_void);
    ncclPutSignal(local: *const c_void, count: usize, datatype: c_int, peer: c_int, window: *mut c_void,
        offset: usize, signal: c_int, context: c_int, flags: u32, comm: ncclComm_t, stream: Stream) @ comm;
    ncclSignal(peer: c_int, signal: c_int, context: c_int, flags: u32, comm: ncclComm_t, stream: Stream) @ comm;
    ncclWaitSignal(count: c_int, descriptions: *mut c_void, comm: ncclComm_t, stream: Stream) @ comm;
    ncclMemAlloc(ptr: *mut *mut c_void, size: usize);
    ncclMemFree(ptr: *mut c_void);
    ncclBcast(buff: *mut c_void, count: usize, datatype: c_int, root: c_int, comm: ncclComm_t, stream: Stream) @ comm;
    ncclBroadcast(sendbuff: *const c_void, recvbuff: *mut c_void, count: usize, datatype: c_int, root: c_int,
        comm: ncclComm_t, stream: Stream) @ comm;
    ncclAllGather(sendbuff: *const c_void, recvbuff: *mut c_void, sendcount: usize, datatype: c_int,
        comm: ncclComm_t, stream: Stream) @ comm;
    ncclSend(sendbuff: *const c_void, count: usize, datatype: c_int, peer: c_int, comm: ncclComm_t, stream: Stream)
        @ comm;
    ncclRecv(recvbuff: *mut c_void, count: usize, datatype: c_int, peer: c_int, comm: ncclComm_t, stream: Stream)
        @ comm;
}

mod compat;
mod host_compat;
mod one_rank;
mod params;

/// Emit communicator information through the selected backend's diagnostic path.
#[unsafe(export_name = "_Z12ncclCommDumpP8ncclCommRSt13unordered_mapINSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEES7_St4hashIS7_ESt8equal_toIS7_ESaISt4pairIKS7_S7_EEE")]
pub unsafe extern "C" fn comm_dump(comm: ncclComm_t, map: *mut c_void) -> ncclResult_t {
    call("ncclCommDump", || {
        rocm_call!(@symbol b"_Z12ncclCommDumpP8ncclCommRSt13unordered_mapINSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEES7_St4hashIS7_ESt8equal_toIS7_ESaISt4pairIKS7_S7_EEE\0", comm, map);
        if comm.is_null() {
            return result::SUCCESS;
        }
        // SAFETY: the caller holds a live NCCL communicator.
        if let Ok((count, rank)) = unsafe { ranks(comm) } {
            let mut device = -1;
            // SAFETY: a live communicator and one writable integer.
            let status = unsafe { ncclCommCuDevice(comm, &mut device) };
            if status == result::SUCCESS && zlocm_entry::tracing() {
                eprintln!("zlocm: RCCL communicator rank {rank}/{count}, CUDA device {device}");
            }
        }
        result::SUCCESS
    })
}

/// The reductions NCCL refuses for fp8 below sm_90 (`fp8::emulated`), run as `fp8` describes.
#[derive(Clone, Copy, PartialEq)]
enum Reduction {
    All,
    To(c_int),
    Scatter,
}

/// An fp8 reduction of `count` elements per rank (the reduce-scatter's `recvcount`) as RCCL's on gfx950: each
/// rank's bytes moved with NCCL into scratch memory, then reduced in rank order on the stream, after the move (at
/// the group's end inside a group, as `bias`).
///
/// # Safety
/// The buffers hold what the collective requires; `comm` and `stream` are the caller's.
#[allow(clippy::too_many_arguments)]
unsafe fn fp8_reduction(
    kind: Reduction,
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    count: usize,
    datatype: c_int,
    op: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    // SAFETY: the caller's communicator.
    let (n, me) = match unsafe { ranks(comm) } {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some((_, pre, scalar)) = fp8::operation(comm, datatype, op, n) else { return result::INVALID_ARGUMENT };
    if let Reduction::To(root) = kind
        && !(0..n).contains(&root)
    {
        return result::INVALID_ARGUMENT;
    }
    if count == 0 {
        return result::SUCCESS;
    }
    // A reduce's result is the root's alone.
    let reduces = match kind {
        Reduction::To(root) => me == root,
        _ => true,
    };
    let (ctx, kernel) = match bias::context_of(stream).and_then(|c| Ok((c, bias::resolve(c, datatype, op)?))) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let slices = if reduces {
        match fp8::scratch(comm, stream, ctx, n as usize * count) {
            Ok(p) => p,
            Err(r) => return r,
        }
    } else {
        0
    };
    let slice = |r: c_int| (slices + r as u64 * count as u64) as *mut c_void;
    let bytes = |p: *const c_void, r: c_int| p.cast::<u8>().wrapping_add(r as usize * count).cast::<c_void>();
    // The ranks' bytes, as NCCL's 8-bit integers (ncclUint8).
    // SAFETY: the caller's buffers, and scratch memory of n × count bytes.
    let moved = unsafe {
        match kind {
            Reduction::All => ncclAllGather(sendbuff, slice(0), count, 1, comm, stream),
            Reduction::To(root) => grouped(|| {
                if me == root {
                    for r in 0..n {
                        let got = ncclRecv(slice(r), count, 1, r, comm, stream);
                        if got != result::SUCCESS {
                            return got;
                        }
                    }
                }
                ncclSend(sendbuff, count, 1, root, comm, stream)
            }),
            Reduction::Scatter => grouped(|| {
                for r in 0..n {
                    let sent = ncclSend(bytes(sendbuff, r), count, 1, r, comm, stream);
                    if sent != result::SUCCESS {
                        return sent;
                    }
                    let got = ncclRecv(slice(r), count, 1, r, comm, stream);
                    if got != result::SUCCESS {
                        return got;
                    }
                }
                result::SUCCESS
            }),
        }
    };
    if !reduces {
        return moved;
    }
    let params = [recvbuff as u64, slices, count as u64, n as u64, count as u64, 0, pre, scalar];
    let b = bias::Bias { params, nparams: 8, count, comm, stream, ctx, kernel };
    // SAFETY: the buffers hold `count` bytes (`n` × for the slices), as above.
    unsafe { bias::after(b, moved) }
}

/// NCCL's all-reduce, or `fp8_reduction`'s where NCCL refuses fp8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclAllReduce(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    count: usize,
    datatype: c_int,
    op: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclAllReduce", || {
        rocm_call!(ncclAllReduce(sendbuff, recvbuff, count, datatype, op, comm, stream));
        bias::note_comm(comm);
        // SAFETY: the caller's arguments, as the API takes them.
        unsafe {
            match fp8::emulated(comm, datatype) {
                Ok(false) => nccl_all_reduce(sendbuff, recvbuff, count, datatype, op, comm, stream),
                Ok(true) => fp8_reduction(Reduction::All, sendbuff, recvbuff, count, datatype, op, comm, stream),
                Err(r) => r,
            }
        }
    })
}

/// NCCL's reduce, or `fp8_reduction`'s where NCCL refuses fp8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclReduce(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    count: usize,
    datatype: c_int,
    op: c_int,
    root: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclReduce", || {
        rocm_call!(ncclReduce(sendbuff, recvbuff, count, datatype, op, root, comm, stream));
        bias::note_comm(comm);
        // SAFETY: the caller's arguments, as the API takes them.
        unsafe {
            match fp8::emulated(comm, datatype) {
                Ok(false) => nccl_reduce(sendbuff, recvbuff, count, datatype, op, root, comm, stream),
                Ok(true) => fp8_reduction(Reduction::To(root), sendbuff, recvbuff, count, datatype, op, comm, stream),
                Err(r) => r,
            }
        }
    })
}

/// NCCL's reduce-scatter, or `fp8_reduction`'s where NCCL refuses fp8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclReduceScatter(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    recvcount: usize,
    datatype: c_int,
    op: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclReduceScatter", || {
        rocm_call!(ncclReduceScatter(sendbuff, recvbuff, recvcount, datatype, op, comm, stream));
        bias::note_comm(comm);
        // SAFETY: the caller's arguments, as the API takes them.
        unsafe {
            match fp8::emulated(comm, datatype) {
                Ok(false) => nccl_reduce_scatter(sendbuff, recvbuff, recvcount, datatype, op, comm, stream),
                Ok(true) => {
                    fp8_reduction(Reduction::Scatter, sendbuff, recvbuff, recvcount, datatype, op, comm, stream)
                }
                Err(r) => r,
            }
        }
    })
}

/// NCCL's pre-multiplied sum. For fp8 where NCCL refuses it (`fp8::emulated`), NCCL makes the operation for 8-bit
/// integers (which older NCCLs, without fp8 types, also take) and `fp8` keeps the scalar for its reductions.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclRedOpCreatePreMulSum(
    op: *mut c_int,
    scalar: *mut c_void,
    datatype: c_int,
    residence: c_int,
    comm: ncclComm_t,
) -> ncclResult_t {
    call("ncclRedOpCreatePreMulSum", || {
        rocm_call!(ncclRedOpCreatePreMulSum(op, scalar, datatype, residence, comm));
        let emulated = match fp8::emulated(comm, datatype) {
            Ok(e) => e,
            Err(r) => return r,
        };
        let as_type = if emulated { 1 } else { datatype };
        // SAFETY: the caller's arguments, as the API takes them.
        let r = unsafe { nccl_red_op_create(op, scalar, as_type, residence, comm) };
        if r == result::SUCCESS && emulated {
            // SAFETY: NCCL wrote the operation; a host-immediate scalar is one fp8 byte.
            unsafe { fp8::created(comm, *op, datatype, residence, scalar) };
        }
        r
    })
}

/// NCCL's `ncclRedOpDestroy`, forgetting an fp8 scalar kept for it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclRedOpDestroy(op: c_int, comm: ncclComm_t) -> ncclResult_t {
    call("ncclRedOpDestroy", || {
        rocm_call!(ncclRedOpDestroy(op, comm));
        // SAFETY: the caller's arguments.
        let r = unsafe { nccl_red_op_destroy(op, comm) };
        if r == result::SUCCESS {
            fp8::destroyed(comm, Some(op));
        }
        r
    })
}

/// NCCL's function `name` if this NCCL has it, without reporting its absence.
fn optional(slot: &OnceLock<Option<usize>>, name: &CStr) -> Option<usize> {
    *slot.get_or_init(|| {
        let lib = nccl().ok()?;
        // SAFETY: the address is only called through the type of the function's declaration in nccl.h.
        unsafe { lib.get::<unsafe extern "C" fn()>(name.to_bytes_with_nul()) }.ok().map(|f| *f as usize)
    })
}

/// `ncclCommShrink`: NCCL's (2.27 and later), else made of NCCL's calls as RCCL's checks and results it
/// (`ncclCommInitChildComm`, `src/init.cc:3009-3104`): the excluded ranks (sorted in place, as RCCL's `qsort`)
/// must not include the caller; the remaining ranks form a new communicator in their order, the first of them
/// making its unique id and sending it to the others over `comm` (sends and receives touch only the ranks that
/// call), each then joining it (`ncclCommInitRankConfig`, with `config`). The abort flag (`NCCL_SHRINK_ABORT`) has
/// no operations of `comm` to stop in this form: `comm` must still carry the id.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommShrink(
    comm: ncclComm_t,
    exclude: *mut c_int,
    count: c_int,
    newcomm: *mut ncclComm_t,
    config: *mut c_void,
    flags: c_int,
) -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommShrink", || {
        rocm_call!(ncclCommShrink(comm, exclude, count, newcomm, config, flags));
        if let Some(f) = optional(&F, c"ncclCommShrink") {
            type Shrink =
                unsafe extern "C" fn(ncclComm_t, *mut c_int, c_int, *mut ncclComm_t, *mut c_void, c_int) -> c_int;
            // SAFETY: NCCL's function of this name has this type; the arguments are the caller's.
            return from_nccl(unsafe {
                std::mem::transmute::<usize, Shrink>(f)(comm, exclude, count, newcomm, config, flags)
            });
        }
        // SAFETY: the caller's arguments, as the API takes them.
        unsafe { shrink(comm, exclude, count, newcomm, config) }
    })
}

/// `ncclCommShrink` of NCCL's other calls (above).
///
/// # Safety
/// As `ncclCommShrink`'s arguments.
unsafe fn shrink(
    comm: ncclComm_t,
    exclude: *mut c_int,
    count: c_int,
    newcomm: *mut ncclComm_t,
    config: *mut c_void,
) -> ncclResult_t {
    if comm.is_null() || newcomm.is_null() || exclude.is_null() || count <= 0 {
        return result::INVALID_ARGUMENT;
    }
    // SAFETY: the caller's list of `count` ranks.
    let list = unsafe { std::slice::from_raw_parts_mut(exclude, count as usize) };
    list.sort_unstable();
    // SAFETY: the caller's communicator.
    let (n, me) = match unsafe { ranks(comm) } {
        Ok(v) => v,
        Err(r) => return r,
    };
    if list[0] < 0
        || list[list.len() - 1] >= n
        || list.windows(2).any(|ranks| ranks[0] == ranks[1])
        || list.binary_search(&me).is_ok()
    {
        return result::INVALID_ARGUMENT;
    }
    // SAFETY: the caller's pointer.
    unsafe { *newcomm = std::ptr::null_mut() };
    let kept: Vec<c_int> = (0..n).filter(|r| list.binary_search(r).is_err()).collect();
    let (rank, first) = (kept.iter().position(|&r| r == me).unwrap_or(0) as c_int, kept[0]);
    let mut device = -1;
    // SAFETY: the caller's communicator; the device is written.
    let r = unsafe { ncclCommCuDevice(comm, &mut device) };
    if r != result::SUCCESS {
        return r;
    }
    let Ok(d) = zlocm_cuda::driver() else { return result::SYSTEM_ERROR };
    let mut id = UniqueId { internal: [0; 128] };
    if me == first {
        // SAFETY: NCCL writes the id.
        let r = unsafe { ncclGetUniqueId((&raw mut id).cast()) };
        if r != result::SUCCESS {
            return r;
        }
    }
    let (mut ctx, mut buf) = (std::ptr::null_mut(), 0);
    // SAFETY: the communicator's device's primary context, current while the id moves and the rank joins; a
    // 128-byte buffer carries the id over the communicator on the context's null stream.
    unsafe {
        if (d.cuDevicePrimaryCtxRetain)(&mut ctx, device) != 0 || (d.cuCtxPushCurrent_v2)(ctx) != 0 {
            return result::UNHANDLED_CUDA_ERROR;
        }
        let pop = || {
            let mut popped = std::ptr::null_mut();
            (d.cuCtxPopCurrent_v2)(&mut popped);
        };
        if (d.cuMemAlloc_v2)(&mut buf, 128) != 0 {
            pop();
            return result::UNHANDLED_CUDA_ERROR;
        }
        let null = std::ptr::null_mut();
        let mut r = result::SUCCESS;
        if kept.len() > 1 {
            if me == first {
                (d.cuMemcpyHtoDAsync_v2)(buf, (&raw const id).cast(), 128, null);
            }
            r = grouped(|| {
                for &peer in &kept[1..] {
                    let moved = if me == first {
                        ncclSend(buf as *const c_void, 128, 1, peer, comm, null)
                    } else if peer == me {
                        ncclRecv(buf as *mut c_void, 128, 1, first, comm, null)
                    } else {
                        result::SUCCESS
                    };
                    if moved != result::SUCCESS {
                        return moved;
                    }
                }
                result::SUCCESS
            });
            if r == result::SUCCESS && me != first {
                (d.cuMemcpyDtoHAsync_v2)((&raw mut id).cast(), buf, 128, null);
            }
            if (d.cuStreamSynchronize)(null) != 0 && r == result::SUCCESS {
                r = result::UNHANDLED_CUDA_ERROR;
            }
        }
        (d.cuMemFree_v2)(buf);
        if r == result::SUCCESS {
            r = ncclCommInitRankConfig(newcomm, kept.len() as c_int, id, rank, config);
        }
        pop();
        r
    }
}

/// NCCL's `ncclCommGetAsyncError`, its results as RCCL's.
pub(crate) unsafe fn async_error(comm: ncclComm_t, error: *mut ncclResult_t) -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    let Some(f) = symbol(&F, c"ncclCommGetAsyncError") else { return result::INVALID_USAGE };
    // SAFETY: NCCL's function of this name; the arguments are the caller's.
    let f: unsafe extern "C" fn(ncclComm_t, *mut ncclResult_t) -> ncclResult_t = unsafe { std::mem::transmute(f) };
    let r = from_nccl(unsafe { f(comm, error) });
    // SAFETY: NCCL wrote it, if it is not null.
    if let Some(e) = unsafe { error.as_mut() } {
        *e = from_nccl(*e);
    }
    r
}

/// `ncclCommGetAsyncError`, its result as RCCL's. Once a nonblocking communicator's operations are enqueued (the
/// state the program polls for), the biases of its all-reduces with bias are added (`bias::settled`), so the
/// program sees their results ordered on the stream as RCCL's fused kernels give them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommGetAsyncError(comm: ncclComm_t, error: *mut ncclResult_t) -> ncclResult_t {
    call("ncclCommGetAsyncError", || {
        rocm_call!(ncclCommGetAsyncError(comm, error));
        // SAFETY: the caller's arguments.
        let r = unsafe { async_error(comm, error) };
        // SAFETY: as above; NCCL wrote the error.
        match unsafe { error.as_mut() } {
            Some(e) if r == result::SUCCESS => {
                *e = bias::settled(comm, *e);
                r
            }
            _ => r,
        }
    })
}

/// RCCL's text for `r` (`ncclGetErrorString_impl`, `src/init.cc:3144-3156`), which needs no NCCL.
#[unsafe(no_mangle)]
pub extern "C" fn ncclGetErrorString(r: ncclResult_t) -> *const c_char {
    let text = match r {
        result::SUCCESS => c"no error",
        result::UNHANDLED_CUDA_ERROR => c"unhandled cuda error (run with NCCL_DEBUG=INFO for details)",
        result::SYSTEM_ERROR => c"unhandled system error (run with NCCL_DEBUG=INFO for details)",
        result::INTERNAL_ERROR => c"internal error - please report this issue to the NCCL developers",
        result::INVALID_ARGUMENT => c"invalid argument (run with NCCL_DEBUG=WARN for details)",
        result::INVALID_USAGE => c"invalid usage (run with NCCL_DEBUG=WARN for details)",
        result::REMOTE_ERROR => c"remote process exited or there was a network error",
        result::IN_PROGRESS => c"NCCL operation in progress",
        _ => c"unknown result code",
    };
    text.as_ptr()
}

/// RCCL's version, 2.27.7 (`ncclGetVersion_impl`, `src/init.cc:230-235`): the API programs see is RCCL 2.27's,
/// whichever NCCL runs it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclGetVersion(version: *mut c_int) -> ncclResult_t {
    call("ncclGetVersion", || {
        rocm_call!(ncclGetVersion(version));
        // SAFETY: the caller's place for the version, if not null.
        match unsafe { version.as_mut() } {
            Some(v) => {
                *v = RCCL_VERSION_CODE;
                result::SUCCESS
            }
            None => result::INVALID_ARGUMENT,
        }
    })
}

/// NCCL's function `name` as a function pointer of type `F`, resolved once into `slot`.
///
/// # Safety
/// `F` is the type of NCCL's function of that name.
unsafe fn nccl_fn<F: Copy>(slot: &OnceLock<Option<usize>>, name: &CStr) -> Option<F> {
    // SAFETY: the caller's: an address of a function of type `F`, which is pointer-sized.
    symbol(slot, name).map(|f| unsafe { std::mem::transmute_copy::<usize, F>(&f) })
}

/// RCCL's scalable initialization: NCCL's when it has it (2.23 and later), else NCCL's `ncclCommInitRankConfig` with
/// the first identifier, which every rank passes and whose root then takes every rank (bootstrapping over several
/// roots spreads the same connections).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommInitRankScalable(
    comm: *mut ncclComm_t,
    nranks: c_int,
    rank: c_int,
    nid: c_int,
    ids: *mut UniqueId,
    config: *mut c_void,
) -> ncclResult_t {
    type Scalable = unsafe extern "C" fn(*mut ncclComm_t, c_int, c_int, c_int, *mut UniqueId, *mut c_void) -> c_int;
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommInitRankScalable", || {
        rocm_call!(init ncclCommInitRankScalable(comm, nranks, rank, nid, ids, config));
        // SAFETY: NCCL's function of this name has this type (nccl.h).
        if let Some(f) = unsafe { nccl_fn::<Scalable>(&F, c"ncclCommInitRankScalable") } {
            // SAFETY: the caller's arguments.
            return from_nccl(unsafe { f(comm, nranks, rank, nid, ids, config) });
        }
        if nid < 1 || ids.is_null() {
            return result::INVALID_ARGUMENT;
        }
        // SAFETY: `ids` holds `nid` identifiers.
        let id = unsafe { *ids };
        // SAFETY: the caller's arguments.
        unsafe { ncclCommInitRankConfig(comm, nranks, id, rank, config) }
    })
}

/// Register an opaque window with the communicator's provider, which decides if symmetric memory is enabled.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommWindowRegister(
    comm: ncclComm_t,
    buff: *mut c_void,
    size: usize,
    win: *mut *mut c_void,
    flags: c_int,
) -> ncclResult_t {
    type Register = unsafe extern "C" fn(ncclComm_t, *mut c_void, usize, *mut *mut c_void, c_int) -> ncclResult_t;
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommWindowRegister", || {
        rocm_call!(ncclCommWindowRegister(comm, buff, size, win, flags));
        // SAFETY: NCCL uses the same host ABI. The communicator and any returned window stay with NCCL.
        if let Some(register) = unsafe { nccl_fn::<Register>(&F, c"ncclCommWindowRegister") } {
            return from_nccl(unsafe { register(comm, buff, size, win, flags) });
        }
        // SAFETY: a non-null output points to one writable window handle.
        if let Some(w) = unsafe { win.as_mut() } {
            *w = std::ptr::null_mut();
        }
        result::SUCCESS
    })
}

/// Deregister a window with the provider that registered it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommWindowDeregister(comm: ncclComm_t, win: *mut c_void) -> ncclResult_t {
    type Deregister = unsafe extern "C" fn(ncclComm_t, *mut c_void) -> ncclResult_t;
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommWindowDeregister", || {
        rocm_call!(ncclCommWindowDeregister(comm, win));
        // SAFETY: NCCL's host deregistration takes its own communicator and opaque window.
        if let Some(deregister) = unsafe { nccl_fn::<Deregister>(&F, c"ncclCommWindowDeregister") } {
            return from_nccl(unsafe { deregister(comm, win) });
        }
        result::SUCCESS
    })
}

/// NCCL's `ncclCommFinalize`; the communicator's biases still waiting for a nonblocking all-reduce are added first
/// once it is enqueued (`bias::flush`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommFinalize(comm: ncclComm_t) -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommFinalize", || {
        rocm_call!(ncclCommFinalize(comm));
        // SAFETY: the caller's communicator.
        let r = unsafe { bias::flush(comm) };
        if r != result::SUCCESS && r != result::IN_PROGRESS {
            return r;
        }
        // SAFETY: NCCL's function of this name has this type.
        let Some(f) = (unsafe { nccl_fn::<unsafe extern "C" fn(ncclComm_t) -> c_int>(&F, c"ncclCommFinalize") }) else {
            return result::INVALID_USAGE;
        };
        // SAFETY: the caller's communicator.
        from_nccl(unsafe { f(comm) })
    })
}

/// NCCL's `ncclCommDestroy`, after the communicator's waiting biases (`bias::flush`), which are dropped if its
/// all-reduces never got enqueued.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommDestroy(comm: ncclComm_t) -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommDestroy", || {
        rocm_call!(ncclCommDestroy(comm));
        // SAFETY: the caller's communicator.
        let _ = unsafe { bias::flush(comm) };
        bias::forget(comm);
        fp8::forget(comm);
        // SAFETY: NCCL's function of this name has this type.
        let Some(f) = (unsafe { nccl_fn::<unsafe extern "C" fn(ncclComm_t) -> c_int>(&F, c"ncclCommDestroy") }) else {
            return result::INVALID_USAGE;
        };
        // SAFETY: the caller's communicator.
        from_nccl(unsafe { f(comm) })
    })
}

/// NCCL's `ncclCommAbort`; the communicator's waiting biases are dropped with its operations.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommAbort(comm: ncclComm_t) -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommAbort", || {
        rocm_call!(ncclCommAbort(comm));
        bias::forget(comm);
        fp8::forget(comm);
        // SAFETY: NCCL's function of this name has this type.
        let Some(f) = (unsafe { nccl_fn::<unsafe extern "C" fn(ncclComm_t) -> c_int>(&F, c"ncclCommAbort") }) else {
            return result::INVALID_USAGE;
        };
        // SAFETY: the caller's communicator.
        from_nccl(unsafe { f(comm) })
    })
}

/// NCCL's last error message for `comm`, or a fixed one without NCCL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclGetLastError(comm: ncclComm_t) -> *const c_char {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    match symbol(&F, c"ncclGetLastError") {
        // SAFETY: NCCL's function of this name; the communicator is the caller's (null for the last of any).
        Some(f) => unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(ncclComm_t) -> *const c_char>(f)(comm) },
        None => c"(zlocm: NCCL not loaded)".as_ptr(),
    }
}

/// The number of ranks of `comm`, and this one's.
unsafe fn ranks(comm: ncclComm_t) -> Result<(c_int, c_int), ncclResult_t> {
    let (mut n, mut me) = (0, 0);
    // SAFETY: the caller's communicator; the counts are written.
    let r = unsafe { ncclCommCount(comm, &mut n) };
    if r != result::SUCCESS {
        return Err(r);
    }
    // SAFETY: as above.
    let r = unsafe { ncclCommUserRank(comm, &mut me) };
    if r != result::SUCCESS {
        return Err(r);
    }
    Ok((n, me))
}

/// `post` between `ncclGroupStart` and `ncclGroupEnd`: its first failure, else the group's result. A failure
/// returns at once, leaving the group open, as RCCL's `NCCLCHECK(ncclSend(...))` inside its group does
/// (`src/collectives.cc:222-228`): the caller's next `ncclGroupEnd` closes it with the error.
unsafe fn grouped(post: impl FnOnce() -> ncclResult_t) -> ncclResult_t {
    let r = ncclGroupStart();
    if r != result::SUCCESS {
        return r;
    }
    let posted = post();
    if posted != result::SUCCESS {
        return posted;
    }
    ncclGroupEnd()
}

/// `count` elements of `datatype` from `base`, `at` elements in, as an address.
fn at(base: *const c_void, at: usize, datatype: c_int) -> *mut c_void {
    base.cast::<u8>().wrapping_add(at * element_bytes(datatype).unwrap_or(0)).cast_mut().cast()
}

/// A send of `count` elements from a buffer to `peer`, or a receive of them from it into a buffer.
enum Transfer {
    Send(*const c_void, usize, c_int),
    Recv(*mut c_void, usize, c_int),
}

/// The transfers `plan` lists for the communicator's number of ranks and this rank, posted in one group: their
/// first failure, else the group's result. RCCL's all-to-all, gather and scatter are these groups of sends and
/// receives (`src/collectives.cc:191-445`, the pivot all-to-all being off by default,
/// `RCCL_ALL_TO_ALL_PIVOT_ENABLE`); as there, an `empty` exchange succeeds once the communicator answers.
///
/// # Safety
/// `comm` and `stream` are the caller's, and each transfer's buffer holds its elements, as the API requires.
unsafe fn exchange(
    datatype: c_int,
    comm: ncclComm_t,
    stream: Stream,
    empty: bool,
    plan: impl FnOnce(c_int, c_int) -> Vec<Transfer>,
) -> ncclResult_t {
    // SAFETY: the caller's communicator.
    let (n, me) = match unsafe { ranks(comm) } {
        Ok(v) => v,
        Err(r) => return r,
    };
    if empty {
        return result::SUCCESS;
    }
    if element_bytes(datatype).is_none() {
        return result::INVALID_ARGUMENT;
    }
    let transfers = plan(n, me);
    // SAFETY: as the caller promises.
    unsafe {
        grouped(|| {
            for t in transfers {
                let r = match t {
                    Transfer::Send(buf, count, peer) => ncclSend(buf, count, datatype, peer, comm, stream),
                    Transfer::Recv(buf, count, peer) => ncclRecv(buf, count, datatype, peer, comm, stream),
                };
                if r != result::SUCCESS {
                    return r;
                }
            }
            result::SUCCESS
        })
    }
}

/// Each rank's `count` elements from `sendbuff` (rank r's at r × count) to that rank, and each rank's into `recvbuff`
/// (at r × count): sends and receives in a group.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclAllToAll(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    count: usize,
    datatype: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclAllToAll", || {
        rocm_call!(ncclAllToAll(sendbuff, recvbuff, count, datatype, comm, stream));
        // SAFETY: the buffers hold n × count elements each, as the API requires; the rest is the caller's.
        unsafe {
            exchange(datatype, comm, stream, count == 0, |n, _| {
                (0..n)
                    .flat_map(|p| {
                        let k = p as usize * count;
                        [
                            Transfer::Send(at(sendbuff, k, datatype), count, p),
                            Transfer::Recv(at(recvbuff, k, datatype), count, p),
                        ]
                    })
                    .collect()
            })
        }
    })
}

/// `ncclAllToAll` with each rank's count and place (in elements) given: `sendcounts[r]` elements from
/// `sendbuff + sdispls[r]` to rank r, `recvcounts[r]` from it to `recvbuff + rdispls[r]`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclAllToAllv(
    sendbuff: *const c_void,
    sendcounts: *const usize,
    sdispls: *const usize,
    recvbuff: *mut c_void,
    recvcounts: *const usize,
    rdispls: *const usize,
    datatype: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclAllToAllv", || {
        rocm_call!(ncclAllToAllv(sendbuff, sendcounts, sdispls, recvbuff, recvcounts, rdispls, datatype, comm, stream));
        if [sendcounts, sdispls, recvcounts, rdispls].iter().any(|p| p.is_null()) {
            return result::INVALID_ARGUMENT;
        }
        // SAFETY: each array holds a value per rank and the buffers what they say, as the API requires.
        unsafe {
            exchange(datatype, comm, stream, false, |n, _| {
                let n = n as usize;
                let (sc, sd) = (std::slice::from_raw_parts(sendcounts, n), std::slice::from_raw_parts(sdispls, n));
                let (rc, rd) = (std::slice::from_raw_parts(recvcounts, n), std::slice::from_raw_parts(rdispls, n));
                (0..n)
                    .flat_map(|p| {
                        [
                            Transfer::Send(at(sendbuff, sd[p], datatype), sc[p], p as c_int),
                            Transfer::Recv(at(recvbuff, rd[p], datatype), rc[p], p as c_int),
                        ]
                    })
                    .collect()
            })
        }
    })
}

/// RCCL's current spelling of `ncclAllToAll`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclAlltoAll(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    count: usize,
    datatype: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    // SAFETY: the two names use the same ABI and buffer contract.
    unsafe { ncclAllToAll(sendbuff, recvbuff, count, datatype, comm, stream) }
}

/// RCCL's current spelling of `ncclAllToAllv`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclAlltoAllv(
    sendbuff: *const c_void,
    sendcounts: *const usize,
    sdispls: *const usize,
    recvbuff: *mut c_void,
    recvcounts: *const usize,
    rdispls: *const usize,
    datatype: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    // SAFETY: the two names use the same ABI and buffer contract.
    unsafe { ncclAllToAllv(sendbuff, sendcounts, sdispls, recvbuff, recvcounts, rdispls, datatype, comm, stream) }
}

/// Each rank's `sendcount` elements to `root`, which receives rank r's at r × sendcount in `recvbuff`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclGather(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    sendcount: usize,
    datatype: c_int,
    root: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclGather", || {
        rocm_call!(ncclGather(sendbuff, recvbuff, sendcount, datatype, root, comm, stream));
        // SAFETY: the buffers hold what the API requires of them.
        unsafe {
            exchange(datatype, comm, stream, sendcount == 0, |n, me| {
                // The root receives from every rank, itself included.
                let senders = if me == root { 0..n } else { 0..0 };
                senders
                    .map(|p| Transfer::Recv(at(recvbuff, p as usize * sendcount, datatype), sendcount, p))
                    .chain([Transfer::Send(sendbuff, sendcount, root)])
                    .collect()
            })
        }
    })
}

/// `root`'s `recvcount` elements at r × recvcount in `sendbuff` to each rank r's `recvbuff`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclScatter(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    recvcount: usize,
    datatype: c_int,
    root: c_int,
    comm: ncclComm_t,
    stream: Stream,
) -> ncclResult_t {
    call("ncclScatter", || {
        rocm_call!(ncclScatter(sendbuff, recvbuff, recvcount, datatype, root, comm, stream));
        // SAFETY: the buffers hold what the API requires of them.
        unsafe {
            exchange(datatype, comm, stream, recvcount == 0, |n, me| {
                // The root sends to every rank, itself included.
                let receivers = if me == root { 0..n } else { 0..0 };
                receivers
                    .map(|p| Transfer::Send(at(sendbuff, p as usize * recvcount, datatype), recvcount, p))
                    .chain([Transfer::Recv(recvbuff, recvcount, root)])
                    .collect()
            })
        }
    })
}

/// RCCL's name of algorithm `algo` (NCCL's seven, then RCCL's direct, MSCCL and MSCCL++) into `name`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rcclGetAlgoName(algo: c_int, name: *mut *const c_char) -> ncclResult_t {
    const NAMES: [&CStr; 10] = [
        c"Tree",
        c"Ring",
        c"CollNetDirect",
        c"CollNetChain",
        c"NVLS",
        c"NVLSTree",
        c"PAT",
        c"Direct",
        c"MSCCL",
        c"MSCCLPP",
    ];
    name_of(&NAMES, algo, name)
}

/// RCCL's name of protocol `protocol` (LL, LL128, Simple) into `name`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rcclGetProtocolName(protocol: c_int, name: *mut *const c_char) -> ncclResult_t {
    name_of(&[c"LL", c"LL128", c"Simple"], protocol, name)
}

fn name_of(names: &[&'static CStr], k: c_int, out: *mut *const c_char) -> ncclResult_t {
    let Some(n) = usize::try_from(k).ok().and_then(|k| names.get(k)) else { return result::INVALID_ARGUMENT };
    // SAFETY: the caller's place for the name, if not null.
    match unsafe { out.as_mut() } {
        Some(out) => {
            *out = n.as_ptr();
            result::SUCCESS
        }
        None => result::INVALID_ARGUMENT,
    }
}

/// NCCL's `ncclGroupStart` or `ncclGroupEnd` (`name`), resolved into `slot`.
fn group_call(slot: &OnceLock<Option<usize>>, name: &CStr) -> ncclResult_t {
    let Some(f) = symbol(slot, name) else { return result::INVALID_USAGE };
    // SAFETY: NCCL's function of this name, which takes no arguments.
    from_nccl(unsafe { std::mem::transmute::<usize, unsafe extern "C" fn() -> ncclResult_t>(f)() })
}

/// Starts a group (NCCL's), whose all-reduces with bias add it when the outermost group ends.
#[unsafe(no_mangle)]
pub extern "C" fn ncclGroupStart() -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclGroupStart", || {
        rocm_call!(ncclGroupStart());
        let r = group_call(&F, c"ncclGroupStart");
        if r == result::SUCCESS {
            bias::group_started();
        }
        r
    })
}

/// Ends a group (NCCL's), then adds the biases of its all-reduces with bias if it is the outermost.
#[unsafe(no_mangle)]
pub extern "C" fn ncclGroupEnd() -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclGroupEnd", || {
        rocm_call!(ncclGroupEnd());
        bias::group_ended(group_call(&F, c"ncclGroupEnd"))
    })
}

/// Ends a group without running it (NCCL's simulation), and with it the waiting biases of the outermost. NCCLs
/// before 2.22 have no simulation: RCCL's `ncclGroupEndInternal` is followed (`src/group.cc:634-660`): an inner end
/// only closes a level, and the outermost checks `simInfo` (`ncclInvalidArgument` unless made by
/// `NCCL_SIM_INFO_INITIALIZER`) and discards the group's operations unrun, NCCL's group being made to fail
/// (`discard`), leaving the estimate as the program set it (NCCL's model of its algorithms is not RCCL's).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclGroupSimulateEnd(info: *mut c_void) -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    static END: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclGroupSimulateEnd", || {
        rocm_call!(ncclGroupSimulateEnd(info));
        if let Some(f) = optional(&F, c"ncclGroupSimulateEnd") {
            // SAFETY: NCCL's function of this name; `info` is the caller's simulation record.
            let f = unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void) -> ncclResult_t>(f) };
            return bias::group_simulated(from_nccl(unsafe { f(info) }));
        }
        let (depth, _) = bias::group_state();
        if depth != 1 {
            // An inner level, or no group (NCCL's `ncclInvalidUsage`).
            return bias::group_simulated(group_call(&END, c"ncclGroupEnd"));
        }
        // SAFETY: the caller's record, whose first fields are a size_t size and a 32-bit magic.
        let made = info.is_null() || unsafe { *info.cast::<u8>().add(8).cast::<u32>() } == 0x7468_5283;
        let discarded = match bias::group_comm() {
            // SAFETY: a communicator the group used.
            Some(comm) => unsafe { discard(comm) },
            None => false,
        };
        let r = group_call(&END, c"ncclGroupEnd");
        // The refused send's error is the discarding; an earlier error of the group is NCCL's answer.
        let r = if discarded && r == result::INVALID_ARGUMENT { result::SUCCESS } else { r };
        bias::group_simulated(if r == result::SUCCESS && !made { result::INVALID_ARGUMENT } else { r })
    })
}

/// Makes NCCL's open group fail at its end, which then discards its operations unrun (NCCL's `groupCleanup`), as
/// RCCL's does when a check at the group's end fails: a send to no rank (peer -1), which NCCL refuses as an
/// invalid argument and records as the group's error. True if NCCL refused it so.
///
/// # Safety
/// `comm` is a communicator of the open group.
unsafe fn discard(comm: ncclComm_t) -> bool {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    let Some(f) = symbol(&F, c"ncclSend") else { return false };
    type Send = unsafe extern "C" fn(*const c_void, usize, c_int, c_int, ncclComm_t, Stream) -> ncclResult_t;
    // SAFETY: NCCL's function of this name; nothing is read from the null buffer of no element.
    let r = unsafe { std::mem::transmute::<usize, Send>(f)(std::ptr::null(), 0, 0, -1, comm, std::ptr::null_mut()) };
    from_nccl(r) == result::INVALID_ARGUMENT
}

/// RCCL's tuning query, which its release build refuses (it is built without `RCCL_EXPOSE_STATIC`, so the function
/// returns `ncclInvalidUsage` before reading its arguments).
#[unsafe(no_mangle)]
pub extern "C" fn rcclGetAlgoInfo() -> ncclResult_t {
    call("rcclGetAlgoInfo", || {
        zlocm_entry::warn_once("librccl: rcclGetAlgoInfo needs RCCL built with RCCL_EXPOSE_STATIC, which it is not");
        result::INVALID_USAGE
    })
}

/// NCCL's all-reduce of `count` elements, then `recvbuff[i] = op(recvbuff[i], acc[i])` on the stream (`bias`). As
/// RCCL's: a null `acc` is an invalid argument; a communicator of one rank runs RCCL's one-rank collective, a copy
/// (or the pre-multiplication) without the bias (`ncclLaunchOneRank` takes no `acc`, `src/enqueue.cc:2706-2708`)
/// nor the architecture check; and only gfx942 and gfx950 have the kernels (`ncclInvalidUsage` on gfx1250, decided
/// by the communicator's device's architecture, at the end of the caller's group).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclAllReduceWithBias(
    sendbuff: *const c_void,
    recvbuff: *mut c_void,
    count: usize,
    datatype: c_int,
    op: c_int,
    comm: ncclComm_t,
    stream: Stream,
    acc: *const c_void,
) -> ncclResult_t {
    call("ncclAllReduceWithBias", || {
        rocm_call!(ncclAllReduceWithBias(sendbuff, recvbuff, count, datatype, op, comm, stream, acc));
        if acc.is_null() {
            return result::INVALID_ARGUMENT;
        }
        // SAFETY: the caller's communicator.
        match unsafe { ranks(comm) } {
            // SAFETY: the caller's arguments, as the all-reduce takes them.
            Ok((1, _)) => return unsafe { ncclAllReduce(sendbuff, recvbuff, count, datatype, op, comm, stream) },
            Ok(_) => {}
            Err(r) => return r,
        }
        // RCCL's `rcclIsArchSupportedForFunc` (`src/rccl_wrap.cc:543-560`): kernels with a bias only for gfx942 and
        // gfx950, by the communicator's device's `gcnArchName`.
        let mut device = -1;
        // SAFETY: the caller's communicator; the device is written.
        let r = unsafe { ncclCommCuDevice(comm, &mut device) };
        if r != result::SUCCESS {
            return r;
        }
        let arch = arch::of_device(device);
        if !arch::bias_supported(&arch) {
            zlocm_entry::warn_once(&format!(
                "librccl: unsupported architecture ({arch}) for an all-reduce with bias (RCCL has it on gfx942 and gfx950)"
            ));
            // RCCL finds this as it prepares the group's tasks (`ncclPrepareTasks`, `src/enqueue.cc:517-523`): at
            // the end of the caller's group, whose operations it then discards, else at once (its own group).
            if bias::group_state().0 == 0 {
                return result::INVALID_USAGE;
            }
            bias::note_comm(comm);
            // SAFETY: the caller's communicator, in its open group.
            unsafe { discard(comm) };
            bias::fail_group(result::INVALID_USAGE);
            return result::SUCCESS;
        }
        let (ctx, kernel) = match bias::context_of(stream).and_then(|c| Ok((c, bias::resolve(c, datatype, op)?))) {
            Ok(v) => v,
            Err(r) => return r,
        };
        // SAFETY: the caller's arguments, as the all-reduce takes them (fp8's reduction too where NCCL has none).
        let r = unsafe { ncclAllReduce(sendbuff, recvbuff, count, datatype, op, comm, stream) };
        // fp8's bias is `fp8`'s kernel adding one slice, `acc`, into `recvbuff`.
        let (params, nparams) = if (10..=11).contains(&datatype) {
            ([recvbuff as u64, acc as u64, 0, 1, count as u64, 1, 0, 0], 8)
        } else {
            ([recvbuff as u64, acc as u64, count as u64, 0, 0, 0, 0, 0], 3)
        };
        let b = bias::Bias { params, nparams, count, comm, stream, ctx, kernel };
        // SAFETY: the buffers hold `count` elements, as the API requires.
        unsafe { bias::after(b, r) }
    })
}

/// MSCCL's algorithm loading, which RCCL 2.27 keeps only as a deprecated entry point that does nothing and
/// succeeds (`src/msccl.cc`).
#[unsafe(no_mangle)]
pub extern "C" fn mscclLoadAlgo(_path: *const c_char, _handle: *mut c_int, _rank: c_int) -> ncclResult_t {
    call("mscclLoadAlgo", || msccl_deprecated("mscclLoadAlgo"))
}

/// MSCCL's algorithm run: deprecated in RCCL 2.27, which does nothing and succeeds.
#[unsafe(no_mangle)]
pub extern "C" fn mscclRunAlgo(
    _sendbuff: *const c_void,
    _sendcounts: *const usize,
    _sdispls: *const usize,
    _recvbuff: *mut c_void,
    _recvcounts: *const usize,
    _rdispls: *const usize,
    _count: usize,
    _datatype: c_int,
    _root: c_int,
    _peer: c_int,
    _op: c_int,
    _handle: c_int,
    _comm: ncclComm_t,
    _stream: Stream,
) -> ncclResult_t {
    call("mscclRunAlgo", || msccl_deprecated("mscclRunAlgo"))
}

/// MSCCL's algorithm unloading: deprecated in RCCL 2.27, which does nothing and succeeds.
#[unsafe(no_mangle)]
pub extern "C" fn mscclUnloadAlgo(_handle: c_int) -> ncclResult_t {
    call("mscclUnloadAlgo", || msccl_deprecated("mscclUnloadAlgo"))
}

/// RCCL's warning for a deprecated MSCCL entry point, once, and its success.
fn msccl_deprecated(name: &str) -> ncclResult_t {
    zlocm_entry::warn_once(&format!("librccl: {name} is deprecated. Function call has no effect."));
    result::SUCCESS
}

/// Makes the library read its debug settings (`NCCL_DEBUG` and the like) again at the next call that logs, as
/// RCCL's does (`src/debug.cc:399-407`): NCCL's function of the same name, which NCCL 2.20 and later export.
#[unsafe(no_mangle)]
pub extern "C" fn ncclResetDebugInit() {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    let _ = call("ncclResetDebugInit", || {
        // SAFETY: NCCL's function of this name takes nothing and returns nothing.
        if let Some(f) = unsafe { nccl_fn::<unsafe extern "C" fn()>(&F, c"ncclResetDebugInit") } {
            // SAFETY: as above.
            unsafe { f() };
        }
        result::SUCCESS
    });
}

/// The rocprofiler-register import marker: the version code RCCL 2.27's returns.
#[unsafe(no_mangle)]
pub extern "C" fn rocprofiler_register_import_rccl() -> u32 {
    0x58b3
}

/// `latency_profiler::CollTrace`'s destructors, which RCCL exports: RCCL makes the object only for
/// `RCCL_LATENCY_PROFILER=1` (`collTraceInit`), zlocm never, so no program holds one to destroy.
#[unsafe(export_name = "_ZN16latency_profiler9CollTraceD1Ev")]
pub extern "C" fn coll_trace_destroy(_this: *mut c_void) {}

#[unsafe(export_name = "_ZN16latency_profiler9CollTraceD2Ev")]
pub extern "C" fn coll_trace_destroy_base(_this: *mut c_void) {}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-rccl/lib.rs"]
mod tests;
