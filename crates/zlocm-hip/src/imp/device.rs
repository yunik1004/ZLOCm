//! Devices: what a device is comes from the architecture profile (name, gcnArchName, wave size, CUs, LDS);
//! what it has comes from the CUDA device (memory, clocks, PCI location).

use super::ctx::{self, cu, tri};
use std::ffi::{c_char, c_int, c_uint};
use zlocm_cuda::attr;
use zlocm_hip_sys::*;

pub fn hipInit(_flags: c_uint) -> hipError_t {
    tri!(ctx::initialized());
    hipSuccess
}

pub fn hipGetDeviceCount(count: Option<&mut c_int>) -> hipError_t {
    let Some(count) = count else { return hipErrorInvalidValue };
    let n = ctx::device_count();
    *count = n;
    if n == 0 { hipErrorNoDevice } else { hipSuccess }
}

pub fn hipSetDevice(deviceId: c_int) -> hipError_t {
    tri!(ctx::set_current(deviceId));
    hipSuccess
}

pub fn hipGetDevice(deviceId: Option<&mut c_int>) -> hipError_t {
    let Some(deviceId) = deviceId else { return hipErrorInvalidValue };
    *deviceId = ctx::current();
    hipSuccess
}

pub fn hipDeviceGet(device: Option<&mut hipDevice_t>, ordinal: c_int) -> hipError_t {
    let Some(device) = device else { return hipErrorInvalidValue };
    tri!(ctx::check_device(ordinal));
    *device = ordinal;
    hipSuccess
}

fn write_str(dst: *mut c_char, len: c_int, s: &str) -> hipError_t {
    if dst.is_null() || len <= 0 {
        return hipErrorInvalidValue;
    }
    let n = s.len().min(len as usize - 1);
    unsafe {
        std::ptr::copy_nonoverlapping(s.as_ptr().cast(), dst, n);
        dst.add(n).write(0);
    }
    hipSuccess
}

pub unsafe fn hipDeviceGetName(name: *mut c_char, len: c_int, device: hipDevice_t) -> hipError_t {
    tri!(ctx::check_device(device));
    write_str(name, len, ctx::profile().device.marketing_name)
}

pub unsafe fn hipDeviceTotalMem(bytes: *mut usize, device: hipDevice_t) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuDeviceTotalMem_v2)(bytes, device));
    hipSuccess
}

pub fn hipDeviceSynchronize() -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuCtxSynchronize)());
    hipSuccess
}

pub unsafe fn hipDeviceComputeCapability(major: *mut c_int, minor: *mut c_int, device: hipDevice_t) -> hipError_t {
    if major.is_null() || minor.is_null() {
        return hipErrorInvalidValue;
    }
    let p = tri!(properties(device));
    unsafe {
        major.write(p.major);
        minor.write(p.minor);
    }
    hipSuccess
}

pub unsafe fn hipDeviceGetPCIBusId(pciBusId: *mut c_char, len: c_int, device: c_int) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuDeviceGetPCIBusId)(pciBusId, len, device));
    hipSuccess
}

pub unsafe fn hipDeviceGetUuid(uuid: *mut hipUUID, device: hipDevice_t) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuDeviceGetUuid_v2)(uuid.cast(), device));
    hipSuccess
}

pub unsafe fn hipDeviceGetStreamPriorityRange(least: *mut c_int, greatest: *mut c_int) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuCtxGetStreamPriorityRange)(least, greatest));
    hipSuccess
}

pub unsafe fn hipDeviceCanAccessPeer(canAccessPeer: *mut c_int, deviceId: c_int, peerDeviceId: c_int) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuDeviceCanAccessPeer)(canAccessPeer, deviceId, peerDeviceId));
    hipSuccess
}

