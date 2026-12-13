//! Exports of the real libamdhip64 that no public header declares: the registration calls hipcc puts in every
//! HIP binary's constructors, launch configuration for `<<<>>>`, two C++-mangled launch functions, legacy `R0000`
//! variants, GL interop, and helpers. Signatures follow ROCm's CLR (hipamd/src). These exports use the HIP
//! dispatch table where CLR does. This module also holds private entry points used by ZLOCm's other libraries.

use crate::entry::call;
use crate::tracer::traced;
use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::sync::Mutex;
use zlocm_hip_macros::dispatched;
use zlocm_hip_sys::*;

/// Stages an HSA queue's mask before its new priority stream becomes visible to dispatch.
///
/// # Safety
/// The caller supplies a fresh HIP stream on the current device and `words` readable mask words.
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocmStreamSetCUMaskV1(stream: hipStream_t, words: u32, mask: *const u32) -> hipError_t {
    call("zlocmStreamSetCUMaskV1", || {
        if words == 0 {
            hipErrorInvalidValue
        } else {
            unsafe { crate::imp::cumask::stage_hsa_stream(stream, words, mask) }
        }
    })
}

/// Configures an AQL queue's own HIP stream. Zero words mark an AQL queue using the HIP baseline.
///
/// # Safety
/// The caller supplies a fresh HIP stream on the current device and `words` readable mask words if nonzero.
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocmStreamSetHsaCUMaskV2(stream: hipStream_t, words: u32, mask: *const u32) -> hipError_t {
    call("zlocmStreamSetHsaCUMaskV2", || unsafe { crate::imp::cumask::stage_hsa_stream(stream, words, mask) })
}

/// Launches a published AQL kernel packet with optional cluster dimensions, L2 prefetch and PC sampling.
///
/// # Safety
/// The HSA caller supplies the live launch arguments, a writable `attached` byte, and device-accessible addresses
/// for the prefetch regions and optional nonzero sampling buffer.
#[allow(clippy::too_many_arguments)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocmAqlDispatchV1(
    function: hipFunction_t,
    global: &[u32; 3],
    block: &[u32; 3],
    cluster: Option<&[u32; 3]>,
    packet: &[u8; zlocm_ptx::PACKET_BYTES],
    shared: u32,
    stream: hipStream_t,
    extra: *mut *mut c_void,
    start: hipEvent_t,
    stop: hipEvent_t,
    samples: u64,
    attached: *mut u8,
    regions: Option<&[AqlPrefetchRegion; 2]>,
) -> hipError_t {
    call("zlocmAqlDispatchV1", || {
        let prefetch = crate::imp::ctx::tri!(regions.map(crate::prefetch::aql_config).transpose());
        // SAFETY: the HSA caller supplies the queue's live launch arguments and output byte.
        unsafe {
            crate::pc_sampling::dispatch(samples, attached, || {
                crate::imp::launch_aql(
                    function,
                    *global,
                    *block,
                    cluster.copied(),
                    packet,
                    shared,
                    stream,
                    extra,
                    start,
                    stop,
                    prefetch.as_ref(),
                )
            })
        }
    })
}

/// Reports the address added to a standalone module's ELF virtual addresses. An HSA loader can request
/// allocation on first use, or reconstruct the initial relocated bytes into a host buffer.
///
/// # Safety
/// `origin` is writable. A non-null `host` must point to `len` writable bytes and requires `load` on the current
/// device. The output locations must not overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocmModuleGetCodeImageV1(
    module: hipModule_t,
    device: c_int,
    load: c_uint,
    origin: *mut u64,
    host: *mut u8,
    len: usize,
) -> hipError_t {
    call("zlocmModuleGetCodeImageV1", || {
        use crate::imp::ctx::{self, tri};
        if origin.is_null() || load > 1 || (host.is_null() != (len == 0)) || len > isize::MAX as usize {
            return hipErrorInvalidValue;
        }
        let program = tri!(crate::kernel::Program::of_module(module.cast()));
        let address = if load != 0 {
            if device != ctx::current() {
                return hipErrorInvalidDevice;
            }
            tri!(program.device_image())
        } else {
            if !host.is_null() {
                return hipErrorInvalidValue;
            }
            let Some(address) = program.existing_device_image(device) else { return hipErrorNotFound };
            address
        };
        if !host.is_null() {
            // SAFETY: the caller supplies a separate writable host buffer of `len` bytes.
            tri!(program.host_device_image(address, unsafe { std::slice::from_raw_parts_mut(host, len) }));
        }
        // SAFETY: the caller supplies an output for the address.
        unsafe { origin.write(address) };
        hipSuccess
    })
}

