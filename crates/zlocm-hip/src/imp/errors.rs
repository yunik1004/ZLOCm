//! `hipError_t` names, generated from the HIP declarations.

use zlocm_hip_sys::*;

zlocm_hip_macros::hip_error_names!();

/// The description of `e`, as CLR's `ihipGetErrorString` (hipamd/src/hip_error.cpp) gives it: "unknown error" for
/// `hipErrorUnknown` and for codes it does not know.
pub fn error_string(e: hipError_t) -> &'static std::ffi::CStr {
    #[allow(non_upper_case_globals)]
    match e {
        hipSuccess => c"no error",
        hipErrorInvalidValue => c"invalid argument",
        hipErrorOutOfMemory => c"out of memory",
        hipErrorNotInitialized => c"initialization error",
        hipErrorDeinitialized => c"driver shutting down",
        hipErrorProfilerDisabled => c"profiler disabled while using external profiling tool",
        hipErrorProfilerNotInitialized => c"profiler is not initialized",
        hipErrorProfilerAlreadyStarted => c"profiler already started",
        hipErrorProfilerAlreadyStopped => c"profiler already stopped",
        hipErrorInvalidConfiguration => c"invalid configuration argument",
        hipErrorInvalidPitchValue => c"invalid pitch argument",
        hipErrorInvalidSymbol => c"invalid device symbol",
        hipErrorInvalidDevicePointer => c"invalid device pointer",
        hipErrorInvalidMemcpyDirection => c"invalid copy direction for memcpy",
        hipErrorInsufficientDriver => c"driver version is insufficient for runtime version",
        hipErrorMissingConfiguration => c"__global__ function call is not configured",
        hipErrorPriorLaunchFailure => c"unspecified launch failure in prior launch",
        hipErrorInvalidDeviceFunction => c"invalid device function",
        hipErrorNoDevice => c"no ROCm-capable device is detected",
        hipErrorInvalidDevice => c"invalid device ordinal",
        hipErrorInvalidImage => c"device kernel image is invalid",
        hipErrorInvalidContext => c"invalid device context",
        hipErrorContextAlreadyCurrent => c"context is already current context",
        hipErrorMapFailed => c"mapping of buffer object failed",
        hipErrorUnmapFailed => c"unmapping of buffer object failed",
        hipErrorArrayIsMapped => c"array is mapped",
        hipErrorAlreadyMapped => c"resource already mapped",
        hipErrorNoBinaryForGpu => c"no kernel image is available for execution on the device",
        hipErrorAlreadyAcquired => c"resource already acquired",
        hipErrorNotMapped => c"resource not mapped",
        hipErrorNotMappedAsArray => c"resource not mapped as array",
        hipErrorNotMappedAsPointer => c"resource not mapped as pointer",
        hipErrorECCNotCorrectable => c"uncorrectable ECC error encountered",
        hipErrorUnsupportedLimit => c"limit is not supported on this architecture",
        hipErrorContextAlreadyInUse => c"exclusive-thread device already in use by a different thread",
        hipErrorPeerAccessUnsupported => c"peer access is not supported between these two devices",
        hipErrorInvalidKernelFile => c"invalid kernel file",
        hipErrorInvalidGraphicsContext => c"invalid OpenGL or DirectX context",
        hipErrorInvalidSource => c"device kernel image is invalid",
        hipErrorFileNotFound => c"file not found",
        hipErrorSharedObjectSymbolNotFound => c"shared object symbol not found",
        hipErrorSharedObjectInitFailed => c"shared object initialization failed",
        hipErrorOperatingSystem => c"OS call failed or operation not supported on this OS",
        hipErrorInvalidHandle => c"invalid resource handle",
        hipErrorIllegalState => c"the operation cannot be performed in the present state",
        hipErrorNotFound => c"named symbol not found",
        hipErrorNotReady => c"device not ready",
        hipErrorIllegalAddress => c"an illegal memory access was encountered",
        hipErrorLaunchOutOfResources => c"too many resources requested for launch",
        hipErrorLaunchTimeOut => c"the launch timed out and was terminated",
        hipErrorPeerAccessAlreadyEnabled => c"peer access is already enabled",
        hipErrorPeerAccessNotEnabled => c"peer access has not been enabled",
        hipErrorSetOnActiveProcess => c"cannot set while device is active in this process",
        hipErrorContextIsDestroyed => c"context is destroyed",
        hipErrorAssert => c"device-side assert triggered",
        hipErrorHostMemoryAlreadyRegistered => c"part or all of the requested memory range is already mapped",
        hipErrorHostMemoryNotRegistered => c"pointer does not correspond to a registered memory region",
        hipErrorLaunchFailure => c"unspecified launch failure",
        hipErrorCooperativeLaunchTooLarge => c"too many blocks in cooperative launch",
        hipErrorNotSupported => c"operation not supported",
        hipErrorStreamCaptureUnsupported => c"operation not permitted when stream is capturing",
        hipErrorStreamCaptureInvalidated => c"operation failed due to a previous error during capture",
        hipErrorStreamCaptureMerge => c"operation would result in a merge of separate capture sequences",
        hipErrorStreamCaptureUnmatched => c"capture was not ended in the same stream as it began",
        hipErrorStreamCaptureUnjoined => c"capturing stream has unjoined work",
        hipErrorStreamCaptureIsolation => c"dependency created on uncaptured work in another stream",
        hipErrorStreamCaptureImplicit => {
            c"operation would make the legacy stream depend on a capturing blocking stream"
        }
        hipErrorCapturedEvent => c"operation not permitted on an event last recorded in a capturing stream",
        hipErrorStreamCaptureWrongThread => c"attempt to terminate a thread-local capture sequence from another thread",
        hipErrorGraphExecUpdateFailure | hipErrorInvalidChannelDescriptor => {
            c"invalid resource description of texture passed to the api"
        }
        hipErrorInvalidTexture => c"invalid texture object passed to the api",
        hipErrorRuntimeMemory => c"runtime memory call returned error",
        hipErrorRuntimeOther => c"runtime call other than memory returned error",
        _ => c"unknown error",
    }
}