/// `hipDeviceProp_t` of a device.
pub fn properties(device: c_int) -> Result<hipDeviceProp_tR0600, hipError_t> {
    ctx::check_device(device)?;
    let d = ctx::initialized()?;
    let profile = ctx::profile();
    let a = |x| ctx::attribute(device, x);
    let mut p = hipDeviceProp_tR0600::default();
    let copy = |dst: &mut [c_char], s: &str| {
        let n = dst.len() - 1;
        for (d, b) in dst.iter_mut().zip(s.bytes().take(n)) {
            *d = b as c_char;
        }
    };
    copy(&mut p.name, profile.device.marketing_name);
    copy(&mut p.gcnArchName, profile.device.gcn_arch_name);
    unsafe {
        (d.cuDeviceTotalMem_v2)(&mut p.totalGlobalMem, device);
        (d.cuDeviceGetUuid_v2)((&raw mut p.uuid).cast(), device);
    }
    // Architecture: what kernels compiled for it may assume.
    p.warpSize = profile.wave_size as c_int;
    // LDS: the architecture's, though a GPU's blocks may have less (a workgroup needing more has its LDS in
    // global memory).
    p.sharedMemPerBlock = profile.lds_per_workgroup as usize;
    p.sharedMemPerBlockOptin = p.sharedMemPerBlock;
    p.maxSharedMemoryPerMultiProcessor = p.sharedMemPerBlock;
    p.sharedMemPerMultiprocessor = p.sharedMemPerBlock;
    p.multiProcessorCount = profile.device.compute_units.unwrap_or(256) as c_int;
    p.maxThreadsPerBlock = 1024;
    p.maxThreadsDim = [1024, 1024, 1024];
    p.maxGridSize = [i32::MAX, 65536, 65536];
    p.maxThreadsPerMultiProcessor = 2048;
    // As AMD's runtime counts them: a wave a block; registers of a SIMD's VGPRs times 4 SIMDs times the lanes.
    p.maxBlocksPerMultiProcessor = p.maxThreadsPerMultiProcessor / p.warpSize;
    p.regsPerBlock = (profile.vgprs * 4 * profile.wave_size) as c_int;
    p.regsPerMultiprocessor = p.regsPerBlock;
    let (major, minor) = arch_version(profile.name);
    (p.major, p.minor) = (major, minor);
    p.arch.set_hasGlobalInt32Atomics(1);
    p.arch.set_hasGlobalFloatAtomicExch(1);
    p.arch.set_hasSharedInt32Atomics(1);
    p.arch.set_hasSharedFloatAtomicExch(1);
    p.arch.set_hasFloatAtomicAdd(1);
    p.arch.set_hasGlobalInt64Atomics(1);
    p.arch.set_hasSharedInt64Atomics(1);
    p.arch.set_hasDoubles(1);
    p.arch.set_hasWarpVote(1);
    p.arch.set_hasWarpBallot(1);
    p.arch.set_hasWarpShuffle(1);
    p.arch.set_hasThreadFenceSystem(1);
    p.arch.set_has3dGrid(1);
    // The GPU underneath.
    p.clockRate = a(attr::CLOCK_RATE)?;
    // AMD's runtime reports a 1 GHz instruction timestamp.
    p.clockInstructionRate = 1_000_000;
    p.memoryClockRate = a(attr::MEMORY_CLOCK_RATE)?;
    p.memoryBusWidth = a(attr::GLOBAL_MEMORY_BUS_WIDTH)?;
    p.l2CacheSize = a(attr::L2_CACHE_SIZE)?;
    p.totalConstMem = a(attr::TOTAL_CONSTANT_MEMORY)? as usize;
    p.pciBusID = a(attr::PCI_BUS_ID)?;
    p.pciDeviceID = a(attr::PCI_DEVICE_ID)?;
    p.pciDomainID = a(attr::PCI_DOMAIN_ID)?;
    p.ECCEnabled = a(attr::ECC_ENABLED)?;
    p.asyncEngineCount = a(attr::ASYNC_ENGINE_COUNT)?;
    p.concurrentKernels = a(attr::CONCURRENT_KERNELS)?;
    p.managedMemory = a(attr::MANAGED_MEMORY)?;
    p.memPitch = i32::MAX as usize;
    p.textureAlignment = 256;
    p.texturePitchAlignment = 256;
    p.surfaceAlignment = 256;
    p.canMapHostMemory = 1;
    p.unifiedAddressing = 1;
    p.streamPrioritiesSupported = 1;
    p.hostRegisterSupported = 1;
    p.memoryPoolsSupported = 1;
    p.cooperativeLaunch = 1;
    p.cooperativeMultiDeviceLaunch = 1;
    p.cooperativeMultiDeviceUnmatchedFunc = 1;
    p.cooperativeMultiDeviceUnmatchedGridDim = 1;
    p.cooperativeMultiDeviceUnmatchedBlockDim = 1;
    p.cooperativeMultiDeviceUnmatchedSharedMem = 1;
    p.deviceOverlap = (p.asyncEngineCount > 0) as c_int;
    p.ipcEventSupported = 1;
    p.globalL1CacheSupported = 1;
    p.localL1CacheSupported = 1;
    p.isLargeBar = 1;
    p.multiGpuBoardGroupID = p.pciDeviceID;
    // Memory: what CUDA does with it, which is what zlocm's memory functions do.
    p.integrated = a(attr::INTEGRATED)?;
    p.kernelExecTimeoutEnabled = a(attr::KERNEL_EXEC_TIMEOUT)?;
    p.hostNativeAtomicSupported = a(attr::HOST_NATIVE_ATOMIC_SUPPORTED)?;
    p.concurrentManagedAccess = a(attr::CONCURRENT_MANAGED_ACCESS)?;
    p.directManagedMemAccessFromHost = a(attr::DIRECT_MANAGED_MEM_ACCESS_FROM_HOST)?;
    p.pageableMemoryAccess = a(attr::PAGEABLE_MEMORY_ACCESS)?;
    p.pageableMemoryAccessUsesHostPageTables = a(attr::PAGEABLE_MEMORY_ACCESS_USES_HOST_PAGE_TABLES)?;
    p.canUseHostPointerForRegisteredMem = a(attr::CAN_USE_HOST_POINTER_FOR_REGISTERED_MEM)?;
    p.memoryPoolSupportedHandleTypes = a(attr::MEMPOOL_SUPPORTED_HANDLE_TYPES)? as c_uint;
    // Texture and surface limits stay 0: these devices have no image instructions. Preemption, persisting L2,
    // access-policy windows, reserved shared memory and the precision ratio are 0 as AMD's runtime reports them.
    Ok(p)
}