/// A debugger breakpoint for HIP API failures.
#[unsafe(no_mangle)]
#[inline(never)]
pub extern "C" fn __hipOnError(info: *const c_void) {
    call("__hipOnError", || {
        std::hint::black_box(info);
    });
}

/// What hipcc-compiled binaries registered: per kernel, host stub and device name; per variable, its shadow.
#[derive(Default)]
pub struct Registry {
    /// (modules handle, host stub, device function name).
    pub functions: Vec<(usize, usize, String)>,
    /// (modules handle, host shadow variable, device variable name).
    pub vars: Vec<(usize, usize, String)>,
}

pub static REGISTRY: Mutex<Registry> = Mutex::new(Registry { functions: Vec::new(), vars: Vec::new() });

/// # Safety
/// `data` is a `__CudaFatBinaryWrapper` that outlives the program, as hipcc emits it.
#[dispatched]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipRegisterFatBinary(data: *const c_void) -> *mut *mut c_void {
    call("__hipRegisterFatBinary", || {
        // The modules handle the binary passes back to __hipRegisterFunction and friends.
        Box::into_raw(Box::new(data as *mut c_void))
    })
}

impl zlocm_entry::Ret<crate::entry::Hip> for *mut *mut c_void {
    fn unimplemented() -> Self {
        std::ptr::null_mut()
    }
}

/// # Safety
/// `device_function` is a NUL-terminated string.
#[dispatched]
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn __hipRegisterFunction(
    modules: *mut *mut c_void,
    host_function: *const c_void,
    device_function: *mut c_char,
    _device_name: *const c_char,
    _thread_limit: c_uint,
    _tid: *mut c_void,
    _bid: *mut c_void,
    _block_dim: *mut dim3,
    _grid_dim: *mut dim3,
    _w_size: *mut c_int,
) {
    call("__hipRegisterFunction", || {
        let name = unsafe { std::ffi::CStr::from_ptr(device_function) }.to_string_lossy().into_owned();
        REGISTRY.lock().unwrap().functions.push((modules as usize, host_function as usize, name));
    })
}

/// Records a `__device__` / `__constant__` variable: its host shadow stands for it in the symbol API.
///
/// # Safety
/// `device_var` is a NUL-terminated string, as hipcc emits it.
#[dispatched]
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn __hipRegisterVar(
    modules: *mut *mut c_void,
    var: *mut c_void,
    _host_var: *mut c_char,
    device_var: *mut c_char,
    _ext: c_int,
    _size: usize,
    _constant: c_int,
    _global: c_int,
) {
    call("__hipRegisterVar", || {
        let name = unsafe { std::ffi::CStr::from_ptr(device_var) }.to_string_lossy().into_owned();
        REGISTRY.lock().unwrap().vars.push((modules as usize, var as usize, name));
    })
}

/// # Safety
/// Called by hipcc-generated code only.
#[dispatched]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipRegisterManagedVar(
    hip_module: *mut c_void,
    pointer: *mut *mut c_void,
    init_value: *mut c_void,
    name: *const c_char,
    size: usize,
    _align: c_uint,
) {
    call("__hipRegisterManagedVar", || {
        let name = unsafe { std::ffi::CStr::from_ptr(name) }.to_string_lossy().into_owned();
        // SAFETY: hipcc's pointer variable and initial value of `size` bytes, which live as long as the binary.
        unsafe { crate::managed::register(hip_module as usize, pointer, init_value, name, size) }
    })
}

/// A surface reference: AMD's runtime records it for the texture-reference functions, which refuse every use on
/// these devices (they have no image instructions), so there is nothing to record.
///
/// # Safety
/// Called by hipcc-generated code only.
#[dispatched]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipRegisterSurface(
    _modules: *mut *mut c_void,
    _var: *mut c_void,
    _host_var: *mut c_char,
    _device_var: *mut c_char,
    _type: c_int,
    _ext: c_int,
) {
    call("__hipRegisterSurface", || ())
}

