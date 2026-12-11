//! Exports of the real libamdhip64 that no public header declares: the registration calls hipcc puts in every
//! HIP binary's constructors, launch configuration for `<<<>>>`, two C++-mangled launch functions, legacy `R0000`
//! variants, GL interop, and helpers. Signatures follow ROCm's CLR (hipamd/src).
//!
//! Not exported: `__gnu_f2h_ieee` and `__gnu_h2f_ieee`. Rust's compiler_builtins defines both hidden, which wins at
//! link time, and no binary in the ROCm 7.2.4 image imports them from libamdhip64.

use crate::entry::{call, unimplemented};
use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::sync::Mutex;
use zlocm_hip_sys::*;

/// What hipcc-compiled binaries registered: their fat binaries and, per kernel, host stub and device name.
#[derive(Default)]
pub struct Registry {
    /// `__CudaFatBinaryWrapper` of each registered binary, as the address hipcc passed.
    pub fat_binaries: Vec<usize>,
    /// (modules handle, host stub, device function name).
    pub functions: Vec<(usize, usize, String)>,
    /// (modules handle, host shadow variable, device variable name).
    pub vars: Vec<(usize, usize, String)>,
}

pub static REGISTRY: Mutex<Registry> =
    Mutex::new(Registry { fat_binaries: Vec::new(), functions: Vec::new(), vars: Vec::new() });

/// # Safety
/// `data` is a `__CudaFatBinaryWrapper` that outlives the program, as hipcc emits it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipRegisterFatBinary(data: *const c_void) -> *mut *mut c_void {
    call("__hipRegisterFatBinary", || {
        REGISTRY.lock().unwrap().fat_binaries.push(data as usize);
        // The modules handle the binary passes back to __hipRegisterFunction and friends.
        Box::into_raw(Box::new(data as *mut c_void))
    })
}

impl crate::entry::Ret for *mut *mut c_void {
    fn unimplemented() -> Self {
        std::ptr::null_mut()
    }
}

/// # Safety
/// `device_function` is a NUL-terminated string.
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
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipRegisterManagedVar(
    _hip_module: *mut c_void,
    _pointer: *mut *mut c_void,
    _init_value: *mut c_void,
    _name: *const c_char,
    _size: usize,
    _align: c_uint,
) {
    unimplemented::<()>("__hipRegisterManagedVar")
}

/// # Safety
/// Called by hipcc-generated code only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipRegisterSurface(
    _modules: *mut *mut c_void,
    _var: *mut c_void,
    _host_var: *mut c_char,
    _device_var: *mut c_char,
    _type: c_int,
    _ext: c_int,
) {
    unimplemented::<()>("__hipRegisterSurface")
}

/// # Safety
/// Called by hipcc-generated code only.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn __hipRegisterTexture(
    _modules: *mut *mut c_void,
    _var: *mut c_void,
    _host_var: *mut c_char,
    _device_var: *mut c_char,
    _type: c_int,
    _norm: c_int,
    _ext: c_int,
) {
    unimplemented::<()>("__hipRegisterTexture")
}

/// # Safety
/// `modules` came from `__hipRegisterFatBinary`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipUnregisterFatBinary(modules: *mut *mut c_void) {
    call("__hipUnregisterFatBinary", || {
        let mut r = REGISTRY.lock().unwrap();
        r.functions.retain(|(m, _, _)| *m != modules as usize);
        if !modules.is_null() {
            let data = unsafe { *Box::from_raw(modules) } as usize;
            r.fat_binaries.retain(|d| *d != data);
        }
    })
}

thread_local! {
    /// Launch configurations of `<<<>>>` launches in flight: pushed by the call site, popped by the kernel stub.
    static CALL_CONFIG: RefCell<Vec<(dim3, dim3, usize, hipStream_t)>> = const { RefCell::new(Vec::new()) };
}

/// # Safety
/// Called by hipcc-generated code only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipPushCallConfiguration(
    grid_dim: dim3,
    block_dim: dim3,
    shared_mem: usize,
    stream: hipStream_t,
) -> hipError_t {
    call("__hipPushCallConfiguration", || {
        CALL_CONFIG.with(|c| c.borrow_mut().push((grid_dim, block_dim, shared_mem, stream)));
        hipSuccess
    })
}

