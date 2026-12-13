//! The NVML functions zlocm-smi uses, resolved from `libnvidia-ml.so.1` (which the NVIDIA container runtime puts in
//! every GPU container, as it does libcuda) when a library is initialized. Types follow `nvml.h` of CUDA 13; a
//! function the installed driver lacks is `None` and the queries it answers are unsupported.
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_uint, c_ulong};
use std::sync::OnceLock;

pub type nvmlReturn_t = c_uint;
pub type nvmlDevice_t = *mut std::ffi::c_void;
pub type nvmlEventSet_t = *mut std::ffi::c_void;

pub const SUCCESS: nvmlReturn_t = 0;
pub const ERROR_INVALID_ARGUMENT: nvmlReturn_t = 2;
pub const ERROR_NOT_SUPPORTED: nvmlReturn_t = 3;
pub const ERROR_NO_PERMISSION: nvmlReturn_t = 4;
pub const ERROR_NOT_FOUND: nvmlReturn_t = 6;
pub const ERROR_INSUFFICIENT_SIZE: nvmlReturn_t = 7;
pub const ERROR_TIMEOUT: nvmlReturn_t = 10;
pub const ERROR_FUNCTION_NOT_FOUND: nvmlReturn_t = 13;
pub const ERROR_CORRUPTED_INFOROM: nvmlReturn_t = 14;

/// The GPU CPER filter and opaque continuation cursor in NVML 620's public header.
#[repr(C)]
pub struct CperCursor {
    pub record_types: c_uint,
    pub uuid: [c_char; 80],
    pub handle: u64,
}

#[repr(C)]
pub struct CperRequest {
    pub cursor: CperCursor,
    pub buffer: *mut u8,
    pub buffer_size: c_uint,
}

pub const CPER_ACCESS_TYPE_GPU: c_uint = 1;