/// A texture reference, recorded as AMD's runtime records it (`registerStatGlobalVar`): binding it looks it up before
/// refusing (`imp::texture`).
///
/// # Safety
/// Called by hipcc-generated code only.
#[dispatched]
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn __hipRegisterTexture(
    _modules: *mut *mut c_void,
    var: *mut c_void,
    _host_var: *mut c_char,
    _device_var: *mut c_char,
    _type: c_int,
    _norm: c_int,
    _ext: c_int,
) {
    call("__hipRegisterTexture", || crate::imp::texture::register(var))
}

/// # Safety
/// `modules` came from `__hipRegisterFatBinary`.
#[dispatched]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipUnregisterFatBinary(modules: *mut *mut c_void) {
    call("__hipUnregisterFatBinary", || {
        let mut r = REGISTRY.lock().unwrap();
        r.functions.retain(|(m, _, _)| *m != modules as usize);
        r.vars.retain(|(m, _, _)| *m != modules as usize);
        drop(r);
        crate::managed::unregister(modules as usize);
        crate::kernel::Program::forget(modules as usize);
        if !modules.is_null() {
            drop(unsafe { Box::from_raw(modules) });
        }
    })
}

thread_local! {
    /// Launch configurations of `<<<>>>` launches in flight: pushed by the call site, popped by the kernel stub.
    static CALL_CONFIG: RefCell<Vec<crate::imp::CallConfig>> = const { RefCell::new(Vec::new()) };
}

/// # Safety
/// Called by hipcc-generated code only.
#[dispatched]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipPushCallConfiguration(
    grid_dim: dim3,
    block_dim: dim3,
    shared_mem: usize,
    stream: hipStream_t,
) -> hipError_t {
    call("__hipPushCallConfiguration", || {
        traced!(
            HIP_API_ID___hipPushCallConfiguration,
            __hipPushCallConfiguration {
                gridDim: grid_dim,
                blockDim: block_dim,
                sharedMem: shared_mem,
                stream: stream,
            }
        );
        CALL_CONFIG.with(|c| c.borrow_mut().push((grid_dim, block_dim, shared_mem, stream)));
        hipSuccess
    })
}

/// # Safety
/// Each pointer is valid for one write.
#[dispatched]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipPopCallConfiguration(
    grid_dim: *mut dim3,
    block_dim: *mut dim3,
    shared_mem: *mut usize,
    stream: *mut hipStream_t,
) -> hipError_t {
    call("__hipPopCallConfiguration", || {
        traced!(
            HIP_API_ID___hipPopCallConfiguration,
            __hipPopCallConfiguration { gridDim: grid_dim, blockDim: block_dim, sharedMem: shared_mem, stream: stream }
        );
        match CALL_CONFIG.with(|c| c.borrow_mut().pop()) {
            Some((g, b, s, st)) => {
                unsafe {
                    grid_dim.write(g);
                    block_dim.write(b);
                    shared_mem.write(s);
                    stream.write(st);
                }
                hipSuccess
            }
            None => hipErrorInvalidConfiguration,
        }
    })
}

/// The precompiled HIP headers for the current device's wave size (`zlocm_comgr::pch`, built as AMD's runtime
/// embeds them); null and 0 when the ROCm image's clang cannot build them.
///
/// # Safety
/// Each pointer is valid for one write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipGetPCH(pch: *mut *const c_char, size: *mut c_uint) {
    call("__hipGetPCH", || {
        let bytes = zlocm_comgr::pch::pch(crate::imp::ctx::profile().wave_size == 64).unwrap_or_default();
        // SAFETY: the caller's; the headers live as long as the process.
        unsafe {
            pch.write(if bytes.is_empty() { std::ptr::null() } else { bytes.as_ptr().cast() });
            size.write(bytes.len() as c_uint);
        }
    })
}

/// The debugger's identification of the runtime: ROCm 7.2.4's `hip_version.h` values, which CLR's `hip_global.cpp`
/// returns (`HIP_VERSION_BUILD_ID`, a number).
#[unsafe(no_mangle)]
pub extern "C" fn amd_dbgapi_get_build_id() -> usize {
    0
}

/// `HIP_VERSION_BUILD_NAME`.
#[unsafe(no_mangle)]
pub extern "C" fn amd_dbgapi_get_build_name() -> *const c_char {
    c"".as_ptr()
}

