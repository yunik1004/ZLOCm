//! RCCL 7.14.1 host entry points. Parameter handles stay in the loaded NCCL's registry.

use super::*;

impl zlocm_entry::Ret<Rccl> for *const c_char {
    fn unimplemented() -> Self {
        c"Unknown".as_ptr()
    }
}

macro_rules! enum_name {
    ($symbol:literal, $name:ident, $fallback:literal, [$($value:expr),+]) => {
        #[unsafe(export_name = $symbol)]
        pub extern "C" fn $name(value: c_int) -> *const c_char {
            const NAMES: &[&std::ffi::CStr] = &[$($value),+];
            zlocm_entry::call::<Rccl, _>(stringify!($name), || {
                NAMES.get(value as usize).copied().unwrap_or($fallback).as_ptr()
            })
        }
    };
}

enum_name!(
    "_Z16ncclAlgoToStringi",
    ncclAlgoToString,
    c"Unknown",
    [c"TREE", c"RING", c"COLLNET_DIRECT", c"COLLNET_CHAIN", c"NVLS", c"NVLS_TREE", c"PAT"]
);
enum_name!(
    "_Z16ncclFuncToString10ncclFunc_t",
    ncclFuncToString,
    c"Invalid",
    [
        c"Broadcast",
        c"Reduce",
        c"AllGather",
        c"ReduceScatter",
        c"AllReduce",
        c"SendRecv",
        c"Send",
        c"Recv",
        c"AlltoAll",
        c"Scatter",
        c"Gather",
        c"Invalid",
        c"Invalid",
        c"Invalid",
        c"Invalid",
        c"PutSignal",
        c"Signal",
        c"WaitSignal"
    ]
);
enum_name!("_Z17ncclProtoToStringi", ncclProtoToString, c"Unknown", [c"LL", c"LL128", c"SIMPLE"]);
enum_name!(
    "_Z20ncclDatatypeToString14ncclDataType_t",
    ncclDatatypeToString,
    c"Unknown",
    [
        c"ncclInt8",
        c"Unknown",
        c"ncclInt32",
        c"ncclUint32",
        c"ncclInt64",
        c"ncclUint64",
        c"ncclFloat16",
        c"ncclFloat32",
        c"ncclFloat64",
        c"ncclBfloat16",
        c"ncclFloat8e4m3",
        c"ncclFloat8e5m2"
    ]
);
enum_name!(
    "_Z20ncclDevRedOpToString14ncclDevRedOp_t",
    ncclDevRedOpToString,
    c"Unknown",
    [c"Sum", c"Prod", c"MinMax", c"PreMulSum", c"SumPostDiv"]
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommRevoke(comm: ncclComm_t, flags: c_int) -> ncclResult_t {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommRevoke", || {
        rocm_call!(ncclCommRevoke(comm, flags));
        // SAFETY: the native and RCCL signatures are identical and `comm` is an NCCL communicator.
        let Some(f) =
            (unsafe { nccl_fn::<unsafe extern "C" fn(ncclComm_t, c_int) -> ncclResult_t>(&F, c"ncclCommRevoke") })
        else {
            return result::INVALID_USAGE;
        };
        let status = from_nccl(unsafe { f(comm, flags) });
        if matches!(status, result::SUCCESS | result::IN_PROGRESS) {
            bias::forget(comm);
        }
        status
    })
}

#[repr(C)]
pub struct CommProperties {
    size: usize,
    magic: u32,
    version: u32,
    rank: c_int,
    ranks: c_int,
    device: c_int,
    nvml_device: c_int,
    device_api: bool,
    multimem: bool,
    gin_type: c_int,
    lsa_teams: c_int,
    host_rma: bool,
    railed_gin_type: c_int,
}

/// Query the native communicator with the shared v2.30 properties layout. Device-side RCCL objects require
/// AMD kernel resources and are unavailable in ZLOCm.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclCommQueryProperties(comm: ncclComm_t, props: *mut CommProperties) -> ncclResult_t {
    const MAGIC: u32 = 0xcafebeef;
    static F: OnceLock<Option<usize>> = OnceLock::new();
    call("ncclCommQueryProperties", || {
        rocm_call!(ncclCommQueryProperties(comm, props));
        if props.is_null() || comm.is_null() {
            return result::INVALID_ARGUMENT;
        }
        // SAFETY: the ABI requires the header fields even when the size is too small for the full layout.
        let (size, magic, version) = unsafe { ((*props).size, (*props).magic, (*props).version) };
        if size < size_of::<CommProperties>() || magic != MAGIC {
            return result::INVALID_USAGE;
        }
        // SAFETY: NCCL uses the v2.30 property layout selected by the version below.
        let Some(f) = (unsafe {
            nccl_fn::<unsafe extern "C" fn(ncclComm_t, *mut CommProperties) -> ncclResult_t>(
                &F,
                c"ncclCommQueryProperties",
            )
        }) else {
            return result::INVALID_USAGE;
        };
        let mut native = CommProperties {
            size: size_of::<CommProperties>(),
            magic: MAGIC,
            version: 23007,
            rank: 0,
            ranks: 0,
            device: 0,
            nvml_device: 0,
            device_api: false,
            multimem: false,
            gin_type: 0,
            lsa_teams: 0,
            host_rma: false,
            railed_gin_type: 0,
        };
        let s = from_nccl(unsafe { f(comm, &mut native) });
        if s == result::SUCCESS {
            native.size = size;
            native.version = version;
            native.device_api = false;
            native.multimem = false;
            native.gin_type = 0;
            native.railed_gin_type = 0;
            // ZLOCm's RCCL windows are null, so they cannot be used for host RMA.
            native.host_rma = false;
            // SAFETY: the header describes a caller-provided buffer for this version of the properties.
            unsafe { props.write(native) };
        }
        s
    })
}