/// # Safety
/// Each pointer is valid for one write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipPopCallConfiguration(
    grid_dim: *mut dim3,
    block_dim: *mut dim3,
    shared_mem: *mut usize,
    stream: *mut hipStream_t,
) -> hipError_t {
    call("__hipPopCallConfiguration", || match CALL_CONFIG.with(|c| c.borrow_mut().pop()) {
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
    })
}

/// # Safety
/// Each pointer is valid for one write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __hipGetPCH(pch: *mut *const c_char, size: *mut c_uint) {
    call("__hipGetPCH", || unsafe {
        pch.write(std::ptr::null());
        size.write(0);
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn amd_dbgapi_get_build_id() -> *const c_char {
    c"zlocm".as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn amd_dbgapi_get_build_name() -> *const c_char {
    c"zlocm".as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn amd_dbgapi_get_git_hash() -> *const c_char {
    c"zlocm".as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn hipGetCmdName(_op: c_uint) -> *const c_char {
    unimplemented("hipGetCmdName")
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
    let r = unsafe { crate::imp::hipGetDevicePropertiesR0600(&mut p, device) };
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
#[unsafe(export_name = "hipGetDevicePropertiesR0000")]
pub unsafe extern "C" fn hip_get_device_properties_r0000(prop: *mut DevicePropR0000, device: c_int) -> hipError_t {
    call("hipGetDevicePropertiesR0000", || {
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
#[unsafe(export_name = "hipChooseDeviceR0000")]
pub unsafe extern "C" fn hip_choose_device_r0000(device: *mut c_int, prop: *const DevicePropR0000) -> hipError_t {
    call("hipChooseDeviceR0000", || {
        if device.is_null() || prop.is_null() {
            return hipErrorInvalidValue;
        }
        unsafe { device.write(crate::imp::ctx::current()) };
        hipSuccess
    })
}

/// # Safety
/// As `hipChooseDeviceR0000`.
#[unsafe(export_name = "hipChooseDevice")]
pub unsafe extern "C" fn hip_choose_device(device: *mut c_int, prop: *const DevicePropR0000) -> hipError_t {
    unsafe { hip_choose_device_r0000(device, prop) }
}

/// roctracer's hook for API callbacks. No HIP API activity is reported under zlocm, so the callback is accepted
/// and never called.
#[unsafe(export_name = "hipRegisterTracerCallback")]
pub extern "C" fn hip_register_tracer_callback(_function: *const c_void) -> hipError_t {
    call("hipRegisterTracerCallback", || hipSuccess)
}

/// `hipGLDeviceList` is `CUGLDeviceList`.
///
/// # Safety
/// `count` and `devices` (with room for `device_count`) are writable.
#[unsafe(export_name = "hipGLGetDevices")]
pub unsafe extern "C" fn hip_gl_get_devices(
    count: *mut c_uint,
    devices: *mut c_int,
    device_count: c_uint,
    list: c_int,
) -> hipError_t {
    call("hipGLGetDevices", || {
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
#[unsafe(export_name = "hipGraphicsGLRegisterBuffer")]
pub unsafe extern "C" fn hip_graphics_gl_register_buffer(
    resource: *mut hipGraphicsResource_t,
    buffer: c_uint,
    flags: c_uint,
) -> hipError_t {
    call("hipGraphicsGLRegisterBuffer", || {
        let d = match crate::imp::ctx::bind() {
            Ok(d) => d,
            Err(e) => return e,
        };
        crate::imp::ctx::hip(unsafe { (d.cuGraphicsGLRegisterBuffer)(resource.cast(), buffer, flags) })
    })
}

/// # Safety
/// `resource` is writable; `image` is a GL texture or renderbuffer of the current GL context.
#[unsafe(export_name = "hipGraphicsGLRegisterImage")]
pub unsafe extern "C" fn hip_graphics_gl_register_image(
    resource: *mut hipGraphicsResource_t,
    image: c_uint,
    target: c_uint,
    flags: c_uint,
) -> hipError_t {
    call("hipGraphicsGLRegisterImage", || {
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