/// `HIP_VERSION_GITHASH`.
#[unsafe(no_mangle)]
pub extern "C" fn amd_dbgapi_get_git_hash() -> *const c_char {
    c"97f5574fe2".as_ptr()
}

/// The name of a command kind of AMD's runtime (`amd::activity_prof::getOclCommandKindString`: OpenCL's
/// `cl_command_type` values and ROCclr's stream wait and write).
#[unsafe(no_mangle)]
pub extern "C" fn hipGetCmdName(op: c_uint) -> *const c_char {
    let name = match op {
        0 => c"InternalMarker",
        0x11FE => c"Marker",
        0x11F0 => c"KernelExecution",
        0x11F3 => c"CopyDeviceToHost",
        0x11F4 => c"CopyHostToDevice",
        0x11F5 => c"CopyDeviceToDevice",
        0x1201 => c"CopyDeviceToHost2D",
        0x1202 => c"CopyHostToDevice2D",
        0x1203 => c"CopyDeviceToDevice2D",
        0x1207 => c"FillBuffer",
        0x11F1 => c"Task",
        0x11F2 => c"NativeKernel",
        0x11F6 => c"ReadImage",
        0x11F7 => c"WriteImage",
        0x11F8 => c"CopyImage",
        0x11F9 => c"CopyImageToBuffer",
        0x11FA => c"CopyBufferToImage",
        0x11FB => c"MapBuffer",
        0x11FC => c"MapImage",
        0x11FD => c"UnmapMemObject",
        0x11FF => c"AcquireGLObjects",
        0x1200 => c"ReleaseGLObjects",
        0x1204 => c"User",
        0x1205 => c"Barrier",
        0x1206 => c"MigrateMemObjects",
        0x1208 => c"FillImage",
        0x1209 => c"SvmFree",
        0x120A => c"SvmMemcpy",
        0x120B => c"SvmMemFill",
        0x120C => c"SvmMap",
        0x120D => c"SvmUnmap",
        0x4501 => c"StreamWait",
        0x4502 => c"StreamWrite",
        _ => c"Unknown command kind",
    };
    name.as_ptr()
}

/// `hipDeviceProp_t` as ROCm before 6.0 laid it out (hip_deprecated.h), for binaries built against it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DevicePropR0000 {
    pub name: [c_char; 256],
    pub total_global_mem: usize,
    pub shared_mem_per_block: usize,
    pub regs_per_block: c_int,
    pub warp_size: c_int,
    pub max_threads_per_block: c_int,
    pub max_threads_dim: [c_int; 3],
    pub max_grid_size: [c_int; 3],
    pub clock_rate: c_int,
    pub memory_clock_rate: c_int,
    pub memory_bus_width: c_int,
    pub total_const_mem: usize,
    pub major: c_int,
    pub minor: c_int,
    pub multi_processor_count: c_int,
    pub l2_cache_size: c_int,
    pub max_threads_per_multi_processor: c_int,
    pub compute_mode: c_int,
    pub clock_instruction_rate: c_int,
    pub arch: hipDeviceArch_t,
    pub concurrent_kernels: c_int,
    pub pci_domain_id: c_int,
    pub pci_bus_id: c_int,
    pub pci_device_id: c_int,
    pub max_shared_memory_per_multi_processor: usize,
    pub is_multi_gpu_board: c_int,
    pub can_map_host_memory: c_int,
    pub gcn_arch: c_int,
    pub gcn_arch_name: [c_char; 256],
    pub integrated: c_int,
    pub cooperative_launch: c_int,
    pub cooperative_multi_device_launch: c_int,
    pub max_texture_1d_linear: c_int,
    pub max_texture_1d: c_int,
    pub max_texture_2d: [c_int; 2],
    pub max_texture_3d: [c_int; 3],
    pub hdp_mem_flush_cntl: *mut c_uint,
    pub hdp_reg_flush_cntl: *mut c_uint,
    pub mem_pitch: usize,
    pub texture_alignment: usize,
    pub texture_pitch_alignment: usize,
    pub kernel_exec_timeout_enabled: c_int,
    pub ecc_enabled: c_int,
    pub tcc_driver: c_int,
    pub cooperative_multi_device_unmatched_func: c_int,
    pub cooperative_multi_device_unmatched_grid_dim: c_int,
    pub cooperative_multi_device_unmatched_block_dim: c_int,
    pub cooperative_multi_device_unmatched_shared_mem: c_int,
    pub is_large_bar: c_int,
    pub asic_revision: c_int,
    pub managed_memory: c_int,
    pub direct_managed_mem_access_from_host: c_int,
    pub concurrent_managed_access: c_int,
    pub pageable_memory_access: c_int,
    pub pageable_memory_access_uses_host_page_tables: c_int,
}