/// HIP's (major, minor) for a gfx target: gfx950 is 9.5, gfx1250 12.5.
fn arch_version(name: &str) -> (c_int, c_int) {
    let digits = name.trim_start_matches("gfx");
    let (major, rest) = digits.split_at(digits.len() - 2);
    (major.parse().unwrap_or(0), rest[..1].parse().unwrap_or(0))
}

pub fn hipGetDevicePropertiesR0600(prop: Option<&mut hipDeviceProp_tR0600>, deviceId: c_int) -> hipError_t {
    let Some(prop) = prop else { return hipErrorInvalidValue };
    *prop = tri!(properties(deviceId));
    hipSuccess
}

/// Answers as AMD's runtime does, each attribute from the device's properties or from what zlocm does; attributes
/// AMD's runtime does not answer (layered and cubemap texture sizes, the LUID, the HDP flush registers zlocm has no
/// equivalent of, unused numbers) are `hipErrorInvalidValue`, as there.
pub fn hipDeviceGetAttribute(pi: Option<&mut c_int>, attr: hipDeviceAttribute_t, deviceId: c_int) -> hipError_t {
    let Some(pi) = pi else { return hipErrorInvalidValue };
    let p = tri!(properties(deviceId));
    let device = &ctx::profile().device;
    let clamp = |x: usize| x.min(i32::MAX as usize) as c_int;
    let v = match attr {
        hipDeviceAttributeMaxThreadsPerBlock => p.maxThreadsPerBlock,
        hipDeviceAttributeAsyncEngineCount => p.asyncEngineCount,
        hipDeviceAttributeMaxBlockDimX => p.maxThreadsDim[0],
        hipDeviceAttributeMaxBlockDimY => p.maxThreadsDim[1],
        hipDeviceAttributeMaxBlockDimZ => p.maxThreadsDim[2],
        hipDeviceAttributeMaxGridDimX => p.maxGridSize[0],
        hipDeviceAttributeMaxGridDimY => p.maxGridSize[1],
        hipDeviceAttributeMaxGridDimZ => p.maxGridSize[2],
        hipDeviceAttributeMaxSurface1D => p.maxSurface1D,
        hipDeviceAttributeMaxSharedMemoryPerBlock => clamp(p.sharedMemPerBlock),
        hipDeviceAttributeSharedMemPerBlockOptin => clamp(p.sharedMemPerBlockOptin),
        hipDeviceAttributeSharedMemPerMultiprocessor => clamp(p.sharedMemPerMultiprocessor),
        hipDeviceAttributeStreamPrioritiesSupported => p.streamPrioritiesSupported,
        hipDeviceAttributeSurfaceAlignment => clamp(p.surfaceAlignment),
        hipDeviceAttributeTotalConstantMemory => clamp(p.totalConstMem),
        hipDeviceAttributeTotalGlobalMem => clamp(p.totalGlobalMem),
        hipDeviceAttributeWarpSize => p.warpSize,
        hipDeviceAttributeMaxRegistersPerBlock => p.regsPerBlock,
        hipDeviceAttributeClockRate => p.clockRate,
        // s_memrealtime's clock (crates/zlocm-ptx), in kHz.
        hipDeviceAttributeWallClockRate => 100_000,
        hipDeviceAttributeMemoryClockRate => p.memoryClockRate,
        hipDeviceAttributeMemoryBusWidth => p.memoryBusWidth,
        hipDeviceAttributeMultiprocessorCount | hipDeviceAttributePhysicalMultiProcessorCount => p.multiProcessorCount,
        hipDeviceAttributeComputeMode => p.computeMode,
        hipDeviceAttributeComputePreemptionSupported => p.computePreemptionSupported,
        hipDeviceAttributeL2CacheSize => p.l2CacheSize,
        hipDeviceAttributeLocalL1CacheSupported => p.localL1CacheSupported,
        hipDeviceAttributeLuidDeviceNodeMask => p.luidDeviceNodeMask as c_int,
        hipDeviceAttributeMaxThreadsPerMultiProcessor => p.maxThreadsPerMultiProcessor,
        hipDeviceAttributeComputeCapabilityMajor => p.major,
        hipDeviceAttributeComputeCapabilityMinor => p.minor,
        hipDeviceAttributeMultiGpuBoardGroupID => p.multiGpuBoardGroupID,
        hipDeviceAttributePciBusId => p.pciBusID,
        hipDeviceAttributeConcurrentKernels => p.concurrentKernels,
        hipDeviceAttributePciDeviceId => p.pciDeviceID,
        hipDeviceAttributePciDomainID => p.pciDomainID,
        hipDeviceAttributePciChipId => device.pci_chip_id.unwrap_or(0) as c_int,
        hipDeviceAttributePersistingL2CacheMaxSize => p.persistingL2CacheMaxSize,
        hipDeviceAttributeMaxRegistersPerMultiprocessor => p.regsPerMultiprocessor,
        hipDeviceAttributeReservedSharedMemPerBlock => clamp(p.reservedSharedMemPerBlock),
        hipDeviceAttributeMaxSharedMemoryPerMultiprocessor => clamp(p.maxSharedMemoryPerMultiProcessor),
        hipDeviceAttributeIsMultiGpuBoard => p.isMultiGpuBoard,
        hipDeviceAttributeCooperativeLaunch => p.cooperativeLaunch,
        hipDeviceAttributeHostRegisterSupported => 1,
        hipDeviceAttributeDeviceOverlap => p.deviceOverlap,
        hipDeviceAttributeCooperativeMultiDeviceLaunch => p.cooperativeMultiDeviceLaunch,
        hipDeviceAttributeIntegrated => p.integrated,
        hipDeviceAttributeMaxTexture1DWidth => p.maxTexture1D,
        hipDeviceAttributeMaxTexture1DLinear => p.maxTexture1DLinear,
        hipDeviceAttributeMaxTexture1DMipmap => p.maxTexture1DMipmap,
        hipDeviceAttributeMaxTextureCubemap => p.maxTextureCubemap,
        hipDeviceAttributeMaxTexture2DWidth => p.maxTexture2D[0],
        hipDeviceAttributeMaxTexture2DHeight => p.maxTexture2D[1],
        hipDeviceAttributeMaxTexture3DWidth => p.maxTexture3D[0],
        hipDeviceAttributeMaxTexture3DHeight => p.maxTexture3D[1],
        hipDeviceAttributeMaxTexture3DDepth => p.maxTexture3D[2],
        hipDeviceAttributeMaxPitch => clamp(p.memPitch),
        hipDeviceAttributeTextureAlignment => clamp(p.textureAlignment),
        hipDeviceAttributeTexturePitchAlignment => clamp(p.texturePitchAlignment),
        hipDeviceAttributeKernelExecTimeout => p.kernelExecTimeoutEnabled,
        hipDeviceAttributeCanMapHostMemory => p.canMapHostMemory,
        hipDeviceAttributeCanUseHostPointerForRegisteredMem => p.canUseHostPointerForRegisteredMem,
        hipDeviceAttributeEccEnabled => p.ECCEnabled,
        hipDeviceAttributeCooperativeMultiDeviceUnmatchedFunc => p.cooperativeMultiDeviceUnmatchedFunc,
        hipDeviceAttributeCooperativeMultiDeviceUnmatchedGridDim => p.cooperativeMultiDeviceUnmatchedGridDim,
        hipDeviceAttributeCooperativeMultiDeviceUnmatchedBlockDim => p.cooperativeMultiDeviceUnmatchedBlockDim,
        hipDeviceAttributeCooperativeMultiDeviceUnmatchedSharedMem => p.cooperativeMultiDeviceUnmatchedSharedMem,
        hipDeviceAttributeAsicRevision => p.asicRevision,
        hipDeviceAttributeManagedMemory => p.managedMemory,
        hipDeviceAttributeMaxBlocksPerMultiProcessor => p.maxBlocksPerMultiProcessor,
        hipDeviceAttributeDirectManagedMemAccessFromHost => p.directManagedMemAccessFromHost,
        hipDeviceAttributeGlobalL1CacheSupported => p.globalL1CacheSupported,
        hipDeviceAttributeHostNativeAtomicSupported => p.hostNativeAtomicSupported,
        hipDeviceAttributeConcurrentManagedAccess => p.concurrentManagedAccess,
        hipDeviceAttributePageableMemoryAccess => p.pageableMemoryAccess,
        hipDeviceAttributePageableMemoryAccessUsesHostPageTables => p.pageableMemoryAccessUsesHostPageTables,
        hipDeviceAttributeIsLargeBar => p.isLargeBar,
        hipDeviceAttributeUnifiedAddressing => 1,
        // hipStreamWaitValue* and hipStreamWriteValue* run on CUDA's stream memory operations.
        hipDeviceAttributeCanUseStreamWaitValue => 1,
        // gfx950 and gfx1250 have no image instructions.
        hipDeviceAttributeImageSupport => 0,
        // Fine-grained allocations (hipExtMallocWithFlags) are CUDA managed memory.
        hipDeviceAttributeFineGrainSupport => 1,
        hipDeviceAttributeMemoryPoolsSupported => p.memoryPoolsSupported,
        hipDeviceAttributeMemoryPoolSupportedHandleTypes => p.memoryPoolSupportedHandleTypes as c_int,
        hipDeviceAttributeVirtualMemoryManagementSupported => {
            tri!(ctx::attribute(deviceId, attr::VIRTUAL_MEMORY_MANAGEMENT_SUPPORTED))
        }
        hipDeviceAttributeAccessPolicyMaxWindowSize => p.accessPolicyMaxWindowSize,
        hipDeviceAttributeNumberOfXccs => device.xccs.unwrap_or(1) as c_int,
        hipDeviceAttributeMaxAvailableVgprsPerThread => ctx::profile().vgprs as c_int,
        hipDeviceAttributeHostNumaId => ctx::attribute(deviceId, attr::HOST_NUMA_ID).unwrap_or(-1),
        _ => return hipErrorInvalidValue,
    };
    *pi = v;
    hipSuccess
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-hip/imp/device.rs"]
mod tests;

pub fn hipDeviceEnablePeerAccess(peerDeviceId: c_int, flags: c_uint) -> hipError_t {
    let d = tri!(ctx::bind());
    let peer = tri!(ctx::primary(d, peerDeviceId));
    cu!((d.cuCtxEnablePeerAccess)(peer, flags));
    hipSuccess
}

pub fn hipDeviceDisablePeerAccess(peerDeviceId: c_int) -> hipError_t {
    let d = tri!(ctx::bind());
    let peer = tri!(ctx::primary(d, peerDeviceId));
    cu!((d.cuCtxDisablePeerAccess)(peer));
    hipSuccess
}

/// HIP's peer attributes are CUDA's, numbered from 0 instead of 1.
pub fn hipDeviceGetP2PAttribute(
    value: Option<&mut c_int>,
    a: hipDeviceP2PAttr,
    srcDevice: c_int,
    dstDevice: c_int,
) -> hipError_t {
    let Some(value) = value else { return hipErrorInvalidValue };
    let d = tri!(ctx::initialized());
    cu!((d.cuDeviceGetP2PAttribute)(value, a as c_int + 1, srcDevice, dstDevice));
    hipSuccess
}

/// The link between two devices: hop count 1 and link type `HSA_AMD_LINK_INFO_TYPE_PCIE` (0) for any two distinct
/// devices that can reach each other.
pub fn hipExtGetLinkTypeAndHopCount(
    device1: c_int,
    device2: c_int,
    linktype: Option<&mut u32>,
    hopcount: Option<&mut u32>,
) -> hipError_t {
    let Some(linktype) = linktype else { return hipErrorInvalidValue };
    let Some(hopcount) = hopcount else { return hipErrorInvalidValue };
    tri!(ctx::check_device(device1));
    tri!(ctx::check_device(device2));
    let mut can = 0;
    let r = unsafe { hipDeviceCanAccessPeer(&mut can, device1, device2) };
    if r != hipSuccess {
        return r;
    }
    if device1 == device2 || can == 0 {
        return hipErrorInvalidValue;
    }
    *linktype = 0;
    *hopcount = 1;
    hipSuccess
}

pub unsafe fn hipDeviceGetByPCIBusId(device: Option<&mut c_int>, pciBusId: *const c_char) -> hipError_t {
    let Some(device) = device else { return hipErrorInvalidValue };
    if pciBusId.is_null() {
        return hipErrorInvalidValue;
    }
    let d = tri!(ctx::initialized());
    cu!((d.cuDeviceGetByPCIBusId)(device, pciBusId));
    hipSuccess
}

/// Limit numbers (stack size, printf FIFO, malloc heap) are CUDA's. The stack size is ROCm's (`stack::limit`): the
/// private segment of kernels with a dynamic stack.
pub fn hipDeviceSetLimit(limit: hipLimit_t, value: usize) -> hipError_t {
    let d = tri!(ctx::bind());
    if limit == hipLimitStackSize {
        tri!(crate::stack::limit(value as u64));
        return hipSuccess;
    }
    cu!((d.cuCtxSetLimit)(limit as c_int, value));
    hipSuccess
}

pub fn hipDeviceGetLimit(pValue: Option<&mut usize>, limit: hipLimit_t) -> hipError_t {
    let Some(pValue) = pValue else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    if limit == hipLimitStackSize {
        *pValue = crate::stack::get(ctx::current()) as usize;
        return hipSuccess;
    }
    cu!((d.cuCtxGetLimit)(pValue, limit as c_int));
    hipSuccess
}

/// Cache preferences are CUDA's numbers.
pub fn hipDeviceSetCacheConfig(cacheConfig: hipFuncCache_t) -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuCtxSetCacheConfig)(cacheConfig as c_int));
    hipSuccess
}