/// RCCL and NCCL's host rank team value.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Team {
    ranks: c_int,
    rank: c_int,
    stride: c_int,
}

const NO_TEAM: Team = Team { ranks: 0, rank: -1, stride: 0 };

macro_rules! host_values {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $ret:ty, $default:expr;)*) => {$ (
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> $ret {
            static F: OnceLock<Option<usize>> = OnceLock::new();
            let mut value = $default;
            let _ = call(stringify!($name), || {
                let name = CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()).unwrap();
                // SAFETY: these host helpers have the same argument and return layouts in both headers.
                let Some(f) = (unsafe { nccl_fn::<unsafe extern "C" fn($($ty),*) -> $ret>(&F, name) }) else {
                    return result::INVALID_USAGE;
                };
                value = unsafe { f($($arg),*) };
                result::SUCCESS
            });
            value
        }
    )*};
}

host_values! {
    ncclTeamWorld(comm: ncclComm_t) -> Team, NO_TEAM;
    ncclTeamLsa(comm: ncclComm_t) -> Team, NO_TEAM;
    ncclTeamRail(comm: ncclComm_t) -> Team, NO_TEAM;
    ncclTeamRankToLsa(comm: ncclComm_t, team: Team, rank: c_int) -> c_int, -1;
    ncclTeamRankToWorld(comm: ncclComm_t, team: Team, rank: c_int) -> c_int, -1;
    ncclLLA2ACalcSlots(max_elts: c_int, max_elt_size: c_int) -> c_int, 0;
}

#[unsafe(no_mangle)]
pub extern "C" fn ncclResetDebugInitInternal() {
    // The public wrapper performs the same native reset.
    ncclResetDebugInit();
}

#[repr(C)]
pub struct MultimemHandle {
    base: *mut c_void,
}

// Device resources use the original RCCL layouts and communicator.
macro_rules! device_apis {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {$ (
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> ncclResult_t {
            call(stringify!($name), || {
                rocm_call!($name($($arg),*));
                result::INVALID_USAGE
            })
        }
    )*};
}

device_apis! {
    ncclDevCommCreate(comm: ncclComm_t, requirements: *const c_void, dev_comm: *mut c_void);
    ncclDevCommDestroy(comm: ncclComm_t, dev_comm: *const c_void);
    ncclGetLsaDevicePointer(window: *mut c_void, offset: usize, rank: c_int, ptr: *mut *mut c_void);
    ncclGetLsaMultimemDevicePointer(window: *mut c_void, offset: usize, ptr: *mut *mut c_void);
    ncclGetMultimemDevicePointer(window: *mut c_void, offset: usize, handle: MultimemHandle, ptr: *mut *mut c_void);
    ncclGetPeerDevicePointer(window: *mut c_void, offset: usize, peer: c_int, ptr: *mut *mut c_void);
    ncclGinBarrierCreateRequirement(comm: ncclComm_t, team: Team, barriers: c_int, handle: *mut c_void, req: *mut c_void);
    ncclGinInboxA2ACreateRequirement(team: Team, blocks: c_int, log_size: c_int, handle: *mut c_void, req: *mut c_void);
    ncclGinOutboxCreateRequirement(blocks: c_int, log_size: c_int, handle: *mut c_void, req: *mut c_void);
    ncclLsaBarrierCreateRequirement(team: Team, barriers: c_int, handle: *mut c_void, req: *mut c_void);
    ncclLLA2ACreateRequirement(blocks: c_int, slots: c_int, handle: *mut c_void, req: *mut c_void);
}

// RCCL's out-of-line profiling implementations use the same call contracts as its public collectives.
macro_rules! collective_aliases {
    ($($symbol:literal: $alias:ident => $public:ident($($arg:ident: $ty:ty),*);)*) => {$ (
        #[unsafe(export_name = $symbol)]
        pub unsafe extern "C" fn $alias($($arg: $ty),*) -> ncclResult_t {
            // SAFETY: this alias takes the same arguments as the public entry point.
            unsafe { $public($($arg),*) }
        }
    )*};
}