/// `nvmlClockType_t`.
pub const CLOCK_GRAPHICS: c_uint = 0;
pub const CLOCK_SM: c_uint = 1;
pub const CLOCK_MEM: c_uint = 2;
pub const CLOCK_VIDEO: c_uint = 3;
/// `nvmlTemperatureThresholds_t`.
pub const TEMP_THRESHOLD_SHUTDOWN: c_uint = 0;
pub const TEMP_THRESHOLD_SLOWDOWN: c_uint = 1;
pub const TEMP_THRESHOLD_MEM_MAX: c_uint = 2;
pub const TEMP_THRESHOLD_GPU_MAX: c_uint = 3;
/// `nvmlGpuP2PCapsIndex_t` and `nvmlGpuP2PStatus_t`.
pub const P2P_CAPS_INDEX_READ: c_uint = 0;
pub const P2P_CAPS_INDEX_WRITE: c_uint = 1;
pub const P2P_CAPS_INDEX_NVLINK: c_uint = 2;
pub const P2P_CAPS_INDEX_ATOMICS: c_uint = 3;
pub const P2P_STATUS_OK: c_uint = 0;
/// `nvmlGpuTopologyLevel_t`.
pub const TOPOLOGY_INTERNAL: c_uint = 0;
pub const TOPOLOGY_SINGLE: c_uint = 10;
pub const TOPOLOGY_MULTIPLE: c_uint = 20;
pub const TOPOLOGY_HOSTBRIDGE: c_uint = 30;
pub const TOPOLOGY_NODE: c_uint = 40;
pub const TOPOLOGY_SYSTEM: c_uint = 50;
/// Event types.
pub const EVENT_TYPE_CLOCK: u64 = 0x10;
pub const EVENT_TYPE_XID_CRITICAL_ERROR: u64 = 0x8;
/// Clock event reasons that are thermal (`nvmlClocksEventReason*`): software thermal, hardware thermal.
pub const CLOCKS_EVENT_THERMAL: u64 = 0x20 | 0x40;
/// `NVML_FI_DEV_MEMORY_TEMP`.
pub const FI_DEV_MEMORY_TEMP: c_uint = 82;
pub const FI_DEV_PCIE_REPLAY_ROLLOVER_COUNTER: c_uint = 95;
pub const FI_DEV_PCIE_L0_TO_RECOVERY_COUNTER: c_uint = 169;
pub const FI_DEV_PCIE_COUNT_NAKS_RECEIVED: c_uint = 174;
pub const FI_DEV_PCIE_COUNT_NAKS_SENT: c_uint = 177;
pub const INFOROM_ECC: c_uint = 1;
pub const NVLINK_MAX_LINKS: c_uint = 18;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PciInfo {
    pub bus_id_legacy: [c_char; 16],
    pub domain: c_uint,
    pub bus: c_uint,
    pub device: c_uint,
    pub pci_device_id: c_uint,
    pub pci_sub_system_id: c_uint,
    pub bus_id: [c_char; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Memory {
    pub total: u64,
    pub free: u64,
    pub used: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Bar1Memory {
    pub total: u64,
    pub free: u64,
    pub used: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Utilization {
    pub gpu: c_uint,
    pub memory: c_uint,
}

/// `nvmlProcessInfo_t` (v2 and v3).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ProcessInfo {
    pub pid: c_uint,
    pub used_gpu_memory: u64,
    pub gpu_instance_id: c_uint,
    pub compute_instance_id: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ProcessUtilizationSample {
    pub pid: c_uint,
    pub time_stamp: u64,
    pub sm_util: c_uint,
    pub mem_util: c_uint,
    pub enc_util: c_uint,
    pub dec_util: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EventData {
    pub device: nvmlDevice_t,
    pub event_type: u64,
    pub event_data: u64,
    pub gpu_instance_id: c_uint,
    pub compute_instance_id: c_uint,
}

/// `nvmlViolationTime_t`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ViolationTime {
    pub reference_time: u64,
    pub violation_time: u64,
}

/// `nvmlPerfPolicyType_t`.
pub const PERF_POLICY_POWER: c_uint = 0;
pub const PERF_POLICY_THERMAL: c_uint = 1;

/// `nvmlFanSpeedInfo_v1_t`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FanSpeedInfo {
    pub version: c_uint,
    pub fan: c_uint,
    pub speed: c_uint,
}

/// `nvmlFieldValue_t`: the value is a union of at most 8 bytes.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FieldValue {
    pub field_id: c_uint,
    pub scope_id: c_uint,
    pub timestamp: i64,
    pub latency_usec: i64,
    pub value_type: c_uint,
    pub nvml_return: nvmlReturn_t,
    pub value: u64,
}

impl FieldValue {
    /// An unsigned integer field. NVML leaves the value undefined when the field reports an error.
    pub fn unsigned(self) -> Option<u64> {
        if self.nvml_return != SUCCESS {
            return None;
        }
        match self.value_type {
            1 => Some(u64::from(self.value as c_uint)),
            2 if size_of::<c_ulong>() == 4 => Some(u64::from(self.value as u32)),
            2 | 3 => Some(self.value),
            6 => Some(u64::from(self.value as u16)),
            _ => None,
        }
    }
}

macro_rules! nvml {
    ($($name:ident($($arg:ty),*);)*) => {
        /// The NVML functions, each `None` when the driver's NVML lacks it.
        pub struct Nvml {
            _lib: libloading::Library,
            $(pub $name: Option<unsafe extern "C" fn($($arg),*) -> nvmlReturn_t>,)*
        }

        impl Nvml {
            fn load() -> Result<Self, String> {
                // SAFETY: loading NVML runs no initializer with preconditions.
                let lib = unsafe { libloading::Library::new("libnvidia-ml.so.1") }.map_err(|e| e.to_string())?;
                Ok(Self {
                    // SAFETY: each symbol has the signature nvml.h declares.
                    $($name: unsafe { lib.get(concat!(stringify!($name), "\0").as_bytes()).ok().map(|s| *s) },)*
                    _lib: lib,
                })
            }
        }
    };
}

nvml! {
    nvmlInit_v2();
    nvmlShutdown();
    nvmlSystemGetDriverVersion(*mut c_char, c_uint);
    nvmlSystemGetCPER_v1(*mut CperRequest);
    nvmlDeviceGetCount_v2(*mut c_uint);
    nvmlDeviceGetHandleByIndex_v2(c_uint, *mut nvmlDevice_t);
    nvmlDeviceGetName(nvmlDevice_t, *mut c_char, c_uint);
    nvmlDeviceGetUUID(nvmlDevice_t, *mut c_char, c_uint);
    nvmlDeviceGetSerial(nvmlDevice_t, *mut c_char, c_uint);
    nvmlDeviceGetVbiosVersion(nvmlDevice_t, *mut c_char, c_uint);
    nvmlDeviceGetInforomVersion(nvmlDevice_t, c_uint, *mut c_char, c_uint);
    nvmlDeviceValidateInforom(nvmlDevice_t);
    nvmlDeviceGetBoardPartNumber(nvmlDevice_t, *mut c_char, c_uint);
    nvmlDeviceGetPciInfo_v3(nvmlDevice_t, *mut PciInfo);
    nvmlDeviceGetMinorNumber(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetMemoryInfo(nvmlDevice_t, *mut Memory);
    nvmlDeviceGetBAR1MemoryInfo(nvmlDevice_t, *mut Bar1Memory);
    nvmlDeviceGetMemoryBusWidth(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetUtilizationRates(nvmlDevice_t, *mut Utilization);
    nvmlDeviceGetEncoderUtilization(nvmlDevice_t, *mut c_uint, *mut c_uint);
    nvmlDeviceGetDecoderUtilization(nvmlDevice_t, *mut c_uint, *mut c_uint);
    nvmlDeviceGetTemperature(nvmlDevice_t, c_uint, *mut c_uint);
    nvmlDeviceGetTemperatureThreshold(nvmlDevice_t, c_uint, *mut c_uint);
    nvmlDeviceGetFieldValues(nvmlDevice_t, std::ffi::c_int, *mut FieldValue);
    nvmlDeviceGetPowerUsage(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetTotalEnergyConsumption(nvmlDevice_t, *mut u64);
    nvmlDeviceGetPowerManagementLimit(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetPowerManagementDefaultLimit(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetPowerManagementLimitConstraints(nvmlDevice_t, *mut c_uint, *mut c_uint);
    nvmlDeviceGetEnforcedPowerLimit(nvmlDevice_t, *mut c_uint);
    nvmlDeviceSetPowerManagementLimit(nvmlDevice_t, c_uint);
    nvmlDeviceGetNumFans(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetFanSpeed_v2(nvmlDevice_t, c_uint, *mut c_uint);
    nvmlDeviceGetFanSpeedRPM(nvmlDevice_t, *mut FanSpeedInfo);
    nvmlDeviceGetMinMaxFanSpeed(nvmlDevice_t, *mut c_uint, *mut c_uint);
    nvmlDeviceSetFanSpeed_v2(nvmlDevice_t, c_uint, c_uint);
    nvmlDeviceSetDefaultFanSpeed_v2(nvmlDevice_t, c_uint);
    nvmlDeviceGetClockInfo(nvmlDevice_t, c_uint, *mut c_uint);
    nvmlDeviceGetMaxClockInfo(nvmlDevice_t, c_uint, *mut c_uint);
    nvmlDeviceGetSupportedMemoryClocks(nvmlDevice_t, *mut c_uint, *mut c_uint);
    nvmlDeviceGetSupportedGraphicsClocks(nvmlDevice_t, c_uint, *mut c_uint, *mut c_uint);
    nvmlDeviceSetGpuLockedClocks(nvmlDevice_t, c_uint, c_uint);
    nvmlDeviceResetGpuLockedClocks(nvmlDevice_t);
    nvmlDeviceSetMemoryLockedClocks(nvmlDevice_t, c_uint, c_uint);
    nvmlDeviceResetMemoryLockedClocks(nvmlDevice_t);
    nvmlDeviceGetCurrentClocksEventReasons(nvmlDevice_t, *mut u64);
    nvmlDeviceGetPerformanceState(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetViolationStatus(nvmlDevice_t, c_uint, *mut ViolationTime);
    nvmlDeviceGetCurrPcieLinkGeneration(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetCurrPcieLinkWidth(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetMaxPcieLinkGeneration(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetMaxPcieLinkWidth(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetPcieThroughput(nvmlDevice_t, c_uint, *mut c_uint);
    nvmlDeviceGetPcieReplayCounter(nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetEccMode(nvmlDevice_t, *mut c_uint, *mut c_uint);
    nvmlDeviceGetTotalEccErrors(nvmlDevice_t, c_uint, c_uint, *mut u64);
    nvmlDeviceGetRetiredPages(nvmlDevice_t, c_uint, *mut c_uint, *mut u64);
    nvmlDeviceGetComputeRunningProcesses_v3(nvmlDevice_t, *mut c_uint, *mut ProcessInfo);
    nvmlDeviceGetGraphicsRunningProcesses_v3(nvmlDevice_t, *mut c_uint, *mut ProcessInfo);
    nvmlDeviceGetProcessUtilization(nvmlDevice_t, *mut ProcessUtilizationSample, *mut c_uint, u64);
    nvmlDeviceGetTopologyCommonAncestor(nvmlDevice_t, nvmlDevice_t, *mut c_uint);
    nvmlDeviceGetP2PStatus(nvmlDevice_t, nvmlDevice_t, c_uint, *mut c_uint);
    nvmlDeviceGetNvLinkState(nvmlDevice_t, c_uint, *mut c_uint);
    nvmlDeviceGetNvLinkVersion(nvmlDevice_t, c_uint, *mut c_uint);
    nvmlDeviceGetNvLinkRemotePciInfo_v2(nvmlDevice_t, c_uint, *mut PciInfo);
    nvmlDeviceGetCpuAffinityWithinScope(nvmlDevice_t, c_uint, *mut c_ulong, c_uint);
    nvmlDeviceGetVirtualizationMode(nvmlDevice_t, *mut c_uint);
    nvmlEventSetCreate(*mut nvmlEventSet_t);
    nvmlEventSetFree(nvmlEventSet_t);
    nvmlDeviceRegisterEvents(nvmlDevice_t, u64, nvmlEventSet_t);
    nvmlEventSetWait_v2(nvmlEventSet_t, *mut EventData, c_uint);
}

/// NVML, loaded once; `Err` says why it could not be.
pub fn nvml() -> Result<&'static Nvml, &'static str> {
    static N: OnceLock<Result<Nvml, String>> = OnceLock::new();
    N.get_or_init(Nvml::load).as_ref().map_err(String::as_str)
}

/// Calls the NVML function `$f` with `$args`: `Err(ERROR_FUNCTION_NOT_FOUND)` when NVML lacks it, the error NVML
/// returns otherwise.
/// The arguments are evaluated inside the call's `unsafe` block; they are plain values and pointers.
#[macro_export]
macro_rules! nv {
    ($f:ident($($a:expr),* $(,)?)) => {{
        match $crate::nvml::nvml().ok().and_then(|n| n.$f) {
            None => Err($crate::nvml::ERROR_FUNCTION_NOT_FOUND),
            // SAFETY: the arguments are valid for the call (nvml.h).
            #[allow(clippy::macro_metavars_in_unsafe)]
            Some(f) => match unsafe { f($($a),*) } {
                $crate::nvml::SUCCESS => Ok(()),
                e => Err(e),
            },
        }
    }};
}

/// An NVML string query into a buffer of `n` bytes.
pub fn string(f: impl FnOnce(*mut c_char, c_uint) -> Result<(), nvmlReturn_t>) -> Result<String, nvmlReturn_t> {
    let mut buf = [0 as c_char; 256];
    f(buf.as_mut_ptr(), buf.len() as c_uint)?;
    let bytes: Vec<u8> = buf.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