pub fn hipDeviceGetCacheConfig(cacheConfig: Option<&mut hipFuncCache_t>) -> hipError_t {
    let Some(cacheConfig) = cacheConfig else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuCtxGetCacheConfig)(std::ptr::from_mut(cacheConfig).cast()));
    hipSuccess
}

/// Shared memory banks are 4 bytes wide on every NVIDIA GPU zlocm supports; other widths are accepted and ignored,
/// as CUDA 12 does.
pub fn hipDeviceSetSharedMemConfig(_config: hipSharedMemConfig) -> hipError_t {
    tri!(ctx::bind());
    hipSuccess
}

pub fn hipDeviceGetSharedMemConfig(pConfig: Option<&mut hipSharedMemConfig>) -> hipError_t {
    let Some(pConfig) = pConfig else { return hipErrorInvalidValue };
    *pConfig = hipSharedMemBankSizeFourByte;
    hipSuccess
}

/// Scheduling flags have CUDA's bits; they set the current device's primary context flags.
pub fn hipSetDeviceFlags(flags: c_uint) -> hipError_t {
    let d = tri!(ctx::initialized());
    cu!((d.cuDevicePrimaryCtxSetFlags_v2)(ctx::current(), flags));
    hipSuccess
}

pub fn hipGetDeviceFlags(flags: Option<&mut c_uint>) -> hipError_t {
    let Some(flags) = flags else { return hipErrorInvalidValue };
    let d = tri!(ctx::bind());
    cu!((d.cuCtxGetFlags)(flags));
    hipSuccess
}

