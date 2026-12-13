//! Host-only RCCL compatibility entry points.

use super::*;
use std::ptr::null_mut;

#[unsafe(no_mangle)]
extern "C" fn zlocm_rccl_host_call(
    name: *const c_char,
    callback: unsafe extern "C" fn(*mut c_void) -> ncclResult_t,
    data: *mut c_void,
) -> ncclResult_t {
    // SAFETY: the C++ bridge supplies a static name and the callback's address and data.
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    call(&name, || unsafe { callback(data) })
}

#[unsafe(no_mangle)]
extern "C" fn zlocm_rccl_host_warning(message: *const c_char) {
    call("rcclCheckRomeTopoModelIdxConsensus", || {
        // SAFETY: the C++ bridge supplies a NUL-terminated message for this call.
        let message = unsafe { CStr::from_ptr(message) }.to_string_lossy();
        zlocm_entry::warn_once(&message);
        result::SUCCESS
    });
}

macro_rules! legacy_param {
    ($name:ident, $symbol:literal, $key:literal, $default:literal) => {
        #[unsafe(export_name = $symbol)]
        pub extern "C" fn $name() -> i64 {
            static CACHE: OnceLock<i64> = OnceLock::new();
            zlocm_entry::call::<Rccl, _>(stringify!($name), || crate::params::legacy_integer($key, $default, &CACHE))
        }
    };
}

legacy_param!(rcclParamDdaEnable, "_Z18rcclParamDdaEnablev", c"RCCL_DDA_ENABLE", 1);
legacy_param!(rcclParamDdaThreshold, "_Z21rcclParamDdaThresholdv", c"RCCL_DDA_THRESHOLD", 67_108_864);
legacy_param!(rcclParamAlltoAllPivotEnable, "_Z28rcclParamAlltoAllPivotEnablev", c"RCCL_ALL_TO_ALL_PIVOT_ENABLE", 0);

// Only the vendor communicator can be eligible for DDA. NCCL communicators use the equivalent public collective.
macro_rules! dda_eligible {
    ($trace:ident, $export:literal, ($($arg:ident: $ty:ty),*)) => {
        zlocm_entry::call::<Rccl, _>(stringify!($trace), || {
            static F: OnceLock<Option<usize>> = OnceLock::new();
            if !use_rocm() {
                return false;
            }
            let name = CStr::from_bytes_with_nul(concat!($export, "\0").as_bytes()).unwrap();
            // SAFETY: the vendor symbol uses the pinned C++ signature and the caller's live buffers and communicator.
            unsafe { nccl_fn::<unsafe extern "C" fn($($ty),*) -> bool>(&F, name).is_some_and(|f| f($($arg),*)) }
        })
    };
}

macro_rules! dda_collective {
    ($name:ident, $export:literal, $eligible:ident, $eligible_export:literal, $collective:ident) => {
        #[unsafe(export_name = $eligible_export)]
        pub extern "C" fn $eligible(
            comm: ncclComm_t,
            send: *const c_void,
            recv: *mut c_void,
            count: usize,
            datatype: c_int,
        ) -> bool {
            dda_eligible!($eligible, $eligible_export, (comm: ncclComm_t, send: *const c_void, recv: *mut c_void,
                count: usize, datatype: c_int))
        }

        #[unsafe(export_name = $export)]
        pub unsafe extern "C" fn $name(
            send: *const c_void,
            recv: *mut c_void,
            count: usize,
            datatype: c_int,
            comm: ncclComm_t,
            stream: Stream,
        ) -> ncclResult_t {
            call(stringify!($name), || {
                rocm_call!(@symbol concat!($export, "\0").as_bytes(), send, recv, count, datatype, comm, stream);
                // SAFETY: the entry point has the same buffers and ordering as this collective.
                unsafe { $collective(send, recv, count, datatype, comm, stream) }
            })
        }
    };
}