/// The pre-6.0 properties of `device`: the current ones in the old layout. `gcnArch` is the number in the
/// architecture's name (950 for gfx950).
fn properties_r0000(device: c_int) -> Result<DevicePropR0000, hipError_t> {
    let mut p = hipDeviceProp_tR0600::default();
    let r = crate::imp::hipGetDevicePropertiesR0600(Some(&mut p), device);
    if r != hipSuccess {
        return Err(r);
    }
    let arch_name: String = p.gcnArchName.iter().take_while(|&&c| c != 0).map(|&c| c as u8 as char).collect();
    let gcn_arch = arch_name
        .trim_start_matches("gfx")
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect::<String>()
        .parse()
        .unwrap_or(0);
    Ok(DevicePropR0000 {
        name: p.name,
        total_global_mem: p.totalGlobalMem,
        shared_mem_per_block: p.sharedMemPerBlock,
        regs_per_block: p.regsPerBlock,
        warp_size: p.warpSize,
        max_threads_per_block: p.maxThreadsPerBlock,
        max_threads_dim: p.maxThreadsDim,
        max_grid_size: p.maxGridSize,
        clock_rate: p.clockRate,
        memory_clock_rate: p.memoryClockRate,
        memory_bus_width: p.memoryBusWidth,
        total_const_mem: p.totalConstMem,
        major: p.major,
        minor: p.minor,
        multi_processor_count: p.multiProcessorCount,
        l2_cache_size: p.l2CacheSize,
        max_threads_per_multi_processor: p.maxThreadsPerMultiProcessor,
        compute_mode: p.computeMode,
        clock_instruction_rate: p.clockInstructionRate,
        arch: p.arch,
        concurrent_kernels: p.concurrentKernels,
        pci_domain_id: p.pciDomainID,
        pci_bus_id: p.pciBusID,
        pci_device_id: p.pciDeviceID,
        max_shared_memory_per_multi_processor: p.maxSharedMemoryPerMultiProcessor,
        is_multi_gpu_board: p.isMultiGpuBoard,
        can_map_host_memory: p.canMapHostMemory,
        gcn_arch,
        gcn_arch_name: p.gcnArchName,
        integrated: p.integrated,
        cooperative_launch: p.cooperativeLaunch,
        cooperative_multi_device_launch: p.cooperativeMultiDeviceLaunch,
        max_texture_1d_linear: p.maxTexture1DLinear,
        max_texture_1d: p.maxTexture1D,
        max_texture_2d: p.maxTexture2D,
        max_texture_3d: p.maxTexture3D,
        hdp_mem_flush_cntl: p.hdpMemFlushCntl,
        hdp_reg_flush_cntl: p.hdpRegFlushCntl,
        mem_pitch: p.memPitch,
        texture_alignment: p.textureAlignment,
        texture_pitch_alignment: p.texturePitchAlignment,
        kernel_exec_timeout_enabled: p.kernelExecTimeoutEnabled,
        ecc_enabled: p.ECCEnabled,
        tcc_driver: p.tccDriver,
        cooperative_multi_device_unmatched_func: p.cooperativeMultiDeviceUnmatchedFunc,
        cooperative_multi_device_unmatched_grid_dim: p.cooperativeMultiDeviceUnmatchedGridDim,
        cooperative_multi_device_unmatched_block_dim: p.cooperativeMultiDeviceUnmatchedBlockDim,
        cooperative_multi_device_unmatched_shared_mem: p.cooperativeMultiDeviceUnmatchedSharedMem,
        is_large_bar: p.isLargeBar,
        asic_revision: p.asicRevision,
        managed_memory: p.managedMemory,
        direct_managed_mem_access_from_host: p.directManagedMemAccessFromHost,
        concurrent_managed_access: p.concurrentManagedAccess,
        pageable_memory_access: p.pageableMemoryAccess,
        pageable_memory_access_uses_host_page_tables: p.pageableMemoryAccessUsesHostPageTables,
    })
}