collective_aliases! {
    "_Z13ncclRecv_implPvm14ncclDataType_tiP8ncclCommP12ihipStream_t": recv => ncclRecv(
        recv: *mut c_void, n: usize, t: c_int, peer: c_int, comm: ncclComm_t, stream: Stream);
    "_Z13ncclSend_implPKvm14ncclDataType_tiP8ncclCommP12ihipStream_t": send => ncclSend(
        send: *const c_void, n: usize, t: c_int, peer: c_int, comm: ncclComm_t, stream: Stream);
    "_Z15ncclGather_implPKvPvm14ncclDataType_tiP8ncclCommP12ihipStream_t": gather => ncclGather(
        send: *const c_void, recv: *mut c_void, n: usize, t: c_int, root: c_int, comm: ncclComm_t, stream: Stream);
    "_Z15ncclReduce_implPKvPvm14ncclDataType_t11ncclRedOp_tiP8ncclCommP12ihipStream_t": reduce => ncclReduce(
        send: *const c_void, recv: *mut c_void, n: usize, t: c_int, op: c_int, root: c_int, comm: ncclComm_t,
        stream: Stream);
    "_Z15ncclSignal_impliiijP8ncclCommP12ihipStream_t": signal => ncclSignal(
        peer: c_int, signal: c_int, context: c_int, flags: u32, comm: ncclComm_t, stream: Stream);
    "_Z16ncclScatter_implPKvPvm14ncclDataType_tiP8ncclCommP12ihipStream_t": scatter => ncclScatter(
        send: *const c_void, recv: *mut c_void, n: usize, t: c_int, root: c_int, comm: ncclComm_t, stream: Stream);
    "_Z17ncclAlltoAll_implPKvPvm14ncclDataType_tP8ncclCommP12ihipStream_t": alltoall => ncclAlltoAll(
        send: *const c_void, recv: *mut c_void, n: usize, t: c_int, comm: ncclComm_t, stream: Stream);
    "_Z18ncclAllGather_implPKvPvm14ncclDataType_tP8ncclCommP12ihipStream_t": allgather => ncclAllGather(
        send: *const c_void, recv: *mut c_void, n: usize, t: c_int, comm: ncclComm_t, stream: Stream);
    "_Z18ncclAllReduce_implPKvPvm14ncclDataType_t11ncclRedOp_tP8ncclCommP12ihipStream_t": allreduce => ncclAllReduce(
        send: *const c_void, recv: *mut c_void, n: usize, t: c_int, op: c_int, comm: ncclComm_t, stream: Stream);
    "_Z18ncclAlltoAllv_implPKvPKmS2_PvS2_S2_14ncclDataType_tP8ncclCommP12ihipStream_t": alltoallv => ncclAlltoAllv(
        send: *const c_void, ns: *const usize, ds: *const usize, recv: *mut c_void, nr: *const usize, dr: *const usize,
        t: c_int, comm: ncclComm_t, stream: Stream);
    "_Z18ncclBroadcast_implPKvPvm14ncclDataType_tiP8ncclCommP12ihipStream_t": broadcast => ncclBroadcast(
        send: *const c_void, recv: *mut c_void, n: usize, t: c_int, root: c_int, comm: ncclComm_t, stream: Stream);
    "_Z18ncclPutSignal_implPKvm14ncclDataType_tiP17ncclWindow_vidmemmiijP8ncclCommP12ihipStream_t": put_signal => ncclPutSignal(
        send: *const c_void, n: usize, t: c_int, peer: c_int, win: *mut c_void, offset: usize, signal: c_int,
        context: c_int, flags: u32, comm: ncclComm_t, stream: Stream);
    "_Z19ncclWaitSignal_impliP20ncclWaitSignalDesc_tP8ncclCommP12ihipStream_t": wait_signal => ncclWaitSignal(
        n: c_int, desc: *mut c_void, comm: ncclComm_t, stream: Stream);
    "_Z22ncclReduceScatter_implPKvPvm14ncclDataType_t11ncclRedOp_tP8ncclCommP12ihipStream_t": reducescatter => ncclReduceScatter(
        send: *const c_void, recv: *mut c_void, n: usize, t: c_int, op: c_int, comm: ncclComm_t, stream: Stream);
    "_Z26ncclAllReduceWithBias_implPKvPvm14ncclDataType_t11ncclRedOp_tP8ncclCommP12ihipStream_tS0_": allreduce_bias => ncclAllReduceWithBias(
        send: *const c_void, recv: *mut c_void, n: usize, t: c_int, op: c_int, comm: ncclComm_t, stream: Stream,
        bias: *const c_void);
}