/// The device closest to the wanted properties: the current one when every device is the same architecture, as
/// under zlocm, where all devices pretend to be one profile.
pub unsafe fn hipChooseDeviceR0600(device: Option<&mut c_int>, prop: *const hipDeviceProp_tR0600) -> hipError_t {
    let Some(device) = device else { return hipErrorInvalidValue };
    if prop.is_null() {
        return hipErrorInvalidValue;
    }
    tri!(ctx::initialized());
    *device = ctx::current();
    hipSuccess
}

/// Waits for the current device's work. The primary context stays (zlocm keeps one per device for the life of
/// the process), so allocations are not freed.
pub fn hipDeviceReset() -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuCtxSynchronize)());
    hipSuccess
}

/// Restricting the devices is a hint about which to use first; the list is checked and the first made current.
pub unsafe fn hipSetValidDevices(device_arr: *mut c_int, len: c_int) -> hipError_t {
    if len < 0 || (len > 0 && device_arr.is_null()) {
        return hipErrorInvalidValue;
    }
    let devices = unsafe { std::slice::from_raw_parts(device_arr, len as usize) };
    for &dev in devices {
        tri!(ctx::check_device(dev));
    }
    if let Some(&first) = devices.first() {
        tri!(ctx::set_current(first));
    }
    hipSuccess
}

