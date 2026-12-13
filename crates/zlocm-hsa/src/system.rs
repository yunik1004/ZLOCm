//! The system: initialization, system information, status strings, extensions and their function tables, system
//! event handlers (ROCr's `hsa.cpp` and `Runtime::GetSystemInfo`).

use crate::runtime::{self, Kind, agent, bad_ptr, is_open, topology};
use std::ffi::{c_char, c_void};
use std::sync::Mutex;
use zlocm_hsa_sys::*;

pub fn hsa_init() -> hsa_status_t {
    runtime::acquire()
}

pub fn hsa_shut_down() -> hsa_status_t {
    is_open!();
    runtime::release()
}

/// `os::ReadSystemClock`: `CLOCK_BOOTTIME` in nanoseconds (its resolution is a nanosecond on Linux).
pub fn system_clock() -> u64 {
    let mut ts = libc_timespec::default();
    // SAFETY: a valid timespec to write.
    unsafe { clock_gettime(CLOCK_BOOTTIME, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

/// `os::SystemClockFrequency`: one tick of `system_clock` a resolution of `CLOCK_BOOTTIME`.
pub fn system_clock_frequency() -> u64 {
    let mut ts = libc_timespec::default();
    // SAFETY: a valid timespec to write.
    unsafe { clock_getres(CLOCK_BOOTTIME, &mut ts) };
    let period = (ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64).max(1);
    1_000_000_000 / period
}

#[repr(C)]
#[derive(Default)]
struct libc_timespec {
    tv_sec: i64,
    tv_nsec: i64,
}
const CLOCK_BOOTTIME: i32 = 7;
unsafe extern "C" {
    fn clock_gettime(clock: i32, ts: *mut libc_timespec) -> i32;
    fn clock_getres(clock: i32, ts: *mut libc_timespec) -> i32;
}

/// ROCr 7.2.4's build id (`HSA_AMD_SYSTEM_INFO_BUILD_VERSION`), quoted as ROCr's `STRING(ROCR_BUILD_ID)` gives it.
const BUILD_ID: &str = "\"1.18.0-rocm-rel-7.2-93-97f5574fe2\"\0";

/// Sets the extension bits ROCr sets (`HSA_SYSTEM_INFO_EXTENSIONS`, and a GPU's `HSA_AGENT_INFO_EXTENSIONS` with
/// PC sampling): images, the AMD profiler, AQL profile when its library is found.
pub fn extension_bits(value: *mut c_void, pc_sampling: bool) {
    // SAFETY: the caller's 128-byte buffer.
    let bits = unsafe { std::slice::from_raw_parts_mut(value.cast::<u8>(), 128) };
    bits.fill(0);
    let mut set = |bit: u32| bits[bit as usize / 8] |= 1 << (bit % 8);
    set(HSA_EXTENSION_IMAGES);
    if pc_sampling {
        set(HSA_EXTENSION_AMD_PC_SAMPLING);
    }
    if aqlprofile().is_some() {
        set(HSA_EXTENSION_AMD_AQLPROFILE);
    }
    set(HSA_EXTENSION_AMD_PROFILER);
}

pub unsafe fn hsa_system_get_info(attribute: hsa_system_info_t, value: *mut c_void) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    // SAFETY: `value` points at the attribute's type, as the caller passes it.
    unsafe {
        match attribute {
            HSA_SYSTEM_INFO_VERSION_MAJOR => *value.cast::<u16>() = 1,
            HSA_SYSTEM_INFO_VERSION_MINOR => *value.cast::<u16>() = 1,
            HSA_SYSTEM_INFO_TIMESTAMP => *value.cast::<u64>() = system_clock(),
            HSA_SYSTEM_INFO_TIMESTAMP_FREQUENCY => *value.cast::<u64>() = system_clock_frequency(),
            HSA_SYSTEM_INFO_SIGNAL_MAX_WAIT => *value.cast::<u64>() = u64::MAX,
            HSA_SYSTEM_INFO_ENDIANNESS => *value.cast::<hsa_endianness_t>() = HSA_ENDIANNESS_LITTLE,
            HSA_SYSTEM_INFO_MACHINE_MODEL => *value.cast::<hsa_machine_model_t>() = HSA_MACHINE_MODEL_LARGE,
            HSA_SYSTEM_INFO_EXTENSIONS => extension_bits(
                value,
                crate::pc_sampling::available()
                    && topology().is_ok_and(|t| t.agents.iter().any(|a| a.kind != Kind::Cpu)),
            ),
            HSA_AMD_SYSTEM_INFO_BUILD_VERSION => *value.cast::<*const c_char>() = BUILD_ID.as_ptr().cast(),
            // CUDA managed memory: every GPU of the topology has it.
            HSA_AMD_SYSTEM_INFO_SVM_SUPPORTED => {
                *value.cast::<bool>() =
                    topology().map(|t| t.agents.iter().all(|a| a.kind == Kind::Cpu || a.gpu.managed)).unwrap_or(false)
            }
            // XNACK is off on every agent (gfx950's ISA is `xnack-`).
            HSA_AMD_SYSTEM_INFO_SVM_ACCESSIBLE_BY_DEFAULT => *value.cast::<bool>() = false,
            HSA_AMD_SYSTEM_INFO_MWAITX_ENABLED => *value.cast::<bool>() = false,
            HSA_AMD_SYSTEM_INFO_DMABUF_SUPPORTED => {
                *value.cast::<bool>() = topology()
                    .is_ok_and(|t| t.agents.iter().filter_map(|a| a.device()).any(crate::memory::dmabuf_supported));
            }
            HSA_AMD_SYSTEM_INFO_VIRTUAL_MEM_API_SUPPORTED => *value.cast::<bool>() = true,
            HSA_AMD_SYSTEM_INFO_XNACK_ENABLED => *value.cast::<bool>() = false,
            HSA_AMD_SYSTEM_INFO_EXT_VERSION_MAJOR => *value.cast::<u16>() = HSA_AMD_INTERFACE_VERSION_MAJOR as u16,
            HSA_AMD_SYSTEM_INFO_EXT_VERSION_MINOR => *value.cast::<u16>() = HSA_AMD_INTERFACE_VERSION_MINOR as u16,
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

pub fn hsa_extension_get_name(extension: u16, name: Option<&mut *const c_char>) -> hsa_status_t {
    is_open!();
    let Some(name) = name else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let (s, ok): (&'static [u8], bool) = match u32::from(extension) {
        HSA_EXTENSION_FINALIZER => (b"HSA_EXTENSION_FINALIZER\0", true),
        HSA_EXTENSION_IMAGES => (b"HSA_EXTENSION_IMAGES\0", true),
        HSA_EXTENSION_PERFORMANCE_COUNTERS => (b"HSA_EXTENSION_PERFORMANCE_COUNTERS\0", true),
        HSA_EXTENSION_PROFILING_EVENTS => (b"HSA_EXTENSION_PROFILING_EVENTS\0", true),
        HSA_EXTENSION_AMD_PROFILER => (b"HSA_EXTENSION_AMD_PROFILER\0", true),
        HSA_EXTENSION_AMD_LOADER => (b"HSA_EXTENSION_AMD_LOADER\0", true),
        HSA_EXTENSION_AMD_AQLPROFILE => (b"HSA_EXTENSION_AMD_AQLPROFILE\0", true),
        _ => (b"HSA_EXTENSION_INVALID\0", false),
    };
    *name = s.as_ptr().cast();
    if ok { HSA_STATUS_SUCCESS } else { HSA_STATUS_ERROR_INVALID_ARGUMENT }
}

/// Whether `extension` is out of the ranges ROCr accepts.
fn bad_extension(extension: u16) -> bool {
    let e = u32::from(extension);
    e > HSA_EXTENSION_STD_LAST && !(HSA_AMD_FIRST_EXTENSION..=HSA_AMD_LAST_EXTENSION).contains(&e)
}

pub fn hsa_system_extension_supported(
    extension: u16,
    version_major: u16,
    version_minor: u16,
    result: Option<&mut bool>,
) -> hsa_status_t {
    is_open!();
    let Some(result) = result.filter(|_| !bad_extension(extension)) else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    *result = false;
    let e = u32::from(extension);
    if e == HSA_EXTENSION_PERFORMANCE_COUNTERS || e == HSA_EXTENSION_PROFILING_EVENTS {
        return HSA_STATUS_SUCCESS;
    }
    if e == HSA_EXTENSION_AMD_PC_SAMPLING {
        *result = version_major == 1 && version_minor == 0 && crate::pc_sampling::available();
        return HSA_STATUS_SUCCESS;
    }
    // The system's version is 1.1, but ROCr compares the minor version against 0.
    *result = version_major <= 1 && version_minor == 0;
    HSA_STATUS_SUCCESS
}

pub fn hsa_system_major_extension_supported(
    extension: u16,
    version_major: u16,
    version_minor: Option<&mut u16>,
    result: Option<&mut bool>,
) -> hsa_status_t {
    is_open!();
    let (Some(version_minor), Some(result)) = (version_minor, result) else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    let e = u32::from(extension);
    if version_major == 1
        && ([HSA_EXTENSION_IMAGES, HSA_EXTENSION_FINALIZER, HSA_EXTENSION_AMD_LOADER, HSA_EXTENSION_AMD_AQLPROFILE]
            .contains(&e)
            || e == HSA_EXTENSION_AMD_PC_SAMPLING && crate::pc_sampling::available())
    {
        *version_minor = 0;
        *result = true;
    } else {
        *result = false;
    }
    HSA_STATUS_SUCCESS
}

pub fn hsa_agent_extension_supported(
    extension: u16,
    agent: hsa_agent_t,
    version_major: u16,
    version_minor: u16,
    result: Option<&mut bool>,
) -> hsa_status_t {
    is_open!();
    let Some(result) = result.filter(|_| !bad_extension(extension)) else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    *result = false;
    let a = agent!(agent);
    if a.kind != Kind::Cpu
        && version_major <= 1
        && version_minor == 0
        && (u32::from(extension) != HSA_EXTENSION_AMD_PC_SAMPLING
            || version_major == 1 && crate::pc_sampling::available())
    {
        *result = true;
    }
    HSA_STATUS_SUCCESS
}

pub fn hsa_agent_major_extension_supported(
    extension: u16,
    agent: hsa_agent_t,
    version_major: u16,
    version_minor: Option<&mut u16>,
    result: Option<&mut bool>,
) -> hsa_status_t {
    is_open!();
    let Some(result) = result.filter(|_| !bad_extension(extension)) else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    *result = false;
    let a = agent!(agent);
    if a.kind != Kind::Cpu
        && version_major <= 1
        && (u32::from(extension) != HSA_EXTENSION_AMD_PC_SAMPLING
            || version_major == 1 && crate::pc_sampling::available())
    {
        if let Some(minor) = version_minor {
            *minor = 0;
        }
        *result = true;
    }
    HSA_STATUS_SUCCESS
}

/// The size of an extension's function table of a version (`get_extension_table_length`), 0 for none.
fn table_length(extension: u16, major: u16, minor: u16) -> usize {
    use std::mem::size_of;
    match (u32::from(extension), major, minor) {
        (HSA_EXTENSION_IMAGES, 1, 0) => size_of::<hsa_ext_images_1_00_pfn_t>(),
        (HSA_EXTENSION_FINALIZER, 1, 0) => size_of::<hsa_ext_finalizer_1_00_pfn_t>(),
        (HSA_EXTENSION_AMD_LOADER, 1, 0) => size_of::<hsa_ven_amd_loader_1_00_pfn_t>(),
        (HSA_EXTENSION_AMD_LOADER, 1, 1) => size_of::<hsa_ven_amd_loader_1_01_pfn_t>(),
        (HSA_EXTENSION_AMD_LOADER, 1, 2) => size_of::<hsa_ven_amd_loader_1_02_pfn_t>(),
        (HSA_EXTENSION_AMD_LOADER, 1, 3) => size_of::<hsa_ven_amd_loader_1_03_pfn_t>(),
        (HSA_EXTENSION_AMD_AQLPROFILE, 1, 0) => size_of::<hsa_ven_amd_aqlprofile_1_00_pfn_t>(),
        (HSA_EXTENSION_AMD_PC_SAMPLING, 1, 0) => size_of::<hsa_ven_amd_pc_sampling_1_00_pfn_t>(),
        _ => 0,
    }
}

pub unsafe fn hsa_system_get_extension_table(
    extension: u16,
    version_major: u16,
    version_minor: u16,
    table: *mut c_void,
) -> hsa_status_t {
    // SAFETY: the caller's table.
    unsafe {
        hsa_system_get_major_extension_table(
            extension,
            version_major,
            table_length(extension, version_major, version_minor),
            table,
        )
    }
}

/// Copies `t` to the caller's table, at most `length` bytes of it.
unsafe fn copy_table<T>(t: &T, table: *mut c_void, length: usize) {
    let n = std::mem::size_of::<T>().min(length);
    // SAFETY: the caller's table holds `length` bytes.
    unsafe { std::ptr::copy_nonoverlapping((t as *const T).cast::<u8>(), table.cast::<u8>(), n) };
}

pub unsafe fn hsa_system_get_major_extension_table(
    extension: u16,
    version_major: u16,
    table_length: usize,
    table: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(table);
    if table_length == 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    use crate::imp::*;
    // SAFETY: the caller's table of `table_length` bytes.
    unsafe {
        match u32::from(extension) {
            HSA_EXTENSION_IMAGES => {
                if version_major != 1 {
                    return HSA_STATUS_ERROR;
                }
                let t = hsa_ext_images_1_pfn_t {
                    hsa_ext_image_get_capability: Some(crate::hsa_ext_image_get_capability),
                    hsa_ext_image_data_get_info: Some(crate::hsa_ext_image_data_get_info),
                    hsa_ext_image_create: Some(crate::hsa_ext_image_create),
                    hsa_ext_image_import: Some(crate::hsa_ext_image_import),
                    hsa_ext_image_export: Some(crate::hsa_ext_image_export),
                    hsa_ext_image_copy: Some(crate::hsa_ext_image_copy),
                    hsa_ext_image_clear: Some(crate::hsa_ext_image_clear),
                    hsa_ext_image_destroy: Some(crate::hsa_ext_image_destroy),
                    hsa_ext_sampler_create: Some(crate::hsa_ext_sampler_create),
                    hsa_ext_sampler_destroy: Some(crate::hsa_ext_sampler_destroy),
                    hsa_ext_image_get_capability_with_layout: Some(crate::hsa_ext_image_get_capability_with_layout),
                    hsa_ext_image_data_get_info_with_layout: Some(crate::hsa_ext_image_data_get_info_with_layout),
                    hsa_ext_image_create_with_layout: Some(crate::hsa_ext_image_create_with_layout),
                    hsa_ext_sampler_create_v2: Some(crate::hsa_ext_sampler_create_v2),
                };
                copy_table(&t, table, table_length);
                HSA_STATUS_SUCCESS
            }
            HSA_EXTENSION_AMD_PC_SAMPLING => {
                if version_major != 1 {
                    return HSA_STATUS_ERROR;
                }
                let t = hsa_ven_amd_pc_sampling_1_00_pfn_t {
                    hsa_ven_amd_pcs_iterate_configuration: Some(crate::hsa_ven_amd_pcs_iterate_configuration),
                    hsa_ven_amd_pcs_create: Some(crate::hsa_ven_amd_pcs_create),
                    hsa_ven_amd_pcs_create_from_id: Some(crate::hsa_ven_amd_pcs_create_from_id),
                    hsa_ven_amd_pcs_destroy: Some(crate::hsa_ven_amd_pcs_destroy),
                    hsa_ven_amd_pcs_start: Some(crate::hsa_ven_amd_pcs_start),
                    hsa_ven_amd_pcs_stop: Some(crate::hsa_ven_amd_pcs_stop),
                    hsa_ven_amd_pcs_flush: Some(crate::hsa_ven_amd_pcs_flush),
                };
                // ROCr copies the table and goes on without returning; nothing else matches the extension.
                copy_table(&t, table, table_length);
                HSA_STATUS_SUCCESS
            }
            // ROCr 7.2.4 has no finalizer: its table's major version is 0.
            HSA_EXTENSION_FINALIZER => HSA_STATUS_ERROR,
            HSA_EXTENSION_AMD_LOADER => {
                if version_major != 1 {
                    return HSA_STATUS_ERROR;
                }
                let t = hsa_ven_amd_loader_1_03_pfn_t {
                    hsa_ven_amd_loader_query_host_address: Some(loader_query_host_address),
                    hsa_ven_amd_loader_query_segment_descriptors: Some(loader_query_segment_descriptors),
                    hsa_ven_amd_loader_query_executable: Some(loader_query_executable),
                    hsa_ven_amd_loader_executable_iterate_loaded_code_objects: Some(
                        loader_executable_iterate_loaded_code_objects,
                    ),
                    hsa_ven_amd_loader_loaded_code_object_get_info: Some(loader_loaded_code_object_get_info),
                    hsa_ven_amd_loader_code_object_reader_create_from_file_with_offset_size: Some(
                        loader_code_object_reader_create_from_file_with_offset_size,
                    ),
                    hsa_ven_amd_loader_iterate_executables: Some(loader_iterate_executables),
                };
                copy_table(&t, table, table_length);
                HSA_STATUS_SUCCESS
            }
            HSA_EXTENSION_AMD_AQLPROFILE => {
                if version_major != HSA_AQLPROFILE_VERSION_MAJOR as u16 {
                    return HSA_STATUS_ERROR;
                }
                match aqlprofile() {
                    Some(t) => {
                        copy_table(t, table, table_length);
                        HSA_STATUS_SUCCESS
                    }
                    None => HSA_STATUS_ERROR,
                }
            }
            _ => HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
}

/// The AQL profile library's functions (`libhsa-amd-aqlprofile64.so.1`), when it is found and its major version
/// is the one ROCr 7.2.4 takes (`HSA_AQLPROFILE_VERSION_MAJOR`, 2).
fn aqlprofile() -> Option<&'static hsa_ven_amd_aqlprofile_pfn_t> {
    static T: std::sync::OnceLock<Option<(libloading::Library, hsa_ven_amd_aqlprofile_pfn_t)>> =
        std::sync::OnceLock::new();
    T.get_or_init(|| {
        // SAFETY: loading the library runs its initializers; the symbols have the header's signatures.
        unsafe {
            let lib = libloading::Library::new("libhsa-amd-aqlprofile64.so.1").ok()?;
            macro_rules! sym {
                ($n:ident) => {
                    lib.get(concat!(stringify!($n), "\0").as_bytes()).ok().map(|s| *s)
                };
            }
            let t = hsa_ven_amd_aqlprofile_pfn_t {
                hsa_ven_amd_aqlprofile_version_major: sym!(hsa_ven_amd_aqlprofile_version_major),
                hsa_ven_amd_aqlprofile_version_minor: sym!(hsa_ven_amd_aqlprofile_version_minor),
                hsa_ven_amd_aqlprofile_error_string: sym!(hsa_ven_amd_aqlprofile_error_string),
                hsa_ven_amd_aqlprofile_validate_event: sym!(hsa_ven_amd_aqlprofile_validate_event),
                hsa_ven_amd_aqlprofile_start: sym!(hsa_ven_amd_aqlprofile_start),
                hsa_ven_amd_aqlprofile_stop: sym!(hsa_ven_amd_aqlprofile_stop),
                hsa_ven_amd_aqlprofile_read: sym!(hsa_ven_amd_aqlprofile_read),
                hsa_ven_amd_aqlprofile_legacy_get_pm4: sym!(hsa_ven_amd_aqlprofile_legacy_get_pm4),
                hsa_ven_amd_aqlprofile_get_info: sym!(hsa_ven_amd_aqlprofile_get_info),
                hsa_ven_amd_aqlprofile_iterate_data: sym!(hsa_ven_amd_aqlprofile_iterate_data),
                hsa_ven_amd_aqlprofile_iterate_event_ids: sym!(hsa_ven_amd_aqlprofile_iterate_event_ids),
                hsa_ven_amd_aqlprofile_iterate_event_coord: sym!(hsa_ven_amd_aqlprofile_iterate_event_coord),
                hsa_ven_amd_aqlprofile_att_marker: sym!(hsa_ven_amd_aqlprofile_att_marker),
            };
            let major = t.hsa_ven_amd_aqlprofile_version_major.map(|f| f())?;
            (major == HSA_AQLPROFILE_VERSION_MAJOR).then_some((lib, t))
        }
    })
    .as_ref()
    .map(|(_, t)| t)
}

pub fn hsa_status_string(status: hsa_status_t, status_string: Option<&mut *const c_char>) -> hsa_status_t {
    let Some(out) = status_string else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    let s: &str = match status {
        HSA_STATUS_SUCCESS => "HSA_STATUS_SUCCESS: The function has been executed successfully.\0",
        HSA_STATUS_INFO_BREAK => {
            "HSA_STATUS_INFO_BREAK: A traversal over a list of elements has been interrupted by the application before completing.\0"
        }
        HSA_STATUS_ERROR => "HSA_STATUS_ERROR: A generic error has occurred.\0",
        HSA_STATUS_ERROR_INVALID_ARGUMENT => {
            "HSA_STATUS_ERROR_INVALID_ARGUMENT: One of the actual arguments does not meet a precondition stated in the documentation of the corresponding formal argument.\0"
        }
        HSA_STATUS_ERROR_INVALID_QUEUE_CREATION => {
            "HSA_STATUS_ERROR_INVALID_QUEUE_CREATION: The requested queue creation is not valid.\0"
        }
        HSA_STATUS_ERROR_INVALID_ALLOCATION => {
            "HSA_STATUS_ERROR_INVALID_ALLOCATION: The requested allocation is not valid.\0"
        }
        HSA_STATUS_ERROR_INVALID_AGENT => "HSA_STATUS_ERROR_INVALID_AGENT: The agent is invalid.\0",
        HSA_STATUS_ERROR_INVALID_REGION => "HSA_STATUS_ERROR_INVALID_REGION: The memory region is invalid.\0",
        HSA_STATUS_ERROR_INVALID_SIGNAL => "HSA_STATUS_ERROR_INVALID_SIGNAL: The signal is invalid.\0",
        HSA_STATUS_ERROR_INVALID_QUEUE => "HSA_STATUS_ERROR_INVALID_QUEUE: The queue is invalid.\0",
        HSA_STATUS_ERROR_OUT_OF_RESOURCES => {
            "HSA_STATUS_ERROR_OUT_OF_RESOURCES: The runtime failed to allocate the necessary resources. This error may also occur when the core runtime library needs to spawn threads or create internal OS-specific events.\0"
        }
        HSA_STATUS_ERROR_INVALID_PACKET_FORMAT => {
            "HSA_STATUS_ERROR_INVALID_PACKET_FORMAT: The AQL packet is malformed.\0"
        }
        HSA_STATUS_ERROR_RESOURCE_FREE => {
            "HSA_STATUS_ERROR_RESOURCE_FREE: An error has been detected while releasing a resource.\0"
        }
        HSA_STATUS_ERROR_NOT_INITIALIZED => {
            "HSA_STATUS_ERROR_NOT_INITIALIZED: An API other than hsa_init has been invoked while the reference count of the HSA runtime is zero.\0"
        }
        HSA_STATUS_ERROR_REFCOUNT_OVERFLOW => {
            "HSA_STATUS_ERROR_REFCOUNT_OVERFLOW: The maximum reference count for the object has been reached.\0"
        }
        HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS => {
            "HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS: The arguments passed to a functions are not compatible.\0"
        }
        HSA_STATUS_ERROR_INVALID_INDEX => "HSA_STATUS_ERROR_INVALID_INDEX: The index is invalid.\0",
        HSA_STATUS_ERROR_INVALID_ISA => "HSA_STATUS_ERROR_INVALID_ISA: The instruction set architecture is invalid.\0",
        HSA_STATUS_ERROR_INVALID_ISA_NAME => {
            "HSA_STATUS_ERROR_INVALID_ISA_NAME: The instruction set architecture name is invalid.\0"
        }
        HSA_STATUS_ERROR_INVALID_CODE_OBJECT => "HSA_STATUS_ERROR_INVALID_CODE_OBJECT: The code object is invalid.\0",
        HSA_STATUS_ERROR_INVALID_EXECUTABLE => "HSA_STATUS_ERROR_INVALID_EXECUTABLE: The executable is invalid.\0",
        HSA_STATUS_ERROR_FROZEN_EXECUTABLE => "HSA_STATUS_ERROR_FROZEN_EXECUTABLE: The executable is frozen.\0",
        HSA_STATUS_ERROR_INVALID_SYMBOL_NAME => {
            "HSA_STATUS_ERROR_INVALID_SYMBOL_NAME: There is no symbol with the given name.\0"
        }
        HSA_STATUS_ERROR_VARIABLE_ALREADY_DEFINED => {
            "HSA_STATUS_ERROR_VARIABLE_ALREADY_DEFINED: The variable is already defined.\0"
        }
        HSA_STATUS_ERROR_VARIABLE_UNDEFINED => "HSA_STATUS_ERROR_VARIABLE_UNDEFINED: The variable is undefined.\0",
        HSA_STATUS_ERROR_EXCEPTION => {
            "HSA_STATUS_ERROR_EXCEPTION: An HSAIL operation resulted in a hardware exception.\0"
        }
        HSA_STATUS_ERROR_INVALID_CODE_SYMBOL => {
            "HSA_STATUS_ERROR_INVALID_CODE_SYMBOL: The code object symbol is invalid.\0"
        }
        HSA_STATUS_ERROR_INVALID_EXECUTABLE_SYMBOL => {
            "HSA_STATUS_ERROR_INVALID_EXECUTABLE_SYMBOL: The executable symbol is invalid.\0"
        }
        HSA_STATUS_ERROR_INVALID_FILE => "HSA_STATUS_ERROR_INVALID_FILE: The file descriptor is invalid.\0",
        HSA_STATUS_ERROR_INVALID_CODE_OBJECT_READER => {
            "HSA_STATUS_ERROR_INVALID_CODE_OBJECT_READER: The code object reader is invalid.\0"
        }
        HSA_STATUS_ERROR_INVALID_CACHE => "HSA_STATUS_ERROR_INVALID_CACHE: The cache is invalid.\0",
        HSA_STATUS_ERROR_INVALID_WAVEFRONT => "HSA_STATUS_ERROR_INVALID_WAVEFRONT: The wavefront is invalid.\0",
        HSA_STATUS_ERROR_INVALID_SIGNAL_GROUP => {
            "HSA_STATUS_ERROR_INVALID_SIGNAL_GROUP: The signal group is invalid.\0"
        }
        HSA_STATUS_ERROR_INVALID_RUNTIME_STATE => {
            "HSA_STATUS_ERROR_INVALID_RUNTIME_STATE: The HSA runtime is not in the configuration state.\0"
        }
        HSA_STATUS_ERROR_FATAL => {
            "HSA_STATUS_ERROR_FATAL: The queue received an error that may require process termination.\0"
        }
        HSA_STATUS_ERROR_MEMORY_APERTURE_VIOLATION => {
            "HSA_STATUS_ERROR_MEMORY_APERTURE_VIOLATION: The agent attempted to access memory beyond the largest legal address.\0"
        }
        HSA_STATUS_ERROR_ILLEGAL_INSTRUCTION => {
            "HSA_STATUS_ERROR_ILLEGAL_INSTRUCTION: The agent attempted to execute an illegal shader instruction.\0"
        }
        HSA_EXT_STATUS_ERROR_IMAGE_FORMAT_UNSUPPORTED => {
            "HSA_EXT_STATUS_ERROR_IMAGE_FORMAT_UNSUPPORTED: Image format is not supported.\0"
        }
        HSA_EXT_STATUS_ERROR_IMAGE_SIZE_UNSUPPORTED => {
            "HSA_EXT_STATUS_ERROR_IMAGE_SIZE_UNSUPPORTED: Image size is not supported.\0"
        }
        HSA_EXT_STATUS_ERROR_IMAGE_PITCH_UNSUPPORTED => {
            "HSA_EXT_STATUS_ERROR_IMAGE_PITCH_UNSUPPORTED: Image pitch is not supported or invalid.\0"
        }
        HSA_EXT_STATUS_ERROR_SAMPLER_DESCRIPTOR_UNSUPPORTED => {
            "HSA_EXT_STATUS_ERROR_SAMPLER_DESCRIPTOR_UNSUPPORTED: Sampler descriptor is not supported or invalid.\0"
        }
        HSA_EXT_STATUS_ERROR_INVALID_PROGRAM => "HSA_EXT_STATUS_ERROR_INVALID_PROGRAM: Invalid program\0",
        HSA_EXT_STATUS_ERROR_INVALID_MODULE => "HSA_EXT_STATUS_ERROR_INVALID_MODULE: Invalid module\0",
        HSA_EXT_STATUS_ERROR_INCOMPATIBLE_MODULE => "HSA_EXT_STATUS_ERROR_INCOMPATIBLE_MODULE: Incompatible module\0",
        HSA_EXT_STATUS_ERROR_MODULE_ALREADY_INCLUDED => {
            "HSA_EXT_STATUS_ERROR_MODULE_ALREADY_INCLUDED: Module already included\0"
        }
        HSA_EXT_STATUS_ERROR_SYMBOL_MISMATCH => "HSA_EXT_STATUS_ERROR_SYMBOL_MISMATCH: Symbol mismatch\0",
        HSA_EXT_STATUS_ERROR_FINALIZATION_FAILED => "HSA_EXT_STATUS_ERROR_FINALIZATION_FAILED: Finalization failed\0",
        HSA_EXT_STATUS_ERROR_DIRECTIVE_MISMATCH => "HSA_EXT_STATUS_ERROR_DIRECTIVE_MISMATCH: Directive mismatch\0",
        HSA_STATUS_ERROR_MEMORY_FAULT => {
            "HSA_STATUS_ERROR_MEMORY_FAULT: Agent attempted to access an inaccessible address.\0"
        }
        HSA_STATUS_ERROR_INVALID_MEMORY_POOL => "HSA_STATUS_ERROR_INVALID_MEMORY_POOL: The memory pool is invalid.\0",
        HSA_STATUS_CU_MASK_REDUCED => {
            "HSA_STATUS_CU_MASK_REDUCED: The CU mask was successfully set but the mask attempted to enable a CU which was disabled for the process.  CUs disabled for the process remain disabled.\0"
        }
        HSA_STATUS_ERROR_OUT_OF_REGISTERS => {
            "HSA_STATUS_ERROR_OUT_OF_REGISTERS: Kernel has requested more VGPRs than are available on this agent\0"
        }
        _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
    };
    *out = s.as_ptr().cast();
    HSA_STATUS_SUCCESS
}

/// The registered system event handlers.
static HANDLERS: Mutex<Vec<(hsa_amd_system_event_callback_t, usize)>> = Mutex::new(Vec::new());

pub unsafe fn hsa_amd_register_system_event_handler(
    callback: hsa_amd_system_event_callback_t,
    data: *mut c_void,
) -> hsa_status_t {
    is_open!();
    HANDLERS.lock().unwrap_or_else(|e| e.into_inner()).push((callback, data as usize));
    HSA_STATUS_SUCCESS
}

/// Sends an event to every system event handler.
pub fn system_event(event: &hsa_amd_event_t) {
    let handlers = HANDLERS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for (callback, data) in handlers {
        if let Some(f) = callback {
            // SAFETY: the handler the program registered, with its data.
            unsafe { f(event, data as *mut c_void) };
        }
    }
}

/// The shutdown event, sent when the last reference is released.
pub fn shutdown_event() {
    let event = hsa_amd_event_t { event_type: HSA_AMD_SYSTEM_SHUTDOWN_EVENT, ..Default::default() };
    system_event(&event);
}

/// `hsa_amd_enable_logging`: ROCr's log categories go to its own log file; zlocm's logging is `ZLOCM_LOG`.
pub unsafe fn hsa_amd_enable_logging(flags: *mut u8, file: *mut c_void) -> hsa_status_t {
    is_open!();
    bad_ptr!(flags);
    let _ = file;
    HSA_STATUS_SUCCESS
}