macro_rules! dda_reduction {
    ($name:ident, $export:literal, $eligible:ident, $eligible_export:literal, $collective:ident) => {
        #[unsafe(export_name = $eligible_export)]
        pub extern "C" fn $eligible(
            comm: ncclComm_t,
            send: *const c_void,
            recv: *mut c_void,
            count: usize,
            datatype: c_int,
            op: c_int,
        ) -> bool {
            dda_eligible!($eligible, $eligible_export, (comm: ncclComm_t, send: *const c_void, recv: *mut c_void,
                count: usize, datatype: c_int, op: c_int))
        }

        #[unsafe(export_name = $export)]
        pub unsafe extern "C" fn $name(
            send: *const c_void,
            recv: *mut c_void,
            count: usize,
            datatype: c_int,
            op: c_int,
            comm: ncclComm_t,
            stream: Stream,
        ) -> ncclResult_t {
            call(stringify!($name), || {
                rocm_call!(@symbol concat!($export, "\0").as_bytes(), send, recv, count, datatype, op, comm, stream);
                if !matches!(datatype, 6 | 7 | 9) {
                    return result::INVALID_ARGUMENT;
                }
                // SAFETY: RCCL's DDA kernels always sum. The fallback has the same buffers and ordering.
                unsafe { $collective(send, recv, count, datatype, 0, comm, stream) }
            })
        }
    };
}

dda_collective!(
    ncclAllToAllDdaIpc,
    "_Z18ncclAllToAllDdaIpcPKvPvm14ncclDataType_tP8ncclCommP12ihipStream_t",
    ncclAllToAllDdaIpcEligible,
    "_Z26ncclAllToAllDdaIpcEligibleP8ncclCommPKvPvm14ncclDataType_t",
    ncclAllToAll
);
dda_collective!(
    ncclAllGatherDdaIpc,
    "_Z19ncclAllGatherDdaIpcPKvPvm14ncclDataType_tP8ncclCommP12ihipStream_t",
    ncclAllGatherDdaIpcEligible,
    "_Z27ncclAllGatherDdaIpcEligibleP8ncclCommPKvPvm14ncclDataType_t",
    ncclAllGather
);
dda_reduction!(
    ncclAllReduceDdaIpc,
    "_Z19ncclAllReduceDdaIpcPKvPvm14ncclDataType_t11ncclRedOp_tP8ncclCommP12ihipStream_t",
    ncclAllReduceDdaIpcEligible,
    "_Z27ncclAllReduceDdaIpcEligibleP8ncclCommPKvPvm14ncclDataType_t11ncclRedOp_t",
    ncclAllReduce
);
dda_reduction!(
    ncclReduceScatterDdaIpc,
    "_Z23ncclReduceScatterDdaIpcPKvPvm14ncclDataType_t11ncclRedOp_tP8ncclCommP12ihipStream_t",
    ncclReduceScatterDdaIpcEligible,
    "_Z31ncclReduceScatterDdaIpcEligibleP8ncclCommPKvPvm14ncclDataType_t11ncclRedOp_t",
    ncclReduceScatter
);

/// The symmetric kernel selector can only report an AMD scheduler's kernels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rcclSymKGetInfo(
    comm: ncclComm_t,
    collective: c_int,
    count: u64,
    datatype: c_int,
    op: c_int,
    algorithm: *mut c_int,
    protocol: *mut c_int,
    channels: *mut c_int,
) -> ncclResult_t {
    // RCCL reports InvalidArgument and leaves the outputs unchanged when no AMD kernel is available.
    // Communicators created by this library belong to NCCL, which has a separate scheduler.
    call("rcclSymKGetInfo", || {
        rocm_call!(rcclSymKGetInfo(comm, collective, count, datatype, op, algorithm, protocol, channels));
        result::INVALID_ARGUMENT
    })
}

/// Single-rank reductions that only copy data use the caller's stream and CUDA context.
pub(crate) unsafe fn copy_on_stream(
    dst: *mut c_void,
    src: *const c_void,
    bytes: usize,
    stream: Stream,
) -> ncclResult_t {
    let Ok(d) = zlocm_cuda::driver() else { return result::SYSTEM_ERROR };
    let ctx = match bias::context_of(stream) {
        Ok(ctx) => ctx,
        Err(status) => return status,
    };
    // SAFETY: CUDA owns the stream and context, and both buffers hold bytes on its device.
    unsafe {
        if (d.cuCtxPushCurrent_v2)(ctx) != 0 {
            return result::INTERNAL_ERROR;
        }
        let status = (d.cuMemcpyAsync)(dst as u64, src as u64, bytes, stream);
        let mut popped = null_mut();
        let restored = (d.cuCtxPopCurrent_v2)(&mut popped);
        if status == 0 && restored == 0 { result::SUCCESS } else { result::UNHANDLED_CUDA_ERROR }
    }
}