/// # Safety
/// `prop` points at a writable pre-6.0 `hipDeviceProp_t`.
#[dispatched]
#[unsafe(export_name = "hipGetDevicePropertiesR0000")]
pub unsafe extern "C" fn hip_get_device_properties_r0000(prop: *mut DevicePropR0000, device: c_int) -> hipError_t {
    call("hipGetDevicePropertiesR0000", || {
        traced!(HIP_API_ID_hipGetDevicePropertiesR0000, hipGetDevicePropertiesR0000 { prop: prop, device: device });
        if prop.is_null() {
            return hipErrorInvalidValue;
        }
        match properties_r0000(device) {
            Ok(p) => {
                unsafe { prop.write(p) };
                hipSuccess
            }
            Err(e) => e,
        }
    })
}

/// The unversioned name, which binaries built before ROCm 6.0 call: the pre-6.0 layout.
///
/// # Safety
/// As `hipGetDevicePropertiesR0000`.
#[unsafe(export_name = "hipGetDeviceProperties")]
pub unsafe extern "C" fn hip_get_device_properties(prop: *mut DevicePropR0000, device: c_int) -> hipError_t {
    unsafe { hip_get_device_properties_r0000(prop, device) }
}

/// The current device: every device is the same architecture under zlocm.
///
/// # Safety
/// `device` points at a writable int.
#[dispatched]
#[unsafe(export_name = "hipChooseDeviceR0000")]
pub unsafe extern "C" fn hip_choose_device_r0000(device: *mut c_int, prop: *const DevicePropR0000) -> hipError_t {
    call("hipChooseDeviceR0000", || {
        traced!(HIP_API_ID_hipChooseDeviceR0000, hipChooseDeviceR0000 { device: device, prop: prop });
        if device.is_null() || prop.is_null() {
            return hipErrorInvalidValue;
        }
        let chosen = |p: &DevicePropR0000| {
            [
                p.major as i128,
                p.minor as i128,
                p.total_global_mem as i128,
                p.shared_mem_per_block as i128,
                p.max_threads_per_block as i128,
                p.total_const_mem as i128,
                p.multi_processor_count as i128,
                p.max_threads_per_multi_processor as i128,
                p.memory_clock_rate as i128,
                p.memory_bus_width as i128,
                p.l2_cache_size as i128,
                p.regs_per_block as i128,
                p.max_shared_memory_per_multi_processor as i128,
                p.warp_size as i128,
            ]
        };
        // SAFETY: the caller's properties.
        let want = chosen(unsafe { &*prop });
        match crate::imp::choose_device(&want, |i| properties_r0000(i).ok().map(|p| chosen(&p))) {
            Ok(d) => {
                unsafe { device.write(d) };
                hipSuccess
            }
            Err(e) => e,
        }
    })
}

/// # Safety
/// As `hipChooseDeviceR0000`.
#[unsafe(export_name = "hipChooseDevice")]
pub unsafe extern "C" fn hip_choose_device(device: *mut c_int, prop: *const DevicePropR0000) -> hipError_t {
    unsafe { hip_choose_device_r0000(device, prop) }
}

/// roctracer's hook for API and operation callbacks (`crate::tracer`). Returns nothing in CLR; the `hipError_t`
/// return lands in a register its callers do not read.
#[unsafe(export_name = "hipRegisterTracerCallback")]
pub extern "C" fn hip_register_tracer_callback(function: *const c_void) -> hipError_t {
    call("hipRegisterTracerCallback", || {
        crate::tracer::register(function);
        hipSuccess
    })
}

/// `hipGLDeviceList` is `CUGLDeviceList`.
///
/// # Safety
/// `count` and `devices` (with room for `device_count`) are writable.
#[dispatched]
#[unsafe(export_name = "hipGLGetDevices")]
pub unsafe extern "C" fn hip_gl_get_devices(
    count: *mut c_uint,
    devices: *mut c_int,
    device_count: c_uint,
    list: c_int,
) -> hipError_t {
    call("hipGLGetDevices", || {
        traced!(
            HIP_API_ID_hipGLGetDevices,
            hipGLGetDevices {
                pHipDeviceCount: count,
                pHipDevices: devices,
                hipDeviceCount: device_count,
                deviceList: list,
            }
        );
        let d = match crate::imp::ctx::bind() {
            Ok(d) => d,
            Err(e) => return e,
        };
        crate::imp::ctx::hip(unsafe { (d.cuGLGetDevices_v2)(count, devices, device_count, list) })
    })
}