/// Graph memory attribute numbers are CUDA's.
pub unsafe fn hipDeviceGetGraphMemAttribute(
    device: c_int,
    a: hipGraphMemAttributeType,
    value: *mut std::ffi::c_void,
) -> hipError_t {
    tri!(ctx::check_device(device));
    let d = tri!(ctx::bind());
    cu!((d.cuDeviceGetGraphMemAttribute)(device, a as c_int, value));
    hipSuccess
}

pub unsafe fn hipDeviceSetGraphMemAttribute(
    device: c_int,
    a: hipGraphMemAttributeType,
    value: *mut std::ffi::c_void,
) -> hipError_t {
    tri!(ctx::check_device(device));
    let d = tri!(ctx::bind());
    cu!((d.cuDeviceSetGraphMemAttribute)(device, a as c_int, value));
    hipSuccess
}

pub fn hipDeviceGraphMemTrim(device: c_int) -> hipError_t {
    tri!(ctx::check_device(device));
    let d = tri!(ctx::bind());
    cu!((d.cuDeviceGraphMemTrim)(device));
    hipSuccess
}

pub fn hipProfilerStart() -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuProfilerStart)());
    hipSuccess
}

pub fn hipProfilerStop() -> hipError_t {
    let d = tri!(ctx::bind());
    cu!((d.cuProfilerStop)());
    hipSuccess
}

pub unsafe fn hipDrvGetErrorName(hipError: hipError_t, errorString: Option<&mut *const c_char>) -> hipError_t {
    let Some(errorString) = errorString else { return hipErrorInvalidValue };
    match super::errors::error_name(hipError) {
        Some(n) => {
            *errorString = n.as_ptr();
            hipSuccess
        }
        None => hipErrorInvalidValue,
    }
}

pub unsafe fn hipDrvGetErrorString(hipError: hipError_t, errorString: Option<&mut *const c_char>) -> hipError_t {
    unsafe { hipDrvGetErrorName(hipError, errorString) }
}