/// Registration flags are CUDA's.
///
/// # Safety
/// `resource` is writable; `buffer` is a GL buffer of the current GL context.
#[dispatched]
#[unsafe(export_name = "hipGraphicsGLRegisterBuffer")]
pub unsafe extern "C" fn hip_graphics_gl_register_buffer(
    resource: *mut hipGraphicsResource_t,
    buffer: c_uint,
    flags: c_uint,
) -> hipError_t {
    call("hipGraphicsGLRegisterBuffer", || {
        traced!(
            HIP_API_ID_hipGraphicsGLRegisterBuffer,
            hipGraphicsGLRegisterBuffer { resource: resource, buffer: buffer, flags: flags }
        );
        let d = match crate::imp::ctx::bind() {
            Ok(d) => d,
            Err(e) => return e,
        };
        crate::imp::ctx::hip(unsafe { (d.cuGraphicsGLRegisterBuffer)(resource.cast(), buffer, flags) })
    })
}

/// # Safety
/// `resource` is writable; `image` is a GL texture or renderbuffer of the current GL context.
#[dispatched]
#[unsafe(export_name = "hipGraphicsGLRegisterImage")]
pub unsafe extern "C" fn hip_graphics_gl_register_image(
    resource: *mut hipGraphicsResource_t,
    image: c_uint,
    target: c_uint,
    flags: c_uint,
) -> hipError_t {
    call("hipGraphicsGLRegisterImage", || {
        traced!(
            HIP_API_ID_hipGraphicsGLRegisterImage,
            hipGraphicsGLRegisterImage { resource: resource, image: image, target: target, flags: flags }
        );
        let d = match crate::imp::ctx::bind() {
            Ok(d) => d,
            Err(e) => return e,
        };
        crate::imp::ctx::hip(unsafe { (d.cuGraphicsGLRegisterImage)(resource.cast(), image, target, flags) })
    })
}

/// The C++-mangled `hipExtModuleLaunchKernel` (older hipcc emitted calls to it): the C function.
///
/// # Safety
/// As `hipExtModuleLaunchKernel`.
#[unsafe(export_name = "_Z24hipExtModuleLaunchKernelP18ihipModuleSymbol_tjjjjjjmP12ihipStream_tPPvS4_P11ihipEvent_tS6_j")]
pub unsafe extern "C" fn hip_ext_module_launch_kernel_cxx(
    f: hipFunction_t,
    gx: u32,
    gy: u32,
    gz: u32,
    lx: u32,
    ly: u32,
    lz: u32,
    shared: usize,
    stream: hipStream_t,
    params: *mut *mut c_void,
    extra: *mut *mut c_void,
    start: hipEvent_t,
    stop: hipEvent_t,
    flags: u32,
) -> hipError_t {
    call("hipExtModuleLaunchKernel", || unsafe {
        crate::imp::hipExtModuleLaunchKernel(
            f, gx, gy, gz, lx, ly, lz, shared, stream, params, extra, start, stop, flags,
        )
    })
}

/// The C++-mangled `hipHccModuleLaunchKernel`.
///
/// # Safety
/// As `hipHccModuleLaunchKernel`.
#[unsafe(export_name = "_Z24hipHccModuleLaunchKernelP18ihipModuleSymbol_tjjjjjjmP12ihipStream_tPPvS4_P11ihipEvent_tS6_")]
pub unsafe extern "C" fn hip_hcc_module_launch_kernel_cxx(
    f: hipFunction_t,
    gx: u32,
    gy: u32,
    gz: u32,
    lx: u32,
    ly: u32,
    lz: u32,
    shared: usize,
    stream: hipStream_t,
    params: *mut *mut c_void,
    extra: *mut *mut c_void,
    start: hipEvent_t,
    stop: hipEvent_t,
) -> hipError_t {
    call("hipHccModuleLaunchKernel", || unsafe {
        crate::imp::hipHccModuleLaunchKernel(f, gx, gy, gz, lx, ly, lz, shared, stream, params, extra, start, stop)
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-hip/extra.rs"]
mod tests;
